//! [`ClipCursorSeed`]: where each combatant's playing clip stood in the
//! capture - the anim node's cursor `+0x68` - with its environment
//! hand-off.
//!
//! A replay reaches a capture's phase on its own clock: the pad path it
//! drives, the rounds it commits. A looping clip (every idle stance) is a
//! clock too, and nothing ties the replay's to retail's, so a seat that
//! landed the right phase still draws its combatants mid-sway at another
//! keyframe. The capture holds each node's cursor; the frame takes it.

/// One battle slot's playing clip as the capture shows it: engine actor
/// slot, the clip `+0x1D9`, and the node cursor `+0x68` of the displayed
/// frame (12.4 sixteenths of a keyframe; below zero, the clip wrapped).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipCursorSeed {
    pub slot: u8,
    pub clip: u8,
    pub cursor: i32,
}

/// Land each seed on its slot's clip (`World::seat_battle_clip_cursor`);
/// a slot playing another clip than the capture's keeps its own cursor.
pub fn apply_clip_cursors(world: &mut legaia_engine_core::world::World, seeds: &[ClipCursorSeed]) {
    let mut any = false;
    for s in seeds {
        any |= world.seat_battle_clip_cursor(usize::from(s.slot), s.clip, s.cursor);
    }
    if any {
        world.settle_seated_clips();
    }
}

/// Pose each seed's slot on the seed's clip at its cursor whatever clip it
/// plays (`World::seat_displayed_battle_clip`): the clip the displayed frame
/// shows where the RAM's anim node has committed another since
/// (`LEGAIA_SEAT_DISPLAYED_CLIPS`, same env form as [`clip_cursors_to_env`]).
pub fn apply_displayed_clips(
    world: &mut legaia_engine_core::world::World,
    seeds: &[ClipCursorSeed],
) {
    let mut any = false;
    for s in seeds {
        any |= world.seat_displayed_battle_clip(usize::from(s.slot), s.clip, s.cursor);
    }
    if any {
        world.settle_seated_clips();
    }
}

/// `LEGAIA_SEAT_BATTLE_CLIPS`: `slot:clip:cursor`, `,`-joined.
pub fn clip_cursors_to_env(seeds: &[ClipCursorSeed]) -> String {
    seeds
        .iter()
        .map(|s| format!("{}:{}:{}", s.slot, s.clip, s.cursor))
        .collect::<Vec<_>>()
        .join(",")
}

/// The inverse of [`clip_cursors_to_env`]; malformed entries are skipped.
pub fn clip_cursors_from_env(v: &str) -> Vec<ClipCursorSeed> {
    v.split(',')
        .filter_map(|e| {
            let mut f = e.trim().split(':');
            Some(ClipCursorSeed {
                slot: f.next()?.parse().ok()?,
                clip: f.next()?.parse().ok()?,
                cursor: f.next()?.parse().ok()?,
            })
        })
        .collect()
}

/// The animation rates `+0x21D` a cast film's body seats carry as a fourth
/// field (`slot:clip:cursor:rate`), as `(slot, rate)`. A module slows a seat
/// on one arm and restores it on a later one, so a film opened between the
/// two has the rate from the state alone.
pub fn clip_rates_from_env(v: &str) -> Vec<(u8, u8)> {
    v.split(',')
        .filter_map(|e| {
            let mut f = e.trim().split(':');
            let slot = f.next()?.parse().ok()?;
            Some((slot, f.nth(2)?.parse().ok()?))
        })
        .collect()
}

/// The walk cursors over the clip's effect script `+0x1F5` and cue track
/// `+0x1F6` a cast film's body seats carry as a fifth and sixth field
/// (`slot:clip:cursor:rate:effect:cue`), as `(slot, effect, cue)`.
pub fn clip_walks_from_env(v: &str) -> Vec<(u8, u8, u8)> {
    v.split(',')
        .filter_map(|e| {
            let mut f = e.trim().split(':');
            let slot = f.next()?.parse().ok()?;
            Some((slot, f.nth(3)?.parse().ok()?, f.next()?.parse().ok()?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_seat_may_carry_its_rate() {
        let v = "0:0:71:1,1:0:112";
        assert_eq!(clip_rates_from_env(v), [(0, 1)]);
        assert_eq!(clip_cursors_from_env(v).len(), 2);
        assert!(clip_walks_from_env(v).is_empty());
        let v = "0:0:71:1:2:0,4:0:112:4:1:3";
        assert_eq!(clip_rates_from_env(v), [(0, 1), (4, 4)]);
        assert_eq!(clip_walks_from_env(v), [(0, 2, 0), (4, 1, 3)]);
    }

    #[test]
    fn env_round_trips() {
        let s = vec![
            ClipCursorSeed {
                slot: 1,
                clip: 0,
                cursor: 108,
            },
            ClipCursorSeed {
                slot: 3,
                clip: 2,
                cursor: 24,
            },
        ];
        assert_eq!(clip_cursors_from_env(&clip_cursors_to_env(&s)), s);
        assert!(clip_cursors_from_env("x:y").is_empty());
    }
}
