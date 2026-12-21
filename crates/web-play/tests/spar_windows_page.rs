//! Disc-gated: the browser play page keeps every window of the sparring
//! tutorial whole, from Tetsu's caption to his sign-off.
//!
//! Two walks on the page's own pad and overlay calls, each from the first
//! prompt to the end of the fight: Tetsu's instructions followed to the
//! letter, which is what a new player does, and every choice he refuses on
//! the way. Each frame's layout calls are compared before and after
//! (`legaia_engine_ui::ui_layout::audit`): a prompt's frame, its fill and all
//! its lines have to land as one piece, and on a frame that stands still no
//! window may land on another it stood clear of.
//!
//! The canvases are the report's own (a 1790x888 picture, where the attack
//! mode explanation's third line was carried off by the AP plate behind it
//! and the prompt's two lines were drawn over each other), a 1080-line and a
//! 768-line one, under the default preset and the other. A 4:3 canvas shows
//! none of this: every preset is the original layout there.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

#![cfg(not(target_arch = "wasm32"))]

use legaia_engine_battle::battle_tutorial::{TUTORIAL_ARM_FLAG, TutorialLesson};
use legaia_engine_battle_menus::battle_flow::BattleFlowState;
use legaia_engine_system::input::PadButton::{self, *};
use legaia_engine_ui::ui_layout::audit::{self, FaultKind};
use legaia_web_play::runtime::LegaiaRuntime;
use std::collections::BTreeMap;

/// The page's default preset, and the other wide one.
const PRESETS: [&str; 2] = ["wide-large", "wide"];

/// The battle item window's page count, two rows under a one-line prompt:
/// see `engine-shell`'s `window_integrity_disc::ITEM_PAGE_COUNT`.
const ITEM_PAGE_COUNT: [f32; 4] = [249.0, 34.0, 305.0, 42.0];

const CANVASES: [(u32, u32); 4] = [(1790, 888), (1852, 908), (1920, 1080), (1366, 768)];

struct Page {
    rt: LegaiaRuntime,
    frame: usize,
    faults: BTreeMap<String, (usize, String)>,
    /// The prompts seen up, by text.
    prompts: std::collections::BTreeSet<String>,
    checked: usize,
    last: u64,
    still: u32,
    settled: std::collections::HashSet<u64>,
}

/// The frame's lists in stage pixels, the same on every canvas.
fn signature(placed: &[audit::Placement]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for p in placed {
        let (o, s) = (p.frame.origin, p.frame.scale as i32);
        for d in p.before.iter().flatten() {
            ((d.dst.0 - o.0) / s, (d.dst.1 - o.1) / s, d.src).hash(&mut h);
        }
    }
    h.finish()
}

impl Page {
    fn open() -> Option<Self> {
        let bytes = std::env::var("LEGAIA_DISC_BIN")
            .ok()
            .and_then(|p| std::fs::read(p).ok())?;
        let mut rt = LegaiaRuntime::new();
        rt.load_disc(bytes, String::new()).expect("load_disc");
        rt.enter_field("town01").expect("enter town01");
        for _ in 0..5 {
            rt.tick_frame().expect("tick_frame");
        }
        assert!(rt.debug_system_flag_set(TUTORIAL_ARM_FLAG));
        assert!(rt.debug_start_test_battle(), "the armed fight enters");
        // The page's test fight seats a weak stand-in; Tetsu outlasts the
        // four lessons.
        let foe = &mut rt.world_mut().actors[1].battle;
        (foe.max_hp, foe.hp) = (9999, 9999);
        let mut p = Self {
            rt,
            frame: 0,
            faults: BTreeMap::new(),
            prompts: Default::default(),
            checked: 0,
            last: 0,
            still: 0,
            settled: Default::default(),
        };
        // The caption, cut by a press once it is up.
        for _ in 0..400 {
            p.step(0);
        }
        p.step(Cross.mask());
        Some(p)
    }

    /// Compose the frame on `canvas` under `preset` and check its placement.
    fn compose(&mut self, preset: &str, (w, h): (u32, u32), settled: bool) -> u64 {
        self.rt.set_ui_layout_session(preset);
        self.rt.set_view_widen(w as f32 / h as f32 / (4.0 / 3.0));
        let rt = &mut self.rt;
        let (_, placed) = audit::record(|| rt.play_overlay_draws_json(w, h));
        let b = &rt.scene_host.host().expect("a scene").world.battle;
        let at = format!("lesson {:?} flow {:?}", b.battle_tutorial_lesson(), b.flow);
        for p in &placed {
            self.checked += 1;
            for f in audit::faults(p, settled) {
                if f.kind == FaultKind::Overlap && f.before.contains(&ITEM_PAGE_COUNT) {
                    continue;
                }
                let e = self
                    .faults
                    .entry(format!("{at} {:?}", f.kind))
                    .or_insert_with(|| {
                        (
                            0,
                            format!("{preset} {w}x{h}: {:?} -> {:?}", f.before, f.after),
                        )
                    });
                e.0 += 1;
            }
        }
        if settled {
            self.words_over_words(preset, (w, h), &at);
        }
        signature(&placed)
    }

    /// No glyph of a frame that stands still lies on another window's: words
    /// under a box are the box's to hide.
    fn words_over_words(&mut self, preset: &str, (w, h): (u32, u32), at: &str) {
        let d: serde_json::Value =
            serde_json::from_str(&self.rt.play_overlay_draws_json(w, h)).expect("draws");
        let glyphs: Vec<[i64; 4]> = d["texts"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|t| {
                let r = |i: usize| t["dst"][i].as_i64().expect("a quad's dst");
                [r(0), r(1), r(2), r(3)]
            })
            .filter(|r| r[2] > 0 && r[3] > 0)
            .collect();
        for (i, a) in glyphs.iter().enumerate() {
            // Neighbours on one row share a part of their cells, and other
            // cells may meet at a blank edge.
            for b in glyphs[i + 1..].iter().filter(|b| b[1] != a[1]) {
                let over = |k: usize| (a[k] + a[k + 2]).min(b[k] + b[k + 2]) - a[k].max(b[k]);
                let least = (a[2] * a[3]).min(b[2] * b[3]);
                if over(0) > 0 && over(1) > 0 && over(0) * over(1) * 4 > least * 3 {
                    let e = self
                        .faults
                        .entry(format!("{at} words over words"))
                        .or_insert_with(|| (0, format!("{preset} {w}x{h}: {a:?} on {b:?}")));
                    e.0 += 1;
                }
            }
        }
    }

    fn step(&mut self, pad: u16) {
        self.rt.set_pad(pad);
        self.rt.tick_frame().expect("tick_frame");
        self.frame += 1;
        let n = CANVASES.len();
        let sig = self.compose(PRESETS[self.frame / n % 2], CANVASES[self.frame % n], false);
        self.still = if sig == self.last { self.still + 1 } else { 0 };
        self.last = sig;
        if self.still == 3 && self.settled.insert(sig) {
            for preset in PRESETS {
                for canvas in CANVASES {
                    self.compose(preset, canvas, true);
                }
            }
        }
        let b = &self.rt.scene_host.host().expect("a scene").world.battle;
        let up: Vec<String> = b
            .battle_tutorial_boxes_on_screen()
            .map(|b| b.text.clone())
            .collect();
        self.prompts.extend(up);
    }

    fn flow(&self) -> BattleFlowState {
        self.rt
            .scene_host
            .host()
            .expect("a scene")
            .world
            .battle
            .flow
    }

    fn lesson(&self) -> Option<TutorialLesson> {
        let w = &self.rt.scene_host.host()?.world;
        w.battle.battle_tutorial_lesson()
    }

    /// Wait until the surface reads the pad and nothing holds it.
    fn land(&mut self) {
        for _ in 0..900 {
            self.step(0);
            let w = &self.rt.scene_host.host().expect("a scene").world;
            let held = w.battle.battle_command_pad_held()
                || w.battle.tutorial_rewind_due
                || w.battle.tutorial.as_ref().is_some_and(|t| t.countdown > 0);
            let surface = w.battle.command.is_some()
                || w.battle.item_menu.is_some()
                || w.battle.arts_input.is_some();
            if surface && !held {
                // The surface's prompts are up a pass later.
                for _ in 0..8 {
                    self.step(0);
                }
                return;
            }
        }
        panic!("no surface comes up: flow {:?}", self.flow());
    }

    fn play(&mut self, presses: &[PadButton]) {
        for &b in presses {
            self.land();
            self.step(b.mask());
            self.step(0);
        }
    }

    fn until(&mut self, flow: BattleFlowState) {
        for _ in 0..4000 {
            if self.flow() == flow {
                return;
            }
            self.step(0);
        }
        panic!("{flow:?} never comes: {:?}", self.flow());
    }
}

/// Play the four lessons, each one's refusals (with `astray`) and then its
/// answer through `Begin`, to the end of the fight.
fn walk(astray: bool, least_prompts: usize) {
    let Some(mut p) = Page::open() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    // A refusal goes back to the round prompt off Run and to the ring off
    // anything else, so the answer after refusals starts on the ring.
    let refused: [&[&[PadButton]]; 4] = [
        &[&[Right], &[Left, Up], &[Down]],
        &[&[Right], &[Left, Left], &[Down]],
        &[&[Right], &[Left, Left], &[Up]],
        // The last is the wrong string for the drill, which goes back to
        // the arts entry.
        &[
            &[Right],
            &[Left, Up],
            &[Down],
            &[Left, Right, Down, Down, Down, Cross],
        ],
    ];
    let answers: [&[PadButton]; 4] = [
        &[Left, Left, Cross, Left],
        &[Up, Cross, Cross, Left],
        &[Down, Left],
        // The Spirit lesson left AP over, so a confirm ends the arrows.
        &[Left, Right, Up, Down, Up, Cross, Cross, Left],
    ];
    for i in 0..4 {
        p.until(BattleFlowState::TurnPrompt);
        assert_eq!(p.lesson().map(|l| l.raw()), Some(i as u8), "lesson {i}");
        if astray {
            for r in refused[i] {
                p.play(r);
            }
        } else {
            p.play(&[Left]);
        }
        p.play(if astray && i == 3 {
            &[Up, Down, Up, Cross, Cross, Left]
        } else {
            answers[i]
        });
    }
    for _ in 0..6000 {
        p.step(0);
        if p.lesson().is_none() {
            break;
        }
    }
    eprintln!(
        "[ran] {} frames, {} placements, {} settled screens, {} prompts",
        p.frame,
        p.checked,
        p.settled.len(),
        p.prompts.len()
    );
    assert!(
        p.faults.is_empty(),
        "\n{}",
        p.faults
            .iter()
            .map(|(at, (n, e))| format!("{at}: x{n}, e.g. {e}"))
            .collect::<Vec<_>>()
            .join("\n")
    );
    assert!(
        p.lesson().is_none(),
        "the fight ran to its end: {:?} in {:?}",
        p.lesson(),
        p.flow()
    );
    assert!(
        p.prompts.len() >= least_prompts,
        "{} prompts of {least_prompts}",
        p.prompts.len()
    );
}

/// Tetsu's instructions, followed.
#[test]
fn the_tutorial_played_right_keeps_its_windows_whole() {
    walk(false, 20);
}

/// Every choice he refuses, and then the one he asked for.
#[test]
fn the_tutorials_refusals_keep_its_windows_whole() {
    walk(true, 24);
}
