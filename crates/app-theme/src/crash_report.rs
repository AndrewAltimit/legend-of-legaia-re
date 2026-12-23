//! The file a crash leaves: what stopped the program and where, on which
//! version, system and graphics driver.
//!
//! [`install`] is called once, early in `main`. From then on a panic on any
//! thread writes `<program>-crash.txt` into the program's data folder: the
//! message, the source line, the thread and a backtrace. On Windows a native
//! fault (an access violation in a driver, a stack overflow) writes it too,
//! with the exception's name, the module and offset it happened at and the
//! calls that led there; it goes through `SetUnhandledExceptionFilter` and
//! leaves the process to end as it would have. Two endings pass no filter and
//! leave no file: the system's own heap-corruption check and `abort`, both a
//! fail-fast. A native fault elsewhere is the signal the launcher names.
//!
//! The next crash replaces the file. A program that shows it takes it with
//! [`take`], so one crash is told once.
//!
//! The Windows path allocates nothing of its own: the heap may be what broke.

use std::format;
use std::path::{Path, PathBuf};
use std::string::{String, ToString};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

struct Setup {
    program: &'static str,
    version: &'static str,
    file: PathBuf,
}

static SETUP: OnceLock<Setup> = OnceLock::new();
static GPU: Mutex<Option<String>> = Mutex::new(None);

/// The name of the file `program`'s crash is written to.
pub fn file_name(program: &str) -> String {
    format!("{program}-crash.txt")
}

/// Write a crash of this process into `dir` (made if missing). The panic hook
/// in place keeps running first, so the message prints as before. A second
/// call changes nothing.
pub fn install(program: &'static str, version: &'static str, dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
    let file = dir.join(file_name(program));
    #[cfg(windows)]
    let wide = native::wide(&file);
    let setup = Setup {
        program,
        version,
        file,
    };
    if SETUP.set(setup).is_err() {
        return;
    }
    let before = std::panic::take_hook();
    std::panic::set_hook(std::boxed::Box::new(move |info| {
        before(info);
        write_panic(info);
    }));
    #[cfg(windows)]
    native::install(wide, &header());
}

/// Name the graphics adapter and its driver for the report.
pub fn set_gpu(line: &str) {
    *GPU.lock().unwrap_or_else(PoisonError::into_inner) = Some(line.to_string());
    #[cfg(windows)]
    if SETUP.get().is_some() {
        native::set_header(&header());
    }
}

/// The report `program` left in `dir`, if its last crash has not been taken
/// yet, kept as `<program>-last-crash.txt`: the path to show or open.
pub fn take(program: &str, dir: &Path) -> Option<PathBuf> {
    let from = dir.join(file_name(program));
    if !from.is_file() {
        return None;
    }
    let to = dir.join(format!("{program}-last-crash.txt"));
    match std::fs::rename(&from, &to) {
        Ok(()) => Some(to),
        Err(_) => Some(from),
    }
}

/// The report's `What:` line, for a one-line message.
pub fn what(report: &str) -> Option<&str> {
    report.lines().find_map(|l| l.strip_prefix("What: "))
}

fn header() -> String {
    let Some(s) = SETUP.get() else {
        return String::new();
    };
    // Not a blocking lock: the thread that panicked may hold it.
    let gpu = match GPU.try_lock() {
        Ok(g) => g.clone(),
        Err(_) => None,
    };
    format!(
        "Program: {} {}\nSystem: {} {}\nGraphics: {}\n",
        s.program,
        s.version,
        std::env::consts::OS,
        std::env::consts::ARCH,
        gpu.as_deref().unwrap_or("not started yet")
    )
}

fn write_panic(info: &std::panic::PanicHookInfo<'_>) {
    let Some(s) = SETUP.get() else { return };
    let message = info
        .payload()
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
        .unwrap_or("(no message)");
    let place = info
        .location()
        .map_or_else(|| "unknown".into(), ToString::to_string);
    let thread = std::thread::current();
    let mut text = format!(
        "{}Time: {}\nWhat: {}\nWhere: {place}\nThread: {}\n",
        header(),
        utc(SystemTime::now()),
        message.replace('\n', " "),
        thread.name().unwrap_or("unnamed"),
    );
    // Written before the backtrace is taken: reading the symbols of a large
    // program takes a while, and the player may not wait for it.
    if std::fs::write(&s.file, cut_home(&text)).is_err() {
        return;
    }
    std::eprintln!("Crash report: {}", s.file.display());
    text.push_str(&format!(
        "\nBacktrace:\n{}\n",
        std::backtrace::Backtrace::force_capture()
    ));
    let _ = std::fs::write(&s.file, cut_home(&text));
}

/// `text` without the name of the account it came from.
fn cut_home(text: &str) -> String {
    match crate::game_exit::home_folder().filter(|h| h.len() > 1) {
        Some(h) => text.replace(&h, "~"),
        None => text.to_string(),
    }
}

/// `t` as `2026-01-31 08:09:10 UTC`.
fn utc(t: SystemTime) -> Utc {
    let s = t
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs();
    // Days to a civil date, counting years from March so a leap day is the
    // last of its year.
    let z = s / 86_400 + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    Utc {
        year: yoe + era * 400 + u64::from(month <= 2),
        month,
        day: doy - (153 * mp + 2) / 5 + 1,
        secs: s % 86_400,
    }
}

struct Utc {
    year: u64,
    month: u64,
    day: u64,
    secs: u64,
}

impl std::fmt::Display for Utc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = self.secs;
        write!(
            f,
            "{}-{:02}-{:02} {:02}:{:02}:{:02} UTC",
            self.year,
            self.month,
            self.day,
            s / 3600,
            s / 60 % 60,
            s % 60
        )
    }
}

/// The Windows exceptions a player's report is likely to carry.
#[cfg(any(windows, test))]
fn exception_name(code: u32) -> &'static str {
    match code {
        0xC000_0005 => "access violation",
        0xC000_0006 => "a file or disc read failed",
        0xC000_001D => "illegal instruction",
        0xC000_0094 => "integer division by zero",
        0xC000_00FD => "stack overflow",
        0x8000_0003 => "breakpoint",
        _ => "exception",
    }
}

#[cfg(windows)]
mod native {
    use core::ffi::c_void;
    use core::fmt::Write;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::time::SystemTime;
    use std::vec::Vec;

    #[repr(C)]
    struct ExceptionRecord {
        code: u32,
        flags: u32,
        next: *mut ExceptionRecord,
        address: *mut c_void,
        parameter_count: u32,
        parameters: [usize; 15],
    }
    #[repr(C)]
    struct ExceptionPointers {
        record: *mut ExceptionRecord,
        context: *mut c_void,
    }
    type Filter = unsafe extern "system" fn(*mut ExceptionPointers) -> i32;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetUnhandledExceptionFilter(filter: Option<Filter>) -> Option<Filter>;
        fn GetCurrentThreadId() -> u32;
        fn GetModuleHandleExW(flags: u32, address: *const c_void, module: *mut *mut c_void) -> i32;
        fn GetModuleFileNameW(module: *mut c_void, name: *mut u16, len: u32) -> u32;
        fn RtlCaptureStackBackTrace(
            skip: u32,
            count: u32,
            frames: *mut *mut c_void,
            hash: *mut u32,
        ) -> u16;
        fn CreateFileW(
            name: *const u16,
            access: u32,
            share: u32,
            security: *const c_void,
            disposition: u32,
            flags: u32,
            template: *mut c_void,
        ) -> *mut c_void;
        fn WriteFile(
            file: *mut c_void,
            data: *const u8,
            len: u32,
            written: *mut u32,
            overlapped: *mut c_void,
        ) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
        fn GetStdHandle(which: u32) -> *mut c_void;
    }

    const CONTINUE_SEARCH: i32 = 0;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const SHARE_READ: u32 = 1;
    const CREATE_ALWAYS: u32 = 2;
    const NORMAL: u32 = 0x80;
    const STDERR: u32 = -12i32 as u32;
    /// By an address inside the module, without taking a reference to it.
    const FROM_ADDRESS_UNCOUNTED: u32 = 4 | 2;

    /// Text built without the heap; what does not fit is left out.
    struct Text<const N: usize> {
        bytes: [u8; N],
        len: usize,
    }
    impl<const N: usize> Text<N> {
        const fn new() -> Self {
            Self {
                bytes: [0; N],
                len: 0,
            }
        }
        fn as_bytes(&self) -> &[u8] {
            &self.bytes[..self.len]
        }
    }
    impl<const N: usize> Write for Text<N> {
        fn write_str(&mut self, s: &str) -> core::fmt::Result {
            let n = s.len().min(N - self.len);
            self.bytes[self.len..self.len + n].copy_from_slice(&s.as_bytes()[..n]);
            self.len += n;
            Ok(())
        }
    }

    static PATH: Mutex<Vec<u16>> = Mutex::new(Vec::new());
    static HEADER: Mutex<Text<1024>> = Mutex::new(Text::new());
    static MAIN: AtomicU32 = AtomicU32::new(0);
    static BUSY: AtomicBool = AtomicBool::new(false);

    pub(super) fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain([0]).collect()
    }

    pub(super) fn set_header(text: &str) {
        if let Ok(mut h) = HEADER.lock() {
            h.len = 0;
            let _ = h.write_str(text);
        }
    }

    pub(super) fn install(path: Vec<u16>, header: &str) {
        if let Ok(mut p) = PATH.lock() {
            *p = path;
        }
        set_header(header);
        // SAFETY: plain calls; the filter is a function of this program.
        unsafe {
            MAIN.store(GetCurrentThreadId(), Ordering::Relaxed);
            SetUnhandledExceptionFilter(Some(filter));
        }
    }

    /// `address` as the module file it is in and the offset from its start.
    fn place(out: &mut impl Write, address: *const c_void) {
        let mut module = core::ptr::null_mut();
        let mut name = [0u16; 512];
        // SAFETY: the out pointers are locals of the sizes given.
        let len = unsafe {
            if GetModuleHandleExW(FROM_ADDRESS_UNCOUNTED, address, &mut module) == 0 {
                let _ = writeln!(out, "{address:p} (in no module)");
                return;
            }
            GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) as usize
        };
        let name = &name[..len.min(name.len())];
        let start = name
            .iter()
            .rposition(|&c| c == u16::from(b'\\'))
            .map_or(0, |i| i + 1);
        for c in char::decode_utf16(name[start..].iter().copied()) {
            let _ = out.write_char(c.unwrap_or('?'));
        }
        let _ = writeln!(out, "+0x{:x}", (address as usize) - (module as usize));
    }

    unsafe extern "system" fn filter(info: *mut ExceptionPointers) -> i32 {
        // Once: a fault in here must end the process, not come back.
        if BUSY.swap(true, Ordering::Relaxed) {
            return CONTINUE_SEARCH;
        }
        // SAFETY: Windows passes valid pointers for the length of the call.
        let Some(record) = (unsafe { info.as_ref().and_then(|i| i.record.as_ref()) }) else {
            return CONTINUE_SEARCH;
        };
        let mut out = Text::<4096>::new();
        if let Ok(h) = HEADER.try_lock() {
            let head = core::str::from_utf8(h.as_bytes()).unwrap_or("");
            let _ = out.write_str(head);
        }
        let _ = writeln!(out, "Time: {}", super::utc(SystemTime::now()));
        let _ = write!(
            out,
            "What: {} (0x{:08X})",
            super::exception_name(record.code),
            record.code
        );
        if record.code == 0xC000_0005 && record.parameter_count >= 2 {
            let verb = match record.parameters[0] {
                0 => "reading",
                1 => "writing",
                _ => "running",
            };
            let _ = write!(out, " {verb} 0x{:x}", record.parameters[1]);
        }
        let _ = write!(out, "\nWhere: ");
        place(&mut out, record.address);
        // SAFETY: no arguments, no failure.
        let id = unsafe { GetCurrentThreadId() };
        if id == MAIN.load(Ordering::Relaxed) {
            let _ = writeln!(out, "Thread: main");
        } else {
            let _ = writeln!(out, "Thread: {id}");
        }
        let mut frames = [core::ptr::null_mut(); 32];
        // SAFETY: the count is the array's length.
        let n = unsafe {
            RtlCaptureStackBackTrace(
                0,
                frames.len() as u32,
                frames.as_mut_ptr(),
                core::ptr::null_mut(),
            )
        };
        let _ = writeln!(out, "\nCalls, the newest first:");
        for &f in &frames[..usize::from(n)] {
            place(&mut out, f);
        }
        write_out(out.as_bytes());
        CONTINUE_SEARCH
    }

    fn write_out(text: &[u8]) {
        let mut written = 0;
        let len = text.len() as u32;
        // SAFETY: the path ends in a zero and every buffer outlives its call.
        unsafe {
            if let Ok(path) = PATH.try_lock()
                && !path.is_empty()
            {
                let file = CreateFileW(
                    path.as_ptr(),
                    GENERIC_WRITE,
                    SHARE_READ,
                    core::ptr::null(),
                    CREATE_ALWAYS,
                    NORMAL,
                    core::ptr::null_mut(),
                );
                if file as isize != -1 {
                    WriteFile(
                        file,
                        text.as_ptr(),
                        len,
                        &mut written,
                        core::ptr::null_mut(),
                    );
                    CloseHandle(file);
                }
            }
            // The launcher keeps the game's standard error as its log.
            let err = GetStdHandle(STDERR);
            if !err.is_null() && err as isize != -1 {
                WriteFile(err, text.as_ptr(), len, &mut written, core::ptr::null_mut());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_reads_as_its_date() {
        let at = |s| utc(UNIX_EPOCH + Duration::from_secs(s)).to_string();
        assert_eq!(at(0), "1970-01-01 00:00:00 UTC");
        assert_eq!(at(951_782_400), "2000-02-29 00:00:00 UTC");
        assert_eq!(at(1_735_689_599), "2024-12-31 23:59:59 UTC");
    }

    #[test]
    fn exceptions_have_names() {
        assert_eq!(exception_name(0xC000_0005), "access violation");
        assert_eq!(exception_name(0xE06D_7363), "exception");
    }

    /// The child half of the test below.
    #[test]
    fn child_panics() {
        let Some(dir) = std::env::var_os("LEGAIA_CRASH_REPORT_CHILD") else {
            return;
        };
        install("legaia-test", "v1", Path::new(&dir));
        set_gpu("Some GPU (driver 1.2.3)");
        let _ = std::thread::Builder::new()
            .name("audio".into())
            .spawn(|| panic!("mixer index out of range"))
            .unwrap()
            .join();
    }

    /// A panic leaves a file naming all a report needs, and it is told once.
    #[test]
    fn a_panic_leaves_a_report() {
        let dir = std::env::temp_dir().join(format!("legaia-crash-{}", std::process::id()));
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "crash_report::tests::child_panics"])
            .env("LEGAIA_CRASH_REPORT_CHILD", &dir)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        let file = take("legaia-test", &dir).expect("a report");
        let text = std::fs::read_to_string(&file).unwrap();
        for want in [
            "Program: legaia-test v1\n",
            "Graphics: Some GPU (driver 1.2.3)\n",
            "Where: crates/app-theme/src/crash_report.rs:",
            "Thread: audio\n",
            "Backtrace:\n",
        ] {
            assert!(text.contains(want), "{want:?} in {text}");
        }
        assert_eq!(what(&text), Some("mixer index out of range"));
        assert_eq!(take("legaia-test", &dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The child half of the test below: a driver's kind of fault, on a
    /// thread that is not the main one.
    #[cfg(windows)]
    #[test]
    fn child_faults() {
        let Some(dir) = std::env::var_os("LEGAIA_CRASH_REPORT_FAULT_CHILD") else {
            return;
        };
        install("legaia-test", "v1", Path::new(&dir));
        set_gpu("Some GPU (driver 1.2.3)");
        let _ = std::thread::spawn(|| {
            let nowhere = std::hint::black_box(0x18usize) as *mut u32;
            // SAFETY: none; the write is the fault under test.
            unsafe { nowhere.write_volatile(1) };
        })
        .join();
    }

    /// An access violation ends the process with its own code and leaves a
    /// file naming the module and offset it happened at.
    #[cfg(windows)]
    #[test]
    fn a_native_fault_leaves_a_report() {
        let dir = std::env::temp_dir().join(format!("legaia-fault-{}", std::process::id()));
        let exe = std::env::current_exe().unwrap();
        let out = std::process::Command::new(&exe)
            .args(["--exact", "crash_report::tests::child_faults"])
            .env("LEGAIA_CRASH_REPORT_FAULT_CHILD", &dir)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(0xC000_0005_u32 as i32), "{out:?}");
        let file = take("legaia-test", &dir).expect("a report");
        let text = std::fs::read_to_string(&file).unwrap();
        let module = exe.file_name().unwrap().to_string_lossy().into_owned();
        for want in [
            "Program: legaia-test v1\n",
            "Graphics: Some GPU (driver 1.2.3)\n",
            "What: access violation (0xC0000005) writing 0x18\n",
            &format!("Where: {module}+0x"),
            "Calls, the newest first:\n",
        ] {
            assert!(text.contains(want), "{want:?} in {text}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
