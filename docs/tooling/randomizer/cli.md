# Randomizer: the `legaia-patcher` CLI

Part of [the randomizer / disc patcher](../randomizer.md): the subcommands, what `randomize` does, its options and reading a disc without patching it.

The top-level binary turns a disc + seed into a portable patch. Every disc
argument takes a raw Mode 2/2352 `.bin` or a `.cue` sheet (resolved to the
`.bin` it references), and writing over an existing output file prints a
one-line `overwriting PATH` notice:

```bash
legaia-patcher drops     --input DISC.bin                       # read-only: monster drops
legaia-patcher chests    --input DISC.bin                       # read-only: chest contents
legaia-patcher steals    --input DISC.bin                       # read-only: steal items
legaia-patcher doors     --input DISC.bin                       # read-only: scene transitions
legaia-patcher house-doors --input DISC.bin                     # read-only: intra-town door warps
legaia-patcher map-doors --input DISC.bin                       # read-only: .MAP kind-0 teleports
legaia-patcher starting-items --input DISC.bin                  # read-only: new-game starting bag
legaia-patcher shops     --input DISC.bin                       # read-only: what town stores sell
legaia-patcher casino    --input DISC.bin                       # read-only: casino prize exchange
legaia-patcher monster-stats --input DISC.bin                   # read-only: monster HP/MP/ATK/DEF/INT/SPD
legaia-patcher move-powers   --input DISC.bin                   # read-only: special-attack power table
legaia-patcher affinity      --input DISC.bin                   # read-only: element-affinity matrix
legaia-patcher spell-costs   --input DISC.bin                   # read-only: spell MP costs
legaia-patcher equip-bonuses --input DISC.bin                   # read-only: equipment stat-bonus table
legaia-patcher monster-block --input DISC.bin --id 10 --dump m10.bin      # dump one monster's decoded block
legaia-patcher monster-block --input DISC.bin --id 10 --write m10.bin \
    --output edited.bin --patch m10.ppf                       # re-pack an edited block onto a copy
legaia-patcher tim-list    --input DISC.bin                   # read-only: catalog every texture + its coordinates
legaia-patcher tim-export  --input DISC.bin --entry 890 --offset 0x14228 -o title.png   # decode one to a PNG
legaia-patcher tim-replace --input DISC.bin --entry 890 --offset 0x14228 \
    --png edited.png --patch title.ppf                        # patch an edited PNG back (same-size in place)
legaia-patcher randomize --input DISC.bin --seed myrun --drops shuffle
legaia-patcher randomize --input DISC.bin --seed brutal --monster-stats shuffle \
    --move-power shuffle --element-affinity shuffle --spell-cost shuffle    # battle-tuning shuffle
legaia-patcher randomize --input DISC.bin --enemy-stat-scale 2                            # every enemy hits twice as hard and lasts twice as long
legaia-patcher randomize --input DISC.bin --enemy-stat-scale 0.5                          # a relaxed run: half-strength enemies
legaia-patcher randomize --input DISC.bin --enemy-stat-scale hp=3                         # spongy, not lethal: only enemy HP is scaled
legaia-patcher randomize --input DISC.bin --enemy-stat-scale attack=2,defense=0.5         # glass cannons: hit hard, fold fast
legaia-patcher randomize --input DISC.bin --enemy-attack-count 2                          # enemies land ~twice as many standard-attack hits per turn
legaia-patcher randomize --input DISC.bin --seed gear --drops shuffle --equipment-drops   # +low-chance bonus gear drop
legaia-patcher randomize --input DISC.bin --seed flee --encounters shuffle --flee-exp     # +5% experience on a successful escape
legaia-patcher randomize --input DISC.bin --seed pal --enemy-ally                         # 20% chance an enemy fights on your side
legaia-patcher randomize --input DISC.bin --seed pal --shiny-seru                         # 2% chance a capturable enemy is shiny (+35% stats / captured-Seru damage)
legaia-patcher randomize --input DISC.bin --seed swap --seru-trade                        # every merchant grows a Trade row: swap one Seru for another
legaia-patcher randomize --input DISC.bin --seed fair --jewel-fix                         # boss cinematic casts respect elemental guards
legaia-patcher randomize --input DISC.bin --seed fair --approach-softlock-fix              # dead approach animations re-stage instead of wedging
legaia-patcher randomize --input DISC.bin --seed fair --fortress-encounter-fix             # Jette's Absolute Fortress rolls battles on a save with the stale castle flag
legaia-patcher randomize --input DISC.bin --conkram-freeze-fix                            # the Room of Mirrors in Conkram no longer locks up on a fast emulated CPU
legaia-patcher randomize --input DISC.bin --seed fair --delilas-challenge                  # Muscle Dome option: a new 2-round Delilas course
legaia-patcher fishing   --input DISC.bin                                                 # read-only: list fishing-exchange prizes + prices
legaia-patcher randomize --input DISC.bin --seed fish --fishing-price 0x6F=500            # Buma Water Egg costs 500 fishing points
legaia-patcher locations --input DISC.bin                                                 # read-only: list the 16 world-map location names
legaia-patcher randomize --input DISC.bin --seed loc --rename-location "3=Ancient Fire Cave"  # rename the Ancient Wind Cave
legaia-patcher earth-egg --input DISC.bin                                                 # read-only: show the Earth Egg coin threshold
legaia-patcher randomize --input DISC.bin --earth-egg-price 25000                         # Earth Egg costs 25000 casino coins
legaia-patcher arts      --input DISC.bin                                                 # read-only: list every art's combo + damage-power tiers
legaia-patcher randomize --input DISC.bin --seed pow --arts-power RDLDL=0x0C              # power Vahn's Burning Flare down to tier 0x0C
legaia-patcher randomize --input DISC.bin --super-art-power "Tri-Somersault"=0x1A       # power Vahn's Tri-Somersault Super Art up to tier 0x1A
legaia-patcher randomize --input DISC.bin --show-super-arts                             # list a character's performed Super Arts on the in-battle Triangle menu, in AP order
legaia-patcher randomize --input DISC.bin --super-arts-pack                             # install ZetaPhoenix's Super Arts Pack: five Super Arts per character
legaia-patcher randomize --input DISC.bin --arts-ap-grant Vahn:RDLDL=10                   # Vahn's Burning Flare GRANTS 10 AP instead of costing it
legaia-patcher randomize --input DISC.bin --arts-ap-cost Vahn:RDLDL=5                     # ... or costs a flat 5 AP instead of the computed 50
legaia-patcher randomize --input DISC.bin --seed mart --shops shuffle --casino shuffle
legaia-patcher randomize --input DISC.bin --seed 0xC0FFEE --drops random \
    --encounters shuffle --steals shuffle --arts shuffle --doors shuffle --door-coupling coupled \
    --starting-items 3 --patch run.ppf --output patched.bin --manifest run.toml
legaia-patcher randomize --input DISC.bin --seed wild --encounters random \
    --unused-enemies --chests random --unused-items                  # bring back unused content
legaia-patcher randomize --input DISC.bin --seed chaos --encounters random \
    --encounter-scope world                                          # late-game monsters anywhere; over-strong fights go solo by default
legaia-patcher verify    --input DISC.bin --patch run.ppf       # apply + sanity-check
```

## What `randomize` does

`randomize` plans the run, applies it to an in-memory copy of the disc, diffs the
result against the original, and writes the changes as a **PPF 3.0** patch
(default `<input>.ppf`).

`--output` also writes a full patched `.bin` for local play, plus a matching
single-track Mode 2/2352 `.cue` beside it - some emulators reject a bare BIN
(mednafen does, on a >64 MiB image) and need the cue sheet to open it.

The seed is resolved from a number or a hashed string, and is always printed so a
run reproduces exactly. The same seed yields a byte-identical patched image and
PPF.

`--dry-run` reports the plan without writing. `--manifest` writes a small TOML
record of the seed, options, and change counts - it embeds no game bytes, so it
is safe to share.

`randomize` and `verify` **refuse a non-USA disc**: every offset and code hook
targets the USA build (SCUS-94254), and a USA-built patch "applies" to a PAL
disc (SCES_019.44/.45/.46) but produces a corrupt hybrid. `verify` prints the
detected `disc:` label; `--allow-region-mismatch` overrides the guard when you
know the patch was built for that exact disc.

## `randomize` options

These passes take a **mode**: `shuffle` (permute the existing population -
the multiset is preserved), `random` (draw each slot from the valid pool), or
`none`.

| Mode option | Reassigns | Detail |
|---|---|---|
| `--drops` | monster item drops | [Equipment drops](loot-economy.md#equipment-drops) |
| `--encounters` | random-encounter formations | [Random encounters](encounters.md#random-encounters) |
| `--chests` | treasure-chest contents | [Treasure chests](loot-economy.md#treasure-chests) |
| `--shops` | what town stores sell | [Town shops](loot-economy.md#town-shops-what-stores-sell) |
| `--casino` | the casino prize exchange | [Casino prize exchange](loot-economy.md#casino-prize-exchange) |
| `--steals` | per-monster steal items | [Steal items](loot-economy.md#steal-items-evil-god-icon) |
| `--arts` | Tactical-Arts button combos | [Arts button combos](equipment-arts.md#arts-button-combos) |
| `--doors` | scene-transition exits | [Doors](navigation.md#doors-scene-transitions) |
| `--monster-stats` | enemy combat stats | [Monster combat stats](encounters.md#monster-combat-stats) |
| `--move-power` | special-attack power | [Special-attack power](battle-tuning.md#special-attack-power) |
| `--element-affinity` | the element-affinity matrix | [Element-affinity matrix](battle-tuning.md#element-affinity-matrix) |
| `--spell-cost` | spell MP costs | [Spell MP costs](battle-tuning.md#spell-mp-costs) |
| `--equip-bonus` | equipment stat bonuses | [Equipment stat bonuses](equipment-arts.md#equipment-stat-bonuses) |
| `--equip-mask` | who can equip each item | [Equip mask](equipment-arts.md#equip-mask-who-can-equip-what) |

The monster-stats / move-power / element-affinity / spell-cost passes are the
**battle-tuning** group; `--equip-bonus` and `--equip-mask` edit the equipment
table's stat tuple and equip mask respectively (disjoint bytes, so they compose).

**Code-hook features.** Each of these injects a same-size machine-code hook into
the retail executable to add behaviour the game has no table for. They are off
unless asked for:

| Option | Effect | Chance option | Detail |
|---|---|---|---|
| `--equipment-drops` | one extra random equipment piece per battle, on top of `--drops` and never disturbing it | `--equipment-drop-chance N` (default 5) | [Equipment drops](loot-economy.md#equipment-drops) |
| `--enemy-hp-bar` | a red HP gauge and numeral over every living monster in battle | - | [Enemy HP bars](added-mechanics.md#enemy-hp-bars) |
| `--flee-exp` | a successful escape banks a slice of the fled fight's experience | `--flee-exp-pct N` (default 5) | [Run-away EXP](added-mechanics.md#run-away-exp) |
| `--enemy-ally` | a random enemy is charmed onto the party's side as an uncontrolled ally (multi-enemy fights only) | `--enemy-ally-pct N` (default 20) | [Enemy ally (charm)](added-mechanics.md#enemy-ally-charm) |
| `--shiny-seru` | a capturable enemy spawns shiny: +35% stats, and its captured Seru deals +35% damage forever | `--shiny-pct N` (default 2) | [Shiny Seru](added-mechanics.md#shiny-seru) |
| `--seru-trade` | vendors swap one of a character's seru for another, reseeding every two in-game hours | `--seru-trade-offers N` caps offers per vendor | [Seru trading](added-mechanics.md#seru-trading) |
| `--jewel-fix` | the boss cinematic casts (Xain, Cort, the Delilas trio) respect elemental guards like every other special | - | [Jewel fix](added-mechanics.md#jewel-fix) |
| `--approach-softlock-fix` | a monster whose approach animation dies mid-walk is re-staged and resumes walking instead of parking the battle forever (the "endless camera orbit") | - | [Approach-softlock fix](added-mechanics.md#approach-softlock-fix) |
| `--fortress-encounter-fix` | Jette's Absolute Fortress stops obeying the Floating Castle's stale "no battles" flag, so a save that left the castle with under a minute on the clock gets its random battles (and the Door of Light there) back | - | [Fortress encounter fix](added-mechanics.md#fortress-encounter-fix) |
| `--conkram-freeze-fix` | the Room of Mirrors scene in present-day Conkram no longer locks up on an emulator that runs the CPU faster than a console; a failed effect allocation drops one particle or gets a stand-in node, with no `PRG ERR` readout | - | [Conkram freeze fix](added-mechanics.md#conkram-freeze-fix) |
| `--delilas-challenge` | a fourth Muscle Dome enrollment option: a new 2-round arena course (Che & Lu double-team, then Gi; a clear pays 5000 coins + a Honey); unlocks after the Koru event | - | [Delilas Challenge](added-mechanics.md#delilas-challenge) |
| `--delilas-party V,N,G` | play as the Delilas siblings: the party wears Gi / Lu / Che battle models (any permutation over Vahn, Noa, Gala) while the ravine duels + dome Master legs field Vahn / Noa / Gala models | - | [Delilas party swap](added-mechanics.md#delilas-party-swap) |
| `--delilas-arts-voice MODE` | with the swap: what the arts shout AND Super/Hyper fanfare banks carry - `original` (default; the retail hero shouts stay), `adjusted` (re-voiced toward the siblings), `removed` | `original` | [Delilas party swap](added-mechanics.md#delilas-party-swap) |
| `--delilas-moves MODE` | with the swap: whose animations the hero's Tactical Arts play - `hybrid` (default; only the signature Hyper is the sibling's), `delilas` (whole art archive rebuilt from the sibling's clips, arts renamed, non-essential arts hidden) | `hybrid` | [The Delilas move set](../randomizer-delilas.md#the-delilas-move-set) |
| `--custom-items` | inject three brand-new items (Nature's Elixir / Ra-Seru Tear / Fury Bloom) into cut item slots; `random` drop/chest/steal modes add them to the fill pool, and with `--delilas-challenge` they replace the Honey clear reward | - | [Custom items](../randomizer-delilas.md#completion-reward---a-honey-or-three-custom-items) |
| `--fishing-price ITEM=POINTS` | set the fishing-exchange point cost of a prize (e.g. the Buma Water Egg); the price also gates when the prize appears | repeatable / comma-separated | [Fishing prize prices](loot-economy.md#fishing-prize-prices) |
| `--rename-location INDEX=NAME` | rename a world-map location (save / load / pause + quick-travel menu), e.g. an element cave to match a re-elemented party | repeatable | [Location names](navigation.md#location-names) |
| `--earth-egg-price VALUE` | set the casino-coin threshold to obtain the Earth Egg (Sol Tower Prize Counter; retail 100000), gate + debit together | single value | [Earth Egg coin threshold](loot-economy.md#earth-egg-coin-threshold) |
| `--arts-power COMBO=VALUE` | rebalance a Tactical Art's per-strike damage-power bytes, targeted by input combo (`RDLDL=0x16`); `VALUE` is a power tier `0x0C..=0x1F` or `0` to disable | repeatable / comma-separated | [Arts damage power](equipment-arts.md#arts-damage-power) |
| `--super-art-power NAME=VALUE` | the same rebalance for a **Super Art**, targeted by name (`"Tri-Somersault"=0x1A`); Super Arts carry no combo, no arts-table row and no AP cost of their own, so name is their only key | repeatable / comma-separated | [Super Art damage power](equipment-arts.md#super-art-damage-power) |
| `--show-super-arts` | list a character's Super Arts on the in-battle Tactical-Arts list, which retail never draws: once performed, sorted in by AP, with name, chain AP and the arrows you type; mutually exclusive with `--shiny-seru`, the arts AP overrides and `--delilas-challenge` | flag | [Show Super Arts](equipment-arts.md#show-super-arts-on-the-in-battle-move-list) |
| `--super-arts-pack` | install the **Super Arts Pack by ZetaPhoenix**: fifteen extra Super Arts, five per character, each with its own name, hit count and animation; his block and hook words are installed byte-for-byte, parked in the `DMY.DAT` annex and streamed to `0x801FD000` at battle load. Ships with the author's name-banner fix. Mutually exclusive with `--shiny-seru`, `--show-super-arts`, the arts AP overrides and `--delilas-challenge` | flag | [Super Arts Pack](equipment-arts.md#super-arts-pack-by-zetaphoenix) |
| `--arts-ap-grant [CHAR:]COMBO=AMOUNT` | make a Tactical Art **grant** `AMOUNT` AP (Spirit, clamped at 100) instead of costing it, admitting it at any AP level; a code hook into the party arts queue-builder. Keyed per (character, arts row). Mutually exclusive with `--shiny-seru` | repeatable / comma-separated | [Arts AP override](equipment-arts.md#arts-ap-override) |
| `--arts-ap-cost [CHAR:]COMBO=AMOUNT` | set what a Tactical Art **costs** in AP (`1..=100`), replacing retail's computed cost. Same hook, same keying, same exclusivity; the art's menu AP number is rewritten to match | repeatable / comma-separated | [Arts AP override](equipment-arts.md#arts-ap-override) |
| `--spirit-ap AP` | set how much AP the Spirit command charges into the battle gauge (retail 32): `0` = defence boost only, `100` = one press fills the gauge, negative = Spirit drains the gauge | single value -100..=100 | [Spirit AP](equipment-arts.md#spirit-ap) |
| `--damage-ap AP` | set how much AP taking damage charges into the battle gauge, per 100% of max HP lost (retail 100): `0` = damage never feeds the gauge, negative = being hit drains it | single value -200..=200 | [Enemy-damage AP](equipment-arts.md#enemy-damage-ap) |
| `--oscillating-ap [DAMAGE_PCT]` | every battle, deal each Tactical Art at random onto the **cost** side (retail) or the **grant** side (castable at any AP, gives its AP back, deals `DAMAGE_PCT` percent of its damage); re-rolled per art per battle, and the in-battle arts list shows a grant-side art as `0` AP. Mutually exclusive with every other arena feature | single value 0..=100, default 20 | [Oscillating AP costs](equipment-arts.md#oscillating-ap-costs) |
| `--enemy-stat-scale MULT`, `STAT=MULT,...` or `GROUP:SCALE\|...` | scale enemy combat stats (HP / MP / ATK / UDF / LDF / INT / SPD), story bosses included; one number scales all seven, a `stat=mult` list scales only what it names, and a `regular:`/`boss:` split gives random encounters and set-pieces their own scale. Nothing moves between monsters, and EXP / gold / drops are untouched | each value 0.1..=5 | [Enemy difficulty scale](battle-tuning.md#enemy-difficulty-scale) |
| `--exp-scale MULT` | scale every monster's base EXP reward - the victory payout, its party split and the `--flee-exp` grant all read the scaled field; gold and drops stay retail | 0.1..=5 | [Experience multiplier](battle-tuning.md#experience-multiplier) |
| `--gold-scale MULT` | scale every monster's base gold reward - the victory payout's halvings and the Golden Book bonus apply on top; EXP and drops stay retail | 0.1..=5 | [Gold multiplier](battle-tuning.md#gold-multiplier) |
| `--seru-catch-rate PCT` | override every capturable Seru's catch chance with one flat percent (the odds a killing blow absorbs its magic; retail 1..=80% per monster); only the 63 capturable records are touched | 0..=100 | [Seru catch rate](battle-tuning.md#seru-catch-rate) |
| `--enemy-attack-count MULT` | scale how many hits enemies land with their standard attacks - divides each attack entry's AGL price so the per-round AGL gauge affords proportionally more (or fewer) strikes; a retail attacker always keeps at least one hit per turn | 0.1..=5 | [Enemy attack count](battle-tuning.md#enemy-attack-count) |

**Tuning the encounter and door passes:**

| Option | Meaning |
|---|---|
| `--encounter-scope` | Pool an encounter roll draws from: `scene` (default), `kingdom`, or `world`. |
| `--no-solo-strong-encounters` | Opt out of the solo-strong pass, which is **on by default whenever `--encounters` is set**: it forces an over-strong randomized fight down to a lone enemy. See [Random encounters](encounters.md#random-encounters). |
| `--solo-strong-threshold N` | Cut-off for "over-strong", as a percent of the area's native average (default 200). |
| `--door-coupling` | `coupled` (default, bidirectional) or `decoupled` (one-way). |

**Seeding the new game.** `--starting-items N` seeds `N` random consumables
(0 = vanilla). The random fill shares a **seven-slot capacity** with the
convenience toggles below, additively - five slots with `--all-warps`. See
[Starting-bag convenience toggles](new-game.md#starting-bag-convenience-toggles).

| Option | Meaning |
|---|---|
| `--door-of-wind [N]` | Add `N` Door of Wind, the warp consumable (default 10). |
| `--incense [N]` | Add `N` Incense, the encounter-rate consumable (default 10). |
| `--speed-chain [N]` / `--chicken-heart [N]` / `--good-luck-bell [N]` | Add those accessories (default 1 each). |
| `--start-with id[:count],…` | Seed explicit item(s) on top - any id, consumable / equipment / accessory. |
| `--all-warps` | Unlock every Door-of-Wind destination from the start. |
| `--starting-level N` | Begin at level `N` instead of 1 (0/1 = vanilla; range 2..=14). See [Starting level](new-game.md#starting-level). |

**Toggles:**

| Option | Meaning |
|---|---|
| `--unused-enemies` / `--unused-items` | Re-introduce content the game ships but never surfaces. See [Unused content](content-art.md#unused-content). |
| `--weapon-specialty` | Reassign which weapon class each character favors. See [Weapon specialty](equipment-arts.md#weapon-specialty). |
| `--swing-cost CHAR:ITEM[:up]=COST` / `--equip-owner ITEM=OWNERS` | Manual edits: price one Arts-bar command (a weapon, Ra-Seru arm or footwear record) for one character, or set who can equip an item. See [Equipment editor](equipment-arts.md#equipment-editor-command-costs-and-equip-owners). |

## Reading the disc without patching it

`verify` applies a PPF to a copy of the user's disc and confirms the result still
parses end to end. It is the recipient's check that a shared patch + seed match
their own disc - including the region: it prints the detected `disc:` label and
refuses a non-USA disc unless `--allow-region-mismatch` is passed (see above).

The `drops`, `chests`, `shops`, `casino`, `steals`, `arts`, `doors`,
`starting-items`, `monster-stats`, `move-powers`, `affinity`, `spell-costs`,
`equip-bonuses`, `weapon-specialty`, and `equipment` subcommands **write nothing**. They
decode the randomizable populations off the user's disc and print them, with item
ids and names resolved from the disc's own SCUS table, and chests and doors
grouped by scene via CDNAME.

`monster-block`, `monster-model` ([custom monster
models](content-art.md#custom-monster-models)) and the `tim-*` family ([texture
replacement](content-art.md#texture-replacement)) are the manual-edit subcommands.
`monster-block`: `--dump` LZS-decodes a
single monster's `battle_data` block (PROT 867) to a file for hex editing, and
`--write` re-packs the edited block into its fixed `0x14000`-byte slot on a
copy of the disc (`--output` / `--patch`), through the same
`DiscPatcher::patch_monster_slot` path the stat randomizer uses. The
walkthrough lives in the
[modding guide](../../guides/modding-and-translation.md).

Two are worth knowing about specifically. `chests` lists the exact 275-site
treasure population the chest randomizer reassigns - the natural place to audit
for quest / key items a run might want to keep static. `doors` lists every
scene-transition exit (home scene → destination + entry tile) with its shuffle
class: walk-door (the pool) versus excluded script/cutscene-invoked or world-map
transition (see [Doors](navigation.md#doors-scene-transitions)).
