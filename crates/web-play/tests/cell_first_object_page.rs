//! Disc-gated: the page draws a grid cell's mesh cut to its first object, as
//! the native window does (`field_env::lay_cell_meshes`). The page draws by
//! env slot, so the cut copies need slots of their own past the pack's.

use legaia_web_play::runtime::LegaiaRuntime;

#[test]
fn the_page_draws_one_object_a_cell() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let bytes = std::fs::read(&disc).expect("read disc");
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(bytes, String::new()).expect("load disc");
    // `conc3`'s four cells of a mesh with several objects; `map03`'s mountains,
    // which are landmarks on some tiles and decorations on others.
    for scene in ["conc3", "map03"] {
        rt.enter_field(scene).expect("enter");
        let status: serde_json::Value =
            serde_json::from_str(&rt.field_status_json()).expect("status");
        let pack = status["pack_count"].as_u64().expect("pack_count") as u32;
        let cells = if scene == "map03" {
            let first = rt.field_decoration_start() as usize;
            let slots = rt.field_placement_slots();
            assert!(slots[..first].iter().all(|&s| s < pack), "landmarks whole");
            slots[first..].to_vec()
        } else {
            rt.field_terrain_slots()
        };
        let cut: Vec<u32> = cells.into_iter().filter(|&s| s >= pack).collect();
        if scene == "conc3" {
            assert_eq!(cut.len(), 4, "{cut:?}");
        }
        assert!(!cut.is_empty(), "{scene}");
        for s in cut {
            rt.field_mesh_posed(s, 0).expect("mesh");
            assert!(!rt.field_mesh_indices().is_empty(), "{scene} slot {s}");
        }
    }
}
