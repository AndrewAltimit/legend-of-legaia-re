//! The Legaia look of the desktop programs: one palette, in a dark and a
//! light variant, and the spacing values, shared by `legaia-explorer`, the
//! game's launcher (`legaia-engine` with no subcommand) and the play
//! window's own chrome (the key hint, the toggle notices, the `F12` panel).
//!
//! Both palettes are the project site's (the custom properties of
//! `site/css/styles.css`): its blue-grey surfaces, its blue for the accent
//! and the primary button, its green and amber. A test reads the stylesheet
//! and holds the shared colours to it. The gold of the game's title lettering
//! is kept for the one thing the site leaves to the browser: the ring round
//! the control with keyboard focus.
//!
//! [`game_exit`] is the wording the launcher and Explorer share for a game
//! that stopped with an error.
//!
//! [`crash_report`] is the file a crash of any of them leaves.
//!
//! [`disc_text`] is the wording they share for a disc image that was cut
//! short.
//!
//! [`io_text`] puts what the system says about a failed read or write into a
//! player's words.
//!
//! [`resolve_dark`] picks a palette for a program with a theme setting: the
//! player's choice, else the desktop's preference.
//!
//! [`icons`] carries the two programs' icons (`icons/`, drawn by
//! `icons/make_icons.py`), and [`win_icon`] embeds one into a Windows
//! executable from a build script. [`release_layout`] is where the release
//! archive puts the engine, for the two programs that start it.
//! [`placement`] is where each program's window reopens: where it last
//! closed, when that is still on a connected monitor.
//! [`drop_backend`] is the windowing backend the launcher and Explorer open
//! on so a dropped file reaches them. [`settings_file`] is how both treat
//! their own settings file: a broken one is set aside, never overwritten,
//! and every write lands whole. [`folder_list`] is the folder listing
//! behind the in-app file finders a controller can work (the launcher's and
//! Explorer's), where the desktop's file dialog wants a mouse.
//! [`startup_guard`] starts a program over when its X11 event loop's
//! creation dies in libXi (the launcher, the play window, Explorer and the
//! asset viewer all create theirs under it).
//! [`portable`] is the `portable.txt` rule: where every program keeps its
//! files when the player asks for them in the program folder.
//!
//! No dependencies but `libc` (the guard, on X11 desktops): each consumer converts a [`Rgb`] into its toolkit's
//! colour (`egui::Color32::from_rgb`, a `[f32; 4]` for the launcher's
//! software canvas and the play window's text layer).

#![no_std]

// `game_exit` speaks in exit statuses and owned strings.
extern crate std;

pub mod crash_report;
pub mod disc_text;
pub mod drop_backend;
pub mod folder_list;
pub mod game_exit;
pub mod icons;
pub mod io_text;
pub mod placement;
pub mod portable;
pub mod release_layout;
pub mod settings_file;
pub mod startup_guard;
pub mod win_icon;

/// An sRGB colour, 8 bits per channel, opaque.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// Normalised `[r, g, b, 1.0]`, still sRGB-encoded (what a colour
    /// multiplied into an sRGB texture expects).
    pub const fn to_f32(self) -> [f32; 4] {
        [
            self.0 as f32 / 255.0,
            self.1 as f32 / 255.0,
            self.2 as f32 / 255.0,
            1.0,
        ]
    }

    /// WCAG relative luminance, `0..=1`.
    pub fn luminance(self) -> f32 {
        fn lin(c: u8) -> f32 {
            let c = c as f32 / 255.0;
            if c <= 0.039_28 {
                c / 12.92
            } else {
                // (c + 0.055) / 1.055 raised to 2.4, without `std`'s `powf`.
                pow_2_4((c + 0.055) / 1.055)
            }
        }
        0.2126 * lin(self.0) + 0.7152 * lin(self.1) + 0.0722 * lin(self.2)
    }

    /// WCAG contrast ratio against `other`, `1..=21`.
    pub fn contrast(self, other: Rgb) -> f32 {
        let (a, b) = (self.luminance(), other.luminance());
        let (hi, lo) = if a > b { (a, b) } else { (b, a) };
        (hi + 0.05) / (lo + 0.05)
    }
}

/// `x^2.4` for `x` in `0..=1`: `x^2 * x^0.4`, the fractional power by a few
/// Newton steps on `y^5 = x^2`.
fn pow_2_4(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let target = x * x;
    let mut y = x;
    for _ in 0..30 {
        let y4 = y * y * y * y;
        y -= (y4 * y - target) / (5.0 * y4);
    }
    x * x * y
}

/// Every colour role the desktop programs draw with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// The deepest surface: the launcher's body, Explorer's text fields and
    /// viewports.
    pub ground: Rgb,
    /// The backdrop behind a preview (Explorer's 3D view): a mid tone, so a
    /// mesh the disc bakes near black and a bright one both stand off it.
    pub stage: Rgb,
    /// Panels and bands (Explorer's side and top panels, the launcher's
    /// header band).
    pub band: Rgb,
    /// Cards and windows over a band.
    pub card: Rgb,
    /// The alternate row of a striped grid.
    pub stripe: Rgb,
    /// A button at rest.
    pub raised: Rgb,
    /// A button under the pointer or keyboard focus.
    pub hover: Rgb,
    /// The band under a list row with keyboard (or controller) focus: the
    /// launcher's option list and the play window's `F12` pages. Every value
    /// ink a row draws holds the WCAG AA 4.5:1 on it, so the row a player is
    /// reading is never the one that reads worst; a faint (inactive) row's
    /// text keeps at least 3:1.
    pub focus_fill: Rgb,
    /// A button held down.
    pub pressed: Rgb,
    /// An open combo box or menu button.
    pub open: Rgb,
    /// Separators.
    pub rule: Rgb,
    /// The edge of a control at rest (a check box, a text field, a light
    /// theme's button): at least 3:1 against every surface, the WCAG floor
    /// for a control's boundary.
    pub outline: Rgb,
    /// Body text.
    pub ink: Rgb,
    /// Secondary text.
    pub ink_dim: Rgb,
    /// Hints and disabled text: still text a player reads (the key
    /// reminder, a drop hint, a folder line), so it holds the WCAG AA 4.5:1
    /// on every surface text sits on, and stays visibly dimmer than
    /// [`Self::ink_dim`].
    pub ink_faint: Rgb,
    /// The site's blue: headings, links, the selection outline.
    pub accent: Rgb,
    /// The primary button's fill.
    pub accent_fill: Rgb,
    /// The primary button's fill under focus.
    pub accent_fill_focus: Rgb,
    /// Text on an accent fill.
    pub on_accent: Rgb,
    /// A selected row's fill.
    pub selection: Rgb,
    /// A selected row's outline, and its text in Explorer.
    pub selection_stroke: Rgb,
    /// The outline of a widget under the pointer.
    pub hover_stroke: Rgb,
    /// The ring round the control that has keyboard (or controller) focus:
    /// gold, a hue no fill uses, so a focused control never reads as the
    /// selected one beside it (which is blue), at least 3:1 against every
    /// surface it sits on.
    pub focus: Rgb,
    /// Success lines.
    pub good: Rgb,
    /// Warnings.
    pub warn: Rgb,
    /// Errors (a failed open, a failed export).
    pub error: Rgb,
    /// Key names and informational lines.
    pub info: Rgb,
}

/// The dark palette: the site's default theme.
pub const DARK: Palette = Palette {
    ground: Rgb(15, 17, 21),
    stage: Rgb(58, 65, 80),
    band: Rgb(20, 23, 29),
    card: Rgb(26, 30, 38),
    stripe: Rgb(26, 30, 38),
    raised: Rgb(32, 37, 47),
    hover: Rgb(44, 52, 68),
    focus_fill: Rgb(40, 48, 63),
    pressed: Rgb(31, 58, 110),
    open: Rgb(44, 52, 68),
    rule: Rgb(51, 58, 72),
    outline: Rgb(111, 120, 138),
    ink: Rgb(232, 235, 241),
    ink_dim: Rgb(169, 177, 192),
    ink_faint: Rgb(128, 137, 153),
    accent: Rgb(107, 163, 255),
    accent_fill: Rgb(47, 111, 230),
    accent_fill_focus: Rgb(42, 102, 214),
    on_accent: Rgb(255, 255, 255),
    selection: Rgb(31, 68, 136),
    selection_stroke: Rgb(169, 200, 255),
    hover_stroke: Rgb(143, 184, 255),
    focus: Rgb(255, 209, 92),
    good: Rgb(70, 201, 141),
    warn: Rgb(217, 168, 98),
    error: Rgb(232, 138, 140),
    info: Rgb(143, 211, 232),
};

/// The light palette: the site's light theme.
pub const LIGHT: Palette = Palette {
    ground: Rgb(246, 247, 249),
    stage: Rgb(195, 202, 214),
    band: Rgb(255, 255, 255),
    card: Rgb(255, 255, 255),
    stripe: Rgb(238, 242, 248),
    raised: Rgb(230, 234, 241),
    hover: Rgb(216, 223, 234),
    focus_fill: Rgb(226, 233, 245),
    pressed: Rgb(188, 208, 245),
    open: Rgb(221, 227, 236),
    rule: Rgb(201, 208, 219),
    outline: Rgb(124, 133, 149),
    ink: Rgb(16, 21, 28),
    ink_dim: Rgb(75, 85, 99),
    ink_faint: Rgb(98, 108, 123),
    accent: Rgb(29, 91, 204),
    accent_fill: Rgb(34, 100, 220),
    accent_fill_focus: Rgb(29, 91, 204),
    on_accent: Rgb(255, 255, 255),
    selection: Rgb(207, 223, 251),
    selection_stroke: Rgb(29, 91, 204),
    hover_stroke: Rgb(91, 139, 224),
    focus: Rgb(154, 74, 0),
    good: Rgb(23, 118, 75),
    warn: Rgb(143, 91, 0),
    error: Rgb(173, 54, 54),
    info: Rgb(15, 100, 120),
};

/// The palette for a dark or a light surface.
pub const fn palette(dark: bool) -> &'static Palette {
    if dark { &DARK } else { &LIGHT }
}

/// Spacing, in logical points (egui) or stage pixels (the launcher and the
/// play window, whose stages are scaled up whole).
pub mod spacing {
    /// Inside a button: horizontal, vertical.
    pub const BUTTON_PADDING: [f32; 2] = [8.0, 3.0];
    /// Between neighbouring widgets: horizontal, vertical.
    pub const ITEM_SPACING: [f32; 2] = [8.0, 5.0];
    /// Between a section's heading and its body, and between sections.
    pub const SECTION_GAP: f32 = 6.0;
    /// The play window's chrome: the inset of its bottom-left lines from the
    /// stage edge, and the gap between stacked lines (stage pixels).
    pub const CHROME_INSET: i32 = 6;
    pub const CHROME_LINE_GAP: i32 = 4;
    /// The smallest text a toolkit program sets, in logical points: the
    /// size of a hint line (a key reminder under a dialog, the orbit hint on
    /// a 3D view). egui's own small style is 9 pt, which next to its 12.5 pt
    /// body reads as fine print a player has to lean in for.
    pub const SMALL_TEXT: f32 = 11.0;
}

/// A colour by what it is for, so a surface drawn in either palette names
/// the role and resolves it at draw time ([`Palette::get`]). The launcher's
/// software canvas and the play window's chrome draw by role; Explorer maps
/// the same palette onto egui.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Ground,
    Band,
    Card,
    Raised,
    Hover,
    FocusFill,
    Rule,
    Ink,
    InkDim,
    InkFaint,
    Accent,
    AccentFill,
    AccentFillFocus,
    OnAccent,
    /// The keyboard / controller focus ring ([`Palette::focus`]).
    Focus,
    Good,
    Warn,
    Info,
}

impl Palette {
    /// The colour `role` takes in this palette.
    pub const fn get(&self, role: Role) -> Rgb {
        match role {
            Role::Ground => self.ground,
            Role::Band => self.band,
            Role::Card => self.card,
            Role::Raised => self.raised,
            Role::Hover => self.hover,
            Role::FocusFill => self.focus_fill,
            Role::Rule => self.rule,
            Role::Ink => self.ink,
            Role::InkDim => self.ink_dim,
            Role::InkFaint => self.ink_faint,
            Role::Accent => self.accent,
            Role::AccentFill => self.accent_fill,
            Role::AccentFillFocus => self.accent_fill_focus,
            Role::OnAccent => self.on_accent,
            Role::Focus => self.focus,
            Role::Good => self.good,
            Role::Warn => self.warn,
            Role::Info => self.info,
        }
    }
}

/// The play window's own chrome over the game (its `F12` panel and its
/// notice lines), in either palette: light chrome sits on a light scrim.
pub mod chrome {
    use super::{DARK, LIGHT, Palette, Rgb, Role};

    /// Headings and prompts (*Press Esc again to quit*, the key hint).
    pub const HEADING: Role = Role::Accent;
    /// Key names in the help panel, and a toggle's notice line.
    pub const KEY: Role = Role::Info;
    /// Body text of the help panel.
    pub const TEXT: Role = Role::Ink;
    /// A setting's state the original game does not have, in the help panel;
    /// the launcher draws such a value in the same green.
    pub const CHANGED: Role = Role::Good;

    /// The chrome's inks, resolved for one palette.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Inks {
        pub palette: &'static Palette,
        pub heading: [f32; 4],
        pub key: [f32; 4],
        pub text: [f32; 4],
        pub changed: [f32; 4],
        pub faint: [f32; 4],
        pub hover: [f32; 4],
        /// The band under the focused row of a panel list.
        pub focus_fill: [f32; 4],
        pub rule: [f32; 4],
        /// The plate under chrome text, RGB: the palette's ground.
        pub scrim: [f32; 3],
    }

    /// `c` on the console's 5-bit colour grid, to the nearest step. The play
    /// window tints its overlay as the PlayStation does, which cuts each
    /// channel down to that grid by itself: a blue-grey fill came out green.
    const fn on_grid(c: Rgb) -> Rgb {
        const fn step(v: u8) -> u8 {
            // One over the step, so the cut lands on it.
            let up = (v as u16 + 4) / 8 * 8 + 1;
            if up > 255 { 255 } else { up as u8 }
        }
        Rgb(step(c.0), step(c.1), step(c.2))
    }

    /// The chrome's inks on a dark or a light surface.
    pub const fn inks(dark: bool) -> Inks {
        let palette: &'static Palette = if dark { &DARK } else { &LIGHT };
        let g = on_grid(palette.ground).to_f32();
        Inks {
            palette,
            heading: palette.get(HEADING).to_f32(),
            key: palette.get(KEY).to_f32(),
            text: palette.get(TEXT).to_f32(),
            changed: palette.get(CHANGED).to_f32(),
            faint: palette.ink_faint.to_f32(),
            hover: on_grid(palette.hover).to_f32(),
            focus_fill: on_grid(palette.focus_fill).to_f32(),
            rule: palette.rule.to_f32(),
            scrim: [g[0], g[1], g[2]],
        }
    }

    /// How opaque the plate under a notice line or the key hint is. Those
    /// lines sit over the game itself, so the plate has to carry the text
    /// over the worst picture behind it: a light plate over a black screen
    /// (the title, a fade) greys far sooner than a dark plate over a bright
    /// one. At 0.7 either palette's heading ink fell under 3:1.
    pub const fn notice_scrim_alpha(dark: bool) -> f32 {
        if dark { 0.85 } else { 0.92 }
    }

    /// The role an option row's value takes, one rule for the launcher's list
    /// and the play window's settings page so a value reads the same in
    /// both: the original game's own value dim, any other value of a row the
    /// original has green (an enhancement, a fix or a tweak in effect). A row
    /// with no original counterpart (window size, time of day, volumes) reads
    /// green when `On`, dim when `Off`, and in the accent otherwise.
    pub fn option_value(value: &str, original: Option<&str>) -> Role {
        match (value, original) {
            (v, Some(o)) if v == o => Role::InkDim,
            (_, Some(_)) => CHANGED,
            ("On", None) => CHANGED,
            ("Off", None) => Role::InkDim,
            _ => Role::Accent,
        }
    }
}

/// Which palette a program with a theme setting draws in: `forced` when the
/// player chose one, else what the window system reports (`window_dark`, from
/// winit's `Window::theme`, which is unsupported on X11), else the desktop's
/// preference ([`desktop_prefers_dark`]), else dark, as the launcher has
/// always been.
pub fn resolve_dark(forced: Option<bool>, window_dark: Option<bool>) -> bool {
    forced
        .or(window_dark)
        .or_else(desktop_prefers_dark)
        .unwrap_or(true)
}

/// The desktop's light / dark preference where the window system does not
/// carry it (Linux, X11 above all): `GTK_THEME`, then GNOME's `color-scheme`,
/// then KDE's colour scheme. `None` when none says. Read once; a program
/// picks its palette up at start.
pub fn desktop_prefers_dark() -> Option<bool> {
    static CACHED: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    *CACHED.get_or_init(linux_desktop_dark)
}

fn linux_desktop_dark() -> Option<bool> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    if let Ok(t) = std::env::var("GTK_THEME") {
        let t = t.to_ascii_lowercase();
        if let Some(dark) = theme_name_dark(&t) {
            return Some(dark);
        }
    }
    let out = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "color-scheme"])
        .stderr(std::process::Stdio::null())
        .output();
    if let Ok(o) = out
        && o.status.success()
    {
        let s = std::string::String::from_utf8_lossy(&o.stdout).to_ascii_lowercase();
        if s.contains("dark") {
            return Some(true);
        }
        if s.contains("light") {
            return Some(false);
        }
        // 'default' on a desktop that also sets the older theme name.
        let name = std::process::Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "gtk-theme"])
            .stderr(std::process::Stdio::null())
            .output();
        if let Ok(n) = name {
            let n = std::string::String::from_utf8_lossy(&n.stdout).to_ascii_lowercase();
            return theme_name_dark(&n);
        }
    }
    let home = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::Path::new(&h).join(".config")))?;
    let kde = std::fs::read_to_string(home.join("kdeglobals")).ok()?;
    let line = kde.lines().find(|l| l.starts_with("ColorScheme="))?;
    theme_name_dark(&line.to_ascii_lowercase())
}

/// Whether a theme name says dark or light; `None` when it says neither.
fn theme_name_dark(name: &str) -> Option<bool> {
    if name.contains("dark") {
        Some(true)
    } else if name.contains("light") {
        Some(false)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn option_values_read_alike_in_both_lists() {
        assert_eq!(chrome::option_value("Off", Some("Off")), Role::InkDim);
        assert_eq!(chrome::option_value("On", Some("Off")), Role::Good);
        assert_eq!(chrome::option_value("On", None), Role::Good);
        assert_eq!(chrome::option_value("Off", None), Role::InkDim);
        assert_eq!(chrome::option_value("Auto", None), Role::Accent);
    }

    /// Every role an egui or canvas surface draws text or a fill under.
    fn check(p: &Palette, name: &str) {
        // The striped grid's alternate row carries the same text as a card.
        let body = [p.ground, p.band, p.card, p.stripe];
        for s in body {
            assert!(p.ink.contrast(s) >= 7.0, "{name}: ink on {s:?}");
            assert!(p.ink_dim.contrast(s) >= 4.5, "{name}: ink_dim on {s:?}");
            assert!(p.accent.contrast(s) >= 4.5, "{name}: accent on {s:?}");
            assert!(p.good.contrast(s) >= 4.5, "{name}: good on {s:?}");
            assert!(p.warn.contrast(s) >= 4.5, "{name}: warn on {s:?}");
            assert!(p.error.contrast(s) >= 4.5, "{name}: error on {s:?}");
            assert!(p.outline.contrast(s) >= 3.0, "{name}: outline on {s:?}");
            assert!(p.info.contrast(s) >= 4.5, "{name}: info on {s:?}");
            assert!(p.ink_faint.contrast(s) >= 4.5, "{name}: ink_faint on {s:?}");
            // A hint still reads as a hint: a step below the secondary ink.
            assert!(
                p.ink_dim.contrast(s) >= p.ink_faint.contrast(s) * 1.2,
                "{name}: ink_faint too close to ink_dim on {s:?}"
            );
        }
        assert!(p.ink.contrast(p.raised) >= 7.0, "{name}: button text");
        // A link or heading on a button or a striped row.
        assert!(
            p.accent.contrast(p.raised) >= 4.5,
            "{name}: accent on a button"
        );
        assert!(
            p.ink.contrast(p.hover) >= 4.5,
            "{name}: hovered button text"
        );
        assert!(
            p.ink.contrast(p.selection) >= 4.5,
            "{name}: selected row text"
        );
        assert!(
            p.selection_stroke.contrast(p.selection) >= 4.5,
            "{name}: selected tab text"
        );
        // The focused row of an option list: its label and every value ink
        // at AA, a faint row's text over the 3:1 an inactive control's text
        // is held to, and the band visibly apart from the card it crosses.
        let row = p.focus_fill;
        assert!(p.ink.contrast(row) >= 7.0, "{name}: focused row label");
        for (what, ink) in [
            ("ink_dim", p.ink_dim),
            ("accent", p.accent),
            ("good", p.good),
            ("warn", p.warn),
            ("info", p.info),
        ] {
            let r = ink.contrast(row);
            assert!(r >= 4.5, "{name}: {what} on the focused row is {r:.2}:1");
        }
        assert!(
            p.ink_faint.contrast(row) >= 3.0,
            "{name}: a faint row's text on the focus band"
        );
        assert!(
            row.contrast(p.card) >= 1.15,
            "{name}: the focus band against the card"
        );
        for f in [p.accent_fill, p.accent_fill_focus] {
            assert!(
                p.on_accent.contrast(f) >= 4.5,
                "{name}: primary button text"
            );
        }
        // The focus ring stands off every surface and every button state it
        // rings, the selected row among them: WCAG's 3:1 for a
        // control's boundary.
        for s in [
            p.ground,
            p.band,
            p.card,
            p.stripe,
            p.raised,
            p.hover,
            p.pressed,
            p.selection,
        ] {
            assert!(p.focus.contrast(s) >= 3.0, "{name}: focus ring on {s:?}");
        }
        // ... and is not the blue of a selection or the pointer's outline.
        for other in [p.selection_stroke, p.hover_stroke, p.accent] {
            assert_ne!(p.focus, other, "{name}: focus ring looks selected");
        }
    }

    #[test]
    fn both_palettes_meet_text_contrast() {
        check(&DARK, "dark");
        check(&LIGHT, "light");
    }

    #[test]
    fn the_player_choice_outranks_the_window_and_the_desktop() {
        assert!(!resolve_dark(Some(false), Some(true)));
        assert!(resolve_dark(Some(true), Some(false)));
        assert!(!resolve_dark(None, Some(false)));
        assert_eq!(theme_name_dark("adwaita:dark"), Some(true));
        assert_eq!(theme_name_dark("breezelight"), Some(false));
        assert_eq!(theme_name_dark("'default'"), None);
    }

    /// `top` at `alpha` over `under`, blended in sRGB as the play window's
    /// chrome is.
    fn over(top: Rgb, under: Rgb, alpha: f32) -> Rgb {
        let mix = |t: u8, u: u8| (t as f32 * alpha + u as f32 * (1.0 - alpha)).round() as u8;
        Rgb(
            mix(top.0, under.0),
            mix(top.1, under.1),
            mix(top.2, under.2),
        )
    }

    #[test]
    fn notice_lines_read_over_the_worst_picture_behind_them() {
        // A dark plate is weakest over white, a light one over black.
        for (dark, palette, behind) in [
            (true, &DARK, Rgb(255, 255, 255)),
            (false, &LIGHT, Rgb(0, 0, 0)),
        ] {
            let plate = over(palette.ground, behind, chrome::notice_scrim_alpha(dark));
            for role in [chrome::HEADING, chrome::KEY] {
                let ratio = palette.get(role).contrast(plate);
                assert!(
                    ratio >= 4.5,
                    "{role:?} on the {} notice plate: {ratio:.2}:1",
                    if dark { "dark" } else { "light" }
                );
            }
        }
        // A thinner light plate is the defect this holds
        // off: the heading ink under 3:1 over a black screen.
        let weak = over(LIGHT.ground, Rgb(0, 0, 0), 0.7);
        assert!(LIGHT.get(chrome::HEADING).contrast(weak) < 3.0);
    }

    #[test]
    fn chrome_inks_follow_the_palette() {
        let (d, l) = (chrome::inks(true), chrome::inks(false));
        assert_eq!(d.text, DARK.ink.to_f32());
        assert_eq!(l.text, LIGHT.ink.to_f32());
        assert!(d.scrim[0] < 0.2 && l.scrim[0] > 0.9);
        // Cut to 5 bits a channel, the plate keeps the palette's cast: no
        // greener than it is blue or red.
        let cut = |v: f32| (v * 255.0) as u8 >> 3;
        for i in [d, l] {
            let [r, g, b] = i.scrim.map(cut);
            assert!(g <= r && g <= b, "{:?}", i.scrim);
        }
    }

    #[test]
    fn contrast_matches_the_wcag_reference_points() {
        let black = Rgb(0, 0, 0);
        let white = Rgb(255, 255, 255);
        assert!((black.contrast(white) - 21.0).abs() < 0.05);
        assert!((white.contrast(white) - 1.0).abs() < 1e-4);
        // #777 on white is the textbook 4.48.
        assert!((Rgb(0x77, 0x77, 0x77).contrast(white) - 4.48).abs() < 0.02);
    }

    /// The programs and the site are one product: a colour both have is one
    /// colour. The rest (the ring, the pressed tones, the brighter secondary
    /// text a small bitmap font wants) is this crate's own.
    #[test]
    fn the_shared_colours_are_the_sites() {
        let css = include_str!("../../../site/css/styles.css");
        let theme = |opens: &str| {
            let at = css.find(opens).unwrap_or_else(|| panic!("no {opens}"));
            &css[at..at + css[at..].find("\n}").unwrap()]
        };
        let token = |block: &str, name: &str| {
            let line = block
                .lines()
                .find_map(|l| l.trim().strip_prefix(name)?.strip_prefix(':'))
                .unwrap_or_else(|| panic!("no {name}"));
            let hex = line.trim().strip_prefix('#').unwrap();
            let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap();
            Rgb(byte(0), byte(2), byte(4))
        };
        let (dark, light) = (theme("\n:root {"), theme("\n:root[data-theme=\"light\"] {"));
        for (block, name, ours) in [
            (dark, "--bg", DARK.ground),
            (dark, "--bg-raised", DARK.band),
            (dark, "--bg-card", DARK.card),
            (dark, "--bg-card-hi", DARK.raised),
            (dark, "--border-hi", DARK.rule),
            (dark, "--text-bright", DARK.ink),
            (dark, "--text-dim", DARK.ink_faint),
            (dark, "--accent", DARK.accent),
            (dark, "--acc-fill", DARK.accent_fill),
            (dark, "--ok", DARK.good),
            (dark, "--warn", DARK.warn),
            (light, "--bg", LIGHT.ground),
            (light, "--bg-raised", LIGHT.band),
            (light, "--bg-card", LIGHT.card),
            (light, "--text-bright", LIGHT.ink),
            (light, "--text-dim", LIGHT.ink_faint),
            (light, "--accent", LIGHT.accent),
            (light, "--acc-fill", LIGHT.accent_fill),
            (light, "--ok", LIGHT.good),
            (light, "--warn", LIGHT.warn),
            (light, "--trap", LIGHT.error),
        ] {
            assert_eq!(token(block, name), ours, "{name}");
        }
        assert_eq!(palette(true), &DARK);
        assert_eq!(palette(false), &LIGHT);
    }
}
