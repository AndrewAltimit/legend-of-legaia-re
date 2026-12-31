//! The battle-state run and its image comparison.

use super::*;

/// Prefix of the reason a battle-class state carries when its RAM does not
/// describe a seedable fight.
pub const BATTLE_NOT_SEEDABLE: &str = "battle not seedable: ";

/// The `resident_patch` tag of a state made under the shiny-Seru patch, and
/// the boost that patch applies to a shiny monster's HP / MP maxima.
const SHINY_SERU_PATCH: &str = "shiny-seru";

/// Whether a state's `resident_patch` tag names the shiny-Seru build.
pub(super) fn is_shiny_seru_patch(resident_patch: Option<&str>) -> bool {
    resident_patch.is_some_and(|p| p.contains(SHINY_SERU_PATCH))
}
const SHINY_BOOST_NUM: u32 = 135;
const SHINY_BOOST_DEN: u32 = 100;

/// The idle orbit's turn a vsync of a pass's frame step: the battle tick's
/// prologue store takes `yaw -= step * 2` a pass (`0x801D07B8..0x801D07CC`),
/// `-4` a pass at the default step and `-6` at step `3`.
const ORBIT_YAW_PER_VSYNC: i32 = 2;

/// `LEGAIA_RC_SEED_TRACE=1`: one stderr line per stream the search tried
/// (what it reached, and the ground drift it measured) and one for the
/// undrift re-run's verdict.
fn seed_trace() -> bool {
    std::env::var_os("LEGAIA_RC_SEED_TRACE").is_some()
}

/// `LEGAIA_RC_SEED_SCAN=1`: the stream search runs every stream instead of
/// stopping at the first that reaches the phase, so one seed trace lists
/// each stream's outcome - the input to a pin search. The first reaching
/// stream is still the one scored.
fn seed_scan() -> bool {
    std::env::var("LEGAIA_RC_SEED_SCAN").is_ok_and(|v| v.trim() == "1")
}

pub(super) fn run_battle(
    opts: &RunOptions<'_>,
    entry: &CorpusEntry,
    retail: &RetailObs,
    report: &mut StateReport,
) {
    let battle = match &retail.battle {
        Some(Ok(b)) => b,
        Some(Err(why)) => {
            report.unseeded = format!("{BATTLE_NOT_SEEDABLE}{why}");
            return;
        }
        None => {
            report.unseeded = "battle observables not read".into();
            return;
        }
    };
    // The flags the fight's own record raised on its way in are held back
    // from the seed's scene entry (`retail_compare_battle::entry_latches`).
    let latched;
    let battle = {
        let mut b = battle.clone();
        b.resident_shiny_seru = is_shiny_seru_patch(entry.resident_patch.as_deref());
        b.harvest_pacing = entry.harvest;
        (b.entry_latches, b.entry_lowers, b.entry_park) =
            crate::retail_compare_battle::entry_latches(opts.extracted, retail, &b);
        latched = b;
        &latched
    };
    // The first stream under which the fight is still on at the sample, its
    // opening reached a prompt without a surprise round the capture's own
    // history does not hold (`EngineBattle::surprise_opening`; an opening
    // capture is that round), and the drive / replayed cast reached the
    // capture's phase (`BATTLE_RNG_SEEDS`), first with the HP as read and
    // then with a party swing's victims revived
    // (`RetailBattle::action_victims`); a state nothing satisfies keeps the
    // first run.
    let mut first = None;
    let mut reached = None;
    let mut reached_victims = false;
    // A battle-end capture also wants retail's win pose: a run that reaches
    // the phase on another one is kept as the fallback while the remaining
    // streams are tried (`RetailBattle::win_pose`).
    let mut off_pose = None;
    // A party melee capture also wants retail's landed swings: the ring
    // holds one push per hit that reached the damage body, and a blocked
    // swing pushes none, so a stream whose block rolls landed another count
    // replays another string - another total, another knockback, another
    // number on screen (`battle_melee_hit_spark`: three of four landed).
    let ring_pushes = {
        let seed = battle.melee_hit_seeds();
        let party_swing = matches!(
            battle.seed_plan(),
            crate::retail_compare_battle::SeedPlan::Action { seat, .. } if seat < 3
        );
        // A capture past the end signal is placed by the results sequence,
        // not inside the string, and already searches on its win pose.
        (party_swing && battle.win_pose.is_none() && !seed.hits.is_empty())
            .then_some(seed.hits.len() as u32)
    };
    let mut off_hits = None;
    // A capture's fight holds the monsters its seat table counts. A replay
    // round ahead of the phase can add one - Divide and Clone seat a body
    // after the formation's own - and the gate, which reads the acting seat
    // alone, takes the round all the same. `battle_map01_green_slime_strike`
    // is a lone Green Slime; its first reaching stream had the slime cast
    // Divide two rounds earlier, so the frame drew the twin beside it and
    // the plaque read "Green Slime A". Such a run is kept as a fallback
    // while the remaining streams are tried.
    let mut off_field = None;
    // A member the capture holds standing that the replay's lead-in struck
    // down kneels at the gate, and no seat stands it up again: a film then
    // misses its near-camera ghost and every swing at it
    // (`battle_korb2_ghost_knight_strike`'s Noa, `143` HP into the rounds
    // ahead of the strike). Such a run is kept as a fallback.
    let mut off_party = None;
    // A party attack's run that reached the phase with the acting seat on
    // another monster (`RetailBattle::party_target_matches`): kept as a
    // fallback while the streams run again with the other members on Spirit.
    let mut off_target = None;
    let opening = battle.seed_plan() == crate::retail_compare_battle::SeedPlan::Opening;
    // A replayed cast tries its victims revived first: unlike a pad-driven
    // swing, a cast onto a corpse still reaches its phase, so the HP-as-read
    // run would always win and the kill would never be replayed. A party
    // wipe does too: on the party's read `0` the fight ends on the first
    // member's wipe gate, which no stream frames on the monster.
    let party_wipe = !battle.party_wipe_victims().is_empty();
    let revive: &[bool] = if battle.action_victims().is_empty() && !party_wipe {
        &[false]
    } else if party_wipe || battle.seed_plan() == crate::retail_compare_battle::SeedPlan::Cast {
        &[true, false]
    } else {
        &[false, true]
    };
    // A state's pinned stream first (`BATTLE_RNG_PINS`), then the list.
    // `LEGAIA_RC_PIN_SEED` stands in for the pin, for a sweep;
    // `LEGAIA_RC_NO_PINS=1` drops the table, for the sweep's unpinned pass.
    let no_pins = std::env::var("LEGAIA_RC_NO_PINS").is_ok_and(|v| v.trim() == "1");
    let pinned = std::env::var("LEGAIA_RC_PIN_SEED")
        .ok()
        .and_then(|v| u32::from_str_radix(v.trim().trim_start_matches("0x"), 16).ok())
        .or_else(|| {
            (!no_pins)
                .then(|| crate::retail_compare_battle::pinned_seed(&entry.label))
                .flatten()
        });
    let seeds: Vec<u32> = pinned
        .into_iter()
        .chain(crate::retail_compare_battle::BATTLE_RNG_SEEDS)
        .collect();
    // A monster strike pinned to the capture's round (`RetailBattle::round_pin`)
    // searches the streams with the pin first; a capture no stream carries
    // to its round searches them again unpinned, and keeps the round the
    // replay reaches (`battle_map03_heavy_grude_strike`: its round-1 swing
    // reaches on no stream the list holds).
    let mut unpinned = None;
    let mut battle = battle;
    let pin_passes = if battle
        .battle_drive()
        .and_then(|d| d.steering())
        .is_some_and(|s| s.round.is_some())
    {
        2
    } else {
        1
    };
    for pass in 0..pin_passes {
        if pass == 1 {
            if reached.is_some()
                || off_hits.is_some()
                || off_field.is_some()
                || off_party.is_some()
                || off_pose.is_some()
            {
                break;
            }
            if seed_trace() {
                eprintln!(
                    "[seed] {}: no stream reached the capture's round; unpinned",
                    entry.label
                );
            }
            let mut b = battle.clone();
            b.round_pin = false;
            battle = unpinned.insert(b);
        }
        'search: for &victims in revive {
            for &seed in &seeds {
                let mut run = crate::retail_compare_battle::run_engine_battle(
                    opts.extracted,
                    retail,
                    battle,
                    seed,
                    victims,
                );
                // An aged action state the engine left younger than retail's:
                // the same stream again, sampled on that state's last tick.
                if let Ok(e) = &run
                    && e.age_short.is_some()
                    && battle.strike_stream_steerable()
                {
                    first.get_or_insert(run);
                    continue;
                }
                if let Ok(e) = &run
                    && let Some(accum) = e.age_short
                {
                    let mut aged = battle.clone();
                    aged.span_gate = legaia_engine_capture::battle_drive::SpanGate::Age { accum };
                    run = crate::retail_compare_battle::run_engine_battle(
                        opts.extracted,
                        retail,
                        &aged,
                        seed,
                        victims,
                    )
                    .map(|mut e| {
                        e.age_short = Some(accum);
                        e
                    });
                }
                if seed_trace() {
                    match &run {
                        Ok(e) => eprintln!(
                            "[seed] {} seed={seed:#010X} victims={victims} end={:#010X} mode={:?} prompt={:?} \
                         surprise={} driven={:?} inflight={:?} age_short={:?} seated={} drift={:?}",
                            entry.label,
                            e.rng_at_end,
                            e.mode,
                            e.prompt_tick,
                            e.surprise_opening,
                            e.driven,
                            e.inflight,
                            e.age_short,
                            e.seated_monsters,
                            e.ground_drift,
                        ),
                        Err(err) => {
                            eprintln!("[seed] {} seed={seed:#010X} failed: {err:#}", entry.label)
                        }
                    }
                }
                match run {
                    Ok(e)
                        if e.mode == legaia_engine_mode::mode::SceneMode::Battle
                            && e.prompt_tick.is_some()
                            && (!e.surprise_opening || opening)
                            && e.driven != Some(None)
                            && e.inflight != Some(None) =>
                    {
                        if battle.win_pose.is_some() && e.win_pose != battle.win_pose {
                            off_pose.get_or_insert((e, victims));
                            continue;
                        }
                        if ring_pushes.is_some() && e.action_pushes != ring_pushes {
                            off_hits.get_or_insert((e, victims));
                            continue;
                        }
                        if e.seated_monsters > battle.monster_ids.len() {
                            off_field.get_or_insert((e, victims));
                            continue;
                        }
                        if !battle.party_target_matches(e.active_target) {
                            off_target.get_or_insert((e, victims));
                            continue;
                        }
                        if battle.party_fell(e.fallen_party) {
                            off_party.get_or_insert((e, victims));
                            continue;
                        }
                        if reached.is_none() {
                            reached = Some(e);
                            reached_victims = victims;
                        }
                        if !seed_scan() {
                            break 'search;
                        }
                    }
                    Ok(e) => {
                        first.get_or_insert(Ok(e));
                    }
                    Err(e) => {
                        first.get_or_insert(Err(e));
                        break 'search;
                    }
                }
            }
        }
    }
    // Every stream that reached the phase lost a member on the way.
    if reached.is_none()
        && let Some((e, victims)) = off_party.take()
    {
        reached = Some(e);
        reached_victims = victims;
    }
    // No stream reached the phase on the capture's target: the earlier
    // members' replayed swings struck it down (a harvest's opening rounds
    // sat out on Spirit, and its raised pool kept retail's standing), so the
    // streams run again with the other members on Spirit
    // (`RetailBattle::party_spare`). `jou_gala_heavens_drop_strike_h6`'s
    // Noa killed slot `3` and Gala's art landed on slot `5`.
    let spared;
    let battle = if reached.is_none() && off_hits.is_none() && off_target.is_some() {
        let mut b = battle.clone();
        b.party_spare = true;
        let mut found = None;
        for &seed in &seeds {
            let run = crate::retail_compare_battle::run_engine_battle(
                opts.extracted,
                retail,
                &b,
                seed,
                false,
            );
            if seed_trace()
                && let Ok(e) = &run
            {
                eprintln!(
                    "[seed] {} party spare seed={seed:#010X} driven={:?} target={}",
                    entry.label, e.driven, e.active_target
                );
            }
            if let Ok(e) = run
                && e.mode == legaia_engine_mode::mode::SceneMode::Battle
                && e.prompt_tick.is_some()
                && !e.surprise_opening
                && e.driven.is_some_and(|d| d.is_some())
                && b.party_target_matches(e.active_target)
            {
                found = Some(e);
                break;
            }
        }
        match found {
            Some(e) => {
                reached = Some(e);
                reached_victims = false;
                spared = b;
                &spared
            }
            None => battle,
        }
    } else {
        battle
    };
    if reached.is_none()
        && let Some((e, victims)) = off_target.take()
    {
        reached = Some(e);
        reached_victims = victims;
    }
    // No stream landed retail's count: the first that reached the phase is
    // kept, as it was before the count was asked for.
    if reached.is_none()
        && let Some((e, victims)) = off_hits.take()
    {
        reached = Some(e);
        reached_victims = victims;
    }
    // No stream reached the phase on the capture's own field of monsters.
    if reached.is_none()
        && let Some((e, victims)) = off_field.take()
    {
        reached = Some(e);
        reached_victims = victims;
    }
    // A battle-end capture no stream reached on retail's win pose: the pose
    // is a draw of the replay's own stream (`0x8004E78C..0x8004EAF0`) and the
    // results framing is its script, so the first stream that reached the
    // phase runs again with the capture's pose seated over the pick
    // (`RetailBattle::pose_seat`). `battle_jou_gala_finisher_hold_retail`'s
    // replays finish the fight on other streams once the frame pacing moves,
    // and every one of them drew another pose for Gala.
    let posed;
    let battle = match off_pose.take() {
        Some((e, victims)) if reached.is_none() => {
            let mut b = battle.clone();
            b.pose_seat = true;
            let run = crate::retail_compare_battle::run_engine_battle(
                opts.extracted,
                retail,
                &b,
                e.rng_seed,
                victims,
            );
            if seed_trace() {
                eprintln!(
                    "[seed] {} pose seat seed={:#010X}: {:?}",
                    entry.label,
                    e.rng_seed,
                    run.as_ref().map(|r| (r.driven, r.win_pose))
                );
            }
            match run {
                Ok(r)
                    if r.mode == legaia_engine_mode::mode::SceneMode::Battle
                        && r.driven.is_some_and(|d| d.is_some()) =>
                {
                    reached = Some(r);
                    reached_victims = victims;
                    posed = b;
                    &posed
                }
                _ => {
                    off_pose = Some((e, victims));
                    battle
                }
            }
        }
        other => {
            off_pose = other;
            battle
        }
    };
    // A monster strike gated on its first swing clip that no stream reached
    // on the picks the replay drew: the streams again, with the attacker's
    // strike stream stood on the capture's (`RetailBattle::strike_stream_steer`).
    // Only here, so every state a stream reaches keeps the fight it had.
    let steered;
    let battle = if reached.is_none() && battle.strike_stream_steerable() {
        let mut b = battle.clone();
        b.strike_stream_steer = true;
        for &seed in &seeds {
            let run = crate::retail_compare_battle::run_engine_battle(
                opts.extracted,
                retail,
                &b,
                seed,
                false,
            );
            if seed_trace()
                && let Ok(e) = &run
            {
                eprintln!(
                    "[seed] {} strike-stream seed={seed:#010X} driven={:?}",
                    entry.label, e.driven
                );
            }
            if let Ok(e) = run
                && e.mode == legaia_engine_mode::mode::SceneMode::Battle
                && e.prompt_tick.is_some()
                && !e.surprise_opening
                && e.driven.is_some_and(|d| d.is_some())
            {
                reached = Some(e);
                reached_victims = false;
                break;
            }
        }
        steered = b;
        &steered
    } else {
        battle
    };
    // A monster strike no stream reached on the targets the replay picked:
    // the streams again, the striker's physical turns aimed at the
    // capture's party seat (`RetailBattle::strike_aim_steer`), the rescue
    // the image child otherwise takes only once its own run has missed.
    // Its strike stream stays the capture's when the search above stood it
    // there. `battle_balden_verial_strike`'s replay aims at Gala where
    // retail's Verial walked to Noa.
    let aimed;
    let battle = if reached.is_none() && battle.strike_aim_steerable() {
        let mut b = battle.clone();
        b.strike_aim_steer = true;
        for &seed in &seeds {
            let run = crate::retail_compare_battle::run_engine_battle(
                opts.extracted,
                retail,
                &b,
                seed,
                false,
            );
            if seed_trace()
                && let Ok(e) = &run
            {
                eprintln!(
                    "[seed] {} strike-aim seed={seed:#010X} driven={:?}",
                    entry.label, e.driven
                );
            }
            if let Ok(e) = run
                && e.mode == legaia_engine_mode::mode::SceneMode::Battle
                && e.prompt_tick.is_some()
                && !e.surprise_opening
                && e.driven.is_some_and(|d| d.is_some())
            {
                reached = Some(e);
                reached_victims = false;
                break;
            }
        }
        aimed = b;
        &aimed
    } else {
        battle
    };
    // A party Attack's Done-band capture walked from where its seed's
    // recentre stood it, and the replay, seated near its end-of-string pair,
    // barely walks: with the string measured on the first run, the same
    // stream runs again from the walk's start
    // (`RetailBattle::party_approach`) and is kept when it still reaches.
    let walked;
    let (battle, reached) = match reached {
        Some(first_run) if battle.wants_party_combo() => {
            let b = first_run
                .party_combo_ticks
                .map(|t| battle.with_party_combo(t))
                .filter(|b| b.capture_approach_yaw().is_some());
            let rerun = b.as_ref().map(|b| {
                crate::retail_compare_battle::run_engine_battle(
                    opts.extracted,
                    retail,
                    b,
                    first_run.rng_seed,
                    reached_victims,
                )
            });
            if seed_trace() {
                eprintln!(
                    "[seed] {} party walk: string {:?} ticks, approach {:?}, re-run driven {:?}",
                    entry.label,
                    first_run.party_combo_ticks,
                    b.as_ref().and_then(|b| b.capture_approach_yaw()),
                    rerun.as_ref().map(|r| r.as_ref().ok().map(|e| e.driven)),
                );
            }
            match (b, rerun) {
                (Some(b), Some(Ok(e)))
                    if e.mode == legaia_engine_mode::mode::SceneMode::Battle
                        && e.driven.is_some_and(|d| d.is_some())
                        && e.age_short.is_none() =>
                {
                    walked = b;
                    (&walked, Some(e))
                }
                _ => (battle, Some(first_run)),
            }
        }
        r => (battle, r),
    };
    // A driven action replays the pushes its capture already holds; run the
    // same stream once more from the ground the replay says retail started
    // on (`RetailBattle::undrift`), under each rule for the acting seat, and
    // keep the run that still reaches the phase and stands the combatants
    // nearest retail's pairs - a replay whose push depends on where it
    // starts can land further off than the first run did.
    let undrifted;
    let (battle, reached) = match reached {
        Some(first_run) => {
            let seed = first_run.rng_seed;
            let mut best_residual =
                crate::retail_compare_battle::ground_residual(battle, battle, &first_run);
            let mut best: Option<(crate::retail_compare_battle::RetailBattle, _)> = None;
            let mut tried: Vec<crate::retail_compare_battle::RetailBattle> = Vec::new();
            for rule in crate::retail_compare_battle::UndriftActing::ALL {
                // A replayed push depends on where it starts, so one step
                // back by the measured drift can still stand a combatant
                // short: the seat's own rule is iterated on each re-run's
                // drift (`captured - drift` again) while its residual falls.
                let mut drift = first_run.ground_drift;
                let mut rule_best: Option<(crate::retail_compare_battle::RetailBattle, _, _)> =
                    None;
                for _ in 0..rule.rounds() {
                    let Some(b) = battle.undrift(&drift, rule) else {
                        break;
                    };
                    if tried.iter().any(|t| t.seeded_ground() == b.seeded_ground()) {
                        break;
                    }
                    let run = crate::retail_compare_battle::run_engine_battle(
                        opts.extracted,
                        retail,
                        &b,
                        seed,
                        reached_victims,
                    );
                    tried.push(b.clone());
                    let Ok(e) = run else {
                        break;
                    };
                    let residual = crate::retail_compare_battle::ground_residual(battle, &b, &e);
                    if seed_trace() {
                        eprintln!(
                            "[seed] {} undrift ({rule:?}) seed={seed:#010X} from {:?}: mode={:?} \
                             driven={:?} age_short={:?} drift={:?} residual {residual:?} against \
                             the best so far {best_residual:?}",
                            entry.label,
                            b.seeded_ground(),
                            e.mode,
                            e.driven,
                            e.age_short,
                            e.ground_drift,
                        );
                    }
                    let reaches = e.mode == legaia_engine_mode::mode::SceneMode::Battle
                        && e.driven.is_some_and(|d| d.is_some())
                        && e.age_short.is_none()
                        // Seeded elsewhere, the rounds ahead of the phase
                        // draw on other passes and can hold another cast:
                        // a re-run that seats a monster the first run did
                        // not (`off_field` above) is another fight.
                        && e.seated_monsters <= first_run.seated_monsters;
                    if !reaches {
                        break;
                    }
                    // A worse round is not the end of the iteration: the
                    // push a replay lands is not monotone in where it
                    // starts, so the next round, taken on this one's drift,
                    // can land nearer than any before it.
                    drift = e.ground_drift;
                    if !rule_best.as_ref().is_some_and(|(_, _, r)| residual >= *r) {
                        rule_best = Some((b, e, residual));
                    }
                }
                // A rule replaces the first run, or a rule that already
                // stands the fight nearer, only by a margin a framing can
                // read (`UNDRIFT_MIN`): a few units of residual either way
                // is two replays of one push, not a nearer ground. A
                // separation push is the clearest case: `FUN_80050BB8`
                // pushes a pair until it stands outside `(r_a + r_b) / 6`,
                // wherever it started, so seeding it back by the drift only
                // walks it further off and the residual wanders by a few
                // units round after round (`battle_bylon_theeder_v2_thunderbolt_mid_cast`:
                // `60`, `58`, `62`, `50`), while the bystander the last of
                // those rounds moved names the prompt framing's box.
                if let Some((b, e, residual)) = rule_best {
                    let nearer = match (residual, best_residual) {
                        (Some(r), Some(have)) => {
                            r + i64::from(crate::retail_compare_battle::UNDRIFT_MIN) <= have
                        }
                        _ => residual < best_residual,
                    };
                    if nearer {
                        best_residual = residual;
                        best = Some((b, e));
                    }
                }
            }
            match best {
                Some((b, e)) => {
                    undrifted = b;
                    (&undrifted, Some(e))
                }
                None => (battle, Some(first_run)),
            }
        }
        None => (battle, None),
    };
    // A replayed cast reaches its phase with every bystander's idle loop on
    // the replay's own clock, and the sway moves the body pairs the
    // separation pass measures through the whole cast: run the same stream
    // once more with each loop wound back to stand on the capture's cursor
    // at the phase (`RetailBattle::with_inflight_idle`), and keep it when it
    // still reaches the phase.
    let idled;
    let (battle, reached) = match reached {
        Some(first_run) if first_run.inflight.is_some_and(|t| t.is_some()) => {
            match battle.with_inflight_idle(&first_run.idle_advance, &first_run.idle_advance_source)
            {
                Some(b) => match crate::retail_compare_battle::run_engine_battle(
                    opts.extracted,
                    retail,
                    &b,
                    first_run.rng_seed,
                    reached_victims,
                ) {
                    Ok(e)
                        if e.mode == legaia_engine_mode::mode::SceneMode::Battle
                            && e.inflight.is_some_and(|t| t.is_some()) =>
                    {
                        idled = b;
                        (&idled, Some(e))
                    }
                    _ => (battle, Some(first_run)),
                },
                None => (battle, Some(first_run)),
            }
        }
        r => (battle, r),
    };
    let engine = match reached.or(off_pose.map(|(e, _)| e)).map(Ok).or(first) {
        Some(Ok(e)) => e,
        Some(Err(e)) => {
            report.unseeded = format!("seeding failed: {e:#}");
            return;
        }
        None => unreachable!("BATTLE_RNG_SEEDS is not empty"),
    };
    // A re-run sampled on a shorter age: the image child walks the same
    // drive, and the detail names the gate the run used.
    let aged;
    let battle = match engine.age_short {
        Some(accum) => {
            let mut b = battle.clone();
            b.span_gate = legaia_engine_capture::battle_drive::SpanGate::Age { accum };
            aged = b;
            &aged
        }
        None => battle,
    };
    let image = battle_image(opts, entry, retail, battle, &engine, report);
    // The shiny-Seru patch boosts a shiny monster's maxima at battle init
    // (`x135/100`, truncated). A maximum that reads exactly that over the
    // engine's disc value is the patch's write, not retail's, and is left
    // unscored like a probe's; any other difference still scores.
    let mut unscored = entry.ram_injected.clone();
    if is_shiny_seru_patch(entry.resident_patch.as_deref()) {
        for (m, (r, e)) in battle.monsters.iter().zip(&engine.monsters).enumerate() {
            let Some(r) = r else { continue };
            let boosted = |v: u16| (u32::from(v) * SHINY_BOOST_NUM / SHINY_BOOST_DEN) as u16;
            for (name, want, got) in [
                ("hp_max", r.hp_max, e.hp_max),
                ("mp_max", r.mp_max, e.mp_max),
            ] {
                if want != got && want == boosted(got) {
                    unscored.push(format!("m{m}.{name}"));
                }
            }
        }
    }
    let (mut ch, mut det) =
        crate::retail_compare_battle::compare_battle(retail, battle, &engine, &unscored);
    if let Some(img) = &image {
        ch.insert("image".into(), round3(img.within));
        det.insert("image".into(), img.detail());
    }
    // A state made on a patched disc replays that build's executable: what
    // the patch writes into a combatant (the shiny-Seru boost's `x135/100`
    // on a monster's maxima) is not retail behaviour, and a channel that
    // reads it says so instead of reading as an engine miss. So does the
    // frame: a party-swap patch draws its own battle models (the Delilas
    // captures' fighter where the engine draws the unpatched member).
    if let Some(patch) = entry.resident_patch.as_deref() {
        for key in ["enemy_hp", "battle_party", "image"] {
            if let Some(d) = det.get_mut(key) {
                d.push_str(&format!(
                    "; retail ran a patched executable (resident patch: {patch})"
                ));
            }
        }
    }
    report.image = image;
    report.detail.extend(det);
    report
        .detail
        .insert("stream".into(), format!("{:#010X}", engine.rng_seed));
    report.score = state_score(&ch);
    report.channels = ch;
}

/// The retail seats whose node mode word `+0x08` carries the near-camera ghost
/// bits (`FUN_8004DC68`'s `0x83000000`) on the displayed pass, as
/// `LEGAIA_SEAT_BATTLE_DRAWN_GHOSTS`; `None` for a sidecar with no `tint` rows.
pub(super) fn displayed_ghost_seats(tints: &[super::displayed_sidecar::TintRow]) -> Option<String> {
    use legaia_engine_battle_vm::battle_action::GHOST_BITS;
    let seats: Vec<String> = tints
        .iter()
        .filter(|t| t.mode & GHOST_BITS != 0)
        .map(|t| t.seat.to_string())
        .collect();
    (!tints.is_empty()).then(|| match seats.is_empty() {
        true => "none".to_string(),
        false => seats.join(","),
    })
}

/// The battle frame through `play-window --battle` (the fight's MAN row, or
/// its formation cell where no row carries it), when the retail frame is not
/// a fade.
pub(super) fn battle_image(
    opts: &RunOptions<'_>,
    entry: &CorpusEntry,
    retail: &RetailObs,
    battle: &crate::retail_compare_battle::RetailBattle,
    engine: &crate::retail_compare_battle::EngineBattle,
    report: &mut StateReport,
) -> Option<ImageScore> {
    let (exe, rf) = (opts.engine_exe?, retail.frame.as_ref()?);
    if crate::retail_compare_image::luma(rf) < crate::retail_compare_image::DARK_LUMA {
        report.detail.insert(
            "image".into(),
            "not scored: retail frame is a fade (near-black)".into(),
        );
        return None;
    }
    let flags = retail
        .save
        .as_ref()
        .map(system_flag_ids)
        .unwrap_or_default();
    let extra = crate::retail_compare_battle::play_window_args(battle, engine.man_row);
    // The child lands the save the headless seed landed: the fight's own
    // entry latches held back, and raised after its settle
    // (`LEGAIA_BATTLE_LATCHES`).
    let child_save = retail.save.clone().map(|mut save| {
        crate::retail_compare::clear_system_flags(&mut save, &battle.entry_latches);
        save
    });
    let mut env = vec![
        // The lead-in holds: the replay reaches the capture on the action
        // table and the default overrun, and the census and the span law (on
        // by default) take over at its gate. Under them the lead-in
        // re-dealt: `battle_doman_freed_strike`, `_jou_aluru_v3_strike`,
        // `_jou_freed_v3_strike` and `_nilboa_lava_face_strike` drew no frame.
        ("LEGAIA_LEADIN_TABLE_COST", "1".to_string()),
        ("LEGAIA_LEADIN_SPAN_LAW", "1".to_string()),
        (
            "LEGAIA_BATTLE_STAGE",
            format!(
                "{},{},{}",
                battle.stage_variant,
                u8::from(battle.keep_backdrop_object_1),
                battle.map_define
            ),
        ),
        // The slot-1 backdrop angle the displayed frame was drawn at: the
        // RAM's, less the two frames of winding the display lags it by.
        (
            "LEGAIA_BATTLE_BACKDROP_YAW",
            battle.displayed_backdrop_slot_1_yaw().to_string(),
        ),
        ("LEGAIA_BATTLE_RNG_SEED", engine.rng_seed.to_string()),
        // ... with the fight seated in the capture's order, as the headless
        // seed pinned it.
        (
            "LEGAIA_BATTLE_SEATS",
            legaia_engine_capture::seat_pin::seat_pin_to_env(&battle.monster_ids),
        ),
        // The headless seed settles the landed field before it seeds the
        // stream and arms the fight (`run_engine_battle`); so does the child.
        ("LEGAIA_BATTLE_SETTLE", SETTLE_TICKS.to_string()),
        // The mid-fight bars the headless seed put on its first battle tick.
        (
            "LEGAIA_BATTLE_BARS",
            legaia_engine_capture::bar_seeds::bar_seeds_to_env(&engine.hp_seed),
        ),
    ];
    // The party stats an earlier spell or item of the fight changed, for a
    // film's own action.
    if !battle.changed_stats.is_empty() {
        let row = |(seat, stats): &(u8, [u16; 10])| {
            std::iter::once(u16::from(*seat))
                .chain(*stats)
                .map(|w| w.to_string())
                .collect::<Vec<_>>()
                .join(":")
        };
        let rows: Vec<_> = battle.changed_stats.iter().map(row).collect();
        env.push(("LEGAIA_SEAT_PARTY_STATS", rows.join(",")));
    }
    // HARNESS: a prompt capture's party readouts caught mid-roll, stood on
    // at the capture tick (`LEGAIA_BATTLE_READOUT`) as the displayed frame
    // drew them: the RAM's roll walked back the passes the display lags it
    // by ([`displayed_readout`]).
    if matches!(
        battle.seed_plan(),
        crate::retail_compare_battle::SeedPlan::Menu { .. }
            | crate::retail_compare_battle::SeedPlan::Prompt
    ) {
        let readout: Vec<String> = battle
            .party_hp_shown
            .iter()
            .zip(&battle.party)
            .enumerate()
            .filter_map(|(slot, (shown, c))| {
                let (word, acc) = (*shown)?;
                let hp = c.as_ref()?.hp;
                if hp == 0 || (word == hp && acc == 0) {
                    return None;
                }
                // The seat lands ahead of the capture tick's own pass, which
                // steps the bar once more before the frame is drawn.
                let (word, acc) = displayed_readout(
                    word,
                    acc,
                    crate::retail_compare_battle::DISPLAY_LAG_PASSES + 1,
                );
                Some(format!("{slot}:{word}:{acc}"))
            })
            .collect();
        if !readout.is_empty() {
            env.push(("LEGAIA_BATTLE_READOUT", readout.join(",")));
        }
    }
    // ... and the re-seat of a driven action at its own seed pass.
    if let Some(seat) = battle.reseat_engine_seat(battle.party_count) {
        env.push(("LEGAIA_BATTLE_RESEAT", seat.to_string()));
        if let Some(app) = battle.capture_approach_yaw() {
            env.push(("LEGAIA_BATTLE_APPROACH_YAW", app.to_env()));
        }
    }
    // A shiny-Seru build's entry draw, which the child's `--retail` pin would
    // otherwise drop while the headless seed took it
    // (`RetailBattle::resident_shiny_seru`).
    if battle.resident_shiny_seru {
        env.push(("LEGAIA_BATTLE_SHINY_SERU", "1".to_string()));
    }
    // Each body on the keyframe the capture shows it at.
    let seeds = battle.engine_clip_cursors();
    if !seeds.is_empty() {
        env.push((
            "LEGAIA_SEAT_BATTLE_CLIPS",
            legaia_engine_capture::clip_cursors::clip_cursors_to_env(&seeds),
        ));
    }
    // ... and a body the display shows on the clip before a commit the
    // RAM already holds.
    let shown = battle.engine_image_displayed_clips();
    if !shown.is_empty() {
        env.push((
            "LEGAIA_SEAT_DISPLAYED_CLIPS",
            legaia_engine_capture::clip_cursors::clip_cursors_to_env(&shown),
        ));
    }
    // ... and a body that frame draws before its node's floor clip rose.
    let unclipped = battle.engine_image_displayed_floor_clips();
    if !unclipped.is_empty() {
        env.push((
            "LEGAIA_SEAT_DISPLAYED_FLOOR_CLIP",
            unclipped
                .iter()
                .map(u8::to_string)
                .collect::<Vec<_>>()
                .join(","),
        ));
    }
    // A party melee capture's landed hits, so the replayed combo deals
    // retail's amounts (`legaia_engine_capture::melee_hits`).
    let hits = battle.melee_hit_seeds();
    if !hits.is_empty() {
        env.push((
            "LEGAIA_BATTLE_MELEE_HITS",
            legaia_engine_capture::melee_hits::melee_hits_to_env(&hits),
        ));
    }
    if battle.mystic_shield {
        env.push(("LEGAIA_BATTLE_MYSTIC_SHIELD", "1".to_string()));
    }
    if let Some(w) = battle.displayed_backdrop_cue() {
        env.push(("LEGAIA_BATTLE_BACKDROP_CUE", w.to_string()));
    }
    if battle.displayed_latch_down() {
        env.push(("LEGAIA_DIAG_DISPLAYED_LATCH_DOWN", "1".to_string()));
    }
    if let Some(b) = battle.displayed_ambient_base() {
        env.push(("LEGAIA_BATTLE_AMBIENT_BASE", b.to_string()));
    }
    // The cast's live parts where retail's passes had put them: a part
    // rolled off `rand()` or aged by the frame-skip history stands where no
    // replay reproduces.
    if !battle.cast_parts.is_empty() {
        env.push((
            "LEGAIA_SEAT_CAST_PARTS",
            legaia_engine_capture::cast_parts::cast_parts_env(&battle.cast_parts),
        ));
    }
    // The stream word the displayed frame's jittered rings were dealt from
    // (`displayed_draw_rand`).
    if let Some(word) = battle.draw_rand {
        env.push(("LEGAIA_SEAT_DRAW_RAND", word.to_string()));
    }
    // ... and the effect-script table parts' rotation clocks, which carry
    // the frame step of the pass that seated them.
    if !battle.action_fx_parts.is_empty() {
        env.push((
            "LEGAIA_SEAT_ACTION_FX_PARTS",
            legaia_engine_capture::cast_parts::cast_parts_env(&battle.action_fx_parts),
        ));
    }
    // ... and as the RAM holds them, for a film (`cast-sequence.py
    // --physical`). The play window never reads it.
    if !battle.action_fx_parts_ram.is_empty() {
        env.push((
            "LEGAIA_SEAT_ACTION_FX_PARTS_RAM",
            legaia_engine_capture::cast_parts::cast_parts_env(&battle.action_fx_parts_ram),
        ));
    }
    // The effect pool's billboards as the displayed frame held them: where a
    // burning body's sheds and a master's randomized legs put each child is
    // the stream's history. An empty pool is seated too, which retires the
    // billboards a replay running behind retail's clock still carries.
    if let Some(children) = &battle.effect_children {
        env.push((
            "LEGAIA_SEAT_EFFECT_CHILDREN",
            legaia_engine_capture::effect_children::effect_children_env(children),
        ));
    }
    // ... and as the RAM holds them, where the two part: a film's seat
    // (`cast-sequence.py --physical`). The play window never reads it.
    if let Some(children) = &battle.effect_children_ram
        && battle.effect_children.as_ref() != Some(children)
    {
        env.push((
            "LEGAIA_SEAT_EFFECT_CHILDREN_RAM",
            legaia_engine_capture::effect_children::effect_children_env(children),
        ));
    }
    // ... and its masters still releasing children, which only a film walks
    // on from (`cast-sequence.py --physical`); a still draws children only.
    if let Some(masters) = &battle.effect_masters_ram
        && !masters.is_empty()
    {
        env.push((
            "LEGAIA_SEAT_EFFECT_MASTERS_RAM",
            legaia_engine_capture::effect_children::effect_masters_env(masters),
        ));
    }
    // ... and the after-image ghosts at the keyframes and ground the
    // capture's history ring held: the replay's ring runs on its own frame
    // step, so the walk's depths reach other keyframes of the swing.
    if !battle.ghost_ring.is_empty() {
        env.push((
            "LEGAIA_SEAT_GHOST_RING",
            legaia_engine_capture::ghost_ring::ghost_ring_to_env(&battle.ghost_ring),
        ));
    }
    // The live effect scrollers' rects as the displayed frame held them: a
    // scroller's rotation count is time since its effect was seated.
    if let Some(kv) = retail.vram_rects_env(opts.out_dir, &entry.label) {
        env.push(kv);
    }
    // A prompt capture of the evolved-Cort fight is dated by the arrival's
    // crystal columns: still up and fading ten vsyncs into the prompt
    // (`cort_evolved_card_first_menu`), gone later. The child takes the
    // frame at the same point of the engine's own columns rather than on
    // the fixed tick ([`RetailBattle::arrival_cue`]).
    if battle.seed_plan() == crate::retail_compare_battle::SeedPlan::Prompt
        && let Some(cue) = battle.arrival_cue
    {
        env.push((
            "LEGAIA_CAPTURE_ARRIVAL",
            cue.map_or_else(|| "gone".to_string(), |c| format!("cue:{c}")),
        ));
    }
    // ... standing where the capture's own stand: the replay runs the
    // arrival with the boss already on the pair this state holds.
    if battle.seed_plan() == crate::retail_compare_battle::SeedPlan::Prompt
        && battle.arrival_cue.is_some_and(|c| c.is_some())
        && let Some([x, y, z]) = battle.arrival_pos
    {
        env.push(("LEGAIA_SEAT_ARRIVAL_POS", format!("{x},{y},{z}")));
    }
    // A later capture of that fight holds no column, while a replay reaches
    // its strike inside the columns' life: they are retired on the frame.
    if battle.seed_plan() != crate::retail_compare_battle::SeedPlan::Prompt
        && battle.arrival_cue == Some(None)
    {
        env.push(("LEGAIA_SEAT_ARRIVAL_GONE", "1".to_string()));
    }
    // ... and the live mode-3 CLUT cyclers at the displayed frame's phase:
    // the evolved-Cort arena's flesh palette (record `0x80078760` on CLUT
    // `(32, 479)`) swings its hue add through `0x100` about every 130
    // vsyncs, and its phase is time since PROT 0968 seated it.
    if !retail.cell_fx.is_empty() {
        env.push((
            "LEGAIA_SEAT_CLUT_FX",
            legaia_engine_capture::field_seeds::cell_fx_env(&retail.cell_fx),
        ));
    }
    // A dome leg's special-battle word: the child starts the fight as a
    // formation too, so the word the arena session would hold is stamped.
    if battle.dome_leg() && battle.special_word != 0 {
        env.push((
            "LEGAIA_DIAG_BATTLE_SPECIAL_WORD",
            format!("{:x}", battle.special_word),
        ));
    }
    if !battle.entry_latches.is_empty() {
        env.push((
            "LEGAIA_BATTLE_LATCHES",
            battle
                .entry_latches
                .iter()
                .map(|f| format!("{f:x}"))
                .collect::<Vec<_>>()
                .join(","),
        ));
    }
    if let Some(pc) = battle.entry_park {
        env.push(("LEGAIA_BATTLE_SETTLE_PARK", pc.to_string()));
    }
    if !battle.entry_lowers.is_empty() {
        env.push((
            "LEGAIA_BATTLE_LOWERS",
            battle
                .entry_lowers
                .iter()
                .map(|f| format!("{f:x}"))
                .collect::<Vec<_>>()
                .join(","),
        ));
    }
    // The idle orbit is a clock: phase-align it to the retail instant when
    // retail's own orbit owns the yaw (the battle tick's prologue store,
    // gated on these command-flow bytes - `0x801D07AC..0x801D07CC`).
    // The frame on screen is two passes older. Where the battle tick's
    // store turns it, the orbit turns `2 * step` a pass, each of the lag's
    // passes on its own step (`v0_1_battle_command_menu`, step `2`: the
    // RAM's yaw reads `.976`, eight units back `1.000`;
    // `gaza2_card_first_menu`, step `3`: eight units back `.969`, twelve
    // `.995`). A landed pre-seed capture (flow `0xFF`, action `0x0A`) sits
    // in the wait arm, whose yaw turns by the round's turns-begun counter
    // (`RetailBattle::display_wait_yaw_back`): the orbit's `-2 * step` on the
    // round's first turn, the yaw counter's `+4 * step / 3` behind an
    // earlier one (`nilboa_lava_face_pre_fissure`, a later turn at step `3`:
    // eight units forward `.999`, the orbit's eight back `.996`).
    // Where the last action's framing still carries an open yaw record, its
    // walker owns the yaw instead, and the displayed frame stands where the
    // table walks back to (`RetailBattle::open_yaw_walk`).
    if battle.orbit_owns_yaw() {
        let back = if crate::retail_compare_battle::ORBIT_FLOWS.contains(&battle.flow) {
            ORBIT_YAW_PER_VSYNC * i32::from(battle.display_pass_lag)
        } else if battle.flow == 0xFF
            && battle.action_state == legaia_engine_battle_vm::battle_cam_script::WAIT_ARM_STATE
        {
            battle.display_wait_yaw_back
        } else {
            ORBIT_YAW_PER_VSYNC * 2 * i32::from(crate::retail_compare_battle::DISPLAY_LAG_PASSES)
        };
        let yaw = battle
            .open_yaw_walk()
            .unwrap_or_else(|| i32::from(retail.camera.yaw) + back)
            .rem_euclid(4096);
        env.push(("LEGAIA_BATTLE_ORBIT_YAW", yaw.to_string()));
    }
    // The item / magic window hand's bob phase on the displayed frame.
    if let Some(t) = retail.cursor_timers {
        env.push((
            "LEGAIA_SEAT_CURSOR_TIMERS",
            t.map(|v| v.to_string()).join(","),
        ));
    }
    // The play counter the displayed frame read: the play time and the list
    // triangles' blink.
    if let Some(v) = retail.play_counter {
        env.push(("LEGAIA_SEAT_PLAY_CLOCK", v.to_string()));
    }
    // The effect palette an earlier action's cue group left swapped in.
    if let Some(x) = retail.cue_clut_source {
        env.push(("LEGAIA_SEAT_CUE_CLUT", x.to_string()));
    }
    // The field's ambient parts where the battle parked them, for a run that
    // plays on to the return (`retail_stashed_part_vm`).
    if !retail.return_part_vm.is_empty() {
        env.push((
            "LEGAIA_DIAG_RETURN_PART_VM",
            legaia_engine_capture::field_seeds::part_vm_env(&retail.return_part_vm),
        ));
    }
    // ... its live sheets and posed parts whole (`retail_stashed_whole_parts`).
    if !retail.return_whole_parts.is_empty() {
        env.push((
            "LEGAIA_DIAG_RETURN_PARTS",
            legaia_engine_capture::field_seeds::whole_parts_env(&retail.return_whole_parts),
        ));
    }
    if !retail.return_part_keyframes.is_empty() {
        env.push((
            "LEGAIA_DIAG_RETURN_PART_KEYFRAMES",
            legaia_engine_capture::field_seeds::part_keyframes_env(&retail.return_part_keyframes),
        ));
    }
    if retail.return_title_row != 0 {
        env.push((
            "LEGAIA_DIAG_RETURN_TITLE_ROW",
            retail.return_title_row.to_string(),
        ));
    }
    if let Some(w) = retail
        .return_view_window
        .filter(|_| !retail.return_part_vm.is_empty())
    {
        env.push((
            "LEGAIA_DIAG_RETURN_VIEW_WINDOW",
            legaia_engine_capture::field_seeds::view_window_env(&w),
        ));
    }
    if let Some(b) = retail
        .return_region_box
        .filter(|_| !retail.return_part_vm.is_empty())
    {
        env.push((
            "LEGAIA_DIAG_RETURN_REGION_BOX",
            legaia_engine_capture::field_seeds::region_box_env(&b),
        ));
    }
    // ... and its placements' seats and motion streams
    // (`retail_stashed_streams`).
    if !retail.return_streams.is_empty() {
        let rows: Vec<_> = retail
            .return_streams
            .iter()
            .map(|s| (s.seat, s.x, s.z, s.heading))
            .collect();
        env.push((
            "LEGAIA_DIAG_RETURN_STREAMS",
            legaia_engine_capture::field_seeds::streams_env(&rows),
        ));
    }
    // ... and its clip words, morph lanes and player (`retail_stashed_field`).
    let field = &retail.return_field;
    if !field.object_clips.is_empty() {
        env.push((
            "LEGAIA_DIAG_RETURN_FIELD_CLIPS",
            object_clips_env(&field.object_clips),
        ));
    }
    if !field.morphs.is_empty() {
        env.push(("LEGAIA_DIAG_RETURN_FIELD_MORPHS", morphs_env(&field.morphs)));
    }
    if let Some(h) = field.heading {
        env.push(("LEGAIA_DIAG_RETURN_FIELD_HEADING", (h & 0x0FFF).to_string()));
    }
    if let Some(c) = field.player_clip {
        env.push((
            "LEGAIA_DIAG_RETURN_FIELD_PLAYER_CLIP",
            object_clips_env(&[c]),
        ));
    }
    // A round prompt caught with its far framing still walking: the
    // engine's own case-9 arm, stood as far along as retail's displayed
    // frame had come (`RetailBattle::menu_glide_left`).
    if battle.seed_plan() == crate::retail_compare_battle::SeedPlan::Prompt
        && let Some(left) = battle.menu_glide_left
    {
        env.push(("LEGAIA_SEAT_MENU_GLIDE_LEFT", format!("{left:.2}")));
        if let Some(p) = battle.menu_glide_pose {
            env.push((
                "LEGAIA_SEAT_MENU_GLIDE_POSE",
                format!(
                    "{},{},{},{},{},{},{}",
                    p.pitch, p.tr[0], p.tr[1], p.tr[2], p.focus[0], p.focus[1], p.focus[2]
                ),
            ));
        }
    }
    // The captured phase's glide starts where retail's stood, as the
    // headless channel aligns it (`BattleCamera::align_glide_origin`).
    // A replayed cast in the invoke `0x32`: the frame on screen is two game
    // frames back along retail's ease (`RetailBattle::cast_glide_aligned`).
    if battle.cast_glide_aligned() {
        env.push((
            "LEGAIA_BATTLE_CAM_ALIGN",
            legaia_engine_capture::camera_align::cam_align_to_env(&(
                battle.displayed_cam_live,
                battle.cam_tween.1,
            )),
        ));
    }
    // A replayed cast inside a module shot still walking: the frame on
    // screen two passes back along the shot's own table
    // (`RetailBattle::module_cam_aligned`).
    if battle.module_cam_aligned() {
        env.push((
            "LEGAIA_BATTLE_MODULE_CAM_ALIGN",
            legaia_engine_capture::camera_align::cam_align_to_env(&(
                battle.displayed_module_cam_live,
                battle.cam_tween.1,
            )),
        ));
    }
    // A module shot still walking, for a cast film that opens on the state
    // (`RetailBattle::module_shot_seat`).
    if let Some((end, left)) = battle.module_shot_seat() {
        env.push((
            "LEGAIA_SEAT_MODULE_SHOT",
            format!(
                "{},{left}",
                legaia_engine_capture::camera_align::cam_pose_to_env(&end)
            ),
        ));
    }
    // A summon close-up re-framed on the caster's body pair every pass: the
    // frame on screen stood on the pair of the pose three passes behind the
    // RAM's cursor, not the live pair (`RetailBattle::summon_focus`).
    // ... and its eye where the walker tasks name it
    // (`RetailBattle::summon_eye`).
    if let Some(eye) = battle.summon_eye.filter(|e| e.iter().any(Option::is_some))
        && std::env::var_os("LEGAIA_DIAG_NO_SUMMON_EYE").is_none()
    {
        let w = |v: Option<i32>| v.map_or_else(|| "-".to_string(), |v| v.to_string());
        env.push((
            "LEGAIA_BATTLE_SUMMON_EYE",
            format!("{},{},{}", w(eye[0]), w(eye[1]), w(eye[2])),
        ));
    }
    // A summon module's victims on the displayed frame's ground: the replay
    // knocks them back on its own passes (`RetailBattle::module_band_ground`).
    if !battle.module_band_ground.is_empty()
        && std::env::var_os("LEGAIA_DIAG_NO_MODULE_GROUND").is_none()
    {
        let pc = battle.party_count.clamp(1, 3);
        let snaps: Vec<_> = battle
            .module_band_ground
            .iter()
            .map(
                |&(seat, x, z)| legaia_engine_capture::ground_snap::GroundSnap {
                    slot: pc + seat - 3,
                    x,
                    z,
                    facing: battle.module_band_struck_facing(seat),
                    body: None,
                },
            )
            .collect();
        env.push((
            "LEGAIA_BATTLE_MODULE_GROUND",
            legaia_engine_capture::ground_snap::ground_snaps_to_env(&snaps),
        ));
    }
    if let Some([x, z]) = battle.summon_focus {
        env.push(("LEGAIA_BATTLE_SUMMON_FOCUS", format!("{x},{z}")));
    }
    // Every pad drive, as the headless seed snaps and aligns every driven
    // capture: a menu capture's case-0 close-up subtracts its member's
    // heading (`0x8F0 - actor[+0x46]`), which only the ground snap carries -
    // the replay never ran the earlier turn that left it.
    if matches!(
        battle.battle_drive(),
        Some(
            legaia_engine_capture::battle_drive::BattleDrive::Action { .. }
                | legaia_engine_capture::battle_drive::BattleDrive::Menu { .. }
        )
    ) {
        env.push((
            "LEGAIA_BATTLE_CAM_ALIGN",
            legaia_engine_capture::camera_align::cam_align_to_env(&if battle.displayed_camera() {
                // A walker the child stands on the displayed ground arms the
                // displayed pass's endpoints, not the RAM's.
                let end = if battle.walk_clock_capture() {
                    battle.displayed_cam_end
                } else {
                    battle.cam_tween.1
                };
                let live = if battle.camera_behind_commit() {
                    battle.displayed_commit_live()
                } else {
                    battle.displayed_cam_live
                };
                (live, end)
            } else {
                battle.cam_tween
            }),
        ));
        // The camera the cast set out from, off its pre-cast state
        // (`RetailObs::seat_cast_start`).
        if let Some(start) = battle.cast_start_cam {
            env.push((
                "LEGAIA_BATTLE_CAM_START",
                format!(
                    "{};{}",
                    legaia_engine_capture::battle_drive::engine_seat(
                        battle.active_actor,
                        battle.party_count.clamp(1, 3)
                    ),
                    legaia_engine_capture::camera_align::cam_align_to_env(&start)
                ),
            ));
        }
        // A walk-in body's walk that began inside the display lag: the frame
        // on screen is the replay's own (`RetailBattle::walk_entry_displayed`),
        // once the replay set out from retail's cast start. Set out from the
        // seed's, its band entry eases on another pose
        // (`battle_tunnelc_xain_bloody_horns_mid_cast`: yaw `3056`, retail's
        // about `3100`), and the walk back reads higher there.
        if battle.displayed_camera()
            && battle.cast_start_cam.is_some()
            && battle.walk_entry_displayed()
            && !battle.walk_entry_chained()
        {
            env.push(("LEGAIA_BATTLE_CAM_OWN_DISPLAYED", "1".to_string()));
            // The walk back across arm 0, once per style it may have rolled:
            // the child stands on the one its own replay lands nearest.
            if let Some(poses) = battle.walk_entry_poses {
                env.push((
                    "LEGAIA_BATTLE_CAM_WALK_ENTRY",
                    poses
                        .iter()
                        .map(legaia_engine_capture::camera_align::cam_pose_to_env)
                        .collect::<Vec<_>>()
                        .join(";"),
                ));
            }
        }
        // The displayed pose's other walk-back root, for the child to pick
        // between on its own passes (`pick_displayed_roots`).
        if battle.displayed_camera()
            && !battle.camera_behind_commit()
            && let Some(alt) = battle.displayed_cam_alt
        {
            env.push((
                "LEGAIA_BATTLE_CAM_ALIGN_ALT",
                format!(
                    "{};{}",
                    legaia_engine_capture::camera_align::cam_pose_to_env(&alt),
                    legaia_engine_capture::camera_align::cam_pose_to_env(&battle.cam_tween.0)
                ),
            ));
        }
        env.push((
            "LEGAIA_BATTLE_GROUND_SNAP",
            legaia_engine_capture::ground_snap::ground_snaps_to_env(
                &if battle.displayed_camera() {
                    battle.engine_image_ground_snaps()
                } else {
                    battle.engine_ground_snaps()
                },
            ),
        ));
        // The bystanders' target bytes, which a film's release at its gate
        // stands with the ground (`RetailBattle::engine_seat_targets`).
        let targets = battle.engine_seat_targets();
        if !targets.is_empty() {
            env.push((
                "LEGAIA_BATTLE_SEAT_TARGETS",
                targets
                    .iter()
                    .map(|(s, t)| format!("{s}:{t}"))
                    .collect::<Vec<_>>()
                    .join(","),
            ));
        }
        // The pairs the RAM holds, beside the displayed frame's: a film runs
        // on from the gate on the RAM's clip cursors (the cast-sequence
        // oracle drops `LEGAIA_SEAT_DISPLAYED_CLIPS`), so it stands on the
        // RAM's ground too, and `cast-sequence.py --physical` seats this in
        // place of `LEGAIA_BATTLE_GROUND_SNAP`. Stood on the displayed pair,
        // a walker whose ring slot sits across its walk's loop cut starts the
        // film two passes back along its walk on the RAM's cursor, reaches
        // the cut two passes late, and strikes from another pair
        // (`battle_nilboa_gi_delilas_strike`: `384` seated against the RAM's
        // `204`). The play window never reads it.
        if battle.displayed_camera() {
            let ram = battle.engine_ground_snaps();
            if ram != battle.engine_image_ground_snaps() {
                env.push((
                    "LEGAIA_BATTLE_GROUND_SNAP_RAM",
                    legaia_engine_capture::ground_snap::ground_snaps_to_env(&ram),
                ));
            }
        }
        if battle.displayed_camera() {
            env.push((
                "LEGAIA_BATTLE_GHOST_POSE",
                legaia_engine_capture::camera_align::cam_pose_to_env(&battle.displayed_ghost_pose),
            ));
            let seats = battle.engine_image_displayed_seats();
            if !seats.is_empty() {
                env.push((
                    "LEGAIA_BATTLE_DISPLAYED_SEAT",
                    legaia_engine_capture::ground_snap::ground_snaps_to_env(&seats),
                ));
            }
            let bystanders = battle.engine_image_displayed_bystanders();
            if !bystanders.is_empty() {
                env.push((
                    "LEGAIA_BATTLE_DISPLAYED_BYSTANDERS",
                    legaia_engine_capture::ground_snap::ground_snaps_to_env(&bystanders),
                ));
            }
        }
        if battle.displayed_camera_on_agreement() {
            env.push((
                "LEGAIA_BATTLE_CAM_ALIGN_DISPLAYED",
                legaia_engine_capture::camera_align::cam_align_to_env(&(
                    battle.displayed_cam_live,
                    battle.cam_tween.1,
                )),
            ));
        }
    }
    env.push((
        "LEGAIA_BATTLE_CAMERA_OPTION",
        battle.camera_option.to_string(),
    ));
    env.push(("LEGAIA_SOUND_OPTION", battle.sound_option.to_string()));
    // Retail's HUD glides had all landed: the frame shows every plate at its
    // rest seat whatever the replay's own seed-to-phase time was (a seat
    // seeded on its captured ground skips the approach retail spent the
    // sixteen-frame raise on).
    // A menu capture whose displayed frame predates every glide in flight
    // shows the surface before them, which the player sat on: landed.
    let displayed_menu = battle.displayed_menu_flow().is_some();
    if battle.hud_glides_landed || displayed_menu {
        env.push(("LEGAIA_SEAT_HUD_GLIDES_LANDED", "1".to_string()));
    }
    if battle.ai_counter != 0 {
        env.push(("LEGAIA_SEAT_AI_COUNTER", battle.ai_counter.to_string()));
    }
    // Element Change's arm 0 rolled its element into that counter: a capture
    // past it names the roll the replay's own arm must land on.
    if battle.queued_action == 0xAF && battle.action_state == 0x70 && battle.module_phase > 0 {
        env.push(("LEGAIA_SEAT_ELEMENT_ROLL", battle.ai_counter.to_string()));
    }
    // Death Game's arm 0 dealt its table before the capture: a replay's own
    // deal draws another order, so a capture past that arm names retail's.
    // A harness seat (`World::death_game_deal_seat`).
    if battle.queued_action == 0x76
        && battle.action_state == 0x70
        && battle.module_phase > 0
        && battle.death_game_table.iter().all(|v| (1..=4).contains(v))
    {
        let t: Vec<String> = battle.death_game_table.iter().map(u32::to_string).collect();
        env.push(("LEGAIA_SEAT_DEATH_GAME_DEAL", t.join(",")));
    }
    if battle.move_label_unseen() {
        env.push(("LEGAIA_SEAT_MOVE_LABEL_UNSEEN", "1".to_string()));
    }
    if battle.camera_behind_commit() {
        env.push(("LEGAIA_SEAT_CAM_BEHIND_COMMIT", "1".to_string()));
    }
    // A flash's blend and lanes still draining on any seat:
    // time since the flash, which no replay keeps (`displayed_tint_blend`).
    // A sidecar's `tint` rows name the displayed pass's own words for a seat
    // in the decay arm, a blend the RAM's pass holds spent among them
    // (`displayed_sidecar::TintRow`).
    const NEUTRAL_LANES: u32 = 0x2008_0200;
    let blends: Vec<String> = battle
        .tint_blends
        .iter()
        .enumerate()
        .filter_map(|(s, b)| {
            let drawn = retail
                .displayed_tints
                .iter()
                .find(|t| usize::from(t.seat) == s && t.arm == 0 && t.lanes & 0x3FFF_FFFF != 0)
                .map(|t| {
                    (
                        t.blend.min(0xFFFF) as u16,
                        (t.lanes != NEUTRAL_LANES).then_some(t.lanes),
                    )
                });
            drawn.or(*b).map(|(b, lanes)| match lanes {
                Some(l) => format!("{s}:{b}:{l}"),
                None => format!("{s}:{b}"),
            })
        })
        .collect();
    if !blends.is_empty() {
        env.push(("LEGAIA_SEAT_TINT_BLENDS", blends.join(",")));
    }
    // A bystander dim still easing: the lanes the displayed frame drew
    // (`displayed_dim_lanes`).
    if std::env::var_os("LEGAIA_DIAG_S4_NO_DIM_LANES").is_none() && !battle.dim_lanes.is_empty() {
        let dims: Vec<String> = battle
            .dim_lanes
            .iter()
            .map(|(s, b, l)| format!("{s}:{b}:{l}"))
            .collect();
        env.push(("LEGAIA_SEAT_DIM_LANES", dims.join(",")));
    }
    // A fixed-colour arm still easing: the lanes the displayed frame drew
    // (`displayed_arm_lanes`).
    if !battle.arm_lanes.is_empty() {
        let arms: Vec<String> = battle
            .arm_lanes
            .iter()
            .map(|(s, l)| format!("{s}:{l}"))
            .collect();
        env.push(("LEGAIA_SEAT_ARM_LANES", arms.join(",")));
    }
    // Glides still in flight: each seated on the elapsed the displayed
    // frame shows (`HudGlideSeat`).
    if !battle.hud_glides.is_empty() && !displayed_menu {
        env.push((
            "LEGAIA_SEAT_HUD_GLIDES",
            legaia_engine_capture::hud_glide::HudGlideSeat::to_env(&battle.hud_glides),
        ));
    }
    // The same records as the RAM holds them, for a film that runs on from
    // the state's instant: `cast-sequence.py --physical` seats this in place
    // of `LEGAIA_SEAT_HUD_GLIDES`, at the film's gate. The play window never
    // reads it.
    if !battle.hud_glides_ram.is_empty() {
        env.push((
            "LEGAIA_SEAT_HUD_GLIDES_RAM",
            legaia_engine_capture::hud_glide::HudGlideSeat::to_env(&battle.hud_glides_ram),
        ));
    }
    // The weapon trail's scratch: a strike whose sweep reaches two steps
    // draws onto the third an earlier sweep left, which the replay, starting
    // on this action, never made.
    if !battle.trail_scratch.is_empty() {
        let v: Vec<String> = battle.trail_scratch.iter().map(i16::to_string).collect();
        env.push(("LEGAIA_SEAT_TRAIL_SCRATCH", v.join(",")));
    }
    // The combo cluster still leaving: the values it shows, which a replay
    // that starts on the next actor never counted.
    if let Some((hits, total)) = battle.combo_close.filter(|_| !displayed_menu) {
        env.push(("LEGAIA_SEAT_COMBO_CLOSE", format!("{hits}:{total}")));
    }
    // Who the Done band's closing glides name: the finished actor, the bar's
    // member and the finished actor's target, on engine seats.
    if let Some((actor, member, struck)) = battle.hud_close_seats.filter(|_| !displayed_menu) {
        let pc = battle.party_count.clamp(1, 3);
        env.push((
            "LEGAIA_SEAT_HUD_CLOSE",
            [Some(actor), Some(member), struck]
                .into_iter()
                .flatten()
                .map(|s| legaia_engine_capture::battle_drive::engine_seat(s, pc).to_string())
                .collect::<Vec<_>>()
                .join(","),
        ));
    }
    // The numerals the displayed frame drew, off retail's own packets
    // (`displayed_popup_cells`); where they cannot be read, the newest
    // numeral's rise (`popup_age_seat`) on the engine seat of its struck
    // pool slot.
    // A frame two passes behind the RAM's takes the renderer's own layout
    // instead (`displayed_popup_law`): the cells' centres are projections of
    // the struck bodies' ring trios, which no corner step reproduces.
    let law = battle
        .popup_law
        .as_ref()
        .filter(|_| std::env::var_os("LEGAIA_DIAG_NO_POPUP_LAW").is_none());
    if let Some(seats) = law {
        env.push((
            "LEGAIA_SEAT_POPUP_LAW",
            crate::retail_compare_battle::popup_law_to_env(seats),
        ));
    }
    if let Some(cells) = battle.popup_cells.as_ref().filter(|_| law.is_none()) {
        env.push((
            "LEGAIA_SEAT_POPUP_CELLS",
            crate::retail_compare_battle::popup_cells_to_env(cells),
        ));
    }
    if let Some((slot, age)) = battle.popup_age.filter(|_| battle.popup_cells.is_none()) {
        let seat =
            legaia_engine_capture::battle_drive::engine_seat(slot, battle.party_count.clamp(1, 3));
        env.push(("LEGAIA_SEAT_POPUP_AGE", format!("{seat}:{age}")));
    }
    // A Spirit turn's bar and plate, sized as retail sized them.
    if let Some((width, plate)) = battle.spirit_gauge {
        env.push(("LEGAIA_SEAT_SPIRIT_GAUGE", format!("{width},{plate}")));
    }
    // The arts entry's Triangle list, open on the capture's page with its
    // window as far in as retail's had slid.
    if let Some((page, slide)) = battle.arts_list {
        env.push(("LEGAIA_SEAT_ARTS_LIST", format!("{page},{slide}")));
    }
    // A capture taken mid-cast replays its cast and is captured on its phase
    // (the gate), with the fixed tick as the deadline.
    // The capture's own frame step over its last stretch, as the headless
    // seed ran it (`RetailBattle::frame_step_seed`).
    if !battle.replay_prices_party_step() {
        env.push(("LEGAIA_BATTLE_PARTY_STEP", "0".to_string()));
    }
    // The capture's frame-cost ring, for a film that runs on from the gate
    // (`LEGAIA_DIAG_CAST_SEQ_BEGIN=gate`): the child stands the engine's ring
    // there once the gate opens and runs the frames after it on the ring,
    // whatever step the walk up to it was pinned to. Only for a capture in the
    // physical strike loop `0x1E..=0x20`: a cast's module arms run on their own
    // step tables, and the frames between them measured worse off the pin (the
    // Death Game films, `image` `-.05`).
    if let Some((entries, cursor)) = battle
        .cost_ring
        .filter(|_| (0x1E..=0x20).contains(&battle.action_state))
    {
        let list: Vec<String> = entries.iter().map(u16::to_string).collect();
        env.push((
            "LEGAIA_BATTLE_COST_RING",
            format!("{};{cursor}", list.join(",")),
        ));
    }
    if let Some((step, state, from, hold)) = battle.image_frame_step_seed() {
        let from = from.map_or(String::new(), |(clip, cursor)| format!(",{clip},{cursor}"));
        env.push(("LEGAIA_BATTLE_FRAME_STEP", format!("{step},{state}{from}")));
        if let Some(hold) = hold {
            env.push(("LEGAIA_BATTLE_FRAME_STEP_AFTER_ACCUM", hold.to_string()));
        }
        if let Some(phase) = battle.frame_step_seed_phase() {
            env.push(("LEGAIA_BATTLE_FRAME_STEP_PHASE", phase.to_string()));
            // A capture-band seed (`RetailBattle::capture_band_seed_priced`)
            // opens on the pass that enters the arm, and the band's opening
            // passes are priced on the census from the pager on, not on the
            // lead-in's action-state table (`LEGAIA_DIAG_LEADIN_BAND`): the
            // table's PCSX-Redux row over Mednafen's poll share read `647`
            // a pass where `cort_evolved_final_crisis_mid_cast`'s ring holds
            // `333..390` (`cort_mystic_circle_mid_cast` `5374` differing
            // pixels to `13`). An arm-scoped seed opens on the pass that
            // stores the arm's phase.
            if battle.capture_band_seed_priced() {
                env.push(("LEGAIA_DIAG_FRAME_STEP_PHASE_ENTRY", "1".to_string()));
                env.push(("LEGAIA_DIAG_LEADIN_BAND", "1".to_string()));
            }
        }
        // A capture-band seed is the capture arm's ring: the arms after it
        // run the band's own tables (`BattleState::frame_step_seed_until`).
        if state == 0x70 {
            env.push((
                "LEGAIA_DIAG_FRAME_STEP_SEED_ARM",
                battle.module_phase.to_string(),
            ));
        }
    }
    // Diagnostic: the image child's whole seat, as handed over.
    if std::env::var_os("LEGAIA_RC_CHILD_ENV").is_some() {
        eprintln!("[rc-env] {:?}", env);
    }
    let mut tick = crate::retail_compare_battle::BATTLE_CAPTURE_TICK
        + u64::from(engine.prompt_tick.unwrap_or(0));
    // The arrival gate's deadline: the columns live about a hundred ticks
    // past the hand-back, longer than the fixed settle.
    if battle.seed_plan() == crate::retail_compare_battle::SeedPlan::Prompt
        && battle.arrival_cue.is_some()
    {
        tick += legaia_engine_capture::arrival_gate::ARRIVAL_GATE_SLACK;
    }
    if let (Some(seed), Some(gate)) = (battle.inflight_cast(), battle.display_phase_gate()) {
        if engine.inflight == Some(None) {
            report.detail.insert(
                "image".into(),
                "not scored: the replayed cast never reached the capture's phase headlessly".into(),
            );
            return None;
        }
        let ground: Vec<String> = seed
            .ground
            .iter()
            .map(|g| g.map_or_else(|| "-".to_string(), |[x, z]| format!("{x}:{z}")))
            .collect();
        let idle: Vec<String> = seed
            .idle
            .iter()
            .map(|c| c.map_or_else(|| "-".to_string(), |c| c.to_string()))
            .collect();
        if let Some((x, z, f)) = battle.summon_seat_seed() {
            env.push(("LEGAIA_SEAT_SUMMON_SEAT", format!("{x}:{z}:{f}")));
        }
        env.push((
            "LEGAIA_BATTLE_INFLIGHT",
            format!(
                "{},{},{};{};{}",
                seed.caster,
                seed.spell_id,
                seed.target,
                ground.join(","),
                idle.join(",")
            ),
        ));
        // On the battle-frame cadence a `0x32` capture's displayed frame is
        // the pass before the state was entered (`0x29`'s summon-route pass):
        // the RAM gate holds one whole pass in `0x32`, and the display is two
        // passes older. A gate on the state cannot name it, so the child
        // takes the RAM's gate and re-runs to the tick the display lag back
        // (`LEGAIA_CAPTURE_DISPLAY_LAG`, the retake).
        let ram_gate = battle.phase_gate();
        match ram_gate {
            Some(g)
                if g.camera_pass
                    && battle.display_lag > 0
                    && legaia_engine_session::native::battle_frame_cadence_on() =>
            {
                env.push(("LEGAIA_CAPTURE_GATE", g.to_env()));
                env.push(("LEGAIA_CAPTURE_DISPLAY_LAG", battle.display_lag.to_string()));
            }
            _ => env.push(("LEGAIA_CAPTURE_GATE", gate.to_env())),
        }
        // A state saved past the flip shows its fades on the table of the
        // fade actor's own pass, nearer the RAM than the frame the gate
        // places (`displayed_fade_lag_vsyncs`): the frame stays where the
        // gate put it, and its fades step on to the displayed ones.
        let lead = battle.display_lag.saturating_sub(battle.display_fade_lag);
        if lead > 0 && gate.fade.is_some() {
            env.push(("LEGAIA_SEAT_FADE_LEAD", lead.to_string()));
        }
        tick += crate::retail_compare_battle::INFLIGHT_DEADLINE;
    }
    // A menu capture or any other action in flight is walked there through
    // the pad path, the same drive the headless seed ran, and captured the
    // first frame it holds.
    if let Some(drive) = battle.image_drive() {
        if engine.driven == Some(None) {
            report.detail.insert(
                "image".into(),
                "not scored: the pad drive never reached the capture's phase headlessly".into(),
            );
            return None;
        }
        env.push(("LEGAIA_BATTLE_DRIVE", drive.to_env()));
        // The display shows the frame two game frames older than the RAM;
        // where it measures better the child re-runs to it
        // (`RetailBattle::display_retake`).
        if battle.stand_on_displayed_pose() {
            env.push(("LEGAIA_BATTLE_CAM_STAND_DISPLAYED", "1".to_string()));
            // A cast's shot, its capture band's too, sets out from framings the
            // replay passes
            // through too, so where the RAM leaves a landed word a few values
            // the replay's own last step onto the endpoint names one.
            if matches!(battle.action_state, 0x28..=0x2E | 0x70)
                && !battle.displayed_open_words.is_empty()
            {
                env.push((
                    "LEGAIA_BATTLE_CAM_OPEN_WORDS",
                    legaia_engine_capture::camera_align::open_words_to_env(
                        &battle.displayed_open_words,
                    ),
                ));
            }
        }
        if battle.display_retake() {
            if battle.retake_across_band_entry() {
                env.push(("LEGAIA_CAPTURE_RETAKE_ENTRY", "1".to_string()));
                // The module countdown's gate can open a pass after the one
                // whose parts are the RAM's: the retake counts back from the
                // pass the part list's age names (harness).
                if battle.action_state == 0x70 && battle.part_ages.len() >= 2 {
                    env.push((
                        "LEGAIA_CAPTURE_PART_AGES",
                        battle
                            .part_ages
                            .iter()
                            .map(|(r, w)| format!("{r:x}:{w}"))
                            .collect::<Vec<_>>()
                            .join(","),
                    ));
                }
            }
            if battle.retake_on_shot_only() {
                env.push((
                    "LEGAIA_CAPTURE_DISPLAY_LAG",
                    battle.drive_display_lag().to_string(),
                ));
                env.push(("LEGAIA_CAPTURE_RETAKE_SHOT", "1".to_string()));
                if let Some(p) = battle
                    .retake_turning_pose()
                    .or_else(|| battle.retake_stale_walk_pose())
                {
                    env.push((
                        "LEGAIA_CAPTURE_RETAKE_POSE",
                        format!(
                            "{},{},{},{},{},{},{},{}",
                            p.pitch,
                            p.yaw,
                            p.tr[0],
                            p.tr[1],
                            p.tr[2],
                            p.focus[0],
                            p.focus[1],
                            p.focus[2]
                        ),
                    ));
                } else if let Some(yaw) = battle.retake_turning_yaw() {
                    env.push(("LEGAIA_CAPTURE_RETAKE_YAW", yaw.to_string()));
                }
            } else {
                env.push(("LEGAIA_CAPTURE_DISPLAY_LAG", battle.display_lag.to_string()));
            }
        }
        tick += legaia_engine_capture::battle_drive::DRIVE_DEADLINE.max(u64::from(drive.budget()));
    }
    // The camera the displayed frame was drawn with, recorded by the
    // capture at that pass's view build (`DisplayedFrame::battle_pose`):
    // stood on after every other seat, in place of the walk-backs' pick.
    if let Some(p) = retail.displayed.as_ref().and_then(|d| d.battle_pose()) {
        env.push((
            "LEGAIA_SEAT_BATTLE_DRAWN_CAM",
            legaia_engine_capture::camera_align::cam_pose_to_env(&p),
        ));
    }
    // ... and the bodies that pass drew as near-camera ghosts, off the
    // sidecar's `tint` rows.
    if let Some(ghosts) = displayed_ghost_seats(&retail.displayed_tints) {
        env.push(("LEGAIA_SEAT_BATTLE_DRAWN_GHOSTS", ghosts));
    }
    // ... and where it drew them, off its `body` rows.
    if !retail.displayed_bodies.is_empty() {
        let bodies: Vec<String> = retail
            .displayed_bodies
            .iter()
            .map(|b| {
                format!(
                    "{}:{}:{}:{}:{}:{}",
                    b.seat, b.x, b.z, b.heading, b.clip, b.cursor
                )
            })
            .collect();
        env.push(("LEGAIA_SEAT_BATTLE_DRAWN_BODIES", bodies.join(",")));
    }
    match crate::retail_compare_image::engine_frame_with(
        exe,
        opts.extracted,
        &retail.scene,
        None,
        &extra,
        &env,
        tick,
        opts.out_dir,
        &entry.label,
        // The card-load resume the headless side seeds with, so the frame's
        // party is retail's (levels, equipment, HP / MP on the HUD, the
        // assembled battle meshes) rather than the New Game template the
        // bare door entry seeds. The door with the system flags stays the
        // fallback for a state whose save window does not lift.
        match child_save.as_ref() {
            Some(save) => crate::retail_compare_image::FrameEntry::Resume(save),
            None => crate::retail_compare_image::FrameEntry::Door(&flags),
        },
    ) {
        Ok(ef) => {
            if let Some(dir) = opts.out_dir {
                crate::retail_compare_image::write_report_frames(dir, &entry.label, rf, &ef);
            }
            Some(crate::retail_compare_image::score(rf, &ef))
        }
        Err(e) => {
            report
                .detail
                .insert("image".into(), format!("engine frame failed: {e:#}"));
            None
        }
    }
}

/// A party HP readout `(+0x172, +0x10)` walked back `passes` passes of the
/// bar step (`FUN_80047430`: `+0x172 -= q`, `+0x10 -= q`, `q` the
/// accumulator's quarter rounded away from zero), so a prompt capture's
/// rolling figure reads as the displayed frame drew it, not as the RAM holds
/// it. The step keeps `+0x172 - +0x10` fixed, so each earlier accumulator
/// is the `a` with `a - q(a)` equal to the later one; of two such (the step
/// is not one-to-one) the smaller is taken. A drained accumulator stops the
/// walk: the pass that drained it cannot be told from a rest.
///
/// HARNESS: the readout's displayed frame (`LEGAIA_BATTLE_READOUT`).
pub(crate) fn displayed_readout(word: u16, acc: i32, passes: u16) -> (u16, i32) {
    use legaia_engine_battle_vm::battle_hp_bar::quarter_step;
    let (mut word, mut acc) = (word, acc);
    for _ in 0..passes {
        if acc == 0 {
            break;
        }
        let guess = acc + acc / 3;
        let Some(prev) = (guess - 4..=guess + 4)
            .filter(|&a| a.signum() == acc.signum() && a - quarter_step(a) == acc)
            .min_by_key(|a| a.abs())
        else {
            break;
        };
        word = word.wrapping_add(quarter_step(prev) as u16);
        acc = prev;
    }
    (word, acc)
}

#[cfg(test)]
mod shiny_patch_tests {
    use super::is_shiny_seru_patch;

    /// The corpus's shiny states carry the build's layout in the tag; a
    /// party-swap or unpatched state takes retail's entry with no shiny draw.
    #[test]
    fn shiny_seru_tag_selects_the_entry_draw() {
        assert!(is_shiny_seru_patch(Some(
            "shiny-seru (earlier SCUS layout)"
        )));
        assert!(is_shiny_seru_patch(Some("shiny-seru")));
        assert!(!is_shiny_seru_patch(Some("party swap")));
        assert!(!is_shiny_seru_patch(None));
    }
}

#[cfg(test)]
mod displayed_ghost_tests {
    use super::displayed_ghost_seats;
    use crate::retail_compare::displayed_sidecar::TintRow;

    fn row(seat: u8, mode: u32) -> TintRow {
        TintRow {
            pass: 1,
            seat,
            lanes: 0x2008_0200,
            mode,
            blend: 0,
            arm: 0,
            colour: 0,
            weight: 0,
        }
    }

    #[test]
    fn the_mode_word_names_the_ghosted_seats() {
        assert_eq!(displayed_ghost_seats(&[]), None, "no rows, no seat");
        assert_eq!(displayed_ghost_seats(&[row(4, 0)]).unwrap(), "none");
        let rows = [row(0, 0x8300_0000), row(2, 0), row(3, 0x8300_0000)];
        assert_eq!(displayed_ghost_seats(&rows).unwrap(), "0,3");
    }
}
