//! Disc-gated: the field stays on screen until a battle transition draws.
//!
//! A transition's style opens on a pass that emits no geometry, and the
//! scatter holds that pass for three clock units. Retail's display keeps the
//! field's picture under it: a film of a walked `map03` encounter, one
//! screenshot a vsync, goes from the still field to the first moving shards
//! with no dark frame between. The emitter's opaque black backdrop alone was
//! such a frame, a blink ahead of the fight, on the smooth path the default
//! mode draws and on `--retail`'s game frames alike.
//!
//! `garmel`'s `P2[11]` stages Songi's fight, whose transition is the scatter;
//! the forced fight on `map01` opens with the tile shatter.
//!
//! Skip-passes without `LEGAIA_DISC_BIN` or an extracted tree.

use legaia_engine_session::battle_intro::{BattleIntroStep, step_battle_intro};
use legaia_engine_session::native::NativeSession;
use legaia_engine_session::session::{BootConfig, FieldLiveOpts};
use legaia_engine_system::input::PadButton;
use legaia_render_kernels::battle_intro::BattleIntro;
use legaia_render_kernels::battle_intro_styles::IntroStyle;
use std::path::PathBuf;

/// Tick `scene` into its fight and count the frames its transition draws,
/// failing on one that shows the backdrop with nothing over it before then.
/// `retail` runs `--retail`'s game frames in place of the smooth path.
fn open_the_fight(
    scene: &str,
    record: Option<(usize, usize)>,
    retail: bool,
) -> Option<(IntroStyle, usize)> {
    let extracted = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../extracted");
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() || !extracted.join("PROT.DAT").exists() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ missing");
        return None;
    }
    let cfg = BootConfig {
        scene: scene.to_string(),
        enable_audio: false,
    };
    let mut session = NativeSession::open(&extracted, &cfg).expect("open boot session");
    let opts = FieldLiveOpts {
        live_loop: true,
        player_battle: true,
        ..Default::default()
    };
    session
        .enter_field_live(scene, &opts)
        .expect("enter field live");
    if retail {
        session.host.world.toggles.pin_retail();
    } else {
        session.host.world.toggles.smooth_actors = true;
    }
    match record {
        Some((p, r)) => assert!(session.play_scene_record(p, r), "{scene} P{p}[{r}]"),
        None => assert!(session.host.world.force_battle_here().is_some(), "{scene}"),
    }
    let mut slot: Option<BattleIntro> = None;
    let (mut drawn, mut style) = (0, None);
    for tick in 0..4800 {
        let press = if tick % 24 < 2 {
            PadButton::Cross.mask()
        } else {
            0
        };
        session.host.world.set_pad(press);
        session.tick().expect("tick");
        match step_battle_intro(&session.host, &mut slot, false, 16.0 / 9.0) {
            BattleIntroStep::Frame { prims, elapsed, .. } => {
                assert!(
                    drawn > 0 || prims.len() != 1,
                    "{scene}: the frame at clock {elapsed} is the bare backdrop"
                );
                // The field under it draws from its own page, not the capture.
                let held = slot.as_ref().is_some_and(BattleIntro::field_held);
                assert_eq!(held, prims.is_empty(), "{scene}: clock {elapsed}");
                drawn += usize::from(!prims.is_empty());
                style = slot.as_ref().map(BattleIntro::style);
            }
            BattleIntroStep::Idle { dropped: true } => break,
            _ => {}
        }
    }
    Some((style.expect("a transition ran"), drawn))
}

#[test]
fn a_scatter_opens_on_the_field() {
    for retail in [false, true] {
        let Some((style, drawn)) = open_the_fight("garmel", Some((2, 11)), retail) else {
            return;
        };
        assert_eq!(style, IntroStyle::ScatterParticles);
        assert!(drawn > 60, "retail {retail}: {drawn} frames drawn");
    }
}

#[test]
fn a_shatter_opens_on_the_field() {
    for retail in [false, true] {
        let Some((style, drawn)) = open_the_fight("map01", None, retail) else {
            return;
        };
        assert_eq!(style, IntroStyle::TileShatter);
        assert!(drawn > 60, "retail {retail}: {drawn} frames drawn");
    }
}
