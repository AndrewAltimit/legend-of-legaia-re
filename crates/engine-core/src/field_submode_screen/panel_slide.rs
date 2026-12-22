//! The slide of a submode screen's panel windows.
//!
//! A panel descriptor's open (`FUN_801E9B3C` op `1`, `FUN_80032434` then
//! `FUN_800357FC`) creates the window on its park (record `+0x10` / `+0x12`)
//! and slides it to its home (`+0x08` / `+0x0A`) over the record's `+0x14`
//! frames, `0x0C` on every record; a close (`FUN_80035A4C`) carries it back.
//! The walk `FUN_80031D00` steps the slide by the frame step and leaves the
//! count of windows still moving in `_DAT_8007BB80`, which every handler
//! tests before its pad and the two close ticks test before they hand the
//! screen back.
//!
//! REF: FUN_80031AE4, FUN_80031D00, FUN_80032434, FUN_800357FC, FUN_80035A4C

use super::*;

/// Frames a panel window slides for (record `+0x14`).
pub const PANEL_SLIDE_FRAMES: i32 = 0x0C;

/// Where the windows of the installed panel stand on their slide. A window
/// that is up and named in neither list stands at its home.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PanelSlide {
    /// The frames spent while any window moves.
    moving: Option<i32>,
    /// The windows on their way in.
    opening: Vec<usize>,
    /// The windows a close is carrying out.
    closing: Vec<usize>,
}

impl PanelSlide {
    /// `_DAT_8007BB80`, as the last walk left it.
    pub fn latched(&self) -> bool {
        self.moving.is_some()
    }

    /// A descriptor opened `windows` over the ones still up, and closed
    /// `dropped`: the first start on their parks, the second leave home. A
    /// window the descriptor closes and opens again (the coin counter's entry
    /// panel, when its Yes/No backs out) does not move.
    pub(super) fn open(&mut self, windows: Vec<usize>, dropped: Vec<usize>) {
        self.moving = Some(0);
        self.opening = windows;
        self.closing = dropped;
    }

    /// `FUN_80035A4C` over `windows`: a still window starts from frame `0`,
    /// one still opening runs its slide back.
    pub(super) fn close(&mut self, windows: Vec<usize>) {
        if windows.is_empty() || (self.moving.is_some() && self.opening.is_empty()) {
            return;
        }
        self.moving = Some(self.moving.map_or(0, |p| PANEL_SLIDE_FRAMES - p));
        self.opening.clear();
        self.closing = windows;
    }

    /// One walk of the window list.
    pub(super) fn step(&mut self, frame_delta: u8) {
        if let Some(p) = self.moving.as_mut() {
            *p += i32::from(frame_delta);
            if *p >= PANEL_SLIDE_FRAMES {
                *self = Self::default();
            }
        }
    }

    /// How far window `idx` stands from its home, on a slide from `park`
    /// `(dx, dy)` away. `None` when it is not up.
    fn offset(&self, installed: &[usize], idx: usize, park: (i32, i32)) -> Option<(i32, i32)> {
        // The walk places a window at `from + (to - from) * t / 12`, `div`
        // truncating the way gone (`0x80031C6C..0x80031CDC`), so the two ways
        // round apart: `bubu1`'s Genesis notice opens on `-55, -44, -33, ..`
        // and closes on `-10, -21, -32, ..`.
        let gone = |by: i32, t: i32| by * t / PANEL_SLIDE_FRAMES;
        if self.closing.contains(&idx) {
            return self.moving.map(|t| (gone(park.0, t), gone(park.1, t)));
        }
        installed.contains(&idx).then(|| match self.moving {
            Some(t) if self.opening.contains(&idx) => {
                (park.0 - gone(park.0, t), park.1 - gone(park.1, t))
            }
            _ => (0, 0),
        })
    }
}

impl SubmodeScreen {
    /// The offset from home of panel window `idx` while it is up, opening or
    /// closing. `park` is its record's park less its home.
    pub(crate) fn panel_window_offset(&self, idx: usize, park: (i32, i32)) -> Option<(i32, i32)> {
        self.open
            .then(|| self.slide.offset(&self.installed_windows, idx, park))
            .flatten()
    }
}

impl World {
    /// Tick the screen, pad up, until its windows stand still: what a test
    /// or a probe waits out before it presses.
    pub fn settle_submode_slide(&mut self) {
        self.input.set_pad(0);
        self.tick_submode_screen(1);
        while self.field_vm.submode_screen.slide.latched() {
            self.tick_submode_screen(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(slide: &mut PanelSlide, park: i32) -> Vec<i32> {
        let mut at = Vec::new();
        while slide.latched() {
            slide.step(2);
            at.push(slide.offset(&[8], 8, (0, park)).map_or(0, |o| o.1));
        }
        at
    }

    #[test]
    fn a_window_rounds_towards_where_it_came_from() {
        let mut s = PanelSlide::default();
        s.open(vec![8], vec![]);
        assert_eq!(track(&mut s, -65), [-55, -44, -33, -22, -11, 0]);
        s.open(vec![8], vec![]);
        assert_eq!(track(&mut s, 88), [74, 59, 44, 30, 15, 0]);
        s.close(vec![8]);
        s.step(2);
        assert_eq!(s.offset(&[], 8, (0, 88)), Some((0, 14)));
        assert_eq!(s.offset(&[], 8, (0, -65)), Some((0, -10)));
    }
}
