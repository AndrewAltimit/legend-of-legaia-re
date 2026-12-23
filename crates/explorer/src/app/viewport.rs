//! The orbit view both 3D panels share: drag to orbit, scroll to zoom,
//! double-click to reset, the CPU-rasterised frame cached in a texture until
//! something changes. The hint and a caption (the triangle count) are drawn
//! inside the view, so a narrow window spends its rows on the model, not on
//! toolbar lines.

use eframe::egui::{self, Color32, ColorImage, TextureHandle, TextureOptions};
use psx_tim::Vram;

use crate::raster::{self, Camera, Model, Shading};

/// What the cached frame was drawn for: camera, shading, pixel size, model
/// version and the backdrop its semi-transparent pixels blend over.
type Rendered = (Camera, Shading, [usize; 2], u64, [u8; 3]);

pub(crate) struct Viewport {
    pub cam: Camera,
    pub shading: Shading,
    /// Bumped by the owner whenever the model's pose or VRAM changes.
    pub version: u64,
    rendered: Option<Rendered>,
    tex: Option<TextureHandle>,
    /// The camera *Reset* and a double click go back to.
    home: Camera,
    /// What `home` was framed for: the model's centre and radius, and the
    /// view's pixel size.
    framed: Option<([f32; 3], f32, [usize; 2])>,
    /// A place to move over, not an object to turn: the right button (or
    /// Shift) slides the view along the ground.
    over: bool,
    /// *Copy* was pressed: the next picture drawn goes to the clipboard too.
    copy: bool,
    /// When a picture was last copied, for the button to say so.
    copied: Option<std::time::Instant>,
}

/// How a place is first seen: from the south, well above it (the distance
/// is `raster::fit`'s).
const PLACE_CAM: Camera = Camera {
    yaw: 0.0,
    pitch: 0.85,
    zoom: 0.5,
    target: [0.0; 3],
};

/// How much of the view a model fills at first: a clip moves it past its
/// first pose, and the notes stand in the corners.
const MODEL_SHARE: f32 = 0.8;
/// The same for a place, which stands still.
const PLACE_SHARE: f32 = 0.94;

impl Viewport {
    pub fn new(shading: Shading) -> Self {
        Self {
            cam: Camera::default(),
            shading,
            version: 0,
            rendered: None,
            tex: None,
            home: Camera::default(),
            framed: None,
            over: false,
            copy: false,
            copied: None,
        }
    }

    /// A view of a person of a place: field models face `-Z`, the other way
    /// from the battle ones.
    pub fn of_person() -> Self {
        let cam = Camera {
            yaw: 0.5,
            ..Camera::default()
        };
        Self {
            cam,
            home: cam,
            ..Self::new(Shading::Textured)
        }
    }

    /// A view over a place ([`Self::over`]).
    pub fn over_place() -> Self {
        Self {
            cam: PLACE_CAM,
            home: PLACE_CAM,
            over: true,
            ..Self::new(Shading::Textured)
        }
    }

    /// Frame `model` whole at the view's starting angle. A view the user has
    /// turned or zoomed stays; *Reset* then goes to the new framing.
    fn fit(&mut self, model: &Model, px: [usize; 2]) {
        let framed = (model.center, model.radius, px);
        if self.framed == Some(framed) {
            return;
        }
        self.framed = Some(framed);
        let share = if self.over { PLACE_SHARE } else { MODEL_SHARE };
        let start = Camera {
            target: [0.0; 3],
            ..self.home
        };
        let home = raster::fit(model, start, px[0], px[1], share, self.over);
        if self.cam == self.home {
            self.cam = home;
        }
        self.home = home;
    }

    /// Fill the rest of `ui` with the view of `model` sampling `vram`;
    /// `caption` is drawn in the view's top-left corner.
    pub fn show(&mut self, ui: &mut egui::Ui, model: &Model, vram: &Vram, caption: &str) {
        let avail = ui.available_size();
        let (rect, resp) = ui.allocate_exact_size(avail, egui::Sense::click_and_drag());
        if resp.double_clicked() {
            self.cam = self.home;
        }
        let sliding = self.over
            && resp.dragged()
            && (resp.dragged_by(egui::PointerButton::Secondary)
                || resp.dragged_by(egui::PointerButton::Middle)
                || ui.input(|i| i.modifiers.shift));
        if sliding {
            let d = resp.drag_delta();
            self.cam.slide(d.x, d.y, rect.height(), model.radius);
        } else if resp.dragged() {
            let d = resp.drag_delta();
            self.cam.yaw += d.x * 0.01;
            // Dragging down tips the model's top toward the viewer (the eye
            // rises), as on the site's mesh viewers.
            self.cam.pitch = (self.cam.pitch + d.y * 0.01).clamp(-1.5, 1.5);
        }
        let focused = resp.has_focus();
        if focused {
            // The view keeps the arrows while it has the focus (Tab, L1 /
            // R1 or Esc / Circle leave it), so they turn the model instead
            // of moving to the next control.
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    resp.id,
                    egui::EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        ..Default::default()
                    },
                )
            });
            let step = ui.input(key_orbit);
            self.cam = step.apply(self.cam, self.home);
            if self.over {
                let (x, y) = ui.input(key_slide);
                if (x, y) != (0.0, 0.0) {
                    let step = rect.height() * KEY_SLIDE;
                    self.cam
                        .slide(x * step, y * step, rect.height(), model.radius);
                }
            }
        }
        // The right stick scrolls, so a controller zooms the view it has
        // focused as a wheel zooms the view under the pointer.
        if resp.hovered() || focused {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll != 0.0 {
                self.cam.zoom = (self.cam.zoom * (1.0 - scroll * 0.002)).clamp(ZOOM_MIN, 10.0);
            }
        }
        let ppp = ui.ctx().pixels_per_point();
        let px: [usize; 2] = [
            ((rect.width() * ppp) as usize).clamp(16, 1600),
            ((rect.height() * ppp) as usize).clamp(16, 1200),
        ];
        self.fit(model, px);
        // Semi-transparent prims blend over the backdrop where nothing else
        // is under them, so the frame follows the theme's stage colour.
        let stage = crate::theme::palette(ui).stage;
        let backdrop = [stage.0, stage.1, stage.2];
        let state = (self.cam, self.shading, px, self.version, backdrop);
        let copy = std::mem::take(&mut self.copy);
        if self.rendered != Some(state) || self.tex.is_none() || copy {
            let rgba =
                raster::render_on(model, vram, self.cam, self.shading, px[0], px[1], backdrop);
            let img = ColorImage::from_rgba_unmultiplied(px, &rgba);
            if copy {
                ui.ctx().copy_image(img.clone());
                self.copied = Some(std::time::Instant::now());
            }
            match &mut self.tex {
                Some(t) => t.set(img, TextureOptions::LINEAR),
                None => {
                    self.tex = Some(ui.ctx().load_texture("model", img, TextureOptions::LINEAR))
                }
            }
            self.rendered = Some(state);
        }
        ui.painter().rect_filled(rect, 0.0, crate::theme::c(stage));
        if let Some(tex) = &self.tex {
            ui.painter().image(
                tex.id(),
                rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        if focused {
            let ring = crate::theme::c(crate::theme::palette(ui).focus);
            ui.painter().rect_stroke(
                rect.shrink(1.0),
                0.0,
                egui::Stroke::new(crate::theme::FOCUS_RING_WIDTH, ring),
                egui::StrokeKind::Inside,
            );
        }
        overlay(
            ui,
            rect,
            caption,
            match (self.over, focused) {
                (false, false) => VIEW_HINT,
                (false, true) => VIEW_KEYS_HINT,
                (true, false) => PLACE_HINT,
                (true, true) => PLACE_KEYS_HINT,
            },
        );
    }

    /// The shading picker and the reset button: two compact controls, so
    /// the toolbar they sit in stays one row at the minimum window width.
    pub fn controls(&mut self, ui: &mut egui::Ui, textured_hint: &str) {
        egui::ComboBox::from_id_salt(ui.id().with("shading"))
            .selected_text(shading_name(self.shading))
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut self.shading,
                    Shading::Textured,
                    "Textured, as in the game",
                )
                .on_hover_text(textured_hint);
                ui.selectable_value(&mut self.shading, Shading::Wireframe, "Wireframe");
                ui.selectable_value(&mut self.shading, Shading::Lit, "Shape only, lit")
                    .on_hover_text(LIT_HINT);
            })
            .response
            .on_hover_text(match self.shading {
                Shading::Textured => textured_hint,
                Shading::Lit => LIT_HINT,
                Shading::Wireframe => "The model's edges alone, seen through.",
            });
        if ui
            .button("Reset")
            .on_hover_text("Reset the view: the starting angle and zoom (or double-click the view)")
            .clicked()
        {
            self.cam = self.home;
        }
        if copy_button(ui, &mut self.copied).clicked() {
            self.copy = true;
        }
    }
}

/// How long a copy button says that it copied.
const COPIED_FOR: std::time::Duration = std::time::Duration::from_secs(2);

/// The button that puts the picture on show on the clipboard; it says
/// *Copied* for a moment after `copied`, which the caller sets.
pub(crate) fn copy_button(
    ui: &mut egui::Ui,
    copied: &mut Option<std::time::Instant>,
) -> egui::Response {
    let left = copied.and_then(|at| COPIED_FOR.checked_sub(at.elapsed()));
    match left {
        Some(left) => ui.ctx().request_repaint_after(left),
        None => *copied = None,
    }
    // Both labels take the longer one's width: the row does not shift.
    let label = if copied.is_some() { "Copied" } else { "Copy" };
    ui.add(egui::Button::new(label).min_size(egui::vec2(COPY_BUTTON_W, 0.0)))
        .on_hover_text("Copy this picture to the clipboard")
}

/// The copy button's width, with *Copied* on it.
const COPY_BUTTON_W: f32 = 58.0;

/// The interaction hint drawn in the view's bottom-left corner.
pub(crate) const VIEW_HINT: &str = "Drag to orbit, scroll to zoom, double-click to reset";

/// The hint while the view has the keyboard's or a controller's focus (Tab,
/// or L1 / R1, reaches the view; the D-pad is the arrows, the right stick
/// zooms). No longer than [`VIEW_HINT`]: both fit the minimum window's view.
pub(crate) const VIEW_KEYS_HINT: &str = "Arrows turn, Page Up/Down zoom, Home resets";

/// The hints over a place, which the view also slides along.
const PLACE_HINT: &str = "Drag to turn, right-drag to move, scroll to zoom";
const PLACE_KEYS_HINT: &str = "Arrows turn, Shift+arrows move, Page Up/Down zoom";

/// How far one Shift + arrow press slides, as a share of the view's height.
const KEY_SLIDE: f32 = 0.08;
/// The nearest the view zooms in.
const ZOOM_MIN: f32 = 0.1;

/// How far one arrow press (or a held D-pad's repeat) turns the view.
const KEY_TURN: f32 = 0.12;
/// How much one Page Up / Page Down press zooms.
const KEY_ZOOM: f32 = 1.15;

/// What a frame's keys ask of the orbit camera.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct KeyOrbit {
    yaw: f32,
    pitch: f32,
    zoom: f32,
    reset: bool,
}

impl KeyOrbit {
    fn apply(self, cam: Camera, home: Camera) -> Camera {
        if self.reset {
            return home;
        }
        let mut cam = cam;
        cam.yaw += self.yaw;
        cam.pitch = (cam.pitch + self.pitch).clamp(-1.5, 1.5);
        if self.zoom != 0.0 {
            cam.zoom = (cam.zoom * KEY_ZOOM.powf(self.zoom)).clamp(ZOOM_MIN, 10.0);
        }
        cam
    }
}

/// The orbit the frame's arrow, Page and Home presses ask for. The arrows
/// turn the way a drag does: Right as a drag to the right, Down as a drag
/// downwards (the eye rises).
fn key_orbit(i: &egui::InputState) -> KeyOrbit {
    let n = |k: egui::Key| {
        i.events
            .iter()
            .filter(|e| {
                matches!(e, egui::Event::Key { key, pressed: true, modifiers, .. }
                    if *key == k && modifiers.is_none())
            })
            .count() as f32
    };
    use egui::Key::*;
    KeyOrbit {
        yaw: (n(ArrowRight) - n(ArrowLeft)) * KEY_TURN,
        pitch: (n(ArrowDown) - n(ArrowUp)) * KEY_TURN,
        zoom: n(PageDown) - n(PageUp),
        reset: n(Home) > 0.0,
    }
}

/// The slide the frame's Shift + arrow presses ask for, in steps: Right looks
/// further right, so the ground moves left.
fn key_slide(i: &egui::InputState) -> (f32, f32) {
    let n = |k: egui::Key| {
        i.events
            .iter()
            .filter(|e| {
                matches!(e, egui::Event::Key { key, pressed: true, modifiers, .. }
                    if *key == k && modifiers.shift_only())
            })
            .count() as f32
    };
    use egui::Key::*;
    (n(ArrowLeft) - n(ArrowRight), n(ArrowUp) - n(ArrowDown))
}

const LIT_HINT: &str =
    "A fixed light on the bare shape, to see it clearly. The game does not draw it this way.";

/// The picker's short name for a shading mode.
fn shading_name(s: Shading) -> &'static str {
    match s {
        Shading::Textured => "Textured",
        Shading::Lit => "Shape only, lit",
        Shading::Wireframe => "Wireframe",
    }
}

/// `caption` in the top-left and `hint` in the bottom-left corner of the
/// view, each on a translucent plate so it reads over any model.
fn overlay(ui: &egui::Ui, rect: egui::Rect, caption: &str, hint: &str) {
    let p = ui.painter_at(rect);
    let ink = crate::theme::c(crate::theme::palette(ui).ink_dim);
    let plate = crate::theme::c(crate::theme::palette(ui).ground).gamma_multiply(0.75);
    let pad = egui::vec2(6.0, 3.0);
    let body = egui::TextStyle::Body.resolve(ui.style());
    let small = egui::TextStyle::Small.resolve(ui.style());
    for (text, font, anchor, at) in [
        (
            caption,
            body,
            egui::Align2::LEFT_TOP,
            rect.left_top() + egui::vec2(6.0, 6.0),
        ),
        (
            hint,
            small,
            egui::Align2::LEFT_BOTTOM,
            rect.left_bottom() + egui::vec2(6.0, -6.0),
        ),
    ] {
        if text.is_empty() {
            continue;
        }
        let galley = p.layout_no_wrap(text.to_owned(), font, ink);
        let box_rect = anchor.anchor_size(at, galley.size() + pad * 2.0);
        p.rect_filled(box_rect, 3.0, plate);
        p.galley(box_rect.min + pad, galley, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(keys: &[egui::Key]) -> KeyOrbit {
        let mut i = egui::InputState::default();
        i.events = keys
            .iter()
            .map(|&key| egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            })
            .collect();
        key_orbit(&i)
    }

    #[test]
    fn the_keys_hint_is_no_longer_than_the_mouse_hint() {
        assert!(VIEW_KEYS_HINT.len() <= VIEW_HINT.len());
    }

    #[test]
    fn the_arrows_turn_and_the_page_keys_zoom_the_focused_view() {
        use egui::Key::*;
        let cam = Camera::default();
        let right = press(&[ArrowRight]).apply(cam, Camera::default());
        assert!(right.yaw > cam.yaw);
        let down = press(&[ArrowDown, ArrowDown]).apply(cam, Camera::default());
        assert!((down.pitch - (cam.pitch + 2.0 * KEY_TURN).min(1.5)).abs() < 1e-6);
        assert!(press(&[PageDown]).apply(cam, Camera::default()).zoom > cam.zoom);
        assert!(press(&[PageUp]).apply(cam, Camera::default()).zoom < cam.zoom);
        let moved = press(&[ArrowLeft, PageUp]).apply(cam, Camera::default());
        assert_eq!(
            press(&[Home]).apply(moved, Camera::default()),
            Camera::default()
        );
        // Nothing pressed leaves the camera where it is.
        assert_eq!(press(&[]).apply(moved, Camera::default()), moved);
    }
}
