//! The desktop programs' colours on the port's menu screens.
//!
//! The Multiplayer screens and the game-mode picker are menus the port adds.
//! They are composed in the modes' own palette (`ink`, `pen`) and drawn in
//! the one the launcher, the `F12` panel and the project site use:
//! [`MenuChrome::DARK`], put on at composition ([`Canvas::in_chrome`]), so
//! the native window and the browser page show the same screen. A host whose
//! own chrome is light then swaps those colours for its light theme's
//! ([`recolour_prims`] / [`recolour_texts`]). Every other colour stays: a
//! seat's dot, a card face, the felt.
//!
//! The light theme is only for a screen that covers the stage with its own
//! backdrop: a panel over the field draws light text on a translucent dark
//! plate, where dark text would not read.

use super::{Canvas, ink, pen};
use crate::TextDraw;
use legaia_render_kernels::screen_prim::ScreenPrim;

/// The menu screens' colours, as a host's theme names them. Fills are RGB bytes, text is RGB in `0..=1`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MenuChrome {
    /// The stage behind every panel ([`ink::BACKDROP`]).
    pub backdrop: [u8; 3],
    /// The title and footer bars ([`ink::BAR`]).
    pub bar: [u8; 3],
    /// A panel's fill ([`ink::PANEL`]).
    pub panel: [u8; 3],
    /// A panel's edge and the bars' rules ([`ink::PANEL_EDGE`]).
    pub edge: [u8; 3],
    /// The focused row's fill ([`ink::SELECT`]).
    pub select: [u8; 3],
    /// The focused row's marker ([`ink::HIGHLIGHT`]).
    pub highlight: [u8; 3],
    /// Body text ([`pen::WHITE`]).
    pub text: [f32; 3],
    /// Secondary text ([`pen::DIM`]).
    pub dim: [f32; 3],
    /// Headings and the focused value ([`pen::GOLD`]).
    pub accent: [f32; 3],
    /// A success line ([`pen::GREEN`]).
    pub good: [f32; 3],
    /// A failure line ([`pen::RED`]).
    pub bad: [f32; 3],
}

const fn unit(c: [u8; 3]) -> [f32; 3] {
    [
        c[0] as f32 / 255.0,
        c[1] as f32 / 255.0,
        c[2] as f32 / 255.0,
    ]
}

const fn rgb(c: [u8; 4]) -> [u8; 3] {
    [c[0], c[1], c[2]]
}

const fn rgb_f(c: [f32; 4]) -> [f32; 3] {
    [c[0], c[1], c[2]]
}

impl MenuChrome {
    /// The dark theme: the project site's colours, as
    /// `legaia_app_theme::DARK` holds them (a test in `engine-shell`
    /// compares the two). The three darkest fills are on steps of 8: the
    /// stage's fills keep 5 bits a channel, which turned the exact greys
    /// green and purple.
    pub const DARK: Self = Self {
        backdrop: [16, 16, 24],
        bar: [16, 24, 32],
        panel: [24, 32, 40],
        edge: [111, 120, 138],
        select: [31, 68, 136],
        highlight: [169, 200, 255],
        text: unit([232, 235, 241]),
        dim: unit([169, 177, 192]),
        accent: unit([107, 163, 255]),
        good: unit([70, 201, 141]),
        bad: unit([232, 138, 140]),
    };

    /// The palette the screens are composed in.
    const MODES: Self = Self {
        backdrop: rgb(ink::BACKDROP),
        bar: rgb(ink::BAR),
        panel: rgb(ink::PANEL),
        edge: rgb(ink::PANEL_EDGE),
        select: rgb(ink::SELECT),
        highlight: rgb(ink::HIGHLIGHT),
        text: rgb_f(pen::WHITE),
        dim: rgb_f(pen::DIM),
        accent: rgb_f(pen::GOLD),
        good: rgb_f(pen::GREEN),
        bad: rgb_f(pen::RED),
    };

    fn fills(&self) -> [[u8; 3]; 6] {
        [
            self.backdrop,
            self.bar,
            self.panel,
            self.edge,
            self.select,
            self.highlight,
        ]
    }

    fn pens(&self) -> [[f32; 3]; 5] {
        [self.text, self.dim, self.accent, self.good, self.bad]
    }
}

/// `c` when it is one of `from`'s opaque fills, as `to`'s; any other colour
/// unchanged.
fn fill(c: [u8; 4], from: &MenuChrome, to: &MenuChrome) -> [u8; 4] {
    let at = from.fills().iter().position(|f| *f == rgb(c));
    match at {
        Some(i) if c[3] == 255 => {
            let [r, g, b] = to.fills()[i];
            [r, g, b, 255]
        }
        _ => c,
    }
}

/// `c` when it is one of `from`'s text colours, as `to`'s with its own
/// alpha; any other colour unchanged.
fn text(c: [f32; 4], from: &MenuChrome, to: &MenuChrome) -> [f32; 4] {
    match from.pens().iter().position(|p| *p == rgb_f(c)) {
        Some(i) => {
            let [r, g, b] = to.pens()[i];
            [r, g, b, c[3]]
        }
        None => c,
    }
}

impl Canvas {
    /// The composition in the desktop programs' dark theme.
    pub(crate) fn in_chrome(mut self) -> Self {
        let (from, to) = (&MenuChrome::MODES, &MenuChrome::DARK);
        swap_prims(&mut self.prims, from, to);
        for l in &mut self.labels {
            // A row off the cursor is as readable as the one on it: the
            // cursor's band marks the row.
            if l.color == pen::SOFT {
                l.color = pen::WHITE;
            }
            l.color = text(l.color, from, to);
        }
        self
    }
}

fn swap_prims(prims: &mut [ScreenPrim], from: &MenuChrome, to: &MenuChrome) {
    for p in prims {
        if let ScreenPrim::Flat(q) = p {
            q.color = fill(q.color, from, to);
            if let Some(corners) = q.gouraud.as_mut() {
                for c in corners.iter_mut() {
                    *c = fill(*c, from, to);
                }
            }
        }
    }
}

/// A menu screen's flat prims in `to`'s colours.
pub fn recolour_prims(prims: &mut [ScreenPrim], to: &MenuChrome) {
    swap_prims(prims, &MenuChrome::DARK, to);
}

/// A menu screen's labels in `to`'s colours.
pub fn recolour_texts(texts: &mut [TextDraw], to: &MenuChrome) {
    for t in texts {
        t.color = text(t.color, &MenuChrome::DARK, to);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const L: MenuChrome = MenuChrome {
        backdrop: [244, 244, 248],
        bar: [234, 235, 242],
        panel: [250, 250, 252],
        edge: [128, 132, 148],
        select: [246, 214, 140],
        highlight: [110, 72, 0],
        text: [0.1, 0.1, 0.14],
        dim: [0.31, 0.34, 0.41],
        accent: [0.55, 0.36, 0.04],
        good: [0.12, 0.47, 0.16],
        bad: [0.69, 0.13, 0.13],
    };

    /// Every colour of one theme has its own counterpart in the next, so no
    /// two roles become one on the way to a light window.
    #[test]
    fn every_role_is_told_apart() {
        for m in [&MenuChrome::MODES, &MenuChrome::DARK] {
            for (i, f) in m.fills().iter().enumerate() {
                assert!(!m.fills()[..i].contains(f), "{f:?}");
                let [r, g, b] = *f;
                assert_eq!(rgb(fill([r, g, b, 255], m, &L)), L.fills()[i]);
            }
            for (i, p) in m.pens().iter().enumerate() {
                assert!(!m.pens()[..i].contains(p), "{p:?}");
                let [r, g, b] = *p;
                assert_eq!(rgb_f(text([r, g, b, 1.0], m, &L)), L.pens()[i]);
            }
        }
    }

    #[test]
    fn a_colour_off_the_palette_is_left_alone() {
        let m = &MenuChrome::MODES;
        for c in [ink::FELT, ink::FELT_EDGE, ink::SHADE, [1, 2, 3, 255]] {
            assert_eq!(fill(c, m, &L), c);
        }
        assert_eq!(text(pen::INK, m, &L), pen::INK);
        // A translucent panel is not the palette's opaque one.
        let glass = [ink::PANEL[0], ink::PANEL[1], ink::PANEL[2], 120];
        assert_eq!(fill(glass, m, &L), glass);
        let faded = [pen::WHITE[0], pen::WHITE[1], pen::WHITE[2], 0.25];
        assert_eq!(text(faded, m, &L)[3], 0.25);
    }

    /// Light text on a light fill, or dark on dark, is the failure this
    /// module exists to avoid: every text colour must stand off every fill
    /// it can sit on.
    #[test]
    fn light_text_stands_off_light_fills() {
        let lum = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        let fill = |c: [u8; 3]| {
            lum([
                c[0] as f32 / 255.0,
                c[1] as f32 / 255.0,
                c[2] as f32 / 255.0,
            ])
        };
        for f in [L.backdrop, L.bar, L.panel, L.select] {
            for t in [L.text, L.dim, L.accent, L.good, L.bad] {
                assert!(fill(f) - lum(t) > 0.35, "{t:?} on {f:?}");
            }
        }
    }
}
