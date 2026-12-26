//! Where each control sits, for a window of any size.

use crate::Insets;
use legaia_engine_system::pad::PadButton;

/// One thing on the screen a finger can press.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Control {
    /// One surface, read by angle from its centre.
    Dpad,
    Button(PadButton),
    /// Opens the settings panel: the keyboard's `F12`.
    Menu,
}

/// A rectangle in window pixels; a round control is the circle inside it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    /// Whether the point is inside the rectangle grown by `slack` each way.
    pub fn near(&self, x: f32, y: f32, slack: f32) -> bool {
        x >= self.x - slack
            && x < self.x + self.w + slack
            && y >= self.y - slack
            && y < self.y + self.h + slack
    }

    pub fn overlaps(&self, o: &Rect) -> bool {
        self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }
}

/// The d-pad's and the face cluster's width in density-independent pixels
/// (1/160 inch) at 100% size: about 24 mm, a thumb's reach without moving
/// the hand.
const CLUSTER_DP: f32 = 152.0;
const SHOULDER_DP: (f32, f32) = (62.0, 40.0);
const SMALL_DP: (f32, f32) = (62.0, 30.0);
const MARGIN_DP: f32 = 14.0;
/// No cluster takes more than this share of the window's height or width, so
/// a small window keeps its shoulders and its picture.
const MAX_HEIGHT_SHARE: f32 = 0.52;
const MAX_WIDTH_SHARE: f32 = 0.27;

/// The controls of one window size.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Layout {
    pub controls: Vec<(Control, Rect)>,
    /// How far outside its picture a small control still takes a finger.
    pub slack: f32,
}

impl Layout {
    /// Lay the controls out in a `width` x `height` window clear of `insets`.
    /// `density` is pixels per density-independent pixel, `size` the player's
    /// percentage.
    pub fn new(width: f32, height: f32, insets: Insets, density: f32, size: u8) -> Self {
        let left = insets.left;
        let top = insets.top;
        let right = width - insets.right;
        let bottom = height - insets.bottom;
        let wanted = density.max(0.5) * f32::from(size) / 100.0;
        let fit = ((bottom - top) * MAX_HEIGHT_SHARE)
            .min((right - left) * MAX_WIDTH_SHARE)
            .max(1.0);
        // Everything shrinks together when the clusters have to.
        let k = wanted.min(fit / CLUSTER_DP);
        let m = MARGIN_DP * k;
        let cluster = CLUSTER_DP * k;
        let (sw, sh) = (SHOULDER_DP.0 * k, SHOULDER_DP.1 * k);
        let (bw, bh) = (SMALL_DP.0 * k, SMALL_DP.1 * k);
        let rect = |x, y, w, h| Rect { x, y, w, h };
        let button = |b, r| (Control::Button(b), r);

        let mut controls = vec![(
            Control::Dpad,
            rect(left + m, bottom - m - cluster, cluster, cluster),
        )];
        // The face buttons: a third of the cluster each, on its four sides.
        let (fx, fy) = (right - m - cluster, bottom - m - cluster);
        let d = cluster * 0.33;
        let mid = (cluster - d) / 2.0;
        let far = cluster - d;
        controls.push(button(PadButton::Triangle, rect(fx + mid, fy, d, d)));
        controls.push(button(PadButton::Circle, rect(fx + far, fy + mid, d, d)));
        controls.push(button(PadButton::Cross, rect(fx + mid, fy + far, d, d)));
        controls.push(button(PadButton::Square, rect(fx, fy + mid, d, d)));
        let y = top + m * 0.6;
        controls.push(button(PadButton::L2, rect(left + m, y, sw, sh)));
        controls.push(button(PadButton::L1, rect(left + m * 1.6 + sw, y, sw, sh)));
        controls.push(button(PadButton::R2, rect(right - m - sw, y, sw, sh)));
        controls.push(button(
            PadButton::R1,
            rect(right - m * 1.6 - 2.0 * sw, y, sw, sh),
        ));
        let (mw, mh) = (bh * 1.4, bh * 1.1);
        // The small ones stand in the columns beside the 4:3 stage, under the
        // shoulders: the game's menus, its texts and the window's hint lines
        // all reach the stage's top and bottom edges. A window with no room
        // there has them at its top and bottom middle.
        let row = top + m * 1.2 + sh;
        let menu_row = row + bh + m * 0.6;
        let column = (width - height * 4.0 / 3.0) / 2.0;
        let beside = (left + m + bw).max(insets.right + m + bw) <= column
            && menu_row + mh + m * 0.6 <= bottom - m - cluster;
        let (select, start, menu) = if beside {
            (
                rect(left + m, row, bw, bh),
                rect(right - m - bw, row, bw, bh),
                rect(left + m + (bw - mw) / 2.0, menu_row, mw, mh),
            )
        } else {
            let cx = (left + right) / 2.0;
            let y = bottom - m * 0.5 - bh;
            (
                rect(cx - m * 0.4 - bw, y, bw, bh),
                rect(cx + m * 0.4, y, bw, bh),
                rect(cx - mw / 2.0, top + m * 0.6, mw, mh),
            )
        };
        controls.push(button(PadButton::Select, select));
        controls.push(button(PadButton::Start, start));
        controls.push((Control::Menu, menu));
        Self {
            controls,
            slack: 8.0 * k,
        }
    }

    pub fn rect(&self, c: Control) -> Option<Rect> {
        self.controls.iter().find(|(k, _)| *k == c).map(|(_, r)| *r)
    }

    /// The control a finger at `(x, y)` lands on: the nearest centre among
    /// those it is on or just beside.
    pub fn hit(&self, x: f32, y: f32) -> Option<Control> {
        self.controls
            .iter()
            .filter(|(_, r)| r.near(x, y, self.slack))
            .min_by(|(_, a), (_, b)| dist2(a, x, y).total_cmp(&dist2(b, x, y)))
            .map(|(c, _)| *c)
    }

    /// The top of Select and Start where they stand under the stage's middle,
    /// over the rows a hint line takes; `None` where they stand beside it.
    pub fn foot(&self, height: f32) -> Option<f32> {
        let r = self.rect(Control::Button(PadButton::Select))?;
        (r.y > height / 2.0).then_some(r.y)
    }

    /// The window columns the side clusters cover, `(left, right)`: what a
    /// menu screen leaves free so the two do not overlap.
    pub fn side_columns(&self, width: f32) -> (f32, f32) {
        let l = self.rect(Control::Dpad).map_or(0.0, |r| r.x + r.w);
        let r = self
            .rect(Control::Button(PadButton::Square))
            .map_or(0.0, |r| width - r.x);
        (l, r)
    }
}

fn dist2(r: &Rect, x: f32, y: f32) -> f32 {
    let (cx, cy) = r.center();
    (cx - x).powi(2) + (cy - y).powi(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `(name, width, height, density, insets)` of real shapes: a 20:9 phone
    /// with a cut-out, a 16:9 phone, a small 4:3 handheld, 16:10 and 4:3
    /// tablets.
    fn windows() -> Vec<(&'static str, f32, f32, f32, Insets)> {
        let none = Insets::default();
        let notch = Insets {
            left: 110.0,
            right: 40.0,
            ..none
        };
        vec![
            ("phone 20:9", 2400.0, 1080.0, 2.625, notch),
            ("phone 16:9", 1920.0, 1080.0, 2.5, none),
            ("small phone", 1280.0, 720.0, 2.0, none),
            ("4:3 handheld", 640.0, 480.0, 1.0, none),
            ("tablet 16:10", 2560.0, 1600.0, 2.0, none),
            ("tablet 4:3", 2048.0, 1536.0, 2.0, none),
        ]
    }

    #[test]
    fn every_control_is_on_the_window_and_clear_of_the_others() {
        for (name, w, h, density, insets) in windows() {
            for size in [60, 100, 150] {
                let l = Layout::new(w, h, insets, density, size);
                assert_eq!(l.controls.len(), 12);
                for (i, (c, r)) in l.controls.iter().enumerate() {
                    assert!(
                        r.x >= insets.left
                            && r.y >= insets.top
                            && r.x + r.w <= w - insets.right
                            && r.y + r.h <= h - insets.bottom,
                        "{name} {size}%: {c:?} {r:?} leaves the safe area"
                    );
                    for (o, q) in &l.controls[i + 1..] {
                        assert!(!r.overlaps(q), "{name} {size}%: {c:?} overlaps {o:?}");
                    }
                    let (cx, cy) = r.center();
                    assert_eq!(l.hit(cx, cy), Some(*c), "{name}: its own centre");
                }
            }
        }
    }

    #[test]
    fn a_phone_button_is_a_fingertip_wide() {
        // 48 dp is Android's smallest comfortable target.
        let l = Layout::new(2400.0, 1080.0, Insets::default(), 2.625, 100);
        let r = l.rect(Control::Button(PadButton::Cross)).unwrap();
        assert!(r.w / 2.625 >= 48.0, "{}", r.w / 2.625);
    }

    /// A menu's tabs and foot line, the title's and the opening's hint lines
    /// and a fight's own rows run across the whole 4:3 stage.
    #[test]
    fn a_window_wider_than_the_stage_has_nothing_small_over_it() {
        for (name, w, h, density, insets) in windows() {
            let l = Layout::new(w, h, insets, density, 100);
            let x = (w - h * 4.0 / 3.0) / 2.0;
            let stage = Rect {
                x,
                y: 0.0,
                w: w - 2.0 * x,
                h,
            };
            let over = [
                Control::Button(PadButton::Select),
                Control::Button(PadButton::Start),
                Control::Menu,
            ]
            .iter()
            .any(|c| l.rect(*c).unwrap().overlaps(&stage));
            // Only a 4:3 window has no column beside the stage.
            assert_eq!(over, name.contains("4:3"), "{name}");
            assert_eq!(l.foot(h).is_some(), over, "{name}");
        }
    }

    #[test]
    fn the_middle_of_the_window_is_free() {
        for (name, w, h, density, insets) in windows() {
            let l = Layout::new(w, h, insets, density, 100);
            assert_eq!(l.hit(w / 2.0, h / 2.0), None, "{name}");
        }
    }
}
