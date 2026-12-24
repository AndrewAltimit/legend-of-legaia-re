//! The player's walk clip runs for as long as the pad walks him.
//!
//! Four disc-gated checks on the real pad path: the re-poll tiles of Rim
//! Elm's cliff edge, the field a scripted fight returns to, a sweep over every
//! field scene that seats the player on a grid of tiles and walks him off each
//! one, and a sweep that plays every scripted beat and walks him off its end.
use std::path::PathBuf;

use legaia_engine_core::world::test_drivers::BattleTestDrivers;
use legaia_engine_core::world::{PLAYER_SPAWN_CLIP_WORD, WALK_ON_REPOLL_FLAG};
use legaia_engine_field::field_warp_tile::MOVEMENT_LOCK;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_session::native::NativeSession;
use legaia_engine_session::scene_actors::{SceneActorBinding, bind_scene_actors};
use legaia_engine_session::session::{BootConfig, FieldLiveOpts};
use legaia_engine_system::input::PadButton;

const DIRS: [PadButton; 4] = [
    PadButton::Left,
    PadButton::Down,
    PadButton::Right,
    PadButton::Up,
];

/// Bank slot of the idle clip.
const IDLE: usize = 1;

fn extracted_dir() -> Option<PathBuf> {
    ["extracted", "../extracted", "../../extracted"]
        .into_iter()
        .map(PathBuf::from)
        .find(|d| d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists())
}

struct Walk {
    s: NativeSession,
    b: SceneActorBinding,
}

impl Walk {
    fn open(scene: &str) -> Option<Self> {
        if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
            eprintln!("[skip] LEGAIA_DISC_BIN unset");
            return None;
        }
        let Some(extracted) = extracted_dir() else {
            eprintln!("[skip] extracted/ missing");
            return None;
        };
        let cfg = BootConfig {
            scene: scene.into(),
            enable_audio: false,
        };
        let mut s = NativeSession::open(&extracted, &cfg).expect("open session");
        s.host.world.toggles.use_vm_dialogue = true;
        s.host.world.toggles.live_gameplay_loop = true;
        s.enter_field_live(scene, &FieldLiveOpts::default())
            .expect("enter scene");
        s.set_host_drains_queues(true);
        let b = bind_scene_actors(&mut s.host);
        Some(Self { s, b })
    }

    fn frame(&mut self, pad: u16) {
        self.s.host.world.set_pad(pad);
        self.s.tick().expect("tick");
        let _ = self.s.host.world.step_world_frame_tail(
            self.b.scene_anm.as_ref(),
            self.b.locomotion_anm.as_ref(),
            |slot| self.b.clip_targets.get(&slot).copied(),
        );
    }

    /// Run `ticks` vsyncs pressing Cross now and then, which pages an entry
    /// scene's text through.
    fn mash(&mut self, ticks: u32) {
        for t in 0..ticks {
            let pad = if t % 8 == 0 {
                PadButton::Cross.mask()
            } else {
                0
            };
            self.frame(pad);
        }
    }

    fn slot(&self) -> usize {
        usize::from(self.s.host.world.player_actor_slot.expect("player"))
    }

    fn seat(&mut self, x: i16, z: i16) {
        let slot = self.slot();
        let m = &mut self.s.host.world.actors[slot].move_state;
        (m.world_x, m.world_z) = (x, z);
    }

    fn pos(&self) -> (i16, i16) {
        let m = &self.s.host.world.actors[self.slot()].move_state;
        (m.world_x, m.world_z)
    }

    fn clip_word(&self) -> u16 {
        self.s.host.world.actors[self.slot()].move_state.local_flags
    }

    /// `(bank, record, cursor)` of the clip on the player's body.
    fn clip(&self) -> (&'static str, usize, u32) {
        let anim = self.s.host.world.locomotion.player_anim.as_ref();
        let (bank, id, cursor, _) = anim.expect("player clips").playing_clip();
        (bank, id, cursor)
    }

    fn idles(&self) -> bool {
        matches!(self.clip(), ("idle", ..) | ("bank", IDLE, _))
    }
}

/// Rim Elm's cliff edge (`town01` P2[12..14] on tiles `(30..32, 19)`) polls
/// the pad for Down with the same-tile re-poll. Walking along it is an
/// ordinary walk: a retail run from `(31, 19)` under held Right covers 16
/// units and steps clip `1` by 16 sub-frames on every two-vsync game frame.
#[test]
fn walking_the_cliff_edge_keeps_the_walk_clip() {
    for scene in ["town01", "town0b", "town0c", "town0d", "town0e"] {
        for precise in [true, false] {
            let Some(mut w) = Walk::open(scene) else {
                return;
            };
            w.s.host.world.locomotion.precise_movement = precise;
            w.mash(900);
            w.seat(30 * 128 + 64, 19 * 128 + 64);
            for _ in 0..4 {
                w.frame(0);
            }
            if w.s.host.world.flags.story_flags & WALK_ON_REPOLL_FLAG == 0 {
                eprintln!("[skip] {scene}: no poll record live on this entry");
                continue;
            }
            for _ in 0..4 {
                w.frame(PadButton::Right.mask());
            }
            let x0 = w.pos().0;
            let mut idle = 0;
            const TICKS: i16 = 24;
            for _ in 0..TICKS {
                w.frame(PadButton::Right.mask());
                idle += u32::from(w.idles());
            }
            let moved = w.pos().0 - x0;
            eprintln!("{scene} precise {precise}: moved {moved}, idle ticks {idle}");
            assert_eq!(idle, 0, "{scene}: idle pose while walking");
            assert_eq!(moved, TICKS * 8, "{scene}: full walking speed");
        }
    }
}

/// A record that ends in a fight with the clip clamp up (`AB F8 03`) leaves
/// the free player's own tick to take it down (`0x801D16C4..0x801D16D4`):
/// the return copies the old player object back, clip word included.
/// `town0b` P2[26] is the first fight of the Seru attack; a retail run
/// through its end reads `+0x62 = 0x0015` back on the field and the walk clip
/// looping. `garmel` P2[11] and `vozz` P2[13] end the same way.
#[test]
fn the_walk_clip_loops_after_a_fight_entered_under_the_clamp() {
    for (scene, record) in [("town0b", 26), ("garmel", 11), ("vozz", 13)] {
        let Some(mut w) = Walk::open(scene) else {
            return;
        };
        w.mash(300);
        let host = &mut w.s.host;
        let man = host
            .scene
            .as_ref()
            .and_then(|s| s.field_man_payload(&host.index).ok().flatten())
            .expect("scene MAN");
        let mf = legaia_scene_formats::man_section::parse(&man).expect("MAN parses");
        // The record's own C2 flag.
        host.world.system_flag_set(0x147);
        assert!(
            host.world.install_gated_p2_record(&mf, &man, record),
            "{scene} P2[{record}] installs"
        );
        let mut battle = 0;
        for t in 0..9000 {
            if w.s.host.world.take_player_rig_change() {
                w.b = bind_scene_actors(&mut w.s.host);
            }
            let fighting = w.s.host.world.mode == SceneMode::Battle;
            let press = !fighting && t % 8 == 0;
            if battle == 0 && !fighting {
                // The word the fight is entered under.
                let clamp = w.clip_word() & 8;
                w.frame(if press { PadButton::Cross.mask() } else { 0 });
                if w.s.host.world.mode == SceneMode::Battle {
                    assert_ne!(clamp, 0, "{scene}: the record raised the clamp");
                }
                continue;
            }
            if !fighting {
                break;
            }
            battle += 1;
            if battle == 200 {
                w.s.host.world.begin_battle_end_sequence();
            }
            w.frame(0);
        }
        assert!(battle > 0, "{scene} P2[{record}] reached its fight");
        // The rest is the pad's: only `town0b` hands it straight back.
        if scene != "town0b" {
            continue;
        }
        for _ in 0..60 {
            w.frame(0);
        }
        assert_eq!(
            w.clip_word() & !legaia_engine_vm::actor_tick::CLIP_END,
            PLAYER_SPAWN_CLIP_WORD,
            "{scene}: the free player's clip word"
        );
        let (mut last, mut frozen, mut moved, mut wraps) = (w.clip(), 0, 0, 0);
        let mut at = w.pos();
        for t in 0..320usize {
            w.frame(DIRS[t / 40 % 4].mask());
            let (clip, here) = (w.clip(), w.pos());
            // A game frame is two vsyncs here, so a held cursor over one tick
            // is the grid; over three it is a stopped clip.
            frozen = if clip == last && here != at {
                frozen + 1
            } else if clip != last {
                0
            } else {
                frozen
            };
            assert!(frozen < 3, "{scene}: the clip stopped on {clip:?}");
            wraps += u32::from(clip.1 == last.1 && clip.2 < last.2);
            moved += u32::from(here != at);
            (last, at) = (clip, here);
        }
        assert!(moved > 100, "{scene}: the pad walked him ({moved} ticks)");
        assert!(wraps > 2, "{scene}: the walk clip looped ({wraps} times)");
    }
}

/// Every field scene: seat the player on a coarse grid of tiles, walk each
/// way for a few frames, and list the places that moved him in the idle pose
/// two game frames running. A single frame is the hop's landing or a script
/// letting go of him; a run is a walk without its clip.
#[test]
fn no_scene_walks_the_player_in_the_idle_pose() {
    let Some(extracted) = extracted_dir().filter(|_| std::env::var_os("LEGAIA_DISC_BIN").is_some())
    else {
        eprintln!("[skip] disc data missing");
        return;
    };
    let index = legaia_engine_scene::scene::ProtIndex::open_extracted(&extracted).expect("index");
    /// Fresh entries one scene may take to finish its grid.
    const REOPENS: u32 = 24;
    let (mut scenes, mut walked, mut cut_short) = (0, 0u32, 0);
    let mut bad = Vec::new();
    for scene in index.cdname_scene_names() {
        if legaia_engine_scene::scene::is_world_map_scene(&scene)
            || !legaia_engine_scene::scene::Scene::load(&index, &scene)
                .is_ok_and(|s| matches!(s.field_man_payload(&index), Ok(Some(_))))
        {
            continue;
        }
        let Some(mut w) = Walk::open(&scene) else {
            continue;
        };
        w.s.host.world.toggles.live_gameplay_loop = false;
        w.mash(240);
        if w.s.host.world.player_actor_slot.is_none()
            || w.s.host.world.locomotion.player_anim.is_none()
        {
            continue;
        }
        scenes += 1;
        let mut reopened = 0;
        'grid: for tz in (1..96i16).step_by(5) {
            'seat: for tx in (1..96i16).step_by(5) {
                let dir = DIRS[((tx + tz) % 4) as usize];
                w.seat(tx * 128 + 64, tz * 128 + 64);
                let mut at = w.pos();
                let mut run = 0;
                for t in 0..14 {
                    w.frame(dir.mask());
                    if w.s.host.world.active_scene_label != scene
                        || w.s.host.world.mode != SceneMode::Field
                    {
                        // An exit or a fight ends this seat, not the
                        // scene: the rest of the grid is walked from a
                        // fresh entry.
                        reopened += 1;
                        if reopened > REOPENS {
                            cut_short += 1;
                            break 'grid;
                        }
                        w = Walk::open(&scene).expect("reopens");
                        w.s.host.world.toggles.live_gameplay_loop = false;
                        w.mash(240);
                        continue 'seat;
                    }
                    let world = &w.s.host.world;
                    let here = w.pos();
                    let locked = world.actors[w.slot()].move_state.flags & MOVEMENT_LOCK != 0;
                    let free = !locked
                        && !world.script_context_engages_player()
                        && world.locomotion.ledge_hop.is_none();
                    // The clip is picked once a game frame.
                    if world.clock.game_tick_fired {
                        walked += u32::from(free && here != at);
                        run = if free && here != at && w.idles() {
                            run + 1
                        } else {
                            0
                        };
                        if t >= 4 && run == 2 {
                            bad.push((scene.clone(), tx, tz, w.clip()));
                        }
                    }
                    at = here;
                }
            }
        }
    }
    eprintln!(
        "{scenes} scenes, {walked} walking ticks, {} bad, {cut_short} scenes left early",
        bad.len()
    );
    assert!(scenes > 40 && walked > 5000, "the sweep walked");
    assert!(bad.is_empty(), "walked in the idle pose: {bad:?}");
}

/// What a beat left the player's walk in.
enum HandBack {
    /// The pad never came back, or he could not move.
    Held,
    /// He walked with his clip running.
    Walks,
    /// He slid.
    Slides(String),
}

/// Play `P2[record]` of `scene` to its end, skipping its fights, and walk off.
fn walk_off_beat(scene: &str, record: usize) -> Option<HandBack> {
    let mut w = Walk::open(scene)?;
    w.mash(240);
    let host = &mut w.s.host;
    let man = host
        .scene
        .as_ref()
        .and_then(|s| s.field_man_payload(&host.index).ok().flatten())?;
    let mf = legaia_scene_formats::man_section::parse(&man).ok()?;
    if !host.world.install_gated_p2_record(&mf, &man, record) {
        return Some(HandBack::Held);
    }
    let (mut fight, mut free) = (0u32, 0);
    for t in 0..BEAT_TICKS {
        if w.s.host.world.take_player_rig_change() {
            w.b = bind_scene_actors(&mut w.s.host);
        }
        let world = &mut w.s.host.world;
        if world.mode == SceneMode::Battle {
            fight += 1;
            if fight == 200 {
                world.begin_battle_end_sequence();
            }
            w.frame(0);
            continue;
        }
        fight = 0;
        let held = world.mode != SceneMode::Field
            || world.script_context_engages_player()
            || world.cutscene_timeline_holds_camera()
            || world
                .player_actor_slot
                .is_none_or(|s| world.actors[usize::from(s)].move_state.flags & MOVEMENT_LOCK != 0);
        free = if held { 0 } else { free + 1 };
        if free > 40 {
            break;
        }
        w.frame(if held && t % 8 == 0 {
            PadButton::Cross.mask()
        } else {
            0
        });
    }
    if free <= 40 {
        return Some(HandBack::Held);
    }
    w.s.host.world.toggles.live_gameplay_loop = false;
    let label = w.s.host.world.active_scene_label.clone();
    let (mut last, mut at) = (w.clip(), w.pos());
    let (mut frozen, mut idle, mut moved) = (0, 0, 0);
    for t in 0..240usize {
        w.frame(DIRS[t / 60].mask());
        let world = &w.s.host.world;
        let slot = w.slot();
        if world.mode != SceneMode::Field
            || world.active_scene_label != label
            || world.actors[slot].move_state.flags & MOVEMENT_LOCK != 0
            || world.script_context_engages_player()
            || world.locomotion.ledge_hop.is_some()
        {
            break;
        }
        if !world.clock.game_tick_fired {
            continue;
        }
        let (clip, here) = (w.clip(), w.pos());
        let walks = here != at;
        moved += u32::from(walks);
        frozen = if walks && clip == last { frozen + 1 } else { 0 };
        idle = if walks && w.idles() { idle + 1 } else { 0 };
        // The first game frames may still be the script letting go of him.
        if t >= 8 && (frozen >= 3 || idle >= 3) {
            return Some(HandBack::Slides(format!(
                "{scene} P2[{record}] (in {label}, tick {t}): {clip:?} frozen {frozen} idle {idle}, clip word {:#x}",
                w.clip_word()
            )));
        }
        (last, at) = (clip, here);
    }
    Some(if moved > 8 {
        HandBack::Walks
    } else {
        HandBack::Held
    })
}

/// The longest beat the sweep plays to its end, in vsyncs.
const BEAT_TICKS: u32 = 6000;

/// Every scripted beat of every field scene, played on a new game: where it
/// hands the pad back, the player walks with his clip running.
///
/// `LEGAIA_DIAG_HAND_BACK_SCENE=a,b` plays those scenes alone.
#[test]
fn no_beat_hands_back_a_sliding_player() {
    let Some(extracted) = extracted_dir().filter(|_| std::env::var_os("LEGAIA_DISC_BIN").is_some())
    else {
        eprintln!("[skip] disc data missing");
        return;
    };
    let index = legaia_engine_scene::scene::ProtIndex::open_extracted(&extracted).expect("index");
    let only = std::env::var("LEGAIA_DIAG_HAND_BACK_SCENE").ok();
    let mut jobs = Vec::new();
    for scene in index.cdname_scene_names() {
        if legaia_engine_scene::scene::is_world_map_scene(&scene)
            || only
                .as_ref()
                .is_some_and(|o| !o.split(',').any(|s| s == scene))
        {
            continue;
        }
        let Some(man) = legaia_engine_scene::scene::Scene::load(&index, &scene)
            .ok()
            .and_then(|s| s.field_man_payload(&index).ok().flatten())
        else {
            continue;
        };
        let Ok(mf) = legaia_scene_formats::man_section::parse(&man) else {
            continue;
        };
        jobs.extend((0..mf.partitions[2].len()).map(|r| (scene.clone(), r)));
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out = std::sync::Mutex::new((0u32, 0u32, Vec::new()));
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some((scene, r)) =
                    jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    let got = walk_off_beat(scene, *r);
                    let mut out = out.lock().expect("no beat panicked");
                    match got {
                        Some(HandBack::Walks) => out.0 += 1,
                        Some(HandBack::Slides(l)) => out.2.push(l),
                        _ => out.1 += 1,
                    }
                }
            });
        }
    });
    let (walks, held, mut slides) = out.into_inner().expect("no beat panicked");
    slides.sort();
    eprintln!(
        "[ran] {} beats: {walks} walked off, {held} kept the pad, {} slid",
        jobs.len(),
        slides.len()
    );
    for l in &slides {
        eprintln!("{l}");
    }
    assert!(only.is_some() || walks > 100, "the sweep walked ({walks})");
    assert!(slides.is_empty(), "slid after a beat: {slides:#?}");
}
