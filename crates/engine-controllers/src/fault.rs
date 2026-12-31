//! Panics inside the controller library.
//!
//! gilrs unwraps the answers of system calls on a thread of its own, and
//! indexes its controller list by the id of an event that can come before the
//! controller does. Neither may end a game. [`contain`] tells such a panic
//! from any other; a program whose panic hook ends the process asks it first.
//! [`call`] runs one call into the library and returns its panic as an error.
//!
//! Only the library's own code runs inside [`call`] and on its threads, so a
//! panic of ours is never taken for one of the library's. This needs a build
//! that unwinds, which every profile of the workspace is. A panic inside a
//! callback the system makes cannot unwind and still ends the process.

use std::cell::Cell;
use std::panic::PanicHookInfo;
use std::sync::atomic::{AtomicU32, Ordering};

/// The name gilrs gives each of its threads, on every system.
pub(crate) const LIBRARY_THREAD: &str = "gilrs";

thread_local! {
    static IN_CALL: Cell<bool> = const { Cell::new(false) };
}

/// Panics on the library's threads since the program started.
static THREAD_PANICS: AtomicU32 = AtomicU32::new(0);

/// Held by each test that makes [`THREAD_PANICS`] go up or reads it.
#[cfg(test)]
pub(crate) static PANICS_IN_TESTS: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// For a panic hook: whether this panic is the controller library's. It is
/// then logged and noted for the [`Reader`](crate::Reader), and the hook has
/// nothing left to do.
pub fn contain(info: &PanicHookInfo<'_>) -> bool {
    let in_call = IN_CALL.with(Cell::get);
    if !in_call && std::thread::current().name() != Some(LIBRARY_THREAD) {
        return false;
    }
    let at = if in_call {
        "in a call"
    } else {
        "on its thread"
    };
    log::error!("gamepad: the controller library failed {at}: {info}");
    if !in_call {
        THREAD_PANICS.fetch_add(1, Ordering::SeqCst);
    }
    true
}

/// How many panics the library's threads have had.
#[cfg_attr(not(gilrs), allow(dead_code))]
pub(crate) fn thread_panics() -> u32 {
    THREAD_PANICS.load(Ordering::SeqCst)
}

/// Put [`contain`] in front of the program's panic hook, once. A hook set
/// later has to ask it by itself.
#[cfg_attr(not(gilrs), allow(dead_code))]
pub(crate) fn watch() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if !contain(info) {
                before(info);
            }
        }));
    });
}

/// The library panicked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fault;

/// Run `f`, a call into the library and nothing of ours. After a fault the
/// library must not be used again.
#[cfg_attr(not(gilrs), allow(dead_code))]
pub(crate) fn call<T>(f: impl FnOnce() -> T) -> Result<T, Fault> {
    let outer = IN_CALL.with(|c| c.replace(true));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    IN_CALL.with(|c| c.set(outer));
    result.map_err(|_| Fault)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_library_panic_is_an_error_and_ours_is_not_touched() {
        let _alone = PANICS_IN_TESTS.lock();
        watch();
        assert_eq!(call(|| 3), Ok(3));
        assert_eq!(call(|| -> i32 { panic!("a library fault") }), Err(Fault));
        assert!(!IN_CALL.with(Cell::get), "over with the call");

        let before = thread_panics();
        let run = |name: &str| {
            std::thread::Builder::new()
                .name(name.into())
                .spawn(|| panic!("on a thread"))
                .unwrap()
                .join()
                .unwrap_err();
        };
        run("audio");
        assert_eq!(thread_panics(), before, "ours goes to the program's hook");
        run(LIBRARY_THREAD);
        assert_eq!(thread_panics(), before + 1);
    }
}
