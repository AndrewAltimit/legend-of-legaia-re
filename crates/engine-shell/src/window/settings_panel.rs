//! The in-game settings page: the window's `F12` panel, also `Select` +
//! `Start` for a controller, which no toggle key reaches.
//!
//! It lists the launcher's rows the game itself reads ([`settings_rows()`]),
//! with the launcher's words and the same green for a value the original
//! game does not have, and writes the same `legaia-options.toml`, so a change
//! made in either place is the one the other shows. Up / Down pick a row,
//! Left / Right change it, Cross steps it; `L2` / `R2` (or `Page Up` /
//! `Page Down`) jump a section; `L1` / `R1` (or `Shift+Tab` / `Tab`) turn to
//! the page before or after, Circle, Start, `F12` or `Esc` close the panel,
//! and the list's last row, *All options back to default*, puts every row
//! on its first-start value on a second press ([`SettingsReset`]),
//! and the mouse works it too (`window::panel_mouse`). The game holds
//! still under the panel, except in a multiplayer session, whose peers would
//! stall: there `F12` shows the key list alone and takes no pad input. The
//! pages run Settings, Cheats (`window::cheats_panel`), Scenes
//! (`window::scenes_panel`), Tools (`window::tools_panel`), then the key list.
//!
//! The browser play page's twin is its own option panels, shown in a sheet
//! over the picture on `?` or the same chord (`site/js/play-settings-panel.js`).

use super::*;
use crate::launcher::{LauncherSettings, OptionRow};
use legaia_app_theme::chrome;
use legaia_engine_system::input::PadButton;

/// The rows on the page, in the launcher's order: every launcher row the
/// game can take between two frames. That is the *Look and feel* preset
/// first, as on the launcher, so the original game is one step from the
/// panel's opening row ([`PlayWindowApp::edit_preset`]); every game option
/// but the window size; and every launch switch: the PlayStation pixel look,
/// the shared world switch set (entry pulse, action movement, smarter
/// monsters, the saved-chain Arts list, the gameplay tweaks and the battle
/// tuning) and *No enhancements*, as the play page's boxes take them
/// live ([`LIVE_SWITCH_ROWS`]).
pub(super) const SETTINGS_ROWS_DESKTOP: [OptionRow; 71] = [
    OptionRow::Preset,
    OptionRow::Picture,
    OptionRow::Fullscreen,
    OptionRow::WholeStepScale,
    OptionRow::Aspect,
    OptionRow::RenderScale,
    OptionRow::AutoQuality,
    OptionRow::LowLatency,
    OptionRow::FrameLimit,
    OptionRow::UiLayout,
    OptionRow::UiLayoutFile,
    OptionRow::PillarboxCutscenes,
    OptionRow::Theme,
    OptionRow::PsxRender,
    OptionRow::TextureFilter,
    OptionRow::TemporalAa,
    OptionRow::TemporalAaQuality,
    OptionRow::SpatialAa,
    OptionRow::Sharpen,
    OptionRow::ColorGrade,
    OptionRow::DisplayFilter,
    OptionRow::EnhancedLighting,
    OptionRow::TimeOfDay,
    OptionRow::LampShadows,
    OptionRow::Bloom,
    OptionRow::AmbientOcclusion,
    OptionRow::GroundFog,
    OptionRow::CameraDistance,
    OptionRow::SeeThroughWalls,
    OptionRow::SmoothMotion,
    OptionRow::ScriptWalk,
    OptionRow::EntryPulse,
    OptionRow::PreciseMovement,
    OptionRow::ActionMovement,
    OptionRow::InstantControls,
    OptionRow::SkipLoadPauses,
    OptionRow::CastSpeed,
    OptionRow::SmartMonsters,
    OptionRow::ArtsSavedList,
    OptionRow::HealNumerals,
    OptionRow::ReduceFlashing,
    OptionRow::PauseOnFocusLoss,
    OptionRow::StickDeadZone,
    OptionRow::ButtonPictures,
    OptionRow::ShinySeru,
    OptionRow::FleeExp,
    OptionRow::BonusDrop,
    OptionRow::SaveAnywhere,
    OptionRow::FortressFix,
    OptionRow::TetsuSparFix,
    OptionRow::EnemyItemCursorFix,
    OptionRow::JewelFix,
    OptionRow::HpReadoutGuard,
    OptionRow::StoneScaleFix,
    OptionRow::BioCastleApproach,
    OptionRow::ExpRate,
    OptionRow::GoldRate,
    OptionRow::EnemyStats,
    OptionRow::EnemyAttacks,
    OptionRow::SpiritAp,
    OptionRow::DamageAp,
    OptionRow::SeruCatchRate,
    OptionRow::MasterVolume,
    OptionRow::Mute,
    OptionRow::MusicVolume,
    OptionRow::SfxVolume,
    OptionRow::MonoDownmix,
    OptionRow::RetailTileCrop,
    OptionRow::RetailObjectWindow,
    OptionRow::PalClock,
    OptionRow::Retail,
];

/// The rows of this host: [`SETTINGS_ROWS_DESKTOP`], or that list as a phone
/// or handheld lists it (`launcher::mobile_rows`: the touch rows in, the
/// window rows out); the PAL speed row only while the session's disc is a
/// PAL one (`launcher::row_listed`).
pub(super) fn settings_rows() -> &'static [OptionRow] {
    type Rows = std::sync::OnceLock<Vec<OptionRow>>;
    static LISTS: [Rows; 4] = [const { Rows::new() }; 4];
    let mobile = crate::platform::get().is_some();
    let pal = crate::launcher::pal_disc();
    LISTS[usize::from(mobile) * 2 + usize::from(pal)].get_or_init(|| {
        let mut rows: Vec<OptionRow> = SETTINGS_ROWS_DESKTOP
            .iter()
            .copied()
            .filter(|r| !mobile || !matches!(r, OptionRow::Fullscreen | OptionRow::UiLayoutFile))
            .filter(|r| pal || *r != OptionRow::PalClock)
            .collect();
        if mobile {
            let at = rows
                .iter()
                .position(|r| group_of(*r) == "Window")
                .unwrap_or(rows.len());
            rows.splice(at..at, crate::launcher::TOUCH_ROWS);
        }
        rows
    })
}

/// The Settings page's rows with its closing *All options back to default*
/// row: the cursor's range, where [`settings_rows()`] is the option rows'.
pub(super) fn settings_len() -> usize {
    settings_rows().len() + 1
}

/// The closing row's label, and the label while it waits for the second
/// press - the launcher's two (`launcher_window::OPT_RESET_LABEL`).
const RESET_LABEL: &str = "All options back to default";
const RESET_ARMED: &str = "Press again: every option to default";
/// The closing row's help.
const RESET_HELP: &str = "Put every setting on this page back on its first-start value, as \
     the launcher's row of the same name does. Keys, saves and the disc stay. Enter asks once \
     more first.";

/// The Settings page's *All options back to default* row: a first press
/// arms it, a second resets, and any other press takes the arming back.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::window) enum SettingsReset {
    #[default]
    Idle,
    Armed,
    /// Done: how many rows moved back.
    Done(usize),
}

/// The launch switches the page changes live. Each is remembered in the
/// launcher's settings file, where its row there reads it back.
#[cfg(test)]
pub(super) const LIVE_SWITCH_ROWS: [OptionRow; 28] = [
    OptionRow::PsxRender,
    OptionRow::EntryPulse,
    OptionRow::SmoothMotion,
    OptionRow::SkipLoadPauses,
    OptionRow::InstantControls,
    OptionRow::HealNumerals,
    OptionRow::ActionMovement,
    OptionRow::SmartMonsters,
    OptionRow::ArtsSavedList,
    OptionRow::ShinySeru,
    OptionRow::FleeExp,
    OptionRow::BonusDrop,
    OptionRow::SaveAnywhere,
    OptionRow::FortressFix,
    OptionRow::TetsuSparFix,
    OptionRow::EnemyItemCursorFix,
    OptionRow::JewelFix,
    OptionRow::HpReadoutGuard,
    OptionRow::StoneScaleFix,
    OptionRow::BioCastleApproach,
    OptionRow::ExpRate,
    OptionRow::GoldRate,
    OptionRow::EnemyStats,
    OptionRow::EnemyAttacks,
    OptionRow::SpiritAp,
    OptionRow::DamageAp,
    OptionRow::SeruCatchRate,
    OptionRow::Retail,
];

pub(super) use crate::launcher::group_of;

/// How many rows a list page's plate shows at once; the list scrolls under
/// it. Fourteen at the [`ROW_H`] pitch leave the tallest plate (Settings,
/// Scenes) a stage margin under its controls line: at fifteen the plate ran
/// to the stage's last row and its controls line sat on the window's edge.
pub(super) const SHOWN_ROWS: usize = 14;
/// The rows the Settings page shows: two fewer than [`SHOWN_ROWS`], so its
/// plate - as tall as the Scenes plate - holds a four-line help *and* the
/// controls line. Most rows' help runs to three lines, and a faint row adds
/// the reason it is faint after it, as the launcher's help box does; with
/// a shorter budget the reason fell off the end, or the last line took the
/// controls line's place.
pub(super) const SETTINGS_SHOWN: usize = SHOWN_ROWS - 2;
/// The stage rows a list plate leaves free under it, at the least.
#[cfg(test)]
const PLATE_FOOT_MARGIN: i32 = 8;

/// The first shown row that keeps `cursor` in view from `scroll`.
pub(super) fn scroll_to_cursor(scroll: usize, cursor: usize) -> usize {
    let max = settings_len().saturating_sub(SETTINGS_SHOWN);
    if cursor < scroll {
        cursor
    } else if cursor >= scroll + SETTINGS_SHOWN {
        cursor + 1 - SETTINGS_SHOWN
    } else {
        scroll
    }
    .min(max)
}

/// Which page of the `F12` panel is up.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum PanelPage {
    #[default]
    Settings,
    Cheats,
    /// Go to another scene (`window::scenes_panel`).
    Scenes,
    /// Debug switches and minigame entries (`window::tools_panel`).
    Tools,
    Keys,
}

impl PanelPage {
    const ORDER: [Self; 5] = [
        Self::Settings,
        Self::Cheats,
        Self::Scenes,
        Self::Tools,
        Self::Keys,
    ];

    /// The page's name and which of the pages it is, for its heading: the
    /// flip hint beside it names one other page, and there are more.
    pub(super) const fn title(self) -> &'static str {
        match self {
            Self::Settings => "Settings 1/5",
            Self::Cheats => "Cheats 2/5",
            Self::Scenes => "Scenes 3/5",
            Self::Tools => "Tools 4/5",
            Self::Keys => "Keys 5/5",
        }
    }

    /// The page `dir` pages on, wrapping; the key list only where there are
    /// `keys` to press.
    fn turned(self, dir: i8, keys: bool) -> Self {
        let n = Self::ORDER.len() as i32 - i32::from(!keys);
        let i = Self::ORDER.iter().position(|p| *p == self).unwrap_or(0) as i32;
        Self::ORDER[(i + i32::from(dir)).rem_euclid(n) as usize]
    }
}

/// What a frame's pad edges ask of the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PanelInput {
    /// Move the row cursor by this many rows.
    Move(i32),
    /// Step the row's value: forward for a positive direction.
    Change(i8),
    /// Cross: step a setting forward, apply a cheat.
    Confirm,
    /// `L1` / `R1`: the page before, the page after.
    Flip(i8),
    /// `L2` / `R2`: the section before, the section after.
    Section(i32),
    Close,
    /// Square: the row back on its default, the keyboard's `Delete`.
    Reset,
}

/// With a scripted `--screenshot` run: step the cursor of each panel page this
/// many rows down as the page is shown, then press the buttons lettered after
/// a colon (`PlayWindowApp::scripted_panel_focus`).
const PANEL_FOCUS_ENV: &str = "LEGAIA_PANEL_FOCUS_ROW";

/// A frame's pad edges as a panel action. Up and Down come first, so a
/// diagonal on a stick moves the cursor and changes nothing by accident.
pub(super) fn panel_input(edge: u16) -> Option<PanelInput> {
    let hit = |b: PadButton| edge & b.mask() != 0;
    if hit(PadButton::Circle) || hit(PadButton::Start) {
        Some(PanelInput::Close)
    } else if hit(PadButton::L1) {
        Some(PanelInput::Flip(-1))
    } else if hit(PadButton::R1) {
        Some(PanelInput::Flip(1))
    } else if hit(PadButton::L2) {
        Some(PanelInput::Section(-1))
    } else if hit(PadButton::R2) {
        Some(PanelInput::Section(1))
    } else if hit(PadButton::Up) {
        Some(PanelInput::Move(-1))
    } else if hit(PadButton::Down) {
        Some(PanelInput::Move(1))
    } else if hit(PadButton::Left) {
        Some(PanelInput::Change(-1))
    } else if hit(PadButton::Right) {
        Some(PanelInput::Change(1))
    } else if hit(PadButton::Cross) {
        Some(PanelInput::Confirm)
    } else if hit(PadButton::Square) {
        Some(PanelInput::Reset)
    } else {
        None
    }
}

/// The controller's way in: `Start` pressed with `Select` held. `L1` / `R1`
/// held leave the press alone: with both of those it is the original game's
/// soft reset.
pub(super) fn settings_chord(held: u16, edge: u16) -> bool {
    held & PadButton::Select.mask() != 0
        && edge & PadButton::Start.mask() != 0
        && held & (PadButton::L1.mask() | PadButton::R1.mask()) == 0
}

/// Break `text` into lines no wider than `max_w` by the `width` metric.
pub(super) fn wrap_lines(text: &str, max_w: i32, width: &dyn Fn(&str) -> i32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let next = if cur.is_empty() {
            word.to_string()
        } else {
            format!("{cur} {word}")
        };
        if width(&next) > max_w && !cur.is_empty() {
            lines.push(std::mem::replace(&mut cur, word.to_string()));
        } else {
            cur = next;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// Stage geometry of the settings page. Its plate is translucent and narrower
/// than the stage, so a toggled light or fog shows around it.
const X0: i32 = 10;
/// The top of every list page's plate. The tallest plate (Settings, Scenes:
/// [`SHOWN_ROWS`] rows and a two-line help) is 227 stage rows, so a plate
/// on row 1 hugged the window's top edge with twelve free rows under it;
/// row 5 splits the air and keeps eight rows (`PLATE_FOOT_MARGIN`) under
/// the controls line.
pub(super) const Y0: i32 = 5;
const WIDTH: i32 = 300;
/// The tallest list plate's stage rect `(x, y, w, h)`: Settings and Scenes
/// fill it, and the Keys page draws its plate on it too, so every page of
/// the panel stands on one plate.
pub(in crate::window) const LIST_PLATE: (i32, i32, i32, i32) =
    (X0, Y0, WIDTH, plate_height(SHOWN_ROWS, 2));
/// The pitch of a list row on every page of the panel. The font's ink is 11
/// rows tall, capitals to descenders, so at an 11-row pitch a `g` or a `p`
/// stood on the capitals of the row under it; one row more is the air
/// between them.
pub(super) const ROW_H: i32 = 12;
/// The row help's line budget: the longest row help, with a faint row's
/// reason after it ([`panel_help`]), wraps to this many, and the Settings
/// plate is sized for them over its controls line.
const HELP_LINES: usize = 4;
/// The help lines the *UI layout* row's preset previews stand as tall as.
const PREVIEW_LINES: usize = 3;
const HELP_H: i32 = 12;
const CONTROLS: &str = "Arrows change  PgDn section  Del reset  Esc close";
/// [`CONTROLS`] while a controller was pressed last ([`pad_controls`]). The
/// other pages' `D-pad change` leads it only where it fits: with a pad's
/// longest labels it runs past the plate here.
const PAD_CONTROLS: &str = "{r2} section  {square} reset  {circle} close";
/// The longest button labels a page's controller line names: what the
/// tests fit each line with (a PlayStation pad, or Cross rebound to
/// Triangle).
#[cfg(test)]
pub(super) const WIDEST_PAD_LABELS: [&str; 2] = ["Triangle", "Circle"];

/// The word tables a help is fitted under in the tests: the keyboard's
/// (with every other button on the widest key label, `RShift`) and a
/// controller's, every button lettered with the widest pad label.
#[cfg(test)]
pub(super) fn widest_word_tables() -> [Vec<(&'static str, String)>; 3] {
    const OTHERS: [&str; 6] = ["Square", "Triangle", "L1", "R1", "L2", "R2"];
    let mut keys = vec![
        ("Cross", "Enter".to_string()),
        ("Circle", "Esc".to_string()),
    ];
    keys.extend(OTHERS.iter().map(|&b| (b, "RShift".to_string())));
    let mut pad: Vec<(&str, String)> = ["Enter", "Delete", "Esc", "Cross", "Circle"]
        .iter()
        .map(|&w| (w, "Triangle".to_string()))
        .collect();
    pad.extend(OTHERS.iter().map(|&b| (b, "Triangle".to_string())));
    [Vec::new(), keys, pad]
}

/// A page's controller line: `template` with `{cross}` and `{circle}` put
/// as the labels printed on the buttons the game's Cross and Circle are on.
pub(super) fn pad_controls(template: &str, cross: &str, circle: &str) -> String {
    template
        .replace("{r2}", "R2")
        .replace("{square}", "Square")
        .replace("{cross}", cross)
        .replace("{circle}", circle)
}

pub(super) use legaia_engine_ui::prompt_words::device_words;

/// The port screens' prompt source over a fixed `(word, label)` table.
fn set_prompt_names(names: Vec<(&'static str, Option<String>)>) {
    legaia_engine_ui::prompt_words::set_prompt_source(move |b| {
        names
            .iter()
            .find(|(n, _)| *n == b)
            .and_then(|(_, label)| label.clone())
    });
}
/// The gap between a row's label and the window key lettered after it.
const KEY_GAP: i32 = 6;
/// The page `Tab` (or `R1`) flips to, named in the heading's flip hint
/// ([`PlayWindowApp::flip_hint`]).
const FLIP_TO: &str = "Cheats";

/// The scrim under every page of the `F12` panel. Near-opaque: the panel
/// is read while the game holds still, and over the party readout's bright
/// digits a lighter scrim (0.82, 0.85) let them show through between the
/// rows. One value, so the pages do not change darkness as they flip.
pub(super) const PANEL_SCRIM: f32 = 0.94;
/// The space between the help lines and the controls line at the plate's
/// foot, so the controls never read as one more line of help.
const FOOTER_GAP: i32 = legaia_app_theme::spacing::CHROME_LINE_GAP;

/// How far the font's ink reaches below a line's origin: its descenders
/// (`p`, `g`, `y`) end 14 px down, two below the `HELP_H` line pitch.
const INK_H: i32 = 14;

/// The heading band over a page's rows: the heading's ink and a row of air.
pub(super) const HEAD_H: i32 = 15;
/// The air between the last row and the first help line.
pub(super) const ROWS_GAP: i32 = 2;

/// The height of a Settings / Cheats plate: the heading, `rows` rows, a
/// `lines`-line help budget, the gap, and the controls line. The controls
/// line is the plate's last `INK_H`, so its descenders stay on the plate.
pub(super) const fn plate_height(rows: usize, lines: usize) -> i32 {
    HEAD_H + rows as i32 * ROW_H + ROWS_GAP + lines as i32 * HELP_H + FOOTER_GAP + INK_H
}

/// Where a page's controls line starts, for a plate at `y0` of `height`
/// ([`plate_height`]).
pub(super) const fn controls_y(y0: i32, height: i32) -> i32 {
    y0 + height - INK_H
}

impl PlayWindowApp {
    /// Whether the panel owns the frame: it is up, in a window a player is at
    /// (a scripted capture counts ticks to its frame), and no multiplayer
    /// peer is waiting on this machine's ticks.
    pub(super) fn panel_holds_game(&self) -> bool {
        self.hotkey_help
            && !self.scripted_run()
            && self.win.renderer.is_some()
            && self.netplay.is_none()
            && !self.netplay_menu_up()
    }

    /// The page to draw: a session that cannot hold still gets the key list.
    pub(super) fn panel_page(&self) -> PanelPage {
        if self.netplay.is_some() || self.netplay_menu_up() {
            PanelPage::Keys
        } else {
            self.panel_page
        }
    }

    /// Whether the panel's pages end on the key list: not under the touch
    /// controls, whose player has no keyboard at hand.
    pub(super) fn panel_has_keys(&self) -> bool {
        !self.mobile.touch.shown()
    }

    /// A page's heading ([`PanelPage::title`]), counting the pages there are.
    pub(super) fn panel_title(&self, page: PanelPage) -> String {
        if self.panel_has_keys() {
            page.title().to_string()
        } else {
            page.title().replace("/5", "/4")
        }
    }

    /// A page's controls line: `keys` while the keyboard was used last, or
    /// `pad` ([`pad_controls`]) in the labels of the controller pressed last
    /// - the start-up hint's rule (`last_pad`).
    pub(super) fn panel_controls(&self, keys: &str, pad: &str) -> String {
        match self.last_pad {
            None => keys.to_string(),
            Some(style) => {
                let label = |b: &str| {
                    self.mapping
                        .prompt_label(b, Some(style))
                        .unwrap_or_else(|| b.to_string())
                };
                pad_controls(
                    &pad.replace("{r2}", &label("R2"))
                        .replace("{square}", &label("Square")),
                    &label("Cross"),
                    &label("Circle"),
                )
            }
        }
    }

    /// A page heading's flip hint: the key or button that turns to the
    /// `next` page, in the words of the device used last, so a heading never
    /// mixes a keyboard key with a controller button. `Tab` on the keyboard;
    /// on a controller the button the game's `R1` is on (`L1` turns back,
    /// and naming the one keeps the hint short).
    pub(super) fn flip_hint(&self, next: &str) -> String {
        match self.last_pad {
            None => format!("Tab: {next}"),
            Some(style) => {
                let r1 = self
                    .mapping
                    .prompt_label("R1", Some(style))
                    .unwrap_or_else(|| "R1".to_string());
                format!("{r1}: {next}")
            }
        }
    }

    /// `text` (a row's help, a press label) in the controls' words of the
    /// device used last ([`device_words`]): on the keyboard the panel's
    /// Cross and Circle are `Enter` and `Esc`, and any other button is the
    /// key bound to it; on a controller `Enter`, `Delete` and `Esc` are the
    /// buttons that do the same on the panel, lettered as that pad prints
    /// them.
    pub(super) fn panel_words(&self, text: &str) -> String {
        device_words(text, &self.panel_word_table())
    }

    /// Name the pad buttons of the port's own screens (the Multiplayer
    /// screen, the saved-arts editor, a pack's screens) as the device used
    /// last does ([`legaia_engine_ui::prompt_words`]).
    pub(super) fn name_prompt_buttons(&self) {
        use legaia_engine_ui::prompt_words::PROMPT_BUTTONS;
        let mut names: Vec<(&str, Option<String>)> = PROMPT_BUTTONS
            .iter()
            .map(|&b| (b, self.mapping.prompt_label(b, self.last_pad)))
            .collect();
        names.push(self.arrows_word());
        set_prompt_names(names);
    }

    /// Name the pad buttons as the panel does ([`Self::panel_words`]): on
    /// the keyboard Cross and Circle are `Enter` and `Esc`. The Multiplayer
    /// screen draws in these words, as it takes those keys
    /// (`PlayWindowApp::netplay_key`, `escape_press`), so its footer reads
    /// as the `F12` pages' do.
    pub(in crate::window) fn name_panel_prompt_buttons(&self) {
        let mut names: Vec<(&str, Option<String>)> = self
            .panel_word_table()
            .into_iter()
            .map(|(b, label)| (b, Some(label)))
            .collect();
        names.push(self.arrows_word());
        set_prompt_names(names);
    }

    /// The direction keys' word on the device used last: `D-pad` on a
    /// controller, as the panel's own pad footers say.
    fn arrows_word(&self) -> (&'static str, Option<String>) {
        use legaia_engine_ui::prompt_words::ARROWS;
        (ARROWS, self.last_pad.map(|_| "D-pad".to_string()))
    }

    fn panel_word_table(&self) -> Vec<(&'static str, String)> {
        const OTHERS: [&str; 6] = ["Square", "Triangle", "L1", "R1", "L2", "R2"];
        match self.last_pad {
            None => {
                let key = |b: &str| {
                    self.mapping
                        .key_label_for_button(b)
                        .unwrap_or(b)
                        .to_string()
                };
                let mut t = vec![
                    ("Cross", "Enter".to_string()),
                    ("Circle", "Esc".to_string()),
                ];
                t.extend(OTHERS.iter().map(|&b| (b, key(b))));
                t
            }
            Some(style) => {
                let label = |b: &str| {
                    self.mapping
                        .prompt_label(b, Some(style))
                        .unwrap_or_else(|| b.to_string())
                };
                let mut t = vec![
                    ("Enter", label("Cross")),
                    ("Delete", label("Square")),
                    ("Esc", label("Circle")),
                    ("Cross", label("Cross")),
                    ("Circle", label("Circle")),
                ];
                t.extend(OTHERS.iter().map(|&b| (b, label(b))));
                t
            }
        }
    }

    /// Open the panel on its first page; a movie's frame has no chrome to
    /// draw it in, so a press under one does nothing.
    pub(super) fn open_panel(&mut self) {
        if self.cutscene.is_some() {
            return;
        }
        self.hotkey_help = true;
        self.keys_reset = Default::default();
        self.settings_reset = Default::default();
        self.panel_page = PanelPage::Settings;
        self.startup_hint.dismiss();
        self.scripted_panel_focus();
    }

    /// Capture aid: in a scripted run, whose pad word goes to the game and
    /// never to the panel, [`PANEL_FOCUS_ENV`] steps the cursor of the page
    /// just shown that many rows down - so a `--screenshot` can show a list
    /// scrolled, as `LEGAIA_LAUNCHER_FOCUS_ROW` does for the launcher. A
    /// `page=` prefix (`settings`, `cheats`, `scenes`, `tools`) keeps it to
    /// that page, and only then are the letters after a colon pressed in
    /// order on the row (`L`, `R`, `U`, `D`, `X` for Cross): `tools=11:RX`
    /// steps the Tools page to row 11, presses Right, then Cross. A leading
    /// `xbox:` or `ps:` letters the page as for that controller pressed last
    /// (a scripted run has no controller of its own), so a documentation
    /// shot can show a pad's words: `xbox:tools=11`.
    fn scripted_panel_focus(&mut self) {
        if !self.scripted_run() {
            return;
        }
        let Ok(spec) = std::env::var(PANEL_FOCUS_ENV) else {
            return;
        };
        use legaia_engine_system::gamepad::{ButtonSpace, GlyphSet, PadStyle};
        let (glyphs, spec) = if let Some(rest) = spec.strip_prefix("xbox:") {
            (Some(GlyphSet::Xbox), rest.to_string())
        } else if let Some(rest) = spec.strip_prefix("ps:") {
            (Some(GlyphSet::PlayStation), rest.to_string())
        } else {
            (None, spec)
        };
        if let Some(glyphs) = glyphs {
            self.last_pad = Some(PadStyle {
                glyphs,
                space: ButtonSpace::Standard,
            });
        }
        let (page, spec) = match spec.split_once('=') {
            Some((page, rest)) => (Some(page.trim().to_ascii_lowercase()), rest),
            None => (None, spec.as_str()),
        };
        let here = match self.panel_page() {
            PanelPage::Settings => "settings",
            PanelPage::Cheats => "cheats",
            PanelPage::Scenes => "scenes",
            PanelPage::Tools => "tools",
            PanelPage::Keys => "keys",
        };
        if page.as_deref().is_some_and(|p| p != here) {
            return;
        }
        let (rows, presses) = spec.split_once(':').unwrap_or((spec, ""));
        let rows = rows.trim().parse::<u32>().unwrap_or(0);
        for _ in 0..rows.min(512) {
            self.panel_pad_edge(PadButton::Down.mask());
        }
        // Presses act (a Cross on the Scenes page leaves the scene), so they
        // need the page named.
        for press in presses.chars().filter(|_| page.is_some()) {
            let button = match press.to_ascii_uppercase() {
                'L' => PadButton::Left,
                'R' => PadButton::Right,
                'U' => PadButton::Up,
                'D' => PadButton::Down,
                'X' => PadButton::Cross,
                _ => continue,
            };
            self.panel_pad_edge(button.mask());
        }
    }

    /// One frame's pad edges while the panel owns the frame.
    pub(super) fn panel_pad_edge(&mut self, edge: u16) {
        let Some(input) = panel_input(edge) else {
            return;
        };
        let page = self.panel_page();
        // Any press but the one that presses it takes the armed settings
        // reset back.
        if input != PanelInput::Confirm && !(input == PanelInput::Reset && self.on_reset_row()) {
            self.settings_reset = Default::default();
        }
        match input {
            PanelInput::Close => self.hotkey_help = false,
            PanelInput::Flip(dir) => self.flip_panel(dir),
            PanelInput::Confirm => self.panel_confirm(),
            // Any other press on the Keys page takes the armed reset back.
            _ if page == PanelPage::Keys => self.keys_reset = Default::default(),
            PanelInput::Move(d) => self.panel_move(d),
            PanelInput::Change(dir) => self.panel_change(dir),
            PanelInput::Section(dir) => self.panel_section(dir),
            PanelInput::Reset if page == PanelPage::Settings => self.reset_setting(),
            PanelInput::Reset if page == PanelPage::Tools => self.tools_square(),
            PanelInput::Reset => {}
        }
    }

    /// Move the shown page's row cursor by `d` rows.
    pub(super) fn panel_move(&mut self, d: i32) {
        match self.panel_page() {
            PanelPage::Settings => {
                self.settings_reset = Default::default();
                let n = settings_len() as i32;
                self.settings_cursor = (self.settings_cursor as i32 + d).rem_euclid(n) as usize;
                self.settings_scroll = scroll_to_cursor(self.settings_scroll, self.settings_cursor);
            }
            PanelPage::Cheats => self.cheats_page.move_cursor(d),
            PanelPage::Scenes => self.scenes_move(d),
            PanelPage::Tools => self.tools_page.move_cursor(d),
            PanelPage::Keys => {}
        }
    }

    /// Step the row under the cursor of the shown page.
    pub(super) fn panel_change(&mut self, dir: i8) {
        match self.panel_page() {
            PanelPage::Settings => self.change_setting(dir),
            PanelPage::Cheats => self.cheats_change(dir),
            PanelPage::Scenes => self.scenes_move(i32::from(dir) * super::scenes_panel::PAGE_STEP),
            PanelPage::Tools => self.tools_change(dir),
            PanelPage::Keys => {}
        }
    }

    /// Cross, `Enter` or a click on the picked row of the shown page.
    pub(super) fn panel_confirm(&mut self) {
        match self.panel_page() {
            PanelPage::Settings if self.on_reset_row() => self.settings_reset_press(),
            PanelPage::Settings => self.change_setting(1),
            PanelPage::Cheats => self.cheats_apply(),
            PanelPage::Scenes => self.scenes_go(),
            PanelPage::Tools => self.tools_apply(),
            PanelPage::Keys => self.keys_reset_press(),
        }
    }

    /// `Page Up` / `Page Down`, `L2` / `R2`: a section of the settings list
    /// (the sound rows are fifty rows down it), a page of the scene list. The
    /// Cheats and Tools pages are short: there it goes to the list's end.
    pub(super) fn panel_section(&mut self, dir: i32) {
        match self.panel_page() {
            PanelPage::Settings => {
                let to =
                    crate::launcher::section_step(settings_rows(), Some(self.settings_cursor), dir);
                // The section's first row at the top of the plate, so the
                // rows that follow it are the ones shown.
                self.settings_cursor = to;
                self.settings_scroll = scroll_to_cursor(to, to);
            }
            PanelPage::Scenes => self.scenes_move(dir * super::scenes_panel::PAGE_STEP),
            PanelPage::Cheats | PanelPage::Tools => self.panel_to_end(dir > 0),
            PanelPage::Keys => {}
        }
    }

    /// `Home` / `End`: the first or the last row of the shown page's list.
    pub(super) fn panel_to_end(&mut self, last: bool) {
        let (at, rows) = match self.panel_page() {
            PanelPage::Settings => (self.settings_cursor, settings_len()),
            PanelPage::Cheats => (self.cheats_page.cursor, super::cheats_panel::CHEAT_ROWS),
            PanelPage::Scenes => (self.scenes_page.cursor, self.scenes_rows().len()),
            PanelPage::Tools => (self.tools_page.cursor, super::tools_panel::TOOL_COUNT),
            PanelPage::Keys => return,
        };
        let to = if last { rows.saturating_sub(1) } else { 0 };
        self.panel_move(to as i32 - at as i32);
    }

    /// The Keys page's reset row: Cross, `Enter` or `Delete`. The first
    /// press arms it and the second puts every key and controller button
    /// back to its default and writes the binding file - the play page's
    /// *Reset keys and buttons*, the launcher's key reset and `legaia-engine
    /// config reset`, here for a rebind that left no way into the menu.
    pub(super) fn keys_reset_press(&mut self) {
        use super::hud::KeysReset;
        self.keys_reset = match self.keys_reset {
            KeysReset::Idle | KeysReset::Done => KeysReset::Armed,
            KeysReset::Armed => {
                let defaults = legaia_engine_system::input::Mapping::default();
                // A controller button still down would fold through the new
                // table as a fresh press (`swallow_held`, as a rebind does).
                if defaults.gamepad != self.mapping.gamepad
                    && let Some(gp) = self.gamepad.as_mut()
                {
                    gp.swallow_held();
                }
                self.mapping = defaults;
                self.persist_bindings();
                KeysReset::Done
            }
        };
    }

    /// `Tab`, `R1` (`dir` 1): the page after; `Shift+Tab`, `L1` (-1): the
    /// page before.
    /// Put the cursor on the touch rows, where the way back from hidden
    /// controls leads.
    pub(in crate::window) fn panel_to_touch_rows(&mut self) {
        if let Some(i) = settings_rows()
            .iter()
            .position(|r| *r == OptionRow::TouchControls)
        {
            self.settings_cursor = i;
            self.settings_scroll = scroll_to_cursor(self.settings_scroll, i);
        }
    }

    pub(super) fn flip_panel(&mut self, dir: i8) {
        self.keys_reset = Default::default();
        self.settings_reset = Default::default();
        self.panel_page = self.panel_page.turned(dir, self.panel_has_keys());
        if self.panel_page == PanelPage::Scenes {
            self.scenes_page_shown();
        }
        self.scripted_panel_focus();
    }

    /// Step the row under the cursor and push it to everything that reads it,
    /// the same way the row's toggle key does.
    pub(super) fn change_setting(&mut self, dir: i8) {
        // The closing reset row has no value to step; only a press works it.
        if self.on_reset_row() {
            return;
        }
        let row = settings_rows()[self.settings_cursor];
        if row == OptionRow::UiLayoutFile && dir > 0 {
            self.choose_ui_layout_file();
            return;
        }
        let aspect = self.options_state.view_aspect;
        if row == OptionRow::Preset {
            self.edit_preset(false);
        } else {
            self.edit_setting(|row, opts, s| row.adjust(opts, s, dir));
        }
        self.reshape_for_aspect(aspect);
    }

    /// The *UI layout file* row pressed: the file dialog over the window,
    /// then the file installed at once and saved, as the launcher's row
    /// saves it. A scripted run opens no dialog.
    fn choose_ui_layout_file(&mut self) {
        if self.scripted_run() || self.retail_session() {
            return;
        }
        let current = self.options_state.ui_layout_file.clone();
        let dialog = crate::desktop::FileQuestion {
            title: "Choose a UI layout file",
            filters: &[("UI layout", &["toml"]), ("Any file", &["*"])],
            folder: current
                .as_deref()
                .map(std::path::Path::new)
                .and_then(std::path::Path::parent)
                .filter(|d| d.is_dir()),
            parent: self.win.window.as_deref(),
        };
        let Some(path) = dialog.ask() else {
            return;
        };
        let path = path.to_string_lossy().into_owned();
        self.edit_setting(|_, opts, _| opts.ui_layout_file = Some(path));
    }

    /// `Delete` / `Backspace`: the row under the cursor back on its default,
    /// as the launcher's `Delete` puts it.
    pub(super) fn reset_setting(&mut self) {
        // `Delete` on the closing reset row presses it, as on the Keys
        // page's reset row.
        if self.on_reset_row() {
            self.settings_reset_press();
            return;
        }
        let aspect = self.options_state.view_aspect;
        if settings_rows()[self.settings_cursor] == OptionRow::Preset {
            self.edit_preset(true);
        } else {
            self.edit_setting(|row, opts, s| row.reset(opts, s));
        }
        self.reshape_for_aspect(aspect);
    }

    /// *Aspect* moved off `before` (its row, or *Look and feel* / *No
    /// enhancements* pinning 4:3): a window still at the shape its *Window
    /// size* step opened at takes the new shape, as the next start would
    /// open it (`launcher::game_window_size`). A window the player dragged,
    /// maximized or made fullscreen keeps its size, and a scripted run never
    /// resizes.
    fn reshape_for_aspect(&mut self, before: legaia_engine_camera::widescreen::ViewAspect) {
        use legaia_engine_camera::widescreen::ViewAspect;
        let now = self.options_state.view_aspect;
        if now == before || self.scripted_run() {
            return;
        }
        let Some(w) = self.win.window.as_deref() else {
            return;
        };
        if w.fullscreen().is_some() || w.is_maximized() {
            return;
        }
        let screen = w.current_monitor().and_then(|m| {
            let m = legaia_engine_render::window::placement_monitor(&m);
            (m.width > 0 && m.height > 0).then(|| f64::from(m.width) / f64::from(m.height))
        });
        let scale = self
            .window_launch
            .scale
            .unwrap_or(self.options_state.window_scale);
        let size = w.inner_size().to_logical::<f64>(w.scale_factor());
        let at = [size.width.round() as u32, size.height.round() as u32];
        let undragged = ViewAspect::ALL
            .iter()
            .any(|&a| crate::launcher::game_window_size(scale, a, screen) == at);
        if !undragged {
            return;
        }
        let [nw, nh] = crate::launcher::game_window_size(scale, now, screen);
        if [nw, nh] != at {
            let _ =
                w.request_inner_size(winit::dpi::LogicalSize::new(f64::from(nw), f64::from(nh)));
        }
    }

    /// `Shift+Delete`: every row of the section under the cursor back on its
    /// default, as the launcher's does.
    pub(super) fn reset_setting_section(&mut self) {
        let at = self.settings_cursor;
        let Some(&focused) = settings_rows().get(at) else {
            return;
        };
        let group = group_of(focused);
        for (i, row) in settings_rows().iter().enumerate() {
            if group_of(*row) == group {
                self.settings_cursor = i;
                self.reset_setting();
            }
        }
        self.settings_cursor = at;
        if group == group_of(OptionRow::AutoQuality) {
            self.auto_quality_switched();
        }
    }

    /// Whether the cursor is on the closing *All options back to default*
    /// row, past the option rows.
    pub(super) fn on_reset_row(&self) -> bool {
        self.settings_cursor >= settings_rows().len()
    }

    /// The closing row pressed (Cross, `Enter`, `Delete`, a click): the
    /// first press arms it, the second puts every row of the page back on
    /// its first-start value, each through the row's own reset so it is
    /// applied and remembered as a `Delete` on it would be.
    pub(super) fn settings_reset_press(&mut self) {
        self.settings_reset = match self.settings_reset {
            SettingsReset::Idle | SettingsReset::Done(_) => SettingsReset::Armed,
            SettingsReset::Armed => SettingsReset::Done(self.reset_all_settings()),
        };
    }

    /// Whether `row` shows the value of the run in play. *All options back
    /// to default* passes such a row by: it is the run's rule, not an option.
    fn run_owns(&self, row: OptionRow) -> bool {
        row.run_setting().is_some() && self.session.host.world.run_in_play()
    }

    /// The rows of the page off their first-start value.
    fn settings_off_default(&self) -> usize {
        let switches = self.start_switches();
        settings_rows()
            .iter()
            .filter(|r| !self.run_owns(**r))
            .filter(|r| !r.is_default(&self.options_state, &switches))
            .count()
    }

    /// Every row of the page back on its default; how many moved. A row the
    /// *No enhancements* row holds does not reset while it does, and the
    /// rows one row speaks for (the *Look and feel* preset) move with it,
    /// so the walk repeats until nothing is left off its default, as the
    /// launcher's `reset_all` does.
    fn reset_all_settings(&mut self) -> usize {
        let at = self.settings_cursor;
        let before = self.settings_off_default();
        for _ in 0..4 {
            if self.settings_off_default() == 0 {
                break;
            }
            for (i, &row) in settings_rows().iter().enumerate() {
                if self.run_owns(row) {
                    continue;
                }
                self.settings_cursor = i;
                self.reset_setting();
            }
        }
        self.settings_cursor = at;
        // A row put back by this walk is no choice of the player's that
        // *Automatic quality* has to leave alone.
        self.auto_quality_switched();
        before.saturating_sub(self.settings_off_default())
    }

    /// The *Look and feel* row, as the launcher's: a step flips between
    /// *Original* (*No enhancements* with the PlayStation pixel look)
    /// and the mix the rows below hold, which the session switch leaves
    /// untouched; `reset` (`Delete`) puts every row the preset speaks for
    /// back on *Enhanced*, the first-start set. Remembered for the next
    /// Play, as each row it moves is.
    fn edit_preset(&mut self, reset: bool) {
        if !reset {
            let on = !(self.retail_session() && self.psx_render);
            self.set_retail(on);
            self.set_psx_render(on);
            return;
        }
        // Out of the session switch first: its option pins would otherwise
        // put the player's own values back over the reset ones.
        self.set_retail(false);
        // The starting values, not a run's own: the run keeps its rules.
        let mut switches = self.start_switches();
        let before = switches.switches;
        OptionRow::Preset.reset(&mut self.options_state, &mut switches);
        self.set_psx_render(switches.switches.psx_render);
        self.set_start_switches(&switches.switches);
        self.remember_switch(|stored| copy_changed(&before, &switches.switches, stored));
        self.dynamic_lighting = self.options_state.enhanced_lighting;
        if let Some(r) = self.win.renderer.as_ref() {
            r.set_dynamic_lighting(self.dynamic_lighting);
        }
        self.session.apply_option_knobs(&self.options_state, None);
        self.persist_and_apply_options();
    }

    fn edit_setting(
        &mut self,
        edit: impl FnOnce(
            OptionRow,
            &mut legaia_engine_menus::options::OptionsState,
            &mut LauncherSettings,
        ),
    ) {
        let row = settings_rows()[self.settings_cursor];
        if self.held_by_retail(row) {
            return;
        }
        if row == OptionRow::EnhancedLighting {
            // A launch switch may hold the renderer off the stored option:
            // toggle what is on screen, as the `I` key does.
            self.options_state.enhanced_lighting = self.dynamic_lighting;
        }
        // Every other row on the page is a game option: the launch switches
        // this scratch value carries are the live ones, seeded from the
        // window's own state.
        let mut switches = self.live_switches();
        let before = switches.switches;
        edit(row, &mut self.options_state, &mut switches);
        self.low_latency.look_again();
        match row {
            OptionRow::Fullscreen => self.win.set_fullscreen(self.options_state.fullscreen),
            OptionRow::WholeStepScale | OptionRow::Aspect | OptionRow::RenderScale => {
                self.fit_frame_target()
            }
            OptionRow::AutoQuality => self.auto_quality_switched(),
            // The row's value from here on, not the launch flag's.
            OptionRow::LowLatency => self.window_launch.low_latency = None,
            OptionRow::FrameLimit => self.window_launch.frame_limit = None,
            OptionRow::Theme => self.resolve_chrome_theme(),
            OptionRow::PsxRender => {
                self.set_psx_render(switches.switches.psx_render);
                return;
            }
            OptionRow::Retail => {
                self.set_retail(switches.switches.retail);
                return;
            }
            OptionRow::EnhancedLighting => {
                self.dynamic_lighting = self.options_state.enhanced_lighting;
                if let Some(r) = self.win.renderer.as_ref() {
                    r.set_dynamic_lighting(self.dynamic_lighting);
                }
            }
            OptionRow::PalClock => self.apply_pal_clock(),
            OptionRow::UiLayoutFile => {
                let path = self.options_state.ui_layout_file.clone();
                let note = match crate::launcher::install_saved_ui_layout_file(path.as_deref()) {
                    Ok(()) => format!(
                        "UI layout file: {}",
                        crate::launcher::ui_layout_file_label(path.as_deref())
                    ),
                    Err(e) => {
                        // Not a layout: the row goes back to none rather
                        // than saving a file the next start cannot use.
                        self.options_state.ui_layout_file = None;
                        format!("Not a UI layout: {e}")
                    }
                };
                self.show_notice(note);
            }
            _ if !row.is_game_option() => {
                self.take_switch_edit(before, switches.switches);
                return;
            }
            _ => {}
        }
        self.quality_choice(row);
        self.session.apply_option_knobs(&self.options_state, None);
        self.persist_and_apply_options();
    }

    /// Put the sim and the music on the clock `OptionsState::pal_clock`
    /// asks for: the PAL console's 50 Hz on a PAL disc with the row on, the
    /// USA 60 Hz otherwise. The stepper is re-rated only on a change (its
    /// backlog drops); a playing score moves over at its next flush.
    pub(in crate::window) fn apply_pal_clock(&mut self) {
        use legaia_engine_field::frame_step::VsyncRate;
        let rate = if self.options_state.pal_clock && crate::launcher::pal_disc() {
            VsyncRate::Pal
        } else {
            VsyncRate::Ntsc
        };
        if self.sim_stepper.tick_secs() != rate.tick_secs() {
            self.sim_stepper.set_rate(rate);
            log::info!("play-window: {} vsyncs a second", rate.hz());
        }
        legaia_engine_audio::sequencer::set_vsync_hz(rate.hz());
    }

    /// Pick the chrome's palette from the row's choice and the window.
    pub(super) fn resolve_chrome_theme(&mut self) {
        use winit::window::Theme;
        let window_dark = self
            .win
            .window
            .as_deref()
            .and_then(|w| w.theme())
            .map(|t| t == Theme::Dark);
        self.chrome_dark =
            legaia_app_theme::resolve_dark(self.options_state.ui_theme.forced_dark(), window_dark);
        self.ensure_chrome_atlas();
    }

    /// Upload the chrome's shadow-free atlas when the chrome draws light;
    /// dark chrome draws through the game's glyph layer and needs none.
    pub(super) fn ensure_chrome_atlas(&mut self) {
        if self.chrome_dark || self.chrome_atlas.is_some() {
            return;
        }
        let (w, h) = self.font.atlas_dimensions();
        if let Some(r) = self.win.renderer.as_ref() {
            match r.upload_font_atlas(&self.font.atlas_rgba_without_shadow(), w, h) {
                Ok(a) => self.chrome_atlas = Some(a),
                Err(e) => log::error!("chrome atlas upload: {e:#}"),
            }
        }
    }

    /// The launch switches the page shows and changes: [`Self::start_switches`]
    /// with the run's own values, while one is in play, in the rows it
    /// shares ([`OptionRow::run_setting`]).
    pub(super) fn live_switches(&self) -> LauncherSettings {
        let mut s = self.start_switches();
        let world = &self.session.host.world;
        if world.run_in_play() {
            s.switches.set_shared(&world.run_values());
        }
        s
    }

    /// The value row `row` shows. The preset row speaks for the starting
    /// values, which a run's own do not move.
    pub(super) fn row_value(&self, row: OptionRow, live: &LauncherSettings) -> String {
        if row == OptionRow::Preset {
            return row.value(&self.options_state, &self.start_switches());
        }
        row.value(&self.options_state, live)
    }

    /// Whether *No enhancements* holds `row`: a run's own values are its
    /// rules, which it leaves in force.
    pub(super) fn held_by_retail(&self, row: OptionRow) -> bool {
        self.retail_session()
            && row.overridden_by_retail()
            && !(row.run_setting().is_some() && self.session.host.world.run_in_play())
    }

    /// Take a row's edit from `before` to `after` (both as
    /// [`Self::live_switches`] shows them): a run's own values go to the run
    /// and its saves, the rest to the session and the launcher's file.
    fn take_switch_edit(
        &mut self,
        mut before: legaia_engine_session::session_switches::PersistedSwitches,
        mut after: legaia_engine_session::session_switches::PersistedSwitches,
    ) {
        let world = &mut self.session.host.world;
        if world.run_in_play() {
            let (was, now) = (before.shared(), after.shared());
            if was != now {
                world.set_run_values(now);
            }
            let start = self.start_switches().switches.shared();
            before.set_shared(&start);
            after.set_shared(&start);
        }
        self.set_start_switches(&after);
        self.remember_switch(|stored| copy_changed(&before, &after, stored));
    }

    /// The launch switches as they stand: the window's PSX look and the
    /// shared world switch set the launch applied. The settings a run shares
    /// are the next New Game's starting values here.
    fn start_switches(&self) -> LauncherSettings {
        let mut s = LauncherSettings::default();
        s.switches.psx_render = self.psx_render;
        if let Some(sw) = &self.launch_switches {
            stored_from_session(sw, &mut s.switches);
        }
        s
    }

    /// Take the world switches of `p` (entry pulse, smarter monsters, the
    /// saved-chain Arts list, the gameplay tweaks and battle tuning) into
    /// the session's shared set and re-apply it - what the play page's boxes
    /// do through `apply_page_toggles`. Retail still masks every one.
    fn set_start_switches(
        &mut self,
        p: &legaia_engine_session::session_switches::PersistedSwitches,
    ) {
        let Some(sw) = self.launch_switches.as_mut() else {
            return;
        };
        session_from_stored(p, sw);
        sw.apply(&mut self.session.host.world.toggles);
    }

    /// Whether this session holds to the original game (`--retail`, or the
    /// page's *No enhancements* row).
    pub(super) fn retail_session(&self) -> bool {
        self.launch_switches.is_some_and(|s| s.retail)
    }

    /// Hold the session to the original game, or let it go: the retail
    /// option pins (`OptionsPins::pin_retail`, what `--retail` sets at
    /// launch) and the shared launch switch set re-applied with retail
    /// flipped, which holds every port-only world switch off or gives each
    /// back its launch value - the play page's No enhancements box, through
    /// the same two calls. Remembered for the launcher's next Play.
    pub(super) fn set_retail(&mut self, on: bool) {
        if on == self.retail_session() || self.launch_switches.is_none() {
            return;
        }
        if on {
            self.options_pins.pin_retail(&mut self.options_state);
        } else {
            self.options_pins.release_all(&mut self.options_state);
        }
        if let Some(sw) = self.launch_switches.as_mut() {
            sw.retail = on;
            sw.apply(&mut self.session.host.world.toggles);
        }
        self.dynamic_lighting = self.options_state.enhanced_lighting;
        if let Some(r) = self.win.renderer.as_ref() {
            r.set_dynamic_lighting(self.dynamic_lighting);
        }
        self.session.apply_option_knobs(&self.options_state, None);
        self.persist_and_apply_options();
        // Lifting the pins hands a `--pal-50hz` session back the stored
        // PAL speed row.
        self.apply_pal_clock();
        self.remember_switch(|s| s.retail = on);
    }

    /// Turn the PlayStation pixel look on or off between two frames: PSX
    /// rasterisation on the native 320x240 target, or clean edges at the
    /// window's size - the play page's *PSX rasterisation* box. The launcher
    /// remembers it ([`crate::launcher::LauncherSettings`]), so the next
    /// Play starts the way this one ends.
    pub(super) fn set_psx_render(&mut self, on: bool) {
        self.psx_render = on;
        if let Some(r) = self.win.renderer.as_mut() {
            r.set_psx_mode(on);
            legaia_render_kernels::ui_tint::set_fill_rows(on);
            legaia_engine_camera::psx_camera::set_fixed_point(on);
            legaia_engine_effects::object_effect::set_fan_triangles_apart(on);
            legaia_tmd::mesh::set_coplanar_nudge(!on);
        }
        self.fit_frame_target();
        // The other look's pipelines are built last (`PipelineTier::OtherLook`):
        // a switch before they are waits behind the loading screen.
        self.pipelines_ready = false;
        // The scene's meshes are built for one of the two: the next field
        // frame builds them again (`rebind_live_npc_models`).
        self.remember_switch(|s| s.psx_render = on);
    }

    /// Fit the frame to the window: PSX mode's 240-line target or a fixed
    /// render scale's, presented over the largest rect of its shape; or, at
    /// the window's own size, the layout that spreads the stage over it
    /// ([`Self::wanted_layout`]).
    pub(super) fn fit_frame_target(&mut self) {
        let Some((w, h)) = self.win.renderer.as_ref().map(|r| r.presented_size()) else {
            return;
        };
        let want = self.wanted_frame_target((w, h));
        let layout = self.wanted_layout((w, h));
        let Some(r) = self.win.renderer.as_mut() else {
            return;
        };
        r.set_layout_size(layout);
        if r.native_resolution() != want {
            r.set_native_resolution(want);
            if let Some((tw, th)) = want {
                log::info!("play-window: {w}x{h} window draws at {tw}x{th}");
            }
        }
    }

    /// Write one launch switch into the launcher's settings file, where its
    /// launcher row reads it and the next Play passes it.
    fn remember_switch(
        &self,
        edit: impl FnOnce(&mut legaia_engine_session::session_switches::PersistedSwitches),
    ) {
        if self.settings_not_kept() {
            return;
        }
        let Some(path) = crate::launcher::settings_path() else {
            return;
        };
        // A file that does not parse is the launcher's to report; it is left
        // alone rather than replaced by one holding this switch alone.
        let mut stored = match LauncherSettings::load(&path) {
            Ok(s) => s,
            Err(e) => {
                log::warn!("settings: {} left alone: {e:#}", path.display());
                return;
            }
        };
        edit(&mut stored.switches);
        *self.options_save_error.borrow_mut() = match stored.save(&path) {
            Ok(()) => None,
            Err(e) => {
                log::warn!("settings: save to {} failed: {e:#}", path.display());
                Some("Could not save these settings (see the log)".to_string())
            }
        };
    }

    /// The settings page's heading: the page's name and the launcher group
    /// the focused row sits in, so a row deep in the list says where it is.
    pub(super) fn settings_heading(&self) -> String {
        let Some(&row) = settings_rows().get(self.settings_cursor) else {
            return self.panel_title(PanelPage::Settings);
        };
        match group_of(row) {
            "" => self.panel_title(PanelPage::Settings),
            g => format!("{}: {g}", self.panel_title(PanelPage::Settings)),
        }
    }

    /// The settings page's draws, in stage pixels.
    pub(super) fn settings_stage_draws(&self) -> Vec<TextDraw> {
        let heading = self.chrome().heading;
        let text = self.chrome().text;
        let faint = self.chrome().faint;
        let height = plate_height(SETTINGS_SHOWN.min(settings_len()), HELP_LINES);
        let mut out = Vec::new();
        self.push_scrim(
            &mut out,
            (X0, Y0),
            (WIDTH as u32, height as u32),
            PANEL_SCRIM,
        );
        let width = |s: &str| self.font.layout_ascii(s).advance_x as i32;
        let put = |out: &mut Vec<TextDraw>, s: &str, at: (i32, i32), color: [f32; 4]| {
            out.extend(legaia_engine_ui::text_draws_for(
                &self.font.layout_ascii(s),
                at,
                color,
            ));
        };
        let left = X0 + 6;
        let right = X0 + WIDTH - 6;
        put(&mut out, &self.settings_heading(), (left, Y0 + 1), heading);
        let flip = self.flip_hint(FLIP_TO);
        put(&mut out, &flip, (right - width(&flip), Y0 + 1), text);
        let switches = self.live_switches();
        let mut y = Y0 + HEAD_H;
        let scroll = scroll_to_cursor(self.settings_scroll, self.settings_cursor);
        if settings_len() > SETTINGS_SHOWN
            && let Some(src) = self.battle_hud_solid_src()
        {
            // The scroll bar: the whole list is the track, the view the thumb.
            let track_h = SETTINGS_SHOWN as i32 * ROW_H;
            let n = settings_len() as i32;
            let thumb_h = track_h * SETTINGS_SHOWN as i32 / n;
            let max = n - SETTINGS_SHOWN as i32;
            let thumb_y = y + (track_h - thumb_h) * scroll as i32 / max.max(1);
            let x = X0 + WIDTH - 3;
            out.push(TextDraw {
                dst: (x, y, 1, track_h as u32),
                src,
                color: self.chrome().rule,
            });
            out.push(TextDraw {
                dst: (x, thumb_y, 1, thumb_h as u32),
                src,
                color: text,
            });
        }
        for (i, row) in settings_rows()
            .iter()
            .enumerate()
            .skip(scroll)
            .take(SETTINGS_SHOWN)
        {
            let focused = i == self.settings_cursor;
            if focused {
                self.push_focus_row(&mut out, (X0, y), (WIDTH, ROW_H));
            }
            // Under *No enhancements* a row it holds reads "Original",
            // faint, as on the launcher, and does not step.
            let muted = self.held_by_retail(*row);
            // A row another row switches off reads faint, as on the
            // launcher; its value still steps.
            let idle = !muted
                && (self.quality_reason(*row).is_some()
                    || row
                        .inactive_reason(&self.options_state, &switches)
                        .is_some());
            // The label goes faint with its value, as the launcher's does.
            let label_at = (left, y - 2);
            let label_ink = if muted || idle { faint } else { text };
            put(&mut out, row.label(), label_at, label_ink);
            // The row's window key after its label, in the key ink the
            // Keys page letters it in, so a toggle is learned where it is;
            // faint while the original game holds the row, as its value is.
            if let Some(key) = row.hotkey_label() {
                let at = (left + width(row.label()) + KEY_GAP, y - 2);
                let ink = if muted { faint } else { self.chrome().key };
                put(&mut out, key, at, ink);
            }
            let value = if muted {
                "Original".to_string()
            } else if *row == OptionRow::EnhancedLighting {
                if self.dynamic_lighting { "On" } else { "Off" }.to_string()
            } else {
                self.row_value(*row, &switches)
            };
            // The launcher's value inks (`chrome::option_value`), so a row
            // reads alike in both lists.
            let ink = if muted || idle {
                faint
            } else {
                self.chrome()
                    .palette
                    .get(chrome::option_value(
                        &value,
                        row.original_value().as_deref(),
                    ))
                    .to_f32()
            };
            let shown = if focused {
                format!("< {value} >")
            } else {
                value
            };
            if focused {
                self.panel_value_w.set(width(&shown));
            }
            put(&mut out, &shown, (right - width(&shown), y - 2), ink);
            y += ROW_H;
        }
        // The closing reset row, once the list scrolls down to it.
        let reset_at = settings_rows().len();
        if (scroll..scroll + SETTINGS_SHOWN).contains(&reset_at) {
            let focused = self.on_reset_row();
            if focused {
                self.push_focus_row(&mut out, (X0, y), (WIDTH, ROW_H));
            }
            let (label, ink) = match self.settings_reset {
                SettingsReset::Armed => (RESET_ARMED.to_string(), self.chrome().changed),
                SettingsReset::Done(0) => (
                    "Every option is already on its default".to_string(),
                    self.chrome().changed,
                ),
                SettingsReset::Done(n) => (
                    format!(
                        "{n} option{} back on default",
                        if n == 1 { "" } else { "s" }
                    ),
                    self.chrome().changed,
                ),
                SettingsReset::Idle => (RESET_LABEL.to_string(), text),
            };
            put(&mut out, &label, (left, y - 2), ink);
            y += ROW_H;
        }
        y += ROWS_GAP;
        // The row's help in the controls' words of the device used last,
        // then the controls - or, in their place, what went wrong saving.
        let Some(&row) = settings_rows().get(self.settings_cursor) else {
            let help = wrap_lines(&self.panel_words(RESET_HELP), WIDTH - 12, &width);
            for (k, line) in help.iter().take(HELP_LINES).enumerate() {
                put(&mut out, line, (left, y + k as i32 * HELP_H), text);
            }
            put(
                &mut out,
                &self.panel_controls(CONTROLS, PAD_CONTROLS),
                (left, controls_y(Y0, height)),
                heading,
            );
            return out;
        };
        // A faint row says why, in the launcher's words after its help.
        let reason = if self.held_by_retail(row) {
            Some(crate::launcher::RETAIL_HOLDS_ROW)
        } else {
            row.inactive_reason(&self.options_state, &switches)
        };
        let reason = reason.or_else(|| self.quality_reason(row));
        // The UI layout row shows its presets as pictures beside a shorter
        // help: the picker's schematic previews (`ui_layout::preset_thumbnail`),
        // and its reason on the line under them.
        let help_top = y;
        let (help, reason_line) = if row == OptionRow::UiLayout {
            let preview_w = self.push_ui_layout_previews(&mut out, (right, y));
            let help_w = WIDTH - 12 - preview_w - 6;
            (
                wrap_lines(UI_LAYOUT_PANEL_HELP, help_w, &width),
                reason.map(|r| self.panel_words(r)),
            )
        } else {
            let help = if row == OptionRow::AutoQuality {
                self.quality_help()
            } else {
                let note = row.run_setting().and_then(|s| {
                    legaia_engine_session::run_rules::run_setting_note(&self.session.host.world, s)
                });
                match note {
                    Some(note) => run_row_help(row.help(), &note),
                    None => panel_help(row.help(), reason),
                }
            };
            (
                wrap_lines(&self.panel_words(&help), WIDTH - 12, &width),
                None,
            )
        };
        for line in help.iter().take(HELP_LINES) {
            put(&mut out, line, (left, y), text);
            y += HELP_H;
        }
        if let Some(r) = reason_line {
            let at = help_top + PREVIEW_LINES as i32 * HELP_H;
            put(&mut out, &r, (left, at), text);
        }
        y = controls_y(Y0, height);
        match self.options_save_error.borrow().as_deref() {
            Some(e) => put(&mut out, e, (left, y), heading),
            None => put(
                &mut out,
                &self.panel_controls(CONTROLS, PAD_CONTROLS),
                (left, y),
                heading,
            ),
        }
        out
    }
}

impl PlayWindowApp {
    /// The *UI layout* row's three preset previews, right-aligned to
    /// `right` from row `top` in the help's band, the chosen one ringed in
    /// the heading ink; returns the width they take.
    fn push_ui_layout_previews(&self, out: &mut Vec<TextDraw>, (right, top): (i32, i32)) -> i32 {
        use legaia_engine_camera::widescreen::UiLayoutPreset;
        use legaia_engine_ui::ui_layout::{PREVIEW_GROUND, preset_thumbnail};
        let Some(src) = self.battle_hud_solid_src() else {
            return 0;
        };
        let h = PREVIEW_LINES as i32 * HELP_H - 2;
        let w = h * 16 / 9;
        let gap = 4;
        let presets = [
            UiLayoutPreset::Original,
            UiLayoutPreset::Wide,
            UiLayoutPreset::WideLarge,
        ];
        let total = presets.len() as i32 * (w + gap) - gap;
        let chosen = self.ui_layout();
        let mut x = right - total;
        for p in presets {
            let ring = if p == chosen {
                self.chrome().heading
            } else {
                self.chrome().rule
            };
            let mut quad = |dst: (i32, i32, i32, i32), color: [f32; 4]| {
                if dst.2 > 0 && dst.3 > 0 {
                    out.push(TextDraw {
                        dst: (dst.0, dst.1, dst.2 as u32, dst.3 as u32),
                        src,
                        color,
                    });
                }
            };
            quad((x - 1, top - 1, w + 2, h + 2), ring);
            quad((x, top, w, h), PREVIEW_GROUND);
            for r in preset_thumbnail(p) {
                let [rx, ry, rw, rh] = r.rect;
                let x0 = x + (rx * w as f32).round() as i32;
                let y0 = top + (ry * h as f32).round() as i32;
                let x1 = x + ((rx + rw) * w as f32).round() as i32;
                let y1 = top + ((ry + rh) * h as f32).round() as i32;
                let color = r.part.ink();
                quad((x0, y0, (x1 - x0).max(1), (y1 - y0).max(1)), color);
            }
            x += w + gap;
        }
        total
    }
}

/// A row's help on the page: the launcher's help, and after it why the row
/// reads faint when it does ([`OptionRow::faint_reason`]), the sentence the
/// launcher's help box adds. The launcher's closing *In game: I.* goes: here
/// the key stands beside the row's name.
pub(super) fn panel_help(help: &str, reason: Option<&str>) -> String {
    let help = help.split(" In game: ").next().unwrap_or(help);
    match reason {
        Some(r) => format!("{help} {r}"),
        None => help.to_string(),
    }
}

/// A run's own row's help: the launcher's, with what the value is to the run
/// (`note`) in place of what it is to a new game.
fn run_row_help(help: &str, note: &str) -> String {
    let help = help
        .strip_suffix(crate::launcher::NEW_GAMES)
        .map_or(help, str::trim_end);
    format!("{help} {note}")
}

/// The *UI layout* row's help beside its previews: the launcher's sentence
/// does not fit the narrower band, and the pictures say the rest.
const UI_LAYOUT_PANEL_HELP: &str = "Where the HUD sits in a wide frame.";

/// The session switch set's world switches in the stored layout the
/// launcher's rows read.
pub(super) fn stored_from_session(
    sw: &legaia_engine_session::session_switches::SessionSwitches,
    p: &mut legaia_engine_session::session_switches::PersistedSwitches,
) {
    p.retail = sw.retail;
    p.no_entry_pulse = !sw.entry_pulse;
    p.smart_monsters = sw.smart_monsters;
    p.arts_saved_list = sw.arts_saved_list;
    p.set_tweaks(&sw.tweaks);
    p.set_pacing(&sw.pacing);
}

/// The world switches of a stored set back into the session's set; the
/// rest of `sw` (retail, the markers, the cadence) is the session's own.
pub(super) fn session_from_stored(
    p: &legaia_engine_session::session_switches::PersistedSwitches,
    sw: &mut legaia_engine_session::session_switches::SessionSwitches,
) {
    sw.entry_pulse = p.entry_pulse();
    sw.smart_monsters = p.smart_monsters;
    sw.arts_saved_list = p.arts_saved_list;
    sw.tweaks = p.tweaks();
    sw.pacing = p.pacing();
}

/// Write into `stored` exactly the fields an edit moved from `before` to
/// `after`, leaving the rest as the file has them: a launch flag the
/// session runs under (`--smart-monsters` typed by hand) is not written
/// into the launcher's file by a change to another row.
pub(super) fn copy_changed(
    before: &legaia_engine_session::session_switches::PersistedSwitches,
    after: &legaia_engine_session::session_switches::PersistedSwitches,
    stored: &mut legaia_engine_session::session_switches::PersistedSwitches,
) {
    let table = |p: &legaia_engine_session::session_switches::PersistedSwitches| {
        match toml::Value::try_from(p) {
            Ok(toml::Value::Table(t)) => t,
            _ => toml::Table::new(),
        }
    };
    let (b, a) = (table(before), table(after));
    let mut out = table(stored);
    for key in b.keys().chain(a.keys()) {
        // What the file carries for older saves is no row's.
        if key == "carried" || b.get(key) == a.get(key) {
            continue;
        }
        match a.get(key) {
            Some(v) => {
                out.insert(key.clone(), v.clone());
            }
            None => {
                out.remove(key);
            }
        }
    }
    if let Ok(p) = toml::Value::Table(out)
        .try_into::<legaia_engine_session::session_switches::PersistedSwitches>()
    {
        *stored = p.keeping_carried(stored);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SETTINGS_ROWS: [OptionRow; 71] = SETTINGS_ROWS_DESKTOP;

    /// A controller line names the buttons the game's Cross and Circle are on.
    #[test]
    fn pad_controls_names_the_controllers_buttons() {
        assert_eq!(
            pad_controls(PAD_CONTROLS, "A", "B"),
            "R2 section  Square reset  B close"
        );
        assert_eq!(
            pad_controls("{cross} use  {circle} close", "Cross", "Circle"),
            "Cross use  Circle close"
        );
    }
    use crate::window::app_state::{startup_hint_line, title_hint_line};

    #[test]
    fn the_panel_names_a_rows_key_once() {
        for &row in settings_rows() {
            let help = panel_help(row.help(), None);
            assert!(!help.contains("In game:"), "{help}");
            assert!(!help.trim().is_empty(), "{row:?}");
        }
        assert_eq!(
            panel_help("Glow. In game: F10.", Some("Off.")),
            "Glow. Off."
        );
    }

    #[test]
    fn page_rows_are_game_options_and_unique() {
        for (i, row) in SETTINGS_ROWS.iter().enumerate() {
            assert!(
                row.is_game_option() || LIVE_SWITCH_ROWS.contains(row) || *row == OptionRow::Preset,
                "{row:?} needs a restart"
            );
            assert!(!SETTINGS_ROWS[..i].contains(row), "{row:?} twice");
        }
    }

    /// The page carries every launcher row the game takes live: all but
    /// the window size. The preset opens it, as it opens the launcher's
    /// list, so the original game is one step from where the panel opens.
    #[test]
    fn the_page_lists_every_live_launcher_row() {
        assert_eq!(SETTINGS_ROWS[0], OptionRow::Preset);
        for (_, row) in crate::launcher::OPTION_ROWS {
            let live = row != OptionRow::WindowSize;
            assert_eq!(SETTINGS_ROWS.contains(&row), live, "{row:?}");
        }
        for row in LIVE_SWITCH_ROWS {
            assert!(!row.is_game_option(), "{row:?}");
        }
        assert!(group_of(OptionRow::ExpRate) == "Battle tuning");
    }

    /// Every switch row a player steps on the page reaches the session's
    /// set and comes back as the row's new value: the stored layout and the
    /// session layout carry the same switches.
    #[test]
    fn every_switch_row_round_trips_through_the_session_set() {
        use legaia_engine_session::session_switches::{PersistedSwitches, SessionSwitches};
        let base = SessionSwitches {
            smart_monsters: false,
            world_map_markers: false,
            entry_pulse: true,
            battle_frame_cadence: true,
            arts_saved_list: false,
            tweaks: Default::default(),
            pacing: Default::default(),
            retail: false,
        };
        let opts = &mut legaia_engine_menus::options::OptionsState::default();
        for row in LIVE_SWITCH_ROWS {
            if matches!(row, OptionRow::PsxRender | OptionRow::Retail) {
                continue;
            }
            let mut s = LauncherSettings::default();
            stored_from_session(&base, &mut s.switches);
            let shown = row.value(opts, &s);
            row.adjust(opts, &mut s, 1);
            let stepped = row.value(opts, &s);
            assert_ne!(shown, stepped, "{row:?} does not step");
            let mut sw = base;
            session_from_stored(&s.switches, &mut sw);
            let mut back = LauncherSettings::default();
            stored_from_session(&sw, &mut back.switches);
            assert_eq!(row.value(opts, &back), stepped, "{row:?}");
            assert_eq!(sw.world_map_markers, base.world_map_markers);
            let _: PersistedSwitches = back.switches;
        }
    }

    /// A change to one switch row writes that row's field alone: the
    /// stored file keeps its other values, even ones the session runs off.
    #[test]
    fn a_switch_change_writes_its_own_field_alone() {
        use legaia_engine_session::session_switches::PersistedSwitches;
        let before = PersistedSwitches {
            smart_monsters: true,
            ..Default::default()
        };
        let mut after = before;
        after.flee_exp = true;
        after.exp_rate_permille = Some(2000);
        let mut stored = PersistedSwitches {
            jewel_fix: true,
            exp_rate_permille: Some(1500),
            ..Default::default()
        };
        copy_changed(&before, &after, &mut stored);
        assert!(stored.flee_exp && stored.jewel_fix);
        assert_eq!(stored.exp_rate_permille, Some(2000));
        assert!(!stored.smart_monsters, "not this edit's field");
        // Back to the default: the key leaves the file.
        let mut back = after;
        back.flee_exp = false;
        copy_changed(&after, &back, &mut stored);
        assert!(!stored.flee_exp && stored.jewel_fix);
    }

    /// What the file carries for older saves survives every edit, and an
    /// edit of a shared row does not start a hand-over of its own.
    #[test]
    fn a_switch_change_leaves_what_the_file_carries() {
        use legaia_engine_run_rules::values::RunValues;
        use legaia_engine_session::session_switches::PersistedSwitches;
        let before = PersistedSwitches::default();
        let mut after = before;
        after.exp_rate_permille = Some(2000);
        for carried in [
            None,
            Some(RunValues {
                gold_permille: 3000,
                ..RunValues::RETAIL
            }),
        ] {
            let mut stored = PersistedSwitches {
                carried,
                ..Default::default()
            };
            copy_changed(&before, &after, &mut stored);
            assert_eq!(stored.exp_rate_permille, Some(2000));
            assert_eq!(stored.carried, carried);
            copy_changed(&after, &before, &mut stored);
            assert_eq!((stored.exp_rate_permille, stored.carried), (None, carried));
        }
    }

    /// In a run a shared row's help says what the value is to the run, not
    /// to a new game.
    #[test]
    fn a_runs_row_names_the_run() {
        for row in SETTINGS_ROWS {
            assert_eq!(
                row.run_setting().is_some(),
                row.help().ends_with(crate::launcher::NEW_GAMES),
                "{row:?}"
            );
        }
        assert_eq!(
            run_row_help(OptionRow::ExpRate.help(), "This run."),
            "Multiplies the experience from every monster. This run."
        );
    }

    #[test]
    fn the_row_list_scrolls_to_keep_the_cursor_shown() {
        let n = SETTINGS_ROWS.len();
        assert_eq!(scroll_to_cursor(0, 0), 0);
        assert_eq!(scroll_to_cursor(0, SETTINGS_SHOWN - 1), 0);
        let last = scroll_to_cursor(0, n - 1);
        assert_eq!(last, n.saturating_sub(SETTINGS_SHOWN));
        assert!(n - 1 < last + SETTINGS_SHOWN);
        // Back up the list: the view follows only once the cursor leaves it.
        assert_eq!(scroll_to_cursor(last, last), last);
        assert_eq!(scroll_to_cursor(last, 0), 0);
    }

    /// The closing *All options back to default* row sits past the option
    /// rows, and the list scrolls far enough to show it.
    #[test]
    fn the_reset_row_closes_the_list_and_scrolls_into_view() {
        let n = settings_len();
        assert_eq!(n, settings_rows().len() + 1);
        let at = scroll_to_cursor(0, n - 1);
        assert!((at..at + SETTINGS_SHOWN).contains(&(n - 1)));
        assert_eq!(at, n - SETTINGS_SHOWN);
    }

    #[test]
    fn chord_needs_select_held_and_leaves_the_soft_reset_alone() {
        let (sel, start) = (PadButton::Select.mask(), PadButton::Start.mask());
        assert!(settings_chord(sel | start, start));
        assert!(
            !settings_chord(start, start),
            "Start alone is the pause menu"
        );
        assert!(!settings_chord(sel | start, 0), "only on Start's press");
        let reset = sel | start | PadButton::L1.mask() | PadButton::R1.mask();
        assert!(!settings_chord(reset, start));
    }

    #[test]
    fn a_pages_title_counts_it() {
        for (i, p) in PanelPage::ORDER.iter().enumerate() {
            let n = format!(" {}/{}", i + 1, PanelPage::ORDER.len());
            assert!(p.title().ends_with(&n), "{}", p.title());
        }
    }

    #[test]
    fn the_pages_turn_both_ways() {
        let mut p = PanelPage::Settings;
        for _ in 0..PanelPage::ORDER.len() {
            assert_eq!(p.turned(1, true).turned(-1, true), p);
            p = p.turned(1, true);
        }
        assert_eq!(p, PanelPage::Settings, "a full turn");
        assert_eq!(p.turned(-1, true), PanelPage::Keys);
        // Under the touch controls the key list is left out.
        assert_eq!(p.turned(-1, false), PanelPage::Tools);
        assert_eq!(PanelPage::Tools.turned(1, false), p);
        assert_eq!(PanelPage::Keys.turned(1, false), PanelPage::Cheats);
    }

    #[test]
    fn pad_edges_map_to_panel_actions() {
        use PanelInput::*;
        let cases = [
            (PadButton::Up, Move(-1)),
            (PadButton::Down, Move(1)),
            (PadButton::Left, Change(-1)),
            (PadButton::Right, Change(1)),
            (PadButton::Cross, Confirm),
            (PadButton::L1, Flip(-1)),
            (PadButton::R1, Flip(1)),
            (PadButton::L2, Section(-1)),
            (PadButton::R2, Section(1)),
            (PadButton::Circle, Close),
            (PadButton::Start, Close),
        ];
        for (b, want) in cases {
            assert_eq!(panel_input(b.mask()), Some(want), "{b:?}");
        }
        assert_eq!(panel_input(0), None);
        assert_eq!(panel_input(PadButton::Square.mask()), Some(Reset));
        assert_eq!(panel_input(PadButton::Triangle.mask()), None);
    }

    /// Every row's help fits the page's budget in the disc's dialog font, the
    /// one the game's window always draws in. Disc-gated: the built-in font's
    /// fixed pitch is nothing a player's page is ever lettered in.
    #[test]
    fn every_help_fits_its_lines_and_the_controls_fit_the_plate() {
        let font = std::env::var_os("LEGAIA_DISC_BIN")
            .and_then(|p| crate::launcher::disc_font(std::path::Path::new(&p)));
        if let Some(font) = font {
            let width = |s: &str| font.layout_ascii(s).advance_x as i32;
            for row in SETTINGS_ROWS {
                for table in widest_word_tables() {
                    let help = device_words(row.help(), &table);
                    let lines = wrap_lines(&help, WIDTH - 12, &width);
                    assert!(lines.len() <= HELP_LINES, "{row:?}: {lines:?}");
                }
            }
            // A run's row, with the longest note it can carry.
            for row in SETTINGS_ROWS
                .into_iter()
                .filter(|r| r.run_setting().is_some())
            {
                let extra = match row {
                    OptionRow::SpiritAp | OptionRow::DamageAp => {
                        "This run's own value. The AP gain rule, x0.75, applies to it."
                    }
                    OptionRow::EnemyStats => {
                        "This run is on Nightmare; a change makes it Custom. New Game+ adds to it."
                    }
                    OptionRow::ExpRate | OptionRow::GoldRate => {
                        "This run is on Nightmare; a change makes it Custom. The expansion pays \
                         x1.25 on top."
                    }
                    _ => "This run is on Nightmare; a change makes it Custom.",
                };
                let help = run_row_help(row.help(), extra);
                let lines = wrap_lines(&help, WIDTH - 12, &width);
                assert!(lines.len() <= HELP_LINES, "{row:?}: {lines:?}");
            }
            // A faint row's help with its reason after it.
            let mut over = Vec::new();
            for row in SETTINGS_ROWS {
                for reason in faint_reasons(row) {
                    for table in widest_word_tables() {
                        let help = device_words(&panel_help(row.help(), Some(reason)), &table);
                        let lines = wrap_lines(&help, WIDTH - 12, &width);
                        if row != OptionRow::UiLayout && lines.len() > HELP_LINES {
                            over.push(format!("{row:?}: {lines:?}"));
                        }
                    }
                    // The UI layout row's reason, on its line under the
                    // previews.
                    assert!(width(reason) <= WIDTH - 12, "{reason}");
                }
            }
            assert!(over.is_empty(), "{} over:\n{}", over.len(), over.join("\n"));
            // The UI layout row's help beside its three previews.
            let h = PREVIEW_LINES as i32 * HELP_H - 2;
            let previews = 3 * (h * 16 / 9) + 2 * 4;
            let lines = wrap_lines(UI_LAYOUT_PANEL_HELP, WIDTH - 12 - previews - 6, &width);
            assert!(lines.len() <= HELP_LINES, "{lines:?}");
            // The closing reset row: its help, and each of its labels.
            for table in widest_word_tables() {
                let lines = wrap_lines(&device_words(RESET_HELP, &table), WIDTH - 12, &width);
                assert!(lines.len() <= HELP_LINES, "{lines:?}");
            }
            for label in [
                RESET_LABEL,
                RESET_ARMED,
                "Every option is already on its default",
                "64 options back on default",
            ] {
                assert!(width(label) <= WIDTH - 12, "{label}: {}", width(label));
            }
            assert!(width(CONTROLS) <= WIDTH - 12, "{}", width(CONTROLS));
            let [a, b] = WIDEST_PAD_LABELS;
            let pad = pad_controls(&PAD_CONTROLS.replace("{square}", a), a, b);
            assert!(width(&pad) <= WIDTH - 12, "{pad}: {}", width(&pad));
            // A row's label, its key and the widest focused value share one
            // line without touching.
            for row in SETTINGS_ROWS {
                if let Some(key) = row.hotkey_label() {
                    let used = width(row.label()) + KEY_GAP + width(key) + 8;
                    assert!(
                        used + width("< Original >") <= WIDTH - 12,
                        "{row:?}: {used}"
                    );
                }
            }
            assert!(width(&startup_hint_line("Z", "S")) <= 310);
            assert!(width(&title_hint_line("Enter", "Z")) <= 310);
            // The walking line under the widest controller labels.
            for walk in [
                legaia_engine_session::key_hint::walk_hint_line("Arrow keys", "Z", "Enter"),
                legaia_engine_session::key_hint::walk_hint_line("D-pad", a, b),
            ] {
                assert!(width(&walk) <= 310, "{walk}: {}", width(&walk));
            }
            // The opening's skip hint under the widest controller label.
            let skip = crate::window::app_state::opening_skip_hint_line(a);
            assert!(width(&skip) <= 310, "{skip}: {}", width(&skip));
            // The longest heading leaves room for the flip hint beside it,
            // on the keyboard and under the widest controller label.
            for row in SETTINGS_ROWS {
                let h = format!("{}: {}", PanelPage::Settings.title(), group_of(row));
                for hint in [format!("Tab: {FLIP_TO}"), format!("{a}: {FLIP_TO}")] {
                    assert!(
                        width(&h) + 8 + width(&hint) <= WIDTH - 12,
                        "{h}: {} + {}",
                        width(&h),
                        width(&hint)
                    );
                }
            }
        }
    }

    /// Every reason `row` can read faint for: under *No enhancements*,
    /// under the PlayStation pixel look, and with temporal AA or enhanced
    /// lighting off.
    fn faint_reasons(row: OptionRow) -> Vec<&'static str> {
        use legaia_engine_menus::options::OptionsState;
        let mut out = Vec::new();
        let base = OptionsState::default();
        let mut states = Vec::new();
        let mut s = LauncherSettings::default();
        s.switches.retail = true;
        states.push((base.clone(), s));
        let mut s = LauncherSettings::default();
        s.switches.psx_render = true;
        states.push((base.clone(), s));
        let mut o = base.clone();
        o.enhanced_lighting = false;
        o.temporal_aa = Default::default();
        states.push((o, LauncherSettings::default()));
        for (o, s) in &states {
            if let Some(r) = row.faint_reason(o, s)
                && !out.contains(&r)
            {
                out.push(r);
            }
        }
        out
    }

    /// The Settings plate, the taller of the two, stays on the stage with
    /// its controls line clear of the help budget.
    #[test]
    fn the_plate_fits_the_stage_with_a_gap_above_the_controls() {
        // The Settings plate (four help lines, two rows fewer) is the Scenes
        // plate's height, so the pages do not change size as they flip.
        let h = plate_height(SETTINGS_SHOWN, HELP_LINES);
        assert_eq!(h, plate_height(SHOWN_ROWS, 2));
        // The controls line's descenders end on the plate's last row, and
        // the plate on the stage.
        let foot = controls_y(Y0, h);
        assert_eq!(foot + INK_H, Y0 + h);
        assert!(
            Y0 + h + PLATE_FOOT_MARGIN <= legaia_engine_ui::BOOT_UI_STAGE_H as i32,
            "{h}"
        );
        // Every help line, the last too, ends a gap above the controls.
        let help_top = Y0 + HEAD_H + SETTINGS_SHOWN as i32 * ROW_H + ROWS_GAP;
        let help_end = help_top + HELP_LINES as i32 * HELP_H;
        assert!(foot - help_end >= FOOTER_GAP, "{foot} {help_end}");
    }

    /// The panel's words follow the device: whole words only, never inside
    /// a chord or another word.
    #[test]
    fn device_words_swap_whole_control_words() {
        let keys = vec![("Cross", "Enter".to_string()), ("Square", "X".to_string())];
        assert_eq!(
            device_words("Left/Right pick, Cross insert: a card.", &keys),
            "Left/Right pick, Enter insert: a card."
        );
        assert_eq!(device_words("Square on its list", &keys), "X on its list");
        assert_eq!(
            device_words("Crossing the Squares", &keys),
            "Crossing the Squares"
        );
        let pad = vec![("Enter", "A".to_string()), ("Delete", "X".to_string())];
        assert_eq!(
            device_words("F11 or Alt+Enter. Delete: back to Enhanced.", &pad),
            "F11 or Alt+Enter. X: back to Enhanced."
        );
        assert_eq!(device_words("", &pad), "");
    }

    /// A row's ink (11 rows in the disc font) leaves a row of air at the
    /// list pitch.
    #[test]
    fn the_row_pitch_clears_the_fonts_ink() {
        const FONT_INK_ROWS: i32 = 11;
        const { assert!(ROW_H > FONT_INK_ROWS) };
    }

    #[test]
    fn wrap_keeps_every_word_in_order() {
        let width = |s: &str| s.len() as i32;
        let lines = wrap_lines("aa bb cc dd", 5, &width);
        assert_eq!(lines, vec!["aa bb", "cc dd"]);
    }
}
