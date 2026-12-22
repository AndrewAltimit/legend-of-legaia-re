//! How much of the distance preset's pull-back the scene has room for.
//!
//! The `Far` / `Farther` presets move the eye back along its own sight line.
//! Retail authored each camera zone for its own eye point, and in a tight
//! room the stretch behind it is not empty: down `koin6`'s stairwell the
//! pulled-back eye stands past the next flight up, whose underside then
//! fills half the frame. Retail draws that flight too, behind its lens.
//!
//! A host measures the room once a drawn frame
//! (`legaia_engine_world_views::preset_room`) and hands it to
//! [`Camera::settle_preset_room`], which eases the preset in and out by it.
//! At the retail preset the share scales identity, so the faithful frame
//! does not read it.

use super::present::is_cut;
use super::*;

/// The display frames the way back must stay clear before the eye goes back
/// out.
pub const ROOM_HOLD: u32 = 20;
/// The share of the gap closed a display frame on the way in, and out.
const EASE_IN: f32 = 1.0 / 6.0;
const EASE_OUT: f32 = 1.0 / 24.0;

/// The preset's share and what it was last settled on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PresetRoom {
    /// The share of the pull-back in use, `0..=1`.
    pub(super) share: f32,
    /// Display frames the scene has had more room than `share` takes.
    clear: u32,
    /// The display frame and globals of the last settle; `None` before the
    /// first and after a scene entry, when the next one lands at once.
    last: Option<(u64, RetailCamGlobals)>,
}

impl Default for PresetRoom {
    fn default() -> Self {
        Self {
            share: 1.0,
            clear: 0,
            last: None,
        }
    }
}

impl Camera {
    /// The share of the distance preset's pull-back in use, `0..=1`.
    pub fn preset_room(&self) -> f32 {
        self.room.share
    }

    /// Whether display frame `now` still owes a [`Self::settle_preset_room`].
    pub fn preset_room_due(&self, now: u64) -> bool {
        self.room.last.is_none_or(|(at, _)| at != now)
    }

    /// Move the preset toward the `room` the scene has for it at display
    /// frame `now`: in at once, out only once the way has been clear for
    /// [`ROOM_HOLD`] frames. A cut lands on it.
    pub fn settle_preset_room(&mut self, room: f32, now: u64) {
        let room = room.clamp(0.0, 1.0);
        let cut = self.room.last.is_none_or(|(_, was)| {
            is_cut(&std::array::from_fn(|k| {
                self.globals.0[k].wrapping_sub(was.0[k])
            }))
        });
        let frames = self
            .room
            .last
            .map_or(0, |(at, _)| now.saturating_sub(at).min(60)) as u32;
        self.room.last = Some((now, self.globals));
        if cut {
            self.room.share = room;
            self.room.clear = 0;
            return;
        }
        for _ in 0..frames {
            let gap = room - self.room.share;
            self.room.clear = if gap > 0.0 { self.room.clear + 1 } else { 0 };
            let ease = match gap {
                g if g < 0.0 => EASE_IN,
                g if g > 0.0 && self.room.clear > ROOM_HOLD => EASE_OUT,
                _ => break,
            };
            self.room.share = if gap.abs() < 0.004 {
                room
            } else {
                self.room.share + gap * ease
            };
        }
    }

    /// Drop the measure: the next settle lands at once.
    pub(super) fn reset_preset_room(&mut self) {
        self.room.last = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_camera::camera_distance::CameraDistance;

    fn far() -> Camera {
        Camera {
            distance: CameraDistance::Far,
            ..Default::default()
        }
    }

    /// The first settle of a scene lands; after it the eye comes in over a
    /// few frames and goes back out only once the way has stayed clear.
    #[test]
    fn the_preset_lands_on_entry_and_eases_after() {
        let mut cam = far();
        cam.settle_preset_room(0.5, 1);
        assert_eq!(cam.preset_room(), 0.5);
        cam.settle_preset_room(0.0, 2);
        assert!(cam.preset_room() > 0.3 && cam.preset_room() < 0.5);
        for t in 3..60 {
            cam.settle_preset_room(0.0, t);
        }
        assert_eq!(cam.preset_room(), 0.0);
        assert_eq!(cam.blended_distance_scale(), 1.0);
        for t in 60..60 + u64::from(ROOM_HOLD) {
            cam.settle_preset_room(1.0, t);
        }
        assert_eq!(cam.preset_room(), 0.0);
        for t in 80..400 {
            let was = cam.preset_room();
            cam.settle_preset_room(1.0, t);
            assert!(cam.preset_room() - was < 0.05);
        }
        assert_eq!(cam.blended_distance_scale(), CameraDistance::Far.scale());
    }

    /// A clear view that flickers never lets the eye back out.
    #[test]
    fn a_flicker_does_not_pump_the_eye() {
        let mut cam = far();
        cam.settle_preset_room(0.0, 1);
        for t in 2..200 {
            cam.settle_preset_room(if t % 10 == 0 { 0.0 } else { 1.0 }, t);
        }
        assert_eq!(cam.preset_room(), 0.0);
    }

    /// The retail preset scales identity whatever the room.
    #[test]
    fn the_retail_preset_ignores_the_room() {
        let mut cam = Camera::default();
        cam.settle_preset_room(0.3, 1);
        assert_eq!(cam.blended_distance_scale(), 1.0);
    }
}
