//! Disc-gated: a press on `retock`'s shop counter reaches the shopkeeper.
//!
//! The shopkeeper is placement 26 (`P1[26]`, at `(14976, 1728)`), and the
//! counter in front of him is a placed object of the touch class whose box
//! (`(14944, 1680)` either side `0x50`) covers his. A walked retail capture
//! (pad only, from `retock_field_card_boot`) stands the player against the
//! counter at `(15086, 1708)` facing X-, where the probe point `(15022,
//! 1708)` is inside both boxes, and presses: the touch post `FUN_801D5B5C`
//! (`ra 0x801D0874`) lands on the counter, the list's later actor, and the
//! counter's record then raises the shopkeeper's touch bit through op `0x31`
//! (`0x801DEDB0`, `ra 0x801DE8B0`), whose own tick counts the touch on the
//! next frame. So the press posts on the last actor boxed and the
//! shopkeeper still speaks, through the counter.
//!
//! REF: FUN_801CF9F4, FUN_801D01B0 (0x801D085C..0x801D086C), FUN_801D5B5C, FUN_801DE840
//!
//! Skip-passes without disc data (CLAUDE.md convention).

use legaia_engine_core::world::FieldInteractTarget;
use legaia_engine_scene_host::scene_host::SceneHost;
use legaia_engine_system::input::PadButton;

/// The shopkeeper.
const SHOPKEEPER: u8 = 26;
/// The story flag that seats him.
const STAGE: usize = 0x357;

fn open_host() -> Option<SceneHost> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return None;
    }
    for c in ["extracted", "../extracted", "../../extracted"] {
        let d = std::path::PathBuf::from(c);
        if d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists() {
            return SceneHost::open_extracted(&d).ok();
        }
    }
    let disc = std::env::var_os("LEGAIA_DISC_BIN")?;
    SceneHost::open_disc(std::path::PathBuf::from(disc)).ok()
}

#[test]
fn a_press_on_the_counter_reaches_the_shopkeeper() {
    let Some(mut host) = open_host() else {
        return;
    };
    host.world.toggles.use_vm_dialogue = true;
    // The story stage of `retock_field_card_boot`: of its flag bank, `0x357`
    // alone seats the shopkeeper and leaves his counter solid.
    let flags = &mut host.world.flags.system_flags;
    if flags.len() <= STAGE / 8 {
        flags.resize(STAGE / 8 + 1, 0);
    }
    flags[STAGE / 8] |= 0x80 >> (STAGE % 8);
    host.enter_field_scene("retock", 0).expect("enter retock");
    for _ in 0..90 {
        host.tick().expect("tick");
    }
    assert_eq!(
        host.world.npcs.positions.get(&SHOPKEEPER),
        Some(&(14_976, 1728)),
        "the shopkeeper stands behind his counter"
    );
    // Walk west into the counter from the room's open side, as the capture
    // did, until its box stops the walk.
    let s = usize::from(host.world.player_actor_slot.expect("player"));
    host.world.actors[s].move_state.world_x = 15_196;
    host.world.actors[s].move_state.world_z = 1708;
    for _ in 0..40 {
        host.world.set_pad(PadButton::Left.mask());
        host.tick().expect("tick");
    }
    host.world.set_pad(0);
    for _ in 0..4 {
        host.tick().expect("tick");
    }
    let ms = &host.world.actors[s].move_state;
    let (x, z) = (ms.world_x, ms.world_z);
    let target = host.world.field_interact_target();
    eprintln!(
        "[retock counter] player ({x}, {z}) heading {:#x} target {target:?}",
        ms.render_26
    );
    assert!(
        matches!(target, Some(FieldInteractTarget::Object(_))),
        "the counter, later in the list, takes the press from the shopkeeper: {target:?}"
    );
    let mut speakers = Vec::new();
    for f in 0..300u32 {
        let pad = if f == 0 || (host.world.dialogue_owns_input() && f % 6 == 0) {
            PadButton::Cross.mask()
        } else {
            0
        };
        host.world.set_pad(pad);
        host.tick().expect("tick");
        if let Some(d) = host
            .world
            .dialog
            .inline
            .as_ref()
            .filter(|d| d.panel.is_some())
            && speakers.last() != Some(&d.npc_slot)
        {
            speakers.push(d.npc_slot);
        }
    }
    eprintln!("[retock counter] speakers {speakers:?}");
    assert!(
        speakers.contains(&Some(SHOPKEEPER)),
        "the counter's record hands the press to the shopkeeper: {speakers:?}"
    );
}
