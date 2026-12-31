//! Disc-gated oracle for lifting a **fan-patched** disc
//! (`translate lift-official --baseline`), the path a community translation
//! shipped as a binary patch takes.
//!
//! Needs three images: the USA disc (`LEGAIA_DISC_BIN`), the fan-patched disc
//! (`LEGAIA_FANPATCH_DISC_BIN`) and the retail disc that patch was built on
//! (`LEGAIA_FANPATCH_BASE_BIN`) - e.g. the Brazilian Portuguese patch applied
//! to the Spanish disc, and the Spanish disc. Skips + passes when any is unset
//! (no Sony bytes committed / CI).
//!
//! What it pins, each a defect a real fan patch surfaced:
//!
//! - every dialog line pairs or is reported as undecided, and only a handful
//!   are undecided - a chest line the patch
//!   shortened to its item token fails the scan's quality gate on that side
//!   only, and the carrier's ungated framing list is what still pairs it;
//! - every overlay UI pool and SCUS system-string pool pairs - a label the
//!   dialog gate refuses (`p/ equipar`) or an extra label variant mid-pool
//!   used to fail or slide the whole pool;
//! - the baseline filter keeps a line with no prose of its own (a chest line
//!   reduced to its item token): the retail disc carries the same bytes
//!   because the construction is the same in both languages, and blanking it
//!   put the English line back into a translated sentence.

use legaia_disc_patch::disc::DiscPatcher;
use legaia_translate::lift;

fn load(var: &str) -> Option<Vec<u8>> {
    let p = std::path::PathBuf::from(std::env::var_os(var)?);
    p.is_file().then(|| std::fs::read(&p).ok()).flatten()
}

/// A line built only from control tokens and punctuation.
fn token_only(markup: &str) -> bool {
    let mut depth = 0usize;
    !markup.chars().any(|c| {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        depth == 0 && c.is_alphabetic()
    })
}

#[test]
fn fan_patch_lift_pairs_every_carrier_and_keeps_token_lines() {
    let (Some(usa), Some(patched), Some(base)) = (
        load("LEGAIA_DISC_BIN"),
        load("LEGAIA_FANPATCH_DISC_BIN"),
        load("LEGAIA_FANPATCH_BASE_BIN"),
    ) else {
        eprintln!(
            "[skip] LEGAIA_DISC_BIN / LEGAIA_FANPATCH_DISC_BIN / LEGAIA_FANPATCH_BASE_BIN unset"
        );
        return;
    };
    let usa = DiscPatcher::open(usa).expect("open USA disc");
    let patched = DiscPatcher::open(patched).expect("open patched disc");
    let base = DiscPatcher::open(base).expect("open base disc");

    let (mut pack, rep) = lift::lift_official(&usa, &patched).expect("lift the patch");
    let unpaired = rep.man.unpaired() + rep.raw.unpaired();
    assert_eq!(unpaired, rep.undecided.len(), "unpaired lines are reported");
    assert!(
        unpaired * 500 < rep.man.total + rep.raw.total,
        "{unpaired} lines undecided"
    );
    // One USA line has no counterpart: `'s magic level increased.` follows
    // a name the code draws first, while the Spanish build splits its line
    // around the name (`El nivel de magia de` .. ` ha aumentado!`). It stays
    // unpaired rather than taking half a sentence.
    let unpaired_ui: Vec<&str> = pack
        .sections
        .ui_menu
        .iter()
        .filter(|e| e.translation.is_empty())
        .map(|e| e.key.as_str())
        .collect();
    assert!(unpaired_ui.contains(&"ui:898:0x801f6844"));
    // A later revision of the patch rewrites three more menu strings past what
    // the pools can pair.
    let known = [
        "ui:898:0x801f6844",
        "ui:899:0x801ce8e6",
        "ui:899:0x801e46e4",
        "ui:899:0x801e4700",
    ];
    let unknown: Vec<_> = unpaired_ui.iter().filter(|k| !known.contains(k)).collect();
    assert!(
        unknown.is_empty(),
        "overlay UI strings unpaired: {unknown:?}"
    );
    assert_eq!(
        rep.system_paired, rep.system_total,
        "every SCUS system string pairs"
    );

    let (base_pack, _) = lift::lift_official(&usa, &base).expect("lift the base");
    let tokens_before = pack
        .sections
        .iter()
        .flat_map(|(_, es)| es.iter())
        .filter(|e| !e.translation.is_empty() && token_only(&e.translation))
        .count();
    let blanked = lift::drop_baseline_text(&mut pack, &base_pack);
    let tokens_after = pack
        .sections
        .iter()
        .flat_map(|(_, es)| es.iter())
        .filter(|e| !e.translation.is_empty() && token_only(&e.translation))
        .count();
    assert!(blanked > 0, "the patch leaves some retail lines alone");
    assert!(tokens_before > 0, "the patch carries token-only lines");
    assert_eq!(
        tokens_after, tokens_before,
        "the baseline filter blanked a line with no prose of its own"
    );
    eprintln!(
        "[ok] fan patch: {} MAN + {} raw lines, {} UI + {} SCUS strings paired; \
         {blanked} baseline lines blanked, {tokens_after} token-only lines kept",
        rep.man.paired, rep.raw.paired, rep.ui_paired, rep.system_paired
    );
}
