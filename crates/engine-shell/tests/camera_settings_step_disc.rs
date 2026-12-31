//! Disc-gated: the player's follow settings (the camera distance, the orbit,
//! the tilt and the wheel zoom) add no cut to a scripted shot.
//!
//! A shot a record stages is framed as retail frames it, so the settings
//! leave the picture for it and come back after it. Each frame here is drawn
//! twice, with the player's settings and with retail's, and the two runs of
//! pictures are compared step by step: where retail's picture goes on, the
//! player's may not jump ([`Steps::jumps`]).
//!
//! - Vahn's home in Rim Elm, walked into from a New Game by day and by night:
//!   the measuring beat, and the talks with Nene and the father. Their shots
//!   glide back to the follow pose, and the settings came back in one frame
//!   with the first step after them (the house's camera zone has ease shift
//!   `0`).
//! - [`SAMPLE`], records of every kind that stage a shot, under each of
//!   [`LOOKS`].
//! - A shot interrupted: the setting changed, the debug orbit pressed, a
//!   fight, a load.
//! - `every_shot_of_every_scene` (ignored): each record of the disc with an
//!   op-`0x45` CONFIGURE, once per set of story flags that leads to one.
//!   `LEGAIA_DIAG_CAMERA_STEP_SCENE=town01,koin3` keeps some scenes.
//!
//! Skips and passes without `LEGAIA_DISC_BIN` / `extracted/`.

use std::cell::RefCell;
use std::rc::Rc;

use legaia_engine_camera::camera_distance::CameraDistance;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_engine_system::input::PadButton;

use super::native_new_game_save_continue::{PadLog, mask};
use super::rim_elm_opening_issues as rim;

/// The follow settings a player can have on.
#[derive(Clone, Copy, Debug)]
struct Settings {
    distance: CameraDistance,
    orbit: f32,
    tilt: f32,
    zoom: f32,
}

const FAR: Settings = Settings {
    distance: CameraDistance::Far,
    orbit: 0.0,
    tilt: 0.0,
    zoom: 1.0,
};
/// Every setting far from retail's.
const TURNED: Settings = Settings {
    distance: CameraDistance::Farther,
    orbit: 0.9,
    tilt: 0.15,
    zoom: 1.2,
};
const RETAIL: Settings = Settings {
    distance: CameraDistance::Retail,
    ..FAR
};

fn get(w: &HeadlessPlayWindow) -> Settings {
    let c = &w.session().camera;
    Settings {
        distance: c.distance,
        orbit: c.manual_orbit,
        tilt: c.manual_tilt,
        zoom: c.manual_zoom,
    }
}

fn set(w: &mut HeadlessPlayWindow, s: Settings) {
    let c = &mut w.session_mut().camera;
    c.distance = s.distance;
    c.manual_orbit = s.orbit;
    c.manual_tilt = s.tilt;
    c.manual_zoom = s.zoom;
}

/// One frame drawn with the player's settings and with retail's.
#[derive(Clone, Copy)]
struct Drawn {
    player: glam::Mat4,
    retail: glam::Mat4,
    /// The focus, in the world the matrices take.
    look: glam::Vec3,
    /// The screen is not faded to black.
    shows: bool,
}

fn drawn(w: &mut HeadlessPlayWindow) -> Option<Drawn> {
    let world = &w.session().host.world;
    if world.draw_mode() != SceneMode::Field && world.draw_mode() != SceneMode::WorldMap {
        return None;
    }
    let shows = !world
        .screen_tint_push_args()
        .iter()
        .any(|&(_, blend, c)| blend == 2 && c & 0xF8_F8F8 == 0xF8_F8F8);
    let g = w.session().camera.globals.0;
    let look = glam::Vec3::new(-g[6] as f32, g[7] as f32, -g[8] as f32);
    let own = get(w);
    let player = glam::Mat4::from_cols_array(&w.scene_camera());
    set(w, RETAIL);
    let retail = glam::Mat4::from_cols_array(&w.scene_camera());
    set(w, own);
    Some(Drawn {
        player,
        retail,
        look,
        shows,
    })
}

/// How far the picture moves between two frames, in half-heights: the points a
/// grid over the first frame shows at the depth of what it looks at, followed
/// into the second.
fn moved(a: &glam::Mat4, b: &glam::Mat4, look: glam::Vec3) -> f32 {
    let c = *a * look.extend(1.0);
    let depth = if c.w > 64.0 { c.z / c.w } else { return 9.0 };
    let inv = a.inverse();
    let mut most = 0.0f32;
    for x in [-0.6, 0.0, 0.6] {
        for y in [-0.6, 0.0, 0.6] {
            let p = inv.project_point3(glam::Vec3::new(x, y, depth));
            let q = *b * p.extend(1.0);
            if q.w <= 1.0 {
                return 9.0;
            }
            let (dx, dy) = ((q.x / q.w - x) * 4.0 / 3.0, q.y / q.w - y);
            most = most.max(dx.hypot(dy));
        }
    }
    most.min(9.0)
}

/// The frames of a run.
#[derive(Default)]
struct Steps {
    /// Each frame with a line on the camera's state, `None` where no field
    /// was drawn.
    seen: Vec<Option<(Drawn, String)>>,
    /// Frames a scripted shot held the camera, and frames a script owned the
    /// focus.
    shots: u32,
    owned: u32,
}

impl Steps {
    fn look(&mut self, w: &mut HeadlessPlayWindow) {
        let now = drawn(w);
        let world = &w.session().host.world;
        let cam = &w.session().camera;
        self.shots += u32::from(world.scripted_shot_holds_camera());
        self.owned += u32::from(cam.script_owns_focus());
        let what = format!(
            "shot {} blend {} room {:.2} globals {:?}",
            world.scripted_shot_holds_camera(),
            cam.knob_blend,
            cam.preset_room(),
            cam.globals.0,
        );
        self.seen.push(now.map(|n| (n, what)));
    }

    /// The frames that move the picture more under the player's settings than
    /// under retail's, where retail does not cut: `(player, retail, frames)`.
    ///
    /// The smooth camera draws a cut over a few vsyncs, so a cut is a move of
    /// [`CUT`] over the frames around this one.
    fn jumps(&self) -> Vec<(f32, f32, String)> {
        let at = |k: usize| self.seen.get(k).and_then(Option::as_ref);
        let mut out = Vec::new();
        for k in 1..self.seen.len() {
            let (Some((a, was)), Some((b, what))) = (at(k - 1), at(k)) else {
                continue;
            };
            if !(a.shows && b.shows) {
                continue;
            }
            let p = moved(&a.player, &b.player, a.look);
            let r = moved(&a.retail, &b.retail, a.look);
            if p <= 2.0 * r + STEP {
                continue;
            }
            let first = (0..DRAWN_OVER)
                .filter_map(|d| at(k.checked_sub(d + 1)?))
                .next_back()
                .expect("the frame before");
            let last = (0..DRAWN_OVER)
                .filter_map(|d| at(k + d))
                .next_back()
                .expect("this one");
            if moved(&first.0.retail, &last.0.retail, first.0.look) < CUT {
                out.push((p, r, format!("f{k}\n    {was}\n    {what}")));
            }
        }
        out
    }
}

/// The most a frame may move the picture past twice retail's own move, in
/// half-heights.
const STEP: f32 = 0.05;
/// The vsyncs the smooth camera draws a jump of the follow camera over.
const DRAWN_OVER: usize = 8;
/// A move this far is a cut: a staged shot that turns or swings the view by a
/// quarter of the picture in one step.
const CUT: f32 = 0.4;

fn watch(log: &mut PadLog) -> Rc<RefCell<Steps>> {
    let steps = Rc::new(RefCell::new(Steps::default()));
    let s = steps.clone();
    log.1 = Some(Box::new(move |w| s.borrow_mut().look(w)));
    steps
}

/// Assert the frames so far add no cut, and that a shot held some of them.
fn expect_no_cut(tag: &str, steps: &Rc<RefCell<Steps>>) {
    let steps = std::mem::take(&mut *steps.borrow_mut());
    assert!(steps.shots > 0, "{tag}: no shot was staged");
    let jumps = steps.jumps();
    assert!(
        jumps.is_empty(),
        "{tag}: {} frames move more than retail's, the first by {:.3} half-heights for {:.3}: {}",
        jumps.len(),
        jumps[0].0,
        jumps[0].1,
        jumps[0].2
    );
}

/// Walk a little each way, and play out what that starts.
fn walk_about(w: &mut HeadlessPlayWindow, log: &mut PadLog) {
    for pad in WALKS {
        for _ in 0..40 {
            log.frame(w, mask(pad));
        }
        for _ in 0..20 {
            log.frame(w, 0);
        }
        rim::play_out(w, log, 6000);
    }
}

const WALKS: [PadButton; 4] = [
    PadButton::Down,
    PadButton::Left,
    PadButton::Up,
    PadButton::Right,
];

#[test]
fn vahns_home_by_day() {
    let Some(disc) = disc() else { return };
    for (n, own) in [FAR, TURNED].into_iter().enumerate() {
        let (_dir, mut w, _) = rim::new_game(&disc, &format!("camera-day-{n}"));
        set(&mut w, own);
        let mut log = PadLog::default();
        let steps = watch(&mut log);
        rim::play_mei_beat(&mut w, &mut log);
        expect_no_cut(&format!("{own:?}: the Genesis Tree beat"), &steps);
        rim::enter_vahns_house(&mut w, &mut log, "day");
        walk_about(&mut w, &mut log);
        expect_no_cut(
            &format!("{own:?}: the measuring and the walk after it"),
            &steps,
        );
        for slot in [NENE, FATHER] {
            talk_to(&mut w, &mut log, slot);
            walk_about(&mut w, &mut log);
        }
        let talks = std::mem::take(&mut *steps.borrow_mut()).jumps();
        assert!(talks.is_empty(), "{own:?}: the talks at home: {talks:?}");
    }
}

/// Vahn's sister and father, at home once the measuring is over.
const NENE: u8 = 33;
const FATHER: u8 = 32;

/// Face `slot`, talk, and page to the end.
fn talk_to(w: &mut HeadlessPlayWindow, log: &mut PadLog, slot: u8) {
    assert!(rim::seat_facing(w, slot), "P1[{slot}] is out of reach");
    for _ in 0..30 {
        log.frame(w, 0);
    }
    log.frame(w, mask(PadButton::Cross));
    log.frame(w, 0);
    assert!(
        w.session().host.world.dialogue_owns_input(),
        "P1[{slot}] does not talk"
    );
    assert!(rim::play_out(w, log, 20000), "P1[{slot}] never ends");
}

/// The story flags of the evening the hunters are out, when the father's
/// talk has a shot.
const EVENING: [u16; 2] = [0x227, 0x22E];

#[test]
fn vahns_home_by_night() {
    let Some(disc) = disc() else { return };
    for (n, own) in [FAR, TURNED].into_iter().enumerate() {
        let (_dir, mut w, _) = rim::new_game(&disc, &format!("camera-night-{n}"));
        set(&mut w, own);
        let mut log = PadLog::default();
        rim::play_mei_beat(&mut w, &mut log);
        for f in EVENING {
            w.session_mut().host.world.system_flag_set(f);
        }
        let steps = watch(&mut log);
        rim::enter_vahns_house(&mut w, &mut log, "night");
        talk_to(&mut w, &mut log, FATHER);
        walk_about(&mut w, &mut log);
        expect_no_cut(&format!("{own:?}: the evening at home"), &steps);
    }
}

fn disc() -> Option<std::path::PathBuf> {
    let disc = std::env::var_os("LEGAIA_DISC_BIN").map(Into::into);
    if disc.is_none() || super::door_return_audit_disc::extracted_dir().is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ missing (disc-gated)");
        return None;
    }
    disc
}

/// One way to a camera shot of a scene's record: the record and the story
/// flags its tests want on the way there.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Event {
    scene: String,
    partition: usize,
    record: usize,
    flags: Vec<(u16, bool)>,
}

/// The story flags a short path from `entry` to each CONFIGURE reads.
fn ways(body: &[u8], entry: usize) -> Vec<Vec<(u16, bool)>> {
    use legaia_scene_formats::field_disasm::{CameraKind, FlagKind, InsnInfo, decode};
    use std::collections::{BTreeMap, BTreeSet, VecDeque};
    /// A pc with the flags its path wants set, and those it set itself.
    type At = (usize, BTreeMap<u16, bool>, BTreeMap<u16, bool>);
    let start: At = (entry, BTreeMap::new(), BTreeMap::new());
    let mut seen = BTreeSet::from([start.clone()]);
    let mut work = VecDeque::from([start]);
    let (mut out, mut shots) = (Vec::new(), BTreeSet::new());
    while let Some((pc, want, live)) = work.pop_front() {
        let Some(Ok(insn)) = (pc < body.len()).then(|| decode(body, pc)) else {
            continue;
        };
        let fall = pc + insn.size.max(1);
        let mut next = Vec::new();
        match &insn.info {
            InsnInfo::Camera {
                kind: CameraKind::Configure { .. },
                ..
            } => {
                let w: Vec<_> = want.iter().map(|(&f, &v)| (f, v)).collect();
                if shots.insert(pc) && !out.contains(&w) {
                    out.push(w);
                }
                next.push((fall, want, live));
            }
            InsnInfo::JmpRel { target, .. } => next.push((*target, want, live)),
            InsnInfo::CondJmp { target, .. } => {
                next.push((fall, want.clone(), live.clone()));
                next.push((*target, want, live));
            }
            InsnInfo::BBoxTest { skip_target, .. } => {
                next.push((fall, want.clone(), live.clone()));
                next.push((*skip_target, want, live));
            }
            InsnInfo::SystemFlag {
                kind: FlagKind::Test,
                idx,
                target: Some(t),
                ..
            } => {
                for (to, v) in [(fall, false), (*t, true)] {
                    let (mut want, live) = (want.clone(), live.clone());
                    match live.get(idx).or(want.get(idx)) {
                        Some(&known) if known != v => continue,
                        Some(_) => {}
                        None => {
                            want.insert(*idx, v);
                        }
                    }
                    next.push((to, want, live));
                }
            }
            InsnInfo::SystemFlag { kind, idx, .. } => {
                let mut live = live;
                live.insert(*idx, *kind == FlagKind::Set);
                next.push((fall, want, live));
            }
            InsnInfo::Picker { count, targets, .. } => {
                for t in &targets[..(*count as usize).min(4)] {
                    next.push((*t, want.clone(), live.clone()));
                }
            }
            InsnInfo::Byte { .. } => {}
            _ => next.push((fall, want, live)),
        }
        for at in next {
            if seen.len() < 20_000 && seen.insert(at.clone()) {
                work.push_back(at);
            }
        }
    }
    out
}

fn scene_man(w: &HeadlessPlayWindow) -> Option<Vec<u8>> {
    let host = &w.session().host;
    host.scene
        .as_ref()
        .and_then(|s| s.field_man_payload(&host.index).ok().flatten())
        .map(|m| m.to_vec())
}

fn events(w: &HeadlessPlayWindow, scene: &str) -> Vec<Event> {
    use legaia_scene_formats::{field_disasm::partition_record_span, man_section};
    let Some(man) = scene_man(w) else {
        return Vec::new();
    };
    let Ok(file) = man_section::parse(&man) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for partition in 0..3 {
        let n = file.header.partition_counts[partition].max(0) as usize;
        for record in 0..n {
            let Some((start, pc0, len)) = partition_record_span(&file, &man, partition, record)
            else {
                continue;
            };
            let Some(body) = man.get(start..start + len) else {
                continue;
            };
            for flags in ways(body, pc0) {
                out.push(Event {
                    scene: scene.to_string(),
                    partition,
                    record,
                    flags,
                });
            }
        }
    }
    out
}

/// Nothing holds the pad.
fn free(w: &HeadlessPlayWindow) -> bool {
    let world = &w.session().host.world;
    matches!(world.mode, SceneMode::Field | SceneMode::WorldMap)
        && !world.cutscene_timeline_active()
        && !world.dialogue_owns_input()
        && !world.name_entry_active()
        && !world.script_context_engages_player()
        && !w.session().field_menu_is_open()
}

/// The pad that pages through whatever holds it on frame `f`.
fn page(f: u32) -> u16 {
    match f % 8 {
        0 | 1 => mask(PadButton::Cross),
        // A picker whose first answer asks again.
        4 | 5 if f > 2000 && f % 240 < 8 => mask(PadButton::Down),
        _ => 0,
    }
}

/// How a run looks at the game.
#[derive(Clone, Copy, Debug)]
struct Look {
    own: Settings,
    /// A 16:9 picture, and free-angle walking.
    wide: bool,
    precise: bool,
    /// The smooth camera, which draws a shot's cut over a few vsyncs.
    smooth: bool,
}

/// The default settings, then each of the rest away from them.
const LOOKS: [Look; 3] = [
    Look {
        own: FAR,
        wide: false,
        precise: false,
        smooth: true,
    },
    Look {
        own: TURNED,
        wide: true,
        precise: true,
        smooth: true,
    },
    Look {
        own: TURNED,
        wide: false,
        precise: false,
        smooth: false,
    },
];

/// What breaks into a shot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Break {
    /// The player steps the camera distance.
    Setting,
    /// The debug orbit goes on and off again (`F3`).
    DebugOrbit,
    /// A fight starts, and is won.
    Fight,
    /// The quick save from before the shot is loaded.
    Load,
}

/// Play `e` in its scene and collect every frame, with `breaks` in the middle
/// of its first shot. `None` when the scene does not open or `e` does not
/// start.
fn play(disc: &std::path::Path, e: &Event, look: Look, breaks: Option<Break>) -> Option<Steps> {
    static RUN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let saves = std::env::temp_dir().join(format!(
        "legaia-camera-step-{}-{}",
        std::process::id(),
        RUN.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let mut w = HeadlessPlayWindow::open_in(disc, &e.scene, &saves).ok()?;
    let own = look.own;
    set(&mut w, own);
    w.options_mut().camera_distance = own.distance;
    if look.wide {
        use legaia_engine_camera::widescreen::{UiLayoutPreset, ViewAspect};
        w.set_widescreen(ViewAspect::Wide16x9, UiLayoutPreset::WideLarge);
    }
    w.session_mut().host.world.locomotion.precise_movement = look.precise;
    w.session_mut().host.world.toggles.smooth_camera = look.smooth;
    let mut steps = Steps::default();
    let mut settled = 0;
    for f in 0..3000 {
        settled = if free(&w) { settled + 1 } else { 0 };
        if settled > 30 {
            break;
        }
        w.display_frame(if settled > 0 { 0 } else { page(f) }, 1);
        steps.look(&mut w);
    }
    // A scene whose entry is the shot, and goes on to the next scene (the
    // ending's).
    if w.session().host.world.active_scene_label != e.scene {
        return Some(steps);
    }
    if breaks == Some(Break::Load) {
        w.quick_save().expect("a quick save in free roam");
    }
    for &(f, v) in &e.flags {
        let world = &mut w.session_mut().host.world;
        if v {
            world.system_flag_set(f);
        } else {
            world.system_flag_clear(f);
        }
    }
    let started = match e.partition {
        0 => {
            let world = &mut w.session_mut().host.world;
            let at = world
                .props
                .bank
                .props
                .iter()
                .find(|(_, p)| p.record == e.record)
                .map(|(a, _)| *a);
            at.is_some_and(|a| world.start_prop_interaction(a))
        }
        1 => {
            let slot = e.record as u8;
            rim::seat_facing(&mut w, slot);
            for _ in 0..20 {
                w.display_frame(0, 1);
            }
            let world = &mut w.session_mut().host.world;
            let there = world.npcs.positions.contains_key(&slot);
            if there {
                world.trigger_field_interact(0, slot);
            }
            there
        }
        _ => {
            let man = scene_man(&w)?;
            let mf = legaia_scene_formats::man_section::parse(&man).ok()?;
            let (c1, c2) = legaia_engine_field::man_field_scripts::partition2_record_gates(
                &mf, &man, e.record,
            )?;
            let world = &mut w.session_mut().host.world;
            for f in c1 {
                world.system_flag_clear(f);
            }
            for f in c2 {
                world.system_flag_set(f);
            }
            world.install_gated_p2_record(&mf, &man, e.record)
        }
    };
    if !started {
        return None;
    }
    steps.owned = 0;
    steps.shots = 0;
    let (mut walked, mut away) = (0u32, 0u32);
    let mut broke = false;
    for f in 0..8000u32 {
        if w.session().host.world.mode == SceneMode::Battle {
            if breaks != Some(Break::Fight) {
                break;
            }
            for a in &mut w.session_mut().host.world.actors[3..8] {
                a.battle.hp = 0;
                a.battle.liveness = 0;
            }
        }
        let world = &w.session().host.world;
        if walked >= 200 || away > 200 {
            break;
        }
        if let Some(b) = breaks
            && !broke
            && steps.shots > 20
            && world.scripted_shot_holds_camera()
            && w.session().camera.knob_blend == 0
        {
            broke = true;
            match b {
                Break::Setting => {
                    set(
                        &mut w,
                        Settings {
                            distance: CameraDistance::Farther,
                            ..own
                        },
                    );
                    w.options_mut().camera_distance = CameraDistance::Farther;
                }
                Break::DebugOrbit => {
                    for _ in 0..2 {
                        assert!(w.press_key("F3"));
                        for _ in 0..10 {
                            w.display_frame(0, 1);
                            steps.look(&mut w);
                        }
                    }
                }
                Break::Fight => w.arm_battle("cell:13"),
                Break::Load => assert!(w.press_key("PageDown")),
            }
            continue;
        }
        away += u32::from(world.active_scene_label != e.scene);
        let pad = if free(&w) {
            walked += 1;
            // Stand, then walk a little each way.
            if walked > 20 {
                mask(WALKS[(walked as usize / 45) % 4])
            } else {
                0
            }
        } else {
            page(f)
        };
        w.display_frame(pad, 1);
        steps.look(&mut w);
    }
    if breaks.is_some() {
        assert!(broke, "{e:?}: no shot to break into");
    }
    let _ = std::fs::remove_dir_all(&saves);
    Some(steps)
}

fn scene_names() -> Vec<String> {
    let mut names: Vec<String> = legaia_prot::cdname::parse(std::path::Path::new(
        &super::door_return_audit_disc::extracted_dir()
            .expect("extracted")
            .join("CDNAME.TXT"),
    ))
    .expect("CDNAME")
    .values()
    .cloned()
    .collect();
    names.sort();
    names.dedup();
    names
}

/// Play `runs` side by side and return a line for each frame that jumps.
fn sweep(disc: &std::path::Path, runs: &[(Event, Look, Option<Break>)]) -> Vec<String> {
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    let next = AtomicUsize::new(0);
    let shot = AtomicUsize::new(0);
    let bad = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|sc| {
        for _ in 0..6 {
            sc.spawn(|| {
                while let Some((e, look, breaks)) = runs.get(next.fetch_add(1, Relaxed)) {
                    let tag = format!(
                        "{} P{}[{}] {:X?} {look:?} {breaks:?}",
                        e.scene, e.partition, e.record, e.flags
                    );
                    let Some(steps) = play(disc, e, *look, *breaks) else {
                        eprintln!("did not start: {tag}");
                        continue;
                    };
                    shot.fetch_add(usize::from(steps.shots > 0), Relaxed);
                    if steps.shots == 0 {
                        eprintln!("no shot ({} owned): {tag}", steps.owned);
                    }
                    for (p, r, what) in steps.jumps() {
                        let line = format!("{tag} player {p:.3} retail {r:.3} {what}");
                        bad.lock().expect("no panic holds it").push(line);
                    }
                }
            });
        }
    });
    eprintln!("{} runs, {} staged a shot", runs.len(), shot.into_inner());
    bad.into_inner().expect("no panic holds it")
}

#[test]
#[ignore = "about two minutes: every shot record of the disc, each under two looks"]
fn every_shot_of_every_scene() {
    let Some(disc) = disc() else { return };
    let only = std::env::var("LEGAIA_DIAG_CAMERA_STEP_SCENE").unwrap_or_default();
    let mut runs = Vec::new();
    for s in scene_names() {
        if !only.is_empty() && !only.split(',').any(|o| o == s) {
            continue;
        }
        let Ok(w) = HeadlessPlayWindow::open(&disc, &s) else {
            continue;
        };
        for e in events(&w, &s) {
            runs.push((e.clone(), LOOKS[0], None));
            runs.push((e, LOOKS[1], None));
        }
    }
    let bad = sweep(&disc, &runs);
    assert!(bad.is_empty(), "{} frames:\n{}", bad.len(), bad.join("\n"));
}

/// Records whose shots jumped under a player's settings, as `(scene,
/// partition, record)`.
const SAMPLE: &[(&str, usize, usize)] = &[
    // Shots that glide back to the follow pose in a zone of ease shift `0`.
    ("town01", 1, 32),
    ("town01", 2, 5),
    ("town01", 2, 6),
    ("cave01", 1, 2),
    ("cave01", 2, 13),
    ("dolk", 2, 9),
    ("garmel", 2, 0),
    ("town0c", 2, 29),
    ("town0d", 2, 27),
    ("urudre1", 2, 0),
    // Talks: a glide of its own, a shot it never hands back, a morph.
    ("town01", 1, 40),
    ("koin4", 1, 1),
    ("koin3", 1, 28),
    ("bubu1", 1, 7),
    // Shots the settings used to leave in a few frames.
    ("concnow", 2, 15),
    ("dohaty", 2, 9),
    // The player moved or hidden while the camera stands.
    ("rayman", 2, 16),
    ("taiku", 2, 12),
    ("jouinb", 2, 8),
    ("uru", 2, 35),
    // Into the overworld, and a shot on it.
    ("stone", 2, 5),
    ("tunnelb", 2, 34),
    ("map01", 2, 40),
    // A placed object's record.
    ("vell", 0, 1),
];

/// The runs of `records` that stage a shot, `looks` of each.
fn runs_of(
    disc: &std::path::Path,
    records: &[(&str, usize, usize)],
    looks: &[Look],
    breaks: Option<Break>,
) -> Vec<(Event, Look, Option<Break>)> {
    let mut runs = Vec::new();
    for &(scene, partition, record) in records {
        let w = HeadlessPlayWindow::open(disc, scene).expect("open the scene");
        let of: Vec<_> = events(&w, scene)
            .into_iter()
            .filter(|e| (e.partition, e.record) == (partition, record))
            .collect();
        assert!(!of.is_empty(), "{scene} P{partition}[{record}] has no shot");
        for e in of {
            runs.extend(looks.iter().map(|&l| (e.clone(), l, breaks)));
        }
    }
    runs
}

#[test]
fn a_sample_of_shots_under_every_look() {
    let Some(disc) = disc() else { return };
    let bad = sweep(&disc, &runs_of(&disc, SAMPLE, &LOOKS, None));
    assert!(bad.is_empty(), "{} frames:\n{}", bad.len(), bad.join("\n"));
}

/// Two talks and a timeline with long shots, for [`Break`].
const BROKEN: &[(&str, usize, usize)] = &[("town01", 1, 40), ("koin4", 1, 1), ("town0d", 2, 27)];

#[test]
fn a_shot_broken_into() {
    let Some(disc) = disc() else { return };
    let mut runs = Vec::new();
    for b in [Break::Setting, Break::DebugOrbit, Break::Fight, Break::Load] {
        runs.extend(runs_of(&disc, BROKEN, &LOOKS[..1], Some(b)));
    }
    let bad = sweep(&disc, &runs);
    assert!(bad.is_empty(), "{} frames:\n{}", bad.len(), bad.join("\n"));
}
