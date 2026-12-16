# Randomizer: battle tuning

Part of [the randomizer / disc patcher](../randomizer.md): the difficulty scale, EXP and gold multipliers, catch rate, attack count, special-attack power, element affinity and spell costs.

## Enemy difficulty scale

`--enemy-stat-scale` multiplies every monster's combat stats by a factor from `0.1x` to `5x`
(retail is `1`). It edits the same seven halfwords as [monster combat
stats](encounters.md#monster-combat-stats), but moves nothing between monsters, so each monster
keeps its own profile and its rank against the rest. It takes no seed: a given setting always
produces the same bytes.

### Setting a scale

The flag takes three forms:

- **Uniform:** one multiplier. `--enemy-stat-scale 2` doubles every monster's HP, MP, ATK, both
  defenses, INT and SPD; `0.5` halves them.
- **Per stat:** a `stat=mult` list separated by commas or spaces. Only the named stats change.
  `--enemy-stat-scale hp=3` lengthens fights without raising enemy damage;
  `--enemy-stat-scale attack=2,defense=0.5` makes enemies hit harder and fall sooner.
- **Per group:** `group:scale` segments separated by `|`, where each scale is either of the two
  forms above. `--enemy-stat-scale 'regular:0.75|boss:2'` weakens random encounters and
  strengthens bosses in one run; `--enemy-stat-scale 'boss:hp=2'` doubles only the bosses' HP. The
  groups are `regular` (aliases `normal` / `random` / `common`), `boss` (`bosses`) and `all`
  (`both` / `every`). A segment without a group among segments that have one is read as `all`, so
  `'2|boss:4'` means everything at 2x and bosses at 4x. A group that is not named takes the `all`
  segment, or retail if there is none. See [Which enemies count as
  bosses](#which-enemies-count-as-bosses).

The stat keys are `hp`, `mp`, `attack`, `defense` (both halves at once), `defense_high` /
`defense_low`, `intelligence` and `speed`. The runtime's own `udf` / `ldf` names and a few
synonyms (`atk`, `int`, `spd`, `magic`) also work; `monster_stats::fields_for_key` holds the
table.

An unknown stat name or group, a field or group set twice (including `defense` overlapping
`defense_high`), and an out-of-range multiplier are errors.

The scale runs after the randomizer, and both read the roster back off the disc, so
`--monster-stats shuffle --enemy-stat-scale 2` scales the shuffled values.

### What is scaled

Three rules differ from the stat randomizer's:

- Story bosses are scaled. The randomizer's `PROTECTED_MONSTER_IDS` guard excludes them because
  reassigning a boss's stats can break a fight scripted around them; a multiplier does not, and
  leaving bosses out would leave the hardest fights in the game unchanged. The only exception is
  `monster_stats::SCALE_PINNED_MONSTER_IDS`, the Rim Elm sparring partner. That fight cannot be
  won by design and has no branch for the player winning, so a weakened opponent would lock the
  tutorial. It stays byte-identical at every setting and in either group.
- AGL (`+0x0E`) is not scaled. It is the action gauge, so scaling it would change how many actions
  an enemy takes per round instead of how strong each one is.
- Rewards are not scaled. EXP (`+0x46`), gold (`+0x44`) and the drop slot are
  outside the scaled set.

The arithmetic is integer permille (`monster_stats::ScalePermille`), so a setting reproduces
byte-identically. Each halfword becomes `(value * permille + 500) / 1000`, which rounds half up,
and is then clamped. A `0` stays `0`, a non-zero value stays at least `1` (the battle code does
not expect an actor with zero HP), and the top saturates at the `u16` limit. At `1x` the formula
returns every `u16` unchanged, so fields that a per-stat scale does not name stay byte-identical
on the disc; the disc-gated test checks this against the original record.

The battle loader applies its own fixed boost when it copies a record into a live actor
(`FUN_80054cb0` scales ATK / DEF / INT; see the *Battle-load stat boost* note in
[battle-data-pack.md](../../formats/battle-data-pack.md)). The two multiply, so an `Nx` record
gives an `Nx` fight up to the loader's own rounding.

Each edited slot is decompressed, changed and recompressed into the same `0x14000` footprint. A
slot too tight to re-pack is skipped, as in the randomizer.

### Implementation

All three forms are one type. `monster_stats::StatScale` holds a `ScalePermille` per stat field,
and `monster_stats::ScaleProfile` holds a `StatScale` per enemy group. The CLI flag and the
browser's sliders share the parser, planner and clamp rule. `Display` prints the shortest form
(`2x`, `hp=3x attack=1.5x`, `regular:0.5x|boss:3x`) and every printed form parses back, so a line
of a run manifest can be used as a setting. `|` can separate groups without escaping because
`StatScale::parse` never uses it. `patch_rom` takes `enemy_stat_scale` as a string, so the
per-group form needs no extra argument on the wasm boundary.

In the browser patcher the option is Enemy difficulty scale in the Gameplay group, with a Simple /
Advanced switch. Simple, the default, has two sliders (random encounters and bosses), and each
sends one multiplier. Advanced has a grid of seven sliders per group and sends a `stat=mult` list
that names only the stats that moved. Two equal groups send one scale without groups, and sliders
left at `1.0x` send nothing, so no slot is rewritten with its own values.

### Which enemies count as bosses

A monster's `battle_data` record holds stats, rewards and AI, and does not say whether the monster
is a boss. The split is therefore taken from the scenes' formation tables: a formation is a random
encounter if some region with `rate_increment > 0` reaches it, and a scripted fight otherwise (see
[Random encounters](encounters.md#random-encounters)).

`monster_class` uses the same mask as the encounter randomizer (`crate::encounter`), so both
features classify bosses in the same way. A walk over every scene bundle records, per monster id,
whether it was seen in a random formation, a scripted one, or both:

| seen random | seen scripted | class |
|---|---|---|
| yes | no | regular |
| yes | yes | regular |
| no | yes | **boss** |
| no | no | regular |

A monster seen in both kinds of formation counts as regular, because the player can meet it in a
random encounter. A monster seen in neither is one of the cut enemies that [Unused
content](content-art.md#unused-content) can place into ordinary encounters, so it is regular too.

Two curated lists then correct the cases that the scan cannot classify:

- `monster_stats::STORY_BOSS_MONSTER_IDS`, the curated boss set that the stat shuffle also
  protects, is always in the boss group. No formation record names a boss form that the game swaps
  in during a battle, so the scan misses Caruban and Cort's later forms. It finds most of the rest
  of the list by itself and adds several scripted-only fights that the list does not name.
- `monster_stats::TUTORIAL_MONSTER_IDS` is always regular. Only Blue of the first three Piura
  appears in a random formation, so the scan alone would put the other two, a new save's opening
  fights, in the boss group.

The disc-gated test `monster_class_agrees_with_curated_bosses` checks that the scan alone never
finds a curated boss in a random formation. A failure means that the region-rate rule misreads a
boss fight.

The scan walks every PROT entry, so it runs only when the two groups have different scales.

The classification is read after `--encounters` has rewritten the formations, so it describes the
disc that the player receives. The boss set is the same as on a retail disc, because the encounter
randomizer never changes a scripted formation and never moves a scripted-only id into a random
one.

## Experience multiplier

`--exp-scale` multiplies every monster's base EXP reward by a factor from `0.1x` to `5x` (retail
is `1`). Gold (`+0x44`), drops and stats are not changed.

The reward is the `u16` at decoded-record `+0x46` in the `battle_data` archive (PROT entry 867),
and every EXP grant in the game reads it. The victory-spoils routine `FUN_8004E568` sums it
`* 3/4` across dead enemies and splits the total among living party members, and the [Run-away
EXP](added-mechanics.md#run-away-exp) hook sums the same halfword, so a scaled disc pays scaled
EXP both for a win and for an escape.

The multiplier uses `monster_stats::ScalePermille`, so its range, rounding and clamps are those of
the [difficulty scale](#enemy-difficulty-scale): a zero reward stays zero, a non-zero one stays at
least `1`, and the result saturates at `65535` (at `5x`, Gaza's 42000 would otherwise wrap). It
takes no seed and is idempotent. Each edit re-packs the monster's slot at the same size ([Re-pack
slack](../randomizer-internals.md#re-pack-slack)), so it combines with the drop and stat passes on
the same archive. Module `rewards`; apply `apply::scale_monster_exp`; disc oracle
`tests/rewards_real.rs`.

## Gold multiplier

`--gold-scale` multiplies every monster's base gold reward by `0.1x` to `5x` (retail is `1`). EXP,
drops and stats are not changed.

The reward is the `u16` at decoded-record `+0x44` in the same archive. `FUN_8004E568` sums it
`>> 1` across dead, uncaptured enemies, adds the Golden Book's +25% and halves the total, so the
payout scales through the same steps. The range, rounding, clamps and re-pack are those of
`--exp-scale`. Module `rewards`; apply `apply::scale_monster_gold`; disc oracle
`tests/rewards_real.rs`. The engine's equivalent is the play hosts' Gold rate
(`WorldToggles::gold_rate_permille`).

## Seru catch rate

`--seru-catch-rate` sets the catch chance of every capturable Seru monster to one percentage,
`0..=100`. Retail rates run from 80% (an early Gimard) down to 1% (the rarest late-game Seru). At
`100` every eligible kill absorbs the Seru; `0` disables absorption, for a challenge run without
Seru magic.

Retail decides an absorb when a physical blow kills the monster. The battle kernel `FUN_801EC3E4`
reads the dying monster's record directly (pointer table `0x801C9348`), and if its Seru id
(`+0x3E`) is non-zero it rolls `rand % 100` against the record's catch byte (`+0x3F`). The full
trace is in [battle.md](../../subsystems/battle.md#the-retail-capture-roll-fun_801ec3e4).

Only records whose `+0x3E` is already non-zero (63 on the retail disc) are written, so the option
never makes another monster capturable. The Magic Boost passive (Ivory Book) still adds its `+30`
points to the new value. The pass takes no seed, is idempotent and re-packs each slot at the same
size, and it combines with `--drops`, `--monster-stats` and `--exp-scale` on the same records.
Module `rewards`; apply `apply::set_seru_catch_rate`; disc oracle `tests/rewards_real.rs`.

## Enemy attack count

`--enemy-attack-count` scales how many hits an enemy's standard (physical) attack turn lands, from
`0.1x` to `5x` (retail is `1`).

No field stores a hit count. The monster AI picker `FUN_801E9FD4` (overlay 0898) fills the actor's
action stream `+0x1DF..` with attacks rolled from the monster record's `+0x4C` action entries (tag
byte in the `0x0C..=0x1F` command band, AGL cost at entry `+0x74`). It adds attacks while the
per-round AGL gauge covers their cost, up to 15 queued actions, and the strike loop then resolves
one hit per queued entry. The gauge is `actor[+0x154]`, which `FUN_801D88CC` resets each round to
the record's AGL `+0x0E`. An enemy with one hit per turn has an attack that costs its whole AGL,
and a boss with three hits has one that costs a third of it. The full mechanism is in
[battle-action.md § Enemy AGL
action-budget](../../subsystems/battle-action-helpers.md#enemy-agl-action-budget-fun_801e9fd4).

The option divides the cost byte of each attack the enemy can afford in retail by the multiplier,
rounded half up, so the same AGL buys more or fewer hits. AGL itself is not changed, so the option
combines with `--enemy-stat-scale`. The new cost is clamped to `1..=min(AGL, 0xFE)`, so an enemy
that attacks in retail still lands at least one hit, and the limit of 15 actions bounds the other
end.

Three kinds of entry are left byte-identical, so that the option changes how many attacks an enemy
makes and not which ones it has: the `0xFF` entries that the AI never picks, entries that cost
more than the enemy's AGL in retail, and entries with zero cost. Spell casts (the global ids at
`+0x21..=+0x23`) are not changed, and the Rim Elm sparring partner is pinned as in the difficulty
scale. No seed; same-size slot re-pack. Module `attack_count`; apply
`apply::scale_enemy_attack_count`; disc oracle `tests/attack_count_real.rs`.

## Special-attack power

`--move-power` redistributes the power values of enemy special attacks and Seru magic. Party
Tactical Arts are not affected, because they take their power from a byte in each art record.

The values are in the battle-action overlay's move-power table (`0x801F4F5C`, PROT 0898; see
[move-power.md](../../formats/move-power.md)), where the damage kernel reads each 26-byte record's
`+0x00` halfword as the modulus of the move's power roll. Only that halfword moves, and only among
populated records. Empty records, including the index-0 sentinel that identifies the table, stay
all-zero. The other 24 bytes (strike geometry, phase timing, impact-effect / trail / sound cue,
contact and launch effect lists) are not changed, so every move keeps its animation and effects.
PROT 0898 is stored raw, so the write is a same-size raw-entry edit. `legaia-patcher move-powers`
lists the table, with the spell-table name of a move that uses each entry.

## Element-affinity matrix

`--element-affinity` changes which element is strong or weak against which. The battle-action
overlay holds an 8×8 matrix (`matrix[attacker][defender]`, PROT 0898; see
[battle-formulas.md](../../subsystems/battle-formulas.md) and
[move-power.md](../../formats/move-power.md)) of damage percentages: `100` is neutral, `> 100`
weak, `< 100` resistant and `0` immune.

`Shuffle` permutes the 64 cells, so the number of weaknesses and resistances stays the same and
only the element pairs change. `Random` draws each cell from the same pool. The characters' own
elements and the summon-power rows are not changed. PROT 0898 is raw, so the write is same-size in
place. `legaia-patcher affinity` prints the labelled grid.

## Spell MP costs

`--spell-cost` redistributes MP costs among the named spells that have one, in the static
`SCUS_942.54` spell table (`DAT_800754C8`, cost at record `+3`; see
[spell-table.md](../../formats/spell-table.md)). `Shuffle` permutes the costs, so every cost still
exists on a different spell. `Random` draws each from the same pool. Only the `+3` byte changes,
so free and internal enemy-tier entries never gain a cost, and names and target shapes stay as
they are. The edit is a same-size in-place SCUS patch through `patch_named_file`, like steals.
`legaia-patcher spell-costs` lists the table.
