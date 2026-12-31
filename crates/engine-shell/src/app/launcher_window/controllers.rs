//! The desktop's controllers page, which the Controls page's last row opens:
//! every controller found, whether its buttons are known, and the buttons
//! held on it now. Its report is what a player can paste into a bug report.

use super::*;
use crate::window::{ControllerStatus, PadLayout};
use legaia_engine_system::pad_identity::ButtonPictures;

/// The Controls page's row with no controller found.
pub(super) const NONE: &str = "No controller found";

/// Its row for a controller whose buttons are guessed, before the name.
pub(super) const GUESSED: &str = "Buttons guessed:";

/// What the row ends on: it opens the page.
pub(super) const MORE: &str = "Test";

/// The row's help.
pub(super) const HELP: &str = "Every controller found, the button you press on it, and a report \
                               to copy if one does not work.";

/// What a player can do when a controller is missing.
const MISSING: [&str; 3] = [
    "No controller found. Plug one in or connect it by Bluetooth: it shows up here by itself.",
    "If the computer lists it and this page does not, close Steam and other controller \
     programs, then start the game again.",
    "Windows passes a controller's buttons only to the window in front.",
];

const NOT_KNOWN: &str = "Not known to the game, so its buttons are guessed. Press each one here. \
                         If one is wrong, choose its row on the Controls page and press it there.";

/// The controllers a scripted capture of the page shows (it opens none): one
/// known and one guessed. Empty for any other page.
pub(super) fn for_capture(panel: Option<&str>) -> Vec<ControllerStatus> {
    use legaia_engine_system::gamepad::{ButtonSpace, GlyphSet};
    if panel != Some("controllers") || std::env::var_os(SCREENSHOT_ENV).is_none() {
        return Vec::new();
    }
    vec![
        ControllerStatus {
            name: "DualSense Wireless Controller".into(),
            glyphs: GlyphSet::PlayStation,
            held: vec![(ButtonSpace::Standard, 0), (ButtonSpace::Standard, 4)],
            ..Default::default()
        },
        ControllerStatus {
            name: "USB Joystick".into(),
            layout: PadLayout::Guessed,
            ..Default::default()
        },
    ]
}

/// The Controls page's row: what is held on the first controller that holds
/// something, else the controllers' names.
pub(super) fn line(pads: &[ControllerStatus], pictures: ButtonPictures) -> (String, Role) {
    let Some(first) = pads.first() else {
        return (NONE.into(), DIM);
    };
    let held = pads.iter().find_map(|p| {
        let words = p.held_words(pictures);
        (!words.is_empty()).then(|| format!("{}: {words}", p.name))
    });
    if let Some(held) = held {
        return (held, GOOD);
    }
    if let Some(p) = pads.iter().find(|p| p.layout == PadLayout::Guessed) {
        return (format!("{GUESSED} {}", p.name), WARN);
    }
    match pads.len() - 1 {
        0 => (format!("Controller: {}", first.name), GOOD),
        more => (format!("Controllers: {} +{more}", first.name), GOOD),
    }
}

impl LauncherApp {
    /// Take in this poll's controllers and draw them where they are shown.
    pub(super) fn controllers_changed(&mut self, now: Vec<ControllerStatus>) {
        if self.controllers == now {
            return;
        }
        self.controllers = now;
        if crate::platform::get().is_none() {
            if self.panel == Panel::Device {
                self.build_device();
            }
            if matches!(self.panel, Panel::Device | Panel::Controls) {
                self.win.request_redraw();
            }
        }
    }

    /// The report: the version, the system, and what the log says of each
    /// controller.
    pub(super) fn controller_report(&self) -> Vec<String> {
        let mut lines = vec![format!(
            "Legend of Legaia {}, {} {}",
            legaia_release_version::VERSION,
            std::env::consts::OS,
            std::env::consts::ARCH,
        )];
        for p in &self.controllers {
            lines.push(format!("Controller: {}", p.detail));
            let held = p.held_words(self.options.button_pictures);
            if !held.is_empty() {
                lines.push(format!("  held: {held}"));
            }
        }
        if self.controllers.is_empty() {
            lines.push(NONE.to_string());
        }
        lines
    }

    /// The page's rows.
    pub(super) fn build_controllers(&mut self) {
        let mut rows = vec![RecentEntry {
            label: "Copy this report".into(),
            value: String::new(),
            value_ink: DIM,
            help: "Put what the game knows of these controllers on the clipboard, for a bug \
                   report. No serial numbers or addresses are in it."
                .into(),
            kind: RecentKind::CopyReport,
        }];
        let mut lines = vec![
            RecentLine::Heading("Controllers: press buttons to test"),
            RecentLine::Row(0),
        ];
        let st = self.stage();
        let c = self.canvas(st);
        let room = panel_rect(&st).w - 26;
        let mut row = |entry: RecentEntry| {
            lines.push(RecentLine::Row(rows.len()));
            rows.push(entry);
        };
        for p in &self.controllers {
            let (value, value_ink) = match p.layout {
                PadLayout::Known => ("known", GOOD),
                PadLayout::Guessed => ("buttons guessed", WARN),
            };
            row(RecentEntry {
                value: value.into(),
                value_ink,
                ..RecentEntry::note(&p.name)
            });
            let held = p.held_words(self.options.button_pictures);
            row(RecentEntry {
                value: if held.is_empty() {
                    "nothing".into()
                } else {
                    held
                },
                value_ink: KEY,
                ..RecentEntry::note("  Pressed now")
            });
            if p.layout == PadLayout::Guessed {
                for l in c.wrap(NOT_KNOWN, room) {
                    row(RecentEntry::note(&l));
                }
            }
        }
        if self.controllers.is_empty() {
            for l in MISSING.iter().flat_map(|t| c.wrap(t, room)) {
                row(RecentEntry::note(&l));
            }
        }
        self.recent = rows;
        self.recent_lines = lines;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_system::gamepad::{ButtonSpace, GlyphSet};

    fn example(name: &str, layout: PadLayout) -> ControllerStatus {
        ControllerStatus {
            name: name.into(),
            layout,
            ..Default::default()
        }
    }

    #[test]
    fn the_row_names_the_pad_its_state_and_its_button() {
        let auto = ButtonPictures::Automatic;
        let row = |p: &[ControllerStatus]| line(p, auto).0;
        assert_eq!(row(&[]), NONE);
        let mut known = example("DualSense", PadLayout::Known);
        known.glyphs = GlyphSet::PlayStation;
        assert_eq!(row(&[known.clone()]), "Controller: DualSense");
        assert_eq!(
            row(&[known.clone(), known.clone()]),
            "Controllers: DualSense +1",
            "two of a kind are two"
        );
        let mut odd = example("USB Joystick", PadLayout::Guessed);
        assert_eq!(
            row(&[known.clone(), odd.clone()]),
            "Buttons guessed: USB Joystick"
        );
        odd.held = vec![(ButtonSpace::Raw, 2)];
        assert_eq!(row(&[known, odd]), "USB Joystick: Btn 3");
    }

    /// The page lists each controller with its state, and the report has
    /// the log's words for each.
    #[test]
    fn the_page_lists_every_controller() {
        let mut app = LauncherApp::new(None, Some(DiscProblem::NotSet), Default::default(), None);
        let text = |app: &LauncherApp| -> String {
            (app.recent.iter())
                .map(|e| format!("{} {}", e.label, e.value))
                .collect::<Vec<_>>()
                .join("|")
        };
        app.open_device_page();
        assert!(text(&app).contains("No controller found."));
        let mut odd = example("USB Joystick", PadLayout::Guessed);
        odd.held = vec![(ButtonSpace::Raw, 0)];
        odd.detail = "\"USB Joystick\" 0079:0006".into();
        app.controllers_changed(vec![example("DualSense", PadLayout::Known), odd]);
        let shown = text(&app);
        for want in [
            "DualSense known|  Pressed now nothing",
            "USB Joystick buttons guessed|  Pressed now Btn 1|Not known",
        ] {
            assert!(shown.contains(want), "{want:?} not in {shown:?}");
        }
        let report = app.controller_report().join("\n");
        assert!(report.contains("0079:0006") && report.contains("held: Btn 1"));
        app.leave_page();
        assert_eq!(app.focus, Item::Panel);
    }
}
