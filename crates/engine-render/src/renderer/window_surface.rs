//! The window's surface, and making it again when the driver refuses it.
//!
//! wgpu ends the process on an error nobody asked for, and a swapchain the
//! driver refuses is one (`Surface::configure`, "Invalid surface"). The
//! refusal says nothing lasting about the window: NVIDIA's driver gives up on
//! a display server that has not answered in about five seconds. So every
//! configure here catches the error ([`configure`]), and the surface of a
//! running game is made again from its window until the driver takes it.

use super::*;
use std::cell::{Cell, RefCell};

/// Makes a surface for the window it holds.
pub(crate) type MakeSurface = Box<dyn Fn(&wgpu::Instance) -> Result<wgpu::Surface<'static>>>;

/// [`MakeSurface`] for `window`.
pub(crate) fn make_surface<W>(window: std::sync::Arc<W>) -> MakeSurface
where
    W: wgpu::WindowHandle + wgpu::rwh::HasDisplayHandle + 'static,
{
    Box::new(move |instance| {
        instance
            .create_surface(window.clone())
            .context("create wgpu surface")
    })
}

/// Configure `surface`, or why the driver refused.
pub(crate) async fn configure(
    surface: &wgpu::Surface<'static>,
    device: &wgpu::Device,
    config: &wgpu::SurfaceConfiguration,
) -> Result<(), String> {
    let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let refused = device.push_error_scope(wgpu::ErrorFilter::Validation);
    {
        // Not beside a pipeline compile on a driver that faults on it
        // (`pipes::driver_lock`): another renderer of this process can be
        // warming up already.
        let _driver = pipes::driver_lock();
        surface.configure(device, config);
    }
    let (refused, memory) = (refused.pop().await, memory.pop().await);
    match refused.or(memory) {
        None => Ok(()),
        // The cause: the error's own line says no more than its kind.
        Some(e) => {
            let mut why: &dyn std::error::Error = &e;
            while let Some(source) = why.source() {
                why = source;
            }
            Err(why.to_string())
        }
    }
}

/// What a player is told when the driver goes on refusing a window's surface.
pub const WINDOW_REFUSED: &str = "the graphics driver did not give the window a picture. \
     This can happen while the computer is very busy: \
     close other programs, then start the game again";

/// How many frames a running game waits between two tries at a surface the
/// driver refused; a frame without one takes 16 ms.
const RETRY_FRAMES: u32 = 15;

/// The surface a renderer presents to, if any.
pub(crate) struct WindowSurface {
    /// The picture acquired ahead of its frame ([`Renderer::begin_frame`]).
    /// Before the surface, which it must not outlive.
    held: RefCell<Option<wgpu::SurfaceTexture>>,
    /// [`Renderer::begin_frame`] got no picture: the coming frame goes
    /// without one and does not wait a second time.
    skipped: Cell<bool>,
    surface: RefCell<Option<wgpu::Surface<'static>>>,
    make: Option<MakeSurface>,
    /// A picture has been asked of it.
    asked: Cell<bool>,
    /// Frames until [`Self::current`] tries again after a refusal.
    wait: Cell<u32>,
}

impl WindowSurface {
    /// `surface`, configured, and how to make another.
    pub(crate) fn new(surface: wgpu::Surface<'static>, make: MakeSurface) -> Self {
        Self {
            held: RefCell::new(None),
            skipped: Cell::new(false),
            surface: RefCell::new(Some(surface)),
            make: Some(make),
            asked: Cell::new(false),
            wait: Cell::new(0),
        }
    }

    /// No window to present to.
    pub(crate) fn none() -> Self {
        Self {
            held: RefCell::new(None),
            skipped: Cell::new(false),
            surface: RefCell::new(None),
            make: None,
            asked: Cell::new(false),
            wait: Cell::new(0),
        }
    }

    /// Whether there is a window to present to, its surface standing or due
    /// to be made again.
    pub(crate) fn is_some(&self) -> bool {
        self.make.is_some()
    }

    /// Configure the surface anew. One the driver refuses is dropped and made
    /// again from the window at once; refused again, it is left out until a
    /// later frame's try ([`Self::current`]).
    pub(crate) fn configure(
        &self,
        instance: &wgpu::Instance,
        device: &wgpu::Device,
        config: &wgpu::SurfaceConfiguration,
    ) {
        let Some(make) = &self.make else {
            return;
        };
        self.forget_held();
        let mut slot = self.surface.borrow_mut();
        for _ in 0..2 {
            let surface = match slot.take().map_or_else(|| make(instance), Ok) {
                Ok(s) => s,
                Err(e) => {
                    log::warn!("window: {e:#}");
                    break;
                }
            };
            // A browser's surface is never refused, and its page cannot wait.
            #[cfg(target_arch = "wasm32")]
            let done: Result<(), String> = {
                surface.configure(device, config);
                Ok(())
            };
            #[cfg(not(target_arch = "wasm32"))]
            let done = pollster::block_on(configure(&surface, device, config));
            match done {
                Ok(()) => {
                    *slot = Some(surface);
                    return;
                }
                Err(e) => log::warn!("window: the graphics driver refused its picture: {e}"),
            }
        }
        self.wait.set(RETRY_FRAMES);
    }

    /// The driver has lost the surface: the next frame makes another.
    pub(crate) fn lost(&self) {
        self.forget_held();
        *self.surface.borrow_mut() = None;
        self.wait.set(0);
    }

    /// Whether the coming frame has its answer already: a picture held, or
    /// word that there is none.
    pub(crate) fn frame_begun(&self) -> bool {
        self.skipped.get() || self.held.borrow().is_some()
    }

    /// Whether the window has been asked for a picture yet.
    pub(crate) fn asked(&self) -> bool {
        self.asked.get()
    }

    /// Keep what an early acquire got for the coming frame.
    pub(crate) fn hold(&self, frame: Option<wgpu::SurfaceTexture>) {
        self.skipped.set(frame.is_none());
        *self.held.borrow_mut() = frame;
    }

    /// The early acquire's answer, given once: `None` when there was none,
    /// `Some(None)` when the frame goes without a picture.
    pub(crate) fn take_held(&self) -> Option<Option<wgpu::SurfaceTexture>> {
        let held = self.held.borrow_mut().take();
        (self.skipped.replace(false) || held.is_some()).then_some(held)
    }

    /// A surface configured or lost under a held picture takes it along, and
    /// the one made in its place is asked anew.
    fn forget_held(&self) {
        self.skipped.set(false);
        self.held.borrow_mut().take();
    }

    /// The surface for this frame; `None` with no window, or while the driver
    /// refuses it.
    pub(crate) fn current(
        &self,
        instance: &wgpu::Instance,
        device: &wgpu::Device,
        config: &wgpu::SurfaceConfiguration,
    ) -> Option<std::cell::Ref<'_, wgpu::Surface<'static>>> {
        self.make.as_ref()?;
        self.asked.set(true);
        if self.surface.borrow().is_none() {
            match self.wait.get() {
                0 => self.configure(instance, device, config),
                n => self.wait.set(n - 1),
            }
        }
        let got = std::cell::Ref::filter_map(self.surface.borrow(), Option::as_ref).ok();
        #[cfg(not(target_arch = "wasm32"))]
        if got.is_none() {
            // In place of the vsync this frame does not get.
            std::thread::sleep(std::time::Duration::from_millis(16));
        }
        got
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame told it has no picture goes without one, once: it neither waits
    /// again nor keeps the next frame from trying.
    #[test]
    fn an_early_answer_of_no_picture_is_given_to_one_frame() {
        let s = WindowSurface::none();
        assert!(!s.frame_begun());
        assert!(s.take_held().is_none(), "nothing asked ahead");
        s.hold(None);
        assert!(s.frame_begun());
        assert!(matches!(s.take_held(), Some(None)));
        assert!(!s.frame_begun() && s.take_held().is_none());
        // A surface made anew in between is asked again.
        s.hold(None);
        s.lost();
        assert!(!s.frame_begun());
    }
}
