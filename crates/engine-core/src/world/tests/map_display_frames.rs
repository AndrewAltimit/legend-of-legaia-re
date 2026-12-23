//! The overworld map display's own frame: what it steps and what stands still.

use super::*;
use crate::world::config::{map_display_frame_step, map_display_frame_vsyncs};
use legaia_engine_field::map_display::{MODE_INTERACTIVE, MapDisplay};

/// The display's frames bank the sea's walk steps, one a frame at the frame's
/// own step, and the walk clock banks none beside them.
#[test]
fn the_display_banks_one_clut_step_a_frame() {
    let mut w = World::new();
    w.mode = SceneMode::WorldMap;
    w.toggles.smooth_map_display = false;
    let mut display = MapDisplay::enter();
    display.mode = 2;
    display.timer = 40;
    w.world_map.map_display = Some(display);
    w.take_clut_walk_steps();
    let every = usize::from(map_display_frame_vsyncs(None, 2));
    for _ in 0..every * 4 {
        w.tick();
    }
    assert_eq!(w.take_clut_walk_steps(), vec![map_display_frame_step(2); 4]);
}

/// The render tick of game mode `0x0D` runs with `a0 = 0`, which walks no
/// actor list: the field pools hold their frame while the display is up.
#[test]
fn the_field_lists_stand_still_under_the_display() {
    let mut w = World::new();
    w.mode = SceneMode::WorldMap;
    assert!(w.field_lists_walk());
    w.world_map.map_display = Some(MapDisplay::enter());
    assert!(!w.field_lists_walk());
}

/// Frame lengths off the recordings' ring cursor, by kingdom and mode.
#[test]
fn frames_take_the_recorded_vsyncs() {
    let len = |k, m| map_display_frame_vsyncs(Some(k), m);
    assert_eq!([len(0, 2), len(1, 2), len(2, 2)], [5, 5, 6]);
    let live = MODE_INTERACTIVE;
    assert_eq!([len(0, live), len(1, live), len(2, live)], [6, 5, 6]);
    assert_eq!([len(1, 0), len(1, 1), len(2, 1)], [3, 6, 7]);
    assert_eq!(
        [map_display_frame_step(0), map_display_frame_step(2)],
        [3, 4]
    );
}
