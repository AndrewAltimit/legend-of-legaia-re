//! A panic on any thread of a running game ends the game.
//!
//! The play window runs code of ours on threads it does not own - the audio
//! mixer inside cpal's output callback, the rumble writer - and a panic
//! there kills only that thread: the window plays on, silent or deaf to the
//! pad, and the launcher waiting on the process never learns anything
//! happened. With [`install`], the panic message prints as usual (the
//! launcher's log picks it up, `failure_detail`) and the process aborts,
//! which the launcher reports as a crash.
//!
//! The exception is a panic of the controller library itself, and of nothing
//! of ours around it: the reader recovers from that one
//! (`legaia_engine_controllers::fault`).
//!
//! What this is not about: a `kill -SEGV` / `kill -ABRT` sent to a running
//! game can be survived, and that is not a hang. The Rust runtime's
//! stack-overflow handler owns SIGSEGV and, for a signal that is not a guard
//! page fault, restores the default action and returns (a real fault then
//! faults again and kills the process; a sent one is simply spent). NVIDIA's
//! shader compiler (`libnvidia-gpucomp`) installs a SIGABRT handler of its
//! own the first time it compiles a shader with no disk cache to read; a real
//! `abort()` still ends the process, since glibc re-raises with the default
//! action when a handler returns.

/// Whether a panic on the thread named `name` should end the process: any
/// thread but the main one, whose panic already unwinds out of `main` and
/// exits with status 101.
pub(crate) fn is_fatal(name: Option<&str>) -> bool {
    name != Some("main")
}

/// Make a panic on any non-main thread abort the process, after the
/// standard hook has printed it.
pub(crate) fn install() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // The controller reader opens its library again (`GamepadHost`).
        if legaia_engine_controllers::fault::contain(info) {
            return;
        }
        default(info);
        // A launcher-started desktop game leaves the place it was at, which
        // the launcher offers to continue (`launcher::write_crash_copy`).
        crate::launcher::write_crash_copy();
        if is_fatal(std::thread::current().name()) {
            eprintln!("Error: a game thread panicked; the game stops so the crash is reported");
            std::process::abort();
        }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_non_main_thread_panic_is_fatal() {
        assert!(!is_fatal(Some("main")));
        assert!(is_fatal(Some("cpal_alsa_out")));
        assert!(is_fatal(None));
    }

    /// The child half of the test below: installs the hook and panics on
    /// a spawned thread while the main thread waits forever.
    #[test]
    fn child_panics_on_a_background_thread() {
        if std::env::var_os("LEGAIA_FATAL_PANIC_CHILD").is_none() {
            return;
        }
        install();
        if std::env::var_os("LEGAIA_FATAL_PANIC_COPY").is_some() {
            crate::launcher::publish_crash_copy(Some(b"the game as it stood".to_vec()));
        }
        let name = std::env::var("LEGAIA_FATAL_PANIC_THREAD").unwrap_or("audio".into());
        let library = name == "gilrs";
        let thread = std::thread::Builder::new()
            .name(name)
            .spawn(|| panic!("mixer index out of range"))
            .unwrap();
        if library {
            assert!(thread.join().is_err());
            println!("the game goes on");
            return;
        }
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }

    /// A background-thread panic ends the process instead of leaving the
    /// main thread running.
    #[cfg(unix)]
    #[test]
    fn a_background_thread_panic_ends_the_process() {
        use std::os::unix::process::ExitStatusExt;
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "app::fatal_panic::tests::child_panics_on_a_background_thread",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("LEGAIA_FATAL_PANIC_CHILD", "1")
            .output()
            .unwrap();
        assert_eq!(out.status.signal(), Some(6), "{out:?}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains("mixer index out of range"), "{err}");
    }

    /// A panic of the controller library is not ours: the process goes on.
    #[test]
    fn a_controller_library_panic_does_not_end_the_process() {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "app::fatal_panic::tests::child_panics_on_a_background_thread",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("LEGAIA_FATAL_PANIC_CHILD", "1")
            .env("LEGAIA_FATAL_PANIC_THREAD", "gilrs")
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(said.contains("the game goes on"), "{said}");
    }

    /// A crash of a launcher-started game leaves the copy it held, in the
    /// directory it runs in, for the launcher to offer.
    #[cfg(unix)]
    #[test]
    fn a_panic_writes_the_held_copy() {
        let dir = tempfile::tempdir().unwrap();
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "app::fatal_panic::tests::child_panics_on_a_background_thread",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("LEGAIA_FATAL_PANIC_CHILD", "1")
            .env("LEGAIA_FATAL_PANIC_COPY", "1")
            .current_dir(dir.path())
            .output()
            .unwrap();
        let kept = std::fs::read(dir.path().join(crate::launcher::INTERRUPTED_SAVE));
        assert_eq!(
            kept.ok().as_deref(),
            Some(&b"the game as it stood"[..]),
            "{out:?}"
        );
    }
}
