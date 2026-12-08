//! A level-up is announced by the fight's own result windows. The banner
//! widget, whose rows are the field readout's, does not repeat it once the
//! party is back in the field.

use legaia_engine_battle::levelup::LevelUpBanner;
use legaia_engine_battle_hud::battle_banner_message;
use legaia_engine_core::world::World;
use legaia_engine_mode::mode::SceneMode;

#[test]
fn a_level_up_raises_no_banner_in_the_field() {
    let mut world = World::new();
    world.party.current_level_up_banner = Some(LevelUpBanner {
        char_id: 0,
        new_level: 7,
        hp_gained: 154,
        mp_gained: 27,
        frames_remaining: LevelUpBanner::DEFAULT_FRAMES,
    });
    for mode in [SceneMode::Field, SceneMode::WorldMap, SceneMode::Battle] {
        world.mode = mode;
        assert_eq!(battle_banner_message(&world), None);
    }
}
