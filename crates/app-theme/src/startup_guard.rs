//! A second start for a process that dies while its event loop is created.
//!
//! On an X11 display `winit` 0.30's `EventLoop::new` can die of `SIGSEGV`
//! inside libXi: it selects XInput2 raw events on the root window and only
//! then makes its first libXi call, whose lazy per-display setup reads an
//! unwritten pointer when a raw event arrives inside its round trip
//! (`docs/tooling/host-drift/pairing-frames.md` has the chain). Pointer
//! motion or a key press on the display during those few hundred microseconds
//! is the trigger, so a player moving the mouse while the game starts can hit
//! it. Nothing reaches inside `EventLoop::new` to reorder it, and the process
//! cannot unwind out of Xlib mid-reply, but it can start over: while the
//! guard is armed, `SIGSEGV` replaces the process image with a fresh copy of
//! itself (`execve` of `/proc/self/exe` with the same arguments), which keeps
//! the pid and the standard streams, so whoever launched it sees one run.
//!
//! The guard covers the event loop's creation only. A fault after it is a
//! different crash and dies as it always did; so does a fault on the last
//! allowed start, which bounds a defect that repeats.
//!
//! Every desktop program that opens a winit event loop takes it: the play
//! window and the launcher (`legaia-engine`), Legaia Explorer, and each of
//! the asset viewer's windows. A program whose event loop comes from
//! somewhere it cannot wrap would have to arm the guard around more than the
//! creation, which this module does not offer.

/// The starts already spent on this launch, carried across the `execve`.
pub const RETRY_ENV: &str = "LEGAIA_DIAG_X11_STARTUP_RETRY";

/// Fresh starts allowed after the first. Under a flood of pointer motion on
/// a private display about one start in eight dies, and runs of three deaths
/// in a row turn up within a few hundred launches.
pub const MAX_RETRIES: u32 = 5;

/// Run `f` (the event loop's creation) with the restart armed.
pub fn guarded<T>(f: impl FnOnce() -> T) -> T {
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
    {
        let armed = imp::arm();
        let out = f();
        imp::disarm(armed);
        out
    }
    #[cfg(not(all(unix, not(any(target_os = "macos", target_os = "android")))))]
    {
        f()
    }
}

/// How many times this launch has already started over.
pub fn retries_spent() -> u32 {
    std::env::var(RETRY_ENV)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
mod imp {
    use super::{MAX_RETRIES, RETRY_ENV, retries_spent};
    use std::boxed::Box;
    use std::ffi::{CString, c_char, c_int};
    use std::format;
    use std::os::unix::ffi::OsStringExt;
    use std::ptr;
    use std::sync::atomic::{AtomicPtr, Ordering};
    use std::vec::Vec;

    /// What the handler hands `execve`: built before it is armed, because a
    /// signal handler may not allocate.
    struct Image {
        argv: Vec<*const c_char>,
        envp: Vec<*const c_char>,
        _owned: Vec<CString>,
    }

    static IMAGE: AtomicPtr<Image> = AtomicPtr::new(ptr::null_mut());

    const EXE: &std::ffi::CStr = c"/proc/self/exe";
    const NOTE: &[u8] = b"[retry] died of SIGSEGV while creating the event loop (the libXi \
        first-use race against XInput2 raw events); starting once more\n";

    /// The previous `SIGSEGV` action, to put back; `None` when no restart is
    /// left or the image could not be built.
    pub(super) struct Armed(Option<libc::sigaction>);

    fn image() -> Option<Box<Image>> {
        let cstr = |b: Vec<u8>| CString::new(b).ok();
        let mut owned = Vec::new();
        for a in std::env::args_os() {
            owned.push(cstr(a.into_vec())?);
        }
        let argc = owned.len();
        if argc == 0 {
            return None;
        }
        let next = retries_spent() + 1;
        for (k, v) in std::env::vars_os() {
            if k == RETRY_ENV {
                continue;
            }
            let mut kv = k.into_vec();
            kv.push(b'=');
            kv.extend(v.into_vec());
            // A variable with an interior NUL cannot cross an exec anyway.
            if let Some(c) = cstr(kv) {
                owned.push(c);
            }
        }
        owned.push(cstr(format!("{RETRY_ENV}={next}").into_bytes())?);
        let ptrs = |s: &[CString]| -> Vec<*const c_char> {
            s.iter()
                .map(|c| c.as_ptr())
                .chain(std::iter::once(ptr::null()))
                .collect()
        };
        Some(Box::new(Image {
            argv: ptrs(&owned[..argc]),
            envp: ptrs(&owned[argc..]),
            _owned: owned,
        }))
    }

    /// Only async-signal-safe calls: `write`, `execve`, `signal`.
    extern "C" fn on_segv(_sig: c_int) {
        let image = IMAGE.load(Ordering::SeqCst);
        // SAFETY: `image` is null or the box `arm` leaked, which outlives the
        // handler's registration; its arrays are NUL-terminated and never
        // mutated after publication.
        unsafe {
            if !image.is_null() {
                libc::write(2, NOTE.as_ptr().cast(), NOTE.len());
                libc::execve(EXE.as_ptr(), (*image).argv.as_ptr(), (*image).envp.as_ptr());
            }
            // No image, or the exec failed: die of the fault as before (the
            // faulting instruction runs again under the default action).
            libc::signal(libc::SIGSEGV, libc::SIG_DFL);
        }
    }

    pub(super) fn arm() -> Armed {
        if retries_spent() >= MAX_RETRIES {
            return Armed(None);
        }
        let Some(image) = image() else {
            return Armed(None);
        };
        IMAGE.store(Box::into_raw(image), Ordering::SeqCst);
        // SAFETY: a zeroed `sigaction` is a valid one to fill; the handler is
        // async-signal-safe. `SA_NODEFER` keeps `SIGSEGV` out of the mask the
        // new image inherits, and `SA_ONSTACK` runs on the alternate stack
        // the runtime gave this thread, when it has one.
        unsafe {
            let mut act: libc::sigaction = std::mem::zeroed();
            act.sa_sigaction = on_segv as extern "C" fn(c_int) as usize;
            act.sa_flags = libc::SA_NODEFER | libc::SA_ONSTACK;
            libc::sigemptyset(&mut act.sa_mask);
            let mut old: libc::sigaction = std::mem::zeroed();
            if libc::sigaction(libc::SIGSEGV, &act, &mut old) != 0 {
                drop(Box::from_raw(IMAGE.swap(ptr::null_mut(), Ordering::SeqCst)));
                return Armed(None);
            }
            Armed(Some(old))
        }
    }

    pub(super) fn disarm(armed: Armed) {
        let Some(old) = armed.0 else { return };
        // SAFETY: `old` is the action `arm` replaced. The image is freed only
        // after the handler that reads it is gone.
        unsafe {
            libc::sigaction(libc::SIGSEGV, &old, ptr::null_mut());
            let image = IMAGE.swap(ptr::null_mut(), Ordering::SeqCst);
            if !image.is_null() {
                drop(Box::from_raw(image));
            }
        }
    }
}

#[cfg(all(test, unix, not(any(target_os = "macos", target_os = "android"))))]
mod tests {
    use super::*;
    use std::println;
    use std::process::Command;
    use std::string::{String, ToString};

    /// Set in the child this test starts; its value is the last start that
    /// faults (`0` = the first only, `9` = every one).
    const CHILD_ENV: &str = "LEGAIA_DIAG_X11_STARTUP_GUARD_TEST";

    /// The child: faults inside the guard on its early starts.
    #[test]
    fn child_faults_inside_the_guard() {
        let Some(last) = std::env::var(CHILD_ENV)
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
        else {
            return;
        };
        guarded(|| {
            if retries_spent() <= last {
                // A real fault, as the race is one: `raise` would return once
                // the action is back at its default. SAFETY: none; the read
                // of an unmapped address is the point.
                std::hint::black_box(unsafe { std::ptr::read_volatile(8 as *const u8) });
            }
        });
        println!("guard-child survived on start {}", retries_spent());
    }

    fn child(last: u32) -> std::process::Output {
        Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "startup_guard::tests::child_faults_inside_the_guard",
            ])
            .args(["--nocapture", "--test-threads=1"])
            .env(CHILD_ENV, last.to_string())
            .env_remove(RETRY_ENV)
            .output()
            .unwrap()
    }

    #[test]
    fn a_fault_inside_the_guard_starts_the_process_over() {
        let out = child(0);
        let (stdout, stderr) = (
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr),
        );
        assert!(out.status.success(), "{:?}\n{stdout}\n{stderr}", out.status);
        assert!(
            stdout.contains("guard-child survived on start 1"),
            "{stdout}"
        );
        assert_eq!(stderr.matches("[retry]").count(), 1, "{stderr}");
    }

    #[test]
    fn a_fault_that_repeats_dies_of_it_after_the_last_start() {
        use std::os::unix::process::ExitStatusExt;
        let out = child(9);
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.signal(), Some(libc::SIGSEGV), "{stderr}");
        assert_eq!(
            stderr.matches("[retry]").count(),
            MAX_RETRIES as usize,
            "{stderr}"
        );
    }

    #[test]
    fn outside_the_guard_the_previous_action_is_back() {
        // SAFETY: reading the current action only.
        let read = || unsafe {
            let mut cur: libc::sigaction = std::mem::zeroed();
            libc::sigaction(libc::SIGSEGV, std::ptr::null(), &mut cur);
            cur.sa_sigaction
        };
        let before = read();
        let inside = guarded(read);
        assert_eq!(read(), before);
        if retries_spent() < MAX_RETRIES {
            assert_ne!(inside, before);
        }
    }
}
