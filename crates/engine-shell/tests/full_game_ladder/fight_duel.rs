//! The Delilas duels (`nilboa`): one member alone against a foe of about six
//! times its HP, whose special falls on every third round. [`duel_choice`]
//! plans the member's turn the way [`race_choice`] plans a race's: off what
//! each of the foe's rounds has cost and what each of the member's own turns
//! has taken.

use super::*;
use legaia_engine_core::world::World;

/// What a duellist does with its turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DuelAct {
    Stance,
    /// A heal, an Elixir, a Fury Boost or the Point Card, from the bag.
    Item(u8),
    /// A heal or a damage spell.
    Cast(u8),
    Swing,
}

/// One finished round of a duel.
#[derive(Clone, Copy, Debug)]
struct DuelRound {
    /// The member stood in the Spirit stance.
    guarded: bool,
    /// A Delilas special was due.
    special: bool,
    loss: u32,
}

thread_local! {
    static LOG: std::cell::RefCell<Vec<DuelRound>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Whether the round under way is a special's.
    static SPECIAL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The foe's HP and the member's damage kind at the last command window.
    static TURN: std::cell::Cell<(u32, Option<DuelKind>)> =
        const { std::cell::Cell::new((0, None)) };
    /// Per kind of turn: what its turns have taken off the foe, and how many.
    static TAKEN: std::cell::RefCell<BTreeMap<DuelKind, (u32, u32)>> =
        const { std::cell::RefCell::new(BTreeMap::new()) };
}

/// A damage turn, as its take is remembered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum DuelKind {
    Miracle,
    /// Any other entry.
    Entry,
    Spell(u8),
}

/// Whether this is a duel with a Delilas sibling ([`delilas_special_due`]).
pub(super) fn delilas_duel(w: &World) -> bool {
    solo_duel(w) && boss_monster_id(w).is_some_and(|id| (0xA2..=0xA4).contains(&id))
}

/// A fight opens.
pub(super) fn duel_reset() {
    LOG.with(|l| l.borrow_mut().clear());
    TAKEN.with(|t| t.borrow_mut().clear());
    SPECIAL.with(|s| s.set(false));
    TURN.with(|t| t.set((0, None)));
}

/// The member's commit this round.
pub(super) fn duel_commit(
    w: &World,
    p: &legaia_engine_battle_loop::round_flow::PendingPartyAction,
) {
    if !delilas_duel(w) {
        return;
    }
    let kind = match race_kind(w, 0, p) {
        Some((RaceKind::Miracle, _)) => Some(DuelKind::Miracle),
        Some((RaceKind::Spell(id), _)) => Some(DuelKind::Spell(id)),
        Some(_) => Some(DuelKind::Entry),
        None => None,
    };
    TURN.with(|t| t.set((t.get().0, kind)));
}

/// A command window opens: the round behind it cost the member `loss`.
pub(super) fn duel_round(w: &World, guarded: bool, loss: u32) {
    if !delilas_duel(w) {
        return;
    }
    let foe = foe_hp(w);
    let (was, kind) = TURN.with(|t| t.replace((foe, None)));
    let special = SPECIAL.with(|s| s.replace(delilas_special_due(w)));
    if was == 0 {
        return;
    }
    LOG.with(|l| {
        l.borrow_mut().push(DuelRound {
            guarded,
            special,
            loss,
        })
    });
    if let Some(kind) = kind {
        TAKEN.with(|t| {
            let mut t = t.borrow_mut();
            let e = t.entry(kind).or_insert((0, 0));
            *e = (e.0 + was.saturating_sub(foe), e.1 + 1);
        });
    }
}

fn foe_hp(w: &World) -> u32 {
    w.actors
        .iter()
        .skip(1)
        .map(|a| u32::from(a.battle.hp))
        .sum()
}

/// What the foe's rounds cost: the worst and the mean unguarded round, and the
/// worst guarded special. Until one is seen, the figures the three siblings
/// deal a level-30 member: about 430 and 300, and three tenths of its HP. The
/// stance is what a special is always met in.
fn round_costs(w: &World) -> (u32, u32, u32) {
    const WORST: u32 = 430;
    const MEAN: u32 = 300;
    let max = u32::from(w.actors[0].battle.max_hp);
    LOG.with(|l| {
        let l = l.borrow();
        let open: Vec<u32> = l
            .iter()
            .filter(|r| !r.guarded && !r.special)
            .map(|r| r.loss)
            .collect();
        let n = open.len() as u32;
        let (worst, mean) = if n == 0 {
            (WORST, MEAN)
        } else {
            let top = open.iter().copied().max().unwrap_or(0) * 11 / 10;
            // A round's size follows its swing count: a few say little yet.
            let prior = if n < 4 { WORST } else { 0 };
            (top.max(prior), (open.iter().sum::<u32>() + MEAN) / (n + 1))
        };
        let special = l
            .iter()
            .filter(|r| r.guarded && r.special)
            .map(|r| r.loss * 11 / 10)
            .max()
            .unwrap_or(max * 3 / 10);
        (worst, mean, special)
    })
}

/// A turn of `kind`'s expected take: the mean of what it has taken, blocked
/// strings included, over a prior of `prior` counted once.
fn expected(kind: DuelKind, prior: u32) -> u32 {
    let (sum, n) = TAKEN
        .with(|t| t.borrow().get(&kind).copied())
        .unwrap_or((0, 0));
    (sum + prior) / (n + 1)
}

/// What a swing is worth now, and its kind.
fn swing(w: &World) -> u32 {
    const MIRACLE: u32 = 1700;
    // A typist keeps its Spirit for the Miracle and swings Low for nothing; a
    // member whose pool never types one spends it on the longest Arts entry.
    const PLAIN: u32 = 800;
    const ARTS: u32 = 1250;
    if miracle_ready(w, 0) && w.actors[0].battle.spirit_gauge >= miracle_spirit_price(w, 0) {
        expected(DuelKind::Miracle, MIRACLE)
    } else {
        expected(
            DuelKind::Entry,
            if miracle_ready(w, 0) { PLAIN } else { ARTS },
        )
    }
}

/// The spells the member can pay for, with their effects.
fn castable(w: &World) -> Vec<(u8, legaia_engine_battle::spells::SpellEffect)> {
    let Some(m) = w.party.roster.members.get(w.party_roster_slot(0)) else {
        return Vec::new();
    };
    let list = m.spell_list();
    list.ids[..(list.count as usize).min(list.ids.len())]
        .iter()
        .filter_map(|&id| {
            let d = w.tables.spell_catalog.get(id)?;
            (u32::from(d.mp_cost) <= u32::from(w.actors[0].battle.mp))
                .then(|| (id, d.effect.clone()))
        })
        .collect()
}

/// The heal worth the turn at `hp`, when one leaves the member well up on the
/// round it costs: the spell ahead of the bag, the smallest item that reaches
/// `want`, else the largest.
fn heal(w: &World, hp: u32, want: u32, mean: u32) -> Option<DuelAct> {
    use legaia_engine_battle::spells::SpellEffect;
    // A cast restores about this many times its catalog amount at level 30.
    const PER_AMOUNT: (u32, u32) = (14, 5);
    let max = u32::from(w.actors[0].battle.max_hp);
    let worth = |r: u32| r.min(max - hp.min(max)) >= mean + max / 8;
    let spells = castable(w).into_iter().filter_map(|(id, e)| match e {
        SpellEffect::HealAll { amount } | SpellEffect::Heal { amount } => Some((
            u32::from(amount) * PER_AMOUNT.0 / PER_AMOUNT.1,
            0u8,
            DuelAct::Cast(id),
        )),
        _ => None,
    });
    let items = w
        .party
        .inventory
        .iter()
        .filter(|(_, c)| **c > 0)
        .filter(|(id, _)| {
            w.tables
                .item_catalog
                .get(**id)
                .is_some_and(|e| e.usable_in_battle)
        })
        .filter_map(|(&id, _)| Some((item_restore(w, id, 0, hp)?, id, DuelAct::Item(id))));
    let all: Vec<(u32, u8, DuelAct)> = spells.chain(items).filter(|&(r, ..)| worth(r)).collect();
    let key = |&(r, id, act): &(u32, u8, DuelAct)| (!matches!(act, DuelAct::Cast(_)), r, id);
    all.iter()
        .filter(|&&(r, ..)| (hp + r).min(max) >= want.min(max))
        .min_by_key(|c| key(c))
        .or_else(|| all.iter().max_by_key(|&&(r, id, _)| (r, id)))
        .map(|&(.., act)| act)
}

/// The largest MP item among `bag`, for a member that knows Spoon and cannot
/// pay for it: a Magic Fruit is four of them.
fn mp_for_a_heal(w: &World, bag: impl Iterator<Item = u8>) -> Option<u8> {
    use legaia_engine_battle::spells::SpellEffect;
    use legaia_engine_menus::items::ItemEffect;
    const SPOON: u16 = 200;
    let m = w.party.roster.members.get(w.party_roster_slot(0))?;
    let list = m.spell_list();
    list.ids[..(list.count as usize).min(list.ids.len())]
        .iter()
        .filter_map(|&id| w.tables.spell_catalog.get(id))
        .find(|d| {
            matches!(d.effect, SpellEffect::HealAll { amount } if amount >= SPOON)
                && u16::from(d.mp_cost) > w.actors[0].battle.mp
        })?;
    bag.filter_map(|id| match w.tables.item_catalog.get(id)? {
        e if !e.usable_in_battle => None,
        e => match e.effect {
            ItemEffect::HealMp { amount } => Some((amount, id)),
            _ => None,
        },
    })
    .max()
    .map(|(_, id)| id)
}

/// The duellist's turn.
///
/// The foe's cycle is three rounds, its special on the third, and a heal may
/// land behind the foe's own swing. So an open turn (a swing, a cast, a drink)
/// is taken only from HP that still meets the next heal: ahead of the special,
/// this round's worst, the guarded special and a mean round after it; on the
/// round behind it, two of the worst. Below that the member heals, if a heal
/// gains on the round it costs; a bag of Healing Leaves does not, and the
/// member then swings while it stands.
///
/// An open turn goes on the preparations first, then on whatever takes the
/// most: the Point Card, a Miracle Art the gauge pays for, a spell, or the
/// entry. The sibling may block a whole string (the block roll,
/// `docs/subsystems/battle-formulas.md`) and never a spell.
pub(super) fn duel_choice(w: &World, refused: bool) -> Option<DuelAct> {
    use legaia_engine_battle::spells::SpellEffect;
    if !delilas_duel(w) {
        return None;
    }
    if delilas_special_due(w) {
        return Some(DuelAct::Stance);
    }
    let hp = u32::from(w.actors[0].battle.hp);
    let (worst, mean, special) = round_costs(w);
    let ahead = w.battle.monster_ai_state.mode_flags % 3 == 1;
    let spare = u32::from(w.actors[0].battle.max_hp) / 10;
    let line = spare
        + if ahead {
            worst + special + mean
        } else {
            worst * 2
        };
    let spell = castable(w)
        .into_iter()
        .filter(|_| !refused)
        .filter(|(_, e)| matches!(e, SpellEffect::Damage { .. }))
        .filter_map(|(id, _)| {
            let prior = spell_prior(w, 0, id)?;
            Some((expected(DuelKind::Spell(id), prior), id))
        })
        .max();
    let best = swing(w).max(spell.map_or(0, |(v, _)| v));
    // The kill needs only this round, with the string's odd blocked beat.
    let kill = best * 4 / 5 >= foe_hp(w) && hp > worst;
    if hp <= line
        && !kill
        && let Some(act) = heal(w, hp, line + mean, mean)
        && !(refused && matches!(act, DuelAct::Cast(_)))
    {
        return Some(act);
    }
    let bag = || {
        w.party
            .inventory
            .iter()
            .filter(|(_, c)| **c > 0)
            .map(|(id, _)| *id)
    };
    // Nothing left that heals enough, and a group heal the MP falls short of.
    if hp <= line
        && !kill
        && let Some(id) = mp_for_a_heal(w, bag())
    {
        return Some(DuelAct::Item(id));
    }
    if !kill
        && let Some((id, _)) =
            wanted_fury_item(w, bag(), 0).or_else(|| wanted_power_item(w, bag(), 0))
    {
        return Some(DuelAct::Item(id));
    }
    let card = (w.minigames.point_card.max(0) as u32).min(9999);
    if card > best && bag().any(|id| id == POINT_CARD_ID) {
        return Some(DuelAct::Item(POINT_CARD_ID));
    }
    if attack_refused(w, 0) && spell.is_none() {
        return Some(DuelAct::Stance);
    }
    match spell {
        Some((v, id)) if v == best && v > 0 => Some(DuelAct::Cast(id)),
        _ => Some(DuelAct::Swing),
    }
}

/// The plan behind a [`duel_choice`], for `LEGAIA_FGL_TRACE`.
pub(super) fn trace_duel(w: &World, act: DuelAct) {
    thread_local! {
        static SAID: std::cell::Cell<(u32, u32)> = const { std::cell::Cell::new((u32::MAX, 0)) };
    }
    let at = (
        u32::from(w.battle.monster_ai_state.mode_flags),
        foe_hp(w) ^ (u32::from(w.actors[0].battle.hp) << 16),
    );
    if std::env::var_os("LEGAIA_FGL_TRACE").is_none() || SAID.with(|s| s.replace(at)) == at {
        return;
    }
    let spells: Vec<(u8, Option<u32>)> = castable(w)
        .into_iter()
        .map(|(id, _)| (id, spell_prior(w, 0, id)))
        .collect();
    eprintln!(
        "    [duel] {act:?} hp {} costs {:?} swing {} spd/atk {:?} {:?} spells {spells:?} taken {:?}",
        w.actors[0].battle.hp,
        round_costs(w),
        swing(w),
        (w.battle.speed[0], w.battle.attack[0]),
        (w.battle.speed[1], w.battle.attack[1]),
        TAKEN.with(|t| t.borrow().clone()),
    );
}

/// A turn's worth is the mean of its takes, the blocked string's zero among
/// them, with the prior counted once.
#[test]
fn a_blocked_string_lowers_what_the_next_is_worth() {
    duel_reset();
    assert_eq!(expected(DuelKind::Entry, 1250), 1250);
    TAKEN.with(|t| t.borrow_mut().insert(DuelKind::Entry, (1950, 2)));
    assert_eq!(expected(DuelKind::Entry, 1250), (1950 + 1250) / 3);
    assert_eq!(expected(DuelKind::Spell(0x90), 2100), 2100);
    duel_reset();
    assert_eq!(expected(DuelKind::Entry, 1250), 1250);
}
