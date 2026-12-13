# Randomizer: the new game

Part of [the randomizer / disc patcher](../randomizer.md): starting items, starting-bag toggles and starting level.

## Starting items

A vanilla New Game begins with one inventory slot - Healing Leaf (item `0x77`)
×5 - and there is **no static starting-inventory table** to edit: the new-game
data-init `FUN_80034A6C` builds it in code, writing `inventory[0] = (0x77, 5)`
into the live consumable bag at `0x80085958` (`SC + 0x1818`) with an
`addiu`/`sb` pair (see [new-game-table.md](../../formats/new-game-table.md)). So
this randomizer rewrites the **seed code** itself. The 40-byte region at
`0x80034b04` is reclaimable: it holds that seed plus a 6-instruction loop that
zeroes the 512 bytes *below* the inventory - redundant, because **both** callers
of `FUN_80034A6C` `memset` the whole `SC[0..0x1a18)` block (which contains the
inventory) right before the call.

`apply::randomize_starting_items` plans `n` distinct random consumables (each a
small random count) and writes one **packed halfword store** per item into that
region - an inventory slot is two contiguous bytes `[id][count]`, so
`addiu $v0, (count<<8)|id; sh $v0, (0x1818 + 2k)($s0)` seeds a slot in two
instructions. Ten instructions / two per item gives the inventory region **five**
slots. The adjacent warp-preset region (below) carries **two more** slots when
the all-warps preset is not using it, for a combined cap of **seven** starting
items (five with `--all-warps`); the slots the two regions write are contiguous
in the inventory array, so a decode replays both regions as one run. The patch is
the same size as the original code (no executable growth or relocation), applied
like the steal table via `patch_named_file`. Because the write lands directly in
the consumable page (bypassing the engine's id-routing add primitive), the pool
is the contiguous consumable block `0x77..=0x8e` (Healing Leaf … Wonder Elixir).
`--starting-items N` (0 = leave vanilla); the read-only `starting-items` listing
shows the current bag.

### Beyond the seven-slot cap - opening-scene `GIVE_ITEM` injection

The direct seed is hard-capped at seven slots (five with `--all-warps`): the
reclaimable executable region is that small, there is no safe code cave, and the
file can't grow within the same-size-sector / PPF patch model. So when the bag
(convenience items **plus** the requested random fill) exceeds the cap, the
overflow is granted a different way - the way a treasure chest grants an item: a
run of **silent `GIVE_ITEM` field-VM ops** (`0x39`, `[0x39, id]`; the "found X!"
text is a separate `0xC2` token, so a bare `0x39` is a silent add) spliced into the
**opening scene `town01`'s entry script**. That script runs on every scene load, so
the block is wrapped in a once-only guard on a persistent SC story flag (the
`0x50` SET / `0x70` TEST bank at `0x80085758`, where `--all-warps` writes): test the
flag, skip the block if set, else grant the bag and set it. `apply::apply_starting_bag`
emits the guarded block (`starting_bag::guarded_grant_block`), inserts it at the
entry script's first opcode via `man_edit::apply_insertions` (the same partition /
jump-delta relocation the door randomizer uses), recompresses the MAN in place, and
bumps the descriptor size word. `starting_items::overflow_bag` computes the items
past the direct cap; the direct seed still writes the prefix, so `direct + overflow`
is exactly the full bag (unit-tested - no duplicate, no gap). The disc-gated
`starting_bag_real` oracle round-trips the injected bytecode; the runtime grant
needs a boot test (the guard bit `0xD70` is chosen from the high, retail-unused end
of the saved bitfield but isn't proven free at runtime - it's a tunable constant).

## Starting-bag convenience toggles

Opt-in flags that ride the same reclaimable seed region as the starting items,
built for fast-travel and pacing testing. Door of Wind (item `0x89`) is the warp
consumable: using one opens a menu to teleport to any town you have already
visited. Incense (item `0x8A`) suppresses random encounters outright for a
window of walk ticks.

**`--door-of-wind [N]`** seeds Door of Wind into the new game's starting bag -
`N` of them (1..=99; the default when the flag is given bare is 10). It is
*additive*: with no `--starting-items` reroll the vanilla Healing Leaf ×5 is kept
alongside it; with a reroll the random consumables replace the Healing Leaf and
Door of Wind is forced on top.

**`--incense [N]`** seeds Incense into the starting bag the same way (`N` of them,
1..=99, default 10 when given bare). It is additive on the same terms as Door of
Wind, and the two stack.

**`--speed-chain [N]`**, **`--chicken-heart [N]`**, and **`--good-luck-bell [N]`**
seed those *accessories* ("Goods") into the starting bag (`N` 1..=99, default **1**
when given bare). Although accessories are a different in-game category, the owned-
item list is a single ordered `(id, count)` array the menu only *filters* into its
Items / Goods / Key tabs - verified against a real end-game save, where Speed Chain
(`0xD1`), Chicken Heart (`0xF4`), and Good Luck Bell (`0xFC`) all sit in that one
list as plain `(id, count)` pairs - so an accessory seeds exactly like a consumable.

All five item toggles are *additive* (the vanilla Healing Leaf ×5 is kept unless a
`--starting-items` reroll replaces it) and stack. Forced items are seeded first so
they survive the capacity clamp, and a `--starting-items` reroll takes whatever
capacity they leave (excluding every forced id so it never deals a duplicate) -
so a random fill adds *on top of* the convenience items instead of being crowded
out by them, up to the seven-slot cap (five with `--all-warps`).

**`--start-with ID[:COUNT],…`** seeds *explicit* items into the starting bag -
comma-separated `id[:count]` entries (id decimal or `0xHH`, count defaulting to 1,
clamped to 99), e.g. `--start-with 0x89:10,0xd1,154:3`. Unlike `--starting-items`
(whose random fill is restricted to the consumable block so a *random* start stays
sensible), the explicit list takes **any** item id - consumable, weapon, armor, or
accessory - because they all share the one owned-item array. The picks are treated
like the convenience toggles: seeded into the forced prefix (after the toggles, in
the order given), excluded from the random reroll, and de-duplicated (an id already
seeded by a toggle or an earlier pick is skipped, an id-`0` or count-`0` entry is
dropped). Picks past the direct cap overflow into the opening-scene `GIVE_ITEM`
grant just like the random fill, so an arbitrarily long explicit bag still lands.
The options carrier is `StartingSeedOptions::extra_items`.

**`--all-warps`** presets the "visited towns" bitmask so Door of Wind can warp
*anywhere* from the start. That bitmask is a 32-bit story flag at `0x8008575C`
(`SC + 0x161C`), split into the two halfwords the well-known "Access All Towns"
GameShark code writes (`0x8008575C = 0xF77F`, `0x8008575E = 0xF8FF`). It lives in
the story-flag block (`SC + 0x14C0..0x16C0`), which the New-Game seed `memset`
covers, so the seed code can preset it the same way it presets the inventory. The
preset lives in a **second** reclaimable region in `FUN_80034A6C` -
`0x80034adc..0x80034aeb`, four redundant `sw $zero` stores into `SC` words the
caller already zeroed. This region does double duty: it holds **either** the
all-warps bitmask **or** the two item slots that overflow the inventory region
(slots 6–7), so `--all-warps` and a full seven-item bag are mutually exclusive -
turning all-warps on lowers the item cap to the inventory region's five. Both
forms use `$v1` (not `$v0`, which carries a live `0x2dc0` constant into
`DAT_80073ef8` just below). The bitmask form survives because the inventory
seed's zero-loop, which would otherwise re-clear `SC+0x161C`, is always
overwritten when the seed is rewritten; the overflow-item form writes inventory
offsets above that loop's range, so it survives regardless.
`region_unlocks_all_warps` / `scus_unlocks_all_warps` read the bitmask back, and
`StartingInventory::from_scus` replays both regions to recover the full bag.

The from-scratch engine seeds every forced item (Door of Wind, Incense, and the
accessories) through the same `World::seed_starting_inventory` path as any other
starting item (covered by the runtime oracle); the Incense and accessory paths
have their own disc round-trip oracles (`incense_round_trips_on_disc`,
`accessories_round_trip_on_disc`). The all-warps preset has no engine consumer yet
- there is no Door-of-Wind warp menu in the port - so it is validated at the
disc-round-trip level (`door_of_wind_and_all_warps_round_trip_on_disc`) and
matches the user-verified GameShark write byte-for-byte.

## Starting level

**`--starting-level N`** (web: a dropdown) begins a New Game with the starting
party already at level `N` instead of 1 (`0`/`1` = vanilla; range `2..=14`). A New
Game seeds these live-record cells (see
[save-record.md](../../formats/save-record.md) / [new-game-table.md](../../formats/new-game-table.md)):
the **displayed level** at `+0x130` (what "LV" shows - boot-confirmed; *not* derived
from experience at a New Game), the **cumulative experience** at `+0x0`, the
**next-level threshold** at `+0x4`, and the stats from the party template. Crucially
the seed routine's **record-init loop stamps `+0x130` on every roster slot**, so the
displayed level applies to the whole starting party, not just the lead. Vanilla seeds
level 1 / experience 0; a coherent level-`N` start takes same-size in-place edits to
`SCUS_942.54`, applied by `apply::apply_starting_level`:

1. **Level** - the seed loop's level literal + stores set `+0x130 = N` (packed
   `addiu $v0, (1<<8)|N; sh $v0, 0x6f8($s0); nop`, keeping the magic-rank byte
   `+0x131` at 1) for **every** party record. This is what makes the status screen
   read **LV N**. (Stamping the level without seeding stats would leave Noa / Gala
   reading **LV N** with level-1 stats; step 4 seeds them.)
2. **Experience** - seed **each growth-capable slot's** `+0x0` to the **midpoint of
   level `N`'s XP band** (between the disc's own thresholds to reach `N` and `N+1`,
   `legaia_game_tables::level_up_tables::xp_thresholds_from_scus`), so every character's
   "Experience" readout and the level-up applier's progression are coherent - not just
   the lead's. The seed routine does not write `+0x0` natively, so the randomizer feeds
   one `addiu $t0, midpoint` preload (at `0x800560FC`, the old Terra threshold store)
   into three `sw $t0, <+0x0>($s0)` stores at `0x80056100` / `0x80056108` / `0x80056118`
   (the old Noa + Gala threshold literals and a redundant `lui $at`), targeting Vahn
   `0x5c8` / Noa `0x9dc` / Gala `0xdf0`. The preload is a single 16-bit immediate, so
   the value must fit a positive `imm16` (`<= 0x7FFF`), which caps the level at **14**.
   (Seeding only the lead would leave Noa with experience `0` and Gala with the
   level-1 threshold of `140`, which levels her almost immediately.)
3. **Next threshold** - set **each growth slot's** `+0x4` cell (the "next" readout) to
   `reach(N+1)`. The literal at `STARTING_XP_SEED_VA` (`0x800560F0`, vanilla
   `addiu $v0, $zero, 0x79` = 121) loads it into `$v0`; dropping the per-character
   reloads in step 2 leaves `$v0` intact through the routine's three existing
   `sw $v0, <+0x4>($s0)` stores, so all three slots take the same `reach(N+1)`. The
   per-slot `FUN_801E9504` correction (Noa −, Gala +; the reason the vanilla
   thresholds are `121`/`102`/`140`, ≤2 % near these levels) is re-applied by the
   applier on each character's first post-seed level-up.
4. **Stats** - the level-1 starting-party template (`PARTY_TEMPLATE_VA`) feeds each
   live record, so the randomizer overwrites **every growth-capable slot's** eight
   `u16` stats with that character's level-`N` values, computed by accumulating the
   deterministic (jitter-free) per-level growth gains (`GrowthTables::level_gain_core`,
   the `FUN_801E9504` curve arithmetic) on top of the level-1 template - so a level-10
   start gives Vahn level-10 HP/ATK/… (e.g. HP 584 vs the vanilla 180) *and* the same
   for Noa and Gala, matching the level the loop stamps. The growth table covers the
   three main characters (`GROWTH_CHAR_COUNT`); the 4th template slot (Terra) has no
   growth curve, so it keeps its base stats (she is a scripted guest who re-scales on
   her late join). Each 10-byte name is left untouched.

The disc-gated `starting_level_real` test round-trips the edit off the patched
image - the seeded experience decodes back to the requested level, the
level/experience/threshold instructions carry the planned values, **each** leveled
slot's template stats are the growth-curve values and strictly above that
character's vanilla stats (with its name preserved), and the surrounding
seed-routine code stays byte-identical and EDC/ECC-valid. A companion test runs a
tiny MIPS-subset interpreter over the *patched* seed routine and asserts every
growth slot's live record lands with the right `+0x0` / `+0x4` / `+0x130` - proving
the whole party, not just the lead, ends up coherent. The randomizer is enabled
at level 5 in the web "Balanced" preset and level 10 in "Full Chaos" - Chaos
randomizes monster stats and rolls encounters at world scope, so it can seat an
over-levelled fight in the first region and wants the higher floor. Off in
"Vanilla" / "Item Shuffle".
