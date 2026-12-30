//! What the right column shows on a first start with no disc found: where a
//! disc copy comes from and how to choose it. The options are one press
//! away on their button, and take the column once a disc is chosen.

use super::*;

/// The guide's section on copying a disc.
const COPY_GUIDE: &str = "https://andrewaltimit.github.io/legend-of-legaia-re/guides/\
     getting-started.html#make-a-disc-image";

// A row is one line and is cut when it is too long. Without a disc the
// launcher draws in its own wide font, which has room for 34 characters in the
// window it opens with.
const DISC_NOTE: [&str; 2] = [
    "You need a .bin file, made from",
    "your own PlayStation disc.",
];
const FILE_NOTE: &str = "Or drop the file on this window.";
const PLAY_NOTE: [&str; 2] = [
    "The settings suit most computers.",
    "You can change them any time.",
];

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
                    note(DISC_NOTE[0]),
                    note(DISC_NOTE[1]),
                    action(
                        "How to copy the disc...",
                        "Opens the guide in your web browser: which program to use, step by step.",
                        RecentKind::OpenUrl(COPY_GUIDE),
                    ),
                ],
            ),
            (
                "2. Press Choose disc",
                vec![
                    note(FILE_NOTE),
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
                    note(PLAY_NOTE[0]),
                    note(PLAY_NOTE[1]),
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

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE_CHARS: usize = 34;

    #[test]
    fn no_note_is_cut_in_the_window_the_launcher_opens_with() {
        for note in DISC_NOTE.iter().chain(&PLAY_NOTE).chain([&FILE_NOTE]) {
            assert!(note.len() <= NOTE_CHARS, "{note:?}");
        }
    }
}
