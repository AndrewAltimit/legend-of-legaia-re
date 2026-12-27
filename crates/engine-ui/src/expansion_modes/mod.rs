//! The expansion game modes' screens: the instance picker, each mode's
//! table / board / course view, the quit prompt and the results card.
//!
//! These are the port's own screens, not retail ones, drawn in a flat
//! style: solid panels as flat [`ScreenPrim`]s and every label in the
//! dialog font. Both play hosts draw them from one composition - the prims
//! ride the screen-prim pass under the text layer
//! (`legaia_engine_screens::screen_layers`), the labels the text layer -
//! so a screen cannot differ between the native window and the browser
//! page.
//!
//! Everything is laid out in the 320x240 stage. [`mode_screen_prims`] and
//! [`mode_screen_texts`] run the same composition and keep their half of
//! it; a panel's geometry never depends on a label's measured width, which
//! is what lets the prim half build without a font.
//!
//! The trading-card screens (binder, boosters, dealer, deck builder) are
//! [`binder`]'s, drawn the same way; a Grid Duel card's art box stays a
//! frame. The pack item screen (shops and the pack bag) is [`items`]'s.

mod binder;
mod cards;
pub mod chrome;
mod duel;
mod golf;
mod hunt;
mod items;
pub mod netplay;
pub mod party;
mod poker;
mod race;

use legaia_engine_expansion::modes::{ModeSource, ModeStage, PackModeSeat};
use legaia_engine_modes::active::{ActiveMode, ModeEntry, ModeKind, ModeView, score_unit};
use legaia_engine_modes::session::Placement;
use legaia_render_kernels::screen_prim::{FlatQuad, ScreenPrim, line_quad};

use crate::TextDraw;

pub use binder::{
    CardScreenView, PortraitRef, card_screen_prims, card_screen_strings, card_screen_texts,
    card_toast_texts,
};
pub use items::{
    ItemCompareView, ItemMemberView, ItemRowView, ItemScreenView, item_screen_prims,
    item_screen_strings, item_screen_texts,
};

/// Stage width.
pub const STAGE_W: i32 = 320;
/// Stage height.
pub const STAGE_H: i32 = 240;
/// The highest a banner over the world sits.
const STAGE_BANNER_Y: i32 = 52;
/// Where a duel's reaction-shot banner sits.
const REACTION_BANNER_Y: i32 = 196;
/// One text line's pitch.
pub const LINE: i32 = 14;
/// The top of the in-world HUDs' bottom band (golf's power meter, a race's
/// boost gauge and power-up slot): nothing the screens lay over a mode -
/// the card toasts - comes below it.
pub const MODE_HUD_BOTTOM_BAND: i32 = 186;

/// The ordering-table bucket the first prim links at; each later prim
/// links one bucket nearer, so the list draws in the order it is built.
const OT_BASE: u32 = 0x2000;

/// The same for a composition drawn over another one ([`Canvas::over`]): in
/// front of every prim the other links.
const OVER_OT_BASE: u32 = 0x40;

/// Colours, RGBA bytes.
pub(crate) mod ink {
    pub const BACKDROP: [u8; 4] = [14, 20, 30, 255];
    pub const BAR: [u8; 4] = [8, 12, 20, 255];
    pub const PANEL: [u8; 4] = [26, 34, 52, 255];
    pub const PANEL_EDGE: [u8; 4] = [104, 124, 158, 255];
    pub const HIGHLIGHT: [u8; 4] = [236, 184, 64, 255];
    pub const SELECT: [u8; 4] = [52, 72, 112, 255];
    pub const FELT: [u8; 4] = [22, 92, 58, 255];
    pub const FELT_EDGE: [u8; 4] = [104, 68, 34, 255];
    pub const SHADE: [u8; 4] = [0, 0, 0, 150];
}

/// Text colours.
pub(crate) mod pen {
    pub const WHITE: [f32; 4] = [0.92, 0.92, 0.92, 1.0];
    pub const DIM: [f32; 4] = [0.58, 0.62, 0.68, 1.0];
    /// A row that can be picked and is not under the cursor.
    pub const SOFT: [f32; 4] = [0.78, 0.80, 0.84, 1.0];
    pub const GOLD: [f32; 4] = [0.93, 0.74, 0.26, 1.0];
    pub const RED: [f32; 4] = [0.86, 0.18, 0.16, 1.0];
    pub const INK: [f32; 4] = [0.08, 0.08, 0.10, 1.0];
    pub const GREEN: [f32; 4] = [0.45, 0.85, 0.50, 1.0];
}

/// How a label sits on its pen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Centre,
    Right,
}

/// One label of the composition: the text, its pen in stage pixels (the
/// top of the line, `x` where `align` anchors it) and its colour.
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub text: String,
    pub x: i32,
    pub y: i32,
    pub color: [f32; 4],
    pub align: Align,
    /// The width of the box the label sits in, stage pixels, when it has
    /// one: the box spans `max_w` pixels from `x` the way `align` anchors
    /// it (rightward from a left pen, leftward from a right pen, both ways
    /// from a centred one). A label measured wider than its box is cut and
    /// marked `..` ([`fit_text`]), so a long name never runs into the label
    /// beside it or off a plate.
    pub max_w: Option<i32>,
}

impl Label {
    /// The label's box `(left, right)` in stage pixels, when it has one.
    pub fn span(&self) -> Option<(i32, i32)> {
        let w = self.max_w?;
        Some(match self.align {
            Align::Left => (self.x, self.x + w),
            Align::Centre => (self.x - w / 2, self.x + w - w / 2),
            Align::Right => (self.x - w, self.x),
        })
    }
}

/// The composition both halves come from.
#[derive(Debug, Default)]
pub(crate) struct Canvas {
    pub prims: Vec<ScreenPrim>,
    pub labels: Vec<Label>,
    over: bool,
}

impl Canvas {
    /// A composition drawn over another screen's: its panels cover the
    /// screen's own, whichever list comes first.
    pub fn over() -> Self {
        Self {
            over: true,
            ..Self::default()
        }
    }

    fn next_ot(&self) -> u32 {
        let base = if self.over { OVER_OT_BASE } else { OT_BASE };
        base.saturating_sub(self.prims.len() as u32).max(2)
    }

    /// A solid rect. A colour with alpha below 255 blends at half
    /// (`ABR 0`).
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 4]) {
        if w <= 0 || h <= 0 {
            return;
        }
        let p = |x: i32, y: i32| (x.clamp(-1024, 1024) as i16, y.clamp(-1024, 1024) as i16);
        let ot = self.next_ot();
        self.prims.push(ScreenPrim::Flat(FlatQuad {
            xy: [p(x, y), p(x + w, y), p(x, y + h), p(x + w, y + h)],
            color: c,
            gouraud: None,
            semi_transparent: c[3] < 255,
            abr_mode: 0,
            ot_index: ot,
            depth: None,
        }));
    }

    /// A one-pixel outline.
    pub fn outline(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 4]) {
        self.rect(x, y, w, 1, c);
        self.rect(x, y + h - 1, w, 1, c);
        self.rect(x, y + 1, 1, h - 2, c);
        self.rect(x + w - 1, y + 1, 1, h - 2, c);
    }

    /// A filled panel with an outline.
    pub fn panel(&mut self, x: i32, y: i32, w: i32, h: i32, fill: [u8; 4], edge: [u8; 4]) {
        self.rect(x, y, w, h, fill);
        self.outline(x, y, w, h, edge);
    }

    /// A solid quad on four corners in `POLY_F4` order (top-left,
    /// top-right, bottom-left, bottom-right of the unrotated shape).
    pub fn quad(&mut self, xy: [(f32, f32); 4], c: [u8; 4]) {
        let ot = self.next_ot();
        let p = |(x, y): (f32, f32)| (x.round() as i16, y.round() as i16);
        self.prims.push(ScreenPrim::Flat(FlatQuad {
            xy: xy.map(p),
            color: c,
            gouraud: None,
            semi_transparent: c[3] < 255,
            abr_mode: 0,
            ot_index: ot,
            depth: None,
        }));
    }

    /// A one-pixel line.
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), c: [u8; 4]) {
        let ot = self.next_ot();
        if let Some(q) = line_quad(a, b, c, c[3] < 255, 0, ot) {
            self.prims.push(ScreenPrim::Flat(q));
        }
    }

    /// A small square marker centred on `(x, y)`.
    pub fn dot(&mut self, x: i32, y: i32, r: i32, c: [u8; 4]) {
        self.rect(x - r, y - r, 2 * r + 1, 2 * r + 1, c);
    }

    pub fn text(&mut self, text: impl Into<String>, x: i32, y: i32, color: [f32; 4]) {
        self.label(text, x, y, color, Align::Left);
    }

    pub fn text_centre(&mut self, text: impl Into<String>, x: i32, y: i32, color: [f32; 4]) {
        self.label(text, x, y, color, Align::Centre);
    }

    pub fn text_right(&mut self, text: impl Into<String>, x: i32, y: i32, color: [f32; 4]) {
        self.label(text, x, y, color, Align::Right);
    }

    /// A panel that opens over a list. Labels draw over every panel, so the
    /// ones on the lines it covers, across `span` (`x`, `w`), come off.
    pub fn popup(&mut self, (x, y, w, h): (i32, i32, i32, i32), span: (i32, i32)) {
        self.labels.retain(|l| {
            let across = l.x >= span.0 && l.x <= span.0 + span.1;
            !(across && l.y + LINE > y && l.y < y + h)
        });
        self.panel(x, y, w, h, [16, 22, 36, 255], ink::HIGHLIGHT);
    }

    /// A label held to a box `w` pixels wide (see [`Label::max_w`]).
    pub fn text_in(
        &mut self,
        text: impl Into<String>,
        x: i32,
        y: i32,
        w: i32,
        color: [f32; 4],
        align: Align,
    ) {
        self.labels.push(Label {
            text: text.into(),
            x,
            y,
            color,
            align,
            max_w: Some(w.max(0)),
        });
    }

    fn label(&mut self, text: impl Into<String>, x: i32, y: i32, color: [f32; 4], align: Align) {
        self.labels.push(Label {
            text: text.into(),
            x,
            y,
            color,
            align,
            max_w: None,
        });
    }
}

/// What the mode seat shows this frame.
#[derive(Debug, Clone, Copy)]
pub enum ModeScreen<'a> {
    /// The instance list.
    Picker {
        /// "Sample modes" / "Practice modes".
        heading: &'a str,
        entries: &'a [ModeEntry],
        cursor: usize,
        error: Option<&'a str>,
    },
    /// A session in play.
    Playing {
        mode: &'a ActiveMode,
        /// Recent event lines, newest last.
        log: &'a [String],
        quit_prompt: bool,
        /// The rules are up before the first frame of play.
        briefing: bool,
    },
    /// A golf round or race played in the world on its pack map: the field
    /// draws under it, so this is only the HUD - the hole and scorecard or
    /// the lap and place, the power meter or boost gauge, the stage's banner
    /// - over a clear stage.
    InWorld {
        mode: &'a ActiveMode,
        log: &'a [String],
        quit_prompt: bool,
        /// The rules are up before the first frame of play.
        briefing: bool,
        /// The stage's banner ("Birdie!", "Lap 2", the countdown).
        banner: Option<&'a str>,
        /// A duel table's reaction shot is up: the HUD steps aside.
        outro: bool,
    },
    /// A finished (or quit) session.
    Results {
        name: &'a str,
        kind: ModeKind,
        rows: &'a [Placement],
        granted: &'a [String],
        completed: bool,
        /// The local player's seat (the highlighted "You" row).
        local_seat: usize,
        /// Each seat's player name (empty offline: "Seat N").
        seat_names: &'a [String],
        /// Over the world (a duel at a table): no backdrop, and while
        /// `holding` only the stage's banner - the reaction shot plays
        /// first.
        over_world: bool,
        holding: bool,
        banner: Option<&'a str>,
        /// Each seat's name ("You", a table NPC's); empty reads "Seat N".
        names: &'a [String],
    },
}

/// The screen's flat prims, in stage pixels, in draw order.
pub fn mode_screen_prims(screen: &ModeScreen<'_>) -> Vec<ScreenPrim> {
    compose(screen).prims
}

/// The screen's labels as text draws, in stage pixels.
pub fn mode_screen_texts(font: &legaia_font::Font, screen: &ModeScreen<'_>) -> Vec<TextDraw> {
    labels_to_draws(font, &compose(screen).labels)
}

/// The labels of [`mode_screen_texts`] as plain strings, in draw order -
/// for tests and for a host reading the screen as text.
pub fn mode_screen_strings(screen: &ModeScreen<'_>) -> Vec<String> {
    compose(screen).labels.into_iter().map(|l| l.text).collect()
}

/// The screen's labels unmeasured, in draw order: for a host that sets
/// them in a font of its own rather than the dialog font (the modes page,
/// which runs with no disc).
pub fn mode_screen_labels(screen: &ModeScreen<'_>) -> Vec<Label> {
    compose(screen).labels
}

/// The seat's screen: the picker, the session in play (its in-world HUD
/// while the seat stages it on a pack map) or the results card. The one
/// projection of a [`PackModeSeat`] both play hosts and the World-free
/// modes page draw from.
pub fn seat_screen(seat: &PackModeSeat) -> ModeScreen<'_> {
    match &seat.stage {
        ModeStage::Picker {
            entries,
            cursor,
            error,
        } => ModeScreen::Picker {
            heading: match seat.source {
                ModeSource::Pack => "Pack modes",
                ModeSource::Builtin => "Practice modes",
            },
            entries,
            cursor: *cursor,
            error: error.as_deref(),
        },
        // Played on its pack map: the field draws the game, the screen only
        // its HUD.
        ModeStage::Playing { mode, quit_prompt } if seat.stage_frame.is_some() => {
            ModeScreen::InWorld {
                mode,
                log: &seat.log,
                quit_prompt: *quit_prompt,
                briefing: seat.briefing,
                banner: seat.stage_frame.as_ref().and_then(|f| f.banner.as_deref()),
                outro: seat
                    .stage_frame
                    .as_ref()
                    .and_then(|f| f.duel.as_ref())
                    .is_some_and(|d| d.outro),
            }
        }
        ModeStage::Playing { mode, quit_prompt } => ModeScreen::Playing {
            mode,
            log: &seat.log,
            quit_prompt: *quit_prompt,
            briefing: seat.briefing,
        },
        ModeStage::Results {
            name,
            kind,
            rows,
            granted,
            completed,
            local_seat,
            seat_names,
        } => ModeScreen::Results {
            name,
            kind: *kind,
            rows,
            granted,
            completed: *completed,
            local_seat: *local_seat,
            seat_names,
            // A duel at a table: the reaction shot, then the card over it.
            over_world: seat.stage_frame.is_some(),
            holding: seat.world_stage.holds_results(),
            banner: seat.stage_frame.as_ref().and_then(|f| f.banner.as_deref()),
            names: &seat.seat_names,
        },
    }
}

/// `text` as it fits `max_w` pixels in `font`: whole when it fits, else cut
/// at the longest prefix that leaves room for a `..` mark (trailing spaces
/// dropped), or nothing when not even the mark fits.
///
/// Lines of `text` are wordings of one label, longest first: the first that
/// fits is drawn, and the last is the one cut.
pub fn fit_text(font: &legaia_font::Font, text: &str, max_w: i32) -> String {
    let width = |s: &str| font.layout_ascii(s).advance_x as i32;
    if let Some(whole) = text.split('\n').find(|t| width(t) <= max_w) {
        return whole.to_string();
    }
    let text = text.rsplit('\n').next().unwrap_or(text);
    let mark = width("..");
    if mark > max_w {
        return String::new();
    }
    let mut cut: Vec<(usize, char)> = text.char_indices().collect();
    while let Some((i, _)) = cut.pop() {
        let head = text[..i].trim_end();
        if width(head) + mark <= max_w {
            return format!("{head}..");
        }
    }
    "..".to_string()
}

/// `name` behind `lead` as [`fit_text`] wordings: whole, else its last word
/// ("Keeper Odalric", "Odalric"), which tells rivals apart where a cut name
/// may not.
pub(crate) fn name_wordings(lead: &str, name: &str) -> String {
    match name.rsplit_once(' ') {
        Some((_, last)) if last.starts_with(char::is_alphabetic) => {
            format!("{lead}{name}\n{lead}{last}")
        }
        _ => format!("{lead}{name}"),
    }
}

pub(crate) fn labels_to_draws(font: &legaia_font::Font, labels: &[Label]) -> Vec<TextDraw> {
    let mut out = Vec::new();
    for l in labels {
        let fitted;
        let text = match l.max_w {
            Some(w) => {
                fitted = fit_text(font, &l.text, w);
                &fitted
            }
            None => &l.text,
        };
        let layout = font.layout_ascii(text);
        let w = layout.advance_x as i32;
        let x = match l.align {
            Align::Left => l.x,
            Align::Centre => l.x - w / 2,
            Align::Right => l.x - w,
        };
        out.extend(crate::text_draws_for(&layout, (x, l.y), l.color));
    }
    out
}

pub(crate) fn compose(screen: &ModeScreen<'_>) -> Canvas {
    let mut c = Canvas::default();
    let over_world = matches!(
        screen,
        ModeScreen::InWorld { .. }
            | ModeScreen::Results {
                over_world: true,
                ..
            }
    );
    if !over_world {
        c.rect(0, 0, STAGE_W, STAGE_H, ink::BACKDROP);
    }
    match *screen {
        ModeScreen::InWorld {
            mode,
            log,
            quit_prompt,
            briefing,
            banner,
            outro,
        } => {
            let top_band = match mode.view() {
                ModeView::Golf(v) => golf::hud(&mut c, mode, &v, log),
                ModeView::Race(v) => race::hud(&mut c, mode, &v),
                ModeView::Duel(v) => duel::hud(&mut c, mode, &v, outro),
                ModeView::Poker(v) => poker::hud(&mut c, mode, &v),
                _ => 0,
            };
            if let Some(text) = banner {
                if outro {
                    stage_banner_at(&mut c, text, REACTION_BANNER_Y)
                } else {
                    // Clear of the HUD's top band (a poker table's pot, a
                    // long scorecard).
                    stage_banner_at(&mut c, text, (top_band + 4).max(STAGE_BANNER_Y))
                }
            }
            rules_card(&mut c, mode, briefing, quit_prompt);
        }
        ModeScreen::Picker {
            heading,
            entries,
            cursor,
            error,
        } => {
            picker(&mut c, heading, entries, cursor, error);
            c = c.in_chrome();
        }
        ModeScreen::Playing {
            mode,
            log,
            quit_prompt,
            briefing,
        } => {
            header(&mut c, &mode.name, mode.kind().label());
            match mode.view() {
                ModeView::Poker(v) => poker::draw(&mut c, &v, mode, log),
                ModeView::Duel(v) => duel::draw(&mut c, mode, &v, log),
                ModeView::Golf(v) => golf::draw(&mut c, mode, &v, log),
                ModeView::Race(v) => race::draw(&mut c, mode, &v, log),
                ModeView::PropHunt(v) => hunt::draw(&mut c, mode, &v, log),
            }
            rules_card(&mut c, mode, briefing, quit_prompt);
        }
        ModeScreen::Results {
            over_world: true,
            holding: true,
            banner,
            ..
        } => {
            if let Some(text) = banner {
                stage_banner_at(&mut c, text, REACTION_BANNER_Y);
            }
        }
        ModeScreen::Results {
            name,
            kind,
            rows,
            granted,
            completed,
            local_seat,
            seat_names,
            over_world,
            names,
            ..
        } => {
            if over_world {
                // A shade over the table, lighter than the backdrop.
                c.rect(0, 0, STAGE_W, STAGE_H, [6, 8, 14, 140]);
            }
            results(
                &mut c, name, kind, rows, granted, completed, local_seat, seat_names, names,
            )
        }
    }
    c
}

/// The room a label needs in the dialog font, stage pixels: a little over
/// its average advance. For sizing a box by its words; the text layer still
/// measures and cuts what does not fit.
pub(crate) fn text_room(text: &str) -> i32 {
    text.chars().count() as i32 * 7
}

/// The title bar: the instance name and the mode kind.
pub(crate) fn header(c: &mut Canvas, name: &str, kind: &str) {
    c.rect(0, 0, STAGE_W, 16, ink::BAR);
    c.rect(0, 16, STAGE_W, 1, ink::PANEL_EDGE);
    // The right side's box first (a mode kind, or a screen's gold and
    // count), as wide as its words; the name takes the rest of the bar.
    let kind_w = text_room(kind).clamp(90, 190);
    c.text_in(
        name,
        6,
        1,
        STAGE_W - 12 - kind_w - 6,
        pen::GOLD,
        Align::Left,
    );
    c.text_in(kind, STAGE_W - 6, 1, kind_w, pen::DIM, Align::Right);
}

/// A banner across the stage at row `y`, over the world: under the HUD's
/// top band, or low for a duel's reaction shot, clear of the opponent's
/// face.
pub(crate) fn stage_banner_at(c: &mut Canvas, text: &str, y: i32) {
    let (w, h) = (240, 22);
    let x = (STAGE_W - w) / 2;
    c.panel(x, y, w, h, [10, 14, 24, 200], ink::HIGHLIGHT);
    c.text_in(text, STAGE_W / 2, y + 4, w - 8, pen::GOLD, Align::Centre);
}

/// The control hint bar along the bottom.
pub(crate) fn footer(c: &mut Canvas, hint: &str) {
    c.rect(0, STAGE_H - 15, STAGE_W, 15, ink::BAR);
    c.text_in(
        crate::prompt_words::prompt_words(hint),
        6,
        STAGE_H - 15,
        STAGE_W - 12,
        pen::DIM,
        Align::Left,
    );
}

/// Break `s` into lines of at most `width` characters on spaces; a word
/// longer than a line is cut across lines. The flat screens draw in the
/// dialog font, which averages about 6 stage pixels a character, so a
/// panel `w` pixels across fits about `w / 6.5` (and the room panel's
/// labels, which name players and rounds a pack chose, are wrapped rather
/// than run off the panel's edge).
pub(crate) fn wrap(s: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut out = Vec::new();
    let mut line = String::new();
    for word in s.split_whitespace() {
        let mut word = word;
        while word.chars().count() > width {
            if !line.is_empty() {
                out.push(std::mem::take(&mut line));
            }
            let cut = word
                .char_indices()
                .nth(width)
                .map_or(word.len(), |(i, _)| i);
            out.push(word[..cut].to_string());
            word = &word[cut..];
        }
        if word.is_empty() {
            continue;
        }
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

/// `s` cut to `width` characters, the cut marked with `..`.
pub(crate) fn clip(s: &str, width: usize) -> String {
    if s.chars().count() <= width {
        return s.to_string();
    }
    let mut t: String = s.chars().take(width.saturating_sub(2)).collect();
    t.push_str("..");
    t
}

/// The recent-event box.
pub(crate) fn log_box(c: &mut Canvas, x: i32, y: i32, w: i32, lines: usize, log: &[String]) {
    let h = lines as i32 * LINE + 4;
    c.panel(x, y, w, h, ink::PANEL, ink::PANEL_EDGE);
    let start = log.len().saturating_sub(lines);
    for (i, l) in log[start..].iter().enumerate() {
        let newest = start + i + 1 == log.len();
        c.text_in(
            l.clone(),
            x + 4,
            y + 1 + i as i32 * LINE,
            w - 8,
            if newest { pen::WHITE } else { pen::DIM },
            Align::Left,
        );
    }
}

/// The rules over the game: before the first frame of play (`briefing`),
/// and with the way out while it is paused (`paused`).
fn rules_card(c: &mut Canvas, mode: &ActiveMode, briefing: bool, paused: bool) {
    if !briefing && !paused {
        return;
    }
    let mut body: Vec<String> = (mode.rules().iter())
        .map(|l| crate::prompt_words::prompt_words(l))
        .collect();
    let hint = if briefing {
        body.push(crate::prompt_words::prompt_words(
            "Start: pause, read this again, or leave.",
        ));
        "Cross: play"
    } else {
        body.push("Nothing is won by leaving early.".into());
        "Cross: leave    Circle: keep playing"
    };
    let body: Vec<&str> = body.iter().map(String::as_str).collect();
    let title = if briefing {
        format!("How to play: {}", mode.kind().label())
    } else {
        "Paused - leave this game?".to_string()
    };
    modal(c, &title, &body, hint);
}

/// A centred dialog over a shade.
pub(crate) fn modal(c: &mut Canvas, title: &str, body: &[&str], hint: &str) {
    c.rect(0, 0, STAGE_W, STAGE_H, ink::SHADE);
    let h = 34 + body.len() as i32 * LINE + LINE;
    let (w, x) = (304, (STAGE_W - 304) / 2);
    let y = (STAGE_H - h) / 2;
    // Text draws over every panel, so what the box covers goes.
    c.labels.retain(|l| {
        let (left, right) = l.span().unwrap_or(match l.align {
            Align::Right => (l.x - 1, l.x),
            _ => (l.x, l.x + 1),
        });
        l.y + LINE <= y || l.y >= y + h || right <= x || left >= x + w
    });
    c.panel(x, y, w, h, ink::PANEL, ink::HIGHLIGHT);
    c.text_in(title, STAGE_W / 2, y + 4, w - 8, pen::GOLD, Align::Centre);
    for (i, line) in body.iter().enumerate() {
        c.text_in(
            *line,
            STAGE_W / 2,
            y + 22 + i as i32 * LINE,
            w - 8,
            pen::WHITE,
            Align::Centre,
        );
    }
    c.text_in(
        crate::prompt_words::prompt_words(hint),
        STAGE_W / 2,
        y + h - LINE - 4,
        w - 8,
        pen::DIM,
        Align::Centre,
    );
}

fn picker(
    c: &mut Canvas,
    heading: &str,
    entries: &[ModeEntry],
    cursor: usize,
    error: Option<&str>,
) {
    // Eight rows leave room under the list for what the focused mode is.
    const ROWS: usize = 8;
    // A list longer than its panel says where in it the cursor is.
    let long = entries.len() > ROWS;
    let place = format!("{heading}  {}/{}", cursor + 1, entries.len());
    header(c, "Game modes", if long { &place } else { heading });
    let (x, w) = (40, 240);
    let top = 30;
    let first = cursor.saturating_sub(ROWS - 1);
    if entries.is_empty() {
        c.text_centre("No modes to play.", STAGE_W / 2, top + 20, pen::DIM);
    }
    let shown = entries.len().min(ROWS);
    c.panel(
        x,
        top,
        w,
        shown.max(1) as i32 * 16 + 6,
        ink::PANEL,
        ink::PANEL_EDGE,
    );
    for (row, (i, e)) in entries
        .iter()
        .enumerate()
        .skip(first)
        .take(ROWS)
        .enumerate()
    {
        let y = top + 3 + row as i32 * 16;
        let on = i == cursor;
        if on {
            c.rect(x + 2, y, w - 4, 16, ink::SELECT);
            c.rect(x + 2, y, 3, 16, ink::HIGHLIGHT);
        }
        // Every row is playable: the name stays white off the cursor (dim
        // read as greyed out), and the cursor is the fill and the bar.
        c.text(e.name.clone(), x + 10, y + 1, pen::WHITE);
        c.text_right(
            e.kind.label(),
            x + w - 8,
            y + 1,
            if on { pen::GOLD } else { pen::DIM },
        );
    }
    // An arrow at each end that has more rows behind it.
    let bottom = top + shown.max(1) as i32 * 16 + 6;
    let mid = x + w / 2;
    for i in 0..4 {
        if first > 0 {
            c.rect(mid - 1 - i, top - 6 + i, 2 * i + 2, 1, ink::HIGHLIGHT);
        }
        if first + ROWS < entries.len() {
            c.rect(mid - 1 - i, bottom + 5 - i, 2 * i + 2, 1, ink::HIGHLIGHT);
        }
    }
    // What the focused mode is, under the list: the names are a pack's own
    // ("Practice Barn"), and the kind column alone says little.
    if let Some(e) = entries.get(cursor) {
        let below = bottom + 8;
        // Clear of the error line's seat; a full list leaves no room.
        let fits = ((STAGE_H - 34 - below) / LINE).clamp(0, 2) as usize;
        for (i, line) in wrap(e.kind.blurb(), (w / 6) as usize)
            .into_iter()
            .take(fits)
            .enumerate()
        {
            c.text_centre(line, STAGE_W / 2, below + i as i32 * LINE, pen::DIM);
        }
    }
    if let Some(err) = error {
        c.text_centre(err, STAGE_W / 2, STAGE_H - 34, pen::RED);
    }
    footer(c, "Up/Down: choose   Cross: play   Circle: back");
}

fn place_label(place: u8) -> String {
    match place {
        1 => "1st".into(),
        2 => "2nd".into(),
        3 => "3rd".into(),
        n => format!("{n}th"),
    }
}

#[allow(clippy::too_many_arguments)]
fn results(
    c: &mut Canvas,
    name: &str,
    kind: ModeKind,
    rows: &[Placement],
    granted: &[String],
    completed: bool,
    me: usize,
    names: &[String],
    table_names: &[String],
) {
    header(c, name, kind.label());
    let (x, w) = (40, 240);
    let mine = rows.iter().find(|p| p.seat == me).map(|p| p.place);
    let title = match mine {
        _ if !completed => "Left early".to_string(),
        Some(1) if rows.iter().filter(|p| p.place == 1).count() > 1 => "A draw".to_string(),
        Some(1) => "You win!".to_string(),
        Some(2) if rows.len() == 2 => "You lose".to_string(),
        Some(p) => format!("You came {}", place_label(p)),
        None => "Game over".to_string(),
    };
    c.text_centre(title, STAGE_W / 2, 26, pen::GOLD);
    let y0 = 46;
    let h = rows.len().max(1) as i32 * 16 + 6;
    c.panel(x, y0, w, h, ink::PANEL, ink::PANEL_EDGE);
    if rows.is_empty() {
        c.text_centre("No result", STAGE_W / 2, y0 + 4, pen::DIM);
    }
    for (i, p) in rows.iter().enumerate() {
        let y = y0 + 4 + i as i32 * 16;
        let you = p.seat == me;
        if you {
            c.rect(x + 2, y - 1, w - 4, 16, ink::SELECT);
        }
        let ink = if you { pen::WHITE } else { pen::DIM };
        c.text(place_label(p.place), x + 8, y, ink);
        let who = table_names
            .get(p.seat)
            .filter(|n| !n.is_empty())
            .cloned()
            .unwrap_or_else(|| seat_label(p.seat, me, names));
        c.text(who, x + 48, y, ink);
        let score = if kind == ModeKind::Race && p.score == i64::MAX {
            "DNF".to_string()
        } else if kind == ModeKind::Race {
            // The finish frame as a race time.
            let s = p.score / 60;
            format!("{}:{:02}.{:02}", s / 60, s % 60, (p.score % 60) * 100 / 60)
        } else {
            format!("{} {}", p.score, score_unit(kind))
        };
        c.text_right(score, x + w - 8, y, ink);
    }
    let gy = y0 + h + 10;
    if granted.is_empty() {
        let line = if completed && mine == Some(1) {
            "No prize in this game."
        } else {
            "Nothing won"
        };
        c.text_centre(line, STAGE_W / 2, gy, pen::DIM);
    } else {
        let lost_only = granted.iter().all(|g| g.starts_with('-'));
        let head = if lost_only { "Lost" } else { "Won" };
        c.text_centre(head, STAGE_W / 2, gy, pen::GOLD);
        for (i, g) in granted.iter().enumerate() {
            let ink = if g.starts_with('-') {
                pen::RED
            } else {
                pen::GREEN
            };
            let g = if lost_only { &g[1..] } else { g };
            c.text_centre(g, STAGE_W / 2, gy + LINE + i as i32 * LINE, ink);
        }
    }
    footer(c, "Cross: continue");
}

/// Stage-space transform for a world-space box: fit `(min, max)` world
/// units into the `rect` with a uniform scale, centred.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Fit {
    scale: f32,
    ox: f32,
    oy: f32,
    min: (f32, f32),
}

impl Fit {
    pub fn new(min: (f32, f32), max: (f32, f32), rect: (i32, i32, i32, i32)) -> Self {
        let (w, h) = ((max.0 - min.0).max(1.0), (max.1 - min.1).max(1.0));
        let scale = (rect.2 as f32 / w).min(rect.3 as f32 / h);
        let ox = rect.0 as f32 + (rect.2 as f32 - w * scale) / 2.0;
        let oy = rect.1 as f32 + (rect.3 as f32 - h * scale) / 2.0;
        Self { scale, ox, oy, min }
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// A world point to stage pixels.
    pub fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (
            self.ox + (x - self.min.0) * self.scale,
            self.oy + (y - self.min.1) * self.scale,
        )
    }

    pub fn at_i(&self, x: f32, y: f32) -> (i32, i32) {
        let (sx, sy) = self.at(x, y);
        (sx.round() as i32, sy.round() as i32)
    }
}

/// A 20.12 fixed-point value in world units.
pub(crate) fn fx(v: i32) -> f32 {
    v as f32 / legaia_engine_modes::fixed::FX_ONE as f32
}

/// Distinct marker colours per seat.
/// Seat `seat` as the player in seat `me` reads it, with the session's
/// player names (`names`, empty offline).
pub(crate) fn seat_label(seat: usize, me: usize, names: &[String]) -> String {
    legaia_engine_modes::active::Namer { me, names }.name(seat)
}

pub(crate) fn seat_color(seat: usize) -> [u8; 4] {
    const C: [[u8; 4]; 8] = [
        [240, 220, 80, 255],
        [90, 170, 250, 255],
        [240, 110, 100, 255],
        [140, 230, 130, 255],
        [210, 130, 240, 255],
        [250, 170, 70, 255],
        [120, 230, 230, 255],
        [230, 230, 230, 255],
    ];
    C[seat % C.len()]
}

#[cfg(test)]
mod tests;
