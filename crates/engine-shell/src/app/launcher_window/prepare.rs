//! Preparing the game's graphics while the launcher waits for *Play*.
//!
//! On a computer's first start, or after a driver update, the graphics
//! driver compiles the game's pipelines from nothing, which takes some
//! ten to twenty-five seconds on a desktop NVIDIA card. The game does that behind its
//! logos, and a player who starts a game at once waits at a loading bar. The
//! launcher is on the screen for as long as the player reads it, so it fills
//! the pipeline cache meanwhile: in a process of its own
//! (`legaia-engine prepare-graphics`), because inside this one a compile
//! would hold up a window resize on such a driver, and a fault in the driver
//! would take the launcher with it.
//!
//! The process ends when its input closes, so it never outlives the
//! launcher; *Play* closes it, and the game goes on from what is in the
//! cache.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use anyhow::{Context, Result};

/// A preparing process and how far it is.
pub(super) struct Preparing {
    child: Child,
    percent: Arc<AtomicU8>,
}

/// The line the process prints as it goes on, before the percentage.
const PROGRESS: &str = "prepared ";

impl Preparing {
    /// Start preparing for `needs`
    /// ([`legaia_engine_render::Renderer::pipeline_needs`]).
    pub(super) fn start(needs: &str) -> Result<Self> {
        let exe = std::env::current_exe().context("locate the legaia-engine executable")?;
        let mut cmd = Command::new(exe);
        cmd.args(["prepare-graphics", "--needs", needs])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        super::console::no_window_if_detached(&mut cmd);
        let mut child = cmd.spawn().context("start the graphics preparation")?;
        let percent = Arc::new(AtomicU8::new(0));
        if let Some(out) = child.stdout.take() {
            let percent = percent.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(out).lines().map_while(Result::ok) {
                    if let Some(p) = parse_progress(&line) {
                        percent.store(p, Ordering::Relaxed);
                    }
                }
            });
        }
        log::info!("launcher: preparing the graphics for {needs}");
        Ok(Self { child, percent })
    }

    /// How much is done, in percent; `None` once the process has ended,
    /// whichever way it did: the game builds what is missing itself.
    pub(super) fn percent(&mut self) -> Option<u8> {
        match self.child.try_wait() {
            Ok(None) => Some(self.percent.load(Ordering::Relaxed)),
            Ok(Some(status)) => {
                log::info!("launcher: graphics preparation ended ({status})");
                None
            }
            Err(_) => None,
        }
    }

    /// Tell the process to stop: it finishes the pipeline it is on, keeps
    /// what it has built and ends.
    pub(super) fn stop(mut self) {
        drop(self.child.stdin.take());
        std::thread::spawn(move || {
            let _ = self.child.wait();
        });
    }
}

fn parse_progress(line: &str) -> Option<u8> {
    let p: u8 = line.strip_prefix(PROGRESS)?.trim().parse().ok()?;
    Some(p.min(100))
}

/// The preparing process: `legaia-engine prepare-graphics`.
pub(crate) fn run(needs: &str) -> Result<()> {
    std::thread::spawn(|| {
        // Nothing is ever written to it: this returns when the launcher
        // stops the preparation, or has gone.
        let _ = std::io::stdin().read(&mut [0u8; 1]);
        // Leaves the driver before the process ends, and keeps the cache.
        crate::window::exit_process(0);
    });
    let mut shown = None;
    legaia_engine_render::Renderer::prepare_pipelines(needs, |built, total| {
        let percent = built * 100 / total.max(1);
        if shown != Some(percent) {
            shown = Some(percent);
            // The launcher may be gone: nothing to tell it then.
            let _ = writeln!(std::io::stdout(), "{PROGRESS}{percent}");
        }
    })?;
    // As a run with a window ends: not through the driver's destructors.
    crate::window::exit_process(0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn progress_lines_read_as_a_percentage() {
        assert_eq!(super::parse_progress("prepared 42"), Some(42));
        assert_eq!(super::parse_progress("prepared 250"), Some(100));
        assert_eq!(super::parse_progress("[INFO] prepared 42"), None);
        assert_eq!(super::parse_progress("prepared x"), None);
    }
}
