//! Disc-gated: the page's party record carries the morph source, so
//! `play_battle_actor_morph` hands the page a party member's blended mesh as
//! it does a monster's. Noa's weapon `0x11` links two clip-morph lanes into
//! her left swing (action slot `0xC`) at load (`FUN_80052FA0`); at frame 8
//! the first blends at full weight (`World::battle_morphed_tmd`, the port of
//! `FUN_800495C8`). Skip-passes without `LEGAIA_DISC_BIN` or the extracted
//! tree.

use super::party_actor_render;
use legaia_engine_battle::battle_anim::MonsterAnimPlayer;
use legaia_engine_core::battle_party_form::install_party_battle_forms;
use legaia_engine_core::world::World;
use legaia_engine_scene::scene::ProtIndex;
use std::path::PathBuf;

const NOA: usize = 1;
const LEFT_SWING: u8 = 0xC;
/// The char record's equipped-weapon byte (`+0x196 + 2`, section 2).
const WEAPON_OFFSET: usize = 0x198;

fn extracted() -> Option<PathBuf> {
    std::env::var_os("LEGAIA_DISC_BIN")?;
    let mut dirs = Vec::new();
    if let Some(d) = std::env::var_os("LEGAIA_EXTRACTED_DIR") {
        dirs.push(PathBuf::from(d));
    }
    dirs.push(PathBuf::from("../../extracted"));
    dirs.push(PathBuf::from("extracted"));
    dirs.into_iter().find(|d| d.join("PROT.DAT").is_file())
}

#[test]
fn party_record_carries_the_morph_source_the_swing_blends() {
    let Some(dir) = extracted() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted tree missing");
        return;
    };
    let index = ProtIndex::open_extracted(&dir).expect("open extracted tree");
    let mut world = World::default();
    let blank = vec![0u8; 0x414];
    let mut noa = blank.clone();
    noa[WEAPON_OFFSET] = 0x11;
    world.party.roster.members = (0..4)
        .map(|i| {
            legaia_save::CharacterRecord::parse(if i == NOA { &noa } else { &blank })
                .expect("record")
        })
        .collect();
    world.party.party_count = 3;
    world.enter_battle(3, 1);
    let forms = install_party_battle_forms(&index, &mut world);
    let form = forms
        .forms
        .iter()
        .find(|f| f.member == NOA)
        .expect("Noa's form");
    let render = party_actor_render(form).expect("Noa's render record");
    let src = render
        .morph_src
        .as_ref()
        .expect("an assembled form carries its morph source");

    let clips = world.actors[NOA]
        .battle_action_clips
        .clone()
        .expect("action clips");
    let swing = clips[usize::from(LEFT_SWING)].clone().expect("left swing");
    let player = MonsterAnimPlayer::new(&swing).expect("player");
    world.set_actor_battle_animation(NOA, player);
    world.actors[NOA].battle.current_anim = LEFT_SWING;
    assert!(world.seat_battle_clip_cursor(NOA, LEFT_SWING, 8 * 16));

    // What `play_battle_actor_morph` builds: the blended mesh through the
    // upload's own builder, which must line up with the upload vertex for
    // vertex or the export hands the page nothing.
    let morphed = world
        .battle_morphed_tmd(NOA, &src.0)
        .expect("the swing's first lane blends at frame 8");
    let blended: Vec<f32> = legaia_tmd::mesh::tmd_to_vram_mesh(&morphed, &src.1)
        .positions
        .iter()
        .flatten()
        .copied()
        .collect();
    let rest = render.mesh.positions();
    assert_eq!(blended.len(), rest.len(), "the export's length guard holds");
    assert_ne!(blended, rest, "the weapon's run moves");
}
