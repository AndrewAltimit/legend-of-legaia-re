//! Reading the whole disc copy for damage, off the UI thread
//! ([`psx_iso::check`]), and the disc file that comes back.
//!
//! Choosing a disc reads a few sectors of it, so a copy with a hole in the
//! middle is *ready* and stops the game hours in. A newly chosen disc is
//! read whole behind the screen, and only damage is said; the Recent page's
//! *Check the disc for damage* says the result either way.

use super::*;
use psx_iso::check::{Check, check_image};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// The Recent page's row that starts a check.
pub(super) const CHECK_LABEL: &str = "Check the disc for damage";
/// The page's row while one runs.
const STOP_LABEL: &str = "Checking the disc...";
const CHECK_HELP: &str = "Read the whole disc copy and compare every part with the disc's own \
     checksums. It takes a few seconds. Your disc is only read.";
const RUNNING_HELP: &str = "Reading the whole disc copy. Enter stops it.";

/// How often a disc on a missing drive is looked for again.
const MOVED_LOOK: Duration = Duration::from_secs(2);

/// A disc being read.
pub(super) struct CheckJob {
    answer: Receiver<std::io::Result<Option<Check>>>,
    percent: Arc<AtomicU8>,
    shown: u8,
    stop: Arc<AtomicBool>,
    disc: DiscInfo,
    /// The image file as the read began.
    stamp: Option<Stamp>,
    /// The player asked: say the result either way.
    asked: bool,
}

/// What the last whole read of a disc found, and which file it read.
pub(super) struct Checked {
    bin: PathBuf,
    stamp: Option<Stamp>,
    check: Check,
}

impl Checked {
    /// Whether this is about the file at `bin` as it is now: a disc copied
    /// again to the same place has not been read.
    fn is_of(&self, bin: &Path) -> bool {
        self.bin == bin && self.stamp.is_some() && self.stamp == stamp_of(bin)
    }
}

/// A file's size and time of its last change.
type Stamp = (u64, std::time::SystemTime);

fn stamp_of(path: &Path) -> Option<Stamp> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()?))
}

fn is_patched(d: &DiscInfo) -> bool {
    d.text != launcher::DiscText::Release
        || launcher::patched_dir().is_some_and(|p| d.path.starts_with(p))
}

/// Whether what a check found is damage. A patch may change sectors without
/// their checksums, and the game plays.
fn is_damage(check: &Check, patched: bool) -> bool {
    check.bad > 0 && !patched
}

/// The row's short word for what the last check found.
fn check_word(check: &Check, patched: bool) -> (&'static str, Role) {
    match (check.bad, is_damage(check, patched)) {
        (0, _) => ("No damage", GOOD),
        (_, true) => ("Damaged", WARN),
        (_, false) => ("Changed by a patch", DIM),
    }
}

/// The help box after a check.
fn check_status(check: &Check, patched: bool) -> Vec<Message> {
    let v = check.verdict(patched);
    vec![(v.what, if v.good { GOOD } else { WARN }), (v.more, DIM)]
}

/// The help box when the read itself failed.
fn unread_status(e: &std::io::Error) -> Vec<Message> {
    vec![
        (
            format!("The disc copy could not be read to its end ({e})."),
            WARN,
        ),
        ("Check that its drive is connected and working.".into(), DIM),
    ]
}

impl LauncherApp {
    /// Read the disc in use. `asked`: from the Recent page; else quietly,
    /// after it was chosen or after a game stopped with an error.
    pub(super) fn check_disc(&mut self, asked: bool) {
        let Some(disc) = self.disc.clone() else {
            return;
        };
        if let Some(job) = &mut self.checking
            && job.disc.bin == disc.bin
        {
            job.asked |= asked;
            return;
        }
        // A capture's picture must not depend on how far a read is; a
        // patched copy is the patch's own work, and a phone keeps its
        // battery.
        if !asked
            && (self.screenshot.is_some() || crate::platform::get().is_some() || is_patched(&disc))
        {
            return;
        }
        self.stop_checking();
        let percent = Arc::new(AtomicU8::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let (done, answer) = std::sync::mpsc::channel();
        let (at, stopped, bin) = (percent.clone(), stop.clone(), disc.bin.clone());
        std::thread::spawn(move || {
            let r = check_image(&bin, |p| at.store(p, Ordering::Relaxed), &stopped);
            let _ = done.send(r);
        });
        self.checking = Some(CheckJob {
            stamp: stamp_of(&disc.bin),
            answer,
            percent,
            shown: 0,
            stop,
            disc,
            asked,
        });
        self.win.request_redraw();
    }

    /// Back from a game: Play stops a read under way, so a disc that was
    /// not read to its end is read now.
    pub(super) fn check_unread_disc(&mut self) {
        let read = matches!((&self.checked, &self.disc), (Some(c), Some(d)) if c.is_of(&d.bin));
        if !read {
            self.check_disc(false);
        }
    }

    pub(super) fn stop_checking(&mut self) {
        if let Some(job) = self.checking.take() {
            job.stop.store(true, Ordering::Relaxed);
        }
    }

    /// The row of the Recent page: start, or stop a run the player asked
    /// for.
    pub(super) fn press_check(&mut self) {
        if self.checking.as_ref().is_some_and(|j| j.asked) {
            self.stop_checking();
            self.status = Some(vec![("Stopped. The disc was not checked.".into(), DIM)]);
        } else {
            self.status = None;
            self.check_disc(true);
        }
    }

    pub(super) fn check_row(&self) -> RecentEntry {
        let bin = self.disc.as_ref().map(|d| d.bin.as_path());
        let running = self.checking.as_ref().filter(|j| j.asked);
        let (label, value, value_ink, help) = match (running, &self.checked) {
            (Some(j), _) => (STOP_LABEL, format!("{}%", j.shown), ACCENT, RUNNING_HELP),
            (None, Some(c)) if bin.is_some_and(|b| c.is_of(b)) => {
                let (word, ink) = check_word(&c.check, self.disc.as_ref().is_some_and(is_patched));
                (CHECK_LABEL, word.into(), ink, CHECK_HELP)
            }
            _ => (CHECK_LABEL, String::new(), DIM, CHECK_HELP),
        };
        RecentEntry {
            label: label.into(),
            value,
            value_ink,
            help: help.into(),
            kind: RecentKind::CheckDisc,
        }
    }

    /// Redraw the page's row where it stands.
    fn refresh_check_row(&mut self) {
        let row = self.check_row();
        if self.panel == Panel::Recent
            && let Some(e) = self
                .recent
                .iter_mut()
                .find(|e| e.kind == RecentKind::CheckDisc)
        {
            *e = row;
        }
        self.win.request_redraw();
    }

    /// Whether the disc in use was read whole and found damaged.
    pub(super) fn disc_is_damaged(&self) -> bool {
        matches!((&self.checked, &self.disc), (Some(c), Some(d))
            if c.is_of(&d.bin) && is_damage(&c.check, is_patched(d)))
    }

    /// Follow the run, and say what it found.
    pub(super) fn poll_checking(&mut self, evl: &ActiveEventLoop) {
        let Some(job) = &mut self.checking else {
            return;
        };
        let found = match job.answer.try_recv() {
            Err(TryRecvError::Empty) => {
                let now = job.percent.load(Ordering::Relaxed);
                if now != job.shown && job.asked {
                    job.shown = now;
                    self.refresh_check_row();
                }
                return;
            }
            found => found.unwrap_or(Ok(None)),
        };
        evl.set_control_flow(ControlFlow::Wait);
        let Some(job) = self.checking.take() else {
            return;
        };
        match found {
            Ok(Some(check)) => {
                log::info!(
                    "launcher: {} read whole: {} of {} sectors damaged {:?}",
                    job.disc.bin.display(),
                    check.bad,
                    check.sectors,
                    check.bad_files,
                );
                if job.asked {
                    self.status = Some(check_status(&check, is_patched(&job.disc)));
                } else if check.bad > 0 {
                    let mut lines = check_status(&check, false);
                    // A crash's own lines stay under it: its report is
                    // still the one Ctrl+C copies.
                    if self.failure_report.is_some() {
                        lines.extend(self.status.take().unwrap_or_default());
                    }
                    self.status = Some(lines);
                }
                self.checked = Some(Checked {
                    bin: job.disc.bin,
                    stamp: job.stamp,
                    check,
                });
            }
            Ok(None) => {}
            Err(e) => {
                log::warn!("launcher: reading {}: {e}", job.disc.bin.display());
                let mut lines = unread_status(&e);
                if !job.asked && self.failure_report.is_some() {
                    lines.extend(self.status.take().unwrap_or_default());
                }
                self.status = Some(lines);
            }
        }
        self.refresh_check_row();
    }

    /// While the remembered disc's file is gone and nothing took its place,
    /// look for it again now and then: a drive that is plugged in while the
    /// launcher is open brings its disc back by itself.
    pub(super) fn poll_moved_disc(&mut self) {
        let Some(path) = self.missing_disc() else {
            return;
        };
        if self.moved_looked.elapsed() < MOVED_LOOK {
            return;
        }
        self.moved_looked = Instant::now();
        if !path.is_file() {
            return;
        }
        // Still being copied, or not mounted whole yet: the next look.
        if let Ok(info) = launcher::validate_disc(&path) {
            log::info!("launcher: {} is back", path.display());
            self.problem = None;
            self.set_disc(Some(info));
            self.refresh_recent_offer();
            if self.panel == Panel::Recent {
                self.build_recent();
            }
            if self.focus == Item::ChooseDisc {
                self.focus = Item::Play;
            }
            self.status = Some(vec![(
                format!("Your disc is back. Press {} to play.", self.play_key()),
                GOOD,
            )]);
            self.win.request_redraw();
        }
    }

    /// The remembered disc's path while its file is gone and no other disc
    /// is on offer.
    fn missing_disc(&self) -> Option<PathBuf> {
        match &self.problem {
            Some(DiscProblem::Missing(p) | DiscProblem::Moved(p))
                if self.disc.is_none()
                    && self.game.is_none()
                    && self.settings.disc.as_deref() == Some(p) =>
            {
                Some(p.clone())
            }
            _ => None,
        }
    }

    /// Wake the loop again soon while there is something to follow here.
    /// Called after the other polls, each of which sets its own wait.
    pub(super) fn wake_for_checks(&self, evl: &ActiveEventLoop) {
        let within = if self.checking.is_some() {
            Duration::from_millis(100)
        } else if self.missing_disc().is_some() {
            MOVED_LOOK
        } else {
            return;
        };
        let at = Instant::now() + within;
        if !matches!(evl.control_flow(), ControlFlow::WaitUntil(t) if t < at) {
            evl.set_control_flow(ControlFlow::WaitUntil(at));
        }
    }
}

#[cfg(test)]
pub(super) fn messages() -> Vec<(String, Vec<Message>)> {
    let check = |bad: u64, files: &[&str]| Check {
        sectors: 198_433,
        bad,
        bad_files: files.iter().map(|f| f.to_string()).collect(),
        sha256: String::new(),
    };
    let mut out = Vec::new();
    for (bad, files) in [
        (0, &[][..]),
        (1, &["PROT.DAT"][..]),
        (19_843, &["SCUS_942.54", "PROT.DAT", "MOV/MV1.STR"][..]),
        (19_843, &["XA/XA14.XA", "MOV/MV1.STR"][..]),
    ] {
        for patched in [false, true] {
            out.push((
                format!("disc check: {bad} bad, patched {patched}"),
                check_status(&check(bad, files), patched),
            ));
        }
    }
    let known = Check {
        sha256: psx_iso::check::KNOWN_HASHES[0].1.into(),
        ..check(0, &[])
    };
    out.push(("disc check: known".into(), check_status(&known, false)));
    for help in [CHECK_HELP, RUNNING_HELP] {
        out.push(("disc check help".into(), vec![(help.into(), DIM)]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A patch may leave sectors with checksums it never updated, and the
    /// help box says that such a copy plays: the card and the row agree.
    #[test]
    fn a_patched_copy_is_not_called_damaged() {
        let check = |bad| Check {
            sectors: 9,
            bad,
            bad_files: Vec::new(),
            sha256: String::new(),
        };
        assert!(is_damage(&check(1), false) && !is_damage(&check(1), true));
        assert_eq!(check_word(&check(1), false).0, "Damaged");
        assert_eq!(check_word(&check(1), true).0, "Changed by a patch");
        assert_eq!(check_word(&check(0), true).0, "No damage");
    }

    /// A disc copied again to the same path is not the one that was read.
    #[test]
    fn a_disc_copied_again_is_unread() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("disc.bin");
        std::fs::write(&bin, [0u8; 8]).unwrap();
        let read = Checked {
            bin: bin.clone(),
            stamp: stamp_of(&bin),
            check: Check {
                sectors: 9,
                bad: 0,
                bad_files: Vec::new(),
                sha256: String::new(),
            },
        };
        assert!(read.is_of(&bin));
        std::fs::write(&bin, [0u8; 16]).unwrap();
        assert!(!read.is_of(&bin));
        std::fs::remove_file(&bin).unwrap();
        assert!(!read.is_of(&bin));
    }
}
