//! The committed sample pack (`packs/sample/`) loads, validates clean
//! and survives both round trips the tooling uses: the `.lxpack` bundle of
//! its raw tree, and the parsed pack serialised back to files.

use std::path::PathBuf;

use legaia_expansion_format::bundle::{read_bundle, write_bundle};
use legaia_expansion_format::validate::{validate, validate_files};
use legaia_expansion_format::{ExpansionPack, read_dir_files};

fn sample_pack_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample")
}

#[test]
fn sample_pack_loads_and_validates_clean() {
    let files = read_dir_files(&sample_pack_dir()).unwrap();
    let issues = validate_files(&files, None);
    assert!(issues.is_empty(), "{issues:#?}");
    let pack = ExpansionPack::from_files(&files).unwrap();
    assert_eq!(pack.manifest.id, "sample");
    assert_eq!(pack.manifest.name, "Sample Expansion Pack");
    assert!(pack.docs.contains_key("README.md"));
    assert!(validate(&pack).is_empty());
}

#[test]
fn sample_pack_round_trips_through_a_bundle() {
    let files = read_dir_files(&sample_pack_dir()).unwrap();
    let bundle = write_bundle(&files).unwrap();
    assert_eq!(write_bundle(&files).unwrap(), bundle, "deterministic");
    assert_eq!(read_bundle(&bundle).unwrap(), files);
    let pack = ExpansionPack::from_bundle(&bundle).unwrap();
    assert_eq!(pack, ExpansionPack::from_files(&files).unwrap());
}

#[test]
fn sample_pack_round_trips_through_to_files() {
    let pack = ExpansionPack::from_dir(&sample_pack_dir()).unwrap();
    let exported = pack.to_files().unwrap();
    assert_eq!(ExpansionPack::from_files(&exported).unwrap(), pack);
    assert_eq!(pack.to_files().unwrap(), exported, "deterministic");
    assert!(validate_files(&exported, None).is_empty());
}

/// The share path end to end: the directory bundles, the bundle imports
/// through every gate with its cover, its sources unbundle to the same tree,
/// and that tree bundles to the same bytes.
#[test]
fn sample_pack_shares_byte_identically() {
    use legaia_expansion_format::{bundle, share};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs/sample");
    let files = legaia_expansion_format::read_dir_files(&root).unwrap();
    let layout: legaia_expansion_format::PackFiles = files
        .into_iter()
        .filter(|(p, _)| legaia_expansion_format::is_known_path(p))
        .collect();
    let bytes = bundle::write_bundle(&layout).unwrap();
    let imported = share::import_bundle(&bytes).unwrap();
    assert_eq!(imported.summary.id, "sample");
    assert_eq!(imported.summary.cover.as_deref(), Some("assets/cover.png"));
    assert!(imported.cover().unwrap().starts_with(b"\x89PNG"));
    assert!(imported.pack.manifest.compatibility().is_ok());
    assert_eq!(imported.files, layout);
    assert_eq!(bundle::write_bundle(&imported.files).unwrap(), bytes);
    // An unchanged pack diffs empty against itself.
    let d = legaia_expansion_format::diff::diff_packs(&imported.pack, &imported.pack);
    assert!(d.is_empty());
}

/// A `gone` condition is checked like any other: one naming a boss the pack
/// does not have is an issue, for each kind of thing that takes one.
#[test]
fn a_gone_condition_naming_nothing_is_reported() {
    let clean = ExpansionPack::from_dir(&sample_pack_dir()).unwrap();
    let mut pack = clean.clone();
    let hall = pack.maps.get_mut("genesis_4f").unwrap();
    let nobody = |g: &mut legaia_expansion_format::quest::Prerequisites| {
        g.bosses = vec!["nobody".into()];
    };
    nobody(&mut hall.props[0].gone);
    nobody(&mut hall.lighting.lamps[0].gone);
    nobody(&mut hall.emitters[0].gone);
    let issues = validate(&pack);
    let named = |what: &str| {
        issues
            .iter()
            .any(|i| format!("{i:?}").contains(what) && format!("{i:?}").contains("nobody"))
    };
    for what in ["props", "lamps", "emitters"] {
        assert!(named(what), "{what}: {issues:#?}");
    }
}
