//! Disc-gated: the smooth battle bodies over a Tactical Art
//! (`WorldToggles::smooth_camera`, `World::battle_draw_root` /
//! `World::battle_draw_pose_frame`).
//!
//! Retail runs a battle frame every two to four vsyncs, so an attacker's run
//! to its target, the art chain and the strikes draw 15 to 30 poses a
//! second. The smooth draw steps each body a battle frame behind on the
//! share of the frame shown. Two fights are played through the real command
//! path, smooth draw on and off, and every vsync each party body's drawn
//! root and drawn pose are posed into world-space probe points (each part's
//! origin and three points on its axes, as the posed mesh builders place
//! them). The jitter is the mean length of the probe points' per-vsync second
//! difference while the body moves, over the action states `0x14..0x28`
//! (face, approach, chain, strike), leaving out the vsyncs the camera cuts or
//! a body is placed (a teleport retail draws too).
//!
//! - The Rim Elm spar (`tetsu_spar_somersault.rs`'s hand): the attack lesson
//!   and the taught Somersault.
//! - Map02's formation 21 with the `PRO-08` party, every member typing an
//!   arts string: the ordinary walk to the monster and the chain.
//!
//! The same jitter is taken on the 320x240 screen, the probe points through
//! the camera each vsync draws with, so the camera's own glide counts and a
//! body the camera follows reads still.
//!
//! The simulation must match vsync for vsync (presentation only), off must
//! draw the stored roots and poses bit for bit, and on must leave a third of
//! the stored motion's jitter and hold its 95th percentile under
//! [`P95_BOUND`], and on screen hold a quarter of the stepped jitter with its
//! 95th percentile under [`SCREEN_P95_BOUND`]. `LEGAIA_PROBE_OUT=<prefix>` dumps each trace as CSV.
//!
//! Skip-passes without `LEGAIA_DISC_BIN`, `extracted/` or (map02 only) the
//! save library.

use legaia_engine_save_state::WorldSaveState;
use std::io::Write as _;
use std::path::PathBuf;

use legaia_engine_battle::arts_command_input::ArtsInputPhase;
use legaia_engine_battle::battle_tutorial::{TUTORIAL_ARM_FLAG, TutorialLesson};
use legaia_engine_battle_menus::battle_input::CommandPhase;
use legaia_engine_menus::inventory_use::InventoryUseState;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_session::native::NativeSession;
use legaia_engine_session::session::{BootConfig, FieldLiveOpts};
use legaia_engine_system::input::PadButton;
use legaia_scene_formats::encounter_record::RIM_ELM_TRAINING_FORMATION_ID;

fn extracted_dir() -> Option<PathBuf> {
    for c in ["extracted", "../extracted", "../../extracted"] {
        let d = PathBuf::from(c);
        if d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists() {
            return Some(d);
        }
    }
    None
}

fn open_spar(extracted: &std::path::Path, smooth: bool) -> NativeSession {
    let cfg = BootConfig {
        scene: "town01".to_string(),
        enable_audio: false,
    };
    let mut session = NativeSession::open(extracted, &cfg).expect("open boot session");
    session
        .enter_field_live(
            "town01",
            &FieldLiveOpts {
                live_loop: true,
                ..Default::default()
            },
        )
        .expect("enter field live");
    let w = &mut session.host.world;
    w.toggles.smooth_camera = smooth;
    w.battle.player_driven = true;
    w.system_flag_set(TUTORIAL_ARM_FLAG);
    w.system_flag_clear(1);
    assert_eq!(
        w.install_man_formation(RIM_ELM_TRAINING_FORMATION_ID),
        Some(RIM_ELM_TRAINING_FORMATION_ID)
    );
    assert!(w.on_field_step(), "the scripted formation triggers");
    for _ in 0..600 {
        session.tick().expect("tick");
        if session.host.world.mode == SceneMode::Battle {
            break;
        }
    }
    assert_eq!(session.host.world.mode, SceneMode::Battle);
    session
}

const SOMERSAULT: [PadButton; 3] = [PadButton::Up, PadButton::Down, PadButton::Up];

/// The press a player makes this frame: Auto for the attack lesson, the
/// Somersault drill for the arts lesson.
fn hand(session: &NativeSession, entry_open: &mut bool) -> u16 {
    let w = &session.host.world;
    if !w.battle.tutorial_boxes.is_empty() {
        return PadButton::Cross.mask();
    }
    let lesson = w.battle.tutorial.as_ref().map(|t| t.lesson());
    if let Some(menu) = w.battle.item_menu.as_ref() {
        return match &menu.state {
            InventoryUseState::Browsing { .. } if !menu.filtered_items.is_empty() => {
                PadButton::Cross.mask()
            }
            InventoryUseState::TargetSelect { .. } | InventoryUseState::AllPartyConfirm { .. } => {
                PadButton::Cross.mask()
            }
            _ => PadButton::Circle.mask(),
        };
    }
    if let Some(arts) = w.battle.arts_input.as_ref() {
        *entry_open = true;
        let arrows: Vec<PadButton> = match lesson {
            Some(TutorialLesson::HyperArts) => SOMERSAULT.to_vec(),
            _ => Vec::new(),
        };
        return match &arts.phase {
            ArtsInputPhase::Entering if arts.buffer.len() < arrows.len() => {
                arrows[arts.buffer.len()].mask()
            }
            _ => PadButton::Cross.mask(),
        };
    }
    *entry_open = false;
    if let Some(cmd) = w.battle.command.as_ref() {
        return match &cmd.phase {
            CommandPhase::Menu { .. } if lesson == Some(TutorialLesson::Items) => {
                PadButton::Up.mask()
            }
            CommandPhase::Menu { .. } if lesson == Some(TutorialLesson::Spirit) => {
                PadButton::Down.mask()
            }
            CommandPhase::AttackMode { .. } => {
                if lesson == Some(TutorialLesson::HyperArts) {
                    PadButton::Right.mask()
                } else {
                    PadButton::Left.mask()
                }
            }
            CommandPhase::RoundPrompt { .. }
            | CommandPhase::Menu { .. }
            | CommandPhase::CommitConfirm { .. } => PadButton::Left.mask(),
            CommandPhase::Targeting { .. } => PadButton::Cross.mask(),
            _ => 0,
        };
    }
    PadButton::Cross.mask()
}

/// One vsync of one body: stored and drawn root `[x, y, z, facing]` and
/// pose.
#[derive(Clone)]
struct Sample {
    tick: u64,
    frame: u64,
    span: u64,
    state: u8,
    clip: i32,
    cursor: i32,
    live: [f32; 4],
    drawn: [f32; 4],
    /// The heading the seat's draw node holds: the stored one, or the one
    /// its own slice copied when a later seat's hit walk turned it since
    /// (`BattleState::node_yaw_hold`).
    node_yaw: f32,
    bones: Vec<([i16; 3], [i16; 3])>,
    /// The stored pose.
    live_bones: Vec<([i16; 3], [i16; 3])>,
    /// Live and drawn camera: focus `[x, y, z]` and yaw.
    cam: [f32; 8],
    /// The stored and the drawn probe points on the 320x240 screen, through
    /// the live and the drawn camera.
    screen_live: Vec<[f32; 3]>,
    screen_drawn: Vec<[f32; 3]>,
}

/// Probe points `pts` (the placement frame, [`probe_points`]) on the
/// 320x240 screen under `pose`, as the hosts draw a battle body: the model
/// under the world scale, through [`battle_vp`](legaia_engine_camera::projection::battle_vp).
fn on_screen(
    pose: &legaia_engine_camera::projection::BattleCamPose,
    pts: &[[f32; 3]],
) -> Vec<[f32; 3]> {
    use legaia_engine_camera::projection::{BATTLE_WORLD_SCALE, battle_vp};
    let m = battle_vp(pose, BATTLE_WORLD_SCALE, 4.0 / 3.0);
    pts.iter()
        .map(|p| {
            let v = [
                p[0] * BATTLE_WORLD_SCALE,
                p[1] * BATTLE_WORLD_SCALE,
                p[2] * BATTLE_WORLD_SCALE,
                1.0,
            ];
            let row = |r: usize| (0..4).map(|c| m[c * 4 + r] * v[c]).sum::<f32>();
            let w = row(3).max(1.0);
            [row(0) / w * 160.0, row(1) / w * 120.0, 0.0]
        })
        .collect()
}

fn sample(w: &legaia_engine_core::world::World, slot: usize) -> Sample {
    let a = &w.actors[slot];
    let live = [
        f32::from(a.move_state.world_x),
        f32::from(a.move_state.world_y),
        f32::from(a.move_state.world_z),
        f32::from(a.battle.facing_angle & 0xFFF),
    ];
    let drawn = w
        .battle_draw_root(slot)
        .map_or(live, |(p, f)| [p[0], p[1], p[2], f]);
    let bones = w
        .battle_draw_pose_frame(slot)
        .or(a.pose_frame.as_ref())
        .map(|p| p.bone_outputs.clone())
        .unwrap_or_default();
    let (clip, cursor) = a.battle_animation.as_ref().map_or((-1, -1), |p| {
        (i32::from(p.action_id()), i32::from(p.cursor_sixteenths()))
    });
    let live_bones: Vec<([i16; 3], [i16; 3])> = a
        .pose_frame
        .as_ref()
        .map(|p| p.bone_outputs.clone())
        .unwrap_or_default();
    let screen_live = on_screen(&w.battle_cam_pose(), &probe_points(live, &live_bones));
    let screen_drawn = on_screen(&w.battle_draw_pose(), &probe_points(drawn, &bones));
    Sample {
        tick: w.clock.display_frames,
        frame: w.battle_frame_id(),
        span: w.battle.frame_clock.span(),
        state: w.battle_ctx.action_state,
        clip,
        cursor,
        live,
        drawn,
        node_yaw: w
            .battle_node_yaw(slot)
            .map_or(live[3], |y| f32::from(y & 0xFFF)),
        bones,
        live_bones: live_bones.clone(),
        screen_live,
        screen_drawn,
        cam: {
            let (l, d) = (w.battle_cam_pose(), w.battle_draw_pose());
            [
                l.focus[0], l.focus[1], l.focus[2], l.yaw, d.focus[0], d.focus[1], d.focus[2],
                d.yaw,
            ]
        },
    }
}

fn run(smooth: bool) -> Option<Vec<Sample>> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return None;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing");
        return None;
    };
    let mut session = open_spar(&extracted, smooth);
    let mut prev = 0u16;
    let mut entry_open = false;
    let mut out = Vec::new();
    let mut ticks = 0u32;
    while session.host.world.mode == SceneMode::Battle && ticks < 40_000 {
        let want = hand(&session, &mut entry_open);
        let pad = if prev == 0 { want } else { 0 };
        prev = pad;
        session.host.world.set_pad(pad);
        session.tick().expect("tick");
        ticks += 1;
        let w = &session.host.world;
        if w.mode != SceneMode::Battle {
            break;
        }
        out.push(sample(w, 0));
    }
    Some(out)
}

fn dump(path: &str, s: &[Sample]) {
    let mut f = std::fs::File::create(path).expect("probe out");
    for x in s {
        let bones: Vec<String> = x
            .bones
            .iter()
            .map(|(t, r)| format!("{} {} {} {} {} {}", t[0], t[1], t[2], r[0], r[1], r[2]))
            .collect();
        writeln!(
            f,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            x.tick,
            x.frame,
            x.span,
            x.state,
            x.clip,
            x.cursor,
            x.live[0],
            x.live[1],
            x.live[2],
            x.live[3],
            x.drawn[0],
            x.drawn[1],
            x.drawn[2],
            x.drawn[3],
            x.bones.len(),
            bones.join(";"),
            x.cam.map(|v| v.to_string()).join(" ")
        )
        .unwrap();
    }
}

fn first_dir(env: &str, rel: &str, probe: &str) -> Option<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf();
    std::env::var_os(env)
        .map(PathBuf::from)
        .into_iter()
        .chain([root.join(rel)])
        .find(|d| d.join(probe).exists())
}

fn ascii(bytes: &[u8]) -> String {
    bytes
        .iter()
        .take_while(|&&b| (0x20..0x7F).contains(&b))
        .map(|&b| b as char)
        .collect()
}

/// The SC block of the card save whose name ends in `save`.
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

/// Command / the arts arrows / confirm / target: every member enters
/// `Up Down Up` (Vahn's Somersault) then plain strikes to fill the gauge.
fn arts_pad(session: &NativeSession) -> u16 {
    const ARROWS: [PadButton; 5] = [
        PadButton::Up,
        PadButton::Down,
        PadButton::Up,
        PadButton::Left,
        PadButton::Right,
    ];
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

/// A Dohati-era party (`PRO-08`) in map02's formation 21, every member
/// typing an arts string: the ordinary walk to the monster, the chain and
/// the walk back. Returns each party slot's samples.
fn run_field_battle(smooth: bool) -> Option<Vec<Vec<Sample>>> {
    run_map02(smooth, &mut |s| arts_pad(s), 4)
}

/// The scene and formation [`run_map02`] fights: `LEGAIA_PROBE_FIGHT=<scene>:<row>`
/// for the survey, map02's formation 21 otherwise.
fn probe_fight() -> (String, u16) {
    std::env::var("LEGAIA_PROBE_FIGHT")
        .ok()
        .and_then(|v| {
            let (s, r) = v.split_once(':')?;
            Some((s.to_string(), r.parse().ok()?))
        })
        .unwrap_or(("map02".to_string(), 21))
}

/// [`run_field_battle`]'s fight under any hand, recording `slots` bodies.
fn run_map02(
    smooth: bool,
    hand: &mut dyn FnMut(&NativeSession) -> u16,
    slots: usize,
) -> Option<Vec<Vec<Sample>>> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return None;
    }
    let Some(extracted) = first_dir("LEGAIA_EXTRACTED_DIR", "extracted", "PROT.DAT") else {
        eprintln!("[skip] extracted tree missing (set LEGAIA_EXTRACTED_DIR)");
        return None;
    };
    let Some(sc) = first_dir("LEGAIA_SAVES_LIBRARY", "saves/library", "cards")
        .and_then(|lib| card_sc(&lib, "playthrough-ladder-pro00-14.mcr", "PRO-08"))
    else {
        eprintln!("[skip] card save PRO-08 not in the save library");
        return None;
    };
    let cfg = BootConfig {
        scene: "town01".into(),
        enable_audio: false,
    };
    let mut session = NativeSession::open(&extracted, &cfg).expect("open NativeSession");
    let opts = FieldLiveOpts {
        live_loop: false,
        player_battle: true,
        battle_bgm: None,
    };
    let sf = legaia_save::SaveFile::from_retail_sc_block(&sc, legaia_save::RETAIL_SC_PARTY_RECORDS)
        .expect("lift the SC block");
    session.host.world.load_full(sf.clone());
    assert!(session.resume_save(sf, "dohaty", &opts).entered_scene());
    let (scene, row) = probe_fight();
    session
        .enter_scene_live(&scene, &opts)
        .expect("enter the fight's scene");
    session.host.world.toggles.smooth_camera = smooth;
    assert!(
        session.host.world.force_encounter(row),
        "{scene} formation {row}"
    );
    let mut prev = 0u16;
    let mut in_battle = false;
    let mut out: Vec<Vec<Sample>> = vec![Vec::new(); slots];
    for _ in 0..30_000 {
        let want = if session.host.world.mode == SceneMode::Battle {
            hand(&session)
        } else {
            0
        };
        let pad = if prev == 0 { want } else { 0 };
        prev = pad;
        session.host.world.set_pad(pad);
        session.tick().expect("tick");
        let w = &session.host.world;
        if w.mode != SceneMode::Battle {
            if in_battle {
                break;
            }
            continue;
        }
        in_battle = true;
        for (slot, samples) in out.iter_mut().enumerate() {
            samples.push(sample(w, slot));
        }
    }
    Some(out)
}

/// The posed probe points of one body: each part's origin and a point
/// `120` units along each of its axes, through the part's `R·v + T`, the
/// body's frame flip, facing and root (`PlayWindowApp::battle_body_model_units`).
fn probe_points(root: [f32; 4], bones: &[([i16; 3], [i16; 3])]) -> Vec<[f32; 3]> {
    const A2R: f32 = std::f32::consts::TAU / 4096.0;
    const PROBES: [[f32; 3]; 4] = [
        [0.0, 0.0, 0.0],
        [0.0, -120.0, 0.0],
        [120.0, 0.0, 0.0],
        [0.0, 0.0, 120.0],
    ];
    let (sf, cf) = (root[3] * A2R).sin_cos();
    let mut out = Vec::with_capacity(bones.len() * PROBES.len());
    for (t, r) in bones {
        let (sx, cx) = (f32::from(r[0]) * A2R).sin_cos();
        let (sy, cy) = (f32::from(r[1]) * A2R).sin_cos();
        let (sz, cz) = (f32::from(r[2]) * A2R).sin_cos();
        for v in PROBES {
            let q = legaia_tmd::mesh::rot_zyx(v, cx, sx, cy, sy, cz, sz);
            let q = [
                q[0] + f32::from(t[0]),
                -(q[1] + f32::from(t[1])),
                q[2] + f32::from(t[2]),
            ];
            out.push([
                root[0] + cf * q[0] + sf * q[2],
                -root[1] + q[1],
                root[2] - sf * q[0] + cf * q[2],
            ]);
        }
    }
    out
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()
}

/// A vsync the drawn camera moved this far in focus or yaw is a cut.
const CUT_STEP: f32 = 480.0;
/// A vsync a body's probe points moved this far on average is a placement.
const TELEPORT_STEP: f32 = 400.0;
/// Below this mean step a body is standing, not moving.
const MOVING_STEP: f32 = 3.0;
/// The bound on the drawn motion's 95th-percentile jitter on the 320x240
/// screen, pixels. Retail's stepped draw reads `24` to `33`.
const SCREEN_P95_BOUND: f32 = 10.0;
/// [`TELEPORT_STEP`] on the screen, pixels.
const TELEPORT_PIXELS: f32 = 40.0;
/// [`MOVING_STEP`] on the screen, pixels.
const MOVING_PIXELS: f32 = 0.3;
/// The bound on the drawn motion's 95th-percentile jitter (probe-point
/// units per vsync squared). Retail's stepped draw reads `120` to `170`.
const P95_BOUND: f32 = 80.0;

/// `(mean, 95th percentile, samples)` of a trace's jitter: the drawn
/// (`drawn = true`) or the stored body.
fn jitter(samples: &[Sample], drawn: bool) -> (f32, f32, usize) {
    jitter_of(samples, drawn, false)
}

/// [`jitter`] in screen pixels: the probe points through the camera each
/// vsync draws with, so a body the camera follows reads still.
fn screen_jitter(samples: &[Sample], drawn: bool) -> (f32, f32, usize) {
    jitter_of(samples, drawn, true)
}

fn jitter_of(samples: &[Sample], drawn: bool, screen: bool) -> (f32, f32, usize) {
    // Placement and standing thresholds: world units, or pixels.
    let (teleport, moving) = if screen {
        (TELEPORT_PIXELS, MOVING_PIXELS)
    } else {
        (TELEPORT_STEP, MOVING_STEP)
    };
    let cam = |s: &Sample| {
        if drawn {
            [s.cam[4], s.cam[5], s.cam[6], s.cam[7]]
        } else {
            [s.cam[0], s.cam[1], s.cam[2], s.cam[3]]
        }
    };
    let mut pts: Vec<Option<Vec<[f32; 3]>>> = samples
        .iter()
        .map(|s| {
            ((0x14..0x28).contains(&s.state) && !s.bones.is_empty()).then(|| {
                if screen {
                    return if drawn {
                        s.screen_drawn.clone()
                    } else {
                        s.screen_live.clone()
                    };
                }
                let root = if drawn { s.drawn } else { s.live };
                let bones = if drawn { &s.bones } else { &s.live_bones };
                probe_points(root, bones)
            })
        })
        .collect();
    // The step into each vsync, `None` across a cut, a placement or a gap.
    let mut step = vec![None; samples.len()];
    for i in 1..samples.len() {
        let (a, b) = (cam(&samples[i - 1]), cam(&samples[i]));
        let yaw = ((b[3] - a[3] + 2048.0).rem_euclid(4096.0) - 2048.0).abs();
        if yaw >= CUT_STEP || dist([a[0], a[1], a[2]], [b[0], b[1], b[2]]) >= CUT_STEP {
            pts[i - 1] = None;
            continue;
        }
        let (Some(p), Some(c)) = (&pts[i - 1], &pts[i]) else {
            continue;
        };
        if p.len() != c.len() {
            continue;
        }
        let v = p.iter().zip(c).map(|(p, c)| dist(*p, *c)).sum::<f32>() / c.len() as f32;
        if v >= teleport {
            pts[i - 1] = None;
            continue;
        }
        step[i] = Some(v);
    }
    let mut jerks = Vec::new();
    for i in 2..samples.len() {
        let (Some(v0), Some(v1)) = (step[i - 1], step[i]) else {
            continue;
        };
        if v0.max(v1) < moving {
            continue;
        }
        let (Some(a), Some(b), Some(c)) = (&pts[i - 2], &pts[i - 1], &pts[i]) else {
            continue;
        };
        let j = a
            .iter()
            .zip(b)
            .zip(c)
            .map(|((a, b), c)| {
                let lin: [f32; 3] = std::array::from_fn(|k| 2.0 * b[k] - a[k]);
                dist(lin, *c)
            })
            .sum::<f32>()
            / c.len() as f32;
        jerks.push(j);
    }
    if jerks.is_empty() {
        return (0.0, 0.0, 0);
    }
    let mean = jerks.iter().sum::<f32>() / jerks.len() as f32;
    jerks.sort_by(f32::total_cmp);
    (mean, jerks[jerks.len() * 95 / 100], jerks.len())
}

/// The two runs of one fight, smooth draw on and off, per party slot.
fn check(name: &str, on: &[Vec<Sample>], off: &[Vec<Sample>]) {
    if let Ok(prefix) = std::env::var("LEGAIA_PROBE_OUT") {
        for (slot, (on, off)) in on.iter().zip(off).enumerate() {
            dump(&format!("{prefix}.{name}.{slot}.on.csv"), on);
            dump(&format!("{prefix}.{name}.{slot}.off.csv"), off);
        }
    }
    let mut moved = 0;
    for (slot, (on, off)) in on.iter().zip(off).enumerate() {
        assert_eq!(
            on.len(),
            off.len(),
            "{name} slot {slot}: the fights diverged"
        );
        // The heading stored on the pass before the sample's, and the pass the
        // last sample stood on with the heading it stored.
        let mut before = None;
        let mut pass = None;
        for (a, b) in on.iter().zip(off) {
            assert_eq!(
                (
                    a.tick,
                    a.frame,
                    a.state,
                    a.clip,
                    a.cursor,
                    a.live,
                    &a.live_bones
                ),
                (
                    b.tick,
                    b.frame,
                    b.state,
                    b.clip,
                    b.cursor,
                    b.live,
                    &b.live_bones
                ),
                "{name} slot {slot}: the simulation must not see the smooth draw"
            );
            // Retail's draw reads the node, whose heading is the stored one
            // except on the pass a later seat's hit walk turned the seat.
            assert_eq!(
                (b.drawn, &b.bones),
                ([b.live[0], b.live[1], b.live[2], b.node_yaw], &b.live_bones),
                "{name} slot {slot} tick {}: off draws the body its node holds",
                b.tick
            );
            // It trails by one pass exactly: a seat turned on two passes running
            // is behind on both, by a different heading each.
            if let Some((frame, yaw)) = pass
                && frame != b.frame
            {
                before = Some(yaw);
            }
            pass = Some((b.frame, b.live[3]));
            assert!(
                b.node_yaw == b.live[3] || Some(b.node_yaw) == before,
                "{name} slot {slot} tick {}: the node holds {} past one pass ({before:?}, {})",
                b.tick,
                b.node_yaw,
                b.live[3]
            );
        }
        let (stored, stored_p95, n) = jitter(off, false);
        let (smooth, smooth_p95, m) = jitter(on, true);
        eprintln!(
            "[{name} slot {slot}] stored jitter {stored:.2} (p95 {stored_p95:.1}, {n} vsyncs), \
             drawn {smooth:.2} (p95 {smooth_p95:.1}, {m} vsyncs)"
        );
        let (sstored, sstored_p95, sn) = screen_jitter(off, false);
        let (ssmooth, ssmooth_p95, sm) = screen_jitter(on, true);
        eprintln!(
            "[{name} slot {slot}] on screen: stored {sstored:.2} px (p95 {sstored_p95:.1}, \
             {sn} vsyncs), drawn {ssmooth:.2} px (p95 {ssmooth_p95:.1}, {sm} vsyncs)"
        );
        if n < 100 {
            continue;
        }
        moved += 1;
        // The fight's whole jitter, not the mean a moving vsync carries: each run
        // averages over its own moving vsyncs, and the smooth draw's slow ones
        // fall out of its mean. The two runs are one simulation.
        let (smooth_all, stored_all) = (smooth * m as f32, stored * n as f32);
        assert!(
            smooth_all * 3.0 <= stored_all,
            "{name} slot {slot}: the smooth draw must leave a third of the jitter \
             ({smooth_all:.0} against {stored_all:.0})"
        );
        assert!(
            ssmooth * 4.0 <= sstored && ssmooth_p95 <= SCREEN_P95_BOUND,
            "{name} slot {slot}: on screen the drawn body must hold a quarter of the \
             stepped jitter with p95 under {SCREEN_P95_BOUND} px ({ssmooth:.2} px, p95 \
             {ssmooth_p95:.1}, against {sstored:.2} px)"
        );
        assert!(
            smooth_p95 <= P95_BOUND,
            "{name} slot {slot}: drawn p95 jitter {smooth_p95:.1} over {P95_BOUND}"
        );
    }
    assert!(moved > 0, "{name}: no body walked");
}

#[test]
fn the_spar_art_walk_draws_smooth() {
    let (Some(on), Some(off)) = (run(true), run(false)) else {
        return;
    };
    check("spar", &[on], &[off]);
}

#[test]
fn a_field_battle_art_chain_draws_smooth() {
    let (Some(on), Some(off)) = (run_field_battle(true), run_field_battle(false)) else {
        return;
    };
    check("map02", &on, &off);
}

/// A hand that plays every command in turn: each member's ring press cycles
/// Spirit, Item, magic, Attack (Auto), so a fight holds guards, item uses,
/// casts, strikes and the enemies' own turns; from round `run_from` on the
/// round prompt takes Run.
struct SurveyHand {
    turns: usize,
    in_menu: bool,
    rounds: usize,
    in_prompt: bool,
    run_from: usize,
    /// Run presses on the current prompt: a prompt that refuses the run
    /// takes Begin after a few.
    run_presses: usize,
    last_phase: String,
}

impl SurveyHand {
    fn press(&mut self, session: &NativeSession) -> u16 {
        let w = &session.host.world;
        if let Some(menu) = w.battle.item_menu.as_ref() {
            return match &menu.state {
                InventoryUseState::Browsing { .. } if !menu.filtered_items.is_empty() => {
                    PadButton::Cross.mask()
                }
                InventoryUseState::Browsing { .. } => PadButton::Circle.mask(),
                _ => PadButton::Cross.mask(),
            };
        }
        if w.battle.spell_menu.is_some() || w.battle.arts_input.is_some() {
            return PadButton::Cross.mask();
        }
        let phase = w.battle.command.as_ref().map(|c| &c.phase);
        if std::env::var_os("LEGAIA_PROBE_PHASES").is_some() {
            let d = phase.map_or("None".to_string(), |p| {
                format!("{p:?}")
                    .split([' ', '{', '('])
                    .next()
                    .unwrap_or("")
                    .to_string()
            });
            if d != self.last_phase {
                eprintln!(
                    "PHASE t{} round {} -> {d}",
                    w.clock.display_frames, self.rounds
                );
                self.last_phase = d;
            }
        }
        let menu = matches!(phase, Some(CommandPhase::Menu { .. }));
        if menu && !self.in_menu {
            self.turns += 1;
        }
        self.in_menu = menu;
        let prompt = matches!(phase, Some(CommandPhase::RoundPrompt { .. }));
        if prompt && !self.in_prompt {
            self.rounds += 1;
            self.run_presses = 0;
        }
        self.in_prompt = prompt;
        // No surface reads the pad while its records glide in.
        if w.battle.battle_command_pad_held() {
            return 0;
        }
        match phase {
            Some(CommandPhase::RoundPrompt { cursor })
                if self.rounds >= self.run_from && self.run_presses < 12 =>
            {
                self.run_presses += 1;
                if *cursor == 1 {
                    PadButton::Cross.mask()
                } else {
                    PadButton::Right.mask()
                }
            }
            // The flee confirm takes Escape on Left; it tests no confirm
            // button (`step_run_confirm`).
            Some(CommandPhase::RunConfirm { .. }) => PadButton::Left.mask(),
            Some(CommandPhase::Menu { .. }) => [
                PadButton::Down,
                PadButton::Up,
                PadButton::Right,
                PadButton::Left,
            ][(self.turns - 1) % 4]
                .mask(),
            Some(CommandPhase::AttackMode { .. }) => PadButton::Left.mask(),
            Some(CommandPhase::RoundPrompt { .. } | CommandPhase::CommitConfirm { .. }) => {
                PadButton::Left.mask()
            }
            Some(CommandPhase::Targeting { .. }) | None => PadButton::Cross.mask(),
            Some(_) => 0,
        }
    }
}

/// `LEGAIA_PROBE_SURVEY=1`: the on-screen jitter of every body over each
/// action state of map02's formation 21 under [`SurveyHand`] (and a second
/// fight that runs from round two), stored against drawn, worst first.
#[test]
fn probe_action_survey() {
    if std::env::var_os("LEGAIA_PROBE_SURVEY").is_none() {
        return;
    }
    for run_from in [usize::MAX, 2] {
        let mut runs = Vec::new();
        for smooth in [true, false] {
            let mut h = SurveyHand {
                turns: 0,
                in_menu: false,
                rounds: 0,
                in_prompt: false,
                run_from,
                run_presses: 0,
                last_phase: String::new(),
            };
            let Some(r) = run_map02(smooth, &mut |s| h.press(s), 8) else {
                return;
            };
            runs.push(r);
        }
        let (on, off) = (&runs[0], &runs[1]);
        if let Ok(prefix) = std::env::var("LEGAIA_PROBE_OUT") {
            for (slot, (a, b)) in on.iter().zip(off).enumerate() {
                dump(&format!("{prefix}.survey{run_from}.{slot}.on.csv"), a);
                dump(&format!("{prefix}.survey{run_from}.{slot}.off.csv"), b);
            }
        }
        // Per action state: every body's samples while the fight stood in it.
        let mut states: Vec<u8> = on[0].iter().map(|s| s.state).collect();
        states.sort_unstable();
        states.dedup();
        let mut rows = Vec::new();
        for st in states {
            for (slot, (a, b)) in on.iter().zip(off).enumerate() {
                let keep = |v: &[Sample]| -> Vec<Sample> {
                    v.iter()
                        .map(|s| {
                            let mut s = s.clone();
                            // The metric's own state window takes `0x14..0x28`;
                            // fold this state onto it.
                            s.state = if s.state == st { 0x14 } else { 0xFF };
                            s
                        })
                        .collect()
                };
                let (ka, kb) = (keep(a), keep(b));
                let (d, dp, n) = screen_jitter(&ka, true);
                let (r, rp, _) = screen_jitter(&kb, false);
                if n >= 8 {
                    rows.push((dp, d, r, rp, n, st, slot));
                }
            }
        }
        rows.sort_by(|x, y| y.0.total_cmp(&x.0));
        eprintln!(
            "[survey run_from {run_from}] state slot vsyncs drawn(mean p95) stored(mean p95)"
        );
        for (dp, d, r, rp, n, st, slot) in rows.iter().take(25) {
            eprintln!(
                "  {st:#04x} slot {slot} n {n:4}  drawn {d:6.2} {dp:6.1}  stored {r:6.2} {rp:6.1}"
            );
        }
    }
}
