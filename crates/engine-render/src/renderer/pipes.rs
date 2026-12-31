//! Render pipelines made when first drawn with, or ahead of that on a
//! background thread, through an optional on-disk pipeline cache.
//!
//! A pipeline is the expensive object a renderer owns: creating one compiles
//! its shaders for the GPU, which a mobile driver does at creation and a CPU
//! Vulkan (SwiftShader) does through LLVM, at up to seconds a pipeline for
//! the VRAM-mesh shaders. Built in a row before the first frame they held the
//! Android launcher on a black screen for tens of seconds, though it draws
//! one text pipeline. So every pipeline the constructor declares is a
//! [`Pipe`]: its build is stored, run by the first draw that needs it, or
//! sooner by the warm-up threads the game's renderer starts ([`Pipes::finish`]),
//! which build them all in declaration order while the game loads, each
//! taking the next one not yet taken. A draw that reaches a pipeline a thread
//! is still building waits for it.
//!
//! The build is the same descriptor either way, so what a pipeline draws does
//! not depend on when or on which thread it was made.
//!
//! A host that names a directory gets a `VkPipelineCache` there: every
//! pipeline is created through it, and its data is written back after the
//! warm-up and when the renderer is dropped, so a later launch finds the
//! driver's compiled pipelines. Only Vulkan offers one. A file belongs to one
//! set of shaders, and old ones go ([`super::pipeline_store`]). The phone app names
//! its directory with [`set_pipeline_cache_dir`], which also keeps the
//! GPU-driver guard's files there (`gpu_guard`); the desktop game names one
//! with [`set_pipeline_cache_dir_unguarded`], the cache alone: a desktop
//! driver's own shader cache is not one to count on (it stops taking
//! entries once full), and with pipelines made one at a time (below) a cold
//! warm-up runs several times longer.
//!
//! A scene pipeline is declared once per picture mode
//! ([`super::look::PerLook`]): the window's own mode is built in tier order,
//! the other one a player can switch to after everything else
//! ([`PipelineTier::OtherLook`]).
//!
//! A cold warm-up is long enough to wait for, so the launcher starts it
//! before the game does: a window that builds nothing ahead can ask what the
//! cache still lacks ([`crate::Renderer::pipeline_needs`]) and have a process
//! of its own fill it ([`crate::Renderer::prepare_pipelines`]). A finished
//! warm-up leaves a file beside the cache naming the program, the screen
//! format and the adapter it was for ([`ReadyMark`]); while that matches,
//! there is nothing to do ahead.
//!
//! The warm-up thread is inside the driver for as long as a pipeline compiles,
//! which on a cold driver cache (a first launch, a new build) is seconds. A
//! process that ends then runs the driver's library destructors under that
//! compile, and the thread faults in them (`SIGSEGV` in `libnvidia-glcore`,
//! the main thread in `_dl_fini`). So the renderer's drop stops and joins the
//! thread, and a host that leaves through `std::process::exit` with a renderer
//! alive calls [`stop_pipeline_warmup`] first.
//!
//! On an NVIDIA driver two threads inside it at once can fault: a pipeline
//! created while another is, or while the window's swapchain is made, has
//! taken the process down in `libnvidia-glcore` about once in a thousand
//! starts with the warm-up running. There every pipeline is created under
//! one lock ([`driver_lock`]), which a surface configure takes too, and the
//! pipelines the optional passes make on their first use
//! ([`create_pipeline`]). The warm-up threads still parse every shader module
//! in parallel first: that is wgpu's work, not the driver's. One of them then
//! goes on to the pipelines, in tier order, and a thread that needs the lock
//! for a frame is served before it: with four threads queueing on a plain
//! mutex, the last of the 2D screens' pipelines waited fourteen seconds
//! behind 3D ones, and the title with it.
//!
//! What each frame does in the driver (acquire, submit, present) is outside
//! the lock: Vulkan allows it beside a compile, and under the lock the
//! picture stands still for as long as one pipeline takes. Only the start
//! after one that never finished its warm-up holds the frames to it too
//! ([`frame_lock`]).

use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, LazyLock, Mutex, OnceLock, Weak};
use std::thread::JoinHandle;
use std::time::Instant;

use super::look::Look;
use super::pipeline_store::{self as store, write_atomically};

type Build = Box<dyn FnOnce() -> wgpu::RenderPipeline + Send>;

/// Whether pipeline creation and surface configuration go one at a time
/// ([`driver_lock`]): set by the first renderer on an NVIDIA adapter.
static SERIAL: AtomicBool = AtomicBool::new(false);
static DRIVER: DriverQueue = DriverQueue {
    state: Mutex::new(DriverState {
        held: false,
        frames_waiting: 0,
    }),
    freed: Condvar::new(),
};

/// The one-at-a-time lock of [`driver_lock`]. A plain mutex hands itself to
/// whichever thread asks first after a release, which is nearly always the
/// warm-up thread that just released it; this one lets a waiting frame go
/// ahead of the warm-up.
struct DriverQueue {
    state: Mutex<DriverState>,
    freed: Condvar,
}

struct DriverState {
    held: bool,
    /// Threads other than the warm-up's waiting for the lock.
    frames_waiting: usize,
}

impl DriverQueue {
    fn lock(&'static self, warming: bool) -> DriverGuard {
        let mut st = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if warming {
            while st.held || st.frames_waiting > 0 {
                st = self.freed.wait(st).unwrap_or_else(|e| e.into_inner());
            }
        } else {
            st.frames_waiting += 1;
            while st.held {
                st = self.freed.wait(st).unwrap_or_else(|e| e.into_inner());
            }
            st.frames_waiting -= 1;
        }
        st.held = true;
        DriverGuard(self)
    }
}

/// [`driver_lock`] held; released on drop.
pub(crate) struct DriverGuard(&'static DriverQueue);

impl Drop for DriverGuard {
    fn drop(&mut self) {
        let mut st = self.0.state.lock().unwrap_or_else(|e| e.into_inner());
        st.held = false;
        drop(st);
        self.0.freed.notify_all();
    }
}

thread_local! {
    /// Set on a warm-up thread: its builds give way to a frame's.
    static WARMING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// PCI vendor id of NVIDIA.
const NVIDIA_VENDOR: u32 = 0x10DE;

/// Whether an adapter's driver takes its pipelines one thread at a time.
/// `LEGAIA_DIAG_PIPELINE_SERIAL=0` / `=1` overrides (a measurement knob).
fn serial_for(vendor: u32) -> bool {
    match std::env::var("LEGAIA_DIAG_PIPELINE_SERIAL").as_deref() {
        Ok("0") => false,
        Ok("1") => true,
        _ => vendor == NVIDIA_VENDOR,
    }
}

/// Held while a pipeline is created or a surface configured, on a driver
/// that faults when two threads do either at once (see the module notes);
/// `None` elsewhere. Not reentrant.
pub(crate) fn driver_lock() -> Option<DriverGuard> {
    SERIAL
        .load(Ordering::Relaxed)
        .then(|| DRIVER.lock(WARMING.get()))
}

/// Whether the frames too take the lock ([`frame_lock`]): set for a start
/// after one that ended while its warm-up ran ([`WarmingMark`]).
static CAREFUL: AtomicBool = AtomicBool::new(false);

/// [`driver_lock`] for what every frame does in the driver (acquiring and
/// presenting the window's image, handing over its work): `None` but on a
/// careful start ([`CAREFUL`]), whose loading picture then stands still for
/// as long as one pipeline compiles. Not reentrant, and never held across
/// the first use of a [`Pipe`]: the warm-up thread building it wants the lock.
pub(crate) fn frame_lock() -> Option<DriverGuard> {
    CAREFUL.load(Ordering::Relaxed).then(driver_lock).flatten()
}

/// Whether the warm-up takes no further pipeline ([`hold_warmup`]).
static WARMUP_HELD: AtomicBool = AtomicBool::new(false);

/// Keep the warm-up threads from starting another pipeline of the scene's
/// and later tiers, or let them go on. For a driver whose frames stand still
/// beside a compile: a host holds it while a screen that takes presses is up
/// and lets go behind its loading window. The 2D tier is never held, and a
/// pipeline a draw needs is built all the same.
pub fn hold_warmup(held: bool) {
    WARMUP_HELD.store(held, Ordering::Relaxed);
}

/// Whether the warm-up leaves out [`PipelineTier::OtherLook`]
/// ([`skip_other_look`]).
static SKIP_OTHER_LOOK: AtomicBool = AtomicBool::new(false);

/// End the warm-up before the pipelines of the picture mode the window is not
/// in. No loading screen counts those, so they build beside the game, which a
/// driver whose frames stand still beside a compile cannot do unseen: there
/// the first switch of the mode builds them.
pub fn skip_other_look() {
    SKIP_OTHER_LOOK.store(true, Ordering::Relaxed);
}

/// Whether this start keeps every frame out of the driver beside a compile
/// ([`frame_lock`]): its pictures stand still for as long as each takes.
pub fn frames_wait_for_warmup() -> bool {
    CAREFUL.load(Ordering::Relaxed)
}

/// The file beside the cache that stands for as long as a window's warm-up
/// runs. A start that finds one follows a start that never got to the end of
/// its own: most often a graphics driver that took the game down with it,
/// though a power cut or a killed process leaves the same. That start is a
/// careful one: nothing enters the driver beside a compiling pipeline.
///
/// The file is locked while its process lives, so a second game started
/// beside a first one does not take the first's mark for a crash.
struct WarmingMark {
    path: PathBuf,
    /// Holds the lock; the system lets go of it however the process ends.
    _file: Option<std::fs::File>,
}

impl WarmingMark {
    /// Leave the file; how many starts in a row never got to the end of
    /// theirs. `None` for the mark while another process has its own there.
    fn set(cache_file: &Path) -> (Option<Self>, u32) {
        use std::io::{Read as _, Seek as _, Write as _};
        let path = cache_file.with_extension("warming");
        let mut unfinished = 0;
        let opened = std::fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .and_then(|mut f| {
                // A file system without locks: as if there were no other.
                if let Err(std::fs::TryLockError::WouldBlock) = f.try_lock() {
                    return Ok(None);
                }
                let mut text = String::new();
                f.read_to_string(&mut text)?;
                unfinished = text.trim().parse().unwrap_or(0);
                f.rewind()?;
                f.write_all(format!("{}\n", unfinished + 1).as_bytes())?;
                Ok(Some(f))
            });
        match opened {
            Ok(None) => (None, 0),
            Ok(file) => (Some(Self { path, _file: file }), unfinished),
            Err(e) => {
                log::warn!("pipeline cache: could not write {}: {e}", path.display());
                (None, 0)
            }
        }
    }
}

impl Drop for WarmingMark {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Create a pipeline outside [`Pipes`], under [`driver_lock`]: the passes
/// made when an effect is first drawn, which can be while the warm-up runs.
/// It goes through the device's pipeline cache like the declared ones: a
/// driver's own cache takes nothing more once it is full, and each of these
/// was then compiled anew by every process that drew with it, over a second
/// apiece for the mesh shaders.
pub(crate) fn create_pipeline(
    device: &wgpu::Device,
    desc: &wgpu::RenderPipelineDescriptor<'_>,
) -> wgpu::RenderPipeline {
    let t = Instant::now();
    let cache = cache_of(device);
    let p = {
        let _driver = driver_lock();
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            cache: cache.as_ref().and_then(|c| c.cache.get()),
            ..desc.clone()
        })
    };
    if let Some(c) = &cache {
        c.note_late(t.elapsed());
    }
    log::debug!(
        "pipeline {}: {:.1} ms on first use",
        desc.label.unwrap_or("?"),
        t.elapsed().as_secs_f64() * 1e3
    );
    p
}

/// The open caches, each with the device it was made on.
#[cfg(not(target_arch = "wasm32"))]
static CACHES: Mutex<Vec<(wgpu::Device, std::sync::Weak<Cache>)>> = Mutex::new(Vec::new());

/// The cache of the renderer on `device`, if it has one.
#[cfg(not(target_arch = "wasm32"))]
fn cache_of(device: &wgpu::Device) -> Option<Arc<Cache>> {
    let all = CACHES.lock().unwrap_or_else(|e| e.into_inner());
    all.iter().find(|(d, _)| d == device)?.1.upgrade()
}

#[cfg(target_arch = "wasm32")]
fn cache_of(_: &wgpu::Device) -> Option<Arc<Cache>> {
    None
}

/// A pipeline found in the cache takes a few milliseconds; one built on first
/// use that took this long was compiled, and is worth writing back.
const LATE_BUILD: std::time::Duration = std::time::Duration::from_millis(200);

/// A render pipeline built on first use ([`Deref`]) or by a warm-up thread.
#[derive(Clone)]
pub(crate) struct Pipe(Arc<LazyLock<wgpu::RenderPipeline, Build>>);

impl Deref for Pipe {
    type Target = wgpu::RenderPipeline;
    fn deref(&self) -> &wgpu::RenderPipeline {
        LazyLock::force(&self.0)
    }
}

impl Pipe {
    /// Whether the pipeline has been built.
    pub(crate) fn is_built(&self) -> bool {
        LazyLock::get(&self.0).is_some()
    }
}

type BuildModule = Box<dyn FnOnce() -> wgpu::ShaderModule + Send>;

/// A shader module parsed and validated on first use: by the first pipeline
/// built from it, on whichever thread builds that. Creating every module up
/// front cost the launcher half a second under an emulator's translated CPU,
/// for the one text shader it draws with.
#[derive(Clone)]
pub(crate) struct Module(Arc<LazyLock<wgpu::ShaderModule, BuildModule>>);

impl Deref for Module {
    type Target = wgpu::ShaderModule;
    fn deref(&self) -> &wgpu::ShaderModule {
        LazyLock::force(&self.0)
    }
}

/// Create a module, without wgpu's runtime checks when `unchecked`.
pub(crate) fn create_module(
    device: &wgpu::Device,
    desc: wgpu::ShaderModuleDescriptor<'_>,
    unchecked: bool,
) -> wgpu::ShaderModule {
    if unchecked {
        // SAFETY: the shaders index their arrays in bounds and bound their
        // loops; the checks are what a driver workaround leaves out.
        unsafe { device.create_shader_module_trusted(desc, wgpu::ShaderRuntimeChecks::unchecked()) }
    } else {
        device.create_shader_module(desc)
    }
}

/// Which frames need a pipeline: the warm-up builds the tiers in order, and
/// a host can wait for one tier ([`crate::Renderer::pipelines_built_for`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PipelineTier {
    /// The 2D screens: text, the textured quad and the screen overlay -
    /// everything the logos, the title, the save list and a loading
    /// screen draw.
    Ui,
    /// The 3D scene and its effects, and anything not declared otherwise.
    Scene,
    /// What only a battle draws with: its effects against the stage
    /// (`stage_links`). A field can be walked while these build.
    Battle,
    /// The scene's pipelines in the picture mode the window is not in
    /// (`look`): PSX mode's while it is off, the clean ones while it is on.
    /// A player who switches finds them built.
    OtherLook,
    /// The single-mesh targets ([`crate::RenderTarget::VramMesh`] and its
    /// siblings), which the asset viewer draws and the game never does.
    /// Never built ahead: the first draw with one builds it.
    Viewer,
}

/// About how long a pipeline's cold build takes against the others', in
/// tenths of a second on the desktop NVIDIA driver: a loading bar counted in
/// pipelines would run through thirty cheap ones at once and then stand.
fn build_weight(label: &str) -> usize {
    let blend = label.contains("blend");
    if label.contains("shadow") {
        1
    } else if label.contains("vram mesh") || label.starts_with("stage effect") {
        if blend { 7 } else { 12 }
    } else if label.contains("overlay") {
        3
    } else if (label.contains("color mesh") || label.contains("colour mesh")) && !blend {
        4
    } else {
        1
    }
}

/// `LEGAIA_DIAG_PIPELINE_SALT=<number>`: a cold start on demand. Every shader
/// carries the number in a variable nothing reads, so the driver's own shader
/// cache has no entry for it, and the pipeline cache starts empty and is not
/// written. Two runs with one number find the driver's cache as two launches
/// of one build do.
fn pipeline_salt() -> Option<u32> {
    std::env::var("LEGAIA_DIAG_PIPELINE_SALT")
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// The pipeline-cache directory a host named, and whether the GPU-driver
/// guard keeps its files there too.
static CACHE_DIR: OnceLock<(PathBuf, bool)> = OnceLock::new();

/// Keep a pipeline cache in `dir` for every renderer made after this call,
/// and the GPU-driver guard's files beside it (`gpu_guard`). The first call
/// of this or [`set_pipeline_cache_dir_unguarded`] wins.
pub fn set_pipeline_cache_dir(dir: impl Into<PathBuf>) {
    let _ = CACHE_DIR.set((dir.into(), true));
}

/// [`set_pipeline_cache_dir`] without the GPU-driver guard: the cache alone.
pub fn set_pipeline_cache_dir_unguarded(dir: impl Into<PathBuf>) {
    let _ = CACHE_DIR.set((dir.into(), false));
}

/// The pipeline-cache directory a host named, if any.
fn cache_dir() -> Option<&'static Path> {
    CACHE_DIR.get().map(|(d, _)| d.as_path())
}

/// The directory the GPU-driver guard keeps its files in: the pipeline
/// cache's, when the host named it with [`set_pipeline_cache_dir`].
pub(crate) fn guard_dir() -> Option<&'static Path> {
    CACHE_DIR
        .get()
        .filter(|(_, guarded)| *guarded)
        .map(|(d, _)| d.as_path())
}

/// Whether a renderer should ask its device for
/// [`wgpu::Features::PIPELINE_CACHE`]: a directory is set and the adapter
/// offers the feature.
pub(crate) fn cache_features(adapter: &wgpu::Adapter) -> wgpu::Features {
    if CACHE_DIR.get().is_some() {
        adapter.features() & wgpu::Features::PIPELINE_CACHE
    } else {
        wgpu::Features::empty()
    }
}

/// The pipeline cache and where its data goes.
struct Cache {
    /// Made by [`Self::open`], once every shader is declared.
    cache: OnceLock<wgpu::PipelineCache>,
    file: PathBuf,
    ready: ReadyMark,
    /// The file as this process last read or wrote it.
    seen: Mutex<Option<FileStamp>>,
    /// What the file holds.
    stored: Mutex<store::Stored>,
    /// Off on a salted run ([`pipeline_salt`]): nothing is written.
    keep: bool,
    /// A pipeline was compiled on first use since the file was written
    /// ([`Self::note_late`]).
    late: AtomicBool,
}

/// A file's length and time: another process has written it when they change.
type FileStamp = (u64, Option<std::time::SystemTime>);

fn file_stamp(path: &Path) -> Option<FileStamp> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()))
}

/// Whether a cache file of `len` bytes should stay unwritten: another process
/// has written the file since `seen`, and holds more. The launcher's window
/// has the few pipelines of its own text, and closes after the preparing
/// process or the game has filled the file.
fn others_hold_more(seen: Option<FileStamp>, now: Option<FileStamp>, len: u64) -> bool {
    now.is_some_and(|n| seen != now && n.0 > len)
}

/// The file a finished warm-up leaves beside the cache: `text` names the
/// screen format, the adapter with its driver, and this program's own file
/// (its size and time), so another build, another driver or another screen
/// format prepares again.
struct ReadyMark {
    file: PathBuf,
    /// What the pipelines depend on besides the program
    /// ([`crate::Renderer::pipeline_needs`]).
    needs: String,
    text: String,
}

impl ReadyMark {
    fn new(cache_file: &Path, format: wgpu::TextureFormat, adapter_line: &str) -> Self {
        let exe = std::env::current_exe().ok();
        let stem = exe
            .as_deref()
            .and_then(|p| p.file_stem())
            .map_or_else(|| "program".into(), |s| s.to_string_lossy().into_owned());
        let build = exe.and_then(|p| std::fs::metadata(p).ok()).map(|m| {
            let secs = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            (m.len(), secs)
        });
        let needs = format!("{format:?} {adapter_line}");
        Self {
            file: cache_file.with_extension(format!("{stem}.ready")),
            text: format!("{needs}\n{build:?}\n"),
            needs,
        }
    }

    /// Whether a warm-up with these very needs has finished.
    fn is_set(&self) -> bool {
        std::fs::read_to_string(&self.file).is_ok_and(|t| t == self.text)
    }

    fn set(&self) {
        if let Err(e) = write_atomically(&self.file, &[self.text.as_bytes()]) {
            log::warn!(
                "pipeline cache: could not write {}: {e}",
                self.file.display()
            );
        }
    }
}

/// The view format and the adapter line of a
/// [`crate::Renderer::pipeline_needs`] text; a format alone names no adapter.
pub(crate) fn split_needs(needs: &str) -> Option<(wgpu::TextureFormat, &str)> {
    use wgpu::TextureFormat as F;
    let (format, adapter) = needs.split_once(' ').unwrap_or((needs, ""));
    // Every format a swapchain offers, as `choose_surface_format` views it.
    [
        F::Bgra8Unorm,
        F::Rgba8Unorm,
        F::Rgb10a2Unorm,
        F::Rgba16Float,
    ]
    .into_iter()
    .find(|f| format!("{f:?}") == format)
    .map(|f| (f, adapter))
}

impl Cache {
    /// The cache for the shaders that hash to `shaders`, not read yet.
    fn new(
        device: &wgpu::Device,
        info: &wgpu::AdapterInfo,
        format: wgpu::TextureFormat,
        adapter_line: &str,
        shaders: u64,
    ) -> Option<Cache> {
        let dir = cache_dir()?;
        if !device.features().contains(wgpu::Features::PIPELINE_CACHE) {
            return None;
        }
        let key = wgpu::util::pipeline_cache_key(info)?;
        let file = dir.join(store::file_name(&key, shaders));
        let ready = ReadyMark::new(&file, format, adapter_line);
        Some(Cache {
            cache: OnceLock::new(),
            file,
            ready,
            seen: Mutex::new(None),
            stored: Mutex::default(),
            keep: pipeline_salt().is_none(),
            late: AtomicBool::new(false),
        })
    }

    /// Hand the driver what the file has, or with `from_file` off nothing.
    fn open(&self, device: &wgpu::Device, from_file: bool) {
        let before = file_stamp(&self.file);
        let mut stored = if self.keep && from_file {
            store::read(&self.file)
        } else {
            store::Stored::default()
        };
        // Reading sets the file's time; another length is another process's
        // write in between, which counts as one this process has not seen.
        let after = file_stamp(&self.file);
        let same = before.map(|b| b.0) == after.map(|a| a.0);
        *self.seen.lock().unwrap_or_else(|e| e.into_inner()) = if same { after } else { before };
        let data = stored.data.take();
        // SAFETY: the data is what `PipelineCache::get_data` wrote for this
        // adapter key, whole (`pipeline_store`); wgpu checks its header
        // against the adapter and driver, and `fallback` starts an empty
        // cache when it does not match.
        let cache = unsafe {
            device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor {
                label: Some("legaia pipeline cache"),
                data: data.as_deref(),
                fallback: true,
            })
        };
        let _ = self.cache.set(cache);
        *self.stored.lock().unwrap_or_else(|e| e.into_inner()) = stored;
        log::info!(
            "pipeline cache: {} ({} bytes read)",
            self.file.display(),
            data.map_or(0, |d| d.len())
        );
        if self.keep {
            store::tidy(&self.file);
        }
    }

    /// A pipeline built outside the warm-up took `took`. One that was compiled
    /// is written back when the process leaves ([`stop_pipeline_warmup`]),
    /// which may be before the warm-up ends or with none running.
    fn note_late(&self, took: std::time::Duration) {
        if took >= LATE_BUILD {
            self.late.store(true, Ordering::Relaxed);
        }
    }

    /// Write the cache back, unless another process has left a fuller one.
    fn save(&self) {
        self.write(false);
    }

    /// [`Self::save`], and with `complete` once every pipeline is built.
    fn write(&self, complete: bool) {
        if !self.keep {
            return;
        }
        let data = {
            let _driver = driver_lock();
            self.cache.get().and_then(wgpu::PipelineCache::get_data)
        };
        let Some(data) = data else {
            return;
        };
        let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        let mut stored = self.stored.lock().unwrap_or_else(|e| e.into_inner());
        let now = file_stamp(&self.file);
        // Every start that compiled nothing.
        if now.is_some() && now == *seen && stored.has(&data) {
            return;
        }
        if others_hold_more(*seen, now, store::file_len(data.len())) {
            log::debug!("pipeline cache: another process has written a fuller one");
            return;
        }
        if let Err(e) = stored.write(&self.file, &data, complete) {
            log::warn!(
                "pipeline cache: could not write {}: {e}",
                self.file.display()
            );
        } else {
            *seen = file_stamp(&self.file);
            log::debug!("pipeline cache: {} bytes written", data.len());
        }
    }
}

/// A declared pipeline and what decides when the warm-up takes it.
#[derive(Clone)]
struct Declared {
    tier: PipelineTier,
    /// The picture mode it draws, for a pipeline built once per mode.
    look: Option<Look>,
    weight: usize,
    pipe: Pipe,
}

impl Declared {
    /// The tier it is in while the window draws `current`.
    fn tier_in(&self, current: Look) -> PipelineTier {
        match self.look {
            None => self.tier,
            Some(l) if l == current => self.tier,
            // An instrument's pictures: never ahead for a player.
            Some(Look::Instrument) => PipelineTier::Viewer,
            Some(_) => self.tier.max(PipelineTier::OtherLook),
        }
    }
}

/// What the warm-up threads have left to build, first things first.
struct Queue {
    left: Mutex<QueueState>,
    /// The window's picture mode ([`Look`] as a number).
    look: Arc<AtomicU8>,
}

struct QueueState {
    pipes: Vec<Declared>,
    /// Taken and not yet [`Queue::finished`].
    building: usize,
    built: usize,
}

impl Queue {
    /// Take the next pipeline: the lowest tier there is as the window stands
    /// now, the first declared within it.
    fn next(&self) -> Option<(PipelineTier, Pipe)> {
        let look = Look::from_u8(self.look.load(Ordering::Relaxed));
        let mut left = self.left.lock().unwrap_or_else(|e| e.into_inner());
        let (i, tier) = left
            .pipes
            .iter()
            .enumerate()
            .map(|(i, d)| (i, d.tier_in(look)))
            .filter(|(_, t)| *t < PipelineTier::Viewer)
            .min_by_key(|(i, t)| (*t, *i))?;
        left.building += 1;
        Some((tier, left.pipes.remove(i).pipe))
    }

    /// A pipeline of [`Self::next`] is built. Returns how many are when that
    /// was the last there is to build ahead.
    fn finished(&self) -> Option<usize> {
        let look = Look::from_u8(self.look.load(Ordering::Relaxed));
        let mut left = self.left.lock().unwrap_or_else(|e| e.into_inner());
        left.building -= 1;
        left.built += 1;
        let none_left = left
            .pipes
            .iter()
            .all(|d| d.tier_in(look) == PipelineTier::Viewer);
        (left.building == 0 && none_left).then_some(left.built)
    }
}

/// A file naming a pipeline while it is created, in the GPU-driver guard's
/// marker directory: a driver whose compiler crashes takes the process down
/// mid-create, and the next launch's guard finds the file (`gpu_guard`).
struct BuildMarker(Option<PathBuf>);

impl BuildMarker {
    fn set(dir: &Path, label: &str) -> BuildMarker {
        // None while the app is in the background (`gpu_guard::note_app_suspended`).
        if !super::gpu_guard::marking() {
            return BuildMarker(None);
        }
        let _ = std::fs::create_dir_all(dir);
        let name: String = label
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let path = dir.join(name);
        let _ = std::fs::write(&path, label);
        BuildMarker(Some(path))
    }
}

impl Drop for BuildMarker {
    fn drop(&mut self) {
        if let Some(p) = &self.0 {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// The pipelines a renderer declares, the device they are made on and the
/// cache they go through.
pub(crate) struct Pipes {
    device: wgpu::Device,
    /// Named once every shader is declared ([`Self::finish`]); the pipelines
    /// look here when they are built.
    cache: Arc<OnceLock<Option<Arc<Cache>>>>,
    /// The source of every shader declared, hashed.
    shaders: std::cell::Cell<store::Hash>,
    declared: Vec<Declared>,
    /// Every module declared, for the warm-up to parse ahead.
    modules: std::cell::RefCell<Vec<Module>>,
    /// The tier [`Self::defer`] gives the pipelines it declares.
    tier: PipelineTier,
    /// The picture mode of what [`Self::defer`] and [`Self::module`] declare.
    look: Option<Look>,
}

impl Pipes {
    pub(crate) fn new(device: &wgpu::Device, info: &wgpu::AdapterInfo) -> Pipes {
        if serial_for(info.vendor) {
            SERIAL.store(true, Ordering::Relaxed);
        }
        if guard_dir().is_some() {
            super::gpu_guard::set_driver(&format!(
                "{} {:#x}:{:#x} {} {}",
                info.name, info.vendor, info.device, info.driver, info.driver_info
            ));
        }
        Pipes {
            device: device.clone(),
            cache: Arc::default(),
            shaders: std::cell::Cell::new(store::Hash::new()),
            declared: Vec::new(),
            modules: std::cell::RefCell::new(Vec::new()),
            tier: PipelineTier::Scene,
            look: None,
        }
    }

    /// Declare a WGSL shader module, created when a pipeline first needs it.
    pub(crate) fn module(&self, label: &'static str, source: impl Into<String>) -> Module {
        let device = self.device.clone();
        let source = crate::shaders::platform_source(source.into());
        let source = match pipeline_salt() {
            Some(n) => crate::shaders::salted_source(&source, n),
            None => source,
        };
        let mut shaders = self.shaders.get();
        shaders.add(source.as_bytes());
        self.shaders.set(shaders);
        let module = Module(Arc::new(LazyLock::new(Box::new(move || {
            let t = Instant::now();
            // A one-time build, not a frame's cost (`profile::uncounted`).
            let m = crate::profile::uncounted(|| {
                match super::pipeline_probe::workaround_source(&source) {
                    // A driver workaround the pipeline probe found
                    // (`pipeline_probe`): the VRAM-mesh family only.
                    Some((module, unchecked)) => {
                        log::info!("shader module {label}: with the probe's workaround");
                        let desc = wgpu::ShaderModuleDescriptor {
                            label: Some(label),
                            source: wgpu::ShaderSource::Naga(std::borrow::Cow::Owned(module)),
                        };
                        create_module(&device, desc, unchecked)
                    }
                    None => {
                        // The GPU-driver guard (`gpu_guard`): off unless an earlier
                        // launch died in the driver creating a pipeline.
                        let level = super::gpu_guard::gpu_guard_level();
                        let source = super::gpu_guard::guarded_source(source, level);
                        let desc = wgpu::ShaderModuleDescriptor {
                            label: Some(label),
                            source: wgpu::ShaderSource::Wgsl(source.into()),
                        };
                        create_module(
                            &device,
                            desc,
                            level >= super::gpu_guard::GuardLevel::Unchecked,
                        )
                    }
                }
            });
            log::debug!(
                "shader module {label}: {:.1} ms",
                t.elapsed().as_secs_f64() * 1e3
            );
            m
        }))));
        // Parsed ahead, but for an instrument's.
        if self.look != Some(Look::Instrument) {
            self.modules.borrow_mut().push(module.clone());
        }
        module
    }

    /// The tier the pipelines declared from here on belong to.
    pub(crate) fn set_tier(&mut self, tier: PipelineTier) {
        self.tier = tier;
    }

    /// The picture mode the modules and pipelines declared from here on draw
    /// ([`super::look::PerLook`]); `None` for every mode's.
    pub(super) fn set_look(&mut self, look: Option<Look>) {
        self.look = look;
    }

    /// Declare a pipeline: `build` makes it from the device and the cache
    /// every pipeline descriptor names.
    pub(crate) fn defer(
        &mut self,
        label: &'static str,
        build: impl FnOnce(&wgpu::Device, Option<&wgpu::PipelineCache>) -> wgpu::RenderPipeline
        + Send
        + 'static,
    ) -> Pipe {
        let device = self.device.clone();
        let cache = self.cache.clone();
        let pipe = Pipe(Arc::new(LazyLock::new(Box::new(move || {
            let t = Instant::now();
            let marker = super::gpu_guard::marker_dir().map(|d| BuildMarker::set(&d, label));
            let driver = driver_lock();
            // A one-time build, not a frame's cost (`profile::uncounted`).
            let cache = cache.get().and_then(Option::as_ref);
            let p = crate::profile::uncounted(|| build(&device, cache.and_then(|c| c.cache.get())));
            drop(driver);
            drop(marker);
            if let Some(c) = cache
                && !WARMING.get()
            {
                c.note_late(t.elapsed());
            }
            log::debug!(
                "pipeline {label}: {:.1} ms on {}",
                t.elapsed().as_secs_f64() * 1e3,
                std::thread::current().name().unwrap_or("?")
            );
            // Kept at once when it took long, as the warm-up keeps its own: a
            // process that ends without dropping its renderer (a capture)
            // left the next one to compile it again.
            if t.elapsed() >= SLOW_BUILD
                && !WARMING.get()
                && let Some(c) = cache
            {
                crate::profile::uncounted(|| c.save());
            }
            p
        }))));
        self.declared.push(Declared {
            tier: self.tier,
            look: self.look,
            weight: build_weight(label),
            pipe: pipe.clone(),
        });
        pipe
    }

    /// The mark of the warm-up about to start, and a careful start if the
    /// last one's still stands. The phone app's guard (`gpu_guard`) has its
    /// own; a salted run is killed on purpose. Whether the cache file is good
    /// to read: not after two starts in a row that ended in their warm-up,
    /// since what the driver is handed may be what ends them.
    fn warming_mark(cache: Option<&Cache>) -> (Option<WarmingMark>, bool) {
        if std::env::var_os("LEGAIA_DIAG_PIPELINE_CAREFUL").is_some() {
            SERIAL.store(true, Ordering::Relaxed);
            CAREFUL.store(true, Ordering::Relaxed);
        }
        let Some(c) = cache.filter(|c| c.keep && guard_dir().is_none()) else {
            return (None, true);
        };
        let (mark, unfinished) = WarmingMark::set(&c.file);
        if unfinished > 0 {
            log::warn!(
                "pipelines: the last {unfinished} start(s) ended while the graphics were being \
                 prepared; this one keeps the driver to one thread at a time"
            );
            SERIAL.store(true, Ordering::Relaxed);
            CAREFUL.store(true, Ordering::Relaxed);
        }
        if unfinished > 1 {
            log::warn!("pipeline cache: starting over after {unfinished} unfinished starts");
        }
        (mark, unfinished < 2)
    }

    /// What is left after construction: the cache to write back on drop and,
    /// when `warm`, the threads that build every declared pipeline but
    /// [`PipelineTier::Viewer`]'s now, tier by tier and in declaration order
    /// within a tier: each takes the next pipeline not yet taken
    /// ([`Queue::next`]; [`warm_threads`] of them; one, on a driver that takes
    /// them one at a time). `window`: frames are drawn beside them
    /// ([`WarmingMark`]). `info`, `format` and `adapter_line` name the cache's
    /// files, with the shaders declared by now.
    pub(crate) fn finish(
        self,
        info: &wgpu::AdapterInfo,
        format: wgpu::TextureFormat,
        adapter_line: &str,
        warm: bool,
        window: bool,
    ) -> PipeKeeper {
        let shaders = self.shaders.get().value();
        let cache = Cache::new(&self.device, info, format, adapter_line, shaders).map(Arc::new);
        // Held by the threads: gone when the last of them ends, however.
        let (mark, from_file) = if warm && window {
            Self::warming_mark(cache.as_deref())
        } else {
            (None, true)
        };
        let mark = Arc::new(mark);
        if let Some(c) = &cache {
            c.open(&self.device, from_file);
            #[cfg(not(target_arch = "wasm32"))]
            {
                let mut all = CACHES.lock().unwrap_or_else(|e| e.into_inner());
                all.retain(|(_, c)| c.strong_count() > 0);
                all.push((self.device.clone(), Arc::downgrade(c)));
            }
        }
        let _ = self.cache.set(cache.clone());
        let stop = Arc::new(AtomicBool::new(false));
        // Held by the threads, as the mark is.
        let at_work = Arc::new(());
        let warming = Arc::downgrade(&at_work);
        let pipes = self.declared;
        let look = Arc::new(AtomicU8::new(Look::Clean as u8));
        if warm {
            let queue = Arc::new(Queue {
                left: Mutex::new(QueueState {
                    pipes: pipes.clone(),
                    building: 0,
                    built: 0,
                }),
                look: look.clone(),
            });
            // Parsed first, in parallel: a pipeline's build then waits only
            // on the driver (on a serial one, on the driver lock).
            let modules: Arc<[Module]> = self.modules.take().into();
            let next_module = Arc::new(AtomicUsize::new(0));
            let ui_left = Arc::new(AtomicUsize::new(
                pipes.iter().filter(|d| d.tier == PipelineTier::Ui).count(),
            ));
            let t0 = Instant::now();
            let threads = warm_threads();
            for n in 0..threads {
                let stop_flag = stop.clone();
                let (modules, next_module) = (modules.clone(), next_module.clone());
                let (stop, queue, ui_left) = (stop.clone(), queue.clone(), ui_left.clone());
                let cache = cache.clone();
                let mark = mark.clone();
                let at_work = at_work.clone();
                let spawned = std::thread::Builder::new()
                    .name("legaia-pipelines".into())
                    .spawn(move || {
                        WARMING.set(true);
                        let _held = (mark, at_work);
                        while let Some(m) = modules.get(next_module.fetch_add(1, Ordering::Relaxed))
                        {
                            if stop.load(Ordering::Relaxed) {
                                return;
                            }
                            let _ = &**m;
                        }
                        // One at a time in the driver: one thread keeps the
                        // tiers in order, more would only queue behind it.
                        if n > 0 && SERIAL.load(Ordering::Relaxed) {
                            return;
                        }
                        loop {
                            if stop.load(Ordering::Relaxed) {
                                return;
                            }
                            if WARMUP_HELD.load(Ordering::Relaxed)
                                && ui_left.load(Ordering::Acquire) == 0
                            {
                                std::thread::sleep(std::time::Duration::from_millis(5));
                                continue;
                            }
                            let Some((tier, p)) = queue.next() else {
                                return;
                            };
                            if tier == PipelineTier::OtherLook
                                && SKIP_OTHER_LOOK.load(Ordering::Relaxed)
                            {
                                if let Some(c) = &cache {
                                    crate::profile::uncounted(|| c.save());
                                }
                                return;
                            }
                            let built = Instant::now();
                            let _ = &*p;
                            // Kept at once when it took long: whichever way
                            // this process ends, the next need not repeat it.
                            if built.elapsed() >= SLOW_BUILD
                                && let Some(c) = &cache
                            {
                                crate::profile::uncounted(|| c.save());
                            }
                            if tier == PipelineTier::Ui
                                && ui_left.fetch_sub(1, Ordering::AcqRel) == 1
                            {
                                log::info!(
                                    "pipelines: Ui tier built ahead in {:.1} ms",
                                    t0.elapsed().as_secs_f64() * 1e3
                                );
                                // No one of them is slow, all of them are: a
                                // game started now finds them.
                                if let Some(c) = &cache {
                                    crate::profile::uncounted(|| c.save());
                                }
                            }
                            // The last one built writes the cache back.
                            if let Some(n) = queue.finished() {
                                log::info!(
                                    "pipelines: {} built ahead in {:.1} ms on {threads} thread(s)",
                                    n,
                                    t0.elapsed().as_secs_f64() * 1e3
                                );
                                if let Some(c) = cache {
                                    crate::profile::uncounted(|| {
                                        c.write(true);
                                        if c.keep {
                                            c.ready.set();
                                        }
                                    });
                                }
                                return;
                            }
                        }
                    });
                match spawned {
                    // Joined before the process ends (`stop_warmups`): a
                    // compile still running under the driver's teardown
                    // faults.
                    Ok(handle) => lock_warmups().push((stop_flag, handle)),
                    Err(e) => {
                        // No thread: each pipeline is built at its first draw.
                        log::warn!("pipelines: warm-up thread {n} not started ({e})");
                        break;
                    }
                }
            }
        }
        PipeKeeper {
            warming,
            stop,
            look,
            cache,
            pipes,
        }
    }
}

/// A pipeline that took this long is written to the cache as soon as it is
/// built, not with the rest at the end.
const SLOW_BUILD: std::time::Duration = std::time::Duration::from_millis(500);

/// How many threads build the pipelines ahead. A pipeline's build is mostly
/// the driver compiling its shaders, which runs on the calling thread, so a
/// few threads take a cold start's warm-up (tens of seconds of compiling on
/// a desktop driver with nothing cached) down by about as many times. A third
/// of the cores, at most four, leaves the game's own loading its share. One
/// on Android, whose GPU-driver guard names the pipeline a crashing compiler
/// was building. `LEGAIA_DIAG_PIPELINE_THREADS` sets it (a measurement knob);
/// `0` builds none ahead, for a child that draws next to nothing.
fn warm_threads() -> usize {
    if let Some(n) = std::env::var("LEGAIA_DIAG_PIPELINE_THREADS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
    {
        return n.min(16);
    }
    if cfg!(target_os = "android") {
        return 1;
    }
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    cores.div_ceil(3).clamp(1, 4)
}

/// Stops the warm-up threads and writes the cache back when the renderer
/// goes.
pub(crate) struct PipeKeeper {
    stop: Arc<AtomicBool>,
    /// Dangling once the last warm-up thread has ended.
    warming: Weak<()>,
    cache: Option<Arc<Cache>>,
    /// The window's picture mode, which the warm-up reads ([`Queue`]).
    look: Arc<AtomicU8>,
    pipes: Vec<Declared>,
}

impl PipeKeeper {
    /// Whether a warm-up thread is at work.
    pub(crate) fn warming(&self) -> bool {
        self.warming.strong_count() > 0
    }

    /// How much of the building of the declared pipelines up to `tier` is
    /// done, of how much ([`build_weight`]): equal once every one is built.
    pub(crate) fn built(&self, tier: PipelineTier) -> (usize, usize) {
        let mut sum = (0, 0);
        let look = Look::from_u8(self.look.load(Ordering::Relaxed));
        for d in self.pipes.iter().filter(|d| d.tier_in(look) <= tier) {
            sum.0 += if d.pipe.is_built() { d.weight } else { 0 };
            sum.1 += d.weight;
        }
        sum
    }

    /// Build every declared pipeline here and now and keep them. Returns how
    /// many there are.
    pub(crate) fn build_all(&self) -> usize {
        for d in &self.pipes {
            let _ = &*d.pipe;
        }
        if let Some(c) = &self.cache {
            c.save();
        }
        self.pipes.len()
    }

    /// The window draws in `look` from here on: its pipelines count into
    /// their tiers and the warm-up takes them ahead of the other modes'.
    pub(crate) fn prefer(&self, look: Look) {
        self.look.store(look as u8, Ordering::Relaxed);
    }

    /// What the cache still has to be filled for
    /// ([`crate::Renderer::pipeline_needs`]).
    pub(crate) fn needs(&self) -> Option<String> {
        let c = self.cache.as_ref()?;
        (!c.file.is_file() || !c.ready.is_set()).then(|| c.ready.needs.clone())
    }
}

impl Drop for PipeKeeper {
    fn drop(&mut self) {
        stop_warmups(|stop| Arc::ptr_eq(stop, &self.stop));
        if let Some(c) = &self.cache {
            c.save();
        }
    }
}

/// The running warm-up threads, each with its stop flag.
static WARMUPS: Mutex<Vec<(Arc<AtomicBool>, JoinHandle<()>)>> = Mutex::new(Vec::new());

fn lock_warmups() -> std::sync::MutexGuard<'static, Vec<(Arc<AtomicBool>, JoinHandle<()>)>> {
    WARMUPS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Stop the warm-up threads `which` picks and wait for each to leave the
/// driver: the pipeline it is building completes, the rest are skipped.
fn stop_warmups(which: impl Fn(&Arc<AtomicBool>) -> bool) {
    let picked: Vec<_> = {
        let mut all = lock_warmups();
        let (picked, kept) = std::mem::take(&mut *all)
            .into_iter()
            .partition(|(stop, _)| which(stop));
        *all = kept;
        picked
    };
    for (stop, handle) in picked {
        stop.store(true, Ordering::Relaxed);
        if handle.thread().id() != std::thread::current().id() {
            let _ = handle.join();
        }
    }
}

/// Stop every pipeline warm-up thread and wait until none is inside the
/// driver. Call before `std::process::exit` while a renderer is alive: an
/// exit under a pipeline compile runs the driver's destructors beneath it,
/// which faults (see the module notes). A renderer's own drop does the same
/// for its thread, and writes its cache back; here a cache with a pipeline
/// compiled on first use is written.
pub fn stop_pipeline_warmup() {
    stop_warmups(|_| true);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let caches: Vec<_> = {
            let all = CACHES.lock().unwrap_or_else(|e| e.into_inner());
            all.iter().filter_map(|(_, c)| c.upgrade()).collect()
        };
        for c in caches {
            if c.late.swap(false, Ordering::Relaxed) {
                c.save();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    /// The launcher's window opens on no cache, the preparing process fills
    /// the file, and the window's close keeps what is there.
    #[test]
    fn a_closing_window_keeps_a_fuller_cache_another_process_wrote() {
        use super::others_hold_more;
        let at = |s| Some(std::time::UNIX_EPOCH + std::time::Duration::from_secs(s));
        let full = Some((6_670_030, at(20)));
        assert!(others_hold_more(None, full, 31_947));
        assert!(others_hold_more(Some((31_947, at(10))), full, 31_947));
        // Nobody else wrote: a new driver's cache may be the smaller one.
        assert!(!others_hold_more(full, full, 31_947));
        // This process holds more, or the file has gone.
        assert!(!others_hold_more(None, full, 7_000_000));
        assert!(!others_hold_more(full, None, 31_947));
    }

    /// The warm-up gives way: with the lock held and both waiting, a frame
    /// is served first, whichever asked first.
    #[test]
    fn a_waiting_frame_goes_before_the_warm_up() {
        use std::sync::{Condvar, Mutex, mpsc};
        static Q: super::DriverQueue = super::DriverQueue {
            state: Mutex::new(super::DriverState {
                held: false,
                frames_waiting: 0,
            }),
            freed: Condvar::new(),
        };
        let held = Q.lock(true);
        let (tx, rx) = mpsc::channel();
        let ahead = {
            let tx = tx.clone();
            std::thread::spawn(move || {
                let _g = Q.lock(true);
                tx.send("warm-up").unwrap();
            })
        };
        std::thread::sleep(std::time::Duration::from_millis(50));
        let frame = std::thread::spawn(move || {
            let _g = Q.lock(false);
            tx.send("frame").unwrap();
        });
        while Q.state.lock().unwrap().frames_waiting == 0 {
            std::thread::yield_now();
        }
        drop(held);
        assert_eq!(rx.recv().unwrap(), "frame");
        assert_eq!(rx.recv().unwrap(), "warm-up");
        ahead.join().unwrap();
        frame.join().unwrap();
    }

    /// The needs a window names reach the preparing process whole, and a
    /// mark counts for the same needs alone.
    #[test]
    fn a_ready_mark_answers_for_its_own_needs() {
        let dir = std::env::temp_dir().join(format!("legaia-ready-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cache = dir.join("key.bin");
        let format = wgpu::TextureFormat::Bgra8Unorm;
        let mark = super::ReadyMark::new(&cache, format, "Card (Vulkan backend, driver 1)");
        assert_eq!(
            super::split_needs(&mark.needs),
            Some((format, "Card (Vulkan backend, driver 1)"))
        );
        assert!(!mark.is_set());
        mark.set();
        assert!(mark.is_set());
        let newer = super::ReadyMark::new(&cache, format, "Card (Vulkan backend, driver 2)");
        assert!(!newer.is_set());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A start that ended under its warm-up leaves its mark; an orderly end
    /// takes it away.
    #[test]
    fn a_warming_mark_stands_until_the_warm_up_ends() {
        let dir = std::env::temp_dir().join(format!("legaia-warming-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cache = dir.join("key.bin");
        let (crashed, unfinished) = super::WarmingMark::set(&cache);
        assert_eq!(unfinished, 0);
        // A second game beside a running one: no mark of its own, no crash.
        let (second, unfinished) = super::WarmingMark::set(&cache);
        assert!(second.is_none() && unfinished == 0);
        // A process that ends takes its lock along and leaves the file.
        let end = |mark: Option<super::WarmingMark>| {
            let mut mark = std::mem::ManuallyDrop::new(mark.unwrap());
            drop(mark._file.take());
        };
        end(crashed);
        let (again, unfinished) = super::WarmingMark::set(&cache);
        assert_eq!(unfinished, 1);
        end(again);
        let (next, unfinished) = super::WarmingMark::set(&cache);
        assert_eq!(unfinished, 2);
        drop(next);
        assert_eq!(super::WarmingMark::set(&cache).1, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_an_nvidia_driver_takes_its_pipelines_one_at_a_time() {
        if std::env::var_os("LEGAIA_DIAG_PIPELINE_SERIAL").is_some() {
            return;
        }
        assert!(super::serial_for(super::NVIDIA_VENDOR));
        assert!(!super::serial_for(0x1002));
        assert!(!super::serial_for(0x5143));
    }
}
