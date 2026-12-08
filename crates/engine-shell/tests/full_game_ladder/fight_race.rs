//! A race against a timed finisher (Koru, [`racing_a_finisher`]): each
//! member's turn is planned over the rounds the finisher leaves, by what each
//! of its options really takes off the foe.
//!
//! The fight is won on the sum the party deals before Dead End Crisis, so a
//! turn is worth what it adds to that sum over every round still to come, not
//! what it deals now. A Fury Boost deals nothing and buys a Miracle Art in
//! each later round the gauge pays for; a drink deals nothing and buys the
//! casts the MP could not; a Power Elixir deals nothing and raises every
//! later strike of the member it is handed to. So for the member at its
//! command window the planner walks every sequence of its options over the
//! rounds left - Attack (the Miracle when the pool and the gauge pay for it,
//! else the plain presses the pool pays for), a cast of a damage spell the MP
//! pays for, a Fury Boost, an MP drink, the Spirit stance, the Point Card -
//! carrying the pool, the gauge and the MP from turn to turn, and takes the
//! first step of the sequence that deals the most. A Power Elixir is weighed
//! the same way against the strikes the member it goes to has still to make.
//!
//! What each option deals is measured ([`RACE_SEEN`]): each action of the race
//! records its damage per member and kind, and the record outlasts the
//! attempt, since a reload meets the same party. Until a kind is measured a
//! spell is priced by its own roll at the roll's middle (`FUN_801DD0AC`'s
//! summon branch, the scale `FUN_801DD864` and the finisher `FUN_801DDB30`,
//! the port's kernels), which a level-9 Kemaro's catalog estimate overstated
//! three times over; a Miracle Art and a press are priced off the member's
//! attack.

use super::*;
use std::cell::RefCell;

/// What a race action deals as, for [`RACE_SEEN`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum RaceKind {
    /// The member's Miracle Art.
    Miracle,
    /// One plain press of an entry that did not become the Miracle.
    Press,
    /// A cast of this damage spell.
    Spell(u8),
}

thread_local! {
    /// What each kind of action took off the race's foe, per roster member:
    /// the latest measure. Kept across the attempts of a run.
    pub(super) static RACE_SEEN: RefCell<BTreeMap<(u8, RaceKind), u32>> = Default::default();
    /// The last `[race]` trace line's key, so each command window prints once.
    static TRACED: std::cell::Cell<Option<(u8, u8, u16, u16)>> = const { std::cell::Cell::new(None) };
}

/// Under `LEGAIA_FGL_TRACE`, the plan behind `seat`'s turn, once a window.
pub(super) fn trace_choice(w: &legaia_engine_core::world::World, seat: u8) {
    if std::env::var_os("LEGAIA_FGL_TRACE").is_none() {
        return;
    }
    let Some(a) = w.actors.get(usize::from(seat)) else {
        return;
    };
    let key = (
        seat,
        w.battle.monster_ai_state.mode_flags,
        a.battle.mp,
        a.battle.spirit_gauge,
    );
    if TRACED.with(std::cell::Cell::get) == Some(key) {
        return;
    }
    TRACED.with(|t| t.set(Some(key)));
    let r = racer(w, seat);
    eprintln!(
        "    [race] seat {seat} mode {} choice {:?}; {r:?}",
        key.1,
        race_choice(w, seat)
    );
}

/// The battle-mode counter value Koru answers with the finisher.
const FINISHER_MODE: u32 = 4;
/// Damage planned into the finisher's own round counts a quarter: it is the
/// party's only when it acts ahead of Koru, and a plan that leaves the kill to
/// it has spent the race's margin. Counted at three quarters, the planner left
/// the kill to that round on a third of the dealt streams from the run's own
/// saves; at a quarter, on one in eighteen.
const FINISHER_ROUND_SHARE: (u32, u32) = (1, 4);
/// What a member's gauge gains a round besides its own action: Koru hits one
/// member a round for about a third of its HP, and the fill is the percent
/// taken (`spirit_gauge_fill`), so about a tenth to each.
const HIT_INCOME: u32 = 10;
/// What an action adds to the gauge, and the Spirit stance.
const ACTION_INCOME: u32 = 8;
const STANCE_INCOME: u32 = 0x20;
const GAUGE_CAP: u32 = 100;
/// A Miracle Art's damage before one is measured, in the member's attack: Vahn's
/// ATK 163 typed it for about 2900 against Koru at level 31.
const MIRACLE_PER_ATK: u32 = 16;

/// What one member's turn goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RaceAct {
    /// The Attack command: the Miracle where it pays, else plain presses.
    Attack,
    /// A cast of this damage spell.
    Cast(u8),
    /// This item, on this seat ([`ANY_TARGET`] for wherever the cursor opens).
    Item(u8, u8),
    /// The Spirit stance.
    Stance,
}

/// One member as the planner sees it.
#[derive(Clone, Debug)]
struct Racer {
    /// The member's seat: a Fury Boost and a drink are its own.
    seat: u8,
    /// Whether the Miracle marker is armed.
    armed: bool,
    /// The pool this turn, and on later turns.
    pool_now: u32,
    pool_base: u32,
    pool_boosted: u32,
    boosted: bool,
    /// The dearest press and the Miracle's command count.
    press_cost: u32,
    miracle_len: u32,
    gauge: u32,
    price: u32,
    mp: u32,
    /// `(cost, damage, id)` of each damage spell it knows.
    spells: Vec<(u32, u32, u8)>,
    miracle: u32,
    press: u32,
    /// The Fury Boosts and the best MP drink in the bag (`(amount, id)`, count).
    fury: Option<(u8, u32)>,
    drink: Option<((u32, u8), u32)>,
    /// The Point Card's strike, while no other member has it in hand.
    card: Option<u32>,
}

#[derive(Clone, Copy, Debug)]
struct State {
    boosted: bool,
    gauge: u32,
    mp: u32,
    fury: u32,
    drinks: u32,
    card: bool,
}

/// One step's outcome: the damage, whether it is the member's own strike (a
/// ramp raises it), and the act.
#[derive(Clone, Copy, Debug)]
struct Step {
    dmg: u32,
    strike: bool,
    act: RaceAct,
}

fn steps(r: &Racer, s: &State, first: bool) -> Vec<(Step, State)> {
    let mut out = Vec::new();
    let pool = if first {
        r.pool_now
    } else if s.boosted {
        r.pool_boosted
    } else {
        r.pool_base
    };
    let income = |g: u32, add: u32| (g + add + HIT_INCOME).min(GAUGE_CAP);
    // Attack: the Miracle, or the presses.
    if r.armed && pool >= r.press_cost * r.miracle_len && s.gauge >= r.price {
        out.push((
            Step {
                dmg: r.miracle,
                strike: true,
                act: RaceAct::Attack,
            },
            State {
                gauge: income(s.gauge - r.price, ACTION_INCOME),
                ..*s
            },
        ));
    } else {
        let presses = (pool / r.press_cost.max(1)).min(9);
        out.push((
            Step {
                dmg: presses * r.press,
                strike: true,
                act: RaceAct::Attack,
            },
            State {
                gauge: income(s.gauge, ACTION_INCOME),
                ..*s
            },
        ));
    }
    // The casts the MP pays for: the hardest-hitting one, and the one that
    // hits hardest per MP.
    let affordable: Vec<&(u32, u32, u8)> = r.spells.iter().filter(|(c, _, _)| *c <= s.mp).collect();
    let best = affordable
        .iter()
        .max_by_key(|(c, d, id)| (*d, std::cmp::Reverse(*c), *id));
    let thrifty = affordable
        .iter()
        .max_by_key(|(c, d, id)| (u64::from(*d) * 1000 / u64::from((*c).max(1)), *id));
    for &&(c, d, id) in best.into_iter().chain(thrifty).take(2) {
        if out
            .iter()
            .any(|(st, _): &(Step, State)| st.act == RaceAct::Cast(id))
        {
            continue;
        }
        out.push((
            Step {
                dmg: d,
                strike: false,
                act: RaceAct::Cast(id),
            },
            State {
                mp: s.mp - c,
                gauge: income(s.gauge, ACTION_INCOME),
                ..*s
            },
        ));
    }
    // A Fury Boost, while it buys a pool the Miracle or more presses fit.
    if let Some((id, _)) = r.fury
        && s.fury > 0
        && !s.boosted
        && r.pool_boosted > r.pool_base
    {
        out.push((
            Step {
                dmg: 0,
                strike: false,
                act: RaceAct::Item(id, r.seat),
            },
            State {
                boosted: true,
                fury: s.fury - 1,
                gauge: income(s.gauge, ACTION_INCOME),
                ..*s
            },
        ));
    }
    // A drink, while some spell is out of the MP's reach.
    if let Some(((amount, id), _)) = r.drink
        && s.drinks > 0
        && r.spells.iter().any(|(c, _, _)| *c > s.mp)
    {
        out.push((
            Step {
                dmg: 0,
                strike: false,
                act: RaceAct::Item(id, r.seat),
            },
            State {
                mp: s.mp + amount,
                drinks: s.drinks - 1,
                gauge: income(s.gauge, ACTION_INCOME),
                ..*s
            },
        ));
    }
    // The stance, while the gauge is short of the price.
    if r.armed && s.gauge < r.price {
        out.push((
            Step {
                dmg: 0,
                strike: false,
                act: RaceAct::Stance,
            },
            State {
                gauge: income(s.gauge, STANCE_INCOME),
                ..*s
            },
        ));
    }
    if let Some(strike) = r.card
        && s.card
    {
        out.push((
            Step {
                dmg: strike,
                strike: false,
                act: RaceAct::Item(POINT_CARD_ID, ANY_TARGET),
            },
            State {
                card: false,
                gauge: income(s.gauge, ACTION_INCOME),
                ..*s
            },
        ));
    }
    out
}

/// The best plan from turn `t` on: its weighted total, its first act, and the
/// member's own strikes after the first turn.
fn best_plan(r: &Racer, s: &State, t: u32, mode: u32, rounds: u32) -> (u64, Option<RaceAct>, u64) {
    if t >= rounds {
        return (0, None, 0);
    }
    let weight = |dmg: u32| -> u64 {
        let d = u64::from(dmg);
        if mode + t >= FINISHER_MODE {
            d * u64::from(FINISHER_ROUND_SHARE.0) / u64::from(FINISHER_ROUND_SHARE.1)
        } else {
            d
        }
    };
    let mut best: (u64, Option<RaceAct>, u64) = (0, None, 0);
    for (step, next) in steps(r, s, t == 0) {
        let (rest, _, rest_strikes) = best_plan(r, &next, t + 1, mode, rounds);
        let total = weight(step.dmg) + rest;
        let strikes = rest_strikes
            + if t > 0 && step.strike {
                weight(step.dmg)
            } else {
                0
            };
        if best.1.is_none() || total > best.0 {
            best = (
                total,
                Some(step.act),
                if t == 0 { rest_strikes } else { strikes },
            );
        }
    }
    best
}

/// A damage spell's take off the race's foe at the middle of its roll: the
/// summon body's roll against the foe's (`FUN_801DD0AC`, attacker slot 7),
/// scaled by the element matrix and the caster's magic level (`FUN_801DD864`),
/// through the finisher (`FUN_801DDB30`) - the port's own kernels, fed the
/// tables the cast reads.
pub(super) fn spell_prior(
    w: &legaia_engine_core::world::World,
    seat: u8,
    spell: u8,
) -> Option<u32> {
    use legaia_engine_battle_vm::battle_formulas::{
        DamageFinish, DefenderResist, SummonRollActor, damage_finish_lazy, summon_predamage_lazy,
    };
    const LIST_END: usize = 0x20;
    let n = w.party.party_count.clamp(1, 3) as usize;
    let creature = w.tables.summon_creatures.get(&spell)?;
    let foe = (n..w.actors.len()).find(|&i| w.actors[i].battle.hp > 0)?;
    let summon = SummonRollActor {
        hp: creature.hp,
        agl: creature.installed_stats(w.battle.scripted_fight)[4],
        ..Default::default()
    };
    let (stat_a, stat_b) = w
        .battle
        .defense_split
        .get(foe)
        .copied()
        .flatten()
        .unwrap_or((w.battle.defense.get(foe).copied().unwrap_or(0), 0));
    let target = SummonRollActor {
        hp: w.actors[foe].battle.hp,
        agl: w.battle.accuracy.get(foe).copied().unwrap_or(0),
        stat_a,
        stat_b,
        ..Default::default()
    };
    let roster = w.party_roster_slot(usize::from(seat));
    let list = w.party.roster.members.get(roster)?.spell_list();
    let level = list.levels[list
        .ids
        .iter()
        .take(LIST_END)
        .position(|&id| id == spell)
        .unwrap_or(LIST_END)];
    let affinity = spell_affinity_pct(w, spell).min(255) as u8;
    let caster = w
        .battle
        .accuracy
        .get(usize::from(seat))
        .copied()
        .unwrap_or(0);
    let middle = [summon.agl / 2, target.agl / 4];
    let (atk, def) =
        summon_predamage_lazy(&summon, caster, &target, affinity, level, middle, || {
            summon.agl / 4
        });
    let power = w
        .tables
        .element_affinity
        .as_ref()
        .and_then(|a| a.summon_power_pct(roster as u8 + 1, creature.element))
        .unwrap_or(100);
    let finish = DamageFinish {
        predamage: atk.saturating_sub(def),
        attacker_slot: 7,
        defender_slot: 3 + (foe - n) as u8,
        attacker_element: creature.element,
        defender_resist: DefenderResist::default(),
        defender_guarding: false,
        enemy_defender_halve: shield_up(w),
        bypass_party_resist: false,
        summon_power_pct: power,
        floor_rand: 0,
    };
    Some(damage_finish_lazy(&finish, || 0).min(9999))
}

/// What the race has measured `seat`'s `kind` to take, if it has.
fn seen(w: &legaia_engine_core::world::World, seat: u8, kind: RaceKind) -> Option<u32> {
    let roster = w.party_roster_slot(usize::from(seat)) as u8;
    RACE_SEEN.with(|s| s.borrow().get(&(roster, kind)).copied())
}

/// Whether some other member has `item` committed this round.
fn committed_by_other(w: &legaia_engine_core::world::World, seat: u8, item: u8) -> bool {
    use legaia_engine_battle_loop::round_flow::PendingPartyAction;
    w.battle
        .round_flow
        .pending
        .iter()
        .enumerate()
        .any(|(i, p)| {
            i != usize::from(seat)
                && matches!(p, Some(PendingPartyAction::Item { item_id, .. }) if *item_id == item)
        })
}

fn racer(w: &legaia_engine_core::world::World, seat: u8) -> Option<Racer> {
    use legaia_engine_battle::spells::SpellEffect;
    use legaia_engine_menus::items::ItemEffect;
    let i = usize::from(seat);
    let a = &w.actors.get(i)?.battle;
    let roster = w.party_roster_slot(i);
    let character = legaia_engine_battle::battle_arts::character_for_slot(roster as u8);
    let miracle_len = legaia_art::MIRACLE_ARTS
        .iter()
        .find(|m| m.character == character)
        .map_or(9, |m| m.commands.len() as u32);
    let press_cost = u32::from(
        w.battle
            .swing_costs
            .get(roster)
            .copied()
            .unwrap_or([legaia_engine_battle::arts_command_input::FAVORED_COST; 4])
            .into_iter()
            .max()
            .unwrap_or(u16::MAX),
    );
    let base = u32::from(a.agl_base);
    let list = w.party.roster.members.get(roster)?.spell_list();
    let spells = list.ids[..(list.count as usize).min(list.ids.len())]
        .iter()
        .filter_map(|&id| {
            let d = w.tables.spell_catalog.get(id)?;
            match d.effect {
                SpellEffect::Damage { .. } => Some((
                    u32::from(d.mp_cost),
                    seen(w, seat, RaceKind::Spell(id)).or_else(|| spell_prior(w, seat, id))?,
                    id,
                )),
                _ => None,
            }
        })
        .collect();
    let bag: Vec<(u8, u32)> = w
        .party
        .inventory
        .iter()
        .filter(|(_, c)| **c > 0)
        .map(|(id, c)| (*id, u32::from(*c)))
        .collect();
    let usable = |id: u8| {
        w.tables
            .item_catalog
            .get(id)
            .filter(|e| e.usable_in_battle)
            .map(|e| e.effect)
    };
    let fury = bag
        .iter()
        .find(|(id, _)| matches!(usable(*id), Some(ItemEffect::ActionGauge)))
        .copied();
    let drink = bag
        .iter()
        .filter_map(|&(id, c)| match usable(id) {
            Some(ItemEffect::HealMp { amount }) => Some(((u32::from(amount), id), c)),
            _ => None,
        })
        .max();
    let card = (bag.iter().any(|(id, _)| *id == POINT_CARD_ID)
        && !committed_by_other(w, seat, POINT_CARD_ID))
    .then(|| (w.minigames.point_card.max(0) as u32).min(9999))
    .filter(|&s| s > 0);
    let atk = w.battle.attack.get(i).copied().map_or(0, u32::from);
    let boosted = w.battle.fury_boost.get(i).copied().flatten().is_some();
    Some(Racer {
        seat,
        armed: miracle_armed(w, seat),
        pool_now: u32::from(a.agl),
        pool_base: base,
        pool_boosted: (base * 7 / 5 + 8).min(0x120),
        boosted,
        press_cost,
        miracle_len,
        gauge: u32::from(a.spirit_gauge),
        price: u32::from(miracle_spirit_price(w, seat)),
        mp: u32::from(a.mp),
        spells,
        miracle: seen(w, seat, RaceKind::Miracle).unwrap_or(atk * MIRACLE_PER_ATK),
        press: seen(w, seat, RaceKind::Press).unwrap_or_else(|| race_press(w, seat)),
        fury,
        drink,
        card,
    })
}

fn state_of(r: &Racer) -> State {
    State {
        boosted: r.boosted,
        gauge: r.gauge,
        mp: r.mp,
        fury: r.fury.map_or(0, |(_, c)| c),
        drinks: r.drink.map_or(0, |(_, c)| c),
        card: r.card.is_some(),
    }
}

/// The rounds the race has left, this one included.
fn rounds_left(w: &legaia_engine_core::world::World) -> u32 {
    (FINISHER_MODE + 1).saturating_sub(u32::from(w.battle.monster_ai_state.mode_flags))
}

/// The attack Elixir in the bag: the single-stat one before the four-stat one.
fn attack_elixir(w: &legaia_engine_core::world::World) -> Option<u8> {
    use legaia_game_tables::item_effect::{StatItemEffect, StatTarget};
    let table = w.tables.item_effects.as_ref()?;
    w.party
        .inventory
        .iter()
        .filter(|(_, c)| **c > 0)
        .map(|(id, _)| *id)
        .filter(|&id| {
            w.tables
                .item_catalog
                .get(id)
                .is_some_and(|e| e.usable_in_battle)
        })
        .filter_map(|id| match table.stat_effect(id) {
            Some(StatItemEffect::BuffOneBattle(stats)) if stats.contains(&StatTarget::Attack) => {
                Some((stats.len(), id))
            }
            _ => None,
        })
        .min()
        .map(|(_, id)| id)
}

/// The ramp an attack Elixir adds to a strike: `x6/5` (`buff_ramp`).
const RAMP_GAIN: (u64, u64) = (1, 5);

/// What `seat`'s turn in the race goes to, and the total the plan behind it
/// expects to deal.
pub(super) fn race_choice(
    w: &legaia_engine_core::world::World,
    seat: u8,
) -> Option<(RaceAct, u64)> {
    let mode = u32::from(w.battle.monster_ai_state.mode_flags);
    let rounds = rounds_left(w);
    let r = racer(w, seat)?;
    let (own, act, _) = best_plan(&r, &state_of(&r), 0, mode, rounds);
    let mut choice = (act?, own);
    // An attack Elixir on another member: what it adds to that member's
    // strikes after this round, against what this turn would have dealt.
    if let Some(elixir) = attack_elixir(w).filter(|_| rounds > 1) {
        let n = w.party.party_count.clamp(1, 3);
        // The giver's turn spent: its plan from the next round on.
        let (after, _, _) = best_plan(&r, &state_of(&r), 1, mode, rounds);
        for m in (0..n).filter(|&m| m != seat && w.actors[usize::from(m)].battle.hp > 0) {
            let Some(mr) = racer(w, m) else { continue };
            let (_, _, strikes) = best_plan(&mr, &state_of(&mr), 0, mode, rounds);
            let total = after + strikes * RAMP_GAIN.0 / RAMP_GAIN.1;
            if total > choice.1 {
                choice = (RaceAct::Item(elixir, m), total);
            }
        }
    }
    Some(choice)
}

/// What a race action of `seat`'s, committed as `p`, deals as.
pub(super) fn race_kind(
    w: &legaia_engine_core::world::World,
    seat: u8,
    p: &legaia_engine_battle_loop::round_flow::PendingPartyAction,
) -> Option<(RaceKind, u32)> {
    use legaia_engine_battle_loop::round_flow::PendingPartyAction;
    match p {
        PendingPartyAction::Spell { spell_id, .. } => Some((RaceKind::Spell(*spell_id), 1)),
        PendingPartyAction::Art { sequence, .. } => {
            let roster = w.party_roster_slot(usize::from(seat));
            let character = legaia_engine_battle::battle_arts::character_for_slot(roster as u8);
            let miracle = legaia_art::MIRACLE_ARTS
                .iter()
                .find(|m| m.character == character)
                .is_some_and(|m| {
                    m.commands.len() == sequence.len()
                        && m.commands
                            .iter()
                            .zip(sequence)
                            .all(|(c, &b)| c.as_byte() == b)
                })
                && miracle_armed(w, seat);
            if miracle {
                Some((RaceKind::Miracle, 1))
            } else {
                Some((RaceKind::Press, (sequence.len() as u32).max(1)))
            }
        }
        _ => None,
    }
}

/// Records one race action's damage: `dmg` over `count` of `kind`.
pub(super) fn race_record(roster: u8, kind: RaceKind, count: u32, dmg: u32) {
    RACE_SEEN.with(|s| {
        s.borrow_mut().insert((roster, kind), dmg / count.max(1));
    });
}

/// What `seat`'s turn is worth swung, for choosing who spends a turn on a
/// heal: the most a damage kind of its took this battle ([`DEALT`]), or, past
/// that, its Miracle where the pool and the gauge pay for it, else the presses
/// the pool pays for. A member that has healed every round has measured
/// nothing, and read off [`DEALT`] alone it was the party's "weakest" swing
/// and the heal stayed its turn: a Fury-boosted Vahn spent all of Zora's
/// fight (`taiku` P2[19]) on Spoons and items while Gala swung for 600.
pub(super) fn expected_turn(w: &legaia_engine_core::world::World, seat: u8) -> u32 {
    let measured = DEALT.with(|d| {
        d.borrow()
            .iter()
            .filter(|((m, _), _)| *m == seat)
            .map(|(_, &v)| v)
            .max()
            .unwrap_or(0)
    });
    let Some(r) = racer(w, seat) else {
        return measured;
    };
    let estimate = if r.armed && r.pool_now >= r.press_cost * r.miracle_len && r.gauge >= r.price {
        r.miracle
    } else {
        (r.pool_now / r.press_cost.max(1)).min(9) * r.press
    };
    measured.max(estimate)
}

/// Whether `seat`'s turn is the stance that pays for a Miracle Art on the next:
/// its own pool is short of the nine presses, the pool a Spirit turn leaves
/// (`agl * 7/5 + 8`, at most `0x120`, `FUN_801D88CC`) is not, the gauge will hold
/// the price, and the Miracle takes more than two turns of plain presses. The
/// stance halves the round it is held through, so the pair costs nothing over
/// two strings: Vahn's Miracle took about 2200 off Zora where a string took 500.
pub(super) fn charges_miracle(w: &legaia_engine_core::world::World, seat: u8) -> bool {
    if !boss_fight(w) || solo_duel(w) || racing_a_finisher(w) || shield_up(w) {
        return false;
    }
    let Some(r) = racer(w, seat) else {
        return false;
    };
    let need = r.press_cost * r.miracle_len;
    let string = (r.pool_now / r.press_cost.max(1)).min(9) * r.press;
    r.armed
        && !r.boosted
        && r.pool_now < need
        && r.pool_boosted >= need
        && (r.gauge + STANCE_INCOME).min(GAUGE_CAP) >= r.price
        && r.miracle > 2 * string
}

/// Whether `seat` leaves this round's heal to a member still to commit whose
/// turn is worth well under its own ([`expected_turn`]): in a boss fight with
/// allies, the heavy hitter swings and the light one heals.
pub(super) fn heal_delegated(w: &legaia_engine_core::world::World, seat: u8) -> bool {
    if !boss_fight(w) || solo_duel(w) {
        return false;
    }
    let n = w.party.party_count.clamp(1, 3) as usize;
    let mine = expected_turn(w, seat);
    (0..n).any(|j| {
        j != usize::from(seat)
            && can_act(w, j)
            && w.battle
                .round_flow
                .pending
                .get(j)
                .is_some_and(Option::is_none)
            && expected_turn(w, j as u8) * 3 < mine * 2
    })
}
