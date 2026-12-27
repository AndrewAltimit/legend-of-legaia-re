//! The run rules both play hosts run: the New Game rules screen between the
//! title's NEW GAME and the opening, the run's start (story or Boss Rush),
//! the Boss Rush's stage entries and intermission, and the ironman save
//! rules over the card ports.
//!
//! One owner, as [`crate::title_continue`] is for Continue: the screen sits
//! on the world ([`open_run_rules_screen`]), so the shared screen layers
//! draw it on both hosts (`legaia_engine_screens::run_rules`); each host
//! feeds it the frame's pad edge ([`step_run_rules_screen`]). On *Start* the
//! host calls [`start_run_on`], which stages the rules on the world and
//! starts the story ([`crate::session::start_new_game_on`]) or a Boss Rush,
//! entering scenes through the host's own [`NewGameHost`]. A Boss Rush is
//! then driven by [`boss_rush_step_on`] each frame.
//!
//! The screen opens on the host's starting values
//! (`World::start_values`: the options rows, the launch flags) with the
//! cursor on *Start*. At their defaults those are the retail rules, so a
//! single confirm is the original New Game.

use legaia_engine_core::world::run_rules::{RulesSetupSeat, StagedRun};
use legaia_engine_core::world::run_rules_boss_rush::BossRushDue;
use legaia_engine_run_rules::rules::{RunMode, RunRules};
use legaia_engine_run_rules::save::RunSave;
/// What a tap on the rules screen lands on (a host resolves it with
/// `legaia_engine_screens::run_rules::setup_tap`).
pub use legaia_engine_run_rules::setup::SetupTap;
use legaia_engine_run_rules::setup::{NgSource, RulesSetup, SetupInput, SetupOutcome};
/// The settings a run shares with a host's rows.
pub use legaia_engine_run_rules::values::{RunSetting, RunValues};
use legaia_engine_save_state::WorldSaveState;

use legaia_engine_audio::AudioSink;

use crate::session::{BootSession, NewGameHost, start_new_game_on};
use crate::title_continue::{CARD_PORTS, CardPorts};

const PAD_START: u16 = 0x0008;
const PAD_UP: u16 = 0x0010;
const PAD_RIGHT: u16 = 0x0020;
const PAD_DOWN: u16 = 0x0040;
const PAD_LEFT: u16 = 0x0080;
const PAD_CIRCLE: u16 = 0x2000;
const PAD_CROSS: u16 = 0x4000;
const PAD_L1: u16 = 0x0400;
const PAD_R1: u16 = 0x0800;
const PAD_SQUARE: u16 = 0x8000;

/// The setup screen's input off a pad edge word (retail bit layout:
/// D-pad `0x10..0x80`, Cross confirms, Circle backs out, Start begins,
/// L1 / R1 switch tabs, Square resets the tab).
pub fn setup_input(edge: u16) -> SetupInput {
    SetupInput {
        up: edge & PAD_UP != 0,
        down: edge & PAD_DOWN != 0,
        left: edge & PAD_LEFT != 0,
        right: edge & PAD_RIGHT != 0,
        confirm: edge & PAD_CROSS != 0,
        cancel: edge & PAD_CIRCLE != 0,
        start: edge & PAD_START != 0,
        tab_prev: edge & PAD_L1 != 0,
        tab_next: edge & PAD_R1 != 0,
        reset: edge & PAD_SQUARE != 0,
    }
}

/// The run block a save carries, decoded (`None` for a save without one).
pub fn save_run_rules(sf: &legaia_save::SaveFile) -> Option<RunSave> {
    sf.ext_v2.run_rules.as_deref().and_then(RunSave::decode)
}

/// What one [`step_run_rules_screen`] did.
#[derive(Debug, Clone)]
pub enum RunRulesStep {
    /// Still up (or not open at all).
    Running,
    /// Backed out: the host puts the title back.
    Cancelled,
    /// Start the run: the host calls [`start_run_on`] with these.
    Start {
        rules: RunRules,
        source: Option<Box<legaia_save::SaveFile>>,
    },
}

/// Open the New Game rules screen on `world` over the saves on `ports`
/// (every readable save is a New Game+ source), with `entropy` seeding the
/// seed rolls. The screen lives on the world
/// ([`legaia_engine_core::world::run_rules::RunRulesState::setup`]), so the
/// shared screen layers draw it on both hosts.
pub fn open_run_rules_screen(
    world: &mut legaia_engine_core::world::World,
    ports: CardPorts<'_>,
    entropy: u64,
) {
    let mut found = Vec::new();
    let mut sources = Vec::new();
    // The Boss Rush record shown is the best any save holds (or the session).
    let mut record = world.run_rules.record.clone();
    for (port, card) in ports.iter().enumerate().take(CARD_PORTS) {
        let Some(card) = card else { continue };
        for n in 0..legaia_engine_menus::save_screen::SLOT_GRID_CELLS as usize {
            let Some((sf, resume)) = card.save_numbered(n) else {
                continue;
            };
            let run = save_run_rules(&sf);
            if let Some(r) = run.as_ref() {
                merge_record(&mut record, &r.record);
            }
            found.push(ng_source(port, n, &sf, &resume, run.as_ref()));
            sources.push(sf);
        }
    }
    world.run_rules.run_entropy = entropy;
    let mut setup = RulesSetup::new(found, entropy).with_rules(world.start_values().start_rules());
    setup.boss_rush_stages = boss_rush_preview(world);
    setup.boss_rush_record = record;
    world.run_rules.setup = Some(Box::new(RulesSetupSeat {
        setup,
        sources,
        hint_held: None,
    }));
}

/// One save as the rules screen lists it: where it is and who leads it,
/// where it was written and its play time (the launcher's and the Continue
/// screen's summary), and the New Game+ cycle it is on.
fn ng_source(
    port: usize,
    n: usize,
    sf: &legaia_save::SaveFile,
    resume: &legaia_save::SaveResume,
    run: Option<&RunSave>,
) -> NgSource {
    let lead = sf
        .leader_summary()
        .map_or_else(String::new, |l| format!("{} Lv {}", l.name, l.level));
    let place = if resume.location.is_empty() {
        resume.scene.clone()
    } else {
        resume.location.clone()
    };
    let t = sf.ext_v2.play_time_seconds;
    let time = if t == 0 {
        String::new()
    } else {
        format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
    };
    let detail = [place, time]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("  ");
    NgSource {
        label: format!("Card {} #{}", port + 1, n + 1),
        lead,
        detail,
        cycle: run.map_or(0, |r| r.rules.ng_plus_cycle()),
    }
}

/// Fold `other` into `best`: the most runs, clears and stages, the fastest
/// clear.
fn merge_record(
    best: &mut legaia_engine_run_rules::boss_rush::BossRushRecord,
    other: &legaia_engine_run_rules::boss_rush::BossRushRecord,
) {
    best.runs = best.runs.max(other.runs);
    best.clears = best.clears.max(other.clears);
    best.best_stages = best.best_stages.max(other.best_stages);
    best.best_clear_frames = match (best.best_clear_frames, other.best_clear_frames) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
}

/// The stages a Boss Rush started now would fight, `(name, level)`: the
/// retail stages, then the active pack's bosses in their order.
fn boss_rush_preview(world: &legaia_engine_core::world::World) -> Vec<(String, u8)> {
    legaia_engine_run_rules::boss_rush::RETAIL_STAGES
        .iter()
        .map(|s| (s.name.to_string(), s.level))
        .chain(boss_rush_pack_stages(world))
        .collect()
}

/// Tell the open rules screen whether `gate` lets a confirm through: the key
/// hint shows once it does, and someone mashing is told what it waits for. A
/// host calls it every frame the screen is up.
pub fn show_gate_on_run_rules(
    world: &mut legaia_engine_core::world::World,
    gate: &crate::screen_gate::ScreenGate,
) {
    if let Some(seat) = world.run_rules.setup.as_mut() {
        seat.hint_held = match (gate.is_open(), gate.is_mashed()) {
            (true, _) => None,
            (false, false) => Some(""),
            (false, true) => Some("Let go of the buttons to go on"),
        };
    }
}

/// What a host's row says about `setting` while a run is in play: that the
/// value is the run's, that a change leaves its difficulty preset, and what
/// else moves the same thing (New Game+, the difficulty's AP gain, an
/// expansion pack's own rates). `None` outside a run, where the row is the
/// next New Game's starting value.
pub fn run_setting_note(
    world: &legaia_engine_core::world::World,
    setting: RunSetting,
) -> Option<String> {
    use legaia_engine_run_rules::rules::{Difficulty, permille_label};
    if !world.run_in_play() {
        return None;
    }
    let rules = &world.run_rules.rules;
    let mut out = match rules.difficulty {
        d if setting.is_difficulty() && d != Difficulty::Custom => {
            format!("This run is on {}; a change makes it Custom.", d.label())
        }
        _ => "This run's own value.".to_string(),
    };
    let pack = &world.expansion.progression;
    let extra = match setting {
        RunSetting::EnemyStats if rules.ng_plus.is_some() => {
            Some("New Game+ adds to it.".to_string())
        }
        RunSetting::SpiritAp | RunSetting::DamageAp if rules.knobs().ap_gain_permille != 1000 => {
            Some(format!(
                "The AP gain rule, {}, applies to it.",
                permille_label(rules.knobs().ap_gain_permille)
            ))
        }
        RunSetting::Exp if pack.xp_permille != 1000 => Some(format!(
            "The expansion pays {} on top.",
            permille_label(pack.xp_permille.min(u32::from(u16::MAX)) as u16)
        )),
        RunSetting::Gold if pack.gold_permille != 1000 => Some(format!(
            "The expansion pays {} on top.",
            permille_label(pack.gold_permille.min(u32::from(u16::MAX)) as u16)
        )),
        _ => None,
    };
    if let Some(extra) = extra {
        out.push(' ');
        out.push_str(&extra);
    }
    Some(out)
}

/// Whether the New Game rules screen is up.
pub fn run_rules_screen_open(world: &legaia_engine_core::world::World) -> bool {
    world.run_rules.setup.is_some()
}

/// Step the rules screen one frame on `edge`, the frame's just-pressed pad
/// bits, and `held`, the ones down (a held direction repeats). A finished screen (started or backed out) is closed.
pub fn step_run_rules_screen(
    world: &mut legaia_engine_core::world::World,
    edge: u16,
    held: u16,
) -> RunRulesStep {
    let Some(seat) = world.run_rules.setup.as_mut() else {
        return RunRulesStep::Running;
    };
    let step = match seat.setup.step_held(setup_input(edge), setup_input(held)) {
        SetupOutcome::Open => return RunRulesStep::Running,
        SetupOutcome::Cancelled => RunRulesStep::Cancelled,
        SetupOutcome::Start { rules, ng_source } => RunRulesStep::Start {
            rules,
            source: ng_source
                .and_then(|i| seat.sources.get(i).cloned())
                .map(Box::new),
        },
    };
    world.run_rules.setup = None;
    step
}

/// A tap on the open rules screen ([`SetupTap`], resolved from the screen's
/// layout by the host), as [`step_run_rules_screen`] would act on a press.
pub fn tap_run_rules_screen(
    world: &mut legaia_engine_core::world::World,
    tap: SetupTap,
) -> RunRulesStep {
    let Some(seat) = world.run_rules.setup.as_mut() else {
        return RunRulesStep::Running;
    };
    let step = match seat.setup.tap(tap) {
        SetupOutcome::Open => return RunRulesStep::Running,
        SetupOutcome::Cancelled => RunRulesStep::Cancelled,
        SetupOutcome::Start { rules, ng_source } => RunRulesStep::Start {
            rules,
            source: ng_source
                .and_then(|i| seat.sources.get(i).cloned())
                .map(Box::new),
        },
    };
    world.run_rules.setup = None;
    step
}

/// Type a randomizer seed into the open rules screen (a host with a
/// keyboard or a text box).
pub fn set_run_rules_seed(world: &mut legaia_engine_core::world::World, seed: &str) {
    if let Some(seat) = world.run_rules.setup.as_mut() {
        seat.setup.set_seed(seed);
    }
}

/// Whether the rules screen's seed editor is up: a host routes typed
/// characters to it ([`seed_editor_key`]) instead of its pad bindings.
pub fn seed_editor_open(world: &legaia_engine_core::world::World) -> bool {
    world
        .run_rules
        .setup
        .as_ref()
        .is_some_and(|s| s.setup.seed_editor.is_some())
}

/// A key a host typed into the open seed editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeedKey {
    /// A character to append.
    Char(char),
    /// Erase the last character.
    Backspace,
    /// Take the seed.
    Accept,
    /// Drop the edit.
    Cancel,
}

/// Apply `key` to the open seed editor; nothing when none is up.
pub fn seed_editor_key(world: &mut legaia_engine_core::world::World, key: SeedKey) {
    let Some(seat) = world.run_rules.setup.as_mut() else {
        return;
    };
    let s = &mut seat.setup;
    match key {
        SeedKey::Char(c) => s.seed_editor_type(c),
        SeedKey::Backspace => s.seed_editor_backspace(),
        SeedKey::Accept => s.close_seed_editor(true),
        SeedKey::Cancel => s.close_seed_editor(false),
    }
}

/// Replace the open seed editor's text whole (the page's text box).
pub fn seed_editor_set_text(world: &mut legaia_engine_core::world::World, text: &str) {
    if let Some(seat) = world.run_rules.setup.as_mut() {
        seat.setup.seed_editor_set_text(text);
    }
}

impl<S: AudioSink> BootSession<S> {
    /// Stage `rules` (and, for New Game+, the carry off `source`) for the
    /// next New Game. Rules that are what a New Game would start with anyway
    /// (`World::start_values`) stage nothing without a source.
    ///
    /// The carry is lifted by loading the source into the world first
    /// (the ordinary [`WorldSaveState::load_full`]), so it carries exactly
    /// what a Continue of that save would have; the New Game then resets
    /// the world and folds the kept parts back in.
    pub fn stage_run_rules(&mut self, rules: RunRules, source: Option<legaia_save::SaveFile>) {
        let world = &mut self.host.world;
        if source.is_none() && rules == world.start_values().start_rules() {
            world.stage_run(None);
            return;
        }
        let carry = source.filter(|_| rules.ng_plus.is_some()).map(|sf| {
            world.load_full(sf);
            world.ng_plus_snapshot()
        });
        world.stage_run(Some(StagedRun { rules, carry }));
    }
}

/// Start the run the rules screen confirmed, on any host: stage it, then the
/// story's New Game ([`start_new_game_on`]) or a Boss Rush (the slate, the
/// Boss Rush party, the first stage's scene and fight). Returns the scene
/// entered.
pub fn start_run_on<H: NewGameHost>(
    host: &mut H,
    rules: RunRules,
    source: Option<legaia_save::SaveFile>,
) -> Option<&'static str> {
    host.new_game_session()?.stage_run_rules(rules, source);
    start_staged_run_on(host)
}

/// Whether the run staged on `world` is a Boss Rush.
pub fn boss_rush_staged(world: &legaia_engine_core::world::World) -> bool {
    world
        .run_rules
        .staged
        .as_ref()
        .is_some_and(|s| s.rules.mode == RunMode::BossRush)
}

/// Start the run staged on the host's world (its rules screen's Start, see
/// [`BootSession::stage_run_rules`]): a Boss Rush when its rules say so,
/// else the story's New Game ([`start_new_game_on`]) - which, with nothing
/// staged, is exactly the retail New Game.
pub fn start_staged_run_on<H: NewGameHost>(host: &mut H) -> Option<&'static str> {
    if !boss_rush_staged(&host.new_game_session()?.host.world) {
        return start_new_game_on(host);
    }
    let session = host.new_game_session()?;
    session.begin_new_game_slate();
    let pack = boss_rush_pack_stages(&session.host.world);
    session.host.world.begin_boss_rush(&pack);
    match boss_rush_step_on(host) {
        BossRushHostStep::Entered(scene) => Some(scene),
        _ => None,
    }
}

/// The active pack's bosses a Boss Rush appends, easiest first: each at the
/// level its quest chain first admits it at plus two
/// (`legaia_engine_expansion::quest::boss_chain_levels`), and a boss no quest
/// names at the strongest retail stage's level plus five per such boss.
fn boss_rush_pack_stages(world: &legaia_engine_core::world::World) -> Vec<(String, u8)> {
    let Some(c) = world.expansion.battle.compiled.as_ref() else {
        return Vec::new();
    };
    let chain = world
        .expansion
        .pack
        .as_ref()
        .map(|p| legaia_engine_expansion::quest::boss_chain_levels(&p.quests))
        .unwrap_or_default();
    pack_stage_levels(c.bosses.keys(), &chain)
}

/// [`boss_rush_pack_stages`]'s ordering over plain data.
fn pack_stage_levels<'a>(
    bosses: impl Iterator<Item = &'a String>,
    chain: &std::collections::BTreeMap<String, u8>,
) -> Vec<(String, u8)> {
    let base = legaia_engine_run_rules::boss_rush::RETAIL_STAGES
        .last()
        .map_or(30, |s| s.level);
    let mut unpaced = 0u8;
    let mut out: Vec<(String, u8)> = bosses
        .map(|k| {
            let level = match chain.get(k) {
                Some(&l) if l > 0 => l.saturating_add(2),
                _ => {
                    unpaced = unpaced.saturating_add(1);
                    base.saturating_add(5u8.saturating_mul(unpaced))
                }
            };
            (k.clone(), level.min(99))
        })
        .collect();
    out.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    out
}

#[cfg(test)]
mod input_tests {
    /// The options' values are what the rules screen opens on, and a row
    /// left alone starts the run with them once.
    #[test]
    fn the_rules_screen_opens_on_the_options_values() {
        let mut w = legaia_engine_core::world::World::new();
        w.toggles.gold_rate_permille = 3000;
        w.toggles.enemy_stat_permille = 1250;
        super::open_run_rules_screen(&mut w, [None, None], 7);
        let rules = w.run_rules.setup.as_ref().unwrap().setup.rules.clone();
        let v = rules.values();
        assert_eq!((v.gold_permille, v.enemy_stat_permille), (3000, 1250));
        assert_eq!(v.exp_permille, 1000);
    }

    #[test]
    fn the_shoulders_switch_the_rules_tabs() {
        let i = super::setup_input(0x0400 | 0x4000);
        assert!(i.tab_prev && i.confirm && !i.tab_next);
        assert!(super::setup_input(0x0800).tab_next);
        assert!(super::setup_input(0x8000).reset);
    }

    #[test]
    fn the_best_boss_rush_record_wins() {
        use legaia_engine_run_rules::boss_rush::BossRushRecord;
        let mut a = BossRushRecord {
            runs: 3,
            clears: 1,
            best_stages: 8,
            best_clear_frames: Some(9000),
        };
        let b = BossRushRecord {
            runs: 5,
            clears: 0,
            best_stages: 4,
            best_clear_frames: Some(7000),
        };
        super::merge_record(&mut a, &b);
        assert_eq!((a.runs, a.clears, a.best_stages), (5, 1, 8));
        assert_eq!(a.best_clear_frames, Some(7000));
    }
}

#[cfg(test)]
mod pack_stage_tests {
    use super::pack_stage_levels;

    #[test]
    fn pack_bosses_run_in_their_quest_chain_order() {
        let chain = [("warden".to_string(), 50), ("throne".to_string(), 88)]
            .into_iter()
            .collect();
        let bosses = ["throne", "loose", "warden"].map(String::from);
        let stages = pack_stage_levels(bosses.iter(), &chain);
        let base = legaia_engine_run_rules::boss_rush::RETAIL_STAGES
            .last()
            .unwrap()
            .level;
        assert_eq!(
            stages,
            vec![
                ("loose".to_string(), base + 5),
                ("warden".to_string(), 52),
                ("throne".to_string(), 90),
            ]
        );
    }
}

/// What [`boss_rush_step_on`] did this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BossRushHostStep {
    /// Nothing due (no Boss Rush, or a fight or the intermission is on).
    Idle,
    /// A stage's scene was entered and its fight armed: the host rebuilds
    /// what it draws, as after a New Game's opening.
    Entered(&'static str),
    /// A stage was armed where the party stands.
    Armed,
    /// The stage would not start; the run is over.
    Failed,
}

/// Drive a Boss Rush one frame on any host: tick its clock, and when it
/// waits on the next stage enter that stage's scene through the host and arm
/// its fight.
pub fn boss_rush_step_on<H: NewGameHost>(host: &mut H) -> BossRushHostStep {
    let Some(session) = host.new_game_session() else {
        return BossRushHostStep::Idle;
    };
    let world = &mut session.host.world;
    world.boss_rush_tick();
    let Some(due) = world.boss_rush_due() else {
        return BossRushHostStep::Idle;
    };
    let entered = match due {
        BossRushDue::EnterScene(scene) => {
            if let Err(e) = host.enter_opening_scene(scene) {
                log::error!("boss rush: could not enter '{scene}': {e}");
            }
            Some(scene)
        }
        BossRushDue::Arm => None,
    };
    let Some(session) = host.new_game_session() else {
        return BossRushHostStep::Failed;
    };
    if !session.host.world.boss_rush_arm_stage() {
        return BossRushHostStep::Failed;
    }
    entered.map_or(BossRushHostStep::Armed, BossRushHostStep::Entered)
}

/// The intermission or result screen's input: Up / Down move, Cross acts.
/// Returns `true` when the result screen was dismissed (the host returns to
/// the title; the run is dropped).
pub fn boss_rush_screen_input(world: &mut legaia_engine_core::world::World, edge: u16) -> bool {
    if world.boss_rush_result().is_some() {
        if edge & PAD_CROSS != 0 {
            world.end_boss_rush();
            return true;
        }
        return false;
    }
    if world.run_rules.intermission.is_none() {
        return false;
    }
    if edge & PAD_UP != 0 {
        world.boss_rush_intermission_move(-1);
    } else if edge & PAD_DOWN != 0 {
        world.boss_rush_intermission_move(1);
    } else if edge & PAD_CROSS != 0 {
        world.boss_rush_intermission_confirm();
    }
    false
}

/// Whether the Boss Rush screen owns the frame (the host draws it and feeds
/// it the pad instead of the field).
pub fn boss_rush_screen_up(world: &legaia_engine_core::world::World) -> bool {
    world.run_rules.intermission.is_some() || world.boss_rush_result().is_some()
}
