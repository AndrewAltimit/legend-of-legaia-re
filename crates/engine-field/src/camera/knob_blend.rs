//! How the player's follow settings leave a scripted shot and come back.
//!
//! The distance preset, the orbit, the tilt and the wheel zoom shape the
//! follow camera only; a shot a script stages is framed without them. Retail
//! has one camera and none of the settings, so where it hands the picture from
//! the follow camera to a shot and back without a cut, the settings must not
//! add one: they leave and return over [`KNOB_EASE_FRAMES`] display frames.
//! Where the shot itself cuts, they change with the cut.
//!
//! The clock is the display's own and not the follow ease's. The ease's shift
//! comes from the camera zone, and the zones of small rooms (Vahn's house in
//! `town01`) have shift `0`, which copies the pose in one pass: settings that
//! came back on that law came back in one frame, on the first step after a
//! talk that had already glided back to the follow pose.

use super::*;
use crate::camera_frame::FIELD_H;

/// Display frames the settings take to leave a shot or to come back.
pub const KNOB_EASE_FRAMES: u32 = 48;
/// The moves of the picture, in half-heights, that read as a cut: at least
/// the settings' own ([`Camera::knob_reach`]), which it then hides, held
/// between these two.
const CUT_MOVE: [f32; 2] = [0.6, 1.0];
/// The corner of a 4:3 picture in half-heights from its centre: what a size
/// change or a turn about the focus moves furthest.
const CORNER: f32 = 5.0 / 3.0;

/// The distance preset over an eye-back depth: `Far` pulls the lens back and
/// `Near` moves it in whatever the depth's sign.
pub fn preset_depth(depth: f32, scale: f32) -> f32 {
    depth + depth.abs() * (scale - 1.0)
}

/// About how far a jump of the globals from `was` to `now` moves the picture
/// at the depth of its focus, in half-heights.
fn picture_move(was: &[i32; AXIS_COUNT], now: &[i32; AXIS_COUNT]) -> f32 {
    if (was[5] < 0) != (now[5] < 0) {
        return f32::INFINITY;
    }
    let d = |k: usize| now[k].wrapping_sub(was[k]) as f32;
    let depth =
        |g: &[i32; AXIS_COUNT]| (g[5].unsigned_abs() as f32 / CUTSCENE_WORLD_SCALE).max(256.0);
    let h = |g: &[i32; AXIS_COUNT]| if g[9] > 1 { g[9] as f32 } else { FIELD_H };
    // Half-heights a world unit covers at the focus.
    let unit = |g: &[i32; AXIS_COUNT]| h(g) / depth(g) / 120.0;
    let turn = |k: usize| {
        let units = now[k].wrapping_sub(was[k]) & 0xFFF;
        units.min(0x1000 - units) as f32 / 4096.0 * std::f32::consts::TAU
    };
    let slide = d(6).hypot(d(8)) + d(3).hypot(d(4)) / CUTSCENE_WORLD_SCALE;
    let grow = (unit(now) / unit(was)).ln().abs();
    slide * unit(now) + (grow + turn(0) + turn(1) + turn(2)) * CORNER
}

/// A smooth curve through `frames` of [`KNOB_EASE_FRAMES`], Q12.
fn eased(frames: u32) -> i32 {
    let t = frames.min(KNOB_EASE_FRAMES) as f32 / KNOB_EASE_FRAMES as f32;
    (t * t * (3.0 - 2.0 * t) * KNOB_BLEND_FULL as f32).round() as i32
}

/// Settings that land with a jump of the shot, drawn as the smooth camera
/// draws the jump: over the vsyncs after it ([`super::present`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Landing {
    /// The reach the jump found.
    from: i32,
    /// The display frames since, and the ones the jump is drawn over.
    age: u32,
    span: u32,
}

/// The point the tilt and the wheel zoom turn and scale the view about.
///
/// It is the player's feet, who hold their place on the screen that way. A
/// script may put the player elsewhere while the camera stands, which retail's
/// picture does not show: the pivot then walks to him instead of jumping, and
/// stays where it is while he is out of the picture (the hide box, tile
/// `(127, 127)`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Pivot {
    /// The player against the focus on the last tick.
    player: Option<[f32; 3]>,
    /// The pivot against the focus while it is not on the player.
    away: Option<[f32; 3]>,
}

impl Pivot {
    /// The most the player moves against the focus in a tick on foot.
    const STEP: f32 = 64.0;
    /// The most the pivot walks in a tick.
    const WALK: f32 = 24.0;
    /// Past this the player is out of the picture, and the pivot comes no
    /// further with him.
    const OUT: f32 = 1536.0;

    /// A tick with the player at `now` against the focus; `land` puts the
    /// pivot on him at once.
    fn step(&mut self, now: [f32; 3], land: bool) {
        let gap = |a: [f32; 3], b: [f32; 3]| std::array::from_fn::<f32, 3, _>(|k| b[k] - a[k]);
        let len = |v: [f32; 3]| v.iter().map(|c| c * c).sum::<f32>().sqrt();
        let was = self.player.replace(now).unwrap_or(now);
        if land {
            self.away = None;
            return;
        }
        if self.away.is_none() && len(gap(was, now)) > Self::STEP {
            self.away = Some(was);
        }
        let Some(at) = self.away.as_mut() else {
            return;
        };
        if now[0].hypot(now[2]) > Self::OUT {
            return;
        }
        let left = gap(*at, now);
        let far = len(left);
        if far < 4.0 {
            self.away = None;
            return;
        }
        let share = (1.0f32 / 16.0).min(Self::WALK / far);
        for (a, l) in at.iter_mut().zip(left) {
            *a += l * share;
        }
    }
}

impl Camera {
    /// Move [`Self::knob_blend`] for a tick that ran `frames` display frames.
    ///
    /// While a shot holds the camera the settings leave it; once the script
    /// has handed the follow pose back (an APPLY's glide included) they
    /// return. Neither happens under the pause menu, whose frame stands, or
    /// between a fight's request and its start, when the shot does. A shot
    /// let go where it stood keeps its framing until the follow camera moves.
    pub(super) fn settle_knobs<W: CameraWorld + ?Sized>(&mut self, world: &W, frames: u32) {
        if world.scene_mode() == legaia_engine_mode::mode::SceneMode::Menu
            || world.field_held_for_battle()
        {
            return;
        }
        self.settle_reach(world, frames);
        if let Some((x, _, z)) = world.player_world_pos() {
            let floor = world.sample_field_floor_height_static(x, z);
            let g = &self.globals.0;
            let off = [x + g[6], floor - g[7], z + g[8]].map(|v| v as f32);
            self.pivot.step(off, self.knob_blend == 0);
        }
    }

    /// The pivot of the tilt and the wheel zoom against the focus, `None`
    /// while it is on the player ([`Pivot`]).
    pub fn knob_pivot(&self) -> Option<[f32; 3]> {
        let at = self.pivot.away.or(self.pivot.player)?;
        let far = at.iter().map(|c| c * c).sum::<f32>().sqrt();
        if far > Pivot::OUT {
            return Some(at.map(|c| c * Pivot::OUT / far));
        }
        self.pivot.away
    }

    fn settle_reach<W: CameraWorld + ?Sized>(&mut self, world: &W, frames: u32) {
        let out = world.scripted_shot_holds_camera();
        if out {
            self.knob_waits = false;
        } else if (self.script_owns_focus || self.knob_waits) && zone_camera_scene(world) {
            return;
        }
        let span = self.jump_span(world);
        self.step_knobs(out, frames, span);
    }

    /// [`Self::settle_knobs`]'s step, `out` of a shot or back from one. A
    /// jump this tick is drawn over the next `span` display frames.
    pub(super) fn step_knobs(&mut self, out: bool, frames: u32, span: u32) {
        let went_on: [i32; AXIS_COUNT] =
            std::array::from_fn(|k| self.last_globals.0[k].wrapping_add(self.glided[k]));
        let end = if out { 0 } else { KNOB_EASE_FRAMES };
        let entry = std::mem::take(&mut self.knob_lands);
        let reach = self.knob_reach();
        self.knob_frames = if entry
            || reach == 0.0
            || picture_move(&went_on, &self.globals.0) >= reach.clamp(CUT_MOVE[0], CUT_MOVE[1])
        {
            // A shot staged anew every frame jumps every frame: the first
            // jump's landing runs on.
            if entry || self.knob_frames != end {
                self.knob_landing = (!entry && span > 0 && reach > 0.0).then_some(Landing {
                    from: self.knob_blend,
                    age: 0,
                    span,
                });
            }
            end
        } else if out {
            self.knob_frames.saturating_sub(frames)
        } else {
            (self.knob_frames + frames).min(end)
        };
        let to = eased(self.knob_frames);
        self.knob_blend = to;
        if let Some(l) = self.knob_landing.as_mut() {
            if l.age < l.span {
                self.knob_blend = l.from + (to - l.from) * l.age as i32 / l.span as i32;
                l.age += frames.max(1);
            } else {
                self.knob_landing = None;
            }
        }
    }

    /// Put the settings at full reach, and let the next tick land them where
    /// the scene wants them: a shot may be up on its first frame.
    pub(super) fn reset_knobs(&mut self) {
        self.knob_blend = KNOB_BLEND_FULL;
        self.knob_frames = KNOB_EASE_FRAMES;
        self.knob_lands = true;
        self.knob_landing = None;
        self.knob_waits = false;
        self.pivot = Pivot::default();
    }

    /// About how far the settings move the picture, in half-heights: a jump
    /// of the shot at least this large hides theirs.
    fn knob_reach(&self) -> f32 {
        let grow = (self.distance.scale() * self.manual_zoom).ln().abs();
        (grow + short_arc(self.manual_orbit).abs() + self.manual_tilt.abs()) * CORNER
    }

    /// The settings' reach, `0..=1`.
    fn knob_share(&self) -> f32 {
        self.knob_blend.clamp(0, KNOB_BLEND_FULL) as f32 / KNOB_BLEND_FULL as f32
    }

    /// The distance preset's depth scale as [`Self::knob_blend`] and the
    /// scene's room behind the lens ([`Self::preset_room`]) let it reach the
    /// frame, lerped from identity. At full reach it is the preset's; at the
    /// retail preset it is `1.0` whatever the blend.
    pub fn blended_distance_scale(&self) -> f32 {
        let scale = self.distance.scale();
        let share = self.knob_share();
        if share >= 1.0 && self.room.share >= 1.0 {
            return scale;
        }
        1.0 + (scale - 1.0) * self.room.share * share
    }

    /// [`Self::manual_orbit`] as far as the frame has it. The d-pad compass
    /// turns with this one, so up on the pad stays up the screen.
    pub fn blended_orbit(&self) -> f32 {
        match self.knob_share() {
            s if s >= 1.0 => self.manual_orbit,
            s => short_arc(self.manual_orbit) * s,
        }
    }

    /// [`Self::manual_tilt`] as far as the frame has it.
    pub fn blended_tilt(&self) -> f32 {
        self.manual_tilt * self.knob_share()
    }

    /// [`Self::manual_zoom`] as far as the frame has it.
    pub fn blended_zoom(&self) -> f32 {
        match self.knob_share() {
            s if s >= 1.0 => self.manual_zoom,
            s => self.manual_zoom.powf(s),
        }
    }
}

/// `radians` as the shorter way round, `-PI..=PI`.
fn short_arc(radians: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (radians + PI).rem_euclid(TAU) - PI
}
