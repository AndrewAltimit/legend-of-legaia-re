//! The party's ailments live in the save window: the packed word at each
//! character record's `+0x12E`, which retail's battle setup copies onto the
//! seated actor (`lhu v0,0x6f6(v0)` / `sh v0,0x16e(v1)` at `0x80051718`). A
//! load puts the file's words in place of the running session's.

use legaia_engine_battle_vm::status_effects::StatusKind;
use legaia_engine_core::world::*;
use legaia_engine_save_state::WorldSaveState;

fn file(word: u16) -> legaia_save::SaveFile {
    let mut saved = World::new();
    let mut party = legaia_save::Party::zeroed(2);
    party.members[1].raw[0x12E..0x130].copy_from_slice(&word.to_le_bytes());
    saved.load_party(party);
    saved.save_full()
}

#[test]
fn a_load_drops_the_running_session_s_ailments() {
    let mut world = World::new();
    world.battle.status_effects.apply(0, StatusKind::Venom);
    world.load_full(file(0));
    assert_eq!(world.battle.status_effects.display_flags(0), 0);
}

#[test]
fn a_load_brings_the_saved_ailments_back() {
    // Toxic, Rot in the right arm and the legs, Numb.
    let word = 0x0002 | 0x0010 | 0x0020 | 0x0400;
    let mut world = World::new();
    world.load_full(file(word));
    assert_eq!(world.battle.status_effects.display_flags(0), 0);
    assert_eq!(world.battle.status_effects.display_flags(1), word);
}
