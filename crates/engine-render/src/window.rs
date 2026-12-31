//! Shared windowed-app helpers used by asset-viewer, engine-shell, and any
//! other binary that opens a wgpu surface via winit.
//!
//! # Usage
//!
//! ```ignore
//! struct MyApp {
//!     win: EngineWindow,
//!     // … per-app fields …
//! }
//!
//! impl ApplicationHandler for MyApp {
//!     fn resumed(&mut self, evl: &ActiveEventLoop) {
//!         if !self.win.open(evl, "My Title") { return; }
//!         self.upload_assets();
//!         self.win.request_redraw();
//!     }
//!
//!     fn window_event(&mut self, evl: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
//!         match event {
//!             WindowEvent::CloseRequested => evl.exit(),
//!             WindowEvent::Resized(s) => self.win.handle_resize(s.width, s.height),
//!             WindowEvent::RedrawRequested => {
//!                 let dt = self.win.advance_tick();
//!                 for _ in 0..target_frames(dt, 8) { self.tick(); }
//!                 // … render …
//!                 self.win.request_redraw();
//!             }
//!             _ => {}
//!         }
//!     }
//! }
//! ```

use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use glam::{Mat4, Vec3};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Icon, Window, WindowAttributes};

use crate::Renderer;

/// The icon every [`EngineWindow`] opens with: straight RGBA, width, height.
static APP_ICON: OnceLock<(Vec<u8>, u32, u32)> = OnceLock::new();

/// Give every window this process opens from now on the icon `rgba`
/// (`width * height` straight-alpha RGBA pixels). The first call wins.
/// Shown in the title bar and the task switcher on Windows and X11; macOS
/// takes the app bundle's icon instead, and Wayland the desktop entry's.
pub fn set_app_icon(rgba: Vec<u8>, width: u32, height: u32) {
    let _ = APP_ICON.set((rgba, width, height));
}

fn app_icon() -> Option<Icon> {
    let (rgba, w, h) = APP_ICON.get()?;
    Icon::from_rgba(rgba.clone(), *w, *h)
        .map_err(|e| log::warn!("window icon: {e}"))
        .ok()
}

/// Common windowed-app state: window handle, renderer, and timing.
///
/// Replaces the four identical `Option<Arc<Window>>`, `Option<Renderer>`,
/// `started_at: Instant`, `last_tick: Instant` fields that appear verbatim in
/// every windowed subcommand.
pub struct EngineWindow {
    pub window: Option<Arc<Window>>,
    pub renderer: Option<Renderer>,
    started_at: Instant,
    last_tick: Instant,
    /// Fixed-timestep accumulator (seconds). Driven by [`Self::drain_ticks`].
    accumulator: f64,
    /// Why the last [`Self::open_with`] gave up, for a host to report once
    /// the event loop has returned: a program whose window never opened has
    /// nowhere else to say so.
    pub open_error: Option<String>,
}

impl Default for EngineWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl EngineWindow {
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            window: None,
            renderer: None,
            started_at: now,
            last_tick: now,
            accumulator: 0.0,
            open_error: None,
        }
    }

    /// Call in `ApplicationHandler::resumed`. Creates a 960×720 window and
    /// renderer. Returns `true` on success; on failure logs the error, calls
    /// `evl.exit()`, and returns `false`.
    ///
    /// Returns `false` immediately if the window is already open, after giving
    /// it a new surface when [`Self::suspend`] took the old one.
    pub fn open(&mut self, evl: &ActiveEventLoop, title: &str) -> bool {
        self.open_with(evl, title, WindowSetup::default())
    }

    /// [`Self::open`] with a chosen window size and fullscreen state
    /// ([`WindowSetup`]). Presentation only: the renderer draws at whatever
    /// surface the window gets, exactly as after a manual resize.
    pub fn open_with(&mut self, evl: &ActiveEventLoop, title: &str, setup: WindowSetup) -> bool {
        if self.window.is_some() {
            self.reattach(evl);
            return false;
        }
        let (mut w, mut h) = setup.logical_size;
        // The monitor the window's remembered corner sits on. A fullscreen
        // window opens there too: `Borderless(None)` is the monitor the new
        // window is created on, which ignores the remembered corner, so a
        // game closed fullscreen on a second monitor came back on the first.
        // The same test that kept the saved corner
        // (`legaia_app_theme::placement::monitor_index_under`).
        let at_monitor = setup.position.and_then(|at| {
            let handles: Vec<_> = evl.available_monitors().collect();
            let monitors: Vec<_> = handles.iter().map(placement_monitor).collect();
            legaia_app_theme::placement::monitor_index_under(at, &monitors)
                .map(|i| handles[i].clone())
        });
        // Fitted when fullscreen too: the inner size is the window a later
        // `F11` returns to, which must fit the monitor as well.
        if setup.fit_to_monitor {
            // The monitor the window will open on: the one its remembered
            // corner sits on, else the primary.
            let monitor = at_monitor
                .clone()
                .or_else(|| evl.primary_monitor())
                .or_else(|| evl.available_monitors().next());
            if let Some(m) = monitor {
                let k = m.scale_factor().max(0.1);
                let s = m.size();
                if setup.double_on_large_unscaled
                    && large_unscaled_monitor((s.width, s.height), m.scale_factor())
                {
                    (w, h) = (w * 2.0, h * 2.0);
                }
                (w, h) = fit_to_monitor((w, h), (f64::from(s.width) / k, f64::from(s.height) / k));
            }
        }
        let mut attrs = WindowAttributes::default()
            .with_title(title)
            .with_window_icon(app_icon())
            .with_inner_size(winit::dpi::LogicalSize::new(w, h))
            .with_min_inner_size(winit::dpi::LogicalSize::new(
                WindowSetup::MIN_LOGICAL.0,
                WindowSetup::MIN_LOGICAL.1,
            ))
            .with_fullscreen(
                setup
                    .fullscreen
                    .then_some(winit::window::Fullscreen::Borderless(at_monitor)),
            )
            // Shown below, once there is a device to draw with: making one
            // takes up to a second, which an empty black window would show.
            .with_visible(setup.fullscreen);
        if let Some([x, y]) = setup.position.filter(|_| !setup.fullscreen) {
            attrs = attrs.with_position(winit::dpi::PhysicalPosition::new(x, y));
        }
        let window = match evl.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                log::error!("create_window: {e:#}");
                self.open_error = Some(format!("{e:#}"));
                evl.exit();
                return false;
            }
        };
        let size = window.inner_size();
        let renderer = match Renderer::new_with(
            window.clone(),
            size.width,
            size.height,
            setup.warm_pipelines,
        ) {
            Ok(r) => r,
            Err(e) => {
                log::error!("Renderer::new: {e:#}");
                self.open_error = Some(format!("{e:#}"));
                evl.exit();
                return false;
            }
        };
        window.set_visible(true);
        self.started_at = Instant::now();
        self.last_tick = self.started_at;
        self.window = Some(window);
        self.renderer = Some(renderer);
        true
    }

    /// Call in `ApplicationHandler::suspended`, which only a mobile system
    /// sends: the native window is about to be destroyed. The next `resumed`
    /// puts a new surface under the same renderer ([`Self::open_with`]).
    pub fn suspend(&mut self) {
        if let Some(r) = self.renderer.as_mut() {
            r.release_surface();
        }
    }

    fn reattach(&mut self, evl: &ActiveEventLoop) {
        let (Some(w), Some(r)) = (self.window.clone(), self.renderer.as_mut()) else {
            return;
        };
        if r.has_surface() {
            return;
        }
        let size = w.inner_size();
        if let Err(e) = r.attach_surface(w, size.width, size.height) {
            log::error!("window: {e:#}");
            self.open_error = Some(format!("{e:#}"));
            evl.exit();
        }
        // The time away is not play time.
        self.last_tick = Instant::now();
        self.accumulator = 0.0;
        self.request_redraw();
    }

    /// Call in `WindowEvent::Resized`.
    pub fn handle_resize(&mut self, width: u32, height: u32) {
        if let Some(r) = self.renderer.as_mut() {
            r.resize(width, height);
        }
    }

    pub fn renderer(&self) -> Option<&Renderer> {
        self.renderer.as_ref()
    }

    pub fn renderer_mut(&mut self) -> Option<&mut Renderer> {
        self.renderer.as_mut()
    }

    /// Surface dimensions `(width, height)`, or `(0, 0)` before open.
    pub fn surface_size(&self) -> (u32, u32) {
        self.renderer.as_ref().map_or((0, 0), |r| r.surface_size())
    }

    /// Seconds elapsed since the window was opened.
    pub fn elapsed_secs(&self) -> f32 {
        self.started_at.elapsed().as_secs_f32()
    }

    /// Advance the last-tick timestamp and return how much time has passed
    /// since the previous call (capped at `cap_ms` milliseconds).
    pub fn advance_tick(&mut self, cap_ms: u64) -> Duration {
        let now = Instant::now();
        let dt = now
            .duration_since(self.last_tick)
            .min(Duration::from_millis(cap_ms));
        self.last_tick = now;
        dt
    }

    /// Fixed-timestep helper: add `dt` to the internal accumulator, drain it
    /// in 1/60-s chunks, and return how many game ticks to run (capped at
    /// `max_ticks`). Keeps the game tick rate at 60 Hz independent of VSync.
    pub fn drain_ticks(&mut self, dt: Duration, max_ticks: u32) -> u32 {
        const TICK_DT: f64 = 1.0 / 60.0;
        self.accumulator += dt.as_secs_f64();
        let mut count = 0u32;
        while self.accumulator >= TICK_DT && count < max_ticks {
            self.accumulator -= TICK_DT;
            count += 1;
        }
        count
    }

    pub fn request_redraw(&self) {
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    /// Whether the window has the keyboard.
    pub fn has_focus(&self) -> bool {
        self.window.as_ref().is_some_and(|w| w.has_focus())
    }

    /// The refresh rate of the display the window is on, where the platform
    /// tells it, or the one the phone app asks its display for.
    pub fn refresh_hz(&self) -> Option<f32> {
        let told = (self.window.as_ref()?.current_monitor())
            .and_then(|m| m.refresh_rate_millihertz())
            .map(|mhz| mhz as f32 / 1000.0);
        known_refresh_hz(told, cfg!(target_os = "android"))
    }

    /// Whether the window is fullscreen now.
    pub fn is_fullscreen(&self) -> bool {
        self.window
            .as_ref()
            .is_some_and(|w| w.fullscreen().is_some())
    }

    /// Enter or leave borderless fullscreen on the window's current monitor.
    /// The `Resized` event that follows resizes the surface as usual.
    pub fn set_fullscreen(&self, on: bool) {
        if let Some(w) = &self.window {
            w.set_fullscreen(on.then_some(winit::window::Fullscreen::Borderless(None)));
        }
    }
}

/// A winit monitor as the placement rules read it
/// ([`legaia_app_theme::placement::Monitor`], physical pixels).
pub fn placement_monitor(
    m: &winit::monitor::MonitorHandle,
) -> legaia_app_theme::placement::Monitor {
    legaia_app_theme::placement::Monitor {
        x: m.position().x,
        y: m.position().y,
        width: m.size().width,
        height: m.size().height,
        scale: m.scale_factor(),
    }
}

/// The window [`EngineWindow::open_with`] creates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowSetup {
    /// Inner size in logical pixels (the OS scales it for HiDPI).
    pub logical_size: (f64, f64),
    /// Open as a borderless fullscreen window: on the monitor
    /// [`Self::position`] sits on, else the one the desktop opens it on.
    pub fullscreen: bool,
    /// The outer top-left corner in physical pixels, for a window put back
    /// where it last closed (the host checks it is still on a monitor);
    /// `None` lets the desktop place it. Ignored when fullscreen.
    pub position: Option<[i32; 2]>,
    /// Build every render pipeline ahead on a background thread
    /// ([`Renderer::new_with`]); off for a window that draws a few (the
    /// launcher), whose pipelines are then built by their first draw.
    pub warm_pipelines: bool,
    /// Shrink [`Self::logical_size`], keeping its shape, so the window fits
    /// the monitor it opens on ([`fit_to_monitor`]): a 960x720 window on a
    /// laptop at 200% is 1920x1440 physical pixels, taller than its screen.
    /// Off for a scripted capture, whose surface must not depend on the
    /// desktop it runs on.
    pub fit_to_monitor: bool,
    /// Open at twice [`Self::logical_size`] on a large monitor the desktop
    /// does not scale ([`large_unscaled_monitor`]), as if it reported 200%,
    /// then fit as [`Self::fit_to_monitor`] fits. Read only with that on.
    /// The launcher's choice: its 960x720 stage reads small on a 1440p or
    /// 4K screen left at 100%. A scaled or smaller monitor is unchanged.
    pub double_on_large_unscaled: bool,
}

/// The smallest monitor, in physical pixels, that
/// [`WindowSetup::double_on_large_unscaled`] doubles a window on (the rule
/// Explorer's first-start zoom shares, `legaia_app_theme::placement`).
pub const LARGE_MONITOR: (u32, u32) = legaia_app_theme::placement::LARGE_MONITOR;

/// Whether a monitor of `physical` pixels at desktop scale `scale_factor` is
/// large and unscaled: at least [`LARGE_MONITOR`] both ways (either
/// orientation) with the desktop reporting no scaling (`1.0`).
pub fn large_unscaled_monitor(physical: (u32, u32), scale_factor: f64) -> bool {
    legaia_app_theme::placement::large_unscaled(physical, scale_factor)
}

/// `size` shrunk, keeping its shape, to fit within [`MONITOR_SHARE`] of a
/// monitor of logical size `monitor` (room for the title bar and a task
/// bar). A size that fits, or a monitor that reports nothing, is kept.
pub fn fit_to_monitor(size: (f64, f64), monitor: (f64, f64)) -> (f64, f64) {
    let (mw, mh) = (monitor.0 * MONITOR_SHARE, monitor.1 * MONITOR_SHARE);
    if mw <= 0.0 || mh <= 0.0 || (size.0 <= mw && size.1 <= mh) {
        return size;
    }
    let k = (mw / size.0).min(mh / size.1);
    let (w, h) = ((size.0 * k).floor(), (size.1 * k).floor());
    (
        w.max(WindowSetup::MIN_LOGICAL.0),
        h.max(WindowSetup::MIN_LOGICAL.1),
    )
}

/// The share of a monitor's width and height a window is fitted into.
pub const MONITOR_SHARE: f64 = 0.9;

impl Default for WindowSetup {
    /// The 960x720 window every engine binary has always opened.
    fn default() -> Self {
        Self::scaled(Self::DEFAULT_SCALE, false)
    }
}

impl WindowSetup {
    /// The window scales offered: 640x480 up to 1920x1440.
    pub const SCALES: std::ops::RangeInclusive<u8> = 2..=6;
    /// 960x720.
    pub const DEFAULT_SCALE: u8 = 3;
    /// The smallest inner size a window can be dragged to: the PlayStation's
    /// own 320x240 display. Below it the game's picture is a minification
    /// and the in-frame `F12` panel cuts its rows off at the window's edge,
    /// so the desktop is asked to stop there. A host with a larger floor
    /// (the launcher's stage) sets its own after opening.
    pub const MIN_LOGICAL: (f64, f64) = (320.0, 240.0);

    /// The PlayStation's 320x240 display times `scale` (clamped to
    /// [`Self::SCALES`]).
    pub fn scaled(scale: u8, fullscreen: bool) -> Self {
        let k = f64::from(scale.clamp(*Self::SCALES.start(), *Self::SCALES.end()));
        Self {
            logical_size: (320.0 * k, 240.0 * k),
            fullscreen,
            position: None,
            warm_pipelines: true,
            fit_to_monitor: false,
            double_on_large_unscaled: false,
        }
    }
}

/// The far clip plane every engine camera uses.
///
/// **Nothing in a Legaia scene is ever distance-culled.** A field map is
/// `256 x 256` tiles of 128 units (~16 k units across, ~23 k diagonal); the
/// overworld walk camera projects that through a 6x world scale, so eye-space
/// depth runs to ~140 k. One flat constant an order of magnitude past that
/// keeps *every* mesh - floor slabs, staircases, wall sections, the far side
/// of a continent - inside the frustum from any vantage, at any camera-distance
/// preset. The engine is not on a PSX depth budget, so the far plane is not a
/// draw-distance knob.
///
/// Raising the far plane costs no depth precision: for `near << far` the
/// projected depth is `1 - near/z + O(near/far)`, i.e. governed by the *near*
/// plane alone.
pub const SCENE_FAR: f32 = 1_000_000.0;

/// Near plane for the orbit-family cameras, from the framing distance.
///
/// The near plane is the *only* clip that can make close geometry vanish, so it
/// is kept at a few units instead of the old `distance * 0.05` (which put the
/// near plane 100-1600 units in front of the eye on a town / world-map framing
/// and clipped whole wall and floor bodies out of the view as the camera moved
/// over them). The tiny-model asset-viewer previews still need a sub-unit near
/// plane, so it scales with the framing distance but clamps into
/// `[0.05, 8.0]` - big scenes get the constant 8-unit plane, a unit-radius TMD
/// preview keeps its 0.05.
pub fn scene_clip_planes(distance: f32) -> (f32, f32) {
    ((distance * 0.005).clamp(0.05, 8.0), SCENE_FAR)
}

/// Orbit-camera MVP used by all scene viewers.
///
/// Frames the given AABB, orbits it at `orbit_speed` radians/second, and
/// uses the standard PSX convention (60° FOV, Y-up camera, Y-down geometry).
/// Because callers draw their geometry Y-flipped (`scale(1,-1,1)`), this frames
/// the *flipped* centre (`-(lo.y+hi.y)/2`) with the eye above it - otherwise an
/// off-centre scene renders from underneath ("ground on the ceiling"). That Y
/// flip alone is a reflection, so the returned matrix ends in a Z flip: the
/// chain is then a rotation and the scene keeps retail's handedness instead of
/// drawing as its mirror image.
///
/// # Parameters
/// - `aabb_lo`, `aabb_hi` - world-space bounding box of the scene.
/// - `orbit_speed` - angular velocity in radians/second (typical: 0.15–0.25).
/// - `eye_height` - fraction of `distance` to push the eye above centre
///   (positive = up in camera space; typical: 0.4–0.45).
/// - `elapsed_secs` - time since the window was opened; drives the angle.
/// - `aspect` - viewport width / height.
pub fn orbit_camera_mvp(
    aabb_lo: [f32; 3],
    aabb_hi: [f32; 3],
    orbit_speed: f32,
    eye_height: f32,
    elapsed_secs: f32,
    aspect: f32,
) -> Mat4 {
    let lo = Vec3::from(aabb_lo);
    let hi = Vec3::from(aabb_hi);
    // Meshes are drawn Y-flipped (`scale(1,-1,1)`) to convert PSX Y-down to the
    // renderer's Y-up, so the drawn geometry's Y-range is `[-hi.y, -lo.y]`.
    // Frame *that* flipped centre. Framing the raw, un-flipped AABB (as before)
    // put the look target on the opposite Y side from the geometry whenever the
    // model isn't centred on Y=0 - large off-centre field/battle scenes then
    // rendered from underneath ("ground on the ceiling"). Centred single models
    // (the asset-viewer's TMD previews) have `lo.y ≈ -hi.y`, so this is a no-op
    // for them. Same correction the world-map camera already carries.
    // The callers' Y-only flip is a reflection; this camera adds the Z flip
    // (`mirror_fix`, applied first) so the whole chain is a half turn about X
    // and the scene is not drawn as its mirror image. The framing centre is
    // taken in that doubly-flipped space.
    let center = Vec3::new(
        (lo.x + hi.x) * 0.5,
        -(lo.y + hi.y) * 0.5,
        -(lo.z + hi.z) * 0.5,
    );
    let radius = ((hi - lo).length() * 0.5).max(1.0);
    let distance = radius / 30f32.to_radians().tan() * 1.6;
    let angle = elapsed_secs * orbit_speed;
    // +Y is up after the flip, so the eye sits *above* the centre and looks down
    // at the model (a natural 3/4 vantage), matching `world_map_camera_mvp`.
    let eye = center
        + Vec3::new(
            distance * angle.cos(),
            distance * eye_height,
            distance * angle.sin(),
        );
    let view = glam::camera::rh::view::look_at_mat4(eye, center, Vec3::Y);
    let (near, far) = scene_clip_planes(distance);
    let proj = glam::camera::rh::proj::directx::perspective(
        60f32.to_radians(),
        aspect.max(0.01),
        near,
        far,
    );
    let mirror_fix = Mat4::from_scale(Vec3::new(1.0, 1.0, -1.0));
    proj * view * mirror_fix
}

/// Camera MVP for the world-map mode, driven by the live
/// [`WorldMapController`](../../engine_core/world_map/struct.WorldMapController.html)
/// state instead of wall-clock time.
///
/// The world map is viewed from an elevated, slightly-angled vantage that the
/// player rotates (`azimuth`), raises/lowers (`zoom`), and pans (`pan_x` /
/// `pan_z`) - mirroring the top-view debug camera's controls. The kingdom pack
/// is drawn **Y-flipped** (`scale(1,-1,1)`) to convert the PSX Y-down geometry
/// to the renderer's Y-up, so its drawn Y-range is `[-hi.y, -lo.y]`; this camera
/// frames that flipped centre and sits at *positive* Y, looking down on the
/// terrain. (Framing the raw, un-flipped AABB - as an earlier version did -
/// put the eye on the opposite Y side and rendered the map from underneath.)
///
/// # Parameters
/// - `aabb_lo`, `aabb_hi` - world-space bounding box of the loaded map meshes.
/// - `azimuth` - PSX angle units (`4096` = full turn) from `controller.azimuth`.
/// - `zoom` - height/zoom delta from `controller.zoom`; positive pulls the
///   camera in (lower + closer), negative pushes it out.
/// - `pan_x`, `pan_z` - top-view scroll from `controller.camera_x/_z`, added to
///   the framing centre in world units.
/// - `aspect` - viewport width / height.
pub fn world_map_camera_mvp(
    aabb_lo: [f32; 3],
    aabb_hi: [f32; 3],
    azimuth: i32,
    zoom: i32,
    pan_x: i32,
    pan_z: i32,
    aspect: f32,
) -> Mat4 {
    Mat4::from_cols_array(&legaia_engine_camera::psx_camera::world_map_top_view_vp(
        aabb_lo, aabb_hi, azimuth, zoom, pan_x, pan_z, aspect,
    ))
}

/// Camera MVP for the **overworld walk view** (game mode `0x03` on a kingdom
/// continent, `map01`/`map02`/`map03`).
///
/// Same player-follow / azimuth / zoom / pan controls as
/// [`world_map_camera_mvp`], but framed the way retail frames the overworld:
/// a **wider, more steeply-overhead** vantage. The top-view debug camera
/// ([`world_map_camera_mvp`]) sits at a `0.7·distance` height (a shallow ~35deg
/// pitch good for surveying the whole continent); walking around a kingdom
/// instead wants a higher, closer-overhead radius around the player so the
/// nearby terrain reads at a useful scale. This keeps the two cameras separate
/// so tuning one doesn't disturb the other.
///
/// Geometry matches [`world_map_camera_mvp`]: the continent is drawn Y-flipped
/// (`scale(1,-1,1)`), so the eye sits at *positive* Y looking down on the
/// flipped terrain centre (offset by the player-follow `pan_x` / `pan_z`).
///
/// # Parameters
/// Identical to [`world_map_camera_mvp`].
pub fn walk_view_camera_mvp(
    aabb_lo: [f32; 3],
    aabb_hi: [f32; 3],
    azimuth: i32,
    zoom: i32,
    pan_x: i32,
    pan_z: i32,
    aspect: f32,
) -> Mat4 {
    let lo = Vec3::from(aabb_lo);
    let hi = Vec3::from(aabb_hi);
    let center = Vec3::new(
        (lo.x + hi.x) * 0.5 + pan_x as f32,
        -(lo.y + hi.y) * 0.5,
        (lo.z + hi.z) * 0.5 + pan_z as f32,
    );
    let radius = ((hi - lo).length() * 0.5).max(1.0);
    let base_distance = radius / 30f32.to_radians().tan() * 1.6;
    let zoom_mult = (1.0 - (zoom as f32) / 512.0).clamp(0.25, 3.0);
    let distance = base_distance * zoom_mult;
    let angle = (azimuth as f32) / 4096.0 * std::f32::consts::TAU;
    // Steeper overhead than the top-view survey camera: `1.4·distance` of
    // height gives a ~54deg downward pitch (vs the top-view's ~35deg), the
    // higher-angle framing retail uses while walking the continent.
    const WALK_EYE_HEIGHT: f32 = 1.4;
    let eye = center
        + Vec3::new(
            distance * angle.cos(),
            distance * WALK_EYE_HEIGHT,
            distance * angle.sin(),
        );
    let view = glam::camera::rh::view::look_at_mat4(eye, center, Vec3::Y);
    let (near, far) = scene_clip_planes(distance);
    let proj = glam::camera::rh::proj::directx::perspective(
        60f32.to_radians(),
        aspect.max(0.01),
        near,
        far,
    );
    proj * view
}

/// Legacy orbit-based cutscene framing, kept as a reference / regression target.
///
/// SUPERSEDED in production by the exact retail PSX GTE path: the shell's
/// `compute_scene_camera` cutscene branch now builds the shot with
/// `psx_camera_mvp` (`screen = H*(R*(v - focus) + tr_eye)/Ze`, `FUN_800172c0`),
/// driving the eye-back depth from the op-`0x45` offset-slot-5 translation
/// (`0x800840B8`) instead of a scene-AABB radius. This orbit approximation
/// remains only because its heading/pitch/FOV unit tests document the framing
/// invariants; it is no longer wired into a live render path.
///
/// Camera MVP for an in-engine cutscene (the `opdeene` opening prologue),
/// framing the cutscene's look-at point from a heading-rotated vantage.
///
/// The parameters come from the cutscene timeline's executed op-`0x45` Camera
/// Configure ops, committed to the engine globals by `FUN_801DE084`:
///
/// - `look_at` - the camera focus/target. The retail camera stores the
///   *negated* focus X/Z in `_DAT_80089118` / `_DAT_80089120` (the GTE
///   translation = `-focus`, confirmed by the follow-cam `FUN_801DBE9C` which
///   sets them to `-(anchor+0x14)` / `-(anchor+0x18)`), so the engine negates
///   params 6 / 8 back to a world-space focus before calling this; Y (param 7)
///   is stored un-negated.
/// - `yaw_radians` - heading, from op-`0x45` param 1 (`_DAT_8007b792`, the
///   camera yaw; PSX `4096` = full turn, converted by the caller).
/// - `fov_radians` - vertical FOV derived from op-`0x45` param 9
///   (`_DAT_8007b6f4`), which retail writes to the GTE H projection register
///   via `setCopControlWord` - the focal length / zoom.
///
/// Unlike [`orbit_camera_mvp`] (which rotates with wall-clock time) this is a
/// static cinematic shot: the eye orbits the focus by `(yaw, pitch)` at a
/// distance derived from the scene AABB. Geometry uses the same PSX Y-down
/// convention as [`orbit_camera_mvp`] / [`world_map_camera_mvp`] (eye pushed to
/// *negative* Y to sit above, `+Y` look-at up vector).
///
/// `pitch_radians` is the decoded op-`0x45` camera pitch (slot 0 =
/// `_DAT_8007B790`, the GTE `RotMatrixX` angle; see `docs/subsystems/cutscene.md`):
/// positive tilts the eye **above** the focus looking down. Heading and pitch
/// are real params; the FOV is the op-`0x45` GTE `H` (slot 9). The eye
/// **distance** is *not* a pinned param (retail places the eye at the GTE
/// translation and projects through `H` rather than using an explicit eye
/// offset), so the orbit radius stays a scene-sized approximation.
///
/// REF: FUN_800172C0, FUN_80026988
///
/// `FUN_800172C0` (SCUS) builds the retail view rotation from the three
/// camera-angle globals through the Euler kernel `FUN_80026988`, which forms
/// `Rx(pitch) * Ry(yaw) * Rz(roll)` inline from the sin/cos LUT at
/// `0x80070A2C` (each angle masked to 12 bits, `4096 = 360 deg`). This MVP
/// folds the pitch + yaw pair into a spherical orbit +
/// `glam::camera::rh::view::look_at_mat4` rather than a literal `RotMatrixX` *
/// `RotMatrixY` matrix product, then rolls the resulting view frame; the
/// visible result matches retail's framing.
///
/// **Roll is a real retail term, and it is applied.** Retail composes three
/// axis factors and `roll_radians` is the third: an executing census of every
/// MAN record on the disc
/// (`crates/engine-core/tests/thread_camera_roll_execution.rs`) finds
/// control-flow-reachable Configure beats staging a non-zero roll in eight
/// scenes, in-range and held across the beats of one shot. Roll enters as a
/// camera-space rotation about the view axis, applied after the orbit places
/// the eye - the up vector that `glam::camera::rh::view::look_at_mat4` fixes
/// to `+Y` is what a non-zero `_DAT_8007B794` rotates.
#[allow(clippy::too_many_arguments)]
pub fn cutscene_camera_mvp(
    look_at: [f32; 3],
    pitch_radians: f32,
    yaw_radians: f32,
    roll_radians: f32,
    fov_radians: f32,
    aabb_lo: [f32; 3],
    aabb_hi: [f32; 3],
    aspect: f32,
) -> Mat4 {
    let center = Vec3::from(look_at);
    let lo = Vec3::from(aabb_lo);
    let hi = Vec3::from(aabb_hi);
    // Eye distance is the one un-pinned retail quantity (the GTE camera
    // carries no distance scalar - docs/subsystems/cutscene.md). Frame a
    // fixed world half-extent around the focus through the DECODED FOV:
    // retail's narrow GTE-H projections (H 792 -> ~17 degrees) then pull
    // the shot in to the close vignette framing the captured intro shots
    // show, and wider H values naturally back the eye off. The previous
    // scene-AABB radius model broke on multi-area cutscene scenes
    // (opdeene stages its vignette islands across the whole map, so the
    // AABB radius pushed the shot out to a satellite view). The AABB now
    // only caps the distance so a small scene can't be over-shot.
    const FRAME_HALF_EXTENT: f32 = 600.0;
    let radius = ((hi - lo).length() * 0.5).max(1.0);
    let fov = fov_radians.clamp(10f32.to_radians(), 120f32.to_radians());
    let distance = (FRAME_HALF_EXTENT / (fov * 0.5).tan())
        .min(radius / 30f32.to_radians().tan() * 1.2)
        .max(64.0);
    // Spherical orbit of the focus by the decoded heading + pitch. At yaw 0 the
    // eye sits in front (`+Z`); positive pitch raises it above the focus (`-Y`
    // under Y-down) so the shot looks down. Pitch is clamped shy of straight
    // down/up so the look-at up vector never degenerates.
    let pitch = pitch_radians.clamp(-80f32.to_radians(), 80f32.to_radians());
    let (ys, yc) = yaw_radians.sin_cos();
    let (ps, pc) = pitch.sin_cos();
    let eye = center + Vec3::new(distance * pc * ys, -distance * ps, distance * pc * yc);
    let view = glam::camera::rh::view::look_at_mat4(eye, center, Vec3::Y);
    // Retail's third factor. `FUN_80026988` composes `Rz(roll)` after
    // `Rx * Ry`, i.e. it rotates about the axis the first two already
    // aimed - the view axis - so in this orbit rendition the equivalent is a
    // roll of the view frame, left-multiplied onto the look-at view.
    let view = Mat4::from_rotation_z(roll_radians) * view;
    let (near, far) = scene_clip_planes(distance);
    let proj = glam::camera::rh::proj::directx::perspective(fov, aspect.max(0.01), near, far);
    proj * view
}

#[cfg(test)]
mod camera_tests {
    use super::*;

    const LO: [f32; 3] = [-100.0, -100.0, -100.0];
    const HI: [f32; 3] = [100.0, 100.0, 100.0];

    fn finite(m: &Mat4) -> bool {
        m.to_cols_array().iter().all(|v| v.is_finite())
    }

    /// A field map is 256x256 tiles of 128 units.
    const FIELD_MAP_SPAN: f32 = 256.0 * 128.0;

    /// Depth of `p` under `mvp`, or `None` when the point is behind the eye
    /// (`w <= 0`, which the rasteriser clips regardless of the far plane).
    fn depth_of(mvp: &Mat4, p: Vec3) -> Option<f32> {
        let c = *mvp * p.extend(1.0);
        (c.w > 0.0).then(|| c.z / c.w)
    }

    /// GUARD (no distance cull): every corner of a full-size field map stays
    /// inside the depth range of the orbit-family cameras, even though those
    /// cameras frame only a small player-sized box. The old
    /// `far = distance * 4 + 1000` was derived from the *framing* box, not the
    /// scene, so the far half of a town (floor slabs, stairs, the far wall)
    /// fell behind the far plane and blinked in and out as the framing box
    /// moved with the player.
    #[test]
    fn far_plane_never_clips_a_full_field_map() {
        // The follow/debug orbit frames a 700-unit half-box around the player
        // (`camera_mvp`'s FIELD_VIEW_HALF), while the map itself spans 32 k.
        let (lo, hi) = ([-700.0, -700.0, -700.0], [700.0, 700.0, 700.0]);
        let cams = [
            orbit_camera_mvp(lo, hi, 0.25, 0.85, 3.0, 4.0 / 3.0),
            world_map_camera_mvp(lo, hi, 0, 0, 0, 0, 4.0 / 3.0),
            walk_view_camera_mvp(lo, hi, 0, 0, 0, 0, 4.0 / 3.0),
        ];
        let s = FIELD_MAP_SPAN;
        for (i, mvp) in cams.iter().enumerate() {
            for &x in &[-s, 0.0, s] {
                for &y in &[-2000.0f32, 0.0, 2000.0] {
                    for &z in &[-s, 0.0, s] {
                        let Some(d) = depth_of(mvp, Vec3::new(x, y, z)) else {
                            continue; // behind the eye: not a distance cull
                        };
                        assert!(
                            d <= 1.0,
                            "camera {i}: ({x}, {y}, {z}) is far-clipped (depth {d})"
                        );
                    }
                }
            }
        }
    }

    /// The orbit camera does not mirror the scene: with the callers' Y-only
    /// model flip applied, the chain to the screen is a rotation (positive
    /// determinant in the x/y/z basis the GTE uses: screen x right, screen y
    /// down, depth into the screen). A Y-only flip under `look_at_rh` drew
    /// the mirror image, which the field pass's NCLIP cull then culled from
    /// the wrong side (the F3 debug view lost every floor).
    #[test]
    fn orbit_camera_keeps_retail_handedness() {
        let (lo, hi) = ([-500.0, -500.0, -500.0], [500.0, 500.0, 500.0]);
        let flip_y = Mat4::from_scale(Vec3::new(1.0, -1.0, 1.0));
        let m = orbit_camera_mvp(lo, hi, 0.25, 0.85, 3.0, 1.0) * flip_y;
        let screen = |p: Vec3| {
            let c = m * p.extend(1.0);
            // NDC y is up; the GTE's screen y is down.
            Vec3::new(c.x / c.w, -c.y / c.w, c.w)
        };
        let o = screen(Vec3::ZERO);
        let ex = screen(Vec3::new(10.0, 0.0, 0.0)) - o;
        let ey = screen(Vec3::new(0.0, 10.0, 0.0)) - o;
        let ez = screen(Vec3::new(0.0, 0.0, 10.0)) - o;
        // Orientation of the projected basis (x, y screen, w = depth).
        let det = ex.dot(ey.cross(ez));
        assert!(det > 0.0, "orbit camera mirrors the scene (det {det})");
    }

    /// GUARD (no near cull): the near plane stays within a few units of the
    /// eye at every framing distance the engine uses, so a wall / floor body
    /// the camera passes close to is never clipped away. The old
    /// `near = distance * 0.05` put the plane 100-1600 units out on town and
    /// world-map framings - whole bodies vanished when the camera swept over
    /// them.
    #[test]
    fn near_plane_stays_within_a_few_units_of_the_lens() {
        for distance in [2.8f32, 50.0, 138.0, 2400.0, 32_000.0, 250_000.0] {
            let (near, far) = scene_clip_planes(distance);
            assert!(
                (0.05..=8.0).contains(&near),
                "distance {distance}: near {near} outside [0.05, 8]"
            );
            assert!(near < distance * 0.5, "distance {distance}: near {near}");
            assert_eq!(far, SCENE_FAR);
        }
    }

    /// The default window is the 960x720 one every binary always opened;
    /// scales clamp into the offered range.
    #[test]
    fn fit_to_monitor_keeps_the_shape_and_a_size_that_fits() {
        // 960x720 on a 1920x1080 screen at 200% (960x540 logical).
        assert_eq!(
            fit_to_monitor((960.0, 720.0), (960.0, 540.0)),
            (648.0, 486.0)
        );
        assert_eq!(
            fit_to_monitor((960.0, 720.0), (1920.0, 1080.0)),
            (960.0, 720.0)
        );
        assert_eq!(fit_to_monitor((960.0, 720.0), (0.0, 0.0)), (960.0, 720.0));
        assert_eq!(
            fit_to_monitor((960.0, 720.0), (100.0, 100.0)),
            (320.0, 240.0)
        );
    }

    /// Doubling asks a large monitor at 100%: 1440p and 4K at 1.0 double,
    /// a scaled one or a 1080p one does not.
    #[test]
    fn large_unscaled_monitor_needs_both_size_and_no_scaling() {
        assert!(large_unscaled_monitor((2560, 1440), 1.0));
        assert!(large_unscaled_monitor((3840, 2160), 1.0));
        assert!(large_unscaled_monitor((1440, 2560), 1.0), "portrait");
        assert!(!large_unscaled_monitor((2560, 1440), 1.25));
        assert!(!large_unscaled_monitor((3840, 2160), 2.0));
        assert!(!large_unscaled_monitor((1920, 1080), 1.0));
        assert!(!large_unscaled_monitor((2560, 1080), 1.0), "ultrawide 1080");
        assert!(!WindowSetup::default().double_on_large_unscaled);
        // The launcher's 960x720 doubled on 2560x1440 fits as 1728x1296,
        // whose stage draws at 3x; on 4K it stays 1920x1440 (4x).
        assert_eq!(
            fit_to_monitor((1920.0, 1440.0), (2560.0, 1440.0)),
            (1728.0, 1296.0)
        );
        assert_eq!(
            fit_to_monitor((1920.0, 1440.0), (3840.0, 2160.0)),
            (1920.0, 1440.0)
        );
    }

    #[test]
    fn window_setup_default_and_clamp() {
        assert_eq!(WindowSetup::default().logical_size, (960.0, 720.0));
        assert!(!WindowSetup::default().fullscreen);
        assert_eq!(WindowSetup::scaled(0, true).logical_size, (640.0, 480.0));
        assert_eq!(
            WindowSetup::scaled(99, false).logical_size,
            (1920.0, 1440.0)
        );
    }

    /// GUARD: the far plane clears the overworld walk camera's 6x world scale.
    /// `psx_camera_mvp` (engine-shell) projects the continent through a 6x
    /// scale with an eye-back depth of ~11 k, so the eye-space depth of the
    /// far side of a kingdom is `6 * span + tr.z`. The old 60 000 cut that to
    /// ~8.5 k *world* units of draw distance - visible terrain pop-in.
    #[test]
    fn far_plane_clears_the_overworld_six_x_world_scale() {
        const WORLD_SCALE: f32 = 6.0;
        const EYE_BACK: f32 = 11_041.0;
        let deepest = WORLD_SCALE * FIELD_MAP_SPAN * std::f32::consts::SQRT_2 + EYE_BACK;
        assert!(
            SCENE_FAR > deepest * 2.0,
            "SCENE_FAR {SCENE_FAR} must clear the 6x-scaled continent depth {deepest}"
        );
    }

    #[test]
    fn world_map_camera_mvp_is_finite() {
        let m = world_map_camera_mvp(LO, HI, 0, 0, 0, 0, 16.0 / 9.0);
        assert!(finite(&m));
    }

    #[test]
    fn world_map_camera_azimuth_rotates_view() {
        let a = world_map_camera_mvp(LO, HI, 0, 0, 0, 0, 1.5);
        let b = world_map_camera_mvp(LO, HI, 1024, 0, 0, 0, 1.5);
        // A quarter turn must change the projection.
        assert_ne!(a.to_cols_array(), b.to_cols_array());
        assert!(finite(&b));
    }

    #[test]
    fn world_map_camera_zoom_changes_distance() {
        let near = world_map_camera_mvp(LO, HI, 0, 256, 0, 0, 1.5);
        let far = world_map_camera_mvp(LO, HI, 0, -256, 0, 0, 1.5);
        assert_ne!(near.to_cols_array(), far.to_cols_array());
    }

    #[test]
    fn world_map_camera_pan_shifts_view() {
        let a = world_map_camera_mvp(LO, HI, 0, 0, 0, 0, 1.5);
        let b = world_map_camera_mvp(LO, HI, 0, 0, 64, -64, 1.5);
        assert_ne!(a.to_cols_array(), b.to_cols_array());
    }

    #[test]
    fn world_map_camera_extreme_zoom_clamps_finite() {
        // Zoom far past the clamp band in both directions stays finite.
        let zoomed_in = world_map_camera_mvp(LO, HI, 0, 100_000, 0, 0, 1.5);
        let zoomed_out = world_map_camera_mvp(LO, HI, 0, -100_000, 0, 0, 1.5);
        assert!(finite(&zoomed_in));
        assert!(finite(&zoomed_out));
    }

    #[test]
    fn walk_view_camera_mvp_is_finite_and_responds_to_controls() {
        let base = walk_view_camera_mvp(LO, HI, 0, 0, 0, 0, 16.0 / 9.0);
        assert!(finite(&base));
        // azimuth / zoom / pan each change the projection, and extremes clamp.
        assert_ne!(
            base.to_cols_array(),
            walk_view_camera_mvp(LO, HI, 1024, 0, 0, 0, 16.0 / 9.0).to_cols_array()
        );
        assert_ne!(
            base.to_cols_array(),
            walk_view_camera_mvp(LO, HI, 0, 256, 0, 0, 16.0 / 9.0).to_cols_array()
        );
        assert_ne!(
            base.to_cols_array(),
            walk_view_camera_mvp(LO, HI, 0, 0, 64, -64, 16.0 / 9.0).to_cols_array()
        );
        assert!(finite(&walk_view_camera_mvp(LO, HI, 0, 100_000, 0, 0, 1.5)));
    }

    #[test]
    fn walk_view_camera_is_more_overhead_than_top_view() {
        // The walk camera sits steeper (higher eye for the same framing) than
        // the top-view survey camera, so the two MVPs differ.
        let walk = walk_view_camera_mvp(LO, HI, 0, 0, 0, 0, 1.5);
        let top = world_map_camera_mvp(LO, HI, 0, 0, 0, 0, 1.5);
        assert_ne!(walk.to_cols_array(), top.to_cols_array());
    }

    #[test]
    fn cutscene_camera_mvp_is_finite() {
        let m = cutscene_camera_mvp(
            [0.0, 0.0, 0.0],
            0.0,
            0.0,
            0.0,
            60f32.to_radians(),
            LO,
            HI,
            16.0 / 9.0,
        );
        assert!(finite(&m));
    }

    #[test]
    fn cutscene_camera_tracks_its_look_at() {
        // Re-targeting the camera (the pinned op-0x45 focus params changing)
        // must change the projection - the shot follows the cutscene target.
        let fov = 60f32.to_radians();
        let a = cutscene_camera_mvp([0.0, 0.0, 0.0], 0.0, 0.0, 0.0, fov, LO, HI, 1.5);
        let b = cutscene_camera_mvp([500.0, 0.0, -300.0], 0.0, 0.0, 0.0, fov, LO, HI, 1.5);
        assert_ne!(a.to_cols_array(), b.to_cols_array());
        assert!(finite(&b));
    }

    #[test]
    fn cutscene_camera_pitch_yaw_and_fov_change_the_view() {
        let fov = 60f32.to_radians();
        let base = cutscene_camera_mvp([0.0, 0.0, 0.0], 0.0, 0.0, 0.0, fov, LO, HI, 1.5);
        // A quarter-turn heading orbits the eye -> different projection.
        let yawed = cutscene_camera_mvp(
            [0.0, 0.0, 0.0],
            0.0,
            std::f32::consts::FRAC_PI_2,
            0.0,
            fov,
            LO,
            HI,
            1.5,
        );
        assert_ne!(base.to_cols_array(), yawed.to_cols_array());
        // The decoded op-0x45 pitch (slot 0) tilts the eye -> different view.
        let pitched = cutscene_camera_mvp(
            [0.0, 0.0, 0.0],
            30f32.to_radians(),
            0.0,
            0.0,
            fov,
            LO,
            HI,
            1.5,
        );
        assert_ne!(base.to_cols_array(), pitched.to_cols_array());
        assert!(finite(&pitched));
        // Pitch is clamped shy of straight-down so the up vector never
        // degenerates into a non-finite look-at.
        let steep = cutscene_camera_mvp(
            [0.0, 0.0, 0.0],
            200f32.to_radians(),
            0.0,
            0.0,
            fov,
            LO,
            HI,
            1.5,
        );
        assert!(finite(&steep));
        // A narrower FOV (more zoom, from a larger GTE H) also changes it, and
        // an out-of-range FOV is clamped to a finite matrix.
        let zoomed = cutscene_camera_mvp(
            [0.0, 0.0, 0.0],
            0.0,
            0.0,
            0.0,
            20f32.to_radians(),
            LO,
            HI,
            1.5,
        );
        assert_ne!(base.to_cols_array(), zoomed.to_cols_array());
        let clamped = cutscene_camera_mvp([0.0, 0.0, 0.0], 0.0, 0.0, 0.0, 0.0, LO, HI, 1.5);
        assert!(finite(&clamped));
    }

    /// Slot 2 is a real retail param, so it has to move the shot: a non-zero
    /// roll rotates the frame about the view axis, and zero is the identity
    /// (so every non-rolled shot keeps its historical matrix bit-for-bit).
    #[test]
    fn cutscene_camera_roll_rotates_the_frame() {
        let fov = 60f32.to_radians();
        let base = cutscene_camera_mvp([0.0, 0.0, 0.0], 0.2, 0.3, 0.0, fov, LO, HI, 1.5);
        // The smallest authored retail roll is 10 units of 4096 (~0.88 deg).
        let smallest = 10.0 / 4096.0 * std::f32::consts::TAU;
        let rolled = cutscene_camera_mvp([0.0, 0.0, 0.0], 0.2, 0.3, smallest, fov, LO, HI, 1.5);
        assert_ne!(
            base.to_cols_array(),
            rolled.to_cols_array(),
            "a 10-unit roll must change the projection"
        );
        assert!(finite(&rolled));
        // The largest, `juui2`'s -660 units (~-58 deg), stays finite too.
        let steep = cutscene_camera_mvp(
            [0.0, 0.0, 0.0],
            0.2,
            0.3,
            -660.0 / 4096.0 * std::f32::consts::TAU,
            fov,
            LO,
            HI,
            1.5,
        );
        assert!(finite(&steep));
    }
}

/// The display rate behind [`EngineWindow::refresh_hz`]: as `told`. Android's
/// windowing never tells it, and the app's activity asks for 60 Hz.
fn known_refresh_hz(told: Option<f32>, android: bool) -> Option<f32> {
    // An imitated display's, which the window system does not know of
    // (scripts/profile/input-delay).
    static FIXED: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    let fixed = FIXED.get_or_init(|| {
        std::env::var("LEGAIA_DIAG_DISPLAY_HZ")
            .ok()
            .and_then(|v| v.parse().ok())
    });
    fixed.or(told).or(android.then_some(60.0))
}

#[cfg(test)]
mod tests {
    use super::known_refresh_hz;

    #[test]
    fn a_phone_that_tells_no_rate_counts_as_the_one_asked_for() {
        assert_eq!(known_refresh_hz(None, true), Some(60.0));
        assert_eq!(known_refresh_hz(Some(120.0), true), Some(120.0));
        assert_eq!(known_refresh_hz(None, false), None);
    }
}
