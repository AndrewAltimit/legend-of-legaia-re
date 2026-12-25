//! The field-side state a test above this crate seeds and reads directly.
//!
//! `psx-retail-exec`'s field-VM differentials step the real [`World`] on
//! state they generate and compare what a field op leaves against the
//! retail kernel. Some of that state is `pub(crate)` for every other caller;
//! this trait re-exposes the few words those tests need under their own
//! names, and only when the `test-drivers` feature is on, which only test
//! crates' `[dev-dependencies]` enable (the battle side is
//! [`super::test_drivers::BattleTestDrivers`]).
//!
//! Closed to new methods: a new driver is a `#[cfg(feature = "test-drivers")]`
//! `impl World` block in the module of the arm it drives, so tests for different
//! arms never edit this file.

use super::World;

pub trait FieldTestDrivers {
    /// The screen-effect colour tween's latched target RGB, retail's
    /// `_DAT_8007BCCD..CF` (op `34` sub `0`).
    fn effect_target_rgb(&self) -> [i16; 3];
    /// Seed that latch, as a previous `34 0x` left it.
    fn seed_effect_target_rgb(&mut self, rgb: [i16; 3]);
    /// One tick of the tile board walker's state 2 on actor `slot`
    /// (`World::tile_board_walk_step`, `FUN_801EF2B0` `0x801EFA88`) toward
    /// the committed target, `game_frame` whether the tick is a game frame;
    /// a no-op with none.
    fn tile_board_walk(&mut self, slot: usize, game_frame: bool);
    /// Seed the kind-0 warp's timer `_DAT_8007B6B0` and post-warp pad hold
    /// `_DAT_8007B6B4`, the two encounter holds the warp owns.
    fn seed_warp_holds(&mut self, timer: i32, hold: i32);
    /// One game tick of the region reader's caller, the field's or (with
    /// `overworld`) the world map's, under a parked field screen when
    /// `screen_up` (scratch bit `0x1F800394 & 0x8000`). Answers whether a
    /// random fight is committed.
    fn region_reader_tick(&mut self, overworld: bool, screen_up: bool) -> bool;
}

impl FieldTestDrivers for World {
    fn effect_target_rgb(&self) -> [i16; 3] {
        self.presentation.effect_target_rgb
    }
    fn seed_effect_target_rgb(&mut self, rgb: [i16; 3]) {
        self.presentation.effect_target_rgb = rgb;
    }
    fn tile_board_walk(&mut self, slot: usize, game_frame: bool) {
        if let Some((tx, tz)) = self.board.target {
            self.tile_board_walk_step(slot, tx, tz, game_frame);
        }
    }
    fn seed_warp_holds(&mut self, timer: i32, hold: i32) {
        self.locomotion.warp.timer = timer;
        self.locomotion.warp.hold = hold;
    }
    fn region_reader_tick(&mut self, overworld: bool, screen_up: bool) -> bool {
        self.clock.game_tick_fired = true;
        self.field_vm.submode_screen.open = screen_up;
        if overworld {
            self.live_world_map_tick();
            self.world_map.pending_encounter.is_some()
        } else {
            self.live_field_tick();
            self.encounter_owns_player()
        }
    }
}
