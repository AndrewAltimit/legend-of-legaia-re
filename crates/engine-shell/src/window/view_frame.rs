//! The widescreen view (`legaia_engine_camera::widescreen`): which aspect
//! this frame's 3D pass draws at and which frame target the window draws
//! every pass into.

use super::*;
use legaia_engine_camera::widescreen::{self, RenderScale, ViewAspect};

/// `LEGAIA_DIAG_FRAME_SIZE=<w>x<h>`: draw the frame at that size whatever the
/// window's, so a 4K frame can be timed on a smaller display.
fn diag_frame_size() -> Option<(u32, u32)> {
    static SIZE: std::sync::OnceLock<Option<(u32, u32)>> = std::sync::OnceLock::new();
    *SIZE.get_or_init(|| {
        let v = std::env::var("LEGAIA_DIAG_FRAME_SIZE").ok()?;
        let (w, h) = v.split_once('x')?;
        Some((w.parse().ok()?, h.parse().ok()?))
    })
}

impl PlayWindowApp {
    /// The session's view aspect: `--aspect` / `--no-widescreen`, else the
    /// persisted option (4:3 while `--retail` pins it). A scripted run
    /// (`--screenshot`, a capture child) draws 4:3 unless `--aspect` names
    /// one, so every comparison and film frame keeps the original view.
    pub(super) fn view_aspect(&self) -> ViewAspect {
        if let Some(a) = self.sweep_view.map(|v| v.aspect) {
            return a;
        }
        if let Some(a) = self.window_launch.aspect {
            return a;
        }
        if self.scripted_run() {
            return ViewAspect::Original;
        }
        self.options_state.view_aspect
    }

    /// The stage pixels the picture shows past each side of the stage, for a
    /// surface the UI layout does not place; `0` at 4:3 and under Original.
    pub(in crate::window) fn side_room(&self) -> i32 {
        legaia_engine_ui::ui_layout::side_room(self.ui_layout(), self.view_widen())
    }

    /// The session's UI layout preset: `--ui-layout`, else the persisted
    /// option (*Original* while `--retail` pins it). A scripted run draws
    /// *Original* unless the flag names one, like the 4:3 view above.
    ///
    /// Under the row's *Auto* (`OptionsState::ui_layout_follows_touch`)
    /// the layout is *Original* while the on-screen touch controls are up
    /// and the preset otherwise. The controls' state is read once per
    /// screen ([`Self::screen_key`]): a controller connecting mid-battle
    /// moves the HUD when the screen next changes, not under the player's
    /// eyes.
    pub(super) fn ui_layout(&self) -> legaia_engine_camera::widescreen::UiLayoutPreset {
        if let Some(p) = self.window_launch.ui_layout {
            return p;
        }
        if self.scripted_run() {
            return legaia_engine_camera::widescreen::UiLayoutPreset::Original;
        }
        if !self.options_state.ui_layout_follows_touch() {
            return self.options_state.ui_layout;
        }
        let key = self.screen_key();
        let shown = match self.touch_layout.get() {
            Some((shown, k)) if k == key => shown,
            _ => {
                let shown = self.mobile.touch.shown();
                self.touch_layout.set(Some((shown, key)));
                shown
            }
        };
        self.options_state.effective_ui_layout(shown)
    }

    /// Which screen is up, as a number that changes when it does: the
    /// front end's or menu's state, the world's mode, the scene.
    fn screen_key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        std::mem::discriminant(&self.boot_ui).hash(&mut h);
        if let BootUiState::FrontEnd(f) = &self.boot_ui {
            std::mem::discriminant(f.screen()).hash(&mut h);
        }
        std::mem::discriminant(&self.session.host.world.mode).hash(&mut h);
        if let Some(s) = self.session.host.scene.as_ref() {
            s.name.hash(&mut h);
        }
        h.finish()
    }

    /// The session's texture filter: `--texture-filter`, else the persisted
    /// option (nearest while `--retail` pins it). A scripted run samples
    /// nearest unless the flag names a filter, like the 4:3 view above.
    pub(super) fn texture_filter(&self) -> legaia_engine_camera::texture_filter::TextureFilter {
        if let Some(f) = self.window_launch.texture_filter {
            return f;
        }
        if self.scripted_run() {
            return legaia_engine_camera::texture_filter::TextureFilter::Nearest;
        }
        self.options_state.texture_filter
    }

    /// The frame the UI layout places this frame's 2D lists in on a
    /// `(w, h)` target: the 3D view's current width, the pillarbox ease
    /// included, so a held cutscene draws its boxes inside its bars.
    pub(super) fn ui_layout_frame(
        &self,
        w: u32,
        h: u32,
    ) -> legaia_engine_ui::ui_layout::LayoutFrame {
        let (wide, _) = super::geometry::scene_viewport_for(w, h, self.view_aspect());
        let view_w = match (wide, super::geometry::stage_viewport_for(w, h)) {
            (Some(wide), Some(stage)) if self.pillarbox_blend > 0.0 => {
                widescreen::pillarbox_rect(wide, stage, self.pillarbox_blend)
                    .0
                    .2
            }
            (Some(wide), _) => wide.2,
            (None, _) => w,
        };
        legaia_engine_ui::ui_layout::LayoutFrame::new(w, h, view_w)
    }

    /// Place `layers` (one surface family's draw lists) by the session's UI
    /// layout preset (`legaia_engine_ui::ui_layout`).
    pub(super) fn apply_ui_layout(
        &self,
        group: legaia_engine_ui::ui_layout::UiGroup,
        w: u32,
        h: u32,
        layers: &mut [&mut [legaia_engine_ui::TextDraw]],
    ) {
        let preset = self.ui_layout();
        if preset == legaia_engine_camera::widescreen::UiLayoutPreset::Original {
            return;
        }
        self.sync_pack_ui_layout();
        let frame = self.ui_layout_frame(w, h);
        legaia_engine_ui::ui_layout::apply(preset, group, &frame, layers);
    }

    /// [`Self::apply_ui_layout`] with the draws on a glide named
    /// (`ui_layout::apply_glides`: the battle HUD's tabs walking to the
    /// breadcrumb trail).
    pub(super) fn apply_ui_layout_glides(
        &self,
        group: legaia_engine_ui::ui_layout::UiGroup,
        w: u32,
        h: u32,
        layers: &mut [&mut [legaia_engine_ui::TextDraw]],
        glides: &[legaia_engine_ui::ui_layout::Glide],
    ) {
        let preset = self.ui_layout();
        if preset == legaia_engine_camera::widescreen::UiLayoutPreset::Original {
            return;
        }
        self.sync_pack_ui_layout();
        let frame = self.ui_layout_frame(w, h);
        legaia_engine_ui::ui_layout::apply_glides(preset, group, &frame, layers, glides);
    }

    /// [`Self::apply_ui_layout`] with the elements named, for lists clipped to the stage,
    /// measured whole (`ui_layout::apply_windows_measured`: the pause
    /// menu).
    pub(super) fn apply_ui_layout_windows_measured(
        &self,
        group: legaia_engine_ui::ui_layout::UiGroup,
        w: u32,
        h: u32,
        layers: &mut [&mut [legaia_engine_ui::TextDraw]],
        measure: legaia_engine_ui::ui_layout::Measure<'_>,
        windows: &[legaia_engine_ui::ui_layout::WindowElement],
    ) {
        let preset = self.ui_layout();
        if preset == legaia_engine_camera::widescreen::UiLayoutPreset::Original {
            return;
        }
        self.sync_pack_ui_layout();
        let frame = self.ui_layout_frame(w, h);
        legaia_engine_ui::ui_layout::apply_windows_measured(
            preset, group, &frame, layers, measure, windows,
        );
    }

    /// Place the shop family's lists by window and stack its windows there
    /// (`shop_screen::ShopStacking::place`).
    pub(super) fn apply_ui_layout_shop(
        &self,
        (w, h): (u32, u32),
        sprites: &mut [legaia_engine_ui::SpriteDraw],
        texts: &mut [legaia_engine_ui::TextDraw],
        windows: &[legaia_engine_ui::ui_layout::WindowElement],
        stacking: &legaia_engine_ui::shop_screen::ShopStacking,
    ) -> Vec<legaia_engine_ui::TextDraw> {
        let preset = self.ui_layout();
        if preset == legaia_engine_camera::widescreen::UiLayoutPreset::Original {
            return Vec::new();
        }
        self.sync_pack_ui_layout();
        let frame = self.ui_layout_frame(w, h);
        stacking.place(preset, &frame, sprites, texts, windows)
    }

    /// Keep the active expansion pack's `assets/ui_layout.toml` installed
    /// (`ui_layout::sync_pack_layout`, a no-op while the pack is unchanged).
    fn sync_pack_ui_layout(&self) {
        let pack = self.session.host.world.expansion.pack.as_ref();
        legaia_engine_ui::ui_layout::sync_pack_layout(
            pack.map_or(0, |p| std::sync::Arc::as_ptr(p) as usize),
            pack.and_then(|p| {
                p.assets
                    .get(legaia_engine_ui::ui_layout::LayoutFile::PACK_ASSET)
                    .map(Vec::as_slice)
            }),
        );
    }

    /// The pause menu's windows this frame, for the UI layout: each window
    /// on the walker's list, open or closing, at its live origin and its
    /// descriptor home (`pause_menu::MenuRects::pause_windows_closing`).
    pub(super) fn pause_menu_windows(
        &self,
        w: u32,
        h: u32,
    ) -> Vec<legaia_engine_ui::ui_layout::WindowElement> {
        use legaia_engine_menu_runtime::field_menu_dispatch as dispatch;
        let (parked, closing) = match &self.boot_ui {
            BootUiState::FieldMenu { sub } => {
                let world = &self.session.host.world;
                let menu = self.session.field_menu.as_ref();
                let (_, closing) =
                    dispatch::pause_screen_carry(world, menu, sub.as_ref()).unwrap_or_default();
                (
                    dispatch::pause_windows_parked(world, menu, sub.as_ref()),
                    closing,
                )
            }
            _ => Default::default(),
        };
        self.menu_ctx(w, h)
            .rects
            .pause_windows_closing(&closing, parked)
    }

    /// Whether the UI layout moves the pause menu's windows this frame
    /// (`ui_layout::places_windows` for the menu, the settled Save screen
    /// aside): the menu then clips by window
    /// (`pause_menu::clip_to_stage_by_window`).
    pub(super) fn pause_menu_placed_by_window(&self, w: u32, h: u32) -> bool {
        let group = legaia_engine_ui::ui_layout::UiGroup::Menu;
        let frame = self.ui_layout_frame(w, h);
        legaia_engine_ui::ui_layout::places_windows(self.ui_layout(), group, &frame)
            && !(self.pause_save_screen_up() && self.pause_menu_windows(w, h).is_empty())
    }

    /// Whether the pause menu's Save / Load screen owns the frame (the save
    /// select's composition, placed as `UiGroup::Save`).
    pub(super) fn pause_save_screen_up(&self) -> bool {
        use legaia_engine_menu_runtime::field_menu_dispatch::FieldMenuSubsession;
        matches!(
            &self.boot_ui,
            BootUiState::FieldMenu {
                sub: Some(FieldMenuSubsession::Save(_))
            }
        )
    }

    /// The title's Continue screen owns the frame: the same composition,
    /// placed by the same rule.
    pub(super) fn title_continue_up(&self) -> bool {
        matches!(&self.boot_ui, BootUiState::Continue(_))
    }

    /// The pause menu (any screen but Save, whose screen is the save
    /// select's) owns the frame: the UI layout's menu rules apply.
    pub(super) fn pause_menu_screen_up(&self) -> bool {
        use legaia_engine_menu_runtime::field_menu_dispatch::FieldMenuSubsession;
        matches!(
            &self.boot_ui,
            BootUiState::FieldMenu { sub } if !matches!(sub, Some(FieldMenuSubsession::Save(_)))
        )
    }

    /// The session's render scale: `--render-scale`, else the persisted
    /// option; a scripted run draws at the window unless the flag names one.
    pub(super) fn render_scale(&self) -> RenderScale {
        if let Some(s) = self.window_launch.render_scale {
            return s;
        }
        if self.scripted_run() {
            return RenderScale::Window;
        }
        self.options_state.render_scale
    }

    /// Whether *Pillarbox cutscenes* holds this frame at 4:3
    /// (`legaia_engine_screens::view_frame::cutscene_pillarboxed`).
    pub(super) fn pillarbox_held(&self, cutscene_camera_owns_frame: bool) -> bool {
        (self.options_state.pillarbox_cutscenes || self.window_launch.pillarbox_cutscenes)
            && legaia_engine_screens::view_frame::cutscene_pillarboxed(
                &self.session.host.world,
                cutscene_camera_owns_frame,
            )
    }

    /// This frame's 3D rect and projection aspect on a `(w, h)` target:
    /// the view aspect's widened rect, eased toward the stage while
    /// *Pillarbox cutscenes* holds a scripted shot. Steps the ease.
    pub(super) fn frame_scene_rect(
        &mut self,
        w: u32,
        h: u32,
        cutscene_camera_owns_frame: bool,
    ) -> (Option<(u32, u32, u32, u32)>, f32) {
        let held = self.pillarbox_held(cutscene_camera_owns_frame);
        self.pillarbox_blend = widescreen::step_pillarbox(self.pillarbox_blend, held);
        let (wide, aspect) = super::geometry::scene_viewport_for(w, h, self.view_aspect());
        match (wide, super::geometry::stage_viewport_for(w, h)) {
            (Some(wide), Some(stage)) if self.pillarbox_blend > 0.0 => {
                let (r, a) = widescreen::pillarbox_rect(wide, stage, self.pillarbox_blend);
                (Some(r), a)
            }
            _ => (wide, aspect),
        }
    }

    /// The frame target for this window: PSX mode's native 240 lines at the
    /// view's aspect (`320 x 240` at 4:3), a fixed render scale's
    /// `240 n`-line frame, or - at the *Window* scale - `None`, the window
    /// itself (laid out by [`Self::wanted_layout`]).
    pub(super) fn wanted_frame_target(&self, window: (u32, u32)) -> Option<(u32, u32)> {
        let aspect = self.view_aspect();
        if self.psx_render {
            // The slot machine's 640-wide display is the frame retail draws:
            // its own 640 x 240, presented at 4:3 with its pixels half as
            // wide. Its screen is all screen primitives, fixed to that
            // display, so there is nothing for a wider view to show.
            let display_w = self.screen_display_w();
            if display_w > 320 {
                return Some((display_w, self.screen_display_h()));
            }
            return Some(widescreen::psx_target(aspect, window));
        }
        if let Some(size) = diag_frame_size() {
            return Some(size);
        }
        widescreen::frame_target(self.quality_scale(self.render_scale()), aspect, window)
    }

    /// The layout of a frame drawn at the window's own size: the window's
    /// pixels where it holds the 320x240 stage a whole number of times, else
    /// the one that spreads the stage over it
    /// (`legaia_engine_render::layout_size_for`), so the picture reaches the
    /// window's edges at every size. *Pixel-exact scaling* keeps the largest
    /// whole step instead, black around it.
    pub(super) fn wanted_layout(&self, window: (u32, u32)) -> Option<(u32, u32)> {
        if self.options_state.integer_scale {
            return None;
        }
        legaia_engine_render::layout_size_for(window.0, window.1)
    }

    /// The width of the display this frame's screen primitives are authored
    /// in: retail's own (`minigame_hud::display_width`, the slot machine's
    /// 640-wide mode) under PSX rasterisation, which draws on the display's
    /// own target, and the 320-wide stage otherwise, so the default picture
    /// is the one it always was. The play page's twin is
    /// `LegaiaRuntime::screen_display_w`.
    pub(in crate::window) fn screen_display_w(&self) -> u32 {
        if self.boot_logo_psx_stage() {
            return legaia_engine_title::publisher_logos::STAGE.0;
        }
        if self.psx_render {
            legaia_engine_screens::minigame_hud::display_width(&self.session.host.world)
        } else {
            320
        }
    }

    /// The height of that display: the boot logo pass's 480 rows while PSX
    /// mode draws it ([`Self::boot_logo_psx_stage`]), 240 otherwise.
    pub(in crate::window) fn screen_display_h(&self) -> u32 {
        if self.boot_logo_psx_stage() {
            legaia_engine_title::publisher_logos::STAGE.1
        } else {
            240
        }
    }

    /// How many times wider than the stage the session's 3D view is on the
    /// current frame target (`1.0` at 4:3): what the draw-side culls widen
    /// by (`field_view_window::crop_framing_at`, the move-FX quad reject).
    pub(super) fn view_widen(&self) -> f32 {
        let Some((w, h)) = self.win.renderer.as_ref().map(|r| r.surface_size()) else {
            return 1.0;
        };
        match (
            super::geometry::scene_viewport_for(w, h, self.view_aspect()).0,
            super::geometry::stage_viewport_for(w, h),
        ) {
            (Some(wide), Some(stage)) => widescreen::widen_factor(stage.2, wide.2),
            _ => 1.0,
        }
    }
}
