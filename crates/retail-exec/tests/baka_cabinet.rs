//! Baka Fighter's cabinet state machine `FUN_801CF388` (PROT 0976), frame
//! by frame from its boot state over whole sessions on a generated pad,
//! against `BakaCabinet::tick`: every scalar the port keeps, read through
//! `BakaCabinet::retail_words` against the overlay word it mirrors, and the
//! cue the frame leaves in the ring slot `0x8007B6D8`.
//!
//! Every call out of the machine's body is stubbed: its widget, banner and
//! HUD draws, the actor spawns, the fight's round SM and the return warp.
//! What the stubbed round SM writes the harness writes in its place, after
//! the machine's frame: the round timer `DAT_801DBF88` steps by the frame step
//! once a round is decided (`CabinetInput::round_clock`), and the deciding
//! fighter's round wins `DAT_801DBFF0` / `DAT_801DC098` rise. The duel camera
//! the banner arms move runs beside the port as the fight host runs it
//! (`DuelCamera`), the cabinet's own arm moving retail's. The scene-ready
//! bit `0x1F800394 & 0x80` the round-ready state waits on stands up.
//!
//! Beside the words, the harness drives what the duel and the drive leave for
//! the machine: the screen shake `DAT_801DBEC0` the hit arms nudge by `0x20`
//! either way, the CD-XA word `_DAT_8007BC20` the all-clear beat waits on, the
//! duel's motor levels the frame opens by copying (or not, under the Events
//! vibration row), draw rounds that run the round index to its clamp, and
//! runs rich enough to arm both secret rungs. The all-clear fighter's spawn
//! `FUN_80020DE0` is compared with the port's `spawn_clear_fighter`.

use crate::common::{Rng, disc, scus_cpu};
use legaia_engine_minigames::baka_cabinet::{
    BakaCabinet, CabinetInput, ST_CLEAR_A, ST_CLEAR_B, ST_CLEAR_E, ST_DUEL, ST_EXIT,
    ST_ROUND_BANNER_A, ST_ROUND_BANNER_B, ST_ROUND_BANNER_C, ST_ROUND_SETUP, SecretOpponent,
    cabinet_rumble,
};
use legaia_engine_minigames::baka_duel::{DuelCamera, floor_drawn_at};
use psx_retail_exec::Stop;

const OVERLAY_BASE: u32 = 0x801C_E818;
const CABINET: u32 = 0x801C_F388;
const CABINET_END: u32 = 0x801D_21FC;
const ACTOR: u32 = 0x8012_0000;
const FRAME_STEP: u32 = 0x1F80_0393;
const EDGE: u32 = 0x8007_B874;
const HELD: u32 = 0x8007_B850;
const EDGE_ALT: u32 = 0x8007_B938;
const DEV_MENU: u32 = 0x8007_B868;
const CUE: u32 = 0x8007_B6D8;
const PLAYER_WINS: u32 = 0x801D_BFF0;
const OPPONENT_WINS: u32 = 0x801D_C098;
const WIN_TARGET: u32 = 0x801D_BED0;
const ROUND_TIMER: u32 = 0x801D_BF88;
/// The opponent's roster id and the roster table its prize is read from
/// (`0x801D06D4..0x801D06FC`).
const ROSTER_ID: u32 = 0x801D_BF74;
const ROSTER: u32 = 0x801D_769C;
const SECRET: u32 = 0x801D_BF06;
/// The duel's pause gate the combat ticks leave (`DAT_801DBEC4`).
const PAUSE_GATE: u32 = 0x801D_BEC4;
const TALLY_DRAIN: u32 = 0x801D_239C;
const SHAKE: u32 = 0x801D_BEC0;
const XA_IN_FLIGHT: u32 = 0x8007_BC20;
/// The Events vibration row, the duel's two motor levels and the two motor
/// words the frame leaves (`0x801CF3CC..0x801CF3F4`).
const EVENTS_VIBRATION_OFF: u32 = 0x8008_45A8;
const LEVELS: u32 = 0x801D_BEA0;
const MOTORS: u32 = 0x8007_B92C;
/// The actor spawn the all-clear beat `0xFB` calls for the clear fighter, and
/// a scratch record it hands back.
const SPAWN: u32 = 0x8002_0DE0;
const SPAWNED: u32 = 0x8013_0000;
/// The HUD widget emitter the front end, the FIGHT flash and the choice
/// sheet draw through.
const WIDGET: u32 = 0x801D_5ED0;
/// The emitter's one-shot mirror flag.
const MIRROR: u32 = 0x801D_BE98;
const TITLE_CARD: u32 = 0x801D_59D4;
const ROUND_BANNER: u32 = 0x801D_5C7C;
const ANNOUNCER: u32 = 0x8003_D53C;
const SCREEN_FADE: u32 = 0x8002_4EE4;
const WASH: u32 = 0x8004_695C;
/// The arena pass's first wall (`0x801D20AC`) and the HUD pass (`0x801D21A4`).
const ARENA: u32 = 0x801D_6BB8;
const HUD: u32 = 0x801D_2AFC;
const WIPE: u32 = 0x801D_6480;
const FADE: u32 = 0x801D_657C;
const RECT: u32 = 0x801D_6770;
const BANNER: u32 = 0x801D_6E04;
/// The template of the lineup's "PLAYER SELECT" banner.
const LINEUP_TEMPLATE: u32 = 0x801D_BA6C;
/// The records the fade and banner spawns hand back.
const FADE_ACTOR: u32 = 0x8013_1000;
const BANNER_ACTORS: u32 = 0x8013_2000;
/// The floor grid (`0x801D20D8`) and the camera pitch that gates it.
const FLOOR_GRID: u32 = 0x801C_EB84;
const CAMERA_PITCH: u32 = 0x8007_B790;

/// Each logged call: the callee and its first three arguments.
type CallLog = Vec<(u32, [u32; 3])>;

fn word(cpu: &mut psx_retail_exec::Cpu, a: u32) -> i32 {
    if a == SECRET {
        i32::from(cpu.mem.rd16(a) as i16)
    } else {
        cpu.mem.rd32(a) as i32
    }
}

#[test]
fn the_cabinet_runs_sessions_as_retail_does() {
    differential!(prot(976, CABINET));
    let (Some(mut cpu), Some(d)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let overlay = d.read_entry(976).expect("PROT 0976");
    cpu.stub_outside = Some((CABINET, CABINET_END));
    // The score tally's answer, scripted: rows still draining for a while
    // after each match.
    let draining = std::rc::Rc::new(std::cell::Cell::new(false));
    {
        let draining = draining.clone();
        cpu.hook(TALLY_DRAIN, move |r, _| {
            r.r[psx_retail_exec::V0] = u32::from(draining.get())
        });
    }
    // The clear fighter's spawn: counted, and handed a scratch record on the
    // beat that calls it, so its field stores land somewhere harmless.
    let spawns = std::rc::Rc::new(std::cell::Cell::new(0u32));
    {
        let spawns = spawns.clone();
        cpu.hook(SPAWN, move |r, _| {
            spawns.set(spawns.get() + 1);
            r.r[psx_retail_exec::V0] = SPAWNED;
        });
    }
    // The widget emitter `FUN_801D5ED0(x, y, widget, level, scale)`, logged:
    // the cells the cabinet's own arms draw this frame.
    let widgets: std::rc::Rc<std::cell::RefCell<Vec<[i32; 6]>>> = Default::default();
    {
        let widgets = widgets.clone();
        cpu.hook(WIDGET, move |r, m| {
            use psx_retail_exec::{A0, A1, A2, A3, SP};
            let scale = m.rd32(r.r[SP] + 0x10) as i32;
            widgets.borrow_mut().push([
                r.r[A0] as i32,
                r.r[A1] as i32,
                r.r[A2] as i32,
                r.r[A3] as i32,
                scale,
                m.rd32(MIRROR) as i32,
            ]);
            // The emitter spends the flag (`0x801D62AC`).
            m.wr32(MIRROR, 0);
        });
    }
    // The gradient wipe `FUN_801D6480(x, y, w, h, bucket)`, logged likewise.
    let wipes: std::rc::Rc<std::cell::RefCell<Vec<[i32; 5]>>> = Default::default();
    {
        let wipes = wipes.clone();
        cpu.hook(WIPE, move |r, m| {
            use psx_retail_exec::{A0, A1, A2, A3, SP};
            let [x, y, w, h] = [A0, A1, A2, A3].map(|k| r.r[k] as i32);
            let bucket = m.rd32(r.r[SP] + 0x10) as i32;
            wipes.borrow_mut().push([x, y, w, h, bucket]);
        });
    }
    // The fade actor `FUN_801D657C(kind, from, to, 0, frames, hold)`, the flat
    // rects `FUN_801D6770(x, y, w, h, bucket)` and the banner actors
    // `FUN_801D6E04(id, template)`, each handed a record its caller may seat.
    let fade_actors: std::rc::Rc<std::cell::RefCell<Vec<[u32; 5]>>> = Default::default();
    let rects: std::rc::Rc<std::cell::RefCell<Vec<[i32; 5]>>> = Default::default();
    let actors: std::rc::Rc<std::cell::RefCell<Vec<(u32, u32)>>> = Default::default();
    {
        use psx_retail_exec::{A0, A1, A2, A3, SP, V0};
        let (fades, rects, actors) = (fade_actors.clone(), rects.clone(), actors.clone());
        cpu.hook(FADE, move |r, m| {
            let mut at = |o| m.rd32(r.r[SP] + o);
            let row = [r.r[A0], r.r[A1], r.r[A2], at(0x10), at(0x14)];
            fades.borrow_mut().push(row);
            r.r[V0] = FADE_ACTOR;
        });
        cpu.hook(RECT, move |r, m| {
            let [x, y, w, h] = [A0, A1, A2, A3].map(|k| r.r[k] as i32);
            rects
                .borrow_mut()
                .push([x, y, w, h, m.rd32(r.r[SP] + 0x10) as i32]);
        });
        cpu.hook(BANNER, move |r, m| {
            let k = actors.borrow().len() as u32;
            actors.borrow_mut().push((r.r[A0], r.r[A1]));
            let at = BANNER_ACTORS + 0x100 * k;
            m.wr16(at + 0x14, 0xA0);
            m.wr16(at + 0x16, 0x78);
            r.r[V0] = at;
        });
    }
    let mut drew = [0usize; 3];
    let mut wipe_buckets = std::collections::BTreeSet::new();
    let mut widget_frames = 0usize;
    // The other draws and cues the arms call out for, by callee: the title
    // card, the round banner, the announcer line, the full-screen fade, the
    // screen wash, the arena pass and the HUD pass, each with its first
    // three arguments.
    let calls: std::rc::Rc<std::cell::RefCell<CallLog>> = Default::default();
    for callee in [
        TITLE_CARD,
        ROUND_BANNER,
        ANNOUNCER,
        SCREEN_FADE,
        WASH,
        ARENA,
        FLOOR_GRID,
        HUD,
    ] {
        let calls = calls.clone();
        cpu.hook(callee, move |r, _| {
            use psx_retail_exec::{A0, A1, A2};
            calls
                .borrow_mut()
                .push((callee, [r.r[A0], r.r[A1], r.r[A2]]));
        });
    }
    let mut called = [0usize; 6];
    // Arena frames without and with the floor.
    let mut floors = [0usize; 2];
    // The duel's and the drive's perturbations draw from their own stream, so
    // the pad stream the sessions' routes hang on stays the one it was.
    let mut aux = Rng(0x5348_414B);
    let mut clear_spawn_seen = [false; 2];
    // Round setups without and with the cameo.
    let mut cameos = [0u32; 2];
    let mut seen = std::collections::BTreeSet::new();
    let mut frames_run = 0usize;
    for session in 0..120 {
        // Each session draws its own pad stream, so one session's route
        // does not move every later one's.
        let mut rng = Rng(0x4341_4249 ^ (session as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        cpu.mem.load(OVERLAY_BASE, &overlay);
        for o in (0..0x100).step_by(4) {
            cpu.mem.wr32(ACTOR + o, 0);
        }
        let mut port = BakaCabinet::new();
        for (a, v) in port.retail_words() {
            if a == SECRET {
                cpu.mem.wr16(a, v as u16);
            } else {
                cpu.mem.wr32(a, v as u32);
            }
        }
        cpu.mem.wr32(WIN_TARGET, 2);
        // The scene-ready bit state `0x37` waits on (`0x801D04A8`), which
        // the port takes as up.
        cpu.mem.wr32(0x1F80_0394, 0x80);
        // The developer menu: retail boots its gate to zero and never sets
        // it (`baka_cabinet::action_dump`); one session in four raises it, so
        // the pause edge opens the menu, its rows and the keyframe editor's
        // two states.
        let dev = session % 4 == 3;
        cpu.mem.wr32(DEV_MENU, u32::from(dev));
        // Runs whose tally publishes a score past both secret gates, runs
        // that pass only the first, and runs whose rounds mostly end with no
        // winner (a double knockout). The first two run the whole ladder.
        let rich = session % 5 == 1 && !dev;
        let middling = session % 5 == 3 && !dev;
        // And runs that publish no score, so the secret gates find the
        // stage with the score short of them.
        let poor = session % 5 == 0 && !dev;
        let draws = session % 7 == 2 && !dev;
        let mut xa_busy = false;
        let mut cam = DuelCamera::default();
        let step = 1 + rng.below(3) as i32;
        cpu.mem.wr8(FRAME_STEP, step as u8);
        let (mut wins, mut decided) = ([0u32; 2], false);
        let mut duel_frames = 0;
        let mut drain_left = 0;
        let mut fade_out = false;
        for frame in 0..30000 {
            let state = port.state();
            seen.insert(state);
            // The pad: what moves each screen on, now and then, and noise.
            let mut edge: u16 = 0;
            if rng.below(6) == 0 {
                edge = [
                    0x0800, 0x0040, 0x0020, 0x8000, 0x2000, 0x1000, 0x4000, 0x0010, 0x0004, 0x0100,
                ][rng.below(10) as usize];
            }
            if state == ST_DUEL && edge & 0x0110 != 0 && rng.below(4) != 0 {
                edge = 0;
            }
            // Most runs take NEXT GAME, so the ladder runs to its end.
            if state == legaia_engine_minigames::baka_cabinet::ST_CHOICE
                && session % 3 != 0
                && edge & 0xA000 != 0
            {
                edge = 0;
            }
            let held = edge | (rng.next() as u16 & 0x00F0);
            cpu.mem.wr32(EDGE, u32::from(edge));
            cpu.mem.wr32(HELD, u32::from(held));
            cpu.mem.wr32(EDGE_ALT, 0);
            cpu.mem.wr16(CUE, 0);
            // The round: decided some frames in, by a coin.
            if state == ST_DUEL {
                duel_frames += 1;
                if !decided && duel_frames > 20 + rng.below(40) {
                    decided = true;
                    // The player takes most rounds, so runs climb the ladder
                    // to the secret rungs and the all-clear.
                    if !(draws && aux.below(4) != 0) {
                        let odds = if rich || middling || poor { 40 } else { 6 };
                        wins[usize::from(rng.below(odds) == 0)] += 1;
                    }
                }
            } else if state == ST_ROUND_SETUP {
                duel_frames = 0;
                decided = false;
            }
            if state == legaia_engine_minigames::baka_cabinet::ST_PERFECT && drain_left == 0 {
                drain_left = 1 + rng.below(200);
            }
            let tally_draining = drain_left > 1;
            if drain_left > 1 {
                drain_left -= 1;
            }
            if state == legaia_engine_minigames::baka_cabinet::ST_TALLY_OUT {
                drain_left = 0;
            }
            draining.set(tally_draining);
            // The tally drain's running score, which the secret rungs' gate
            // reads: published into both, as the fight host does.
            if state == legaia_engine_minigames::baka_cabinet::ST_TALLY
                && rng.below(8) == 0
                && !poor
            {
                let noise = rng.below(0x8000) as i32 * 8;
                let score = if rich {
                    port.high_score() + 0x8_0000
                } else if middling {
                    // Past the first gate (`0x3D090`), short of the second.
                    0x5_0000
                } else {
                    port.high_score() + noise
                };
                port.set_high_score(score);
                cpu.mem.wr32(0x801D_BEE4, score as u32);
            }
            if wins.contains(&2) && state == ST_ROUND_SETUP {
                wins = [0, 0];
            }
            cpu.mem.wr32(PLAYER_WINS, wins[0]);
            cpu.mem.wr32(OPPONENT_WINS, wins[1]);
            // The duel camera beat, as the fight host runs it ahead of the
            // cabinet (`round_start_camera_beat`).
            let secret = port.secret_opponent();
            let first = secret != SecretOpponent::None && port.round() == 0;
            let camera_hold = match state {
                ST_ROUND_BANNER_A => {
                    if first {
                        cam.secret_intro(secret.raw());
                    }
                    false
                }
                ST_ROUND_BANNER_B => first && cam.secret_rise(step),
                ST_ROUND_BANNER_C => cam.spin(step),
                _ => false,
            };
            // The hit arms' screen shake, either way.
            if aux.below(16) == 0 {
                let amp = (aux.below(17) as i32 - 8) * 0x20;
                port.shake_screen(amp);
                cpu.mem.wr32(SHAKE, amp as u32);
            }
            // The drive word: a line in flight now and then, held a while.
            if aux.below(if xa_busy { 6 } else { 4 }) == 0 {
                xa_busy = !xa_busy;
            }
            cpu.mem.wr32(XA_IN_FLIGHT, u32::from(xa_busy));
            // The duel's motor levels and the Events vibration row.
            let vibration_off = aux.below(3) == 0;
            let levels = [aux.below(0x100) as i32, aux.below(0x100) as i32];
            cpu.mem.wr32(EVENTS_VIBRATION_OFF, u32::from(vibration_off));
            cpu.mem.wr32(LEVELS, levels[0] as u32);
            cpu.mem.wr32(LEVELS + 4, levels[1] as u32);
            // The camera pitch the epilogue's floor test reads.
            let pitch = aux.below(0x120) as i32 - 0xE0;
            cpu.mem.wr16(CAMERA_PITCH, pitch as u16);
            // The combat ticks' pause gate, up most frames.
            let pause_ready = rng.below(3) != 0;
            cpu.mem.wr32(PAUSE_GATE, u32::from(pause_ready));
            let roster = cpu.mem.rd32(ROSTER_ID);
            let rung_prize = cpu.mem.rd32(ROSTER + roster.min(0x10) * 0x6C + 0x20);
            let input = CabinetInput {
                frame_step: step,
                pad_edge: edge,
                pad_held: held,
                win_target: 2,
                player_round_wins: wins[0],
                opponent_round_wins: wins[1],
                rung_prize,
                round_clock: decided,
                camera_hold,
                xa_in_flight: xa_busy,
                pause_ready,
                tally_draining,
                dev_menu_enabled: dev,
                ..Default::default()
            };
            let f = port.tick(&input);
            // Every round setup snaps the camera and arms the spin
            // (`0x801CFF34..0x801CFF7C`), as the fight host's round reset does.
            if f.state == ST_ROUND_SETUP {
                cam.round_setup();
            }
            let timer_before = cpu.mem.rd32(ROUND_TIMER) as i32;
            spawns.set(0);
            widgets.borrow_mut().clear();
            calls.borrow_mut().clear();
            wipes.borrow_mut().clear();
            fade_actors.borrow_mut().clear();
            rects.borrow_mut().clear();
            actors.borrow_mut().clear();
            cpu.mem.wr32(FADE_ACTOR + 0x10, 0);
            assert_eq!(
                cpu.call(CABINET, &[ACTOR]),
                Stop::Returned,
                "session {session} frame {frame}"
            );
            // The round SM's clock, after the machine's frame.
            // (Not on the frame the pause menu opens: it zeroes the word.)
            if decided
                && state == ST_DUEL
                && timer_before < 0xB5
                && cpu.mem.rd32(0x801D_BF44) != 0xBF
            {
                let t = cpu.mem.rd32(ROUND_TIMER) as i32;
                cpu.mem.wr32(ROUND_TIMER, (t + step) as u32);
            }
            let at = format!("session {session} frame {frame} state {state:#x} edge {edge:#06x}");
            for (a, v) in port.retail_words() {
                assert_eq!(word(&mut cpu, a), v, "{a:#010x}, {at}");
            }
            assert_eq!(
                [cpu.mem.rd32(MOTORS) as i32, cpu.mem.rd32(MOTORS + 4) as i32],
                cabinet_rumble(vibration_off, levels),
                "motors, {at}"
            );
            if state == ST_CLEAR_B {
                assert_eq!(
                    spawns.get() != 0,
                    f.spawn_clear_fighter,
                    "clear fighter, {at}"
                );
                if f.state != ST_CLEAR_B {
                    clear_spawn_seen[usize::from(f.spawn_clear_fighter)] = true;
                }
            } else if (ST_CLEAR_A..=ST_CLEAR_E).contains(&state) {
                assert_eq!(spawns.get(), 0, "{at}");
            } else if state == ST_ROUND_SETUP {
                // The round setup spawns the cameo `0x801D7624` while
                // Triangle is held (`andi 0x10` / `beqz` at
                // `0x801D01A8..0x801D01AC`), the fight host's
                // `cameo_spawns` gate.
                let want = legaia_engine_minigames::baka_fighter_chrome::cameo_spawns(held);
                assert_eq!(spawns.get() != 0, want, "the cameo, {at}");
                cameos[usize::from(want)] += 1;
            }
            // The cells: the frame's own and the choice sheet, less the
            // all-clear captions (the announcer's, stubbed here).
            let mut cells: Vec<[i32; 6]> = f
                .widgets
                .iter()
                .filter(|_| !(ST_CLEAR_A..=ST_CLEAR_E).contains(&state))
                .chain(port.choice_sheet().iter().flatten())
                .map(|c| {
                    let mirror = i32::from(c.mirror);
                    [c.x, c.y, i32::from(c.widget), c.brightness, 0x1000, mirror]
                })
                .collect();
            let mut drawn = widgets.borrow().clone();
            cells.sort_unstable();
            drawn.sort_unstable();
            assert_eq!(drawn, cells, "widgets, {at}");
            widget_frames += usize::from(!cells.is_empty());
            let log = calls.borrow().clone();
            let args = |callee: u32| -> Vec<[u32; 3]> {
                log.iter()
                    .filter(|(c, _)| *c == callee)
                    .map(|(_, a)| *a)
                    .collect()
            };
            let one = |v: Option<[u32; 3]>| v.into_iter().collect::<Vec<_>>();
            assert_eq!(
                args(TITLE_CARD)
                    .iter()
                    .map(|a| a[0] as i32)
                    .collect::<Vec<_>>(),
                f.title_card.into_iter().collect::<Vec<_>>(),
                "title card, {at}"
            );
            assert_eq!(
                args(ROUND_BANNER)
                    .iter()
                    .map(|a| a[0] as i32)
                    .collect::<Vec<_>>(),
                f.round_banner.into_iter().collect::<Vec<_>>(),
                "round banner, {at}"
            );
            // The all-clear beats' lines are the announcer walk's (stubbed).
            if !(ST_CLEAR_A..=ST_CLEAR_E).contains(&state) {
                assert_eq!(
                    args(ANNOUNCER),
                    one(f
                        .xa
                        .map(|x| [u32::from(x.clip), u32::from(x.chan), u32::from(x.dur)])),
                    "announcer line, {at}"
                );
            }
            let fades: Vec<[u32; 3]> = f
                .clear_fade
                .map(|l| [0xA, 2, u32::from(l) * 0x01_0101])
                .into_iter()
                .chain(f.exit_fade.map(|l| [0, 2, u32::from(l) * 0x01_0101]))
                .collect();
            assert_eq!(args(SCREEN_FADE), fades, "screen fade, {at}");
            let wipe: Vec<[i32; 5]> = f.wipe.map_or(Vec::new(), |p| {
                p.quads()
                    .map(|(x, y, w, h)| [x, y, w, h, p.bucket as i32])
                    .to_vec()
            });
            assert_eq!(*wipes.borrow(), wipe, "gradient wipe, {at}");
            let fade: Vec<[u32; 5]> = f
                .fade
                .iter()
                .map(|t| {
                    let rgb = |c: [i16; 3]| c.iter().fold(0, |w, &v| w << 8 | v as u32);
                    [
                        t.kind as u32,
                        rgb(t.start_rgb),
                        rgb(t.end_rgb),
                        t.duration as u32,
                        t.mode[1] as u32,
                    ]
                })
                .collect();
            assert_eq!(*fade_actors.borrow(), fade, "fade actor, {at}");
            if f.fade_retired && fade_out {
                assert_eq!(cpu.mem.rd32(FADE_ACTOR + 0x10) & 8, 8, "fade retired, {at}");
            }
            fade_out = (fade_out && !f.fade_retired) || f.fade.is_some_and(|t| t.mode[1] != 0);
            let rect: Vec<[i32; 5]> = f
                .blackouts
                .iter()
                .map(|&([x, y, w, h], b)| [x, y, w, h, b as i32])
                .collect();
            assert_eq!(*rects.borrow(), rect, "flat rects, {at}");
            let retail_banners: Vec<(u32, u32, u16, u16)> = actors
                .borrow()
                .iter()
                .enumerate()
                .map(|(k, &(id, template))| {
                    let at = BANNER_ACTORS + 0x100 * k as u32;
                    (
                        id,
                        template,
                        cpu.mem.rd16(at + 0x14),
                        cpu.mem.rd16(at + 0x16),
                    )
                })
                .collect();
            let port_banners: Vec<(u32, u32, u16, u16)> = f
                .banners
                .iter()
                .map(|b| {
                    use legaia_engine_minigames::baka_fighter_chrome::BannerScript as S;
                    let template = match b.script {
                        S::Word => 0x801D_B9C4,
                        S::Glyph => 0x801D_BAC0,
                        S::GameOver => 0x801D_BA18,
                        S::Phrase => 0x801D_BB14,
                        S::Select => LINEUP_TEMPLATE,
                    };
                    (u32::from(b.id), template, b.x as u16, b.y as u16)
                })
                .collect();
            assert_eq!(retail_banners, port_banners, "banner actors, {at}");
            for (n, seen) in drew
                .iter_mut()
                .zip([fade.len(), rect.len(), port_banners.len()])
            {
                *n += usize::from(seen != 0);
            }
            wipe_buckets.extend(f.wipe.map(|p| p.bucket));
            assert_eq!(
                args(WASH).iter().map(|a| a[0]).collect::<Vec<_>>(),
                f.wash.into_iter().collect::<Vec<_>>(),
                "screen wash, {at}"
            );
            assert_eq!(!args(ARENA).is_empty(), f.draw_arena, "arena pass, {at}");
            // The floor grid under it, unless the camera looks up from below.
            let pitch = cpu.mem.rd16(CAMERA_PITCH) as i16;
            let floor = f.draw_arena && floor_drawn_at(pitch);
            assert_eq!(
                args(FLOOR_GRID).len(),
                usize::from(floor),
                "floor grid at pitch {pitch}, {at}"
            );
            floors[usize::from(floor)] += usize::from(f.draw_arena);
            assert_eq!(
                args(HUD).len(),
                usize::from(f.hud.is_some()),
                "HUD pass, {at}"
            );
            for (k, callee) in [TITLE_CARD, ROUND_BANNER, ANNOUNCER, SCREEN_FADE, ARENA, HUD]
                .into_iter()
                .enumerate()
            {
                called[k] += usize::from(!args(callee).is_empty());
            }
            let cue = cpu.mem.rd16(CUE);
            assert_eq!(cue, f.cues.last().map_or(0, |&c| u16::from(c)), "cue, {at}");
            frames_run += 1;
            if port.state() == ST_EXIT && port.exit_done() {
                break;
            }
        }
    }
    eprintln!(
        "states seen {seen:x?}, frames {frames_run}, clear fighter {clear_spawn_seen:?}, widget frames {widget_frames}"
    );
    assert!(widget_frames > 1000, "{widget_frames} frames drew widgets");
    assert!(
        called.iter().all(|&n| n > 20),
        "frames per callee {called:?}"
    );
    assert!(
        drew.iter().all(|&n| n > 5),
        "fades, rects, banners {drew:?}"
    );
    assert_eq!(
        wipe_buckets.into_iter().collect::<Vec<_>>(),
        [0, 2, 6, 0x1E],
        "every arm that wipes ran"
    );
    assert!(
        floors.iter().all(|&n| n > 20),
        "arena frames without / with the floor {floors:?}"
    );
    assert_eq!(
        clear_spawn_seen, [true; 2],
        "the all-clear with and without its fighter"
    );
    assert!(cameos.iter().all(|&n| n > 20), "round setups {cameos:?}");
    for want in [0x6D, 0xFA, 0xFE, 0x96, 0xC8, 0x191] {
        assert!(
            seen.contains(&want),
            "state {want:#x} never reached: {seen:x?}"
        );
    }
}
