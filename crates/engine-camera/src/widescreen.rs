//! Widescreen: the view aspect and the internal render scale, and the
//! horizontal-plus view rect both play hosts draw the 3D pass in.
//!
//! An enhancement, not retail. The PlayStation projects onto a 320x240
//! display; the port keeps that display as the *stage* - the integer-scaled,
//! centred 4:3 rect every 2D surface is laid out in
//! (`legaia_engine_ui::pause_menu::stage_transform`) - and widens only the
//! 3D view around it. The widening is horizontal-plus: the projection keeps
//! its vertical extent and its pixel scale, so a world point lands on the
//! same surface pixel at every aspect and more of the world shows at the
//! sides. That is what keeps every stage-anchored overlay (a damage number,
//! a name plate, a dialog box) on the thing it points at.
//!
//! [`ViewAspect::Original`] reproduces the 4:3 rect and aspect exactly; it is
//! what `--retail` and every comparison child pin.

use serde::{Deserialize, Serialize};

/// The PlayStation display's aspect: the stage every 2D surface lays out in.
pub const ORIGINAL_ASPECT: f32 = 4.0 / 3.0;

/// The widest view *Match window* takes (`32:9`, a super-ultrawide screen):
/// past it the extra width is left black on both hosts.
pub const MAX_MATCH_RATIO: f32 = 32.0 / 9.0;

/// The 3D view's shape (the launcher's and the `F12` panel's *Aspect* row,
/// `--aspect`, the play page's selector; persisted `OptionsState::view_aspect`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ViewAspect {
    /// The original 4:3 picture.
    #[serde(rename = "4:3")]
    Original,
    #[serde(rename = "16:9")]
    Wide16x9,
    #[serde(rename = "16:10")]
    Wide16x10,
    #[serde(rename = "21:9")]
    Wide21x9,
    /// Fill the window (or canvas) at its own shape; a 4:3 window is
    /// [`Self::Original`]. The enhanced port's default.
    #[default]
    #[serde(rename = "window")]
    MatchWindow,
}

impl ViewAspect {
    /// Every value, in the order a settings row steps through them.
    pub const ALL: [ViewAspect; 5] = [
        Self::MatchWindow,
        Self::Original,
        Self::Wide16x9,
        Self::Wide16x10,
        Self::Wide21x9,
    ];

    /// The row label and the `--aspect` spelling.
    pub fn label(self) -> &'static str {
        match self {
            Self::Original => "4:3",
            Self::Wide16x9 => "16:9",
            Self::Wide16x10 => "16:10",
            Self::Wide21x9 => "21:9",
            Self::MatchWindow => "window",
        }
    }

    /// Parse a [`Self::label`] (also `original`, `match`, `off`).
    pub fn from_label(s: &str) -> Option<Self> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "4:3" | "original" | "off" => Self::Original,
            "16:9" => Self::Wide16x9,
            "16:10" => Self::Wide16x10,
            "21:9" => Self::Wide21x9,
            "window" | "match" | "match-window" => Self::MatchWindow,
            _ => return None,
        })
    }

    /// The next value in [`Self::ALL`] (`dir < 0` steps back), wrapping.
    pub fn stepped(self, dir: i8) -> Self {
        let n = Self::ALL.len();
        let i = Self::ALL.iter().position(|&a| a == self).unwrap_or(0);
        Self::ALL[if dir < 0 {
            (i + n - 1) % n
        } else {
            (i + 1) % n
        }]
    }

    /// The fixed ratio, `None` for [`Self::MatchWindow`].
    pub fn fixed_ratio(self) -> Option<f32> {
        match self {
            Self::Original => Some(ORIGINAL_ASPECT),
            Self::Wide16x9 => Some(16.0 / 9.0),
            Self::Wide16x10 => Some(16.0 / 10.0),
            Self::Wide21x9 => Some(21.0 / 9.0),
            Self::MatchWindow => None,
        }
    }

    /// The ratio on a `(w, h)` surface: the fixed ratio, or the surface's
    /// own. Never narrower than 4:3 - the view only ever widens.
    pub fn ratio_on(self, w: u32, h: u32) -> f32 {
        self.fixed_ratio()
            .unwrap_or((w.max(1) as f32 / h.max(1) as f32).min(MAX_MATCH_RATIO))
            .max(ORIGINAL_ASPECT)
    }
}

/// The internal render resolution (the *Resolution* row, `--render-scale`;
/// persisted `OptionsState::render_scale`). Separate from [`ViewAspect`]:
/// the aspect picks the view's shape, this how many pixels it is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RenderScale {
    /// Draw at the window's own size (the default, and what a clean window
    /// always did).
    #[default]
    #[serde(rename = "window")]
    Window,
    /// The PlayStation's 240 lines (320x240 at 4:3, 426x240 at 16:9, ...),
    /// magnified to the window.
    #[serde(rename = "native")]
    Native,
    #[serde(rename = "2x")]
    X2,
    #[serde(rename = "3x")]
    X3,
    #[serde(rename = "4x")]
    X4,
}

impl RenderScale {
    /// Every value, in the order a settings row steps through them.
    pub const ALL: [RenderScale; 5] = [Self::Window, Self::Native, Self::X2, Self::X3, Self::X4];

    /// The row label and the `--render-scale` spelling.
    pub fn label(self) -> &'static str {
        match self {
            Self::Window => "window",
            Self::Native => "native",
            Self::X2 => "2x",
            Self::X3 => "3x",
            Self::X4 => "4x",
        }
    }

    /// Parse a [`Self::label`] (also `1x`, `240p`).
    pub fn from_label(s: &str) -> Option<Self> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "window" => Self::Window,
            "native" | "1x" | "240p" => Self::Native,
            "2x" => Self::X2,
            "3x" => Self::X3,
            "4x" => Self::X4,
            _ => return None,
        })
    }

    /// The next value in [`Self::ALL`] (`dir < 0` steps back), wrapping.
    pub fn stepped(self, dir: i8) -> Self {
        let n = Self::ALL.len();
        let i = Self::ALL.iter().position(|&a| a == self).unwrap_or(0);
        Self::ALL[if dir < 0 {
            (i + n - 1) % n
        } else {
            (i + 1) % n
        }]
    }

    /// The whole multiple of 240 lines, `None` for [`Self::Window`].
    pub fn multiple(self) -> Option<u32> {
        match self {
            Self::Window => None,
            Self::Native => Some(1),
            Self::X2 => Some(2),
            Self::X3 => Some(3),
            Self::X4 => Some(4),
        }
    }
}

/// The width of an `n`x frame at `ratio`: `240 n * ratio`, rounded to an
/// even pixel count, and exactly `320 n` at 4:3.
fn frame_width(lines: u32, ratio: f32) -> u32 {
    if ratio <= ORIGINAL_ASPECT {
        return lines * 4 / 3;
    }
    ((lines as f32 * ratio / 2.0).round() as u32) * 2
}

/// The frame target a host draws every pass at for `(scale, aspect)` on a
/// `window`-sized surface: `None` draws at the window's own size
/// ([`RenderScale::Window`]), `Some` a `240 n`-line frame at the view's
/// ratio that the host magnifies onto the window. At 4:3 a fixed scale is
/// exactly `320 n x 240 n`.
pub fn frame_target(
    scale: RenderScale,
    aspect: ViewAspect,
    window: (u32, u32),
) -> Option<(u32, u32)> {
    let n = scale.multiple()?;
    let lines = 240 * n;
    Some((
        frame_width(lines, aspect.ratio_on(window.0, window.1)),
        lines,
    ))
}

/// PSX mode's native target: the display's 240 lines at the view's ratio
/// (`320 x 240` at 4:3, `426 x 240` at 16:9). PSX rasterisation's vertex
/// snap, fill rule and dither are retail's only at stage scale 1, so PSX
/// mode always draws here whatever [`RenderScale`] says.
pub fn psx_target(aspect: ViewAspect, window: (u32, u32)) -> (u32, u32) {
    (frame_width(240, aspect.ratio_on(window.0, window.1)), 240)
}

/// The 3D view rect for a `stage` rect `(x, y, w, h)` on a `surface`:
/// the stage widened about its centre to the view's ratio, at the stage's
/// own height, never past the surface. [`ViewAspect::MatchWindow`] takes
/// the surface's whole width. At 4:3 (and on a surface no wider than the
/// stage) it is `stage` exactly.
///
/// Returns the rect and the aspect its projection is built at (`w / h`),
/// which is the horizontal-plus projection: `psx_camera::psx_projection`
/// scales X by `(4/3) / aspect`, so the pixel scale is the stage's and the
/// extra width shows more of the world.
pub fn widened_scene_rect(
    stage: (u32, u32, u32, u32),
    surface: (u32, u32),
    aspect: ViewAspect,
) -> ((u32, u32, u32, u32), f32) {
    let (sx, sy, sw, sh) = stage;
    let (surf_w, _) = surface;
    let stage_aspect = sw as f32 / sh.max(1) as f32;
    let want = match aspect.fixed_ratio() {
        Some(r) if r <= ORIGINAL_ASPECT => return (stage, stage_aspect),
        // The stage's width plus an even widening (see the parity step below).
        Some(r) => sw + (((sh as f32 * r - sw as f32) / 2.0).round().max(0.0) as u32) * 2,
        None => surf_w.min((sh as f32 * MAX_MATCH_RATIO).round() as u32),
    };
    let mut w = want.clamp(sw, surf_w.max(sw));
    // A frame target sized for this ratio rounds its width to an even
    // count: take its last pixel column or two rather than leave them black.
    if surf_w >= w && surf_w - w <= 2 {
        w = surf_w;
    }
    // The rect is centred on the stage's centre, which falls on a pixel
    // boundary (a stage is `320 n` wide): a rect whose width differs from the
    // stage's by an odd count has its centre half a pixel off it, and the
    // whole widened view draws half a pixel aside of the 4:3 one (16:9 on
    // 480 lines is 853.3 pixels). A fixed ratio widens by an even count; a
    // rect sized by the surface steps to the stage's parity, up where the
    // surface has the room.
    if (w - sw) % 2 == 1 {
        w = if w < surf_w { w + 1 } else { w - 1 };
    }
    if w == sw {
        return (stage, stage_aspect);
    }
    let centre = sx as i64 + sw as i64 / 2;
    let x = (centre - w as i64 / 2).clamp(0, (surf_w.max(w) - w) as i64) as u32;
    ((x, sy, w, sh), w as f32 / sh.max(1) as f32)
}

/// How many times wider than the stage a widened rect is (`>= 1`): the
/// factor the screen-primitive pass divides stage X by, so a 2D primitive
/// keeps its 4:3 place inside a widened viewport
/// (`legaia_render_kernels::screen_prim::build_geometry_widened`).
pub fn widen_factor(stage_w: u32, rect_w: u32) -> f32 {
    if rect_w <= stage_w || stage_w == 0 {
        1.0
    } else {
        rect_w as f32 / stage_w as f32
    }
}

/// The widening the draw-side culls take for a view `widen` times the
/// stage's width: rounded up to a 1/64 step, so two hosts whose view rects
/// round to a pixel differently (the window's integer stage, the page's
/// even-width canvas) cull the same tile window and the same quads.
pub fn cull_widen(widen: f32) -> f32 {
    if !(widen.is_finite() && widen > 1.0) {
        return 1.0;
    }
    (widen * 64.0 - 1e-3).ceil() / 64.0
}

/// The play page's canvas for the view: `lines` tall (the window's height,
/// a fixed render scale's `240 n`, PSX mode's 240) at the view's ratio on a
/// `window`-sized browser window, rounded to an even width (exactly
/// `lines * 4 / 3` at 4:3), and the widening the page hands the runtime
/// (`LegaiaRuntime::set_view_widen`). The same rules as the window's
/// [`frame_target`] / [`widened_scene_rect`], so the two hosts frame the
/// same view (the host-parity test pins it).
pub fn page_canvas(aspect: ViewAspect, window: (u32, u32), lines: u32) -> ((u32, u32), f32) {
    let ratio = aspect.ratio_on(window.0, window.1);
    let w = frame_width(lines, ratio);
    // Off the canvas's own whole width, not the ratio asked for: a 16:9 view
    // on 240 lines is 426 columns, and a widening of 1.3333 rather than
    // 426 / 320 drew every screen primitive up to a quarter pixel off its
    // column.
    let widen = if ratio <= ORIGINAL_ASPECT {
        1.0
    } else {
        widen_factor(frame_width(lines, ORIGINAL_ASPECT), w)
    };
    ((w, lines), widen)
}

/// How many frames *Pillarbox cutscenes* takes to narrow the view to 4:3
/// (and to widen it back): a short ease rather than a cut, so the bars
/// slide in as a scripted shot starts.
pub const PILLARBOX_EASE_FRAMES: f32 = 10.0;

/// Step a pillarbox ease `blend` (`0` widened, `1` at 4:3) one frame
/// toward `held`.
pub fn step_pillarbox(blend: f32, held: bool) -> f32 {
    let step = 1.0 / PILLARBOX_EASE_FRAMES;
    if held {
        (blend + step).min(1.0)
    } else {
        (blend - step).max(0.0)
    }
}

/// The 3D rect part-way between a widened `wide` rect (`t = 0`) and the
/// `stage` rect (`t = 1`), smoothstepped, with its projection aspect.
/// `t = 0` is `wide` exactly and `t = 1` is `stage` exactly.
pub fn pillarbox_rect(
    wide: (u32, u32, u32, u32),
    stage: (u32, u32, u32, u32),
    t: f32,
) -> ((u32, u32, u32, u32), f32) {
    let aspect_of = |r: (u32, u32, u32, u32)| r.2 as f32 / r.3.max(1) as f32;
    if t <= 0.0 || wide == stage {
        return (wide, aspect_of(wide));
    }
    if t >= 1.0 {
        return (stage, aspect_of(stage));
    }
    let s = t * t * (3.0 - 2.0 * t);
    let w = (wide.2 as f32 + (stage.2 as f32 - wide.2 as f32) * s).round() as u32;
    let centre = stage.0 as i64 + stage.2 as i64 / 2;
    let x = (centre - w as i64 / 2).max(0) as u32;
    let r = (x, stage.1, w, stage.3);
    (r, aspect_of(r))
}

/// The stage pixels a view `widen` times the stage's width shows past each
/// side of the 320-pixel display, rounded up: how far a screen-space
/// emitter that clips to the display (the overworld sky band) has to reach.
pub fn stage_extra(widen: f32) -> i16 {
    let widen = cull_widen(widen);
    if widen <= 1.0 {
        0
    } else {
        (160.0 * (widen - 1.0)).ceil().min(i16::MAX as f32) as i16
    }
}

/// How the HUD, the dialogue boxes and the menus use a widened frame (the
/// *UI layout* row, `--ui-layout`; persisted `OptionsState::ui_layout`). The
/// placement rules each preset carries are `legaia_engine_ui::ui_layout`'s;
/// this is only the choice, so the options crate can persist it.
///
/// [`UiLayoutPreset::Original`] keeps every 2D surface where retail draws
/// it, in the centred 4:3 stage; it is what `--retail` and every comparison
/// child pin. On a frame no wider than 4:3 every preset is the original.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum UiLayoutPreset {
    /// Retail's layout in the centred 4:3 stage.
    #[serde(rename = "original")]
    Original,
    /// The HUD anchored to the wide frame's edges at the original scale.
    #[serde(rename = "wide")]
    Wide,
    /// [`Self::Wide`] with the HUD, dialogue boxes and battle windows drawn
    /// an eighth larger: the enhanced port's default.
    #[default]
    #[serde(rename = "wide-large")]
    WideLarge,
}

impl UiLayoutPreset {
    /// Every value, in the order a settings row steps through them.
    pub const ALL: [UiLayoutPreset; 3] = [Self::WideLarge, Self::Wide, Self::Original];

    /// The `--ui-layout` / persisted spelling.
    pub fn label(self) -> &'static str {
        match self {
            Self::Original => "original",
            Self::Wide => "wide",
            Self::WideLarge => "wide-large",
        }
    }

    /// The name a settings row shows.
    pub fn title(self) -> &'static str {
        match self {
            Self::Original => "Original",
            Self::Wide => "Wide",
            Self::WideLarge => "Wide Large",
        }
    }

    /// Parse a [`Self::label`] or [`Self::title`] (also `retail`, `large`).
    pub fn from_label(s: &str) -> Option<Self> {
        Some(
            match s
                .trim()
                .to_ascii_lowercase()
                .replace([' ', '_'], "-")
                .as_str()
            {
                "original" | "retail" | "off" | "4:3" => Self::Original,
                "wide" => Self::Wide,
                "wide-large" | "large" | "widelarge" => Self::WideLarge,
                _ => return None,
            },
        )
    }

    /// The next value in [`Self::ALL`] (`dir < 0` steps back), wrapping.
    pub fn stepped(self, dir: i8) -> Self {
        let n = Self::ALL.len();
        let i = Self::ALL.iter().position(|&a| a == self).unwrap_or(0);
        Self::ALL[if dir < 0 {
            (i + n - 1) % n
        } else {
            (i + 1) % n
        }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::psx_camera::psx_projection;

    #[test]
    fn ui_layout_labels_round_trip() {
        for p in UiLayoutPreset::ALL {
            assert_eq!(UiLayoutPreset::from_label(p.label()), Some(p));
            assert_eq!(UiLayoutPreset::from_label(p.title()), Some(p));
            assert_eq!(p.stepped(1).stepped(-1), p);
        }
        assert_eq!(UiLayoutPreset::default(), UiLayoutPreset::WideLarge);
    }

    #[test]
    fn original_keeps_the_stage_rect_and_aspect_exactly() {
        for stage in [(0, 0, 320, 240), (320, 60, 1280, 960), (32, 24, 960, 720)] {
            for surf in [(320, 240), (1920, 1080), (1024, 768), (3440, 1440)] {
                let (r, a) = widened_scene_rect(stage, surf, ViewAspect::Original);
                assert_eq!(r, stage);
                assert_eq!(a, stage.2 as f32 / stage.3 as f32);
            }
        }
    }

    #[test]
    fn a_4_3_window_matching_its_own_shape_is_the_original_view() {
        let stage = (32, 24, 960, 720);
        let (r, a) = widened_scene_rect(stage, (1024, 768), ViewAspect::MatchWindow);
        // The window is 1024 wide: the match fills it (the 32-pixel bars).
        assert_eq!(r, (0, 24, 1024, 720));
        assert!(a > ORIGINAL_ASPECT);
        // A window exactly the stage is the stage.
        let (r, _) = widened_scene_rect((0, 0, 960, 720), (960, 720), ViewAspect::MatchWindow);
        assert_eq!(r, (0, 0, 960, 720));
    }

    #[test]
    fn fixed_ratios_widen_about_the_stage_centre() {
        let stage = (320, 60, 1280, 960);
        let (r, a) = widened_scene_rect(stage, (1920, 1080), ViewAspect::Wide16x9);
        assert_eq!(r.3, 960);
        assert_eq!(r.2, 1706);
        // Centred on the stage's centre exactly: an odd widening would put
        // the view half a pixel aside of the 4:3 one.
        assert_eq!(r.0 + r.2 / 2, 320 + 640);
        assert!((a - 16.0 / 9.0).abs() < 0.002);
        // 21:9 on a 16:9 window stops at the window's edges.
        let (r, _) = widened_scene_rect(stage, (1920, 1080), ViewAspect::Wide21x9);
        assert_eq!(r, (0, 60, 1920, 960));
    }

    #[test]
    fn frame_targets_are_whole_240_line_steps_at_the_view_ratio() {
        let win = (1920, 1080);
        assert_eq!(
            frame_target(RenderScale::Window, ViewAspect::Wide16x9, win),
            None
        );
        assert_eq!(
            frame_target(RenderScale::Native, ViewAspect::Original, win),
            Some((320, 240))
        );
        assert_eq!(
            frame_target(RenderScale::X2, ViewAspect::Original, win),
            Some((640, 480))
        );
        assert_eq!(
            frame_target(RenderScale::Native, ViewAspect::Wide16x9, win),
            Some((426, 240))
        );
        assert_eq!(
            frame_target(RenderScale::X3, ViewAspect::MatchWindow, win),
            Some((1280, 720))
        );
        assert_eq!(psx_target(ViewAspect::Original, win), (320, 240));
        assert_eq!(psx_target(ViewAspect::Original, (320, 240)), (320, 240));
        assert_eq!(psx_target(ViewAspect::MatchWindow, (960, 720)), (320, 240));
    }

    /// Horizontal-plus: a world point lands on the same surface pixel at
    /// every aspect, because the widened rect's projection scales X by the
    /// inverse of the widening.
    #[test]
    fn the_widened_projection_keeps_every_points_pixel() {
        let stage = (320u32, 60u32, 1280u32, 960u32);
        let px_of = |rect: (u32, u32, u32, u32), aspect: f32, p: [f32; 3]| {
            let m = psx_projection(256.0, aspect);
            let cx = m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12];
            let cw = m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15];
            rect.0 as f32 + (cx / cw + 1.0) * 0.5 * rect.2 as f32
        };
        for aspect in [
            ViewAspect::Wide16x9,
            ViewAspect::Wide21x9,
            ViewAspect::MatchWindow,
        ] {
            let (rect, a) = widened_scene_rect(stage, (1920, 1080), aspect);
            for p in [
                [100.0, 20.0, 800.0],
                [-300.0, 0.0, 1200.0],
                [0.0, 5.0, 400.0],
            ] {
                let base = px_of(stage, ORIGINAL_ASPECT, p);
                let wide = px_of(rect, a, p);
                assert!(
                    (base - wide).abs() < 1.0,
                    "{aspect:?} {p:?}: {base} vs {wide}"
                );
            }
        }
        // And 4:3 is the same matrix, element for element.
        let (_, a) = widened_scene_rect(stage, (1920, 1080), ViewAspect::Original);
        assert_eq!(
            psx_projection(256.0, a),
            psx_projection(256.0, ORIGINAL_ASPECT)
        );
    }

    #[test]
    fn labels_round_trip() {
        for a in ViewAspect::ALL {
            assert_eq!(ViewAspect::from_label(a.label()), Some(a));
        }
        for s in RenderScale::ALL {
            assert_eq!(RenderScale::from_label(s.label()), Some(s));
        }
        assert_eq!(ViewAspect::default(), ViewAspect::MatchWindow);
        assert_eq!(RenderScale::default(), RenderScale::Window);
    }
}
