//! `LEGAIA_DIAG_STALL_TRACE=<file>`: one JSON line per redraw of the window,
//! for finding what holds it up (`scripts/ci/start-stall.py`).
//!
//! A line says when the redraw began and how long it held the event loop,
//! what was on the screen after it, the ticks it ran, the presses the screen
//! was handed and whether the audio mix is standing still for the game. Times
//! are Unix milliseconds, so a script that presses the keys can read them
//! against its own clock.

use super::*;
use std::io::Write;

/// The open trace. Its lines are written by a thread of their own: a write to
/// a disk that is committing its journal blocks for hundreds of milliseconds,
/// which on the event loop would be a stall of the trace's own making.
pub(super) struct StallTrace {
    out: std::sync::mpsc::Sender<String>,
}

/// What a redraw starts from.
pub(super) struct FrameStart {
    at_ms: f64,
    begun: std::time::Instant,
    tick: u64,
}

impl StallTrace {
    /// The trace the environment asks for.
    pub(super) fn from_env() -> Option<Self> {
        let path = std::env::var_os("LEGAIA_DIAG_STALL_TRACE")?;
        match std::fs::File::create(&path) {
            Ok(mut f) => {
                let (out, lines) = std::sync::mpsc::channel::<String>();
                std::thread::Builder::new()
                    .name("legaia-stall-trace".into())
                    .spawn(move || {
                        for line in lines {
                            let _ = writeln!(f, "{line}");
                        }
                    })
                    .ok()?;
                Some(Self { out })
            }
            Err(e) => {
                log::warn!("stall trace: {}: {e}", path.display());
                None
            }
        }
    }
}

impl PlayWindowApp {
    pub(super) fn stall_trace_begin(&self) -> Option<FrameStart> {
        self.stall_trace.as_ref()?;
        Some(FrameStart {
            at_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0.0, |d| d.as_secs_f64() * 1e3),
            begun: std::time::Instant::now(),
            tick: self.tick_no,
        })
    }

    pub(super) fn stall_trace_end(&mut self, start: Option<FrameStart>) {
        let Some(start) = start else { return };
        let held = start.begun.elapsed().as_secs_f64() * 1e3;
        let screen = if self.load.window.visible() {
            "loading"
        } else if self.loading_shown {
            "preparing"
        } else {
            self.screen_name()
        };
        let line = serde_json::json!({
            "t": (start.at_ms * 10.0).round() / 10.0,
            "ms": (held * 10.0).round() / 10.0,
            "screen": screen,
            "ticks": self.tick_no - start.tick,
            "took": self.prev_pad,
            "gate": self.screen_gate.is_open(),
            "music": self.session.bgm.is_some(),
            "scene": self.session.host.scene.as_ref().map(|s| s.name.as_str()),
        });
        if let Some(t) = self.stall_trace.as_mut() {
            let _ = t.out.send(line.to_string());
        }
    }
}
