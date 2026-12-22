//! Disc-gated: the field player's locomotion clip is the one retail's clip
//! base names - idle, walk, **run**, and a warp's idle - picked by
//! the settle tail (`FUN_801D1BA0` at `0x801D1D88..0x801D1EAC`) from the base
//! the pad step writes (`FUN_801D01B0` at `0x801D0424..0x801D04A4`).
//!
//! Driven through `SceneHost::tick` on `town01` with the player's clips built
//! the way both play hosts build them (`FieldPlayerAnim::from_locomotion_bank`
//! over PROT 0874 section 1). Structural assertions only (bank slots, clip
//! frame counts) - no Sony bytes. Skip-passes without `LEGAIA_DISC_BIN`.

use std::path::PathBuf;

use legaia_engine_field::field_anim::FieldPlayerAnim;
use legaia_engine_scene_host::scene_host::SceneHost;
use legaia_engine_system::input::PadButton;

fn extracted_dir() -> Option<PathBuf> {
    for c in ["extracted", "../extracted", "../../extracted"] {
        let d = PathBuf::from(c);
        if d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists() {
            return Some(d);
        }
    }
    None
}

fn open_town01() -> Option<SceneHost> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return None;
    }
    let extracted = extracted_dir().or_else(|| {
        eprintln!("[skip] extracted/ missing - run `legaia-extract` first");
        None
    })?;
    let mut host = SceneHost::open_extracted(&extracted).expect("open SceneHost");
    host.enter_field_scene("town01", 0).expect("enter town01");
    for _ in 0..3 {
        host.tick().expect("tick");
    }
    wait_out_load_hold(&mut host);
    let bytes = host
        .index
        .entry_bytes(legaia_actor_formats::character_pack::PROT_ENTRY_INDEX)
        .expect("PROT 0874");
    let bundle =
        legaia_actor_formats::character_pack::field_locomotion_anm(&bytes).expect("section 1");
    let anim = FieldPlayerAnim::from_locomotion_bank(&bundle, 0).expect("Vahn's bank");
    for slot in 0..7 {
        assert!(anim.has_bank_slot(slot), "bank slot {slot} decodes");
    }
    host.world.set_field_player_anim(Some(anim));
    // Seat the player on open ground in the village square, clear of any
    // walk-on tile, so a few frames of walking cross no trigger.
    let s = host.world.player_actor_slot.expect("player") as usize;
    host.world.actors[s].move_state.world_x = 2624;
    host.world.actors[s].move_state.world_z = 2624;
    host.world.actors[s].move_state.flags &= !0x0008_0000;
    Some(host)
}

/// Stand through the scene load's post-load pad hold (`FUN_8003ADAC`,
/// `_DAT_8007B6B4 = 0x28`): the pad controller is off until it drains.
fn wait_out_load_hold(host: &mut SceneHost) {
    for _ in 0..0x40 {
        if host.world.field_warp_words().1 == 0 {
            return;
        }
        host.world.set_pad(0);
        host.tick().expect("tick");
    }
    panic!("the post-load hold never drained");
}

fn drive(host: &mut SceneHost, pad: u16, frames: u32) {
    for _ in 0..frames {
        host.world.set_pad(pad);
        host.tick().expect("tick");
    }
}

fn slot(host: &SceneHost) -> Option<usize> {
    host.world
        .locomotion
        .player_anim
        .as_ref()
        .and_then(|a| a.retail_slot())
}

#[test]
fn town01_pad_picks_idle_walk_and_run_from_the_leaders_bank() {
    let Some(mut host) = open_town01() else {
        return;
    };
    if host.world.party.scene_save_allowed {
        // `_DAT_8007B6A8` routes a moving player to the scene-bank sentinel;
        // this test is about the party bank.
        panic!("town01 unexpectedly carries the MAN[0x01] scene flag");
    }
    // The base is sampled at the end of a tick, after the system channel's
    // store of `2` (`0x80039D94`) - so it reads idle whatever the pad wrote,
    // as retail's does; the clip id `+0x5C` is what the pad's base picked.
    drive(&mut host, 0, 4);
    assert_eq!(host.world.locomotion.clip_base, 2, "idle base");
    assert_eq!(host.world.locomotion.player_clip, 2, "idle clip id");
    assert_eq!(slot(&host), Some(1), "idle = bank slot 1");

    drive(&mut host, PadButton::Up.mask(), 4);
    assert_eq!(host.world.locomotion.player_clip, 1, "walk clip id");
    assert_eq!(
        host.world.locomotion.clip_base, 2,
        "the system channel re-idles the base after the settle"
    );
    assert_eq!(slot(&host), Some(0), "walk = bank slot 0");

    // R1 is in the retail run mask `0x48`; with the Field Move option on
    // Walk it inverts to run.
    drive(&mut host, PadButton::Up.mask() | PadButton::R1.mask(), 4);
    assert_eq!(slot(&host), Some(2), "run = bank slot 2");
    assert_eq!(
        host.world.locomotion.player_clip, 3,
        "Vahn's run clip id = base + leader * 7"
    );
    let frames = host
        .world
        .locomotion
        .player_anim
        .as_ref()
        .map(|a| a.active_frame_count())
        .unwrap();
    assert!(frames > 0, "the run clip plays");

    drive(&mut host, 0, 4);
    assert_eq!(slot(&host), Some(1), "back to idle on release");
}

/// Vahn's-house interior (tile `(97,10)`) and its kind-0 exit one tile toward
/// the door at `(97,9)`, whose record lands on the doorstep at half-tile
/// `(72,46)` - see `vahn_house_roundtrip_disc.rs`.
const INTERIOR: (i16, i16) = (12480, 1344);
const EXIT_LANDING: (i16, i16) = (4672, 3008);

/// The kind-0 exit does not teleport on the crossing: it arms a `0x26`-frame
/// timer behind a fade to black, the pad is off while it runs and for `0x28`
/// frames after, and the player **idles** the whole time (`FUN_801D1EC4`,
/// `FUN_801D1344`): with the pad controller skipped, the settle binds the
/// idle base the system channel stores every tick (`0x80039D94` in
/// `FUN_80039B7C`). Retail capture from `town01` with Down held: the clip id
/// goes walk -> idle on the first warp tick, stays idle through the landing
/// (`0x26` vsyncs after the crossing) and the `0x28`-vsync hold, and returns
/// to walk on the first tick the pad controller runs again.
#[test]
fn town01_kind0_exit_lands_after_the_warp_timer() {
    let Some(mut host) = open_town01() else {
        return;
    };
    let s = host.world.player_actor_slot.expect("player") as usize;
    host.world.actors[s].move_state.world_x = INTERIOR.0;
    host.world.actors[s].move_state.world_z = INTERIOR.1;
    drive(&mut host, 0, 2);
    // Walk toward the exit until the crossing arms the warp.
    let mut armed_at = None;
    for f in 0..120u32 {
        host.world.set_pad(PadButton::Down.mask());
        host.tick().expect("tick");
        if host.world.field_warp_in_flight() {
            armed_at = Some(f);
            break;
        }
    }
    assert!(
        armed_at.is_some(),
        "walking onto (97,9) arms the kind-0 warp"
    );
    let at_cross = {
        let ms = &host.world.actors[s].move_state;
        (ms.world_x, ms.world_z)
    };
    let walk_slot = slot(&host);
    assert_eq!(walk_slot, Some(0), "the crossing frame is a walk frame");
    assert_eq!(
        host.world.locomotion.player_clip, 1,
        "walk clip id on the crossing"
    );
    // The warp runs: position held, pad ignored, the idle clip bound.
    let mut landed_after = None;
    for f in 1..=0x30u32 {
        host.world.set_pad(PadButton::Down.mask());
        host.tick().expect("tick");
        let ms = &host.world.actors[s].move_state;
        if (ms.world_x, ms.world_z) == EXIT_LANDING {
            landed_after = Some(f);
            break;
        }
        assert_eq!(
            (ms.world_x, ms.world_z),
            at_cross,
            "frame {f}: the pad is off mid-warp"
        );
        assert!(
            !host.world.screen_fade_draws().is_empty(),
            "frame {f}: the fade to black is drawn"
        );
        assert_eq!(slot(&host), Some(1), "frame {f}: the player idles mid-warp");
        assert_eq!(host.world.locomotion.clip_base, 2, "frame {f}: idle base");
    }
    assert_eq!(
        landed_after,
        Some(0x26),
        "the landing comes 0x26 frames after the crossing frame"
    );
    assert_eq!(slot(&host), Some(1), "idle on the landing frame");
    // The post-warp hold: the pad stays off for 0x28 more frames, idling.
    let mut pad_back_after = None;
    for f in 1..=0x30u32 {
        host.world.set_pad(PadButton::Down.mask());
        host.tick().expect("tick");
        if slot(&host) == Some(0) {
            pad_back_after = Some(f);
            break;
        }
        let ms = &host.world.actors[s].move_state;
        assert_eq!(
            (ms.world_x, ms.world_z),
            EXIT_LANDING,
            "frame {f}: the hold keeps the pad off after the landing"
        );
        assert_eq!(slot(&host), Some(1), "frame {f}: idle through the hold");
    }
    assert_eq!(
        pad_back_after,
        Some(0x28),
        "the walk clip returns 0x28 frames after the landing, the first frame \
         the pad controller runs (retail: landing vsync 98, pad back 138)"
    );
}
