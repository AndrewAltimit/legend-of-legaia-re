//! Disc-gated: the play page draws each placed object's own morph on a
//! shared pack slot, as the native window does.
//!
//! `jou`'s flesh mound by the save statue is two placed objects (records
//! `0` and `11`) drawing env-pack slot `1` on op-`0x4B` envelopes of
//! different rates. Retail stages each actor's lanes onto its own draw
//! (`FUN_8001ADA4` -> `FUN_8001C604`); the slot's shared mesh follows
//! record `0`, and record `11`'s draw takes a mesh of its own
//! (`field_object_morph_draws` / `field_object_morph_positions`) that
//! pulses on its own rhythm.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

#![cfg(not(target_arch = "wasm32"))]

use legaia_web_play::runtime::LegaiaRuntime;

#[test]
fn the_page_draws_each_mound_on_its_own_envelope() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(std::fs::read(disc).expect("read disc"), String::new())
        .expect("load disc");
    rt.enter_field("jou").expect("enter jou");
    let slots = rt.field_placement_slots();
    let mut own: std::collections::BTreeMap<u32, Vec<Vec<f32>>> = Default::default();
    for _ in 0..240 {
        rt.set_pad(0);
        rt.tick_frame().expect("tick");
        // The shared mesh's own re-stages, as the page drains them.
        for slot in rt.field_morph_slots() {
            let _ = rt.field_morph_positions(slot);
        }
        for i in rt.field_object_morph_draws() {
            let pos = rt.field_object_morph_positions(i);
            own.entry(i).or_default().push(pos);
        }
    }
    let on_slot_1: Vec<u32> = own
        .keys()
        .copied()
        .filter(|&i| slots.get(i as usize) == Some(&1))
        .collect();
    assert!(
        !on_slot_1.is_empty(),
        "a slot-1 mound draws its own morph: {:?}",
        own.keys().collect::<Vec<_>>()
    );
    for i in on_slot_1 {
        let states = &own[&i];
        let live: Vec<&Vec<f32>> = states.iter().filter(|p| !p.is_empty()).collect();
        assert!(live.len() > 10, "placement {i} re-stages as its lanes move");
        assert!(
            live.windows(2).any(|w| w[0] != w[1]),
            "placement {i}'s own mesh moves"
        );
    }
}
