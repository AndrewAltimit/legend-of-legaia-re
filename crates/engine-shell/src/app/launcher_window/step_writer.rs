//! Writes the files an option row changes, away from the window's thread.
//!
//! A held arrow key changes a row several times a second, and replacing a
//! file waits for the disk on some systems (over half a second on a busy
//! one), which held up the picture and the next key. Only the newest state
//! of each file is written. Whoever writes the same files at once, or hands
//! them to the game, calls [`StepWriter::flush`] first.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use legaia_engine_menus::options::OptionsState;

use crate::launcher::{self, LauncherSettings};

/// The state to write: each `None` leaves that file alone.
#[derive(Default)]
struct Job {
    options: Option<OptionsState>,
    settings: Option<(LauncherSettings, PathBuf)>,
    /// Answered once everything sent before it is written.
    done: Vec<Sender<()>>,
}

pub(super) struct StepWriter {
    /// `None` where no thread could be started: the caller writes instead.
    jobs: Option<Sender<Job>>,
    problem: Arc<Mutex<Option<String>>>,
}

impl StepWriter {
    pub(super) fn start() -> Self {
        let (jobs, work) = channel();
        let problem = Arc::new(Mutex::new(None));
        let report = problem.clone();
        let thread = std::thread::Builder::new()
            .name("settings".into())
            .spawn(move || run(&work, &report));
        Self {
            jobs: thread.is_ok().then_some(jobs),
            problem,
        }
    }

    /// Write `options` and `settings` soon. `false`: there is no thread to.
    pub(super) fn write(
        &self,
        options: Option<&OptionsState>,
        settings: Option<(&LauncherSettings, &Path)>,
    ) -> bool {
        self.jobs.as_ref().is_some_and(|jobs| {
            jobs.send(Job {
                options: options.cloned(),
                settings: settings.map(|(s, p)| (s.clone(), p.to_path_buf())),
                done: Vec::new(),
            })
            .is_ok()
        })
    }

    /// Wait until everything handed over is written.
    pub(super) fn flush(&self) {
        let (done, wait) = channel();
        let job = Job {
            done: vec![done],
            ..Default::default()
        };
        if self.jobs.as_ref().is_some_and(|j| j.send(job).is_ok()) {
            let _ = wait.recv();
        }
    }

    /// What went wrong since the last call, for the help box.
    pub(super) fn problem(&self) -> Option<String> {
        self.problem.lock().ok()?.take()
    }
}

fn run(work: &Receiver<Job>, report: &Mutex<Option<String>>) {
    while let Ok(mut job) = work.recv() {
        for newer in work.try_iter() {
            job.options = newer.options.or(job.options);
            job.settings = newer.settings.or(job.settings);
            job.done.extend(newer.done);
        }
        let options = job
            .options
            .map(|o| o.save(Path::new(launcher::OPTIONS_FILE)));
        let settings = job.settings.map(|(s, p)| s.save(&p));
        for e in [options, settings]
            .into_iter()
            .flatten()
            .filter_map(Result::err)
        {
            log::warn!("launcher: could not save the settings ({e:#})");
            if let Ok(mut r) = report.lock() {
                *r = Some(format!("Could not save the settings: {e:#}"));
            }
        }
        for d in job.done {
            let _ = d.send(());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The last of a run of steps is what the file holds after a flush, and
    /// a file that cannot be written is reported once.
    #[test]
    fn the_newest_step_is_on_disk_after_a_flush() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("launcher.toml");
        let writer = StepWriter::start();
        let mut s = LauncherSettings::default();
        for smart in [true, false, true] {
            s.switches.smart_monsters = smart;
            assert!(writer.write(None, Some((&s, &file))));
        }
        writer.flush();
        assert!(
            LauncherSettings::load(&file)
                .unwrap()
                .switches
                .smart_monsters
        );
        assert_eq!(writer.problem(), None);
        // The settings file's folder is a file here.
        assert!(writer.write(None, Some((&s, &file.join("launcher.toml")))));
        writer.flush();
        assert!(writer.problem().is_some());
        assert_eq!(writer.problem(), None);
    }
}
