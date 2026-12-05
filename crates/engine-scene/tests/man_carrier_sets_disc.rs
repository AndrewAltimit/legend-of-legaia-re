//! Disc-gated: how many scenes carry a MAN, per precisely named set.
//!
//! "Scenes with a MAN" is several different counts depending on which set is
//! meant, and pages that quote one number for another disagree. This census
//! measures each set off the disc and pins it:
//!
//!   - **CDNAME scenes**: every `#define` in `CDNAME.TXT` that loads as a
//!     scene block.
//!   - **scenes with a field MAN**: blocks whose [`Scene::field_man_payload`]
//!     (the asset-table bundle MAN, else the first streaming variant)
//!     returns bytes that pass the MAN check below.
//!   - **MAN carriers**: [`scene_man_carriers`] summed over every block - the
//!     bundle MAN plus each payload-distinct streaming variant MAN.
//!   - **bare scene bundles**: PROT entries whose `scene_asset_table` sits at
//!     offset 0 (`resolve(..).table_base == 0`), disc-wide, with or without a
//!     CDNAME block owning them; and of those, the ones whose type-`0x03`
//!     descriptor decodes to a MAN.
//!
//! The MAN check is on the *decoded* bytes, never on "the LZS decode
//! returned": the payload must decode to its declared size, `man_section`
//! must parse it, and its flat `[P0..P1..P2]` record table must start at 0,
//! ascend strictly and stay below `u24_at_28` (the tiling law in
//! `docs/reference/re-settled-threads/measurement-corpus.md`).
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset or `extracted/` is missing.

use std::collections::BTreeSet;
use std::path::PathBuf;

use legaia_engine_scene::man_census::scene_man_carriers;
use legaia_engine_scene::scene::{ProtIndex, Scene};
use legaia_engine_scene::scene_bundle::{BundleSource, extract_man_payload, find_bundle};
use legaia_scene_formats::scene_asset_table;

fn extracted_dir() -> Option<PathBuf> {
    for c in ["extracted", "../extracted", "../../extracted"] {
        let d = PathBuf::from(c);
        if d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists() {
            return Some(d);
        }
    }
    None
}

/// The decoded-bytes MAN check: parses, and its record table tiles the data
/// region in order.
fn is_man(bytes: &[u8]) -> bool {
    let Ok(m) = legaia_scene_formats::man_section::parse(bytes) else {
        return false;
    };
    let flat: Vec<u32> = m.partitions.iter().flatten().copied().collect();
    if flat.is_empty() {
        return true;
    }
    flat[0] == 0
        && flat.windows(2).all(|w| w[0] < w[1])
        && *flat.last().unwrap() < m.header.u24_at_28
}

#[test]
fn man_carrier_sets_are_pinned() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing - run `legaia-extract` first");
        return;
    };
    let index = ProtIndex::open_extracted(&extracted).expect("open ProtIndex");
    let cdname = std::fs::read_to_string(extracted.join("CDNAME.TXT")).expect("CDNAME");
    let names: Vec<String> = cdname
        .lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            (w.next() == Some("#define")).then(|| w.next().map(str::to_string))?
        })
        .collect();

    let mut loaded = 0usize;
    let mut field_man = 0usize;
    let mut field_man_from_bundle = 0usize;
    let mut field_man_from_stream = Vec::new();
    let mut with_carrier = 0usize;
    let mut carriers = 0usize;
    let mut variant_carriers = 0usize;
    let mut multi_carrier = Vec::new();
    let mut bundle_kinds = [0usize; 3]; // plain, scripted, v12-embedded (MAN-bearing)
    let mut bundle_entries: BTreeSet<u32> = BTreeSet::new();
    let mut no_man = Vec::new();
    let mut unloadable = Vec::new();
    for name in &names {
        let Ok(scene) = Scene::load(&index, name) else {
            unloadable.push(name.clone());
            continue;
        };
        loaded += 1;
        let cs = scene_man_carriers(&index, &scene);
        assert!(
            cs.iter().all(|c| is_man(&c.payload)),
            "{name}: carrier fails the MAN check"
        );
        if !cs.is_empty() {
            with_carrier += 1;
        }
        if cs.len() > 1 {
            multi_carrier.push(format!("{name}:{}", cs.len()));
        }
        carriers += cs.len();
        variant_carriers += cs.iter().filter(|c| c.chunk_offset.is_some()).count();

        let bundle_man = find_bundle(&scene).and_then(|b| {
            let bytes = index.entry_bytes(b.entry_idx()).ok()?;
            let man = extract_man_payload(&b, &bytes).ok()??;
            is_man(&man).then_some(b)
        });
        if let Some(b) = &bundle_man {
            bundle_entries.insert(b.entry_idx());
            let k = match b {
                BundleSource::Plain { .. } => 0,
                BundleSource::Scripted { .. } => 1,
                BundleSource::V12Embedded { .. } => 2,
            };
            bundle_kinds[k] += 1;
        }
        match scene.field_man_payload(&index) {
            Ok(Some(man)) if is_man(&man) => {
                field_man += 1;
                if bundle_man.is_some() {
                    field_man_from_bundle += 1;
                } else {
                    field_man_from_stream.push(name.clone());
                }
            }
            _ => no_man.push(name.clone()),
        }
    }

    // Disc-wide bare bundles: table at offset 0, owner block or not.
    let (mut bare, mut bare_man, mut prefixed, mut prefixed_man) = (0, 0, 0, 0);
    let mut bare_man_entries: BTreeSet<u32> = BTreeSet::new();
    for idx in 0..index.entry_count() as u32 {
        let Ok(bytes) = index.entry_bytes(idx) else {
            continue;
        };
        let Some(r) = scene_asset_table::resolve(&bytes) else {
            continue;
        };
        let man = scene_asset_table::decode_slot_by_type(&bytes, 0x03)
            .and_then(Result::ok)
            .is_some_and(|m| is_man(&m));
        if r.table_base == 0 {
            bare += 1;
            if man {
                bare_man += 1;
                bare_man_entries.insert(idx);
            }
        } else {
            prefixed += 1;
            prefixed_man += usize::from(man);
        }
    }
    let unowned: Vec<u32> = bare_man_entries
        .difference(&bundle_entries)
        .copied()
        .collect();

    eprintln!(
        "[man-sets] {} CDNAME defines, {loaded} load as scenes; not: {unloadable:?}",
        names.len()
    );
    eprintln!(
        "[man-sets] {field_man} scenes with a field MAN ({field_man_from_bundle} from a bundle, \
         streaming-only {field_man_from_stream:?}); without: {no_man:?}"
    );
    eprintln!(
        "[man-sets] {with_carrier} scenes with a carrier, {carriers} carriers \
         ({variant_carriers} streaming variants); multi {multi_carrier:?}"
    );
    eprintln!(
        "[man-sets] bundle MAN per scene: plain {} scripted {} v12 {}; {} distinct entries",
        bundle_kinds[0],
        bundle_kinds[1],
        bundle_kinds[2],
        bundle_entries.len()
    );
    eprintln!(
        "[man-sets] disc-wide: {bare} bare tables ({bare_man} with a MAN), {prefixed} \
         prescript-prefixed ({prefixed_man} with a MAN); bare MAN entries no scene resolves: \
         {unowned:?}"
    );

    // CDNAME: 125 defines, of which `music_test` has no block to load.
    assert_eq!((names.len(), loaded), (125, 124));
    assert_eq!(unloadable, ["music_test"]);
    // 101 of the 124 scenes carry a field MAN: 90 out of their bundle, 11
    // (dolk2, rikuroa, rikuroa2, rayman, station, balden2, ropeway2, taiku,
    // doman, nilboa2, eddoman) only out of a streaming variant.
    assert_eq!((field_man, field_man_from_bundle), (101, 90));
    assert_eq!(field_man_from_stream.len(), 11);
    // 103 carriers over those 101 scenes: the 90 bundle MANs plus 13 streaming
    // variants; taiku2 and edbalden hold both.
    assert_eq!((with_carrier, carriers, variant_carriers), (101, 103, 13));
    assert_eq!(multi_carrier, ["taiku2:2", "edbalden:2"]);
    // Every bundle MAN is a bare (offset-0) table, one distinct PROT entry per
    // scene, and those 90 are every bare bundle on the disc.
    assert_eq!(bundle_kinds, [90, 0, 0]);
    assert_eq!(bundle_entries.len(), 90);
    assert_eq!((bare, bare_man, prefixed), (90, 90, 0));
    assert!(unowned.is_empty());
}
