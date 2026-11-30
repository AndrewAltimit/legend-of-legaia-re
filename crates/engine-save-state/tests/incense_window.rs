//! The Incense window is not save state.
//!
//! Retail keeps it at `0x8007B600`, inside the `SCUS_942.54` image and below
//! the `0x1A18`-byte window a save copies (`0x80084140`), and the mode-entry
//! reset `FUN_8001DCF8` does not list it: a card load does not restore it and
//! a New Game does not clear it, so the steps left keep draining in the next
//! file until the console is reset (the "Incense file transfer"). The engine
//! holds it on `FieldLocomotion::walk_regen_window`, outside every save, and
//! these pin that it survives both.

use legaia_engine_core::world::*;
use legaia_engine_save_state::WorldSaveState;

#[test]
fn a_card_load_keeps_the_incense_window_running() {
    let mut saved = World::new();
    saved.load_party(legaia_save::Party::zeroed(1));
    let sf = saved.save_full();

    let mut world = World::new();
    world.locomotion.walk_regen_window = 180;
    world.load_full(sf);
    assert_eq!(
        world.locomotion.walk_regen_window, 180,
        "loading another file leaves the steps that were left"
    );
}

#[test]
fn a_new_game_keeps_the_incense_window_running() {
    let mut world = World::new();
    world.load_party(legaia_save::Party::zeroed(1));
    world.locomotion.walk_regen_window = 180;
    world.begin_new_game();
    assert_eq!(
        world.locomotion.walk_regen_window, 180,
        "New Game's reset list does not include the window"
    );
}

#[test]
fn a_fresh_engine_starts_with_no_incense() {
    assert_eq!(World::new().locomotion.walk_regen_window, 0);
}
