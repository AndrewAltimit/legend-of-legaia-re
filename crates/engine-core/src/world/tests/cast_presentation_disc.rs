//! Disc-gated: the cast modules' presentation calls, decoded off the real
//! band images and fired through `World::fire_cast_presentation`.

use super::*;
use legaia_render_kernels::screen_prim::ScreenPrim;

fn extracted_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("LEGAIA_DISC_BIN")?;
    for base in ["extracted", "../../extracted"] {
        let p = std::path::PathBuf::from(base);
        if p.join("PROT.DAT").is_file() {
            return Some(p);
        }
    }
    None
}

fn band_world() -> Option<World> {
    use legaia_overlay_images::cast_effect_pool::{
        CAST_MODULE_PROT_FIRST, CAST_MODULE_PROT_LAST, CastEffectPool,
    };
    let dir = extracted_dir()?;
    let mut archive =
        legaia_prot::archive::Archive::open(&dir.join("PROT.DAT")).expect("open PROT.DAT");
    let mut pool = CastEffectPool::new();
    for idx in CAST_MODULE_PROT_FIRST..=CAST_MODULE_PROT_LAST {
        let entry = archive.entries[idx as usize].clone();
        let mut bytes = Vec::new();
        archive.read_entry(&entry, &mut bytes).expect("read entry");
        assert!(pool.insert(idx, &bytes));
    }
    let mut w = World {
        mode: SceneMode::Battle,
        ..World::default()
    };
    w.install_cast_effect_pool(std::sync::Arc::new(pool));
    // A capture module is resident: the washes draw.
    w.casting.capture_spell = Some(0x90);
    Some(w)
}

/// PROT 0918 (Kemaro): arm 5's pass writes the wash block
/// (`0x801F729C..0x801F7304`: bands of `0xFF` lines, A `(0x3F, 0x3F, 0xFF)`,
/// B `(0xBF, 0xBF, 0xFF)`) and starts the alpha ramp by the frame step; arm 6
/// ramps it one per tick up to its `0x80` cap (`sltiu v0, 0x81` / `li v0, 0x80` at
/// `0x801F7384..0x801F7390`), and the dispatchers' tail draws the bands.
/// Arm 8 ramps it down only over the last `scalar << 7` of its countdown.
#[test]
fn kemaro_ramps_its_colour_wash_to_the_cap() {
    let Some(mut w) = band_world() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ incomplete");
        return;
    };
    assert!(w.cast_wash_prims().is_empty(), "nothing armed yet");
    w.fire_cast_presentation(918, None, None, 5, 5, false);
    w.fire_cast_presentation(918, None, None, 5, 6, false);
    let wash = w.casting.module_pres.wash;
    assert_eq!(wash.mode, 0);
    assert_eq!(wash.height, 0xFF);
    assert_eq!(wash.colour_a, [0x3F, 0x3F, 0xFF]);
    assert_eq!(wash.colour_b, [0xBF, 0xBF, 0xFF]);
    // The passing tick stands for a whole pass: it adds the step.
    assert_eq!(
        i32::from(wash.alpha),
        i32::from(w.battle_frame_step().max(1)),
        "arm 5's own ramp step"
    );
    assert_eq!(w.cast_wash_prims().len(), 2);
    for _ in 0..300 {
        w.fire_cast_presentation(918, None, None, 6, 6, false);
    }
    assert_eq!(w.casting.module_pres.wash.alpha, 0x80, "held at the cap");
    let prims = w.cast_wash_prims();
    let ScreenPrim::Flat(q) = prims[0] else {
        panic!("a flat band")
    };
    assert_eq!(q.gouraud.unwrap()[0], [31, 31, 128, 255]);
    assert!(!q.semi_transparent);
    // Arm 8 holds it while its countdown `0x801F92E4` is above
    // `scalar << 7` (the guard at `0x801F75C4..0x801F75D0`) ...
    w.casting.module_pres.word_in = Some((0x801F_92E4, 8 * 0x1C0));
    for _ in 0..300 {
        w.fire_cast_presentation(918, None, None, 8, 8, false);
    }
    assert_eq!(
        w.casting.module_pres.wash.alpha, 0x80,
        "held over the arm's head"
    );
    // ... and ramps it back down and clears it from there on.
    w.casting.module_pres.word_in = Some((0x801F_92E4, 8 << 7));
    for _ in 0..300 {
        w.fire_cast_presentation(918, None, None, 8, 8, false);
    }
    assert_eq!(w.casting.module_pres.wash.alpha, 0);
    assert!(w.cast_wash_prims().is_empty());
}

/// PROT 0946 (Big Wave): the pass that leaves arm 5 for arm 6 writes the wash
/// block (`0x801F707C..0x801F70E8`) and adds the frame step to the alpha
/// (`0x801F70EC..0x801F7100`); arm 6 adds it again on every pass. The decoder
/// folds the step at one vsync, an engine tick's share, so the arm-6 ticks add
/// one each; the passing tick stands for retail's whole pass and adds the
/// step. `battle_noaru_slippery_v2_big_wave_mid_cast` holds alpha `28` in arm
/// 6 at step `4`, a multiple of the step, and scroll `8`: seven passes of
/// `4 * 2` wrapped into the `0x18`-line band, the arming pass's included.
#[test]
fn big_wave_enters_its_wash_ramp_on_a_whole_pass() {
    let Some(mut w) = band_world() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ incomplete");
        return;
    };
    w.set_battle_frame_step(4);
    // Arm 5 holds on its countdown before the pass that leaves it.
    w.fire_cast_presentation(946, None, None, 5, 5, false);
    assert_eq!(w.casting.module_pres.wash.alpha, 0);
    w.fire_cast_presentation(946, None, None, 5, 6, false);
    let wash = w.casting.module_pres.wash;
    assert_eq!(wash.colour_a, [0x80, 0x40, 0x80]);
    assert_eq!(wash.colour_b, [0x80, 0x40, 0xFF]);
    assert_eq!(wash.height, 0x18);
    assert_eq!(wash.alpha, 4, "the passing tick adds the step");
    // The dispatchers' tail draws the wash on that same pass and steps its
    // scroll by `step * rate` (`0x801F2444..0x801F24DC`, rate `2`).
    assert_eq!(wash.scroll_rate, 2);
    assert_eq!(wash.scroll, 8, "the arming pass scrolls the whole step");
    for _ in 0..4 {
        w.fire_cast_presentation(946, None, None, 6, 6, false);
    }
    assert_eq!(w.casting.module_pres.wash.alpha, 8, "one a tick in arm 6");
    assert_eq!(
        w.casting.module_pres.wash.scroll, 16,
        "a rate a tick in arm 6"
    );
}

/// PROT 0965 (Doomsday) slides its starfield's `v` base by the frame step on
/// every pass of arms 4 to 6, the one that leaves the arm included
/// (`0x801F6ED8..0x801F6EE8`), and by twice the step on arm 7's
/// (`0x801F70B4..0x801F70C4`). A recording holds `0xF6` then `0xF2` two
/// passes of step `4` into it.
#[test]
fn doomsday_slides_its_starfield_by_whole_passes() {
    let Some(mut w) = band_world() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ incomplete");
        return;
    };
    w.set_battle_frame_step(4);
    let v = |w: &World| w.casting.module_pres.wash.v_base;
    for _ in 0..4 {
        w.fire_cast_presentation(965, None, None, 4, 4, false);
    }
    assert_eq!(v(&w), 0u8.wrapping_sub(4), "one a tick");
    // The tick that hands over stands for the three its pass still owes.
    w.casting.module_cam.countdown.1 = 3;
    w.fire_cast_presentation(965, None, None, 4, 5, false);
    assert_eq!(v(&w), 0u8.wrapping_sub(8), "the leaving pass slides whole");
    w.casting.module_cam.countdown.1 = 0;
    for _ in 0..4 {
        w.fire_cast_presentation(965, None, None, 7, 7, false);
    }
    assert_eq!(
        v(&w),
        0u8.wrapping_sub(16),
        "arm 7 slides at twice the step"
    );
}

/// PROT 0965 arm 3's last pass stores the frame step as the starfield's alpha
/// (`0x801F6E50..0x801F6E58`), and arm 7's clears it ahead of the emitter, so
/// the scroll stands where the pass before left it.
#[test]
fn doomsday_arms_its_starfield_at_the_step_and_parks_its_scroll() {
    let Some(mut w) = band_world() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ incomplete");
        return;
    };
    w.set_battle_frame_step(4);
    w.fire_cast_presentation(965, None, None, 3, 3, false);
    w.fire_cast_presentation(965, None, None, 3, 4, false);
    assert_eq!(w.casting.module_pres.wash.alpha, 4, "the step itself");
    w.fire_cast_presentation(965, None, None, 7, 7, false);
    let parked = w.casting.module_pres.wash.scroll;
    for _ in 0..3 {
        w.fire_cast_presentation(965, None, None, 7, 7, false);
    }
    w.fire_cast_presentation(965, None, None, 7, 8, false);
    assert_eq!(w.casting.module_pres.wash.alpha, 0);
    assert_eq!(w.casting.module_pres.wash.scroll, parked);
}

/// PROT 0961's arm 4 leaves a held white over the picture. Arm 5 kills it and
/// fades white out only on the branch a standing party takes
/// (`0x801F7624..0x801F7678`): a wipe keeps the white up behind the battle's
/// own exit.
#[test]
fn dead_end_crisis_holds_its_white_over_a_wipe() {
    let body = Some(legaia_engine_cast::cast_module_camera::DEAD_END_CRISIS_BODY);
    for wiped in [false, true] {
        let Some(mut w) = band_world() else {
            eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ incomplete");
            return;
        };
        w.party.party_count = 1;
        if w.actors.is_empty() {
            w.actors.push(crate::world::Actor::default());
        }
        w.actors[0].battle.hp = u16::from(!wiped);
        w.fire_cast_presentation(961, body, None, 4, 4, false);
        w.fire_cast_presentation(961, body, None, 4, 5, false);
        let white = |w: &World| {
            let f = &w.casting.module_pres.fades;
            assert_eq!(f.len(), 1);
            f[0].site
        };
        let held = white(&w);
        w.fire_cast_presentation(961, body, None, 5, 5, false);
        w.fire_cast_presentation(961, body, None, 5, 6, false);
        assert_eq!(white(&w) == held, wiped, "wiped {wiped}");
    }
}

/// PROT 0906 (Gizam) arm 12's pass spawns its fade (`0x801F72BC`): kind 1,
/// a `0x100`-vsync ramp from black to `(0xA0, 0xA0, 0xE0)`, held, and parks
/// it in `ctx[+0x102C]` (`0x801F72D0`). Arm 13's pass kills it through that
/// slot (`ori 0x8` at `0x801F74D0`) and spawns the fade back out of it.
#[test]
fn gizam_parks_its_held_fade_and_kills_it_next_arm() {
    let Some(mut w) = band_world() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ incomplete");
        return;
    };
    w.fire_cast_presentation(906, None, None, 12, 12, false);
    assert!(w.casting.module_pres.fades.is_empty(), "held: no fade yet");
    w.fire_cast_presentation(906, None, None, 12, 13, false);
    let fades = &w.casting.module_pres.fades;
    assert_eq!(fades.len(), 1);
    let f = fades[0].state;
    assert_eq!((f.kind, f.duration, f.mode), (1, 0x100, [0, -1, 1]));
    assert!(fades[0].slot.is_some(), "parked in ctx[+0x102C]");
    assert_eq!(w.screen_fade_draws().len(), 1, "both hosts draw it");
    // Held: it survives its ramp while the module is resident.
    for _ in 0..0x140 {
        w.casting.step_cast_hook_fades(1);
    }
    assert_eq!(w.casting.module_pres.fades.len(), 1);
    w.fire_cast_presentation(906, None, None, 13, 13, false);
    w.fire_cast_presentation(906, None, None, 13, 14, false);
    let fades = &w.casting.module_pres.fades;
    assert_eq!(fades.len(), 1, "the held fade killed, the fade-out spawned");
    assert_eq!(fades[0].state.duration, 0x20);
}

/// The hand-ported fades stay the hand port's: PROT 0905's arm 4 pair is
/// Vera's director's, not the hook's.
#[test]
fn hand_ported_fades_are_not_doubled() {
    let Some(mut w) = band_world() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ incomplete");
        return;
    };
    w.fire_cast_presentation(905, None, None, 4, 4, false);
    w.fire_cast_presentation(905, None, None, 4, 5, false);
    assert!(w.casting.module_pres.fades.is_empty());
}

/// PROT 0948 (Cross Beam) arm 0's effect-CLUT copy `(0xD0, 0x1DC)` ->
/// `(0xE0, 0x1DC)`, 16x1, queued on the pass.
#[test]
fn cross_beam_queues_its_clut_copy() {
    let Some(mut w) = band_world() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ incomplete");
        return;
    };
    w.fire_cast_presentation(948, Some(0x801F_69F0), None, 0, 0, false);
    w.fire_cast_presentation(948, Some(0x801F_69F0), None, 0, 1, false);
    let m = w.battle.vram_moves.last().expect("a queued copy");
    assert_eq!(m.src, (0xD0, 0x1DC));
    assert_eq!(m.size, (16, 1));
    assert_eq!(m.dst, (0xE0, 0x1DC));
}

/// PROT 0958's (Blazing Slash's) arm-9 armed wash (`FUN_8004695C(0x202020)`
/// at `0x801F78D0`) arms on the pass, and the composited wash list stays out of
/// it: retail's drain draws it in the farthest bucket, before the frame's
/// scene, so over a frame built from scratch it would only darken the frame's
/// own pixels. A host that keeps its frames takes it from
/// `cast_armed_wash_prim`.
#[test]
fn armed_wash_arms_without_a_composited_quad() {
    let Some(mut w) = band_world() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ incomplete");
        return;
    };
    w.fire_cast_presentation(958, Some(0x801F_6DD8), None, 9, 9, false);
    w.fire_cast_presentation(958, Some(0x801F_6DD8), None, 9, 10, false);
    assert_eq!(w.cast_armed_wash(), Some(0x0020_2020));
    assert!(
        w.cast_wash_prims().is_empty(),
        "the armed wash lands under the scene, not over it"
    );
    // The drain scales each lane by the frame step `0x1F800393`
    // (`0x80046994..0x800469EC`): `0x20` is `0x80` at step 4, `0x60` at 3.
    let lane = |w: &World| match w.cast_armed_wash_prim() {
        Some(ScreenPrim::Flat(q)) => q.color[0],
        other => panic!("not a flat wash: {other:?}"),
    };
    w.set_battle_frame_step(4);
    assert_eq!(lane(&w), 0x80);
    // It links at `otlen - 1` behind the colour wash's strips, so a host
    // that appends it after them draws it first (the bucket's last link).
    assert_eq!(
        w.cast_armed_wash_prim().map(|p| p.ot_index()),
        Some(legaia_render_kernels::cast_colour_wash::WASH_OT)
    );
    w.set_battle_frame_step(3);
    assert_eq!(lane(&w), 0x60);
    // Arm 10 re-arms it on every pass (`0x801F78E4`).
    w.fire_cast_presentation(958, Some(0x801F_6DD8), None, 10, 10, false);
    assert_eq!(w.cast_armed_wash(), Some(0x0020_2020));
    // Arm 14 re-arms it through its hold: its `bgtz` lands on the `0x801F83F8`
    // call in a sibling arm's tail (`0x801F7EA8`).
    w.fire_cast_presentation(958, Some(0x801F_6DD8), None, 14, 14, false);
    assert_eq!(w.cast_armed_wash(), Some(0x0020_2020));
    // One-shot: a tick on an arm that does not re-arm it leaves it unarmed.
    w.fire_cast_presentation(958, Some(0x801F_6DD8), None, 15, 15, false);
    assert_eq!(w.cast_armed_wash(), None);
}

/// A holdable arm the engine passes on its first tick is one the port does
/// not pace: its calls are skipped and counted. PROT 0906 arm 12 holds on
/// its countdown in retail.
#[test]
fn an_unpaced_arm_fires_nothing() {
    let Some(mut w) = band_world() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ incomplete");
        return;
    };
    w.fire_cast_presentation(906, None, None, 12, 13, false);
    assert!(w.casting.module_pres.fades.is_empty());
    assert_eq!(w.casting.module_pres.unpaced_arms, 1);
}

/// PROT 0930 (Horn): arm 3's pass spawns the held white (`-1` hold) and
/// parks it in the part pool's last word `0x801C92EC`; arm 4's pass flushes
/// the pool (`jal 0x80050E74` at `0x801F6EE8`) before it spawns its own
/// fade-out, and the flush is what ends the white. Without it the additive
/// white stayed up for the rest of the cast.
#[test]
fn horn_arm_4_flush_ends_the_held_white() {
    let Some(mut w) = band_world() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ incomplete");
        return;
    };
    w.casting.capture_spell = None;
    w.fire_cast_presentation(930, None, None, 3, 4, false);
    let pool = legaia_overlay_images::cast_presentation::HandleSlot::Abs(0x801C_92EC);
    assert!(
        w.casting
            .module_pres
            .fades
            .iter()
            .any(|f| f.slot == Some(pool)),
        "arm 3 parks its held white in the pool"
    );
    w.fire_cast_presentation(930, None, None, 4, 4, false);
    w.fire_cast_presentation(930, None, None, 4, 5, false);
    let fades = &w.casting.module_pres.fades;
    assert!(
        fades.iter().all(|f| f.slot != Some(pool)),
        "the flush halted it"
    );
    assert_eq!(fades.len(), 1, "arm 4's own fade-out is live");
}

/// PROT 0918's arms 18 and 19 share their code from `0x801F8698`, and the
/// wash clear past the phase reload (`lbu v1,0x0(s6)`, `li v0,0x12`, `bne` at
/// `0x801F878C..0x801F8794`) is arm 19's alone: arm 16's pink wash
/// (`0x801F835C`, alpha `0x80`) stays up through arm 19 and drops on its
/// pass (`sb zero,0x27a` at `0x801F8994`).
#[test]
fn kemaro_holds_arm_16s_wash_through_arm_19() {
    let Some(mut w) = band_world() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ incomplete");
        return;
    };
    w.fire_cast_presentation(918, None, None, 16, 17, false);
    assert_eq!(w.casting.module_pres.wash.colour_a, [0xFF, 0x3F, 0x3F]);
    for (a, b) in [(17, 18), (18, 18), (18, 19), (19, 19)] {
        w.fire_cast_presentation(918, None, None, a, b, false);
        assert_eq!(w.casting.module_pres.wash.alpha, 0x80, "{a} -> {b}");
    }
    w.fire_cast_presentation(918, None, None, 19, 20, false);
    assert_eq!(w.casting.module_pres.wash.alpha, 0);
}

/// PROT 0924 (Ultimate Rave): its last arm `0xB` clears the stage byte
/// (`sb zero,0x278` at `0x801F77E0`) only once its countdown is spent
/// (`bgtz` at `0x801F77C8`). The decoder places the store on every pass but
/// marks it conditional, so it lands on the pass that ends the arm: cleared
/// on the first tick, it lit the backdrop up behind the sinking creature for
/// the arm's 190 vsyncs.
#[test]
fn ultimate_rave_clears_the_stage_on_its_last_pass() {
    let Some(mut w) = band_world() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ incomplete");
        return;
    };
    w.casting.module_ctx_278 = 3;
    for _ in 0..4 {
        w.fire_cast_presentation(924, None, None, 0xB, 0xB, false);
    }
    assert_eq!(w.casting.module_ctx_278, 3, "held through the countdown");
    w.fire_cast_presentation(924, None, None, 0xB, 0xB, true);
    assert_eq!(w.casting.module_ctx_278, 0, "cleared as the arm ends");
}
