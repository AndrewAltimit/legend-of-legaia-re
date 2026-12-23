//! Disc-gated: every window the native host draws stays whole under every UI
//! layout preset, at every common picture shape.
//!
//! The run plays the battle, the sparring tutorial, the pause menu, the
//! shops, the minigames and the field's notices on the pad, wrong choices
//! included, and compares each layout call's draws before and after it
//! (`legaia_engine_ui::ui_layout::audit`): what the builders drew as one
//! piece has to land as one piece, windows that stood apart have to stand
//! apart, and what was on the stage has to be in the picture. Nothing names a
//! window, so one nobody declared to the layout fails by its own draws.
//!
//! A frame that moves is checked on one shape, in turn; every new settled
//! screen on all of them. The finished lists are also checked for seams, a
//! gap under a stage pixel between pieces drawn edge to edge, which is what
//! rounding leaves at a fractional scale (1080 and 768 lines).
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_camera::widescreen::{UiLayoutPreset, ViewAspect};
use legaia_engine_core::world::World;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_engine_system::input::PadButton;
use legaia_engine_ui::ui_layout::{
    UiGroup,
    audit::{self, FaultKind, Placement},
};
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashSet};
use std::hash::{Hash, Hasher};

/// 16:9 at 720, 768, 1080, 1440 and 2160 lines and a decorated 1080p window;
/// 16:10; 21:9; 4:3; and two upright shapes.
const SURFACES: [(u32, u32); 13] = [
    (1280, 720),
    (1920, 1080),
    (1366, 768),
    (2560, 1440),
    (3840, 2160),
    (1866, 1048),
    (1920, 1200),
    (1280, 800),
    (2560, 1080),
    (3440, 1440),
    (960, 720),
    (1080, 1920),
    (900, 1000),
];
const PRESETS: [UiLayoutPreset; 2] = [UiLayoutPreset::WideLarge, UiLayoutPreset::Wide];

struct Rig {
    w: HeadlessPlayWindow,
    /// Where the run stands, for the messages.
    at: String,
    settled_seen: HashSet<u64>,
    last: u64,
    still: u32,
    /// Frames since the pad last held anything.
    unpressed: u32,
    turn: usize,
    screens: usize,
    faults: BTreeMap<(String, String), (usize, String)>,
    rng: u64,
}

/// A frame's lists by place and picture, whatever they were built for.
fn signature(placements: &[Placement]) -> u64 {
    let mut h = DefaultHasher::new();
    for p in placements {
        for l in &p.before {
            for d in l {
                (d.dst, d.src).hash(&mut h);
            }
        }
    }
    h.finish()
}

/// [`signature`] in stage pixels: the same screen whatever surface it is
/// built on.
fn screen_signature(placements: &[Placement]) -> u64 {
    let mut h = DefaultHasher::new();
    for p in placements {
        let s = p.frame.scale as i32;
        for d in p.before.iter().flatten() {
            let at = (
                (d.dst.0 - p.frame.origin.0) / s,
                (d.dst.1 - p.frame.origin.1) / s,
            );
            (at, d.src).hash(&mut h);
        }
    }
    h.finish()
}

impl Rig {
    fn open(scene: &str) -> Option<Self> {
        let Some(disc) = std::env::var("LEGAIA_DISC_BIN")
            .ok()
            .filter(|d| std::path::Path::new(d).is_file())
        else {
            eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
            return None;
        };
        let w = HeadlessPlayWindow::open(std::path::Path::new(&disc), scene).expect("open");
        Some(Self {
            w,
            at: scene.to_string(),
            settled_seen: HashSet::new(),
            last: 0,
            still: 0,
            unpressed: 0,
            turn: 0,
            screens: 0,
            faults: BTreeMap::new(),
            rng: 0x9E37_79B9_7F4A_7C15,
        })
    }

    fn world(&mut self) -> &mut World {
        &mut self.w.session_mut().host.world
    }

    fn roll(&mut self, n: usize) -> usize {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng % n as u64) as usize
    }

    /// The layout calls a build of this frame makes on `surface` and the
    /// sprites it ends with.
    fn build(
        &mut self,
        preset: UiLayoutPreset,
        (sw, sh): (u32, u32),
    ) -> (Vec<[i32; 4]>, Vec<Placement>) {
        self.w.set_widescreen(ViewAspect::MatchWindow, preset);
        audit::record(|| {
            self.w
                .overlay_chrome_quads(sw, sh)
                .into_iter()
                .map(|(d, _)| d)
                .collect()
        })
    }

    fn check(
        &mut self,
        preset: UiLayoutPreset,
        surface: (u32, u32),
        (chrome, placements): (&[[i32; 4]], &[Placement]),
        settled: bool,
    ) {
        let shape = format!("{preset:?} {}x{}", surface.0, surface.1);
        for p in placements {
            for f in audit::faults(p, settled) {
                self.note(
                    format!("{:?} {:?}", f.kind, f.group),
                    format!("{shape}: {:?} -> {:?}", f.before, f.after),
                );
            }
        }
        let px = (surface.0 as f32 / 320.0).min(surface.1 as f32 / 240.0);
        for s in audit::seams(chrome, px) {
            self.note("Seam".into(), format!("{shape}: {s:?}"));
        }
    }

    fn note(&mut self, kind: String, what: String) {
        let e = self
            .faults
            .entry((self.at.clone(), kind))
            .or_insert((0, what));
        e.0 += 1;
    }

    /// One display frame on `pad`, looked at. The menus carry the screen a
    /// press left in the surface pixels it was built in, so a moving screen is
    /// followed on one shape, and a new shape is built once before it is read.
    fn frame(&mut self, pad: u16) {
        self.w.display_frame(pad, 1);
        let (preset, surface) = (PRESETS[self.turn % 2], SURFACES[self.turn % SURFACES.len()]);
        let (chrome, placements) = self.build(preset, surface);
        let sig = signature(&placements);
        self.still = if sig == self.last { self.still + 1 } else { 0 };
        self.last = sig;
        self.unpressed = if pad == 0 { self.unpressed + 1 } else { 0 };
        if placements.is_empty() {
            return;
        }
        // A menu still draws the screen a press left for a few frames before it
        // slides, and the settled look runs frames of its own: a slide that
        // started under it would be read on a shape it was not built in.
        let settled = if placements.iter().any(|p| p.group == UiGroup::Menu) {
            self.still.min(self.unpressed) >= 4
        } else {
            self.still == 3
        };
        if settled && self.settled_seen.insert(screen_signature(&placements)) {
            self.screens += 1;
            for preset in PRESETS {
                for surface in SURFACES {
                    // The menu hands its last lists on as the draw path runs.
                    let _ = self.build(preset, surface);
                    if placements.iter().any(|p| p.group == UiGroup::Menu) {
                        self.w.display_frame(0, 1);
                    }
                    let (chrome, placements) = self.build(preset, surface);
                    self.check(preset, surface, (&chrome, &placements), true);
                }
            }
            self.turn += 1;
            let _ = self.build(PRESETS[self.turn % 2], SURFACES[self.turn % SURFACES.len()]);
        } else if self.still == 0 {
            self.check(preset, surface, (&chrome, &placements), false);
        }
    }

    fn idle(&mut self, n: usize) {
        for _ in 0..n {
            self.frame(0);
        }
    }

    /// A press, then until the screen stands still (hands bob, so not for
    /// ever).
    fn press(&mut self, b: PadButton) {
        self.frame(b.mask());
        self.frame(b.mask());
        self.idle(6);
        for _ in 0..50 {
            if self.still >= 4 {
                break;
            }
            self.frame(0);
        }
    }

    fn mash(&mut self, n: usize, buttons: &[PadButton]) {
        for _ in 0..n {
            let b = buttons[self.roll(buttons.len())];
            self.press(b);
        }
    }

    fn at(&mut self, what: impl Into<String>) {
        self.at = what.into();
    }

    fn done(self, least: usize) {
        eprintln!("[ran] {} settled screens", self.screens);
        assert!(
            self.screens >= least,
            "only {} screens, want {least}",
            self.screens
        );
        let lines: Vec<String> = self
            .faults
            .iter()
            .map(|((at, kind), (n, what))| format!("{at}: {kind} x{n}, e.g. {what}"))
            .collect();
        assert!(lines.is_empty(), "\n{}", lines.join("\n"));
    }
}

use PadButton::{Circle, Cross, Down, Left, Right, Square, Triangle, Up};

fn wait_for_battle(r: &mut Rig) {
    for _ in 0..900 {
        r.w.display_frame(0, 1);
        if r.world().mode == SceneMode::Battle {
            return;
        }
    }
    panic!("the fight opens");
}

/// The first fight as a new player plays it: Tetsu's instructions followed
/// from his caption to his sign-off, in the real fight.
#[test]
fn the_tutorial_played_right_keeps_its_windows_whole() {
    use legaia_engine_battle::battle_tutorial::TUTORIAL_ARM_FLAG;
    use legaia_engine_battle_menus::battle_flow::BattleFlowState;
    use legaia_scene_formats::encounter_record::RIM_ELM_TRAINING_FORMATION_ID;
    let Some(mut r) = Rig::open("town01") else {
        return;
    };
    let world = r.world();
    world.battle.player_driven = true;
    world.grant_item_id(0x77, 5);
    world.system_flag_set(TUTORIAL_ARM_FLAG);
    world.system_flag_clear(1);
    world.install_man_formation(RIM_ELM_TRAINING_FORMATION_ID);
    assert!(world.on_field_step(), "the scripted formation triggers");
    wait_for_battle(&mut r);
    r.at("caption");
    r.idle(200);
    r.press(Cross);
    let answers: [&[PadButton]; 4] = [
        &[Left, Left, Left, Cross, Left],
        &[Left, Up, Cross, Cross, Left],
        &[Left, Down, Left],
        // The Spirit lesson left AP over, so a confirm ends the arrows.
        &[Left, Left, Right, Up, Down, Up, Cross, Cross, Left],
    ];
    for (lesson, answer) in answers.iter().enumerate() {
        for _ in 0..4000 {
            let b = &r.world().battle;
            if b.flow == BattleFlowState::TurnPrompt && !b.battle_command_pad_held() {
                break;
            }
            r.frame(0);
        }
        let now = r.world().battle.battle_tutorial_lesson().map(|l| l.raw());
        assert_eq!(now, Some(lesson as u8), "lesson {lesson}");
        for (n, &b) in answer.iter().enumerate() {
            r.at(format!("lesson {lesson}, press {n}"));
            for _ in 0..200 {
                if !r.world().battle.battle_command_pad_held() {
                    break;
                }
                r.frame(0);
            }
            r.idle(10);
            r.press(b);
        }
    }
    r.at("the last exchange and the sign-off");
    for _ in 0..4000 {
        if r.world().mode == SceneMode::Field {
            break;
        }
        r.frame(0);
    }
    assert_eq!(r.world().mode, SceneMode::Field, "the fight ends");
    r.done(20);
}

/// The first spar, each lesson's refusals and then its answer.
#[test]
fn the_sparring_tutorial_keeps_its_windows_whole() {
    use legaia_engine_battle::battle_tutorial::TUTORIAL_ARM_FLAG;
    use legaia_scene_formats::encounter_record::RIM_ELM_TRAINING_FORMATION_ID;
    let Some(mut r) = Rig::open("town01") else {
        return;
    };
    let refused: [&[PadButton]; 4] = [&[Right], &[Left, Left], &[Left, Up], &[Left, Down]];
    for lesson in 0..4u8 {
        let mut w = Rig::open("town01").expect("opened once");
        std::mem::swap(&mut r.w, &mut w.w);
        let world = r.world();
        world.battle.player_driven = true;
        world.system_flag_set(TUTORIAL_ARM_FLAG);
        world.system_flag_clear(1);
        world.install_man_formation(RIM_ELM_TRAINING_FORMATION_ID);
        assert!(world.on_field_step(), "the scripted formation triggers");
        wait_for_battle(&mut r);
        r.world()
            .battle
            .tutorial
            .as_mut()
            .expect("the spar runs the tutorial")
            .lesson = lesson;
        r.at(format!("spar lesson {lesson}, open"));
        r.idle(150);
        r.press(Cross);
        r.idle(90);
        for path in refused {
            // Until the round prompt is back, whichever screen the last
            // refusal or acceptance left up.
            for _ in 0..12 {
                use legaia_engine_battle_menus::battle_input::CommandPhase;
                if matches!(
                    r.world().battle.command.as_ref().map(|c| &c.phase),
                    Some(CommandPhase::RoundPrompt { .. })
                ) {
                    break;
                }
                r.press(Circle);
                r.idle(40);
            }
            r.at(format!("spar lesson {lesson}, {path:?}"));
            for &b in path {
                r.press(b);
                r.idle(30);
            }
            r.idle(30);
        }
        if lesson == 3 {
            r.at("spar drill");
            for b in [Circle, Circle, Circle, Left, Left, Right, Down, Down, Down] {
                r.press(b);
                r.idle(30);
            }
        }
    }
    r.done(40);
}

/// A full party's fight on random presses: every ring arm, every window, no
/// MP, no items, sealed arms, a rotted limb, defeated members.
#[test]
fn a_mashed_battle_keeps_its_windows_whole() {
    use legaia_engine_battle_loop::message_banner::BattleMessageBanner;
    let Some(mut r) = Rig::open("map01") else {
        return;
    };
    for run in 0..6 {
        let mut w = Rig::open("map01").expect("opened once");
        std::mem::swap(&mut r.w, &mut w.w);
        r.at(format!("battle run {run}"));
        let world = r.world();
        world.battle.player_driven = true;
        world.toggles.live_gameplay_loop = true;
        world.party.party_count = 3;
        while world.party.roster.members.len() < 3 {
            let m = world.party.roster.members[0].clone();
            world.party.roster.members.push(m);
        }
        for m in world.party.roster.members.iter_mut().take(3) {
            for id in [0x81, 0x82, 0x8B, 0x9E, 0x84, 0x90] {
                legaia_engine_battle::magic_xp::learn_spell_prepend(m, id);
            }
        }
        if run != 1 {
            for id in 0x77..=0x9A {
                world.grant_item_id(id, 9);
            }
        }
        for _ in 0..40 {
            r.w.display_frame(0, 1);
        }
        assert!(r.world().force_battle_here().is_some(), "a fight rolls");
        wait_for_battle(&mut r);
        for (i, a) in r.world().actors.iter_mut().take(3).enumerate() {
            (a.battle.max_hp, a.battle.hp) = (900, [900, 40, 300][i]);
            a.battle.mp = if run == 2 { 0 } else { 400 };
        }
        // Run 3: Item and Ra-Seru sealed, Run refused; run 4: every limb
        // rotted, the magic arm cursed.
        if run == 3 {
            r.world().battle.special_word = 0x300;
            r.world().battle.no_escape = true;
        }
        if run == 4 {
            r.world().actors[0].battle.field_flags |= 0x3F;
        }
        r.idle(120);
        for turn in 0..70 {
            if r.world().mode != SceneMode::Battle {
                break;
            }
            r.mash(
                1,
                &[
                    Left, Left, Left, Up, Up, Right, Right, Down, Cross, Cross, Circle, Triangle,
                ],
            );
            // A banner is an action's: no command window stands under it.
            let idle = r.world().battle.command.is_none()
                && r.world().battle.item_menu.is_none()
                && r.world().battle.spell_menu.is_none()
                && r.world().battle.arts_input.is_none();
            if turn % 10 == 9 && idle {
                let line = [
                    "Meta acquired the power of Gimard.",
                    "Vahn's Gimard magic level went up!",
                ][run % 2];
                r.world().battle.message_banner = Some(BattleMessageBanner::raised(
                    [0x59, 0x65][run % 2],
                    line.into(),
                    60,
                ));
            }
        }
        // The result windows.
        r.at(format!("battle run {run}, end"));
        for a in r.world().actors.iter_mut().skip(3) {
            a.battle.hp = a.battle.hp.min(1);
        }
        for _ in 0..30 {
            r.mash(1, &[Left, Cross]);
        }
    }
    r.done(120);
}

/// The pause menu's screens and the shops', mashed.
#[test]
fn mashed_menus_and_shops_keep_their_windows_whole() {
    let Some(mut r) = Rig::open("town01") else {
        return;
    };
    let seed = |world: &mut World| {
        world.party.party_count = 3;
        for id in 1..=0xFE {
            world.grant_item_id(id, 3);
        }
        world.party.money = 654_321;
        for m in world.party.roster.members.iter_mut().take(3) {
            for id in [0x81, 0x82, 0x8B, 0x9E] {
                legaia_engine_battle::magic_xp::learn_spell_prepend(m, id);
            }
        }
    };
    seed(r.world());
    r.idle(130);
    for row in 0..8 {
        r.at(format!("pause row {row}"));
        for _ in 0..6 {
            r.press(Circle);
        }
        r.press(Triangle);
        r.idle(40);
        for _ in 0..row {
            r.press(Down);
        }
        r.press(Cross);
        r.idle(20);
        r.mash(
            40,
            &[
                Up, Down, Down, Left, Right, Cross, Cross, Cross, Circle, Triangle, Square,
            ],
        );
    }
    for (scene, shops) in [("bylon", 2), ("town01", 1), ("town0c", 3), ("retona", 3)] {
        for shop in 0..shops {
            let Some(mut w) = Rig::open(scene) else {
                return;
            };
            std::mem::swap(&mut r.w, &mut w.w);
            seed(r.world());
            r.at(format!("{scene} shop {shop}"));
            r.idle(30);
            if !r.world().debug_arm_scene_shop(shop) {
                continue;
            }
            r.idle(90);
            r.mash(
                60,
                &[Down, Down, Up, Left, Right, Cross, Cross, Cross, Circle],
            );
        }
    }
    r.done(120);
}

/// The minigames and their notices, opened by their keys.
#[test]
fn the_minigames_keep_their_windows_whole() {
    let Some(mut r) = Rig::open("town01") else {
        return;
    };
    for (key, name) in [
        ("Ctrl+KeyK", "dance"),
        ("Ctrl+KeyU", "dance how-to"),
        ("Ctrl+KeyL", "fishing"),
        ("Ctrl+KeyO", "slots"),
        ("Ctrl+KeyM", "Muscle Dome"),
        ("Ctrl+KeyB", "Baka Fighter"),
        ("Ctrl+KeyP", "prizes"),
    ] {
        let mut w = Rig::open("town01").expect("opened once");
        std::mem::swap(&mut r.w, &mut w.w);
        r.at(name);
        r.world().party.money = 99_999;
        for _ in 0..30 {
            r.w.display_frame(0, 1);
        }
        r.w.press_key(key);
        r.idle(120);
        r.mash(
            70,
            &[
                Cross, Cross, Square, Triangle, Circle, Up, Down, Left, Right,
            ],
        );
    }
    r.done(1);
}

/// The field's own windows: talk, choices, the naming prompt, notices.
#[test]
fn field_windows_stay_whole() {
    let Some(mut r) = Rig::open("town01") else {
        return;
    };
    r.at("naming");
    r.idle(60);
    r.world().open_name_entry(0);
    r.idle(30);
    r.mash(25, &[Down, Right, Cross, Left, Up]);
    for scene in ["town01", "town0c", "bylon", "retona", "koin1", "map01"] {
        let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
            return;
        };
        let Ok(w) = HeadlessPlayWindow::open(std::path::Path::new(&disc), scene) else {
            continue;
        };
        r.w = w;
        r.at(format!("{scene} on foot"));
        r.idle(60);
        r.world().raise_incense_notice();
        r.idle(40);
        for _ in 0..25 {
            let b = [Up, Down, Left, Right][r.roll(4)];
            for _ in 0..12 {
                r.frame(b.mask());
            }
            r.mash(3, &[Cross, Cross, Down]);
        }
    }
    r.done(20);
}

/// The checker sees the tear a player reported: the drill prompt's draws
/// placed without its name.
#[test]
fn a_torn_window_is_seen() {
    use legaia_engine_ui::ui_layout::{LayoutFrame, apply};
    use legaia_engine_ui::{SaveMenuAtlasRects, battle_tutorial_chrome_draws_for};
    let rects = SaveMenuAtlasRects {
        panel_tl: (160, 0, 4, 4),
        panel_tr: (188, 0, 4, 4),
        panel_bl: (160, 28, 4, 4),
        panel_br: (188, 28, 4, 4),
        panel_top: (164, 0, 24, 4),
        panel_bot: (164, 28, 24, 4),
        panel_left: (160, 4, 4, 21),
        panel_right: (188, 4, 4, 21),
        panel_interior: (128, 0, 32, 29),
        ..Default::default()
    };
    let frame = LayoutFrame::new(1920, 1080, 1920);
    let mut chrome =
        battle_tutorial_chrome_draws_for(&rects, (16, 14, 262, 10), false, frame.origin, 4);
    let ((), placed) = audit::record(|| {
        apply(
            UiLayoutPreset::WideLarge,
            UiGroup::Battle,
            &frame,
            &mut [&mut chrome],
        )
    });
    let torn = audit::faults(&placed[0], true);
    assert!(torn.iter().any(|f| f.kind == FaultKind::Torn), "{torn:?}");
}
