//! The desktop's file dialog, message box and clipboard, in one place so a
//! platform without them builds: there the launcher's file rows go through
//! [`crate::platform`] and these report themselves missing.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

/// What a file dialog came to, and after how long.
pub(crate) type Answer = (Option<PathBuf>, Duration);

/// A file dialog's question.
pub(crate) struct FileQuestion<'a> {
    pub(crate) title: &'a str,
    pub(crate) filters: &'a [(&'a str, &'a [&'a str])],
    pub(crate) folder: Option<&'a Path>,
    pub(crate) parent: Option<&'a winit::window::Window>,
}

impl FileQuestion<'_> {
    /// Ask, and wait for the answer.
    #[cfg(not(target_os = "android"))]
    pub(crate) fn ask(self) -> Option<PathBuf> {
        self.dialog().pick_file()
    }

    /// Ask without holding the window's thread, which would leave the window
    /// undrawn and, to the desktop, not responding for as long as the dialog
    /// is open. The answer comes with the time it took: a dialog that never
    /// appeared answers at once. macOS shows dialogs on the main thread
    /// only, so there the answer is ready when this returns.
    #[cfg(not(target_os = "android"))]
    pub(crate) fn ask_in_background(self) -> Receiver<Answer> {
        let (tx, rx) = channel();
        let dialog = self.dialog();
        let run = move || {
            let asked = Instant::now();
            let picked = dialog.pick_file();
            let _ = tx.send((picked, asked.elapsed()));
        };
        if cfg!(target_os = "macos") {
            run();
        } else if let Err(e) = std::thread::Builder::new()
            .name("file dialog".into())
            .spawn(run)
        {
            // The sender is gone with the closure: read as "no file".
            log::warn!("file dialog: {e}");
        }
        rx
    }

    #[cfg(target_os = "android")]
    pub(crate) fn ask_in_background(self) -> Receiver<Answer> {
        let (tx, rx) = channel();
        let _ = tx.send((self.ask(), Duration::ZERO));
        rx
    }

    #[cfg(not(target_os = "android"))]
    fn dialog(self) -> rfd::FileDialog {
        let mut dialog = rfd::FileDialog::new().set_title(self.title);
        for (name, extensions) in self.filters {
            dialog = dialog.add_filter(*name, extensions);
        }
        if let Some(dir) = self.folder {
            dialog = dialog.set_directory(dir);
        }
        if let Some(w) = self.parent {
            dialog = dialog.set_parent(w);
        }
        dialog
    }

    #[cfg(target_os = "android")]
    pub(crate) fn ask(self) -> Option<PathBuf> {
        let Self {
            title,
            filters,
            folder,
            parent,
        } = self;
        log::warn!(
            "no file dialog for {title} ({} filters, folder {folder:?}, window {})",
            filters.len(),
            parent.is_some()
        );
        None
    }
}

/// An error in a message box of its own, for a program with no window.
pub(crate) fn error_box(title: &str, text: &str) {
    #[cfg(not(target_os = "android"))]
    let _ = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(title)
        .set_description(text)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
    #[cfg(target_os = "android")]
    log::error!("{title}: {text}");
}

/// The clipboard, opened on first use and held from then on: on X11 the
/// copied text lives in this process, and the last handle dropped takes it
/// away.
#[derive(Default)]
pub(crate) struct Clipboard {
    #[cfg(not(target_os = "android"))]
    held: Option<arboard::Clipboard>,
}

#[cfg(not(target_os = "android"))]
impl Clipboard {
    fn open(&mut self) -> anyhow::Result<&mut arboard::Clipboard> {
        if self.held.is_none() {
            self.held = Some(arboard::Clipboard::new()?);
        }
        Ok(self.held.as_mut().expect("just set"))
    }

    pub(crate) fn set_text(&mut self, text: &str) -> anyhow::Result<()> {
        Ok(self.open()?.set_text(text)?)
    }

    pub(crate) fn get_text(&mut self) -> anyhow::Result<String> {
        Ok(self.open()?.get_text()?)
    }
}

#[cfg(target_os = "android")]
impl Clipboard {
    pub(crate) fn set_text(&mut self, text: &str) -> anyhow::Result<()> {
        use anyhow::Context as _;
        crate::platform::get()
            .context("no clipboard")?
            .copy_text(text);
        Ok(())
    }

    pub(crate) fn get_text(&mut self) -> anyhow::Result<String> {
        anyhow::bail!("nothing here takes pasted text")
    }
}
