//! Widescreen on the play page (`legaia_engine_camera::widescreen`): the
//! persisted aspect, render scale and *Pillarbox cutscenes* rows, the
//! canvas widening the screen-primitive pass keeps its 4:3 column in, and
//! the per-frame pillarbox term.

use legaia_engine_camera::widescreen::{RenderScale, UiLayoutPreset, ViewAspect};
use wasm_bindgen::prelude::*;

use crate::runtime::LegaiaRuntime;

#[wasm_bindgen]
impl LegaiaRuntime {
    /// The 3D view's shape (`OptionsState::view_aspect`, the window's
    /// *Aspect* row): `4:3`, `16:9`, `16:10`, `21:9` or `window`. An unknown
    /// label is ignored. Persisted with the other options; the page sizes
    /// its canvas from it.
    pub fn set_view_aspect(&mut self, label: &str) {
        if let Some(a) = ViewAspect::from_label(label)
            && self.options_state.view_aspect != a
        {
            self.options_state.view_aspect = a;
            self.persist_and_apply_options();
        }
    }

    /// The persisted view aspect's label (4:3 while Retail-faithful pins it).
    pub fn view_aspect(&self) -> String {
        self.options_state.view_aspect.label().to_string()
    }

    /// The internal render resolution (`OptionsState::render_scale`, the
    /// *Resolution* row): `window`, `native`, `2x`, `3x` or `4x`.
    pub fn set_render_scale(&mut self, label: &str) {
        if let Some(s) = RenderScale::from_label(label)
            && self.options_state.render_scale != s
        {
            self.options_state.render_scale = s;
            self.persist_and_apply_options();
        }
    }

    /// The persisted render scale's label.
    pub fn render_scale(&self) -> String {
        self.options_state.render_scale.label().to_string()
    }

    /// *Automatic quality* (`OptionsState::auto_quality`): whether the page's
    /// `play-quality-ladder.js` may step the picture down.
    pub fn set_auto_quality(&mut self, on: bool) {
        if self.options_state.auto_quality != on {
            self.options_state.auto_quality = on;
            self.persist_and_apply_options();
        }
    }

    /// Whether *Automatic quality* is on.
    pub fn auto_quality(&self) -> bool {
        self.options_state.auto_quality
    }

    /// *Pillarbox cutscenes* (`OptionsState::pillarbox_cutscenes`).
    pub fn set_pillarbox_cutscenes(&mut self, on: bool) {
        if self.options_state.pillarbox_cutscenes != on {
            self.options_state.pillarbox_cutscenes = on;
            self.persist_and_apply_options();
        }
    }

    /// Whether *Pillarbox cutscenes* is on.
    pub fn pillarbox_cutscenes(&self) -> bool {
        self.options_state.pillarbox_cutscenes
    }

    /// The UI layout preset (`OptionsState::ui_layout`, the window's *UI
    /// layout* row): `original`, `wide` or `wide-large`, or `auto`, the
    /// row's touch-aware choice (`OptionsState::ui_layout_auto`: the default
    /// preset, and *Original* while the on-screen controls are up). A preset
    /// leaves *Auto*, as a step of the window's row does. An unknown label
    /// is ignored. Persisted with the other options.
    pub fn set_ui_layout(&mut self, label: &str) {
        let o = &mut self.options_state;
        let (preset, auto) = if label == "auto" {
            (UiLayoutPreset::default(), true)
        } else if let Some(p) = UiLayoutPreset::from_label(label) {
            (p, false)
        } else {
            return;
        };
        if (o.ui_layout, o.ui_layout_auto) != (preset, auto) {
            o.ui_layout = preset;
            o.ui_layout_auto = auto;
            self.persist_and_apply_options();
            // A pick on the row is seen at once.
            self.touch_layout.set(None);
        }
    }

    /// Whether the page's on-screen touch pad is up
    /// (`LegaiaTouchPad`'s `shown`): what *Auto* reads. The layout follows
    /// it when the screen next changes (`touch_layout_shown`).
    pub fn set_touch_controls_shown(&mut self, shown: bool) {
        self.page_toggles.touch_shown = shown;
    }

    /// A session-only UI layout preset (not persisted) over the stored one:
    /// the page's `?ui-layout=` override, or `original` for an automated
    /// browser. An empty label lifts it; an unknown one is ignored.
    pub fn set_ui_layout_session(&mut self, label: &str) {
        if label.trim().is_empty() {
            self.page_toggles.ui_layout_override = None;
        } else if let Some(p) = UiLayoutPreset::from_label(label) {
            self.page_toggles.ui_layout_override = Some(p);
        }
    }

    /// A layout file's TOML (`ui_layout.toml`, the window's
    /// `--ui-layout-file`) whose rules replace the Wide and Wide Large
    /// presets' for the session; an empty string lifts it. Returns the parse
    /// error, empty on success. An active expansion pack's own file is laid
    /// over it.
    pub fn set_ui_layout_file(&mut self, text: &str) -> String {
        if text.trim().is_empty() {
            legaia_engine_ui::ui_layout::install_layout_file(None);
            return String::new();
        }
        match legaia_engine_ui::ui_layout::LayoutFile::from_toml(text) {
            Ok(f) => {
                for w in legaia_engine_ui::ui_layout::LayoutFile::ignored_keys(text) {
                    crate::console_log(&format!("ui_layout.toml: {w}"));
                }
                legaia_engine_ui::ui_layout::install_layout_file(Some(f));
                String::new()
            }
            Err(e) => e,
        }
    }

    /// The persisted UI layout preset's label (`original` while
    /// Retail-faithful pins it).
    ///
    /// `auto` while the row's touch-aware choice holds
    /// (`OptionsState::ui_layout_follows_touch`).
    pub fn ui_layout(&self) -> String {
        if self.options_state.ui_layout_follows_touch() {
            return "auto".to_string();
        }
        self.options_state.ui_layout.label().to_string()
    }

    /// Every UI layout preset with its schematic preview, for the page's
    /// picker: `[{ "label", "title", "rects": [{ "part", "rect", "ink" }] }]`
    /// (`legaia_engine_ui::ui_layout::preset_thumbnail`; `rect` is
    /// `[x, y, w, h]` as fractions of a 16:9 frame, `ink` RGBA 0..1), plus
    /// the frame's `ground` ink. The window's pickers draw the same rects.
    pub fn ui_layout_previews_json(&self) -> String {
        use legaia_engine_ui::ui_layout::{PREVIEW_GROUND, preset_thumbnail};
        let presets: Vec<serde_json::Value> = [
            UiLayoutPreset::Original,
            UiLayoutPreset::Wide,
            UiLayoutPreset::WideLarge,
        ]
        .into_iter()
        .map(|p| {
            let rects: Vec<serde_json::Value> = preset_thumbnail(p)
                .into_iter()
                .map(|r| serde_json::json!({ "part": r.part, "rect": r.rect, "ink": r.part.ink() }))
                .collect();
            serde_json::json!({ "label": p.label(), "title": p.title(), "rects": rects })
        })
        .collect();
        serde_json::json!({ "ground": PREVIEW_GROUND, "presets": presets }).to_string()
    }

    /// The canvas the page draws the view into: `[width, height, widen]`
    /// for aspect `label` on a `window_w x window_h` browser window at
    /// `lines` lines (`legaia_engine_camera::widescreen::page_canvas`, the
    /// rule the window's frame target follows). An unknown label is 4:3.
    pub fn view_canvas_size(
        &self,
        label: &str,
        window_w: u32,
        window_h: u32,
        lines: u32,
    ) -> Vec<f32> {
        let aspect = ViewAspect::from_label(label).unwrap_or(ViewAspect::Original);
        let ((w, h), widen) =
            legaia_engine_camera::widescreen::page_canvas(aspect, (window_w, window_h), lines);
        vec![w as f32, h as f32, widen]
    }

    /// How many times wider than its 4:3 stage the canvas is (`>= 1`), set
    /// by the page whenever it sizes the canvas: the screen primitives keep
    /// the stage column and the full-width washes and the overworld sky band
    /// span the canvas.
    pub fn set_view_widen(&mut self, widen: f32) {
        self.page_toggles.view_widen = if widen.is_finite() {
            widen.max(1.0)
        } else {
            1.0
        };
    }

    /// Place `layers` (one surface family's draw lists, surface pixels on
    /// the `surface_w x surface_h` canvas) by the UI layout preset
    /// (`legaia_engine_ui::ui_layout`), in [`Self::ui_layout_frame`].
    pub(crate) fn apply_ui_layout(
        &self,
        group: legaia_engine_ui::ui_layout::UiGroup,
        surface_w: u32,
        surface_h: u32,
        layers: &mut [&mut [legaia_engine_ui::TextDraw]],
    ) {
        if let Some((preset, frame)) = self.ui_layout_frame(surface_w, surface_h) {
            legaia_engine_ui::ui_layout::apply(preset, group, &frame, layers);
        }
    }

    /// [`Self::apply_ui_layout`] with the draws on a glide named
    /// (`ui_layout::apply_glides`: the battle HUD's tabs walking to the
    /// breadcrumb trail).
    pub(crate) fn apply_ui_layout_glides(
        &self,
        group: legaia_engine_ui::ui_layout::UiGroup,
        surface_w: u32,
        surface_h: u32,
        layers: &mut [&mut [legaia_engine_ui::TextDraw]],
        glides: &[legaia_engine_ui::ui_layout::Glide],
    ) {
        if let Some((preset, frame)) = self.ui_layout_frame(surface_w, surface_h) {
            legaia_engine_ui::ui_layout::apply_glides(preset, group, &frame, layers, glides);
        }
    }

    /// The room past each side of the stage the Save / Load screen slides
    /// its boxes in across (the native window's rule): none under
    /// *Original*.
    pub(crate) fn save_screen_side_room(&self, surface_w: u32, surface_h: u32) -> i32 {
        self.ui_layout_frame(surface_w, surface_h)
            .map_or(0, |(_, frame)| frame.side_room())
    }

    /// Which screen is up, as a number that changes when it does: the
    /// front end's and menu's state, the world's mode, the scene (the
    /// window's `screen_key`).
    fn screen_key(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let f = self.hotkey_screens();
        (
            f.boot_logos,
            f.title,
            f.save_select,
            f.pause_menu,
            f.game_over,
        )
            .hash(&mut h);
        if let Some(host) = self.scene_host.host() {
            std::mem::discriminant(&host.world.mode).hash(&mut h);
            if let Some(s) = host.scene.as_ref() {
                s.name.hash(&mut h);
            }
        }
        h.finish()
    }

    /// The touch pad's state for the screen that is up, taken once per
    /// screen: the window's rule (`Window::ui_layout`), so a controller
    /// picked up mid-battle moves the HUD at the next screen and not under
    /// the player's eyes.
    fn touch_layout_shown(&self) -> bool {
        let key = self.screen_key();
        match self.touch_layout.get() {
            Some((shown, k)) if k == key => shown,
            _ => {
                let shown = self.page_toggles.touch_shown;
                self.touch_layout.set(Some((shown, key)));
                shown
            }
        }
    }

    /// The stage pixels the picture shows past each side of the stage, for a
    /// surface the UI layout does not place; `0` at 4:3 and under Original.
    pub(crate) fn side_room(&self) -> i32 {
        legaia_engine_ui::ui_layout::side_room(
            self.ui_layout_preset(),
            self.page_toggles.view_widen,
        )
    }

    /// The session's UI layout preset.
    pub(crate) fn ui_layout_preset(&self) -> UiLayoutPreset {
        self.page_toggles.ui_layout_override.unwrap_or_else(|| {
            if self.options_state.ui_layout_follows_touch() {
                self.options_state
                    .effective_ui_layout(self.touch_layout_shown())
            } else {
                self.options_state.ui_layout
            }
        })
    }

    /// The session's preset and the frame it places in on the canvas, `None`
    /// under *Original*. The canvas is the view, except while *Pillarbox
    /// cutscenes* holds a scripted shot at 4:3: then the frame is the 4:3
    /// column between the bars (the window's eased `pillarbox_rect`; the
    /// page eases only the bars, so the boxes move in at the hold's first
    /// frame).
    fn ui_layout_frame(
        &self,
        surface_w: u32,
        surface_h: u32,
    ) -> Option<(UiLayoutPreset, legaia_engine_ui::ui_layout::LayoutFrame)> {
        let preset = self.ui_layout_preset();
        if preset == UiLayoutPreset::Original {
            return None;
        }
        // The active expansion pack's `assets/ui_layout.toml`, the window's
        // rule (`ui_layout::sync_pack_layout`, a no-op while unchanged).
        let pack = self
            .scene_host
            .host()
            .and_then(|h| h.world.expansion.pack.as_ref());
        legaia_engine_ui::ui_layout::sync_pack_layout(
            pack.map_or(0, |p| std::sync::Arc::as_ptr(p) as usize),
            pack.and_then(|p| {
                p.assets
                    .get(legaia_engine_ui::ui_layout::LayoutFile::PACK_ASSET)
                    .map(Vec::as_slice)
            }),
        );
        let (w, h) = (surface_w.max(1), surface_h.max(1));
        let view_w = if self.page_toggles.pillarbox_held {
            let (_, scale) = legaia_engine_ui::pause_menu::stage_transform(w, h);
            legaia_engine_ui::BOOT_UI_STAGE_W * scale
        } else {
            w
        };
        Some((
            preset,
            legaia_engine_ui::ui_layout::LayoutFrame::new(w, h, view_w),
        ))
    }

    /// Whether the UI layout moves `group`'s windows on this canvas
    /// (`ui_layout::places_windows`): the pause menu then clips by window.
    pub(crate) fn ui_layout_places_windows(
        &self,
        group: legaia_engine_ui::ui_layout::UiGroup,
        surface_w: u32,
        surface_h: u32,
    ) -> bool {
        self.ui_layout_frame(surface_w, surface_h)
            .is_some_and(|(preset, frame)| {
                legaia_engine_ui::ui_layout::places_windows(preset, group, &frame)
            })
    }

    /// How many columns the pause menu's Items and Magic lists take on the
    /// canvas (`MenuRects::fitting_list_columns`): a column more where the
    /// UI layout has room for it, retail's one otherwise.
    pub(crate) fn pause_list_columns(
        &self,
        rects: &legaia_engine_ui::pause_menu::MenuRects,
        surface_w: u32,
        surface_h: u32,
    ) -> u8 {
        self.ui_layout_frame(surface_w, surface_h)
            .map_or(1, |(preset, frame)| {
                rects.fitting_list_columns(preset, &frame, 2)
            })
    }

    /// Place the shop family's lists by window and stack its windows there
    /// (`shop_screen::ShopStacking::place`).
    pub(crate) fn apply_ui_layout_shop(
        &self,
        (surface_w, surface_h): (u32, u32),
        sprites: &mut [legaia_engine_ui::SpriteDraw],
        texts: &mut [legaia_engine_ui::TextDraw],
        windows: &[legaia_engine_ui::ui_layout::WindowElement],
        stacking: &legaia_engine_ui::shop_screen::ShopStacking,
    ) -> Vec<legaia_engine_ui::TextDraw> {
        self.ui_layout_frame(surface_w, surface_h)
            .map_or_else(Vec::new, |(preset, frame)| {
                stacking.place(preset, &frame, sprites, texts, windows)
            })
    }

    /// [`Self::apply_ui_layout`] with the elements named, for lists clipped to the stage,
    /// measured whole (`ui_layout::apply_windows_measured`: the pause
    /// menu).
    pub(crate) fn apply_ui_layout_windows_measured(
        &self,
        group: legaia_engine_ui::ui_layout::UiGroup,
        surface_w: u32,
        surface_h: u32,
        layers: &mut [&mut [legaia_engine_ui::TextDraw]],
        measure: legaia_engine_ui::ui_layout::Measure<'_>,
        windows: &[legaia_engine_ui::ui_layout::WindowElement],
    ) {
        if let Some((preset, frame)) = self.ui_layout_frame(surface_w, surface_h) {
            legaia_engine_ui::ui_layout::apply_windows_measured(
                preset, group, &frame, layers, measure, windows,
            );
        }
    }

    /// Whether *Pillarbox cutscenes* holds this frame at 4:3: the option is
    /// on and a scripted shot owns the field frame
    /// (`legaia_engine_screens::view_frame::cutscene_pillarboxed`, the terms
    /// the native window reads). The page eases bars over the canvas's side
    /// margins; the projection is horizontal-plus, so the column between
    /// them is the 4:3 view.
    pub fn play_cutscene_pillarboxed(&mut self) -> bool {
        let held = self.options_state.pillarbox_cutscenes && {
            let cutscene = self.cutscene_owns_frame();
            self.scene_host.host().is_some_and(|h| {
                legaia_engine_screens::view_frame::cutscene_pillarboxed(&h.world, cutscene)
            })
        };
        // The UI layout places the frame's boxes inside the bars while they
        // hold (`apply_ui_layout`), as the window's eased rect does.
        self.page_toggles.pillarbox_held = held;
        held
    }
}
