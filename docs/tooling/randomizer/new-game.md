# Randomizer: the new game

Part of [the randomizer / disc patcher](../randomizer.md): starting items, starting-bag toggles and starting level.

## Starting items

`--starting-items N` starts a New Game with `N` random consumables instead of the retail bag,
which holds one item, Healing Leaf (`0x77`) ×5. `0` keeps the retail bag. The read-only
`starting-items` command shows the current bag.

There is no starting-inventory table to edit. The new-game data-init `FUN_80034A6C` builds the bag
in code: an `addiu`/`sb` pair writes `inventory[0] = (0x77, 5)` into the live consumable bag at
`0x80085958` (`SC + 0x1818`; see [new-game-table.md](../../formats/new-game-table.md)). The option
therefore rewrites that code. The 40-byte region at `0x80034b04` can be reused, because besides
the seed it holds a 6-instruction loop that zeroes the 512 bytes below the inventory, and both
callers of `FUN_80034A6C` have already cleared the whole `SC[0..0x1a18)` block with `memset`.

`apply::randomize_starting_items` picks `N` distinct consumables with small random counts. A slot
is two contiguous bytes `[id][count]`, so two instructions seed it:
`addiu $v0, (count<<8)|id; sh $v0, (0x1818 + 2k)($s0)`. The region's ten instructions give five
slots, and the adjacent region that `--all-warps` uses gives two more when that option is off. The
limit is therefore seven items, or five with `--all-warps`. The slots of the two regions are
contiguous in the inventory array, so a decode replays them as one run.

The patch is the same size as the original code and is applied through `patch_named_file`, like
the steal table. The random pool is the contiguous consumable block `0x77..=0x8e` (Healing Leaf …
Wonder Elixir), because the write goes directly into the consumable page and bypasses the engine's
id-routing add function.

<a id="beyond-the-seven-slot-cap---opening-scene-give_item-injection"></a>

### More than seven items

When the bag holds more items than the direct seed can (the toggles below plus the random fill),
the rest are granted by the opening scene, in the way that a treasure chest grants an item. A run
of `GIVE_ITEM` field-VM ops (`0x39`, `[0x39, id]`) is added to `town01`'s entry script. The "found
X!" text is a separate `0xC2` token, so these grants show no message.

The entry script runs on every scene load, so the block is guarded by a persistent story flag (the
`0x50` SET / `0x70` TEST bank at `0x80085758`): it tests the flag, skips the block if it is set,
and otherwise grants the items and sets it. `apply::apply_starting_bag` emits the block
(`starting_bag::guarded_grant_block`), inserts it at the script's first opcode with
`man_edit::apply_insertions` (the relocation that the door randomizer uses), recompresses the MAN
in place and updates the descriptor's size word. `starting_items::overflow_bag` computes the items
past the limit, so the direct seed and the block together give the full bag without a duplicate or
a gap (unit-tested).

The disc-gated `starting_bag_real` oracle round-trips the injected bytecode. The grant itself
needs a boot test: the guard bit `0xD70` is in the high end of the saved bitfield, which retail
does not use, but it is not proven free at runtime. It is a constant that can be changed.

## Starting-bag convenience toggles

These options add chosen items to the starting bag, mainly for fast travel and testing:

| Option | Item | Default count |
|---|---|---|
| `--door-of-wind [N]` | Door of Wind (`0x89`), which teleports to any town already visited | 10 |
| `--incense [N]` | Incense (`0x8A`), which suppresses random encounters for a window of walk ticks | 10 |
| `--speed-chain [N]` | the Speed Chain accessory (`0xD1`) | 1 |
| `--chicken-heart [N]` | the Chicken Heart accessory (`0xF4`) | 1 |
| `--good-luck-bell [N]` | the Good Luck Bell accessory (`0xFC`) | 1 |
| `--start-with ID[:COUNT],…` | any items by id | 1 |

`N` runs from 1 to 99, and the default applies when the flag is given without a number.

All of these add to each other. The retail Healing Leaf ×5 is kept unless `--starting-items`
replaces it with random items. The chosen items are seeded first and the random fill takes the
slots that remain, without repeating any of them, up to the seven-slot limit (five with
`--all-warps`); the rest go through the [opening-scene grant](#more-than-seven-items).

Accessories are seeded like consumables, because the owned-item list is a single ordered
`(id, count)` array that the menu filters into its Items, Goods and Key tabs. A real end-game save
holds all three accessories in that list as plain pairs.

### Explicit items

`--start-with` takes comma-separated `id[:count]` entries (id decimal or `0xHH`, count clamped to
99), for example `--start-with 0x89:10,0xd1,154:3`. The random fill is limited to consumables, but
this list takes any id, including weapons and armor. The picks are seeded after the toggles in the
order given. An id that a toggle or an earlier pick already seeded is skipped, and an entry with
id `0` or count `0` is dropped. The options are carried in `StartingSeedOptions::extra_items`.

### All warps

`--all-warps` sets the "visited towns" bitmask, so Door of Wind can go anywhere from the start.
The bitmask is a 32-bit story flag at `0x8008575C` (`SC + 0x161C`), and the values are the two
halfwords that the well-known "Access All Towns" GameShark code writes (`0x8008575C = 0xF77F`,
`0x8008575E = 0xF8FF`).

It is in the story-flag block (`SC + 0x14C0..0x16C0`), which the New Game `memset` clears, so the
seed code can preset it like the inventory. The preset uses a second reusable region of
`FUN_80034A6C`, `0x80034adc..0x80034aeb`: four `sw $zero` stores into `SC` words that the caller
has already zeroed. That region holds either the bitmask or inventory slots 6–7, which is why
`--all-warps` lowers the limit to five items. Both forms use `$v1`, because `$v0` carries a live
`0x2dc0` constant that is stored to `DAT_80073ef8` just below. The zero loop in the inventory
region would clear `SC+0x161C` again, but it is always overwritten when the seed is rewritten.
`region_unlocks_all_warps` / `scus_unlocks_all_warps` read the bitmask back, and
`StartingInventory::from_scus` replays both regions to recover the full bag.

### Tests and the port

The port's engine seeds every chosen item through `World::seed_starting_inventory`, like any other
starting item, and the runtime oracle covers it. The disc round trips are
`incense_round_trips_on_disc`, `accessories_round_trip_on_disc` and
`door_of_wind_and_all_warps_round_trip_on_disc`. The port has no Door of Wind warp menu, so the
all-warps bitmask is checked on the disc only; it matches the user-verified GameShark write byte
for byte.

## Starting level

`--starting-level N` (a dropdown in the browser) starts a New Game with the party at level `N`,
from 2 to 14. `0` and `1` keep the retail start. The web "Balanced" preset uses level 5 and "Full
Chaos" level 10, because Chaos randomizes monster stats and draws encounters from the whole world,
so the first region can hold an over-levelled fight. "Vanilla" and "Item Shuffle" leave it off.

A New Game seeds the live record of each party member
([save-record.md](../../formats/save-record.md),
[new-game-table.md](../../formats/new-game-table.md)). A level-`N` start needs four of its values
to agree, and `apply::apply_starting_level` sets them with same-size edits of `SCUS_942.54`:

| Record field | Set to |
|---|---|
| displayed level `+0x130` | `N` |
| experience `+0x0` | the midpoint of level `N`'s XP band |
| next-level threshold `+0x4` | the experience needed for `N+1` |
| stats, from the party template | the growth curve's values at level `N` |

The displayed level is its own field; a New Game does not derive it from experience (confirmed by
booting a patched disc).

1. **Level.** The seed routine's loop writes the level into every roster slot, so the edit changes
   its literal and stores to `+0x130 = N` (packed `addiu $v0, (1<<8)|N; sh $v0, 0x6f8($s0); nop`,
   which keeps the magic-rank byte `+0x131` at 1).
2. **Experience.** The midpoint is taken between the disc's own thresholds for `N` and `N+1`
   (`legaia_game_tables::level_up_tables::xp_thresholds_from_scus`). The seed routine does not
   write `+0x0`, so one `addiu $t0, midpoint` (at `0x800560FC`, the old Terra threshold store)
   feeds three `sw $t0, <+0x0>($s0)` stores at `0x80056100` / `0x80056108` / `0x80056118` (the old
   Noa and Gala threshold literals and a redundant `lui $at`), for Vahn `0x5c8`, Noa `0x9dc` and
   Gala `0xdf0`. The value must fit a positive `imm16` (`<= 0x7FFF`), which limits the level to
   14. All three need it: with only the lead seeded, Noa would have experience `0` and Gala the
   level-1 threshold of `140`, which levels her almost immediately.
3. **Next threshold.** The literal at `STARTING_XP_SEED_VA` (`0x800560F0`, retail
   `addiu $v0, $zero, 0x79` = 121) becomes `reach(N+1)`. Step 2 removes the per-character reloads,
   so `$v0` keeps this value through the routine's three `sw $v0, <+0x4>($s0)` stores and all
   three slots take it. The retail thresholds are `121`/`102`/`140` because `FUN_801E9504` adjusts
   them per character (lower for Noa, higher for Gala, at most 2% near these levels); the game
   applies that adjustment at each character's first level-up.
4. **Stats.** The party template (`PARTY_TEMPLATE_VA`) feeds each live record, so the edit
   overwrites each character's eight `u16` stats with the level-`N` values: the level-1 template
   plus the per-level growth gains without their random part (`GrowthTables::level_gain_core`, the
   `FUN_801E9504` curve). At level 10 Vahn has 584 HP, against 180 in retail. The growth table
   covers the three main characters (`GROWTH_CHAR_COUNT`). The fourth slot, Terra, has no growth
   curve and keeps her base stats; she is a scripted guest whose stats are scaled when she joins.
   The 10-byte names are not changed.

The disc-gated `starting_level_real` test round-trips the edit off the patched image. It checks
that the experience decodes to the requested level, that the edited instructions carry the planned
values, that each character's template stats are the growth-curve values and above the retail
ones, and that the rest of the seed routine stays byte-identical with valid EDC/ECC. A second test
runs the patched seed routine in a small MIPS interpreter and checks `+0x0`, `+0x4` and `+0x130`
of every slot.
