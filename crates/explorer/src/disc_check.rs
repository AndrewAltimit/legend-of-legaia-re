//! Reading the whole open disc image for damage ([`psx_iso::check`]) on a
//! thread of its own: opening a disc reads a few of its sectors, so a copy
//! with a hole in it browses and starts like a good one.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use psx_iso::check::{Check, check_image};

pub struct DiscCheck {
    pub disc: PathBuf,
    answer: Receiver<Result<Option<Check>, String>>,
    percent: Arc<AtomicU8>,
    stop: Arc<AtomicBool>,
}

impl DiscCheck {
    pub fn start(disc: &Path) -> Self {
        let percent = Arc::new(AtomicU8::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let (done, answer) = channel();
        let (at, stopped, path) = (percent.clone(), stop.clone(), disc.to_path_buf());
        std::thread::spawn(move || {
            let r = psx_iso::raw::resolve_disc_path(&path)
                .and_then(|bin| check_image(&bin, |p| at.store(p, Ordering::Relaxed), &stopped))
                .map_err(|e| e.to_string());
            let _ = done.send(r);
        });
        Self {
            disc: disc.to_path_buf(),
            answer,
            percent,
            stop,
        }
    }

    pub fn percent(&self) -> u8 {
        self.percent.load(Ordering::Relaxed)
    }

    /// End the read; [`Self::poll`] then gives `Ok(None)`.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// The result once there is one: `Ok(None)` when it was stopped.
    pub fn poll(&self) -> Option<Result<Option<Check>, String>> {
        match self.answer.try_recv() {
            Ok(r) => Some(r),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Ok(None)),
        }
    }
}

impl Drop for DiscCheck {
    fn drop(&mut self) {
        self.stop();
    }
}
