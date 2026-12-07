//! Disc-gated sweep: every monster's special attacks animate.
//!
//! One synthetic fight per (monster, castable spell): a sturdy three-member
//! party against a lone copy of the monster with its real record and real
//! action clips, the monster's next turn seeded to cast the spell
//! (`BattleState::forced_monster_cast`). The oracle per cast: while the
//! monster is the acting actor, the clips it commits include at least one
//! non-idle, non-walk entry whose keyframes actually move, and the player
//! advances through it.
//!
//! Skip-passes without `LEGAIA_DISC_BIN` or the extracted archive.

use std::path::PathBuf;

use legaia_actor_formats::monster_archive::{self, MonsterAnimation};
use legaia_engine_battle::monster_catalog::{
    FormationDef, FormationSlot, FormationTable, catalog_from_monster_archive,
};
use legaia_engine_core::world::{Actor, CASTER_STAGE_TICK_LIMIT, World};
use legaia_engine_mode::mode::SceneMode;

fn archive() -> Option<Vec<u8>> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return None;
    }
    let mut dirs = Vec::new();
    if let Some(d) = std::env::var_os("LEGAIA_EXTRACTED_DIR") {
        dirs.push(PathBuf::from(d).join("PROT"));
    }
    dirs.push(PathBuf::from("../../extracted/PROT"));
    dirs.push(PathBuf::from("extracted/PROT"));
    for d in dirs {
        if let Ok(bytes) = std::fs::read(d.join("0867_battle_data.BIN")) {
            return Some(bytes);
        }
    }
    eprintln!("[skip] extracted PROT 0867 missing");
    None
}

/// PROT 0898, the battle-action overlay: the move-power table a cast's
/// homing flight flies on and the spell clip / shot pairs.
fn overlay_0898() -> Option<Vec<u8>> {
    let mut dirs = Vec::new();
    if let Some(d) = std::env::var_os("LEGAIA_EXTRACTED_DIR") {
        dirs.push(PathBuf::from(d).join("PROT"));
    }
    dirs.push(PathBuf::from("../../extracted/PROT"));
    dirs.push(PathBuf::from("extracted/PROT"));
    dirs.into_iter()
        .find_map(|d| std::fs::read(d.join("0898_xxx_dat.BIN")).ok())
}

/// How long the capture band may hold before the sweep reads it as the
/// stage guard rather than a choreography. PROT 0954's body is longer than
/// the guard even with the wheel stopped at once: its arms count down
/// `0x40 + 0x80 + 0x40 + 0x80` ticks before the spin, the deceleration
/// alone drains `scalar << 9` at `2 * scalar` a tick, and the landing,
/// banner and outcome arms add `0x20 + 0x40 + 0x80` more.
///
/// PROT 0966 (Cort's Evil Seru Magic) is longer again, by its own countdown:
/// arm 0 seeds the module word `0x801FA464` with `0x40` (`0x801F6B84`) and
/// its gated arms 1..=4 and 10..=27 re-arm it by `0xE0`, `0x40` x3, `0x80` x6
/// (arms 10..15), `0x40` x2, `0x80`, `0x70`, `0xB4`, `0xC0`, `0x100`,
/// `0x180`, `0x80` x2, `0x100`, `0x80` - every one drained by the bare frame
/// step, arm 28 the last gate - for 3268 ticks in all. The capture band
/// holding 3269 ticks is that choreography, not the stage guard.
/// PROT 0957's Death Game with no pad: the deal, thirteen swaps and the timer's
/// pick run this long as a choreography, measured on the sweep's own run.
const DEATH_GAME_TICKS: u32 = 1095;
const EVIL_SERU_MAGIC_TICKS: u32 = 3268;
/// PROT 0966's owning entry.
const EVIL_SERU_MAGIC_ENTRY: u32 = 966;
/// PROT 0965 (the evolved Cort's Doomsday) by its own countdown too: the word
/// `0x801F8370` seeded `0x20` by arm 0 and re-armed `0x40` x3, `0x100`,
/// `0xC0`, `0x100` x3, `0x80`, `0x40`, `0x80` by arms 1..=11, each drained by
/// the bare frame step, and arm `0x0C` drains the last `0x80` before its row
/// settle - 1888 ticks of choreography.
const DOOMSDAY_TICKS: u32 = 1888;
/// PROT 0965's owning entry.
const DOOMSDAY_ENTRY: u32 = 965;
/// PROT 0957's Thunder Storm by its own words: `0x600 + 0x400 + 0x100 + 0x800 +
/// 0x200` drained `8` a vsync, then the fade word's `0x1000` at `16` a vsync.
const THUNDER_STORM_TICKS: u32 = 929;
/// PROT 0957's owning entry.
const THUNDER_STORM_ENTRY: u32 = 957;

fn band_limit(t: &CastTrace) -> u32 {
    if t.death_game {
        DEATH_GAME_TICKS + u32::from(CASTER_STAGE_TICK_LIMIT)
    } else if t.evil_seru_magic {
        EVIL_SERU_MAGIC_TICKS + u32::from(CASTER_STAGE_TICK_LIMIT)
    } else if t.doomsday {
        DOOMSDAY_TICKS + u32::from(CASTER_STAGE_TICK_LIMIT)
    } else if t.thunder_storm {
        THUNDER_STORM_TICKS + u32::from(CASTER_STAGE_TICK_LIMIT)
    } else if t.owns_band {
        3 * u32::from(CASTER_STAGE_TICK_LIMIT)
    } else {
        u32::from(CASTER_STAGE_TICK_LIMIT)
    }
}

/// A clip whose keyframes move: some part differs from frame 0.
fn clip_moves(c: &MonsterAnimation) -> bool {
    c.frames.len() > 1 && c.frames.iter().skip(1).any(|f| f != &c.frames[0])
}

/// What one cast did on the caster's seat.
#[derive(Debug, Default)]
struct CastTrace {
    /// The clip byte the cast staged (`+0x1E0`), as armed.
    staged_clip: Option<u8>,
    /// Every anim id committed on the seat while it was acting, in order.
    committed: Vec<u8>,
    /// The highest frame the player reached on a moving special clip.
    special_frames: i16,
    /// Whether the monster acted at all.
    acted: bool,
    /// The action states the cast walked, deduplicated.
    states: Vec<u8>,
    /// Ticks the monster spent acting.
    ticks: u32,
    /// The longest unbroken stretch in the capture band's module hold
    /// (`0x70`), and the stretch in progress.
    band_ticks: u32,
    band_run: u32,
    /// The cast runs a capture body paced by its own countdowns (PROT 0954's
    /// roulette, or any body with a `capture_arm_countdowns` table), whose
    /// band is the choreography rather than the stage guard.
    owns_band: bool,
    /// The cast pages PROT 0966 (Evil Seru Magic).
    evil_seru_magic: bool,
    /// The cast pages PROT 0965 (Doomsday).
    doomsday: bool,
    /// The cast is PROT 0957's Thunder Storm.
    thunder_storm: bool,
    death_game: bool,
    /// The cast runs a capture-class body that stages no caster clip in
    /// retail either (`capture_body_idles_caster`).
    idles_in_retail: bool,
    /// The cast's capture-class body has a damage site whose power the
    /// engine seeds the fold with (`capture_site_power`).
    deals_damage: bool,
    /// Party HP lost while the monster acted.
    party_hp_lost: u32,
    /// The cast's capture-class body walks its caster into reach first
    /// (`capture_body_approaches`).
    approaches: bool,
    /// Farthest the caster got from where it stood when it began acting.
    moved: i32,
    /// The body walks its caster in and stages nothing else on it.
    walk_only: bool,
    /// The action ended under observation.
    finished: bool,
    /// The action state and the caster's committed clip / frame on the first
    /// tick the party had lost HP.
    first_hit: Option<(u8, u8, i16)>,
}

/// Every `(monster id, spell id)` the scripted per-monster AI switch can
/// queue (`legaia_engine_battle::monster_ai::decide`, the port of
/// `FUN_801E9FD4`'s switch): the boss phases and the scripted casts that do
/// not come out of a record's magic slots. Transcribed from the switch's
/// `cast_*` literals; the generic slot casts are the archive's own.
const SCRIPTED_AI_CASTS: &[(u16, u8)] = &[
    (0x04, 0x51),
    (0x05, 0x51),
    (0x06, 0x51),
    (0x06, 0x52),
    (0x07, 0x50),
    (0x08, 0x50),
    (0x09, 0x50),
    (0x09, 0x6F),
    (0x0F, 0x53),
    (0x39, 0x71),
    (0x43, 0x51),
    (0x44, 0x51),
    (0x45, 0x51),
    (0x47, 0x52),
    (0x48, 0x52),
    (0x4B, 0x55),
    (0x4B, 0x56),
    (0x4D, 0xB9),
    (0x54, 0x60),
    (0x55, 0x60),
    (0x59, 0x60),
    (0x59, 0x73),
    (0x5A, 0x60),
    (0x5A, 0x73),
    (0x5B, 0x60),
    (0x5B, 0x73),
    (0x62, 0x5A),
    (0x63, 0x5A),
    (0x64, 0x5A),
    (0x68, 0x52),
    (0x69, 0x52),
    (0x6A, 0x52),
    (0x6B, 0x72),
    (0x6C, 0x72),
    (0x6D, 0x72),
    (0x6F, 0x60),
    (0x70, 0x60),
    (0x89, 0xBA),
    (0x8A, 0x4E),
    (0x8B, 0x5D),
    (0x8B, 0x5E),
    (0x92, 0x51),
    (0x93, 0x60),
    (0x94, 0x60),
    (0x95, 0x60),
    (0x99, 0x75),
    (0x9A, 0x75),
    (0x9B, 0x75),
    (0x9C, 0x76),
    (0x9D, 0x76),
    (0x9E, 0x76),
    (0x9F, 0x77),
    (0xA0, 0x77),
    (0xA1, 0x77),
    (0xA6, 0xA6),
    (0xA7, 0xB5),
    (0xA8, 0xAF),
    (0xA9, 0xAE),
    (0xAA, 0xAE),
    (0xAD, 0xB9),
    (0xAE, 0xB9),
    (0xB3, 0xB3),
    (0xB4, 0xAC),
    (0xB4, 0xAD),
    (0xB4, 0xB7),
    (0xB5, 0xA5),
    (0xB5, 0xB6),
    (0xB6, 0xA1),
];

fn scus() -> Option<Vec<u8>> {
    use legaia_engine_scene::vfs::Vfs;
    let path = PathBuf::from(std::env::var_os("LEGAIA_DISC_BIN")?);
    legaia_engine_scene::vfs::DiscVfs::open(&path)
        .ok()?
        .read("SCUS_942.54")
        .ok()
}

fn setup(
    entry: &[u8],
    scus: &[u8],
    id: u16,
    spell: u8,
    party_hp: u16,
) -> Option<(World, usize, Vec<Option<MonsterAnimation>>)> {
    let cat = catalog_from_monster_archive(entry, &[id]);
    cat.get(id)?;
    let clips = monster_archive::animations_by_entry(entry, id)
        .ok()
        .flatten()?;
    if !clips.iter().any(Option::is_some) {
        return None;
    }
    let mut w = World::new();
    w.set_spell_catalog(legaia_engine_battle::retail_magic::seru_magic_catalog_from_scus(scus)?);
    w.install_menu_text(scus);
    // With the move-power table in, a cast whose clip seeds a homing flight
    // lands its hit from that flight and the recovery state waits on the
    // flight's children - the path a booted fight takes.
    if let Some(overlay) = overlay_0898() {
        w.tables.move_power =
            legaia_engine_battle::move_power::MovePowerCatalog::from_overlay_0898(&overlay);
    }
    while w.actors.len() < 8 {
        w.actors.push(Actor::default());
    }
    w.party.party_count = 3;
    w.load_party(legaia_save::Party::zeroed(3));
    let mut party = w.party.roster.clone();
    for rec in party.members.iter_mut() {
        let mut hms = rec.hp_mp_sp();
        hms.hp_cur = party_hp;
        hms.hp_max = party_hp;
        rec.set_hp_mp_sp(hms);
    }
    w.load_party(party);
    for i in 0..3 {
        w.actors[i].active = true;
        w.actors[i].battle.hp = party_hp;
        w.actors[i].battle.max_hp = party_hp;
        w.actors[i].battle.liveness = 1;
        w.battle.set_battle_attack(i as u8, 1);
        w.battle.set_battle_defense(i as u8, 20);
    }
    let mut table = FormationTable::new();
    table.insert(FormationDef::new(1, vec![FormationSlot::new(id)]));
    w.set_formation_table(table, cat);
    // Retail's battle loader stages the record's action entries with the
    // monster at load, before the first pick reads their tags (the clip walk
    // in `FUN_801E9FD4`, `0x801EA4A4..0x801EA548`). A synthetic fight skips
    // the intro, so the battle-entry tick already runs the monster's first
    // turn: the seat carries the clips before the fight, and the entry keeps
    // them for a seat that already holds this monster.
    let arc = std::sync::Arc::new(clips.clone());
    let seat = usize::from(w.party.party_count);
    w.actors[seat].battle_monster_id = Some(id);
    w.set_actor_battle_action_clips(seat, arc.clone());
    // The seeded cast is armed before the fight, as the play host's
    // `LEGAIA_BATTLE_MONSTER_CAST` seam arms it, so the monster's first pick
    // is the cast. A pick the AI made on its own is a draw off the world
    // stream (`FUN_801E9FD4`'s magic roll, then its flee
    // checkpoint `FUN_801EC0DC`): whether that turn struck, cast something
    // else or fled the fight would be the seed's outcome, not the cast's.
    w.battle.forced_monster_cast = Some((seat as u8, spell));
    w.mode = SceneMode::Field;
    if !w.trigger_scripted_battle(1) {
        return None;
    }
    for _ in 0..300 {
        if w.mode == SceneMode::Battle {
            break;
        }
        w.tick();
    }
    if w.mode != SceneMode::Battle {
        return None;
    }
    if w.actors[seat].battle_monster_id != Some(id) {
        return None;
    }
    for slot in 0..w.actors.len() {
        if w.actors[slot].battle_monster_id == Some(id) {
            if slot != seat {
                w.set_actor_battle_action_clips(slot, arc.clone());
            }
            // The caster must outlive the party's turns until its seeded
            // cast comes round, which gives the party a round to fell a
            // small record (`0x0A`'s 99 HP) first.
            w.actors[slot].battle.hp = 9999;
            w.actors[slot].battle.max_hp = 9999;
        }
    }
    Some((w, seat, clips))
}

fn cast(
    entry: &[u8],
    scus: &[u8],
    id: u16,
    spell: u8,
) -> Option<(CastTrace, Vec<Option<MonsterAnimation>>)> {
    let (mut w, seat, clips) = setup(entry, scus, id, spell, 9999)?;
    let mut t = CastTrace {
        idles_in_retail: w.cast_module_for(spell).is_some_and(|entry| {
            legaia_engine_cast::cast_module_ticks::capture_body_idles_caster(entry, spell)
        }),
        ..CastTrace::default()
    };
    let mut last = w.actors[seat].battle.current_anim;
    t.approaches = w.cast_module_for(spell).is_some_and(|entry| {
        legaia_engine_cast::cast_module_ticks::capture_body_approaches(entry, spell)
    });
    t.walk_only = t.approaches
        && w.cast_module_for(spell).is_some_and(|entry| {
            legaia_engine_cast::cast_module_ticks::capture_caster_stages(entry, spell, 0, 0)
                .is_none()
        });
    t.evil_seru_magic = w.cast_module_for(spell) == Some(EVIL_SERU_MAGIC_ENTRY);
    t.doomsday = w.cast_module_for(spell) == Some(DOOMSDAY_ENTRY);
    t.thunder_storm = spell == 0x77 && w.cast_module_for(spell) == Some(THUNDER_STORM_ENTRY);
    t.death_game = spell == 0x76 && w.cast_module_for(spell) == Some(THUNDER_STORM_ENTRY);
    // PROT 0954's roulette, and every body whose arms the band paces on
    // the module's own countdown table (`capture_arm_countdowns`): their
    // band is the choreography's retail length, which runs past the guard
    // (Genocidal Cannon ~1750 ticks, Dead End Crisis ~1540).
    t.owns_band = w.cast_module_for(spell).is_some_and(|entry| {
        use legaia_engine_cast::cast_module_camera as cam;
        let body = legaia_engine_cast::cast_module_ticks::capture_tick_body(entry, spell)
            .unwrap_or(cam::SINGLE_BODY);
        entry == legaia_engine_cast::cast_fatal_decision::FATAL_DECISION_ENTRY
            || cam::capture_arm_countdowns(entry, body).is_some()
    });
    let mut start = (0i32, 0i32);
    t.deals_damage = w.cast_module_for(spell).is_some_and(|entry| {
        legaia_engine_cast::cast_module_ticks::capture_site_power(entry, spell).is_some()
    });
    let party_hp = |w: &World| -> u32 { (0..3).map(|i| u32::from(w.actors[i].battle.hp)).sum() };
    let mut hp_at_start = party_hp(&w);
    // The battle-entry tick armed the seeded cast as the monster's first
    // turn (`setup`), so the action the sweep watches start is that cast.
    let mut acting = false;
    for _ in 0..8000 {
        // The player's half of the band: PROT 0954's wheel spins until the
        // confirm button stops it, so the sweep taps it through `0x70` (no
        // other module reads the pad there).
        let tap = w.battle_ctx.action_state == 0x70 && t.ticks.is_multiple_of(2);
        w.set_pad(if tap {
            legaia_engine_system::input::PadButton::Cross.mask()
        } else {
            0
        });
        w.tick();
        // A fight the cast itself ended (the wipe gate `0x5A`, a module that
        // raises the wipe end itself - PROT 0961's arm 5 - or the mode
        // already gone) is a cast that ended.
        if w.mode != SceneMode::Battle
            || w.battle_ctx.action_state == 0x5A
            || w.battle.victory.is_some()
            || w.game_over_hold
        {
            t.finished = t.acted;
            break;
        }
        let a = &w.actors[seat];
        let now_acting =
            usize::from(w.battle_ctx.active_actor) == seat && w.battle_ctx.queued_action == 2;
        if now_acting && !acting {
            hp_at_start = party_hp(&w);
            start = (
                i32::from(a.move_state.world_x),
                i32::from(a.move_state.world_z),
            );
            t.acted = true;
            t.staged_clip = Some(a.battle.params[1]);
        }
        if !now_acting && t.acted {
            t.party_hp_lost = hp_at_start.saturating_sub(party_hp(&w));
            t.finished = true;
            break;
        }
        if now_acting && t.first_hit.is_none() && party_hp(&w) < hp_at_start {
            t.first_hit = Some((
                w.battle_ctx.action_state,
                a.battle.current_anim,
                a.battle_animation
                    .as_ref()
                    .map_or(-1, |p| p.current_frame()),
            ));
        }
        acting = now_acting;
        if !acting {
            continue;
        }
        t.ticks += 1;
        let d = (i32::from(a.move_state.world_x) - start.0).abs()
            + (i32::from(a.move_state.world_z) - start.1).abs();
        t.moved = t.moved.max(d);
        if w.battle_ctx.action_state == 0x70 {
            t.band_run += 1;
            t.band_ticks = t.band_ticks.max(t.band_run);
        } else {
            t.band_run = 0;
        }
        if t.states.last() != Some(&w.battle_ctx.action_state) {
            t.states.push(w.battle_ctx.action_state);
        }
        let cur = a.battle.current_anim;
        if cur != last {
            t.committed.push(cur);
            last = cur;
        }
        let special = clips
            .get(usize::from(cur))
            .and_then(|c| c.as_ref())
            .is_some_and(|c| cur != 0 && c.action_id != 1 && clip_moves(c));
        if special && let Some(p) = a.battle_animation.as_ref() {
            t.special_frames = t.special_frames.max(p.current_frame());
        }
    }
    Some((t, clips))
}

#[test]
fn every_monster_special_attack_animates() {
    let Some(entry) = archive() else {
        return;
    };
    let Some(scus) = scus() else {
        eprintln!("[skip] SCUS_942.54 unreadable");
        return;
    };
    let n = monster_archive::slot_count(&entry) as u16;
    let (mut total, mut animated, mut retail_idle) = (0usize, 0usize, Vec::new());
    let mut damaged = 0usize;
    let (mut approached, mut walked) = (0usize, 0usize);
    let mut broken = Vec::new();
    for id in 1..=n {
        if !matches!(monster_archive::record(&entry, id), Ok(Some(_))) {
            continue;
        }
        let cat = catalog_from_monster_archive(&entry, &[id]);
        let Some(def) = cat.get(id) else { continue };
        let mut spells = def.magic_attacks.clone();
        for &(m, sp) in SCRIPTED_AI_CASTS {
            if m == id && !spells.contains(&sp) {
                spells.push(sp);
            }
        }
        for spell in spells {
            // A scripted cast's target is the switch's class, which the
            // forced-cast seam does not replay (it resolves the spell
            // record's shape, as the generic picker does), so its hit is not
            // asserted - Genocidal Cannon's record reads ally-side while the
            // switch aims it at the party.
            let scripted = !def.magic_attacks.contains(&spell);
            let r = std::panic::catch_unwind(|| cast(&entry, &scus, id, spell));
            total += 1;
            let line = match r {
                Err(_) => Some("panicked".to_string()),
                Ok(None) => Some("no fight".to_string()),
                Ok(Some((t, clips))) => {
                    let tags: Vec<u8> = clips
                        .iter()
                        .map(|c| c.as_ref().map_or(0xEE, |c| c.action_id))
                        .collect();
                    if t.deals_damage && t.party_hp_lost > 0 {
                        damaged += 1;
                    }
                    if t.approaches && t.states.contains(&0x6E) {
                        approached += 1;
                        if t.moved > 0 {
                            walked += 1;
                        }
                    }
                    if !t.acted {
                        Some(format!("never cast; tags {tags:02x?}"))
                    } else if !t.finished {
                        Some(format!(
                            "the cast never ended: states {:02x?} ({} ticks)",
                            t.states, t.ticks
                        ))
                    } else if t.band_ticks >= band_limit(&t) {
                        Some(format!(
                            "the capture band held {} ticks (the stage guard, not a choreography)",
                            t.band_ticks
                        ))
                    } else if t.deals_damage && !scripted && t.party_hp_lost == 0 {
                        Some("a damaging capture special dealt nothing".to_string())
                    } else if t.special_frames > 0 {
                        animated += 1;
                        None
                    } else if t.walk_only {
                        // A body whose only caster stage is its walk (Steal):
                        // it moves when it starts out of reach, and holds
                        // its idle like retail when it does not.
                        animated += usize::from(t.moved > 0);
                        None
                    } else if t.idles_in_retail && t.states.contains(&0x6E) {
                        retail_idle.push(format!("{id:#04x}/{spell:#04x}"));
                        None
                    } else {
                        Some(format!(
                            "no special motion: staged {:?} committed {:02x?} states {:02x?} \
                             ({} ticks) tags {tags:02x?}",
                            t.staged_clip, t.committed, t.states, t.ticks
                        ))
                    }
                }
            };
            if let Some(l) = line {
                broken.push(format!("monster {id:#04x} spell {spell:#04x}: {l}"));
            }
        }
    }
    eprintln!(
        "[ran] [monster-special-anim-sweep] {total} (monster, spell) casts: {animated} animate, \
         {} hold idle as retail does ({}), {} without special motion; \
         {damaged} damaging capture specials landed their hit; \
         {walked} of {approached} melee capture specials walked into reach",
        retail_idle.len(),
        retail_idle.join(" "),
        broken.len()
    );
    for b in &broken {
        eprintln!("  {b}");
    }
    // A caster seated inside its reach does not move, so not every melee
    // cast walks; that none of them does is the regression.
    assert!(
        approached == 0 || walked > 0,
        "no melee capture special walked into reach"
    );
    assert!(
        broken.is_empty(),
        "{} casts without special motion:\n{}",
        broken.len(),
        broken.join("\n")
    );
}

/// Gimard's Tail Fire lands when its flame does. Retail's only damage site
/// for a monster's cast is the effect-child hit arm of `FUN_801E09F8`
/// (`jal 0x801DD0AC` at `0x801E188C`), reached on the pass a landed homing
/// slot's counter has run out, and the slots are seeded by the cast clip's
/// effect-script terminator. `battle_gimard_tail_fire_b` holds the result:
/// state `0x2B`, the caster on clip `8`, the victim hit 22 vsyncs earlier
/// (number-ring timer `352`), 24 vsyncs after the clip's commit. So the hit
/// is inside the sustain state, several frames into the cast clip - not on
/// the edge out of the pre-cast wait `0x29`, before the clip has started.
#[test]
fn tail_fire_lands_from_its_homing_flight() {
    const GIMARD: u16 = 0x0A;
    const TAIL_FIRE: u8 = 0x27;
    let Some(entry) = archive() else {
        return;
    };
    let Some(scus) = scus() else {
        eprintln!("[skip] SCUS_942.54 unreadable");
        return;
    };
    if overlay_0898().is_none() {
        eprintln!("[skip] extracted PROT 0898 missing");
        return;
    }
    let (t, _) = cast(&entry, &scus, GIMARD, TAIL_FIRE).expect("the Gimard fight builds");
    assert!(t.acted && t.finished, "the cast ran: {:02x?}", t.states);
    assert!(t.party_hp_lost > 0, "Tail Fire hit");
    let (state, clip, frame) = t.first_hit.expect("the hit landed while Gimard acted");
    eprintln!(
        "[ran] [tail-fire-flight] hit in state {state:#04x} on clip {clip:#04x} frame {frame}"
    );
    assert_eq!(state, 0x2B, "the hit lands in the sustain state");
    assert_eq!(Some(clip), t.staged_clip, "under the cast clip");
    assert!(frame >= 4, "frames into it (frame {frame})");
}

/// With the HP-readout guard off, no cast a monster can make draws a party
/// readout through zero, and each settles on live HP by the turn's end: a
/// cast clip's own hits are landed or never credited. The two pools are one
/// every damaging cast overkills and one most leave standing.
#[test]
fn no_monster_cast_wraps_a_party_readout() {
    let Some(entry) = archive() else {
        return;
    };
    let Some(scus) = scus() else {
        eprintln!("[skip] SCUS_942.54 unreadable");
        return;
    };
    let mut broken = Vec::new();
    let (mut ran, mut felled) = (0usize, 0usize);
    for id in 1..=monster_archive::slot_count(&entry) as u16 {
        if !matches!(monster_archive::record(&entry, id), Ok(Some(_))) {
            continue;
        }
        let cat = catalog_from_monster_archive(&entry, &[id]);
        let Some(def) = cat.get(id) else { continue };
        let mut spells = def.magic_attacks.clone();
        for &(m, sp) in SCRIPTED_AI_CASTS {
            if m == id && !spells.contains(&sp) {
                spells.push(sp);
            }
        }
        for (spell, party_hp) in spells.iter().flat_map(|&s| [(s, 120), (s, 1500)]) {
            let Some((mut w, seat, _)) = setup(&entry, &scus, id, spell, party_hp) else {
                continue;
            };
            w.toggles.hp_readout_guard = false;
            ran += 1;
            let what = format!("monster {id:#04x} spell {spell:#04x}, {party_hp} HP");
            let mut acted = false;
            for k in 0..8000u32 {
                let tap = w.battle_ctx.action_state == 0x70 && k.is_multiple_of(2);
                w.set_pad(if tap {
                    legaia_engine_system::input::PadButton::Cross.mask()
                } else {
                    0
                });
                w.tick();
                if let Some(i) = (0..3).find(|&i| {
                    let b = &w.actors[i].battle;
                    b.hp_display.is_some_and(|shown| shown > b.max_hp)
                }) {
                    let shown = w.actors[i].battle.hp_display;
                    broken.push(format!("{what}: seat {i} shows {shown:?}"));
                    break;
                }
                let now = usize::from(w.battle_ctx.active_actor) == seat
                    && w.battle_ctx.queued_action == 2;
                acted |= now;
                let over = w.mode != SceneMode::Battle
                    || w.battle_ctx.action_state == 0x5A
                    || w.game_over_hold;
                if over || (acted && !now) {
                    felled += usize::from((0..3).any(|i| w.actors[i].battle.hp == 0));
                    for i in 0..3 {
                        let b = &w.actors[i].battle;
                        if b.hp_display.is_some_and(|shown| shown != b.hp) {
                            broken.push(format!(
                                "{what}: seat {i} rests on {:?} at {} HP",
                                b.hp_display, b.hp
                            ));
                        }
                    }
                    break;
                }
            }
        }
    }
    eprintln!("[ran] [party-readout-sweep] {ran} casts, {felled} felled a seat");
    assert!(felled > 0, "no cast overkilled a seat");
    assert!(broken.is_empty(), "{}", broken.join("\n"));
}
