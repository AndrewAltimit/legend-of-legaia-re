//! Gamepad -> PSX pad, the one layout every host reads.
//!
//! A gamepad is a *controller*, not a key layout: its table binds physical
//! buttons to PSX buttons, beside the keyboard's ([`crate::input::Mapping`]
//! carries both, so one file / one `localStorage` key stores them). Every
//! host folds a controller through [`GamepadMapping`]:
//!
//! - the native window hands it the buttons gilrs reports, renamed to the
//!   W3C standard-mapping index (`GamepadMapping::fold`);
//! - the browser pages read `navigator.getGamepads()` and hand each pad's
//!   button values and axes to `legaia_engine_controllers::browser`, which
//!   names what is held in the same index spaces for the same fold.
//!
//! The default layout is the W3C "standard" gamepad mapping: the bottom /
//! right / left / top face buttons are Cross / Circle / Square / Triangle, the
//! bumpers L1 / R1, the triggers L2 / R2, back / start Select / Start, the
//! stick clicks L3 / R3, then the d-pad. The left stick drives the d-pad as
//! well, past the player's dead zone (`OptionsState::stick_dead_zone`,
//! [`STICK_DEAD_ZONE`] by default). The PSX pad has no analog fold-in on any
//! host (see `InputState::set_pad_reports`), so the stick is digital here.
//!
//! A pad nobody names arrives with its buttons in the driver's own order: in
//! the native window one that neither gilrs' controller database nor its
//! driver names, in a browser one that does not report the `standard` mapping.
//! Those fold through a second table, [`GamepadMapping::raw_buttons`]. Its
//! default is a guess, the order most of the controller database's own pads
//! have ([`DRIVER_BUTTONS`]); a browser gives no more than the number of
//! buttons, and that picks between three orders
//! ([`GamepadMapping::adopt_raw_guess`]). Key Config fixes whatever the guess
//! gets wrong: a rebind made with such a pad writes the raw table.
//!
//! Rebinding a controller button runs through the same screen as a key: the
//! session waiting for a key also takes a controller press, which the host
//! hands over as a capture name ([`capture_name`], `"Pad3"` / `"Raw7"`).

use crate::pad::PadButton;
use serde::{Deserialize, Serialize};

/// The PSX button each W3C standard-mapping button index drives, in index
/// order (`Gamepad.buttons[i]`). Index 16 (the "home" / guide button) has no
/// PSX twin and is absent.
pub const STANDARD_BUTTONS: [PadButton; 16] = [
    PadButton::Cross,
    PadButton::Circle,
    PadButton::Square,
    PadButton::Triangle,
    PadButton::L1,
    PadButton::R1,
    PadButton::L2,
    PadButton::R2,
    PadButton::Select,
    PadButton::Start,
    PadButton::L3,
    PadButton::R3,
    PadButton::Up,
    PadButton::Down,
    PadButton::Left,
    PadButton::Right,
];

/// The PSX button of each button number of a controller nobody names, on the
/// desktop: [`STANDARD_BUTTONS`] with the face buttons as Square, Cross,
/// Circle, Triangle. A PlayStation-style USB pad numbers them so. Of the
/// controller database's rows, 147 of 859 for Windows and 84 of 717 for
/// Linux have this order from the first button to Start with digital
/// triggers; the standard order has 19 and 13.
pub const DRIVER_BUTTONS: [PadButton; 16] = {
    let mut b = STANDARD_BUTTONS;
    b[0] = PadButton::Square;
    b[1] = PadButton::Cross;
    b[2] = PadButton::Circle;
    b
};

/// [`DRIVER_BUTTONS`] for a pad with 11 buttons, by number: A, B, X, Y, LB, RB,
/// Back, Start, Guide and the sticks, with the triggers on axes, as the Linux
/// driver for Xbox pads numbers them. 137 of the database's 187 rows for
/// Windows, macOS and Linux whose highest button is the eleventh are so.
const ELEVEN_BUTTONS: [&str; 11] = [
    "Cross", "Circle", "Square", "Triangle", "L1", "R1", "Select", "Start", "", "L3", "R3",
];

/// [`DRIVER_BUTTONS`] for a pad with 15 buttons or more: A, B, C, X, Y, Z,
/// L1, R1, L2, R2, Select, Start, Mode and the sticks, the order of the HID
/// gamepad usages. 121 of the database's 271 rows with 15 buttons have it, and
/// 82 more have it with each pair of face buttons swapped.
const FIFTEEN_BUTTONS: [&str; 15] = [
    "Cross", "Circle", "", "Square", "Triangle", "", "L1", "R1", "L2", "R2", "Select", "Start", "",
    "L3", "R3",
];

/// The guess for a pad nobody names, from the number of its buttons.
fn raw_guess(buttons: usize) -> Vec<String> {
    let names: &[&str] = match buttons {
        11 => &ELEVEN_BUTTONS,
        15.. => &FIFTEEN_BUTTONS,
        _ => return table_of(&DRIVER_BUTTONS, RAW_BUTTON_COUNT),
    };
    let mut t: Vec<String> = names.iter().map(|n| n.to_string()).collect();
    t.resize(RAW_BUTTON_COUNT, String::new());
    t
}

/// Left-stick deflection, in `[-1, 1]`, past which the stick holds a d-pad
/// direction.
pub const STICK_DEAD_ZONE: f32 = 0.5;

/// Analog button value (the triggers) past which a button counts as held.
pub const BUTTON_PRESS_THRESHOLD: f32 = 0.5;

/// The pad button W3C standard index `index` drives, if any.
pub fn standard_button(index: usize) -> Option<PadButton> {
    STANDARD_BUTTONS.get(index).copied()
}

/// The d-pad bits a left-stick position holds. `y` is **down-positive**, the
/// W3C convention (`Gamepad.axes[1]`); a host whose stick reads up-positive
/// (gilrs) negates it first.
pub fn stick_dpad(x: f32, y: f32) -> u16 {
    stick_dpad_with(x, y, STICK_DEAD_ZONE)
}

/// The d-pad bits a left-stick position holds past `dead_zone` (a fraction
/// of full deflection). [`stick_dpad`] is this at [`STICK_DEAD_ZONE`].
pub fn stick_dpad_with(x: f32, y: f32, dead_zone: f32) -> u16 {
    let dz = dead_zone.clamp(0.05, 0.95);
    let mut mask = 0;
    if x <= -dz {
        mask |= PadButton::Left.mask();
    }
    if x >= dz {
        mask |= PadButton::Right.mask();
    }
    if y <= -dz {
        mask |= PadButton::Up.mask();
    }
    if y >= dz {
        mask |= PadButton::Down.mask();
    }
    mask
}

/// How many buttons the W3C standard mapping names (index 16 is home).
pub const STANDARD_BUTTON_COUNT: usize = 17;

/// How many buttons the table for a non-standard pad holds.
pub const RAW_BUTTON_COUNT: usize = 24;

/// Which index space a controller's buttons arrive in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ButtonSpace {
    #[default]
    /// The W3C standard mapping (a native controller gilrs' database or its
    /// driver names; a browser pad reporting `mapping == "standard"`).
    Standard,
    /// A pad nobody names: the driver's button order.
    Raw,
}

impl ButtonSpace {
    fn count(self) -> usize {
        match self {
            Self::Standard => STANDARD_BUTTON_COUNT,
            Self::Raw => RAW_BUTTON_COUNT,
        }
    }
}

/// Capture names for a standard-mapping press, by index: what a host hands
/// the Key Config screen in place of a key name (`"Pad0"` is the bottom face
/// button). Static so the native window's `&'static str` latch can hold one.
pub const STANDARD_CAPTURE_NAMES: [&str; STANDARD_BUTTON_COUNT] = [
    "Pad0", "Pad1", "Pad2", "Pad3", "Pad4", "Pad5", "Pad6", "Pad7", "Pad8", "Pad9", "Pad10",
    "Pad11", "Pad12", "Pad13", "Pad14", "Pad15", "Pad16",
];

/// Capture names for a non-standard pad's press, by raw index.
pub const RAW_CAPTURE_NAMES: [&str; RAW_BUTTON_COUNT] = [
    "Raw0", "Raw1", "Raw2", "Raw3", "Raw4", "Raw5", "Raw6", "Raw7", "Raw8", "Raw9", "Raw10",
    "Raw11", "Raw12", "Raw13", "Raw14", "Raw15", "Raw16", "Raw17", "Raw18", "Raw19", "Raw20",
    "Raw21", "Raw22", "Raw23",
];

/// The capture name for a press of `index` in `space`, if the table has a
/// slot for it.
pub fn capture_name(space: ButtonSpace, index: usize) -> Option<&'static str> {
    match space {
        ButtonSpace::Standard => STANDARD_CAPTURE_NAMES.get(index).copied(),
        ButtonSpace::Raw => RAW_CAPTURE_NAMES.get(index).copied(),
    }
}

/// The controller press a capture name stands for; `None` for a key name.
pub fn parse_capture_name(name: &str) -> Option<(ButtonSpace, usize)> {
    let (space, digits) = match name.strip_prefix("Pad") {
        Some(d) => (ButtonSpace::Standard, d),
        None => (ButtonSpace::Raw, name.strip_prefix("Raw")?),
    };
    let index: usize = digits.parse().ok()?;
    (index < space.count()).then_some((space, index))
}

/// The button names a controller's maker prints on it, by W3C standard
/// position. Prompts and the Key Config table use them, so a player reads
/// the label on their own pad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlyphSet {
    /// The PlayStation's own, with its SELECT and START: what the game draws,
    /// and what every pad that is not clearly identified gets
    /// ([`crate::pad_identity::identify`]).
    #[default]
    Retail,
    /// A, B, X, Y, LB, RB, ...
    Xbox,
    /// Cross, Circle, Square, Triangle, L1, R1, ..., Share, Options.
    PlayStation,
    /// B, A, Y, X (south, east, west, north), L, R, ZL, ZR, -, +.
    Nintendo,
    /// The on-screen controls of a touch host: the PlayStation's shapes and
    /// the original pad's SELECT and START, as the buttons are drawn.
    Touch,
}

impl GlyphSet {
    /// The printed label of standard button `index`.
    pub fn standard_label(self, index: usize) -> &'static str {
        const XBOX: [&str; STANDARD_BUTTON_COUNT] = [
            "A", "B", "X", "Y", "LB", "RB", "LT", "RT", "Back", "Menu", "LS", "RS", "D-Up",
            "D-Down", "D-Left", "D-Right", "Home",
        ];
        const PS: [&str; STANDARD_BUTTON_COUNT] = [
            "Cross", "Circle", "Square", "Triangle", "L1", "R1", "L2", "R2", "Share", "Options",
            "L3", "R3", "D-Up", "D-Down", "D-Left", "D-Right", "PS",
        ];
        const NIN: [&str; STANDARD_BUTTON_COUNT] = [
            "B", "A", "Y", "X", "L", "R", "ZL", "ZR", "-", "+", "LS", "RS", "D-Up", "D-Down",
            "D-Left", "D-Right", "Home",
        ];
        const TOUCH: [&str; STANDARD_BUTTON_COUNT] = [
            "Cross", "Circle", "Square", "Triangle", "L1", "R1", "L2", "R2", "Select", "Start",
            "L3", "R3", "Up", "Down", "Left", "Right", "Menu",
        ];
        const RETAIL: [&str; STANDARD_BUTTON_COUNT] = [
            "Cross", "Circle", "Square", "Triangle", "L1", "R1", "L2", "R2", "Select", "Start",
            "L3", "R3", "D-Up", "D-Down", "D-Left", "D-Right", "Home",
        ];
        let table = match self {
            Self::Retail => &RETAIL,
            Self::Xbox => &XBOX,
            Self::Touch => &TOUCH,
            Self::PlayStation => &PS,
            Self::Nintendo => &NIN,
        };
        table.get(index).copied().unwrap_or("?")
    }

    /// The label of a button in `space`: the printed name for a standard
    /// index, `"Btn N"` (1-based, as a driver's test page counts) for a raw
    /// one.
    pub fn label(self, space: ButtonSpace, index: usize) -> String {
        match space {
            ButtonSpace::Standard => self.standard_label(index).to_string(),
            ButtonSpace::Raw => format!("Btn {}", index + 1),
        }
    }
}

/// The controller a prompt is labelled for: its maker's labels and the
/// index space its buttons arrive in. A host keeps the last pressed pad's
/// as `Option<PadStyle>` - `None` while the keyboard was pressed last.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct PadStyle {
    pub glyphs: GlyphSet,
    pub space: ButtonSpace,
}

/// Where a non-standard browser pad's d-pad is, found by watching its axes
/// ([`Self::watch`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RawHat {
    /// No hat found yet: the d-pad comes from buttons and the stick alone.
    #[default]
    None,
    /// A point-of-view hat folded into one axis (Windows, and Firefox on
    /// macOS): eight directions at `-1 + 2k/7`, neutral outside `-1..=1`.
    Pov(usize),
    /// A hat reported as two axes of `-1` / `0` / `1` (Linux, `ABS_HAT0X` /
    /// `ABS_HAT0Y`), after the sticks and triggers.
    Pair(usize, usize),
    /// The last two axes are a stick or triggers: there is no hat.
    Absent,
}

impl RawHat {
    /// Look for the hat in one more reading of the axes.
    ///
    /// A POV axis leaves `-1..=1` when nothing is held, which no stick or
    /// trigger does. Otherwise a pad with six or more axes is taken to end on
    /// a two-axis hat once its last two axes are at `0` together, until one
    /// of them stops between the ends, which a hat never does. Reading on
    /// matters: a pad can appear with the d-pad held, and a browser can give
    /// `0` for an axis that has not moved yet. A pad that breaks the rule is
    /// fixed by binding its d-pad buttons in Key Config.
    pub fn watch(&mut self, axes: &[f32]) {
        if matches!(self, Self::Pov(_)) {
            return;
        }
        if let Some(i) = axes.iter().position(|v| v.abs() > 1.05) {
            *self = Self::Pov(i);
            return;
        }
        let n = axes.len();
        if n < 6 || *self == Self::Absent {
            return;
        }
        let pair = [axes[n - 2].abs(), axes[n - 1].abs()];
        if pair.iter().any(|v| (0.1..0.9).contains(v)) {
            *self = Self::Absent;
        } else if pair.iter().all(|v| *v < 0.1) {
            *self = Self::Pair(n - 2, n - 1);
        }
    }

    /// The d-pad bits the hat holds in `axes`.
    pub fn dpad(self, axes: &[f32]) -> u16 {
        let (up, right, down, left) = (
            PadButton::Up.mask(),
            PadButton::Right.mask(),
            PadButton::Down.mask(),
            PadButton::Left.mask(),
        );
        match self {
            Self::None | Self::Absent => 0,
            Self::Pov(i) => {
                let Some(&v) = axes.get(i) else { return 0 };
                if !(-1.05..=1.05).contains(&v) {
                    return 0;
                }
                let k = ((v + 1.0) * 3.5).round() as i32;
                // The step must sit on one of the eight codes, or an analog
                // axis passing through would read as a direction.
                if (v - (-1.0 + 2.0 * k as f32 / 7.0)).abs() > 0.06 {
                    return 0;
                }
                match k {
                    0 => up,
                    1 => up | right,
                    2 => right,
                    3 => down | right,
                    4 => down,
                    5 => down | left,
                    6 => left,
                    7 => up | left,
                    _ => 0,
                }
            }
            Self::Pair(x, y) => {
                let ax = axes.get(x).copied().unwrap_or(0.0);
                let ay = axes.get(y).copied().unwrap_or(0.0);
                stick_dpad_with(ax, ay, 0.5)
            }
        }
    }
}

/// The controller's binding table, saved beside the keyboard's
/// ([`crate::input::Mapping::gamepad`]): which PSX button each physical
/// button drives, in both index spaces, and whether the left stick drives the
/// d-pad. Each slot names a [`PadButton`] (`"Cross"`) or is empty.
///
/// The shape is the keyboard table's turned around (a slot per physical
/// button rather than a key per entry), with the same rule on rebind
/// ([`Self::bind`]): a button moved onto a slot another button held hands
/// that button its old slot, so no PSX button is left unreachable.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GamepadMapping {
    /// PSX button per W3C standard index.
    pub buttons: Vec<String>,
    /// PSX button per raw index, for a pad with no standard mapping.
    pub raw_buttons: Vec<String>,
    /// The player has rebound a button of a pad with no standard mapping:
    /// [`Self::raw_buttons`] is no guess any more.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub raw_edited: bool,
    /// The left stick drives the d-pad.
    pub stick_dpad: bool,
}

fn table_of(buttons: &[PadButton], len: usize) -> Vec<String> {
    let mut t: Vec<String> = buttons.iter().map(|b| b.name().to_string()).collect();
    t.resize(len, String::new());
    t
}

impl Default for GamepadMapping {
    fn default() -> Self {
        Self {
            buttons: table_of(&STANDARD_BUTTONS, STANDARD_BUTTON_COUNT),
            raw_buttons: table_of(&DRIVER_BUTTONS, RAW_BUTTON_COUNT),
            raw_edited: false,
            stick_dpad: true,
        }
    }
}

impl GamepadMapping {
    /// [`Self::raw_buttons`] is a default nobody has changed. A file from
    /// before [`Self::raw_edited`] was written can only be told by its
    /// contents; the standard order was the default then.
    fn raw_is_a_guess(&self) -> bool {
        !self.raw_edited
            && (self.raw_buttons == table_of(&STANDARD_BUTTONS, RAW_BUTTON_COUNT)
                || [0, 11, 15]
                    .iter()
                    .any(|n| self.raw_buttons == raw_guess(*n)))
    }

    /// A desktop bindings file written before the desktop read unnamed pads
    /// holds the standard order in [`Self::raw_buttons`], which nothing
    /// used: put the desktop's guess in its place. A table with a rebind in
    /// it is the player's and stays.
    pub(crate) fn adopt_driver_order(&mut self) {
        self.adopt_raw_guess(0);
    }

    /// Put the guess for an unnamed pad of `buttons` buttons in
    /// [`Self::raw_buttons`], unless the player has rebound that table.
    pub fn adopt_raw_guess(&mut self, buttons: usize) {
        if self.raw_is_a_guess() {
            let guess = raw_guess(buttons);
            if self.raw_buttons != guess {
                self.raw_buttons = guess;
            }
        }
    }

    fn table(&self, space: ButtonSpace) -> &[String] {
        match space {
            ButtonSpace::Standard => &self.buttons,
            ButtonSpace::Raw => &self.raw_buttons,
        }
    }

    fn table_mut(&mut self, space: ButtonSpace) -> &mut Vec<String> {
        let t = match space {
            ButtonSpace::Standard => &mut self.buttons,
            ButtonSpace::Raw => &mut self.raw_buttons,
        };
        t.resize(space.count(), String::new());
        t
    }

    /// The PSX button physical button `index` in `space` drives.
    pub fn button_for(&self, space: ButtonSpace, index: usize) -> Option<PadButton> {
        PadButton::from_name(self.table(space).get(index)?)
    }

    /// The physical buttons in `space` bound to `button`, lowest first.
    pub fn indices_for(&self, space: ButtonSpace, button: PadButton) -> Vec<usize> {
        self.table(space)
            .iter()
            .enumerate()
            .filter(|(_, b)| PadButton::from_name(b) == Some(button))
            .map(|(i, _)| i)
            .collect()
    }

    /// What a prompt names for `button` on a pad of `glyphs` in `space`: the
    /// label of the lowest physical button bound to it, or `None`.
    pub fn label_for(
        &self,
        space: ButtonSpace,
        button: PadButton,
        glyphs: GlyphSet,
    ) -> Option<String> {
        let i = *self.indices_for(space, button).first()?;
        Some(glyphs.label(space, i))
    }

    /// Put `button` on physical button `index` in `space`. Every other slot
    /// `button` held is cleared; a button `index` held before gets
    /// `button`'s lowest old slot when that leaves it with none. Returns that
    /// handed-on slot. Out of range does nothing.
    pub fn bind(&mut self, space: ButtonSpace, index: usize, button: PadButton) -> Option<usize> {
        if index >= space.count() {
            return None;
        }
        let old = self.indices_for(space, button);
        self.raw_edited |= space == ButtonSpace::Raw;
        let table = self.table_mut(space);
        let displaced = PadButton::from_name(&table[index]).filter(|b| *b != button);
        for &i in &old {
            table[i].clear();
        }
        table[index] = button.name().to_string();
        let handed = old.iter().copied().find(|&i| i != index);
        if let (Some(other), Some(slot)) = (displaced, handed)
            && !table.iter().any(|b| PadButton::from_name(b) == Some(other))
        {
            table[slot] = other.name().to_string();
            return Some(slot);
        }
        None
    }

    /// Fold one standard-mapping poll: `buttons` is `(standard index, value)`
    /// for every button of every connected controller, `sticks` each
    /// controller's left stick (`y` down-positive), `dead_zone` the stick's.
    pub fn fold(
        &self,
        buttons: impl IntoIterator<Item = (usize, f32)>,
        sticks: impl IntoIterator<Item = (f32, f32)>,
        dead_zone: f32,
    ) -> u16 {
        let mut mask = 0;
        for (index, value) in buttons {
            if value > BUTTON_PRESS_THRESHOLD
                && let Some(button) = self.button_for(ButtonSpace::Standard, index)
            {
                mask |= button.mask();
            }
        }
        if self.stick_dpad {
            for (x, y) in sticks {
                mask |= stick_dpad_with(x, y, dead_zone);
            }
        }
        mask
    }

    /// Fold what one controller holds, buttons of either space, and its left
    /// stick (`y` down-positive).
    pub fn fold_held(
        &self,
        held: impl IntoIterator<Item = (ButtonSpace, usize)>,
        stick: (f32, f32),
        dead_zone: f32,
    ) -> u16 {
        let word = (held.into_iter())
            .filter_map(|(space, i)| self.button_for(space, i))
            .fold(0, |w, b| w | b.mask());
        word | self.fold([], [stick], dead_zone)
    }
}

/// Auto-repeat for a held controller move on a host-drawn list (the
/// launcher, the native window's `F12` panel), at the pace a held arrow key
/// repeats there: the first repeat [`NAV_REPEAT_DELAY_MS`] after the press,
/// then one every [`NAV_REPEAT_PERIOD_MS`]. The game's own menus need none:
/// their auto-repeat is retail's pump over the held word, which a controller
/// feeds as a key does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NavRepeat {
    held: u16,
    since_ms: Option<u64>,
    last_ms: Option<u64>,
}

/// The four d-pad bits, the moves a list repeats.
pub const DPAD_MOVES: u16 = PadButton::Up as u16
    | PadButton::Down as u16
    | PadButton::Left as u16
    | PadButton::Right as u16;

/// [`NavRepeat`]'s delay before the first repeat.
pub const NAV_REPEAT_DELAY_MS: u64 = 400;
/// [`NavRepeat`]'s period between repeats.
pub const NAV_REPEAT_PERIOD_MS: u64 = 80;

impl NavRepeat {
    /// The bits of `held & moves` to act on again at `now_ms` (any
    /// monotonic millisecond clock). A change to the held moves restarts the
    /// delay; the press itself is the caller's edge, not a repeat.
    pub fn step(&mut self, held: u16, moves: u16, now_ms: u64) -> u16 {
        let held = held & moves;
        if held != self.held {
            self.held = held;
            self.since_ms = Some(now_ms);
            self.last_ms = None;
            return 0;
        }
        let Some(since) = self.since_ms.filter(|_| held != 0) else {
            return 0;
        };
        let due = match self.last_ms {
            None => now_ms.saturating_sub(since) >= NAV_REPEAT_DELAY_MS,
            Some(last) => now_ms.saturating_sub(last) >= NAV_REPEAT_PERIOD_MS,
        };
        if due {
            self.last_ms = Some(now_ms);
            held
        } else {
            0
        }
    }
}

/// What one poll of the controllers changed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GamepadEdges {
    /// Every PSX bit some controller holds now.
    pub held: u16,
    /// Bits held now and not at the last poll (press edges).
    pub pressed: u16,
    /// Bits held at the last poll and not now.
    pub released: u16,
}

/// Edge tracker over the folded controller word, one per host.
///
/// Both hosts poll once per display frame. [`Self::reset`] is the focus-loss
/// rule both share: a host that drops its held keys on blur forgets the pad
/// too, so a button still held re-enters as a fresh press, not a stuck one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StandardGamepad {
    held: u16,
}

impl StandardGamepad {
    /// Fold one poll's raw state into a PSX word: `buttons` is
    /// `(standard index, value)` for every button of every connected
    /// controller, `sticks` each controller's left stick (`y` down-positive).
    pub fn fold(
        buttons: impl IntoIterator<Item = (usize, f32)>,
        sticks: impl IntoIterator<Item = (f32, f32)>,
    ) -> u16 {
        let mut mask = 0;
        for (index, value) in buttons {
            if value > BUTTON_PRESS_THRESHOLD
                && let Some(button) = standard_button(index)
            {
                mask |= button.mask();
            }
        }
        for (x, y) in sticks {
            mask |= stick_dpad(x, y);
        }
        mask
    }

    /// Adopt this poll's folded word and report what changed.
    pub fn update(&mut self, now: u16) -> GamepadEdges {
        let prev = std::mem::replace(&mut self.held, now);
        GamepadEdges {
            held: now,
            pressed: now & !prev,
            released: prev & !now,
        }
    }

    /// The word the last [`Self::update`] adopted.
    pub fn held(&self) -> u16 {
        self.held
    }

    /// Forget the held word (focus loss).
    pub fn reset(&mut self) {
        self.held = 0;
    }
}

/// The layout as JSON for the browser pages:
/// `{"buttons":["Cross",...],"stick_dead_zone":0.5,"press_threshold":0.5}`,
/// `buttons[i]` naming the PSX button standard index `i` drives (the names
/// `pad_buttons_json` keys its bits by).
pub fn layout_json() -> String {
    let names = STANDARD_BUTTONS
        .iter()
        .map(|b| format!("\"{}\"", b.name()))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"buttons\":[{names}],\"stick_dead_zone\":{STICK_DEAD_ZONE},\"press_threshold\":{BUTTON_PRESS_THRESHOLD}}}"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pad_button_has_exactly_one_standard_index() {
        let mut seen = 0u16;
        for b in STANDARD_BUTTONS {
            assert_eq!(seen & b.mask(), 0, "{} bound twice", b.name());
            seen |= b.mask();
        }
        assert_eq!(seen, 0xFFFF, "every PSX bit is reachable from a controller");
    }

    #[test]
    fn face_buttons_bind_by_position() {
        // W3C: 0 bottom, 1 right, 2 left, 3 top.
        assert_eq!(standard_button(0), Some(PadButton::Cross));
        assert_eq!(standard_button(1), Some(PadButton::Circle));
        assert_eq!(standard_button(2), Some(PadButton::Square));
        assert_eq!(standard_button(3), Some(PadButton::Triangle));
        assert_eq!(standard_button(9), Some(PadButton::Start));
        assert_eq!(standard_button(16), None, "home has no PSX twin");
    }

    #[test]
    fn stick_holds_dpad_past_dead_zone_only() {
        assert_eq!(stick_dpad(0.49, -0.49), 0);
        assert_eq!(stick_dpad(-0.5, 0.0), PadButton::Left.mask());
        assert_eq!(
            stick_dpad(0.9, 0.9),
            PadButton::Right.mask() | PadButton::Down.mask()
        );
        assert_eq!(stick_dpad(0.0, -1.0), PadButton::Up.mask());
    }

    #[test]
    fn fold_reads_values_against_the_threshold() {
        let w = StandardGamepad::fold([(0, 1.0), (6, 0.4), (7, 0.6), (16, 1.0)], [(0.0, 0.0)]);
        assert_eq!(w, PadButton::Cross.mask() | PadButton::R2.mask());
    }

    #[test]
    fn update_reports_edges_and_reset_re_arms_a_press() {
        let mut gp = StandardGamepad::default();
        let x = PadButton::Cross.mask();
        let e = gp.update(x);
        assert_eq!((e.held, e.pressed, e.released), (x, x, 0));
        let e = gp.update(x);
        assert_eq!(e.pressed, 0);
        gp.reset();
        assert_eq!(
            gp.update(x).pressed,
            x,
            "held through focus loss = fresh press"
        );
        assert_eq!(gp.update(0).released, x);
    }

    #[test]
    fn layout_json_lists_the_table_in_index_order() {
        let j = layout_json();
        assert!(j.starts_with("{\"buttons\":[\"Cross\",\"Circle\",\"Square\",\"Triangle\""));
        assert!(j.contains("\"stick_dead_zone\":0.5"));
        assert!(j.contains("\"press_threshold\":0.5"));
    }
    #[test]
    fn the_default_tables_are_the_standard_and_the_drivers_order() {
        let m = GamepadMapping::default();
        for (i, b) in STANDARD_BUTTONS.iter().enumerate() {
            assert_eq!(m.button_for(ButtonSpace::Standard, i), Some(*b));
            assert_eq!(m.button_for(ButtonSpace::Raw, i), Some(DRIVER_BUTTONS[i]));
        }
        assert_eq!(m.button_for(ButtonSpace::Standard, 16), None);
        assert_eq!(m.button_for(ButtonSpace::Raw, 23), None);
        let fold = |b: &[(usize, f32)]| m.fold(b.iter().copied(), [(0.0, 0.0)], STICK_DEAD_ZONE);
        let legacy = |b: &[(usize, f32)]| StandardGamepad::fold(b.iter().copied(), [(0.0, 0.0)]);
        for i in 0..17 {
            assert_eq!(fold(&[(i, 1.0)]), legacy(&[(i, 1.0)]), "index {i}");
        }
    }

    /// A rebind moves the PSX button, and the button it displaced takes the
    /// old slot: Cross onto the right face button hands Circle the bottom.
    #[test]
    fn bind_swaps_like_the_key_table() {
        let mut m = GamepadMapping::default();
        let handed = m.bind(ButtonSpace::Standard, 1, PadButton::Cross);
        assert_eq!(handed, Some(0));
        assert_eq!(
            m.button_for(ButtonSpace::Standard, 1),
            Some(PadButton::Cross)
        );
        assert_eq!(
            m.button_for(ButtonSpace::Standard, 0),
            Some(PadButton::Circle)
        );
        // Binding the slot a button already has changes nothing.
        let before = m.clone();
        assert_eq!(m.bind(ButtonSpace::Standard, 1, PadButton::Cross), None);
        assert_eq!(m, before);
        // An empty slot takes the button and frees its old one.
        assert_eq!(m.bind(ButtonSpace::Standard, 16, PadButton::Select), None);
        assert_eq!(m.button_for(ButtonSpace::Standard, 8), None);
        assert_eq!(
            m.indices_for(ButtonSpace::Standard, PadButton::Select),
            vec![16]
        );
        // The raw table is its own.
        assert_eq!(m.button_for(ButtonSpace::Raw, 1), Some(PadButton::Cross));
        assert_eq!(m.bind(ButtonSpace::Standard, 99, PadButton::Cross), None);
    }

    #[test]
    fn capture_names_round_trip_and_reject_key_names() {
        for i in 0..STANDARD_BUTTON_COUNT {
            let n = capture_name(ButtonSpace::Standard, i).unwrap();
            assert_eq!(parse_capture_name(n), Some((ButtonSpace::Standard, i)));
        }
        for i in 0..RAW_BUTTON_COUNT {
            let n = capture_name(ButtonSpace::Raw, i).unwrap();
            assert_eq!(parse_capture_name(n), Some((ButtonSpace::Raw, i)));
        }
        assert_eq!(capture_name(ButtonSpace::Standard, 17), None);
        for key in ["Z", "PageUp", "Pad", "Pad17", "Raw-1", "RShift", "P"] {
            assert_eq!(parse_capture_name(key), None, "{key}");
        }
        // No capture name is a key name the keyboard table could hold.
        for (key, _) in crate::input::KEY_NAME_DOM_CODES {
            assert_eq!(parse_capture_name(key), None);
        }
    }

    #[test]
    fn labels_follow_the_maker() {
        let m = GamepadMapping::default();
        let label = |g| m.label_for(ButtonSpace::Standard, PadButton::Cross, g);
        assert_eq!(label(GlyphSet::Xbox).as_deref(), Some("A"));
        assert_eq!(label(GlyphSet::PlayStation).as_deref(), Some("Cross"));
        assert_eq!(label(GlyphSet::default()).as_deref(), Some("Cross"));
        // Positional: Nintendo's bottom button is B.
        assert_eq!(label(GlyphSet::Nintendo).as_deref(), Some("B"));
        assert_eq!(
            m.label_for(ButtonSpace::Raw, PadButton::Circle, GlyphSet::Xbox)
                .as_deref(),
            Some("Btn 3")
        );
    }

    #[test]
    fn the_dead_zone_moves_the_stick_threshold() {
        let m = GamepadMapping::default();
        let at = |x, dz| m.fold([], [(x, 0.0)], dz);
        assert_eq!(at(0.3, 0.5), 0);
        assert_eq!(at(0.3, 0.25), PadButton::Right.mask());
        let off = GamepadMapping {
            stick_dpad: false,
            ..m.clone()
        };
        assert_eq!(off.fold([], [(1.0, 1.0)], 0.5), 0, "stick off");
    }

    fn hat_after(readings: &[&[f32]]) -> RawHat {
        let mut hat = RawHat::default();
        for axes in readings {
            hat.watch(axes);
        }
        hat
    }

    #[test]
    fn a_hat_on_one_axis_is_found_by_its_neutral_value() {
        // Neutral codes 8 and 15 of a hat that counts 0 to 7, 0 of one that
        // counts 1 to 8.
        for neutral in [1.2857, 3.2857, -1.2857] {
            let mut axes = [0.0; 10];
            axes[9] = neutral;
            let hat = hat_after(&[&axes]);
            assert_eq!(hat, RawHat::Pov(9), "{neutral}");
            assert_eq!(hat.dpad(&axes), 0, "neutral");
            let mut at = |v| {
                axes[9] = v;
                hat.dpad(&axes)
            };
            assert_eq!(at(-1.0), PadButton::Up.mask());
            assert_eq!(at(-1.0 + 4.0 / 7.0), PadButton::Right.mask());
            assert_eq!(at(1.0), PadButton::Up.mask() | PadButton::Left.mask());
            assert_eq!(at(0.0), 0, "between codes is no direction");
        }
        // The pad appears with Up held on it; the release shows the hat.
        let (mut held, mut free) = ([0.0; 10], [0.0; 10]);
        (held[9], free[9]) = (-1.0, 1.2857);
        assert_eq!(hat_after(&[&held, &free]), RawHat::Pov(9));
    }

    #[test]
    fn a_hat_on_two_axes_only_ever_stands_at_the_ends_or_the_middle() {
        // Linux: sticks, triggers, then ABS_HAT0X / Y.
        let rest = [0.0, 0.0, -1.0, 0.0, 0.0, -1.0, 0.0, 0.0];
        let down = [0.0, 0.0, -1.0, 0.0, 0.0, -1.0, 0.0, 1.0];
        assert_eq!(hat_after(&[&rest]), RawHat::Pair(6, 7));
        assert_eq!(hat_after(&[&down]), RawHat::None);
        assert_eq!(hat_after(&[&down, &rest, &down]), RawHat::Pair(6, 7));
        assert_eq!(RawHat::Pair(6, 7).dpad(&down), PadButton::Down.mask());
        // Two sticks and two triggers: resting at -1, or given as 0 until
        // they first move.
        let triggers = [0.0, 0.0, 0.0, 0.0, -1.0, -1.0];
        assert_eq!(hat_after(&[&triggers]), RawHat::None);
        let moved = [0.0, 0.0, 0.0, 0.0, 0.0, -0.4];
        assert_eq!(hat_after(&[&[0.0; 6], &moved, &triggers]), RawHat::Absent);
        assert_eq!(hat_after(&[&[0.0; 4]]), RawHat::None);
    }

    #[test]
    fn an_unnamed_pads_order_is_guessed_from_its_button_count() {
        let mut m = GamepadMapping::default();
        let mut at = |n, i| {
            m.adopt_raw_guess(n);
            m.button_for(ButtonSpace::Raw, i)
        };
        for n in [8, 10, 12, 13, 14] {
            assert_eq!(at(n, 0), Some(PadButton::Square), "{n}");
            assert_eq!(at(n, 9), Some(PadButton::Start), "{n}");
        }
        assert_eq!(at(11, 0), Some(PadButton::Cross));
        assert_eq!(at(11, 7), Some(PadButton::Start));
        assert_eq!(at(11, 8), None, "Guide");
        assert_eq!(at(15, 3), Some(PadButton::Square));
        assert_eq!(at(16, 11), Some(PadButton::Start));
    }

    /// A rebind is kept whatever pad comes next, one that ends on a default
    /// order too; a table stored before the flag existed is told by its
    /// contents.
    #[test]
    fn a_rebound_raw_table_is_never_guessed_over() {
        let mut m = GamepadMapping::default();
        m.bind(ButtonSpace::Raw, 0, PadButton::Cross);
        m.bind(ButtonSpace::Raw, 1, PadButton::Circle);
        assert_eq!(m.raw_buttons, table_of(&STANDARD_BUTTONS, RAW_BUTTON_COUNT));
        let kept = m.clone();
        m.adopt_raw_guess(11);
        m.adopt_driver_order();
        assert_eq!(m, kept);
        let text = toml::to_string(&m).unwrap();
        assert_eq!(toml::from_str::<GamepadMapping>(&text).unwrap(), kept);
        // As an older page stored its untouched default, and a rebind.
        m.raw_edited = false;
        m.adopt_raw_guess(0);
        assert_eq!(m, GamepadMapping::default());
        m.raw_buttons[4] = "Start".into();
        let old = m.clone();
        m.adopt_raw_guess(11);
        assert_eq!(m, old);
    }

    #[test]
    fn what_a_pad_holds_folds_through_both_tables() {
        let mut m = GamepadMapping::default();
        let held = [(ButtonSpace::Raw, 2), (ButtonSpace::Standard, 14)];
        let left = PadButton::Left.mask();
        let w = m.fold_held(held, (0.0, 0.0), 0.5);
        assert_eq!(w, PadButton::Circle.mask() | left);
        m.bind(ButtonSpace::Raw, 2, PadButton::Triangle);
        let w = m.fold_held(held, (0.0, 1.0), 0.5);
        let down = PadButton::Down.mask();
        assert_eq!(w, PadButton::Triangle.mask() | left | down);
    }

    #[test]
    fn the_table_round_trips_and_a_short_table_still_reads() {
        let mut m = GamepadMapping::default();
        m.bind(ButtonSpace::Standard, 3, PadButton::Cross);
        let toml = toml::to_string(&m).unwrap();
        let back: GamepadMapping = toml::from_str(&toml).unwrap();
        assert_eq!(back, m);
        let short: GamepadMapping = toml::from_str("buttons = [\"Circle\"]").unwrap();
        assert_eq!(
            short.button_for(ButtonSpace::Standard, 0),
            Some(PadButton::Circle)
        );
        assert_eq!(short.button_for(ButtonSpace::Standard, 5), None);
        assert!(short.stick_dpad, "absent keys take their default");
        let mut short = short;
        short.bind(ButtonSpace::Standard, 10, PadButton::L3);
        assert_eq!(short.buttons.len(), STANDARD_BUTTON_COUNT);
    }

    #[test]
    fn a_held_move_repeats_after_the_delay() {
        let mut r = NavRepeat::default();
        let down = PadButton::Down.mask();
        let moves = down | PadButton::Up.mask();
        let held = down | PadButton::Cross.mask();
        assert_eq!(r.step(held, moves, 0), 0, "the press is the caller's edge");
        assert_eq!(r.step(held, moves, 399), 0);
        assert_eq!(r.step(held, moves, 400), down);
        assert_eq!(r.step(held, moves, 440), 0);
        assert_eq!(r.step(held, moves, 480), down);
        assert_eq!(r.step(PadButton::Cross.mask(), moves, 500), 0, "let go");
        assert_eq!(
            r.step(PadButton::Cross.mask(), moves, 5000),
            0,
            "Cross is no move"
        );
    }
}
