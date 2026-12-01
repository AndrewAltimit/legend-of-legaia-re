//! A pack's `party.toml` on the play page: loading the pack re-installs the
//! boot files with the party it names, and the game entered after it plays
//! as that party (`legaia_engine_session::party_override`).
//!
//! The play bundle does not link the pass. The first load answers
//! `party_needed`; the page runs the pass in the party module
//! (`legaia-web-party`, the same `apply_party` this test calls), hands the
//! files to `install_party_files` and loads the pack again.

use crate::runtime::LegaiaRuntime;

fn delilas_road_bundle() -> Vec<u8> {
    example_bundle("delilas-road")
}

fn example_bundle(name: &str) -> Vec<u8> {
    let dir = format!("{}/../../packs/examples/{name}", env!("CARGO_MANIFEST_DIR"));
    let files: legaia_expansion_format::PackFiles =
        legaia_expansion_format::read_files(std::path::Path::new(&dir))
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
        rt.load_disc(std::fs::read(&disc).expect("read the disc"), String::new())
            .is_ok()
    );
    let t = std::time::Instant::now();
    let first: serde_json::Value =
        serde_json::from_str(&rt.load_expansion_core(&delilas_road_bundle())).unwrap();
    assert_eq!(first["ok"], false, "the party comes first: {first}");
    let party_json = first["party_needed"].to_string();
    assert_ne!(party_json, "null", "{first}");
    // What the page does with the party module.
    let party: legaia_expansion_format::party::PartySection =
        serde_json::from_str(&party_json).unwrap();
    let files = legaia_engine_session::party_override::apply_party(
        rt.party_boot_prot().unwrap(),
        rt.party_boot_scus().unwrap(),
        rt.party_boot_cdname().as_deref(),
        &party,
    )
    .expect("the party pass");
    assert_eq!(
        rt.install_party_files(files.prot, files.scus, &party_json),
        ""
    );
    let v: serde_json::Value =
        serde_json::from_str(&rt.load_expansion_core(&delilas_road_bundle())).unwrap();
    // The page's cost of the pass and the re-install (native build of the
    // same code the party module runs).
    eprintln!("party pack load + re-install: {:?}", t.elapsed());
    assert_eq!(v["ok"], true, "{v}");
    assert!(
        v["warnings"].to_string().contains("re-installed"),
        "the page is told the disc was re-installed: {v}"
    );
    let installed: serde_json::Value = serde_json::from_str(&rt.installed_party_json()).unwrap();
    assert_eq!(
        installed["line"],
        "Plays as Gi (Vahn), Lu (Noa), Che (Gala)"
    );
    let info: serde_json::Value =
        serde_json::from_str(&rt.expansion_bundle_info(&delilas_road_bundle())).unwrap();
    assert_eq!(info["summary"]["party"]["applies_at_boot"], true, "{info}");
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
    // A pack with no party over the installed one (the Delilas pack turned
    // off, or a hot reload that dropped its party.toml): the page is asked
    // to load its disc again, which brings the retail party back.
    let other: serde_json::Value =
        serde_json::from_str(&rt.load_expansion_core(&example_bundle("hard-mode"))).unwrap();
    assert_eq!(other["ok"], false, "{other}");
    assert_eq!(other["party_restore"], true, "{other}");
    assert!(
        rt.load_disc(std::fs::read(&disc).expect("read the disc"), String::new())
            .is_ok()
    );
    assert_eq!(rt.installed_party_json(), "null");
    let v: serde_json::Value =
        serde_json::from_str(&rt.load_expansion_core(&example_bundle("hard-mode"))).unwrap();
    assert_eq!(v["ok"], true, "{v}");
    rt.enter_field("town01").expect("enter Rim Elm");
    let host = rt.scene_host.host().expect("a host");
    let names: Vec<&str> = (0..3).map(|i| host.world.party_name(i)).collect();
    assert_eq!(names, ["Vahn", "Noa", "Gala"]);
}
