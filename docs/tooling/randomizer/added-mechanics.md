# Randomizer: added mechanics and fixes

Part of [the randomizer / disc patcher](../randomizer.md): the mechanics and softlock fixes the patcher adds.

These features add behaviour the game has no table for, so each one writes a
small machine-code hook into the executable or an overlay instead of editing
data. All are off unless asked for. The user-visible behaviour is below; the
hook sites, register contracts and placement are on
[`randomizer-internals.md`](../randomizer-internals.md#code-injection-features).

The port runs none of these hooks, since it executes no MIPS. Several are
carried as engine switches instead (Shiny Seru, run-away EXP, the bonus
equipment drop, the jewel fix, the Fortress encounter fix, Spirit AP and
enemy-damage AP, plus `--exp-scale`, `--seru-catch-rate`,
`--enemy-attack-count` and a uniform `--enemy-stat-scale` among the data
edits), and two retail defects fixed here cannot occur in the port at all.
[Gameplay tweaks](../../subsystems/gameplay-tweaks.md#classification) classifies
every feature.

## Run-away EXP

`--flee-exp` banks a slice of a fight's experience into the party whenever they
**successfully run away** (`--flee-exp-pct N`, default 5%). Retail awards nothing
for fleeing. [Internals](../randomizer-internals.md#run-away-exp).

## Enemy HP bars

`--enemy-hp-bar` draws a red HP gauge with a numeral over every living monster
in battle. Retail never shows a monster's HP. The plate reuses the game's own
gauge and icon primitives, so it adds no art.
[Internals](../randomizer-internals.md#enemy-hp-bars).

## Enemy ally (charm)

`--enemy-ally` gives a per-battle chance (`--enemy-ally-pct N`, default 20%)
that a random enemy fights on the **player's** side as an uncontrolled ally. It
applies to multi-enemy fights only: charming the lone enemy of a scripted or
tutorial fight would stall it. [Internals](../randomizer-internals.md#enemy-ally-charm).

## Shiny Seru

`--shiny-seru` gives a per-battle chance (`--shiny-pct N`, default 2%) that the
frontmost **capturable** enemy spawns as a rare *shiny* variant: +35% combat
stats and a translucent render, and the Seru captured from it deals **+35%
damage** on every future cast, permanently. A shiny cast draws the summoned
creature semi-transparent with a "+35% DMG!" caption. The project's engine
implements the same rule (`legaia_engine_battle::seru_learning`).
[Internals](../randomizer-internals.md#shiny-seru).

## Seru trading

`--seru-trade` adds a Seru-trading vendor that runs on the retail game: every
merchant grows a fourth **Buy / Sell / Trade / Quit** row, and Trade opens a
screen where a party member swaps a learned Seru-magic for a different one at a
stated level. Offers rotate every two in-game hours and are deterministic from
the run's seed; `--seru-trade-offers N` caps offers per vendor. The project's
engine reads the same embedded config and runs the same offer kernel
(`legaia_game_tables::seru_trade`). [Internals](../randomizer-internals.md#seru-trading).

## Jewel fix

`--jewel-fix` makes the boss cinematic casts - Xain's Bloody Horns / Terio Punch
/ Bull Charge, Cort's Guilty Cross and the Delilas trio's signatures - respect
Jewels, elemental guards and All Guard like every other special. In retail those
six cast modules skip the party-defender resist block. The fix sends them
through the damage roll every other boss cast uses, which reads the caster's
INT rather than its ATK, so the hits change size as well as respecting guards.
[Internals](../randomizer-internals.md#jewel-fix).

## Approach-softlock fix

`--approach-softlock-fix` closes the retail "endless camera orbit" softlock: a
monster whose approach animation dies mid-walk is re-staged and resumes walking
instead of parking the battle forever. The anatomy of the defect is in
[battle-action-exit-gates.md](../../subsystems/battle-action-exit-gates.md#root-cause-the-walk-tag-fallback-in-state-0x14);
the patch is under [internals](../randomizer-internals.md#approach-softlock-fix).

## Fortress encounter fix

`--fortress-encounter-fix` restores random battles in Jette's Absolute Fortress
on a save that carries the Floating Castle's stale flag. The castle's six-minute
escape clock switches battles off for its last minute by raising system flag
`0x15`, and the record that ends a successful escape never lowers it. Both
Fortress scenes (`deroa`, `chitei2`) open their encounter tables with a copy of
the castle's "this flag means no battles" group, so a file that left the castle
with under a minute showing finds the whole Fortress silent and the Door of
Light greyed out there. The defect is traced in
[field-oddities.md](../../reference/glitches/field-oddities.md#no-encounters-in-jettes-absolute-fortress).

The fix rewrites that leading group in both scenes into a duplicate of the
scene's own post-Jette group, so the Fortress never tests flag `0x15`:

- **It heals an affected save.** The flag stays set in the save and nothing in
  the Fortress reads it any more; no save edit is needed.
- **A healthy save is unaffected.** Before Jette the walk falls through to the
  same rooms and rates; after Jette it selects a row that reads the same as
  retail's.
- **The castle is untouched.** Its last-minute quiet window still works, and the
  flag is still raised there.

Seedless, and it combines with every other option. On in the web Balanced / Full
Chaos presets. [Internals](../randomizer-internals.md#fortress-encounter-fix).

## Conkram freeze fix

`--conkram-freeze-fix` stops the lock-up in present-day Conkram's Room of
Mirrors, the scene that sends the party into the past. It happens on emulators
that run the CPU faster than a console - PCSX-ReARMed's default for this game,
or a SwanStation / DuckStation overclock - and not on a console. The scene runs
with almost no free memory; with the faster CPU the mirror effect keeps more
particles alive, one particle's request for memory fails, and the effect code
copies its animation through the failed request's empty pointer onto the CPU's
exception vector. The next interrupt jumps into that data and the game stops.
The cause is traced in
[field-oddities.md](../../reference/glitches/field-oddities.md#conkram-mirror-freeze).

Each effect particle asks for two blocks of memory - its animation and its
render node - and the fix makes both requests safe:

- **A failed animation block drops the particle.** The part that asked ends the
  way a part ends normally, and the memory it already held goes back to the
  game. The scene plays on.
- **A failed render node gets a stand-in.** Retail already tolerates this
  failure but leaves an empty pointer that later code writes through; the fix
  hands the part a shared spare node instead, kept in otherwise unused RAM.
- **No `PRG ERR` on screen.** Both requests go through a copy of the game's
  allocation routine without its error counter, so a failure the fix absorbs
  does not leave the `PRG ERR` readout in the top-left corner for the rest of
  the session.
- **Every request that succeeds runs as retail.** At console speed no request
  fails in this scene, so the scene and every other effect in the game play
  exactly as before.

Seedless, four same-size edits of `SCUS_942.54`, and it combines with every
other option. On in the web Balanced / Full Chaos presets.
[Internals](../randomizer-internals.md#conkram-freeze-fix).

## Delilas Challenge

`--delilas-challenge` adds a fourth option to the Muscle Dome enrollment clerk:
a new 2-round arena course retail never ships - **Che and Lu Delilas together,
then Gi** - unlocked after the Koru event. A clear pays **5000 coins** plus a
Honey, or the three custom items when `--custom-items` is also set.
`--custom-items` is a standalone feature: it injects Nature's Elixir, Ra-Seru
Tear and Fury Bloom into cut item slots and adds them to the `random` drop /
chest / steal fill pools. Full reference:
[`randomizer-delilas.md`](../randomizer-delilas.md#delilas-challenge).

## Delilas party swap

`--delilas-party gi,lu,che` (any permutation, in Vahn, Noa, Gala order) lets the
party play **as the Delilas siblings**: each character keeps their own stats,
magic and story but wears the mapped sibling's battle model, name and element,
while the Nivora Ravine duels and the Muscle Dome Master legs field Vahn, Noa
and Gala performing the Delilas move sets. It cannot be combined with
`--delilas-challenge`; the patcher refuses the pair.

| Option | Values | Meaning |
|---|---|---|
| `--delilas-arts-voice` | `original` (default), `adjusted`, `removed` | what the arts shouts and Super / Hyper fanfare banks carry |
| `--delilas-moves` | `hybrid` (default), `delilas` | whose animations the Tactical Arts play: only the signature Hyper is the sibling's, or the whole art archive is rebuilt from the sibling's clips |

<a id="casting-a-sibling-signature-attack-from-a-party-slot"></a>
<a id="the-retail-cast-route"></a>
Full reference, including
[the retail cast route](../randomizer-delilas.md#the-retail-cast-route) and
[casting a sibling signature attack from a party slot](../randomizer-delilas.md#casting-a-sibling-signature-attack-from-a-party-slot):
[`randomizer-delilas.md`](../randomizer-delilas.md#delilas-party-swap).
