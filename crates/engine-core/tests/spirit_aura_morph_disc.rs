//! The Spirit charge's aura, against the real disc: the Spirit clip's effect
//! script spawns the table-form prototypes `0x07` / `0x08` (PROT 0898's
//! `0x801F6324` table), whose move-VM programs arm a VDF morph lane on
//! `vdf.dat` (PROT 0872) entry 12 and hold it for `0x4F` frames. The part has
//! to (a) survive that hold - the wait timer drains at retail's per-frame
//! rate, not the scene-graph step - and (b) draw its **morphed** mesh, which
//! is what turns a small rest mesh into the cone around the actor.
//!
//! Skips and passes without `LEGAIA_DISC_BIN` / `extracted/`.

use std::path::PathBuf;
use std::sync::Arc;

use legaia_engine_battle::move_power::MovePowerCatalog;
use legaia_engine_core::world::World;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_scene::model_bank::GlobalTmd;
use legaia_prot::archive::Archive;

fn extracted() -> Option<PathBuf> {
    std::env::var_os("LEGAIA_DISC_BIN")?;
    ["extracted", "../../extracted"]
        .into_iter()
        .map(PathBuf::from)
        .find(|p| p.join("PROT.DAT").is_file())
}

fn entry(archive: &mut Archive, idx: usize) -> Vec<u8> {
    let e = archive.entries.get(idx).cloned().expect("PROT entry");
    let mut bytes = Vec::new();
    archive.read_entry(&e, &mut bytes).expect("read entry");
    bytes
}

fn extent(g: &GlobalTmd) -> i32 {
    g.tmd
        .objects
        .iter()
        .flat_map(|o| o.vertices.iter())
        .map(|v| i32::from(v.x).abs().max(i32::from(v.z).abs()))
        .max()
        .unwrap_or(0)
}

#[test]
fn the_spirit_aura_prototypes_hold_and_draw_their_morphed_cone() {
    let Some(dir) = extracted() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ incomplete");
        return;
    };
    let mut archive = Archive::open(&dir.join("PROT.DAT")).expect("open PROT.DAT");
    let overlay = entry(
        &mut archive,
        legaia_game_tables::move_power::BATTLE_ACTION_OVERLAY_PROT_INDEX,
    );
    let mut world = World::new();
    world.mode = SceneMode::Battle;
    world.tables.move_power = Some(MovePowerCatalog::from_overlay_0898(&overlay).expect("catalog"));
    world.tables.move_power_overlay = Some(Arc::from(overlay.as_slice()));
    world.tables.battle_vdf = Some(Arc::from(entry(&mut archive, 872).as_slice()));
    // The effect-model library (PROT 0871) at pool `3..`, as scene entry
    // seeds it. The pack spans the entry's extended footprint, so read the
    // next entry's bytes on too.
    let mut etmd = entry(&mut archive, 871);
    etmd.extend(entry(&mut archive, 872));
    for (i, body) in legaia_container_formats::pack::extract_pack(&etmd)
        .expect("etmd pack")
        .iter()
        .enumerate()
        .take(30)
    {
        if let Ok(tmd) = legaia_tmd::parse(body) {
            world.set_global_tmd(
                3 + i,
                Arc::new(GlobalTmd {
                    tmd,
                    raw: body.to_vec(),
                }),
            );
        }
    }

    assert!(world.spawn_action_table_effect(0x07, [0, 0, -800]));
    let mut grown = None;
    for tick in 0..30 {
        world.clock.display_frames += 1;
        world.tick_move_fx(legaia_engine_core::world::EFFECT_SCENE_GRAPH_STEP);
        let draws = world.active_move_fx_part_draws();
        assert_eq!(draws.len(), 1, "the aura part is still up at tick {tick}");
        let d = draws[0];
        let rest = world
            .global_tmd(d.model_index as i16)
            .cloned()
            .expect("the aura's rest mesh is in the pool");
        if let Some(m) = world.morphed_part_tmd(&d) {
            grown = Some((extent(&rest), extent(&m)));
        }
    }
    let (rest, morphed) = grown.expect("the aura part armed a morph lane");
    assert!(
        morphed > rest * 2,
        "vdf.dat entry 12 grows the cone: rest extent {rest}, morphed {morphed}"
    );
}

/// The aura's growth, fade and spin against the two retail mid-Spirit
/// captures that hold it (the morph lane `+0xA0`, level `+0x78` and Y bank
/// `+0x26` of the live part beside its wait `+0x54`): `7` frames in, weight
/// `0x2CA`, level `0xC80`; `28` frames in, weight `0xB28`, level `0x200`. The
/// lane grows `0x66` a frame from the frame after the spawn, the level falls
/// `0x80` a frame (op `0x0D`'s `-0x80 << 3` rate through the part tick's
/// level block) toward `0` - black under an additive word, so the cone fades
/// **in** - and the bank turns `0x222` a frame.
///
/// "A frame" is a vsync: the part tick `FUN_80021DF4` scales its drain and
/// channels by `DAT_1F800393 * DAT_1F80037D` and the envelope by
/// `DAT_1F800393`, so the captured values are linear in vsyncs whatever step
/// the pass ran at. On the per-vsync cadence every vsync is a pass and both
/// capture points are sampled directly; on retail's battle cadence (the
/// default, step 2 here) the part ticks once a battle frame, so its passes
/// land on the even-vsync samples of the same trace - the `28`-frame capture
/// among them - and hold between.
#[test]
fn the_spirit_aura_grows_and_fades_at_the_captured_rates() {
    let Some(dir) = extracted() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ incomplete");
        return;
    };
    let per_vsync = aura_trace(&dir, false, 48);
    let at = |seen: &[AuraSample], wait: i16| {
        seen.iter()
            .find(|e| e.0 == wait)
            .copied()
            .unwrap_or_else(|| panic!("no tick at wait {wait}: {seen:?}"))
    };
    let (_, w7, l7, r7) = at(&per_vsync, 576);
    assert_eq!((w7, l7), (0x2CA, 0xC80), "7 frames in");
    let (_, w28, l28, r28) = at(&per_vsync, 408);
    assert_eq!((w28, l28), (0xB28, 0x200), "28 frames in");
    assert_eq!(
        r28.wrapping_sub(r7),
        0x222 * 21,
        "the bank spins 0x222 a frame"
    );

    let on_pass = aura_trace(&dir, true, 40);
    assert_eq!(
        at(&on_pass, 408),
        (408, 0xB28, 0x200, r28),
        "28 frames in, on the battle pass"
    );
    let mut passes = 0;
    for (i, sample) in on_pass.iter().enumerate() {
        // Between passes the part holds the last pass's state.
        if i > 0 && on_pass[i - 1] == *sample {
            continue;
        }
        passes += 1;
        assert_eq!(
            *sample,
            at(&per_vsync, sample.0),
            "the pass at tick {i} reads the per-vsync trace's state at its wait"
        );
        assert_eq!((0x278 - i32::from(sample.0)) % 16, 0, "a 2-vsync pass");
    }
    assert!(
        passes >= 15,
        "the part ticks once a battle frame: {on_pass:?}"
    );
}

/// `(wait +0x54, morph weight, level +0x78, Y bank +0x26)`.
type AuraSample = (i16, u16, u16, i16);

/// The effect pool holds `0x60` parts (`FUN_80050ED4`, `slti v0,v1,0x60` at
/// `0x80050F10`), one-part scenes included, and refuses the next.
#[test]
fn the_effect_pool_takes_ninety_six_parts() {
    let Some(dir) = extracted() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ incomplete");
        return;
    };
    let mut archive = Archive::open(&dir.join("PROT.DAT")).expect("open PROT.DAT");
    let overlay = entry(
        &mut archive,
        legaia_game_tables::move_power::BATTLE_ACTION_OVERLAY_PROT_INDEX,
    );
    let mut world = World::new();
    world.mode = SceneMode::Battle;
    world.tables.move_power = Some(MovePowerCatalog::from_overlay_0898(&overlay).expect("catalog"));
    world.tables.move_power_overlay = Some(Arc::from(overlay.as_slice()));
    for n in 0..0x60 {
        assert!(
            world.spawn_action_table_effect(0x07, [0, 0, -800]),
            "part {n} finds a slot"
        );
    }
    assert!(!world.spawn_action_table_effect(0x07, [0, 0, -800]));
    world.casting.active_action_fx[0].parts[0].finished = true;
    assert!(world.spawn_action_table_effect(0x07, [0, 0, -800]));
}

/// Spawn prototype `0x07` and run `ticks` display ticks, advancing the vsync
/// clock on each as a host does, on the battle cadence or per vsync, and
/// sample the live part after every tick.
fn aura_trace(dir: &std::path::Path, battle_cadence: bool, ticks: usize) -> Vec<AuraSample> {
    let mut archive = Archive::open(&dir.join("PROT.DAT")).expect("open PROT.DAT");
    let overlay = entry(
        &mut archive,
        legaia_game_tables::move_power::BATTLE_ACTION_OVERLAY_PROT_INDEX,
    );
    let mut world = World::new();
    world.mode = SceneMode::Battle;
    world.toggles.battle_sm_frame_cadence = battle_cadence;
    world.tables.move_power = Some(MovePowerCatalog::from_overlay_0898(&overlay).expect("catalog"));
    world.tables.move_power_overlay = Some(Arc::from(overlay.as_slice()));
    world.tables.battle_vdf = Some(Arc::from(entry(&mut archive, 872).as_slice()));
    assert!(world.spawn_action_table_effect(0x07, [0, 0, -800]));
    let mut seen = Vec::new();
    for _ in 0..ticks {
        world.clock.display_frames += 1;
        world.tick_move_fx(legaia_engine_core::world::EFFECT_SCENE_GRAPH_STEP);
        let part = &world.casting.active_action_fx[0].parts[0];
        let s = &part.state;
        let weight = legaia_engine_vm::vdf_morph::actor_morph_lanes(s)
            .first()
            .map(|l| l.1)
            .unwrap_or(0);
        seen.push((s.wait_timer, weight, s.field_78, s.render_26));
        let draw = world.active_move_fx_part_draws()[0];
        assert!(draw.colour.semi && draw.colour.abr == 1, "an additive word");
        assert_eq!(
            draw.colour.ir0,
            (s.field_78 | 1).min(0x1000),
            "the level is the cue"
        );
        assert!(!draw.draws_rest_mesh());
    }
    seen
}
