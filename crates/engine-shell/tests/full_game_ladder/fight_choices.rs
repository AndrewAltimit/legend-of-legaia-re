//! What the fighter picks on its turn: the item, MP item, fury or power
//! item, spell or arts string worth using, and the Miracle Art reads behind
//! them.

use super::*;

pub(super) fn party_hp_key(w: &legaia_engine_core::world::World) -> u32 {
    let n = w.party.party_count.clamp(1, 3) as usize;
    (0..n).map(|i| u32::from(w.actors[i].battle.hp)).sum()
}

/// What one heal item restores on `slot`, given the HP it would have.
pub(super) fn item_restore(
    w: &legaia_engine_core::world::World,
    id: u8,
    slot: usize,
    hp: u32,
) -> Option<u32> {
    use legaia_engine_menus::items::ItemEffect;
    // A story item the stretch's errand still owes is not a heal.
    if errand_item(w, id) {
        return None;
    }
    let max = u32::from(w.actors[slot].battle.max_hp);
    let e = w.tables.item_catalog.get(id)?;
    Some(match e.effect {
        ItemEffect::Revive { factor } if hp == 0 => (max * u32::from(factor) / 256).max(1),
        ItemEffect::HealAll if hp > 0 => max - hp.min(max),
        ItemEffect::Heal { amount } if hp > 0 => u32::from(amount).min(max - hp.min(max)),
        _ => return None,
    })
}

/// Each member's HP once the items and party heal spells the round's earlier
/// members already committed have landed - so two members never spend their
/// turns on the same wound. A party heal spell is counted at three eighths of
/// each standing member's maximum HP, short of what Orb (~700 on a 1900-HP
/// member) and Spoon (~1150) restore.
pub(super) fn projected_hp(w: &legaia_engine_core::world::World) -> Vec<u32> {
    use legaia_engine_battle_loop::round_flow::PendingPartyAction;
    let n = w.party.party_count.clamp(1, 3) as usize;
    let mut hp: Vec<u32> = (0..n).map(|i| u32::from(w.actors[i].battle.hp)).collect();
    for (actor, p) in w.battle.round_flow.pending.iter().enumerate().take(n) {
        if is_party_heal_spell(w, p) {
            for (i, h) in hp.iter_mut().enumerate() {
                let max = u32::from(w.actors[i].battle.max_hp);
                if *h > 0 {
                    *h = (*h + max * 3 / 8).min(max);
                }
            }
            continue;
        }
        let Some(PendingPartyAction::Item { item_id, .. }) = p else {
            continue;
        };
        let targets: Vec<usize> = if w.tables.item_catalog.is_all_party(*item_id) {
            (0..n).collect()
        } else {
            ITEM_TARGET
                .with(|t| t.borrow()[actor])
                .map(usize::from)
                .filter(|&t| t < n)
                .into_iter()
                .collect()
        };
        for t in targets {
            if let Some(r) = item_restore(w, *item_id, t, hp[t]) {
                hp[t] += r;
            }
        }
    }
    hp
}

/// The heal worth using now among `ids`, and the ally it is for: a revive
/// for a member who is down, else a party heal when two or more are in
/// danger, else the smallest single heal that lifts the worst-off member out
/// of danger (the largest when none does). "In danger" is under
/// [`HEAL_BELOW_PCT`] of max HP, or unable to take another hit the size of
/// the biggest one seen this battle; heals the round's earlier members
/// committed count as landed ([`projected_hp`]).
pub(super) fn wanted_item(
    w: &legaia_engine_core::world::World,
    ids: impl Iterator<Item = u8>,
) -> Option<(u8, u8)> {
    let n = w.party.party_count.clamp(1, 3) as usize;
    let mut hp = projected_hp(w);
    // The backup heal. Turn order is drawn per round, so the member who
    // committed this round's heal may act after the foe. Against a
    // party-wide hitter that is the wipe: a member the next hit kills dies
    // before the heal lands (`jagaroom`'s Van Saryu, two Earthquakes of ~600
    // on consecutive rounds through a 1104-HP Vahn, the round's heal still
    // queued behind it). So while some member stands within one such hit of
    // death, one committed heal is not counted as landed and a second member
    // commits one too - whichever acts ahead of the foe saves the party, and
    // the other tops it up after the hit. A third member never does.
    let aoe = AOE_HIT.with(std::cell::Cell::get);
    let committed = w
        .battle
        .round_flow
        .pending
        .iter()
        .take(n)
        .filter(|p| {
            matches!(
                p,
                Some(legaia_engine_battle_loop::round_flow::PendingPartyAction::Item { .. })
            )
        })
        .count();
    let raw: Vec<u32> = (0..n).map(|i| u32::from(w.actors[i].battle.hp)).collect();
    // The backup never repeats the committed item when the bag holds only a
    // few: a second Healing Fruit behind the first spends one of two on what
    // the first already does whenever its owner acts ahead of the foe, and
    // the next Earthquake then finds the bag without one. An item the bag
    // holds by the dozen (a Healing Flower) is a fair backup. Nor does it
    // aim a second single heal or revive at the member the first one is for:
    // the backup is for someone else the hit would drop (Xain's single-target
    // swings drew two Flowers onto one member round after round, and the
    // fight ran out the pad budget on heals).
    let mut spent: Vec<u8> = Vec::new();
    let mut covered: Vec<usize> = Vec::new();
    if committed == 1 && aoe > 0 && raw.iter().any(|&h| h > 0 && h <= aoe + aoe / 8) {
        for (actor, p) in w.battle.round_flow.pending.iter().enumerate().take(n) {
            let Some(legaia_engine_battle_loop::round_flow::PendingPartyAction::Item {
                item_id,
                ..
            }) = p
            else {
                continue;
            };
            if w.party.inventory.get(item_id).copied().unwrap_or(0) < 10 {
                spent.push(*item_id);
            }
            if !w.tables.item_catalog.is_all_party(*item_id)
                && let Some(t) = ITEM_TARGET.with(|t| t.borrow()[actor])
            {
                covered.push(usize::from(t));
            }
        }
        hp = raw;
    }
    let threat = BIGGEST_HIT.with(std::cell::Cell::get);
    // The HP a member needs to hold to be out of danger.
    // A solo duel's member tops up below three fifths: its foe can act twice
    // across a round boundary, and two full rounds of Che's swings are most of
    // Gala's HP.
    let duel = solo_duel(w);
    let limit = |i: usize| {
        let max = u32::from(w.actors[i].battle.max_hp);
        let pct = max * heal_below_pct(w) / 100;
        // A party-wide hit's per-member share swings by a tenth or more
        // between casts (Van Saryu's Earthquake: 550, then 609 on a 690-HP
        // Gala), so the margin over it is a quarter.
        // A single hit bigger than the member's whole HP is one no heal
        // outlasts: holding the member near full against it only spends
        // every turn on items (Songi's 3..6-strike combo drops a full
        // 1956-HP Gala, and the hand healed round after round instead of
        // attacking).
        let single = threat + threat / 8;
        let single = if threat >= max { 0 } else { single };
        let hit = single.max(aoe + aoe / 4).min(max * 95 / 100);
        if duel {
            return pct.max(hit).max(max * 3 / 5);
        }
        pct.max(hit)
    };
    // A member a committed revive brings back is still down while the
    // window is open, and the target cursor refuses a heal on it (the
    // confirm bounces): it is not a heal target until it stands.
    let danger = |i: usize| {
        hp[i] > 0
            && w.actors[i].battle.hp > 0
            && !stoned(w, i)
            && hp[i] < limit(i)
            && !covered.contains(&i)
    };
    let dead: Vec<usize> = (0..n)
        .filter(|&i| hp[i] == 0 && !covered.contains(&i))
        .collect();
    let hurt: Vec<usize> = (0..n).filter(|&i| danger(i)).collect();
    if dead.is_empty() && hurt.is_empty() {
        return None;
    }
    let ids: Vec<u8> = ids
        .filter(|&id| {
            !spent.contains(&id)
                && w.tables
                    .item_catalog
                    .get(id)
                    .is_some_and(|e| e.usable_in_battle)
        })
        .collect();
    if let Some(&d) = dead.first() {
        let revive = ids
            .iter()
            .filter_map(|&id| Some((item_restore(w, id, d, 0)?, id)))
            .max();
        if let Some((_, id)) = revive {
            return Some((id, d as u8));
        }
    }
    if hurt.is_empty() {
        return None;
    }
    if hurt.len() >= 2 {
        let party = ids
            .iter()
            .filter(|&&id| w.tables.item_catalog.is_all_party(id))
            .filter_map(|&id| {
                let total: u32 = hurt
                    .iter()
                    .filter_map(|&i| item_restore(w, id, i, hp[i]))
                    .sum();
                (total > 0).then_some((total, id))
            })
            .max();
        // A party item only when it restores more than the best single
        // heal would on the worst-off member: three Healing Blooms' 200
        // apiece lose to one Healing Flower's 800, and spending the turn on
        // the smaller sum is how a party-wide hitter out-damages the heals.
        let worst = *hurt
            .iter()
            .min_by_key(|&&i| hp[i] * 1000 / u32::from(w.actors[i].battle.max_hp).max(1))?;
        let best_single = ids
            .iter()
            .filter(|&&id| !w.tables.item_catalog.is_all_party(id))
            .filter_map(|&id| item_restore(w, id, worst, hp[worst]))
            .max()
            .unwrap_or(0);
        if let Some((total, id)) = party
            && total > best_single
        {
            return Some((id, hurt[0] as u8));
        }
    }
    let worst = *hurt
        .iter()
        .min_by_key(|&&i| hp[i] * 1000 / u32::from(w.actors[i].battle.max_hp).max(1))?;
    // For a lone member a party heal is a heal like any other: Gala's
    // Che Delilas duel (`nilboa`, one member present) found five Healing
    // Fruit in the bag and held the Spirit stance until it fell, because
    // the Fruit's all-party flag kept it off this list.
    let singles: Vec<(u32, u8)> = ids
        .iter()
        .filter(|&&id| n == 1 || !w.tables.item_catalog.is_all_party(id))
        .filter_map(|&id| Some((item_restore(w, id, worst, hp[worst])?, id)))
        .filter(|&(r, _)| r > 0)
        .collect();
    // A lone member has nobody to swing while it heals, so a heal the foe's
    // next round undoes buys no turn: a Healing Leaf's 200 a round into Che
    // Delilas's 300..700 kept Gala alive and never attacking until the battle
    // cap. In a duel the heal must leave the member clear of the line after
    // another round the size of the foe's worst (capped at full HP), and
    // when none does it is the largest.
    let need = if duel {
        (limit(worst) + threat).min(u32::from(w.actors[worst].battle.max_hp))
    } else {
        limit(worst)
    };
    let enough = singles
        .iter()
        .filter(|&&(r, _)| hp[worst] + r >= need)
        .min();
    enough
        .or_else(|| singles.iter().max())
        .map(|&(_, id)| (id, worst as u8))
}

/// The cure worth a turn, and who for: in a fight that forbids running, a member
/// out of the fight under Stone (`+0x16E & 4`) gets Medicine, whose class-3 arm
/// stores the whole status word (`FUN_800402F4`, `0x80040E64..`). Stone lasts the
/// battle, its member deals nothing, and the `0x5A` wipe scan counts it as down, so
/// Zora's Glare wipes a party with HP to spare (Vahn fell beside two statues holding
/// 1939 and 2035 HP, seven Medicine in the bag and 5933 of 22422 left). The member
/// comes back with the HP it was Stoned at, which beats any revive; so the cure is
/// ahead of the heal arm, unless a standing member's HP, with the round's committed
/// heals landed, sits within one party-wide hit: the heal comes first there, or the
/// giver is the next one down. Cures the round's earlier members committed count as
/// landed.
///
/// A member every limb of which Rot has taken ([`attack_refused`]) gets the same
/// cure in any fight: Rot lasts until cured (no status timer), the ring refuses all
/// three attack arms, and the stance is all the member has left. `jouinc`'s F18
/// (monster 152) rots all three members this way, and a hand that only stood in the
/// stance with five Medicine in the bag ran out the battle cap.
///
/// A member down at 0 HP is passed over even when its word still shows every
/// limb rotted: the target window refuses a cure on it, and a hand that kept
/// pressing Cross there held `concnow`'s F6 (monsters 121 and 130) to the cap.
pub(super) fn wanted_cure_item(
    w: &legaia_engine_core::world::World,
    ids: impl Iterator<Item = u8>,
) -> Option<(u8, u8)> {
    use legaia_engine_battle_loop::round_flow::PendingPartyAction;
    use legaia_engine_menus::items::ItemEffect;
    let n = w.party.party_count.clamp(1, 3) as usize;
    let out_of_it = |i: usize| (w.battle.no_escape && stoned(w, i)) || attack_refused(w, i as u8);
    let cures = |id: u8| {
        w.tables
            .item_catalog
            .get(id)
            .is_some_and(|e| e.usable_in_battle && matches!(e.effect, ItemEffect::CureAll))
    };
    let coming: Vec<usize> = w
        .battle
        .round_flow
        .pending
        .iter()
        .enumerate()
        .take(n)
        .filter(
            |(_, p)| matches!(p, Some(PendingPartyAction::Item { item_id, .. }) if cures(*item_id)),
        )
        .filter_map(|(actor, _)| ITEM_TARGET.with(|t| t.borrow()[actor]).map(usize::from))
        .collect();
    // A fallen member keeps its status word, Rot included, and the item
    // window refuses a cure on it: the cure is for a member still standing.
    let standing = |i: usize| w.actors.get(i).is_some_and(|a| a.battle.hp > 0);
    let target = (0..n).find(|&i| standing(i) && out_of_it(i) && !coming.contains(&i))?;
    let aoe = AOE_HIT.with(std::cell::Cell::get);
    let hp = projected_hp(w);
    if (0..n).any(|i| !out_of_it(i) && hp[i] > 0 && hp[i] <= aoe + aoe / 8) {
        return None;
    }
    let mut ids = ids;
    ids.find(|&id| cures(id)).map(|id| (id, target as u8))
}

/// The MP the member's strongest damaging spell costs, if it knows one.
pub(super) fn best_spell_cost(w: &legaia_engine_core::world::World, actor: u8) -> Option<u32> {
    use legaia_engine_battle::spells::SpellEffect;
    let m = w
        .party
        .roster
        .members
        .get(w.party_roster_slot(usize::from(actor)))?;
    let list = m.spell_list();
    list.ids[..(list.count as usize).min(list.ids.len())]
        .iter()
        .filter_map(|&id| {
            let d = w.tables.spell_catalog.get(id)?;
            match d.effect {
                SpellEffect::Damage { base_power, .. } => Some((base_power, u32::from(d.mp_cost))),
                _ => None,
            }
        })
        .max()
        .map(|(_, cost)| cost)
}

/// The MP restorative worth drinking now, and who for: in a fight that
/// forbids running, a member who can no longer afford its strongest damage
/// spell drinks the largest MP item the bag offers. Against a boss whose
/// HP dwarfs the party's swings (Songi, 48000), a drink and a Gilium every
/// other turn outdamage two Arts strings.
pub(super) fn wanted_mp_item(
    w: &legaia_engine_core::world::World,
    ids: impl Iterator<Item = u8>,
    actor: u8,
) -> Option<(u8, u8)> {
    use legaia_engine_menus::items::ItemEffect;
    if !w.battle.no_escape {
        return None;
    }
    // A duellist with no restorative left and too little MP for its heal
    // spell ([`spell_heal`]) drinks the largest MP item: a Magic Fruit
    // is four Spoons.
    if solo_duel(w) {
        let a = &w.actors.get(usize::from(actor))?.battle;
        if bag_can_heal(w)
            || a.hp == 0
            || u32::from(a.hp) * 5 >= u32::from(a.max_hp) * 3
            || spell_heal(w, actor).is_some()
            || !knows_heal_spell(w, actor)
        {
            return None;
        }
        return ids
            .filter_map(|id| {
                let e = w.tables.item_catalog.get(id)?;
                match e.effect {
                    ItemEffect::HealMp { amount } if e.usable_in_battle => Some((amount, id)),
                    _ => None,
                }
            })
            .max()
            .map(|(_, id)| (id, actor));
    }
    // Only against a foe of twenty times the party's largest HP or more
    // (Songi, 48000 to ~1950): in a shorter fight the drinks cost turns the
    // Arts and heals win it with (Van Saryu at 11x lost two seeds in ten). A
    // race drinks too, while a cast is still to come and worth more than the
    // swings the drink and the cast give up: Aluru's 1600 against about 500.
    let n = w.party.party_count.clamp(1, 3) as usize;
    let ours = (0..n)
        .map(|i| u32::from(w.actors[i].battle.max_hp))
        .max()
        .unwrap_or(1)
        .max(1);
    // A race's drinks are its planner's ([`race_choice`]).
    let wanted = !racing_a_finisher(w)
        && (n..w.actors.len()).any(|i| {
            let a = &w.actors[i].battle;
            a.hp > 0 && u32::from(a.max_hp) >= ours * 20
        });
    if !wanted {
        return None;
    }
    let cost = best_spell_cost(w, actor)?;
    let mp = u32::from(w.actors.get(usize::from(actor))?.battle.mp);
    if mp >= cost {
        return None;
    }
    let drinks = ids.filter_map(|id| {
        let e = w.tables.item_catalog.get(id)?;
        match e.effect {
            ItemEffect::HealMp { amount } if e.usable_in_battle => Some((amount, id)),
            _ => None,
        }
    });
    // The smallest drink that pays for the spell, else the largest.
    drinks
        .filter(|&(a, _)| mp + u32::from(a) >= cost)
        .min()
        .map(|(_, id)| (id, actor))
}

/// The Point Card's id, and the aim that takes wherever the cursor opens.
pub(super) const POINT_CARD_ID: u8 = 0xFE;
pub(super) const ANY_TARGET: u8 = u8::MAX;

/// The Point Card, when its strike beats what `actor` deals with the turn: in a
/// fight that forbids running, `min(bank, 9999)` off the shop-points bank as
/// battle damage (arm 14, `0x8004209C`; `item-effect-table.md`), and the card
/// goes back in the bag. A run that has shopped holds a third of Koru's HP in it.
pub(super) fn wanted_point_card(
    w: &legaia_engine_core::world::World,
    mut ids: impl Iterator<Item = u8>,
    actor: u8,
) -> Option<(u8, u8)> {
    const STRIKE_CAP: u32 = 9999;
    if !w.battle.no_escape || delilas_duel(w) || !ids.any(|id| id == POINT_CARD_ID) {
        return None;
    }
    let strike = (w.minigames.point_card.max(0) as u32).min(STRIKE_CAP);
    let spell = race_spell(w, actor, false).unwrap_or(0);
    let measured = DEALT.with(|d| d.borrow().get(&(actor, ART_KIND)).copied().unwrap_or(0));
    let swings = race_presses(w, actor) * race_press(w, actor);
    (strike > spell.max(measured).max(swings)).then_some((POINT_CARD_ID, ANY_TARGET))
}

/// The Fury Boosts the hand keeps for Koru's race: one for each of the two
/// typists, and the one the solo duels in front of it can cost over the one
/// `nivora`'s road gives back.
const RACE_FURIES: u32 = 3;

/// Whether the bag's Fury Boosts are Koru's: outside a solo duel, on a stretch
/// of the continuous run before the race, with [`RACE_FURIES`] or fewer left.
/// No counter sells one and the road there gives four. A dealt run (stream 4)
/// drank one at Zeto and two at Dohati, met Koru with none and lost
/// twelve times, since a reload brings none back.
fn fury_kept_for_race(w: &legaia_engine_core::world::World) -> bool {
    use legaia_engine_menus::items::ItemEffect;
    const ROAD: [&str; 9] = [
        "zeto_dungeon_late",
        "sky_gardens",
        "fire_path",
        "mt_letona",
        "ratayu",
        "dohati_castle",
        "sol_tower",
        "sol_tower_b2",
        "usha_research",
    ];
    let ahead = continuous::STRETCH_TO.with(|s| ROAD.contains(&s.borrow().as_str()));
    ahead
        && !solo_duel(w)
        && w.party
            .inventory
            .iter()
            .filter(|&(id, _)| {
                w.tables
                    .item_catalog
                    .get(*id)
                    .is_some_and(|e| matches!(e.effect, ItemEffect::ActionGauge))
            })
            .map(|(_, &n)| u32::from(n))
            .sum::<u32>()
            <= RACE_FURIES
}

/// The Fury Boost worth using now, and on whom (the acting member itself):
/// in a fight that forbids running against a foe of ten times the party's
/// largest HP or more, a member whose Miracle Art string costs more than its
/// command pool, but not more than the pool the boost buys. The item raises
/// the actor's `+0x1F9` charge byte, and every round boundary after it
/// restores the pool `+0x154` to `base * 7 / 5 + 8` (cap `0x120`) instead of
/// the base (`FUN_801D88CC` loop A, `World::apply_fury_boost_item`), so one
/// turn spent buys a Miracle Art every round after. Koru's timed fight
/// (`0xB6`: 20000 HP, the all-party finisher on round counter `4`) is lost on
/// spells and short Arts strings alone.
///
/// On the road to Koru the bag keeps [`RACE_FURIES`] of them back
/// ([`fury_kept_for_race`]).
pub(super) fn wanted_fury_item(
    w: &legaia_engine_core::world::World,
    ids: impl Iterator<Item = u8>,
    actor: u8,
) -> Option<(u8, u8)> {
    use legaia_engine_menus::items::ItemEffect;
    if !w.battle.no_escape {
        return None;
    }
    let n = w.party.party_count.clamp(1, 3) as usize;
    let i = usize::from(actor);
    if i >= n || w.battle.fury_boost.get(i).copied().flatten().is_some() {
        return None;
    }
    let ours = (0..n)
        .map(|k| u32::from(w.actors[k].battle.max_hp))
        .max()
        .unwrap_or(1)
        .max(1);
    // A solo duel ([`solo_duel`]) is such a fight too: its member's Arts are
    // all the damage the fight gets. So is a race against a timed finisher
    // ([`racing_a_finisher`]) whatever the party's HP: Koru's 20000 is ten
    // times a 1891-HP Gala but not a 2080-HP one, and a Gala in a Life Ring
    // left Vahn and Noa typing short strings into a race they lost six
    // times at about a third of its HP.
    if !solo_duel(w)
        && !racing_a_finisher(w)
        && !(n..w.actors.len()).any(|k| {
            let a = &w.actors[k].battle;
            a.hp > 0 && u32::from(a.max_hp) >= ours * 10
        })
    {
        return None;
    }
    if !miracle_armed(w, actor) || fury_kept_for_race(w) {
        return None;
    }
    // A race's boosts are its planner's ([`race_choice`]): a boost pays at
    // whichever turn the rounds it leaves repay it.
    if racing_a_finisher(w) {
        return None;
    }
    let roster = w.party_roster_slot(i);
    let character = legaia_engine_battle::battle_arts::character_for_slot(roster as u8);
    let miracle = legaia_art::MIRACLE_ARTS
        .iter()
        .find(|m| m.character == character)?;
    // Every direction costs the same outside the weapon arm (`+0x74`), and the
    // Miracle string is typed with whatever the arm costs: price it at the
    // dearest press, as the entry will.
    let press = w
        .battle
        .swing_costs
        .get(roster)
        .copied()
        .unwrap_or([legaia_engine_battle::arts_command_input::FAVORED_COST; 4])
        .into_iter()
        .max()
        .unwrap_or(u16::MAX);
    let cost = u32::from(press) * miracle.commands.len() as u32;
    let base = u32::from(w.actors[i].battle.agl_base);
    let boosted = (base * 7 / 5 + 8).min(0x120);
    if cost <= base || cost > boosted {
        return None;
    }
    let mut ids = ids;
    ids.find(|&id| {
        w.tables
            .item_catalog
            .get(id)
            .is_some_and(|e| e.usable_in_battle && matches!(e.effect, ItemEffect::ActionGauge))
    })
    .map(|id| (id, actor))
}

/// The attack Elixir worth handing out now, and to whom: in the same fights
/// as [`wanted_fury_item`], a member that will not type a Miracle Art itself
/// gives one to a member that does (Fury-boosted or already paid for) and
/// carries no Attack buff yet. The class-7 Elixir ramps the target's attack
/// scalar `x6/5` for the rest of the battle, and a Miracle Art is one strike
/// against Koru's defence, so the ramp buys more than the summon the giver
/// gives up.
pub(super) fn wanted_power_item(
    w: &legaia_engine_core::world::World,
    ids: impl Iterator<Item = u8>,
    actor: u8,
) -> Option<(u8, u8)> {
    use legaia_engine_battle::spells::BuffStat;
    use legaia_game_tables::item_effect::{StatItemEffect, StatTarget};
    if !w.battle.no_escape {
        return None;
    }
    let n = w.party.party_count.clamp(1, 3) as usize;
    let table = w.tables.item_effects.as_ref()?;
    let attack_elixir = |ids: &mut dyn Iterator<Item = u8>| {
        ids.filter(|&id| {
            w.tables
                .item_catalog
                .get(id)
                .is_some_and(|e| e.usable_in_battle)
                && matches!(table.stat_effect(id),
                    Some(StatItemEffect::BuffOneBattle(stats)) if stats.contains(&StatTarget::Attack))
        })
        // The single-stat Elixir before the four-stat one.
        .min_by_key(|&id| match table.stat_effect(id) {
            Some(StatItemEffect::BuffOneBattle(stats)) => stats.len(),
            _ => usize::MAX,
        })
    };
    // A solo duel's member drinks one itself, once, before its first Arts
    // round: nobody else swings, and the ramp lasts the whole fight. Gala's
    // Che Delilas duel (`nilboa`) is about thirty Arts rounds against a
    // 12000-HP foe out of one bag that has to last two more duels.
    if solo_duel(w) {
        if usize::from(actor) >= n {
            return None;
        }
        let has = |stat: BuffStat| {
            w.battle
                .buffs
                .iter()
                .any(|b| b.slot == actor && b.stat == stat)
        };
        let ids: Vec<u8> = ids.collect();
        // The ramps it wants, each once: defence first (the duel's foe swings
        // every round and its specials land on the member whatever it does,
        // so a defence ramp for the whole fight is every heal it would
        // otherwise drink - Gala met Che Delilas at level 30 with four Shield
        // Elixirs in the bag and took 370..740 a round unguarded), then
        // attack, then speed (a member that acts ahead of the foe lands its
        // heal before the swing that would have dropped it: Gala left Che's
        // special at 314 and fell to the next round's first blow, her Flower
        // still queued behind it).
        let missing: Vec<StatTarget> = [
            (StatTarget::Defense, BuffStat::Defense),
            (StatTarget::Attack, BuffStat::Attack),
            (StatTarget::Speed, BuffStat::Speed),
        ]
        .into_iter()
        .filter(|&(t, b)| !has(b) && !(t == StatTarget::Defense && delilas_duel(w)))
        .map(|(t, _)| t)
        .collect();
        // Every turn spent drinking is a round of the foe's swings with no
        // Arts in it, so the Elixir that covers the most of what is missing
        // goes first: one Wonder Elixir (all four stats) is the three
        // single-stat Elixirs' ramps for one turn instead of three. Among
        // equals, the one that covers the earliest missing stat, then the
        // one with the fewest stats (the single-stat Elixir is the cheaper).
        return ids
            .iter()
            .copied()
            .filter(|&id| {
                w.tables
                    .item_catalog
                    .get(id)
                    .is_some_and(|e| e.usable_in_battle)
            })
            .filter_map(|id| match table.stat_effect(id) {
                Some(StatItemEffect::BuffOneBattle(stats)) => {
                    let covered = missing.iter().filter(|t| stats.contains(t)).count();
                    let first = missing.iter().position(|t| stats.contains(t))?;
                    Some(((std::cmp::Reverse(covered), first, stats.len()), id))
                }
                _ => None,
            })
            .min()
            .map(|(_, id)| (id, actor));
    }
    if usize::from(actor) >= n || miracle_ready(w, actor) || miracle_armed_fury(w, actor) {
        return None;
    }
    let ours = (0..n)
        .map(|k| u32::from(w.actors[k].battle.max_hp))
        .max()
        .unwrap_or(1)
        .max(1);
    // A race's ramps are its planner's ([`race_choice`]).
    if racing_a_finisher(w)
        || !(n..w.actors.len()).any(|k| {
            let a = &w.actors[k].battle;
            a.hp > 0 && u32::from(a.max_hp) >= ours * 10
        })
    {
        return None;
    }
    let target = (0..n as u8).find(|&m| {
        m != actor
            && w.actors[usize::from(m)].battle.hp > 0
            && (w
                .battle
                .fury_boost
                .get(usize::from(m))
                .copied()
                .flatten()
                .is_some()
                || miracle_ready(w, m)
                || fury_pending(w, m))
            && !w
                .battle
                .buffs
                .iter()
                .any(|b| b.slot == m && b.stat == BuffStat::Attack)
    })?;
    let mut ids = ids;
    attack_elixir(&mut ids).map(|id| (id, target))
}

/// Whether member `m` has committed a Fury Boost this round: a Miracle typist
/// from the next, so the ramp handed out now reaches its first Miracle.
fn fury_pending(w: &legaia_engine_core::world::World, m: u8) -> bool {
    use legaia_engine_battle_loop::round_flow::PendingPartyAction;
    use legaia_engine_menus::items::ItemEffect;
    matches!(
        w.battle.round_flow.pending.get(usize::from(m)),
        Some(Some(PendingPartyAction::Item { item_id, .. }))
            if w.tables.item_catalog.get(*item_id)
                .is_some_and(|e| matches!(e.effect, ItemEffect::ActionGauge))
    )
}

/// Whether `actor` is (or is about to be) a Miracle typist through a Fury
/// Boost: boosted already, or [`wanted_fury_item`] would buy one.
pub(super) fn miracle_armed_fury(w: &legaia_engine_core::world::World, actor: u8) -> bool {
    w.battle
        .fury_boost
        .get(usize::from(actor))
        .copied()
        .flatten()
        .is_some()
        && miracle_armed(w, actor)
        || wanted_fury_item(
            w,
            w.party
                .inventory
                .iter()
                .filter(|(_, c)| **c > 0)
                .map(|(id, _)| *id),
            actor,
        )
        .is_some()
}

/// Whether `actor` can type its Miracle Art this turn: the marker is armed
/// and the live command pool (`+0x154`, what the entry seeds from) pays for
/// the whole string at the dearest press.
pub(super) fn miracle_ready(w: &legaia_engine_core::world::World, actor: u8) -> bool {
    let i = usize::from(actor);
    if i >= w.party.party_count.clamp(1, 3) as usize || !miracle_armed(w, actor) {
        return false;
    }
    let roster = w.party_roster_slot(i);
    let character = legaia_engine_battle::battle_arts::character_for_slot(roster as u8);
    let Some(miracle) = legaia_art::MIRACLE_ARTS
        .iter()
        .find(|m| m.character == character)
    else {
        return false;
    };
    let press = w
        .battle
        .swing_costs
        .get(roster)
        .copied()
        .unwrap_or([legaia_engine_battle::arts_command_input::FAVORED_COST; 4])
        .into_iter()
        .max()
        .unwrap_or(u16::MAX);
    u32::from(press) * miracle.commands.len() as u32 <= u32::from(w.actors[i].battle.agl)
}

/// Whether the boss holds more HP than rounds of plain strings would take off it
/// before its party-wide hits finish the party: every Miracle counts.
fn long_boss(w: &legaia_engine_core::world::World) -> bool {
    const LONG_BOSS_HP: u32 = 15_000;
    let n = w.party.party_count.clamp(1, 3) as usize;
    boss_monster_id(w).is_some()
        && w.actors[n..]
            .iter()
            .any(|a| u32::from(a.battle.max_hp) >= LONG_BOSS_HP && a.battle.hp > 0)
}

/// The Spirit `actor`'s Miracle Art asks of the gauge: ordinal 0 of the bank at
/// its command count (99, halved by AP Used Down before the multiply).
pub(super) fn miracle_spirit_price(w: &legaia_engine_core::world::World, actor: u8) -> u16 {
    let roster = w.party_roster_slot(usize::from(actor));
    let character = legaia_engine_battle::battle_arts::character_for_slot(roster as u8);
    let len = legaia_art::MIRACLE_ARTS
        .iter()
        .find(|m| m.character == character)
        .map_or(0, |m| m.commands.len());
    legaia_engine_battle::ap_gauge::art_spirit_cost(
        0,
        len as u8,
        w.character_ability_bits_word1(roster as u8)
            & legaia_engine_battle::ap_gauge::AP_USED_DOWN_BIT
            != 0,
    )
}

/// What a press of the entry should take off Koru from `actor`: Vahn's ATK 165
/// plus a Power Ring swings for about 135, Noa's 156 for about 110 and retail's
/// level-25 Vahn at 145 for about 90. An Arts hit is `Offense - Defense`, so a
/// flat share of ATK only holds near these figures, which are all a race asks.
pub(super) fn race_press(w: &legaia_engine_core::world::World, actor: u8) -> u32 {
    w.battle
        .attack
        .get(usize::from(actor))
        .map_or(0, |&atk| u32::from(atk) * 7 / 10)
}

/// How many presses `actor`'s pool pays for this turn.
pub(super) fn race_presses(w: &legaia_engine_core::world::World, actor: u8) -> u32 {
    let press = u32::from(legaia_engine_battle::arts_command_input::FAVORED_COST);
    w.actors
        .get(usize::from(actor))
        .map_or(0, |a| (u32::from(a.battle.agl) / press).min(9))
}

/// The caster's scale for `spell`, in eighths: `atk += atk * (level - 1) >> 3`
/// (`FUN_801DD864`), so a spell at magic level 9 hits for twice its level-1 self
/// and a smaller summon the caster has grown can beat a larger one it has not.
fn magic_level_eighths(w: &legaia_engine_core::world::World, actor: u8, spell: u8) -> u32 {
    let list = w
        .party
        .roster
        .members
        .get(w.party_roster_slot(usize::from(actor)))
        .map(legaia_save::character::CharacterRecord::spell_list);
    let level = list.and_then(|l| {
        l.ids[..(l.count as usize).min(l.ids.len())]
            .iter()
            .position(|&id| id == spell)
            .map(|k| l.levels[k])
    });
    7 + u32::from(level.unwrap_or(1).max(1))
}

/// What `actor`'s best damage spell should deal against Koru, on what its MP
/// pays or, with `any`, on all it knows. A summon deals about ten per point of
/// catalog power at magic level 1 (Freed 80 -> 850, Aluru 180 -> 1660).
pub(super) fn race_spell(
    w: &legaia_engine_core::world::World,
    actor: u8,
    any: bool,
) -> Option<u32> {
    use legaia_engine_battle::spells::SpellEffect;
    const PER_POWER: u32 = 10;
    let i = usize::from(actor);
    let a = w.actors.get(i)?;
    let m = w.party.roster.members.get(w.party_roster_slot(i))?;
    let list = m.spell_list();
    let seen = DEALT.with(|d| d.borrow().clone());
    list.ids[..(list.count as usize).min(list.ids.len())]
        .iter()
        .filter_map(|&id| {
            let d = w.tables.spell_catalog.get(id)?;
            match d.effect {
                SpellEffect::Damage { base_power, .. }
                    if any || a.battle.mp >= u16::from(d.mp_cost) =>
                {
                    let est = u32::from(base_power)
                        * spell_affinity_pct(w, id)
                        * PER_POWER
                        * magic_level_eighths(w, actor, id)
                        / 800;
                    // What this caster's cast has been measured to take, once it has.
                    Some(seen.get(&(actor, u16::from(id))).copied().unwrap_or(est))
                }
                _ => None,
            }
        })
        .max()
}

/// Whether `actor`'s Miracle marker is armed (a Ra-Seru equipped): the queue
/// builder replaces a typed Miracle string with the Miracle row only then.
pub(super) fn miracle_armed(w: &legaia_engine_core::world::World, actor: u8) -> bool {
    let roster = w.party_roster_slot(usize::from(actor));
    w.party.roster.members.get(roster).is_some_and(|m| {
        legaia_engine_battle_vm::battle_action::miracle_marker_armed(
            (roster as u8).wrapping_add(1),
            &m.equipment().slots,
        )
    })
}

/// The Magic row worth casting: the strongest affordable damage spell.
pub(super) fn wanted_spell(
    w: &legaia_engine_core::world::World,
    m: &legaia_engine_battle::battle_magic::BattleSpellSession,
) -> Option<usize> {
    use legaia_engine_battle::spells::SpellEffect;
    if let Some(act) = duel_choice(w, false) {
        return match act {
            DuelAct::Cast(id) => m.spells.iter().position(|r| r.id == id && r.affordable),
            _ => None,
        };
    }
    // The finishing blow ([`going_for_the_kill`]): the strongest damage
    // spell the member can pay for, no heal and no MP kept back.
    if going_for_the_kill(w, m.actor) {
        return m
            .spells
            .iter()
            .enumerate()
            .filter(|(_, r)| r.affordable)
            .filter_map(|(i, r)| match w.tables.spell_catalog.get(r.id)?.effect {
                SpellEffect::Damage { base_power, .. } => {
                    Some((i, u32::from(base_power) * spell_affinity_pct(w, r.id)))
                }
                _ => None,
            })
            .max_by_key(|&(_, p)| p)
            .map(|(i, _)| i);
    }
    // A race's cast is the planner's ([`race_choice`]), unless a heal is
    // worth the turn ([`race_heal`]).
    if racing_a_finisher(w)
        && !race_heal(w, m.actor)
        && let Some((RaceAct::Cast(id), _)) = race_choice(w, m.actor)
        && let Some(i) = m.spells.iter().position(|r| r.id == id && r.affordable)
    {
        return Some(i);
    }
    // A heal spell worth casting ([`spell_heal`]) comes before any damage.
    if let Some(heal) = spell_heal(w, m.actor) {
        return m.spells.iter().position(|r| r.id == heal && r.affordable);
    }
    // The continuous hand keeps half its MP for the fights it cannot run
    // from: a random encounter is cast at only out of the upper half. So is
    // a staged fight short of a boss on the way to one: `taiku`'s P1[2]
    // pair (1600 HP each) took Vahn from 197 MP to 24 two rooms before Zora,
    // with no bed between and no MP item in the bag.
    let saving = continuous::SAVING_FOR_BOSS.with(std::cell::Cell::get) && !boss_fight(w);
    let floor =
        if continuous::PLAYS_ON.with(std::cell::Cell::get) && (!w.battle.no_escape || saving) {
            w.party
                .roster
                .members
                .get(w.party_roster_slot(usize::from(m.actor)))
                .map_or(0, |r| u32::from(r.hp_mp_sp().mp_max) / 2)
        } else {
            0
        };
    // Against a boss, a member who knows a party heal keeps the MP for two
    // casts of it: one Spoon is ~1150 on each member, worth more than any
    // summon it pays for, and a Vahn who spent his pool on two Viguros met
    // Zora's (`taiku` P2[19]) third party-wide hit with three MP and a dry bag.
    // What a cast has measurably taken off the foes this battle ([`DEALT`]),
    // per spell: the same spell is not the same hit from every caster. The
    // attacker roll scales by the caster's own magic level before the
    // defender roll is subtracted (`FUN_801DD864`), so Gala's level-7
    // Slippery took 3171 off Songi where Vahn's level-3 one took 862. A
    // spell not cast yet is estimated from the catalog power, scaled by how
    // this caster's measured casts compare with their own estimates.
    let racing = racing_a_finisher(w);
    let est = |id: u8| -> Option<u32> {
        match w.tables.spell_catalog.get(id)?.effect {
            SpellEffect::Damage { base_power, .. } => Some(
                u32::from(base_power)
                    * spell_affinity_pct(w, id)
                    * if racing {
                        magic_level_eighths(w, m.actor, id)
                    } else {
                        1
                    },
            ),
            _ => None,
        }
    };
    let seen: Vec<(u8, u32)> = DEALT.with(|d| {
        d.borrow()
            .iter()
            .filter(|((a, k), _)| *a == m.actor && *k != ART_KIND)
            .map(|((_, k), &dmg)| (*k as u8, dmg))
            .collect()
    });
    let ratio: Option<f64> = {
        // A measured zero says the foes shrug that spell off, not that
        // this caster's estimates run high: it is left out of the ratio.
        let r: Vec<f64> = seen
            .iter()
            .filter(|&&(_, dmg)| dmg > 0)
            .filter_map(|&(id, dmg)| {
                est(id)
                    .filter(|&e| e > 0)
                    .map(|e| f64::from(dmg) / f64::from(e))
            })
            .collect();
        (!r.is_empty()).then(|| r.iter().sum::<f64>() / r.len() as f64)
    };
    let score = |id: u8| -> Option<u64> {
        let e = est(id)?;
        Some(match (seen.iter().find(|&&(s, _)| s == id), ratio) {
            (Some(&(_, dmg)), _) => u64::from(dmg),
            (None, Some(r)) => (f64::from(e) * r) as u64,
            (None, None) => u64::from(e),
        })
    };
    // A caster whose measured spell hits at least twice what its Arts do
    // keeps back one party heal, not two: Gala's second Slippery was worth
    // more than the Spoon her reserve held it for.
    let art = DEALT.with(|d| d.borrow().get(&(m.actor, ART_KIND)).copied());
    let best_seen = seen.iter().map(|&(_, d)| d).max().unwrap_or(0);
    let reserve = heal_spell_reserve(w, m.actor);
    let reserve = if art.is_some_and(|a| best_seen >= a.saturating_mul(2)) {
        reserve / 2
    } else {
        reserve
    };
    // A race keeps nothing back: nothing a heal lifts survives the finisher.
    let floor = if racing_a_finisher(w) {
        0
    } else {
        floor.max(reserve)
    };
    let mp = w
        .actors
        .get(usize::from(m.actor))
        .map_or(0, |a| u32::from(a.battle.mp));
    let best = m
        .spells
        .iter()
        .enumerate()
        .filter(|(_, r)| r.affordable)
        .filter(|(_, r)| {
            floor == 0
                || w.tables
                    .spell_catalog
                    .get(r.id)
                    .is_some_and(|d| mp >= floor + u32::from(d.mp_cost))
        })
        .filter_map(|(i, r)| score(r.id).map(|s| (i, s)))
        .max_by_key(|&(_, p)| p)?;
    // Against a boss the MP is the party's heals: a cast that has taken no more
    // off it than this member's Arts string spends them for nothing. Gala's Gola Gola
    // took about 550 off Zora for its MP where her five presses took about 620.
    if boss_fight(w) && !racing && art.is_some_and(|a| best.1 <= u64::from(a)) {
        return None;
    }
    Some(best.0)
}

/// Whether `actor` may open the Magic window for a damage spell: against a boss
/// its first attack is its Arts string, so [`wanted_spell`] has a measure to weigh
/// the cast against. Behind a Mystic Shield too, since an art passes it.
pub(super) fn arts_measured_first(w: &legaia_engine_core::world::World, actor: u8) -> bool {
    !boss_fight(w) || DEALT.with(|d| d.borrow().contains_key(&(actor, ART_KIND)))
}

/// The MP a member keeps back from damage spells in a boss fight
/// ([`boss_fight`]) with allies beside it: two casts of the largest party
/// heal it knows, `0` when it knows none.
pub(super) fn heal_spell_reserve(w: &legaia_engine_core::world::World, actor: u8) -> u32 {
    use legaia_engine_battle::spells::SpellEffect;
    if w.party.party_count.clamp(1, 3) < 2 || !boss_fight(w) {
        return 0;
    }
    let Some(m) = w
        .party
        .roster
        .members
        .get(w.party_roster_slot(usize::from(actor)))
    else {
        return 0;
    };
    let list = m.spell_list();
    list.ids[..(list.count as usize).min(list.ids.len())]
        .iter()
        .filter_map(|&id| {
            let d = w.tables.spell_catalog.get(id)?;
            match d.effect {
                SpellEffect::HealAll { amount } => Some((amount, u32::from(d.mp_cost))),
                _ => None,
            }
        })
        .max()
        .map_or(0, |(_, cost)| cost * 2)
}

/// The element-affinity percent a Seru-magic cast lands with:
/// `matrix[summon creature element][foe element]` (`FUN_801dd864`), the
/// attacker element being the summoned creature's record `+0x1D`, not the
/// caster's. The segmented hands read the first standing foe, the one the
/// target cursor opens on; the continuous hand aims ([`aimed_foe`]), so it
/// reads the best standing foe. `100` when either element is unknown.
pub(super) fn spell_affinity_pct(w: &legaia_engine_core::world::World, spell_id: u8) -> u32 {
    let n = w.party.party_count.clamp(1, 3) as usize;
    let mut foes = (n..w.actors.len()).filter(|&i| w.actors[i].battle.hp > 0);
    if continuous::PLAYS_ON.with(std::cell::Cell::get) {
        foes.map(|i| spell_affinity_on(w, spell_id, i))
            .max()
            .unwrap_or(100)
    } else {
        foes.next()
            .map_or(100, |i| spell_affinity_on(w, spell_id, i))
    }
}

/// [`spell_affinity_pct`] against the foe at actor index `foe`.
pub(super) fn spell_affinity_on(
    w: &legaia_engine_core::world::World,
    spell_id: u8,
    foe: usize,
) -> u32 {
    let Some(aff) = w.tables.element_affinity.as_ref() else {
        return 100;
    };
    let Some(atk) = w.tables.summon_creatures.get(&spell_id).map(|d| d.element) else {
        return 100;
    };
    let Some(def) = w.actors.get(foe).and_then(|a| {
        a.battle_element.or_else(|| {
            w.tables
                .monster_catalog
                .get(a.battle_monster_id?)
                .map(|d| d.element)
        })
    }) else {
        return 100;
    };
    u32::from(aff.affinity_pct(atk, def).unwrap_or(100))
}

/// The monster row (`0..5`, actor `party_count + row`) the continuous hand
/// aims a single-foe strike or cast at, or `None` to take the cursor where
/// it opens (the segmented hands always do).
///
/// A cast goes to the standing foe it lands hardest on (the element
/// matrix, [`spell_affinity_on`]); a strike, and a tie, to the standing foe
/// with the least HP left - a foe killed a round sooner takes no more turns.
/// Stepping the cursor there drives the picker's Left / Right arm, retail's
/// angular attack-target ring (`FUN_801D8A88` -> `FUN_801D8D00`), which a
/// hand that only confirms the opening slot never reaches.
pub(super) fn aimed_foe(w: &legaia_engine_core::world::World, spell: Option<u8>) -> Option<u8> {
    if !continuous::PLAYS_ON.with(std::cell::Cell::get) {
        return None;
    }
    let n = w.party.party_count.clamp(1, 3) as usize;
    (0..5u8)
        .filter(|&r| {
            w.actors
                .get(n + usize::from(r))
                .is_some_and(|a| a.battle.hp > 0 && a.battle.max_hp > 0)
        })
        .max_by_key(|&r| {
            let i = n + usize::from(r);
            let pct = spell.map_or(100, |id| spell_affinity_on(w, id, i));
            (
                pct,
                std::cmp::Reverse(w.actors[i].battle.hp),
                std::cmp::Reverse(r),
            )
        })
}

thread_local! {
    /// Each character's Super Art physical inputs ([`arts_plan`]), derived
    /// once per process.
    pub(super) static SUPER_INPUTS: std::cell::RefCell<
        HashMap<legaia_art::Character, Vec<Vec<legaia_art::Command>>>,
    > = Default::default();
    /// The last string [`arts_plan`] planned, and what it was planned from.
    static LAST_PLAN: std::cell::RefCell<Option<(ArtsPlanKey, Vec<u8>)>> = Default::default();
}

/// Everything [`plan_arts`] reads. The hand plans again on every pad poll of
/// the entry, and an equal key is the same string.
#[derive(PartialEq)]
struct ArtsPlanKey {
    character: legaia_art::Character,
    bank: Vec<legaia_art::BankRow>,
    costs: [u16; 4],
    pool_max: u16,
    rot: u16,
    armed: bool,
    halved: bool,
    gauge: u16,
    saving: bool,
    order: [legaia_art::Command; 4],
}

/// [`plan_arts`], worked out once for each key.
pub(super) fn arts_plan(
    w: &legaia_engine_core::world::World,
    s: &legaia_engine_battle::arts_command_input::ArtsCommandInputSession,
) -> Vec<u8> {
    use legaia_art::Command;
    let roster = w.party_roster_slot(usize::from(s.actor));
    let character = legaia_engine_battle::battle_arts::character_for_slot(roster as u8);
    let armed = miracle_armed(w, s.actor);
    let key = ArtsPlanKey {
        character,
        bank: w.art_bank_rows(character),
        costs: [Command::Left, Command::Right, Command::Down, Command::Up].map(|c| s.cost_of(c)),
        pool_max: s.pool_max,
        rot: rot_status(w, s.actor),
        armed,
        halved: w.character_ability_bits_word1(roster as u8)
            & legaia_engine_battle::ap_gauge::AP_USED_DOWN_BIT
            != 0,
        gauge: spirit_gauge_of(w, s.actor),
        saving: saves_spirit(w, s, character, armed),
        order: plain_order(w),
    };
    LAST_PLAN.with(|last| {
        let mut last = last.borrow_mut();
        if let Some((_, plan)) = last.as_ref().filter(|(k, _)| *k == key) {
            return plan.clone();
        }
        let plan = plan_arts(w, s);
        *last = Some((key, plan.clone()));
        plan
    })
}

fn spirit_gauge_of(w: &legaia_engine_core::world::World, actor: u8) -> u16 {
    w.actors
        .get(usize::from(actor))
        .map_or(0, |a| a.battle.spirit_gauge)
}

/// In a race a member with a Miracle Art to save for keeps its Spirit:
/// Koru takes about 2500..3200 from a Miracle (99 AP), about 1000 from nine
/// plain swings (0 AP) and about 1200 from a Super (54 AP), so AP spent
/// short of the Miracle buys next to nothing. A boss too long to finish on
/// swings is the same sum: Taiku's 22422 HP outlasts a party spending as it goes.
fn saves_spirit(
    w: &legaia_engine_core::world::World,
    s: &legaia_engine_battle::arts_command_input::ArtsCommandInputSession,
    character: legaia_art::Character,
    armed: bool,
) -> bool {
    CHARGING.with(std::cell::Cell::get)
        || (racing_a_finisher(w) || long_boss(w) || delilas_duel(w))
            && armed
            && legaia_art::MIRACLE_ARTS
                .iter()
                .find(|m| m.character == character)
                .is_some_and(|m| {
                    m.commands.iter().map(|&c| s.cost_of(c)).sum::<u16>() <= s.pool_max
                })
}

/// The arts string worth entering, the way the queue builder will read it
/// (`FUN_801EED1C`, `World::build_arts_action_queue`):
///
/// - the character's **Miracle Art** string, when the slot's Miracle marker
///   is armed (a Ra-Seru equipped) and the command pool pays for all of it -
///   the builder replaces the whole queue with the Miracle row;
/// - else a **Super Art**'s physical input ([`legaia_art::derive_super_input`]
///   over the trigger table's `find` pattern), the longest the pool pays for;
/// - else the longest **normal** arts (the bank's groups past the first
///   four, two arrows or more) the pool pays for, repeated while they fit,
///   then the cheapest plain direction until nothing more is affordable.
///
/// The bank walk sends its first four record groups - the Miracle Art and
/// the three Hyper Arts - through the special arm
/// (`legaia_art::tokenize_bank`), which writes nothing without a Ra-Seru, so
/// a Hyper Art's string then swings plain arrows. Groups, not constants:
/// Noa's chained Hurricane Kick spans `0x1C..=0x1E`, so her Vulture Blade
/// (`0x1F`) and Frost Breath (`0x20`) are Hyper Arts too, and a Noa with no
/// Ra-Seru (retail's at Caruban: equipment slot 2 empty) gets four swings
/// out of Frost Breath's `L L R R`.
fn plan_arts(
    w: &legaia_engine_core::world::World,
    s: &legaia_engine_battle::arts_command_input::ArtsCommandInputSession,
) -> Vec<u8> {
    use legaia_art::Command;
    // Nine: each character's Miracle Art is a nine-command string
    // (`art-data.md`), and a cap below it kept the hand from ever entering
    // one. The pool still decides what fits; this only stops the plan.
    const MAX_ENTRY: usize = 9;
    const MIRACLE_CONSTANT: u8 = 0x1B;
    // The occupying character's table: the actor's `character` key is only
    // written by the first arts commit, so before it every member reads
    // Vahn's.
    let roster = w.party_roster_slot(usize::from(s.actor));
    let character = legaia_engine_battle::battle_arts::character_for_slot(roster as u8);
    let cost = |cmds: &[Command]| -> u16 { cmds.iter().map(|&c| s.cost_of(c)).sum() };
    // A rotted limb refuses its directions at entry (`rot_blocks`, the
    // `0x801D1E60..` gate): a plan through one waits on a press that never
    // lands, and the hand held Left against a rotted arm until the battle
    // ran out (`jouinc`, after a party-wide Rot).
    let status = rot_status(w, s.actor);
    let open = |cmds: &[Command]| {
        !cmds
            .iter()
            .any(|&c| legaia_engine_battle::arts_command_input::rot_blocks(status, c))
    };
    // The special groups' constants: the Miracle record `0x1B` and every
    // constant a Hyper group spans.
    let bank = w.art_bank_rows(character);
    let hyper: Vec<u8> = legaia_art::hyper_queue_constants(&legaia_art::bank_view(&bank))
        .into_iter()
        .flat_map(|(base, consts)| std::iter::once(base).chain(consts))
        .collect();
    let armed = miracle_armed(w, s.actor);
    let gauge = spirit_gauge_of(w, s.actor);
    let saving = saves_spirit(w, s, character, armed);
    let pays = |cmds: &[Command]| spirit_pays(w, s.actor, cmds, gauge);
    let swings = |cmds: &[Command]| spirit_pays(w, s.actor, cmds, if saving { 0 } else { gauge });
    let mut normal: Vec<(legaia_art::ActionConstant, &[Command])> = w
        .tables
        .art_records
        .iter()
        .filter(|((c, a), r)| {
            *c == character
                && r.commands.len() >= 2
                && a.as_byte() > MIRACLE_CONSTANT
                && !hyper.contains(&a.as_byte())
        })
        .map(|((_, a), r)| (*a, r.commands.as_slice()))
        .collect();
    normal.sort_by_key(|(a, _)| a.as_byte());
    let bytes = |cmds: &[Command]| cmds.iter().map(|c| c.as_byte()).collect::<Vec<u8>>();
    if armed
        && let Some(m) = legaia_art::MIRACLE_ARTS
            .iter()
            .find(|m| m.character == character)
        && cost(m.commands) <= s.pool_max
        && m.commands.len() <= MAX_ENTRY
        && open(m.commands)
        && pays(m.commands)
    {
        return bytes(m.commands);
    }
    // The derivation searches up to `4^12` strings, and the hand re-plans on
    // every pad poll of the entry: derive each character's Super inputs once.
    let supers = SUPER_INPUTS.with(|c| {
        c.borrow_mut()
            .entry(character)
            .or_insert_with(|| {
                legaia_art::SUPER_ARTS
                    .iter()
                    .filter(|sa| sa.character == character)
                    .filter_map(|sa| legaia_art::derive_super_input(&normal, sa.find))
                    .collect()
            })
            .clone()
    });
    if let Some(input) = supers
        .into_iter()
        .filter(|inp| inp.len() <= MAX_ENTRY && cost(inp) <= s.pool_max && open(inp) && swings(inp))
        .max_by_key(|inp| inp.len())
    {
        return bytes(&input);
    }
    let arts: Vec<&[Command]> = normal.iter().map(|(_, c)| *c).filter(|c| open(c)).collect();
    let mut plan: Vec<Command> = Vec::new();
    let mut pool = s.pool_max;
    loop {
        let with = |c: &[Command]| {
            let mut next = plan.clone();
            next.extend_from_slice(c);
            swings(&next)
        };
        let art = arts
            .iter()
            .filter(|c| cost(c) <= pool && plan.len() + c.len() <= MAX_ENTRY && with(c))
            .max_by_key(|c| {
                (
                    c.len(),
                    std::cmp::Reverse(c.iter().map(|x| x.as_byte()).collect::<Vec<u8>>()),
                )
            });
        if let Some(c) = art {
            pool -= cost(c);
            plan.extend_from_slice(c);
            continue;
        }
        // A plain swing goes where it hits hardest: the staged command picks
        // the power scalar (`0x801F64EC[(id - 0x0C) % 5]`), 12 for the left arm
        // against 22 for Low. Vahn's nine presses take 1750 off Koru on Low and
        // 1050 on the arm; with no art to pay for, Spirit stays for one. A foe
        // of swing class 2 is out of Low's reach (the "Miss" a player reads off
        // the first swing, [`plain_order`]), so the string goes High.
        let order = plain_order(w);
        let Some(&d) = order
            .iter()
            .filter(|&&d| s.cost_of(d) <= pool && open(&[d]) && with(&[d]))
            .min_by_key(|&&d| s.cost_of(d))
        else {
            break;
        };
        if plan.len() >= MAX_ENTRY {
            break;
        }
        pool -= s.cost_of(d);
        plan.push(d);
    }
    plan.into_iter().map(|c| c.as_byte()).collect()
}

/// The plain directions in the order worth pressing against the foe the hand
/// aims at. A party swing whose power byte cannot reach the target's record
/// `+0x1E` class misses outright (`FUN_801EC3E4`, `0x801EC488..0x801EC554`,
/// `limb_misses`): a Low swing's power byte is `>= 0x11`, so a class-2 foe (Zora,
/// and `taiku`'s 112 and 91) takes nothing from a whole string of Low, and the
/// action ends on the first swing. Retail shows the "Miss"; the hand reads the
/// class it stands for. A class-3 foe is the mirror, and Low is first there anyway.
fn plain_order(w: &legaia_engine_core::world::World) -> [legaia_art::Command; 4] {
    use legaia_art::Command;
    const OUT_OF_LOWS_REACH: u8 = 2;
    let n = w.party.party_count.clamp(1, 3) as usize;
    let foe = aimed_foe(w, None)
        .map(|r| n + usize::from(r))
        .or_else(|| (n..w.actors.len()).find(|&i| w.actors[i].battle.hp > 0));
    let class = foe
        .and_then(|i| w.actors[i].battle_monster_id)
        .and_then(|id| w.tables.monster_catalog.get(id))
        .map_or(0, |d| d.swing_class);
    if class == OUT_OF_LOWS_REACH {
        [Command::Up, Command::Right, Command::Left, Command::Down]
    } else {
        [Command::Down, Command::Up, Command::Right, Command::Left]
    }
}

/// Whether a Mystic Shield (`_DAT_8007BD84`) stands: it stops every plain swing
/// (a clip below `0x10`, `FUN_801EC3E4` `0x801ECA84..0x801ECAF8`) whoever swings
/// it, and an art passes at half damage. The shield is on the screen.
pub(super) fn shield_up(w: &legaia_engine_core::world::World) -> bool {
    w.battle.monster_ai_state.flag_bd84 != 0
}

/// Whether `actor`'s plan would be plain swings this turn because it is keeping
/// its Spirit for the Miracle Art ([`long_boss`]), and they would be worth less
/// than the stance: behind a Mystic Shield they deal nothing. A turn in the Spirit
/// stance earns `+0x20` where a swung action earns `+8`, and halves the foe's round.
pub(super) fn wants_miracle_stance(w: &legaia_engine_core::world::World, actor: u8) -> bool {
    let Some(a) = w.actors.get(usize::from(actor)) else {
        return false;
    };
    long_boss(w)
        && shield_up(w)
        && miracle_ready(w, actor)
        && a.battle.spirit_gauge < miracle_spirit_price(w, actor)
}

/// Whether a Spirit gauge at `gauge` pays for every art `arrows` would match, in
/// the order the queue builder walks them (`FUN_801EED1C`,
/// `legaia_art::tokenize_bank_gated`). A price the gauge cannot cover ends the
/// walk at that start, so one art too dear leaves the whole string plain
/// swings: a player reads the AP plate before typing. Learn verdicts are not
/// asked here; they decide only a new art's starter.
pub(super) fn spirit_pays(
    w: &legaia_engine_core::world::World,
    actor: u8,
    arrows: &[legaia_art::Command],
    gauge: u16,
) -> bool {
    let roster = w.party_roster_slot(usize::from(actor));
    let character = legaia_engine_battle::battle_arts::character_for_slot(roster as u8);
    let bank = w.art_bank_rows(character);
    let halved = w.character_ability_bits_word1(roster as u8)
        & legaia_engine_battle::ap_gauge::AP_USED_DOWN_BIT
        != 0;
    let mut q = [0u8; legaia_art::QUEUE_LEN];
    for (dst, c) in q.iter_mut().zip(arrows) {
        *dst = c.as_action().as_byte();
    }
    let mut spirit = gauge;
    let mut refused = false;
    legaia_art::tokenize_bank_gated(
        &legaia_art::bank_view(&bank),
        q,
        [0u32; legaia_art::QUEUE_LEN],
        miracle_armed(w, actor),
        None,
        |ordinal, len| {
            let cost = legaia_engine_battle::ap_gauge::art_spirit_cost(
                usize::from(ordinal),
                len.min(0xFF) as u8,
                halved,
            );
            if (spirit as i16) < cost as i16 {
                refused = true;
                return legaia_art::ArtRun::Refuse;
            }
            spirit = spirit.wrapping_sub(cost);
            legaia_art::ArtRun::Take {
                starter: legaia_art::ActionConstant::RegularStarter.as_byte(),
            }
        },
    );
    !refused
}

/// The ring press for one arts-entry direction byte.
pub(super) fn direction_mask(b: u8) -> u16 {
    use legaia_art::queue::Command;
    match Command::from_byte(b) {
        Some(Command::Left) => PadButton::Left.mask(),
        Some(Command::Right) => PadButton::Right.mask(),
        Some(Command::Down) => PadButton::Down.mask(),
        _ => PadButton::Up.mask(),
    }
}

/// Does the command ring refuse this member's Attack arm? All three Rot
/// limbs (`+0x16E & 0x38 == 0x38`) leave the arts entry no direction, and
/// the ring answers the Left press with the refusal cue and stays up
/// (`FUN_801D0748`, `0x801D1560..0x801D156C`; `ring_press_refused` in the
/// engine). Sol's monster 120 rots limbs.
pub(super) fn attack_refused(w: &legaia_engine_core::world::World, actor: u8) -> bool {
    rot_status(w, actor) & 0x38 == 0x38
}

/// The `+0x16E` status word the arts entry's Rot gate reads for `actor`.
fn rot_status(w: &legaia_engine_core::world::World, actor: u8) -> u16 {
    w.actors
        .get(usize::from(actor))
        .map_or(0, |a| a.battle.field_flags)
        | legaia_engine_battle_vm::status_effects::pack_display_flags(
            w.battle.status_effects.statuses(actor),
        )
}

/// `jouinc`'s F18 under seed 7: every limb of every member rotted, Medicine in
/// the bag, an escapable fight. The hand cures the first rotted member rather
/// than standing in the stance for the rest of the battle cap; a member that
/// can still swing takes no cure.
#[test]
fn a_fully_rotted_member_gets_the_cure_in_any_fight() {
    use legaia_engine_core::world::{Actor, World};
    use legaia_engine_menus::items::{ItemEffect, ItemEntry};
    let mut w = World::new();
    while w.actors.len() < 8 {
        w.actors.push(Actor::default());
    }
    w.mode = legaia_engine_mode::mode::SceneMode::Battle;
    w.party.party_count = 3;
    for i in 0..3 {
        w.actors[i].battle.hp = 1000;
        w.actors[i].battle.max_hp = 2000;
        w.actors[i].battle.liveness = 1;
    }
    w.tables.item_catalog.insert(ItemEntry {
        id: 0x7F,
        name: "Medicine",
        effect: ItemEffect::CureAll,
        usable_in_battle: true,
        usable_in_field: true,
    });
    assert!(!w.battle.no_escape);
    assert_eq!(wanted_cure_item(&w, [0x7F].into_iter()), None);
    // The three limb bits the Rot applier rolls (`1 << (rand % 3 + 3)`).
    w.actors[1].battle.field_flags = 0x38;
    assert!(attack_refused(&w, 1));
    assert_eq!(wanted_cure_item(&w, [0x7F].into_iter()), Some((0x7F, 1)));
    // One limb left: the member still swings.
    w.actors[1].battle.field_flags = 0x18;
    assert_eq!(wanted_cure_item(&w, [0x7F].into_iter()), None);
    // Down at 0 HP with every limb still rotted: the window refuses the
    // cure, so the hand asks for none (and the next rotted member gets it).
    w.actors[1].battle.field_flags = 0x38;
    w.actors[1].battle.hp = 0;
    assert_eq!(wanted_cure_item(&w, [0x7F].into_iter()), None);
    w.actors[2].battle.field_flags = 0x38;
    assert_eq!(wanted_cure_item(&w, [0x7F].into_iter()), Some((0x7F, 2)));
}
