# Randomizer: battle tuning

Part of [the randomizer / disc patcher](../randomizer.md): the difficulty scale, EXP and gold multipliers, catch rate, attack count, special-attack power, element affinity and spell costs.

## Enemy difficulty scale

`--enemy-stat-scale` is the same seven halfwords as [monster combat
stats](encounters.md#monster-combat-stats) above, edited a different way:
instead of moving values between monsters it multiplies every monster's stats by
a factor, `0.1x`..`5x` (retail `1`). Nothing is redistributed, so each monster
keeps its own profile and its rank against the rest. It is seedless: a given
setting always produces the same bytes.

The flag takes three forms. Each one is an extension of the previous one:

- **Uniform** - a bare multiplier. `--enemy-stat-scale 2` doubles the roster's
  HP, MP, ATK, both defenses, INT and SPD; `0.5` halves them. 
- **Per-stat** - a `stat=mult` list, comma- and/or space-separated. Only the
  named stats move; everything else stays at its disc value.
  `--enemy-stat-scale hp=3` makes enemies spongy without making them lethal;
  `--enemy-stat-scale attack=2,defense=0.5` makes them glass cannons.
- **Per-group** - a `|`-separated `group:scale` split, where each group's body is
  either of the two spellings above. `--enemy-stat-scale 'regular:0.75|boss:2'`
  takes the grind down and the set-pieces up in the same run;
  `--enemy-stat-scale 'boss:hp=2'` makes only the bosses spongy. Groups are
  `regular` (aliases `normal` / `random` / `common`), `boss` (`bosses`) and `all`
  (`both` / `every`); an unscoped segment among scoped ones is read as `all`, so
  `'2|boss:4'` is "everything 2x, bosses 4x". A group left unnamed falls back to
  the `all` segment, or to retail. See
  [Which enemies count as bosses](#which-enemies-count-as-bosses).

Accepted stat keys: `hp`, `mp`, `attack`, `defense` (both halves at once),
`defense_high` / `defense_low` individually, `intelligence`, `speed`. The
runtime's own `udf` / `ldf` names and a few obvious synonyms (`atk`, `int`,
`spd`, `magic`) work too - `monster_stats::fields_for_key` holds the table.
`defense` sets both defense halfwords, because a player who asks to halve
defense means the whole stat.

A list is validated: an unknown stat name or group, a field or group set twice
(including `defense` overlapping `defense_high`), or an out-of-range multiplier
is an error.  The patcher does not guess, because the player would then get a
different difficulty without being told.

All three spellings are one type. `monster_stats::StatScale` holds a
`ScalePermille` per stat field, so a uniform scale is just every field holding
the same multiplier; `monster_stats::ScaleProfile` holds a `StatScale` per enemy
group, so a whole-roster dial is just both groups holding the same scale. The
CLI flag, the browser's simple sliders and its advanced per-stat sliders all use
the same parser, planner and clamp rule. `Display` collapses each level back
down - a whole-roster uniform scale prints `2x`, a per-stat one
`hp=3x attack=1.5x`, a split `regular:0.5x|boss:3x` - and every printed form
parses back, so a line of a run manifest can be used as a setting.

`|` is the group separator precisely because `StatScale::parse` never uses it: a
group's body keeps the full `key=value` grammar, separators and all, so the two
parsers compose without escaping.  The browser passes the same string:
`patch_rom`'s `enemy_stat_scale` is a string argument, so the per-group form
needs no extra argument on the wasm boundary.

The two passes compose, and the CLI sequences the scale *after* the randomizer,
so `--monster-stats shuffle --enemy-stat-scale 2` scales the shuffled values.
Both read the roster back off the disc, so the order matters.

Three rules differ from the randomizer's:

- **Story bosses are scaled.** A difficulty setting that skipped them would
  leave the hardest fights in the game unchanged. The randomizer's
  `PROTECTED_MONSTER_IDS` guard exists because *reassigning* a boss's stats
  breaks a fight scripted around them; a multiplier does not break such a fight.
  For the same reason the per-group split can give bosses their own multiplier.
  The one carve-out is `monster_stats::SCALE_PINNED_MONSTER_IDS`: the Rim Elm
  sparring partner, whose fight is unwinnable by design and has no branch for
  the player winning, so a weakened one soft-locks the tutorial. It is pinned in
  both directions and in either group, so that fight is byte-identical at every
  setting.
- AGL is not scaled. `+0x0E` is the action gauge, not a difficulty stat: scaling
  it multiplies how many actions an enemy gets per round, so a `5x` run would
  mostly be longer enemy turns.
- Rewards are not scaled. EXP (`+0x46`), gold (`+0x44`) and the drop slot are
  outside the scaled set.

Arithmetic is integer permille (`monster_stats::ScalePermille`), so no float
reaches the disc and a setting reproduces byte-identically. Each halfword is
`(value * permille + 500) / 1000` - round half up - then clamped twice: a `0`
stays `0` (a monster with no MP has none at any multiplier) and a non-zero value
floors at `1` rather than becoming a zero-HP actor the battle code never
expects. The top saturates at the record's own `u16` ceiling.

A field left at `1x` is unchanged, with no rounding:
`(v * 1000 + 500) / 1000 == v` for every `u16`. The fields that a per-stat scale
does not name stay byte-identical on the disc. The disc-gated test checks this
against the original record.

The multiplier lands on the record, and the battle loader applies its own fixed
boost on top when it copies a record into a live actor (`FUN_80054cb0` scales
ATK / DEF / INT - see the *Battle-load stat boost* note in
[battle-data-pack.md](../../formats/battle-data-pack.md)). The two compose
multiplicatively, so an `Nx` record gives an `Nx` fight, up to the loader's own
integer rounding.

Slot handling is the randomizer's: decompress → edit → recompress into the same
`0x14000` footprint, skipping any slot too tight to re-pack.

In the browser patcher this is Enemy difficulty scale in the Gameplay group,
with a **Simple / Advanced** switch mirroring the spellings, and both panes
split by enemy group: Simple is two sliders (random encounters, bosses) each
sending a bare multiplier, Advanced is two grids of seven and sends each group's
`stat=mult` list, naming only the stats that moved. Simple is the default. The
page sends the same strings that the CLI accepts, in their shortest form: two
equal groups send one unscoped scale (byte-identical to what the page sent
before the split existed), and every slider at `1.0x` collapses to retail rather
than rewriting every slot with its own values.

### Which enemies count as bosses

A monster's `battle_data` record holds stats, rewards and AI, and does not say
whether the monster is a boss. The split takes that from each scene's formation
table and from which of its formations a random-encounter roll can produce.

`crate::encounter` already draws that line for the encounter randomizer - a
formation is a random encounter iff some region with `rate_increment > 0`
reaches it, and everything else is a scripted fight the field VM engages by
explicit index (see [Random encounters](encounters.md#random-encounters)).
`monster_class` uses that mask directly, so both features classify bosses in the
same way. Walking every scene bundle gives, per monster id, whether it was ever
seen in a random formation, a scripted one, or both:

| seen random | seen scripted | class |
|---|---|---|
| yes | no | regular |
| yes | yes | regular |
| no | yes | **boss** |
| no | no | regular |

A monster seen in both kinds of formation counts as regular, because the player
can meet it in a random encounter. If story ambushes made their monsters bosses,
the boss slider would change many ordinary enemies. *Seen nowhere is regular*,
because those are the cut enemies [Unused
content](content-art.md#unused-content) can place into ordinary encounters.

Two curated lists then bracket the scan, each covering something it structurally
cannot reach:

- **Always bosses.** `monster_stats::STORY_BOSS_MONSTER_IDS`, the curated boss
  set that the stat shuffle also protects, is added, because no formation record
  names a boss form that the game swaps in during a battle. On the retail disc
  the scan finds most of that list on its own and adds several scripted-only
  fights it never named; the list contributes Caruban and Cort's later forms,
  which the scan cannot see.
- **Never bosses.** `monster_stats::TUTORIAL_MONSTER_IDS` is then set back to
  regular. The disc classifies two of the first three Piura as scripted-only -
  only Blue rolls on a random step - so the rule above would put a fresh save's
  opening fights in the boss group. That is technically what they are and
  emphatically not what the knob means.

The disc-gated test `monster_class_agrees_with_curated_bosses` checks the scan
against the curated list: the scan by itself must not find a curated boss in a
random formation. A failure means that the region-rate heuristic misreads a boss
fight.

The scan costs a walk of every PROT entry, so it is only run when the two halves
of the profile differ. A single scale for the whole roster does not need the
classification.

The classification is read after `--encounters` has rewritten the formations, so
the split describes the disc the player receives. The boss set survives that
rewrite by construction - the encounter randomizer never touches a scripted
formation and never donates a scripted-only id into a random one - so a
randomized run classifies bosses exactly as a vanilla one does.

## Experience multiplier

`--exp-scale` multiplies every populated monster's base EXP reward - the `u16`
at decoded-record `+0x46` in the `battle_data` archive (PROT entry 867) - by a
factor `0.1x`..`5x` (retail `1`). Changing this field is enough, because every
EXP grant in the game reads it: the victory-spoils routine `FUN_8004E568` sums
it `* 3/4` across dead enemies and splits the total among living party members,
and the [Run-away EXP](added-mechanics.md#run-away-exp) hook sums the same
halfword - so a scaled disc pays scaled EXP on wins and on flees alike. Gold
(`+0x44`), drops and stats  are not changed.

The multiplier shares `monster_stats::ScalePermille` with the [difficulty
scale](#enemy-difficulty-scale)  (parser, range and rounding), so the CLI flag
and the browser slider accept the same values and write the same bytes. Clamps
mirror the stat scale's: a zero reward stays zero, a non-zero one floors at `1`
(a `0.1x` run still pays *something* per kill) and saturates at `65535` (a `5x`
run cannot wrap Gaza's 42000 into garbage). Seedless and idempotent; each edit
re-packs the monster's slot through the same-size machinery ([Re-pack
slack](../randomizer-internals.md#re-pack-slack)), so it composes with the drop
/ stat passes on the same archive. Module `rewards`; apply
`apply::scale_monster_exp`; disc oracle `tests/rewards_real.rs`.

## Gold multiplier

`--gold-scale` multiplies every populated monster's base gold reward - the
`u16` at decoded-record `+0x44` in the same archive - by `0.1x`..`5x` (retail
`1`). The victory-spoils routine `FUN_8004E568` sums it `>> 1` across dead,
uncaptured enemies, adds the Golden Book's +25% and halves the total, so the
purse scales through those same steps. Same parser, range, rounding and
clamps as `--exp-scale`; EXP, drops and stats are untouched. Seedless,
idempotent, same-size slot re-pack. Module `rewards`; apply
`apply::scale_monster_gold`; disc oracle `tests/rewards_real.rs`. The engine
twin is the play hosts' Gold rate (`WorldToggles::gold_rate_permille`).

## Seru catch rate

`--seru-catch-rate` overrides the catch chance of every capturable Seru monster
with one flat percent, `0..=100`. Retail decides an absorb at the moment a
killing physical blow lands: the battle kernel `FUN_801EC3E4` reads the dying
monster's record direct (pointer table `0x801C9348`), and when its Seru id
(`+0x3E`) is nonzero rolls `rand % 100` against the record's catch byte
(`+0x3F`) - full trace in
[battle.md](../../subsystems/battle.md#the-retail-capture-roll-fun_801ec3e4).
Retail rates span 80% (an early Gimard) down to 1% (the rarest late-game Seru);
the override replaces all of them with one value. `100` makes every eligible
kill absorb (the d100 cannot miss it), `0` disables absorption, for a challenge
run without Seru magic.

Only records whose `+0x3E` is already nonzero (63 on the retail disc) are
written, so the override can never make a non-Seru monster capturable, and the
Magic Boost passive (Ivory Book) still adds its flat `+30` points  to the value
that the option sets. Seedless, idempotent, same-size slot re-pack; the
un-touched sibling byte means it composes with `--drops` / `--monster-stats` /
`--exp-scale` on the same records. Module `rewards`; apply
`apply::set_seru_catch_rate`; disc oracle `tests/rewards_real.rs`.

## Enemy attack count

`--enemy-attack-count` scales how many hits an enemy's standard (physical)
attack turn lands, `0.1x`..`5x` (retail `1`). No field stores a hit count. The
monster AI picker `FUN_801E9FD4` (overlay 0898) fills the actor's action stream
`+0x1DF..` by rolling candidates out of the monster record's `+0x4C` action
entries (tag byte in the `0x0C..=0x1F` command band, AGL cost at entry `+0x74`)
and appending each pick while the per-round AGL gauge (`actor[+0x154]`, reset
each round to the record's AGL `+0x0E` by `FUN_801D88CC`) covers its cost -
bounded at 15 queued actions - and the attack-chain strike loop then resolves
one hit per queued entry. Retail tunes hit counts exactly this way: a
one-hit-per-turn enemy prices its attack at its whole AGL, a three-hit boss at a
third of it. Full mechanism: [battle-action.md § Enemy AGL
action-budget](../../subsystems/battle-action-helpers.md#enemy-agl-action-budget-fun_801e9fd4).

The knob divides each retail-affordable attack entry's cost byte by the
multiplier (round half up), so the unchanged AGL budget affords proportionally
more (or fewer) strikes; AGL itself never moves, so it composes with
`--enemy-stat-scale` (which deliberately excludes AGL). The scaled cost clamps
to `1..=min(AGL, 0xFE)`: the AGL ceiling guarantees an enemy that attacks in
retail still lands at least one hit per attack turn , and the engine's own
15-action fill bound caps the fast end. Three kinds of entry are left
byte-identical, so the option changes the number of attacks and not which
attacks an enemy has: the `0xFF` "AI never picks this" sentinel, entries retail
already prices above the AGL budget (deliberate lockouts), and zero-cost
entries. Spell casts (the `+0x21..=+0x23` global ids) are untouched. Only the
unwinnable-by-design Rim Elm sparring partner is pinned, as in the difficulty
scale. Seedless, same-size slot re-pack. Module `attack_count`; apply
`apply::scale_enemy_attack_count`; disc oracle `tests/attack_count_real.rs`.

## Special-attack power

`--move-power` redistributes the per-move power values in the battle-action
overlay's move-power table (`0x801F4F5C`, PROT 0898; see
[move-power.md](../../formats/move-power.md)). The damage kernel reads each
26-byte record's `+0x00` halfword as the move's power roll modulus - this is the
special-attack power space (enemy specials + Seru-magic), not party Tactical
Arts, which take power from the per-strike art-record byte. Only the `+0x00`
halfword moves, and only among populated records - empty records, including the
index-0 sentinel the table self-identifies by, stay all-zero, so an unused slot
does not get a power. The other 24 bytes of each record (strike geometry, phase
timing, impact-effect / trail / sound cue, contact + launch effect lists) are
untouched, so every move keeps its own animation and effects; only how hard it
hits changes. PROT 0898 is stored raw, so the write is a same-size raw-entry
edit. `legaia-patcher move-powers` lists the table, each entry tagged with the
spell-table name of a move that resolves to it.

## Element-affinity matrix

`--element-affinity` scrambles which element beats which. The battle-action
overlay carries an 8×8 affinity matrix (`matrix[attacker][defender]`, PROT 0898;
see [battle-formulas.md](../../subsystems/battle-formulas.md) and
[move-power.md](../../formats/move-power.md)) whose cells are
damage-scale percentages (`100` neutral, `> 100` weak, `< 100` resist, `0`
immune). `Shuffle` permutes the 64 cells (the multiset of scale percentages is
preserved - the same number of weaknesses / resistances exists, just between
different element pairs); `Random` draws each cell from that pool. Only the
matrix moves; the per-character element assignment and the summon-power rows are
left untouched, so the change is purely *which element pairs interact*. PROT
0898 is raw, so the write is same-size in place. `legaia-patcher affinity` prints
the labeled grid.

## Spell MP costs

`--spell-cost` redistributes MP costs across the named, costed spells in the
static `SCUS_942.54` spell table (`DAT_800754C8`, cost at record `+3`; see
[spell-table.md](../../formats/spell-table.md)). `Shuffle` permutes the cost column
(the MP multiset is preserved - every cost still exists, on a different spell);
`Random` draws each from that pool. Only the `+3` byte moves, and only named,
non-zero-cost spells participate, so free / internal enemy-tier entries never
gain a cost and names / target shapes are untouched. The table is in
`SCUS_942.54`, so the edit is a same-size in-place SCUS patch via
`patch_named_file` (like steals). `legaia-patcher spell-costs` lists the table.
