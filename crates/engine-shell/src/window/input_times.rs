//! When a controller's buttons reach the game, for measuring input delay.
//!
//! `LEGAIA_DIAG_INPUT_TIMES=1` prints a line to stderr for every pad word that
//! differs from the last: `input poll <ns> <word>` as the window reads the
//! controllers, `input tick <ns> <word>` as a tick is given the word. The time
//! is `CLOCK_MONOTONIC`, which `scripts/profile/input-delay` compares with
//! its imitated pad's and its imitated display's. Nothing on Windows.

use std::sync::OnceLock;

/// Where the word was seen.
#[derive(Clone, Copy)]
pub(super) enum Seen {
    Poll,
    Tick,
}

/// Note `word` seen at `at`.
pub(super) fn note(at: Seen, word: u16) {
    static ON: OnceLock<bool> = OnceLock::new();
    if *ON.get_or_init(|| std::env::var_os("LEGAIA_DIAG_INPUT_TIMES").is_some()) {
        print(at, word);
    }
}

#[cfg(unix)]
fn print(at: Seen, word: u16) {
    use std::sync::atomic::{AtomicU32, Ordering};
    static LAST: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
    if LAST[at as usize].swap(u32::from(word), Ordering::Relaxed) == u32::from(word) {
        return;
    }
    let mut t = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `t` is a valid timespec to write to.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t) };
    let name = match at {
        Seen::Poll => "poll",
        Seen::Tick => "tick",
    };
    eprintln!("input {name} {}{:09} {word:04x}", t.tv_sec, t.tv_nsec);
}

#[cfg(not(unix))]
fn print(_: Seen, _: u16) {}
