//! Where a desktop window opens: the position it had when it last closed, if
//! that still lands on a connected monitor, else wherever the desktop puts a
//! new window. Explorer, the game launcher and the play window all use it.
//!
//! The position is kept in physical pixels (the desktop's own coordinates,
//! which span every monitor). Monitors come from the windowing system when
//! the event loop starts (each program reads them just before it creates its
//! window), so a rectangle saved on a monitor that has since been unplugged
//! is recognised and dropped rather than opening the window off screen.

/// One connected monitor, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Monitor {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    /// Physical pixels per logical point.
    pub scale: f64,
}

impl Monitor {
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x
            && y >= self.y
            && (x - self.x) < self.width as i32
            && (y - self.y) < self.height as i32
    }
}

/// The smallest monitor, in physical pixels, a program treats as large:
/// 1440p, either orientation.
pub const LARGE_MONITOR: (u32, u32) = (2560, 1440);

/// Whether a monitor of `physical` pixels at desktop scale `scale_factor` is
/// large and unscaled: at least [`LARGE_MONITOR`] both ways (either
/// orientation) with the desktop reporting no scaling (`1.0`). A window sized
/// for a 1080p screen reads small there, so the launcher opens doubled and
/// Explorer's first start zooms.
pub fn large_unscaled(physical: (u32, u32), scale_factor: f64) -> bool {
    let (long, short) = (physical.0.max(physical.1), physical.0.min(physical.1));
    (scale_factor - 1.0).abs() < 1e-6 && long >= LARGE_MONITOR.0 && short >= LARGE_MONITOR.1
}

/// The monitor a new window opens on when nothing places it: the one at the
/// desktop's origin (the primary on every desktop that has one), else the
/// first listed.
pub fn primary(monitors: &[Monitor]) -> Option<&Monitor> {
    monitors
        .iter()
        .find(|m| m.x == 0 && m.y == 0)
        .or_else(|| monitors.first())
}

/// How much of the window's top-left corner must sit on one monitor for
/// the saved position to count as reachable: enough of the title bar to
/// grab and drag.
const GRAB: (i32, i32) = (120, 24);

/// Where to put the window (`ViewportBuilder::with_position`, logical points
/// before the UI zoom), given the saved outer position in physical pixels,
/// the UI zoom and the connected monitors. `None` leaves the placement to
/// the centring default: nothing saved, no monitor known, or the saved
/// corner on no monitor.
pub fn restore(saved_px: Option<[i32; 2]>, zoom: f32, monitors: &[Monitor]) -> Option<[f32; 2]> {
    let [x, y] = saved_px?;
    let on = monitor_under(x, y, monitors)?;
    let per_point = on.scale * f64::from(zoom.max(0.1));
    Some([
        (f64::from(x) / per_point) as f32,
        (f64::from(y) / per_point) as f32,
    ])
}

/// The saved outer position in physical pixels, kept only when it still
/// lands on a connected monitor ([`restore`]'s test): what a winit window
/// takes as a `PhysicalPosition`.
pub fn restore_physical(saved_px: Option<[i32; 2]>, monitors: &[Monitor]) -> Option<[i32; 2]> {
    let [x, y] = saved_px?;
    monitor_under(x, y, monitors).map(|_| [x, y])
}

/// The monitor that holds enough of a window whose outer corner is `x, y`
/// to grab its title bar.
fn monitor_under(x: i32, y: i32, monitors: &[Monitor]) -> Option<&Monitor> {
    monitor_index_under([x, y], monitors).map(|i| &monitors[i])
}

/// Which of `monitors` a window whose outer corner is `at` (physical
/// pixels) opens on: the one holding enough of it to grab its title bar, the
/// test [`restore_physical`] keeps a saved position by. The play window's
/// opener picks its fullscreen monitor with it too, so the two never
/// disagree about a corner near a monitor's edge.
pub fn monitor_index_under(at: [i32; 2], monitors: &[Monitor]) -> Option<usize> {
    let [x, y] = at;
    monitors
        .iter()
        .position(|m| m.contains(x, y) && m.contains(x + GRAB.0, y + GRAB.1))
}

/// The room a title bar and a desktop panel take off a monitor's height, in
/// logical points.
const TITLE_ROOM: f64 = 64.0;

/// The inner size (logical points) a window saved as `saved_logical` opens
/// at: on the monitor it reopens on (the one under `position`, else the
/// largest), held to what that monitor can show and to `min`, so a size
/// saved on a large monitor opens whole on a small one, and a size saved
/// before a resolution change still fits after it. `None` when nothing was
/// saved or no monitor is known; the caller opens at its default.
pub fn restore_size(
    saved_logical: Option<[u32; 2]>,
    position: Option<[i32; 2]>,
    monitors: &[Monitor],
    min: [u32; 2],
) -> Option<[u32; 2]> {
    let [w, h] = saved_logical?;
    let on = position
        .and_then(|[x, y]| monitor_under(x, y, monitors))
        .or_else(|| {
            monitors
                .iter()
                .max_by_key(|m| u64::from(m.width) * u64::from(m.height))
        })?;
    let room_w = (f64::from(on.width) / on.scale) as u32;
    let room_h = ((f64::from(on.height) / on.scale - TITLE_ROOM).max(1.0)) as u32;
    Some([w.min(room_w).max(min[0]), h.min(room_h).max(min[1])])
}

/// The position to remember for a window closing fullscreen on monitor
/// `on`, given the one saved before (`saved`, physical pixels).
///
/// A fullscreen window's own corner is its monitor's, not the window a
/// player would get back, so the saved windowed corner is kept - while it
/// is on `on`. A window that went fullscreen on another monitor (dragged
/// there first, or moved across with the desktop's own shortcut) leaves a
/// corner on `on` instead, a tenth of the way in, so the next start opens
/// on the monitor the game was last shown on.
pub fn fullscreen_close_position(saved: Option<[i32; 2]>, on: &Monitor) -> [i32; 2] {
    match saved {
        Some(at) if monitor_under(at[0], at[1], std::slice::from_ref(on)).is_some() => at,
        _ => [
            on.x + (on.width / 10) as i32,
            on.y + (on.height / 10) as i32,
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The opener's fullscreen monitor and the restore test agree: a corner
    /// too near a monitor's right edge to grab the title bar is on no
    /// monitor for either, not on the one its single pixel touches.
    #[test]
    fn a_corner_is_on_a_monitor_only_with_its_title_bar() {
        assert_eq!(monitor_index_under([100, 100], &[LEFT, RIGHT]), Some(0));
        assert_eq!(monitor_index_under([2000, 100], &[LEFT, RIGHT]), Some(1));
        assert_eq!(monitor_index_under([1900, 100], &[LEFT, RIGHT]), None);
        assert_eq!(restore_physical(Some([1900, 100]), &[LEFT, RIGHT]), None);
        assert_eq!(monitor_index_under([100, 100], &[]), None);
    }

    #[test]
    fn a_fullscreen_close_remembers_the_monitor_it_was_on() {
        // Saved on the monitor it closed fullscreen on: kept.
        assert_eq!(
            fullscreen_close_position(Some([2000, 100]), &RIGHT),
            [2000, 100]
        );
        // Saved on the other one (it went fullscreen after a drag): a
        // corner on the monitor it was shown on, which reopens there.
        let at = fullscreen_close_position(Some([100, 100]), &RIGHT);
        assert_eq!(at, [1920 + 256, 144]);
        assert_eq!(restore_physical(Some(at), &[LEFT, RIGHT]), Some(at));
        // Nothing saved: the same.
        assert_eq!(fullscreen_close_position(None, &LEFT), [192, 108]);
        // A corner too close to the edge to grab the title bar is not kept.
        assert_eq!(
            fullscreen_close_position(Some([4470, 100]), &RIGHT),
            [2176, 144]
        );
    }

    #[test]
    fn a_size_is_held_to_the_monitor_it_reopens_on() {
        let min = [320, 240];
        // Kept whole on the big one, in logical points.
        assert_eq!(
            restore_size(Some([1200, 900]), Some([2000, 100]), &[LEFT, RIGHT], min),
            Some([1200, 656])
        );
        // The same size on the small monitor is cut to what it shows.
        assert_eq!(
            restore_size(Some([2400, 1800]), Some([100, 100]), &[LEFT], min),
            Some([1920, 1016])
        );
        // Off every monitor: judged against the largest.
        assert_eq!(
            restore_size(Some([500, 400]), Some([9000, 0]), &[LEFT, RIGHT], min),
            Some([500, 400])
        );
        // A tiny saved window is held up to the minimum.
        assert_eq!(
            restore_size(Some([100, 100]), None, &[LEFT], min),
            Some([320, 240])
        );
        assert_eq!(restore_size(None, None, &[LEFT], min), None);
        assert_eq!(restore_size(Some([500, 400]), None, &[], min), None);
    }

    const LEFT: Monitor = Monitor {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
        scale: 1.0,
    };
    const RIGHT: Monitor = Monitor {
        x: 1920,
        y: 0,
        width: 2560,
        height: 1440,
        scale: 2.0,
    };

    #[test]
    fn a_position_on_a_monitor_is_kept() {
        assert_eq!(
            restore(Some([100, 50]), 1.0, &[LEFT, RIGHT]),
            Some([100.0, 50.0])
        );
        // On a 2x monitor the builder takes logical points.
        assert_eq!(
            restore(Some([2000, 100]), 1.0, &[LEFT, RIGHT]),
            Some([1000.0, 50.0])
        );
        // The UI zoom scales points too.
        assert_eq!(restore(Some([200, 100]), 2.0, &[LEFT]), Some([100.0, 50.0]));
    }

    #[test]
    fn a_position_off_every_monitor_is_dropped() {
        // The right monitor was unplugged.
        assert_eq!(restore(Some([2000, 100]), 1.0, &[LEFT]), None);
        // Only a sliver of the title bar would be on screen.
        assert_eq!(restore(Some([1900, 100]), 1.0, &[LEFT]), None);
        assert_eq!(restore(Some([-500, 10]), 1.0, &[LEFT]), None);
        assert_eq!(restore(Some([10, 10]), 1.0, &[]), None);
        assert_eq!(restore(None, 1.0, &[LEFT]), None);
    }

    #[test]
    fn the_physical_position_follows_the_same_test() {
        assert_eq!(
            restore_physical(Some([2000, 100]), &[LEFT, RIGHT]),
            Some([2000, 100])
        );
        assert_eq!(restore_physical(Some([2000, 100]), &[LEFT]), None);
        assert_eq!(restore_physical(None, &[LEFT]), None);
    }
}
