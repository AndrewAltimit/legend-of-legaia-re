//! The loading window both play hosts show over a long load: when it is up,
//! for how long, what it says, and the draws for it.
//!
//! A port enhancement. Retail shows nothing between a confirm and the scene
//! that follows it (black, with the title theme fading), and its card screen
//! has its own "Now loading" panel, which this window never replaces: it
//! opens after that screen has closed. The retail-faithful mode, a scripted
//! run and every harness never open one.
//!
//! [`LoadWindow`] is the pacing, on the host's wall clock in milliseconds,
//! because a load holds the game's own ticks. A load expected to take less
//! than [`SHOW_FROM_MS`] opens no window; one that is up stays for at least
//! [`MIN_SHOWN_MS`], then takes [`LEAVE_MS`] to go. [`load_window_draws`] is
//! the picture: the pause menu's 9-slice window on the 320x240 stage, the
//! menu font, a bar when the host counts real progress and a moving mark
//! when it does not.
//!
//! What each host does around it: the native window in
//! `crates/engine-shell/src/window/load_screen.rs`, the browser page in
//! `site/js/play-loading.js` over `crates/web-play/src/play_loading.rs`.

use legaia_engine_ui::expansion_modes::fit_text;
use legaia_engine_ui::{
    MENU_TEXT_GOLD, MENU_TEXT_WHITE, SaveMenuAtlasRects, SpriteDraw, TextDraw, font_solid_src,
    text_draws_for,
};

/// A load expected to take less than this opens no window: it would flash.
pub const SHOW_FROM_MS: f64 = 500.0;

/// The least time an open window stays before it starts to leave.
pub const MIN_SHOWN_MS: f64 = 500.0;

/// How long the window takes to go: the title's launch ramp, 18 frames of
/// 1/60 s, over which the carried music fades as well.
pub const LEAVE_MS: f64 = 300.0;

/// How long the dots after "Loading" hold each step.
const DOT_MS: f64 = 300.0;

/// How long the mark takes to cross the strip and come back.
const SWEEP_MS: f64 = 1600.0;

/// Where the window is in its life.
#[derive(Debug, Clone, PartialEq)]
enum Phase {
    Idle,
    Shown {
        since: f64,
        done: bool,
    },
    Leaving {
        since: f64,
    },
    /// The load failed: the reason, until a press.
    Failed {
        reason: String,
    },
}

/// The loading window's state.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadWindow {
    phase: Phase,
    place: String,
    progress: Option<(usize, usize)>,
}

impl Default for LoadWindow {
    fn default() -> Self {
        Self {
            phase: Phase::Idle,
            place: String::new(),
            progress: None,
        }
    }
}

/// What [`load_window_draws`] draws.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadPicture {
    /// The headline without its dots, or the failure's.
    pub headline: String,
    /// Dots after the headline, `0..=3`.
    pub dots: usize,
    /// The place being loaded, or why a load failed; empty for none.
    pub line: String,
    /// `Some` for real progress, `0.0..=1.0`.
    pub progress: Option<f32>,
    /// Where the moving mark stands with no progress to show, `0.0..=1.0`.
    pub sweep: Option<f32>,
    /// The key line under a failure; empty while loading.
    pub hint: String,
    /// `1.0` while up, down to `0.0` as the window leaves.
    pub alpha: f32,
}

impl LoadWindow {
    /// A load starts at `now`. `place` is the name to show (empty for none);
    /// `expected_ms` what the host expects the load to take, `None` when it
    /// cannot say. A load expected to be short opens nothing and the host
    /// just runs it; any other opens the window, and the host draws it before
    /// it starts the work.
    pub fn begin(&mut self, now: f64, place: &str, expected_ms: Option<f64>) {
        self.place = place.to_string();
        self.progress = None;
        self.phase = match expected_ms {
            Some(ms) if ms < SHOW_FROM_MS => Phase::Idle,
            _ => Phase::Shown {
                since: now,
                done: false,
            },
        };
    }

    /// The real progress of a counted load; `total` of `0` clears it.
    pub fn set_progress(&mut self, done: usize, total: usize) {
        self.progress = (total > 0).then_some((done.min(total), total));
    }

    /// The load's work is over.
    pub fn loaded(&mut self) {
        if let Phase::Shown { done, .. } = &mut self.phase {
            *done = true;
        }
    }

    /// The load failed: the window says why until [`Self::dismiss`], whether
    /// or not it was up.
    pub fn fail(&mut self, reason: &str) {
        self.progress = None;
        self.phase = Phase::Failed {
            reason: reason.to_string(),
        };
    }

    /// Take the window down at once: a failure read and pressed away, or a
    /// load abandoned for another.
    pub fn dismiss(&mut self) {
        *self = Self::default();
    }

    /// Move the pacing to `now`. Returns `true` on the call the window
    /// starts to leave: the host then starts what the load was for, with the
    /// music's fade.
    pub fn step(&mut self, now: f64) -> bool {
        match self.phase {
            Phase::Shown { since, done: true } if now - since >= MIN_SHOWN_MS => {
                self.phase = Phase::Leaving { since: now };
                return true;
            }
            Phase::Leaving { since } if now - since >= LEAVE_MS => self.dismiss(),
            _ => {}
        }
        false
    }

    /// The load is still running, or its window has not had its time: the
    /// game behind it does not tick.
    pub fn holds_game(&self) -> bool {
        matches!(self.phase, Phase::Shown { .. } | Phase::Failed { .. })
    }

    /// Whether the window is on screen. Presses are its own while it is:
    /// every one is dropped (or dismisses a failure), so none reaches the
    /// scene behind it.
    pub fn visible(&self) -> bool {
        self.phase != Phase::Idle
    }

    /// Whether the window is showing a failure.
    pub fn failed(&self) -> bool {
        matches!(self.phase, Phase::Failed { .. })
    }

    /// The picture at `now`, `None` with no window up. `key` names the
    /// button that closes a failure.
    pub fn picture(&self, now: f64, key: &str) -> Option<LoadPicture> {
        let alpha = match &self.phase {
            Phase::Idle => return None,
            Phase::Shown { .. } => 1.0,
            Phase::Leaving { since } => 1.0 - ((now - since) / LEAVE_MS).clamp(0.0, 1.0),
            Phase::Failed { reason } => {
                return Some(LoadPicture {
                    headline: "Could not load".to_string(),
                    dots: 0,
                    line: reason.clone(),
                    progress: None,
                    sweep: None,
                    hint: format!("{key}: back to the title"),
                    alpha: 1.0,
                });
            }
        };
        // The dots and the mark run on the host's clock, not the phase's, so
        // they do not jump as the window starts to leave.
        let progress = self.progress.map(|(d, t)| d as f32 / t as f32);
        let phase = (now.max(0.0) / SWEEP_MS).fract() * 2.0;
        let sweep = if phase > 1.0 { 2.0 - phase } else { phase };
        Some(LoadPicture {
            headline: "Loading".to_string(),
            dots: (now.max(0.0) / DOT_MS) as usize % 4,
            line: self.place.clone(),
            progress,
            sweep: progress.is_none().then_some(sweep as f32),
            hint: String::new(),
            alpha: alpha as f32,
        })
    }
}

/// The window's width on the stage, border included.
const FRAME_W: i32 = 208;
/// Its content inset, across and down (the menu windows').
const INSET_X: i32 = 12;
const INSET_Y: i32 = 8;
/// A text line's pitch (the menu's).
const LINE: i32 = 15;
/// The strip's height and the gap above it.
const STRIP_H: i32 = 3;
const STRIP_GAP: i32 = 5;
/// The moving mark's width.
const MARK_W: i32 = 28;

/// The window's draws in surface pixels, over the black the host clears to:
/// the frame off the system-UI atlas, the labels and the strip off the font
/// atlas. Without the system-UI atlas the frame is left out and the rest
/// still reads on the black.
#[derive(Debug, Clone, Default)]
pub struct LoadWindowDraws {
    pub sprites: Vec<SpriteDraw>,
    pub texts: Vec<TextDraw>,
}

/// `text` over at most two lines of the window's width.
fn lines_of(font: &legaia_font::Font, text: &str, max_w: i32) -> Vec<String> {
    let width = |s: &str| font.layout_ascii(s).advance_x as i32;
    let mut out = vec![String::new()];
    for word in text.split_whitespace() {
        let last = out.len() - 1;
        let joined = if out[last].is_empty() {
            word.to_string()
        } else {
            format!("{} {word}", out[last])
        };
        if width(&joined) <= max_w || out[last].is_empty() || out.len() == 2 {
            out[last] = joined;
        } else {
            out.push(word.to_string());
        }
    }
    out.retain(|l| !l.is_empty());
    out.iter().map(|l| fit_text(font, l, max_w)).collect()
}

/// Compose `p` on the stage at `origin` / `scale` (the menu screens' own
/// `stage_transform`).
pub fn load_window_draws(
    font: &legaia_font::Font,
    rects: Option<&SaveMenuAtlasRects>,
    p: &LoadPicture,
    origin: (i32, i32),
    scale: u32,
) -> LoadWindowDraws {
    let inner_w = FRAME_W - 2 * INSET_X;
    let lines = lines_of(font, &p.line, inner_w);
    let strip = p.progress.is_some() || p.sweep.is_some();
    let mut h = 2 * INSET_Y + LINE * (1 + lines.len() as i32);
    if strip {
        h += STRIP_GAP + STRIP_H;
    }
    if !p.hint.is_empty() {
        h += LINE;
    }
    let (x, y) = ((320 - FRAME_W) / 2, (240 - h) / 2);
    let ink = |c: [f32; 4]| [c[0], c[1], c[2], c[3] * p.alpha];

    let mut sprites = rects
        .map(|r| {
            legaia_engine_ui::menu_window_chrome_draws_for(r, (x, y, FRAME_W, h), origin, scale)
        })
        .unwrap_or_default();
    for s in &mut sprites {
        s.color[3] *= p.alpha;
    }

    let mut texts = Vec::new();
    let width = |s: &str| font.layout_ascii(s).advance_x as i32;
    let centred = |s: &str| x + (FRAME_W - width(s)) / 2;
    // The word holds still as its dots step: it is centred with all three.
    let mut row = y + INSET_Y;
    let head_x = if p.sweep.is_some() || p.progress.is_some() {
        centred(&format!("{}...", p.headline))
    } else {
        centred(&p.headline)
    };
    texts.extend(text_draws_for(
        &font.layout_ascii(&format!("{}{}", p.headline, ".".repeat(p.dots))),
        (head_x, row),
        ink(MENU_TEXT_GOLD),
    ));
    row += LINE;
    for l in &lines {
        texts.extend(text_draws_for(
            &font.layout_ascii(l),
            (centred(l), row),
            ink(MENU_TEXT_WHITE),
        ));
        row += LINE;
    }
    if strip && let Some(solid) = font_solid_src(font) {
        let (sx, sy) = (x + INSET_X, row + STRIP_GAP);
        let rect = |x: i32, w: i32, color: [f32; 4]| TextDraw {
            dst: (x, sy, w.max(0) as u32, STRIP_H as u32),
            src: solid,
            color,
        };
        texts.push(rect(sx, inner_w, [0.0, 0.0, 0.0, 0.6 * p.alpha]));
        let gold = ink(MENU_TEXT_GOLD);
        if let Some(f) = p.progress {
            let w = (inner_w as f32 * f.clamp(0.0, 1.0)).round() as i32;
            texts.push(rect(sx, w, gold));
        } else if let Some(f) = p.sweep {
            let at = ((inner_w - MARK_W) as f32 * f.clamp(0.0, 1.0)).round() as i32;
            texts.push(rect(sx + at, MARK_W, gold));
        }
    }
    if !p.hint.is_empty() {
        texts.extend(text_draws_for(
            &font.layout_ascii(&p.hint),
            (centred(&p.hint), row),
            ink(MENU_TEXT_GOLD),
        ));
    }
    legaia_engine_ui::scale_stage_text_draws(&mut texts, origin, scale);
    LoadWindowDraws { sprites, texts }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn up(now: f64) -> LoadWindow {
        let mut w = LoadWindow::default();
        w.begin(now, "Somewhere", None);
        w
    }

    #[test]
    fn a_short_load_never_shows() {
        let mut w = LoadWindow::default();
        w.begin(0.0, "", Some(SHOW_FROM_MS - 1.0));
        assert!(!w.visible() && !w.holds_game());
        assert!(w.picture(0.0, "Z").is_none());
        w.loaded();
        assert!(!w.step(10_000.0), "nothing is there to leave");
    }

    #[test]
    fn an_unknown_or_long_load_shows_at_once() {
        assert!(up(5.0).visible());
        let mut w = LoadWindow::default();
        w.begin(0.0, "", Some(SHOW_FROM_MS));
        assert!(w.visible());
    }

    #[test]
    fn a_window_stays_its_least_time_and_no_longer_than_the_load_needs() {
        let mut w = up(0.0);
        w.loaded();
        assert!(!w.step(MIN_SHOWN_MS - 1.0));
        assert!(w.holds_game());
        assert!(w.step(MIN_SHOWN_MS), "the call that starts the leave");
        assert!(!w.holds_game() && w.visible());
        // A load past the least time starts to leave on the next step.
        let mut w = up(0.0);
        assert!(!w.step(9_000.0), "still loading");
        w.loaded();
        assert!(w.step(9_001.0));
    }

    #[test]
    fn the_window_fades_out_and_is_gone() {
        let mut w = up(0.0);
        w.loaded();
        assert!(w.step(1_000.0));
        assert!(!w.step(1_000.0 + LEAVE_MS / 2.0));
        let mid = w.picture(1_000.0 + LEAVE_MS / 2.0, "Z").unwrap();
        assert!((mid.alpha - 0.5).abs() < 1e-3);
        w.step(1_000.0 + LEAVE_MS);
        assert_eq!(w, LoadWindow::default());
    }

    #[test]
    fn a_failure_shows_its_reason_until_it_is_dismissed() {
        for expected in [None, Some(1.0)] {
            let mut w = LoadWindow::default();
            w.begin(0.0, "Somewhere", expected);
            w.fail("the save names no scene");
            assert!(w.failed() && w.visible() && w.holds_game());
            assert!(!w.step(60_000.0), "it never leaves by itself");
            let p = w.picture(60_000.0, "Z").unwrap();
            assert_eq!(p.line, "the save names no scene");
            assert_eq!(p.hint, "Z: back to the title");
            w.dismiss();
            assert!(!w.visible());
        }
    }

    #[test]
    fn progress_is_a_bar_and_none_is_a_moving_mark() {
        let mut w = up(0.0);
        let a = w.picture(100.0, "").unwrap();
        let b = w.picture(400.0, "").unwrap();
        assert!(a.progress.is_none());
        assert_ne!(a.sweep, b.sweep, "the mark moves");
        assert_ne!(a.dots, b.dots, "and the dots step");
        w.set_progress(3, 12);
        let p = w.picture(400.0, "").unwrap();
        assert_eq!((p.progress, p.sweep), (Some(0.25), None));
    }

    /// Every draw stays on the stage, whatever the place's length.
    #[test]
    fn the_window_fits_the_stage() {
        let font = legaia_font::Font::placeholder();
        for place in ["", "Rim", &"a very long name ".repeat(12)] {
            let mut w = up(0.0);
            w.place = place.to_string();
            let p = w.picture(700.0, "").unwrap();
            for scale in [1u32, 3, 4] {
                let d = load_window_draws(&font, None, &p, (7, 5), scale);
                assert!(!d.texts.is_empty());
                let s = scale as i32;
                for t in &d.texts {
                    assert!(t.dst.0 >= 7 + (320 - FRAME_W) / 2 * s, "{place:?}");
                    assert!(t.dst.0 + t.dst.2 as i32 <= 7 + (320 + FRAME_W) / 2 * s);
                    assert!(t.dst.1 >= 5 && t.dst.1 + (t.dst.3 as i32) <= 5 + 240 * s);
                }
            }
        }
    }
}
