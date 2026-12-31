//! The controllers' motors on the desktop.
//!
//! gilrs has a force-feedback server of its own, which this window leaves off:
//! it writes a level to every rumble-capable controller each 50 ms from the
//! moment the library opens, zero or not, and its thread and the controllers
//! it holds outlive the `Gilrs` that started them. A wireless controller takes
//! those writes over the link its buttons come in on.
//!
//! [`Motors`] writes when a level changes and at no other time but one: a
//! Linux effect has a length, so a level that holds is written again before it
//! runs out. Its thread starts with the first rumble, so a game with vibration
//! off never opens a controller for writing. The writes run on that thread
//! because a driver may take a while to answer one.
//!
//! The motors stop when the level does, when the window has not said the level
//! for [`STALE`] (a load, a window that draws nothing), and when the host is
//! dropped. A process that dies takes its Linux effects with it.

use legaia_engine_system::rumble::RumbleFrame;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// The least time between two writes, and so the shortest pulse: gilrs' own
/// step, and what a wireless controller keeps up with. The first level after a
/// rest is written at once.
const STEP: Duration = Duration::from_millis(50);
/// A level nobody has repeated for this long is over.
const STALE: Duration = Duration::from_millis(500);
/// When a level that holds is written again: before a Linux effect runs out
/// (`device::LASTS`).
const AGAIN: Duration = Duration::from_secs(4);
/// How long the way out waits for the motors to stop.
const LAST_WRITE: Duration = Duration::from_millis(300);

/// A connected controller that can rumble, as gilrs knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(super) struct RumblePad {
    pub(super) name: String,
    pub(super) vendor: Option<u16>,
    pub(super) product: Option<u16>,
}

/// The motors' levels, strong and weak.
type Level = [u16; 2];

fn level(frame: RumbleFrame) -> Level {
    [frame.strong, frame.weak].map(|v| (v.clamp(0.0, 1.0) * f32::from(u16::MAX)) as u16)
}

/// What the window tells the writing thread.
struct Said {
    level: Level,
    at: Instant,
    /// The controllers, when they are not the ones it has open.
    pads: Option<Vec<RumblePad>>,
    over: bool,
    /// The thread has stopped the motors and is gone.
    done: bool,
}

struct Shared {
    said: Mutex<Said>,
    changed: Condvar,
}

impl Shared {
    fn said(&self) -> MutexGuard<'_, Said> {
        self.said.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Every connected controller's motors.
pub(super) struct Motors {
    shared: Arc<Shared>,
}

impl Motors {
    /// The motors of `pads`; `None` when the thread does not start.
    pub(super) fn start(pads: Vec<RumblePad>) -> Option<Self> {
        Self::start_with(pads, device::open)
    }

    fn start_with<M: Motor + 'static>(
        pads: Vec<RumblePad>,
        open: impl Fn(&[RumblePad]) -> Vec<M> + Send + 'static,
    ) -> Option<Self> {
        let shared = Arc::new(Shared {
            said: Mutex::new(Said {
                level: [0; 2],
                at: Instant::now(),
                pads: Some(pads),
                over: false,
                done: false,
            }),
            changed: Condvar::new(),
        });
        let theirs = shared.clone();
        std::thread::Builder::new()
            .name("rumble".into())
            .spawn(move || write_levels(&theirs, open))
            .map_err(|e| log::warn!("gamepad: rumble unavailable ({e})"))
            .ok()?;
        Some(Self { shared })
    }

    /// The levels from now on. Called every frame, changed or not: a level
    /// that is not repeated ends ([`STALE`]).
    pub(super) fn set(&self, frame: RumbleFrame) {
        let new = level(frame);
        let mut said = self.shared.said();
        let ended = said.at.elapsed() >= STALE;
        said.at = Instant::now();
        if said.level != new || ended {
            said.level = new;
            self.shared.changed.notify_all();
        }
    }

    /// The controllers connected now.
    pub(super) fn set_pads(&self, pads: Vec<RumblePad>) {
        self.shared.said().pads = Some(pads);
        self.shared.changed.notify_all();
    }
}

impl Drop for Motors {
    fn drop(&mut self) {
        let mut said = self.shared.said();
        said.over = true;
        self.shared.changed.notify_all();
        // Bounded: a driver that does not answer must not hold the game's end.
        let _ = self
            .shared
            .changed
            .wait_timeout_while(said, LAST_WRITE, |s| !s.done);
    }
}

/// One controller's motors, still when it is dropped.
trait Motor {
    fn set(&mut self, level: Level);
}

fn write_levels<M: Motor>(shared: &Shared, open: impl Fn(&[RumblePad]) -> Vec<M>) {
    let mut motors: Vec<M> = Vec::new();
    let mut on: Level = [0; 2];
    let mut wrote: Option<Instant> = None;
    let mut said = shared.said();
    loop {
        if said.over {
            break;
        }
        if let Some(pads) = said.pads.take() {
            drop(said);
            motors.iter_mut().for_each(|m| m.set([0; 2]));
            motors = open(&pads);
            on = [0; 2];
            said = shared.said();
            continue;
        }
        let now = Instant::now();
        let fresh = now.duration_since(said.at) < STALE;
        let want = if fresh { said.level } else { [0; 2] };
        let due = match wrote {
            _ if want == on && on == [0; 2] => None,
            Some(w) if want == on => Some(w + AGAIN),
            Some(w) => Some(w + STEP),
            None => Some(now),
        };
        match due {
            Some(due) if due <= now => {
                drop(said);
                motors.iter_mut().for_each(|m| m.set(want));
                on = want;
                wrote = Some(Instant::now());
                said = shared.said();
            }
            // Nothing runs and nothing is asked for: until the window calls.
            None => {
                said = (shared.changed.wait(said)).unwrap_or_else(|e| e.into_inner());
            }
            Some(due) => {
                // A level that runs also ends when it goes stale.
                let until = due.min(said.at + STALE).max(now + Duration::from_millis(1));
                said = (shared.changed.wait_timeout(said, until - now))
                    .unwrap_or_else(|e| e.into_inner())
                    .0;
            }
        }
    }
    drop(said);
    motors.iter_mut().for_each(|m| m.set([0; 2]));
    drop(motors);
    shared.said().done = true;
    shared.changed.notify_all();
}

/// Linux: the controller's event device, written as gilrs would. gilrs does
/// not say which device a controller is, so it is found by name and ids; two
/// controllers of one kind find the same two devices, and both rumble.
#[cfg(target_os = "linux")]
mod device {
    use super::{Level, RumblePad};
    use std::fs::{File, OpenOptions, read_to_string};
    use std::io::{self, Write};
    use std::os::fd::AsRawFd;
    use std::path::Path;
    use std::time::Duration;

    /// How long the kernel plays an effect nobody writes again.
    const LASTS: Duration = Duration::from_secs(5);
    const EV_FF: u16 = 0x15;
    const FF_RUMBLE: u16 = 0x50;
    /// `EVIOCSFF`, `_IOW('E', 0x80, struct ff_effect)`.
    const EVIOCSFF: u32 =
        (1 << 30) | ((size_of::<libc::ff_effect>() as u32) << 16) | ((b'E' as u32) << 8) | 0x80;

    pub(super) fn open(pads: &[RumblePad]) -> Vec<Motor> {
        let Ok(dir) = std::fs::read_dir("/sys/class/input") else {
            return Vec::new();
        };
        (dir.flatten())
            .filter(|e| e.file_name().to_string_lossy().starts_with("event"))
            .filter(|e| is_one_of(&e.path().join("device"), pads))
            .filter_map(|e| {
                let path = Path::new("/dev/input").join(e.file_name());
                (OpenOptions::new().write(true).open(&path))
                    .map_err(|e| log::warn!("gamepad: rumble unavailable on {path:?} ({e})"))
                    .ok()
            })
            .map(|file| Motor { file, effect: -1 })
            .collect()
    }

    /// Whether the input device `sys` can rumble and is one of `pads`.
    fn is_one_of(sys: &Path, pads: &[RumblePad]) -> bool {
        let text = |f: &str| read_to_string(sys.join(f)).unwrap_or_default();
        let id = |f: &str| u16::from_str_radix(text(f).trim(), 16).ok();
        let (name, vendor, product) = (text("name"), id("id/vendor"), id("id/product"));
        rumbles(&text("capabilities/ff"))
            && pads.iter().any(|p| {
                p.name.trim() == name.trim()
                    && p.vendor.is_none_or(|v| Some(v) == vendor)
                    && p.product.is_none_or(|v| Some(v) == product)
            })
    }

    /// `FF_RUMBLE` in sysfs' capability words, the highest first and each a
    /// `long`.
    pub(super) fn rumbles(words: &str) -> bool {
        let bits = usize::BITS as usize;
        (words
            .split_whitespace()
            .rev()
            .nth(FF_RUMBLE as usize / bits))
        .and_then(|w| u64::from_str_radix(w, 16).ok())
        .is_some_and(|w| w >> (FF_RUMBLE as usize % bits) & 1 != 0)
    }

    pub(super) struct Motor {
        file: File,
        /// The kernel's number for this effect, `-1` until the first write.
        /// Closing the file ends the effect.
        effect: i16,
    }

    impl super::Motor for Motor {
        fn set(&mut self, level: Level) {
            let done = if level != [0; 2] {
                self.upload(level).and_then(|()| self.play(1))
            } else if self.effect >= 0 {
                self.play(0)
            } else {
                Ok(())
            };
            if let Err(e) = done {
                // A controller that has just left says so here too.
                log::debug!("gamepad: rumble: {e}");
            }
        }
    }

    impl Motor {
        fn upload(&mut self, [strong, weak]: Level) -> io::Result<()> {
            // SAFETY: plain numbers, for which all zeroes is a value.
            let mut effect: libc::ff_effect = unsafe { std::mem::zeroed() };
            effect.type_ = FF_RUMBLE;
            effect.id = self.effect;
            effect.replay.length = LASTS.as_millis() as u16;
            // The union's `struct ff_rumble_effect`: two u16.
            // SAFETY: the union is larger than two u16 and aligned for them.
            unsafe { (&raw mut effect.u).cast::<[u16; 2]>().write([strong, weak]) };
            // SAFETY: EVIOCSFF reads and writes the `ff_effect` it is given.
            let r = unsafe { libc::ioctl(self.file.as_raw_fd(), EVIOCSFF as _, &mut effect) };
            if r < 0 {
                return Err(io::Error::last_os_error());
            }
            self.effect = effect.id;
            Ok(())
        }

        fn play(&mut self, value: i32) -> io::Result<()> {
            // SAFETY: plain numbers, for which all zeroes is a value.
            let mut event: libc::input_event = unsafe { std::mem::zeroed() };
            event.type_ = EV_FF;
            event.code = self.effect as u16;
            event.value = value;
            // SAFETY: `input_event` has no padding on Linux, and the slice
            // does not outlive it.
            let bytes = unsafe {
                std::slice::from_raw_parts((&raw const event).cast::<u8>(), size_of_val(&event))
            };
            self.file.write_all(bytes)
        }
    }
}

/// Windows: `Windows.Gaming.Input`, as gilrs would. A vibration stays until
/// it is set again.
#[cfg(windows)]
mod device {
    use super::{Level, RumblePad};
    use windows::Gaming::Input::{Gamepad, GamepadVibration, RawGameController};

    pub(super) struct Motor(Gamepad);

    pub(super) fn open(_: &[RumblePad]) -> Vec<Motor> {
        // By index and not by iterator, which faults under Steam
        // (gilrs-project/gilrs#132).
        let Ok(all) = RawGameController::RawGameControllers() else {
            return Vec::new();
        };
        (0..all.Size().unwrap_or(0))
            .filter_map(|i| Gamepad::FromGameController(&all.GetAt(i).ok()?).ok())
            .map(Motor)
            .collect()
    }

    impl super::Motor for Motor {
        fn set(&mut self, level: Level) {
            let [strong, weak] = level.map(|v| f64::from(v) / f64::from(u16::MAX));
            if let Err(e) = self.0.SetVibration(GamepadVibration {
                LeftMotor: strong,
                RightMotor: weak,
                LeftTrigger: 0.0,
                RightTrigger: 0.0,
            }) {
                log::debug!("gamepad: rumble: {e}");
            }
        }
    }
}

/// gilrs reports no controller that rumbles anywhere else.
#[cfg(not(any(target_os = "linux", windows)))]
mod device {
    use super::{Level, RumblePad};

    pub(super) struct Motor;

    pub(super) fn open(_: &[RumblePad]) -> Vec<Motor> {
        Vec::new()
    }

    impl super::Motor for Motor {
        fn set(&mut self, _: Level) {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Default)]
    struct Log(Arc<Mutex<Vec<(Instant, Level)>>>);

    impl Motor for Log {
        fn set(&mut self, level: Level) {
            self.0.lock().unwrap().push((Instant::now(), level));
        }
    }

    impl Log {
        fn levels(&self) -> Vec<Level> {
            self.0.lock().unwrap().iter().map(|w| w.1).collect()
        }
    }

    fn motors() -> (Motors, Log) {
        let log = Log::default();
        let theirs = log.clone();
        let m = Motors::start_with(Vec::new(), move |_| vec![theirs.clone()]).unwrap();
        (m, log)
    }

    /// `frames` of `level`, 60 a second.
    fn hold(m: &Motors, strong: f32, frames: u32) {
        for _ in 0..frames {
            m.set(RumbleFrame { strong, weak: 0.0 });
            std::thread::sleep(Duration::from_millis(16));
        }
    }

    const FULL: Level = [u16::MAX, 0];

    #[test]
    fn an_idle_controller_is_never_written_to() {
        let (m, log) = motors();
        hold(&m, 0.0, 20);
        assert!(log.levels().is_empty());
    }

    #[test]
    fn a_level_is_written_once_and_a_one_frame_pulse_is_not_lost() {
        let (m, log) = motors();
        hold(&m, 1.0, 15);
        assert_eq!(log.levels(), [FULL]);
        hold(&m, 0.0, 10);
        assert_eq!(log.levels(), [FULL, [0; 2]]);
        hold(&m, 1.0, 1);
        hold(&m, 0.0, 10);
        assert_eq!(log.levels(), [FULL, [0; 2], FULL, [0; 2]]);
        let w = log.0.lock().unwrap();
        assert!(w[3].0 - w[2].0 >= STEP, "the pulse lasts one step");
    }

    #[test]
    fn a_ramp_is_written_no_faster_than_a_step() {
        let (m, log) = motors();
        for i in 0..30u8 {
            hold(&m, 1.0 - f32::from(i) / 40.0, 1);
        }
        let w = log.0.lock().unwrap();
        assert!(w.windows(2).all(|p| p[1].0 - p[0].0 >= STEP));
    }

    #[test]
    fn a_level_nobody_repeats_ends_and_so_does_one_whose_host_goes() {
        let (m, log) = motors();
        hold(&m, 1.0, 2);
        std::thread::sleep(STALE + Duration::from_millis(200));
        assert_eq!(log.levels(), [FULL, [0; 2]]);
        // The host is back with the same level.
        hold(&m, 1.0, 6);
        assert_eq!(log.levels().last(), Some(&FULL));
        drop(m);
        assert_eq!(log.levels().last(), Some(&[0; 2]));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_rumble_bit_is_read_from_the_capability_words() {
        // An Xbox 360 controller's, on a 64-bit kernel.
        #[cfg(target_pointer_width = "64")]
        assert!(device::rumbles("107030000 0\n"));
        assert!(!device::rumbles("0\n"));
        assert!(!device::rumbles(""));
    }
}
