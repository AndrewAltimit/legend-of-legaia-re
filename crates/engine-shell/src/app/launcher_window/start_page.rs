//! What the right column shows on a first start with no disc found: where a
//! disc copy comes from and how to choose it. The options are one press
//! away on their button, and take the column once a disc is chosen.

use super::*;

/// The guide's section on copying a disc.
const COPY_GUIDE: &str = "https://andrewaltimit.github.io/legend-of-legaia-re/guides/\
     getting-started.html#make-a-disc-image";

impl LauncherApp {
    /// Open on the start page when there is no disc to play and none was
    /// found. A scripted capture names its own page.
    pub(super) fn open_start_page(&mut self) {
        if crate::platform::get().is_none()
            && matches!(self.problem, Some(DiscProblem::NotSet))
            && !self.can_play()
            && self.recent_offer.is_none()
            && std::env::var_os(PANEL_ENV).is_none()
            && std::env::var_os(FOCUS_ENV).is_none()
        {
            self.panel = Panel::Start;
            self.build_recent();
        }
    }

    pub(super) fn build_start(&mut self) {
        let action = |label: &str, help: &str, kind| RecentEntry {
            label: label.into(),
            value: String::new(),
            value_ink: DIM,
            help: help.into(),
            kind,
        };
        let note = RecentEntry::note;
        let groups = [
            (
                "1. Copy your disc to this computer",
                vec![
                    note("You need a .bin file made from your own"),
                    note("PlayStation disc, about 450 MB."),
                    action(
                        "How to copy the disc...",
                        "Opens the guide in your web browser: which program to use, step by step.",
                        RecentKind::OpenUrl(COPY_GUIDE),
                    ),
                ],
            ),
            (
                "2. Choose the file",
                vec![
                    note("Press Choose disc, or drop the file here."),
                    action(
                        "Look for it in my folders...",
                        "Look through your folders for the disc image, in a list the arrow keys \
                         and a controller can work.",
                        RecentKind::FindDisc,
                    ),
                ],
            ),
            (
                "3. Press Play",
                vec![
                    note("The game starts with settings that suit"),
                    note("most computers. Change them any time."),
                    action(
                        "Look at the options...",
                        "The picture, sound and game settings. F12 opens them in the game too.",
                        RecentKind::ShowOptions,
                    ),
                ],
            ),
        ];
        self.recent.clear();
        self.recent_lines.clear();
        self.recent_scroll = 0;
        for (heading, rows) in groups {
            self.recent_lines.push(RecentLine::Heading(heading));
            for row in rows {
                self.recent_lines.push(RecentLine::Row(self.recent.len()));
                self.recent.push(row);
            }
        }
    }

    pub(super) fn open_url(&mut self, url: &str) {
        self.status = Some(match open_folder(Path::new(url)) {
            Ok(()) => vec![("Opened in your web browser.".into(), DIM)],
            Err(e) => {
                log::warn!("launcher: could not open {url}: {e}");
                vec![
                    ("No web browser could be opened.".into(), WARN),
                    (
                        "The guide is on the project's site, under Getting started.".into(),
                        DIM,
                    ),
                ]
            }
        });
    }
}
