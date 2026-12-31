//! Extracted from `window.rs` (mechanical split; behavior-preserving).

use super::*;

/// Two left presses this close together are the double-click that resets
/// the follow camera's user framing - the common desktop default.
const DOUBLE_CLICK_WINDOW: std::time::Duration = std::time::Duration::from_millis(400);

#[path = "event_handler/keyboard.rs"]
mod keyboard;
#[path = "event_handler/redraw.rs"]
mod redraw;
pub(super) use redraw::{draw_loading_frame, loading_atlas, loading_tier};
#[path = "event_handler/redraw_draws.rs"]
mod redraw_draws;
#[path = "event_handler/redraw_gpu_cost.rs"]
mod redraw_gpu_cost;
#[path = "event_handler/redraw_overlay.rs"]
pub(super) mod redraw_overlay;
#[path = "event_handler/redraw_passes.rs"]
mod redraw_passes;
#[path = "event_handler/redraw_prep.rs"]
mod redraw_prep;
#[path = "event_handler/redraw_present.rs"]
mod redraw_present;
#[path = "event_handler/redraw_render.rs"]
mod redraw_render;
#[path = "event_handler/redraw_stage.rs"]
mod redraw_stage;
pub(super) use redraw_stage::{
    CloneBody, ExactScratch, MaskedTmdMemo, NpcExactPlacement, body_link_walks,
};
#[path = "event_handler/redraw_tick.rs"]
mod redraw_tick;
pub(in crate::window) use redraw_tick::FRAME_TIME_MAX_MS;

impl ApplicationHandler for PlayWindowApp {
    fn resumed(&mut self, evl: &ActiveEventLoop) {
        let mut setup = self.window_setup();
        // Where the window last closed, when that is still on a monitor
        // (`window_placement`); a scripted run opens where the desktop puts
        // it, so its frame never depends on a player's desktop.
        if !self.scripted_run() {
            setup.fit_to_monitor = true;
            setup.position =
                crate::window_placement::restore(crate::window_placement::Which::Game, evl);
            // The *Window size* step at the shape the picture is drawn at:
            // a widescreen window under a widescreen *Aspect* (*Match
            // window*: the screen's own shape), 4:3 under 4:3.
            let scale = self
                .window_launch
                .scale
                .unwrap_or(self.options_state.window_scale);
            let screen = crate::window_placement::screen_ratio(setup.position, evl);
            let [w, h] =
                crate::launcher::game_window_size(scale, self.options_state.view_aspect, screen);
            setup.logical_size = (f64::from(w), f64::from(h));
            // The last dragged size, unless a launch flag or fullscreen says
            // otherwise.
            if self.window_launch.scale.is_none()
                && !setup.fullscreen
                && let Some([w, h]) = crate::window_placement::restore_game_size(
                    self.options_state.window_scale,
                    setup.position,
                    evl,
                )
                // A saved size that is exactly one of the step's own shapes
                // (any *Aspect*, or the 4:3 step every window opened at
                // before the width followed *Aspect*) is a window nobody
                // dragged: the shape *Aspect* asks for now replaces it.
                && !legaia_engine_camera::widescreen::ViewAspect::ALL.iter().any(|&a| {
                    [w, h]
                        == crate::launcher::game_window_size(
                            self.options_state.window_scale,
                            a,
                            screen,
                        )
                })
            {
                setup.logical_size = (f64::from(w), f64::from(h));
            }
        }
        legaia_engine_render::profile::startup("event loop up");
        let setup_fullscreen = setup.fullscreen;
        if !self.win.open_with(evl, minigames::WINDOW_TITLE, setup) {
            self.fit_frame_target();
            return;
        }
        self.mobile.touch.renderer_replaced();
        self.open_with_latency();
        legaia_engine_render::profile::startup("window + renderer + pipelines");
        if self.scripted_run() {
            // A scripted run is deterministic: it draws light chrome only
            // when the options file fixes `ui_theme = "light"`, never from
            // the desktop it happens to run on.
            self.chrome_dark = self.options_state.ui_theme.forced_dark().unwrap_or(true);
            self.ensure_chrome_atlas();
        } else {
            self.resolve_chrome_theme();
            if !setup_fullscreen
                && crate::window_placement::game_was_maximized()
                && let Some(w) = self.win.window.as_deref()
            {
                w.set_maximized(true);
            }
        }
        // Opt-in PSX-faithful rendering: affine (perspective-incorrect) UV
        // warp + sub-pixel vertex jitter + 15-bit BGR555 ordered dithering on
        // the 3D mesh pipelines. Off by default (clean modern output); enable
        // with `--psx-render` or `LEGAIA_PSX_RENDER=1` (the play page's
        // "PSX look" box is the runtime twin).
        // PSX mode draws the whole frame at the display's own 320x240
        // (`Renderer::set_native_resolution`) and the window magnifies it:
        // the snap, the fill rule and the dither are retail's only at stage
        // scale 1. The hosts lay out against the native size from here on.
        if self.psx_render
            && let Some(r) = self.win.renderer.as_mut()
        {
            r.set_psx_mode(true);
            legaia_render_kernels::ui_tint::set_fill_rows(true);
            legaia_engine_camera::psx_camera::set_fixed_point(true);
            legaia_engine_effects::object_effect::set_fan_triangles_apart(true);
            legaia_tmd::mesh::set_coplanar_nudge(false);
            // Instrument: a retail-compare child scoring a PCSX-Redux capture
            // samples that emulator's texel rule, not the console's.
            if std::env::var("LEGAIA_PSX_CAPTURE_RASTER").as_deref() == Ok("pcsx-redux") {
                r.set_psx_texel_rule(legaia_engine_render::PsxTexelRule::PcsxRedux);
                legaia_render_kernels::ui_tint::set_truncated_rows(true);
                psx_mdec::set_pcsx_arithmetic(true);
                legaia_engine_field::vram_scroll::set_pcsx_odd_readback(true);
            }
            log::info!("play-window: PSX-faithful render mode enabled (native 320x240)");
        }
        self.fit_frame_target();
        // Opt-in dynamic-lighting enhancement (`--dynamic-lighting`, or the
        // `I` key at runtime): soft warm directional light + screen-centred
        // light pool over the baked shading. Off by default - retail has no
        // field light source, and the disabled path is pixel-identical.
        if self.dynamic_lighting
            && let Some(r) = self.win.renderer.as_ref()
        {
            r.set_dynamic_lighting(true);
            log::info!("play-window: dynamic-lighting enhancement enabled (I toggles)");
        }
        // Shadow sub-toggle (`--no-dyn-shadows` / the `Y` key): the derived
        // per-scene point lights + their PCF shadow maps. Inert while
        // dynamic lighting is off, so this is safe to stage unconditionally.
        // Camera-occlusion fade (`--no-occlusion-fade` / the `F4` key):
        // default-on see-through walls; inert until the field redraw pass
        // stages a player focus, so staging the toggle here is safe too.
        if let Some(r) = self.win.renderer.as_ref() {
            r.set_dyn_shadows(self.light_shadows_wanted());
            r.set_occlusion_fade(self.options_state.occlusion_fade);
            r.set_bloom(self.options_state.bloom);
            r.set_ssao(self.ssao_wanted());
            r.set_temporal_aa(self.options_state.temporal_aa);
            r.set_temporal_aa_quality(
                self.window_launch
                    .temporal_aa_quality
                    .unwrap_or(self.options_state.temporal_aa_quality),
            );
            r.set_post_fx(legaia_render_kernels::post_fx::PostFx {
                aa: self.options_state.spatial_aa,
                sharpen: self.options_state.sharpen,
                grade: self.options_state.color_grade,
            });
            r.set_display_filter(self.options_state.display_filter);
            r.set_display_filter_whole_steps(self.options_state.integer_scale);
            r.set_texture_filter(self.texture_filter());
            // The window's own drawn-table price (`redraw_gpu_cost`), off a
            // CPU copy of every upload, is read only by the GPU-cost step
            // and the census's window-count source; the default census
            // counts world state (`battle_link_census`) and needs no copy.
            let t = &self.session.host.world.toggles;
            r.set_keep_cpu_meshes(
                t.battle_gpu_cost_step
                    || t.battle_mednafen_gpu_wait()
                    || t.field_gpu_cost_step
                    || (t.battle_poly_frame_cost && t.battle_poly_window_count)
                    || redraw_gpu_cost::gpu_cost_diag_path().is_some()
                    || redraw_gpu_cost::battle_prims_diag_path().is_some(),
            );
        }
        // Meshes of a renderer before this one are not this one's to draw.
        self.env_mesh_slots = Default::default();
        self.upload_assets();
        self.win.request_redraw();
    }

    /// A mobile system takes the window away: what was drawn on it goes, the
    /// uploads stay, and the same window comes back in `resumed`.
    fn suspended(&mut self, _evl: &ActiveEventLoop) {
        self.win.suspend();
        self.platform_frame();
    }

    /// Keep the frame loop alive from the event loop itself. The loop is
    /// otherwise self-perpetuating (each `RedrawRequested` asks for the
    /// next), so one redraw the platform drops - reported on Windows after
    /// a right-click in the window - stopped the world for good: the
    /// picture froze, input still arrived but nothing ticked, and only the
    /// audio thread carried on. Asking again whenever the loop goes idle
    /// re-arms it; a request while one is pending coalesces, so the frame
    /// rate does not change.
    fn about_to_wait(&mut self, evl: &ActiveEventLoop) {
        if self.to_launcher {
            evl.exit();
            return;
        }
        // Off a mobile screen no frame is drawn, and the frame is where the
        // platform is read: read it here, so leaving and coming back, a
        // disconnected controller and lost audio focus still land.
        if crate::platform::get().is_some()
            && !self.win.renderer.as_ref().is_some_and(|r| r.has_surface())
        {
            self.platform_frame();
            #[cfg(feature = "test-control")]
            self.control_frame();
            evl.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(
                std::time::Instant::now() + std::time::Duration::from_millis(100),
            ));
            return;
        }
        if crate::platform::get().is_some() {
            evl.set_control_flow(winit::event_loop::ControlFlow::Wait);
        }
        self.win.request_redraw();
    }

    /// Every way out (the close button, `Esc` twice, the game's own quit)
    /// ends the loop here, with the window still open: remember where it
    /// is for the next start.
    fn exiting(&mut self, _evl: &ActiveEventLoop) {
        if !self.scripted_run()
            && let Some(w) = self.win.window.as_deref()
        {
            crate::window_placement::remember(crate::window_placement::Which::Game, w);
            crate::window_placement::remember_game_size(w, self.options_state.window_scale);
        }
    }

    fn window_event(&mut self, evl: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        // A `--screenshot` run is driven entirely by `--key-script` /
        // `--pad-script`; host input must not reach it. The window opens on a
        // shared desktop and can take focus, so a stray keystroke (every
        // letter and F-key here is a live toggle), a drag or a wheel notch
        // would change the captured frame between two runs of the same
        // command - the shape of a capture-pair oracle going red with no
        // change to the engine.
        if self.screenshot.is_some()
            && matches!(
                event,
                WindowEvent::KeyboardInput { .. }
                    | WindowEvent::CursorMoved { .. }
                    | WindowEvent::MouseInput { .. }
                    | WindowEvent::MouseWheel { .. }
                    | WindowEvent::Focused(_)
                    | WindowEvent::DroppedFile(_)
            )
        {
            return;
        }
        let mouse_used = match &event {
            // A window that opens or resizes under a resting pointer reports
            // it again at the same place.
            WindowEvent::CursorMoved { position, .. } => {
                (position.x, position.y) != (self.cursor_x, self.cursor_y)
            }
            WindowEvent::MouseInput { .. }
            | WindowEvent::MouseWheel { .. }
            | WindowEvent::Focused(_) => true,
            _ => false,
        };
        if mouse_used {
            self.idle_cursor.wake(std::time::Instant::now());
        }
        match event {
            WindowEvent::CloseRequested => {
                // A game in progress asks first, as `Esc` does and as the
                // page asks before a tab close: the title bar's close or
                // `Alt+F4` once arms the prompt, a second inside
                // [`QUIT_CONFIRM_WINDOW`] closes.
                if self.close_needs_confirm() && !self.close_press(std::time::Instant::now()) {
                    return;
                }
                // Flush any pending record log before exiting so an Escape /
                // window-close mid-session produces a usable replay file.
                if let Some(log) = self.record_log.as_mut()
                    && let Err(e) = log.flush()
                {
                    log::error!("record: flush on CloseRequested failed: {e:#}");
                }
                evl.exit();
            }
            // A memory-card image dropped on the window goes into port 2,
            // the page's mid-session insert (`insert_card`).
            WindowEvent::DroppedFile(path) => self.insert_dropped_card(&path),
            // A dragged edge sends sizes faster than a display's surface is
            // made again: the next frame takes the last one. (A phone's
            // surface comes and goes with its own events.)
            WindowEvent::Resized(size) => {
                self.resized = Some((size.width, size.height));
                if crate::platform::get().is_some() {
                    self.take_resize();
                }
            }
            WindowEvent::Focused(focused) => self.focus_changed(focused),
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        state,
                        text,
                        ..
                    },
                ..
            } => {
                // A chat line being typed takes every key, Escape included.
                if !self.netplay_text_key(code, state, text.as_deref())
                    && !self.typed_help_key(code, state, text.as_deref())
                {
                    self.handle_keyboard(evl, code, state);
                }
            }
            // Alt is read for the Alt+Enter fullscreen toggle, Shift for the
            // `F12` panel's `Shift+Tab` and `Shift+Delete`, Ctrl for the dev
            // and minigame chords.
            WindowEvent::ModifiersChanged(m) => {
                self.alt_held = m.state().alt_key();
                self.ctrl_held = m.state().control_key();
                self.shift_held = m.state().shift_key();
            }
            // The panel holds the game: the mouse is its own.
            WindowEvent::MouseInput { state, button, .. } if self.panel_holds_game() => {
                self.orbit_drag_last_x = None;
                self.orbit_drag_last_y = None;
                if state == ElementState::Pressed {
                    self.last_pad = None;
                    self.panel_click(button);
                }
            }
            WindowEvent::MouseWheel { delta, .. } if self.panel_holds_game() => {
                self.panel_wheel(match delta {
                    winit::event::MouseScrollDelta::LineDelta(_, y) => y,
                    winit::event::MouseScrollDelta::PixelDelta(p) => (p.y as f32) / 40.0,
                });
            }
            // Left-mouse drag-orbit. Horizontal drag rotates the field camera
            // around the player (`Camera::manual_orbit`); the movement
            // compass reads the same field, so the d-pad remap tracks the
            // orbited view (see `camera_view::field_follow_view`). Field free-roam
            // only - world map / battle / menus keep their own cameras.
            //
            // Vertical drag pitches the `F3` debug orbit vantage, which is
            // the one camera this window owns. Both rates and both clamps are
            // the browser play page's (`window::camera::debug_orbit`), so a
            // given gesture moves the camera by the same amount on either
            // host - the yaw rate used to differ by a third, on a field the
            // *simulation* reads.
            //
            // With the retail follow camera live (no `F3`), all three knobs
            // steer the ENGINE camera through its cutscene-gated setters
            // (`Camera::orbit_by` / `tilt_by` / `zoom_by`): the view stays
            // centred on the character, a running scripted shot keeps the
            // camera where the script put it, and the browser play page
            // drives the same three fields from the same gestures.
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(last) = self.orbit_drag_last_x {
                    self.orbit_drag((position.x - last) as f32, 0.0);
                    self.orbit_drag_last_x = Some(position.x);
                }
                if let Some(last) = self.orbit_drag_last_y {
                    self.orbit_drag(0.0, (position.y - last) as f32);
                    self.orbit_drag_last_y = Some(position.y);
                }
                self.cursor_x = position.x;
                self.cursor_y = position.y;
            }
            WindowEvent::MouseInput {
                state,
                button: winit::event::MouseButton::Left,
                ..
            } => {
                let held = state == ElementState::Pressed;
                self.orbit_drag_last_x = held.then_some(self.cursor_x);
                self.orbit_drag_last_y = held.then_some(self.cursor_y);
                // Double-click: the follow camera back to retail framing on
                // the lead (`Camera::recenter_follow`), the page's `dblclick`.
                // The `T` preset is a persisted option and stays.
                if held {
                    let now = std::time::Instant::now();
                    let double = self
                        .last_left_press
                        .is_some_and(|t| now.duration_since(t) <= DOUBLE_CLICK_WINDOW);
                    self.last_left_press = (!double).then_some(now);
                    if double && !self.field_debug_camera && !self.boot_ui.is_active() {
                        // The page's Reset camera button and `dblclick` run
                        // the same kernel (`play_camera_reset_framing`).
                        self.session
                            .camera
                            .recenter_follow(&self.session.host.world);
                        log::info!("camera: follow framing reset (double-click)");
                    }
                }
            }
            // Wheel: continuous zoom. On the follow camera it scales the
            // retail eye-back depth (`Camera::manual_zoom`, cutscene-gated);
            // on the `F3` debug orbit it is the page's `halfWidth` knob. A
            // notch out pulls back and a notch in closes, by the page's own
            // factors; the `T` distance preset stays a separate coarse
            // multiplier under both, as it is on both hosts.
            WindowEvent::MouseWheel { delta, .. } => {
                let notches = match delta {
                    winit::event::MouseScrollDelta::LineDelta(_, y) => y,
                    winit::event::MouseScrollDelta::PixelDelta(p) => (p.y as f32) / 120.0,
                };
                if notches != 0.0 && !self.boot_ui.is_active() {
                    let f = if notches < 0.0 {
                        camera::debug_orbit::ZOOM_OUT
                    } else {
                        camera::debug_orbit::ZOOM_IN
                    };
                    if self.field_debug_camera {
                        self.debug_orbit_zoom = (self.debug_orbit_zoom * f).clamp(0.05, 20.0);
                    } else {
                        self.session.camera.zoom_by(&self.session.host.world, f);
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                self.take_resize();
                self.name_prompt_buttons();
                self.step_idle_cursor();
                let began = std::time::Instant::now();
                self.low_latency.frame_began(began);
                let trace = self.stall_trace_begin();
                self.handle_redraw();
                self.stall_trace_end(trace);
                self.note_slow_frame(began);
                self.sample_quality(began);
                self.sample_latency(began);
                self.pace_frame();
            }
            _ => {}
        }
    }
}

impl PlayWindowApp {
    /// Fit the surface to the window size that came since the last frame.
    fn take_resize(&mut self) {
        if let Some((width, height)) = self.resized.take() {
            self.win.handle_resize(width, height);
            self.low_latency.interrupted();
            self.fit_frame_target();
        }
    }

    /// Turn (`dx`) and tilt (`dy`) the field camera by a drag, in pixels.
    pub(in crate::window) fn orbit_drag(&mut self, dx: f32, dy: f32) {
        if self.boot_ui.is_active() {
            return;
        }
        let world = &self.session.host.world;
        if dx != 0.0 {
            let rad = dx * camera::debug_orbit::YAW_RAD_PER_PX;
            if self.field_debug_camera {
                // The debug orbit is not a second yaw: this window's vantage
                // is `fixed diagonal + manual_orbit`, so the drag lands on
                // the very field the follow camera reads and leaving `F3`
                // needs no hand-off. Shared with the browser play page as
                // `Camera::debug_orbit_by`, which is un-gated by the cutscene
                // (a dev vantage) but still field-only.
                self.session.camera.debug_orbit_by(world, rad);
            } else {
                self.session.camera.orbit_by(world, rad);
            }
        }
        if dy != 0.0 {
            let rad = dy * camera::debug_orbit::PITCH_RAD_PER_PX;
            if self.field_debug_camera {
                self.debug_orbit_pitch = (self.debug_orbit_pitch + rad).clamp(
                    camera::debug_orbit::PITCH_MIN,
                    camera::debug_orbit::PITCH_MAX,
                );
            } else {
                self.session.camera.tilt_by(world, rad);
            }
        }
    }
}

/// Whether losing the focus holds the game: the *Pause when not focused*
/// option, never under a scripted run (it counts ticks to its frame) or in
/// a multiplayer room (the peers wait on this machine's ticks).
fn focus_loss_pauses(option: bool, scripted: bool, in_room: bool) -> bool {
    option && !scripted && !in_room
}

#[cfg(test)]
mod focus_pause_tests {
    use super::focus_loss_pauses;

    #[test]
    fn only_the_option_pauses_and_never_a_capture_or_a_room() {
        assert!(focus_loss_pauses(true, false, false));
        assert!(!focus_loss_pauses(false, false, false), "off by default");
        assert!(!focus_loss_pauses(true, true, false));
        assert!(!focus_loss_pauses(true, false, true));
    }
}
