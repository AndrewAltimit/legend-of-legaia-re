mod helper_records;
mod interaction_slices;
mod object_contexts;
mod placement_spawn_draw;
mod scene_gates;
mod timeline_facing;
mod timeline_waits_and_walks;

/// A walk that lands while a text box is up holds its actor for the rest of
/// that game frame only: the slice after the box finds it free (`town0b`
/// `P2[7]` walks flat `0x4B` under a line and moves him, `CC 4B 51`, behind
/// it).
#[test]
fn a_walk_landed_under_a_text_box_lets_its_actor_go() {
    let mut w = crate::world::World::default();
    let mut tl = legaia_engine_field::cutscene_timeline::CutsceneTimeline::new(vec![0x21; 4], 0);
    tl.npc_walks.push(5);
    w.step_legs_under_box(&mut tl);
    assert!(tl.npc_walks.is_empty(), "no motion runs for it");
    assert_eq!(tl.npc_landed_hold, vec![5]);
    w.step_legs_under_box(&mut tl);
    assert!(tl.npc_landed_hold.is_empty());
}
