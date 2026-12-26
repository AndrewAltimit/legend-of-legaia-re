# Randomizer: encounters and monster stats

Part of [the randomizer / disc patcher](../randomizer.md): random encounters and monster combat stats.

## Random encounters

`--encounters` changes which monsters appear in random fights. `shuffle` redistributes the
existing monsters, and `random` draws each slot from a pool, by default the monsters that the
scene already uses.

Formations are in the per-scene MAN asset (type `0x03`, descriptor index 2 of a scene bundle),
inside an LZS stream. Each formation record is `[3 reserved][u8 count 0..4][u8 ids...]` (see
[encounter records](../../formats/encounter.md)). For each scene bundle,
`apply::randomize_encounters` locates the MAN (`SceneEncounters::locate`, from the entry bytes),
decompresses it, rewrites the monster ids, recompresses it and writes the stream back over the
original. The LZS decoder stops at the descriptor's decompressed size, so a re-packed stream of
the same or a shorter length is safe.

### MAN carriers

A scene's MAN is stored in one of two places, and the patcher edits both:

- The bundle descriptor above, which most scenes use.
- A raw type-3 chunk of a `DATA_FIELD` streaming entry, which the v12-family dungeons use:
  `rikuroa`, `rikuroa2`, `dolk2`, `rayman`, `station`, `balden2`, `ropeway2`, `taiku`, `taiku2`,
  `doman`, `nilboa2`, `edbalden`, `eddoman`. Mt. Rikuroa has no bundle MAN anywhere in its CDNAME
  block. `SceneEncounters::locate_streaming_mans` finds these.

A block that has both gets both rewritten, because the streaming MAN is a story-state variant of
the same scene. If it were left alone, the dungeon would return to retail enemies once the flag
selecting that variant is set. A chunk payload is stored uncompressed, so its rewrite is same-size
and needs no re-pack. A chunk whose declared size runs past the entry end (the
`DataFieldTruncated` tail, which the runtime extends by streaming DMA continuation) is skipped.

Chests use the same two carriers. `apply::current_chests` and the chest shuffle walk the bundle
MAN and every streaming-chunk MAN, so the loot of the v12-family dungeons (Mt. Rikuroa's seven
chests, Mt. Balden 2's twenty-four and the rest) is in the pool. `set_site` changes the
`GIVE_ITEM` operand and its `0xC2 <item_id>` name escapes, all single bytes, so this rewrite is
same-size too.

A chest site whose item id has no name is left out of the shuffle. The walk recognises the
give-item op and takes its operand, so on a streaming carrier it can find an id outside the item
table. That is either a false match, where a write would corrupt script bytes, or a real grant of
an unused slot, which would put a nameless item into another chest. The test is whether the SCUS
item table gives the id a name; a price is not required, because chests also hold quest items that
cannot be sold.

### Scripted fights

Boss fights are not changed. A scene's formation array mixes random encounters with scripted
fights that the field VM starts by explicit index: boss battles (the Rim Elm Tetsu tutorial, Cort,
Songi, …) and story encounters.

The encounter section's region records tell them apart. Each names a
`[formation_range_base, +count)` slice and a `rate_increment`, the amount added to the encounter
counter per step inside that region's AABB. A region with `rate_increment == 0` never starts an
encounter. `SceneEncounters` marks a formation random if some region with `rate_increment > 0`
reaches it (the retail position-aware roll `FUN_801D9E1C`); every other formation is left
byte-identical. In town01, for example, rate-0 regions cover formations 2..=4 and regions with a
rate reach only 0..=2, so Tetsu at index 4 is left alone. The candidate pool for `Random` is also
limited to the ids of random formations, so a boss never appears in an ordinary encounter.

The early Gimard boss fight needs an explicit exception, because a region with a rate spans its
formation index. Without one, a roll could replace that mandatory tutorial fight and strand a new
save, or put Gimard into an ordinary early encounter. `encounter::PROTECTED_FORMATION_IDS` lists
the ids that must never be in a random encounter (Gimard, id 10). `locate` treats any formation
that holds one as scripted, and the ids never enter a pool. The first wild Piura are not listed,
because they are random encounters. The stat pass has the equivalent guard
`monster_stats::PROTECTED_MONSTER_IDS`, which also pins Gimard. `tests/encounter_patch_real.rs`
checks the rule on a real disc (`protected_formations_survive_every_encounter_mode`).

### Pool scope

`--encounter-scope` sets the pool that a scene draws from (`apply::randomize_encounters_scoped`,
[`EncounterScope`]):

| Scope | Pool a scene draws from | Effect |
|---|---|---|
| `scene` (default) | the scene's own monsters | difficulty stays local |
| `kingdom` | every monster in the scene's kingdom (Drake / Sebucus / Karisto) | late Drake monsters can appear in early Drake; nothing crosses a kingdom boundary |
| `world` | every monster on the disc | a late-game Karisto monster can appear in the opening Drake caves |

The wider pools work because the battle loader streams a monster's archive slot on demand by id,
so a monster from another area still loads and renders. `kingdom` needs `CDNAME.TXT`; `world` does
not.

`Random` fills each scene's slots independently from its pool. `Shuffle` pools every
random-encounter id in the scope, permutes it once and redistributes it across the scope's scenes,
so monsters move between scenes while the number of each stays the same. If a scene's recompressed
MAN does not fit its footprint, that scene keeps its original formations and the others are
reshuffled, repeating until everything fits, so a skipped scene never duplicates or drops a
monster. Every combination of scope and mode is byte-deterministic for a fixed seed.
`tests/encounter_scope_real.rs` validates them on a real disc: kingdom confinement, no monster
native only to a later kingdom in any area under `kingdom`, cross-kingdom mixing under `world`,
per-scope multiset conservation, boss survival and EDC/ECC validity.

### Which kingdom a scene is in

A scene belongs to the kingdom where the story takes place when you play it: the kingdom of
the nearest
overworld (`map01` / `map02` / `map03`) that its doors are reached from. The late-story returns to
Drake ground (`jou`, Rim Elm under the Juggernaut; `edteien`, the first ending scene) count as
Karisto although `map01`'s doors lead to them. So does everything reached through them (the Bio
Castle, the ending chain) or from Karisto ground (`town0d`, the Rim Elm revisit that past
Conkram's ending leads to). The table is keyed by CDNAME label in
[`kingdom`](../../../crates/patcher/src/kingdom.rs) and resolved against the user's disc at
runtime (entry index to CDNAME block to label). A scene that the table does not name keeps its own
monsters and donates none.

The order of the CDNAME blocks does not give the kingdom. Several blocks after `map01` are Drake
scenes that its doors lead to: `garmel` (Zeto's Dungeon), `vozz` (East Voz Forest), `keikoku`,
`rikuroa` / `rikuroa2` (Mt. Rikuroa) and `jiji` (Ancient Wind Cave). `conc` is past Conkram, and
`tower`, `teien`, the Fire Path and Mt. Letona are Sebucus scenes filed after `map02`. Patches
made with releases before v1.44.0 used block order. In those, Mt. Rikuroa, the second dungeon of
the game, drew Nova, Nova Lv2 and High Gomboo from the Sebucus pool, and every Sebucus area
(Jeremi, Ratayu, the Fire Path) could draw past Conkram's Kemaro Lv2 and Slippery (Kemaro Lv2 is
also a Jette's Fortress monster).

Three tests compare the table and its use with the disc:

| Test | What it checks |
|---|---|
| `kingdom_table_matches_door_graph` (`tests/encounter_scope_real.rs`) | every scene with a random encounter is tagged with the kingdom found by a walk over the disc's doors |
| `kingdom_scope_cells_draw_only_home_monsters_many_seeds` (same file) | after a `kingdom` run (both modes, eight seeds, solo-strong on), every cell has only monsters whose retail encounters are in that cell's kingdom, both taken from the door walk |
| `balanced_kingdom_scope_keeps_every_cell_in_its_kingdom` (`crates/web-patcher`) | the same on the finished image of the browser page's own stage driver, with the Balanced preset and its door shuffles |

The walk is breadth-first over every scene MAN's `0x3F` scene-change doors, starting from the
three overworlds and the named late-story returns, and each scene takes the kingdom of its nearest
start. It never steps through an overworld, a return, or `dream` (Noa's Dreams, whose doors lead
back to an inn in any kingdom). Two encounter scenes have no door leading in and take a related
scene's kingdom: `rikuroa2` takes Mt. Rikuroa's, and `edbalden` that of the ending scene its
door leads to.

### Solo strong fights

The wider scopes can put late-game monsters into an early area, and a group of two or more can be
impossible to win. The solo-strong pass reduces any such fight to a single enemy. It is on by
default whenever `--encounters` is set, `--no-solo-strong-encounters` turns it off, and the web
Balanced and Full Chaos presets include it. `apply::randomize_encounters_full` runs it
(`SoloStrongConfig`) after the scenes are randomized, so it works with every scope and mode; with
`solo == None` the output is byte-identical to a run without the pass.

- Each monster is scored by `monster_stats::combat_power`, the sum of its combat stats except MP,
  which limits its spells and does not measure danger. The scores are built once into a
  `MonsterPowerTable` keyed by the formation byte (the 1-based `battle_data` id).
- Each scene's baseline is the mean score of its original random monsters
  (`SceneEncounters::baseline_power`, captured before randomizing). It is taken per MAN carrier,
  because the v12-family dungeons (Mt. Rikuroa, Drake Castle after the Mist, the Floating Castle,
  Usha) have their table only in a streaming chunk.
- `SceneEncounters::enforce_solo_strong` collapses every random formation of two or more whose
  strongest member exceeds `threshold_pct`% of the baseline (default `200`). The strongest monster
  stays in slot 0, the other ids are zeroed and the count becomes 1. These bytes are all inside
  the record's fixed stride, so the edit is same-size. A scene whose collapsed MAN no longer
  re-packs is skipped.

Scripted formations are never eligible (the same `is_random_formation` test).
`tests/solo_strong_encounter_real.rs` checks on a real disc that a `world` random run produces
strong groups without the pass, some of them in streaming-only dungeons, and none with it, in both
carriers, deterministically and with valid EDC/ECC.

### Battle-load limits

The retail engine has two limits on what a formation may hold. Every retail formation is within
them, but a `kingdom` or `world` pass can exceed both, so the patcher always enforces them
([battle heap
budget](../../subsystems/battle.md#the-battle-heap-budget---why-a-formation-of-large-distinct-bosses-cannot-load)):

- A formation may hold at most 2 distinct species. The species-order rebuild in the battle setup
  `FUN_80055B6C` holds "the other species" in a single register. With a third species, half of all
  rolls drop it and duplicate another (`[a,b,c]` loads as `[c,c,a]`), and the other half stream
  all three decoded blocks.
- The distinct species must fit the battle heap. The heap's malloc is unchecked, so a formation
  whose distinct blocks (each costing its decoded `block[+0x08]` bytes) exceed the budget writes a
  decoded block over kernel RAM, and the game hangs at battle load. On a balanced-preset disc,
  three kingdom-shuffled trios at 169-180 KB each froze or exhausted the heap; the disc's largest
  authored formation (~124 KB) always loads.

`randomize_encounters_full` runs `SceneEncounters::enforce_species_limits` last, over both MAN
carriers. For any random formation with more than 2 species, or with a cost above the disc's own
largest authored formation (`apply::battle_load_budget`, read before any edit), it replaces the
costliest species with the cheapest until both limits hold. The monster count is kept, no new id
enters a scene, and scripted formations are not touched. The run reports the count as
`battle_load_capped`. `tests/encounter_battle_load_cap_real.rs` checks on a real disc that the
authored tables satisfy both limits, that a kingdom shuffle without the pass violates them, and
that the full pipeline leaves no violations with valid EDC/ECC and the same bytes per seed.

## Monster combat stats

`--monster-stats` redistributes every enemy's combat stats across the `battle_data` archive (PROT
867). `Shuffle` permutes each stat across the roster, so the set of HP values in the game stays
the same and only which monster has which one changes. `Random` draws each value from the same
column.

Each record holds its stats as `u16` halfwords at fixed offsets in the decoded block (HP `+0x0C`,
MP `+0x10`, then ATK / UDF / LDF / INT / SPD; see the [monster stat-record
archive](../../formats/battle-data-pack.md)). The AGL action gauge (`+0x0E`) is left alone,
because it sets how many actions the AI takes per round. Each edit re-packs the monster's slot as
the drop randomizer does (`monster::repack_slot`). The decoded length is unchanged, so every slot
keeps its `0x14000`-byte footprint, and a slot too tight to re-pack is skipped.
`legaia-patcher monster-stats` lists the current stats.

The enemies in `monster_stats::PROTECTED_MONSTER_IDS` are left out, both as a source and as a
target. Under `Shuffle` their values stay in place, so the column multisets are still preserved.
Two kinds are listed:

- The early tutorial enemies: the Rim Elm sparring partner and the first wild Piura. The sparring
  fight cannot be won by design and has no game-over branch, so a stronger opponent could kill the
  party in one hit and lock a new game. The wild enemies are weak by design.
- The story bosses, in every version of each: Gimard, Caruban, Zeto, Songi, Berserker, Tetsu,
  Dohati, Xain, the three Delilas, Gaza, Zora, Jette and Cort. Their fights are tuned around
  scripted HP and phase triggers, so shuffled stats can make a mandatory fight unwinnable, and a
  boss's stats on an ordinary enemy would upset the balance.
