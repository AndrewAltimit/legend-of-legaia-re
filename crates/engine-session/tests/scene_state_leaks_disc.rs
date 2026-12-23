//! No state of one scene or mode rides into the next one.
//!
//! Two runs of one game are stepped together on the same random word and
//! clock. One of them is given what a script can leave behind (a pause lock, a
//! dimmed tint, painted walls, a clamped clip, a camera offset), then both take
//! the same door or the same fight. The field init rebuilds all of it in
//! retail, so whatever the two worlds still differ in afterwards is state the
//! engine kept. A seated scene cannot show such a leak: nothing came before it.

use std::collections::BTreeMap;
use std::path::PathBuf;

use legaia_engine_core::world::World;
use legaia_engine_core::world::test_drivers::BattleTestDrivers;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_save_state::WorldSaveState;
use legaia_engine_session::native::NativeSession;
use legaia_engine_session::scene_actors::{SceneActorBinding, bind_scene_actors};
use legaia_engine_session::session::{BootConfig, FieldLiveOpts};
use legaia_engine_system::input::PadButton;

fn extracted_dir() -> Option<PathBuf> {
    std::env::var_os("LEGAIA_DISC_BIN")?;
    ["extracted", "../extracted", "../../extracted"]
        .into_iter()
        .map(PathBuf::from)
        .find(|d| d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists())
}

/// `path = value` rows of a pretty-printed `Debug` tree.
fn rows(name: &str, tree: &str, out: &mut BTreeMap<String, String>) {
    let mut path: Vec<(String, usize)> = vec![(name.to_string(), 0)];
    for line in tree.lines() {
        let t = line.trim();
        let t = t.strip_suffix(',').unwrap_or(t);
        if matches!(t, "}" | ")" | "]") || t == "}: {" {
            path.pop();
            continue;
        }
        let (key, val) = match t.split_once(": ") {
            Some((k, v)) if !k.contains([' ', '(', '"']) || k.starts_with('"') => {
                (k.to_string(), v)
            }
            _ => {
                let n = path.last_mut().unwrap();
                n.1 += 1;
                (format!("[{}]", n.1 - 1), t)
            }
        };
        if val.ends_with(['{', '(', '[']) {
            path.push((
                format!("{key}<{}>", val.trim_end_matches([' ', '{', '(', '['])),
                0,
            ));
        } else {
            let p: Vec<&str> = path.iter().map(|p| p.0.as_str()).collect();
            out.insert(format!("{}.{key}", p.join(".")), val.to_string());
        }
    }
}

fn dump(w: &World) -> BTreeMap<String, String> {
    let mut o = BTreeMap::new();
    macro_rules! part {
        ($($n:ident $e:expr);* $(;)?) => { $( rows(stringify!($n), &format!("{:#?}", $e), &mut o); )* };
    }
    part! {
        mode w.mode; actors w.actors; field_ctx w.field_ctx; move_vm w.move_vm; terrain w.terrain;
        locomotion w.locomotion; npcs w.npcs; presentation w.presentation; rumble w.rumble;
        ripple w.field_ripple; system_flags w.flags.system_flags; scratch w.flags.story_flags;
        extra w.flags.extra_flags; fog w.fog; script_actors w.script_actors; battle w.battle;
        field_present w.field_present; camera w.camera; audio w.audio; field_vm w.field_vm;
        cutscene w.cutscene; encounters w.encounters; dialog w.dialog; props w.props;
        world_map w.world_map; ambient w.ambient; clock w.clock;
        slot w.player_actor_slot; trans w.pending_scene_transition;
        named w.pending_named_scene_transition; hold w.scene_transition_hold;
        init_hold w.field_init_hold; events w.pending_field_events; spawns w.pending_actor_spawns;
        battle_events w.pending_battle_events; launch w.launch_fade; over w.game_over;
        fret w.field_return; effects w.debug_effects; seated w.seated_frame;
    }
    o
}

struct Run {
    s: NativeSession,
    b: SceneActorBinding,
}

impl Run {
    fn open(dir: &std::path::Path, scene: &str) -> Self {
        let cfg = BootConfig {
            scene: scene.into(),
            enable_audio: false,
        };
        let mut s = NativeSession::open(dir, &cfg).expect("open session");
        s.host.world.toggles.use_vm_dialogue = true;
        s.host.world.toggles.live_gameplay_loop = true;
        s.enter_field_live(scene, &FieldLiveOpts::default())
            .expect("enter scene");
        s.set_host_drains_queues(true);
        let b = bind_scene_actors(&mut s.host);
        Self { s, b }
    }
    fn w(&mut self) -> &mut World {
        &mut self.s.host.world
    }
    fn frame(&mut self, pad: u16) {
        self.w().set_pad(pad);
        let ev = self.s.tick().expect("tick");
        if matches!(
            ev,
            legaia_engine_scene_host::scene_host::SceneTickEvent::SceneEntered { .. }
        ) || self.w().take_player_rig_change()
        {
            self.b = bind_scene_actors(&mut self.s.host);
        }
        self.w().take_sfx_emitter_ops();
        let a = &mut self.s.host.world.audio;
        a.battle_sfx_cues.clear();
        a.battle_shout_cues.clear();
        self.w().pending_field_events.clear();
        let b = &self.b;
        let _ = self.s.host.world.step_world_frame_tail(
            b.scene_anm.as_ref(),
            b.locomotion_anm.as_ref(),
            |slot| b.clip_targets.get(&slot).copied(),
        );
    }
}

fn diff(
    a: &BTreeMap<String, String>,
    b: &BTreeMap<String, String>,
) -> Vec<(String, String, String)> {
    let mut v = Vec::new();
    let none = String::from("-");
    for k in a.keys().chain(b.keys().filter(|k| !a.contains_key(*k))) {
        let (x, y) = (a.get(k).unwrap_or(&none), b.get(k).unwrap_or(&none));
        if x != y {
            v.push((k.clone(), x.clone(), y.clone()));
        }
    }
    v
}

/// Leave behind what a script can leave up when its scene ends or its fight
/// starts: every word here is one the field init puts back.
fn dirty(w: &mut World) {
    w.flags.story_flags |= 0x0800_0000 | 0x0008_0000 | 0x0001_0000 | 0x0002_0000;
    w.presentation.tint = Some(legaia_engine_system::fade::SceneTintRamp::to_target(
        None, [0.0; 3], 0,
    ));
    w.presentation.set_clear_colour([72, 72, 72], 0);
    w.presentation.field_light.back = [1, 2, 3];
    w.field_ripple.words = [40, 50, 6];
    w.camera.scene_offset = 300;
    w.dialog.touch_hold = 40;
    w.terrain.floor_height_lut[3] -= 200;
    for b in w.terrain.collision_grid.iter_mut() {
        *b |= 0xF0;
    }
    w.clock.frame_step_floor = 3;
    w.audio.battle_sound_set = -1;
    w.locomotion.clip_base = 4;
    w.locomotion.player_party_bank = false;
    w.locomotion.player_clip_rate = 3;
    let slot = usize::from(w.player_actor_slot.expect("player"));
    let ms = &mut w.actors[slot].move_state;
    ms.field_72 = 0x800;
    ms.local_flags |= legaia_engine_vm::actor_tick::CLIP_CLAMP;
}

/// Two runs of one game stepped together, so that a row they differ in is
/// something one of them kept: every frame of both opens on the same random
/// word and the same clock.
struct Pair(Run, Run);

impl Pair {
    fn open(dir: &std::path::Path, scene: &str) -> Self {
        Self(Run::open(dir, scene), Run::open(dir, scene))
    }
    fn frame(&mut self, pad: u16) {
        let (rng, clock) = (self.0.w().rng_state, self.0.w().clock.clone());
        self.0.frame(pad);
        self.1.w().rng_state = rng;
        self.1.w().clock = clock;
        self.1.frame(pad);
    }
    fn mash(&mut self, n: u32) {
        for t in 0..n {
            self.frame(if t % 8 == 0 {
                PadButton::Cross.mask()
            } else {
                0
            });
        }
    }
    fn go(&mut self, scene: &str, x: u8, z: u8) {
        for r in [&mut self.0, &mut self.1] {
            r.w().pending_scene_transition = None;
            r.w().pending_named_scene_transition = Some((scene.into(), x, z, 0));
        }
        for _ in 0..200 {
            self.frame(0);
            let there = |r: &mut Run| {
                r.w().active_scene_label == scene && r.w().scene_transition_hold.is_none()
            };
            assert_eq!(
                there(&mut self.0),
                there(&mut self.1),
                "{scene}: out of step"
            );
            if there(&mut self.0) {
                return;
            }
        }
        panic!("never entered {scene}");
    }
    fn fight(&mut self) -> bool {
        for r in [&mut self.0, &mut self.1] {
            let Some(row) = r.w().registered_formation_ids().into_iter().next() else {
                return false;
            };
            if !r.w().force_encounter(row) {
                return false;
            }
        }
        let mut in_battle = 0;
        for _ in 0..6000 {
            self.frame(0);
            let mode = self.0.w().mode;
            assert_eq!(mode, self.1.w().mode, "out of step");
            if mode == SceneMode::Battle {
                in_battle += 1;
                if in_battle == 150 {
                    self.0.w().begin_battle_end_sequence();
                    self.1.w().begin_battle_end_sequence();
                }
            } else if in_battle > 0 {
                return true;
            }
        }
        false
    }
    /// Through a cabinet's door and out again on Start.
    fn minigame(&mut self, sub_id: u8) {
        let home = self.0.w().mode;
        self.0.w().request_minigame_warp(sub_id);
        self.1.w().request_minigame_warp(sub_id);
        let mut away = 0;
        for t in 0..3000 {
            self.frame(if away > 200 && t % 8 == 0 {
                PadButton::Start.mask()
            } else {
                0
            });
            let mode = self.0.w().mode;
            assert_eq!(mode, self.1.w().mode, "out of step");
            if mode != home {
                away += 1;
            } else if away > 0 {
                return;
            }
        }
        panic!("minigame {sub_id}: never back (mode {:?})", self.0.w().mode);
    }
    /// The rows the two worlds differ in, less what is no scene state: an
    /// unordered set's order, the ripple emitter's own angle, and the latch
    /// that hands the last scene's sound set to the return's music.
    fn differ(&mut self) -> Vec<String> {
        let mut fields = std::collections::BTreeSet::new();
        diff(&dump(self.0.w()), &dump(self.1.w()))
            .into_iter()
            .filter(|(k, ..)| {
                !k.contains(".drawn<>")
                    && !k.contains(".object_colour_written<>")
                    && !k.ends_with("<FieldRipple>.angle")
                    && !k.ends_with(".sound_set_before_reset")
            })
            // One line per field, whatever the list it sits in.
            .filter(|(k, ..)| fields.insert(k.replace(|c: char| c.is_ascii_digit(), "")))
            .map(|(k, a, b)| format!("{k}: clean {a}, dirty {b}"))
            .collect()
    }
}

#[test]
fn a_fight_hands_back_the_field_the_init_rebuilds() {
    let Some(dir) = extracted_dir() else { return };
    let mut bad = Vec::new();
    for scene in ["town0b", "keikoku", "garmel", "map01"] {
        let mut p = Pair::open(&dir, if scene == "map01" { "town01" } else { scene });
        if scene == "map01" {
            p.mash(100);
            p.go(scene, 77, 72);
        }
        p.mash(300);
        // What the scene's own entry script set up, which the return's run of
        // it sets up again.
        let entry = |w: &World| {
            let p = &w.presentation;
            (p.clear_rgb, w.camera.scene_offset, w.dialog.box_register)
        };
        let before = entry(p.0.w());
        let l = p.differ();
        assert!(
            l.is_empty(),
            "{scene}: runs diverge: {:?}",
            &l[..l.len().min(20)]
        );
        dirty(p.1.w());
        assert!(p.fight(), "{scene}: no fight");
        p.mash(120);
        assert_eq!(entry(p.0.w()), before, "{scene}: the entry script ran");
        let l = p.differ();
        println!("{scene}: {} rows", l.len());
        bad.extend(l.into_iter().take(60).map(|l| format!("{scene} {l}")));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A cabinet's exit lands in the same field init as a won fight.
#[test]
fn a_minigame_hands_back_the_field_the_init_rebuilds() {
    let Some(dir) = extracted_dir() else { return };
    let mut bad = Vec::new();
    // The slot machine from a town, the fishing pond from an overworld.
    for (scene, sub_id) in [("town0b", 3), ("map02", 0)] {
        let mut p = Pair::open(&dir, "town01");
        p.mash(100);
        p.go(scene, 30, 30);
        p.mash(300);
        let l = p.differ();
        assert!(l.is_empty(), "{scene}: runs diverge: {:?}", l);
        dirty(p.1.w());
        p.minigame(sub_id);
        p.mash(120);
        let l = p.differ();
        println!("{scene}: {} rows", l.len());
        bad.extend(l.into_iter().take(60).map(|l| format!("{scene} {l}")));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// What the entry script paints over the shipped walls stands again after a
/// fight: `map03` opens its way south on `0x378`.
#[test]
fn a_fight_leaves_the_storys_walls_standing() {
    let Some(dir) = extracted_dir() else { return };
    let mut run = Run::open(&dir, "town01");
    for _ in 0..100 {
        run.frame(0);
    }
    let walls = |r: &mut Run| r.w().terrain.collision_grid.clone();
    let mut enter = |flag: bool| {
        if flag {
            run.w().system_flag_set(0x378);
        }
        run.w().pending_named_scene_transition = Some(("map03".into(), 47, 65, 0));
        for _ in 0..300 {
            run.frame(0);
        }
        assert_eq!(run.w().active_scene_label, "map03");
        walls(&mut run)
    };
    let shut = enter(false);
    let open = enter(true);
    assert_ne!(shut, open, "the flag opens the way");
    let row = run.w().registered_formation_ids()[0];
    assert!(run.w().force_encounter(row));
    let mut in_battle = 0;
    for _ in 0..6000 {
        run.frame(0);
        if run.w().mode == SceneMode::Battle {
            in_battle += 1;
            if in_battle == 150 {
                run.w().begin_battle_end_sequence();
            }
        } else if in_battle > 0 {
            break;
        }
    }
    assert!(in_battle > 0, "no fight");
    run.frame(0);
    assert!(walls(&mut run) == open, "the way south is shut again");
}

#[test]
fn a_door_leaves_the_last_scene_behind() {
    let Some(dir) = extracted_dir() else { return };
    let mut bad = Vec::new();
    let mut p = Pair::open(&dir, "town01");
    for (scene, x, z) in [
        ("map01", 77, 72),
        ("town0b", 29, 33),
        ("keikoku", 30, 30),
        ("garmel", 30, 30),
        ("town0c", 30, 30),
    ] {
        p.mash(200);
        dirty(p.1.w());
        p.go(scene, x, z);
        for _ in 0..120 {
            p.frame(0);
        }
        let l = p.differ();
        println!("{scene}: {} rows", l.len());
        bad.extend(l.into_iter().take(60).map(|l| format!("{scene} {l}")));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A card carries no transient flag word (`0x1F800394`): the scene a load
/// lands in has the bits its own entry raised, whatever was up at the save.
#[test]
fn a_load_does_not_put_the_transient_flags_back() {
    let Some(dir) = extracted_dir() else { return };
    let mut run = Run::open(&dir, "town01");
    for _ in 0..60 {
        run.frame(0);
    }
    let own = run.w().flags.story_flags;
    dirty(run.w());
    let save = run.w().save_full();
    assert_ne!(save.ext.story_flags, own, "the save has the dirt in it");
    run.s.resume_save(save, "town01", &FieldLiveOpts::default());
    assert_eq!(run.w().flags.story_flags & 0x080B_0000, own & 0x080B_0000);
}
