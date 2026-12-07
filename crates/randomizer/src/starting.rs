//! What a New Game's bag starts with past the original Healing Leaf: the
//! convenience items, the explicit extras and the random consumables, with
//! their ids, default counts and draw. The patcher writes the plan into the
//! executable's seed code; the engine's run rules add it at the New Game.

use crate::rng::SplitMix64;

/// Item id of Door of Wind (the warp consumable).
pub const DOOR_OF_WIND_ID: u8 = 0x89;

/// Item id of Incense (the encounter-rate consumable).
pub const INCENSE_ID: u8 = 0x8A;

/// Default Door of Wind stack seeded when the toggle is enabled without an
/// explicit count. Door of Wind is consumed per warp, so a small stack keeps it
/// useful for a while without the GameShark "99 in one slot" overkill; the user
/// can override it.
pub const DOOR_OF_WIND_COUNT: u8 = 10;

/// Default Incense stack seeded when the toggle is enabled without an explicit
/// count. Like Door of Wind, Incense is consumed per use, so a modest stack is a
/// convenience without trivializing exploration; the user can override it.
pub const INCENSE_COUNT: u8 = 10;

/// Item id of the Speed Chain accessory ("Wearer always gets the first turn").
/// An accessory ("Goods"), not a consumable, but the owned-item list is a single
/// ordered `(id, count)` array shared by every category (see the module docs), so
/// it seeds exactly like Door of Wind.
pub const SPEED_CHAIN_ID: u8 = 0xD1;

/// Item id of the Chicken Heart accessory ("Increases the successful-escape
/// rate"). Not to be confused with the Chicken King, which guarantees escape.
pub const CHICKEN_HEART_ID: u8 = 0xF4;

/// Item id of the Good Luck Bell accessory. It carries the **Low Encounter**
/// passive (index `0x3C`), whose own SCUS description reads "Decrease encounter
/// rate": `FUN_801D9E1C` halves the encounter rate with a single `srl ,1` at
/// `0x801da1dc`. Nothing about it touches item drops - that is `0x31` "Items
/// Up" on the Bronze Book, and conflating the two is what an earlier revision
/// of this comment did.
pub const GOOD_LUCK_BELL_ID: u8 = 0xFC;

/// Default stack seeded for each accessory convenience toggle when it is enabled
/// without an explicit count. Accessories are equip-once goods (not consumed), so
/// one is the natural default.
pub const ACCESSORY_SEED_COUNT: u8 = 1;

/// Maximum stack the game holds in one inventory slot. A seeded Door-of-Wind
/// count is clamped to this (the count byte is written raw, so a larger value
/// would either overflow the display or be capped by the bag anyway).
pub const MAX_ITEM_STACK: u8 = 99;

/// Default `(min, max)` random count for each seeded item (inclusive). Modest,
/// so a random start is helpful without trivializing the early game; vanilla
/// seeds five Healing Leaves.
pub const DEFAULT_COUNT_RANGE: (u8, u8) = (1, 5);

/// What the New Game starting seed should set, beyond the vanilla Healing Leaf.
///
/// Not `Copy`: [`extra_items`] is a `Vec`. Pass by reference (the plan / apply
/// API takes `&StartingSeedOptions`).
///
/// [`extra_items`]: Self::extra_items
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StartingSeedOptions {
    /// Number of random consumables to reroll the starting bag to. `0` keeps
    /// the vanilla Healing Leaf base (so the convenience toggles stay additive).
    pub random_items: usize,
    /// How many Door of Wind to seed into the starting bag. `0` = off; any
    /// positive count seeds one slot of Door of Wind, clamped to
    /// [`MAX_ITEM_STACK`]. (The CLI / web default when the toggle is enabled is
    /// [`DOOR_OF_WIND_COUNT`].)
    pub door_of_wind: u8,
    /// How many Incense to seed into the starting bag. `0` = off; any positive
    /// count seeds one slot of Incense, clamped to [`MAX_ITEM_STACK`]. (The CLI /
    /// web default when the toggle is enabled is [`INCENSE_COUNT`].)
    pub incense: u8,
    /// How many Speed Chain accessories to seed into the starting bag. `0` = off;
    /// clamped to [`MAX_ITEM_STACK`]. (CLI / web default when enabled:
    /// [`ACCESSORY_SEED_COUNT`].)
    pub speed_chain: u8,
    /// How many Chicken Heart accessories to seed. `0` = off (see [`speed_chain`]).
    ///
    /// [`speed_chain`]: Self::speed_chain
    pub chicken_heart: u8,
    /// How many Good Luck Bell accessories to seed. `0` = off (see [`speed_chain`]).
    ///
    /// [`speed_chain`]: Self::speed_chain
    pub good_luck_bell: u8,
    /// Preset the all-towns visited-towns bitmask so Door of Wind can warp to
    /// every destination from the start.
    pub all_warps: bool,
    /// Explicit `(item_id, count)` slots to seed into the starting bag, on top
    /// of the convenience toggles. Additive - like the toggles, these are
    /// seeded into the "forced" prefix that always survives the capacity clamp,
    /// and their ids are excluded from the random reroll so they're never
    /// duplicated. Each `count` is clamped to [`MAX_ITEM_STACK`]; an entry with
    /// id `0` (the no-item sentinel) or count `0` is dropped, and a duplicate id
    /// (already a convenience item or an earlier `extra_items` entry) is skipped
    /// so every slot is distinct. The id space is the full 256-id item table
    /// (consumables, equipment, AND accessories all live in the one owned-item
    /// list - see the module docs), so any item or accessory can be requested.
    /// Slots beyond the direct-seed capacity overflow into the script-injection
    /// path (the patcher's `starting_bag`) like any other bag item.
    pub extra_items: Vec<(u8, u8)>,
}

impl StartingSeedOptions {
    /// `true` when the seed should be rewritten at all (any toggle is set).
    pub fn is_active(&self) -> bool {
        self.random_items > 0
            || self.door_of_wind > 0
            || self.incense > 0
            || self.speed_chain > 0
            || self.chicken_heart > 0
            || self.good_luck_bell > 0
            || self.all_warps
            || self
                .extra_items
                .iter()
                .any(|&(id, count)| id != 0 && count > 0)
    }
}

/// The consumable item-id pool starting items are drawn from: the contiguous
/// block from Healing Leaf (`0x77`) through Wonder Elixir (`0x8e`) in the
/// retail item-name table - restoratives, cures, Phoenix, Waters, Doors,
/// Incense, and Elixirs. Everything below `0x77` is equipment and everything
/// above `0x8e` is magic books / quest / key items, none of which belong on the
/// consumable inventory page this seed writes to directly.
pub const STARTING_ITEM_POOL: &[u8] = &[
    0x77, 0x78, 0x79, 0x7a, 0x7b, 0x7c, 0x7d, 0x7e, 0x7f, 0x80, 0x81, 0x82, 0x83, 0x84, 0x85, 0x86,
    0x87, 0x88, 0x89, 0x8a, 0x8b, 0x8c, 0x8d, 0x8e,
];

/// Plan `n` random starting consumables, excluding any id in `exclude` and
/// clamped to `cap` and the pool size. The shuffle + per-item count RNG draws are identical
/// regardless of `cap`, so a larger `cap` simply extends the same sequence - the
/// first `min(small_cap, …)` items match a smaller-`cap` call exactly. This lets
/// the script-injection path (`plan_full_bag`) plan a bag beyond the 7-slot
/// direct-seed cap whose prefix still equals what `plan_seed` seeds directly.
pub fn plan_random_items_capped(seed: u64, n: usize, exclude: &[u8], cap: usize) -> Vec<(u8, u8)> {
    let mut rng = SplitMix64::new(seed ^ 0x5247_4E49_5453_5452); // "RGNITSTR"-ish salt
    let mut pool: Vec<u8> = STARTING_ITEM_POOL
        .iter()
        .copied()
        .filter(|id| !exclude.contains(id))
        .collect();
    rng.shuffle(&mut pool);
    let (lo, hi) = DEFAULT_COUNT_RANGE;
    let span = (hi - lo) as usize + 1;
    pool.into_iter()
        .take(n.min(cap))
        .map(|id| (id, lo + rng.below(span) as u8))
        .collect()
}

/// The **forced** starting-bag items in slot order: the enabled convenience
/// toggles (Door of Wind, Incense, then the Speed Chain / Chicken Heart / Good
/// Luck Bell accessories) followed by the user's explicit [`StartingSeedOptions::extra_items`].
///
/// Each entry's count is clamped to [`MAX_ITEM_STACK`]; entries with id `0` (the
/// no-item sentinel) or count `0` are dropped, and a duplicate id is skipped so
/// every returned slot is distinct. These items are seeded first by both
/// `plan_seed` and `plan_full_bag` so they survive the capacity clamp, and
/// their ids are excluded from the random reroll. Factoring this into one helper
/// keeps the direct seed an exact prefix of the full bag (the invariant
/// `overflow_bag` relies on).
pub fn forced_items(opts: &StartingSeedOptions) -> Vec<(u8, u8)> {
    let convenience = [
        (DOOR_OF_WIND_ID, opts.door_of_wind),
        (INCENSE_ID, opts.incense),
        (SPEED_CHAIN_ID, opts.speed_chain),
        (CHICKEN_HEART_ID, opts.chicken_heart),
        (GOOD_LUCK_BELL_ID, opts.good_luck_bell),
    ];
    let mut items: Vec<(u8, u8)> = Vec::new();
    for &(id, count) in convenience.iter().chain(opts.extra_items.iter()) {
        let count = count.min(MAX_ITEM_STACK);
        if id != 0 && count > 0 && !items.iter().any(|&(seen, _)| seen == id) {
            items.push((id, count));
        }
    }
    items
}
