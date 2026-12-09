//! The mouse on the `F12` panel: the wheel walks the page's list, a click
//! picks a row and presses it, and a click on the heading's right side turns
//! the page. While the panel holds the game the mouse is the panel's alone,
//! so a drag or the wheel does not turn the camera under it.

use super::settings_panel::{HEAD_H, LIST_PLATE, PanelPage, ROW_H, SETTINGS_SHOWN, SHOWN_ROWS, Y0};
use super::*;
use winit::event::MouseButton;

/// What a stage point names on a list page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Spot {
    /// The heading's right half: the flip hint.
    NextPage,
    /// The heading's left half, or the plate around the rows.
    Plate,
    /// The shown row, counted from the list's first visible one, and how far
    /// the point is from the row's right edge.
    Row(usize, i32),
    /// Off the plate.
    Outside,
}

/// The stage pixels between the plate's edge and a row's value.
const VALUE_INSET: i32 = 6;
/// How wide the `<` and `>` beside a picked value are to a click: the
/// letters, and some slack for a hand.
const ARROW_W: i32 = 14;

/// What `(x, y)` names on a page that shows `shown` rows.
fn spot((x, y): (i32, i32), shown: usize) -> Spot {
    let (px, py, pw, ph) = LIST_PLATE;
    if !(px..px + pw).contains(&x) || !(py..py + ph).contains(&y) {
        return Spot::Outside;
    }
    let rows_y = Y0 + HEAD_H;
    if y < rows_y {
        return if x >= px + pw / 2 {
            Spot::NextPage
        } else {
            Spot::Plate
        };
    }
    let i = ((y - rows_y) / ROW_H) as usize;
    if i < shown {
        Spot::Row(i, px + pw - x)
    } else {
        Spot::Plate
    }
}

/// Which way a click `from_right` stage pixels in from the row's right edge
/// steps a `< value >` drawn `value_w` wide: back on the `<`, forward on the
/// `>`, `None` anywhere else on the row.
fn arrow_at(from_right: i32, value_w: i32) -> Option<i8> {
    if value_w == 0 {
        return None;
    }
    let (right, left) = (VALUE_INSET, VALUE_INSET + value_w);
    if from_right <= right + ARROW_W / 2 {
        Some(1)
    } else if (left - ARROW_W / 2..=left + ARROW_W / 2).contains(&from_right) {
        Some(-1)
    } else {
        None
    }
}

impl PlayWindowApp {
    /// The cursor in stage pixels, the panel's own units.
    fn cursor_on_stage(&self) -> Option<(i32, i32)> {
        let r = self.win.renderer.as_ref()?;
        let (fx, fy) = r.window_to_frame((self.cursor_x, self.cursor_y));
        let (w, h) = r.surface_size();
        let (origin, scale) = self.save_select_stage(w, h);
        let s = f64::from(scale.max(1));
        Some((
            ((fx - f64::from(origin.0)) / s).floor() as i32,
            ((fy - f64::from(origin.1)) / s).floor() as i32,
        ))
    }

    /// The page's `(first shown row, rows shown, cursor)`.
    fn panel_list(&self) -> Option<(usize, usize, usize)> {
        let (first, shown, cursor, n) = match self.panel_page() {
            PanelPage::Settings => (
                super::settings_panel::scroll_to_cursor(self.settings_scroll, self.settings_cursor),
                SETTINGS_SHOWN,
                self.settings_cursor,
                super::settings_panel::settings_rows().len(),
            ),
            PanelPage::Cheats => (
                0,
                SHOWN_ROWS,
                self.cheats_page.cursor,
                super::cheats_panel::CHEAT_ROWS,
            ),
            PanelPage::Scenes => (
                self.scenes_page.first_shown(),
                SHOWN_ROWS,
                self.scenes_page.cursor,
                self.scenes_rows().len(),
            ),
            PanelPage::Tools => (
                self.tools_page.first_shown(),
                SHOWN_ROWS,
                self.tools_page.cursor,
                super::tools_panel::TOOL_COUNT,
            ),
            PanelPage::Keys => return None,
        };
        Some((first, shown.min(n.saturating_sub(first)), cursor))
    }

    /// A mouse button on the panel. A left click on a setting picks and steps
    /// it, as on the launcher; on the other pages, whose rows act at once (a
    /// cheat, a jump to another scene), the first click picks and a second
    /// one presses. The right button steps a value back.
    pub(super) fn panel_click(&mut self, button: MouseButton) {
        let Some(at) = self.cursor_on_stage() else {
            return;
        };
        let list = self.panel_list();
        let (first, shown, cursor) = list.unwrap_or((0, 0, 0));
        match spot(at, shown) {
            Spot::NextPage if button == MouseButton::Left => self.flip_panel(1),
            Spot::Row(i, from_right) => {
                let row = first + i;
                let picked = row == cursor;
                if !picked {
                    self.panel_move(row as i32 - cursor as i32);
                }
                // The arrows are drawn on the picked row only.
                let arrow = picked
                    .then(|| arrow_at(from_right, self.panel_value_w.get()))
                    .flatten();
                let settings = self.panel_page() == PanelPage::Settings;
                match button {
                    MouseButton::Right if settings || picked => self.panel_change(-1),
                    MouseButton::Left => match arrow {
                        Some(dir) => self.panel_change(dir),
                        None if settings || picked => self.panel_confirm(),
                        None => {}
                    },
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// A finger on the panel. A row is a few millimetres tall, so the first
    /// tap picks one and only a tap on the picked row presses it; a tap
    /// beside the panel closes it.
    pub(super) fn panel_tap(&mut self, button: MouseButton) {
        let Some(at) = self.cursor_on_stage() else {
            return;
        };
        let (first, shown, cursor) = self.panel_list().unwrap_or((0, 0, 0));
        match spot(at, shown) {
            Spot::Row(i, _) if first + i != cursor => {
                self.panel_move((first + i) as i32 - cursor as i32);
            }
            Spot::Outside => self.hotkey_help = false,
            _ => self.panel_click(button),
        }
    }

    /// A list row's height in window pixels.
    pub(super) fn panel_row_pixels(&self) -> f32 {
        let (_, h) = self.win.surface_size();
        let presented = self
            .win
            .renderer
            .as_ref()
            .map_or(h, |r| r.presented_size().1);
        ROW_H as f32 * presented as f32 / 240.0
    }

    /// The wheel on the panel: one row a notch, stopping at the list's ends.
    pub(super) fn panel_wheel(&mut self, notches: f32) {
        let Some((_, _, cursor)) = self.panel_list() else {
            return;
        };
        let n = match self.panel_page() {
            PanelPage::Settings => super::settings_panel::settings_rows().len(),
            PanelPage::Cheats => super::cheats_panel::CHEAT_ROWS,
            PanelPage::Scenes => self.scenes_rows().len(),
            PanelPage::Tools => super::tools_panel::TOOL_COUNT,
            PanelPage::Keys => return,
        } as i32;
        // A touchpad's small steps add up to a row.
        self.panel_wheel_rest -= notches;
        let rows = self.panel_wheel_rest.trunc();
        self.panel_wheel_rest -= rows;
        let cursor = cursor as i32;
        let to = (cursor + rows as i32).clamp(0, (n - 1).max(0));
        if to != cursor {
            self.panel_move(to - cursor);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stage_point_names_the_row_drawn_there() {
        let (px, py, pw, ph) = LIST_PLATE;
        let rows_y = Y0 + HEAD_H;
        for i in 0..SETTINGS_SHOWN {
            let y = rows_y + i as i32 * ROW_H;
            for y in [y, y + ROW_H - 1] {
                assert!(
                    matches!(spot((px + 5, y), SETTINGS_SHOWN), Spot::Row(n, _) if n == i),
                    "{i}"
                );
            }
        }
        let under = rows_y + SETTINGS_SHOWN as i32 * ROW_H;
        assert_eq!(spot((px + 5, under), SETTINGS_SHOWN), Spot::Plate, "help");
        assert_eq!(spot((px + 5, py + 2), SETTINGS_SHOWN), Spot::Plate);
        assert_eq!(
            spot((px + pw - 5, py + 2), SETTINGS_SHOWN),
            Spot::NextPage,
            "the flip hint"
        );
        for p in [(px - 1, 60), (px + pw, 60), (60, py - 1), (60, py + ph)] {
            assert_eq!(spot(p, SETTINGS_SHOWN), Spot::Outside, "{p:?}");
        }
    }

    #[test]
    fn the_arrows_round_a_value_step_it_their_way() {
        let w = 60;
        assert_eq!(arrow_at(VALUE_INSET + 2, w), Some(1), "on the >");
        assert_eq!(arrow_at(VALUE_INSET + w - 2, w), Some(-1), "on the <");
        assert_eq!(arrow_at(VALUE_INSET + w / 2, w), None, "on the value");
        assert_eq!(arrow_at(200, w), None, "on the label");
        assert_eq!(arrow_at(VALUE_INSET + 2, 0), None, "no arrows drawn");
    }
}
