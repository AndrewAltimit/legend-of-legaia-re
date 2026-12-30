//! *Check this disc for damage*: the whole image read behind the window, a
//! line that says how far it is, and the result on the status line or the
//! error banner. Also the disc opened last, looked for again while its drive
//! is away.

use super::*;
use crate::disc_check::DiscCheck;
use std::time::{Duration, Instant};

/// How often a disc on a missing drive is looked for again, as the game's
/// launcher does.
const GONE_LOOK: Duration = Duration::from_secs(2);

/// The disc or folder opened last, which was not there at the start.
pub(super) struct GoneDisc {
    path: PathBuf,
    banner: String,
    looked: Instant,
}

impl GoneDisc {
    pub(super) fn new(path: PathBuf) -> Self {
        Self {
            banner: format!(
                "The disc opened last is not at {}. Connect its drive, or open it where it is now.",
                path.display()
            ),
            path,
            looked: Instant::now(),
        }
    }

    pub(super) fn banner(&self) -> &str {
        &self.banner
    }

    /// Whether it is back whole. One still being copied, or on a drive not
    /// mounted yet, waits for the next look.
    fn is_back(&self) -> bool {
        self.path.exists() && crate::library::validate(&self.path).is_ok()
    }
}

impl App {
    /// Open the disc opened last by itself once its drive is connected, as
    /// long as nothing else was opened meanwhile.
    pub(super) fn poll_gone(&mut self, ctx: &egui::Context) {
        let Some(gone) = &mut self.gone else { return };
        if self.explorer.library.is_some() || self.explorer.loading().is_some() {
            self.gone = None;
            return;
        }
        ctx.request_repaint_after(GONE_LOOK);
        if gone.looked.elapsed() < GONE_LOOK {
            return;
        }
        gone.looked = Instant::now();
        if gone.is_back()
            && let Some(gone) = self.gone.take()
        {
            self.open_path(&gone.path);
        }
    }

    fn disc_image(&self) -> Option<&Path> {
        match &self.explorer.library.as_deref()?.source {
            Source::Disc(p) => Some(p),
            Source::Extracted(_) => None,
        }
    }

    /// Whether there is a disc image open that is not being read already.
    pub(super) fn can_check_disc(&self) -> bool {
        self.checking.is_none() && self.disc_image().is_some()
    }

    pub(super) fn start_check(&mut self) {
        if let Some(disc) = self.disc_image().filter(|_| self.checking.is_none()) {
            self.checking = Some(DiscCheck::start(disc));
            self.explorer.error = None;
            self.explorer.status = None;
        }
    }

    /// The line under the top bar while a check runs.
    pub(super) fn check_row(&mut self, ui: &mut egui::Ui) {
        let Some(job) = &self.checking else { return };
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(format!(
                "Checking the disc for damage... {}%",
                job.percent()
            ));
            if ui.small_button("Stop").clicked() {
                job.stop();
            }
        });
    }

    pub(super) fn poll_check(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.checking else { return };
        let Some(found) = job.poll() else {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
            return;
        };
        let name = job
            .disc
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.checking = None;
        self.last_written = None;
        match found {
            Ok(Some(check)) => {
                let v = check.verdict_of_any();
                let line = format!("{name}: {} {}", v.what, v.more);
                if v.good {
                    self.explorer.status = Some(line);
                } else {
                    self.explorer.error = Some(line);
                }
            }
            Ok(None) => self.explorer.status = Some("Stopped. The disc was not checked.".into()),
            Err(e) => {
                self.explorer.error = Some(format!("{name} could not be read to its end: {e}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file that is there but does not open is still on its way.
    #[test]
    fn a_disc_still_being_copied_is_not_back() {
        let dir = tempfile::tempdir().unwrap();
        let gone = GoneDisc::new(dir.path().join("Legaia.bin"));
        assert!(gone.banner().contains("Connect its drive"));
        assert!(!gone.is_back());
        std::fs::write(&gone.path, b"short").unwrap();
        assert!(!gone.is_back());
        if let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN").filter(|d| !d.is_empty()) {
            assert!(GoneDisc::new(disc.into()).is_back());
        }
    }
}
