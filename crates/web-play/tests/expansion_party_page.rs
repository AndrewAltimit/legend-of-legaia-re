//! A pack's `party.toml` on the play page: loading the pack re-installs the
//! boot files with the party it names, and the game entered after it plays
//! as that party (`legaia_engine_session::party_override`).

use crate::runtime::LegaiaRuntime;

fn delilas_road_bundle() -> Vec<u8> {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../packs/examples/delilas-road"
    );
    let files: legaia_expansion_format::PackFiles =
        legaia_expansion_format::read_files(std::path::Path::new(dir))
            .expect("read")
            .into_iter()
            .filter(|(p, _)| legaia_expansion_format::is_known_path(p))
            .collect();
    legaia_expansion_format::bundle::write_bundle(&files).expect("bundle")
}

/// Disc-gated: the example character mod turns Vahn, Noa and Gala into Gi,
/// Lu and Che on the page, without touching the disc.
#[test]
fn a_party_pack_reinstalls_the_disc_with_its_party() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let mut rt = LegaiaRuntime::new();
    assert!(
        rt.load_disc(std::fs::read(disc).expect("read the disc"), String::new())
            .is_ok()
    );
    let v: serde_json::Value =
        serde_json::from_str(&rt.load_expansion_core(&delilas_road_bundle())).unwrap();
    assert_eq!(v["ok"], true, "{v}");
    assert!(
        v["warnings"].to_string().contains("re-installed"),
        "the page is told the disc was re-installed: {v}"
    );
    rt.enter_field("town01").expect("enter Rim Elm");
    let host = rt.scene_host.host().expect("a host");
    let names: Vec<&str> = (0..3).map(|i| host.world.party_name(i)).collect();
    assert_eq!(names, ["Gi", "Lu", "Che"]);
    // Loading it again keeps the installed files.
    let again: serde_json::Value =
        serde_json::from_str(&rt.load_expansion_core(&delilas_road_bundle())).unwrap();
    assert!(
        !again["warnings"].to_string().contains("re-installed"),
        "{again}"
    );
}
