//! Baka Fighter's duel in PROT 0976: the combat tick `FUN_801D3F44` and the round
//! SM `FUN_801D3468` with its resolver, damage kernel, critical roll and CPU
//! picker, frame by frame in the pool walk's order (player, round SM, opponent:
//! the actor list of `minigame_baka_fighter_retail_fight`), against
//! `BakaFight::frame` on one pad script and one `rand()` stream. The clip records
//! both sides read are the same disc headers; only their timing words are used.

use crate::common::{Rng, disc, scus_cpu};
use legaia_engine_minigames::baka_fighter::{
    BakaAttack, BakaFight, ClipHeaders, MatchPhase, StrikeState, roster_clip_headers,
};
use legaia_minigame_formats::baka_opponents as bo;
use psx_retail_exec::{Cpu, Stop, V0};
use std::cell::Cell;
use std::rc::Rc;

const OVERLAY_BASE: u32 = 0x801C_E818;
const RAND: u32 = 0x8005_6798;
const BLOCK: u32 = 0x801D_BFBC;
const STRIDE: u32 = 0xA8;
const ACTOR: [u32; 2] = [0x8014_0000, 0x8014_0100];
const SM_ACTOR: u32 = 0x8014_0200;
const SPARE: u32 = 0x8014_0300;
const BANK: [u32; 2] = [0x8015_0000, 0x8016_0000];
const CLIP_BASE: [u32; 2] = [0, 0x400];
const COMBAT: u32 = 0x801D_3F44;
const ROUND_SM: u32 = 0x801D_3468;
const ROSTER: u32 = 0x801D_769C;
const ACTION_TABLES: u32 = 0x801D_B8B8;
const LATCH: u32 = 0x801D_BF50;
const PLAYER_COMMIT: u32 = 0x801D_C124;
const RUMBLE: [u32; 2] = [0x801D_BEA0, 0x801D_BEA4];
const PAD_EDGE: u32 = 0x8007_B874;
const FRAMES: u32 = 0x801D_C130;
const CABINET_STATE: u32 = 0x801D_BF44;
/// The round SM's result-banner sub-state.
const RESULT_LATCH: u32 = 0x801D_BF84;
const ROUND_TIMER: u32 = 0x801D_BF88;
const PAUSE_GATE: u32 = 0x801D_BEC4;
/// Frames run on past a knockdown into the round's hold: the downed seat's
/// clip, the standing seat's refused commits, the rumble running out.
const TAIL: u32 = 40;

fn seat(cpu: &mut Cpu, slot: u32, roster: u32, clips: &ClipHeaders) {
    let a = ACTOR[slot as usize];
    let b = BLOCK + slot * STRIDE;
    let base = CLIP_BASE[slot as usize];
    for o in (0..0xA8).step_by(4) {
        cpu.mem.wr32(b + o, 0);
    }
    for o in (0..0x100).step_by(4) {
        cpu.mem.wr32(a + o, 0);
    }
    let rec = ROSTER + roster * 0x6C;
    let table = cpu.mem.rd32(ACTION_TABLES + roster * 4);
    cpu.mem.wr32(b + 0x8, 0xC80);
    cpu.mem.wr32(b + 0x14, base);
    let damage_mod = cpu.mem.rd32(rec + 0x24);
    cpu.mem.wr32(b + 0x18, damage_mod);
    // The facing words the round setup leaves (`0x801CFFF8` / `0x801CFFFC`).
    cpu.mem.wr32(b + 0x28, slot);
    cpu.mem.wr32(b + 0x90, u32::MAX);
    cpu.mem.wr32(b + 0x94, roster);
    cpu.mem.wr32(b + 0x98, u32::MAX);
    cpu.mem.wr32(b + 0xA4, rec);
    cpu.mem.wr32(a + 0x10, 0x0822_0880);
    cpu.mem.wr32(a + 0x48, table);
    cpu.mem.wr16(a + 0x50, slot as u16);
    cpu.mem.wr16(a + 0x5C, (base + 1) as u16);
    cpu.mem.wr16(a + 0x5E, 0xFFFF);
    // The clip bank: an offset table, then each record's three timing fields.
    let bank = BANK[slot as usize];
    for action in 0..bo::ACTIONS_PER_FIGHTER as u32 {
        let id = action + 1;
        let off = 0x1000 + action * 0x10;
        cpu.mem.wr32(bank + id * 4, off);
        // A ladder fighter's bank stops short of the win flourish no duel plays.
        let Some(h) = clips[action as usize] else {
            continue;
        };
        cpu.mem.wr8(bank + off + 1, u8::from(h.double_step));
        cpu.mem.wr16(bank + off + 2, h.frames);
        cpu.mem.wr8(bank + off + 6, h.n);
    }
    cpu.mem.wr32(0x801D_BFA0 + slot * 4, a);
    cpu.mem.wr32(0x801D_BFAC + slot * 4, a);
}

/// The whole of what the two sides have to agree on, in one comparable row.
#[derive(Debug, PartialEq, Eq, Clone)]
struct Row {
    hp: [i32; 2],
    chosen: [u32; 2],
    strike: [u32; 2],
    landed: [i32; 2],
    locked: [bool; 2],
    combo: [i32; 2],
    wins: [u32; 2],
    down: [bool; 2],
    record: [i32; 2],
    cursor: [i32; 2],
    latch: bool,
    answer: i32,
    rumble: [i32; 2],
    colour: [(u32, u16); 2],
    /// The duel's pause gate `DAT_801DBEC4` the combat ticks leave
    /// (`0x801D47FC..0x801D4848`).
    pause: bool,
    /// The held-type timers, block `+0x8C`.
    hold: [i32; 2],
    /// Each actor's X `+0x14`: the round setup's stand, stepped by the
    /// damage kernel's paired pushes (`0x801D3EB4..0x801D3F28`).
    x: [i16; 2],
    /// The facing words block `+0x28` the round SM derives from them
    /// (`0x801D353C..0x801D357C`), and the yaw `+0x26` the combat tick
    /// writes off them (`0x801D4070..0x801D4084`).
    facing: [bool; 2],
    yaw: [i16; 2],
    rand: u32,
}

fn retail_row(cpu: &mut Cpu, rand: u32) -> Row {
    let word = |cpu: &mut Cpu, slot: usize, o: u32| cpu.mem.rd32(BLOCK + slot as u32 * STRIDE + o);
    let pair = |cpu: &mut Cpu, o: u32| [word(cpu, 0, o), word(cpu, 1, o)];
    let i32s = |v: [u32; 2]| v.map(|x| x as i32);
    Row {
        hp: i32s(pair(cpu, 0x8)),
        chosen: pair(cpu, 0x24),
        strike: pair(cpu, 0xC),
        landed: i32s(pair(cpu, 0x98)),
        locked: pair(cpu, 0x20).map(|x| x != 0),
        combo: i32s(pair(cpu, 0x30)),
        wins: pair(cpu, 0x34),
        down: pair(cpu, 0x2C).map(|x| x != 0),
        record: [0, 1]
            .map(|s| i32::from(cpu.mem.rd16(ACTOR[s] + 0x5C) as i16) - CLIP_BASE[s] as i32 - 1),
        cursor: [0, 1].map(|s| i32::from(cpu.mem.rd16(ACTOR[s] + 0x68) as i16)),
        latch: cpu.mem.rd32(LATCH) != 0,
        answer: cpu.mem.rd32(PLAYER_COMMIT) as i32,
        rumble: RUMBLE.map(|a| cpu.mem.rd32(a) as i32),
        colour: ACTOR.map(|a| (cpu.mem.rd32(a + 0x74), cpu.mem.rd16(a + 0x78))),
        pause: cpu.mem.rd32(PAUSE_GATE) != 0,
        hold: i32s(pair(cpu, 0x8C)),
        x: ACTOR.map(|a| cpu.mem.rd16(a + 0x14) as i16),
        facing: pair(cpu, 0x28).map(|x| x != 0),
        yaw: ACTOR.map(|a| cpu.mem.rd16(a + 0x26) as i16),
        rand,
    }
}

fn port_row(f: &BakaFight, rand: u32) -> Row {
    let strike = |s: usize| match f.strike_clock(s).state {
        StrikeState::Armed => 0,
        StrikeState::Landed => 1,
        StrikeState::Consumed => 2,
    };
    Row {
        hp: [f.hp(0), f.hp(1)],
        chosen: [0, 1].map(|s| {
            f.chosen(s)
                .map_or(0, |a: BakaAttack| u32::from(a.type_id()))
        }),
        strike: [strike(0), strike(1)],
        landed: [0, 1].map(|s| f.strike_clock(s).landed.map_or(-1, |i| i as i32)),
        locked: [f.locked(0), f.locked(1)],
        combo: [f.combo(0), f.combo(1)],
        wins: [f.round_wins(0), f.round_wins(1)],
        down: [f.knocked_down(0), f.knocked_down(1)],
        record: [0, 1].map(|s| f.motion(s).record as i32),
        cursor: [0, 1].map(|s| f.motion(s).cursor),
        latch: f.rate_divisor() != 8,
        answer: f.player_commit(),
        rumble: f.rumble(),
        colour: [f.fighter_colour(0), f.fighter_colour(1)],
        pause: f.pause_ready(),
        hold: [f.type_hold(0), f.type_hold(1)],
        x: [f.fighter_x(0), f.fighter_x(1)],
        facing: [f.facing(0), f.facing(1)],
        yaw: [f.fighter_yaw(0) as i16, f.fighter_yaw(1) as i16],
        rand,
    }
}

#[test]
fn whole_rounds_play_out_as_retail_plays_them() {
    differential!(prot(976, ROUND_SM), prot(976, COMBAT));
    let (Some(mut cpu), Some(d)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let overlay = d.read_entry(976).expect("PROT 0976");
    cpu.mem.load(OVERLAY_BASE, &overlay);
    let opponents = bo::parse(&overlay).expect("roster");
    let actions = bo::parse_actions(&overlay).expect("actions");
    let clips = roster_clip_headers(|i| d.read_entry(i).ok());
    // The combat tick's clip rate `speed * divisor >> 3` rounds a negative
    // product toward zero (`0x801D4624`, `0x801D47B0`); no shipped speed is
    // negative, which the scope rows on those fix-ups rest on.
    assert!(
        actions.iter().all(|a| a.speed.iter().all(|&s| s >= 0)),
        "a clip speed below zero"
    );

    let state = Rc::new(Cell::new(0u32));
    let stream = state.clone();
    cpu.hook(RAND, move |r, _| {
        let next = stream.get().wrapping_mul(0x41C6_4E6D).wrapping_add(0x3039);
        stream.set(next);
        r.r[V0] = (next >> 16) & 0x7FFF;
    });
    // Draws, the impact pair, the banners, the camera glides, the voice lines.
    for va in [
        0x801D_6BB8,
        0x801D_4DF8,
        0x8005_67A8,
        0x801D_6910,
        0x801D_693C,
        0x801D_6968,
        0x801D_6994,
        0x8002_1248,
        0x8003_D53C,
        0x8001_A068,
    ] {
        cpu.stub(va, 0);
    }
    cpu.stub(0x8002_0DE0, SPARE);
    // The effect spawns `FUN_801D6E04(widget, template)`: the round SM's are
    // its result banners, logged by widget id.
    let in_round_sm = Rc::new(Cell::new(false));
    let banners: Rc<std::cell::RefCell<Vec<u16>>> = Rc::default();
    {
        let (on, log) = (in_round_sm.clone(), banners.clone());
        cpu.hook(0x801D_6E04, move |r, _| {
            if on.get() {
                log.borrow_mut().push(r.r[psx_retail_exec::A0] as u16);
            }
            r.r[V0] = SPARE;
        });
    }
    let clean = cpu.mem.clone();
    let gp = cpu.regs.r[psx_retail_exec::GP];

    let mut rng = Rng(0x4241_4B41);
    let (mut rounds, mut finishers, mut chains, mut crits, mut ko_draws) = (0, 0, 0, 0, 0);
    let mut flashes = 0;
    // Results raised: one banner standing / two words, player standing /
    // down (perfect, win, draw, lose).
    let mut results = [0u32; 4];
    let mut clocked = 0u32;
    let (mut pauses, mut paused_frames, mut paused_rumble) = (0u32, 0u32, 0u32);
    for scenario in 0..1700 {
        let player = rng.below(3) as usize;
        let opponent = 3 + rng.below(bo::OPPONENT_COUNT as u32 - 3) as usize;
        let seed = rng.next();
        let density = [2, 6, 12, 25, 60][rng.below(5) as usize];

        cpu.mem = clean.clone();
        cpu.regs.r[psx_retail_exec::GP] = gp;
        seat(&mut cpu, 0, player as u32, &clips[player]);
        seat(&mut cpu, 1, opponent as u32, &clips[opponent]);
        cpu.mem.wr32(0x8007_B888, BANK[0]);
        cpu.mem.wr32(0x8007_B840, BANK[1]);
        cpu.mem.wr32(0x801D_BF44, 100);
        cpu.mem.wr32(0x801D_BF78, 2);
        cpu.mem.wr32(PLAYER_COMMIT, u32::MAX);
        // The untouched flag the round setup raises (`DAT_801DBF24`), as the
        // port's fight opens with it.
        cpu.mem.wr32(0x801D_BF24, 1);
        cpu.mem.wr8(0x1F80_0393, 1);
        cpu.mem.wr8(0x1F80_037D, 8);
        state.set(seed);

        let mut f = BakaFight::from_tables(&opponents, &actions, player, opponent, seed)
            .expect("fight")
            .with_roster_clip_headers(clips.clone())
            // The pause menu's text, which the duel's menu edge waits on.
            .with_overlay_text(&overlay);
        // The round setup's stand (`0x801D005C..0x801D00F4`): the actors
        // at the port's X, which the pushes then step on both sides.
        for (slot, a) in ACTOR.iter().enumerate() {
            cpu.mem.wr16(a + 0x14, f.fighter_x(slot) as u16);
        }

        let mut last_hits = [0, 0];
        let mut was_raised = false;
        let mut port_clock = {
            let w = f.cabinet().retail_words();
            w.into_iter()
                .find(|w| w.0 == ROUND_TIMER)
                .map(|w| w.1)
                .unwrap()
        };
        let mut after = 0;
        // A third of the scenarios open the pause menu once, on the first
        // frame from `pause_at` the duel allows it, and close it again
        // `pause_len` frames later: the round SM's head runs through it.
        // HARNESS: from frame 1, once a combat tick body has stored the clip
        // rate `+0x6A` the selector reads (the harness seats it zeroed).
        let pause_at = (rng.below(3) == 0).then(|| 1 + rng.below(300));
        let pause_len = 1 + rng.below(40);
        let mut paused_for: Option<u32> = None;
        for frame in 0..2500 {
            let menu = legaia_engine_minigames::baka_cabinet::ST_PAUSE_3;
            let edge: u16 = if f.cabinet().state() == menu {
                let n = paused_for.get_or_insert(0);
                *n += 1;
                if *n > pause_len {
                    // The cancel mask's non-attack bit (`CABINET_CANCEL` is
                    // `0x21`, and `0x20` is an attack on the duel's edge).
                    0x01
                } else {
                    0
                }
            } else if paused_for.is_none()
                && pause_at.is_some_and(|p| frame >= p)
                && f.pause_ready()
            {
                pauses += 1;
                legaia_engine_minigames::baka_cabinet::CABINET_DUEL_MENU
            } else if rng.below(density) == 0 {
                [0x80, 0x20, 0x40][rng.below(3) as usize]
            } else {
                0
            };
            // HARNESS: the retail side runs the combat tick and the round SM
            // once a call on the step pinned at `1` (`0x1F800393` above), not
            // the frame driver's pacer, so the port runs its rules on the same
            // frames: one game frame a call on that step, its pacing left out.
            let outcome = f.frame_on_step(edge, 0, 0, 1);
            assert!(!outcome.exit);
            let port = port_row(&f, f.rng_state());

            // HARNESS: the cabinet SM that counts `DAT_801DC130` does not run
            // here; the combat ticks read the port cabinet's count for the
            // frame.
            cpu.mem.wr32(FRAMES, f.cabinet().frame_counter() as u32);
            cpu.mem.wr32(CABINET_STATE, f.cabinet().state());
            cpu.mem.wr32(0x801D_BF78, f.cabinet().match_phase() as u32);
            paused_frames += u32::from(f.cabinet().state() == menu);
            paused_rumble +=
                u32::from(f.cabinet().state() == menu && cpu.mem.rd32(RUMBLE[1]) as i32 > 0);
            cpu.mem.wr32(PAD_EDGE, u32::from(edge));
            banners.borrow_mut().clear();
            let clock_before = cpu.mem.rd32(ROUND_TIMER) as i32;
            for (entry, arg) in [(COMBAT, ACTOR[0]), (ROUND_SM, SM_ACTOR), (COMBAT, ACTOR[1])] {
                in_round_sm.set(entry == ROUND_SM);
                let stop = cpu.call(entry, &[arg]);
                in_round_sm.set(false);
                assert_eq!(stop, Stop::Returned, "frame {frame} entry {entry:#x}");
            }
            let retail = retail_row(&mut cpu, state.get());
            let at = format!(
                "scenario {scenario} player {player} opponent {opponent} density {density} frame {frame} edge {edge:#x} paused {paused_for:?} cabinet {:#x} phase {:?}",
                f.cabinet().state(),
                f.phase()
            );
            assert_eq!(retail, port, "{at}");
            // The result banners: the sub-state `DAT_801DBF84` against the
            // port's latch, and on the frame it rises the widgets the KO
            // checks spawn (`0x801D3864..0x801D39F0`) against the chrome's.
            let raised = cpu.mem.rd32(RESULT_LATCH) != 0;
            assert_eq!(raised, f.result_raised(), "{at}: the result latch");
            let spawned = banners.borrow().clone();
            if raised && !was_raised {
                let want: Vec<u16> = f.chrome().result_sprites().iter().map(|a| a.id).collect();
                assert_eq!(spawned, want, "{at}: the result banners");
                results[usize::from(spawned.len() == 2) + 2 * usize::from(retail.hp[0] <= 0)] += 1;
            } else {
                assert!(spawned.is_empty(), "{at}: banners {spawned:?}");
            }
            was_raised = raised;
            // The round clock: the round SM steps `DAT_801DBF88` on a frame
            // a seat is down or both are out (`0x801D3614..0x801D3668`); the
            // port's cabinet steps its timer on the frames its round is
            // decided.
            let timer = |f: &BakaFight| {
                f.cabinet()
                    .retail_words()
                    .into_iter()
                    .find(|w| w.0 == ROUND_TIMER)
                    .map(|w| w.1)
                    .unwrap()
            };
            let stepped = cpu.mem.rd32(ROUND_TIMER) as i32 != clock_before;
            assert_eq!(stepped, timer(&f) != port_clock, "{at}: the round clock");
            port_clock = timer(&f);
            clocked += u32::from(stepped);
            chains +=
                u32::from(retail.combo[0] > 1 || retail.combo[1] > 1 && last_hits != retail.combo);
            last_hits = retail.combo;
            crits += u32::from(cpu.mem.rd32(BLOCK + 0xA0) != 0);
            flashes += u32::from(retail.colour.iter().any(|c| c.1 != 0));
            if retail.down[0] || retail.down[1] {
                finishers += 1;
            }
            if retail.hp == [0, 0] {
                ko_draws += 1;
            }
            if !matches!(f.phase(), MatchPhase::Fighting) {
                if after == 0 {
                    rounds += 1;
                }
                after += 1;
                // A double KO's hold runs on as well: no seat is down, so
                // both still commit and the round SM books on into it.
                if after > TAIL {
                    break;
                }
            }
        }
    }
    assert!(rounds > 1000, "{rounds}");
    assert!(finishers > 1000, "{finishers}");
    assert!(chains > 0, "{chains}");
    assert!(crits > 0, "{crits}");
    assert!(flashes > 0, "the comeback critical never flashed");
    // No generated round lets the player win untouched, so PERFECT!! (the
    // first) does not come up.
    assert!(
        results[1..].iter().all(|&n| n > 50),
        "results raised {results:?}"
    );
    assert!(clocked > 1000, "round clock frames {clocked}");
    // The pause menu opened and held, some of it over a hit's rumble.
    assert!(
        pauses > 200 && paused_frames > 2000,
        "{pauses} pauses, {paused_frames} frames"
    );
    assert!(paused_rumble > 0, "no pause ran a rumble level down");
    assert!(ko_draws > 2000, "double KO frames {ko_draws}");
    eprintln!(
        "rounds {rounds} finishers {finishers} chains {chains} crits {crits} double KO frames {ko_draws} pauses {pauses} ({paused_frames} frames, {paused_rumble} with rumble)"
    );
}

/// The round score `FUN_801D2A28` over the disc's two bonus tables, against
/// `baka_round_score`, at every combo and health the HUD can show.
#[test]
fn a_round_win_scores_as_retail_scores() {
    differential!(prot(976, 0x801D_2A28));
    use legaia_engine_minigames::baka_fighter::{BakaScoreTables, baka_round_score};
    let (Some(mut cpu), Some(d)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let overlay = d.read_entry(976).expect("PROT 0976");
    cpu.mem.load(OVERLAY_BASE, &overlay);
    cpu.stub(0x8005_67A8, 0);
    let t = BakaScoreTables::from_overlay(&overlay).expect("tables");
    const COMBO: u32 = 0x801D_BEC8;
    const ROW_COMBO: u32 = 0x801D_BED8;
    const ROW_BONUS: u32 = 0x801D_BEDC;
    const HP: u32 = 0x801D_BFC4;
    for combo in 0..40 {
        for hp in (0..=0xC80).step_by(7).chain([0xC80]) {
            cpu.mem.wr32(COMBO, combo as u32);
            cpu.mem.wr32(HP, hp as u32);
            cpu.mem.wr32(ROW_COMBO, 0);
            cpu.mem.wr32(ROW_BONUS, 0);
            assert_eq!(cpu.call(0x801D_2A28, &[]), Stop::Returned);
            let g = baka_round_score(combo, &t.combo_bonus, hp, &t.health_bonus);
            assert_eq!(
                (
                    cpu.mem.rd32(ROW_COMBO) as i32,
                    cpu.mem.rd32(ROW_BONUS) as i32
                ),
                (g.combo_gain, g.bonus_gain),
                "combo {combo} hp {hp}"
            );
        }
    }
}

/// The round SM's head (`0x801D3468..0x801D3534`) against
/// `baka_fighter::round_sm_head`: the match phase `DAT_801DBF78` at `0`
/// (teardown: the SM raises its own retire bit `+0x10 |= 8`), at `1`
/// (paused: nothing), and at any other value the rumble prologue, then the
/// duel-state gate on a cabinet state other than `0x64` - the pause menu
/// `0xBF`, the round setup and banners, the result screens. Each case starts
/// from random rumble levels (negative ones included, which the prologue
/// floors), a random frame step and random actor flags.
#[test]
fn the_round_sms_head_gates_as_retail_does() {
    use legaia_engine_minigames::baka_fighter::{RoundSmHead, round_sm_head};
    differential!(prot(976, ROUND_SM));
    let (Some(mut cpu), Some(d)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    cpu.mem
        .load(OVERLAY_BASE, &d.read_entry(976).expect("PROT 0976"));
    // Nothing past the gate may run: a call out of the head is a failure.
    cpu.stub_outside = Some((OVERLAY_BASE, 0x8020_0000));
    let clean = cpu.mem.clone();
    let mut rng = Rng(0x4845_4144);
    let mut seen = [0u32; 3];
    for case in 0..20_000 {
        cpu.mem = clean.clone();
        let phase = match rng.below(5) {
            0 => 0,
            1 => 1,
            2 => 2,
            3 => rng.next() as i32,
            _ => -(rng.below(4) as i32) - 1,
        };
        let cabinet = match rng.below(4) {
            0 => 0xBF,
            1 => 0x32 + rng.below(7),
            2 => 0x64,
            _ => rng.below(0x200),
        };
        let step = 1 + rng.below(4) as i32;
        let flags = rng.next() & !8;
        let start = [0, 1].map(|_| rng.below(600) as i32 - 200);
        let mut want = start;
        let port = round_sm_head(phase, cabinet, &mut want, step);
        if port == RoundSmHead::Body {
            // The body is the whole-rounds walk's.
            continue;
        }
        for (a, v) in RUMBLE.iter().zip(start) {
            cpu.mem.wr32(*a, v as u32);
        }
        cpu.mem.wr32(0x801D_BF78, phase as u32);
        cpu.mem.wr32(CABINET_STATE, cabinet);
        cpu.mem.wr8(0x1F80_0393, step as u8);
        cpu.mem.wr32(SM_ACTOR + 0x10, flags);
        let at =
            format!("case {case} phase {phase} cabinet {cabinet:#x} step {step} rumble {start:?}");
        assert_eq!(cpu.call(ROUND_SM, &[SM_ACTOR]), Stop::Returned, "{at}");
        let got = RUMBLE.map(|a| cpu.mem.rd32(a) as i32);
        assert_eq!(got, want, "{at}: rumble");
        let retired = cpu.mem.rd32(SM_ACTOR + 0x10);
        let want_flags = if port == RoundSmHead::Retire {
            flags | 8
        } else {
            flags
        };
        assert_eq!(retired, want_flags, "{at}: actor flags ({port:?})");
        seen[match port {
            RoundSmHead::Retire => 0,
            RoundSmHead::Idle if phase == 1 => 1,
            _ => 2,
        }] += 1;
    }
    assert!(seen.iter().all(|&n| n > 1000), "{seen:?}");
}

/// The round SM's body on an undecided exchange (the resolver `FUN_801D3A14`
/// answering `-1`), from random seats: the facing order
/// (`0x801D353C..0x801D357C`) over actor X pairs either way round and equal,
/// against `baka_fighter::facing_flags`; the round clock
/// (`0x801D3614..0x801D3668`) against `baka_fighter::round_clock_steps`; the
/// HP floor (`0x801D3824..0x801D3838`); and the result-banner tail
/// (`0x801D3864..0x801D39F0`) against `baka_fighter_chrome::round_result`,
/// `result_banner_spawns` and `result_xa`, the PERFECT!! arm included,
/// which no generated round in the whole-rounds walk reaches. The
/// developer-trace word `DAT_801DBF94` is dealt too: its three traces
/// (`0x801D35AC..0x801D3614`, `0x801D3680..0x801D3698`) print and change
/// nothing the port keeps.
#[test]
fn the_round_sms_body_faces_clocks_and_bannering_as_retail_does() {
    use legaia_engine_minigames::baka_fighter::{facing_flags, round_clock_steps};
    use legaia_engine_minigames::baka_fighter_chrome::{
        result_banner_spawns, result_xa, round_result,
    };
    differential!(prot(976, ROUND_SM));
    let (Some(mut cpu), Some(d)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    cpu.mem
        .load(OVERLAY_BASE, &d.read_entry(976).expect("PROT 0976"));
    // The undecided exchange: nothing books, so the impact, damage and
    // critical calls stay off; any other call out of the overlay fails.
    cpu.stub_outside = Some((OVERLAY_BASE, 0x8020_0000));
    cpu.stub(0x801D_3A14, u32::MAX);
    let traces = Rc::new(Cell::new(0u32));
    {
        let t = traces.clone();
        cpu.hook(0x8001_A068, move |_, _| t.set(t.get() + 1));
    }
    let xa: Rc<std::cell::RefCell<Vec<[u32; 3]>>> = Rc::default();
    {
        let log = xa.clone();
        cpu.hook(0x8003_D53C, move |r, _| {
            use psx_retail_exec::{A0, A2};
            log.borrow_mut().push([r.r[A0], r.r[A1], r.r[A2]]);
        });
    }
    let banners: Rc<std::cell::RefCell<Vec<u16>>> = Rc::default();
    {
        let log = banners.clone();
        cpu.hook(0x801D_6E04, move |r, _| {
            log.borrow_mut().push(r.r[psx_retail_exec::A0] as u16);
            r.r[V0] = SPARE;
        });
    }
    use psx_retail_exec::A1;
    const TRACE_WORD: u32 = 0x801D_BF94;
    const UNTOUCHED: u32 = 0x801D_BF24;
    let clean = cpu.mem.clone();
    let mut rng = Rng(0x4641_4345);
    let (mut crossed, mut level, mut clocked, mut traced) = (0u32, 0u32, 0u32, 0u32);
    let mut results = [0u32; 4];
    for case in 0..20_000 {
        cpu.mem = clean.clone();
        let hp = [0, 1].map(|_| match rng.below(4) {
            0 => 0,
            1 => -(rng.below(300) as i32) - 1,
            _ => 1 + rng.below(0xC80) as i32,
        });
        let latched = [0, 1].map(|_| rng.below(4) == 0);
        let x = [0, 1].map(|_| match rng.below(8) {
            0 => 0,
            _ => rng.next() as i16,
        });
        let x = if rng.below(8) == 0 { [x[0], x[0]] } else { x };
        let untouched = rng.below(2) == 0;
        let latch = if rng.below(3) == 0 {
            1 + rng.below(3)
        } else {
            0
        };
        let trace = [0, 0, 1, 2][rng.below(4) as usize];
        let step = 1 + rng.below(4);
        let clock = rng.below(0xB5);
        for slot in 0..2u32 {
            let b = BLOCK + slot * STRIDE;
            let a = ACTOR[slot as usize];
            cpu.mem.wr32(b + 0x8, hp[slot as usize] as u32);
            cpu.mem.wr32(b + 0x2C, u32::from(latched[slot as usize]));
            cpu.mem.wr32(b + 0x28, rng.below(2));
            cpu.mem.wr16(a + 0x14, x[slot as usize] as u16);
            // A trace reads each seat's action table (`+0x48`).
            cpu.mem.wr32(a + 0x48, BANK[slot as usize]);
            cpu.mem.wr32(0x801D_BFA0 + slot * 4, a);
        }
        cpu.mem.wr32(0x801D_BF78, 2);
        cpu.mem.wr32(CABINET_STATE, 100);
        cpu.mem.wr8(0x1F80_0393, step as u8);
        cpu.mem.wr32(RESULT_LATCH, latch);
        cpu.mem.wr32(UNTOUCHED, u32::from(untouched));
        cpu.mem.wr32(TRACE_WORD, trace);
        cpu.mem.wr32(ROUND_TIMER, clock);
        traces.set(0);
        xa.borrow_mut().clear();
        banners.borrow_mut().clear();
        let at = format!(
            "case {case} hp {hp:?} latched {latched:?} x {x:?} untouched {untouched} latch {latch} trace {trace} step {step}"
        );
        assert_eq!(cpu.call(ROUND_SM, &[SM_ACTOR]), Stop::Returned, "{at}");

        let facing = [0, 1].map(|s| cpu.mem.rd32(BLOCK + s * STRIDE + 0x28) != 0);
        assert_eq!(facing, facing_flags(x), "{at}: facing");
        crossed += u32::from(x[0] >= x[1]);
        let stepped = cpu.mem.rd32(ROUND_TIMER) != clock;
        assert_eq!(stepped, round_clock_steps(latched, hp), "{at}: round clock");
        if stepped {
            assert_eq!(cpu.mem.rd32(ROUND_TIMER), clock + step, "{at}: clock step");
        }
        clocked += u32::from(stepped);
        let floored = [0, 1].map(|s| cpu.mem.rd32(BLOCK + s * STRIDE + 0x8) as i32);
        assert_eq!(floored, hp.map(|h| h.max(0)), "{at}: HP floor");
        level += u32::from(hp.iter().any(|&h| h < 0));
        // The tail, gated by the sub-state.
        let want = (latch == 0).then(|| round_result(hp, untouched)).flatten();
        let spawned = banners.borrow().clone();
        let cued = xa.borrow().clone();
        match want {
            Some(r) => {
                let ids: Vec<u16> = result_banner_spawns(r, true).iter().map(|s| s.0).collect();
                assert_eq!(spawned, ids, "{at}: banners ({r:?})");
                let c = result_xa(r);
                assert_eq!(
                    cued,
                    vec![[u32::from(c.clip), u32::from(c.chan), u32::from(c.dur)]],
                    "{at}: announcer ({r:?})"
                );
                assert_ne!(cpu.mem.rd32(RESULT_LATCH), 0, "{at}: latch raised");
                results[r as usize] += 1;
            }
            None => {
                assert!(
                    spawned.is_empty() && cued.is_empty(),
                    "{at}: {spawned:?} {cued:?}"
                );
                assert_eq!(cpu.mem.rd32(RESULT_LATCH), latch, "{at}: latch held");
            }
        }
        assert_eq!(traces.get(), if trace != 0 { 4 } else { 0 }, "{at}: traces");
        traced += u32::from(trace != 0);
    }
    assert!(crossed > 1000, "{crossed}");
    assert!(level > 1000 && clocked > 1000 && traced > 1000);
    assert!(results.iter().all(|&n| n > 300), "results {results:?}");
}
