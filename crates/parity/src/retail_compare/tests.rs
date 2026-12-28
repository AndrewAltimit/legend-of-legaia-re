//! Unit tests for the retail comparison corpus.

use super::*;
use legaia_engine_menus::field_menu::FieldMenuRow;
use legaia_engine_system::input::PadButton;

fn ram_with_subscreen(sub: u8) -> Vec<u8> {
    let mut ram = vec![0u8; 0x20_0000];
    ram[(MENU_SUBSCREEN & 0x1F_FFFF) as usize] = sub;
    ram
}

/// The capture-alignment seeds survive their env forms.
/// The rewind undoes `FloorTierBob::step` exactly, across the rest height.
#[test]
fn a_floor_bob_rewinds_its_own_step() {
    use legaia_engine_capture::field_seeds::FloorBobSeed;
    use legaia_engine_field::field_actor_timers::FloorTierBob;
    let start = FloorBobSeed {
        rung: 7,
        pos: -14_680_064 + 100_000,
        vel: -29_669,
        accel: 444,
        target: -14_680_064,
    };
    let mut bob = FloorTierBob {
        slot: 7,
        phase: 1,
        phase_seed: 0,
        pos: start.pos,
        vel: start.vel,
        accel: start.accel,
        target: start.target,
        arm: 0,
    };
    for _ in 0..12 {
        bob.step(1);
    }
    let back = rewind_floor_bob(
        FloorBobSeed {
            rung: 7,
            pos: bob.pos,
            vel: bob.vel,
            accel: bob.accel,
            target: bob.target,
        },
        12,
    );
    assert_eq!(back, start);
}

#[test]
fn morph_weights_rewind_their_own_ramp_by_the_display_lag() {
    // Rising lane (not peaked, not finishing): back by up * step * frames.
    let mut w = [0x0D26u16];
    rewind_morph_weights(&mut w, &[51], &[51], &mut 0, 0x4415, 3, 2);
    assert_eq!(w, [0x0D26 - 51 * 6]);
    // Clamped at zero.
    let mut w = [100u16];
    rewind_morph_weights(&mut w, &[81], &[58], &mut 0, 0x1015, 3, 2);
    assert_eq!(w, [0]);
    // Draining lane (peaked + finishing): back *up* by down * step * frames.
    let mut w = [0x0800u16];
    rewind_morph_weights(&mut w, &[81], &[58], &mut 0x8000_0001, 0x1000, 3, 2);
    assert_eq!(w, [0x0800 + 58 * 6]);
    // Peaked inside the lag: two drains under the peak is the climb's last
    // step two passes back, one drain the step before it.
    let mut w = [0x0CD0u16];
    rewind_morph_weights(&mut w, &[204], &[204], &mut 0x8000_0001, 0x1015, 2, 2);
    assert_eq!(w, [0x0FF0]);
    let mut w = [0x0E68u16];
    rewind_morph_weights(&mut w, &[204], &[204], &mut 0x8000_0001, 0x1015, 2, 2);
    assert_eq!(w, [0x0FF0 - 408]);
    // A one-shot envelope drains off the script's prime, not off a climb.
    let mut w = [0x1000, 0x1000, 0x1000, 0x0F9A];
    rewind_morph_weights(
        &mut w,
        &[409; 4],
        &[11, 17, 34, 34],
        &mut 0x8000_000F,
        0x15,
        3,
        2,
    );
    assert_eq!(w, [0x1000; 4]);
    // HOLD keeps a peaked lane; FROZEN keeps everything.
    let mut w = [0x1000u16];
    rewind_morph_weights(&mut w, &[81], &[58], &mut 0x8000_0001, 0x0400, 3, 2);
    assert_eq!(w, [0x1000]);
    let mut w = [0x0400u16];
    rewind_morph_weights(&mut w, &[81], &[58], &mut 0, 0x8000, 3, 2);
    assert_eq!(w, [0x0400]);
    // A later lane waits for the one before it to peak.
    let mut w = [0x0400u16, 0x0200];
    rewind_morph_weights(&mut w, &[10, 10], &[0, 0], &mut 0, 0, 1, 2);
    assert_eq!(w, [0x0400 - 20, 0x0200]);
}

/// The rewind of a climb is the envelope tick run backwards, through the pass
/// where one lane peaks and the next takes its first step.
#[test]
fn a_climbing_morph_rewinds_across_a_lane_boundary() {
    use legaia_engine_vm::move_buffer::{MoveBufferState, envelope_tick};
    const LANES: usize = 3;
    let up = [819i16, 409, 51];
    let mut state = MoveBufferState {
        bone_count: LANES as u8,
        env_flags: 0x5015,
        ..Default::default()
    };
    state.up_velocity[..LANES].copy_from_slice(&up);
    let read =
        |s: &MoveBufferState| -> (Vec<u16>, u32) { (s.lanes[..LANES].to_vec(), s.done_mask) };
    let mut history = vec![read(&state)];
    for _ in 0..30 {
        envelope_tick(&mut state, 2);
        history.push(read(&state));
    }
    assert!(history.iter().all(|h| h.1 & 0x8000_0000 == 0));
    for pair in history.windows(3) {
        let (mut w, mut mask) = pair[2].clone();
        rewind_morph_weights(&mut w, &up, &[0; LANES], &mut mask, 0x5015, 2, 2);
        assert_eq!((w, mask), pair[0], "back from {:x?}", pair[2]);
    }
}

fn chans(kv: &[(&str, f64)]) -> BTreeMap<String, f64> {
    kv.iter().map(|(k, v)| (k.to_string(), *v)).collect()
}

/// A re-measured state takes the run's channel set (a retired channel
/// leaves the ratchet), keeps the image score a display-less run did not
/// take, and a state outside the run is untouched.
#[test]
fn a_bless_replaces_a_measured_states_channel_set() {
    let mut prior = Baseline::default();
    prior.states.insert(
        "arrival".into(),
        chans(&[("camera", 0.9), ("footing", 0.4), ("image", 0.7)]),
    );
    prior
        .states
        .insert("elsewhere".into(), chans(&[("camera", 0.5)]));
    let mut run = Baseline::default();
    run.states
        .insert("arrival".into(), chans(&[("camera", 0.8)]));
    let display_less = run
        .clone()
        .merged_over(Some(prior.clone()), &["image"], &BTreeSet::new());
    assert_eq!(
        display_less.states["arrival"],
        chans(&[("camera", 0.8), ("image", 0.7)])
    );
    assert_eq!(display_less.states["elsewhere"], chans(&[("camera", 0.5)]));
    let full = run.merged_over(Some(prior), &[], &BTreeSet::new());
    assert_eq!(full.states["arrival"], chans(&[("camera", 0.8)]));
}

fn patched_report(label: &str, image: f64, missing: Option<&str>) -> StateReport {
    StateReport {
        label: label.into(),
        emulator: "pcsx-redux".into(),
        fingerprint: String::new(),
        scene: String::new(),
        game_mode: 0x15,
        class: StateClass::Battle,
        unseeded: String::new(),
        channels: chans(&[("image", image)]),
        detail: BTreeMap::new(),
        score: Some(image),
        image: None,
        resident_patch: Some("party swap".into()),
        resident_disc_missing: missing.map(str::to_string),
    }
}

/// A patched-disc state whose own image was missing ran the retail disc:
/// it is skipped by the ratchet with its reason, and a bless keeps the
/// score its own image measured.
#[test]
fn a_state_run_without_its_own_image_is_skipped_and_never_blessed() {
    let mut prior = Baseline::default();
    prior.states.insert("swap".into(), chans(&[("image", 0.9)]));
    let fallback = vec![patched_report("swap", 0.5, Some("image.bin not found"))];
    assert!(prior.patched_drift(&fallback, &[]).is_empty());
    let skips = prior.fallback_skips(&fallback);
    assert_eq!(skips.len(), 1);
    assert!(skips[0].contains("image.bin not found"));
    let blessed =
        Baseline::from_reports(&fallback).merged_over(Some(prior.clone()), &[], &BTreeSet::new());
    assert_eq!(blessed.states["swap"], chans(&[("image", 0.9)]));
    // On its own image the same drop is reported.
    let own = vec![patched_report("swap", 0.5, None)];
    assert_eq!(prior.patched_drift(&own, &[]).len(), 1);
    assert!(prior.fallback_skips(&own).is_empty());
}

/// A patched-disc state files under `patched_states`, apart from the
/// retail ratchet: a bless puts it there (moving a row the prior file kept
/// in the retail list), its drop is drift and never a regression, and the
/// committed JSON carries no `patched_states` key while the list is empty.
#[test]
fn a_patched_disc_state_files_under_its_own_list() {
    let mut prior = Baseline::default();
    prior.states.insert("swap".into(), chans(&[("image", 0.9)]));
    prior
        .states
        .insert("plain".into(), chans(&[("image", 0.9)]));
    let mut plain = patched_report("plain", 0.95, None);
    plain.resident_patch = None;
    let run = vec![patched_report("swap", 0.95, None), plain];
    assert_eq!(prior.misfiled(&run).len(), 1);
    let blessed = Baseline::from_reports(&run).merged_over(Some(prior), &[], &BTreeSet::new());
    assert!(!blessed.states.contains_key("swap"));
    assert_eq!(blessed.patched_states["swap"], chans(&[("image", 0.95)]));
    assert_eq!(blessed.states["plain"], chans(&[("image", 0.95)]));
    assert!(blessed.misfiled(&run).is_empty());
    let dropped = vec![patched_report("swap", 0.5, None)];
    assert!(blessed.regressions(&dropped, &[]).is_empty());
    assert_eq!(blessed.patched_drift(&dropped, &[]).len(), 1);
    let retail_only = serde_json::to_string(&Baseline::default()).unwrap();
    assert!(!retail_only.contains("patched_states"));
    let back: Baseline = serde_json::from_str(&serde_json::to_string(&blessed).unwrap()).unwrap();
    assert_eq!(back.patched_states, blessed.patched_states);
}

/// The committed baseline parses with both lists, and no state sits in
/// both (`retail-compare.py --check-split` holds them to the manifest).
#[test]
fn the_committed_baseline_keeps_its_lists_apart() {
    let b: Baseline = serde_json::from_str(include_str!(
        "../../../../scripts/ci/retail-compare-baseline.json"
    ))
    .expect("the committed baseline parses");
    assert!(!b.states.is_empty());
    for label in b.patched_states.keys() {
        assert!(!b.states.contains_key(label), "{label} is in both lists");
    }
}

/// A frame that could not be produced is no measurement: a bless keeps the
/// state's image score and takes its other channels, and a check still
/// reports the unscored image.
#[test]
fn a_bless_keeps_the_image_score_of_a_frame_that_failed() {
    let mut prior = Baseline::default();
    prior.states.insert(
        "lost".into(),
        chans(&[("camera", 0.9), ("footing", 0.4), ("image", 0.7)]),
    );
    let mut lost = patched_report("lost", 0.0, None);
    lost.resident_patch = None;
    lost.channels = chans(&[("camera", 0.8)]);
    lost.detail
        .insert("image".into(), "engine frame failed: device lost".into());
    assert!(lost.frame_failed());
    let reports = vec![lost];
    let failed: BTreeSet<&str> = ["lost"].into();
    let blessed = Baseline::from_reports(&reports).merged_over(Some(prior), &[], &failed);
    assert_eq!(
        blessed.states["lost"],
        chans(&[("camera", 0.8), ("image", 0.7)])
    );
    assert_eq!(
        blessed.regressions(&reports, &[]),
        vec!["lost.image: not measured (baseline 0.700)".to_string()]
    );
}

/// The smoke tier breaks only on a frame far under the accuracy baseline or
/// on a seeded state with no frame at all; a raster-sized drop passes, and a
/// patched-disc state is never judged.
#[test]
fn the_smoke_tier_breaks_only_on_a_broken_frame_or_a_missing_one() {
    let mut b = Baseline::default();
    for l in ["fine", "flooded", "blank", "unread", "patched"] {
        b.states.insert(l.into(), chans(&[("image", 0.95)]));
    }
    let retail = |label: &str, scored: bool| {
        let mut r = patched_report(label, 0.5, None);
        r.resident_patch = None;
        if !scored {
            r.channels = chans(&[("camera", 1.0)]);
        }
        r
    };
    let reports = vec![
        retail("fine", true),
        retail("flooded", true),
        retail("blank", false),
        retail("unread", true),
        patched_report("patched", 0.1, None),
    ];
    let ok = SmokeFrame {
        big_change: 0.0,
        lit_from_black: 0.0,
        luma_shift: 1.0,
    };
    let breaks = b.smoke_breaks(&reports, &|l| match l {
        "flooded" => Some(SmokeFrame {
            big_change: 0.05,
            ..ok
        }),
        "unread" => None,
        _ => Some(ok),
    });
    assert_eq!(breaks.len(), 3, "{breaks:?}");
    assert!(breaks[0].starts_with("flooded.image: 0.050"));
    assert!(breaks[1].starts_with("blank.image: no frame scored"));
    assert!(breaks[2].starts_with("unread.image: no frame to compare"));
}

/// A frame reads broken on any one of the three measures, and a modest grade
/// over the whole frame is none of them.
#[test]
fn a_smoke_frame_measures_what_moved_against_the_accuracy_frame() {
    let flat = |y: u8, n: usize| -> Vec<u8> { [y, y, y, 255].repeat(n) };
    let same = SmokeFrame::measure(&flat(100, 100), &flat(100, 100)).unwrap();
    assert!(same.broken().is_none());
    let graded = SmokeFrame::measure(&flat(100, 100), &flat(130, 100)).unwrap();
    assert!((graded.luma_shift - 30.0).abs() < 0.01);
    assert!(graded.broken().is_none(), "{graded:?}");
    let black = SmokeFrame::measure(&flat(120, 100), &flat(0, 100)).unwrap();
    assert!(black.broken().is_some(), "{black:?}");
    // A glow in a black band: few pixels, none of them far enough to count
    // as big change, and the mean barely moves.
    let mut glow = flat(0, 100);
    for px in glow.as_chunks_mut::<4>().0.iter_mut().take(3) {
        px[..3].copy_from_slice(&[80, 80, 80]);
    }
    let lit = SmokeFrame::measure(&flat(0, 100), &glow).unwrap();
    assert_eq!(lit.big_change, 0.0);
    assert!(lit.broken().unwrap().contains("lit from black"));
    assert!(SmokeFrame::measure(&flat(0, 2), &flat(0, 3)).is_none());
}

/// The slot machine's PSX accuracy frame is twice the width of the other
/// modes' frames; its column pairs average down to the frame it is set against.
#[test]
fn a_double_width_accuracy_frame_is_read_in_column_pairs() {
    let pairs: Vec<u8> = [[90u8, 90, 90, 255], [110, 110, 110, 255]]
        .concat()
        .repeat(50);
    let flat = [100u8, 100, 100, 255].repeat(50);
    let same = SmokeFrame::measure(&pairs, &flat).unwrap();
    assert_eq!(same.luma_shift, 0.0);
    assert!(same.broken().is_none());
    let black = SmokeFrame::measure(&pairs, &[0u8, 0, 0, 255].repeat(50)).unwrap();
    assert!(black.broken().is_some(), "{black:?}");
}

/// The sub-screen word names the screen: a root row's route, one of the
/// Equip row's three steps, the title family (clear) or a script-entered
/// screen no root row routes to.
#[test]
fn a_menu_capture_is_classified_by_its_subscreen() {
    let m = RetailMenu::from_ram(&ram_with_subscreen(0x15), "town01").unwrap();
    assert_eq!((m.row, m.equip_depth), (FieldMenuRow::Status, 0));
    let m = RetailMenu::from_ram(&ram_with_subscreen(0x13), "map01").unwrap();
    assert_eq!((m.row, m.equip_depth), (FieldMenuRow::Equip, 1));
    let m = RetailMenu::from_ram(&ram_with_subscreen(0x14), "map01").unwrap();
    assert_eq!((m.row, m.equip_depth), (FieldMenuRow::Equip, 2));
    assert!(RetailMenu::from_ram(&ram_with_subscreen(0), "opdeene").is_err());
    let m = RetailMenu::from_ram(&ram_with_subscreen(0x20), "koin1").unwrap();
    assert_eq!(m.prize_block, Some(0));
    assert!(RetailMenu::from_ram(&ram_with_subscreen(0x21), "koin1").is_err());
}

fn field_run_ram(label: &str, loaded_define: u16) -> Vec<u8> {
    let mut ram = vec![0u8; 0x20_0000];
    let at = |va: u32| (va & 0x1F_FFFF) as usize;
    let l = at(game_anchors::SCENE_NAME_VA);
    ram[l..l + label.len()].copy_from_slice(label.as_bytes());
    ram[at(game_anchors::GAME_MODE_VA)] = 0x03;
    let p = at(game_anchors::PLAYER_PTR_VA);
    ram[p..p + 4].copy_from_slice(&0x8010_0000u32.to_le_bytes());
    let d = at(LOADED_SCENE_DEFINE);
    ram[d..d + 2].copy_from_slice(&loaded_define.to_le_bytes());
    ram
}

/// A walked crossing caught between the scene-change packet and the next
/// field init reads the incoming label over the outgoing scene: the state
/// is scored as the scene `0x80084540` names, and a settled state keeps
/// its label.
#[test]
fn a_pending_door_is_scored_as_the_loaded_scene() {
    let cdname: legaia_prot::cdname::IndexMap =
        [(391, "map03".to_string()), (399, "doman".to_string())].into();
    let mut obs = RetailObs::from_ram(&field_run_ram("doman", 391), None);
    assert_eq!(obs.class, StateClass::Field);
    obs.settle_on_loaded_scene(&cdname);
    assert_eq!(obs.scene, "map03");
    assert_eq!(obs.pending_scene.as_deref(), Some("doman"));
    assert_eq!(obs.class, StateClass::WorldMap);

    let mut settled = RetailObs::from_ram(&field_run_ram("doman", 399), None);
    settled.settle_on_loaded_scene(&cdname);
    assert_eq!(settled.scene, "doman");
    assert_eq!(settled.pending_scene, None);
}

/// The visible-tile window is the four signed scratchpad bytes at
/// `0x3E8`, read on a field state only.
#[test]
fn the_view_window_comes_off_the_scratchpad_of_a_field_state() {
    let mut pad = vec![0u8; 0x400];
    pad[0x3E8..0x3EC].copy_from_slice(&[0xF8, 0xFA, 6, 10]);
    let mut field = RetailObs::from_ram(&field_run_ram("town01", 0), None);
    assert_eq!(field.class, StateClass::Field);
    field.seat_view_window(Some(&pad));
    assert_eq!(field.view_window, Some([-8, -6, 6, 10]));
    field.seat_view_window(None);
    assert_eq!(field.view_window, None);
    let mut overworld = RetailObs::from_ram(&field_run_ram("map01", 0), None);
    assert_eq!(overworld.class, StateClass::WorldMap);
    overworld.seat_view_window(Some(&pad));
    assert_eq!(overworld.view_window, None);
}

/// The panel seat is the displayed frame's tween: the lag comes off the
/// clock, a clock it takes past `0` stands on the start rect, and a finished
/// tween is left alone. `credits_edson_fullscreen_pcsx`: clock `6` of `64`,
/// step `3`, so the display drew the whole frame (the PCSX-Redux film's
/// left edge reads `0` there and `15` two frames on).
#[test]
fn the_panel_seat_takes_the_display_lag_off_its_clock() {
    let rec = [
        0x13, 0, 0, 0, 0, 0x40, 0x01, 0xE0, 0x00, 0x00, 0x02, 0x00, 0x00,
    ];
    let mut p = legaia_engine_effects::screen_fx::PanelWidget::spawn(&rec).expect("panel");
    p.move_scale(164, 112, 0x700, 64);
    p.t = 6;
    let screen = legaia_engine_effects::screen_fx::Screen::default();
    let mut ram = p;
    let (q, _) = ram.tick(0, &screen);
    assert_eq!(q.left, 15, "the RAM's clock");
    let mut shown = rewind_panel(p, 6);
    assert_eq!(shown.t, 0);
    let (q, _) = shown.tick(0, &screen);
    assert_eq!(q.left, 0, "the display's frame: the whole grab");
    let mut done = p;
    done.dur = 0;
    done.t = 64;
    assert_eq!(rewind_panel(done, 6).t, 64);
}

/// The field menu lock is bit `0x0800_0000` of the scratchpad story word at
/// `0x394`, read on a field state only, and reaches the image child.
#[test]
fn the_menu_lock_comes_off_the_scratchpad_story_word() {
    let mut pad = vec![0u8; 0x400];
    pad[0x394..0x398].copy_from_slice(&0x0800_080Au32.to_le_bytes());
    let mut field = RetailObs::from_ram(&field_run_ram("town0e", 0), None);
    field.seat_menu_lock(Some(&pad));
    assert!(field.menu_lock);
    assert_eq!(
        field.menu_lock_env(),
        Some(("LEGAIA_SEAT_MENU_LOCK", "1".to_string()))
    );
    pad[0x397] = 0;
    field.seat_menu_lock(Some(&pad));
    assert!(!field.menu_lock);
    assert_eq!(field.menu_lock_env(), None);
    let mut overworld = RetailObs::from_ram(&field_run_ram("map01", 0), None);
    pad[0x397] = 0x08;
    overworld.seat_menu_lock(Some(&pad));
    assert!(!overworld.menu_lock);
}

/// The page mark's displayed frame: the RAM's frame taken back over the
/// two-frame display lag, and none while no page waits or an automatic
/// press counts down.
#[test]
fn the_page_mark_frame_is_taken_back_by_the_display_lag() {
    let at = |va: u32| (va & 0x1F_FFFF) as usize;
    let mut ram = field_run_ram("town01", 0);
    assert_eq!(retail_page_mark(&ram), None, "no page waits");
    ram[at(0x801F_2734)] = 0x19;
    ram[at(0x801C_6004)] = 1;
    ram[at(0x801C_6014)] = 9;
    assert_eq!(retail_page_mark(&ram), Some(1));
    // One vsync into the frame: the screen still shows the other one.
    ram[at(0x801C_6014)] = 1;
    assert_eq!(retail_page_mark(&ram), Some(0));
    ram[at(0x8007_3F00)] = 5;
    assert_eq!(retail_page_mark(&ram), None, "an automatic press hides it");
    // The strip itself is global: a notice painter's mark reads it with no
    // page waiting.
    ram[at(0x801F_2734)] = 0;
    assert_eq!(retail_mark_strip_frame(&ram), Some(0));
}

/// The cursor timers a menu state's displayed frame drew: the RAM's words
/// taken back by the display lag (two step-1 frames), wrapped by each kind's
/// period when that crosses zero.
#[test]
fn the_cursor_timers_are_taken_back_by_the_display_lag() {
    let at = |va: u32| (va & 0x1F_FFFF) as usize;
    let mut ram = vec![0u8; 0x20_0000];
    for (kind, period) in [32u8, 16, 32, 32].into_iter().enumerate() {
        ram[at(0x8007_3D18 + kind as u32 * 0x18 + 2)] = period;
    }
    for (kind, timer) in [0u8, 1, 10, 2].into_iter().enumerate() {
        ram[at(0x801C_6010 + kind as u32 * 4)] = timer;
    }
    assert_eq!(retail_cursor_timers(&ram), [30, 15, 8, 0]);
}

#[test]
fn the_drive_walks_the_root_cursor_onto_the_row() {
    let m = RetailMenu::from_ram(&ram_with_subscreen(0x17), "town01").unwrap();
    let presses = pause_menu_presses(&m);
    let buttons: Vec<PadButton> = presses.iter().map(|p| p.1).collect();
    let mut want = vec![PadButton::Start];
    want.extend(std::iter::repeat_n(PadButton::Down, 4));
    want.push(PadButton::Cross);
    assert_eq!(buttons, want);
    // The first press waits out the pause wipe; the rest are one gap
    // apart.
    assert_eq!(presses[1].0, MENU_OPEN_WIPE_TICKS + MENU_PRESS_GAP);
    assert!(
        presses[1..]
            .windows(2)
            .all(|w| w[1].0 - w[0].0 == MENU_PRESS_GAP)
    );
}

/// The root list opens on `Start` alone and settles past the pause wipe.
#[test]
fn the_root_list_is_start_alone() {
    let m = RetailMenu::from_ram(&ram_with_subscreen(MENU_ROOT), "conc").unwrap();
    let presses = pause_menu_presses(&m);
    assert_eq!(presses, vec![(0, PadButton::Start)]);
    assert!(pause_menu_drive_ticks(&m) > MENU_OPEN_WIPE_TICKS);
}

/// The card screen's sub-mode word marks the grid: a Load / Save screen on
/// it takes one more `Cross` past its pill row and waits out the card read,
/// and the title's Continue grid (sub-screen clear) is its own seed.
#[test]
fn a_card_grid_capture_drives_past_its_pill_row() {
    let grid = |sub: u8| {
        let mut ram = ram_with_subscreen(sub);
        let o = (CARD_SCREEN_SUBMODE & 0x1F_FFFF) as usize;
        ram[o..o + 4].copy_from_slice(&CARD_SUBMODE_GRID.to_le_bytes());
        ram
    };
    let pill = RetailMenu::from_ram(&ram_with_subscreen(0x19), "conc").unwrap();
    let save = RetailMenu::from_ram(&grid(0x19), "conc").unwrap();
    assert_eq!(save.row, FieldMenuRow::Save);
    assert!(save.card_grid && !save.title_continue && !pill.card_grid);
    let (a, b) = (pause_menu_presses(&pill), pause_menu_presses(&save));
    assert_eq!(b.len(), a.len() + 1);
    assert_eq!(b.last().unwrap().1, PadButton::Cross);
    assert!(pause_menu_drive_ticks(&save) >= b.last().unwrap().0 + CARD_READ_SETTLE_TICKS);
    // The word is the menu overlay's: on a screen that is no card screen it
    // holds whatever it last held, and means nothing.
    assert!(
        !RetailMenu::from_ram(&grid(0x15), "town01")
            .unwrap()
            .card_grid
    );
    // Sub-screen clear with the grid up is the title's Continue screen;
    // clear without it is still the unseedable title family.
    let title = RetailMenu::from_ram(&grid(0), "opdeene").unwrap();
    assert!(title.title_continue && title.card_grid);
    assert!(RetailMenu::from_ram(&ram_with_subscreen(0), "opdeene").is_err());
    // The live title menu and its pill row are title-front seeds of their
    // own, the menu carrying its row counter.
    let title_at = |submode: u32, row: u8| {
        let mut ram = ram_with_subscreen(0);
        let o = (CARD_SCREEN_SUBMODE & 0x1F_FFFF) as usize;
        ram[o..o + 4].copy_from_slice(&submode.to_le_bytes());
        ram[(TITLE_ROW & 0x1F_FFFF) as usize] = row;
        RetailMenu::from_ram(&ram, "opdeene").unwrap().title_screen
    };
    assert_eq!(
        title_at(TITLE_SUBMODE_MENU, 1),
        Some(TitleScreen::Menu { row: 1 })
    );
    assert_eq!(title_at(TITLE_SUBMODE_PILL, 1), Some(TitleScreen::Pill));
    let (menu, menu_tick) = title_screen_drive(TitleScreen::Menu { row: 1 });
    let (pill, pill_tick) = title_screen_drive(TitleScreen::Pill);
    assert!(TITLE_CONTINUE_PRESSES.starts_with(&pill) && pill.starts_with(&menu));
    assert!(menu_tick < pill_tick && pill_tick < TITLE_CONTINUE_CAPTURE_TICK);
    // A committed pill: the port and the frame count since the commit.
    let mut ram = ram_with_subscreen(0);
    let o = (CARD_SCREEN_SUBMODE & 0x1F_FFFF) as usize;
    ram[o..o + 4].copy_from_slice(&TITLE_SUBMODE_CARD_CHECK.to_le_bytes());
    ram[(TITLE_CARD_PORT & 0x1F_FFFF) as usize] = 1;
    let f = (TITLE_CARD_FRAMES & 0x1F_FFFF) as usize;
    ram[f..f + 4].copy_from_slice(&0x25u32.to_le_bytes());
    let check = RetailMenu::from_ram(&ram, "opdeene").unwrap().title_screen;
    assert_eq!(
        check,
        Some(TitleScreen::CardCheck {
            port: 1,
            frames: 0x25
        })
    );
    let (slot2, slot2_tick) = title_screen_drive(check.unwrap());
    assert!(slot2.starts_with(&pill) && slot2.contains("880:Down"));
    assert_eq!(
        slot2_tick,
        CARD_CHECK_COMMIT_TICK + 0x25 + CARD_CHECK_COUNT_LAG
    );
}

#[test]
fn cell_fx_and_fog_seeds_round_trip_through_their_env_forms() {
    let fx = vec![legaia_engine_field::clut_cell_fx::ClutCellFx {
        rect: (0, 502, 16, 1),
        h_add: 2880,
        s_add: 0,
        v_add: -98,
        mode: 1,
        white: 256,
    }];
    assert_eq!(cell_fx_from_env(&cell_fx_env(&fx)), fx);
    let fog = vec![legaia_engine_field::fog_particles::FogParticle {
        age: 0x480,
        rate: 12,
        slot: 77,
        alive: true,
        vx: -3,
        vz: 5,
        x: -(40 << 11),
        z: 90 << 11,
        y: -0x60,
        grey: 0x5A,
    }];
    assert_eq!(fog_from_env(&fog_env(&fog)), fog);
    // Period 2 on a step-3 frame fires every tick; a countdown short of
    // the period fired on an earlier tick.
    assert_eq!(scroll_fires_within(2, 2, 3, 2), 2);
    assert_eq!(scroll_fires_within(8, 4, 2, 2), 0);
    assert_eq!(scroll_fires_within(8, 6, 2, 2), 1);
    // A cast film's seed goes back to the drawn table, one frame: Cort's
    // dome scroller (period 2, step 3) takes back one fire, not two.
    assert_eq!(scroll_fires_within(2, 2, 3, 1), 1);
    // Rotating right/down undoes the scroller's left/up rotation.
    let t: Vec<u16> = (0..6).collect(); // 3 wide, 2 high
    assert_eq!(unrotate_rect(&t, 3, 2, 1, 1), vec![5, 3, 4, 2, 0, 1]);
    let rects = vec![((0x280, 0, 2, 2), vec![1, 2, 3, 0x8004])];
    assert_eq!(vram_rects_from_file(&vram_rects_file(&rects)), rects);
    assert!(fog_from_env("1,2,3").is_empty());
}

/// A placement mid-way through a compass walk gives its operands, the units
/// spent and its place; a landed leg, a turn and a leg seated for another
/// actor give nothing.
#[test]
fn a_held_walk_reads_its_leg_off_the_actor() {
    let mut ram = vec![0u8; 0x20_0000];
    let put = |ram: &mut Vec<u8>, va: u32, b: &[u8]| {
        let o = (va & 0x1F_FFFF) as usize;
        ram[o..o + b.len()].copy_from_slice(b);
    };
    let (node, seat) = (0x8008_350C_u32, 0x8011_968C_u32);
    put(&mut ram, 0x8007_C354, &node.to_le_bytes());
    put(&mut ram, node + 0x0C, &0x8003_BC08_u32.to_le_bytes());
    put(&mut ram, node + 0x10, &0x400_u32.to_le_bytes());
    put(&mut ram, node + 0x14, &7332_i16.to_le_bytes());
    put(&mut ram, node + 0x18, &7360_i16.to_le_bytes());
    put(&mut ram, node + 0x50, &25_u16.to_le_bytes());
    put(&mut ram, node + 0x54, &494_u16.to_le_bytes());
    put(&mut ram, node + 0x94, &seat.to_le_bytes());
    // `edstati3`: `C1 19 02 D4` on flat 25.
    put(&mut ram, seat, &[0xC1, 0x19, 0x02, 0xD4]);
    let walk = RetailHeldWalk {
        flat: 25,
        body: (0x02, 0xD4),
        spent: 494,
        pos: (7332, 7360),
    };
    assert_eq!(retail_held_walks(&ram), [walk]);
    put(&mut ram, seat, &[0xC1, 0x1A]);
    assert_eq!(retail_held_walks(&ram), [], "another actor's leg");
    put(&mut ram, seat, &[0xB8, 0x19]);
    assert_eq!(retail_held_walks(&ram), [], "a turn");
    put(&mut ram, seat, &[0xC1, 0x19]);
    put(&mut ram, node + 0x10, &0_u32.to_le_bytes());
    assert_eq!(retail_held_walks(&ram), [], "landed");
}

/// The dance hall's drum scroller (`0x8008041C` in `minigame_dance_retail_ready`)
/// alternates `dy 2` and `dy 0` two ticks each; a state taken on the tick its
/// program switched shows the other pair's roll on the tick before.
#[test]
fn a_scroller_that_switched_on_the_states_tick_takes_back_the_other_rate() {
    let mut ram = vec![0u8; 0x20_0000];
    let put16 = |ram: &mut Vec<u8>, va: u32, v: i16| {
        let o = (va & 0x1F_FFFF) as usize;
        ram[o..o + 2].copy_from_slice(&v.to_le_bytes());
    };
    let (node, buf) = (0x8008_041C_u32, 0x8014_C176_u32);
    ram[(node as usize & 0x1F_FFFF) + 0x48..][..4].copy_from_slice(&buf.to_le_bytes());
    // 1E dy2, 1A loop, 09 4, 1E dy0, 09 4, 1E dy2, 1B
    let words: [i16; 33] = [
        -1, 0, 0x1E, 0, 0, 2, 0x280, 0, 8, 0x100, 0x1A, 0x4000, 0x09, 4, 0x1E, 0, 0, 0, 0x280, 0,
        8, 0x100, 0x09, 4, 0x1E, 0, 0, 2, 0x280, 0, 8, 0x100, 0x1B,
    ];
    for (i, w) in words.iter().enumerate() {
        put16(&mut ram, buf + 2 * i as u32, *w);
    }
    let rect = (0x280, 0, 8, 0x100);
    // Parked at 14 on a wait set this tick: one tick of the lag is the set's.
    put16(&mut ram, node + 0x70, 14);
    put16(&mut ram, node + 0x54, 32);
    assert_eq!(scroll_ticks_before_set(&ram, node, 3, 2), Some(1));
    assert_eq!(
        scroll_previous_rates(&ram, node, rect, [0, 2]),
        Some([0, 0])
    );
    put16(&mut ram, node + 0x70, 24);
    assert_eq!(
        scroll_previous_rates(&ram, node, rect, [0, 0]),
        Some([0, 2])
    );
    put16(&mut ram, node + 0x70, 14);
    // Set a tick ago: the whole lag rolled at the current rates.
    put16(&mut ram, node + 0x54, 8);
    assert_eq!(scroll_ticks_before_set(&ram, node, 3, 2), None);
    // A rate the program does not hold names no previous one.
    assert_eq!(scroll_previous_rates(&ram, node, rect, [0, 5]), None);
    // `koin3`'s program guards each change with flag `0x4F3`: with it down the
    // drum rolls on at `dy 2` and only its wait is set again; with it up the
    // program alternates and holds `dy 0` while the flag stands.
    let words: [i16; 43] = [
        -1, 0, 0x1E, 0, 0, 2, 0x280, 0, 8, 0x100, 0x1A, 0x4000, 0x09, 4, 0x2F, 0x14, 0x4F3, 22,
        0x1E, 0, 0, 0, 0x280, 0, 8, 0x100, 0x09, 4, 0x2F, 0x13, 0x4F3, -6, 0x1E, 0, 0, 2, 0x280, 0,
        8, 0x100, 0x1B, 8, 0x4000,
    ];
    for (i, w) in words.iter().enumerate() {
        put16(&mut ram, buf + 2 * i as u32, *w);
    }
    assert_eq!(
        scroll_previous_rates(&ram, node, rect, [0, 2]),
        Some([0, 2])
    );
    ram[(0x8008_5758 & 0x1F_FFFF) + (0x4F3 >> 3)] = 0x80 >> (0x4F3 & 7);
    put16(&mut ram, node + 0x70, 28);
    assert_eq!(
        scroll_previous_rates(&ram, node, rect, [0, 0]),
        Some([0, 0])
    );
}

/// A clip cursor is taken back by the display lag the way the anim tick
/// would have stood it: Noa's looping eight-frame clip at `48`, two game
/// frames of `8` back, shows `32`; a loop wraps by its span, a one-shot
/// clamps at the start, a held clip and a reversed one keep their rules.
#[test]
fn a_clip_cursor_rewinds_to_the_displayed_frame() {
    use legaia_engine_scene::field_env::{ANIM_CLAMP, ANIM_HOLD, ANIM_REVERSE};
    assert_eq!(rewind_clip_cursor(48, 0x15, 8, 16), 32);
    assert_eq!(rewind_clip_cursor(8, 0x15, 8, 16), 120);
    assert_eq!(rewind_clip_cursor(8, ANIM_CLAMP, 8, 16), 0);
    assert_eq!(rewind_clip_cursor(48, ANIM_HOLD, 8, 16), 48);
    assert_eq!(rewind_clip_cursor(48, ANIM_REVERSE, 8, 16), 64);
    assert_eq!(rewind_clip_cursor(48, 0x15, 8, 0), 48);
}

/// The lag is counted in game frames of `clip_step * frame_step` units:
/// Noa's gated clip (rate `8`, divisor `4` -> step `4`) on a step-`2` frame
/// moves `16` over the two-frame lag, which puts the RAM's `48` on `32`.
#[test]
fn a_clip_lag_scales_by_the_frame_step() {
    let step = legaia_engine_vm::actor_tick::clip_step(8, true, 4);
    assert_eq!(step, 4);
    assert_eq!(clip_display_lag_units(step, 2, 2), 16);
    assert_eq!(
        rewind_clip_cursor(48, 0x15, 8, clip_display_lag_units(step, 2, 2)),
        32
    );
    assert_eq!(clip_display_lag_units(8, 3, 2), 48);
}

/// A one-shot parked on its clamp limit with the end latch up stays there;
/// the same cursor without the latch, or a looping clip, is taken back.
#[test]
fn a_parked_one_shot_is_not_rewound() {
    use legaia_engine_scene::field_env::{ANIM_CLAMP, ANIM_END, ANIM_REVERSE};
    let parked = ANIM_CLAMP | ANIM_END;
    assert_eq!(rewind_clip_cursor(479, parked, 30, 64), 479);
    assert_eq!(rewind_clip_cursor(0, parked | ANIM_REVERSE, 30, 64), 0);
    assert_eq!(rewind_clip_cursor(479, ANIM_CLAMP, 30, 64), 415);
    assert_eq!(rewind_clip_cursor(470, parked, 30, 64), 406);
}

/// A walker is seated where the displayed frame drew it: `rikuroa`'s Caruban
/// stands at `Z = 9792` in the RAM, began the tick at `9760` (`+0x20`, the
/// tick iterator's pre-tick copy), and the frame two ticks back shows `9728`.
/// A still walker keeps its seat.
#[test]
fn a_walker_is_seated_at_the_displayed_frame() {
    assert_eq!(
        walker_displayed_seat((9152, 9792), (9152, 9760), DISPLAY_LAG_FRAMES),
        (9152, 9728)
    );
    assert_eq!(
        walker_displayed_seat((100, -40), (100, -40), DISPLAY_LAG_FRAMES),
        (100, -40)
    );
    assert_eq!(walker_displayed_seat((10, 20), (12, 18), 0), (10, 20));
}

/// A script-carried player is seated the display lag back along its leg:
/// `rugi` `P2[72]` flies Vahn `32` a frame, the RAM stands him at `10880` and
/// the frame on screen at `10816`. A free player, or one standing, has none.
#[test]
fn a_carried_player_is_seated_at_the_displayed_frame() {
    let mut ram = vec![0u8; 0x20_0000];
    let put16 = |ram: &mut Vec<u8>, va: u32, v: i16| {
        let o = (va & 0x1F_FFFF) as usize;
        ram[o..o + 2].copy_from_slice(&v.to_le_bytes());
    };
    let put32 = |ram: &mut Vec<u8>, va: u32, v: u32| {
        let o = (va & 0x1F_FFFF) as usize;
        ram[o..o + 4].copy_from_slice(&v.to_le_bytes());
    };
    let p = 0x8008_3794u32;
    put32(&mut ram, game_anchors::PLAYER_PTR_VA, p);
    put32(&mut ram, p + 0x10, 0x282A_0C80);
    for (off, v) in [(0x14, 4416), (0x16, -186), (0x18, 10880)] {
        put16(&mut ram, p + off, v);
    }
    for (off, v) in [(0x1C, 4416), (0x1E, -186), (0x20, 10848)] {
        put16(&mut ram, p + off, v);
    }
    assert_eq!(retail_carried_player_seat(&ram), Some((4416, -186, 10816)));
    // Standing on the spot the tick began on.
    put16(&mut ram, p + 0x20, 10880);
    assert_eq!(retail_carried_player_seat(&ram), None);
    // Moving, and free: the pad's walk, which has its own rewind.
    put16(&mut ram, p + 0x20, 10848);
    put32(&mut ram, p + 0x10, 0x2822_0C80);
    assert_eq!(retail_carried_player_seat(&ram), None);
}

/// A cycler's cell is read off the older frame's packet buffer (the one
/// `gp+0x434` does not name), first copy from its base, and not off the
/// buffer the newest frame built.
#[test]
fn older_buffer_cell_rects_come_from_the_other_packet_buffer() {
    let mut ram = vec![0u8; 0x20_0000];
    let put32 = |ram: &mut Vec<u8>, va: u32, v: u32| {
        let o = (va & 0x1F_FFFF) as usize;
        ram[o..o + 4].copy_from_slice(&v.to_le_bytes());
    };
    let put16 = |ram: &mut Vec<u8>, va: u32, v: u16| {
        let o = (va & 0x1F_FFFF) as usize;
        ram[o..o + 2].copy_from_slice(&v.to_le_bytes());
    };
    // Two buffers; the newest frame built buffer 1, the one before it 0.
    put32(&mut ram, 0x8007_B728, 0x8010_0000);
    put32(&mut ram, 0x8007_B72C, 0x8012_0000);
    put32(&mut ram, 0x8007_B9CC, 0x1_0000);
    put16(&mut ram, 0x8007_B74C, 1);
    // One live mode-3 cycler on the first actor list.
    let node = 0x8009_0000;
    put32(&mut ram, 0x8007_C34C, node);
    put32(&mut ram, node + 0x0C, 0x8002_1DF4);
    put16(&mut ram, node + 0x5A, 3);
    put16(&mut ram, node + 0x9C, 1000);
    for (i, v) in [16u16, 507, 2, 1].into_iter().enumerate() {
        put16(&mut ram, node + 0xA0 + 2 * i as u32, v);
    }
    let block = |ram: &mut Vec<u8>, at: u32, a: u16, b: u16| {
        for (i, v) in [16u16, 507, 2, 1, a, b].into_iter().enumerate() {
            put16(ram, at + 2 * i as u32, v);
        }
    };
    block(&mut ram, 0x8010_0020, 0x1111, 0x2222);
    block(&mut ram, 0x8010_8000, 0x7777, 0x7777);
    block(&mut ram, 0x8012_0020, 0x3333, 0x4444);
    assert_eq!(
        retail_older_buffer_cell_rects(&ram),
        vec![((16, 507, 2, 1), vec![0x1111, 0x2222])]
    );
    // Armed inside the lag: the older frame had not uploaded it.
    put16(&mut ram, node + 0x9C, 3);
    assert!(retail_older_buffer_cell_rects(&ram).is_empty());
}

/// A cycler parked on a `WAIT_SET` reads how many ticks its program has sat
/// out off the wait's drain, and one that sat out the display lag is taken
/// back along its velocities alone.
#[test]
fn an_idle_cycler_is_taken_back_along_its_velocities() {
    let mut ram = vec![0u8; 0x20_0000];
    let put16 = |ram: &mut Vec<u8>, va: u32, v: u16| {
        let o = (va & 0x1F_FFFF) as usize;
        ram[o..o + 2].copy_from_slice(&v.to_le_bytes());
    };
    let node = 0x8009_0000;
    let buf: u32 = 0x800A_0000;
    let o = (node + 0x48 - 0x8000_0000) as usize;
    ram[o..o + 4].copy_from_slice(&buf.to_le_bytes());
    // `... 09 05 | <pc>`: parked behind `WAIT_SET 5` (`5 << 3 = 40`).
    put16(&mut ram, buf + 8, 0x09);
    put16(&mut ram, buf + 10, 5);
    put16(&mut ram, node + 0x70, 6);
    // One drain of `3 * 8` at frame step 3: the program ran one tick ago
    // (`koin1`'s spotlight cone).
    put16(&mut ram, node + 0x54, 16);
    assert_eq!(cell_fx_idle_ticks(&ram, node, 3), Some(1));
    put16(&mut ram, node + 0x54, 40);
    assert_eq!(cell_fx_idle_ticks(&ram, node, 3), Some(0));
    put16(&mut ram, node + 0x54, (-8i16) as u16);
    assert_eq!(cell_fx_idle_ticks(&ram, node, 3), Some(2));
    // Not parked on a wait.
    put16(&mut ram, buf + 8, 0x2E);
    assert_eq!(cell_fx_idle_ticks(&ram, node, 3), None);

    let fx = legaia_engine_field::clut_cell_fx::ClutCellFx {
        rect: (80, 505, 3, 1),
        h_add: -4160,
        s_add: 0,
        v_add: -12,
        mode: 0,
        white: 0x100,
    };
    // A hue velocity of `-128` moves `-48` a step-3 tick; `+16` on V, `+6`.
    let back = cell_fx_displayed(fx, [-128, 0, 16], 16, 3, 2);
    assert_eq!((back.h_add, back.s_add, back.v_add), (-4064, 0, -24));
    assert_eq!(back.white, 0x100);
    let ramping = cell_fx_displayed(
        legaia_engine_field::clut_cell_fx::ClutCellFx { white: 78, ..fx },
        [0; 3],
        16,
        2,
        2,
    );
    assert_eq!(ramping.white, 70);
}

/// The loop walker undoes the runs inside the lag: a velocity flip run one
/// tick ago lands a triangle wave back on the RAM's phase, and a strobe of
/// absolute sets steps back one set per run.
#[test]
fn the_cycler_walker_undoes_the_runs_inside_the_lag() {
    // `1A 4000 | 2E 0 0 -3 | 09 4 | 2E 0 0 3 | 09 4 | 1B`, parked on the
    // loop-back one tick after the `+3` run, at frame step 2.
    let wave: Vec<i16> = vec![
        0x4000, 0, 0x1A, 0x4000, 0x2E, 0, 0, -3, 0x09, 4, 0x2E, 0, 0, 3, 0x09, 4, 0x1B, 0x08,
    ];
    assert_eq!(
        cycler_displayed_adds(&wave, 16, 1, [0, 0, 0], [0, 0, 24], 2, 2),
        Some([0, 0, 0])
    );
    // Two ticks after the run, the same program has only integrated.
    assert_eq!(
        cycler_displayed_adds(&wave, 16, 2, [0, 0, 12], [0, 0, 24], 2, 2),
        Some([0, 0, 0])
    );
    // A strobe of three absolute sets, one run a tick: parked after the
    // `-20` set on the RAM's own tick, the frame on screen uploaded `-20`.
    let strobe: Vec<i16> = vec![
        0x4000, 0, 0x1A, 0x4000, 0x2B, 0, 0, -10, 0x09, 1, 0x2B, 0, 0, -20, 0x09, 1, 0x2B, 0, 0,
        -30, 0x09, 1, 0x1B, 0x08,
    ];
    assert_eq!(
        cycler_displayed_adds(&strobe, 16, 0, [0, 0, -20], [0; 3], 3, 2),
        Some([0, 0, -20])
    );
    // An op outside the cycler set, or a PC outside the loop, is not read.
    let mut ext = strobe.clone();
    ext[4] = 0x2F;
    assert_eq!(
        cycler_displayed_adds(&ext, 16, 0, [0, 0, -20], [0; 3], 3, 2),
        None
    );
    assert_eq!(
        cycler_displayed_adds(&strobe, 3, 0, [0, 0, -20], [0; 3], 3, 2),
        None
    );
}

/// A set over a ramped channel: the value it overwrote is the previous set's
/// plus the velocity's ticks since. The dance hall's lamp loop on the tick
/// its V went back to `0`: the ramp stood at `+12` there, `-60` two ticks
/// before.
#[test]
fn the_cycler_walker_undoes_a_set_over_a_ramp() {
    let lamp = [
        0x4000, 0, 0x1A, 0x4000, 0x2B, 0, 0, -96, 0x09, 0, 0x2E, 0, 0, 12, 0x09, 7, 0x2B, 0, 0, 0,
        0x2E, 0, 0, -8, 0x09, 11, 0x2E, 0, 0, 0, 0x2B, 0, 0, -96, 0x09, 7, 0x1B, 0x4000,
    ];
    let back = |k, v, lag| cycler_displayed_adds(&lamp, 26, k, [0, 0, v], [0, 0, -64], 3, lag);
    assert_eq!(back(0, 0, 0), Some([0, 0, 12]), "what the set overwrote");
    assert_eq!(back(0, 0, 2), Some([0, 0, -60]), "two ticks down the ramp");
    assert_eq!(back(1, -24, 2), Some([0, 0, -24]), "one tick past the set");
}

/// `koin3`'s laser strobe steps its own hue with `2F 1E` and blacks the cell
/// between: parked dark on the RAM's tick, the frame on screen two ticks back
/// is lit at the hue one bump below the record's. The flag branch it parks
/// on reads only on its fall-through side.
#[test]
fn the_cycler_walker_undoes_a_self_bumped_hue() {
    // `1A 4000 | 2F 1E 1 0x60 | 2B h 0 0 | 09 1 | 2B 0 0 -256 | 09 1 |
    // 2F 13 0x4F3 -6 | 1B 8`, the capture's operands (`h = 0x6C0`).
    let laser: Vec<i16> = vec![
        0x4000, 0, 0x1A, 0x4000, 0x2F, 0x1E, 1, 0x60, 0x2B, 0x6C0, 0, 0, 0x09, 1, 0x2B, 0, 0, -256,
        0x09, 1, 0x2F, 0x13, 0x4F3, -6, 0x1B, 0x08,
    ];
    let clear = |_| Some(false);
    assert_eq!(
        cycler_displayed_adds_flagged(&laser, &clear, 20, 0, [0, 0, -256], [0; 3], 3, 2),
        Some([0x6C0 - 0x60, 0, 0])
    );
    // A tick later the walk lands one run further back, on the dark tick.
    assert_eq!(
        cycler_displayed_adds_flagged(&laser, &clear, 20, 1, [0, 0, -256], [0; 3], 3, 2),
        Some([0, 0, -256])
    );
    // The flag set spins the program on its wait: not a loop the walk reads,
    // nor one the flagless walker reads at all.
    assert_eq!(
        cycler_displayed_adds_flagged(&laser, &|_| Some(true), 20, 0, [0, 0, -256], [0; 3], 3, 2),
        None
    );
    assert_eq!(
        cycler_displayed_adds(&laser, 20, 0, [0, 0, -256], [0; 3], 3, 2),
        None
    );
}

/// A pair both sides park scores its exact coordinates: a park seat and the
/// one `41` step short of it are distinct placements (town01 `P1[36]`).
#[test]
fn a_parked_pair_scores_its_exact_coordinates() {
    let seat = (16320, 16320);
    let stepped = (16320, 16256);
    assert!(npc_parked(seat.0, seat.1) && npc_parked(stepped.0, stepped.1));
    assert_eq!(npc_pair_score(stepped, stepped), 1.0);
    assert_eq!(npc_pair_score(seat, seat), 1.0);
    assert_eq!(npc_pair_score(stepped, seat), 0.0);
    assert_eq!(npc_pair_score(seat, stepped), 0.0);
    // Parked on one side only, and the drawn falloff, are unchanged.
    assert_eq!(npc_pair_score(seat, (12608, 1984)), 0.0);
    assert_eq!(npc_pair_score((4160, 11968), (4160, 11964)), 1.0);
    assert_eq!(npc_pair_score((4160, 11968), (4160, 11840)), 0.0);
}

/// The player's clip words are read off its own node, either bank, and the
/// cursor is taken back to the displayed frame.
#[test]
fn the_player_clip_is_the_displayed_frame_of_the_party_bank() {
    let mut ram = vec![0u8; 0x20_0000];
    let put16 = |ram: &mut Vec<u8>, va: u32, v: u16| {
        let o = (va & 0x1F_FFFF) as usize;
        ram[o..o + 2].copy_from_slice(&v.to_le_bytes());
    };
    let put32 = |ram: &mut Vec<u8>, va: u32, v: u32| {
        let o = (va & 0x1F_FFFF) as usize;
        ram[o..o + 4].copy_from_slice(&v.to_le_bytes());
    };
    let (p, rec) = (0x8008_3794u32, 0x8015_93C4u32);
    put32(&mut ram, game_anchors::PLAYER_PTR_VA, p);
    put32(&mut ram, p + 0x4C, rec);
    put16(&mut ram, rec + 2, 12);
    put16(&mut ram, p + 0x5C, 3);
    put16(&mut ram, p + 0x62, 0x15);
    put16(&mut ram, p + 0x68, 112);
    put16(&mut ram, p + 0x6A, 8);
    // Bit down: a scene-bank clip, seated as one (`record` 1) on a player
    // standing still, and not on one a script is walking.
    assert_eq!(
        retail_player_clip(&ram).map(|c| (c.record, c.clip)),
        Some((1, 3))
    );
    put16(&mut ram, p + 0x14, 64);
    assert_eq!(retail_player_clip(&ram), None);
    put16(&mut ram, p + 0x14, 0);
    put32(
        &mut ram,
        p + 0x10,
        legaia_engine_field::field_player_clip::PARTY_BANK_FLAG,
    );
    let c = retail_player_clip(&ram).expect("party clip");
    assert_eq!((c.record, c.clip, c.flags, c.rate), (0, 3, 0x15, 8));
    // One game frame of `8` a pass, over the two-frame display lag.
    assert_eq!(
        c.cursor,
        112 - 8 * crate::retail_compare_battle::DISPLAY_LAG_PASSES as i16
    );
}

/// The hall's leader program, off `minigame_dance_retail_go_in`'s record shape:
/// setup, the outer loop's hue step and dark V, then the strobe loop.
fn dance_leader_words() -> Vec<i16> {
    let mut w: Vec<i16> = vec![0x4000, 0, 0x2B, 0, 0, 0, 0x2E, 0, 0, 0];
    w.extend([
        0x2C, 16, 507, 16, 1, 0x1A, 0x4000, 0x2D, 96, 0, 0, 0x20, 1, -200,
    ]);
    w.extend([0x18, 3]);
    for v in [100, 100, -50, -50, -50, -50] {
        w.extend([0x2D, 0, 0, v, 0x09, 1]);
    }
    w.extend([0x09, 7, 0x19, 0x09, 0, 0x1B, 8]);
    w
}

/// A run walked back: the go-in state holds the leader just past its last `-50`
/// at `V -200`, and three runs back it stood at `-50`.
#[test]
fn the_dance_leader_strobe_walks_back_to_the_displayed_v() {
    let words = dance_leader_words();
    let pc = words.iter().rposition(|&w| w == 7).unwrap() - 1;
    let (syn, at) = dance_leader_strobe(&words, pc).unwrap();
    let adds = cycler_displayed_adds(&syn, at, 0, [192, 0, -200], [0; 3], 3, 2).unwrap();
    assert_eq!(adds, [192, 0, -50]);
    assert_eq!(
        dance_leader_strobe(&words, 3),
        None,
        "a PC outside the loop"
    );
}

/// A follower's loop length is how far behind the leader it can stand: the
/// floor's rows wait twice, so they copy every other pass.
#[test]
fn a_dance_follower_copies_on_its_loops_period() {
    let head = [
        0x4000, 0, 0x2B, 0, 0, 0, 0x2E, 0, 0, 0, 0x2C, 0, 506, 16, 1, 0x1A, 0x4000,
    ];
    let mut floor: Vec<i16> = head.to_vec();
    floor.extend([0x20, 0, 0, 0x2D, 0x80, 0, 0, 0x09, 0, 0x09, 0, 0x1B, 8]);
    let f = dance_follower(&floor, 26).unwrap();
    assert_eq!((f.offset, f.period, f.since_copy), ([0x80, 0, 0], 2, 0));
    assert_eq!(f.copy_at_or_before(3), 4);
    assert_eq!(dance_follower(&floor, 28).unwrap().copy_at_or_before(3), 3);
    let mut wall: Vec<i16> = head.to_vec();
    wall.extend([0x20, 0, 0, 0x09, 0, 0x1B, 8]);
    let f = dance_follower(&wall, 22).unwrap();
    assert_eq!((f.offset, f.period, f.copy_at_or_before(3)), ([0; 3], 1, 3));
    assert_eq!(dance_follower(&dance_leader_words(), 22), None);
}

/// A field slot leader's strobe (`2F 27` after each `2D` row) walks back like
/// the hall's, and a follower's load scales S and V by its own words: the
/// shape of `koin3`'s hall cyclers, one `-50` run into the strobe.
#[test]
fn a_slot_leader_walks_back_and_its_follower_scales_it() {
    let head = [
        0x4000, 0, 0x2B, 0, 0, 0, 0x2E, 0, 0, 0, 0x2C, 16, 507, 16, 1, 0x1A, 0x4000,
    ];
    let mut words: Vec<i16> = head.to_vec();
    words.extend([0x2F, 0x1E, 1, 96, 0x2B, 96, 0, -200, 0x18, 3]);
    let mut pc = 0;
    for (row, d) in [100, 100, -50, -50, -50, -50].into_iter().enumerate() {
        words.extend([0x2D, 0, 0, d, 0x2F, 0x27, 0, 0x09, 1]);
        if row == 2 {
            pc = words.len();
        }
    }
    words.extend([0x2F, 0x27, 0, 0x09, 7, 0x19]);
    assert_eq!(slot_leader(&words), Some(0));
    let (syn, at) = dance_leader_strobe(&words, pc).unwrap();
    let back = |l| cycler_displayed_adds(&syn, at, 0, [96, 0, -50], [0; 3], 3, l).unwrap();
    assert_eq!([0, 1, 2].map(|l| back(l)[2]), [0, -100, -200]);
    // In the strobe's first round the row before it stands a hue step back.
    assert_eq!(outer_hue_step(&words, 3), Some(96));
    assert_eq!(outer_hue_step(&words, 2), None);

    let mut wall: Vec<i16> = head.to_vec();
    wall.extend([0x2F, 0x28, 0, 0x400, 0x400, 0x09, 0, 0x1B, 8]);
    let f = slot_follower(&wall, 24).unwrap();
    assert_eq!((f.slot, f.copy.copy_at_or_before(3)), (0, 3));
    assert_eq!(f.load([96, 0, -50]), [96, 0, -13]);
    assert_eq!(f.load(back(2)), [96, 0, -50]);
    assert_eq!(slot_follower(&words, pc), None);
    assert_eq!(slot_leader(&wall), None);
}

/// A stream whose wait ran out on the RAM's own tick stands past it with a
/// cleared cursor: the swap ahead of that wait is as old as the whole wait, so
/// a six-vsync one at step `3` is newer than the displayed frame and a
/// twelve-vsync one is not.
#[test]
fn a_spent_stream_wait_dates_its_swap() {
    let (node, stream) = (0x8008_0000u32, 0x8009_0000u32);
    let base = 5u16;
    let model = |wait: u8, pc: u16, cursor: u8| {
        let mut ram = vec![0u8; 0x20_0000];
        let mut put = |a: u32, b: &[u8]| {
            let i = (a & 0x1F_FFFF) as usize;
            ram[i..i + b.len()].copy_from_slice(b);
        };
        // One variant, the default: three swaps, a wait after each.
        put(stream, &[0xFF, 0xFF, 0x20, 0]);
        for (k, m) in [30u8, 29, 28].into_iter().enumerate() {
            put(stream + 4 + 5 * k as u32, &[0x0E, m, 0, 0x05, wait]);
        }
        put(stream + 19, &[0x01]);
        put(0x8007_B6F8, &base.to_le_bytes());
        // The player list's head, one node long.
        put(0x8007_C34C, &node.to_le_bytes());
        put(node + 0x0C, &0x8003_BC08u32.to_le_bytes());
        put(node + 0x50, &7u16.to_le_bytes());
        put(node + 0x64, &(29 + base).to_le_bytes());
        put(node + 0x80, &stream.to_le_bytes());
        put(node + 0x84, &pc.to_le_bytes());
        put(node + 0x8B, &[cursor]);
        displayed_stream_model(&ram, node, 29, &[3; 16])
    };
    // Parked on the second wait at word 12, or past it at 14.
    assert_eq!(model(6, 12, 3), Some(30));
    assert_eq!(model(6, 14, 0), Some(30));
    assert_eq!(model(12, 14, 0), None);
}

/// A flipbook's displayed row is the one it ran the lag's ticks back, a held
/// row counted for its whole hold, and a loop with any other op is not read.
#[test]
fn a_flipbook_stands_on_the_row_the_display_sampled() {
    let book = |waits: [i16; 4]| {
        let mut w: Vec<i16> = vec![-1, 0, 0x1A, 0x4000];
        let mut ends = Vec::new();
        for (k, v) in waits.into_iter().enumerate() {
            w.extend([0x40, 712 + 8 * k as i16, 256, 8, 128, 704, 256, 0x09, v]);
            ends.push(w.len());
        }
        w.extend([0x1B, 8]);
        (w, ends)
    };
    let sx = |w: &[i16], pc, k, lag| flipbook_displayed(w, pc, k, 3, lag).map(|c| c[0][0]);
    let (w, ends) = book([0; 4]);
    assert_eq!(sx(&w, ends[3], 0, 2), Some(712 + 8));
    assert_eq!(sx(&w, ends[0], 0, 2), Some(712 + 16));
    // `09 9` holds four ticks at step 3.
    let (w, ends) = book([0, 9, 0, 0]);
    assert_eq!(sx(&w, ends[1], 2, 2), Some(712 + 8));
    assert_eq!(sx(&w, ends[2], 0, 2), Some(712 + 8));
    let mut other = w.clone();
    other[4] = 0x2B;
    assert_eq!(flipbook_displayed(&other, ends[1], 0, 3, 2), None);
}

/// A CLUT-walk actor's displayed frame is the copy its walker had made `lag`
/// ticks back: the walker run forward from the seeded accumulator on its own
/// rule (bank the step, copy and reset on reaching the hold) and read back
/// from every later state, the ocean head's `map02_field_door_hop` words
/// among them.
#[test]
fn a_clut_walk_cell_stands_on_the_copy_the_display_sampled() {
    // `map02_field_door_hop`: hold 8, step 3, accumulator 0, next frame 4.
    assert_eq!(clut_walk_displayed(&[8; 18], 0, 4, 3, 2), Some(2));
    assert_eq!(clut_walk_displayed(&[8; 18], 0, 4, 3, 0), Some(3));
    for (holds, step) in [
        (vec![8u8; 18], 3u8),
        (vec![48, 12, 12, 12, 12, 12, 12], 2),
        (vec![6, 6, 6, 6], 3),
        (vec![20, 0, 5, 9], 4),
    ] {
        let (mut acc, mut idx) = (100u32, 0usize);
        let mut shown = Vec::new();
        let mut states = Vec::new();
        let mut cur = None;
        for _ in 0..200 {
            acc += u32::from(step);
            if acc >= u32::from(holds[idx]) {
                cur = Some(idx);
                acc = 0;
                idx = (idx + 1) % holds.len();
            }
            shown.push(cur);
            states.push((acc as u16, idx as u16));
        }
        for t in 10..200 {
            for lag in 0..3 {
                let (a, i) = states[t];
                assert_eq!(
                    clut_walk_displayed(&holds, a, i, step, lag as i32),
                    shown[t - lag],
                    "holds {holds:?} step {step} tick {t} lag {lag}"
                );
            }
        }
    }
    assert_eq!(
        clut_walk_displayed(&[8; 4], 4, 1, 3, 2),
        None,
        "off the step"
    );
    assert_eq!(
        clut_walk_displayed(&[8; 4], 0, 4, 3, 2),
        None,
        "past the strip"
    );
}

/// A keyframe-pose node's packed entries taken back the display lag: at no
/// lag the re-blend reproduces the block's own entries, and a lag re-blends
/// at the cursor `+0xD0 * lag` back; a cursor that would rewind past zero
/// keeps the RAM's entries.
#[test]
fn a_pose_node_rewinds_its_cursor_by_the_lag() {
    let node = 0x8008_0000u32;
    let block = 0x8009_0000u32;
    let mut ram = vec![0u8; 0x20_0000];
    let put16 = |ram: &mut Vec<u8>, a: u32, v: i16| {
        let i = (a & 0x1F_FFFF) as usize;
        ram[i..i + 2].copy_from_slice(&v.to_le_bytes());
    };
    put16(&mut ram, node + 0x5A, 6);
    ram[((node + 0x4C) & 0x1F_FFFF) as usize..][..4].copy_from_slice(&block.to_le_bytes());
    put16(&mut ram, node + 0x22, 2048);
    put16(&mut ram, node + 0xD0, 12);
    ram[(block & 0x1F_FFFF) as usize] = 1;
    // One part: X from 0 to 1024, Z from 256 to 256.
    let rec = block + 8 + 8;
    put16(&mut ram, rec + 3 * 2, 0);
    put16(&mut ram, rec + 5 * 2, 256);
    put16(&mut ram, rec + (6 + 3) * 2, 1024);
    put16(&mut ram, rec + (6 + 5) * 2, 256);
    let packed = |x: i32, z: i32| -> [u8; 8] {
        [
            x as u8,
            0,
            ((x >> 8) & 0xF) as u8,
            z as u8,
            ((z >> 8) & 0xF) as u8,
            0,
            0,
            0,
        ]
    };
    let entry = block + 8;
    ram[(entry & 0x1F_FFFF) as usize..][..8].copy_from_slice(&packed(512, 256));
    assert_eq!(
        seeds::displayed_pose_entries(&ram, node, 0),
        vec![packed(512, 256)]
    );
    // Six vsyncs back: cursor 2048 - 72 = 1976, X = 1024 * 1976 >> 12 = 494.
    assert_eq!(
        seeds::displayed_pose_entries(&ram, node, 6),
        vec![packed(494, 256)]
    );
    // Past the cursor's start: the RAM's entries stay.
    assert_eq!(
        seeds::displayed_pose_entries(&ram, node, 200),
        vec![packed(512, 256)]
    );
}

/// Two scenarios naming one backup are one corpus state under the first
/// label, and the second label still finds it: an exact filter on the alias
/// keeps the state. `s3_rimelm_freeroam` shares its file with
/// `first_town_interactive`, and a walk film asked for by the second label ran
/// no state and wrote no film.
#[test]
fn a_backup_two_scenarios_name_answers_to_both_labels() {
    let dir = tempfile::tempdir().expect("tempdir");
    let emu = dir.path().join("pcsx-redux");
    std::fs::create_dir_all(&emu).unwrap();
    std::fs::write(emu.join("aa11.sstate"), b"x").unwrap();
    std::fs::write(emu.join("bb22.sstate"), b"x").unwrap();
    let manifest = ScenarioManifest::parse_toml(
        r#"
[[scenarios]]
slot = 255
label = "first"
backup_fingerprint = "aa11"
phase = "field"
description = "d"

[[scenarios]]
slot = 255
label = "other"
backup_fingerprint = "bb22"
phase = "field"
description = "d"

[[scenarios]]
slot = 255
label = "second"
backup_fingerprint = "aa11"
phase = "field"
description = "d"
"#,
    )
    .expect("manifest");
    let corpus = enumerate_corpus(&manifest, dir.path());
    assert_eq!(corpus.len(), 2, "one state a file");
    assert_eq!(corpus[0].label, "first");
    assert_eq!(corpus[0].aliases, ["second"]);
    assert!(corpus[1].aliases.is_empty());
    let extracted = dir.path().join("extracted");
    let kept = |filter: &str| -> Vec<String> {
        corpus_run::filtered_corpus(&RunOptions {
            extracted: &extracted,
            library: dir.path(),
            manifest: &manifest,
            engine_exe: None,
            out_dir: None,
            filter: Some(filter),
            order: SeedOrder::default(),
            jobs: 1,
            cache: None,
            progress: false,
        })
        .into_iter()
        .map(|e| e.label)
        .collect()
    };
    assert_eq!(kept("=second"), ["first"], "the alias names the state");
    assert_eq!(kept("=first"), ["first"]);
    assert_eq!(kept("=other"), ["other"]);
    assert!(kept("=sec").is_empty(), "an exact filter stays exact");
}

/// `battle_menu_rugi_barra_retail` holds Vahn's readout at `1604` with the
/// accumulator at `-10` (live HP `1614`); its displayed frame draws `1595`,
/// two bar steps earlier (`1595, -19` -> `1600, -14` -> `1604, -10`).
#[test]
fn displayed_readout_walks_back_the_display_lag() {
    use super::battle_run::displayed_readout;
    assert_eq!(displayed_readout(1604, -10, 2), (1595, -19));
    assert_eq!(displayed_readout(1604, -10, 0), (1604, -10));
    // A drained roll stops the walk.
    assert_eq!(displayed_readout(1614, 0, 2), (1614, 0));
    // A hit rolling down walks back up the same way.
    let (w, a) = displayed_readout(500, 30, 2);
    let s1 = legaia_engine_battle_vm::battle_hp_bar::party_bar_step(w, a);
    let s2 = legaia_engine_battle_vm::battle_hp_bar::party_bar_step(s1.display, s1.pending);
    assert_eq!((s2.display, s2.pending), (500, 30));
}

fn pixel_still(label: &str, exact: f64) -> StateReport {
    StateReport {
        resident_patch: None,
        image: Some(ImageScore {
            mae: 0.0,
            within: 1.0,
            exact,
            exact_step: 1.0,
            moved: 0.0,
            pixels: 0,
            retail_luma: 80.0,
            engine_luma: 80.0,
            note: String::new(),
        }),
        ..patched_report(label, 1.0, None)
    }
}

/// The strict ratchet: a still whose block score stays at the ceiling still
/// fails when its identical pixels fall past the margin, a fall inside it
/// neither fails nor lowers the row, and a file without the list checks
/// nothing.
#[test]
fn the_pixel_ratchet_sees_what_the_block_score_cannot() {
    let blessed = Baseline::from_reports(&[pixel_still("a", 0.95)]);
    assert_eq!(blessed.pixels["a"], 0.95);
    let fell = [pixel_still("a", 0.90)];
    assert_eq!(blessed.regressions(&fell, &[]).len(), 1);
    let noise = [pixel_still("a", 0.9485)];
    assert!(blessed.regressions(&noise, &[]).is_empty());
    let merge = |run: &[StateReport]| {
        Baseline::from_reports(run).merged_over(Some(blessed.clone()), &[], &BTreeSet::new())
    };
    assert_eq!(merge(&noise).pixels["a"], 0.95);
    assert_eq!(merge(&fell).pixels["a"], 0.90);
    assert_eq!(merge(&[pixel_still("a", 0.97)]).pixels["a"], 0.97);
    let old = Baseline {
        pixels: BTreeMap::new(),
        ..blessed.clone()
    };
    assert!(old.regressions(&fell, &[]).is_empty());
    // An identical still keeps every pixel: one of 71 680 fails it, where the
    // margin would let 143 through, and does not round back up to identical.
    let whole = Baseline::from_reports(&[pixel_still("a", 1.0)]);
    let one_off = [pixel_still("a", 1.0 - 1.0 / 71_680.0)];
    assert!(whole.regressions(&[pixel_still("a", 1.0)], &[]).is_empty());
    assert_eq!(whole.regressions(&one_off, &[]).len(), 1);
    assert_eq!(Baseline::from_reports(&one_off).pixels["a"], 0.9999);
    // A patched-disc still is no retail picture: it is never ratcheted.
    let mut patched = pixel_still("p", 0.5);
    patched.resident_patch = Some("party swap".into());
    assert!(Baseline::from_reports(&[patched]).pixels.is_empty());
}

/// A scroller part back on the pool's free stack seeds its rect with the
/// state's texels; one off the texture pages, or a live part's, does not.
#[test]
fn a_retired_scroller_seeds_its_rect_from_the_state() {
    let mut ram = vec![0u8; 0x20_0000];
    let put32 = |ram: &mut Vec<u8>, a: u32, v: u32| {
        let o = (a - 0x8000_0000) as usize;
        ram[o..o + 4].copy_from_slice(&v.to_le_bytes());
    };
    let put16 = |ram: &mut Vec<u8>, a: u32, v: u16| {
        let o = (a - 0x8000_0000) as usize;
        ram[o..o + 2].copy_from_slice(&v.to_le_bytes());
    };
    // Two free slots: a retired scroller over (504, 112, 8, 8) and one whose
    // stale words name the display buffer.
    put32(&mut ram, 0x8007_C348, 1);
    for (i, (n, rect)) in [
        (0x8008_1000u32, [504u16, 112, 8, 8]),
        (0x8008_2000, [0, 2, 65, 8]),
    ]
    .into_iter()
    .enumerate()
    {
        put32(&mut ram, 0x8007_C348 + 0x28 + 4 * i as u32, n);
        put32(&mut ram, n + 0x0C, 0x8002_1DF4);
        for (k, v) in rect.into_iter().enumerate() {
            put16(&mut ram, n + 0xD0 + 2 * k as u32, v);
        }
    }
    let mut vram = vec![0u8; 1024 * 512 * 2];
    let o = (112 * 1024 + 504) * 2;
    vram[o..o + 2].copy_from_slice(&0x1234u16.to_le_bytes());
    let rects = retail_retired_scroll_rects(&ram, &vram);
    assert_eq!(rects.len(), 1);
    assert_eq!(rects[0].0, (504, 112, 8, 8));
    assert_eq!(rects[0].1[0], 0x1234);
}

/// Two scroller parts on one rect each roll it, so the displayed frame lies
/// both parts' rolls back (`keikoku_chest_pre`'s mist pair, period `15` and
/// `dy 1`, shows its rows four down at a step of `2`).
#[test]
fn scrollers_that_share_a_rect_each_take_their_roll_back() {
    let mut ram = vec![0u8; 0x20_0000];
    let put = |ram: &mut Vec<u8>, a: u32, v: &[u8]| {
        let o = (a - 0x8000_0000) as usize;
        ram[o..o + v.len()].copy_from_slice(v);
    };
    let nodes = [0x8008_1424_u32, 0x8008_335C];
    put(&mut ram, 0x8007_C34C, &nodes[0].to_le_bytes());
    put(&mut ram, nodes[0], &nodes[1].to_le_bytes());
    for n in nodes {
        put(&mut ram, n + 0x0C, &0x8002_1DF4_u32.to_le_bytes());
        for (o, v) in [
            (0x5A, 4_u16),
            (0xC4, 15),
            (0xC6, 15),
            (0xCC, 0),
            (0xCE, 1),
            (0xD0, 576),
            (0xD2, 0),
            (0xD4, 1),
            (0xD6, 16),
        ] {
            put(&mut ram, n + o, &v.to_le_bytes());
        }
    }
    let step = u16::from(crate::retail_compare_battle::frame_step(&ram));
    let fires = scroll_fires_within(15, 15, step as i16, 2) as u16;
    let mut vram = vec![0u8; 1024 * 512 * 2];
    for row in 0..16usize {
        vram[(row * 1024 + 576) * 2] = row as u8;
    }
    let rects = retail_scroll_rects(&ram, &vram);
    assert_eq!(rects.len(), 1);
    let back = 2 * fires * step;
    assert!(back > 0);
    let want: Vec<u16> = (0..16).map(|r| (r + 16 - back) % 16).collect();
    assert_eq!(rects[0].1, want);
    // With both moves still queued the VRAM is the displayed frame's already.
    put(&mut ram, 0x8007_8E58, &1_u32.to_le_bytes());
    put(&mut ram, 0x8007_8E5C, &63_u32.to_le_bytes());
    for e in [63_u32, 0] {
        let at = 0x801C_9590 + e * 0x60;
        put(&mut ram, at, &0x8005_A120_u32.to_le_bytes());
        put(&mut ram, at + 0x10, &0x8000_0000_u32.to_le_bytes());
        let sh = fires * step;
        for (k, v) in [576, sh, 576, 0, 1, 16 - sh].into_iter().enumerate() {
            put(&mut ram, at + 0x14 + 2 * k as u32, &v.to_le_bytes());
        }
    }
    let rects = retail_scroll_rects(&ram, &vram);
    assert_eq!(rects[0].1, (0..16).collect::<Vec<u16>>());
}

/// The boot logos' PSX accuracy frame is on its own 640x480 display and the
/// other modes' on the 320x224 stage: the smoke tier resamples rather than
/// reading the pair as missing, and still reads a black frame as broken.
#[test]
fn smoke_frames_on_other_displays_are_resampled() {
    let (aw, ah, fw, fh) = (16usize, 12usize, 8usize, 5usize);
    let grey = |v: u8, n: usize| [v, v, v, 255].repeat(n);
    let same =
        SmokeFrame::measure_sized(&grey(90, aw * ah), (aw, ah), &grey(90, fw * fh), (fw, fh))
            .unwrap();
    assert_eq!(same.luma_shift, 0.0);
    assert!(same.broken().is_none());
    let black =
        SmokeFrame::measure_sized(&grey(120, aw * ah), (aw, ah), &grey(0, fw * fh), (fw, fh))
            .unwrap();
    assert!(black.broken().is_some(), "{black:?}");
    assert!(
        SmokeFrame::measure_sized(&grey(0, 3), (aw, ah), &grey(0, fw * fh), (fw, fh)).is_none()
    );
}

/// The fog seat takes a record back by its proximity ageing too: a record
/// inside the player's box aged twice its rate a pass (five times with a
/// D-pad bit held), one outside it once.
#[test]
fn the_fog_roll_back_undoes_the_players_box() {
    let mut ram = vec![0u8; 0x20_0000];
    let put32 = |ram: &mut Vec<u8>, va: u32, v: u32| {
        let o = (va & 0x1F_FFFF) as usize;
        ram[o..o + 4].copy_from_slice(&v.to_le_bytes());
    };
    let put16 = |ram: &mut Vec<u8>, va: u32, v: u16| {
        let o = (va & 0x1F_FFFF) as usize;
        ram[o..o + 2].copy_from_slice(&v.to_le_bytes());
    };
    let pool = 0x8010_0000u32;
    put32(&mut ram, FOG_POOL_PTR, pool);
    put16(&mut ram, pool, 0xFFFF);
    let player = 0x8011_0000u32;
    put32(&mut ram, 0x8007_C364, player);
    put16(&mut ram, player + 0x14, 1000);
    put16(&mut ram, player + 0x18, 2000);
    // Record 0 on the player, record 1 far off; both age 1000 at rate 4.
    for (slot, x) in [(0u32, 1000i32), (1, 9000)] {
        let r = pool + 0xA4 + slot * 0x18;
        put16(&mut ram, r, 1000);
        put16(&mut ram, r + 2, 4);
        ram[((r + 4) & 0x1F_FFFF) as usize] = slot as u8;
        ram[((r + 5) & 0x1F_FFFF) as usize] = 1;
        put32(&mut ram, r + 8, (x << 4) as u32);
        put32(&mut ram, r + 0xC, (2000 << 4) as u32);
    }
    let ages = |ram: &[u8]| -> Vec<u16> {
        retail_fog_stepped_back_for_test(ram, &[2])
            .iter()
            .map(|p| p.age)
            .collect()
    };
    assert_eq!(ages(&ram), [1000 - 16, 1000 - 8]);
    put32(&mut ram, 0x8007_B850, 0x1000);
    assert_eq!(ages(&ram), [1000 - 40, 1000 - 8]);
}

/// `jiji` stores `(-9, -5, 9, 12)` and its corner's decoration pass steps two
/// edges: a state saved anywhere in the pass is still on that window. The
/// rooms of `retockin` are past what the pass reaches from the entry's.
#[test]
fn a_view_window_saved_mid_draw_is_still_the_entrys() {
    use super::engine_run::window_between;
    let (stored, stepped) = ([-9, -5, 9, 12], [-8, -3, 9, 12]);
    assert!(window_between(stored, stored, stepped));
    assert!(window_between(stepped, stored, stepped));
    assert!(window_between([-9, -4, 9, 12], stored, stepped));
    assert!(!window_between([-9, -5, 9, 17], stored, stepped));
    let (stored, stepped) = ([-15, -8, 10, 20], [-13, -8, 10, 20]);
    assert!(!window_between([-8, -6, 6, 10], stored, stepped));
}
