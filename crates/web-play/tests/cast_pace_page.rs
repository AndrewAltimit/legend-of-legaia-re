//! The cast speed controls on the play page's own frame path: every cast
//! they cover, watched through, doubled and skipped, leaves the same fight.
//!
//! Player Seru magic and summons (`0x81..=0xA0`) are cast from the party, the
//! capture-class specials by the monsters whose AI or record casts them. Each
//! cast runs three times off one seed:
//!
//! * watched - no press,
//! * doubled - Cross a moment into the cast,
//! * skipped - Triangle there instead (and again after a fall brought the
//!   picture back).
//!
//! The three are compared on the same sim tick just past the cast's end: the
//! host-trace sample (the `rand()` state, the action context, the roster with
//! its MP, spell levels and experience, the flags, the camera globals), every
//! battle seat's whole record, every status, the module state and the HUD's
//! own rows. The skip's landing is measured against the watched run's
//! numerals: shown again ahead of the last of them, and not long before.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset. CI runs without disc data.

#![cfg(not(target_arch = "wasm32"))]

use legaia_engine_battle::monster_catalog::{FormationSlot, catalog_from_monster_archive};
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_system::input::PadButton;
use legaia_web_play::runtime::LegaiaRuntime;

/// The image, read once for every part running side by side.
fn disc_bytes() -> Option<&'static [u8]> {
    static DISC: std::sync::OnceLock<Option<Vec<u8>>> = std::sync::OnceLock::new();
    let disc = DISC.get_or_init(|| std::fs::read(std::env::var_os("LEGAIA_DISC_BIN")?).ok());
    if disc.is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
    }
    disc.as_deref()
}

/// A cold page per run: a relaunch on a used one carries its counters, its
/// roster's spell experience and its frame clocks into the next fight.
fn cold_page(disc: &[u8]) -> LegaiaRuntime {
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(disc.to_vec(), String::new())
        .unwrap_or_else(|_| panic!("the disc does not load"));
    rt
}

/// The casters of the capture-class ids: `(action id, monster id)`. The
/// per-monster AI switch's casts and the records' own magic slots; an id none
/// of them names takes `0` and is cast by the scene's first monster.
const ENEMY_CASTS: &[(u8, u16)] = &[
    (0x50, 0x07),
    (0x51, 0x04),
    (0x52, 0x06),
    (0x53, 0x0F),
    (0x55, 0x4B),
    (0x56, 0x4B),
    (0x5A, 0x62),
    (0x5D, 0x8B),
    (0x5E, 0x8B),
    (0x60, 0x54),
    (0x6F, 0x09),
    (0x71, 0x39),
    (0x72, 0x6B),
    (0x73, 0x59),
    (0x75, 0x99),
    (0x77, 0x9F),
    (0x79, 0xA2),
    (0x7A, 0xA3),
    (0x7B, 0xA4),
    (0xA1, 0xB6),
    (0xA5, 0xB5),
    (0xA6, 0xA6),
    (0xAC, 0xB4),
    (0xAD, 0xB4),
    (0xAE, 0xA9),
    (0xAF, 0xA8),
    (0xB3, 0xB3),
    (0xB5, 0xA7),
    (0xB6, 0xB5),
    (0xB7, 0xB4),
    (0xB9, 0xAD),
    (0xBA, 0x89),
];

/// A cast to run.
#[derive(Debug, Clone, Copy)]
struct Cast {
    spell: u8,
    /// `None` for the party's, the casting monster otherwise.
    monster: Option<u16>,
    /// The victims' HP, so a run can be made to fell one.
    target_hp: u16,
}

fn enter(rt: &mut LegaiaRuntime, c: Cast) {
    let _ = rt.play_abandon_opening_chain();
    rt.enter_field("map01").expect("enter map01");
    let _ = rt.cheat_apply("level", 99.0, "");
    let _ = rt.cheat_apply("restore", 0.0, "");
    assert!(rt.debug_seed_rng(0x1234_5678));
    assert!(rt.debug_seed_formation(0));
    match c.monster {
        None => assert!(rt.debug_seed_inflight_cast(0, c.spell, 3)),
        Some(id) => {
            let host = rt.scene_host.host_mut().expect("host");
            if id != 0 {
                let archive = host
                    .index
                    .entry_bytes(legaia_engine_session::battle_stage::MONSTER_ARCHIVE_PROT_INDEX)
                    .expect("monster archive");
                host.world.tables.monster_catalog = catalog_from_monster_archive(&archive, &[id]);
                for f in host.world.tables.formation_table.by_id.values_mut() {
                    f.slots = vec![FormationSlot::new(id)];
                }
            }
            let seat = host.world.party.party_count;
            assert!(rt.debug_seed_monster_cast(seat, c.spell, true));
        }
    }
    assert!(rt.debug_force_battle(-1), "no formation on map01");
}

/// The battle VRAM image the page uploads: the modules' scrollers and
/// recolours write it.
fn vram_hash(rt: &LegaiaRuntime) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    if let Some(b) = rt.battle_render.as_ref() {
        b.vram.as_bytes().hash(&mut h);
    }
    h.finish()
}

/// The fight on this tick, with the pad (which the runs do not share) and
/// the counters a relaunch carries on left out.
fn digest(rt: &LegaiaRuntime) -> Vec<(&'static str, String)> {
    let session = rt.scene_host.session().expect("session");
    let t = legaia_engine_session::host_trace::sample(session);
    let w = &session.host.world;
    let seats: Vec<String> = w
        .actors
        .iter()
        .take(8)
        .map(|a| {
            format!(
                "{:?} at {:?} anim {:?}",
                a.battle,
                (
                    a.move_state.world_x,
                    a.move_state.world_y,
                    a.move_state.world_z
                ),
                a.battle_animation.as_ref().map(|p| p.current_frame()),
            )
        })
        .collect();
    let statuses: Vec<String> = (0..8)
        .map(|s| format!("{:?}", w.battle.status_effects.statuses(s)))
        .collect();
    vec![
        ("mode", t.mode),
        ("rng", format!("{:#010x}", t.rng)),
        ("actors", format!("{:?}", t.actors)),
        ("camera", format!("{:?}", t.cam)),
        ("flags", t.flags.to_string()),
        ("party", t.party.to_string()),
        ("bag", t.bag.to_string()),
        ("action context", t.battle.to_string()),
        ("seats", seats.join("\n")),
        ("bodies", format!("{:?}", t.battle_bodies)),
        ("stage", t.battle_stage.to_string()),
        ("battle VRAM", vram_hash(rt).to_string()),
        ("statuses", statuses.join(" ")),
        (
            "battle camera",
            format!("{:?}", w.battle.camera.as_ref().map(|c| c.pose())),
        ),
        (
            "module",
            format!(
                "{:?} {:?} {} fades {:?}",
                w.casting.module_cam,
                w.casting.summon_actor_slot,
                w.casting.module_phase,
                w.screen_fade_draws(),
            ),
        ),
        (
            "audio level",
            format!(
                "{:?}",
                rt.scene_host
                    .director()
                    .map(|d| (d.duck_level(), d.duck_target()))
            ),
        ),
        ("numerals", format!("{:?}", rt.battle_hud.popups)),
    ]
}

/// What a run does with the pad.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Watch {
    Through,
    Doubled,
    /// Triangle once, and again after a fall brought the picture back.
    Skipped,
    /// Triangle whenever it would do something.
    Hurried,
}

#[derive(Debug, Default)]
struct Run {
    /// Display steps from the cast's first state to its end.
    steps: u32,
    /// Sim ticks over the same stretch.
    ticks: u64,
    /// The ticks past the end, `(tick, digest)`.
    tail: Vec<(u64, Vec<(&'static str, String)>)>,
    /// Ticks an HP or a numeral moved on.
    hits: Vec<u64>,
    /// Ticks a seat fell on.
    falls: Vec<u64>,
    /// The ticks the picture came back on.
    landings: Vec<u64>,
    /// The stretches run undrawn, `(last tick shown, first tick shown)`.
    black: Vec<(u64, u64)>,
    /// Display steps with the picture up from the first landing to the cast's
    /// end, and the black ones among them.
    after: u32,
    after_black: u32,
    /// Steps each line of text was up and drawn: the top banner, the bar.
    lines: [u32; 2],
    /// Steps drawn since the last hit.
    since_hit: u32,
    /// `true` once the cast was seen to end.
    ended: bool,
}

fn frame_of(rt: &LegaiaRuntime) -> u64 {
    rt.scene_host.session().expect("session").frames
}

fn run(disc: &[u8], c: Cast, watch: Watch) -> Run {
    let rt = &mut cold_page(disc);
    enter(rt, c);
    let mut out = Run::default();
    let mut began: Option<u64> = None;
    let mut hp: Vec<u16> = Vec::new();
    let mut numerals = 0;
    let mut last_at = 0u64;
    let mut since_press = 0u32;
    for _ in 0..9000u32 {
        // One display step: the press is a fresh edge, held four steps.
        let button = match watch {
            Watch::Through => 0,
            Watch::Doubled => PadButton::Cross.mask(),
            Watch::Skipped | Watch::Hurried => PadButton::Triangle.mask(),
        };
        let pace = rt.scene_host.session().expect("session").cast_pace();
        let can = match watch {
            Watch::Through => false,
            Watch::Doubled => pace.hint().is_some_and(|h| !h.double && out.steps < 60),
            Watch::Skipped => pace.can_skip() && out.landings.is_empty(),
            Watch::Hurried => pace.can_skip(),
        };
        since_press += 1;
        let edge = if began.is_some() && can && out.steps > 10 && since_press > 8 {
            since_press = 0;
            button
        } else {
            0
        };
        let held = if since_press < 4 { button } else { 0 };
        rt.frame_ticks(1, edge, held).expect("tick");
        let now = frame_of(rt);
        let host = rt.scene_host.host_mut().expect("host");
        let w = &mut host.world;
        let in_battle = w.mode == SceneMode::Battle;
        let v = w.cast_pace_view();
        let state = v.action_state.unwrap_or(0xFF);
        let casting = (0x28..=0x38).contains(&state)
            || (0x6E..=0x71).contains(&state)
            || [0x50, 0x51].contains(&state);
        let Some(start) = began else {
            if in_battle && state == 0x28 {
                began = Some(now);
                let monsters = usize::from(w.party.party_count);
                for (i, a) in w.actors.iter_mut().enumerate().take(8) {
                    if a.battle.hp == 0 {
                        continue;
                    }
                    let victim = (i < monsters) == c.monster.is_some();
                    let hp = if victim { c.target_hp } else { 9999 };
                    (a.battle.hp, a.battle.max_hp) = (hp, 9999.max(hp));
                }
                w.rng_state = 0x0BAD_5EED;
                hp = w.actors.iter().take(8).map(|a| a.battle.hp).collect();
                numerals = rt.battle_hud.popup_ring.cursor;
            }
            continue;
        };
        let at = now - start;
        let shown_before = std::mem::replace(&mut last_at, at);
        if !out.ended {
            out.steps += 1;
            out.ticks = at;
        }
        let h: Vec<u16> = w.actors.iter().take(8).map(|a| a.battle.hp).collect();
        let fell = h.iter().zip(&hp).any(|(n, o)| *n == 0 && *o != 0);
        let n = rt.battle_hud.popup_ring.cursor;
        if h != hp || n != numerals {
            out.hits.push(at);
            out.since_hit = 0;
        }
        if fell {
            out.falls.push(at);
        }
        (hp, numerals) = (h, n);
        // Landed: full black with nothing left to run under it.
        let pace = rt.scene_host.session().expect("session").cast_pace();
        if !out.ended {
            let drawn = pace.curtain() < 0.35;
            if !out.landings.is_empty() && (pace.active() || pace.curtain() == 1.0) {
                out.after += u32::from(pace.curtain() < 1.0);
                out.after_black += u32::from(pace.curtain() == 1.0);
            }
            out.since_hit += u32::from(drawn);
            for (bit, n) in out.lines.iter_mut().enumerate() {
                *n += u32::from(drawn && v.lines >> bit & 1 != 0);
            }
        }
        if pace.curtain() == 1.0 {
            out.black.push((shown_before, at));
            if !pace.undrawn() {
                out.landings.push(at);
            }
        }
        if !casting || !in_battle {
            out.ended = true;
        }
        if out.ended {
            out.tail.push((at, digest(rt)));
            if out.tail.len() >= 4 {
                break;
            }
        }
    }
    out
}

/// Where two runs part on a tick both ended on.
fn parted(a: &Run, b: &Run) -> Option<String> {
    for (t, db) in &b.tail {
        if let Some((_, da)) = a.tail.iter().find(|(ta, _)| ta == t) {
            let diff: Vec<String> = da
                .iter()
                .zip(db)
                .filter(|(x, y)| x != y)
                .map(|(x, y)| {
                    let at = x.1.bytes().zip(y.1.bytes()).position(|(p, q)| p != q);
                    let cut = |s: &str| {
                        let i = at.unwrap_or(0).saturating_sub(30);
                        s.chars().skip(i).take(90).collect::<String>()
                    };
                    format!("{}: ..{}.. / ..{}..", x.0, cut(&x.1), cut(&y.1))
                })
                .collect();
            return (!diff.is_empty()).then(|| diff.join("; "));
        }
    }
    Some(format!(
        "no shared tick past the end: {:?} / {:?}",
        a.tail.iter().map(|t| t.0).collect::<Vec<_>>(),
        b.tail.iter().map(|t| t.0).collect::<Vec<_>>()
    ))
}

/// The longest a skipped cast may be on screen past its landing, in display
/// steps.
const SHOWN_LIMIT: u32 = 330;

/// Undrawn stretches with their frame seams joined.
fn merged(black: &[(u64, u64)]) -> Vec<(u64, u64)> {
    let mut out: Vec<(u64, u64)> = Vec::new();
    for &(a, b) in black {
        match out.last_mut() {
            Some(l) if l.1 == a => l.1 = b,
            _ => out.push((a, b)),
        }
    }
    out
}

/// How many tests each sweep is dealt over, cast by cast. As one test each
/// the two ran on for minutes after the rest of the crate's had finished.
const PARTS: usize = 8;

/// The casts of one part, every [`PARTS`]th from `part` on.
fn sweep(part: usize, casts: &[Cast]) {
    use legaia_engine_cast::cast_skip_point::{CastPacing, cast_pacing, shown_point};
    let Some(disc) = disc_bytes() else {
        return;
    };
    let mut failures = Vec::new();
    let dealt = casts.iter().skip(part).step_by(PARTS);
    assert!(dealt.len() > 0, "part {part} of {} is empty", casts.len());
    for (i, &c) in dealt.enumerate() {
        let through = run(disc, c, Watch::Through);
        let doubled = run(disc, c, Watch::Doubled);
        let skipped = run(disc, c, Watch::Skipped);
        let hurried = run(disc, c, Watch::Hurried);
        eprintln!(
            "[{:#04x} by {:?} hp {}] {} ticks: watched {} steps, doubled {}, skipped {}, \
             hurried {}; after landing {} shown {} black (black {:?}, hits {:?}, falls {:?}, \
             lines {:?} / {:?})",
            c.spell,
            c.monster,
            c.target_hp,
            through.ticks,
            through.steps,
            doubled.steps,
            skipped.steps,
            hurried.steps,
            skipped.after,
            skipped.after_black,
            merged(&skipped.black),
            through.hits,
            through.falls,
            through.lines,
            skipped.lines,
        );
        let mut fail = |what: String| failures.push(format!("{:#04x}: {what}", c.spell));
        // No monster casts these two: the stand-in has not the clip their
        // bodies wait for, and the fight stands whatever is pressed.
        if matches!(c.spell, 0xA2 | 0xA3) {
            continue;
        }
        if !through.ended {
            fail("the watched cast did not end".into());
            continue;
        }
        // Two watched runs agree, so a difference below is the pace's.
        if i == 0
            && let Some(d) = parted(&through, &run(disc, c, Watch::Through))
        {
            fail(format!("HARNESS, two watched runs part: {d}"));
            continue;
        }
        for (what, r) in [
            ("doubled", &doubled),
            ("skipped", &skipped),
            ("hurried", &hurried),
        ] {
            if let Some(d) = parted(&through, r) {
                fail(format!("{what}: {d}"));
            }
        }
        if doubled.steps * 10 > through.steps * 6 {
            fail(format!("doubled took {}", doubled.steps));
        }
        if !matches!(cast_pacing(c.spell), Some(CastPacing::Skippable(_))) {
            continue;
        }
        let black = merged(&skipped.black);
        let Some(&(_, landed)) = black.first() else {
            fail("the skip never landed".into());
            continue;
        };
        // A fall ahead of the landing point stops the skip first.
        let early = through.falls.iter().any(|t| t.abs_diff(landed) <= 1);
        let landed = if early {
            black.get(1).map_or(landed, |b| b.1)
        } else {
            landed
        };
        // Nothing a player must see falls in the black: a fall ever, a hit
        // past the landing. Jedo's bodies have burst before its HP store.
        let store_is_late = shown_point(c.spell).is_some();
        let hidden = |t: &u64| black.iter().any(|(a, b)| a < t && t < b);
        if !store_is_late {
            for t in through.falls.iter().filter(|t| hidden(t)) {
                fail(format!("a fall on {t} went unseen: {black:?}"));
            }
            for t in through.hits.iter().filter(|t| **t > landed && hidden(t)) {
                fail(format!("a hit on {t} went unseen: {black:?}"));
            }
            // Dead End Crisis stands the fallen party on 1 HP as it ends the
            // fight: the last HP store is no hit.
            let restored = matches!(c.spell, 0xA1 | 0xB4);
            if !through.hits.is_empty() && !restored && skipped.since_hit < 60 {
                fail(format!("the total stood {} steps", skipped.since_hit));
            }
        }
        for (w, k) in through.lines.iter().zip(&skipped.lines) {
            // A line up as the cast hands over is read past it.
            if *w > 60 && *k < 60 {
                fail(format!("a line stood {k} steps of {w}"));
            }
        }
        if skipped.after > SHOWN_LIMIT {
            fail(format!("{} steps shown past the landing", skipped.after));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn player_summons(part: usize) {
    let casts: Vec<Cast> = (0x81u8..=0xA0)
        .filter(|&s| s != 0x98)
        .flat_map(|spell| {
            [60000, 400].map(|target_hp| Cast {
                spell,
                monster: None,
                target_hp,
            })
        })
        .collect();
    sweep(part, &casts);
}

fn enemy_specials(part: usize) {
    let casts: Vec<Cast> = legaia_engine_cast::cast_skip_point::paced_casts()
        .filter(|s| !(0x81..=0xA0).contains(s))
        .flat_map(|spell| {
            [9999, 30].map(|target_hp| Cast {
                spell,
                monster: Some(ENEMY_CASTS.iter().find(|c| c.0 == spell).map_or(0, |c| c.1)),
                target_hp,
            })
        })
        .collect();
    sweep(part, &casts);
}

/// One test a part, and a count of them the compiler holds to [`PARTS`].
macro_rules! parts {
    ($sweep:ident: $($name:ident = $part:literal),+ $(,)?) => {
        $(#[test]
        fn $name() {
            $sweep($part);
        })+
        const _: () = assert!([$($part),+].len() == PARTS);
    };
}

mod every_player_summon_is_the_same_fight_at_any_pace {
    use super::*;
    parts!(player_summons: part_0 = 0, part_1 = 1, part_2 = 2, part_3 = 3,
        part_4 = 4, part_5 = 5, part_6 = 6, part_7 = 7);
}

mod every_covered_enemy_special_is_the_same_fight_at_any_pace {
    use super::*;
    parts!(enemy_specials: part_0 = 0, part_1 = 1, part_2 = 2, part_3 = 3,
        part_4 = 4, part_5 = 5, part_6 = 6, part_7 = 7);
}
