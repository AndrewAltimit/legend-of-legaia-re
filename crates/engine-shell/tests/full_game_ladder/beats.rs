//! The beats pass: the talks, door and prop touches a segment plays in a
//! scene before leaving it.

use super::*;

/// Walk-on beat records tried per scene visit.
pub(super) const MAX_BEATS: usize = 120;

/// Touches one prop beat may take in a row while it turns like a dial
/// ([`play_beats`]): a `stone` statue's four facings and two touches that
/// land while it is still turning.
const DIAL_TURNS: usize = 6;

/// Idle ticks between two turns of a dial.
const DIAL_SETTLE_TICKS: usize = 90;

/// The **beats** pass of the seated tier: in the loaded field scene, approach
/// every boss stager whose park gate is clear (the touch dispatch runs its
/// placement record) and step onto every gate-1 walk-on tile whose
/// partition-2 record the live flags let spawn and which is not a door. This
/// is how the seated tier plays a story beat a player triggers by walking
/// somewhere; beats that wait on a conversation, a menu or an item stay
/// unplayed. `Ok(Some(scene))` when a beat left the scene.
pub(super) fn play_beats(
    session: &mut NativeSession,
    log: &mut Vec<String>,
) -> Result<Option<String>, String> {
    use legaia_engine_field::man_field_scripts::{boss_stager_placements, partition2_record_gates};
    // The arrival pass's upkeep (Best Equipment, the shop, a heal) closes
    // its menu just before this, and the retail-faithful close holds `Menu`
    // for the field's reload: `garmel` was read as no field and left
    // unplayed.
    wait_out_menu_close(session);
    if session.host.world.mode != SceneMode::Field {
        return Ok(None);
    }
    let name = scene_name(session);
    let Some((mf, man, triggers)) = scene_man_and_triggers(session) else {
        return Ok(None);
    };
    let before: BTreeSet<u16> = flags_of_world(session);
    let mut ran = 0usize;
    let finish = |session: &NativeSession, log: &mut Vec<String>, ran: usize| {
        let gained = flags_of_world(session).difference(&before).count();
        log.push(format!("{name}: {ran} beat(s) run, +{gained} flag(s)"));
    };
    let doors: BTreeSet<u8> = overworld_portal_sites(&mf, &man, &triggers)
        .iter()
        .map(|s| s.record)
        .collect();
    // A tile reaches a record only when no earlier entry claims it: the
    // dispatch takes the first primary-then-fallback match
    // (`FUN_801D5630`), so a fallback band shadowed by a primary entry on
    // the same tile never fires its own record.
    let mut first_tile: BTreeMap<u8, (u8, u8)> = BTreeMap::new();
    // Every tile of each band, for a walk that cannot reach the first.
    let mut band: BTreeMap<u8, Vec<(u8, u8)>> = BTreeMap::new();
    for t in triggers.iter().filter(|t| t.gate == 1) {
        let owner = triggers
            .iter()
            .find(|u| (u.tile_x, u.tile_z) == (t.tile_x, t.tile_z));
        if owner.is_some_and(|u| u.record == t.record && u.gate == 1) {
            first_tile.entry(t.record).or_insert((t.tile_x, t.tile_z));
            band.entry(t.record).or_default().push((t.tile_x, t.tile_z));
        }
    }
    // A scene whose story waits behind a staged fight on a walk-on band
    // (`dohaty` P2[10], Dohati) is crossed for that fight: the continuous
    // hand runs from the scene's random encounters on the way, as a player
    // does who means to meet the boss with what the party has
    // ([`continuous::SAVING_FOR_BOSS`]).
    // A staging band still ahead counts even while another band's flag
    // gates it: `rikuroa` P2[47] stages the 640-HP row 16 against a Noa
    // alone (C1 `0x284`, set by the win) behind P2[46]'s `0x283` (its C2),
    // and the scene's random fights, taken while P2[47] still read as
    // gated, left her 272 of 423 on a stream whose bag held one heal.
    let staging_ahead = first_tile.keys().any(|&rec| {
        record_stages_fight(&mf, &man, 2, usize::from(rec))
            && partition2_record_gates(&mf, &man, usize::from(rec))
                .is_some_and(|(c1, _)| session.host.world.p2_record_gates_pass(&c1, &[]))
    });
    let _saving = continuous::SavingForBoss::arm(pad_hand() && staging_ahead);
    // Talk and walk-on beats unlock each other (a conversation sets the flag
    // a walk-on record's C2 gate needs, and a walk-on cutscene sets the flag
    // a conversation branches on), so both passes repeat while a round still
    // gains flags. Each beat plays at most once per scene visit.
    let mut walked: BTreeSet<u8> = BTreeSet::new();
    let mut touched: BTreeSet<u8> = BTreeSet::new();
    let mut examined: BTreeSet<(u8, u8)> = BTreeSet::new();
    // Props examined to no effect, with the flags they were examined under.
    let mut dry_props: BTreeMap<(u8, u8), BTreeSet<u16>> = BTreeMap::new();
    // Refused props played again this pass, by anchor ([`rearm_reachable`]).
    let mut rearmed_refusals: BTreeMap<(u8, u8), u32> = BTreeMap::new();
    let overreach = overreaching_records(session, &mf, &man, 2);
    // A stager's record is often a staged conversation (`tunnelc` P1[4],
    // Xain: `0x323`, `0x324`, `0x325`, then the fight), each contact
    // playing the next stage, so stagers are approached every round until
    // a contact gains nothing.
    let mut stager_spent: BTreeSet<usize> = BTreeSet::new();
    // Box-polled records stood in, with the flags they were stood in under.
    let mut boxes_stood: BTreeSet<(u8, BTreeSet<u16>)> = BTreeSet::new();
    // A walk-on beat that ran and gained nothing ran on a gate its own
    // script tests and failed (`rayman` P2[18] wants `0x1FD..0x1FF`, which
    // the talks of the same pass raise): it plays again once the flags it
    // ran against have changed, as a player stepping back onto the band.
    // Only a change to a system flag the record itself tests rearms it: a
    // beat whose script reads none of the flags that moved would replay the
    // same run, and replaying a seat-and-release beat walks the player off
    // the route another beat set up.
    let tested: BTreeMap<usize, BTreeSet<u16>> = {
        use legaia_engine_field::man_field_scripts::FlagBank;
        let mut m: BTreeMap<usize, BTreeSet<u16>> = BTreeMap::new();
        for site in walk_partition_gflag_sites(&mf, &man, 2) {
            if site.clean && site.bank == FlagBank::System && site.kind == FlagKind::Test {
                m.entry(site.record).or_default().insert(site.flag);
            }
        }
        m
    };
    // The continuous hand's own pass (a scene played before any door has
    // refused) walks only the bands that carry the story: a record that,
    // itself or through what it spawns, raises a still-clear flag the
    // anchors ahead carry and that nothing in the scene lowers again. A
    // room marker is raised on the way in and cleared on the way out, and
    // crossing a dungeon for one costs fights and buys nothing.
    let story_bands: Option<BTreeSet<usize>> = PROACTIVE.with(std::cell::Cell::get).then(|| {
        first_tile
            .keys()
            .map(|&r| usize::from(r))
            .filter(|&r| band_carries_story(session, &mf, &man, r))
            .collect()
    });
    let mut idle: BTreeMap<u8, BTreeSet<u16>> = BTreeMap::new();
    // Walk-ons whose walk stalled on the way, with the flags they stalled
    // under ([`pad_props`] only): re-armed once a later beat moves a flag,
    // since a gate stone that clears walls raises one. `korb3`'s maze holds
    // the walk to P2[2] (the band to `kor` that raises `0x41D`, behind which
    // `map03` P2[11] raises the `0x403` that stands Koin's residents up)
    // until the stones' gates line up, and walked props leave the maze in
    // another order than placed ones; played once, the band was not tried
    // again, and the run left for `korb2` and stopped in Uru Mais.
    let mut stalled_walks: BTreeMap<u8, BTreeSet<u16>> = BTreeMap::new();
    let mut rearmed: BTreeSet<u8> = BTreeSet::new();
    // The continuous hand stays while a round still gains: a staged talk
    // (`cave01` P1[2], Terra's seven-stage `0x158`..`0x15E` chain) plays one
    // stage a contact.
    let rounds = if continuous::PLAYS_ON.with(std::cell::Cell::get) {
        BEAT_ROUNDS * 4
    } else {
        BEAT_ROUNDS
    };
    // Every flag the pass has seen up: the continuous hand's extra rounds
    // go on only while a round raises one it has not seen before. A room
    // marker toggles with every walk across the scene (`bylon`'s `0x528` /
    // `0x529`), and a round that only moved those gained nothing.
    let mut seen = flags_of_world(session);
    for round in 0..rounds {
        let round_start = flags_of_world(session);
        let stale: Vec<u8> = idle
            .iter()
            .filter(|(rec, f)| {
                tested.get(&usize::from(**rec)).is_some_and(|t| {
                    f.symmetric_difference(&round_start)
                        .any(|flag| t.contains(flag))
                })
            })
            .map(|(&rec, _)| rec)
            .collect();
        for rec in stale {
            idle.remove(&rec);
            walked.remove(&rec);
            rearmed.insert(rec);
        }
        stalled_walks.retain(|rec, f| {
            if *f == round_start {
                return true;
            }
            walked.remove(rec);
            false
        });
        // A prop examined to no effect is examined again once a flag its
        // record tests has moved (the gate whose key a later prop gave).
        let dry_stale: Vec<(u8, u8)> = dry_props
            .iter()
            .filter(|(a, f)| {
                prop_tested_flags(session, &mf, &man, **a)
                    .iter()
                    .any(|flag| f.contains(flag) != round_start.contains(flag))
            })
            .map(|(&a, _)| a)
            .collect();
        for a in dry_stale {
            dry_props.remove(&a);
            examined.remove(&a);
        }
        rearm_reachable(
            session,
            &name,
            &mut examined,
            &mut dry_props,
            &mut rearmed_refusals,
            &round_start,
        );
        // A switch that opens a door standing shut comes first: the way on
        // may be behind it (`jiji` P0[3] opens P0[1] on the way to the
        // `map02` mouth; `bylon` P0[12] opens the West Voz exit's door
        // P0[16]). Pad hand only, and not on the continuous hand's own
        // arrival pass: a switch is pressed when a way has been refused.
        if pad_hand() && !PROACTIVE.with(std::cell::Cell::get) {
            for (anchor, at, gated) in opener_beats(session, &mf, &man) {
                if ran >= MAX_BEATS || !examined.insert(anchor) {
                    continue;
                }
                ran += 1;
                let f0 = flags_of_world(session);
                let r = if gated {
                    examine_prop(session, anchor, at, false)
                } else {
                    touch_prop(session, anchor, at)
                };
                let r = fight_committed(session, r);
                trace_beat(session, &f0, || {
                    format!("{name} switch {anchor:?} -> {r:?}")
                });
                match r {
                    Run::Entered(s) => {
                        finish(session, log, ran);
                        return Ok(Some(s));
                    }
                    Run::Battle(b) => return Err(format!("switch {anchor:?}: {b}")),
                    Run::Error(e) => return Err(e),
                    Run::Parked(_) | Run::Released => {}
                }
            }
        }
        if CROSSING_BEATS.with(std::cell::Cell::get) {
            let props_start = flags_of_world(session);
            // The continuous run plays the crossing's props again while a
            // pass raises a flag not seen up before, with the props it
            // refused re-armed ([`rearm_refused`]): `dolk`'s first three
            // Lightning Gates open the way to the fourth key's room.
            let mut seen_up = props_start.clone();
            for _ in 0..CROSSING_PROP_PASSES {
                if let Some(s) = play_prop_beats(
                    session,
                    &mf,
                    &man,
                    &name,
                    &mut examined,
                    &mut dry_props,
                    &mut ran,
                    false,
                    false,
                )? {
                    finish(session, log, ran);
                    return Ok(Some(s));
                }
                let now = flags_of_world(session);
                let fresh = now.difference(&seen_up).next().is_some();
                seen_up.extend(now.iter().copied());
                if examine_placements_allowed() || !fresh || !walking(session) {
                    break;
                }
                rearm_refused(&name, &mut examined, &mut dry_props, &now);
            }
            if flags_of_world(session) != props_start {
                finish(session, log, ran);
                return Ok(None);
            }
        }
        // A live walk-on band that changes the party plays before a
        // stager's fight: the party that fights is the one the story seats
        // on the way in. Retail's `rikuroa` P2[48] stands on the path from
        // the scene's entry and seats Vahn, and P1[3]'s Caruban talk then
        // adds Noa (`rikuroa_post_caruban`: Vahn and Noa, both level 6);
        // a hand that went to P1[3] first fought Caruban with Noa alone.
        // Held for the first round only, which walks the bands after the
        // stagers: a band the round cannot play does not hold the fight.
        let party_band_pending = pad_hand()
            && round == 0
            && first_tile.keys().any(|&rec| {
                !walked.contains(&rec)
                    && record_sets_party(&mf, &man, 2, usize::from(rec))
                    && partition2_record_gates(&mf, &man, usize::from(rec))
                        .is_some_and(|(c1, c2)| session.host.world.p2_record_gates_pass(&c1, &c2))
            });
        for p in boss_stager_placements(&mf, &man) {
            if stager_spent.contains(&p.placement_index) || party_band_pending {
                continue;
            }
            STAGED_FIGHTS.with(|s| {
                s.borrow_mut()
                    .insert((name.clone(), Some(u16::from(p.formation_row))))
            });
            if std::env::var_os("LEGAIA_FGL_TRACE").is_some() {
                eprintln!(
                    "    [stager] {name} P1[{}] row {} park {:?} (set {:?}, next anchor {:?}) station {:?} spawn {:?} parked {}",
                    p.placement_index,
                    p.formation_row,
                    p.park_gate_flag,
                    p.park_gate_flag
                        .map(|f| session.host.world.system_flag_test(f)),
                    p.park_gate_flag.map(next_anchor_has),
                    p.station_world,
                    p.spawn_world,
                    p.spawn_parked
                );
            }
            if p.park_gate_flag
                .is_some_and(|f| session.host.world.system_flag_test(f))
            {
                continue;
            }
            if stager_overreaches(&mf, &man, p.placement_index) {
                continue;
            }
            let at = match (p.station_world, p.spawn_parked) {
                (Some(st), _) => st,
                (None, false) => p.spawn_world,
                (None, true) => continue,
            };
            let (tx, tz) = tile_of(at.0, at.1);
            ran += 1;
            if pad_hand() {
                // A player walks into a boss at full strength.
                if let Some(s) = pad_ready(session)? {
                    finish(session, log, ran);
                    return Ok(Some(s));
                }
                // Walk up to the stager; its touch dispatch runs off the
                // locomotion step, as it does for a player.
                let avoid = pad_avoid(session, None);
                let walk = pad_walk(session, (tx, tz), &avoid, 1);
                if std::env::var_os("LEGAIA_FGL_TRACE").is_some() {
                    eprintln!("    [stager] walk -> {walk:?}");
                }
                match walk {
                    Ok(Walk::Entered(s)) => {
                        finish(session, log, ran);
                        return Ok(Some(s));
                    }
                    Ok(Walk::Arrived) => {
                        let _ = pad_lean(session, move |_| Some(at), 24, |s| !released(s));
                        if std::env::var_os("LEGAIA_FGL_TRACE").is_some() {
                            eprintln!(
                                "    [stager] leaned: holder {} at {}; touch {:?}; player {:?}",
                                holder(session),
                                park_site(session),
                                session.host.world.props.active_walk_touch,
                                player_xz(session)
                            );
                        }
                    }
                    Err(_) => continue,
                }
            } else {
                session
                    .host
                    .world
                    .seat_player_at_tile(tx.clamp(0, 127) as u8, tz.clamp(0, 127) as u8);
            }
            let f0 = flags_of_world(session);
            let r = run_while_moving(session, DEEP_EXIT_TICKS);
            if flags_of_world(session) == f0 {
                stager_spent.insert(p.placement_index);
            }
            trace_beat(session, &f0, || {
                format!("{name} boss stager P1[{}] -> {r:?}", p.placement_index)
            });
            match r {
                Run::Entered(s) => {
                    finish(session, log, ran);
                    return Ok(Some(s));
                }
                Run::Battle(b) => {
                    return Err(format!("boss stager P1[{}]: {b}", p.placement_index));
                }
                Run::Error(e) => return Err(e),
                Run::Released | Run::Parked(_) => {}
            }
        }
        // A talk is re-tried each round while its flag stays clear: its
        // record may branch on a flag the previous round's beats set. The
        // continuous hand re-tries a dry talk at once when a later talk of
        // the same round raises a flag, before the round's walk-ons can
        // carry the party elsewhere: `doman`'s P1[3] has nothing to say
        // until Dr. Usha (P1[15]) has raised `0x379`, and the walk-on after
        // her talk rides the lift up to the street, a walk component and a
        // code lock away from P1[3].
        // A counter the arrival's visit could not walk to may stand in the
        // walk component an earlier round's beat carried the party into
        // (`doman`'s, in the laboratory the intercom's cutscene opens):
        // the continuous hand shops there before the round's walk-ons can
        // carry it back out.
        if pad_hand()
            && continuous::PLAYS_ON.with(std::cell::Cell::get)
            && round > 0
            && let Some(s) = retry_out_of_reach_counters(session)?
        {
            finish(session, log, ran);
            return Ok(Some(s));
        }
        let mut talks: VecDeque<u8> = talk_beats(session, &mf, &man).into();
        let mut dry: Vec<u8> = Vec::new();
        let mut requeued = 0;
        while let Some(slot) = talks.pop_front() {
            if let Some(w) = wiped(session) {
                return Err(w);
            }
            pad_budget(session)?;
            if ran >= MAX_BEATS || walk_given_up(session, ('t', slot)) {
                continue;
            }
            ran += 1;
            let f0 = flags_of_world(session);
            if std::env::var_os("LEGAIA_FGL_TRACE").is_some() {
                eprintln!("    [talk] {name} P1[{slot}] ...");
            }
            // A talk that stages a fight (Xain, `tunnelc` P1[4]: his
            // second stage's option 0 runs `3E FF 0A`) is a boss approach:
            // a player walks into it at full strength, as into a stager.
            if pad_hand()
                && record_stages_fight(&mf, &man, 1, usize::from(slot))
                && let Some(s) = pad_ready(session)?
            {
                finish(session, log, ran);
                return Ok(Some(s));
            }
            if pad_hand() && continuous::PLAYS_ON.with(std::cell::Cell::get) {
                hold_talk_box(session, &mf, &man, slot);
            }
            let r = talk_to(session, slot);
            let r = fight_committed(session, r);
            if matches!(r, Run::Released) && flags_of_world(session) == f0 {
                note_dry_talk(session, slot);
                dry.push(slot);
            } else if pad_hand()
                && continuous::PLAYS_ON.with(std::cell::Cell::get)
                && flags_of_world(session) != f0
                && requeued < 4
            {
                let live: Vec<u8> = dry
                    .iter()
                    .copied()
                    .filter(|&d| !talk_ran_dry(session, d) && !talks.contains(&d))
                    .collect();
                dry.retain(|d| !live.contains(d));
                for d in live.into_iter().rev() {
                    requeued += 1;
                    talks.push_front(d);
                }
            }
            if matches!(&r, Run::Parked(e) if e.contains("pad walk stalled")) {
                note_failed_walk(session, ('t', slot));
            }
            trace_beat(session, &f0, || format!("{name} talk P1[{slot}] -> {r:?}"));
            match r {
                Run::Entered(s) => {
                    finish(session, log, ran);
                    return Ok(Some(s));
                }
                Run::Battle(b) => return Err(format!("talk P1[{slot}]: {b}")),
                Run::Error(e) => return Err(e),
                Run::Released | Run::Parked(_) => {}
            }
        }
        // A partition-1 record that polls a box of the player's tiles is a
        // walk-on of its own: `doman` P1[18], Dr. Usha's intercom, runs
        // while the player stands on (40..41, 81), and the continuous hand
        // stands there for what it raises (the password's `0x36E`, the
        // lift's `0x371`).
        // Set when a band the box called carried the party off: the round's
        // walk-ons wait for the next round, after its talks. Walked straight
        // after the lift ride, `doman` P2[1] rides the party back up before
        // Dr. Usha is spoken to.
        let mut carried = false;
        if pad_hand() && continuous::PLAYS_ON.with(std::cell::Cell::get) {
            for (slot, tiles) in box_poll_beats(session, &mf, &man) {
                if let Some(w) = wiped(session) {
                    return Err(w);
                }
                pad_budget(session)?;
                if ran >= MAX_BEATS || !boxes_stood.insert((slot, flags_of_world(session))) {
                    continue;
                }
                ran += 1;
                let f0 = flags_of_world(session);
                let mut r = talk_to(session, slot);
                if std::env::var_os("LEGAIA_FGL_TRACE").is_some() {
                    eprintln!("    [box] {name} P1[{slot}] talk -> {r:?}");
                }
                for &t in &tiles {
                    r = match pad_walk(
                        session,
                        (i16::from(t.0), i16::from(t.1)),
                        &pad_avoid(session, Some((i16::from(t.0), i16::from(t.1)))),
                        0,
                    ) {
                        Ok(Walk::Entered(s)) => Run::Entered(s),
                        Ok(Walk::Arrived) => {
                            // The box test reads the actor's own tile,
                            // `(x - 0x40) >> 7` (`FUN_8003A55C` `+0x8C`), half
                            // a tile off the dispatch tile the walk arrived
                            // in: `doman`'s intercom box (40..41, 81) holds a
                            // player at x 5126 outside it.
                            match center_on_box_tile(session, t) {
                                Some(s) => Run::Entered(s),
                                None => {
                                    let fa = flags_of_world(session);
                                    let r = run_while_moving(session, DEEP_EXIT_TICKS);
                                    // A record parked on its box test runs
                                    // when it is spoken to from inside the
                                    // box: `doman` P1[18] takes the password
                                    // from a player in (40..41, 81) facing
                                    // the intercom at (41, 83).
                                    if matches!(r, Run::Released) && flags_of_world(session) == fa {
                                        talk_from_box(session, slot, t, &[]).unwrap_or(r)
                                    } else {
                                        r
                                    }
                                }
                            }
                        }
                        Err(e) => Run::Parked(e),
                    };
                    if !matches!(&r, Run::Parked(e) if e.contains("no walkable path")) {
                        break;
                    }
                }
                trace_beat(session, &f0, || format!("{name} box P1[{slot}] -> {r:?}"));
                // What the box called is taken at once: the lift band P2[7]
                // waits on the `0x371` the intercom raises, and P2[3], met
                // first in record order, sends the lift back up (clears it).
                if matches!(r, Run::Released) {
                    let gained: BTreeSet<u16> =
                        flags_of_world(session).difference(&f0).copied().collect();
                    for rec in bands_testing(&mf, &man, &gained) {
                        let Some(mut tiles) = band.get(&rec).cloned() else {
                            continue;
                        };
                        let (px, pz) = player_xz(session);
                        let me = dispatch_tile(px, pz);
                        tiles.sort_by_key(|&(x, z)| {
                            (i32::from(x) - me.0).abs() + (i32::from(z) - me.1).abs()
                        });
                        let t = tiles[0];
                        let f1 = flags_of_world(session);
                        r = Run::Parked("no tile".into());
                        for &t in &tiles {
                            r = match pad_step_onto(session, t) {
                                Ok(Walk::Entered(s)) => Run::Entered(s),
                                Ok(Walk::Arrived) => run_while_moving(session, DEEP_EXIT_TICKS),
                                Err(e) => Run::Parked(e),
                            };
                            // A ride that carried the party off is the beat
                            // played, whatever the walk made of it.
                            let (px, pz) = player_xz(session);
                            let at = dispatch_tile(px, pz);
                            let near =
                                (at.0 - i32::from(t.0)).abs() + (at.1 - i32::from(t.1)).abs() <= 2;
                            if !near {
                                carried = true;
                            }
                            if !matches!(r, Run::Parked(_)) || !near {
                                break;
                            }
                        }
                        trace_beat(session, &f1, || {
                            format!(
                                "{name} walk P2[{rec}] at {t:?} (called by P1[{slot}]) -> {r:?}"
                            )
                        });
                        if !matches!(r, Run::Released | Run::Parked(_)) {
                            break;
                        }
                    }
                }
                match r {
                    Run::Entered(s) => {
                        finish(session, log, ran);
                        return Ok(Some(s));
                    }
                    Run::Battle(b) => return Err(format!("box P1[{slot}]: {b}")),
                    Run::Error(e) => return Err(e),
                    Run::Released | Run::Parked(_) => {}
                }
            }
        }
        // A split party's gate stones come before its walk-on bands: the
        // band at the end of a member's tunnel ends that member's part, and
        // the swap passes it by from then on. `nilboa`'s Shield Control
        // Panel (P0[6], `0x458`) and the snowball over the gap (P0[10],
        // `0x475`) stand in the Wind Ravine member's tunnel and each clear
        // the walls in another member's; walked after P2[2], that member's
        // tunnel end, neither is reached again.
        if continuous::PLAYS_ON.with(std::cell::Cell::get)
            && session.host.world.dialog.three_actor_talk.is_some()
            && let Some(s) = play_prop_beats(
                session,
                &mf,
                &man,
                &name,
                &mut examined,
                &mut dry_props,
                &mut ran,
                true,
                false,
            )?
        {
            finish(session, log, ran);
            return Ok(Some(s));
        }
        let boss_band_live = first_tile.keys().any(|&rec| {
            record_stages_fight(&mf, &man, 2, usize::from(rec))
                && partition2_record_gates(&mf, &man, usize::from(rec))
                    .is_some_and(|(c1, c2)| session.host.world.p2_record_gates_pass(&c1, &c2))
        });
        for (&rec, &tile) in &first_tile {
            if carried {
                break;
            }
            if let Some(w) = wiped(session) {
                return Err(w);
            }
            pad_budget(session)?;
            if !rearmed.contains(&rec)
                && RAN_ON_WALK.with(|t| t.borrow().contains(&(name.clone(), rec)))
            {
                walked.insert(rec);
            }
            if story_bands
                .as_ref()
                .is_some_and(|b| !b.contains(&usize::from(rec)))
            {
                continue;
            }
            if doors.contains(&rec)
                || walked.contains(&rec)
                || overreach.contains(&usize::from(rec))
                || ran >= MAX_BEATS
            {
                if std::env::var_os("LEGAIA_FGL_TRACE").is_some() && !walked.contains(&rec) {
                    eprintln!(
                        "    [beat-skip] {name} P2[{rec}] door {} overreach {}",
                        doors.contains(&rec),
                        overreach.contains(&usize::from(rec))
                    );
                }
                continue;
            }
            if record_stages_fight(&mf, &man, 2, usize::from(rec))
                && record_overreaches(&mf, &man, 2, usize::from(rec), true)
            {
                continue;
            }
            let pass = partition2_record_gates(&mf, &man, usize::from(rec))
                .is_some_and(|(c1, c2)| session.host.world.p2_record_gates_pass(&c1, &c2));
            if !pass {
                if std::env::var_os("LEGAIA_FGL_TRACE").is_some() {
                    eprintln!(
                        "    [beat-skip] {name} P2[{rec}] gates {:?}",
                        partition2_record_gates(&mf, &man, usize::from(rec))
                    );
                }
                continue;
            }
            // A band the planner already walks through as a link (a ledge
            // hop, a lift) whose record raises nothing the world lacks is a
            // way across, not a beat: `rikuroa` P2[45] hops the terrace down
            // once its `0x282` is up and P2[60] hops it back up, and a hand
            // that stepped onto one as a beat came back across the other,
            // ending the walk on whichever side the last hop left it.
            if pad_hand()
                && (band_is_bare_link(session, &mf, &man, rec, &band)
                    || (continuous::PLAYS_ON.with(std::cell::Cell::get)
                        && band_is_clock_link(session, &mf, &man, rec, &band)))
            {
                if std::env::var_os("LEGAIA_FGL_TRACE").is_some() {
                    eprintln!("    [beat-skip] {name} P2[{rec}] is a way across");
                }
                continue;
            }
            if continuous::PLAYS_ON.with(std::cell::Cell::get)
                && (band_only_draws(&mf, &man, usize::from(rec))
                    || walk_given_up(session, ('b', rec)))
            {
                if std::env::var_os("LEGAIA_FGL_TRACE").is_some() {
                    eprintln!("    [beat-skip] {name} P2[{rec}] only draws, or no walk gets there");
                }
                continue;
            }
            if continuous::PLAYS_ON.with(std::cell::Cell::get)
                && band_is_closer(&mf, &man, usize::from(rec))
            {
                if std::env::var_os("LEGAIA_FGL_TRACE").is_some() {
                    eprintln!("    [beat-skip] {name} P2[{rec}] is a closer");
                }
                continue;
            }
            if pad_hand() && reach_beat_waits(session, &mf, &man, usize::from(rec)) {
                if std::env::var_os("LEGAIA_FGL_TRACE").is_some() {
                    eprintln!("    [beat-skip] {name} P2[{rec}] waits on the other reach beats");
                }
                continue;
            }
            if pad_hand()
                && edge_probes()
                && reach_beat_undoes(session, &mf, &man, usize::from(rec))
            {
                if std::env::var_os("LEGAIA_FGL_TRACE").is_some() {
                    eprintln!(
                        "    [beat-skip] {name} P2[{rec}] clears a reach flag the story holds"
                    );
                }
                continue;
            }
            walked.insert(rec);
            let f0 = flags_of_world(session);
            ran += 1;
            // A walk-on that stages a fight (`jagaroom` P2[9], Van Saryu) is
            // a boss approach like a stager's: a player tops the party up
            // before stepping on. So is any walk in a scene where such a band
            // is live, since the route to another beat can cross it: the
            // walk to `jagaroom` P2[4] runs over P2[9]'s tiles.
            PLAYING_BEAT.with(|b| b.set(Some(rec)));
            FIGHT_BEAT.with(|b| b.set(Some(rec)));
            if pad_hand()
                && boss_band_live
                && let Some(s) = pad_ready(session)?
            {
                finish(session, log, ran);
                return Ok(Some(s));
            }
            let r = if pad_hand() {
                // A band is often several tiles wide and walled on some of
                // them (`retockin` P2[42], Lord Saryu's audience, spans
                // (104..107, 50) and (107, 50) is boxed in): a walk that
                // cannot reach its first tile tries the rest, nearest first.
                let (px, pz) = player_xz(session);
                let me = dispatch_tile(px, pz);
                let mut tiles: Vec<(u8, u8)> = band
                    .get(&rec)
                    .map(|v| v.iter().copied().filter(|&t| t != tile).collect())
                    .unwrap_or_default();
                tiles.sort_by_key(|&(x, z)| {
                    (i32::from(x) - me.0).abs() + (i32::from(z) - me.1).abs()
                });
                tiles.insert(0, tile);
                let mut r = Run::Parked("band has no tile".into());
                // A band out of the leader's walk component may be in another
                // party member's: inside an armed three-actor talk (`nilboa`'s
                // Three Tunnels, `43 02`) each member stands in its own tunnel
                // and Square hands control to the next ([`swap_leader`]).
                let mut swaps = 0;
                let fight_band = record_stages_fight(&mf, &man, 2, usize::from(rec));
                let mut queue: VecDeque<(u8, u8)> = tiles.iter().copied().collect();
                while let Some(t) = queue.pop_front() {
                    pad_budget(session)?;
                    r = match pad_step_onto(session, t) {
                        Ok(Walk::Entered(s)) => Run::Entered(s),
                        Ok(Walk::Arrived) => run_while_moving(session, DEEP_EXIT_TICKS),
                        Err(e) => Run::Parked(e),
                    };
                    // Retried only when the tile itself is the obstacle: no
                    // path to it at all, or a walk that stalled at its edge.
                    // A walk that stalled far off is the route's problem, and
                    // the next tile would only walk it again.
                    let short = |e: &str| {
                        e.split(" tiles short")
                            .next()
                            .and_then(|h| h.rsplit(' ').next().and_then(|n| n.parse::<u32>().ok()))
                    };
                    // A boss's band outside a split party is tried from its
                    // other tiles from a little further off: `nilboa`'s Koru
                    // ledge (P2[20]) is walled on the side the route comes
                    // from, and its walk stalls three tiles short at
                    // (98, 107); the band is entered from the south.
                    // The continuous hand alone: the segmented passes are
                    // scored on the walks they were tuned on.
                    let edge = if fight_band
                        && session.host.world.dialog.three_actor_talk.is_none()
                        && continuous::PLAYS_ON.with(std::cell::Cell::get)
                    {
                        3
                    } else {
                        2
                    };
                    let unreached = matches!(&r, Run::Parked(e)
                        if e.contains("no walkable path")
                            || (e.contains("pad walk stalled") && short(e).is_some_and(|n| n <= edge)));
                    // A room-marker band crossed on the way may raise a flag
                    // (`0x52A`); only the record's own run ends the search -
                    // which may have come from another band on the way
                    // (`nilboa` P2[29] spawns the split, P2[0]).
                    if !unreached || RAN_ON_WALK.with(|t| t.borrow().contains(&(name.clone(), rec)))
                    {
                        break;
                    }
                    if queue.is_empty() && swaps < 2 && swap_leader(session) {
                        swaps += 1;
                        queue.extend(tiles.iter().copied());
                    }
                }
                r
            } else {
                // A band that stages a fight is a boss's door: the seated
                // run tops a party not near full up first, as the pad walk
                // does before such a band. Koru (`nilboa` P2[20], see
                // [`KORU_MONSTER_ID`]) is met straight off the tunnel beats
                // at 50..80% and is a race no heal turn can be spared in.
                if fight_band_tiles(session).contains(&(i32::from(tile.0), i32::from(tile.1))) {
                    // The seated pass rolls no encounters to charge the gauge on.
                    pad_dress_for_race(session, false);
                }
                if party_hp_permille(session) < 900
                    && fight_band_tiles(session).contains(&(i32::from(tile.0), i32::from(tile.1)))
                {
                    pad_field_heal(session, 1000);
                }
                step_onto(session, tile);
                run_while_moving(session, DEEP_EXIT_TICKS)
            };
            PLAYING_BEAT.with(|b| b.set(None));
            let r = fight_committed(session, r);
            FIGHT_BEAT.with(|b| b.set(None));
            // A band no member could walk to stays on the list: a later
            // beat may open the way (`nilboa` P2[39], the warp at the far
            // end of one tunnel, drops its member beside the P2[2] band).
            if matches!(&r, Run::Parked(e) if e.contains("no walkable path")) {
                walked.remove(&rec);
            }
            note_band(
                session,
                rec,
                !matches!(&r, Run::Parked(e) if e.contains("no walkable path") || e.contains("pad walk stalled")),
            );
            if pad_props() && matches!(&r, Run::Parked(e) if e.contains("pad walk stalled")) {
                stalled_walks.insert(rec, flags_of_world(session));
                note_failed_walk(session, ('b', rec));
            }
            rearmed.remove(&rec);
            if matches!(r, Run::Released) && flags_of_world(session) == f0 {
                idle.insert(rec, f0.clone());
            }
            trace_beat(session, &f0, || {
                format!("{name} walk P2[{rec}] at {tile:?} -> {r:?}")
            });
            match r {
                Run::Entered(s) => {
                    finish(session, log, ran);
                    return Ok(Some(s));
                }
                Run::Battle(b) => return Err(format!("beat P2[{rec}]: {b}")),
                Run::Error(e) => return Err(e),
                Run::Released | Run::Parked(_) => {}
            }
            // A band that carried the party into another room plays the
            // props refused there before the next band carries it on:
            // `taiku`'s P2[2] at (84, 48) leads into the room of the lever
            // (82, 50), and P2[19] at (84, 61) out of it.
            let now = flags_of_world(session);
            if now != f0
                && walking(session)
                && rearm_reachable(
                    session,
                    &name,
                    &mut examined,
                    &mut dry_props,
                    &mut rearmed_refusals,
                    &now,
                )
                && let Some(s) = play_prop_beats(
                    session,
                    &mf,
                    &man,
                    &name,
                    &mut examined,
                    &mut dry_props,
                    &mut ran,
                    false,
                    true,
                )?
            {
                finish(session, log, ran);
                return Ok(Some(s));
            }
        }
        // Object doors whose live arm spawns a story beat: a `.MAP`-bound
        // partition-0 door record branches on the story flags, and one arm
        // runs op `0x44` instead of the teleport (`town01` P0[29], Vahn's
        // front door, spawns the P2[5] night beat that sets `0x227` once
        // `0x226` is up and `0x227` is not).
        for (slot, contact) in object_door_beats(session, &mf, &man) {
            if let Some(w) = wiped(session) {
                return Err(w);
            }
            pad_budget(session)?;
            if !touched.insert(slot) || ran >= MAX_BEATS {
                continue;
            }
            ran += 1;
            let flat = session
                .host
                .world
                .props
                .walk_touch_records
                .get(&slot)
                .copied();
            let (tx, tz) = tile_of(contact.0, contact.1);
            session.host_pad(0);
            if pad_hand() {
                // Walk up to the door and lean on it: the locomotion's own
                // contact probe posts the touch.
                let f0 = flags_of_world(session);
                let avoid = pad_avoid(session, None);
                let mut r = Run::Parked(format!("no approach to door object {slot}"));
                // Up to the door tile itself first (its box may leave the
                // tile only partly solid), then from each side.
                let approaches: Vec<((i16, i16), i32)> = std::iter::once(((tx, tz), 1))
                    .chain(beside(session, (tx, tz)).into_iter().map(|t| (t, 0)))
                    .collect();
                for (side, within) in approaches {
                    match pad_walk(session, side, &avoid, within) {
                        Ok(Walk::Entered(s)) => {
                            r = Run::Entered(s);
                            break;
                        }
                        Ok(Walk::Arrived) => {}
                        Err(e) => {
                            r = Run::Parked(e);
                            continue;
                        }
                    }
                    let started = |s: &NativeSession| {
                        s.host.world.props.active_walk_touch == Some(slot) || !released(s)
                    };
                    if let Some(s) = pad_lean(session, move |_| Some(contact), 32, started) {
                        r = Run::Entered(s);
                        break;
                    }
                    if started(session) {
                        r = run_while_moving(session, DEEP_EXIT_TICKS);
                        break;
                    }
                    r = Run::Parked(format!("door object {slot} posted no touch"));
                }
                trace_beat(session, &f0, || {
                    format!("{name} door object {slot} (pad) -> {r:?}")
                });
                match r {
                    Run::Entered(s) => {
                        finish(session, log, ran);
                        return Ok(Some(s));
                    }
                    Run::Battle(b) => return Err(format!("door object {slot}: {b}")),
                    Run::Error(e) => return Err(e),
                    Run::Released | Run::Parked(_) => {}
                }
                continue;
            }
            shortcut("door_object_seat");
            session.host.world.props.active_walk_touch = None;
            session
                .host
                .world
                .seat_player_at_tile(tx.clamp(0, 127) as u8, tz.clamp(0, 127) as u8);
            let f0 = flags_of_world(session);
            // The touch dispatch runs from the locomotion step, so a seat
            // alone posts nothing: nudge the pad until the contact posts
            // (the stand-inside probe fires on the first stepped frame).
            let mut entered = None;
            for dir in [
                PadButton::Up,
                PadButton::Down,
                PadButton::Left,
                PadButton::Right,
            ] {
                if session.host.world.props.active_walk_touch == Some(slot) {
                    break;
                }
                session.host_pad(dir.mask());
                if let Ok(SceneTickEvent::SceneEntered { name }) = session.tick() {
                    entered = Some(name);
                    break;
                }
            }
            session.host_pad(0);
            let mut r = match entered {
                Some(s) => Run::Entered(s),
                None => run_while_moving(session, DEEP_EXIT_TICKS),
            };
            // A door whose live arm spawns a walk-on beat arms a band on the
            // tile it was touched from, and a band fires on the step onto
            // it, not on standing there: a player steps off and back on.
            // `town01`'s front door spawns the measuring (P2[5]) this way.
            // The seat's north side is walled to the three-probe footprint,
            // so the step back on is taken from each open side in turn.
            if matches!(r, Run::Released)
                && walking(session)
                && flags_of_world(session) == f0
                && let Some(again) = step_back_onto(session)
            {
                r = again;
            }
            trace_beat(session, &f0, || {
                format!("{name} door object {slot} (flat record {flat:?}) at {contact:?} -> {r:?}")
            });
            match r {
                Run::Entered(s) => {
                    finish(session, log, ran);
                    return Ok(Some(s));
                }
                Run::Battle(b) => return Err(format!("door object {slot}: {b}")),
                Run::Error(e) => return Err(e),
                Run::Released | Run::Parked(_) => {}
            }
        }
        // Props whose own script writes a wanted flag. An interact-gated
        // one (a switch) is examined with Cross, never by contact (`chitei2`
        // P0[33] raises the `0x4F0` that opens the P2[11] walk-on setting
        // `0x470`); a touch-class one (a door) is walked into.
        if let Some(s) = play_prop_beats(
            session,
            &mf,
            &man,
            &name,
            &mut examined,
            &mut dry_props,
            &mut ran,
            false,
            true,
        )? {
            finish(session, log, ran);
            return Ok(Some(s));
        }
        let mut now = flags_of_world(session);
        // A round that gained nothing plays the props that carry the
        // party away ([`carries_away`]) before it gives up.
        if now == round_start {
            if let Some(s) = play_prop_beats(
                session,
                &mf,
                &man,
                &name,
                &mut examined,
                &mut dry_props,
                &mut ran,
                false,
                false,
            )? {
                finish(session, log, ran);
                return Ok(Some(s));
            }
            now = flags_of_world(session);
        }
        let fresh = now.difference(&seen).next().is_some();
        seen.extend(now.iter().copied());
        if now == round_start || (round + 1 >= BEAT_ROUNDS && !fresh) {
            break;
        }
    }
    finish(session, log, ran);
    Ok(None)
}

/// One pass over the scene's prop beats ([`prop_beats`]). With
/// `stones_only` it plays only the gate stones (props whose touch clears
/// walls, `4C 70`) the continuous hand walks to: the pass a split party
/// takes ahead of its walk-on bands ([`play_beats`]). Returns the scene a
/// prop carried the party into.
#[allow(clippy::too_many_arguments)]
fn play_prop_beats(
    session: &mut NativeSession,
    mf: &legaia_scene_formats::man_section::ManFile,
    man: &[u8],
    name: &str,
    examined: &mut BTreeSet<(u8, u8)>,
    dry: &mut BTreeMap<(u8, u8), BTreeSet<u16>>,
    ran: &mut usize,
    stones_only: bool,
    defer_carriers: bool,
) -> Result<Option<String>, String> {
    // In the continuous run, in a scene with a gate maze, a pass whose props
    // moved flags plays the props it refused again at once when a seat now
    // plans as reachable ([`rearm_reachable`]): `korb3`'s stone (35, 34) raises `0x440` and opens
    // the x 39 gate to the corridor of the stone (37, 18), refused earlier
    // in the pass, and the next stones the pass presses walk the party
    // through the shutters that close it again.
    let mut rearmed: BTreeMap<(u8, u8), u32> = BTreeMap::new();
    for _ in 0..4 {
        let mut restart = false;
        if let Some(s) = play_prop_beats_once(
            session,
            mf,
            man,
            name,
            examined,
            dry,
            ran,
            stones_only,
            defer_carriers,
            &mut rearmed,
            &mut restart,
        )? {
            return Ok(Some(s));
        }
        if !restart {
            break;
        }
    }
    Ok(None)
}

#[allow(clippy::too_many_arguments)]
fn play_prop_beats_once(
    session: &mut NativeSession,
    mf: &legaia_scene_formats::man_section::ManFile,
    man: &[u8],
    name: &str,
    examined: &mut BTreeSet<(u8, u8)>,
    dry: &mut BTreeMap<(u8, u8), BTreeSet<u16>>,
    ran: &mut usize,
    stones_only: bool,
    defer_carriers: bool,
    rearmed: &mut BTreeMap<(u8, u8), u32>,
    restart: &mut bool,
) -> Result<Option<String>, String> {
    for (anchor, at, gated) in prop_beats(session, mf, man) {
        if defer_carriers && carries_away(session, anchor) {
            continue;
        }
        // The continuous hand examines only what it can walk to, and
        // leaves the rest for a round that stands somewhere else.
        // A gate stone (its touch clears walls) is examined only from
        // where the party can walk, and not at all once its gate stands
        // open: the continuous hand plays `korb3`'s maze in order.
        let walked = gated
            && continuous::PLAYS_ON.with(std::cell::Cell::get)
            && prop_wall_clears(session, anchor).is_some();
        if stones_only && !walked {
            continue;
        }
        // Inside an armed three-actor talk the stone may stand in another
        // member's part of the map: Square hands control on until a member
        // can walk to it, as for a walk-on band.
        if walked
            && prop_wall_clears(session, anchor) == Some(false)
            && session.host.world.dialog.three_actor_talk.is_some()
        {
            let seat = (at.0 as i16, at.1 as i16);
            let mut swaps = 0;
            while interact_seats(session, seat, true).is_empty()
                && swaps < 2
                && swap_leader(session)
            {
                swaps += 1;
            }
        }
        if walked
            && (interact_seats(session, (at.0 as i16, at.1 as i16), true).is_empty()
                || prop_wall_clears(session, anchor) == Some(true))
        {
            continue;
        }
        if dry_placement(name, anchor, &flags_of_world(session)) {
            continue;
        }
        if *ran >= MAX_BEATS || !examined.insert(anchor) {
            continue;
        }
        *ran += 1;
        let placed_before = placements_made();
        // A prop whose touch moves its flags and still leaves the one
        // the next anchor holds clear is a dial: it is turned again
        // until it stands where the retail run left it. `stone`'s four
        // statues each step through four facings (`0x1D8..0x1DB`,
        // `0x1DC..0x1DF`, `0x1E0..0x1E3`, `0x1E4..0x1E7`) and the way on
        // opens on one combination; turned once a round, all four moved
        // in step and the pass ran out of fresh flags short of it.
        let mut dial: BTreeSet<u16> = BTreeSet::new();
        let mut stuck = false;
        let before = flags_of_world(session);
        for turn in 0..DIAL_TURNS {
            if turn > 0 {
                // A statue still turning from the last touch takes no
                // new one: let it settle first.
                session.host_pad(0);
                for _ in 0..DIAL_SETTLE_TICKS {
                    if session.tick().is_err() {
                        break;
                    }
                }
            }
            let f0 = flags_of_world(session);
            let mut r = if gated {
                examine_prop(session, anchor, at, walked)
            } else {
                touch_prop(session, anchor, at)
            };
            // Split up, the continuous run hands control on with Square
            // until a member walks to the prop, as for a walk-on band: it
            // places nobody. Split `nilboa`'s prop at (47, 112) raises
            // `0x475`, and the member left at the tunnel entrance (71, 57)
            // is turned back by its band P2[5] from every seat.
            // The swap itself moves the leader's flags, so each try is
            // judged against the flags it started under.
            let mut swaps = 0;
            let (mut try_flags, mut try_placed) = (f0.clone(), placed_before);
            while turn == 0
                && matches!(r, Run::Released)
                && !examine_placements_allowed()
                && placements_made() > try_placed
                && beyond_fight_marker(&flags_of_world(session)) == beyond_fight_marker(&try_flags)
                && swaps < 2
                && swap_leader(session)
            {
                swaps += 1;
                try_flags = flags_of_world(session);
                try_placed = placements_made();
                r = if gated {
                    examine_prop(session, anchor, at, walked)
                } else {
                    touch_prop(session, anchor, at)
                };
            }
            let r = fight_committed(session, r);
            trace_beat(session, &f0, || format!("{name} prop {anchor:?} -> {r:?}"));
            match r {
                Run::Entered(s) => return Ok(Some(s)),
                Run::Battle(b) => return Err(format!("prop {anchor:?}: {b}")),
                Run::Error(e) => return Err(e),
                Run::Parked(_) => break,
                Run::Released => {}
            }
            // The dial is the flags its turns have moved; it stands
            // right when each of them agrees with the next anchor.
            let f1 = flags_of_world(session);
            dial.extend(f0.symmetric_difference(&f1).copied());
            let anchored = NEXT_ANCHOR_FLAGS.with(|a| a.borrow().is_some());
            // One touch that turned nothing may be the statue still
            // settling; two in a row and it is not a dial.
            if f1 == f0 {
                if stuck || turn == 0 {
                    break;
                }
                stuck = true;
                continue;
            }
            stuck = false;
            // A staged prop raised a flag its own record tests and never
            // lowers, and lowered none: the next examine plays the next
            // stage, as a staged talk does. `vell`'s Bridge Grass (P0[1])
            // raises the first-visit `0x460` on the first examine and asks
            // for the Fertilizer (`0x2AE`) only on the next. A dial lowers
            // the old facing as it raises the new one, and a switch lowers
            // what it raised on the next press (`taiku` P0 at (69, 46),
            // `0x386`), so neither is staged.
            let lowers = prop_lowered_flags(session, mf, man, anchor);
            let staged = f0.is_subset(&f1)
                && prop_tested_flags(session, mf, man, anchor)
                    .iter()
                    .any(|f| f1.contains(f) && !f0.contains(f) && !lowers.contains(f));
            if turn + 1 >= DIAL_TURNS
                || !anchored
                || (!staged && dial.iter().all(|&f| f1.contains(&f) == next_anchor_has(f)))
                || !prop_beats(session, mf, man)
                    .iter()
                    .any(|(a, _, _)| *a == anchor)
            {
                break;
            }
        }
        let after = flags_of_world(session);
        // Walked to on no seat (a beat that reached a seat on foot placed
        // nothing after it) and to no effect.
        note_placement(
            name,
            anchor,
            after == before && placements_made() > placed_before && walking(session),
            &after,
        );
        if after == before {
            dry.insert(anchor, before);
        } else if !examine_placements_allowed()
            && walking(session)
            && scene_has_gate_maze(session)
            && rearm_reachable(session, name, examined, dry, rearmed, &after)
        {
            *restart = true;
            return Ok(None);
        }
    }
    Ok(None)
}

/// The `.MAP` object doors of the loaded field scene (walk-touch slot and
/// contact centre) whose record, resolved against the live flags, spawns a
/// partition-2 record that - itself or through what it spawns - cleanly
/// SETs a still-clear flag the next anchor carries.
pub(super) fn object_door_beats(
    session: &NativeSession,
    mf: &legaia_scene_formats::man_section::ManFile,
    man: &[u8],
) -> Vec<(u8, (i16, i16))> {
    use legaia_engine_field::man_field_scripts::{
        FlagBank, WalkTouchEvent, resolve_walk_touch_event,
    };
    let w = &session.host.world;
    let wanted = |part: usize| -> BTreeSet<usize> {
        walk_partition_gflag_sites(mf, man, part)
            .iter()
            .filter(|s| {
                s.bank == FlagBank::System
                    && s.kind == FlagKind::Set
                    && s.clean
                    && !s.text_alias
                    && !s.debug_menu
                    && !w.system_flag_test(s.flag)
                    && next_anchor_has(s.flag)
            })
            .map(|s| s.record)
            .collect()
    };
    let setters0 = wanted(0);
    let setters2 = wanted(2);
    let n0 = mf.partitions.first().map_or(0, Vec::len);
    let n1 = mf.partitions.get(1).map_or(0, Vec::len);
    let mut out = Vec::new();
    for (&slot, &flat) in &w.props.walk_touch_records {
        let Some(&(contact, _)) = w.props.walk_touch.get(&slot) else {
            continue;
        };
        let live = resolve_walk_touch_event(mf, man, flat, &|f| w.system_flag_test(f));
        let Some(WalkTouchEvent::SpawnRecord { flat_index }) = live else {
            continue;
        };
        let Some(r2) = flat_index.checked_sub(n0 + n1) else {
            continue;
        };
        // The door's own record may latch the beat as it spawns it
        // (`town0d` P0[1] sets `0x3B9` and spawns the P2[28] song-night
        // chain, whose own writes are all inside its dialogue).
        if (flat < n0 && setters0.contains(&flat))
            || setters2.contains(&r2)
            || spawned_p2(mf, man, 2, r2, n0 + n1, 3)
                .iter()
                .any(|r| setters2.contains(r))
        {
            out.push((slot, contact));
        }
    }
    out
}

/// A prop beat: anchor tile, contact centre, and whether it is the
/// interact-gated (examine) class rather than the touch (door) class.
pub(super) type PropBeat = ((u8, u8), (i32, i32), bool);

/// The props of the loaded field scene whose own bind record cleanly SETs a
/// still-clear flag the next anchor carries, or spawns a partition-2 record
/// that does, itself or through what it spawns (op `0x44`, three levels).
/// `rikuroa` P0[2], the Genesis Tree, is examined after Caruban: its body
/// spawns P2[53], which raises `0x28A` and `0x2C2` and carries the party
/// down to `map01`, where the latter plays the tree's revival. A prop whose
/// record overreaches (sets a latch the next anchor lacks) is left alone.
pub(super) fn prop_beats(
    session: &NativeSession,
    mf: &legaia_scene_formats::man_section::ManFile,
    man: &[u8],
) -> Vec<PropBeat> {
    use legaia_engine_field::man_field_scripts::FlagBank;
    let w = &session.host.world;
    // A placed chest (a partition-0 record that gives an item) the retail
    // run had opened a few milestones on is opened where the continuous
    // hand stands: the Point Card (`town0c` / `town0d` P0[17], `0x10F`)
    // lies in Rim Elm and is first held at Mt. Rikuroa, and without it no
    // shop visit ever credits the card's points.
    let gives_item = |part: usize, rec: usize| {
        use legaia_engine_field::man_field_scripts::partition_record_span;
        use legaia_scene_formats::field_disasm::{InsnInfo, LinearWalker};
        partition_record_span(mf, man, part, rec).is_some_and(|(start, pc0, len)| {
            LinearWalker::new(&man[start..start + len], pc0)
                .flatten()
                .any(|i| matches!(i.info, InsnInfo::GiveItem { .. }))
        })
    };
    let wanted = |part: usize| -> BTreeSet<usize> {
        walk_partition_gflag_sites(mf, man, part)
            .iter()
            .filter(|s| {
                s.bank == FlagBank::System
                    && s.kind == FlagKind::Set
                    && s.clean
                    && !s.text_alias
                    && !s.debug_menu
                    && !w.system_flag_test(s.flag)
                    && (next_anchor_has(s.flag)
                        || part == 0
                            && continuous::chest_ahead(s.flag)
                            && gives_item(part, s.record))
            })
            .map(|s| s.record)
            .collect()
    };
    let setters0 = wanted(0);
    let setters2 = wanted(2);
    let over0 = overreaching_records(session, mf, man, 0);
    let n0 = mf.partitions.first().map_or(0, Vec::len);
    let n1 = mf.partitions.get(1).map_or(0, Vec::len);
    let sets_wanted = |rec: usize| {
        setters0.contains(&rec)
            || (!over0.contains(&rec)
                && spawned_p2(mf, man, 0, rec, n0 + n1, 3)
                    .iter()
                    .any(|r| setters2.contains(r)))
    };
    let opens_wall = |a: (u8, u8)| {
        continuous::PLAYS_ON.with(std::cell::Cell::get) && live_wall_opener(session, mf, man, a)
    };
    let beats = w
        .props
        .bank
        .props
        .iter()
        .filter(|(_, p)| !p.collision_exempt())
        .filter(|(a, p)| sets_wanted(p.record) || opens_wall(**a))
        .map(|(&a, p)| {
            let at = if p.moving_box() { p.world } else { p.collider };
            (a, at, p.interact_gated())
        })
        .collect::<Vec<_>>();
    // A lock comes after its key: a prop whose record tests a flag another
    // listed prop raises plays after that one. `dolk`'s Sunrise Gate
    // (P0[15]) inserts the key only once the case P0[19] has given it
    // (`0x26B`); in anchor order the gate came first and turned the party
    // away.
    let raises = |rec: usize| -> BTreeSet<u16> {
        walk_partition_gflag_sites(mf, man, 0)
            .iter()
            .filter(|s| {
                s.record == rec
                    && s.bank == FlagBank::System
                    && s.kind == FlagKind::Set
                    && s.clean
                    && !s.text_alias
                    && !s.debug_menu
                    && !w.system_flag_test(s.flag)
            })
            .map(|s| s.flag)
            .collect()
    };
    let record_of = |a: (u8, u8)| w.props.bank.props.get(&a).map_or(usize::MAX, |p| p.record);
    let given: BTreeSet<u16> = beats
        .iter()
        .flat_map(|(a, _, _)| raises(record_of(*a)))
        .collect();
    let (locks, keys): (Vec<_>, Vec<_>) = beats.into_iter().partition(|(a, _, _)| {
        let own = raises(record_of(*a));
        prop_tested_flags(session, mf, man, *a)
            .iter()
            .any(|f| given.contains(f) && !own.contains(f))
    });
    keys.into_iter().chain(locks).collect()
}

/// Whether the prop anchored at `anchor` is a shutter its touch opens now:
/// run under the live flags from its resume point, its record reaches a
/// wall clear (`4C 70`, [`prop_wall_clears`]) over cells that stand walled.
/// The continuous run plays such a prop as a beat. `taiku`'s trap band
/// P2[4] at (116, 35) raises `0x384` and `0x53B` and paints the corridor
/// at x 116 shut at z 37, 45 and 53; once the lever P0[14] has cleared
/// `0x384`, the shutters P0[9], P0[12] and P0[13] open on a touch, and the
/// corridor's far end (116, 61) is the teleport to the rooms around the
/// Throne Room levers P0[2] / P0[11].
fn live_wall_opener(
    session: &NativeSession,
    mf: &legaia_scene_formats::man_section::ManFile,
    man: &[u8],
    anchor: (u8, u8),
) -> bool {
    use legaia_engine_field::man_field_scripts::partition_record_span;
    use legaia_scene_formats::field_disasm::{InsnInfo, LinearWalker, MenuCtrlKind};
    if prop_wall_clears(session, anchor) != Some(false) {
        return false;
    }
    let w = &session.host.world;
    let Some(p) = w.props.bank.props.get(&anchor) else {
        return false;
    };
    let Some((start, pc0, len)) = partition_record_span(mf, man, 0, p.record) else {
        return false;
    };
    let body = &man[start..start + len];
    let resume = if matches!(body.get(pc0), Some(0x24 | 0x25)) {
        match LinearWalker::new(body, pc0)
            .map_while(Result::ok)
            .find(|i| i.opcode == 0x21)
        {
            Some(i) => i.pc + i.size,
            None => return false,
        }
    } else {
        pc0
    };
    let live = |f: u16| w.system_flag_test(f);
    flow_reachable(body, resume, Some(&live)).iter().any(|i| {
        i.extended.is_none()
            && matches!(
                i.info,
                InsnInfo::MenuCtrl {
                    kind: MenuCtrlKind::Nibble7Tile { sub: 0, .. },
                    ..
                }
            )
    })
}

/// Whether a prop stands on (or beside) a teleport's source tile: touched,
/// it carries the party to the warp's far end. The main beat round leaves
/// such a prop for the end of a round that gained nothing else. `taiku`
/// P0[5], the Mist Generator door over the warp at (54, 29), plays its
/// one-shot "locked" scene (P2[25], latch `0x518`) and leaves the party
/// north of the lift lever P0[7]; the talks that start the escape then
/// begin with the party where no walk reaches the lift before the clock
/// (`0x396`) runs out.
fn carries_away(session: &NativeSession, anchor: (u8, u8)) -> bool {
    let (x, z) = (i32::from(anchor.0), i32::from(anchor.1));
    walk_links::teleports(session)
        .keys()
        .any(|&(wx, wz)| (wx - x).abs() <= 1 && (wz - z).abs() <= 1)
}

/// The props of the loaded field scene whose script, run under the live
/// flags from its resume point, opens another placed object that stands
/// solid now: a `B1 <object> 00` (`31 00` on that object's channel, the
/// object being the partition-0 record of that index). These are the
/// scene's switches. `jiji` P0[3] opens the corridor door P0[1] (and
/// raises `0x206`); `bylon` P0[12], the west room's switch, opens its
/// south door P0[16] while `0x180` (raised by `map01` P2[11], the north
/// entrance) holds it shut, the way out to West Voz. Each object is
/// examined (or walked into) the way a prop beat is.
pub(super) fn opener_beats(
    session: &NativeSession,
    mf: &legaia_scene_formats::man_section::ManFile,
    man: &[u8],
) -> Vec<PropBeat> {
    use legaia_engine_field::man_field_scripts::partition_record_span;
    use legaia_scene_formats::field_disasm::{InsnInfo, LinearWalker};
    let w = &session.host.world;
    // A door leaf whose own touch opens it is no switch, and a door the
    // player opens by walking into it needs none: `suimon`'s double doors
    // (P0[0] / P0[1]) each open themselves and their partner.
    let self_opening = self_opening_doors(session);
    let solid: BTreeSet<usize> = w
        .props
        .bank
        .props
        .iter()
        .filter(|(a, p)| !p.collision_exempt() && !self_opening.contains(a))
        .map(|(_, p)| p.record)
        .collect();
    let live = |f: u16| w.system_flag_test(f);
    w.props
        .bank
        .props
        .iter()
        .filter(|(_, p)| !p.collision_exempt())
        .filter(|(_, p)| {
            let Some((start, pc0, len)) = partition_record_span(mf, man, 0, p.record) else {
                return false;
            };
            let body = &man[start..start + len];
            // The touch resumes past the spawn prologue's first `21`.
            let resume = if matches!(body.get(pc0), Some(0x24 | 0x25)) {
                match LinearWalker::new(body, pc0)
                    .map_while(Result::ok)
                    .find(|i| i.opcode == 0x21)
                {
                    Some(i) => i.pc + i.size,
                    None => return false,
                }
            } else {
                pc0
            };
            let flow = flow_reachable(body, resume, Some(&live));
            let opens_itself = flow.iter().any(|i| {
                i.extended.is_none()
                    && matches!(
                        i.info,
                        InsnInfo::CFlag {
                            kind: FlagKind::Set,
                            bit: 0
                        }
                    )
            });
            !opens_itself
                && flow.iter().any(|i| {
                    matches!(
                        i.info,
                        InsnInfo::CFlag {
                            kind: FlagKind::Set,
                            bit: 0
                        }
                    ) && i.extended.is_some_and(|o| {
                        o != 0xF8 && usize::from(o) != p.record && solid.contains(&usize::from(o))
                    })
                })
        })
        .map(|(&a, p)| {
            let at = if p.moving_box() { p.world } else { p.collider };
            (a, at, p.interact_gated())
        })
        .collect()
}

/// [`opener_beats`] for the loaded field scene.
pub(super) fn opener_beats_here(session: &NativeSession) -> Vec<PropBeat> {
    match scene_man_and_triggers(session) {
        Some((mf, man, _)) if session.host.world.mode == SceneMode::Field => {
            opener_beats(session, &mf, &man)
        }
        _ => Vec::new(),
    }
}

/// Press each switch of the loaded scene ([`opener_beats`]) once, as a
/// player who finds the way on shut tries the levers in reach: `bylon`'s
/// north entrance raises `0x180` / `0x181`, shutting both wing rooms'
/// south doors (P0[16], P0[18]), and the walk to the East Voz exit stalls
/// until the east room's switch (P0[13]) has opened P0[18].
/// `Ok(Some(scene))` when a switch carried the party to another scene.
///
/// The pad hand walks to the levers, nearest first, and stops at the first
/// press that opened or shut a door, so the crossing tries its walk again
/// from beside that lever before the walk to the next one undoes it.
pub(super) fn press_switches(session: &mut NativeSession) -> Result<Option<String>, String> {
    if session.host.world.mode != SceneMode::Field {
        return Ok(None);
    }
    let name = scene_name(session);
    let Some((mf, man, _)) = scene_man_and_triggers(session) else {
        return Ok(None);
    };
    let mut openers = opener_beats(session, &mf, &man);
    let doors = |s: &NativeSession| -> BTreeSet<(u8, u8)> {
        s.host
            .world
            .props
            .bank
            .props
            .iter()
            .filter(|(_, p)| p.collision_exempt())
            .map(|(&a, _)| a)
            .collect()
    };
    if pad_hand() {
        let (px, pz) = player_xz(session);
        let (tx, tz) = tile_of(px, pz);
        openers.sort_by_key(|&(a, _, _)| (i16::from(a.0) - tx).abs() + (i16::from(a.1) - tz).abs());
    }
    for (anchor, at, gated) in openers {
        // The pad hand walks up to the lever before it pulls it, and a lever
        // it cannot walk to is not in reach. Pressed from wherever the walk
        // stalled, `bylon`'s wing switch P0[12] toggled the west wing's
        // airlock from outside it: the press shut the hall door P0[19] the
        // party was to come in by, and walking in through it shut the south
        // door P0[16] again. Walked to, the switch is reached through P0[19]
        // (its touch moves the party into the wing and shuts P0[16]), so the
        // press opens P0[16] with the party inside.
        if pad_hand() {
            let avoid = pad_avoid(session, None);
            let goal = (i16::from(anchor.0), i16::from(anchor.1));
            match pad_walk(session, goal, &avoid, 1) {
                Ok(Walk::Arrived) => {}
                Ok(Walk::Entered(s)) => return Ok(Some(s)),
                Err(e) => {
                    if std::env::var_os("LEGAIA_FGL_TRACE").is_some() {
                        eprintln!("    [switch] {name} {anchor:?} out of reach: {e}");
                    }
                    continue;
                }
            }
        }
        let f0 = flags_of_world(session);
        let d0 = doors(session);
        let r = if gated {
            examine_prop(session, anchor, at, false)
        } else {
            touch_prop(session, anchor, at)
        };
        let r = fight_committed(session, r);
        trace_beat(session, &f0, || {
            format!("{name} switch {anchor:?} -> {r:?}")
        });
        match r {
            Run::Entered(s) => return Ok(Some(s)),
            Run::Battle(b) => return Err(format!("switch {anchor:?}: {b}")),
            Run::Error(e) => return Err(e),
            Run::Parked(_) | Run::Released => {}
        }
        if pad_hand() && doors(session) != d0 {
            break;
        }
    }
    Ok(None)
}

/// The system flags a placed object's record tests, by anchor: a prop
/// examined to no effect is tried again once one of them has moved (the
/// `dolk` Sunrise Gate, P0[15], turns the party away until the case
/// P0[19] has handed over the key, `0x26B`).
fn prop_tested_flags(
    session: &NativeSession,
    mf: &legaia_scene_formats::man_section::ManFile,
    man: &[u8],
    anchor: (u8, u8),
) -> BTreeSet<u16> {
    use legaia_engine_field::man_field_scripts::FlagBank;
    let Some(rec) = session
        .host
        .world
        .props
        .bank
        .props
        .get(&anchor)
        .map(|p| p.record)
    else {
        return BTreeSet::new();
    };
    walk_partition_gflag_sites(mf, man, 0)
        .iter()
        .filter(|s| {
            s.record == rec
                && s.bank == FlagBank::System
                && s.kind == FlagKind::Test
                && s.clean
                && !s.debug_menu
        })
        .map(|s| s.flag)
        .collect()
}

/// The system flags a placed object's record clears, by anchor.
fn prop_lowered_flags(
    session: &NativeSession,
    mf: &legaia_scene_formats::man_section::ManFile,
    man: &[u8],
    anchor: (u8, u8),
) -> BTreeSet<u16> {
    use legaia_engine_field::man_field_scripts::FlagBank;
    let Some(rec) = session
        .host
        .world
        .props
        .bank
        .props
        .get(&anchor)
        .map(|p| p.record)
    else {
        return BTreeSet::new();
    };
    walk_partition_gflag_sites(mf, man, 0)
        .iter()
        .filter(|s| s.record == rec && s.bank == FlagBank::System && s.kind == FlagKind::Clear)
        .map(|s| s.flag)
        .collect()
}

/// Whether the touch of the prop anchored at `anchor` moves the player: its
/// bind record, from where it is parked, repositions the player channel
/// (`player_moves_in_region`: a `0x23` MOVE_TO, a `4C 51` seat or a walk
/// leg). Such a prop is a door.
fn touch_moves_player(session: &NativeSession, anchor: (u8, u8)) -> bool {
    session
        .host
        .world
        .props
        .bank
        .props
        .get(&anchor)
        .is_some_and(|p| {
            !legaia_engine_field::man_field_scripts::player_moves_in_region(
                &p.record_body,
                p.parked_pc,
            )
            .is_empty()
        })
}

/// Walk into the touch-class prop anchored at `anchor` (a door: contact
/// result bit `4`, posted by the movement probe with no button): from each
/// tile beside it, hold the pad toward it until its record starts, then let
/// the run play out. `town0d` P0[1], the house door, sets `0x3B9` and spawns
/// the P2[28] song-night chain the first time it is opened.
pub(super) fn touch_prop(session: &mut NativeSession, anchor: (u8, u8), at: (i32, i32)) -> Run {
    let (tx, tz) = tile_of(at.0 as i16, at.1 as i16);
    let prop_run = |s: &NativeSession| {
        s.host
            .world
            .dialog
            .inline
            .as_ref()
            .is_some_and(|id| id.prop_anchor == Some(anchor))
    };
    let back = player_xz(session);
    // The pad hand walks to a side tile and presses in from there; only when
    // its walk reaches none of them does it fall back to placing the player
    // ([`shortcut`] `touch_seat`). Both passes keep the seated hand's order
    // of sides, as [`interact_at`] does.
    let sides = [(-1i16, 0i16), (1, 0), (0, -1), (0, 1)];
    let attempts: Vec<((i16, i16), bool)> = if pad_props() {
        sides
            .into_iter()
            .map(|d| (d, true))
            .chain(sides.into_iter().map(|d| (d, false)))
            .collect()
    } else {
        sides.into_iter().map(|d| (d, false)).collect()
    };
    let mut pad_reached = false;
    let mut far = false;
    let mut whys: Vec<String> = Vec::new();
    // A side walk that a script on the way carried off refuses the
    // placement, unless some side was only far
    // ([`unwalkable_placement_refused`]): `balden`'s lift at (97, 9)
    // carries a walker on its own side to (29, 16), and the one side that
    // does not, (96, 9), is walled off.
    // Whether a script on the way carried some seat's walk off.
    let mut carried = false;
    // Sides the pad pass found in another walk component.
    let mut unreachable = 0usize;
    // Whether one of them lies past a band that leaves the scene.
    let mut banded = false;
    for ((dx, dz), try_pad) in attempts {
        let (sx, sz) = (tx + dx, tz + dz);
        if !(0..128).contains(&sx) || !(0..128).contains(&sz) {
            continue;
        }
        if !try_pad && pad_hand() && (pad_reached || !walking(session)) {
            break;
        }
        // The continuous run places nobody at a touch either, as at an
        // examine ([`examine_placements_allowed`]).
        if !try_pad && pad_hand() && (shortcuts_refused() || !examine_placements_allowed()) {
            refuse_placement(format_args!(
                "touch in {} for {anchor:?}: no side the walk takes: {}",
                scene_name(session),
                whys.join("; ")
            ));
            break;
        }
        if !try_pad && pad_hand() && carried && !far && unwalkable_placement_refused() {
            refuse_placement(format_args!(
                "touch in {} for {anchor:?}: {}",
                scene_name(session),
                whys.join("; ")
            ));
            break;
        }
        // A prop in a walk component the party's does not join waits until
        // the party stands in it: every side unreachable, the placement is
        // refused (the dry-placement memo plays it again once a flag moves).
        // A door - a touch that moves the player - waits for any party:
        // placed, the party crossed by a teleport no player makes.
        // `town0b`'s door object 194 at (17, 29) stands outside the house
        // the elder's talk P1[37] leaves Vahn in, its way out shut by the
        // villagers crowding the doorway, so it waits until he is back
        // outside; `bylon` P0[31] at (34, 38) is the hall door back from
        // West Voz (`A3 F8 17 73`), reached from the West Voz side, not
        // from the hall. Any other prop waits for a full party only: a lone
        // member is placed, as at a far seat, since `dolk`'s Lightning Gate
        // switches are played that way (see the ladder docs). `bylon`'s
        // (90, 70), offered while the party stands on the west side, waits
        // too; the crossing to West Voz needs neither.
        if !try_pad
            && pad_hand()
            && unwalkable_placement_refused()
            && unreachable == sides.len()
            && (banded
                || touch_moves_player(session, anchor)
                || session.host.world.party.party_count > 1
                || !examine_placements_allowed())
        {
            refuse_placement(format_args!(
                "touch in {} for {anchor:?}: out of reach: {}",
                scene_name(session),
                whys.join("; ")
            ));
            break;
        }
        if try_pad {
            match prop_seat_reach(session, (sx, sz)) {
                SeatReach::Walk => {}
                // A touched prop is a door or a lift, the way on, and a
                // party walks to it however far it stands: `balden`'s lift
                // at (29, 19), which raises `0x52D` and rides to (97, 11),
                // stands some ninety tiles of rolling mine from where the
                // party comes in, and was placed (`touch_far`) on every
                // stream. A lone member still is placed: part B's
                // `rim_elm_restored -> ravine` seeds a 221-HP Vahn in
                // `dolk`, and walked to the doors at (97, 117) and
                // (110, 117) he wiped on every attempt.
                SeatReach::Far if session.host.world.party.party_count > 1 => {}
                SeatReach::Far => {
                    far = true;
                    whys.push(format!("{:?} far", (sx, sz)));
                    continue;
                }
                SeatReach::Unreachable => {
                    whys.push(format!("{:?} unreachable", (sx, sz)));
                    unreachable += 1;
                    continue;
                }
            }
        }
        session.host_pad(0);
        let by_pad = try_pad
            && match pad_walk(session, (sx, sz), &pad_avoid(session, Some((sx, sz))), 0) {
                Ok(Walk::Entered(s)) => return Run::Entered(s),
                Ok(Walk::Arrived) => walking(session),
                Err(e) if e.contains("party wiped") => return Run::Battle(e),
                Err(e) => {
                    carried |= walk_carried_off(&e);
                    // A side whose only way crosses a band that leaves the
                    // scene is out of reach too, whoever walks: the band is
                    // the way through, not the prop. From inside the elder's
                    // house the open sides of `town0b`'s door (31..33, 81) lie
                    // past the crowded doorway's band, and Vahn was placed on
                    // the door (`touch_seat`) once or twice a stream.
                    unreachable += usize::from(e.contains("no walkable path"));
                    banded |= e.contains("crosses a band that leaves the scene");
                    whys.push(format!(
                        "{:?} {}",
                        (sx, sz),
                        e.chars().take(90).collect::<String>()
                    ));
                    if std::env::var_os("LEGAIA_FGL_TRACE").is_some() {
                        let e: String = e.chars().take(160).collect();
                        eprintln!("      [touch] side {:?} of {anchor:?}: {e}", (sx, sz));
                    }
                    false
                }
            };
        if try_pad && !by_pad {
            continue;
        }
        pad_reached |= by_pad;
        // No player stands in a wall: a side whose tile is one is not a
        // seat, and pressing in from it started nothing on the three walled
        // sides of `town0b`'s (17, 29), each placed and counted before the
        // open one.
        if !by_pad
            && session
                .host
                .world
                .field_tile_is_wall(sx * 128 + 0x40, sz * 128 + 0x40)
        {
            continue;
        }
        if !by_pad {
            session.host.world.seat_player_at_tile(sx as u8, sz as u8);
            shortcut(if far { "touch_far" } else { "touch_seat" });
            if shortcut_sites_on() {
                eprintln!(
                    "      [placed] touch in {} for {anchor:?} on {:?} from {back:?}: {}",
                    scene_name(session),
                    (sx, sz),
                    whys.join("; ")
                );
            }
        }
        let mut started = false;
        for _ in 0..40 {
            let pad = pad_for_step(session, -dx, -dz);
            session.host_pad(pad);
            match session.tick() {
                Ok(SceneTickEvent::SceneEntered { name }) => {
                    session.host_pad(0);
                    return Run::Entered(name);
                }
                Ok(_) => {}
                Err(e) => return Run::Error(format!("{e:#}")),
            }
            if prop_run(session) {
                started = true;
                break;
            }
        }
        session.host_pad(0);
        if started {
            let r = run_while_moving(session, DEEP_EXIT_TICKS);
            // A touch that left the player on its seat gives the seat back:
            // the seat beside an object can be a pocket the object walls
            // in (`dolk` P0[7], the possessed sleeper at (110, 117),
            // touched from (109, 117)), and the walk on starts where the
            // walk to it ended.
            if matches!(r, Run::Released)
                && !by_pad
                && walking(session)
                && tile_of(player_xz(session).0, player_xz(session).1) == (sx, sz)
            {
                restore_player_xz(session, back);
            }
            return r;
        }
    }
    Run::Released
}

/// The seated hand's step off the player's tile and back on, tried each way
/// in turn: the press that re-enters the tile is the step a walk-on band
/// fires on. `Some` once the step back started a script, moved a flag or
/// changed scene (what it ran to); `None`, with the player seated back on the
/// tile, when no way did.
fn step_back_onto(session: &mut NativeSession) -> Option<Run> {
    let (px, pz) = player_xz(session);
    let here = tile_of(px, pz);
    let f0 = flags_of_world(session);
    // Hold one step until `done`; what the hold ran into, if anything.
    let hold = |session: &mut NativeSession,
                (dx, dz): (i16, i16),
                done: &dyn Fn(&NativeSession) -> bool|
     -> Option<Run> {
        for _ in 0..40 {
            let pad = pad_for_step(session, dx, dz);
            session.host_pad(pad);
            match session.tick() {
                Ok(SceneTickEvent::SceneEntered { name }) => {
                    session.host_pad(0);
                    return Some(Run::Entered(name));
                }
                Ok(_) => {}
                Err(e) => {
                    session.host_pad(0);
                    return Some(Run::Error(format!("{e:#}")));
                }
            }
            if !released(session) || flags_of_world(session) != f0 {
                session.host_pad(0);
                return Some(run_while_moving(session, DEEP_EXIT_TICKS));
            }
            if done(session) {
                break;
            }
        }
        session.host_pad(0);
        None
    };
    let on = |s: &NativeSession| {
        let (x, z) = player_xz(s);
        tile_of(x, z) == here
    };
    for (dx, dz) in [(-1i16, 0i16), (1, 0), (0, -1), (0, 1)] {
        if let Some(r) = hold(session, (dx, dz), &|s| !on(s)) {
            return Some(r);
        }
        if on(session) {
            continue;
        }
        if let Some(r) = hold(session, (-dx, -dz), &on) {
            return Some(r);
        }
    }
    if walking(session) && !on(session) {
        session
            .host
            .world
            .seat_player_at_tile(here.0 as u8, here.1 as u8);
    }
    None
}

/// With `LEGAIA_FGL_TRACE` set, print one line per played beat: what ran,
/// how it ended, and the flags it set.
pub(super) fn trace_beat(
    session: &NativeSession,
    before: &BTreeSet<u16>,
    what: impl FnOnce() -> String,
) {
    if std::env::var_os("LEGAIA_FGL_TRACE").is_none() {
        return;
    }
    let gained: Vec<String> = flags_of_world(session)
        .difference(before)
        .map(|f| format!("0x{f:03X}"))
        .collect();
    let (px, pz) = player_xz(session);
    eprintln!(
        "    [beat] {} +{gained:?} (ends in {} {:?} at {:?} ({px},{pz}); frame {})",
        what(),
        scene_name(session),
        session.host.world.mode,
        tile_of(px, pz),
        session.frames
    );
}

thread_local! {
    /// Set while the continuous hand plays a scene on arrival, before any
    /// door has refused: the pass then walks only the bands that carry the
    /// story.
    pub(super) static PROACTIVE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Set while a crossing scene's beats are played on its second visit:
    /// the props (keys, locks, switches) go first, and a round whose props
    /// moved a flag hands back to the crossing before the scene's talks.
    /// `dolk`'s Sunrise Gate is the way across the castle once the case
    /// gave its key; the talks around the castle are a long walk through
    /// mist-era encounters for the lone Vahn the `rim_elm_restored` anchor
    /// seats there.
    pub(super) static CROSSING_BEATS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

thread_local! {
    /// The milestone a beats pass is played for, while that pass runs in
    /// the milestone's own scene with every waypoint behind it.
    pub(super) static BEAT_TARGET: std::cell::RefCell<Option<Milestone>> =
        const { std::cell::RefCell::new(None) };
}

thread_local! {
    /// The system flags the segment's next anchor carries, when it has one:
    /// what the retail run had set by the time it got there.
    pub(super) static NEXT_ANCHOR_FLAGS: std::cell::RefCell<Option<BTreeSet<u16>>> =
        const { std::cell::RefCell::new(None) };
}

/// In the continuous run, put back in play the props refused for want of a
/// walkable seat once flags have moved since and a seat plans as reachable,
/// twice a pass at most. Whether any was. `taiku`'s lever (82, 50), P0[14],
/// stands in a room that the walk-on P2[2] at (84, 48) leads into, and the
/// Throne Room levers (69, 46) / (73, 46) in rooms reached past the
/// corridor shutters it lets open ([`live_wall_opener`]).
fn rearm_reachable(
    session: &NativeSession,
    name: &str,
    examined: &mut BTreeSet<(u8, u8)>,
    dry_props: &mut BTreeMap<(u8, u8), BTreeSet<u16>>,
    rearmed: &mut BTreeMap<(u8, u8), u32>,
    now: &BTreeSet<u16>,
) -> bool {
    if examine_placements_allowed() {
        return false;
    }
    let rearm: Vec<(u8, u8)> = session
        .host
        .world
        .props
        .bank
        .props
        .keys()
        .copied()
        .filter(|&a| {
            refused_under(name, a).is_some_and(|f| &f != now)
                && rearmed.get(&a).copied().unwrap_or(0) < 2
                && prop_seat_planned(session, a)
        })
        .collect();
    for &a in &rearm {
        *rearmed.entry(a).or_insert(0) += 1;
        dry_props.remove(&a);
        examined.remove(&a);
    }
    !rearm.is_empty()
}

/// Whether some seat of the prop anchored at `anchor` plans as reachable
/// from where the player stands ([`interact_seats`] with the walk's test).
fn prop_seat_planned(session: &NativeSession, anchor: (u8, u8)) -> bool {
    let Some(p) = session.host.world.props.bank.props.get(&anchor) else {
        return false;
    };
    let at = if p.moving_box() { p.world } else { p.collider };
    !interact_seats(session, (at.0 as i16, at.1 as i16), true).is_empty()
}

/// Prop passes a crossing's beats take in the continuous run, each after
/// one that raised a flag not seen up before.
const CROSSING_PROP_PASSES: usize = 4;

/// In the continuous run, put the props refused for want of a seat the walk
/// takes back in play once any flag has moved since: what kept them out of
/// reach is the gates and doors other props open, which their own records
/// do not test. `dolk`'s fourth Lightning Gate key (P0[22] at (17, 12))
/// stands in a room that a one-way teleport behind the first three gates
/// leads to.
fn rearm_refused(
    name: &str,
    examined: &mut BTreeSet<(u8, u8)>,
    dry_props: &mut BTreeMap<(u8, u8), BTreeSet<u16>>,
    now: &BTreeSet<u16>,
) {
    if examine_placements_allowed() {
        return;
    }
    let rearm: Vec<(u8, u8)> = examined
        .iter()
        .copied()
        .filter(|&a| refused_under(name, a).is_some_and(|f| &f != now))
        .collect();
    for a in rearm {
        dry_props.remove(&a);
        examined.remove(&a);
    }
}

/// Rounds of the talk + walk-on beat passes per scene visit.
pub(super) const BEAT_ROUNDS: usize = 3;

/// The **story talks** of the loaded field scene: the talk-NPC placements
/// (partition-1 record index = the slot the interact probe addresses) whose
/// own record carries a clean, non-debug SET of a system flag the live bank
/// still has clear. A conversation that writes no story flag is scenery and
/// is not played.
pub(super) fn talk_beats(
    session: &NativeSession,
    mf: &legaia_scene_formats::man_section::ManFile,
    man: &[u8],
) -> Vec<u8> {
    use legaia_engine_field::man_field_scripts::FlagBank;
    let w = &session.host.world;
    let wanted = |s: &legaia_engine_field::man_field_scripts::GFlagSite| {
        s.bank == FlagBank::System
            && s.kind == FlagKind::Set
            && s.clean
            && !s.text_alias
            && !s.debug_menu
            && !w.system_flag_test(s.flag)
            && next_anchor_has(s.flag)
    };
    let setters1: BTreeSet<usize> = walk_partition_gflag_sites(mf, man, 1)
        .iter()
        .filter(|s| wanted(s))
        .map(|s| s.record)
        .collect();
    let setters2: BTreeSet<usize> = walk_partition_gflag_sites(mf, man, 2)
        .iter()
        .filter(|s| wanted(s))
        .map(|s| s.record)
        .collect();
    let n0 = mf.partitions.first().map_or(0, Vec::len);
    let n1 = mf.partitions.get(1).map_or(0, Vec::len);
    let mut slots: Vec<u8> = w
        .npcs
        .positions
        .keys()
        .copied()
        .filter(|s| w.npcs.dialog.contains_key(s) || w.npcs.dialog_prologue.contains_key(s))
        // A venue cabinet's record runs the minigame door-warp (`3E` with
        // `op0 >= 100`): `balden` P1[24], Vidna's slot machine, raises
        // `0x5D2` on the way in. Its flags are the minigame's, not the
        // story's, and the hand does not play minigames.
        .filter(|&s| !record_enters_minigame(mf, man, 1, usize::from(s)))
        .filter(|&s| {
            // The talk's own record writes a wanted flag, or a partition-2
            // record it spawns does (`station`'s ticket seller spawns the
            // P2[19] departure that latches `0x36B`), or it hands a flag to
            // another scene's entry script (`suimon`'s water gate).
            setters1.contains(&usize::from(s))
                || spawned_p2(mf, man, 1, usize::from(s), n0 + n1, 3)
                    .iter()
                    .any(|r| setters2.contains(r))
                || hands_off_to_entry_script(session, mf, man, usize::from(s))
        })
        .collect();
    slots.sort_unstable();
    if pad_hand() {
        // A walking player talks to the nearest first: every tile walked is
        // an encounter roll.
        let (px, pz) = player_xz(session);
        let me = dispatch_tile(px, pz);
        slots.sort_by_key(|s| {
            w.npcs.positions.get(s).map_or(i32::MAX, |&(x, z)| {
                let t = dispatch_tile(x, z);
                (t.0 - me.0).abs() + (t.1 - me.1).abs()
            })
        });
    }
    slots
}

/// Step into box-test tile `t`, the tile a script's `CD` BBoxTest reads off
/// the actor. The op has two derivations, chosen by a scratchpad bit
/// (`0x801DFADC`): `(x - 0x40) >> 7` and `x >> 7`. World `t * 128 + 96` on
/// each axis is inside the tile under both; a stand at `t * 128 + 128` sits
/// on the second form's tile edge (`doman`'s intercom, z 10496). `Some(scene)`
/// if a scene change landed.
pub(super) fn center_on_box_tile(session: &mut NativeSession, t: (u8, u8)) -> Option<String> {
    let at = (i16::from(t.0) * 128 + 96, i16::from(t.1) * 128 + 96);
    pad_lean(
        session,
        |_| Some(at),
        40,
        |s| {
            let (px, pz) = player_xz(s);
            (px - at.0).abs() <= 16 && (pz - at.1).abs() <= 16
        },
    )
}

/// Whether the player stands inside box-test tile `t` under both of the op's
/// tile derivations.
fn inside_box_tile(session: &NativeSession, t: (u8, u8)) -> bool {
    in_box_tile(player_xz(session), t)
}

/// [`inside_box_tile`] for the spot `(x, z)`.
fn in_box_tile((x, z): (i16, i16), t: (u8, u8)) -> bool {
    let (tx, tz) = (i32::from(t.0), i32::from(t.1));
    ((i32::from(x) - 0x40) >> 7, (i32::from(z) - 0x40) >> 7) == (tx, tz)
        && (i32::from(x) >> 7, i32::from(z) >> 7) == (tx, tz)
}

/// Talk to `slot` without leaving box-test tile `t`: lean toward its actor
/// while the player's own tile stays `t`, until a facing's probe reaches it,
/// then press Cross and page what opens. `None` when no facing reaches it
/// from inside the box.
///
/// The pad hand ([`pad_props`]) leans and steps back on the pad alone first.
/// A box whose answer needs a facing from a band a few units wide
/// (`doman`'s intercom, z 10490..=10495) can defeat it: the hand then plays
/// the seated way from where it started - teleported back, the facing set
/// by hand - and counts it (`box_face`, `restore_xz`). Without that fallback
/// the intercom kept its password, Dr. Usha's door stayed shut, and every
/// stream stopped in Uru Mais with Gala's cutscene (`uru` P2[28], gated on
/// the `0x379` P1[15] raises) never spawned.
///
/// `others` are the box's other stands. A pad lean that fails from `t` is
/// tried from each of them, walked to, before the placement: which stand's
/// lean lands the facing probe on the actor turns on where the walk left the
/// player and on the frame the step lands in (`jouinc` P1[8], whose
/// (3..4, 9..10) box answered the lean from its first stand only while the
/// player's tick ran after the scripts). The placement still starts from
/// where the first lean began.
pub(super) fn talk_from_box(
    session: &mut NativeSession,
    slot: u8,
    t: (u8, u8),
    others: &[(u8, u8)],
) -> Option<Run> {
    if !pad_props() {
        return talk_from_box_as(session, slot, t, false);
    }
    if let Err(r) = lean_after_encounter(session, t) {
        return Some(r);
    }
    let start = player_xz(session);
    let before = flags_of_world(session);
    let r = talk_from_box_as(session, slot, t, true);
    let opened = || BOX_TALK_OPENED.with(std::cell::Cell::get);
    // Whether a pad lean's press has opened the talk: played on the pad.
    let mut talked = matches!(r, Some(Run::Released)) && opened();
    if shortcut_sites_on() {
        eprintln!(
            "      [box-lean] {} P1[{slot}] from {t:?} (began {start:?}, stood {:?}) -> {r:?}, opened {talked}, flags moved {}",
            scene_name(session),
            player_xz(session),
            flags_of_world(session) != before
        );
    }
    if shortcuts_refused() || !walking(session) {
        return r;
    }
    match r {
        Some(Run::Released) if flags_of_world(session) != before => r,
        Some(Run::Released) | None => {
            for &o in others {
                let goal = (i16::from(o.0), i16::from(o.1));
                match pad_walk(session, goal, &pad_avoid(session, Some(goal)), 0) {
                    Ok(Walk::Entered(s)) => return Some(Run::Entered(s)),
                    Ok(Walk::Arrived) => {}
                    Err(_) => continue,
                }
                if let Some(s) = center_on_box_tile(session, o) {
                    return Some(Run::Entered(s));
                }
                if let Err(r) = lean_after_encounter(session, o) {
                    return Some(r);
                }
                let lean = talk_from_box_as(session, slot, o, true);
                if std::env::var_os("LEGAIA_FGL_TRACE").is_some() || shortcut_sites_on() {
                    eprintln!(
                        "      [box-talk] P1[{slot}] pad lean from {o:?} (stood {:?}) -> {lean:?}",
                        player_xz(session)
                    );
                }
                match lean {
                    Some(Run::Released) if flags_of_world(session) != before => return lean,
                    Some(Run::Released) => talked |= opened(),
                    None => {}
                    other => return other,
                }
                if !walking(session) {
                    return lean;
                }
            }
            // A talk the pad opened and that moved no flag is played: it has
            // nothing more to give. Placed and faced by hand from where the
            // first lean began, it only replayed the same conversation
            // (`doman`'s intercom, spoken to again once its password is
            // given, two `box_face` placements a run).
            if talked {
                return Some(Run::Released);
            }
            restore_player_xz(session, start);
            talk_from_box_as(session, slot, t, false).or(r)
        }
        other => other,
    }
}

/// Ticks [`lean_after_encounter`] gives each hold an encounter puts on the
/// player.
const ENCOUNTER_HOLD_TICKS: usize = 600;

/// Play out an encounter that rolled on the step into box-test tile `t`
/// before the lean, then walk back into the box. The encounter session
/// holds the player on its way into the fight and on its way back out
/// while the field mode stays up, so a lean begun under either hold moves
/// nobody. `jouinc` P1[9]'s stand at (14, 19), reached on the step that
/// rolled a fight, was leaned on through the lead-in and given up for its
/// other stand, which no lean answers, and the talk was placed
/// (`box_face`, `restore_xz`) on every stream that rolled there.
/// `Err` when a scene change or the fight ended the beat.
fn lean_after_encounter(session: &mut NativeSession, t: (u8, u8)) -> Result<(), Run> {
    if !fight_rolled_encounter(session)? {
        return Ok(());
    }
    if std::env::var_os("LEGAIA_FGL_TRACE").is_some() {
        eprintln!(
            "      [box-talk] an encounter rolled on the step into {t:?}: fought before the lean"
        );
    }
    let goal = (i16::from(t.0), i16::from(t.1));
    if let Ok(Walk::Entered(s)) = pad_walk(session, goal, &pad_avoid(session, Some(goal)), 0) {
        return Err(Run::Entered(s));
    }
    match center_on_box_tile(session, t) {
        Some(s) => Err(Run::Entered(s)),
        None => Ok(()),
    }
}

/// Play out an encounter that rolled on the last step, through both holds it
/// puts on the player. Whether one had; `Err` when a scene change or the fight
/// ended the beat.
///
/// A lean ends the step its encounter's battle opens on (`pad_lean` stops
/// once the player is no longer walking), so the battle may already be up
/// here: that is an encounter too. Read as none, `nilboa`'s Shield Control
/// Panel (the prop at (37, 68)) was left with the party inside the fight's
/// mode, the approach gave up from the battle's own player position, and the
/// panel's `0x458` was never set on a deal whose lean rolled there.
pub(super) fn fight_rolled_encounter(session: &mut NativeSession) -> Result<bool, Run> {
    let idle = |s: &NativeSession| encounter_roll_state(s).0;
    let in_battle = session.host.world.mode == SceneMode::Battle;
    if !in_battle && (!walking(session) || idle(session)) {
        return Ok(false);
    }
    for _ in 0..ENCOUNTER_HOLD_TICKS {
        if session.host.world.mode == SceneMode::Battle || idle(session) {
            break;
        }
        session.host_pad(0);
        if let Ok(SceneTickEvent::SceneEntered { name }) = session.tick() {
            return Err(Run::Entered(name));
        }
    }
    if session.host.world.mode != SceneMode::Battle {
        return Ok(false);
    }
    if let Some(r) = drain_battle(session) {
        return Err(r);
    }
    for _ in 0..ENCOUNTER_HOLD_TICKS {
        if idle(session) && released(session) && !player_held(session) {
            break;
        }
        session.host_pad(0);
        if let Ok(SceneTickEvent::SceneEntered { name }) = session.tick() {
            return Err(Run::Entered(name));
        }
    }
    Ok(true)
}

/// The pad axes a box lean presses toward an actor `(dx, dz)` away: the
/// axis it is further off on, and the other only when it is off by a probe
/// reach or more. The facing probe stands 64 units ahead and the actor
/// answers it within 72 of its centre, so a straight lean lands with the
/// other axis up to 64 off, while a diagonal one walks the player along
/// that axis too: `rayman`'s gate guard P1[46] stands at z 9536, the first
/// unit of the box row (107, 74), and the diagonal lean from z 9556 left
/// the row on the step before the probe reached the guard, from every
/// stand, so the talk was placed and faced by hand (`box_face`). A player
/// presses straight at the guard.
fn lean_axes(dx: i16, dz: i16) -> (i16, i16) {
    const REACH: i16 = 64;
    let x = dx.abs() >= REACH || dx.abs() >= dz.abs();
    let z = dz.abs() >= REACH || dz.abs() > dx.abs();
    (
        if x { dx.signum() } else { 0 },
        if z { dz.signum() } else { 0 },
    )
}

thread_local! {
    /// Whether the last box talk's press opened anything: a line, a held
    /// conversation, a submode screen or a fight ([`talk_from_box`]).
    static BOX_TALK_OPENED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn talk_from_box_as(
    session: &mut NativeSession,
    slot: u8,
    t: (u8, u8),
    by_pad: bool,
) -> Option<Run> {
    let inside = |s: &NativeSession| inside_box_tile(s, t);
    // The seated hand turns the player to each sector until the probe lands;
    // the pad hand reads the probe as the lean left it.
    let reaches = |s: &mut NativeSession| {
        if by_pad {
            return s.host.world.field_interact_probe_slot() == Some(slot);
        }
        (0..8u8).any(|d| {
            s.host.world.face_player_sector(d);
            s.host.world.field_interact_probe_slot() == Some(slot)
        })
    };
    // A lean that left the box goes back into it: the pad hand steps back
    // toward where it stood; only a step that does not get there falls back
    // to the placement.
    let step_back = |s: &mut NativeSession, back: (i16, i16)| -> Option<String> {
        if by_pad {
            // A lean leaves the box by a few units, inside [`pad_lean`]'s
            // 16-unit dead zone, so the step back presses toward `back` on
            // every axis it is off by at all (`rayman`'s gate guards, a lean
            // of 6 units across the row edge).
            for _ in 0..12 {
                if inside(s) || !walking(s) {
                    break;
                }
                let (px, pz) = player_xz(s);
                let pad = pad_for_step(s, (back.0 - px).signum(), (back.1 - pz).signum());
                s.host_pad(pad);
                if let Ok(SceneTickEvent::SceneEntered { name }) = s.tick() {
                    s.host_pad(0);
                    return Some(name);
                }
            }
            s.host_pad(0);
            // A lean that began outside the box has no spot in it to go back
            // to: `jouinc` P1[9]'s second stand (14, 20) can be closed after a
            // fight, and the lean from its edge put the player back on that
            // edge, 4 units off, with the talk already played.
            if inside(s) || !in_box_tile(back, t) || shortcuts_refused() {
                return None;
            }
        }
        restore_player_xz(s, back);
        None
    };
    // A lean whose next step leaves the box backs off one step at the other
    // speed and leans again. The walk's step is 8 a frame and the run's 12
    // (R1 inverts Field Move, `0x801D0364`), so a back-off at the other speed
    // shifts where the lean lands by 4: `doman`'s intercom (P1[18]) answers a
    // facing only from z 10490..=10495 of the box row, and a lean from z 10448
    // steps 10488, 10496 past it.
    let mut found = reaches(session);
    let mut backoffs = 0;
    for _ in 0..40 {
        if found {
            break;
        }
        let &(nx, nz) = session.host.world.npcs.positions.get(&slot)?;
        let (px, pz) = player_xz(session);
        let back = player_xz(session);
        let (sx, sz) = lean_axes(nx - px, nz - pz);
        let pad = pad_for_step(session, sx, sz);
        // A step is held across a game frame ([`press_ticks`]): in the
        // retail-faithful mode a one-tick lean moved nobody, and `rayman`'s
        // gate guards (P1[44..47]) were never reached.
        for _ in 0..press_ticks(session) {
            session.host_pad(pad);
            if let Ok(SceneTickEvent::SceneEntered { name }) = session.tick() {
                return Some(Run::Entered(name));
            }
        }
        session.host_pad(0);
        if std::env::var_os("LEGAIA_DIAG_S5_BOXLEAN").is_some() {
            let w = &session.host.world;
            let slot_actor = w.player_actor_slot.unwrap_or(0) as usize;
            eprintln!(
                "        [lean] P1[{slot}] npc ({nx},{nz}) from {back:?} pad {pad:#06x} -> {:?} inside {} probe {:?} facing {:?}",
                player_xz(session),
                inside(session),
                w.field_interact_probe_slot(),
                w.actors.get(slot_actor).map(|a| a.move_state.render_26)
            );
        }
        if !inside(session) {
            if let Some(scene) = step_back(session, back) {
                return Some(Run::Entered(scene));
            }
            found = reaches(session);
            if found || backoffs >= 3 {
                break;
            }
            backoffs += 1;
            let away = pad_for_step(session, -sx, -sz);
            for _ in 0..press_ticks(session) {
                session.host_pad(away | PadButton::R1.mask());
                if let Ok(SceneTickEvent::SceneEntered { name }) = session.tick() {
                    return Some(Run::Entered(name));
                }
            }
            session.host_pad(0);
            if !inside(session) {
                if let Some(scene) = step_back(session, back) {
                    return Some(Run::Entered(scene));
                }
                break;
            }
        }
        found = reaches(session);
    }
    if !found {
        return None;
    }
    if !by_pad {
        shortcut("box_face");
        if shortcut_sites_on() {
            eprintln!(
                "      [placed] box talk in {} to P1[{slot}] from box tile {t:?} at {:?}",
                scene_name(session),
                player_xz(session)
            );
        }
    }
    // The talk probe sits behind the player tick's walk gate: a press while
    // the lean's release hold drains talks to no one ([`interact_at`] waits
    // the same way).
    if pad_hand() {
        pad_field_upkeep::wait_out_pad_hold(session);
    }
    BOX_TALK_OPENED.with(|o| o.set(false));
    match press_edge(session, PadButton::Cross.mask()) {
        Ok(Some(name)) => return Some(Run::Entered(name)),
        Ok(None) => {}
        Err(e) => return Some(Run::Error(e)),
    }
    for f in 0..DEEP_EXIT_TICKS {
        if session.host.world.mode == SceneMode::Battle {
            BOX_TALK_OPENED.with(|o| o.set(true));
            if let Some(r) = drain_battle(session) {
                return Some(r);
            }
            continue;
        }
        let w = &session.host.world;
        let open = w.dialog.inline.is_some()
            || w.dialogue_owns_input()
            || w.field_vm.submode_screen.is_open();
        if open {
            BOX_TALK_OPENED.with(|o| o.set(true));
        }
        if f >= 2 && !open {
            break;
        }
        let pad = script_pad(session, f);
        session.host_pad(pad);
        if let Ok(SceneTickEvent::SceneEntered { name }) = session.tick() {
            return Some(Run::Entered(name));
        }
    }
    Some(run_while_moving(session, DEEP_EXIT_TICKS))
}

/// The walls prop `anchor`'s touch clears (`4C 70`): `None` when it clears
/// none, else whether every one of them is clear already. `korb3`'s gates
/// each have a stone on either side, both clearing the same two tiles: the
/// far stone of a gate the near one has opened adds nothing but its flag,
/// and that flag arms the band on the near side, which walls the gate up in
/// front of a party walking through.
pub(super) fn prop_wall_clears(session: &NativeSession, anchor: (u8, u8)) -> Option<bool> {
    use legaia_scene_formats::field_disasm::{InsnInfo, LinearWalker, MenuCtrlKind};
    let w = &session.host.world;
    let p = w.props.bank.props.get(&anchor)?;
    let grid = &w.terrain.collision_grid;
    let mut paints = 0;
    let mut open = true;
    for i in LinearWalker::new(&p.record_body, p.parked_pc).flatten() {
        if i.extended.is_some() {
            continue;
        }
        if let InsnInfo::MenuCtrl {
            kind:
                MenuCtrlKind::Nibble7Tile {
                    sub: 0,
                    x0,
                    z0,
                    x1,
                    z1,
                    ..
                },
            ..
        } = i.info
        {
            paints += 1;
            // The painted rows carry the arm's `+1` (`0x801E1CB4`).
            for row in usize::from(z0) + 1..=usize::from(z1) + 1 {
                for col in usize::from(x0)..=usize::from(x1) {
                    if grid.get(col + row * 0x80).is_some_and(|b| b >> 4 != 0) {
                        open = false;
                    }
                }
            }
        }
    }
    (paints > 0).then_some(open)
}

/// The system flags some script of the scene lowers.
pub(super) fn lowered_flags(
    mf: &legaia_scene_formats::man_section::ManFile,
    man: &[u8],
) -> BTreeSet<u16> {
    use legaia_engine_field::man_field_scripts::FlagBank;
    (0..3)
        .flat_map(|part| walk_partition_gflag_sites(mf, man, part))
        .filter(|s| s.bank == FlagBank::System && s.kind == FlagKind::Clear && s.clean)
        .map(|s| s.flag)
        .collect()
}

/// The partition-2 records that raise a still-clear flag the next anchor carries
/// and that nothing in the scene lowers again.
fn story_setters(
    session: &NativeSession,
    mf: &legaia_scene_formats::man_section::ManFile,
    man: &[u8],
) -> BTreeSet<usize> {
    use legaia_engine_field::man_field_scripts::FlagBank;
    let w = &session.host.world;
    let lowered = lowered_flags(mf, man);
    walk_partition_gflag_sites(mf, man, 2)
        .iter()
        .filter(|s| {
            s.bank == FlagBank::System
                && s.kind == FlagKind::Set
                && s.clean
                && !s.text_alias
                && !s.debug_menu
                && !w.system_flag_test(s.flag)
                && next_anchor_has(s.flag)
                && !lowered.contains(&s.flag)
        })
        .map(|s| s.record)
        .collect()
}

/// Whether walk-on record `rec`, itself or through what it spawns, is one of the
/// scene's [`story_setters`].
pub(super) fn band_carries_story(
    session: &NativeSession,
    mf: &legaia_scene_formats::man_section::ManFile,
    man: &[u8],
    rec: usize,
) -> bool {
    let setters = story_setters(session, mf, man);
    let n0 = mf.partitions.first().map_or(0, Vec::len);
    let n1 = mf.partitions.get(1).map_or(0, Vec::len);
    setters.contains(&rec)
        || spawned_p2(mf, man, 2, rec, n0 + n1, 3)
            .iter()
            .any(|s| setters.contains(s))
}

/// Does walk-on record `rec` change nothing but how actors are drawn? Its every
/// op is `4C D6`, the draw's semi-transparency, on some actor, or the idle loop
/// a record ends on. `chitei2`'s P2[0], P2[1], P2[9] and P2[10] are such bands:
/// they see through the shaft's near walls on one side and not on the other.
/// Walked as beats they took the party across the fortress and back by the cars
/// two or three times a pass.
fn band_only_draws(
    mf: &legaia_scene_formats::man_section::ManFile,
    man: &[u8],
    rec: usize,
) -> bool {
    const DRAW_FLAGS: u8 = 0xD6;
    let Some((start, pc0, len)) =
        legaia_engine_field::man_field_scripts::partition_record_span(mf, man, 2, rec)
    else {
        return false;
    };
    let body = &man[start..start + len];
    let mut draws = 0;
    for i in legaia_scene_formats::field_disasm::LinearWalker::new(body, pc0) {
        let Ok(i) = i else { return false };
        let at = i.pc + usize::from(i.extended.is_some());
        match (body[i.pc] & 0x7F, body.get(at + 1)) {
            (0x4C, Some(&DRAW_FLAGS)) => draws += 1,
            (0x21 | 0x25 | 0x26, _) => {}
            _ => return false,
        }
    }
    draws > 0
}

/// A talk (`'t'`) or a walk-on (`'b'`) by its slot or record.
type WalkGoal = (char, u8);

/// By scene and goal: the stalls, and every flag that was up at one of them.
type FailedWalks = BTreeMap<(String, WalkGoal), (u32, BTreeSet<u16>)>;

thread_local! {
    /// Beats whose pad walk stalled this stretch: how often, and every flag that
    /// was up at one of the stalls.
    static FAILED_WALKS: std::cell::RefCell<FailedWalks> =
        const { std::cell::RefCell::new(BTreeMap::new()) };
}

/// Stalls after which a beat's walk waits for a flag none of them had seen.
const WALK_FAILS: u32 = 2;

/// Forget the failed walks: a new stretch, or another go at one.
pub(super) fn reset_failed_walks() {
    FAILED_WALKS.with(|f| f.borrow_mut().clear());
}

fn note_failed_walk(session: &NativeSession, goal: WalkGoal) {
    FAILED_WALKS.with(|f| {
        let mut f = f.borrow_mut();
        let e = f.entry((scene_name(session), goal)).or_default();
        e.0 += 1;
        e.1.extend(flags_of_world(session));
    });
}

/// Whether the continuous hand leaves `goal` alone: its walk has stalled twice
/// this stretch, and every flag up now was up at one of the stalls. A round of
/// the beats pass moves the room markers and little else, and each new pass
/// walked to the same wall again: `chitei2` P1[29] at (94, 32), past the car's
/// far end, took eight walks and the car rides between them, and the stretch to
/// `jette_fortress_late` ran out its 216000 frames on those before the pass
/// turned to the way round through `deroa`.
fn walk_given_up(session: &NativeSession, goal: WalkGoal) -> bool {
    continuous::PLAYS_ON.with(std::cell::Cell::get)
        && FAILED_WALKS.with(|f| {
            f.borrow()
                .get(&(scene_name(session), goal))
                .is_some_and(|(n, seen)| {
                    *n >= WALK_FAILS && flags_of_world(session).is_subset(seen)
                })
        })
}

/// Is walk-on record `rec` (with the records it spawns) a **closer**? It
/// raises no system flag, lowers one the next anchor carries, and walls
/// tiles up (`4C 71`). `korb3`'s collection bands P2[5..13] stand one step
/// past each gate: each clears its stone's flag (`0x43E`..) and walls the
/// gate up again behind the party, and P2[4] at the hall's door resets them
/// all. Walking one as a beat shut the gate a stone had just opened in front
/// of the party. A band that lowers a flag without walling anything is left
/// to the ordinary rules: `rikuroa`'s terrace hops are such bands.
pub(super) fn band_is_closer(
    mf: &legaia_scene_formats::man_section::ManFile,
    man: &[u8],
    rec: usize,
) -> bool {
    use legaia_engine_field::man_field_scripts::FlagBank;
    let n0 = mf.partitions.first().map_or(0, Vec::len);
    let n1 = mf.partitions.get(1).map_or(0, Vec::len);
    let mut recs = spawned_p2(mf, man, 2, rec, n0 + n1, 3);
    recs.insert(rec);
    let sites: Vec<_> = walk_partition_gflag_sites(mf, man, 2)
        .into_iter()
        .filter(|s| recs.contains(&s.record) && s.bank == FlagBank::System && s.clean)
        .collect();
    let walls = recs.iter().any(|&r| {
        legaia_engine_field::man_field_scripts::partition_record_span(mf, man, 2, r).is_some_and(
            |(start, pc0, len)| {
                legaia_scene_formats::field_disasm::LinearWalker::new(&man[start..start + len], pc0)
                    .flatten()
                    .any(|i| {
                        i.extended.is_none()
                            && matches!(
                                i.info,
                                legaia_scene_formats::field_disasm::InsnInfo::MenuCtrl {
                                    kind: legaia_scene_formats::field_disasm::MenuCtrlKind::Nibble7Tile {
                                        sub: 1,
                                        ..
                                    },
                                    ..
                                }
                            )
                    })
            },
        )
    });
    walls
        && !sites.iter().any(|s| s.kind == FlagKind::Set)
        && sites
            .iter()
            .any(|s| s.kind == FlagKind::Clear && next_anchor_has(s.flag))
}

/// Is walk-on record `rec` only a way across under the live flags? It arcs
/// the player (a ledge hop), every tile of its band is a link the planner
/// walks through ([`ledge_hops`]), and no system flag it or a record it
/// spawns raises is still clear, outside the ones it lowers again itself (a
/// hop's hold).
pub(super) fn band_is_bare_link(
    session: &NativeSession,
    mf: &legaia_scene_formats::man_section::ManFile,
    man: &[u8],
    rec: u8,
    band: &BTreeMap<u8, Vec<(u8, u8)>>,
) -> bool {
    let Some(tiles) = band.get(&rec).filter(|t| !t.is_empty()) else {
        return false;
    };
    let links = ledge_hops(session);
    if !tiles
        .iter()
        .all(|&(x, z)| links.contains_key(&(i32::from(x), i32::from(z))))
    {
        return false;
    }
    // Only a hop: a lift or a pad the lattice cannot step onto is still
    // walked as a beat, since the walk onto it is how the hand reaches the
    // far side (`station` P2[17], the lift from (119..120, 117) up to the
    // hall whose teleport leads to the ticket counter).
    let hops =
        legaia_engine_field::man_field_scripts::partition_record_span(mf, man, 2, usize::from(rec))
            .is_some_and(|(start, pc0, len)| {
                legaia_scene_formats::field_disasm::LinearWalker::new(&man[start..start + len], pc0)
            .flatten()
            .any(|i| {
                i.extended == Some(0xF8)
                    && matches!(
                        i.info,
                        legaia_scene_formats::field_disasm::InsnInfo::ActorCtrl {
                            kind: legaia_scene_formats::field_disasm::ActorCtrlKind::ArcJump { .. },
                            ..
                        }
                    )
            })
            });
    if !hops {
        return false;
    }
    band_raises_nothing_new(session, mf, man, rec)
}

/// Is walk-on record `rec` a clock pad under the live flags - every tile of
/// its band a pad whose landing forks on a flag the scene's own clock flips
/// ([`phased_pads`]) - that raises no system flag the world lacks? The
/// planner routes across such a pad and the follower times the step onto
/// it, so stepping on it as a beat only moves the party to the pad's other
/// end: `rugi`'s upper pads P2[40..=61], twenty-two of them, each a few
/// thousand frames of waiting on `0x462` and riding, walked one after the
/// other on every round of the tower's beats while the way to Rogue's band
/// P2[38] was still to be found.
pub(super) fn band_is_clock_link(
    session: &NativeSession,
    mf: &legaia_scene_formats::man_section::ManFile,
    man: &[u8],
    rec: u8,
    band: &BTreeMap<u8, Vec<(u8, u8)>>,
) -> bool {
    let Some(tiles) = band.get(&rec).filter(|t| !t.is_empty()) else {
        return false;
    };
    let pads = phased_pads(session);
    tiles
        .iter()
        .all(|&(x, z)| pads.contains_key(&(i32::from(x), i32::from(z))))
        && band_raises_nothing_new(session, mf, man, rec)
}

/// No system flag walk-on record `rec`, or a record it spawns, raises is
/// still clear, outside the ones it lowers again itself (a hop's hold).
fn band_raises_nothing_new(
    session: &NativeSession,
    mf: &legaia_scene_formats::man_section::ManFile,
    man: &[u8],
    rec: u8,
) -> bool {
    use legaia_engine_field::man_field_scripts::FlagBank;
    let n0 = mf.partitions.first().map_or(0, Vec::len);
    let n1 = mf.partitions.get(1).map_or(0, Vec::len);
    let mut recs = spawned_p2(mf, man, 2, usize::from(rec), n0 + n1, 3);
    recs.insert(usize::from(rec));
    let w = &session.host.world;
    let sites: Vec<_> = walk_partition_gflag_sites(mf, man, 2)
        .into_iter()
        .filter(|s| recs.contains(&s.record) && s.bank == FlagBank::System)
        .collect();
    let lowered: BTreeSet<u16> = sites
        .iter()
        .filter(|s| s.kind == FlagKind::Clear)
        .map(|s| s.flag)
        .collect();
    !sites.iter().any(|s| {
        s.kind == FlagKind::Set && !w.system_flag_test(s.flag) && !lowered.contains(&s.flag)
    })
}

/// Before a talk whose branch waits on a flag a party member raises by
/// standing in a box ([`talk_box_gate`]): inside a three-actor talk, walk a
/// member into the box and hand control on (Square) until a leader stands
/// who can reach the talk while the one left behind holds the flag up.
///
/// When the entry script names the member it tests on the box (`nilboa`'s
/// `CD 31`, member 1), that member walks in, and control moves on until the
/// flag is up and the talk is in the new leader's walk component. Each swap
/// ends in `P2[17]` (`FUN_801D27E0`), which re-dresses the boulder room by
/// the leader's ravine - Fire Ravine (`0x010`) seats the boulders at
/// (49, 65) / (51, 65), Wind Ravine (`0x011`) parks them at (127, 127),
/// Thunder Ravine (`0x012`) leaves them - so the talk's position is read
/// again after every swap. Without a named member, each member in turn is
/// left in the box until the flag stays up.
fn hold_talk_box(
    session: &mut NativeSession,
    mf: &legaia_scene_formats::man_section::ManFile,
    man: &[u8],
    slot: u8,
) {
    let Some((flag, tiles, holder)) = talk_box_gate(session, mf, man, slot) else {
        return;
    };
    if session.host.world.dialog.three_actor_talk.is_none() {
        return;
    }
    let trace = std::env::var_os("LEGAIA_FGL_TRACE").is_some();
    // The box's middle first: the entry script carves its edges back out
    // with half-tile `4C E4` tests (`nilboa` raises `0x4F2` only for a
    // member near the centre of (54, 63)).
    let mut tiles = tiles;
    let (cx, cz) = tiles.iter().fold((0i32, 0i32), |(x, z), t| {
        (x + i32::from(t.0), z + i32::from(t.1))
    });
    let n = tiles.len().max(1) as i32;
    tiles.sort_by_key(|t| (i32::from(t.0) * n - cx).abs() + (i32::from(t.1) * n - cz).abs());
    let settle = |session: &mut NativeSession| {
        for _ in 0..8 {
            if session.tick().is_err() {
                break;
            }
        }
    };
    let stand = |session: &mut NativeSession| -> bool {
        let avoid = pad_avoid(session, None);
        // The box is in the script's own tiles, `(x - 0x40) >> 7`: the walk
        // ends on the tile's middle.
        let stood = tiles.iter().any(|&t| {
            matches!(pad_walk(session, t, &avoid, 0), Ok(Walk::Arrived))
                && center_on_box_tile(session, (t.0 as u8, t.1 as u8)).is_none()
        });
        if stood {
            let _ = run_while_moving(session, 120);
            settle(session);
        }
        stood
    };
    if let Some(h) = holder {
        let members = usize::from(session.host.world.party.party_count.clamp(1, 3));
        // The named member takes control first.
        for _ in 0..members {
            if session.host.world.party.party_leader_slot == Some(h) {
                break;
            }
            if !swap_leader(session) {
                return;
            }
            settle(session);
        }
        if session.host.world.party.party_leader_slot != Some(h) {
            return;
        }
        let stood = stand(session);
        if trace {
            eprintln!(
                "    [box-hold] P1[{slot}] member {h} in the box at {:?}: 0x{flag:03X} up {}",
                player_xz(session),
                session.host.world.system_flag_test(flag)
            );
        }
        for _ in 1..members {
            if !swap_leader(session) {
                return;
            }
            settle(session);
            let up = session.host.world.system_flag_test(flag);
            let reach = talk_in_reach(session, slot);
            if trace {
                eprintln!(
                    "    [box-hold] P1[{slot}] member {h} stood {stood}, 0x{flag:03X} up {up}, leader {:?} reaches the talk {reach}, talk at {:?}",
                    session.host.world.party.party_leader_slot,
                    session.host.world.npcs.positions.get(&slot),
                );
            }
            if up && reach {
                return;
            }
        }
        return;
    }
    for _ in 0..3 {
        let stood = stand(session);
        if !swap_leader(session) {
            return;
        }
        settle(session);
        let up = session.host.world.system_flag_test(flag);
        if trace {
            eprintln!(
                "    [box-hold] P1[{slot}] stood {stood}, 0x{flag:03X} up {up}, talk at {:?}, leader at {:?}",
                session.host.world.npcs.positions.get(&slot),
                player_xz(session)
            );
        }
        if up {
            return;
        }
    }
}

/// Can the leader walk to within a tile of talk `slot`'s actor? A parked
/// actor (`(127, 127)`) or one in another walk component is out of reach.
fn talk_in_reach(session: &NativeSession, slot: u8) -> bool {
    let Some(&(nx, nz)) = session.host.world.npcs.positions.get(&slot) else {
        return false;
    };
    let npc = dispatch_tile(nx, nz);
    if npc.0 >= 127 && npc.1 >= 127 {
        return false;
    }
    let (px, pz) = player_xz(session);
    let avoid = pad_avoid(session, None);
    let goal = (npc.0 as i16, npc.1 as i16);
    plan_path(session, cell_of(px, pz), goal, &avoid)
        .and_then(|p| p.last().copied())
        .is_some_and(|c| {
            let (x, z) = cell_center(c);
            let t = dispatch_tile(x, z);
            (t.0 - npc.0).abs() <= 1 && (t.1 - npc.1).abs() <= 1
        })
}
