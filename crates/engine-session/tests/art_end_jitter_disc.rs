//! Disc-gated: under the smooth battle camera, what a fight draws around a
//! body moves on the body's drawn phase, vsync by vsync, through the end of
//! an art - the last strikes, the damage numerals, the return and the turn
//! handoff.
//!
//! The smooth battle camera (`World::observe_battle_present`) draws every
//! body one battle frame behind, stepping from the frame before to the live
//! one across the frame's vsyncs. Three passes that hang off a body used to
//! read the live state instead, so each stood still for a frame and then
//! jumped while the body glided - a jitter at the end of an art, where they
//! all move at once:
//!
//! - the **ground shadow** took the centroid of the live pose: a clip that
//!   re-centres its body on the node (a knocked-down monster standing up)
//!   threw the disc off the body for the vsync the frame opened on;
//! - the **damage numerals** stood on the readout trio as the previous pass
//!   stored it and climbed their timer once a frame, so they bobbed with
//!   each hit reaction and rose in stairs;
//! - the **after-image ghosts** stood on their ring slots, a frame at a time.
//!
//! The run seeds a real card save, forces its scene's formations through the
//! ordinary encounter path and types a three-arrow art for every member each
//! round, recording every battle vsync:
//!
//! 1. every shadow sits under the body's drawn ground centroid (drawn root
//!    plus the centroid of the drawn pose, turned by the drawn facing);
//! 2. no numeral's laid-out digits, through one fixed camera, make a
//!    single-vsync jump; nor does any ghost;
//! 3. with the smooth camera off the same passes read the live state, bit
//!    for bit (the retail-faithful draw).
//!
//! Each check counts what it looked at, so a run that saw no numeral, ghost
//! or shadow fails rather than passes.
//!
//! Skip-passes without `LEGAIA_DISC_BIN`, an extracted tree or the save
//! library.

use legaia_engine_battle::arts_command_input::ArtsInputPhase;
use legaia_engine_battle::battle_hud_state::BattleHud;
use legaia_engine_battle_menus::battle_input::CommandPhase;
use legaia_engine_battle_vm::battle_action::motion;
use legaia_engine_battle_vm::battle_value_readout as vr;
use legaia_engine_core::world::World;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_save_state::WorldSaveState;
use legaia_engine_session::native::NativeSession;
use legaia_engine_session::session::{BootConfig, FieldLiveOpts};
use legaia_engine_system::input::PadButton;
use std::collections::HashMap;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf()
}

fn first_dir(env: &str, rel: &str, probe: &str) -> Option<PathBuf> {
    std::env::var_os(env)
        .map(PathBuf::from)
        .into_iter()
        .chain([repo_root().join(rel)])
        .find(|d| d.join(probe).exists())
}

fn ascii(bytes: &[u8]) -> String {
    bytes
        .iter()
        .take_while(|&&b| (0x20..0x7F).contains(&b))
        .map(|&b| b as char)
        .collect()
}

fn card_sc(library: &std::path::Path, card: &str, save: &str) -> Option<Vec<u8>> {
    let mounted = legaia_save::emu::MountedCard::open(&library.join("cards").join(card)).ok()?;
    (1..=15u8).find_map(|block| {
        let frame = mounted.dir_frame(block)?;
        if !ascii(&frame[0x0A..0x0A + 20]).ends_with(save) {
            return None;
        }
        mounted.sc_block(block).map(<[u8]>::to_vec)
    })
}

/// The art every member types: `High Low High`.
const ARROWS: [PadButton; 3] = [PadButton::Up, PadButton::Down, PadButton::Up];

/// The press a player makes this frame: open the round, take `Command`
/// under Attack, type [`ARROWS`], confirm, and confirm the target.
fn fight_pad(session: &NativeSession) -> u16 {
    let w = &session.host.world;
    if w.battle.item_menu.is_some() {
        return PadButton::Circle.mask();
    }
    if let Some(arts) = w.battle.arts_input.as_ref() {
        return match &arts.phase {
            ArtsInputPhase::Entering if arts.buffer.len() < ARROWS.len() => {
                ARROWS[arts.buffer.len()].mask()
            }
            _ => PadButton::Cross.mask(),
        };
    }
    match w.battle.command.as_ref().map(|c| &c.phase) {
        Some(CommandPhase::AttackMode { .. }) => PadButton::Right.mask(),
        Some(
            CommandPhase::RoundPrompt { .. }
            | CommandPhase::Menu { .. }
            | CommandPhase::CommitConfirm { .. },
        ) => PadButton::Left.mask(),
        Some(CommandPhase::Targeting { .. }) | None => PadButton::Cross.mask(),
        Some(_) => 0,
    }
}

/// The ground point under body `i`'s drawn body: its drawn root plus the
/// centroid of the pose it draws (the playing stream's own parts), turned by
/// the drawn facing - computed here from the draw accessors, not from the
/// shadow's own code.
fn drawn_ground_point(w: &World, i: usize) -> Option<[f32; 2]> {
    let a = &w.actors[i];
    let (root, facing) = w.battle_draw_root(i)?;
    let pose = w.battle_draw_pose_frame(i).or(a.pose_frame.as_ref());
    let (dx, dz) = match (a.battle_animation.as_ref(), pose) {
        (Some(player), Some(pose)) => {
            let parts = &pose.bone_outputs;
            let n = usize::from(player.variant_track().stream_parts);
            let parts = if n != 0 && n < parts.len() {
                &parts[..n]
            } else {
                &parts[..]
            };
            let (cx, cz) = motion::pose_centroid_xz(parts);
            let facing = (facing.round() as i32).rem_euclid(4096) as u16;
            motion::body_offset(facing, cx, cz, 0x1000)
        }
        _ => (0, 0),
    };
    let x = w.actors[i].move_state.world_x;
    let z = w.actors[i].move_state.world_z;
    // The shadow's own arithmetic: the live root's integer grid plus the
    // drawn carry.
    let shift = w.battle_draw_shift(i);
    debug_assert!((f32::from(x) + shift[0] - root[0]).abs() < 1e-3);
    Some([
        f32::from(x.wrapping_add(dx)) + shift[0],
        f32::from(z.wrapping_add(dz)) + shift[2],
    ])
}

/// One drawn track: a value per vsync, keyed by what it belongs to, and
/// whether it has come to rest there.
#[derive(Default)]
struct Tracks(HashMap<String, Vec<(u32, [f32; 3], bool)>>);

impl Tracks {
    fn push(&mut self, key: String, tick: u32, v: [f32; 3]) {
        self.push_resting(key, tick, v, false);
    }

    fn push_resting(&mut self, key: String, tick: u32, v: [f32; 3], resting: bool) {
        self.0.entry(key).or_default().push((tick, v, resting));
    }

    /// Single-vsync jumps: a step longer than `thr` and `2.5x` both the step
    /// before and the step after, on four consecutive vsyncs. A step that
    /// brings a numeral onto its resting row by the next vsync is an arrival:
    /// the climb ends there, and a run held on the row still grows, its
    /// centre moving a pixel or two while its top stays put. A climb slowed
    /// by its body drifting the other way before it (a monster's and a party
    /// member's numerals in `PRO-08`'s fights, the drawn body sinking three
    /// pixels a vsync against the rise) reads its last full step there as a
    /// jump, landing a pixel or two short of the row.
    fn jumps(&self, thr: f32) -> Vec<(String, u32, f32)> {
        let len = |a: [f32; 3], b: [f32; 3]| {
            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
        };
        let mut out = Vec::new();
        for (key, v) in &self.0 {
            for w in v.windows(4) {
                if !w.windows(2).all(|p| p[1].0 == p[0].0 + 1) {
                    continue;
                }
                let (d0, d1, d2) = (
                    len(w[1].1, w[0].1),
                    len(w[2].1, w[1].1),
                    len(w[3].1, w[2].1),
                );
                let arrival = w[3].2 && d2 <= 2.0;
                if d1 > thr && d1 > 2.5 * d0.max(d2) && !arrival {
                    out.push((key.clone(), w[2].0, d1));
                }
            }
        }
        out
    }
}

/// Whether body `slot` lands on this vsync: the vsync its frame opens on,
/// with the smooth draw landing it (`World::battle_draw_landed`).
fn landed_now(w: &World, slot: usize) -> bool {
    w.battle_draw_lag() == 1.0 && w.battle_draw_landed(slot)
}

/// What one run saw.
#[derive(Default)]
struct Seen {
    /// Battle vsyncs the smooth draw carried (lag above zero).
    carried_vsyncs: u32,
    shadows: u32,
    /// `(slot, tick, miss)` for each shadow off the drawn body.
    shadow_misses: Vec<(usize, u32, f32)>,
    numerals: Tracks,
    ghosts: Tracks,
    /// Faithful-mode reads that differed from the live state.
    live_mismatches: Vec<String>,
    /// Vsyncs on which every body landed with a cut.
    cut_landings: u32,
    /// `(tick, nodes)` for each cut landing that still carried an effect.
    fx_over_cut: Vec<(u32, u32)>,
    /// Per track, how many times its body has landed so far.
    landings: HashMap<String, u32>,
}

impl Seen {
    /// `key` with the count of its body's landings: a body that lands
    /// starts a new track for what rides it.
    fn segment(&mut self, key: String, landed: bool) -> String {
        let n = self.landings.entry(key.clone()).or_default();
        if landed {
            *n += 1;
        }
        format!("{key}#{n}")
    }
}

/// A fixed camera for the numerals' layout, so their digits move only with
/// their own anchor and rise (the drawn camera moves on its own phase).
fn fixed_vp() -> [f32; 16] {
    use legaia_engine_camera::projection::{BATTLE_WORLD_SCALE, BattleCamPose, battle_vp};
    battle_vp(
        &BattleCamPose {
            pitch: 64.0,
            yaw: 0.0,
            tr: [0.0, 1280.0, 7168.0],
            focus: [0.0, 0.0, 0.0],
            roll: 0.0,
        },
        BATTLE_WORLD_SCALE,
        4.0 / 3.0,
    )
}

fn record(w: &World, hud: &BattleHud, tick: u32, smooth: bool, seen: &mut Seen) {
    use legaia_engine_camera::projection::BATTLE_WORLD_SCALE;
    if w.battle_draw_lag() > 0.0 {
        seen.carried_vsyncs += 1;
    }
    // On a vsync every body lands (a cut), every effect node lands too.
    let active: Vec<usize> = (0..w.actors.len().min(8))
        .filter(|&i| w.actors[i].active)
        .collect();
    if smooth && !active.is_empty() && active.iter().all(|&i| landed_now(w, i)) {
        seen.cut_landings += 1;
        let sprites = (0..w.effect_pool.children.len())
            .filter(|&k| {
                w.effect_pool.children[k].frame_count != 0
                    && w.battle_sprite_shift(k as u16) != [0.0; 3]
            })
            .count();
        let scenes = w
            .casting
            .active_move_fx
            .iter()
            .map(|sc| (2u32, sc))
            .chain(
                w.casting
                    .active_action_fx
                    .iter()
                    .enumerate()
                    .map(|(i, sc)| (0x10 + i as u32, sc)),
            )
            .flat_map(|(key, sc)| {
                sc.parts
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| !p.finished)
                    .map(move |(i, _)| (key << 16) | i as u32)
            })
            .filter(|&node| w.battle_fx_shift(node).is_some_and(|(d, _)| d != [0.0; 3]))
            .count();
        if sprites + scenes > 0 {
            seen.fx_over_cut.push((tick, (sprites + scenes) as u32));
        }
    }
    let pose = w.battle_draw_pose();
    for i in 0..w.actors.len().min(8) {
        if !w.actors[i].active {
            continue;
        }
        let Some(plan) = w.battle_actor_draw_plan(i, Some(&pose), BATTLE_WORLD_SCALE, false) else {
            continue;
        };
        let Some(shadow) =
            legaia_engine_world_views::battle_draws::battle_ground_shadow(w, i, &plan)
        else {
            continue;
        };
        seen.shadows += 1;
        let at = [shadow.world_pos[0], shadow.world_pos[2]];
        if smooth {
            let Some(g) = drawn_ground_point(w, i) else {
                continue;
            };
            let miss = (at[0] - g[0]).hypot(at[1] - g[1]);
            if miss > 1.5 {
                seen.shadow_misses.push((i, tick, miss));
            }
        } else {
            let a = &w.actors[i];
            let (dx, dz) = legaia_engine_core::world::battle_shadow_offset(a);
            let live = [
                f32::from(a.move_state.world_x.wrapping_add(dx)),
                f32::from(a.move_state.world_z.wrapping_add(dz)),
            ];
            if at != live {
                seen.live_mismatches.push(format!("shadow {i} at {tick}"));
            }
        }
    }
    // Each numeral laid out alone through the fixed camera; its run's
    // centre is the track.
    let vp = fixed_vp();
    for p in &hud.popups {
        let mut one = BattleHud::new();
        one.popups.push(*p);
        let Some((_, runs)) =
            legaia_engine_screens::battle_value_readout::battle_value_readout_layout(
                w,
                &one,
                &vp,
                BATTLE_WORLD_SCALE,
            )
        else {
            continue;
        };
        let Some(run) = runs.first().filter(|r| !r.cells.is_empty()) else {
            continue;
        };
        let n = run.cells.len() as f32;
        let cx = run
            .cells
            .iter()
            .map(|c| c.x as f32 + c.w as f32 / 2.0)
            .sum::<f32>()
            / n;
        let cy = run
            .cells
            .iter()
            .map(|c| c.y as f32 + c.h as f32 / 2.0)
            .sum::<f32>()
            / n;
        let born = i64::from(tick) - i64::from(p.vsyncs);
        // A numeral rides its body: on the frame the body lands (a cut, the
        // formation recentre, a placement) it lands with it, so its track
        // starts over there.
        let key = seen.segment(
            format!("{}:{}:{born}", p.slot, p.amount),
            landed_now(w, usize::from(p.slot)),
        );
        // The run's top on the resting row: the numeral has stopped
        // climbing (`vr::RESTING_TOP_Y`), and the vsync it gets there ends a
        // climb rather than jumping.
        let resting = run.cells.iter().all(|c| c.y <= vr::RESTING_TOP_Y);
        seen.numerals
            .push_resting(key, tick, [cx, cy, 0.0], resting);
        let slot = usize::from(p.slot);
        if !smooth && w.battle_draw_readout_trio(slot) != w.battle_readout_trio(slot) {
            seen.live_mismatches
                .push(format!("numeral {slot} at {tick}"));
        }
    }
    // Ghosts, keyed by slot, rank and the slot's count (a ghost appearing or
    // leaving starts new tracks).
    let ghosts = legaia_engine_world_views::battle_draws::battle_ghost_draws(w);
    if !smooth {
        let live = legaia_engine_world_views::battle_draws::battle_ghost_draws_live(w);
        if ghosts.iter().map(|g| g.pos).ne(live.iter().map(|g| g.pos)) {
            seen.live_mismatches.push(format!("ghosts at {tick}"));
        }
    }
    let mut rank: HashMap<u8, usize> = HashMap::new();
    for g in &ghosts {
        let count = ghosts
            .iter()
            .filter(|h| h.actor_slot == g.actor_slot)
            .count();
        let k = rank.entry(g.actor_slot).or_default();
        let key = seen.segment(
            format!("{}:{k}/{count}", g.actor_slot),
            landed_now(w, usize::from(g.actor_slot)),
        );
        seen.ghosts.push(key, tick, g.pos.map(|v| v as f32));
        *k += 1;
    }
}

/// Fight PRO-08's first `formations` formations with the smooth battle
/// camera `smooth`.
fn run(smooth: bool, formations: usize) -> Option<Seen> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return None;
    }
    let Some(extracted) = first_dir("LEGAIA_EXTRACTED_DIR", "extracted", "PROT.DAT") else {
        eprintln!("[skip] extracted tree missing (set LEGAIA_EXTRACTED_DIR)");
        return None;
    };
    let Some(library) = first_dir("LEGAIA_SAVES_LIBRARY", "saves/library", "cards") else {
        eprintln!("[skip] save library missing (set LEGAIA_SAVES_LIBRARY)");
        return None;
    };
    let Some(sc) = card_sc(&library, "playthrough-ladder-pro00-14.mcr", "PRO-08") else {
        eprintln!("[skip] PRO-08 not in the library");
        return None;
    };
    let scene = ascii(&sc[0x408..0x410]);
    let cfg = BootConfig {
        scene: "town01".into(),
        enable_audio: false,
    };
    let mut session = NativeSession::open(&extracted, &cfg).expect("open NativeSession");
    let sf = legaia_save::SaveFile::from_retail_sc_block(&sc, legaia_save::RETAIL_SC_PARTY_RECORDS)
        .expect("lift the SC block");
    session.host.world.load_full(sf.clone());
    let opts = FieldLiveOpts {
        live_loop: false,
        player_battle: true,
        battle_bgm: None,
    };
    assert!(
        session.resume_save(sf, &scene, &opts).entered_scene(),
        "PRO-08 resumes into {scene}"
    );
    session.host.world.toggles.smooth_camera = smooth;
    assert!(
        session.host.world.toggles.battle_sm_frame_cadence,
        "the smooth draw rides the battle-frame cadence"
    );
    let mut seen = Seen::default();
    let mut hud = BattleHud::new();
    let mut banner = None;
    let mut tick = 0u32;
    let ids = session.host.world.registered_formation_ids();
    for &fid in ids.iter().take(formations) {
        if !session.host.world.force_encounter(fid) {
            continue;
        }
        let (mut prev, mut entered, start) = (0u16, false, tick);
        while tick - start < 12_000 {
            let in_battle = session.host.world.mode == SceneMode::Battle;
            if in_battle {
                entered = true;
            } else if entered {
                break;
            }
            let want = if in_battle { fight_pad(&session) } else { 0 };
            let pad = if prev == 0 { want } else { 0 };
            prev = pad;
            session.host.world.set_pad(pad);
            session.tick().expect("tick");
            let _ = session.step_battle_presentation(&mut hud, &mut banner);
            if session.host.world.mode == SceneMode::Battle {
                record(&session.host.world, &hud, tick, smooth, &mut seen);
            }
            tick += 1;
        }
        assert!(entered, "formation {fid} opens a fight");
    }
    Some(seen)
}

#[test]
fn drawn_passes_ride_the_drawn_body_through_an_art() {
    let Some(seen) = run(true, 2) else {
        return;
    };
    eprintln!(
        "carried vsyncs {} shadows {} numeral tracks {} ghost tracks {} cut landings {}",
        seen.carried_vsyncs,
        seen.shadows,
        seen.numerals.0.len(),
        seen.ghosts.0.len(),
        seen.cut_landings
    );
    assert!(
        seen.carried_vsyncs > 1000,
        "the smooth draw carried the fight"
    );
    assert!(seen.shadows > 1000, "shadows were drawn");
    assert!(seen.numerals.0.len() >= 4, "numerals were thrown");
    assert!(!seen.ghosts.0.is_empty(), "the arts left ghosts");
    assert!(seen.cut_landings > 0, "the fights cut");
    let mut failures = Vec::new();
    if !seen.fx_over_cut.is_empty() {
        failures.push(format!(
            "effects carried across a cut: {} (first {:?})",
            seen.fx_over_cut.len(),
            &seen.fx_over_cut[..seen.fx_over_cut.len().min(5)]
        ));
    }
    if !seen.shadow_misses.is_empty() {
        failures.push(format!(
            "shadows off the drawn body: {} (first {:?})",
            seen.shadow_misses.len(),
            &seen.shadow_misses[..seen.shadow_misses.len().min(5)]
        ));
    }
    // Stage pixels through the fixed camera: the carried rise moves a
    // numeral a pixel or two a vsync, a once-a-frame step several.
    let jumps = seen.numerals.jumps(3.0);
    if !jumps.is_empty() {
        failures.push(format!(
            "numeral single-vsync jumps: {} (first {:?})",
            jumps.len(),
            &jumps[..jumps.len().min(5)]
        ));
    }
    // Raw battle units.
    let jumps = seen.ghosts.jumps(8.0);
    if !jumps.is_empty() {
        failures.push(format!(
            "ghost single-vsync jumps: {} (first {:?})",
            jumps.len(),
            &jumps[..jumps.len().min(5)]
        ));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_faithful_draw_reads_the_live_state() {
    let Some(seen) = run(false, 1) else {
        return;
    };
    assert_eq!(
        seen.carried_vsyncs, 0,
        "nothing carried with the camera off"
    );
    assert!(seen.shadows > 500 && !seen.numerals.0.is_empty());
    assert!(
        seen.live_mismatches.is_empty(),
        "faithful draw off the live state: {:?}",
        &seen.live_mismatches[..seen.live_mismatches.len().min(5)]
    );
}
