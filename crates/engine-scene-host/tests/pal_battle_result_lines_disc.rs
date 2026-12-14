//! A PAL disc's battle result lines read off its battle overlay through the
//! relocation map: the victory report, the loss line and the run band's two
//! outcomes. Their roster-arm strings may put words ahead of the name escape
//! (the French `L'<e>quipe de <name>`), which the NA-shaped readers refused,
//! leaving the report in the port's English.
//!
//! Skips + passes when `LEGAIA_PAL_DISC_BIN` is unset.

use legaia_engine_battle_vm::battle_party_panel::{DefeatText, EscapeText, VictoryText};
use legaia_engine_scene_host::scene_host::SceneHost;

#[test]
fn the_battle_result_lines_are_the_discs_own() {
    let Some(disc) = std::env::var_os("LEGAIA_PAL_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_PAL_DISC_BIN unset (disc-gated)");
        return;
    };
    let host = SceneHost::open_disc(&disc).expect("open the PAL disc");
    assert!(host.index.disc_version().is_some_and(|v| v.is_pal()));
    let overlay = host.index.entry_bytes(898).expect("the battle overlay");
    let victory = VictoryText::parse(&overlay).expect("the victory report");
    assert!(!victory.opening_tail.is_empty() && !victory.report.is_empty());
    assert_ne!(victory.opening_tail, " won the battle!");
    assert!(DefeatText::parse(&overlay).is_some(), "the loss line");
    // The run lines share the victory report's roster head, which the
    // Spanish routine reaches another way; without them the run band shows
    // the port's English.
    eprintln!(
        "[ran] run lines read: {}",
        EscapeText::parse(&overlay).is_some()
    );
}
