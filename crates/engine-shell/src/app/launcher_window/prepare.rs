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
//!
//! A phone app has one process, its window is never resized, and the
//! GPU-driver guard answers for a fault at the next launch
//! (`legaia_engine_render::renderer::gpu_guard`). There a thread does it, and
//! stops while the app is in the background, where the guard does not watch.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use anyhow::{Context, Result};

/// A preparation under way and how far it is.
pub(super) struct Preparing {
    by: By,
    percent: Arc<AtomicU8>,
}

/// Who prepares.
enum By {
    Process(Child),
    /// A thread, which stops at the next pipeline once `stop` is set.
    Thread {
        stop: Arc<AtomicBool>,
        thread: std::thread::JoinHandle<()>,
    },
}

/// The line the process prints as it goes on, before the percentage.
const PROGRESS: &str = "prepared ";

impl Preparing {
    /// Start preparing for `needs`
    /// ([`legaia_engine_render::Renderer::pipeline_needs`]).
    pub(super) fn start(needs: &str) -> Result<Self> {
        log::info!("launcher: preparing the graphics for {needs}");
        if crate::platform::get().is_some() {
            Self::start_thread(needs)
        } else {
            Self::start_process(needs)
        }
    }

    fn start_thread(needs: &str) -> Result<Self> {
        let percent = Arc::new(AtomicU8::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let (p, s, needs) = (percent.clone(), stop.clone(), needs.to_string());
        let thread = std::thread::Builder::new()
            .name("legaia-prepare".into())
            .spawn(move || {
                let done =
                    legaia_engine_render::Renderer::prepare_pipelines(&needs, |built, total| {
                        p.store((built * 100 / total.max(1)) as u8, Ordering::Relaxed);
                        !s.load(Ordering::Relaxed)
                    });
                match done {
                    Ok(all) => log::info!("launcher: graphics preparation ended (all: {all})"),
                    Err(e) => log::warn!("launcher: graphics preparation: {e:#}"),
                }
            })
            .context("start the graphics preparation")?;
        Ok(Self {
            by: By::Thread { stop, thread },
            percent,
        })
    }

    fn start_process(needs: &str) -> Result<Self> {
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
        Ok(Self {
            by: By::Process(child),
            percent,
        })
    }

    /// How much is done, in percent; `None` once it has ended, whichever way
    /// it did: the game builds what is missing itself.
    pub(super) fn percent(&mut self) -> Option<u8> {
        let percent = self.percent.load(Ordering::Relaxed);
        let child = match &mut self.by {
            By::Process(child) => child,
            By::Thread { thread, .. } => return (!thread.is_finished()).then_some(percent),
        };
        match child.try_wait() {
            Ok(None) => Some(percent),
            Ok(Some(status)) => {
                log::info!("launcher: graphics preparation ended ({status})");
                None
            }
            Err(_) => None,
        }
    }

    /// Tell it to stop: it finishes the pipeline it is on, keeps what it has
    /// built and ends. Does not wait for that.
    pub(super) fn stop(self) {
        match self.by {
            By::Process(mut child) => {
                drop(child.stdin.take());
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
            }
            By::Thread { stop, .. } => stop.store(true, Ordering::Relaxed),
        }
    }
}

fn parse_progress(line: &str) -> Option<u8> {
    let p: u8 = line.strip_prefix(PROGRESS)?.trim().parse().ok()?;
    Some(p.min(100))
}

/// The preparing process: `legaia-engine prepare-graphics`.
pub(crate) fn run(needs: Option<&str>) -> Result<()> {
    if needs.is_some() {
        std::thread::spawn(|| {
            // Nothing is ever written to it: this returns when the launcher
            // stops the preparation, or has gone.
            let _ = std::io::stdin().read(&mut [0u8; 1]);
            // Leaves the driver before the process ends, and keeps the cache.
            crate::window::exit_process(0);
        });
    }
    let Some(needs) = needs else {
        let n = legaia_engine_render::Renderer::prepare_every_pipeline()?;
        println!("prepared {n} pipelines");
        crate::window::exit_process(0);
    };
    let mut shown = None;
    legaia_engine_render::Renderer::prepare_pipelines(needs, |built, total| {
        let percent = built * 100 / total.max(1);
        if shown != Some(percent) {
            shown = Some(percent);
            // The launcher may be gone: nothing to tell it then.
            let _ = writeln!(std::io::stdout(), "{PROGRESS}{percent}");
        }
        true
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
