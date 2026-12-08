//! Every help text of the New Game rules screen fits its two-line window in
//! the disc's dialog font. Skips without `extracted/font/`: the placeholder's
//! fixed advance is wider than the font the screen draws with.

use legaia_engine_run_rules::setup::{RulesSetup, SetupInput};
use legaia_engine_ui::run_rules_screen::{HELP_W, help_lines};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn press(s: &mut RulesSetup, f: impl Fn(&mut SetupInput)) {
    let mut i = SetupInput::default();
    f(&mut i);
    s.step(i);
}

#[test]
fn every_help_text_fits_its_window() {
    let Ok(font) = legaia_font::Font::load_from_extracted(format!("{ROOT}/extracted")) else {
        eprintln!("[skip] extracted/font/ missing");
        return;
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut s = RulesSetup::new(vec![], 3);
    // Every tab's rows, each stepped through enough values to turn the
    // switches on (the randomizer's parts, the Custom knobs) and back.
    for _ in 0..6 {
        for _ in 0..24 {
            for _ in 0..6 {
                seen.insert(s.help());
                press(&mut s, |i| i.right = true);
            }
            press(&mut s, |i| i.down = true);
        }
        press(&mut s, |i| i.tab_next = true);
    }
    assert!(seen.len() > 30, "{}", seen.len());
    let cut: Vec<_> = seen
        .iter()
        .filter(|t| {
            let wide = |l: &String| font.layout_ascii(l).advance_x as i32 > HELP_W;
            help_lines(&font, t).iter().any(wide)
        })
        .collect();
    assert!(cut.is_empty(), "cut: {cut:#?}");
}
