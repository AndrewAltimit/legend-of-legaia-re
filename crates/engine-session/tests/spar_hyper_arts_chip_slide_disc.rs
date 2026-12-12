//! Disc-gated: in the sparring fight's Hyper Arts lesson the arts entry's
//! direction chips slide in on their own while the lesson's prompt box is up.
//!
//! Opening the entry raises flow state `80`, whose lesson-3 hook queues the
//! `[High] [Low] [High]` instruction (style `0`, self-dismissing) on the same
//! pass the chips spawn on seat A. Retail's glide stepper `FUN_801D9BBC` runs
//! at `0x801D0B2C`, ahead of every hold `FUN_801D0748` takes - the stepper's
//! own return (`0x801D0B38..0x801D0BA4`) and the hook's `ctx[+0x6B0]`
//! (`0x801D0BDC`) both exit after it - so the chips land on their
//! `CHIP_SLIDE_FRAMES` glide however long a box keeps the flow parked. The
//! port's box queue parks the battle tick ahead of the entry's own step, and
//! the chips sat partway until a press dismissed the box.
//!
//! The same run holds the other half: no 967 prompt holds the battle or
//! needs a press. The lesson's dark key-2 explainer on the attack-mode prompt
//! (`ATTACK_MODE_FORCED_EXPLAIN`, style `3`) stands with no input, the run
//! never presses a prompt box, and the drill instruction stands over the
//! seated chips.
//!
//! Every input is a pad press through the session tick both play hosts run.
//! Skip-passes without `LEGAIA_DISC_BIN` / `extracted/`.

use std::path::PathBuf;

use legaia_engine_battle::arts_command_input::CHIP_SLIDE_FRAMES;
use legaia_engine_battle::battle_tutorial::{TUTORIAL_ARM_FLAG, TutorialLesson};
use legaia_engine_battle_menus::battle_flow::BattleFlowState;
use legaia_engine_battle_menus::battle_input::CommandPhase;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_session::native::NativeSession;
use legaia_engine_session::session::{BootConfig, FieldLiveOpts};
use legaia_engine_system::input::PadButton;
use legaia_scene_formats::encounter_record::RIM_ELM_TRAINING_FORMATION_ID;

fn extracted_dir() -> Option<PathBuf> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return None;
    }
    for c in ["extracted", "../extracted", "../../extracted"] {
        let d = PathBuf::from(c);
        if d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists() {
            return Some(d);
        }
    }
    eprintln!("[skip] extracted/ missing");
    None
}

/// The town01 spar, entered through the disc's one-shot arm and seated on
/// the Hyper Arts lesson.
fn open_spar_on_hyper_arts() -> Option<NativeSession> {
    let extracted = extracted_dir()?;
    let cfg = BootConfig {
        scene: "town01".to_string(),
        enable_audio: false,
    };
    let mut session = NativeSession::open(&extracted, &cfg).expect("open boot session");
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
    let tut = session
        .host
        .world
        .battle
        .tutorial
        .as_mut()
        .expect("the spar runs the tutorial");
    tut.lesson = TutorialLesson::HyperArts.raw();
    Some(session)
}

fn idle(session: &mut NativeSession) {
    session.host.world.set_pad(0);
    session.tick().expect("tick");
}

/// One press frame, then release frames until the press has been taken.
fn tap(session: &mut NativeSession, button: PadButton) {
    while session.host.world.battle.battle_command_pad_held() {
        idle(session);
    }
    session.host.world.set_pad(button.mask());
    session.tick().expect("tick");
    idle(session);
}

fn phase(session: &NativeSession) -> Option<CommandPhase> {
    session
        .host
        .world
        .battle
        .command
        .as_ref()
        .map(|c| c.phase.clone())
}

fn waiting_box_up(session: &NativeSession) -> bool {
    session.host.world.battle.tutorial_standing_wait.is_some()
}

fn prompt_text(session: &NativeSession) -> Option<String> {
    session
        .host
        .world
        .battle
        .tutorial_standing
        .as_ref()
        .map(|b| b.text.clone())
}

#[test]
fn hyper_arts_chips_slide_in_under_the_lessons_prompt_with_no_input() {
    let Some(mut s) = open_spar_on_hyper_arts() else {
        return;
    };

    // Page to the attack-mode prompt by direction only - Left takes `Begin`,
    // then `Attack` - never pressing anything at a prompt box: a 967 prompt
    // holds nothing (`s5_tetsu_battle` takes `Begin` on one Left with the
    // lesson's pair standing). The sparring caption is the one queued box,
    // and any press dismisses it.
    let mut held_waiting_box = false;
    let mut on_prompt = false;
    for _ in 0..4000 {
        if s.host.world.battle.flow == BattleFlowState::AttackModePrompt
            && waiting_box_up(&s)
            && !held_waiting_box
        {
            // The dark "waiting" explainer is the key-2 text actor; it never
            // times out and needs no press: ten seconds of no input leave it
            // standing over a prompt that still reads the pad.
            for _ in 0..600 {
                idle(&mut s);
            }
            assert!(
                waiting_box_up(&s),
                "the lesson's key-2 prompt left with no input"
            );
            assert!(!s.host.world.battle.battle_tutorial_box_up());
            held_waiting_box = true;
        }
        if s.host.world.battle.battle_tutorial_box_up() {
            tap(&mut s, PadButton::Circle);
            continue;
        }
        match phase(&s) {
            Some(CommandPhase::AttackMode { .. }) if held_waiting_box => {
                on_prompt = true;
                break;
            }
            Some(CommandPhase::AttackMode { .. }) => idle(&mut s),
            Some(CommandPhase::RoundPrompt { .. }) | Some(CommandPhase::Menu { .. }) => {
                tap(&mut s, PadButton::Left)
            }
            Some(other) => panic!("unexpected phase on the way to the prompt: {other:?}"),
            None => idle(&mut s),
        }
    }
    assert!(on_prompt, "the attack-mode prompt never came up");
    assert!(
        held_waiting_box,
        "the Hyper Arts lesson raised no key-2 prompt on the attack-mode prompt"
    );

    // `Command` (the prompt's Right arm) opens the directional entry.
    while s.host.world.battle.battle_command_pad_held() {
        idle(&mut s);
    }
    s.host.world.set_pad(PadButton::Right.mask());
    s.tick().expect("tick");
    let mut opened = false;
    for _ in 0..120 {
        if s.host.world.battle.arts_input.is_some() {
            opened = true;
            break;
        }
        idle(&mut s);
    }
    assert!(opened, "Command never opened the arts entry");
    assert_eq!(s.host.world.battle.flow, BattleFlowState::ArtsCommandEntry);

    // From here, no input at all. The lesson's instruction comes up over
    // the entry, and the chips land within their glide.
    let mut trace = Vec::new();
    let mut landed_at = None;
    for frame in 0..(4 * u32::from(CHIP_SLIDE_FRAMES)) {
        let w = &s.host.world;
        let slide = w.battle.arts_input.as_ref().and_then(|a| a.chip_slide);
        trace.push((frame, slide, prompt_text(&s)));
        if slide.is_none() {
            landed_at = Some(frame);
            break;
        }
        idle(&mut s);
    }
    let landed_at = landed_at.unwrap_or_else(|| {
        panic!("the chips stalled under the lesson's prompt with no input: {trace:?}")
    });
    assert!(
        landed_at <= u32::from(CHIP_SLIDE_FRAMES),
        "the chips took {landed_at} frames to land (glide is {CHIP_SLIDE_FRAMES}): {trace:?}"
    );
    // The instruction stands over the seated chips, still with no input.
    for _ in 0..120 {
        idle(&mut s);
    }
    let script = &s.host.world.battle.tutorial_script;
    assert_eq!(
        prompt_text(&s).as_deref(),
        script.text(legaia_engine_battle::battle_tutorial::msg::ENTER_HIGH_LOW_HIGH),
        "the drill instruction stands over the entry"
    );
    assert_eq!(s.host.world.battle.flow, BattleFlowState::ArtsCommandEntry);
}
