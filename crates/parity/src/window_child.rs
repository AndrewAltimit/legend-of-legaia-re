//! Spawning a `play-window` child that survives the X11 startup race.
//!
//! On an X11 display, `winit` 0.30's `EventLoop::new` selects XInput2 raw
//! pointer / key events on the root window and only then makes its first
//! libXi call (`XIQueryDevice`). That first call initialises libXi's
//! per-display state: `_XiCheckExtInit` `malloc`s the extension record and
//! fills its `vers` pointer from an `XGetExtensionVersion` round trip. A raw
//! event read off the socket inside that round trip is converted on the spot
//! (`_XEnq` -> `XInputWireToCookie` -> `wireToRawEvent`), and the converter
//! asks `_XiCheckVersion`, which dereferences the not-yet-written `vers`. When
//! the allocator handed back a recycled chunk, that is garbage and the
//! process dies with `SIGSEGV` before it has logged a line.
//!
//! Anything that moves a pointer or presses a key on the display during
//! those few hundred microseconds is enough: a person at the desktop, a
//! remote-desktop input device. The defect is in libXi (as shipped by the
//! distribution) and `winit`'s ordering, not in the engine, so the capture
//! drivers retry exactly that death once instead of reading it as a failed
//! frame. `docs/tooling/host-drift.md` carries the full account.

#[cfg(unix)]
use legaia_engine_capture::EVENT_LOOP_OPEN_MARKER;
use std::io;
use std::process::{Command, Output};

/// `SIGSEGV`'s number on every platform the window runs on.
#[cfg(unix)]
const SIGSEGV: i32 = 11;

/// Whether `out` is a child that died of the X11 startup race: killed by
/// `SIGSEGV` before its event loop was open.
pub fn died_in_startup_race(out: &Output) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        out.status.signal() == Some(SIGSEGV)
            && !String::from_utf8_lossy(&out.stderr).contains(EVENT_LOOP_OPEN_MARKER)
    }
    #[cfg(not(unix))]
    {
        let _ = out;
        false
    }
}

/// What a child prints when it leaves for want of a window or a GPU device
/// (`legaia-engine-shell`'s `window::run`).
pub const NO_WINDOW: &str = "could not open the game window";

/// Whether `out` is a child that never drew: the driver refused it a device. On
/// a card several runs share that passes (`Parent device is lost`), and a
/// caller that reads more than the frame would take what the child left
/// unwritten for an answer.
pub fn died_without_a_window(out: &Output) -> bool {
    !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(NO_WINDOW)
}

/// How often a child refused a device is started again, a pause apart.
const WINDOW_RETRIES: u32 = 3;
const WINDOW_PAUSE: std::time::Duration = std::time::Duration::from_secs(2);

/// [`Command::output`], run exactly once more (with the reason on stderr)
/// when the first child died in the X11 startup race, and up to
/// [`WINDOW_RETRIES`] times more while the driver refuses it a device. Any
/// other outcome, the last failure included, is returned as it is.
pub fn output_retrying_startup_race(cmd: &mut Command, label: &str) -> io::Result<Output> {
    output_retrying(cmd, label, WINDOW_PAUSE)
}

fn output_retrying(
    cmd: &mut Command,
    label: &str,
    pause: std::time::Duration,
) -> io::Result<Output> {
    let mut out = cmd.output()?;
    if died_in_startup_race(&out) {
        eprintln!(
            "[retry] {label}: play-window died of SIGSEGV before its event loop opened (the \
             libXi first-use race against XInput2 raw events, docs/tooling/host-drift.md); \
             running it once more"
        );
        out = cmd.output()?;
    }
    for _ in 0..WINDOW_RETRIES {
        if !died_without_a_window(&out) {
            break;
        }
        eprintln!("[retry] {label}: play-window got no window or GPU device; running it again");
        std::thread::sleep(pause);
        out = cmd.output()?;
    }
    Ok(out)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::process::ExitStatusExt;
    use std::process::ExitStatus;

    fn output(status: ExitStatus, stderr: &str) -> Output {
        Output {
            status,
            stdout: Vec::new(),
            stderr: stderr.as_bytes().to_vec(),
        }
    }

    #[test]
    fn a_segfault_before_the_marker_is_the_startup_race() {
        // A raw wait status of 11 is "killed by signal 11, no core flag".
        assert!(died_in_startup_race(&output(
            ExitStatus::from_raw(SIGSEGV),
            ""
        )));
        // With the core-dump bit set (0x80), as the CI runner reports it.
        assert!(died_in_startup_race(&output(
            ExitStatus::from_raw(SIGSEGV | 0x80),
            ""
        )));
    }

    #[test]
    fn a_segfault_after_the_marker_is_not_retried() {
        let stderr = format!("[INFO] {EVENT_LOOP_OPEN_MARKER}\n[INFO] scene entered\n");
        assert!(!died_in_startup_race(&output(
            ExitStatus::from_raw(SIGSEGV),
            &stderr
        )));
    }

    #[test]
    fn other_exits_are_not_retried() {
        // Exit code 1 (wait status 1 << 8) and SIGABRT (6).
        assert!(!died_in_startup_race(&output(
            ExitStatus::from_raw(1 << 8),
            ""
        )));
        assert!(!died_in_startup_race(&output(ExitStatus::from_raw(6), "")));
        assert!(!died_in_startup_race(&output(ExitStatus::from_raw(0), "")));
    }

    #[test]
    fn a_child_that_dies_twice_is_returned_after_one_retry() {
        // `kill -SEGV $$` dies of SIGSEGV with no marker on stderr: the
        // startup-race shape, every time. Each run appends a line, so the
        // file counts the launches: one retry, then the death is returned.
        let runs = std::env::temp_dir().join(format!(
            "legaia-window-child-retry-{}.txt",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&runs);
        let mut cmd = Command::new("sh");
        cmd.arg("-c")
            .arg("echo run >> \"$1\"; kill -SEGV $$")
            .arg("sh")
            .arg(&runs);
        let out = output_retrying_startup_race(&mut cmd, "test").expect("spawn sh");
        let launches = std::fs::read_to_string(&runs).unwrap_or_default();
        let _ = std::fs::remove_file(&runs);
        assert_eq!(out.status.signal(), Some(SIGSEGV));
        assert_eq!(launches.lines().count(), 2, "exactly one retry");
    }

    /// A child the driver refuses a device is started again until one draws,
    /// and one refused every time is handed back as the failure it is.
    #[test]
    fn a_child_without_a_device_is_started_again() {
        let launches = |ok_on: usize| {
            let runs = std::env::temp_dir().join(format!(
                "legaia-window-child-device-{}-{ok_on}.txt",
                std::process::id()
            ));
            let _ = std::fs::remove_file(&runs);
            let mut cmd = Command::new("sh");
            cmd.arg("-c")
                .arg(format!(
                    "echo run >> \"$1\"; [ $(wc -l < \"$1\") -ge {ok_on} ] && exit 0; \
                     echo 'Error: {NO_WINDOW}: x' >&2; exit 1"
                ))
                .arg("sh")
                .arg(&runs);
            let out = output_retrying(&mut cmd, "test", std::time::Duration::ZERO).expect("spawn");
            let n = std::fs::read_to_string(&runs).unwrap_or_default();
            let _ = std::fs::remove_file(&runs);
            (n.lines().count(), out.status.success())
        };
        assert_eq!(launches(1), (1, true));
        assert_eq!(launches(3), (3, true));
        assert_eq!(launches(99), (1 + WINDOW_RETRIES as usize, false));
    }
}
