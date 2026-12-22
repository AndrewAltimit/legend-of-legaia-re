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
//! per stage pixel where one lies close to the asked scale, so glyphs and
//! chrome stay pixel-crisp, and to the nearest half pixel otherwise: at stage
//! scale 4 an eighth larger is 4.5, at stage scale 8 it is exactly 9. Each
//! rule's elements are nudged back inside the frame, [`SAFE_MARGIN`] stage
//! pixels in from its edges, if the scale or the pull pushed them past.
//!
//! **Narrow frames.** On a frame that adds less than [`MIN_EXTRA`] stage
//! pixels each side (4:3, a window just wider) every preset is the original.

use crate::TextDraw;
use legaia_engine_camera::widescreen::UiLayoutPreset;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

pub mod audit;

/// The stage the builders lay out in.
const STAGE_W: f32 = 320.0;
const STAGE_H: f32 = 240.0;

/// Below this many extra stage pixels on each side of the 4:3 column a preset
/// draws the original layout: there is no room worth rearranging into.
pub const MIN_EXTRA: f32 = 16.0;

/// The share of the smaller of two overlapping quads their overlap must
/// cover for [`Join::Overlap`] to join them.
const OVERLAP_SHARE: f32 = 0.5;

/// The margin, in stage pixels, every placed element keeps from the frame's
/// edges: a preset never draws a window, a panel or a line of text where an
/// overscanning television or a rounded phone corner would cut it.
pub const SAFE_MARGIN: f32 = 4.0;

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
    /// The shop family: the gold shops, the prize exchange, the coin
    /// counter.
    Shop,
    /// The pause menu's Save and Load screen: the save select's composition
    /// (the title's Continue screen keeps the stage).
    Save,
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
    /// The pull while the frame has no room for the rule's scale (it then
    /// draws at the stage's): a scaled pair of columns parts to the edges
    /// so the larger windows clear each other, the unscaled pair need not.
    /// `None` keeps [`Self::pull`].
    pub pull_unscaled: Option<f32>,
    /// Stage-pixel offset after the pull.
    pub offset: [i32; 2],
    /// Move the rule's elements vertically so their edge on the anchor's
    /// side ([`VAnchor::Top`] / `Bottom`) stands this many stage pixels
    /// from the frame's edge (a message window taken to the top or bottom
    /// of the picture). `None` leaves the vertical place to the anchor.
    pub snap: Option<i32>,
    /// Scale about the anchor (resolved to whole surface pixels).
    pub scale: f32,
    /// The stage rect `[x, y, w, h]` the rule keeps inside the frame, in
    /// place of what its elements draw this frame: where they stand at
    /// rest. For a family whose windows slide in and out in pieces (the
    /// battle HUD's command chips, its item and magic windows), so a piece
    /// mid-slide never moves the rest of the rule. `None` keeps what is
    /// drawn.
    pub keep: Option<[i32; 4]>,
    /// Draw at the stage's scale where the kept box's rows at
    /// [`Self::scale`] do not fit the frame, instead of moving the rule's
    /// elements: for a composition with neighbours above or below it.
    pub fit: bool,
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
            pull_unscaled: None,
            offset: [0, 0],
            snap: None,
            scale: 1.0,
            keep: None,
            fit: false,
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

    fn pull(mut self, pull: f32) -> Self {
        self.pull = pull;
        self
    }

    fn snap(mut self, margin: i32) -> Self {
        self.snap = Some(margin);
        self
    }

    fn keep(mut self, rest: [i32; 4]) -> Self {
        self.keep = Some(rest);
        self
    }

    fn fit(mut self) -> Self {
        self.fit = true;
        self
    }

    fn pull_unscaled(mut self, pull: f32) -> Self {
        self.pull_unscaled = Some(pull);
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
    /// Quads that overlap over half of the smaller one: windows that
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
    /// Drop the group's scale, every rule at once, on a frame not tall
    /// enough for it (a stage-high menu screen on a surface no taller).
    /// Off for a group whose elements slide in from past the stage's edge
    /// (the battle HUD), which would drop it for its glides.
    pub fit_height: bool,
    /// Drop the group's scale, every rule at once, on a frame the stage's
    /// whole width does not fit at it (an upright picture). For a group whose
    /// windows reach the stage's sides: the battle HUD's bar and trail are cut
    /// at the picture's edge otherwise, and windows held inside it one by one
    /// (the roster panels, the pause menu's columns) stand over each other.
    pub fit_width: bool,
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
    pub shop: GroupRules,
    pub save: GroupRules,
}

impl LayoutSpec {
    /// The rules for `group`.
    pub fn group(&self, group: UiGroup) -> &GroupRules {
        match group {
            UiGroup::Battle => &self.battle,
            UiGroup::FieldHud => &self.field_hud,
            UiGroup::Dialogue => &self.dialogue,
            UiGroup::Menu => &self.menu,
            UiGroup::Shop => &self.shop,
            UiGroup::Save => &self.save,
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

/// How much larger *Wide Large* draws the HUD, dialogue and battle windows:
/// an eighth, a middle ground between *Wide*'s stage size and a quarter
/// larger, which ran the larger windows into each other and off a 720-line
/// screen.
pub const LARGE_SCALE: f32 = 1.125;

/// The margin, in stage pixels, between a message window and the frame's
/// top or bottom edge once its rule snaps it there.
const DIALOGUE_MARGIN: i32 = 6;

/// The pause menu's Save / Load screen with a slot open on a card, stage
/// `[x, y, w, h]`: the tab and location bar on row 4, the card's block grid,
/// the notice and the slot panel down to row 216 (measured off a 4x Original
/// capture of `play-window`). The save group keeps this whole screen inside
/// the frame from its first frame on.
const SAVE_SCREEN_REST: [i32; 4] = [6, 4, 302, 212];

/// How tall the pause menu's and the shops' full screens stand, stage rows:
/// the Items, Magic, Equip and Status pages, tab and windows (measured off a
/// 720-line capture of `play-window`). The room test of their scale counts
/// at least this much, so every screen of the menu takes the same one. The
/// root command list is ten rows shorter: measured as drawn it took the
/// larger scale on a 720- or 1440-line surface and the page it opened did
/// not, and a save with casino coins, whose purse has one row more, shrank
/// the root itself.
const MENU_SCREEN_ROWS: f32 = 202.0;

/// The narrowest pause-menu window (frame, stage pixels) the layout keeps
/// centred as a window spanning most of the stage: the Options list (272)
/// and the Equip page's main window (308) are, the Status page's main
/// window (234) is not.
const WIDE_WINDOW_MIN_W: i32 = 250;

/// The narrowest battle element (stage pixels) the battle HUD's `banner`
/// rule claims: the message banner's frame is 296 wide (its fixed 280
/// content box), wider than any run of the breadcrumb trail.
const BANNER_MIN_W: i32 = 280;

/// How far the pause menu's columns part, as a fraction of the extra width
/// on each side.
const MENU_PULL: f32 = 0.45;

/// The arts list's offset under the battle HUD's scale `k`: its left edge
/// where the centre's rule takes the command bar's, its rows centred between
/// the breadcrumb trail's foot (row 28, scaled from the top) and the bar's
/// top (row 188, scaled about the middle).
fn arts_list_offset(k: f32) -> [i32; 2] {
    let [x, y, _, h] = crate::arts_input::LIST_FRAME.map(|v| v as f32);
    let (cx, cy) = (STAGE_W / 2.0, STAGE_H / 2.0);
    let (top, bottom) = (y * k, cy + (y + h - cy) * k);
    [
        ((cx + (x - cx) * k) - x).round() as i32,
        ((top + bottom - h) / 2.0 - y).round() as i32,
    ]
}

/// What the item window under a prompt keeps inside the frame at scale `k`:
/// its seat, from the stage's top edge where the prompt above it is scaled.
fn prompted_items_rest(k: f32) -> [i32; 4] {
    let [x, y, w, h] = crate::battle_item_ui::PROMPTED_ITEM_SCREEN;
    if k > 1.0 {
        [x, 0, w, y + h]
    } else {
        [x, y, w, h]
    }
}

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
        fit_height: false,
        fit_width: true,
        rules: vec![
            // The message banner (a Seru absorbed, a magic level up): one
            // frame across the top row, named by the HUD builder
            // (`battle_hud_chrome::message_banner_glide`) and held whole
            // about the stage's top centre. Nothing else on the top row is
            // that wide or tall: left to the rules below, its left half rode
            // the trail to the frame's left edge and its right half the
            // target plaque to the right.
            // A window named as spanning the stage's top row
            // ([`Glide::spanning`]): the sparring tutorial's prompts and
            // Koru's strip, on the trail's seat as in retail. Against the
            // frame's top margin and to its left, since at a scale the item
            // window beside it comes up by more rows than it stands clear of
            // the prompt in retail.
            LayoutRule::named("prompt", [-FAR, -FAR, 2 * FAR, FAR + 30], Left, Top, k)
                .min(STAGE_W as i32, 24)
                .snap(SAFE_MARGIN as i32),
            LayoutRule::named("banner", [-FAR, -FAR, 2 * FAR, FAR + 30], Centre, Top, k)
                .min(BANNER_MIN_W, 24)
                .keep([8, 4, 296, 28]),
            // The magic window (`battle_item_ui::window_glides`): the
            // `Lv` / `MP` tabs, the list under them and the description
            // beside it, one composition down to the panels. Left to the
            // rules below, the list grew up from the middle row into the
            // tabs, which stood on the top row and covered its page count.
            // A 720-line frame has no row to spare above the tabs, so there
            // it keeps the stage's scale.
            // The item window under a sparring prompt, whose foot stands two
            // rows over its page count. At a scale the window grows up from
            // the middle row and the prompt down from the top edge, so it
            // keeps the stage's scale in a frame with no row to spare and
            // stands as far under the frame's edge as the prompt does; the
            // panels under it have grown down by more than that.
            LayoutRule::named("prompted-items", [140, 60, 40, 60], Centre, Middle, k)
                .min(300, 158)
                .keep(prompted_items_rest(k))
                .fit(),
            LayoutRule::named("spell-window", [140, 60, 40, 60], Centre, Middle, k)
                .min(300, 150)
                .keep(crate::battle_item_ui::SPELL_SCREEN)
                .fit(),
            // The arts list, which fills the rows between the breadcrumb
            // trail and the command bar: it keeps the stage's scale and
            // stands in the middle of the rows the two leave it, on the
            // command bar's left edge. Scaled with the centre it stood over
            // the trail, whose words ran through its first row.
            LayoutRule {
                offset: arts_list_offset(k),
                ..LayoutRule::named("arts-list", [60, 90, 50, 40], Centre, Middle, 1.0)
                    .min(150, 150)
                    .keep(crate::arts_input::LIST_FRAME)
            },
            // The top row: the breadcrumb trail and the acting member's plaque
            // on the left, the target plaque (right-aligned to 312) on the
            // right.
            LayoutRule::named("top-left", [-FAR, -FAR, FAR + 200, FAR + 30], Left, Top, k)
                .keep([8, 8, 192, 22]),
            LayoutRule::named("top-right", [200, -FAR, FAR, FAR + 30], Right, Top, k)
                .keep([200, 8, 112, 22]),
            // The outer roster panels (102x48 each) to the frame's sides,
            // growing from the stage's middle row like everything below, so
            // they stay level with the middle panel.
            LayoutRule::named("panel-left", [-FAR, 140, FAR + 140, FAR], Left, Middle, k)
                .min(90, 40)
                .keep([7, 164, 102, 48]),
            LayoutRule::named("panel-right", [180, 140, FAR, FAR], Right, Middle, k)
                .min(90, 40)
                .keep([211, 164, 102, 48]),
            // Everything else - the middle panel, the active-member bar and
            // its AP plate, the command ring and round prompt, the item and
            // magic windows over the panels, the intro names, the enemy
            // target strip - scales about the stage centre as one
            // composition, so windows that abut in retail still abut.
            //
            // Each rule keeps its rest box inside the frame (the panels at
            // y 164, the centre's windows between the plaque row and the
            // panels' foot), not what it draws: the chips, the panels and
            // the item and magic windows slide in and out in pieces, and a
            // piece mid-slide must not move the rest.
            LayoutRule::named("centre", [-FAR, -FAR, 2 * FAR, 2 * FAR], Centre, Middle, k)
                .keep([8, 24, 304, 188]),
        ],
    };
    let field_hud = GroupRules {
        join: Join::Touch,
        fit_height: false,
        fit_width: false,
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
        fit_height: false,
        fit_width: false,
        rules: vec![
            // Windows in the top half grow down from the top edge, windows in
            // the bottom half up from the bottom, so a box and its choice window
            // keep their spacing.
            // Both presets also take the windows out to the frame's edge,
            // a margin from it, clearing the middle of the picture.
            LayoutRule::named("upper", [-FAR, -FAR, 2 * FAR, FAR + 120], Centre, Top, k)
                .snap(DIALOGUE_MARGIN),
            LayoutRule::named("lower", [-FAR, 120, 2 * FAR, FAR], Centre, Bottom, k)
                .snap(DIALOGUE_MARGIN),
        ],
    };
    // The pause menu, placed by window (`apply_windows`, the open windows
    // off the menu window table): its screens are two columns - the command
    // list, tabs and small panels on the left, the lists and the status page
    // on the right - that part toward the frame's edges with a gap between
    // them. A window spanning most of the stage (the Equip page's main
    // window, the options list) keeps the centre. *Wide Large* draws them an
    // eighth larger, parted fully to the edges, where the surface is tall
    // enough for a stage-high screen at that scale inside the safe margin,
    // and at the stage's scale otherwise.
    let (menu_pull, menu_scale) = if k > 1.0 { (1.0, k) } else { (MENU_PULL, 1.0) };
    let menu = GroupRules {
        join: Join::Touch,
        fit_height: true,
        fit_width: true,
        rules: vec![
            // Claimed by a centre near the stage's: a widened list window
            // (`MenuRects::with_list_columns`) is as wide but stands in the
            // right column. Wider than the Status page's main window (a
            // 234-pixel frame, centre 199), which is the right column's:
            // claimed here it stayed centred while the left column parted
            // to the frame's edge, a gap as wide as the frame's extra width
            // between them on 21:9.
            LayoutRule::named(
                "wide-window",
                [100, -FAR, 120, 2 * FAR],
                Centre,
                Middle,
                menu_scale,
            )
            .min(WIDE_WINDOW_MIN_W, 0),
            LayoutRule::named(
                "left-column",
                [-FAR, -FAR, FAR + 160, 2 * FAR],
                Left,
                Middle,
                menu_scale,
            )
            .pull(menu_pull)
            .pull_unscaled(MENU_PULL),
            LayoutRule::named(
                "right-column",
                [160, -FAR, FAR, 2 * FAR],
                Right,
                Middle,
                menu_scale,
            )
            .pull(menu_pull)
            .pull_unscaled(MENU_PULL),
        ],
    };
    // The shops are the pause menu's two columns again (the vendor plate
    // and the party or command window on the left, the purse, the list and
    // the item panel on the right), placed by window like it.
    let shop = GroupRules {
        join: Join::Touch,
        rules: menu.rules.clone(),
        fit_height: true,
        fit_width: true,
    };
    // The save screen is one composition - the slot pills, the hand, the
    // card's block grid and the slot panel point at each other across the
    // stage - so it is not parted: Wide leaves it as it is, and Wide Large
    // scales it whole about the stage centre where the surface is tall
    // enough for it. Tall enough for the whole screen, not for what it draws
    // this frame: the screen grows as a slot opens (the card's block grid,
    // the notice and the slot panel slide in under the pills), and measured
    // as drawn it took the larger scale while short and dropped it, a jump
    // of the whole screen, the frame the panel came in.
    let save = GroupRules {
        join: Join::Touch,
        fit_height: true,
        fit_width: true,
        rules: vec![
            LayoutRule::named(
                "composition",
                [-FAR, -FAR, 2 * FAR, 2 * FAR],
                Centre,
                Middle,
                menu_scale,
            )
            .keep(SAVE_SCREEN_REST),
        ],
    };
    LayoutSpec {
        battle,
        field_hud,
        dialogue,
        menu,
        shop,
        save,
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
    /// The surface runs on past the view's sides (an aspect narrower than
    /// the window): what stands past the picture there would show in a bar.
    bars: bool,
}

impl LayoutFrame {
    /// The room past each side of the stage in whole stage pixels, as a
    /// screen sliding in across it needs it.
    pub fn side_room(&self) -> i32 {
        self.extra.ceil() as i32
    }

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
            bars: surface_w > view_w,
        }
    }

    /// The picture's left and right edges in surface pixels, rounded out.
    fn picture_columns(&self) -> (i32, i32) {
        let s = self.scale as f32;
        (
            self.origin.0 + (self.bounds[0] * s).floor() as i32,
            self.origin.0 + (self.bounds[2] * s).ceil() as i32,
        )
    }

    /// [`Self::bounds`] taken [`SAFE_MARGIN`] in from each edge: where a
    /// rule keeps its elements.
    fn safe_bounds(&self) -> [f32; 4] {
        let [l, t, r, b] = self.bounds;
        [
            l + SAFE_MARGIN,
            t + SAFE_MARGIN,
            r - SAFE_MARGIN,
            b - SAFE_MARGIN,
        ]
    }

    /// Whether the frame has room to rearrange into ([`MIN_EXTRA`]).
    pub fn is_wide(&self) -> bool {
        self.extra >= MIN_EXTRA
    }
}

/// [`LayoutFrame::side_room`] for a surface the layout does not place, from
/// the view's widening over 4:3; `0` under Original.
pub fn side_room(preset: UiLayoutPreset, widen: f32) -> i32 {
    if preset == UiLayoutPreset::Original {
        return 0;
    }
    (STAGE_W / 2.0 * (widen - 1.0).max(0.0)).ceil() as i32
}

/// A modder's layout file: replacement rules for the revamped presets,
/// written as TOML (`ui_layout.toml`) in the [`LayoutSpec`] shape. Each
/// preset's table may name any of the groups; a group it names replaces
/// that group's shipped rules whole, a group it leaves out keeps them.
/// Original has no entry: it is the retail layout and stays one.
///
/// ```toml
/// [wide.battle]
/// join = "overlap"
/// [[wide.battle.rules]]
/// name = "everything-left"
/// h = "left"
/// v = "middle"
/// scale = 1.0
/// ```
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LayoutFile {
    pub wide: SpecPatch,
    #[serde(alias = "wide-large")]
    pub wide_large: SpecPatch,
}

/// One preset's replacement groups in a [`LayoutFile`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SpecPatch {
    pub battle: Option<GroupRules>,
    pub field_hud: Option<GroupRules>,
    pub dialogue: Option<GroupRules>,
    pub menu: Option<GroupRules>,
    pub shop: Option<GroupRules>,
    pub save: Option<GroupRules>,
}

impl SpecPatch {
    fn over(&self, base: &LayoutSpec) -> LayoutSpec {
        let pick = |p: &Option<GroupRules>, b: &GroupRules| p.clone().unwrap_or_else(|| b.clone());
        LayoutSpec {
            battle: pick(&self.battle, &base.battle),
            field_hud: pick(&self.field_hud, &base.field_hud),
            dialogue: pick(&self.dialogue, &base.dialogue),
            menu: pick(&self.menu, &base.menu),
            shop: pick(&self.shop, &base.shop),
            save: pick(&self.save, &base.save),
        }
    }
}

impl LayoutFile {
    /// The pack asset an expansion pack carries its layout in
    /// (`assets/ui_layout.toml`).
    pub const PACK_ASSET: &'static str = "ui_layout.toml";

    /// Parse a layout file's TOML.
    pub fn from_toml(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }

    /// The keys inside a group or a rule that [`Self::from_toml`] reads
    /// past without a word (`scal = 1.25`), each as `field: message`, for a
    /// host to log beside a file that loads. The pack validator reports the
    /// same list (`legaia_expansion_format::ui_layout_keys`).
    pub fn ignored_keys(text: &str) -> Vec<String> {
        legaia_expansion_format::ui_layout_keys::layout_key_issues(text)
            .into_iter()
            .filter(|i| !i.refuses_file)
            .map(|i| format!("{}: {}", i.field, i.message))
            .collect()
    }
}

/// The revamped presets' specs after the installed layout files.
#[derive(Debug, Clone)]
struct LayoutSet {
    wide: LayoutSpec,
    wide_large: LayoutSpec,
}

/// The installed layout files: the session's (`--ui-layout-file`, the
/// page's) and the active expansion pack's, keyed by the pack's identity.
#[derive(Default)]
struct Installed {
    file: Option<LayoutFile>,
    pack: Option<(usize, LayoutFile)>,
    pack_key: usize,
    effective: Option<std::sync::Arc<LayoutSet>>,
}

fn installed() -> &'static std::sync::RwLock<Installed> {
    static I: OnceLock<std::sync::RwLock<Installed>> = OnceLock::new();
    I.get_or_init(Default::default)
}

impl Installed {
    fn rebuild(&mut self) {
        let files: Vec<&LayoutFile> = self
            .file
            .iter()
            .chain(self.pack.as_ref().map(|(_, f)| f))
            .collect();
        self.effective = (!files.is_empty()).then(|| {
            let mut set = LayoutSet {
                wide: LayoutSpec::builtin(UiLayoutPreset::Wide).clone(),
                wide_large: LayoutSpec::builtin(UiLayoutPreset::WideLarge).clone(),
            };
            for f in files {
                set.wide = f.wide.over(&set.wide);
                set.wide_large = f.wide_large.over(&set.wide_large);
            }
            std::sync::Arc::new(set)
        });
    }
}

/// Install (or with `None` lift) the session's layout file. The pack's, when
/// one is active, is laid over it.
pub fn install_layout_file(file: Option<LayoutFile>) {
    if let Ok(mut i) = installed().write() {
        i.file = file;
        i.rebuild();
    }
}

/// Keep the active expansion pack's layout installed: `key` names the pack
/// (`0` for none; a host passes its `Arc`'s address) and `asset` its
/// [`LayoutFile::PACK_ASSET`] bytes. A no-op while the key is unchanged, so
/// a host may call it every frame. A file that does not parse is reported
/// once and ignored.
pub fn sync_pack_layout(key: usize, asset: Option<&[u8]>) {
    if installed()
        .read()
        .map(|i| i.pack_key == key)
        .unwrap_or(true)
    {
        return;
    }
    let pack = asset.and_then(|b| {
        let text = String::from_utf8_lossy(b);
        match LayoutFile::from_toml(&text) {
            Ok(f) => {
                for w in LayoutFile::ignored_keys(&text) {
                    log::warn!("expansion pack {}: {w}", LayoutFile::PACK_ASSET);
                }
                Some((key, f))
            }
            Err(e) => {
                log::warn!("expansion pack {}: {e}", LayoutFile::PACK_ASSET);
                None
            }
        }
    });
    if let Ok(mut i) = installed().write() {
        i.pack_key = key;
        i.pack = pack;
        i.rebuild();
    }
}

fn with_spec<R>(preset: UiLayoutPreset, f: impl FnOnce(&LayoutSpec) -> R) -> R {
    let custom = installed().read().ok().and_then(|i| i.effective.clone());
    match (custom, preset) {
        (Some(set), UiLayoutPreset::Wide) => f(&set.wide),
        (Some(set), UiLayoutPreset::WideLarge) => f(&set.wide_large),
        _ => f(LayoutSpec::builtin(preset)),
    }
}

/// Place the draws of `layers` (one surface's lists of `group`, back to
/// front, already in surface pixels) by `preset`'s rules (the shipped
/// rules under any installed layout file). A no-op for
/// [`UiLayoutPreset::Original`] and on a frame that is not wide.
pub fn apply(
    preset: UiLayoutPreset,
    group: UiGroup,
    frame: &LayoutFrame,
    layers: &mut [&mut [TextDraw]],
) {
    apply_glides(preset, group, frame, layers, &[]);
}

/// One piece of a surface a host names for [`apply_glides`]: an element on
/// a glide between two seats, as stage rects `[x, y, w, h]` (where it is
/// drawn this frame, where the glide raised it and where it lands).
///
/// A glide that runs between two rules' regions (a battle command's chip
/// flying from the ring up onto the breadcrumb trail) would be placed by
/// one rule and then the other, jumping between them where it crosses. Its
/// draws are placed by both instead, blended by how far along the glide it
/// is: from where its starting rule puts it to where its landing rule does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Glide {
    pub drawn: [i32; 4],
    pub from: [i32; 4],
    pub to: [i32; 4],
    /// The piece's own draws. No other draw is on the glide, whatever
    /// crosses its rect, and no other glide takes these. Empty: each draw
    /// whose centre is in `drawn`.
    pub members: Vec<GlideQuad>,
    /// The piece's slide from or to a seat past the stage's side, if it is
    /// on one.
    pub side: Option<SideSlide>,
}

/// How far short of the stage's edge a seat may stand and still be its
/// off-stage seat (a build whose words are wider than the disc's plates).
const SIDE_SEAT_SLACK: i32 = 16;

/// A piece on a slide between its rest seat and a seat past the stage's left
/// or right edge, in stage pixels.
///
/// Retail's seats stand just past the 320-pixel stage, which in a widened
/// picture is inside it: a command chip raised at `x = 328` popped up a
/// hand's width from the edge and slid in from there, and one leaving
/// vanished in the same place. Every such seat stands past the **picture's**
/// edge instead. The way between the two seats is stretched evenly, so the
/// slide runs the same passes, keeps one speed and lands where it did, and
/// what is off the stage is off the picture on the same pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SideSlide {
    /// The columns `[left, right]` at rest of everything sliding as one: a
    /// commit-log row's plates share one, so the row stays whole.
    rest: [i32; 2],
    /// Where it stands this pass, off its rest seat.
    dx: i32,
    /// How far off rest it is wholly off the stage, at most its far seat's
    /// distance; negative to the left.
    reach: i32,
}

impl SideSlide {
    /// The slide of a piece resting on columns `rest`, `dx` off its seat this
    /// pass, its other seat `off` away. `None` where that seat is on the
    /// stage, or the piece is at rest.
    pub fn new(rest: [i32; 2], dx: i32, off: i32) -> Option<Self> {
        let stage_w = STAGE_W as i32;
        let (out, reach) = if off > 0 {
            (
                rest[0] + off >= stage_w - SIDE_SEAT_SLACK,
                (stage_w - rest[0]).min(off),
            )
        } else {
            (rest[1] + off <= SIDE_SEAT_SLACK, (-rest[1]).max(off))
        };
        (out && reach != 0 && dx.signum() == off.signum() && dx != 0).then_some(Self {
            rest,
            dx,
            reach,
        })
    }

    /// The slide of a piece that only ever leaves its rest seat for a park
    /// past the side it is moving to (a menu window).
    pub fn parked(rest: [i32; 2], dx: i32) -> Option<Self> {
        let off = if dx > 0 {
            STAGE_W as i32 - rest[0]
        } else {
            -rest[1]
        };
        Self::new(rest, dx, off)
    }

    /// The share of the stretch the piece carries this pass: `0` at rest,
    /// `1` once it is off the stage.
    fn share(&self) -> f32 {
        (self.dx as f32 / self.reach as f32).clamp(0.0, 1.0)
    }

    /// How much further out than its stage place the piece stands this pass,
    /// in pixels of a surface whose picture spans `picture` and that puts a
    /// stage column at `map`.
    fn push(&self, picture: (i32, i32), map: impl Fn(i32) -> i32) -> i32 {
        let full = if self.reach > 0 {
            (picture.1 - map(self.rest[0] + self.reach)).max(0)
        } else {
            (picture.0 - map(self.rest[1] + self.reach)).min(0)
        };
        // Outward, so a piece whose whole share is due is never a pixel in.
        (full as f32 * self.share()).round() as i32
    }

    /// The slide's `dx` for a surface the layout does not place (the hit
    /// counter, drawn with the battle's effects), whose picture shows `side`
    /// stage pixels past each side of the stage.
    pub fn widened_dx(&self, side: i32) -> i32 {
        self.dx + self.push((-side, STAGE_W as i32 + side), |x| x)
    }
}

/// Where a minigame's title banner stands on a picture that shows `side`
/// stage pixels past each side of the stage, its retail place being `x` and
/// its landing seat `rest` (stage pixels, the banner's centre).
///
/// Retail starts these with the banner's centre on the stage's edge or just
/// past it, so part of the art is in view on the first pass. The same part
/// shows at the picture's edge, and the way between is stretched evenly
/// ([`SideSlide`] over the centre column): the passes and the landing seat
/// are retail's, and a banner past the edge runs on at retail's own rate.
pub fn banner_slide_x(rest: i32, x: i32, side: i32) -> i32 {
    SideSlide::parked([rest, rest], x - rest).map_or(x, |s| rest + s.widened_dx(side))
}

/// A draw by its destination and source rects, as [`Glide::members`] holds
/// it.
pub type GlideQuad = ((i32, i32, u32, u32), (u32, u32, u32, u32));

/// `draws` as [`Glide::members`].
pub fn glide_members<'a>(draws: impl IntoIterator<Item = &'a TextDraw>) -> Vec<GlideQuad> {
    draws.into_iter().map(|d| (d.dst, d.src)).collect()
}

/// The members of `draws` (surface pixels, the stage at `origin` by
/// `scale`) whose centre lies in the stage rect `rect` `[x, y, w, h]`.
pub fn draws_in(
    draws: &[TextDraw],
    rect: [i32; 4],
    origin: (i32, i32),
    scale: u32,
) -> Vec<GlideQuad> {
    // Doubled, so a centre stays whole.
    let s = scale.max(1) as i32;
    let [x, y, w, h] = rect;
    let (x0, y0) = (2 * (origin.0 + x * s), 2 * (origin.1 + y * s));
    let (x1, y1) = (x0 + 2 * w * s, y0 + 2 * h * s);
    glide_members(draws.iter().filter(|d| {
        let cx = 2 * d.dst.0 + d.dst.2 as i32;
        let cy = 2 * d.dst.1 + d.dst.3 as i32;
        (x0..x1).contains(&cx) && (y0..y1).contains(&cy)
    }))
}

impl Glide {
    /// A piece that stays with the rule claiming `seat` while it slides: its
    /// own draws, placed apart from whatever they cross.
    pub fn held(seat: [i32; 4], members: Vec<GlideQuad>) -> Self {
        Self {
            drawn: seat,
            from: seat,
            to: seat,
            members,
            side: None,
        }
    }

    /// This glide for the draws of `text` and `sprites`.
    pub(crate) fn of(self, text: &[TextDraw], sprites: &[TextDraw]) -> Self {
        Self {
            members: glide_members(text.iter().chain(sprites)),
            ..self
        }
    }

    /// A framed window that stands still at stage rows `y..y + h`, held whole
    /// whatever its width: the rule its rows fall under claims it as a window
    /// spanning the stage.
    ///
    /// For a window sized to its text (the sparring prompts, Koru's strip).
    /// Its frame's runs and its glyphs abut rather than overlap, so joined
    /// from the draws a wide one falls apart at the glyph gaps and the top
    /// row's left and right rules take the parts to the frame's two sides;
    /// claimed by its own box, a short prompt would stand at one side and a
    /// longer one at the other.
    pub fn spanning(y: i32, h: i32, members: Vec<GlideQuad>) -> Self {
        Self::held([0, y, STAGE_W as i32, h], members)
    }

    /// [`Self::held`] for a piece on a [`SideSlide`]; `seat` is where it
    /// rests.
    pub fn sliding(seat: [i32; 4], members: Vec<GlideQuad>, side: Option<SideSlide>) -> Self {
        Self {
            side,
            ..Self::held(seat, members)
        }
    }

    /// How far along the glide `drawn` is, `0` at `from` and `1` at `to`.
    fn progress(&self) -> f32 {
        let (dx, dy) = (
            (self.to[0] - self.from[0]) as f32,
            (self.to[1] - self.from[1]) as f32,
        );
        let len = dx * dx + dy * dy;
        if len == 0.0 {
            return 1.0;
        }
        let (px, py) = (
            (self.drawn[0] - self.from[0]) as f32,
            (self.drawn[1] - self.from[1]) as f32,
        );
        ((px * dx + py * dy) / len).clamp(0.0, 1.0)
    }
}

/// [`apply`] with the draws on a [`Glide`] named: its members (or each draw
/// whose centre is in its `drawn` rect) are placed along that glide, apart
/// from the elements around it.
pub fn apply_glides(
    preset: UiLayoutPreset,
    group: UiGroup,
    frame: &LayoutFrame,
    layers: &mut [&mut [TextDraw]],
    glides: &[Glide],
) {
    if preset == UiLayoutPreset::Original {
        return;
    }
    audit::observe(group, frame, layers, glides, &[], |layers| {
        with_spec(preset, |spec| {
            apply_glides_spec(spec, group, frame, layers, glides)
        })
    });
}

/// Union-find root with path halving.
fn root(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// Every draw's stage rect `[x0, y0, x1, y1]` by `(layer, index)`, leaving
/// out backdrop-sized quads and empty ones.
fn stage_items(frame: &LayoutFrame, layers: &[&mut [TextDraw]]) -> Vec<(usize, usize, [f32; 4])> {
    let views: Vec<&[TextDraw]> = layers.iter().map(|l| &**l).collect();
    stage_items_of(frame, &views)
}

/// [`stage_items`] over shared lists.
fn stage_items_of(frame: &LayoutFrame, layers: &[&[TextDraw]]) -> Vec<(usize, usize, [f32; 4])> {
    let s = frame.scale as f32;
    let (ox, oy) = (frame.origin.0 as f32, frame.origin.1 as f32);
    let mut items = Vec::new();
    for (li, layer) in layers.iter().enumerate() {
        for (di, d) in layer.iter().enumerate() {
            // A quad clipped away (`pause_menu::clip_to_stage`) draws
            // nothing: where it would stand must not move what does.
            if d.dst.2 == 0 || d.dst.3 == 0 {
                continue;
            }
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
    items
}

fn union(a: Option<[f32; 4]>, b: [f32; 4]) -> [f32; 4] {
    match a {
        None => b,
        Some(u) => [
            u[0].min(b[0]),
            u[1].min(b[1]),
            u[2].max(b[2]),
            u[3].max(b[3]),
        ],
    }
}

/// [`apply`] with an explicit spec.
pub fn apply_spec(
    spec: &LayoutSpec,
    group: UiGroup,
    frame: &LayoutFrame,
    layers: &mut [&mut [TextDraw]],
) {
    apply_glides_spec(spec, group, frame, layers, &[]);
}

/// `rules` on `frame`: without their scale, and with the pull each asks for
/// then, where a [`GroupRules::fit_width`] group's stage does not fit the
/// picture's width at it.
fn fitted<'a>(
    rules: &'a [LayoutRule],
    fit_width: bool,
    frame: &LayoutFrame,
) -> std::borrow::Cow<'a, [LayoutRule]> {
    let width = frame.bounds[2] - frame.bounds[0];
    let too_wide =
        |r: &LayoutRule| STAGE_W * step_scale(frame.scale, r.scale) / frame.scale as f32 > width;
    if !fit_width || !rules.iter().any(too_wide) {
        return rules.into();
    }
    rules
        .iter()
        .map(|r| LayoutRule {
            scale: r.scale.min(1.0),
            pull: r.pull_unscaled.unwrap_or(r.pull),
            ..r.clone()
        })
        .collect()
}

/// [`apply_glides`] with an explicit spec.
pub fn apply_glides_spec(
    spec: &LayoutSpec,
    group: UiGroup,
    frame: &LayoutFrame,
    layers: &mut [&mut [TextDraw]],
    glides: &[Glide],
) {
    let GroupRules {
        join,
        rules,
        fit_height,
        fit_width,
    } = spec.group(group);
    let touch = *join == Join::Touch;
    if rules.is_empty() || !frame.is_wide() {
        return;
    }
    let rules = &*fitted(rules, *fit_width, frame);
    let items = stage_items(frame, layers);
    if items.is_empty() {
        return;
    }
    // A draw on a glide is placed along it, never joined: it would take
    // whatever it flies over with it.
    let mut member_of: std::collections::HashMap<GlideQuad, usize> = Default::default();
    for (i, g) in glides.iter().enumerate() {
        for &q in &g.members {
            member_of.entry(q).or_insert(i);
        }
    }
    let glide_of: Vec<Option<usize>> = items
        .iter()
        .map(|it| {
            let d = &layers[it.0][it.1];
            if let Some(&g) = member_of.get(&(d.dst, d.src)) {
                return Some(g);
            }
            let (cx, cy) = ((it.2[0] + it.2[2]) / 2.0, (it.2[1] + it.2[3]) / 2.0);
            glides.iter().position(|g| {
                let [x, y, w, h] = g.drawn.map(|v| v as f32);
                g.members.is_empty() && cx >= x && cx < x + w && cy >= y && cy < y + h
            })
        })
        .collect();
    // Join overlapping rects into elements: a sweep over x.
    let n = items.len();
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| items[a].2[0].total_cmp(&items[b].2[0]));
    let mut parent: Vec<usize> = (0..n).collect();
    for (oi, &a) in order.iter().enumerate() {
        if glide_of[a].is_some() {
            continue;
        }
        let ra = items[a].2;
        for &b in &order[oi + 1..] {
            let rb = items[b].2;
            if rb[0] > ra[2] || (!touch && rb[0] >= ra[2]) {
                break;
            }
            if glide_of[b].is_some() {
                continue;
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
    // Elements are the union-find roots; each claims by its own bounds.
    let mut bbox: Vec<Option<[f32; 4]>> = vec![None; n];
    for (i, item) in items.iter().enumerate() {
        let r = root(&mut parent, i);
        bbox[r] = Some(union(bbox[r], item.2));
    }
    let mut bbox: Vec<Option<[f32; 4]>> = bbox;
    for (i, g) in glide_of.iter().enumerate() {
        if g.is_some() {
            bbox[i] = None;
        }
    }
    let elem_of: Vec<Option<usize>> = (0..n)
        .map(|i| glide_of[i].is_none().then(|| root(&mut parent, i)))
        .collect();
    let sides: Vec<Option<SideSlide>> = glide_of
        .iter()
        .map(|g| g.and_then(|g| glides[g].side))
        .collect();
    // A composition group (the save screen) keeps its height inside the
    // frame as the window-placed groups do: placed by the joined path's
    // own nudge, a screen taller than the frame at the larger scale took it
    // anyway and was centred off both edges.
    place(
        rules,
        *fit_height,
        true,
        frame,
        layers,
        &items,
        &elem_of,
        &bbox,
        &bbox,
        (glides, &glide_of),
        &sides,
    );
}

/// One element a host names for [`apply_windows`]: a window as drawn this
/// frame and where it stands at rest, both stage rects `[x, y, w, h]` (the
/// frame, border included).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowElement {
    /// Where the window is drawn this frame (its live origin mid-slide):
    /// each draw belongs to the smallest window holding its centre.
    pub drawn: [i32; 4],
    /// Its descriptor's home rect: what the rules claim by, so a sliding
    /// window keeps its rule.
    pub home: [i32; 4],
    /// The window's part in the frame.
    pub role: WindowRole,
    /// Where a cursor-sized draw belongs to this window whatever window its
    /// centre stands in (a stage rect): the cursors a window's renderer
    /// draws past its frame and bobs further out, such as the Status
    /// pager's triangles. `None` for most windows.
    pub reach: Option<[i32; 4]>,
    /// The window's slide from or to a park past the stage's side.
    pub side: Option<SideSlide>,
}

/// A [`WindowElement`]'s part in the frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WindowRole {
    /// A window of the screen up this frame.
    #[default]
    Open,
    /// A window the list is closing: the screen a press left, sliding out
    /// under the new one. The leaving windows are placed as their own
    /// composition, as they stood while that screen was up, and the open
    /// windows as theirs.
    Leaving,
    /// A window standing on its park for a screen not dispatched yet: one
    /// of the screen only where something is drawn in it this frame.
    Parked,
    /// A window drawn over the screen (the shop's Point Card toast): an
    /// element of its own, never joined with the windows its rect overlaps,
    /// and a draw inside it is its own before any window's under it. Joined
    /// by overlap, the toast took the windows of both columns into one
    /// element; left unlisted, its pieces inside the party window rode that
    /// window's column and the rest the other column, the toast in two. It
    /// stands over both columns, so it is placed as a stage-wide window is,
    /// about the centre.
    Modal,
    /// A [`WindowRole::Modal`] window the list is closing.
    LeavingModal,
    /// A window closed over a screen that otherwise stands (the Items tab
    /// under the Door of Wind's list): nothing is drawn in it, and the
    /// screen is measured with it. `leaving` while that screen closes.
    Reserved { leaving: bool },
}

impl WindowRole {
    fn is_leaving(self) -> bool {
        matches!(
            self,
            Self::Leaving | Self::LeavingModal | Self::Reserved { leaving: true }
        )
    }

    fn is_modal(self) -> bool {
        matches!(self, Self::Modal | Self::LeavingModal)
    }
}

/// How far outside every window a draw may sit and still belong to the
/// nearest one (a hand cursor left of its row), in stage pixels.
const WINDOW_REACH: f32 = 24.0;

/// [`apply`] with the elements named by the host instead of joined from the
/// draws: the pause menu's open windows off the menu window table, so a
/// window's frame, fill, glyphs and hand move together however its pieces
/// abut. Draws in no listed window join where they overlap or share an
/// edge: a cursor-sized one rides with the nearest window in reach, any
/// other is an element of its own.
pub fn apply_windows(
    preset: UiLayoutPreset,
    group: UiGroup,
    frame: &LayoutFrame,
    layers: &mut [&mut [TextDraw]],
    windows: &[WindowElement],
) {
    if preset == UiLayoutPreset::Original {
        return;
    }
    audit::observe(group, frame, layers, &[], windows, |layers| {
        with_spec(preset, |spec| {
            apply_windows_spec(spec, group, frame, layers, Measure::default(), windows)
        })
    });
}

/// What a host knows of lists it clipped to the stage
/// (`pause_menu::clip_to_stage`) before placing them
/// ([`apply_windows_measured`]).
#[derive(Debug, Clone, Copy, Default)]
pub struct Measure<'a> {
    /// The lists before the clip, index for index.
    pub unclipped: &'a [&'a [TextDraw]],
    /// Per list, its draws of the screen a press left
    /// (`pause_menu::PauseScreenCarry::carried`); with no range for a list,
    /// a draw leaves with the window it stands in.
    pub leaving: &'a [std::ops::Range<usize>],
    /// The homes (as [`WindowElement::home`]) of the open windows the screen
    /// a press left had up too (`pause_menu::PauseScreenCarry::staying`): the
    /// Equip page's tab under both of its steps. They count where the leaving
    /// screen is measured, so it keeps the scale and the place it stood at.
    /// Measured without the tab, the step sliding out was short enough for
    /// the larger scale and grew by an eighth on the press.
    pub staying: &'a [[i32; 4]],
    /// Per list, the draws that are a modal window's
    /// (`pause_menu::PauseScreenCarry::modals`). A fill tile of the window
    /// under a modal one lies inside its rect just as its own do: taken by
    /// rect, it moved with the modal window and left a hole in the window
    /// under it. With no entry for a list, a draw wholly inside a modal
    /// window is that window's.
    pub modals: &'a [&'a [std::ops::Range<usize>]],
    /// Per list, the window each draw is of, by its home (as
    /// [`WindowElement::home`]), where the host knows it: the shops', whose
    /// windows cross whole as one slides out under the next. `None`, or no
    /// entry, goes by rect.
    pub owners: &'a [&'a [Option<[i32; 4]>]],
}

/// What names a draw's window apart from where it lies
/// ([`Measure::modals`], [`Measure::owners`]).
#[derive(Clone, Copy)]
struct Named<'a> {
    modals: &'a [&'a [std::ops::Range<usize>]],
    owners: &'a [&'a [Option<[i32; 4]>]],
}

/// The window (of `windows`) a host named by its `home` for the draw `r`
/// (a stage `[x0, y0, x1, y1]`): where several share the home (the Items and
/// the Magic list's, one of them parked), the one standing nearest the draw,
/// and of two it stands in - the list widened past the stage's edge and the
/// other parked there - the one not parked.
pub(crate) fn window_by_home(
    windows: &[WindowElement],
    home: [i32; 4],
    r: [f32; 4],
) -> Option<usize> {
    let (cx, cy) = ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0);
    let off = |w: &WindowElement| {
        let d = stage_rect(w.drawn);
        let dx = (d[0] - cx).max(cx - d[2]).max(0.0);
        let dy = (d[1] - cy).max(cy - d[3]).max(0.0);
        dx.max(dy)
    };
    windows
        .iter()
        .enumerate()
        .filter(|(_, w)| w.home == home && !matches!(w.role, WindowRole::Reserved { .. }))
        .min_by(|a, b| {
            let parked = |w: &WindowElement| w.role == WindowRole::Parked;
            (off(a.1).total_cmp(&off(b.1))).then(parked(a.1).cmp(&parked(b.1)))
        })
        .map(|(i, _)| i)
}

/// The window (of `windows`) a draw belongs to.
fn owner_of_draw(
    windows: &[WindowElement],
    Named { modals, owners }: Named<'_>,
    &(li, di, r): &StageItem,
) -> Option<usize> {
    if let Some(i) = reach_of(windows, r) {
        return Some(i);
    }
    let home = owners.get(li).and_then(|o| o.get(di).copied().flatten());
    if let Some(i) = home.and_then(|h| window_by_home(windows, h, r)) {
        return Some(i);
    }
    let named = modals.get(li);
    if named.is_some_and(|m| m.iter().any(|range| range.contains(&di))) {
        // The last: a notice stands over a confirm still sliding out.
        return windows.iter().rposition(|w| w.role.is_modal());
    }
    (named.is_none().then(|| modal_of(windows, r)).flatten())
        .or_else(|| window_of(&drawn_rects(windows, named.is_some()), r))
}

/// Each window's drawn rect `[x0, y0, x1, y1]`; with `solid` one nothing
/// lies in for a window no unnamed draw belongs to.
fn drawn_rects(windows: &[WindowElement], solid: bool) -> Vec<[f32; 4]> {
    const NOWHERE: [f32; 4] = [-1.0e6; 4];
    windows
        .iter()
        .map(|w| match w.role {
            WindowRole::Reserved { .. } => NOWHERE,
            role if solid && role.is_modal() => NOWHERE,
            _ => stage_rect(w.drawn),
        })
        .collect()
}

/// [`apply_windows`] for lists clipped to the stage, measured whole.
///
/// A window sliding in from its park is clipped where it crosses the
/// stage's edge, so measured clipped its screen grows frame by frame as it
/// comes in, and the screen's place in the frame (its scale, its rows)
/// moved with it and settled when the slide did. Measured whole, each
/// window counts at its home from its first frame in. The leaving screen's
/// draws are named because the windows' rects alone cannot tell them from
/// the new screen's where the two overlap.
pub fn apply_windows_measured(
    preset: UiLayoutPreset,
    group: UiGroup,
    frame: &LayoutFrame,
    layers: &mut [&mut [TextDraw]],
    measure: Measure<'_>,
    windows: &[WindowElement],
) {
    if preset == UiLayoutPreset::Original {
        return;
    }
    audit::observe(group, frame, layers, &[], windows, |layers| {
        with_spec(preset, |spec| {
            apply_windows_spec(spec, group, frame, layers, measure, windows)
        })
    });
}

/// Whether [`apply_windows_measured`] moves `group`'s windows on `frame`
/// under `preset`: a revamped preset with rules for the group on a frame
/// with room ([`LayoutFrame::is_wide`]). Where it does, a host clips the
/// menu by window (`pause_menu::clip_to_stage_by_window`); where it does
/// not, the stage's edge is the frame's and the menu clips to the stage.
pub fn places_windows(preset: UiLayoutPreset, group: UiGroup, frame: &LayoutFrame) -> bool {
    preset != UiLayoutPreset::Original
        && frame.is_wide()
        && with_spec(preset, |spec| !spec.group(group).rules.is_empty())
}

/// [`apply_windows`] with an explicit spec (and, as
/// [`apply_windows_measured`], what the host measured; a default
/// [`Measure`] measures the lists as they are).
pub fn apply_windows_spec(
    spec: &LayoutSpec,
    group: UiGroup,
    frame: &LayoutFrame,
    layers: &mut [&mut [TextDraw]],
    measure: Measure<'_>,
    windows: &[WindowElement],
) {
    let GroupRules {
        rules,
        fit_height,
        fit_width,
        ..
    } = spec.group(group);
    let fit_height = *fit_height;
    let rules = &*fitted(rules, *fit_width, frame);
    if rules.is_empty() || !frame.is_wide() {
        return;
    }
    // What is drawn this frame, and what the screen's windows draw whole:
    // the lists before the clip where the host has them, index for index.
    let shown = stage_items(frame, layers);
    let leaving = measure.leaving;
    let u = measure.unclipped;
    let aligned = (u.len() == layers.len()
        && u.iter().zip(layers.iter()).all(|(a, b)| a.len() == b.len()))
    .then_some(u);
    let items = match aligned {
        Some(u) => stage_items_of(frame, u),
        None => shown.clone(),
    };
    // A parked window is part of the screen where something of it shows:
    // on a frame a screen is requested the list parks every window any
    // screen's program creates, and their homes, joined, took the menu for
    // one stage-sized composition that kept the stage's scale, so the first
    // window in slid from the wrong place and jumped.
    // The window a draw belongs to.
    let named = Named {
        modals: measure.modals,
        owners: measure.owners,
    };
    let owner = |ws: &[WindowElement], it: &StageItem| owner_of_draw(ws, named, it);
    let mut holds = vec![false; windows.len()];
    for it in &shown {
        if let Some(i) = owner(windows, it) {
            holds[i] = true;
        }
    }
    let windows: Vec<WindowElement> = windows
        .iter()
        .zip(&holds)
        .filter(|(w, held)| w.role != WindowRole::Parked || **held)
        .map(|(w, _)| w)
        .map(|w| WindowElement {
            role: match w.role {
                WindowRole::Parked => WindowRole::Open,
                role => role,
            },
            ..*w
        })
        .collect();
    // Each draw to the screen of its window: the leaving screen's, or the
    // new one's (with every draw in no window).
    // A closing notice's draws come after the carried range and leave all the
    // same; counted with the open screen, the part of the notice past the
    // stage's bottom edge stretched it and moved every window up.
    let leaving_modal = |it: &StageItem| {
        (measure.modals.get(it.0)).is_some_and(|m| m.iter().any(|range| range.contains(&it.1)))
            && owner(&windows, it).is_some_and(|i| windows[i].role == WindowRole::LeavingModal)
    };
    let leaving_draw = |it: &StageItem| match leaving.get(it.0) {
        Some(range) => range.contains(&it.1) || leaving_modal(it),
        None => owner(&windows, it).is_some_and(|i| windows[i].role.is_leaving()),
    };
    for leaving_set in [false, true] {
        let set: Vec<WindowElement> = windows
            .iter()
            .copied()
            .filter(|w| w.role.is_leaving() == leaving_set)
            .collect();
        let mut set_items: Vec<(usize, usize, [f32; 4])> = items
            .iter()
            .copied()
            .filter(|it| leaving_draw(it) == leaving_set)
            .collect();
        let moved = set_items.len();
        if moved == 0 {
            continue;
        }
        let mut set = set;
        if leaving_set && !measure.staying.is_empty() {
            let stays =
                |w: &WindowElement| w.role == WindowRole::Open && measure.staying.contains(&w.home);
            set_items.extend(items.iter().copied().filter(|it| {
                !leaving_draw(it) && owner(&windows, it).is_some_and(|i| stays(&windows[i]))
            }));
            let reserved = |w: &WindowElement| w.role == WindowRole::Reserved { leaving: false };
            set.extend(windows.iter().copied().filter(|w| stays(w) || reserved(w)));
        }
        place_windows(
            (rules, fit_height),
            frame,
            layers,
            (&set_items, moved),
            &set,
            named,
        );
    }
}

/// A draw by layer and index, with its stage rect `[x0, y0, x1, y1]`.
type StageItem = (usize, usize, [f32; 4]);

/// The window (of `drawn`, `[x0, y0, x1, y1]` each) a draw `r` belongs to:
/// the smallest holding the whole of it, else the smallest holding its
/// centre. Whole first, because windows overlap while one screen slides out
/// under the next: a fill strip of the window leaving has its centre in the
/// smaller window coming in, and taken for that window's it was counted at
/// that window's home.
fn window_of(drawn: &[[f32; 4]], r: [f32; 4]) -> Option<usize> {
    let area = |d: &[f32; 4]| (d[2] - d[0]) * (d[3] - d[1]);
    let smallest = |holds: &dyn Fn(&[f32; 4]) -> bool| {
        drawn
            .iter()
            .enumerate()
            .filter(|(_, d)| holds(d))
            .min_by(|a, b| area(a.1).total_cmp(&area(b.1)))
            .map(|(i, _)| i)
    };
    let (cx, cy) = ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0);
    smallest(&|d| r[0] >= d[0] && r[1] >= d[1] && r[2] <= d[2] && r[3] <= d[3])
        .or_else(|| smallest(&|d| cx >= d[0] && cx < d[2] && cy >= d[1] && cy < d[3]))
}

/// The window (of `windows`) whose [`WindowElement::reach`] holds the whole
/// of a cursor-sized draw `r` (`[x0, y0, x1, y1]`), if one does.
fn reach_of(windows: &[WindowElement], r: [f32; 4]) -> Option<usize> {
    if r[2] - r[0] > WINDOW_REACH || r[3] - r[1] > WINDOW_REACH {
        return None;
    }
    windows.iter().position(|w| {
        w.reach.is_some_and(|reach| {
            let d = stage_rect(reach);
            r[0] >= d[0] && r[1] >= d[1] && r[2] <= d[2] && r[3] <= d[3]
        })
    })
}

/// The [`WindowRole::Modal`] window (of `windows`) holding the whole of a
/// draw `r` (`[x0, y0, x1, y1]`), if one does.
fn modal_of(windows: &[WindowElement], r: [f32; 4]) -> Option<usize> {
    windows.iter().position(|w| {
        let d = stage_rect(w.drawn);
        w.role.is_modal() && r[0] >= d[0] && r[1] >= d[1] && r[2] <= d[2] && r[3] <= d[3]
    })
}

/// A stage rect `[x, y, w, h]` as `[x0, y0, x1, y1]`.
fn stage_rect(r: [i32; 4]) -> [f32; 4] {
    let [x, y, w, h] = r.map(|v| v as f32);
    [x, y, x + w, y + h]
}

/// [`apply_windows_spec`] for one screen: `items` its draws, the first
/// `moved` of them moved and the rest only measured, `windows` its windows.
fn place_windows(
    (rules, fit_height): (&[LayoutRule], bool),
    frame: &LayoutFrame,
    layers: &mut [&mut [TextDraw]],
    (items, moved): (&[StageItem], usize),
    windows: &[WindowElement],
    named: Named<'_>,
) {
    let modals = named.modals;
    let rect = stage_rect;
    let drawn: Vec<[f32; 4]> = windows.iter().map(|w| rect(w.drawn)).collect();
    // Windows that overlap at home move as one (the Equip page's list under
    // its main window): each takes its group's element, claimed by the
    // group's bounds, so no draw in the overlap can land in the other.
    let homes: Vec<[f32; 4]> = windows.iter().map(|w| rect(w.home)).collect();
    let mut group: Vec<usize> = (0..windows.len()).collect();
    for a in 0..homes.len() {
        for b in a + 1..homes.len() {
            if windows[a].role.is_modal() || windows[b].role.is_modal() {
                continue;
            }
            let (ra, rb) = (homes[a], homes[b]);
            if rb[0].max(ra[0]) < rb[2].min(ra[2]) && rb[1].max(ra[1]) < rb[3].min(ra[3]) {
                let (ga, gb) = (root(&mut group, a), root(&mut group, b));
                if ga != gb {
                    group[ga] = gb;
                }
            }
        }
    }
    let window_elem: Vec<usize> = (0..windows.len()).map(|i| root(&mut group, i)).collect();
    let mut claim: Vec<Option<[f32; 4]>> = vec![None; windows.len()];
    for (i, h) in homes.iter().enumerate() {
        let mut h = *h;
        if windows[i].role.is_modal() {
            (h[0], h[2]) = (h[0].min(0.0), h[2].max(STAGE_W));
        }
        claim[window_elem[i]] = Some(union(claim[window_elem[i]], h));
    }
    let centre = |r: [f32; 4]| ((r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0);
    let area = |d: &[f32; 4]| (d[2] - d[0]) * (d[3] - d[1]);
    let owner_of: Vec<Option<usize>> = items
        .iter()
        .map(|it| owner_of_draw(windows, named, it))
        .collect();
    let mut elem_of: Vec<Option<usize>> =
        owner_of.iter().map(|o| o.map(|i| window_elem[i])).collect();
    // The rest join among themselves where they overlap or share an edge (a
    // window the walker does not list); a cluster no larger than a cursor
    // within reach of a window rides with it, any other is its own element.
    let rest: Vec<usize> = (0..items.len()).filter(|&i| elem_of[i].is_none()).collect();
    let mut parent: Vec<usize> = (0..rest.len()).collect();
    for a in 0..rest.len() {
        for b in a + 1..rest.len() {
            let (ra, rb) = (items[rest[a]].2, items[rest[b]].2);
            let ox = rb[2].min(ra[2]) - rb[0].max(ra[0]);
            let oy = rb[3].min(ra[3]) - rb[1].max(ra[1]);
            if ox >= 0.0 && oy >= 0.0 && (ox > 0.0 || oy > 0.0) {
                let (pa, pb) = (root(&mut parent, a), root(&mut parent, b));
                if pa != pb {
                    parent[pa] = pb;
                }
            }
        }
    }
    let mut cluster_box: Vec<Option<[f32; 4]>> = vec![None; rest.len()];
    for a in 0..rest.len() {
        let r = root(&mut parent, a);
        cluster_box[r] = Some(union(cluster_box[r], items[rest[a]].2));
    }
    let near_rects = drawn_rects(windows, !modals.is_empty());
    let mut cluster_elem: Vec<Option<usize>> = vec![None; rest.len()];
    let mut cluster_rides = vec![false; rest.len()];
    for (r, b) in cluster_box.iter().enumerate() {
        let Some(b) = *b else { continue };
        let small = b[2] - b[0] <= WINDOW_REACH && b[3] - b[1] <= WINDOW_REACH;
        let (cx, cy) = centre(b);
        let near = near_rects
            .iter()
            .enumerate()
            .map(|(i, d)| {
                let dx = (d[0] - cx).max(cx - d[2]).max(0.0);
                let dy = (d[1] - cy).max(cy - d[3]).max(0.0);
                (i, dx.max(dy))
            })
            .filter(|(_, dist)| *dist <= WINDOW_REACH)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i);
        cluster_elem[r] = match (small, near) {
            (true, Some(w)) => {
                cluster_rides[r] = true;
                Some(window_elem[w])
            }
            _ => {
                claim.push(Some(b));
                Some(claim.len() - 1)
            }
        };
    }
    // A cursor riding a window from outside it moves with it but does not
    // count where the window must fit (see the content below).
    let mut rides = vec![false; items.len()];
    for a in 0..rest.len() {
        let r = root(&mut parent, a);
        elem_of[rest[a]] = cluster_elem[r];
        rides[rest[a]] = cluster_rides[r];
    }
    // The content each window's rule keeps inside the frame: what it draws
    // where it rests. A draw of a window mid-slide counts at its window's
    // home, so the rules place a screen the same from its windows' first
    // slide frame to their last: measured where drawn, the slide's moving
    // edge nudged its column along with it and the column snapped back as
    // the slide ended.
    let slide: Vec<[f32; 2]> = windows
        .iter()
        .map(|w| {
            [
                (w.home[0] - w.drawn[0]) as f32,
                (w.home[1] - w.drawn[1]) as f32,
            ]
        })
        .collect();
    let mut content: Vec<Option<[f32; 4]>> = vec![None; claim.len()];
    let mut sides: Vec<Option<SideSlide>> = vec![None; items.len()];
    for (((item, e), rides), side) in items.iter().zip(&elem_of).zip(&rides).zip(&mut sides) {
        let Some(e) = *e else { continue };
        let r = item.2;
        let (cx, cy) = centre(r);
        // The window the draw belongs to: the one the host names, else the
        // smallest holding its centre, else the nearest in reach.
        let by_name = (named.owners.get(item.0))
            .and_then(|o| o.get(item.1).copied().flatten())
            .and_then(|h| window_by_home(windows, h, r));
        let by_rect = || {
            drawn
                .iter()
                .enumerate()
                .filter(|(i, _)| window_elem[*i] == e)
                .map(|(i, d)| {
                    let dx = (d[0] - cx).max(cx - d[2]).max(0.0);
                    let dy = (d[1] - cy).max(cy - d[3]).max(0.0);
                    (i, dx.max(dy), area(d))
                })
                .min_by(|a, b| a.1.total_cmp(&b.1).then(a.2.total_cmp(&b.2)))
                .map(|(i, _, _)| i)
        };
        let w = by_name.or_else(by_rect);
        *side = w.and_then(|w| windows[w].side);
        if *rides {
            continue;
        }
        // What of it lies in its window's frame: a hand pointing at a row
        // pokes past the window's edge and bobs there, and counted, a column
        // standing on the frame's margin moved with every bob.
        let r = w.map_or(r, |w| {
            let d = drawn[w];
            [
                r[0].max(d[0]),
                r[1].max(d[1]),
                r[2].min(d[2]),
                r[3].min(d[3]),
            ]
        });
        if r[2] < r[0] || r[3] < r[1] {
            continue;
        }
        let [dx, dy] = w.map_or([0.0, 0.0], |w| slide[w]);
        content[e] = Some(union(
            content[e],
            [r[0] + dx, r[1] + dy, r[2] + dx, r[3] + dy],
        ));
    }
    for (i, w) in windows.iter().enumerate() {
        if matches!(w.role, WindowRole::Reserved { .. }) {
            let e = window_elem[i];
            content[e] = Some(union(content[e], homes[i]));
        }
    }
    // A window's reach counts whole where it rests, so the frame keeps the
    // cursors it draws past its edge on screen at every step of their bob:
    // counted as drawn, the bob would move the column.
    for (i, w) in windows.iter().enumerate() {
        let Some(reach) = w.reach else { continue };
        if !owner_of.contains(&Some(i)) {
            continue;
        }
        let e = window_elem[i];
        let [x0, y0, x1, y1] = stage_rect(reach);
        let [dx, dy] = slide[i];
        content[e] = Some(union(content[e], [x0 + dx, y0 + dy, x1 + dx, y1 + dy]));
    }
    place(
        rules,
        fit_height,
        false,
        frame,
        layers,
        &items[..moved],
        &elem_of[..moved],
        &claim,
        &content,
        (&[], &[]),
        &sides,
    );
}

/// `content` clamped to the stage: its rows, and with `columns` its columns
/// too. What the frame must hold of it.
///
/// The joined families' builders (the battle HUD, the dialogue windows, the
/// field readout) lay out inside the stage at rest, so what lies past its
/// edges belongs to a slide: the roster panels rising in or dropping out at
/// a round's turn, the command chips coming in from the side. Measured
/// whole, a slide nudged its rule against the frame's edge for the slide's
/// length: the sliding window held still at the edge instead of sliding,
/// and every other window of its rule moved with the slide (the middle
/// panel thrown off the frame's left while a chip slid in on the right).
/// Clamped, a slide passes through the placement as it does through the
/// stage. The window-placed families keep their columns: a widened list
/// window stands past the stage's right edge at rest.
fn stage_part(content: [f32; 4], columns: bool) -> [f32; 4] {
    let [x0, y0, x1, y1] = content;
    let (x0, x1) = if columns {
        (x0.clamp(0.0, STAGE_W), x1.clamp(0.0, STAGE_W))
    } else {
        (x0, x1)
    };
    [x0, y0.clamp(0.0, STAGE_H), x1, y1.clamp(0.0, STAGE_H)]
}

/// Place each item by the rule its element's `claim` box matches, keeping
/// each rule's elements' `content` (or the rule's [`LayoutRule::keep`])
/// inside the frame.
#[allow(clippy::too_many_arguments)]
fn place(
    rules: &[LayoutRule],
    fit_height: bool,
    clamp_columns: bool,
    frame: &LayoutFrame,
    layers: &mut [&mut [TextDraw]],
    items: &[(usize, usize, [f32; 4])],
    elem_of: &[Option<usize>],
    claim: &[Option<[f32; 4]>],
    content: &[Option<[f32; 4]>],
    (glides, glide_of): (&[Glide], &[Option<usize>]),
    sides: &[Option<SideSlide>],
) {
    let mut element_rule: Vec<Option<usize>> = vec![None; claim.len()];
    let mut rule_bounds: Vec<Option<[f32; 4]>> = vec![None; rules.len()];
    for (e, c) in claim.iter().enumerate() {
        let (Some(c), Some(b)) = (c, content[e]) else {
            continue;
        };
        if let Some(ri) = rules.iter().position(|r| r.claims(*c)) {
            element_rule[e] = Some(ri);
            rule_bounds[ri] = Some(union(rule_bounds[ri], stage_part(b, clamp_columns)));
        }
    }
    // Each glide's starting and landing rules, each placed even with nothing
    // else of it on screen.
    let rect = |r: [i32; 4]| {
        let [x, y, w, h] = r.map(|v| v as f32);
        [x, y, x + w, y + h]
    };
    let glide_rules: Vec<Option<(usize, usize)>> = glides
        .iter()
        .map(|g| {
            let (from, to) = (rect(g.from), rect(g.to));
            let src = rules.iter().position(|r| r.claims(from))?;
            let dst = rules.iter().position(|r| r.claims(to))?;
            for (ri, b) in [(src, from), (dst, to)] {
                let b = stage_part(b, clamp_columns);
                if g.side.is_some() || g.from == g.to {
                    // It counts where it rests, so the rule stands on the
                    // slide where it does once the piece has landed.
                    rule_bounds[ri] = Some(union(rule_bounds[ri], b));
                } else {
                    rule_bounds[ri].get_or_insert(b);
                }
            }
            Some((src, dst))
        })
        .collect();
    // A rule with a rest box keeps that, whatever its elements draw.
    for (b, rule) in rule_bounds.iter_mut().zip(rules) {
        if let (Some(b), Some([x, y, w, h])) = (b.as_mut(), rule.keep) {
            *b = [x, y, x + w, y + h].map(|v| v as f32);
        }
    }
    // The group's whole height must fit at each rule's scale: its rules move
    // vertically as one.
    let all = rule_bounds
        .iter()
        .flatten()
        .fold(None, |a, b| Some(union(a, *b)))
        .map(|mut all| {
            // A window-placed group (the pause menu, the shops).
            if !clamp_columns {
                all[3] = all[3].max(all[1] + MENU_SCREEN_ROWS);
            }
            all
        });
    let unscaled = fit_height
        && all.is_some_and(|all| {
            rules
                .iter()
                .zip(&rule_bounds)
                .any(|(rule, b)| b.is_some() && !Place::scale_fits(rule, all, frame))
        });
    // Each rule's placement: the anchor's surface position after the pull,
    // the offset and the nudge, and the whole-pixel scale.
    // A composition group (the pause menu, the shops) moves vertically as
    // one: each rule's own nudge would part a tab from the window under it.
    let mut places: Vec<Option<Place>> = rules
        .iter()
        .zip(&rule_bounds)
        .map(|(rule, bounds)| {
            bounds.map(|u| {
                let unscaled = unscaled || (rule.fit && !Place::rows_fit(rule, u, frame));
                Place::of(rule, u, frame, unscaled, !fit_height)
            })
        })
        .collect();
    if fit_height {
        let s = frame.scale as f32;
        let span = places
            .iter()
            .zip(&rule_bounds)
            .filter_map(|(p, b)| Some(p.as_ref()?.surface_rows(b.as_ref()?, s)))
            .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
        if let Some((top, bottom)) = span {
            // In whole surface pixels, as the draws land, so the edge moved
            // to the frame's line lands on it whatever the rest of the span
            // does.
            let [_, t, _, b] = frame.safe_bounds();
            let (t, b) = ((t * s).round() as i32, (b * s).round() as i32);
            let dy = if bottom - top > b - t {
                (t + b - top - bottom).div_euclid(2)
            } else if top < t {
                t - top
            } else if bottom > b {
                b - bottom
            } else {
                0
            };
            for p in places.iter_mut().flatten() {
                p.to.1 += dy;
            }
        }
    }
    let picture = frame.picture_columns();
    for (i, (it, e)) in items.iter().zip(elem_of).enumerate() {
        // A glide's draw: where its starting rule puts it, blended toward
        // where its landing rule does as it goes.
        // One shift for the whole glide, taken at its drawn corner, so its
        // pieces keep their pixel distances from each other.
        let glide = glide_of.get(i).copied().flatten().and_then(|g| {
            let (src, dst) = glide_rules[g]?;
            let (p, q) = (places[src]?, places[dst]?);
            let t = glides[g].progress();
            let s = frame.scale as i32;
            let (gx, gy) = (
                frame.origin.0 + glides[g].drawn[0] * s,
                frame.origin.1 + glides[g].drawn[1] * s,
            );
            let shift = |a: i32, b: i32| ((b - a) as f32 * t).round() as i32;
            Some((
                p,
                shift(p.map_x(gx, frame), q.map_x(gx, frame)),
                shift(p.map_y(gy, frame), q.map_y(gy, frame)),
            ))
        });
        let (p, sx, sy) = match (glide, e.and_then(|e| element_rule[e])) {
            (Some(g), _) => g,
            (None, Some(ri)) => match places[ri] {
                Some(p) => (p, 0, 0),
                None => continue,
            },
            (None, None) => continue,
        };
        let side = sides.get(i).copied().flatten();
        let sx = sx
            + side.map_or(0, |s| {
                s.push(picture, |x| {
                    p.map_x(frame.origin.0 + x * frame.scale as i32, frame)
                })
            });
        let (li, di, _) = *it;
        let d = &mut layers[li][di];
        let x0 = p.map_x(d.dst.0, frame) + sx;
        let x1 = p.map_x(d.dst.0 + d.dst.2 as i32, frame) + sx;
        let y0 = p.map_y(d.dst.1, frame) + sy;
        let y1 = p.map_y(d.dst.1 + d.dst.3 as i32, frame) + sy;
        let keep =
            |a: i32, b: i32, was: u32| -> u32 { if was == 0 { 0 } else { (b - a).max(1) as u32 } };
        d.dst = (x0, y0, keep(x0, x1, d.dst.2), keep(y0, y1, d.dst.3));
        if side.is_some() && frame.bars {
            trim_columns(d, picture);
        }
    }
}

/// Cut `d` to the surface columns `x0..x1`, its texels in proportion; a draw
/// wholly outside keeps its slot at zero size.
fn trim_columns(d: &mut TextDraw, (x0, x1): (i32, i32)) {
    let (dx, dw) = (d.dst.0, d.dst.2 as i32);
    let (cx0, cx1) = (dx.max(x0), (dx + dw).min(x1));
    if cx1 <= cx0 {
        d.dst.2 = 0;
        return;
    }
    if (cx0, cx1) == (dx, dx + dw) {
        return;
    }
    let texel = |x: i32| (x - dx) as u32 * d.src.2 / dw as u32;
    let (u0, u1) = (texel(cx0), texel(cx1));
    d.src = (d.src.0 + u0, d.src.1, (u1 - u0).max(1), d.src.3);
    d.dst = (cx0, d.dst.1, (cx1 - cx0) as u32, d.dst.3);
}

/// One rule's resolved placement.
#[derive(Debug, Clone, Copy)]
struct Place {
    /// Each axis's reference line (the anchor, or the content edge a snap
    /// or a nudge holds to the frame) as a surface offset from the stage
    /// origin, before and after.
    from: (i32, i32),
    to: (i32, i32),
    /// Surface pixels per stage pixel over the stage scale.
    k: f32,
}

impl Place {
    /// Whether `rule`'s scale fits `content`'s height in the frame (the
    /// width is the nudge's: an element sliding in from the side must not
    /// drop the scale for its frames).
    fn scale_fits(rule: &LayoutRule, content: [f32; 4], frame: &LayoutFrame) -> bool {
        let k = step_scale(frame.scale, rule.scale) / frame.scale as f32;
        let [_, t, _, b] = frame.safe_bounds();
        k <= 1.0 || (content[3] - content[1]) * k <= b - t
    }

    /// Whether `content`'s rows, scaled about `rule`'s anchor, stay inside
    /// the frame where they land ([`LayoutRule::fit`]).
    fn rows_fit(rule: &LayoutRule, content: [f32; 4], frame: &LayoutFrame) -> bool {
        let k = step_scale(frame.scale, rule.scale) / frame.scale as f32;
        let (_, ay) = rule.anchor();
        let [_, t, _, b] = frame.safe_bounds();
        k <= 1.0 || (ay + (content[1] - ay) * k >= t && ay + (content[3] - ay) * k <= b)
    }

    /// `unscaled`: the group's scale is dropped for want of room.
    /// `v_nudge`: keep the content inside the frame vertically too (else
    /// the caller moves the group as one).
    fn of(
        rule: &LayoutRule,
        content: [f32; 4],
        frame: &LayoutFrame,
        unscaled: bool,
        v_nudge: bool,
    ) -> Self {
        let s = frame.scale as f32;
        let [l, t, r, b] = frame.safe_bounds();
        let mut k = step_scale(frame.scale, rule.scale) / s;
        let mut pull = rule.pull;
        // A scale the frame has no room for (a menu column as tall as the
        // stage on a surface no taller) is dropped for the whole group, so a
        // composition scales as one, with the pull each rule asks for at its
        // stage scale.
        if unscaled && k > 1.0 {
            k = 1.0;
            pull = rule.pull_unscaled.unwrap_or(rule.pull);
        }
        let (ax, ay) = rule.anchor();
        let pull = pull.clamp(0.0, 1.0) * frame.extra;
        let mut tx =
            ax + match rule.h {
                HAnchor::Left => -pull,
                HAnchor::Centre => 0.0,
                HAnchor::Right => pull,
            } + rule.offset[0] as f32;
        let mut ty = ay + rule.offset[1] as f32;
        // The content edge each axis holds to a frame line (a snap's or a
        // nudge's), else the anchor.
        let mut ry = ay;
        if let Some(m) = rule.snap {
            let m = m as f32;
            match rule.v {
                VAnchor::Top => {
                    ty += m - (ty + (content[1] - ay) * k);
                    ry = content[1];
                }
                VAnchor::Bottom => {
                    ty += (STAGE_H - m) - (ty + (content[3] - ay) * k);
                    ry = content[3];
                }
                VAnchor::Middle => {}
            }
        }
        // Keep the scaled content inside the frame: the anchor's target and
        // the edge now held to the frame, if one is.
        let nudge = |lo: f32, hi: f32, a: f32, at: f32, c0: f32, c1: f32| -> (f32, Option<f32>) {
            let (n0, n1) = (at + (c0 - a) * k, at + (c1 - a) * k);
            if n1 - n0 > hi - lo {
                (at - (n0 + n1) / 2.0 + (lo + hi) / 2.0, Some(c0))
            } else if n0 < lo {
                (at + lo - n0, Some(c0))
            } else if n1 > hi {
                (at - (n1 - hi), Some(c1))
            } else {
                (at, None)
            }
        };
        let (nx, held_x) = nudge(l, r, ax, tx, content[0], content[2]);
        tx = nx;
        let rx = held_x.unwrap_or(ax);
        if v_nudge {
            let (ny, held_y) = nudge(t, b, ay, ty, content[1], content[3]);
            ty = ny;
            if let Some(e) = held_y {
                ry = e;
            }
        }
        // Each axis maps from its reference line: the edge held to a frame
        // line where one is, else the anchor. A draw maps by its offset from
        // that line, so the held edge lands on the frame's line exactly and
        // the rule's draws keep their pixel distances from it while the
        // content slides under the hold. Mapped from the anchor instead, the
        // two roundings (the anchor's and each draw's offset) shook the held
        // edge, and every border and glyph of the rule against it, by a
        // pixel either way for as long as a slide ran.
        let line = |at: f32, a: f32, edge: f32| -> (i32, i32) {
            (
                (edge * s).round() as i32,
                ((at + (edge - a) * k) * s).round() as i32,
            )
        };
        let (fx, tx) = line(tx, ax, rx);
        let (fy, ty) = line(ty, ay, ry);
        Self {
            from: (fx, fy),
            to: (tx, ty),
            k,
        }
    }

    /// The surface rows (from the stage origin) `content` spans once
    /// placed, rounded as [`Self::map_y`] rounds a draw's edges.
    fn surface_rows(&self, content: &[f32; 4], s: f32) -> (i32, i32) {
        let row = |y: f32| {
            let rel = (y * s).round() as i32 - self.from.1;
            self.to.1 + (rel as f32 * self.k).round() as i32
        };
        (row(content[1]), row(content[3]))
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

/// The preview's frame: 16:9 at stage scale 4, where *Wide Large*'s eighth
/// is a half step.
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

/// Whether a window-placed screen fits `frame` under `preset`: its window
/// frames `rects` (stage `[x, y, w, h]`, border included), drawn as the menus
/// draw them (32-pixel tiles), placed by `group`'s rules, each stay inside
/// the frame by [`SAFE_MARGIN`], and no two that stand apart in `rects`
/// overlap once placed. What a host asks before it widens a window past its
/// descriptor's rect (`MenuRects::with_list_columns`); `true` for Original
/// only where `rects` already sit inside the stage.
pub fn windows_fit(
    preset: UiLayoutPreset,
    group: UiGroup,
    frame: &LayoutFrame,
    rects: &[[i32; 4]],
) -> bool {
    let (o, s) = (frame.origin, frame.scale as i32);
    let mut draws = Vec::new();
    let mut owner = Vec::new();
    for (i, r) in rects.iter().enumerate() {
        let mut y = r[1];
        while y < r[1] + r[3] {
            let h = 32.min(r[1] + r[3] - y);
            let mut x = r[0];
            while x < r[0] + r[2] {
                let w = 32.min(r[0] + r[2] - x);
                draws.push(TextDraw {
                    dst: (o.0 + x * s, o.1 + y * s, (w * s) as u32, (h * s) as u32),
                    src: (0, 0, 1, 1),
                    color: [1.0; 4],
                });
                owner.push(i);
                x += w;
            }
            y += h;
        }
    }
    let windows: Vec<WindowElement> = rects
        .iter()
        .map(|&r| WindowElement {
            drawn: r,
            home: r,
            role: WindowRole::Open,
            reach: None,
            side: None,
        })
        .collect();
    audit::unseen(|| apply_windows(preset, group, frame, &mut [&mut draws], &windows));
    let mut placed: Vec<Option<[i32; 4]>> = vec![None; rects.len()];
    for (d, &i) in draws.iter().zip(&owner) {
        let r = [
            d.dst.0,
            d.dst.1,
            d.dst.0 + d.dst.2 as i32,
            d.dst.1 + d.dst.3 as i32,
        ];
        placed[i] = Some(match placed[i] {
            None => r,
            Some(u) => [
                u[0].min(r[0]),
                u[1].min(r[1]),
                u[2].max(r[2]),
                u[3].max(r[3]),
            ],
        });
    }
    let [l, t, r, b] = frame.safe_bounds();
    let to_surface = |v: f32, o: i32| o + (v * s as f32).round() as i32;
    let (l, t, r, b) = (
        to_surface(l, o.0),
        to_surface(t, o.1),
        to_surface(r, o.0),
        to_surface(b, o.1),
    );
    let inside = placed
        .iter()
        .flatten()
        .all(|p| p[0] >= l && p[1] >= t && p[2] <= r && p[3] <= b);
    let overlaps =
        |a: [i32; 4], b: [i32; 4]| a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
    let stage = |r: [i32; 4]| [r[0], r[1], r[0] + r[2], r[1] + r[3]];
    let apart = (0..rects.len()).all(|a| {
        (a + 1..rects.len()).all(|b| {
            overlaps(stage(rects[a]), stage(rects[b]))
                || match (placed[a], placed[b]) {
                    (Some(pa), Some(pb)) => !overlaps(pa, pb),
                    _ => true,
                }
        })
    });
    inside && apart
}

/// How close (as a share of the asked scale) a whole surface-pixel step must
/// lie for a rule to take it over the nearest half step.
const WHOLE_STEP_SLACK: f32 = 0.04;

/// The surface pixels per stage pixel `scale x k` resolves to: the nearest
/// whole step when it lies within [`WHOLE_STEP_SLACK`] of the asked scale
/// (pixel-crisp), else the nearest half step, ties toward the stage's (a
/// glyph's columns then alternate between two widths a pixel apart, which a
/// 1080-line screen hides). Never below one surface pixel.
pub fn step_scale(scale: u32, k: f32) -> f32 {
    let s = scale.max(1) as f32;
    if !(k.is_finite() && k > 0.0) || (k - 1.0).abs() < 1e-3 {
        return s;
    }
    let want = s * k;
    let whole = want.round();
    if whole >= 1.0 && (whole - want).abs() <= want * WHOLE_STEP_SLACK {
        return whole;
    }
    // Nearest half, a tie going back toward the stage's scale.
    let halves = want * 2.0;
    let half = if k > 1.0 {
        (halves - 0.5).ceil()
    } else {
        (halves + 0.5).floor()
    };
    (half / 2.0).max(1.0)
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
    fn steps_are_whole_where_close_and_half_otherwise() {
        // An eighth larger: whole where a step lies within 4 %.
        assert_eq!(step_scale(8, 1.125), 9.0);
        assert_eq!(step_scale(6, 1.125), 7.0);
        assert_eq!(step_scale(9, 1.125), 10.0);
        // Else the nearest half, a tie back toward the stage's.
        assert_eq!(step_scale(4, 1.125), 4.5);
        assert_eq!(step_scale(5, 1.125), 5.5);
        assert_eq!(step_scale(3, 1.125), 3.5);
        assert_eq!(step_scale(2, 1.125), 2.0);
        assert_eq!(step_scale(1, 1.125), 1.0);
        assert_eq!(step_scale(4, 1.25), 5.0);
        assert_eq!(step_scale(5, 1.0), 5.0);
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
    fn large_scales_by_half_pixels_and_keeps_elements_together() {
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
        // Scale 4.5 about the top-centre: no gap between the halves, and the
        // window taken up to the top margin.
        assert_eq!(sprites[0].dst.2, 540);
        assert_eq!(sprites[0].dst.0 + sprites[0].dst.2 as i32, sprites[1].dst.0);
        assert_eq!(sprites[0].dst.1, o.1 + DIALOGUE_MARGIN * 4);
        assert_eq!(texts[0].dst.2, 90);
    }

    #[test]
    fn a_slide_past_the_frame_edge_moves_one_way_and_settles() {
        // The battle's middle roster panel dropping out below the stage one
        // surface pixel at a time, under a command window of the same
        // composition, at the scale that rounds by half pixels.
        let frame = LayoutFrame::new(1708, 960, 1708);
        let o = frame.origin;
        let mut last: Option<((i32, i32), i32)> = None;
        let mut held = Vec::new();
        for dy in 0..=(300 - 164) * 4 {
            let mut sprites = vec![
                stage_quad(o, 4, 110, 82, 100, 60),
                quad(o.0 + 109 * 4, o.1 + 164 * 4 + dy, 102 * 4, 48 * 4),
            ];
            apply(
                UiLayoutPreset::WideLarge,
                UiGroup::Battle,
                &frame,
                &mut [&mut sprites],
            );
            let (window, panel) = ((sprites[0].dst.0, sprites[0].dst.1), sprites[1].dst.1);
            if let Some((w, p)) = last {
                // The panel only ever moves down, never back by a pixel.
                assert!(panel >= p, "panel at {dy}: {p} then {panel}");
                // The window gives way to the panel and never comes back
                // mid-slide.
                assert!(
                    window.1 <= w.1 && window.0 == w.0,
                    "window at {dy}: {w:?} then {window:?}"
                );
            }
            last = Some((window, panel));
            if 164 * 4 + dy >= 240 * 4 {
                held.push(window);
            }
        }
        // Once the panel has left the stage the window stands still.
        assert!(held.windows(2).all(|w| w[0] == w[1]));
        // And the panel keeps sliding out of the frame, not held at its edge.
        let (_, panel) = last.unwrap();
        assert!(panel > o.1 + 240 * 4);

        // A chip sliding in from past the stage's right edge moves nothing
        // else of its composition.
        let mut windows = std::collections::BTreeSet::new();
        for x in (230 * 4..=420 * 4).rev() {
            let mut sprites = vec![
                stage_quad(o, 4, 110, 140, 100, 60),
                quad(o.0 + x, o.1 + 100 * 4, 64 * 4, 20 * 4),
            ];
            apply(
                UiLayoutPreset::WideLarge,
                UiGroup::Battle,
                &frame,
                &mut [&mut sprites],
            );
            windows.insert(sprites[0].dst);
        }
        assert_eq!(windows.len(), 1, "{windows:?}");
    }

    #[test]
    fn a_piece_sliding_in_inside_the_stage_moves_nothing_else() {
        // A command chip coming up from the stage's bottom-right corner onto
        // its seat, wholly inside the stage the whole way: the composition
        // it lands in stays where it stands at rest.
        let frame = LayoutFrame::new(1708, 960, 1708);
        let o = frame.origin;
        let mut windows = std::collections::BTreeSet::new();
        for t in 0..=40 {
            let mut sprites = vec![
                stage_quad(o, 4, 110, 140, 100, 60),
                stage_quad(o, 4, 236 + t, 196 + t, 64, 20 - t / 3),
            ];
            apply(
                UiLayoutPreset::WideLarge,
                UiGroup::Battle,
                &frame,
                &mut [&mut sprites],
            );
            windows.insert(sprites[0].dst);
        }
        assert_eq!(windows.len(), 1, "{windows:?}");
    }

    /// The magic window's tabs stand on its list at every size, under every
    /// preset, and a command chip leaving across the list keeps its own
    /// place: the list's draws are named, not found by where they lie.
    #[test]
    fn the_magic_window_is_one_piece_and_a_chip_crossing_it_another() {
        use crate::battle_item_ui::{LIST_WINDOW, SPELL_SCREEN};
        for (preset, (w, h)) in [
            (UiLayoutPreset::Wide, (1280, 720)),
            (UiLayoutPreset::WideLarge, (1280, 720)),
            (UiLayoutPreset::WideLarge, (1920, 1080)),
            (UiLayoutPreset::WideLarge, (2560, 1080)),
        ] {
            let frame = LayoutFrame::new(w, h, w);
            let (o, s) = (frame.origin, frame.scale as i32);
            let (lx, ly, lw, lh) = LIST_WINDOW;
            let list = stage_quad(o, s, lx, ly, lw, lh);
            let tab = stage_quad(o, s, 250, 8, 64, 20);
            let chip = stage_quad(o, s, 200, 43, 60, 20);
            let alone = {
                let mut d = [chip];
                apply_glides(preset, UiGroup::Battle, &frame, &mut [&mut d], &[]);
                d[0].dst
            };
            let mut d = [list, tab, chip];
            let held = Glide::held(SPELL_SCREEN, glide_members(&d[..2]));
            apply_glides(preset, UiGroup::Battle, &frame, &mut [&mut d], &[held]);
            let [list, tab, chip] = d.map(|d| d.dst);
            assert_eq!(list.1, tab.1 + tab.3 as i32, "{preset:?} {w}x{h}");
            assert_eq!(chip, alone, "{preset:?} {w}x{h}");
            let margin = (SAFE_MARGIN * frame.scale as f32) as i32;
            assert!(tab.1 >= margin, "{preset:?} {w}x{h}: {tab:?}");
        }
    }

    /// The arts list stands between the breadcrumb trail and the command bar,
    /// touching neither, at every size; under *Wide* it keeps its seat.
    #[test]
    fn the_arts_list_clears_the_trail_and_the_bar() {
        use crate::arts_input::LIST_FRAME;
        for (preset, (w, h)) in [
            (UiLayoutPreset::Wide, (1280, 720)),
            (UiLayoutPreset::WideLarge, (1280, 720)),
            (UiLayoutPreset::WideLarge, (1920, 1080)),
        ] {
            let frame = LayoutFrame::new(w, h, w);
            let (o, s) = (frame.origin, frame.scale as i32);
            let [lx, ly, lw, lh] = LIST_FRAME;
            let seat = stage_quad(o, s, lx, ly, lw, lh);
            let mut d = [
                seat,
                stage_quad(o, s, 8, 8, 60, 20),
                stage_quad(o, s, 8, 188, 170, 20),
            ];
            let held = Glide::held(LIST_FRAME, glide_members(&d[..1]));
            apply_glides(preset, UiGroup::Battle, &frame, &mut [&mut d], &[held]);
            let [list, trail, bar] = d.map(|d| d.dst);
            assert!(trail.1 + trail.3 as i32 <= list.1, "{preset:?} {w}x{h}");
            assert!(list.1 + list.3 as i32 <= bar.1, "{preset:?} {w}x{h}");
            if preset == UiLayoutPreset::Wide {
                assert_eq!(list, seat.dst);
            }
        }
    }

    #[test]
    fn a_glide_between_rules_runs_from_one_place_to_the_other() {
        // A tab gliding from the command ring (the centre rule) up onto the
        // breadcrumb trail (the top-left rule) over sixteen frames.
        let frame = LayoutFrame::new(1708, 960, 1708);
        let o = frame.origin;
        let (from, to) = ((140, 88), (60, 8));
        let at = |e: i32| {
            (
                from.0 + (to.0 - from.0) * e / 16,
                from.1 + (to.1 - from.1) * e / 16,
            )
        };
        let place = |(x, y): (i32, i32), glide: bool| {
            let mut sprites = vec![stage_quad(o, 4, x, y, 64, 20)];
            let glides = [Glide {
                drawn: [x, y, 64, 20],
                from: [from.0, from.1, 64, 20],
                to: [to.0, to.1, 64, 20],
                members: Vec::new(),
                side: None,
            }];
            let spec = LayoutSpec::builtin(UiLayoutPreset::WideLarge);
            let glides: &[Glide] = if glide { &glides } else { &[] };
            apply_glides_spec(spec, UiGroup::Battle, &frame, &mut [&mut sprites], glides);
            (sprites[0].dst.0, sprites[0].dst.1)
        };
        // It leaves where the ring's rule draws it and lands where the
        // trail's does.
        assert_eq!(place(at(0), true), place(at(0), false));
        assert_eq!(place(at(16), true), place(at(16), false));
        // In between it moves one way, by steps of a size: no jump where it
        // crosses from one rule's region into the other's.
        let path: Vec<(i32, i32)> = (0..=16).map(|e| place(at(e), true)).collect();
        let steps: Vec<(i32, i32)> = path
            .windows(2)
            .map(|w| (w[1].0 - w[0].0, w[1].1 - w[0].1))
            .collect();
        assert!(steps.iter().all(|s| s.0 <= 0 && s.1 <= 0), "{path:?}");
        let (lo, hi) = (
            steps.iter().map(|s| s.0).min().unwrap(),
            steps.iter().map(|s| s.0).max().unwrap(),
        );
        assert!(hi - lo <= 2, "{steps:?}");
        // Unnamed, it jumps where it changes rule.
        let bare: Vec<i32> = (0..=16).map(|e| place(at(e), false).0).collect();
        assert!(bare.windows(2).any(|w| w[0] - w[1] > -lo + 40), "{bare:?}");
    }

    /// The shop's Point Card toast over both columns (a `Modal` window)
    /// moves whole, as one element, and leaves the columns where they stand
    /// without it.
    #[test]
    fn a_modal_window_moves_whole_and_joins_no_column() {
        let frame = LayoutFrame::new(1280, 720, 1280);
        let o = frame.origin;
        let s = frame.scale as i32;
        let win = |r: [i32; 4], role| WindowElement {
            drawn: r,
            home: r,
            role,
            reach: None,
            side: None,
        };
        let (left, right, toast) = ([6, 38, 122, 174], [130, 38, 183, 119], [60, 100, 200, 30]);
        // Each window drawn as 32-pixel tiles; the toast's tiles over both.
        let tiles = |r: [i32; 4]| -> Vec<[i32; 4]> {
            let mut out = Vec::new();
            let mut y = r[1];
            while y < r[1] + r[3] {
                let h = 32.min(r[1] + r[3] - y);
                let mut x = r[0];
                while x < r[0] + r[2] {
                    let w = 32.min(r[0] + r[2] - x);
                    out.push([x, y, w, h]);
                    x += w;
                }
                y += h;
            }
            out
        };
        let run = |ws: &[WindowElement], with_toast: bool| {
            let mut rects: Vec<(usize, [i32; 4])> = Vec::new();
            for (i, r) in [left, right].iter().enumerate() {
                rects.extend(tiles(*r).into_iter().map(|t| (i, t)));
            }
            if with_toast {
                rects.extend(tiles(toast).into_iter().map(|t| (2, t)));
            }
            let mut sprites: Vec<TextDraw> = rects
                .iter()
                .map(|(_, [x, y, w, h])| stage_quad(o, s, *x, *y, *w, *h))
                .collect();
            let before = sprites.clone();
            apply_windows(
                UiLayoutPreset::WideLarge,
                UiGroup::Shop,
                &frame,
                &mut [&mut sprites],
                ws,
            );
            (rects, before, sprites)
        };
        let plain = [win(left, WindowRole::Open), win(right, WindowRole::Open)];
        let (_, _, alone) = run(&plain, false);
        let with = [
            win(left, WindowRole::Open),
            win(right, WindowRole::Open),
            win(toast, WindowRole::Modal),
        ];
        let (rects, before, placed) = run(&with, true);
        // The columns stand where they stood without the toast.
        for k in 0..alone.len() {
            assert_eq!(placed[k].dst, alone[k].dst, "column tile {k} moved");
        }
        // The toast's tiles keep their spacing: one shift and one scale.
        let toast_tiles: Vec<(TextDraw, TextDraw)> = rects
            .iter()
            .zip(before.iter().zip(&placed))
            .filter(|((i, _), _)| *i == 2)
            .map(|(_, (b, a))| (*b, *a))
            .collect();
        let (b0, a0) = toast_tiles[0];
        let k = a0.dst.2 as f32 / b0.dst.2 as f32;
        for (b, a) in &toast_tiles {
            let want_x = a0.dst.0 as f32 + (b.dst.0 - b0.dst.0) as f32 * k;
            let want_y = a0.dst.1 as f32 + (b.dst.1 - b0.dst.1) as f32 * k;
            assert!(
                (a.dst.0 as f32 - want_x).abs() <= 1.0 && (a.dst.1 as f32 - want_y).abs() <= 1.0,
                "the toast parts: {:?} from {:?}",
                a.dst,
                b.dst
            );
        }
    }

    #[test]
    fn leaving_and_parked_windows_leave_the_open_screen_in_place() {
        let frame = LayoutFrame::new(1708, 960, 1708);
        let o = frame.origin;
        let open = WindowElement {
            drawn: [16, 16, 120, 110],
            home: [16, 16, 120, 110],
            role: WindowRole::Open,
            reach: None,
            side: None,
        };
        let draws = |ws: &[WindowElement], extra: &[[i32; 4]]| {
            let mut sprites = vec![stage_quad(o, 4, 16, 16, 120, 110)];
            for [x, y, w, h] in extra {
                sprites.push(stage_quad(o, 4, *x, *y, *w, *h));
            }
            apply_windows(
                UiLayoutPreset::WideLarge,
                UiGroup::Menu,
                &frame,
                &mut [&mut sprites],
                ws,
            );
            sprites[0].dst
        };
        let alone = draws(&[open], &[]);
        // A window of the screen a press left, sliding out toward the stage's
        // bottom: its home is the whole stage's height, which would drop the
        // open screen's scale were the two one composition.
        for y in [8, 60, 120, 200] {
            let leaving = WindowElement {
                drawn: [136, y, 176, 228],
                home: [136, 8, 176, 228],
                role: WindowRole::Leaving,
                reach: None,
                side: None,
            };
            assert_eq!(draws(&[open, leaving], &[[136, y, 176, 228]]), alone);
        }
        // Windows parked for a screen not dispatched yet, drawing nothing:
        // not part of the screen.
        let parked = WindowElement {
            drawn: [6, 232, 308, 124],
            home: [6, 8, 308, 228],
            role: WindowRole::Parked,
            reach: None,
            side: None,
        };
        assert_eq!(draws(&[open, parked], &[]), alone);
        // A window mid-slide counts where it rests: the column holds still
        // under it from its first frame in to its last.
        let mut placed = std::collections::BTreeSet::new();
        for x in (-120..=16).step_by(4) {
            let sliding = WindowElement {
                drawn: [x, 130, 120, 60],
                home: [16, 130, 120, 60],
                role: WindowRole::Open,
                reach: None,
                side: None,
            };
            let mut sprites = vec![
                stage_quad(o, 4, 16, 16, 120, 110),
                stage_quad(o, 4, x.max(0), 130, (x + 120).min(120), 60),
            ];
            apply_windows(
                UiLayoutPreset::WideLarge,
                UiGroup::Menu,
                &frame,
                &mut [&mut sprites],
                &[open, sliding],
            );
            placed.insert(sprites[0].dst);
        }
        assert_eq!(placed.len(), 1, "{placed:?}");
    }

    #[test]
    fn a_screen_measured_whole_holds_still_while_its_windows_slide_in() {
        // A window rising from under the stage's bottom into a screen too
        // tall for the larger scale at rest, clipped to the stage as the
        // hosts draw it: measured whole it is the screen at rest from its
        // first frame in; measured clipped the screen took the larger scale
        // until the window had nearly landed.
        let frame = LayoutFrame::new(1708, 960, 1708);
        let o = frame.origin;
        let window = |y: i32, role| WindowElement {
            drawn: [16, y, 120, 100],
            home: [16, 124, 120, 100],
            role,
            reach: None,
            side: None,
        };
        let top = WindowElement {
            drawn: [16, 4, 120, 100],
            home: [16, 4, 120, 100],
            role: WindowRole::Open,
            reach: None,
            side: None,
        };
        let place = |y: i32, measured: bool| {
            let whole = vec![
                stage_quad(o, 4, 16, 4, 120, 100),
                stage_quad(o, 4, 16, y, 120, 100),
            ];
            let mut clipped = whole.clone();
            crate::pause_menu::clip_to_stage(&mut clipped, o, 4);
            let windows = [top, window(y, WindowRole::Open)];
            let measure = Measure {
                unclipped: &[&whole],
                ..Measure::default()
            };
            let spec = LayoutSpec::builtin(UiLayoutPreset::WideLarge);
            let measure = if measured {
                measure
            } else {
                Measure::default()
            };
            apply_windows_spec(
                spec,
                UiGroup::Menu,
                &frame,
                &mut [&mut clipped],
                measure,
                &windows,
            );
            clipped[0].dst
        };
        let measured: std::collections::BTreeSet<_> = (124..=240).map(|y| place(y, true)).collect();
        assert_eq!(measured.len(), 1, "{measured:?}");
        let clipped: std::collections::BTreeSet<_> = (124..=240).map(|y| place(y, false)).collect();
        assert!(
            clipped.len() > 1,
            "the clipped measure moves it: {clipped:?}"
        );
    }

    #[test]
    fn a_hand_bobbing_past_its_window_moves_nothing() {
        // The pause menu's hand pointing at a row of a window on the frame's
        // margin, bobbing a pixel at a time out past the window's edge.
        let frame = LayoutFrame::new(1708, 960, 1708);
        let o = frame.origin;
        let windows = [WindowElement {
            drawn: [6, 34, 96, 54],
            home: [6, 34, 96, 54],
            role: WindowRole::Open,
            reach: None,
            side: None,
        }];
        let mut placed = std::collections::BTreeSet::new();
        for x in -2..=6 {
            let mut sprites = vec![
                stage_quad(o, 4, 6, 34, 96, 54),
                stage_quad(o, 4, x, 42, 16, 16),
            ];
            apply_windows(
                UiLayoutPreset::WideLarge,
                UiGroup::Menu,
                &frame,
                &mut [&mut sprites],
                &windows,
            );
            placed.insert(sprites[0].dst);
        }
        assert_eq!(placed.len(), 1, "{placed:?}");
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
        // Scale 4.5 about the top-centre: the pieces still abut, at the top
        // margin.
        assert_eq!(draws[0].dst.0 + draws[0].dst.2 as i32, draws[1].dst.0);
        assert_eq!(draws[1].dst.0 + draws[1].dst.2 as i32, draws[2].dst.0);
        assert_eq!(draws[0].dst.1, o.1 + DIALOGUE_MARGIN * 4);
        assert_eq!(draws[0].dst.3, 40 * 9 / 2);
        // The lower window grows up from the bottom edge, to its margin.
        assert_eq!(
            draws[3].dst.1 + draws[3].dst.3 as i32,
            o.1 + (240 - DIALOGUE_MARGIN) * 4
        );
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
    fn a_layout_file_replaces_the_groups_it_names() {
        let text = r#"
            [wide.battle]
            join = "overlap"
            [[wide.battle.rules]]
            name = "all-left"
            h = "left"
            v = "top"
            scale = 1.0
        "#;
        let file = LayoutFile::from_toml(text).expect("parses");
        let mut i = Installed {
            file: Some(file),
            ..Default::default()
        };
        i.rebuild();
        let set = i.effective.expect("a custom set");
        assert_eq!(set.wide.battle.rules.len(), 1);
        assert_eq!(set.wide.battle.rules[0].name, "all-left");
        // Groups the file leaves out keep the shipped rules.
        let shipped = LayoutSpec::builtin(UiLayoutPreset::Wide);
        assert_eq!(set.wide.dialogue, shipped.dialogue);
        assert_eq!(
            &set.wide_large,
            LayoutSpec::builtin(UiLayoutPreset::WideLarge)
        );
        // The custom rule places by its own anchor.
        let frame = LayoutFrame::new(1708, 960, 1708);
        let o = frame.origin;
        let mut d = vec![stage_quad(o, 4, 200, 100, 40, 20)];
        apply_spec(&set.wide, UiGroup::Battle, &frame, &mut [&mut d]);
        let e = (frame.extra * 4.0).round() as i32;
        assert_eq!(d[0].dst.0, o.0 + 200 * 4 - e);
        // A misspelled preset or group is refused, not ignored.
        assert!(LayoutFile::from_toml("[wide.batle]\njoin = \"overlap\"").is_err());
        // A misspelled key inside a rule loads, and is named for the log.
        let text = "[[wide.battle.rules]]\nname = \"a\"\nscal = 2.0\n";
        assert!(LayoutFile::from_toml(text).is_ok());
        let ignored = LayoutFile::ignored_keys(text);
        assert_eq!(ignored.len(), 1);
        assert!(ignored[0].starts_with("wide.battle.rules[0].scal:"));
    }

    /// The pack validator's key lists (`ui_layout_keys`) are this module's
    /// serde fields, so a key added here is never reported as unknown.
    #[test]
    fn the_validators_layout_keys_are_the_serde_fields() {
        use legaia_expansion_format::ui_layout_keys as k;
        let keys = |v: toml::Value| -> Vec<String> {
            let mut out: Vec<String> = v.as_table().unwrap().keys().cloned().collect();
            out.sort();
            out
        };
        let sorted = |s: &[&str]| -> Vec<String> {
            let mut out: Vec<String> = s.iter().map(|x| x.to_string()).collect();
            out.sort();
            out
        };
        let rule = LayoutRule {
            pull_unscaled: Some(1.0),
            snap: Some(1),
            keep: Some([0, 0, 1, 1]),
            ..Default::default()
        };
        assert_eq!(
            keys(toml::Value::try_from(&rule).unwrap()),
            sorted(k::RULE_FIELDS)
        );
        let group = GroupRules {
            rules: vec![rule],
            ..Default::default()
        };
        assert_eq!(
            keys(toml::Value::try_from(&group).unwrap()),
            sorted(k::GROUP_FIELDS)
        );
        let spec = LayoutSpec::default();
        assert_eq!(
            keys(toml::Value::try_from(&spec).unwrap()),
            sorted(k::GROUP_KEYS)
        );
        let file = LayoutFile::default();
        let mut presets = keys(toml::Value::try_from(&file).unwrap());
        presets.push("wide-large".into());
        presets.sort();
        assert_eq!(presets, sorted(k::PRESET_KEYS));
    }

    #[test]
    fn menu_windows_part_whole_and_scale_only_where_there_is_room() {
        let windows = [
            WindowElement {
                drawn: [16, 16, 120, 120],
                home: [16, 16, 120, 120],
                role: WindowRole::Open,
                reach: None,
                side: None,
            },
            WindowElement {
                drawn: [136, 8, 168, 226],
                home: [136, 8, 168, 226],
                role: WindowRole::Open,
                reach: None,
                side: None,
            },
        ];
        // Each window's fill as abutting 32-pixel tiles, as the menus draw.
        let tiles = |o: (i32, i32), w: &WindowElement| -> Vec<TextDraw> {
            let [x, y, ww, hh] = w.drawn;
            (0..ww / 8)
                .map(|i| stage_quad(o, 4, x + i * 8, y, 8, hh))
                .collect()
        };
        // A surface exactly the stage's height: no room for an eighth more.
        let tight = LayoutFrame::new(1708, 960, 1708);
        let o = tight.origin;
        let (mut a, mut b) = (tiles(o, &windows[0]), tiles(o, &windows[1]));
        let (a0, b0) = (a.clone(), b.clone());
        apply_windows(
            UiLayoutPreset::WideLarge,
            UiGroup::Menu,
            &tight,
            &mut [&mut a, &mut b],
            &windows,
        );
        let shift = a[0].dst.0 - a0[0].dst.0;
        assert!(shift < 0, "the left column parts left");
        assert!(
            a.iter()
                .zip(&a0)
                .all(|(n, w)| n.dst.0 - w.dst.0 == shift && n.dst.2 == w.dst.2)
        );
        assert!(b.iter().zip(&b0).all(|(n, w)| n.dst.0 - w.dst.0 == -shift));
        // A 1080-line surface holds the scale.
        let roomy = LayoutFrame::new(1920, 1080, 1920);
        let o = roomy.origin;
        let (mut a, mut b) = (tiles(o, &windows[0]), tiles(o, &windows[1]));
        apply_windows(
            UiLayoutPreset::WideLarge,
            UiGroup::Menu,
            &roomy,
            &mut [&mut a, &mut b],
            &windows,
        );
        assert_eq!(
            a[0].dst.2, 36,
            "an eighth larger, at 4.5 pixels a stage pixel"
        );
        let left_end = a.iter().map(|d| d.dst.0 + d.dst.2 as i32).max().unwrap();
        let right_start = b.iter().map(|d| d.dst.0).min().unwrap();
        assert!(left_end < right_start, "the columns clear each other");
        // The root list alone would fit a 720-line surface at the larger
        // scale; the pages it opens would not, so neither takes it.
        let hd = LayoutFrame::new(1280, 720, 1280);
        let root = [
            WindowElement {
                drawn: [16, 16, 120, 100],
                home: [16, 16, 120, 100],
                ..windows[0]
            },
            WindowElement {
                drawn: [136, 16, 168, 190],
                home: [136, 16, 168, 190],
                ..windows[1]
            },
        ];
        let o = hd.origin;
        let (mut a, mut b) = (tiles(o, &root[0]), tiles(o, &root[1]));
        let a0 = a.clone();
        apply_windows(
            UiLayoutPreset::WideLarge,
            UiGroup::Menu,
            &hd,
            &mut [&mut a, &mut b],
            &root,
        );
        assert_eq!(a[0].dst.2, a0[0].dst.2, "the root keeps its pages' scale");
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
