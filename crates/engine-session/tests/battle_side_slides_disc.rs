//! Disc-gated: in a real fight's command phase, whatever the battle screens
//! draw off the stage's left or right side is off a widened picture too, on
//! the same frames.
//!
//! The run forces a fight on the world map with three members and plays a
//! whole command round: the attack-mode prompt, an arts entry, two automatic
//! attacks, a Reselect, the item window, Spirit and Begin. Every frame's
//! lists are the ones both play hosts build (`engine-screens`), placed by
//! the shared UI layout, so a piece whose slide nobody named fails here by
//! where it is drawn, not by its name.
//!
//! Skip-passes without `LEGAIA_DISC_BIN` or an extracted tree.

use legaia_engine_battle::battle_hud_state::BattleHud;
use legaia_engine_battle_menus::battle_input::CommandChipPhase;
use legaia_engine_camera::widescreen::UiLayoutPreset;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_screens::battle_screens::{
    BattleScreenInputs, battle_sprite_layer, battle_text_layer,
};
use legaia_engine_session::native::NativeSession;
use legaia_engine_session::session::{BootConfig, FieldLiveOpts};
use legaia_engine_system::input::PadButton;
use legaia_engine_ui::hud_stack::{StackRun, stack};
use legaia_engine_ui::ui_layout::{LayoutFrame, UiGroup, apply_glides};
use legaia_engine_ui::{BattleChromeRects, SaveMenuAtlasRects, TextDraw};
use std::collections::BTreeSet;
use std::path::PathBuf;

const SURFACES: [(u32, u32); 4] = [(1920, 1080), (1920, 1200), (3440, 1440), (3840, 1080)];

/// The presses of the round, each on a surface whose glides have landed.
const ROUND: [PadButton; 18] = [
    PadButton::Left,  // Begin
    PadButton::Left,  // Vahn: Attack
    PadButton::Right, // Command
    PadButton::Left,
    PadButton::Right,
    PadButton::Cross, // review
    PadButton::Cross, // the target
    PadButton::Left,  // Noa: Attack
    PadButton::Left,  // Auto
    PadButton::Cross,
    PadButton::Left, // Gala: Attack
    PadButton::Left,
    PadButton::Cross,
    PadButton::Right,  // Reselect
    PadButton::Up,     // Item
    PadButton::Circle, // ... and back
    PadButton::Down,   // Spirit
    PadButton::Left,   // Begin
];

fn rects() -> SaveMenuAtlasRects {
    let piece = |w, h| (0, 0, w, h);
    SaveMenuAtlasRects {
        panel_tl: piece(4, 4),
        panel_tr: piece(4, 4),
        panel_bl: piece(4, 4),
        panel_br: piece(4, 4),
        panel_top: piece(24, 4),
        panel_bot: piece(24, 4),
        panel_left: piece(4, 21),
        panel_right: piece(4, 21),
        panel_interior: piece(32, 29),
        panel_filigree: piece(32, 29),
        cursor: piece(16, 16),
        tab_cap_l: piece(8, 20),
        tab_body: piece(16, 20),
        tab_cap_r: piece(8, 20),
        gauge_cap: piece(24, 16),
        gauge_trough: piece(56, 16),
        gauge_fill: piece(1, 6),
        gauge_box: piece(16, 16),
        gauge_digits: piece(60, 6),
        gauge_tip: piece(8, 16),
        gauge_100: piece(16, 6),
        battle: Some(BattleChromeRects {
            panel_bg: piece(102, 48),
            plate_cap_l: piece(8, 20),
            plate_body: piece(16, 20),
            plate_cap_r: piece(8, 20),
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn extracted_dir() -> Option<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../extracted");
    std::env::var_os("LEGAIA_EXTRACTED")
        .map(PathBuf::from)
        .into_iter()
        .chain([root])
        .find(|d| d.join("PROT.DAT").exists())
}

fn boot() -> Option<NativeSession> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return None;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing");
        return None;
    };
    let cfg = BootConfig {
        scene: "map01".to_string(),
        enable_audio: false,
    };
    let mut session = NativeSession::open(&extracted, &cfg).expect("open boot session");
    session
        .enter_field_live(
            "map01",
            &FieldLiveOpts {
                live_loop: true,
                player_battle: true,
                ..Default::default()
            },
        )
        .expect("enter field live");
    // Three members, so the commit log has rows to send off and a Reselect
    // a member to go back to.
    session.host.world.party.party_count = 3;
    Some(session)
}

/// Which piece each draw is part of: the draws that overlap or share an edge
/// with it, as a plate's tiles and label do.
fn pieces(draws: &[TextDraw]) -> Vec<usize> {
    let rect = |d: &TextDraw| {
        let (x, y, w, h) = d.dst;
        (x, y, x + w as i32, y + h as i32)
    };
    let mut of: Vec<usize> = (0..draws.len()).collect();
    for a in 0..draws.len() {
        for b in 0..a {
            let (p, q) = (rect(&draws[a]), rect(&draws[b]));
            if of[a] != of[b] && p.0 <= q.2 && q.0 <= p.2 && p.1 < q.3 && q.1 < p.3 {
                let (from, to) = (of[a], of[b]);
                of.iter_mut().filter(|o| **o == from).for_each(|o| *o = to);
            }
        }
    }
    of
}

/// How many pieces stand wholly off the stage's side, and the ones of them
/// the layout put inside the picture.
fn look(
    session: &NativeSession,
    hud: &BattleHud,
    font: &legaia_font::Font,
) -> (usize, Vec<String>) {
    let w = &session.host.world;
    let rects = rects();
    let inputs = BattleScreenInputs {
        world: w,
        hud,
        font,
        chrome: Some(&rects),
        badges: None,
        solid_src: None,
    };
    let (mut seen, mut inside) = (0, Vec::new());
    for (sw, sh) in SURFACES {
        let frame = LayoutFrame::new(sw, sh, sw);
        let (origin, scale) = (frame.origin, frame.scale);
        let layer = battle_sprite_layer(&inputs, sw, sh);
        let (mut draws, glides) = (layer.sprites, layer.glides);
        draws.extend(battle_text_layer(&inputs, None, sw, sh).texts);
        draws.retain(|d| d.dst.2 > 0 && d.dst.3 > 0);
        let of = pieces(&draws);
        let (left, right) = (origin.0, origin.0 + 320 * scale as i32);
        let off: BTreeSet<usize> = of
            .iter()
            .copied()
            .filter(|&p| {
                let own = || draws.iter().zip(&of).filter(move |(_, o)| **o == p);
                own().all(|(d, _)| d.dst.0 >= right)
                    || own().all(|(d, _)| d.dst.0 + d.dst.2 as i32 <= left)
            })
            .collect();
        seen = seen.max(off.len());
        for preset in [UiLayoutPreset::Wide, UiLayoutPreset::WideLarge] {
            let mut placed = draws.clone();
            apply_glides(preset, UiGroup::Battle, &frame, &mut [&mut placed], &glides);
            for (i, d) in placed.iter().enumerate() {
                let (x0, x1) = (d.dst.0, d.dst.0 + d.dst.2 as i32);
                if off.contains(&of[i]) && x0 < sw as i32 && x1 > 0 {
                    inside.push(format!(
                        "{preset:?} {sw}x{sh}: {:?} stands at {:?}",
                        draws[i].dst, d.dst
                    ));
                }
            }
        }
    }
    (seen, inside)
}

/// Stack the frame as both hosts do, at 4:3 and wide, and name what is left
/// out of retail's order: a plate drawn over one of a lower key it crosses,
/// or a glyph showing through one. Also how many pairs of pieces crossed.
fn stacked(
    session: &NativeSession,
    hud: &BattleHud,
    font: &legaia_font::Font,
) -> (usize, Vec<String>) {
    let rects = rects();
    let inputs = BattleScreenInputs {
        world: &session.host.world,
        hud,
        font,
        chrome: Some(&rects),
        badges: None,
        solid_src: None,
    };
    let cross = |a: &TextDraw, b: &TextDraw| {
        let (p, q) = (a.dst, b.dst);
        p.0 < q.0 + q.2 as i32
            && q.0 < p.0 + p.2 as i32
            && p.1 < q.1 + q.3 as i32
            && q.1 < p.1 + p.3 as i32
    };
    let (mut crossed, mut bad) = (0, Vec::new());
    for ((sw, sh), preset) in [
        ((960, 720), UiLayoutPreset::Original),
        ((1920, 1080), UiLayoutPreset::WideLarge),
    ] {
        let mut layer = battle_sprite_layer(&inputs, sw, sh);
        let mut text = battle_text_layer(&inputs, None, sw, sh);
        let frame = LayoutFrame::new(sw, sh, sw);
        apply_glides(
            preset,
            UiGroup::Battle,
            &frame,
            &mut [&mut layer.sprites, &mut text.texts],
            &layer.glides,
        );
        // The stack moves sprites: a tint of its run's key follows each.
        let key_of = |runs: &[StackRun], i: usize| {
            runs.iter()
                .find(|r| (r.start as usize..r.end as usize).contains(&i))
                .map(|r| r.key)
        };
        for i in 0..layer.sprites.len() {
            layer.sprites[i].color[3] = key_of(&layer.runs, i).map_or(-1.0, f32::from);
        }
        let words = text.texts.clone();
        stack(&mut layer.sprites, &layer.runs, &mut text.texts, &text.runs);
        let plates: Vec<_> = layer
            .sprites
            .iter()
            .filter(|s| s.color[3] >= 0.0 && s.dst.2 > 0 && s.dst.3 > 0)
            .collect();
        for (i, a) in plates.iter().enumerate() {
            for b in plates[i + 1..].iter().filter(|b| cross(a, b)) {
                crossed += usize::from(a.color[3] != b.color[3]);
                if a.color[3] < b.color[3] {
                    bad.push(format!("{sw}x{sh}: {:?} over {:?}", b.dst, a.dst));
                }
            }
        }
        for (i, t) in text.texts.iter().enumerate() {
            let Some(key) = key_of(&text.runs, i) else {
                continue;
            };
            let nearer = || plates.iter().filter(|p| p.color[3] < f32::from(key));
            if t.dst != words[i].dst && !nearer().any(|p| cross(&words[i], p)) {
                bad.push(format!(
                    "{sw}x{sh}: a glyph {:?} cut by nothing",
                    words[i].dst
                ));
            }
            for p in nearer() {
                if t.dst.2 > 0 && t.dst.3 > 0 && cross(t, p) {
                    bad.push(format!("{sw}x{sh}: a glyph {:?} over {:?}", t.dst, p.dst));
                }
            }
        }
    }
    (crossed, bad)
}

#[test]
fn a_command_round_draws_nothing_off_the_stage_inside_the_picture() {
    let Some(mut session) = boot() else { return };
    let font = legaia_font::synthetic_for_tests();
    let mut hud = BattleHud::new();
    let mut banner = Default::default();
    let mut steps: BTreeSet<u8> = BTreeSet::new();
    let mut failures = Vec::new();
    let mut was_off = false;
    let (mut runs, mut presses, mut quiet) = (0, 0, 0);
    let mut armed = false;
    let mut crossings = 0;
    // `Run` on its way off the right edge as the ring opens (record 5).
    let mut run_chip = Vec::new();
    for tick in 0..4000u32 {
        let w = &mut session.host.world;
        if !armed && tick >= 30 {
            armed = w.force_battle_here().is_some();
        }
        // The two members the save has no records for stand up with it.
        if w.mode == SceneMode::Battle && w.battle.command.is_none() {
            for a in w.actors.iter_mut().take(3).filter(|a| a.battle.max_hp == 0) {
                (a.battle.max_hp, a.battle.hp) = (200, 200);
            }
        }
        // One press once the surface has stood still a while.
        let ready = w.mode == SceneMode::Battle
            && (w.battle.command.is_some()
                || w.battle.item_menu.is_some()
                || w.battle.arts_input.is_some())
            && w.battle.surface_glide().is_none()
            && !w.battle.battle_entry_sweeping();
        quiet = if ready { quiet + 1 } else { 0 };
        let press = quiet > 30 && presses < ROUND.len();
        w.set_pad(if press { ROUND[presses].mask() } else { 0 });
        if press {
            presses += 1;
            quiet = 0;
        }
        let _ = session.tick();
        session.step_battle_presentation(&mut hud, &mut banner);
        let w = &session.host.world;
        if w.mode != SceneMode::Battle {
            continue;
        }
        if let Some((step, _, _)) = w.battle.surface_glide() {
            steps.insert(step);
        }
        let (off, inside) = look(&session, &hud, &font);
        runs += usize::from(off > 0 && !was_off);
        was_off = off > 0;
        let (n, under) = stacked(&session, &hud, &font);
        crossings += n;
        failures.extend(under.iter().map(|f| format!("tick {tick}: {f}")));
        if let Some(l) = legaia_engine_battle_hud::battle_leaving_command_chips(w)
            && l.chips.phase == CommandChipPhase::RoundPrompt
        {
            assert_eq!(l.hidden, [true, false, true, true], "only `Run` leaves");
            run_chip.push(l.offsets[1].0);
        }
        failures.extend(inside.iter().map(|f| format!("tick {tick}: {f}")));
        if presses == ROUND.len() && quiet == 0 && w.battle.command.is_none() && !was_off {
            break;
        }
    }
    eprintln!("[ran] {presses} presses, {runs} off-stage runs, steps {steps:x?}");
    assert_eq!(presses, ROUND.len(), "the round ran to its Begin");
    for want in [5, 6, 0x0E, 0x10, 0x20, 0x23, 0x2A, 0x2C, 0x2D] {
        assert!(steps.contains(&want), "step {want:#x} ran: {steps:x?}");
    }
    assert!(crossings > 0, "pieces cross in a round");
    assert!(run_chip.len() > 8, "`Run` slides off: {run_chip:?}");
    assert!(run_chip.windows(2).all(|p| p[0] <= p[1]), "{run_chip:?}");
    assert!(runs >= 8, "{runs} runs of off-stage draws");
    assert!(
        failures.is_empty(),
        "{} draws:\n{}",
        failures.len(),
        failures
            .iter()
            .take(40)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
