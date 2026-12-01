//! Widescreen UI layout presets: where the HUD, the dialogue boxes and the
//! menus sit in a frame wider than 4:3.
//!
//! An enhancement, not retail. Every 2D surface lays out in the 320x240
//! stage (`pause_menu::stage_transform`), and a widened view keeps that stage
//! as a centred 4:3 column (`legaia_engine_camera::widescreen`). A layout
//! preset moves finished draws out of that column: it does not change any
//! builder, so the retail placement stays the single source of every pen and
//! [`UiLayoutPreset::Original`] is the builders' output untouched.
//!
//! A preset is data: per [`UiGroup`], an ordered list of [`LayoutRule`]s.
//! A rule claims the elements whose centre falls in its stage `region`, and
//! places them by an anchor (the stage's left / centre / right edge, its
//! top / middle / bottom row), a pull toward the wide frame's edge, a stage-pixel
//! offset and a scale about the anchor. Hosts call [`apply`] on a surface's
//! draw lists after the builders ran, with the [`LayoutFrame`] the frame's 3D
//! view spans.
//!
//! **Elements.** A rule moves whole elements, never single quads: the draws
//! of every list handed to one [`apply`] are joined into an element where
//! their rects overlap (a window's 9-slice pieces under its glyphs; the
//! battle roster panels, which abut without overlapping, stay three). A quad
//! as large as most of the stage (a backdrop or a full-screen wash) joins
//! nothing and never moves.
//!
//! **Scale.** A rule's scale is resolved to a whole number of surface pixels
//! per stage pixel, so glyphs and chrome stay pixel-crisp: at stage scale 4 a
//! quarter larger is exactly 5; where no whole step lies near the asked scale
//! (stage scale 1 or 2 at a quarter larger) the element keeps the stage's.
//! Each rule's elements are nudged back inside the frame if the scale pushed
//! them past an edge.
//!
//! **Narrow frames.** On a frame that adds less than [`MIN_EXTRA`] stage
//! pixels each side (4:3, a window just wider) every preset is the original.

use crate::TextDraw;
use legaia_engine_camera::widescreen::UiLayoutPreset;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// The stage the builders lay out in.
const STAGE_W: f32 = 320.0;
const STAGE_H: f32 = 240.0;

/// Below this many extra stage pixels on each side of the 4:3 column a preset
/// draws the original layout: there is no room worth rearranging into.
pub const MIN_EXTRA: f32 = 16.0;

/// The share of the smaller of two overlapping quads their overlap must
/// cover for [`Join::Overlap`] to join them.
const OVERLAP_SHARE: f32 = 0.25;

/// How much of the stage a quad must cover (both ways) to count as a
/// backdrop that joins no element.
const BACKDROP_FRACTION: f32 = 0.6;

/// Which family of surfaces a draw list belongs to: each has its own rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UiGroup {
    /// The battle HUD: party panels and bar, breadcrumb and plaques, the
    /// command ring and arts input, the item and magic windows.
    Battle,
    /// The field party readout.
    FieldHud,
    /// Framed message windows: field dialogue (the reading box, balloons,
    /// choice windows, notices) and the post-battle report.
    Dialogue,
    /// The pause menu and its screens.
    Menu,
}

/// A rule's horizontal anchor: which stage edge its elements hold to, and
/// which way the wide frame pulls them. Anchors are the stage's, not the
/// region's, so two rules that share an anchor keep their elements' relative
/// placement exactly (an item window and the panel under it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HAnchor {
    /// The stage's left edge, pulled toward the frame's left edge.
    Left,
    /// The stage's centre, kept centred.
    #[default]
    Centre,
    /// The stage's right edge, pulled toward the frame's right edge.
    Right,
}

/// A rule's vertical anchor: the stage row a scale grows from (row 0, 120
/// or 240).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VAnchor {
    Top,
    #[default]
    Middle,
    Bottom,
}

/// One placement rule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutRule {
    /// A name for diagnostics and for modders reading a spec.
    pub name: String,
    /// Stage rect `[x, y, w, h]` an element's centre must fall in. It may
    /// reach past the stage, so an element sliding in from off screen keeps
    /// its rule.
    pub region: [i32; 4],
    /// The smallest element `[w, h]` (stage pixels) the rule claims.
    pub min_size: [i32; 2],
    pub h: HAnchor,
    pub v: VAnchor,
    /// How far toward the frame's edge a [`HAnchor::Left`] / `Right` rule
    /// moves, as a fraction of the extra width on that side (`1` = the
    /// region keeps its 4:3 margin from the wide frame's edge).
    pub pull: f32,
    /// Stage-pixel offset after the pull.
    pub offset: [i32; 2],
    /// Scale about the anchor (resolved to whole surface pixels).
    pub scale: f32,
}

impl Default for LayoutRule {
    fn default() -> Self {
        Self {
            name: String::new(),
            region: [-1000, -1000, 2320, 2240],
            min_size: [0, 0],
            h: HAnchor::Centre,
            v: VAnchor::Middle,
            pull: 1.0,
            offset: [0, 0],
            scale: 1.0,
        }
    }
}

impl LayoutRule {
    fn named(name: &str, region: [i32; 4], h: HAnchor, v: VAnchor, scale: f32) -> Self {
        Self {
            name: name.to_string(),
            region,
            h,
            v,
            scale,
            ..Self::default()
        }
    }

    fn min(mut self, w: i32, h: i32) -> Self {
        self.min_size = [w, h];
        self
    }

    fn claims(&self, bbox: [f32; 4]) -> bool {
        let [x0, y0, x1, y1] = bbox;
        let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let [rx, ry, rw, rh] = self.region.map(|v| v as f32);
        cx >= rx
            && cx < rx + rw
            && cy >= ry
            && cy < ry + rh
            && x1 - x0 >= self.min_size[0] as f32
            && y1 - y0 >= self.min_size[1] as f32
    }

    /// The anchor point in stage pixels.
    fn anchor(&self) -> (f32, f32) {
        let ax = match self.h {
            HAnchor::Left => 0.0,
            HAnchor::Centre => STAGE_W / 2.0,
            HAnchor::Right => STAGE_W,
        };
        let ay = match self.v {
            VAnchor::Top => 0.0,
            VAnchor::Middle => STAGE_H / 2.0,
            VAnchor::Bottom => STAGE_H,
        };
        (ax, ay)
    }
}

/// Which quads join into one element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Join {
    /// Quads that overlap over a quarter of the smaller one: windows that
    /// abut or whose borders cross by a row stay apart (the battle roster
    /// panels, the item window over them), and a window's own pieces join
    /// through its glyphs and its fill.
    #[default]
    Overlap,
    /// Quads whose rects overlap or share an edge: a 9-slice window's
    /// pieces join even with no glyph over them (an empty choice window),
    /// while windows a pixel apart stay apart. Window art whose border has
    /// transparent margin abuts its neighbour exactly, so a composition of
    /// such windows joins whole.
    Touch,
}

/// One group's rules and how its quads join.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GroupRules {
    pub join: Join,
    pub rules: Vec<LayoutRule>,
}

/// A preset's rules, per group. Deserialisable, so a layout can be written
/// as data; [`LayoutSpec::builtin`] holds the shipped presets.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutSpec {
    pub battle: GroupRules,
    pub field_hud: GroupRules,
    pub dialogue: GroupRules,
    pub menu: GroupRules,
}

impl LayoutSpec {
    /// The rules for `group`.
    pub fn group(&self, group: UiGroup) -> &GroupRules {
        match group {
            UiGroup::Battle => &self.battle,
            UiGroup::FieldHud => &self.field_hud,
            UiGroup::Dialogue => &self.dialogue,
            UiGroup::Menu => &self.menu,
        }
    }

    /// The shipped spec of `preset` (empty for [`UiLayoutPreset::Original`]).
    pub fn builtin(preset: UiLayoutPreset) -> &'static LayoutSpec {
        static ORIGINAL: OnceLock<LayoutSpec> = OnceLock::new();
        static WIDE: OnceLock<LayoutSpec> = OnceLock::new();
        static WIDE_LARGE: OnceLock<LayoutSpec> = OnceLock::new();
        match preset {
            UiLayoutPreset::Original => ORIGINAL.get_or_init(LayoutSpec::default),
            UiLayoutPreset::Wide => WIDE.get_or_init(|| wide_spec(1.0)),
            UiLayoutPreset::WideLarge => WIDE_LARGE.get_or_init(|| wide_spec(LARGE_SCALE)),
        }
    }
}

/// How much larger *Wide Large* draws the HUD, dialogue and battle windows.
pub const LARGE_SCALE: f32 = 1.25;

/// The edge-anchored spec at `k` (1 = *Wide*). Stage coordinates are the
/// builders' own: see `battle_hud_layout` (roster panels at y 164, the
/// active bar at y 188, plaques and tabs on row 8), `field_party_hud` and the
/// dialogue windows.
fn wide_spec(k: f32) -> LayoutSpec {
    use HAnchor::*;
    use VAnchor::*;
    // Far bounds so an element sliding in from off screen keeps its rule.
    const FAR: i32 = 1000;
    let battle = GroupRules {
        join: Join::Overlap,
        rules: vec![
            // The top row: the breadcrumb trail and the acting member's plaque
            // on the left, the target plaque (right-aligned to 312) on the
            // right.
            LayoutRule::named("top-left", [-FAR, -FAR, FAR + 200, FAR + 30], Left, Top, k),
            LayoutRule::named("top-right", [200, -FAR, FAR, FAR + 30], Right, Top, k),
            // The outer roster panels (102x48 each) to the frame's sides,
            // growing from the stage's middle row like everything below, so
            // they stay level with the middle panel.
            LayoutRule::named("panel-left", [-FAR, 140, FAR + 140, FAR], Left, Middle, k)
                .min(90, 40),
            LayoutRule::named("panel-right", [180, 140, FAR, FAR], Right, Middle, k).min(90, 40),
            // Everything else - the middle panel, the active-member bar and
            // its AP plate, the command ring and round prompt, the item and
            // magic windows over the panels, the intro names, the enemy
            // target strip - scales about the stage centre as one
            // composition, so windows that abut in retail still abut.
            LayoutRule::named("centre", [-FAR, -FAR, 2 * FAR, 2 * FAR], Centre, Middle, k),
        ],
    };
    let field_hud = GroupRules {
        join: Join::Touch,
        rules: vec![
            // The readout's member plates, spread like the battle panels; the
            // row drops to the bottom while the player stands under it.
            LayoutRule::named("left", [-FAR, -FAR, FAR + 120, FAR + 120], Left, Top, k),
            LayoutRule::named("right", [200, -FAR, FAR, FAR + 120], Right, Top, k),
            LayoutRule::named("top", [-FAR, -FAR, 2 * FAR, FAR + 120], Centre, Top, k),
            LayoutRule::named("low-left", [-FAR, 120, FAR + 120, FAR], Left, Bottom, k),
            LayoutRule::named("low-right", [200, 120, FAR, FAR], Right, Bottom, k),
            LayoutRule::named("low", [-FAR, 120, 2 * FAR, FAR], Centre, Bottom, k),
        ],
    };
    let dialogue = GroupRules {
        join: Join::Touch,
        rules: vec![
            // Windows in the top half grow down from the top edge, windows in
            // the bottom half up from the bottom, so a box and its choice window
            // keep their spacing.
            LayoutRule::named("upper", [-FAR, -FAR, 2 * FAR, FAR + 120], Centre, Top, k),
            LayoutRule::named("lower", [-FAR, 120, 2 * FAR, FAR], Centre, Bottom, k),
        ],
    };
    // The pause menu's screens are one composition of abutting windows
    // that fills the stage's height: it keeps the 4:3 column and the
    // stage's scale in every preset (no rules).
    let menu = GroupRules::default();
    LayoutSpec {
        battle,
        field_hud,
        dialogue,
        menu,
    }
}

/// The surface a frame's 2D lists were built for, and how much wider than
/// the stage its 3D view is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutFrame {
    /// The stage's top-left on the surface and its whole-pixel scale
    /// (`pause_menu::stage_transform`).
    pub origin: (i32, i32),
    pub scale: u32,
    /// Stage pixels the view adds on each side of the 4:3 column.
    pub extra: f32,
    /// Stage-pixel bounds the elements stay in: `[left, top, right, bottom]`.
    bounds: [f32; 4],
}

impl LayoutFrame {
    /// The frame for a `surface_w x surface_h` surface whose 3D view is
    /// `view_w` surface pixels wide, centred on the stage (the window's
    /// widened scene rect; the play page's whole canvas).
    pub fn new(surface_w: u32, surface_h: u32, view_w: u32) -> Self {
        let (origin, scale) = crate::pause_menu::stage_transform(surface_w, surface_h);
        let s = scale.max(1) as f32;
        let stage_w = STAGE_W * s;
        let extra = ((view_w as f32 - stage_w) / (2.0 * s)).max(0.0);
        // Never past the surface, whatever the view says.
        let left = (-extra).max(-(origin.0 as f32) / s);
        let right = (STAGE_W + extra).min((surface_w as f32 - origin.0 as f32) / s);
        let top = (-(origin.1 as f32) / s).min(0.0);
        let bottom = ((surface_h as f32 - origin.1 as f32) / s).max(STAGE_H);
        Self {
            origin,
            scale: scale.max(1),
            extra,
            bounds: [left, top, right, bottom],
        }
    }

    /// Whether the frame has room to rearrange into ([`MIN_EXTRA`]).
    pub fn is_wide(&self) -> bool {
        self.extra >= MIN_EXTRA
    }
}

/// Place the draws of `layers` (one surface's lists of `group`, back to
/// front, already in surface pixels) by `preset`'s rules. A no-op for
/// [`UiLayoutPreset::Original`] and on a frame that is not wide.
pub fn apply(
    preset: UiLayoutPreset,
    group: UiGroup,
    frame: &LayoutFrame,
    layers: &mut [&mut [TextDraw]],
) {
    if preset == UiLayoutPreset::Original {
        return;
    }
    apply_spec(LayoutSpec::builtin(preset), group, frame, layers);
}

/// Union-find root with path halving.
fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// [`apply`] with an explicit spec.
pub fn apply_spec(
    spec: &LayoutSpec,
    group: UiGroup,
    frame: &LayoutFrame,
    layers: &mut [&mut [TextDraw]],
) {
    let GroupRules { join, rules } = spec.group(group);
    let touch = *join == Join::Touch;
    if rules.is_empty() || !frame.is_wide() {
        return;
    }
    let s = frame.scale as f32;
    let (ox, oy) = (frame.origin.0 as f32, frame.origin.1 as f32);
    // Every draw's stage rect `[x0, y0, x1, y1]`, by (layer, index).
    let mut items: Vec<(usize, usize, [f32; 4])> = Vec::new();
    for (li, layer) in layers.iter().enumerate() {
        for (di, d) in layer.iter().enumerate() {
            let x0 = (d.dst.0 as f32 - ox) / s;
            let y0 = (d.dst.1 as f32 - oy) / s;
            let r = [x0, y0, x0 + d.dst.2 as f32 / s, y0 + d.dst.3 as f32 / s];
            let backdrop = r[2] - r[0] >= STAGE_W * BACKDROP_FRACTION
                && r[3] - r[1] >= STAGE_H * BACKDROP_FRACTION;
            if !backdrop {
                items.push((li, di, r));
            }
        }
    }
    if items.is_empty() {
        return;
    }
    // Join overlapping rects into elements: a sweep over x.
    let n = items.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| items[a].2[0].total_cmp(&items[b].2[0]));
    let mut parent: Vec<usize> = (0..n).collect();
    for (oi, &a) in order.iter().enumerate() {
        let ra = items[a].2;
        for &b in &order[oi + 1..] {
            let rb = items[b].2;
            if rb[0] > ra[2] || (!touch && rb[0] >= ra[2]) {
                break;
            }
            let joined = if touch {
                // Overlapping, or sharing an edge along some length.
                rb[1] <= ra[3] && ra[1] <= rb[3] && rb[2] >= ra[0] && {
                    let ox = rb[2].min(ra[2]) - rb[0].max(ra[0]);
                    let oy = rb[3].min(ra[3]) - rb[1].max(ra[1]);
                    ox > 0.0 || oy > 0.0
                }
            } else {
                // Overlapping over a real share of the smaller quad: a glyph
                // on its window, a frame strip on its fill - not two windows
                // whose borders cross by a row.
                let ox = rb[2].min(ra[2]) - rb[0].max(ra[0]);
                let oy = rb[3].min(ra[3]) - rb[1].max(ra[1]);
                let area = |r: [f32; 4]| (r[2] - r[0]) * (r[3] - r[1]);
                ox > 0.0 && oy > 0.0 && ox * oy >= OVERLAP_SHARE * area(ra).min(area(rb))
            };
            if joined {
                let (pa, pb) = (root(&mut parent, a), root(&mut parent, b));
                if pa != pb {
                    parent[pa] = pb;
                }
            }
        }
    }
    let mut bbox: Vec<Option<[f32; 4]>> = vec![None; n];
    for (i, item) in items.iter().enumerate() {
        let r = root(&mut parent, i);
        let it = item.2;
        bbox[r] = Some(match bbox[r] {
            None => it,
            Some(b) => [
                b[0].min(it[0]),
                b[1].min(it[1]),
                b[2].max(it[2]),
                b[3].max(it[3]),
            ],
        });
    }
    // Each element's rule, and each rule's content bounds.
    let mut element_rule: Vec<Option<usize>> = vec![None; n];
    let mut rule_bounds: Vec<Option<[f32; 4]>> = vec![None; rules.len()];
    for i in 0..n {
        let Some(b) = bbox[i] else { continue };
        if let Some(ri) = rules.iter().position(|r| r.claims(b)) {
            element_rule[i] = Some(ri);
            rule_bounds[ri] = Some(match rule_bounds[ri] {
                None => b,
                Some(u) => [
                    u[0].min(b[0]),
                    u[1].min(b[1]),
                    u[2].max(b[2]),
                    u[3].max(b[3]),
                ],
            });
        }
    }
    // Each rule's placement: the anchor's surface position after the pull,
    // the offset and the nudge, and the whole-pixel scale.
    let places: Vec<Option<Place>> = rules
        .iter()
        .zip(&rule_bounds)
        .map(|(rule, bounds)| bounds.map(|u| Place::of(rule, u, frame)))
        .collect();
    for i in 0..n {
        let Some(ri) = element_rule[root(&mut parent, i)] else {
            continue;
        };
        let Some(p) = places[ri] else { continue };
        let (li, di, _) = items[i];
        let d = &mut layers[li][di];
        let x0 = p.map_x(d.dst.0, frame);
        let x1 = p.map_x(d.dst.0 + d.dst.2 as i32, frame);
        let y0 = p.map_y(d.dst.1, frame);
        let y1 = p.map_y(d.dst.1 + d.dst.3 as i32, frame);
        let keep =
            |a: i32, b: i32, was: u32| -> u32 { if was == 0 { 0 } else { (b - a).max(1) as u32 } };
        d.dst = (x0, y0, keep(x0, x1, d.dst.2), keep(y0, y1, d.dst.3));
    }
}

/// One rule's resolved placement.
#[derive(Debug, Clone, Copy)]
struct Place {
    /// The anchor's surface offset from the stage origin before and after.
    from: (i32, i32),
    to: (i32, i32),
    /// Surface pixels per stage pixel over the stage scale.
    k: f32,
}

impl Place {
    fn of(rule: &LayoutRule, content: [f32; 4], frame: &LayoutFrame) -> Self {
        let s = frame.scale as f32;
        let k = whole_step_scale(frame.scale, rule.scale) as f32 / s;
        let (ax, ay) = rule.anchor();
        let pull = rule.pull.clamp(0.0, 1.0) * frame.extra;
        let mut tx =
            ax + match rule.h {
                HAnchor::Left => -pull,
                HAnchor::Centre => 0.0,
                HAnchor::Right => pull,
            } + rule.offset[0] as f32;
        let mut ty = ay + rule.offset[1] as f32;
        // Keep the scaled content inside the frame.
        let [l, t, r, b] = frame.bounds;
        let nudge = |lo: f32, hi: f32, a: f32, at: f32, c0: f32, c1: f32| -> f32 {
            let (n0, n1) = (at + (c0 - a) * k, at + (c1 - a) * k);
            if n1 - n0 > hi - lo {
                at - (n0 + n1) / 2.0 + (lo + hi) / 2.0
            } else if n0 < lo {
                at + lo - n0
            } else if n1 > hi {
                at - (n1 - hi)
            } else {
                at
            }
        };
        tx = nudge(l, r, ax, tx, content[0], content[2]);
        ty = nudge(t, b, ay, ty, content[1], content[3]);
        Self {
            from: ((ax * s).round() as i32, (ay * s).round() as i32),
            to: ((tx * s).round() as i32, (ty * s).round() as i32),
            k,
        }
    }

    fn map_x(&self, x: i32, frame: &LayoutFrame) -> i32 {
        let rel = x - frame.origin.0 - self.from.0;
        frame.origin.0 + self.to.0 + (rel as f32 * self.k).round() as i32
    }

    fn map_y(&self, y: i32, frame: &LayoutFrame) -> i32 {
        let rel = y - frame.origin.1 - self.from.1;
        frame.origin.1 + self.to.1 + (rel as f32 * self.k).round() as i32
    }
}

/// What a [`ThumbRect`] of a preset's preview stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThumbPart {
    /// The 4:3 column's edges, for reference.
    Column,
    /// A battle roster panel.
    Panel,
    /// A framed dialogue window.
    Window,
    /// A line of text.
    Text,
}

impl ThumbPart {
    /// The ink both hosts' pickers draw the part in.
    pub fn ink(self) -> [f32; 4] {
        match self {
            Self::Column => [1.0, 1.0, 1.0, 0.22],
            Self::Window => [0.36, 0.31, 0.66, 1.0],
            Self::Panel => [0.27, 0.33, 0.78, 1.0],
            Self::Text => [0.88, 0.88, 0.96, 1.0],
        }
    }
}

/// The ground a preview's frame is filled with, under its parts.
pub const PREVIEW_GROUND: [f32; 4] = [0.10, 0.13, 0.20, 1.0];

/// One rect of a preset's schematic preview: `rect` is `[x, y, w, h]` as
/// fractions of a 16:9 frame.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ThumbRect {
    pub part: ThumbPart,
    pub rect: [f32; 4],
}

/// The preview's frame: 16:9 at stage scale 4, where *Wide Large*'s quarter
/// is a whole step.
const THUMB_SURFACE: (u32, u32) = (1708, 960);

/// A schematic preview of `preset` on a 16:9 frame, back to front: the 4:3
/// column's edges, a dialogue window with two lines of text at the top and
/// the three battle roster panels at the bottom, each placed by the
/// preset's own rules - so a preview cannot disagree with the layout. Both
/// hosts' pickers draw it.
pub fn preset_thumbnail(preset: UiLayoutPreset) -> Vec<ThumbRect> {
    let (sw, sh) = THUMB_SURFACE;
    let frame = LayoutFrame::new(sw, sh, sw);
    let (o, s) = (frame.origin, frame.scale as i32);
    let q = |x: i32, y: i32, w: i32, h: i32| TextDraw {
        dst: (o.0 + x * s, o.1 + y * s, (w * s) as u32, (h * s) as u32),
        src: (0, 0, 1, 1),
        color: [1.0; 4],
    };
    let mut window = vec![q(40, 8, 240, 44)];
    let mut window_text = vec![q(54, 18, 150, 7), q(54, 32, 190, 7)];
    let mut panels: Vec<TextDraw> = [7, 109, 211].iter().map(|&x| q(x, 164, 102, 48)).collect();
    let mut panel_text: Vec<TextDraw> = [7, 109, 211]
        .iter()
        .flat_map(|&x| {
            [
                q(x + 6, 170, 60, 7),
                q(x + 6, 184, 88, 7),
                q(x + 6, 198, 88, 7),
            ]
        })
        .collect();
    apply(
        preset,
        UiGroup::Dialogue,
        &frame,
        &mut [&mut window, &mut window_text],
    );
    apply(
        preset,
        UiGroup::Battle,
        &frame,
        &mut [&mut panels, &mut panel_text],
    );
    let norm = |d: &TextDraw| {
        [
            d.dst.0 as f32 / sw as f32,
            d.dst.1 as f32 / sh as f32,
            d.dst.2 as f32 / sw as f32,
            d.dst.3 as f32 / sh as f32,
        ]
    };
    let col_w = 1.0 / sw as f32 * s as f32;
    let mut out = vec![
        ThumbRect {
            part: ThumbPart::Column,
            rect: [o.0 as f32 / sw as f32, 0.0, col_w, 1.0],
        },
        ThumbRect {
            part: ThumbPart::Column,
            rect: [(o.0 + 320 * s) as f32 / sw as f32 - col_w, 0.0, col_w, 1.0],
        },
    ];
    let mut push = |part, list: &[TextDraw]| {
        out.extend(list.iter().map(|d| ThumbRect {
            part,
            rect: norm(d),
        }))
    };
    push(ThumbPart::Window, &window);
    push(ThumbPart::Text, &window_text);
    push(ThumbPart::Panel, &panels);
    push(ThumbPart::Text, &panel_text);
    out
}

/// The whole surface-pixel step nearest `scale x k`, or the stage scale when
/// the nearest step overshoots the asked scale by more than a tenth.
pub fn whole_step_scale(scale: u32, k: f32) -> u32 {
    let s = scale.max(1);
    if !(k.is_finite() && k > 0.0) || (k - 1.0).abs() < 1e-3 {
        return s;
    }
    let want = s as f32 * k;
    let near = want.round().max(1.0);
    let step = if near <= want * 1.1 && near >= want / 1.1 {
        near
    } else if k > 1.0 {
        want.floor()
    } else {
        want.ceil()
    };
    (step.max(1.0)) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dsts(d: &[TextDraw]) -> Vec<(i32, i32, u32, u32)> {
        d.iter().map(|d| d.dst).collect()
    }

    fn quad(x: i32, y: i32, w: u32, h: u32) -> TextDraw {
        TextDraw {
            dst: (x, y, w, h),
            src: (0, 0, 1, 1),
            color: [1.0; 4],
        }
    }

    /// Stage-pixel quad on a scale-`s` stage at `origin`.
    fn stage_quad(origin: (i32, i32), s: i32, x: i32, y: i32, w: i32, h: i32) -> TextDraw {
        quad(
            origin.0 + x * s,
            origin.1 + y * s,
            (w * s) as u32,
            (h * s) as u32,
        )
    }

    #[test]
    fn whole_steps() {
        assert_eq!(whole_step_scale(4, 1.25), 5);
        assert_eq!(whole_step_scale(3, 1.25), 4);
        assert_eq!(whole_step_scale(2, 1.25), 2);
        assert_eq!(whole_step_scale(1, 1.25), 1);
        assert_eq!(whole_step_scale(6, 1.25), 8);
        assert_eq!(whole_step_scale(5, 1.0), 5);
    }

    #[test]
    fn original_and_narrow_frames_change_nothing() {
        // 16:9 at stage scale 4: 1708 x 960.
        let frame = LayoutFrame::new(1708, 960, 1708);
        assert!(frame.is_wide());
        let o = frame.origin;
        let mut draws = vec![
            stage_quad(o, 4, 8, 8, 60, 20),
            stage_quad(o, 4, 7, 164, 102, 48),
        ];
        let before = draws.clone();
        apply(
            UiLayoutPreset::Original,
            UiGroup::Battle,
            &frame,
            &mut [&mut draws],
        );
        assert_eq!(dsts(&draws), dsts(&before));
        // A 4:3 surface: every preset is the original.
        let narrow = LayoutFrame::new(1280, 960, 1280);
        assert!(!narrow.is_wide());
        for p in UiLayoutPreset::ALL {
            let mut d = before.clone();
            apply(p, UiGroup::Battle, &narrow, &mut [&mut d]);
            assert_eq!(dsts(&d), dsts(&before), "{p:?} on 4:3");
        }
    }

    #[test]
    fn wide_moves_top_left_to_the_frame_edge_and_keeps_its_margin() {
        let frame = LayoutFrame::new(1708, 960, 1708);
        let o = frame.origin;
        let mut draws = vec![stage_quad(o, 4, 8, 8, 60, 20)];
        apply(
            UiLayoutPreset::Wide,
            UiGroup::Battle,
            &frame,
            &mut [&mut draws],
        );
        // The 8-pixel stage margin now measured from the surface's edge.
        assert_eq!(draws[0].dst, (8 * 4, 8 * 4, 60 * 4, 20 * 4));
    }

    #[test]
    fn abutting_panels_stay_three_elements_and_spread() {
        let frame = LayoutFrame::new(1708, 960, 1708);
        let o = frame.origin;
        let mut draws: Vec<TextDraw> = [7, 109, 211]
            .iter()
            .map(|&x| stage_quad(o, 4, x, 164, 102, 48))
            .collect();
        // A glyph over the left panel rides with it.
        draws.push(stage_quad(o, 4, 12, 168, 6, 8));
        apply(
            UiLayoutPreset::Wide,
            UiGroup::Battle,
            &frame,
            &mut [&mut draws],
        );
        let e = (frame.extra * 4.0).round() as i32;
        assert_eq!(draws[0].dst.0, o.0 + 7 * 4 - e);
        assert_eq!(draws[1].dst.0, o.0 + 109 * 4);
        assert_eq!(draws[2].dst.0, o.0 + 211 * 4 + e);
        assert_eq!(draws[3].dst.0 - draws[0].dst.0, 5 * 4);
    }

    #[test]
    fn large_scales_in_whole_pixels_and_keeps_elements_together() {
        let frame = LayoutFrame::new(1708, 960, 1708);
        let o = frame.origin;
        // A window (two abutting halves under a glyph that spans both).
        let mut sprites = vec![
            stage_quad(o, 4, 40, 10, 120, 50),
            stage_quad(o, 4, 160, 10, 120, 50),
        ];
        let mut texts = vec![stage_quad(o, 4, 150, 20, 20, 8)];
        apply(
            UiLayoutPreset::WideLarge,
            UiGroup::Dialogue,
            &frame,
            &mut [&mut sprites, &mut texts],
        );
        // Scale 5 about the top-centre: no gap between the halves.
        assert_eq!(sprites[0].dst.2, 600);
        assert_eq!(sprites[0].dst.0 + sprites[0].dst.2 as i32, sprites[1].dst.0);
        assert_eq!(sprites[0].dst.1, o.1 + 10 * 5);
        assert_eq!(texts[0].dst.2, 100);
    }

    #[test]
    fn touching_pieces_of_a_window_move_together() {
        let frame = LayoutFrame::new(1708, 960, 1708);
        let o = frame.origin;
        // One empty window's three abutting pieces in the top half, and a
        // second window a pixel below it in the bottom half.
        let mut draws = vec![
            stage_quad(o, 4, 2, 10, 8, 40),
            stage_quad(o, 4, 10, 10, 150, 40),
            stage_quad(o, 4, 160, 10, 8, 40),
            stage_quad(o, 4, 40, 160, 140, 60),
        ];
        apply(
            UiLayoutPreset::WideLarge,
            UiGroup::Dialogue,
            &frame,
            &mut [&mut draws],
        );
        // Scale 5 about the top-centre: the pieces still abut.
        assert_eq!(draws[0].dst.0 + draws[0].dst.2 as i32, draws[1].dst.0);
        assert_eq!(draws[1].dst.0 + draws[1].dst.2 as i32, draws[2].dst.0);
        assert_eq!(draws[0].dst.1, o.1 + 10 * 5);
        // The lower window grows up from the bottom edge.
        assert_eq!(draws[3].dst.1 + draws[3].dst.3 as i32, o.1 + 220 * 5 - 240);
    }

    #[test]
    fn backdrops_join_nothing_and_stay() {
        let frame = LayoutFrame::new(1708, 960, 1708);
        let o = frame.origin;
        let mut draws = vec![
            stage_quad(o, 4, 0, 0, 320, 240),
            stage_quad(o, 4, 8, 8, 60, 20),
        ];
        let back = draws[0];
        apply(
            UiLayoutPreset::Wide,
            UiGroup::Battle,
            &frame,
            &mut [&mut draws],
        );
        assert_eq!(draws[0].dst, back.dst);
        assert_ne!(draws[1].dst.0, o.0 + 32);
    }

    #[test]
    fn previews_follow_the_presets() {
        let panel_x = |p| {
            preset_thumbnail(p)
                .into_iter()
                .filter(|r| r.part == ThumbPart::Panel)
                .map(|r| r.rect[0])
                .collect::<Vec<_>>()
        };
        let window_w = |p| {
            preset_thumbnail(p)
                .into_iter()
                .find(|r| r.part == ThumbPart::Window)
                .map(|r| r.rect[2])
                .unwrap()
        };
        let (orig, wide) = (
            panel_x(UiLayoutPreset::Original),
            panel_x(UiLayoutPreset::Wide),
        );
        assert!(
            wide[0] < orig[0] && wide[2] > orig[2],
            "Wide spreads the panels"
        );
        assert_eq!(wide[1], orig[1]);
        assert_eq!(
            window_w(UiLayoutPreset::Wide),
            window_w(UiLayoutPreset::Original)
        );
        assert!(window_w(UiLayoutPreset::WideLarge) > window_w(UiLayoutPreset::Wide));
        for p in UiLayoutPreset::ALL {
            for r in preset_thumbnail(p) {
                let [x, y, w, h] = r.rect;
                assert!(
                    x >= 0.0 && y >= 0.0 && x + w <= 1.0001 && y + h <= 1.0001,
                    "{p:?} {r:?}"
                );
            }
        }
    }

    #[test]
    fn a_spec_round_trips_through_serde() {
        let spec = LayoutSpec::builtin(UiLayoutPreset::WideLarge).clone();
        let json = serde_json::to_string(&spec).unwrap();
        let back: LayoutSpec = serde_json::from_str(&json).unwrap();
        assert_eq!(back, spec);
        let partial: LayoutSpec =
            serde_json::from_str(r#"{"battle":{"rules":[{"name":"x","h":"left","scale":1.5}]}}"#)
                .unwrap();
        assert_eq!(partial.battle.rules[0].h, HAnchor::Left);
        assert_eq!(partial.battle.join, Join::Overlap);
        assert!(partial.menu.rules.is_empty());
    }
}
