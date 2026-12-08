//! The cast speed controls on the native window's own frame body: a cast
//! watched, doubled and skipped leaves one fight, the hint is drawn, and with
//! the option off (what `--retail` pins) a press changes nothing and every
//! display step is one tick. The sweep over every covered cast is the page's
//! (`crates/web-play/tests/cast_pace_page.rs`), through the same session
//! steps.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset. CI runs without disc data.

use legaia_engine_battle_loop::battle_state::InflightCastSeed;
use legaia_engine_battle_vm::battle_formulas::FormationAdvantage;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_engine_system::input::PadButton;

/// Gizam, one hit ahead of which the module stands on a long count.
const SPELL: u8 = 0x84;

struct Run {
    /// Display steps and sim ticks from the cast's first state to its end.
    steps: u64,
    ticks: u64,
    /// `(ticks since the cast began, the fight)` just past the end.
    end: Vec<(u64, String)>,
    hint: usize,
    black: bool,
}

fn fight(w: &HeadlessPlayWindow) -> String {
    let world = &w.session().host.world;
    let seats: Vec<String> = world
        .actors
        .iter()
        .take(8)
        .map(|a| format!("{:?}", a.battle))
        .collect();
    format!("{:#x} {}", world.rng_state, seats.join("\n"))
}

fn run(disc: &std::path::Path, on: bool, button: Option<PadButton>) -> Run {
    let mut w = HeadlessPlayWindow::open(disc, "map01").expect("window");
    w.options_mut().cast_speed_controls = on;
    {
        let world = &mut w.session_mut().host.world;
        world.rng_state = 0x1234_5678;
        world.battle.formation_seed = Some(FormationAdvantage::from_byte(0));
        world.battle.inflight_seed = Some(InflightCastSeed {
            caster: 0,
            spell_id: SPELL,
            target: 3,
            ground: Default::default(),
            idle: Default::default(),
        });
        let row = world.first_rollable_formation_id().expect("a formation");
        assert!(world.force_encounter(row));
    }
    let mut out = Run {
        steps: 0,
        ticks: 0,
        end: Vec::new(),
        hint: 0,
        black: false,
    };
    let mut began = None;
    for _ in 0..6000 {
        // Held from the cast's twentieth step: one fresh press.
        let pad = match button {
            Some(b) if (20..26).contains(&out.steps) => b.mask(),
            _ => 0,
        };
        w.display_frame(pad, 1);
        let now = w.session().frames;
        let world = &w.session().host.world;
        let state = world.battle_ctx.action_state;
        let in_battle = world.mode == SceneMode::Battle;
        let Some(start) = began else {
            if in_battle && state == 0x28 {
                began = Some(now);
            }
            continue;
        };
        let casting =
            in_battle && ((0x28..=0x38).contains(&state) || [0x50, 0x51].contains(&state));
        if casting {
            out.steps += 1;
            out.ticks = now - start;
            let pace = w.session().cast_pace();
            out.black |= pace.curtain() == 1.0;
            if pace.hint().is_some() && out.hint == 0 && out.steps > 10 {
                out.hint = w.overlay_text_quads(960, 720).len();
            }
        } else {
            out.end.push((now - start, fight(&w)));
            if out.end.len() == 3 {
                break;
            }
        }
    }
    assert_eq!(out.end.len(), 3, "the cast ended");
    out
}

fn same_end(a: &Run, b: &Run) -> bool {
    a.end
        .iter()
        .any(|(t, f)| b.end.iter().any(|(u, g)| t == u && f == g))
}

#[test]
fn the_window_doubles_and_skips_a_cast_on_the_same_ticks() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let disc = std::path::Path::new(&disc);
    let watched = run(disc, true, None);
    let doubled = run(disc, true, Some(PadButton::Cross));
    let skipped = run(disc, true, Some(PadButton::Triangle));
    assert_eq!(watched.steps, watched.ticks);
    assert!(watched.hint > 0 && !watched.black, "the hint is drawn");
    assert!(doubled.steps * 10 < watched.steps * 6, "{}", doubled.steps);
    assert!(skipped.black && skipped.steps * 2 < watched.steps);
    assert!(same_end(&watched, &doubled), "doubled");
    assert!(same_end(&watched, &skipped), "skipped");

    // Off: one tick a step, no hint, whatever is pressed.
    for b in [PadButton::Cross, PadButton::Triangle] {
        let off = run(disc, false, Some(b));
        assert_eq!((off.steps, off.ticks), (watched.steps, watched.ticks));
        assert_eq!((off.hint, off.black), (0, false));
        assert_eq!(off.end, watched.end);
    }
}
