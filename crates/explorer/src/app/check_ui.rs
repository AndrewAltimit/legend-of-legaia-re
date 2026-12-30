//! *Check this disc for damage*: the whole image read behind the window, a
//! line that says how far it is, and the result on the status line or the
//! error banner.

use super::*;
use crate::disc_check::DiscCheck;

impl App {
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
