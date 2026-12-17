//! The per-actor mesh pass draws spawned actors only.
//!
//! `World::init_scene_animations` binds every actor slot `K` to scene TMD `K`
//! so a later field-VM spawn finds its mesh. The never-spawned slots stay
//! bound, inactive and parked at the origin; the native window used to draw
//! them all, which painted uru's whole scene pack at world `(0, 0, 0)` and
//! smeared its sky / cliff geometry over the frame (`uru_field_run` in the
//! retail comparison corpus). Retail allocates no actor for a registered
//! TMD, so nothing is drawn there.
//!
//! Disc-gated: skips (and passes) without `LEGAIA_DISC_BIN`.

use legaia_engine_scene_host::scene_host::SceneHost;

#[test]
fn uru_draws_no_unspawned_bound_actor() {
    let Some(disc) = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .filter(|p| std::path::Path::new(p).exists())
    else {
        eprintln!("skip: LEGAIA_DISC_BIN unset");
        return;
    };
    let mut host = SceneHost::open_disc(&disc).expect("open disc");
    host.enter_field_scene("uru", 0).expect("enter uru");
    let w = &host.world;

    let bound = (0..w.actors.len())
        .filter(|&i| w.actors[i].tmd_binding.is_some())
        .count();
    let unspawned_bound = (0..w.actors.len())
        .filter(|&i| w.actors[i].tmd_binding.is_some() && !w.actors[i].active)
        .count();
    // Non-vacuity: the pre-binding really leaves inactive bound slots behind.
    assert!(
        unspawned_bound > 10,
        "uru pre-binds its scene pack onto actor slots ({unspawned_bound} inactive bound)"
    );
    let drawn: Vec<usize> = (0..w.actors.len())
        .filter(|&i| w.actor_slot_drawn(i))
        .collect();
    assert!(
        drawn.iter().all(|&i| w.actors[i].active),
        "only spawned actors draw ({drawn:?})"
    );
    assert!(drawn.contains(&0), "the player (slot 0) still draws");
    println!(
        "uru: {bound} bound actor slots, {unspawned_bound} never spawned, {} drawn",
        drawn.len()
    );
}

/// The MAN loader's submode driver and scene actor sit on the top pool slots,
/// which `town01`'s 119-TMD pack covers (TMDs 62 and 63, a stretch of the
/// palisade). They are control actors with no model (retail's scene actor has
/// no object table): the pre-bind leaves them unbound, so nothing reads a
/// palisade for them (draw, floor snap, trace) and none stands at the origin.
#[test]
fn town01_handler_actors_carry_no_scene_mesh() {
    let Some(disc) = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .filter(|p| std::path::Path::new(p).exists())
    else {
        eprintln!("skip: LEGAIA_DISC_BIN unset");
        return;
    };
    let mut host = SceneHost::open_disc(&disc).expect("open disc");
    host.enter_field_scene("town01", 0).expect("enter town01");
    let w = &host.world;
    let none = legaia_engine_field::actor_handler::ActorHandler::None;
    let tmds = host
        .resources
        .as_ref()
        .map(|r| r.tmds.len())
        .expect("town01 resources");
    let handlers: Vec<usize> = (0..w.actors.len())
        .filter(|&i| w.actors[i].active && w.actors[i].handler != none)
        .collect();
    // Non-vacuity: the loader's handler actors sit on slots the pack covers.
    assert!(
        handlers.iter().any(|&i| i < tmds),
        "town01's handler actors sit inside its {tmds}-TMD pack: {handlers:?}"
    );
    for &i in &handlers {
        let a = &w.actors[i];
        assert!(
            a.tmd_binding.is_none() || a.tmd_ref.is_some(),
            "handler actor {i} ({:?}) carries scene TMD {:?}",
            a.handler,
            a.tmd_binding
        );
        assert!(!w.actor_slot_drawn(i), "handler actor {i} draws");
    }
    assert!(w.actor_slot_drawn(0), "the player still draws");
}
