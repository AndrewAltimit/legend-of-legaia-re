//! Debug seeding of a freshly booted play-window session: the cheat file,
//! the `--party` spec, the `--set-flag` story flags, the `--battle` fight,
//! and the environment seeds (the capture seat and palettes, debug spells,
//! the RNG seed, the start tile, the sparring tutorial arm, the demo party).

use super::*;

/// Parse a GameShark `.gs.txt` or Mednafen `.cht` cheat file and
/// apply every entry to `world` through the
/// [`legaia_engine_cheats::cheat_applier`] registry. Logs per-entry
/// status to stderr.
pub(super) fn apply_cheat_file(
    world: &mut legaia_engine_core::world::World,
    path: &Path,
    strict: bool,
) -> Result<()> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    use legaia_engine_cheats::cheat_applier::{CheatTextFormat, apply_text};
    let format = CheatTextFormat::for_path(path, &text);
    let report = apply_text(world, &text, format, strict)?;
    eprintln!(
        "Cheat report ({} entries, {} writes; {} applied, {} unmapped, {} unknown):",
        report.per_entry.len(),
        report.total_writes,
        report.applied,
        report.unmapped,
        report.unknown_addresses
    );
    for entry in &report.per_entry {
        let total = entry.applied + entry.skipped;
        let tag = if entry.applied == total {
            "ok  "
        } else if entry.applied == 0 {
            "skip"
        } else {
            "part"
        };
        eprintln!(
            "  {tag}  {:.<60} {}/{} writes",
            entry.description, entry.applied, total
        );
    }
    Ok(())
}

/// Parse a `--party` composition spec: comma-separated character names
/// (case-insensitive `vahn`/`noa`/`gala`/`terra`) or 0-based roster
/// indices, in battle order (`legaia_engine_session::party_spec`, the parser
/// the browser page shares).
pub(super) fn parse_party_spec(spec: &str) -> Result<Vec<u8>> {
    legaia_engine_session::party_spec::parse_party_spec(spec).map_err(|e| anyhow::anyhow!(e))
}

/// Raise every `--set-flag` index in the world's shared system-flag bank.
///
/// The bank is retail's `DAT_80085758`, the same one the field VM's op `0x07`
/// writes and `FUN_8003CE64` reads, so a raised bit is indistinguishable from
/// one a script raised. Called twice - once before scene entry and once after
/// the `--seed-party` reset - and idempotent, because setting a bit twice is
/// setting a bit.
pub(super) fn seed_debug_story_flags(
    session: &mut NativeSession,
    seeds: &super::super::DebugSeeds,
) {
    if seeds.story_flags.is_empty() {
        return;
    }
    for &flag in &seeds.story_flags {
        session.host.world.system_flag_set(flag);
    }
    log::info!(
        "play-window: --set-flag raised {} story flag(s): {:?}",
        seeds.story_flags.len(),
        seeds.story_flags
    );
}

/// Install the `--play-record P:R` scene MAN record as a cutscene timeline,
/// the way a walk-on trigger or an entry script would start it. A DEBUG
/// affordance for reaching a scripted beat without playing up to it: the
/// record runs against whatever flags and seats the launch left, so a beat
/// that reads state its predecessors set may play differently than in a
/// playthrough.
pub(super) fn install_debug_play_record(
    session: &mut NativeSession,
    seeds: &super::super::DebugSeeds,
) {
    let Some((partition, record)) = seeds.play_record else {
        return;
    };
    let ok = session.play_scene_record(partition, record);
    log::info!(
        "play-window: --play-record P{partition}[{record}] {}",
        if ok { "installed" } else { "did not resolve" }
    );
}

/// `--play-cutscene ID`: queue the active pack's cutscene `ID` once the
/// launch scene is entered (`World::expansion_play_cutscene`); it starts on
/// the first free field frame. A DEBUG affordance for reaching a pack's
/// scripted beat without playing up to it.
pub(super) fn install_debug_play_cutscene(
    session: &mut NativeSession,
    seeds: &super::super::DebugSeeds,
) {
    let Some(id) = seeds.play_cutscene.as_deref() else {
        return;
    };
    let ok = session.host.world.expansion_play_cutscene(id);
    log::info!(
        "play-window: --play-cutscene {id} {}",
        if ok {
            "queued"
        } else {
            "is not a cutscene of the active pack"
        }
    );
}

// --- expansion game modes (`--mode`) ---
/// `--mode <INSTANCE>`: enter an expansion game mode (or, for `picker`, open
/// the mode picker) over the entered scene. Leaving it returns to the scene.
pub(super) fn enter_debug_pack_mode(session: &mut NativeSession, seeds: &super::super::DebugSeeds) {
    let Some(id) = seeds.pack_mode.as_deref() else {
        return;
    };
    let world = &mut session.host.world;
    // The trading-card screens ride the same flag.
    let card_screen = match id {
        "cards" => Some(world.open_card_menu()),
        "cards-binder" => Some(world.open_card_binder()),
        // The pack item screen rides it as well: the bag, or a shop.
        "items" => Some(world.open_item_bag(false)),
        "items-gear" => Some(world.open_item_bag(true)),
        _ => id
            .strip_prefix("cards-dealer")
            .map(|d| world.open_card_dealer(d.trim_start_matches(':')))
            .or_else(|| {
                id.strip_prefix("shop")
                    .map(|d| world.open_item_shop(d.trim_start_matches(':')))
            }),
    };
    if let Some(opened) = card_screen {
        if opened {
            log::info!("play-window: --mode {id}: the screen is open");
        } else {
            log::warn!(
                "play-window: --mode {id}: no pack cards / items (or no such dealer / shop)"
            );
        }
        return;
    }
    if id == "picker" {
        world.open_pack_mode_picker();
        log::info!("play-window: --mode picker: the mode picker is open");
        return;
    }
    // `<night>:podium` plays a party night's rounds out at once and lands on
    // its podium (`World::debug_play_out_party_night`).
    let (id, podium) = match id.strip_suffix(":podium") {
        Some(night) => (night, true),
        None => (id, false),
    };
    match world.enter_pack_mode(id) {
        Ok(()) if podium => {
            let ok = world.debug_play_out_party_night();
            log::info!("play-window: --mode {id}:podium: played out {ok}");
        }
        Ok(()) => log::info!("play-window: --mode {id}: entered"),
        Err(e) => {
            let known: Vec<String> = world
                .pack_mode_entries()
                .into_iter()
                .map(|e| e.id)
                .collect();
            log::warn!(
                "play-window: --mode {id}: {e} (known: {})",
                known.join(", ")
            );
        }
    }
}
// --- end expansion game modes ---

/// A `--battle` operand: a scene MAN formation-row index, "the first row
/// the scene registered that carries monsters", or a formation cell no row
/// carries (`cell:[s:]id,...`, hex ids, `s:` = scripted), registered as a
/// formation of its own the way the retail comparison's headless seed does
/// (`legaia_engine_capture::formation_cell`); or, with `--expansion`, an
/// active pack's boss (`boss:KEY`) or formation (`pack:KEY`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::window) enum BattleEntry {
    Row(u16),
    First,
    Cell(legaia_engine_capture::formation_cell::FormationCell),
    PackBoss(String),
    PackFormation(String),
}

impl BattleEntry {
    pub(in crate::window) fn parse(spec: &str) -> Result<Self> {
        let t = spec.trim();
        if t.eq_ignore_ascii_case("first") {
            return Ok(Self::First);
        }
        if let Some(k) = t.strip_prefix("boss:") {
            return Ok(Self::PackBoss(k.to_string()));
        }
        if let Some(k) = t.strip_prefix("pack:") {
            return Ok(Self::PackFormation(k.to_string()));
        }
        if let Some(cell) = legaia_engine_capture::formation_cell::FormationCell::parse_spec(t) {
            return Ok(Self::Cell(cell));
        }
        t.parse::<u16>().map(Self::Row).map_err(|_| {
            anyhow::anyhow!(
                "--battle wants a formation row index, `first`, `cell:[s:]id,...`, `boss:KEY` or \
                 `pack:KEY`, got {spec:?}"
            )
        })
    }

    /// Resolve against the world's registered formations; a cell is
    /// registered first, its monsters read out of the archive when the
    /// catalog lacks them.
    pub(super) fn resolve(&self, session: &mut NativeSession) -> Option<u16> {
        let world = &mut session.host.world;
        match self {
            Self::Row(row) => Some(*row),
            Self::First => world.first_rollable_formation_id(),
            Self::Cell(cell) => {
                let scene = world.active_scene_label.clone();
                let index = &session.host.index;
                cell.register(world, &scene, || index.entry_bytes_extended(867).ok())
            }
            // Started through the pack's own entry points instead.
            Self::PackBoss(_) | Self::PackFormation(_) => None,
        }
    }
}

/// The two retail tracks of a filmed fight, for a fight `--battle` starts and
/// for one the launch reaches by itself (the Muscle Dome's bouts). Harness
/// seats: nothing here runs without the variables.
pub(super) fn apply_retail_track_env(world: &mut legaia_engine_core::world::World) {
    use legaia_engine_battle_loop::frame_clock::{RetailRandTrack, RetailStepTrack};
    let text = |k| std::env::var_os(k).and_then(|p| std::fs::read_to_string(p).ok());
    // `LEGAIA_CAST_STEP_TRACK=<file>` (the cast-sequence oracle's
    // `--retail-steps`): run the action on a recording's own frame steps.
    if let Some(t) = text("LEGAIA_CAST_STEP_TRACK") {
        world.battle.retail_step_track = Some(RetailStepTrack::parse(&t));
    }
    // `LEGAIA_CAST_RAND_TRACK=<file>` (the cast-sequence oracle's
    // `--rand-track`): seat each band pass on retail's `rand()` word.
    if let Some(t) = text("LEGAIA_CAST_RAND_TRACK") {
        world.battle.retail_rand_track = Some(RetailRandTrack::parse(&t));
    }
}

/// Arm the `--battle` fight on a world that has just entered its scene.
///
/// The battle is driven through `World::force_encounter`, which hands the
/// named row to the encounter session's transition state machine exactly as a
/// region roll does - so the intro, the BGM swap and the battle-load path are
/// the ordinary ones, and what the window shows is what an organic encounter
/// shows. Nothing here runs when `--battle` is absent.
pub(in crate::window) fn arm_requested_battle(session: &mut NativeSession, spec: &str) {
    let entry = match BattleEntry::parse(spec) {
        Ok(e) => e,
        Err(err) => {
            log::error!("play-window: {err:#}");
            return;
        }
    };
    // A pack fight starts through the pack's own entry points, which arm
    // the boss staging (music, reward, script) the way a map trigger does.
    if let BattleEntry::PackBoss(key) | BattleEntry::PackFormation(key) = &entry {
        let world = &mut session.host.world;
        world.toggles.live_gameplay_loop = true;
        let started = match &entry {
            BattleEntry::PackBoss(_) => world.start_expansion_boss(key),
            _ => world.start_expansion_battle(key),
        };
        if !started {
            log::error!("play-window: --battle {spec}: no such fight in the active pack");
        }
        return;
    }
    let resolved = entry.resolve(session);
    let world = &mut session.host.world;
    let Some(row) = resolved else {
        log::error!(
            "play-window: --battle {spec} found no registered formation in '{}' (rows: {:?})",
            world.active_scene_label,
            world.registered_formation_ids()
        );
        return;
    };
    // The transition is drained by the live field tick, so the loop has to be
    // on for the armed fight to open at all. `--battle` is an explicit request
    // for a fight; honour it over `--no-live-loop`.
    if !world.toggles.live_gameplay_loop {
        log::info!("play-window: --battle turns the live loop on (it drains the transition)");
        world.toggles.live_gameplay_loop = true;
    }
    // A scripted carrier's fight is entered by its own record, and that
    // record can raise a one-shot system-flag arm on the way in - the Rim
    // Elm sparring record's `50 19` two ops before its `3E FF` battle-entry
    // op, which is retail's whole condition for the sparring tutorial.
    // `--battle` on that carrier's row replays the entry without running the
    // record, so the arm is replayed with it; every other row, and a scene
    // whose script never raises the flag, is untouched.
    if world.replay_scripted_battle_arm(row) {
        log::info!(
            "play-window: --battle {row} is a scripted carrier's fight - its record's \
             system-flag arm is replayed with the entry"
        );
    }
    // The same record's op-0x35 words pick the fight's music - a scripted
    // boss's event starts its theme and selects the battle sound set just
    // before the entry op - so `--battle` replays them as well.
    if world.replay_scripted_battle_score(row) {
        log::info!(
            "play-window: --battle {row} replays its record's BGM words (track start + sound set)"
        );
    }
    // The region battle setup for the tile the player stands on, as every
    // retail fight entry runs it first (`World::force_encounter_at_player`):
    // a `--battle` in Rim Elm's village fights on the village stage. A
    // replay that names its stage (`LEGAIA_BATTLE_STAGE` below) stands on
    // no such tile and keeps the setup it seeds.
    if std::env::var_os("LEGAIA_BATTLE_STAGE").is_none() {
        world.apply_region_battle_setup_at_player();
    }
    // `LEGAIA_BATTLE_STAGE=N[,K[,M]]` stamps the battle-stage variant the
    // fight is staged in (`_DAT_8007BD60 & 0x1F`), with `K` battle init's
    // keep-object-1 byte (`_DAT_8007B64B`) and with `M` the map id
    // `_DAT_80084540` the variant is added to, for a fight entered without
    // standing on the region tile that names them - the retail comparison
    // corpus reads all three off the capture.
    if let Ok(s) = std::env::var("LEGAIA_BATTLE_STAGE") {
        let mut it = s.trim().split(',');
        if let Some(v) = it.next().and_then(|v| v.trim().parse::<u8>().ok()) {
            world.seed_battle_stage_variant(v);
        }
        if let Some(k) = it.next().and_then(|k| k.trim().parse::<u8>().ok()) {
            world.seed_battle_backdrop_keep_object_1(k != 0);
        }
        if let Some(m) = it.next().and_then(|m| m.trim().parse::<u16>().ok()) {
            world.seed_battle_map_define(Some(m));
        }
    }
    // `LEGAIA_DIAG_BATTLE_SPECIAL_WORD=<hex>` (the retail-compare image
    // channel, a Muscle Dome leg's state): the special-battle word
    // `_DAT_8007BAC0` the arena session holds through a contest. The corpus
    // starts the leg's fight as a formation, so it stamps the word the
    // battle's spoils gates read.
    if let Some(w) = std::env::var("LEGAIA_DIAG_BATTLE_SPECIAL_WORD")
        .ok()
        .and_then(|v| u32::from_str_radix(v.trim(), 16).ok())
    {
        world.battle.special_word |= w;
    }
    // `LEGAIA_BATTLE_SHINY_SERU=1` (the retail-compare image channel, for a
    // state made on a shiny-Seru patched disc): the shiny roll's battle-entry
    // draw is that build's, so it runs even under `--retail`'s pin.
    if std::env::var("LEGAIA_BATTLE_SHINY_SERU").is_ok_and(|v| v.trim() == "1") {
        world.toggles.shiny_seru = true;
    }
    // `LEGAIA_BATTLE_FRAME_STEP=step,state` (the retail-compare image
    // channel): run the battle on frames of `step` vsyncs from the first tick
    // the action SM reaches `state` (`World::seed_battle_frame_step`).
    // A fourth and fifth field `clip,cursor` hold the step back until the
    // acting body's clip has reached that cursor (`frame_step_seed_from`).
    if let Ok(v) = std::env::var("LEGAIA_BATTLE_FRAME_STEP") {
        let f: Vec<&str> = v.split(',').map(str::trim).collect();
        if let (Some(Ok(step)), Some(Ok(state))) = (
            f.first().map(|x| x.parse::<u8>()),
            f.get(1).map(|x| x.parse::<u8>()),
        ) {
            world.seed_battle_frame_step(step, state);
            world.battle.frame_step_seed_from = match (f.get(2), f.get(3)) {
                (Some(c), Some(k)) => c.parse::<u8>().ok().zip(k.parse::<i32>().ok()),
                _ => None,
            };
        }
    }
    // `LEGAIA_BATTLE_FRAME_STEP_AFTER_ACCUM=<n>` (the retail-compare image
    // channel): hold that seeded step until the close-up accumulator reaches
    // `n` (`BattleState::frame_step_seed_after_accum`).
    if let Some(hold) = std::env::var("LEGAIA_BATTLE_FRAME_STEP_AFTER_ACCUM")
        .ok()
        .and_then(|v| v.trim().parse::<u32>().ok())
    {
        world.battle.frame_step_seed_after_accum = Some(hold);
    }
    // `LEGAIA_DIAG_FRAME_STEP_SEED_ARM=<arm>` (the retail-compare child):
    // the seeded step speaks for the capture module's arms up to this one,
    // the capture's own (`BattleState::frame_step_seed_until`).
    if let Some(arm) = std::env::var("LEGAIA_DIAG_FRAME_STEP_SEED_ARM")
        .ok()
        .and_then(|v| v.trim().parse::<u8>().ok())
    {
        world.battle.frame_step_seed_until = Some(arm);
    }
    // `LEGAIA_BATTLE_FRAME_STEP_PHASE=<arm>` (the retail-compare image
    // channel): hold that seeded step until the capture module reaches the
    // arm (`BattleState::frame_step_seed_phase`).
    if let Some(phase) = std::env::var("LEGAIA_BATTLE_FRAME_STEP_PHASE")
        .ok()
        .and_then(|v| v.trim().parse::<u8>().ok())
    {
        world.battle.frame_step_seed_phase = Some(phase);
    }
    // `LEGAIA_DIAG_FRAME_STEP_PHASE_ENTRY=1`: that arm opens on the pass
    // that enters it (`BattleState::frame_step_seed_phase_on_entry`).
    if std::env::var_os("LEGAIA_DIAG_FRAME_STEP_PHASE_ENTRY").is_some() {
        world.battle.frame_step_seed_phase_on_entry = true;
    }

    apply_retail_track_env(world);

    // `LEGAIA_SEAT_DEATH_GAME_DEAL=a,b,c,d`: a capture's dealt Death Game
    // table, past the arm that dealt it (the retail-compare seed).
    if let Ok(v) = std::env::var("LEGAIA_SEAT_DEATH_GAME_DEAL") {
        let t: Vec<u8> = v.split(',').filter_map(|w| w.trim().parse().ok()).collect();
        if let Ok(table) = <[u8; 4]>::try_from(t) {
            world.battle.death_game_deal_seat = Some(table);
        }
    }

    // `LEGAIA_SEAT_SEED_MP_UNPAID=1`: the seeded cast below has not paid its MP
    // yet (the cast-sequence oracle injects ahead of the `0x28` debit), so the
    // seed credits nothing back (`BattleState::seed_mp_unpaid`). A harness seat.
    world.battle.seed_mp_unpaid = std::env::var_os("LEGAIA_SEAT_SEED_MP_UNPAID").is_some();
    // `LEGAIA_SEAT_CREATURE_RESTAGE=1`: the state's creature seat holds a
    // stage bump an earlier cast of its battle left there
    // (`BattleState::creature_seat_restage`), which the replay's fresh fight
    // has not played. A harness seat.
    world.battle.creature_seat_restage = std::env::var_os("LEGAIA_SEAT_CREATURE_RESTAGE").is_some();
    // `LEGAIA_SEAT_SUMMON_SEAT=x:z:facing`: the summon seat the capture's
    // creature held (`BattleState::summon_seat_seed`). A harness seat.
    world.battle.summon_seat_seed = std::env::var("LEGAIA_SEAT_SUMMON_SEAT").ok().and_then(|s| {
        let mut it = s.split(':').map(str::parse::<i32>);
        let (x, z, f) = (it.next()?.ok()?, it.next()?.ok()?, it.next()?.ok()?);
        Some((x as i16, z as i16, (f & 0xFFF) as u16))
    });
    // `LEGAIA_DIAG_INFLIGHT_CATEGORY=1|4|5[:agl,agl,agl[:variant]]`: the seed below uses
    // an item, takes the Spirit turn or runs, instead of casting a spell
    // (`BattleState::inflight_category`), with the party's live AGL
    // (`BattleState::inflight_agl`) and the recording's camera variant
    // (`BattleState::inflight_variant`).
    if let Ok(s) = std::env::var("LEGAIA_DIAG_INFLIGHT_CATEGORY") {
        let mut fields = s.split(':');
        if let Some(Ok(c)) = fields.next().map(|c| c.trim().parse()) {
            world.battle.inflight_category = c;
        }
        let agl = fields.next().unwrap_or("");
        world.battle.inflight_variant = fields.next().and_then(|v| v.trim().parse().ok());
        for (slot, v) in world.battle.inflight_agl.iter_mut().zip(agl.split(',')) {
            *slot = v.trim().parse().unwrap_or(0);
        }
    }
    // `LEGAIA_BATTLE_INFLIGHT=caster,spell,target[;x:z[:facing],...[;cursor,...]]`:
    // dispatch that cast the moment the first command prompt opens - the
    // retail comparison corpus's replay of a capture taken mid-cast
    // (`InflightCastSeed`), with each battle slot's ground (`-` keeps the
    // seat) and idle-loop cursor (`-` keeps the replay's). A debug seam.
    if let Some(seed) = std::env::var("LEGAIA_BATTLE_INFLIGHT").ok().and_then(|s| {
        let (head, rest) = s.split_once(';').unwrap_or((s.as_str(), ""));
        let (ground_s, idle_s) = rest.split_once(';').unwrap_or((rest, ""));
        let v: Vec<u8> = head
            .split(',')
            .filter_map(|p| p.trim().parse().ok())
            .collect();
        let (ground, facing) = parse_seed_ground(ground_s);
        world.battle.forced_ground_facing = facing;
        let mut idle = [None; legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS];
        for (c, tok) in idle.iter_mut().zip(idle_s.split(',')) {
            *c = tok.trim().parse::<i32>().ok();
        }
        (v.len() == 3).then(
            || legaia_engine_battle_loop::battle_state::InflightCastSeed {
                caster: v[0],
                spell_id: v[1],
                target: v[2],
                ground,
                idle,
            },
        )
    }) {
        log::info!("play-window: LEGAIA_BATTLE_INFLIGHT seeds {seed:?} at the first prompt");
        world.battle.inflight_seed = Some(seed);
        // A replayed cast's landed hits (`LEGAIA_BATTLE_MELEE_HITS`, a
        // row-aimed cast's value window): its rolls take retail's amounts,
        // as the headless seed's do. A harness seat.
        if let Ok(v) = std::env::var("LEGAIA_BATTLE_MELEE_HITS") {
            legaia_engine_capture::melee_hits::seed_melee_hits(
                world,
                &legaia_engine_capture::melee_hits::melee_hits_from_env(&v),
            );
        }
    }
    apply_monster_cast_env(world);
    // `LEGAIA_SEAT_CUE_CLUT=<x>`: the parked palette column the retail state's
    // effect row holds (`BattleState::cue_clut_seed`).
    if let Some(x) = std::env::var("LEGAIA_SEAT_CUE_CLUT")
        .ok()
        .and_then(|v| v.parse::<u8>().ok())
    {
        world.battle.cue_clut_seed = Some(x);
    }
    // `LEGAIA_SEAT_STAGE_CYCLERS=x:y:w:h:H:S:V:rH:rS:rV:gate[:pc:wait:l88:l8a:c8c:c8e:lead[:texels..]][,..]` (lane A
    // harness seat): the HSV cyclers the retail state holds mid-cycle
    // (`BattleState::stage_cycler_seeds`).
    if let Ok(v) = std::env::var("LEGAIA_SEAT_STAGE_CYCLERS") {
        world.battle.stage_cycler_seeds = v
            .split(',')
            .filter_map(|t| {
                let n: Vec<i32> = t.split(':').filter_map(|f| f.trim().parse().ok()).collect();
                use legaia_engine_battle_loop::battle_state::{StageCyclerSeed, StageCyclerVm};
                // `..:gate[:pc:wait:l88:l8a:c8c:c8e:lead[:texels..]]`: the
                // part's VM position, the retail vsyncs from the state to
                // the cast begin (`-1` none) and its inline capture.
                let full = n.len() >= 18;
                (n.len() == 11 || full).then(|| StageCyclerSeed {
                    rect: [n[0] as u16, n[1] as u16, n[2] as u16, n[3] as u16],
                    hsv: [n[4] as i16, n[5] as i16, n[6] as i16],
                    rates: [n[7] as i16, n[8] as i16, n[9] as i16],
                    gate: n[10],
                    vm: full.then(|| StageCyclerVm {
                        pc: n[11] as i16,
                        wait: n[12] as i16,
                        loop_pcs: [n[13] as u16, n[14] as u16],
                        loop_counts: [n[15] as u16, n[16] as u16],
                    }),
                    lead_vsyncs: full.then_some(n[17]).filter(|&l| l >= 0).map(|l| l as u32),
                    capture: n.iter().skip(18).map(|&t| t as u16).collect(),
                })
            })
            .collect();
    }
    // `LEGAIA_SEAT_CYCLER_STEP=<vsyncs>`: the recording's own pass step,
    // which a seeded cycler's lead runs at
    // (`BattleState::stage_cycler_lead_step`).
    world.battle.stage_cycler_lead_step = std::env::var("LEGAIA_SEAT_CYCLER_STEP")
        .ok()
        .and_then(|v| v.parse::<u8>().ok())
        .filter(|&s| s > 0);
    // `LEGAIA_SEAT_ELEMENT_ROLL=<n>`: the roll the state's Element Change
    // accepted (`BattleState::element_roll_seed`).
    if let Some(n) = std::env::var("LEGAIA_SEAT_ELEMENT_ROLL")
        .ok()
        .and_then(|v| v.parse::<u8>().ok())
    {
        world.battle.element_roll_seed = Some(n);
    }
    // `LEGAIA_BATTLE_GUARD=seat[,seat..]`: party seats that stand in the
    // Spirit stance (`+0x1DE == 4`) when the fight opens - a capture's
    // guarding member, which the cast-sequence oracle's monster cast lands
    // its hits on. A debug seam.
    if let Ok(v) = std::env::var("LEGAIA_BATTLE_GUARD") {
        for seat in v.split(',').filter_map(|t| t.trim().parse::<usize>().ok()) {
            if let Some(g) = world.battle.forced_guard.get_mut(seat) {
                *g = true;
            }
        }
    }
    // `LEGAIA_BATTLE_RNG_SEED=<u32>`: the world stream's state at the entry,
    // so the fight does not inherit however many field draws the boot took.
    // The retail comparison corpus pins it on both its sides
    // (`retail_compare_battle::BATTLE_RNG_SEEDS`).
    if let Some(seed) = std::env::var("LEGAIA_BATTLE_RNG_SEED")
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
    {
        world.rng_state = seed;
        world.encounters.rng_hold = Some(seed);
    }
    // `LEGAIA_BATTLE_SEATS=<hex,hex..>`: the monster ids in the seat order a
    // retail capture holds them, taken by the entry in place of battle
    // init's species roll and opening-phase draws
    // (`legaia_engine_capture::seat_pin`).
    if let Some(ids) = std::env::var("LEGAIA_BATTLE_SEATS")
        .ok()
        .and_then(|v| legaia_engine_capture::seat_pin::seat_pin_from_env(&v))
    {
        legaia_engine_capture::seat_pin::apply_seat_pin(world, &ids);
    }
    if world.force_encounter(row) {
        log::info!(
            "play-window: --battle armed formation row {row} in '{}' - the fight opens through \
             the normal encounter transition",
            world.active_scene_label
        );
    } else {
        world.encounters.rng_hold = None;
        world.encounters.seat_pin = None;
    }
}

/// `LEGAIA_DIAG_INFLIGHT_ART=caster,arrows,target`: the fight plays one Tactical
/// Art at its first command prompt (`InflightArtSeed`; arrows `1` Left, `2` Right,
/// `3` Down, `4` Up), the page's `debug_seed_inflight_art`. A host pair seam.
pub(in crate::window) fn apply_inflight_art_env(world: &mut legaia_engine_core::world::World) {
    let Ok(v) = std::env::var("LEGAIA_DIAG_INFLIGHT_ART") else {
        return;
    };
    let f: Vec<&str> = v.split(',').map(str::trim).collect();
    let [caster, arrows, target] = f[..] else {
        return;
    };
    let sequence: Vec<u8> = arrows
        .bytes()
        .filter(|b| (b'1'..=b'4').contains(b))
        .map(|b| b - b'0')
        .collect();
    if let (Ok(caster), Ok(target), false) = (caster.parse(), target.parse(), sequence.is_empty()) {
        world.battle.inflight_art_seed =
            Some(legaia_engine_battle_loop::battle_state::InflightArtSeed {
                caster,
                sequence,
                target,
            });
    }
}

/// The `LEGAIA_BATTLE_MONSTER_CAST` seam onto `world`: read by `--battle` and by the
/// capture sweep's `LEGAIA_CAPTURE_BATTLE` fight alike.
pub(in crate::window) fn apply_monster_cast_env(world: &mut legaia_engine_core::world::World) {
    // `LEGAIA_BATTLE_MONSTER_CAST=seat,spell[,p][,t<slot>][;x:z[:facing],...]` (decimal
    // or `0x..`): the monster in engine battle `seat` casts `spell` on its next
    // turn instead of the AI's pick, a single-target cast landing on party
    // `slot` with `,t` (`t8` / `t9`: the whole party / enemy row, carried as
    // the group code) (with `,p`, that turn is taken from the
    // first command prompt, ahead of the party's commands, each battle slot
    // first stood at its listed ground, `-` keeping the seat) (`BattleState::forced_monster_cast`, the seam the
    // retail comparison corpus replays a mid-cast capture through). Pairs
    // with `--battle <ROW>` to watch one enemy special from a cold boot. A
    // debug seam.
    if let Some((seat, spell, at_prompt, ground, target)) =
        std::env::var("LEGAIA_BATTLE_MONSTER_CAST")
            .ok()
            .and_then(|s| {
                let parse = |t: &str| {
                    let t = t.trim();
                    t.strip_prefix("0x")
                        .map_or_else(|| t.parse::<u8>().ok(), |h| u8::from_str_radix(h, 16).ok())
                };
                let (head, ground_s) = s.split_once(';').unwrap_or((s.as_str(), ""));
                let mut it = head.split(',');
                let (a, b) = (it.next()?, it.next()?);
                let (ground, facing) = parse_seed_ground(ground_s);
                let rest: Vec<&str> = it.map(str::trim).collect();
                let target = rest
                    .iter()
                    .find_map(|t| t.strip_prefix('t'))
                    .and_then(parse);
                Some((
                    parse(a)?,
                    parse(b)?,
                    rest.contains(&"p"),
                    (ground, facing),
                    target,
                ))
            })
    {
        log::info!(
            "play-window: LEGAIA_BATTLE_MONSTER_CAST seeds seat {seat} -> spell {spell:#04x}{}",
            if at_prompt {
                " at the first prompt"
            } else {
                ""
            }
        );
        world.battle.forced_monster_cast = Some((seat, spell));
        world.battle.forced_monster_cast_at_prompt = at_prompt;
        world.battle.forced_monster_target = target;
        (
            world.battle.forced_monster_ground,
            world.battle.forced_ground_facing,
        ) = ground;
    }
}

/// `--seed-party`: seed the New Game starting party (Vahn from the SCUS
/// template) so the pause menu's Status / party screens render real content
/// rather than an empty roster. Runs after field entry; `begin_new_game`
/// only resets story/money/inventory + sets mode=Field, leaving the loaded
/// scene intact.
///
/// A `--world-map` entry keeps its mode: `begin_new_game`'s `mode = Field`
/// is the New Game boot's field launch, and letting it stand turned the
/// overworld into a field scene - the field fog pool (the kingdom MAN's
/// fog bit) then drew its sheets across the terrain through the field
/// camera, and the terrain took the field draw path, neither of which the
/// world map runs.
///
/// A pack map the launch entered (`--map`) stays active too: the reset drops
/// it as a New Game leaves the map for Rim Elm, and without it the map's
/// lamps, beams, emitters, zones and exits are gone from a scene still drawn.
pub(in crate::window) fn seed_new_game_party(session: &mut NativeSession) {
    let entered = session.host.world.mode;
    let map = session.host.world.expansion.map.take();
    session.begin_new_game();
    if map.is_some() {
        session.host.world.expansion.map = map;
        session.host.world.arm_expansion_fog();
    }
    if entered == legaia_engine_mode::mode::SceneMode::WorldMap {
        session.host.world.mode = entered;
    }
    let seeded = session.host.world.party.roster.members.len();
    log::info!("play-window: --seed-party seeded {seeded} roster member(s)");
}

/// Debug seat: `LEGAIA_SEAT=X,Z` puts the player on raw world `(X, Z)`
/// (floor-sampled Y) and re-arms the zone camera's arrival snap - the
/// frame-pairing aid for comparing this host against a retail save state
/// at that state's own player position. The play page's twin is
/// `play_debug_seat`.
pub(super) fn apply_debug_seat_env(session: &mut NativeSession) {
    // `LEGAIA_SEAT_FRAME_STEP=<n>` (the retail-compare image channel): the
    // vsyncs a game frame retail had measured at the capture instant.
    if let Some(step) = std::env::var("LEGAIA_SEAT_FRAME_STEP")
        .ok()
        .and_then(|s| s.trim().parse::<u8>().ok())
    {
        session.host.world.seed_frame_step(step);
    }
    // `LEGAIA_SEAT_SAVE_ALLOWED=1` (the retail-compare image channel): a
    // retail state whose save-allow word `_DAT_8007B6A8` is raised - the bit
    // a kingdom overworld's MAN header sets, or a capture probe's named poke
    // - lands the same scene bit, so the pause menu's Save row opens as it
    // did in retail.
    if std::env::var("LEGAIA_SEAT_SAVE_ALLOWED").is_ok_and(|v| v.trim() == "1") {
        session.host.world.party.scene_save_allowed = true;
    }
    // `LEGAIA_SEAT_INCENSE_NOTICE=1` (the retail-compare image channel): a
    // retail state holding the Incense wear-off notice (its record armed in
    // `_DAT_8007B450`) raises it; the walk tick that raised it in retail ran
    // before the capture.
    if std::env::var("LEGAIA_SEAT_INCENSE_NOTICE").is_ok_and(|v| v.trim() == "1") {
        session.host.world.raise_incense_notice();
    }
    if let Ok(seat) = std::env::var("LEGAIA_SEAT") {
        let xz: Vec<i16> = seat
            .split(',')
            .filter_map(|v| v.trim().parse::<i16>().ok())
            .collect();
        if let [x, z] = xz[..]
            && session.host.debug_seat_standing(x, z)
        {
            // `LEGAIA_SEAT_CAMERA_BLOCK` (the retail-compare image channel):
            // the snap composes from the retail state's own camera
            // parameter block instead of a tile re-query.
            match std::env::var("LEGAIA_SEAT_CAMERA_BLOCK")
                .ok()
                .and_then(|b| legaia_engine_capture::field_seeds::camera_block_from_env(&b))
            {
                Some(block) => session.camera.zone.arm_arrival_over(block),
                None => session.camera.zone.arm_arrival(),
            }
            // `LEGAIA_SEAT_FOCUS=FX,FZ` (stored form, X / Z negated): a
            // retail state's focus pair when it is not on the player - the
            // snap lands it instead of pinning the player, and the follow
            // ease leaves it there until the player moves, as retail's does.
            if let Some([fx, fz]) = std::env::var("LEGAIA_SEAT_FOCUS").ok().and_then(|f| {
                let v: Vec<i32> = f
                    .split(',')
                    .filter_map(|v| v.trim().parse::<i32>().ok())
                    .collect();
                <[i32; 2]>::try_from(v).ok()
            }) {
                session.camera.zone.seat_focus_after_snap([fx, fz]);
            }
            // `LEGAIA_SEAT_EYE=X,Y,Z`: a retail state's eye translation,
            // which the follow ease leaves short of the composed pose while
            // the player stands or is locked - the snap lands it instead.
            if let Some(eye) = std::env::var("LEGAIA_SEAT_EYE").ok().and_then(|f| {
                let v: Vec<i32> = f
                    .split(',')
                    .filter_map(|v| v.trim().parse::<i32>().ok())
                    .collect();
                <[i32; 3]>::try_from(v).ok()
            }) {
                session.camera.zone.seat_eye_after_snap(eye);
            }
            // `LEGAIA_SEAT_ANGLES=P,Y,H`: the state's pitch / yaw / `H`,
            // eased on the same moved-frame legs as the eye.
            if let Some(angles) = std::env::var("LEGAIA_SEAT_ANGLES").ok().and_then(|f| {
                let v: Vec<i32> = f
                    .split(',')
                    .filter_map(|v| v.trim().parse::<i32>().ok())
                    .collect();
                <[i32; 3]>::try_from(v).ok()
            }) {
                session.camera.zone.seat_angles_after_snap(angles);
            }
            // `LEGAIA_SEAT_HEADING=H` (retail space, `0` = -Z): stand the
            // seated player in the state's own heading, which is walk
            // history like the position - as the arrival facing too, so an
            // entry script's `4C 3A` hands over the same heading.
            if let Some(h) = std::env::var("LEGAIA_SEAT_HEADING")
                .ok()
                .and_then(|h| h.trim().parse::<i16>().ok())
            {
                session.host.world.locomotion.arrival_facing = h;
                session.host.world.apply_arrival_facing();
            }
            log::info!("play-window: LEGAIA_SEAT seated the player at ({x}, {z})");
        } else {
            log::warn!("play-window: LEGAIA_SEAT='{seat}' not applied (want X,Z and a player)");
        }
    }
}

/// `LEGAIA_SEAT_PLAYER_RIG=<model>:<party bank>:<override>` (the
/// retail-compare image channel): a state's script-swapped player body
/// (`World::seed_player_rig`).
pub(super) fn apply_capture_player_rig(session: &mut NativeSession) {
    let Ok(v) = std::env::var("LEGAIA_SEAT_PLAYER_RIG") else {
        return;
    };
    let mut f = v.split(':');
    let rig = (|| {
        Some((
            f.next()?.parse().ok()?,
            f.next()? == "1",
            f.next()?.parse().ok()?,
        ))
    })();
    if let Some((model, party, over)) = rig {
        session.host.world.seed_player_rig(model, party, over);
    }
}

/// The retail-compare image channel's palette seeds: a retail state's live
/// CLUT-cell cycler snapshots (`LEGAIA_SEAT_CLUT_FX`) and its scroller rects
/// with their captured texels (`LEGAIA_SEAT_VRAM_RECTS=<file>`).
pub(super) fn apply_capture_palette_seeds(session: &mut NativeSession) {
    // `LEGAIA_SEAT_CLUT_FX` (the retail-compare image channel): a retail
    // state's live CLUT-cell cycler snapshots, written over the matching
    // cycled cells so the frame shows the captured palette phase
    // (`AmbientFxState::cell_fx_seed`).
    if let Ok(fx) = std::env::var("LEGAIA_SEAT_CLUT_FX") {
        session.host.world.ambient.cell_fx_seed =
            legaia_engine_capture::field_seeds::cell_fx_from_env(&fx);
    }

    // `LEGAIA_SEAT_VRAM_RECTS=<file>` (the retail-compare image channel): a
    // retail state's scroller rects with their captured texels, written over
    // the engine's after every field VRAM pass
    // (`AmbientFxState::vram_rect_seed`).
    if let Some(bytes) =
        std::env::var_os("LEGAIA_SEAT_VRAM_RECTS").and_then(|p| std::fs::read(p).ok())
    {
        session.host.world.ambient.vram_rect_seed =
            legaia_engine_capture::field_seeds::vram_rects_from_file(&bytes);
        // `LEGAIA_SEAT_VRAM_RECTS_UNTIL_ACTION=1` (the cast-sequence child):
        // hold the rects only up to the first action pass, then let them roll
        // (`AmbientFxState::vram_rect_seed_until_action`).
        session.host.world.ambient.vram_rect_seed_until_action =
            std::env::var_os("LEGAIA_SEAT_VRAM_RECTS_UNTIL_ACTION").is_some();
        // `LEGAIA_SEAT_VRAM_RECTS_UNTIL_STATE=<ctx[7]>` (the cast-sequence
        // child, from the recording's first row): land the rects once on the
        // first pass in the snapshot's own state, ahead of its rolls
        // (`AmbientFxState::vram_rect_seed_until_state`).
        session.host.world.ambient.vram_rect_seed_until_state =
            std::env::var("LEGAIA_SEAT_VRAM_RECTS_UNTIL_STATE")
                .ok()
                .and_then(|v| v.trim().parse::<u8>().ok());
        // `LEGAIA_SEAT_VRAM_RECTS_LEAD=<vsyncs>` (the cast-sequence child):
        // the recording's first row stands this many vsyncs past the state's
        // instant, so the landing rolls the seeded scroller rects on by them
        // (`AmbientFxState::vram_rect_seed_lead`).
        session.host.world.ambient.vram_rect_seed_lead =
            std::env::var("LEGAIA_SEAT_VRAM_RECTS_LEAD")
                .ok()
                .and_then(|v| v.trim().parse::<u32>().ok())
                .unwrap_or(0);
        // `LEGAIA_SEAT_VRAM_RECTS_LEAD_STEP=<vsyncs>`: the shortest pass of
        // that lead (`AmbientFxState::vram_rect_seed_lead_step`).
        session.host.world.ambient.vram_rect_seed_lead_step =
            std::env::var("LEGAIA_SEAT_VRAM_RECTS_LEAD_STEP")
                .ok()
                .and_then(|v| v.trim().parse::<u8>().ok())
                .unwrap_or(0);
        // `LEGAIA_SEAT_VRAM_RECTS_ON_OPENING=1` (a gate film's child): hold
        // the rects to the recording's opening frame and land them there
        // (`AmbientFxState::vram_rect_seed_on_opening`).
        session.host.world.ambient.vram_rect_seed_on_opening =
            std::env::var_os("LEGAIA_SEAT_VRAM_RECTS_ON_OPENING").is_some();
    }

    // `LEGAIA_SEAT_CELL_SOURCES=<file>` (the retail-compare image channel): the
    // palettes a dance hall state's cyclers captured
    // (`AmbientFxState::cell_source_seed`).
    if let Some(bytes) =
        std::env::var_os("LEGAIA_SEAT_CELL_SOURCES").and_then(|p| std::fs::read(p).ok())
    {
        session.host.world.ambient.cell_source_seed =
            legaia_engine_capture::field_seeds::vram_rects_from_file(&bytes);
    }
}

/// `LEGAIA_SEAT_ENTRY_VRAM=<file>` (the retail-compare image channel): the raw
/// 1 MiB VRAM the launch scene was entered over. Both images of the scene take
/// it as a door entry takes the scene before's: only where the scene's own files
/// upload nothing (`psx_tim::Vram::carry_unwritten`).
pub(super) fn apply_entry_vram_seed(
    session: &mut NativeSession,
    scene_res: &mut legaia_engine_scene::scene_resources::SceneResources,
) {
    let Some(prev) = std::env::var_os("LEGAIA_SEAT_ENTRY_VRAM")
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| psx_tim::Vram::from_raw(&b))
    else {
        return;
    };
    let rects = &scene_res.scene_tim_rects;
    scene_res.vram.carry_unwritten(&prev, rects);
    if let Some(res) = session.host.resources.as_mut() {
        res.vram.carry_unwritten(&prev, &res.scene_tim_rects);
    }
}

/// Debug learn path: `--learn-spell 0x81` (repeatable) or the older
/// `LEGAIA_LEARN_SPELLS=0x81,0x9e` prepends those spell ids (level 1) onto
/// the lead character's record, so a seeded New Game party can reach the
/// Magic arm and cast - the cast-presentation screenshot harness. A
/// development aid for the parity sweeps, not a player surface.
pub(super) fn teach_debug_spells(
    session: &mut NativeSession,
    debug_seeds: &super::super::DebugSeeds,
) {
    let parse = |s: &str| {
        let s = s.trim();
        s.strip_prefix("0x")
            .or_else(|| s.strip_prefix("0X"))
            .map_or_else(|| s.parse::<u8>().ok(), |h| u8::from_str_radix(h, 16).ok())
    };
    let from_env: Vec<u8> = std::env::var("LEGAIA_LEARN_SPELLS")
        .ok()
        .map(|list| list.split(',').filter_map(parse).collect())
        .unwrap_or_default();
    let mut learned = 0usize;
    for id in debug_seeds.learn_spells.iter().copied().chain(from_env) {
        if let Some(lead) = session.host.world.party.roster.members.first_mut() {
            legaia_engine_battle::magic_xp::learn_spell_prepend(lead, id);
            learned += 1;
        }
    }
    if learned > 0 {
        log::info!("play-window: taught the lead {learned} debug spell(s)");
    } else if !debug_seeds.learn_spells.is_empty() {
        log::warn!(
            "play-window: --learn-spell had no lead party member to teach \
                 (pass --seed-party, or --boot-ui and start a game, first)"
        );
    }
}

/// Debug RNG seed override: `LEGAIA_RNG_SEED=<u32>` (decimal or `0x` hex)
/// replaces the world's boot seed, so a sweep can be re-rolled onto a
/// different deterministic stream - the way to reach an AI branch (a
/// monster cast) the default seed never picks. A development aid for the
/// parity sweeps, not a player surface. The launch applies it twice, before
/// the launch scene's entry and after the debug seeds, so the entry's draws
/// and the first tick both read the seeded stream.
pub(super) fn apply_rng_seed_env(session: &mut NativeSession) {
    if let Ok(spec) = std::env::var("LEGAIA_RNG_SEED") {
        let spec = spec.trim();
        let seed = spec
            .strip_prefix("0x")
            .or_else(|| spec.strip_prefix("0X"))
            .map_or_else(
                || spec.parse::<u32>().ok(),
                |h| u32::from_str_radix(h, 16).ok(),
            );
        if let Some(seed) = seed {
            session.host.world.seed_rand(seed);
            log::info!("play-window: LEGAIA_RNG_SEED reseeded the world RNG to {seed:#010x}");
        }
    }
}

/// Debug start-position override: `LEGAIA_START_TILE=X,Z` seats the player
/// at that tile's centre after boot (tile*128+0x40, the op-0x3F entry-tile
/// mapping). Useful for parking on the overworld continent - a direct
/// `--world-map` boot has no door warp to seat the player, and the ocean
/// is unwalkable, so the (0,0) default strands the marker at sea. E.g.
/// Rim Elm's retail map01 arrival is `LEGAIA_START_TILE=96,25`.
pub(super) fn apply_start_tile_env(session: &mut NativeSession) {
    if let Ok(spec) = std::env::var("LEGAIA_START_TILE") {
        let parts: Vec<i32> = spec
            .split(',')
            .filter_map(|p| p.trim().parse().ok())
            .collect();
        if let [tx, tz] = parts[..] {
            let (cx, cz) = (tx.clamp(0, 255) as u8, tz.clamp(0, 255) as u8);
            session.host.world.seat_player_at_tile_rescued(cx, cz);
            log::info!("play-window: LEGAIA_START_TILE seated player at tile ({cx},{cz})");
        } else {
            log::warn!("play-window: LEGAIA_START_TILE ignored (want \"X,Z\"): {spec:?}");
        }
    }
}

/// Log the battle chip / banner labels the boot read off the disc.
pub(super) fn log_battle_ui_labels(session: &NativeSession) {
    // Battle chip / banner labels off the user's own disc: the `Ambushed!` and
    // `surprised the enemy` lines, `Spirit`, `Escape` and the per-character
    // Ra-Seru magic-command name, both halves installed at boot (`session.rs`,
    // the builder the browser page shares). Empty on a partial extraction, in
    // which case the port's own wording draws instead of nothing.
    //
    // The party cast trigger's per-spell anim-pair lists are installed by
    // `NativeSession::open` for every session (`native.rs`), auto-battles
    // included.
    {
        let n = session.host.world.battle.ui_strings.len();
        log::info!("play-window: battle UI labels read off the disc ({n} string(s))");
    }
}

/// `LEGAIA_BATTLE_TUTORIAL`: a one-shot poke at the sparring tutorial's arm
/// flag, for a player-driven session.
pub(super) fn apply_battle_tutorial_env(session: &mut NativeSession) {
    // Sparring tutorial: nothing to gate here.
    //
    // The prompt corpus (stage overlay 967) is installed by scene entry for
    // every host, and the arming is the disc's own one-shot system-flag test
    // consumed in `World::enter_battle` - the port of the entity SM's
    // battle-entry tail (`FUN_801DA51C`, `0x801DA698..0x801DA6B0`). The flag
    // is raised by town01's Tetsu record executing `50 19` two ops before its
    // battle-entry op, so the tutorial fires in the fight retail fires it in
    // and in no other, with no host cooperation at all.
    //
    // What used to be here - a `--player-battle` flag AND `scene == "town01"`
    // AND an env var - was a development shim standing in for that condition,
    // and it was one-host: nothing equivalent existed on the browser page, so
    // the page drew tutorial boxes it could never be given.
    //
    // `LEGAIA_BATTLE_TUTORIAL` survives as a pure debug affordance, and each
    // arm is a one-shot poke at the same flag rather than a mode:
    //   `=0`     drop an arm the boot scene's script already raised,
    //   `=1`     raise it, so the next battle in any scene is the tutorial,
    //   `=now`   raise it AND drop straight into a fight.
    // `=0` cannot stop a *later* script SET - suppressing that would mean
    // adding a knob retail has no equivalent of.
    match std::env::var("LEGAIA_BATTLE_TUTORIAL").ok().as_deref() {
        Some("0") => {
            // Drop the arm the field script may already have raised.
            session
                .host
                .world
                .system_flag_clear(legaia_engine_battle::battle_tutorial::TUTORIAL_ARM_FLAG);
            log::info!("play-window: LEGAIA_BATTLE_TUTORIAL=0 suppressed the sparring arm");
        }
        Some(forced) => {
            session
                .host
                .world
                .system_flag_set(legaia_engine_battle::battle_tutorial::TUTORIAL_ARM_FLAG);
            let n = session.host.world.battle.tutorial_script.len();
            log::info!(
                "play-window: LEGAIA_BATTLE_TUTORIAL forced the sparring arm for the next \
                     battle ({n} prompt(s) off the disc)"
            );
            // `=now` drops straight into the sparring fight instead of
            // waiting for a step-driven encounter, so the prompt boxes are
            // reachable in one run. Retail reaches this fight through the
            // town01 story script.
            if forced == "now" {
                let world = &mut session.host.world;
                let pc = world.party.party_count.clamp(1, 3);
                world.enter_battle(pc, 1);
                // Seed only the combatant slots - the field scene's other
                // actors keep whatever the scene gave them.
                for a in world.actors.iter_mut().take(pc as usize + 1) {
                    if a.battle.max_hp == 0 {
                        a.battle.max_hp = 100;
                        a.battle.hp = 100;
                    }
                }
                // Tag the monster seat with an id. `enter_battle` only seats
                // actors; the id is what a step-driven encounter would have
                // written from its resolved formation, and the whole battle
                // RENDER path keys on it - `battle_monster_slots()` is empty
                // without it, so `enter_battle_render` returns before it
                // builds the stage backdrop or the ground grid. Without this
                // the forced fight showed the field scene behind its HUD.
                // `LEGAIA_BATTLE_TUTORIAL_MONSTER` picks the id.
                let mid: u16 = std::env::var("LEGAIA_BATTLE_TUTORIAL_MONSTER")
                    .ok()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(1);
                if let Some(a) = world.actors.get_mut(pc as usize) {
                    a.battle_monster_id = Some(mid);
                }
                log::info!(
                    "play-window: LEGAIA_BATTLE_TUTORIAL=now entered the sparring fight \
                         (monster id {mid})"
                );
            }
        }
        None => {}
    }
}

/// Play-window demo seeding (NOT part of the shared field-live core): two
/// demo items, two saved chains per character and a one-command demo art
/// written over every character's `Art1B` record, so the Item / Arts
/// submenus are exercisable by hand on an empty boot save. Opt-in
/// (`LEGAIA_DEMO_BATTLE_SEED=1`): it used to ride the default-on
/// player-battle flag, so every native session that booted without a save
/// played with free items and a fabricated art the browser page never
/// had - the same engine, two different parties.
pub(super) fn seed_demo_battle(session: &mut NativeSession, player_battle: bool) {
    let demo_seed = std::env::var("LEGAIA_DEMO_BATTLE_SEED").is_ok_and(|v| v == "1");
    if player_battle && demo_seed {
        log::info!("play-window: LEGAIA_DEMO_BATTLE_SEED=1 - seeding demo items / chains / art");
        let world = &mut session.host.world;
        if world.party.inventory.is_empty() {
            world.party.inventory.insert(0x01, 5); // Healing Leaf
            world.party.inventory.insert(0x13, 3); // Bomb (offensive)
        }
        if world.party.saved_chains.is_empty() {
            use legaia_save::SavedChainRecord;
            for slot in 0u8..3 {
                world.party.saved_chains.push(SavedChainRecord {
                    char_slot: slot,
                    name: "Quick".into(),
                    sequence: vec![1, 2],
                });
                world.party.saved_chains.push(SavedChainRecord {
                    char_slot: slot,
                    name: "Combo".into(),
                    sequence: vec![1, 2, 3, 4],
                });
            }
            // Stage a demo art record per character so the "Combo" chain
            // (it ends in Up) resolves through the real art-power path -
            // two damage strikes that burn the target. "Quick" has no
            // matching record and falls back to the synthetic profile.
            use legaia_art::power::PowerByte;
            use legaia_art::queue::{ActionConstant, Command};
            use legaia_art::record::EnemyEffect;
            for character in legaia_art::Character::all() {
                world.set_art_record(
                    character,
                    ActionConstant::Art1B,
                    legaia_art::ArtRecord {
                        action: ActionConstant::Art1B,
                        commands: vec![Command::Up],
                        anim_index: 0,
                        anim_extra: vec![],
                        name: None,
                        power: vec![PowerByte::from_byte(0x18), PowerByte::from_byte(0x1D)],
                        dmg_timing: vec![],
                        effect_cues: Default::default(),
                        hit_cues: vec![],
                        identifier: 0,
                        anim_speed: 0,
                        enemy_effect: EnemyEffect::Toxic,
                        repeat_frames: Default::default(),
                        background: 0,
                        runtime_address: None,
                    },
                );
            }
        }
    }
}

/// Install the requested present-party composition (after the roster +
/// cheats have settled, so the actor reseed reads final records). The
/// flag overrides whatever composition the boot save carried.
pub(super) fn install_party_spec(session: &mut NativeSession, spec: &str) -> Result<()> {
    if session.starting_party.is_none() {
        log::warn!(
            "play-window: --party cannot seed absent roster slots - the SCUS \
                 starting-party template was not readable from this boot source"
        );
    }
    let slots = session
        .seat_party_spec(spec)
        .map_err(|e| anyhow::anyhow!(e))?;
    let seated = &session.host.world.party.active_party;
    if seated.len() != slots.len() {
        log::warn!(
            "play-window: --party {spec}: kept the first {} of {slots:?} \
                 (3 on-screen positions)",
            seated.len()
        );
    }
    log::info!("play-window: present party = {seated:?} (roster slots, battle order)");
    Ok(())
}

/// `--cheat-*`: after the roster and the present party have settled, so
/// the level cheat grows the members that will actually fight.
pub(super) fn apply_debug_cheats(
    session: &mut NativeSession,
    debug_seeds: &super::super::DebugSeeds,
) {
    let templates = session
        .host
        .new_game_defaults
        .as_ref()
        .map(|d| d.party.clone());
    debug_seeds
        .cheats
        .apply(&mut session.host.world, templates.as_ref());
}

/// `--battle <ROW|first>`: arm a deterministic fight. Last of the world
/// setup, so the party / cheats / New Game reset have all settled and the
/// combatants entering the battle are the ones the run configured.
pub(super) fn arm_launch_battle(
    session: &mut NativeSession,
    spec: &str,
    boot_ui: bool,
    party: Option<&str>,
) {
    if boot_ui {
        // The title / save-select flow enters its own scene afterwards and
        // would reset the session under the armed fight.
        log::warn!("play-window: --battle ignored under --boot-ui (the boot flow re-enters)");
    } else if session.host.world.mode == legaia_engine_mode::mode::SceneMode::Battle {
        log::warn!("play-window: --battle skipped - a battle is already open");
    } else {
        // `LEGAIA_BATTLE_SETTLE=N`: tick the landed field N frames with
        // no input before the fight is armed - the retail comparison
        // corpus's headless seed enters every battle from a field that
        // settled `retail_compare::SETTLE_TICKS` first, and seeds the
        // world stream after it. Armed at boot instead, the encounter
        // transition owned the very first tick, so the scene's entry
        // scripts (the overworld's ambient-particle gate among them)
        // never ran and the two sides entered the same fight on
        // different `rand()` streams. The ticks run here, before the
        // window loop, with the session draining its own queues and
        // running the fog pool's render step as the headless seed does.
        if let Some(n) = std::env::var("LEGAIA_BATTLE_SETTLE")
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok())
        {
            // `LEGAIA_BATTLE_SETTLE_PARK=<pc>`: end the settle on the tick
            // the scene system script parks on `pc` - retail's, parked
            // after spawning the fight's own record
            // (`retail_compare_battle::SpawnPark`).
            let park = std::env::var("LEGAIA_BATTLE_SETTLE_PARK")
                .ok()
                .and_then(|s| s.trim().parse::<usize>().ok());
            session.set_host_drains_queues(false);
            for _ in 0..n {
                if let Err(e) = session.tick() {
                    log::error!("play-window: LEGAIA_BATTLE_SETTLE tick: {e:#}");
                    break;
                }
                session.field_vram_tick();
                session.fog_render_tick();
                if park == Some(session.host.world.field_pc) {
                    break;
                }
            }
            session.set_host_drains_queues(true);
            // `LEGAIA_BATTLE_LATCHES=23c,19` (hex): the system flags the
            // fight's own record raised on its way into the entry op.
            // The corpus lands the save without them and raises them
            // here, after the settle, where retail's record did
            // (`retail_compare_battle::entry_latches`).
            if let Ok(v) = std::env::var("LEGAIA_BATTLE_LATCHES") {
                for idx in v
                    .split(',')
                    .filter_map(|f| u16::from_str_radix(f.trim(), 16).ok())
                {
                    session.host.world.system_flag_set(idx);
                }
            }
            // `LEGAIA_BATTLE_LOWERS` (hex): the flags the same record
            // lowered within its battle-entry window, lowered here too.
            if let Ok(v) = std::env::var("LEGAIA_BATTLE_LOWERS") {
                for idx in v
                    .split(',')
                    .filter_map(|f| u16::from_str_radix(f.trim(), 16).ok())
                {
                    session.host.world.system_flag_clear(idx);
                }
            }
            // The settle can run a script that re-seats the present
            // party (a scripted duel's entry); the headless seed installs
            // the fight's roster after its settle, so the child does too.
            if let Some(slots) = party.and_then(|p| parse_party_spec(p).ok())
                && slots != session.host.world.party.active_party
            {
                session.host.world.set_active_party(slots);
            }
        }
        // `LEGAIA_BATTLE_ARM_TICK=N`: hold the arm until world tick `N`, so
        // the encounter opens out of a field the window has already drawn
        // (the intro's capture is then of a frame the player saw, which a
        // boot-time arm - capturing the very first frame - cannot show).
        if let Some(tick) = std::env::var("LEGAIA_BATTLE_ARM_TICK")
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .filter(|&t| t > 0)
        {
            log::info!("play-window: --battle {spec} held until tick {tick}");
            if let Ok(mut slot) = DEFERRED_BATTLE.lock() {
                *slot = Some((tick, spec.to_string()));
            }
            return;
        }
        arm_requested_battle(session, spec);
    }
}

/// The `--battle` arm `LEGAIA_BATTLE_ARM_TICK` is holding: `(tick, spec)`.
static DEFERRED_BATTLE: std::sync::Mutex<Option<(u64, String)>> = std::sync::Mutex::new(None);

/// Arm a held `--battle` once the world reaches its tick
/// (`LEGAIA_BATTLE_ARM_TICK`). A no-op on every other tick and in every run
/// that holds none.
pub(in crate::window) fn fire_deferred_battle(session: &mut NativeSession, tick_no: u64) {
    let due = DEFERRED_BATTLE
        .lock()
        .ok()
        .and_then(|mut slot| match slot.as_ref() {
            Some((t, _)) if tick_no >= *t => slot.take(),
            _ => None,
        });
    if let Some((_, spec)) = due {
        arm_requested_battle(session, &spec);
    }
}

/// A debug seed's ground list: one `x:z` or `x:z:facing` per battle slot
/// (`-` keeps the seat), the facing the capture's `+0x46`.
type SeedGround = (
    [Option<[i16; 2]>; legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS],
    [Option<u16>; legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS],
);

fn parse_seed_ground(list: &str) -> SeedGround {
    use legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS;
    let mut ground = [None; INFLIGHT_GROUND_SLOTS];
    let mut facing = [None; INFLIGHT_GROUND_SLOTS];
    for ((g, f), tok) in ground
        .iter_mut()
        .zip(facing.iter_mut())
        .zip(list.split(','))
    {
        let mut parts = tok.split(':').map(str::trim);
        let (Some(x), Some(z)) = (parts.next(), parts.next()) else {
            continue;
        };
        if let (Ok(x), Ok(z)) = (x.parse::<i16>(), z.parse::<i16>()) {
            *g = Some([x, z]);
            *f = parts.next().and_then(|t| t.parse::<u16>().ok());
        }
    }
    (ground, facing)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_seed_ground_token_takes_an_optional_facing() {
        let (g, f) = super::parse_seed_ground("-444:-93:638,-,104:404,1:2:x");
        assert_eq!(g[0], Some([-444, -93]));
        assert_eq!(f[0], Some(638));
        assert_eq!((g[1], f[1]), (None, None));
        assert_eq!((g[2], f[2]), (Some([104, 404]), None));
        assert_eq!((g[3], f[3]), (Some([1, 2]), None));
    }
}
