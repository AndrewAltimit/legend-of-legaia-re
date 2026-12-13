# Randomizer: encounters and monster stats

Part of [the randomizer / disc patcher](../randomizer.md): random encounters and monster combat stats.

## Random encounters

Formations live in the per-scene MAN asset (type `0x03`, descriptor index 2 of a
scene bundle), inside an LZS stream; each formation record is
`[3 reserved][u8 count 0..4][u8 ids...]` (see
[encounter records](../../formats/encounter.md)). `apply::randomize_encounters`
walks every PROT entry, and for each scene bundle it locates the MAN
(`SceneEncounters::locate`, straight from the entry bytes - no engine
dependency), decompresses it, rewrites the formation monster ids
(`Shuffle` redistributes the existing ids, `Random` draws from the pool),
recompresses, and writes the stream back over the original (the LZS decoder
stops at the descriptor's decompressed size, so a same-or-shorter re-pack is
safe). The id pool is **per scene** - only ids the scene already uses - so every
swapped-in monster is one the scene loads; no missing model, no crash.

**A scene's MAN arrives two ways, and the sweep walks both.** The common carrier
is the bundle descriptor above. The other is a raw type-3 chunk of a
`DATA_FIELD` streaming entry, which is how the v12-family dungeons ship theirs -
`rikuroa`, `rikuroa2`, `dolk2`, `rayman`, `station`, `balden2`, `ropeway2`,
`taiku`, `taiku2`, `doman`, `nilboa2`, `edbalden`, `eddoman`. Mt. Rikuroa has no
bundle MAN anywhere in its CDNAME block, so a bundle-only sweep leaves that
dungeon's enemies exactly as authored however wide the pool is set.
`SceneEncounters::locate_streaming_mans` is the second locator; a block that
carries both gets both, because the streaming one is a story-state variant of
the same scene and leaving it vanilla makes a randomized dungeon revert to
retail enemies once the flag selecting that variant is set. A chunk payload is
stored uncompressed, so its rewrite is same-size by construction and needs no
re-pack; a chunk whose declared size runs past the entry end (the
`DataFieldTruncated` tail the runtime extends by streaming DMA continuation) is
skipped rather than clamped.

**Chests use the same two carriers.** `apply::current_chests` and the chest
shuffle walk the bundle MAN and every streaming-chunk MAN, so the v12-family
dungeons' loot joins the pool - Mt. Rikuroa's seven chests, Mt. Balden 2's
twenty-four, and the rest of the set listed above. `set_site` swaps the
`GIVE_ITEM` operand and its `0xC2 <item_id>` name escapes, all single bytes, so
a raw-carrier rewrite is same-size like the formation one.

A site whose granted id **names no item** is dropped from the population rather
than shuffled. The give-site walk is structural - it recognises the op and takes
its operand - so on a carrier the bundle sweep never reached it can surface an
id outside the item table. Randomizing one is wrong under either reading: a
false positive would corrupt script bytes, and a genuine grant of an unused slot
would donate a nameless item into a real chest. The mask is the SCUS item table's
"has a name" column, not the shop pass's "has a price" - a chest legitimately
grants unsellable quest items.

**Bosses are protected.** A scene's formation array mixes random encounters with
*scripted* fights the field VM engages by explicit index - boss battles (the Rim
Elm Tetsu tutorial, Cort, Songi, …) and story encounters. Only the genuinely
random formations are touched: the encounter section's region records each name
a `[formation_range_base, +count)` slice **and** a `rate_increment` (the per-step
amount added to the encounter counter inside that region's AABB), and a region
with `rate_increment == 0` never triggers an encounter, so it can reference a
formation without ever rolling it. `SceneEncounters` marks a formation random iff
some **`rate_increment > 0`** region reaches it (the retail position-aware roll
`FUN_801D9E1C`); formations reached only by rate-0 regions (or no region) are
left byte-identical. town01 is the canonical case - its rate-0 regions cover
formations 2..=4, but the only rate>0 regions reach 0..=2, so Tetsu at index 4 is
correctly left alone. The candidate pool for `Random` is likewise the random
formations' ids only, so a roll never drops a boss into an ordinary encounter.

**An explicit id guard backs the heuristic.** The region-rate test classifies
every story boss's formation as scripted with one exception: the early **Gimard**
Seru-boss fight sits at a formation index a rate>0 region's range happens to span,
so the heuristic alone would treat it as random - and a roll could then replace
that mandatory tutorial fight (stranding a fresh save) or donate Gimard, a
boss-tier enemy, into an ordinary early encounter. `encounter::PROTECTED_FORMATION_IDS`
lists the ids that must never be a random encounter (Gimard, id 10); `locate`
forces any formation holding one back to scripted, and such ids never enter a
donor pool, so the fight ships exactly as authored regardless of the region
layout. (The first wild Piura are deliberately not listed - they are genuine
random encounters.) This mirrors the stat-side guard
(`monster_stats::PROTECTED_MONSTER_IDS`, which also pins Gimard) and is validated
on a real disc by `tests/encounter_patch_real.rs`
(`protected_formations_survive_every_encounter_mode`).

**Pool scope (`--encounter-scope`).** By default the pool is per scene, but
`apply::randomize_encounters_scoped` widens it to one of three
[`EncounterScope`] settings:

| Scope | Pool a scene draws from | Effect |
|---|---|---|
| `scene` (default) | the scene's own monsters | classic; difficulty stays local. |
| `kingdom` | every monster in the scene's **kingdom** (Drake / Sebucus / Karisto) | "within a region": late Drake monsters can appear in early Drake, but nothing crosses a kingdom boundary. |
| `world` | every monster on the disc | "across regions": a late-game Karisto monster can appear in the opening Drake caves. |

A scene's kingdom is the kingdom whose leg of the story it is played in: the
kingdom of the nearest overworld (`map01` / `map02` / `map03`) its doors are
reached from. The late-story returns to Drake ground (`jou`, Rim Elm under the
Juggernaut; `edteien`, the first ending beat) count with Karisto although
`map01`'s doors lead to them, and so does everything reached through them (the
Bio Castle, the ending chain) or from Karisto ground (`town0d`, the Rim Elm
revisit past Conkram's ending leads to). The partition is a table keyed by
CDNAME label in [`kingdom`](../../../crates/patcher/src/kingdom.rs), resolved
against the user's disc at runtime (entry index to CDNAME block to label).

The CDNAME block order cannot stand in for that table. The blocks after `map01`
are not all Sebucus: `garmel` (Zeto's Dungeon), `vozz` (East Voz Forest),
`keikoku`, `rikuroa` / `rikuroa2` (Mt. Rikuroa) and `jiji` (Ancient Wind Cave)
are Drake scenes `map01`'s doors lead to, `conc` is past Conkram, and `tower`,
`teien`, the Fire Path and Mt. Letona are Sebucus scenes filed after `map02`. A
partition on the overworlds' block positions put Mt. Rikuroa, the second dungeon
of the game, in the Sebucus pool, where it drew Nova, Nova Lv2 and High Gomboo;
it put past Conkram there too, so every Sebucus area (Jeremi, Ratayu, the Fire
Path) could draw Kemaro Lv2 and Slippery, past Conkram's monsters (Kemaro Lv2 is
also a Jette's Fortress monster). Patches made with the patcher releases before v1.44.0 carry
that partition.

`tests/encounter_scope_real.rs` holds the table to the disc's own door graph
(`kingdom_table_matches_door_graph`): a breadth-first walk over every scene
MAN's `0x3F` scene-change doors, seeded at the three overworlds and at the named
late-story returns, gives each scene the kingdom of its nearest seed, and every
scene with a random encounter must be tagged with that kingdom. The walk never
steps through an overworld, a return, or `dream` (Noa's Dreams, whose doors
hand the player back to an inn in any kingdom); the two encounter scenes no
door leads into take a sibling's kingdom (`rikuroa2` Mt. Rikuroa's, `edbalden`
the ending beat its door leads to). `kingdom_scope_cells_draw_only_home_monsters_many_seeds`
then randomizes under `kingdom` scope (both modes, eight seeds, solo-strong on)
and requires every cell on the patched disc to seat only monsters whose retail
encounters place them in that cell's kingdom, with both kingdoms taken from the
door walk rather than the table. In the browser,
`balanced_kingdom_scope_keeps_every_cell_in_its_kingdom` (`crates/web-patcher`)
runs the page's own stage driver with the Balanced preset's options, door
shuffles included, and checks the finished image the same way. A scene the
table does not name keeps to its own monsters and donates none.

`kingdom` scope needs `CDNAME.TXT`; `world` does not. The wider pools rely on the
battle loader streaming a monster's archive slot on demand by id, so an
out-of-area enemy still loads and renders.

`Random` fills each scene's slots independently from its scope pool. `Shuffle`
conserves the scope-wide id **multiset** - it pools every random-encounter id in
the scope, permutes it once, and redistributes it across the scope's scenes, so
monsters move between scenes (and, for `world`, between kingdoms) while the
overall monster census is unchanged. Because a cross-scene shuffle is only
multiset-preserving if every shuffled scene is actually written back, any scene
whose recompressed MAN overflows its footprint is *locked to its original* and
the rest are reshuffled (a fixpoint), so a re-pack skip never duplicates or drops
a monster. Every scope×mode combination is byte-deterministic for a fixed seed
and validated on a real disc by `tests/encounter_scope_real.rs` (kingdom
confinement, no monster native only to a later kingdom in any area under
`kingdom`, cross-kingdom mixing under `world`, per-scope multiset conservation,
boss survival, EDC/ECC validity).

**Solo strong fights (on by default; `--no-solo-strong-encounters` opts out).**
The wider scopes can drop a late-game heavy hitter into an early area; left as a
pack of 2+ that is a soft-lock. `apply::randomize_encounters_full` adds a
`SoloStrongConfig` pass - applied to **every** CLI encounter run unless opted out
- that forces any such fight to a **single** enemy. It runs as a post-step over
the already-randomized scenes, so it composes with every scope×mode without
touching their multiset bookkeeping (and `solo == None` reproduces the prior
output byte-for-byte - the archive isn't even read):

- Each monster is scored by its **combat-stat budget**
  (`monster_stats::combat_power` - the sum of every combat stat except MP, which
  gates the AI spell economy rather than raw danger), built once into a
  `MonsterPowerTable` keyed by the formation byte (the 1-based `battle_data` id).
- Each scene's **native baseline** is the mean power of its *original* random
  monsters (`SceneEncounters::baseline_power`, captured before randomizing) - the
  area's authored difficulty, the stand-in for "how strong the party is here".
  It is taken per MAN carrier, the bundle MAN and each streaming-chunk MAN alike:
  the v12-family dungeons (Mt. Rikuroa, Drake Castle after the Mist, the Floating
  Castle, Usha) carry their table only as a streaming chunk, and a bundle-only
  pass left exactly those dungeons outside the rule.
- `SceneEncounters::enforce_solo_strong` collapses every multi-monster random
  formation whose strongest member clears `threshold_pct`% of that baseline
  (default `200` = twice the area's norm): keep the strongest monster in slot 0,
  zero the rest, set `count := 1`. The count byte and dropped id bytes all live
  inside the formation record's fixed stride, so it stays a same-size in-place
  edit; a scene whose collapsed MAN no longer re-packs is skipped, like the rest.

Scripted/boss formations are never eligible (same `is_random_formation` gate), so
this only ever thins a *random* pack. Validated on a real disc by
`tests/solo_strong_encounter_real.rs`: a World-scope random pass produces strong
packs without the option (some of them in streaming-only dungeons) and **zero**
with it, across both carriers, non-vacuously, deterministically, and
EDC/ECC-valid. On by default in the web Balanced / Full Chaos presets.

**Battle-load safety cap (unconditional).** Two retail engine limits bound what
a formation may hold, and retail authoring satisfies both everywhere - a
kingdom/world-scope pass can violate both (see the
[heap-budget + species-rebuild sections of `battle.md`](../../subsystems/battle.md#the-battle-heap-budget---why-a-formation-of-large-distinct-bosses-cannot-load)):

- **At most 2 distinct species per formation.** The battle setup
  `FUN_80055B6C` species-order rebuild holds "the other species" in a single
  register; a third distinct species is silently dropped-and-duplicated
  (`[a,b,c]` loads as `[c,c,a]`) on half of all rolls, and on the other half
  all three decoded blocks stream.
- **A bounded distinct-species heap cost.** The battle heap's malloc is
  unchecked; a formation whose distinct blocks (each costing its decoded
  `block[+0x08]` bytes) exceed the workable budget writes the decoded block
  over kernel RAM - a silent hang at battle load. Reproduced live on a
  balanced-preset disc: three kingdom-shuffled trios at 169-180 KB each froze
  or heap-exhausted, where the disc's authored maximum (~124 KB) always loads.

`randomize_encounters_full` therefore always runs
`SceneEncounters::enforce_species_limits` as its last post-pass, over **both**
MAN carriers: any random formation with more than 2 distinct species or a
distinct-species cost above the disc's own authored maximum
(`apply::battle_load_budget` - self-calibrating, read before any edit) has its
costliest species merged into its cheapest until both limits pass. Monster
count is preserved, no new id enters a scene, scripted/boss formations are
never touched, and the pass is a no-op unless the randomization itself
manufactured a violating formation. Reported as `battle_load_capped`;
validated on a real disc by `tests/encounter_battle_load_cap_real.rs`
(authored tables satisfy both limits; a guard-free kingdom shuffle violates
them; the full pipeline leaves zero violations, EDC/ECC-valid and
seed-deterministic).

## Monster combat stats

`--monster-stats` redistributes every enemy's combat stats across the
`battle_data` archive (PROT 867). Each monster's record carries its stats as
`u16` halfwords at fixed offsets in the decoded block (HP `+0x0C`, MP `+0x10`,
then ATK / UDF / LDF / INT / SPD; see
[battle-data-pack.md](../../formats/battle-data-pack.md) and the
[monster stat-record archive](../../formats/battle-data-pack.md) docs). The
randomizer works **column-wise**: it collects each stat field across the whole
populated roster, then `Shuffle` permutes that column (a 1:1 reassignment, so
the multiset of, say, every monster's HP is exactly preserved - the overall
difficulty budget stays put, only *which* monster is tanky changes) while
`Random` draws each cell from the column pool. The AGL action gauge (`+0x0E`) is left
alone, since it gates the AI's action economy rather than player-facing
difficulty. Each edit re-packs the monster's slot through the same
decompress → edit → recompress path as the drop randomizer
(`monster::repack_slot`); the decoded length is unchanged, so every slot keeps
its `0x14000`-byte footprint (a slot too tight to re-pack is skipped, as with
drops). `legaia-patcher monster-stats` lists the current stats.

A set of scripted enemies (`monster_stats::PROTECTED_MONSTER_IDS`) is excluded
from the pass entirely - both as a source and a target - so each keeps its
original stats and never donates them to another monster. Two kinds qualify. The
**early tutorial enemies** (the Rim Elm sparring partner and the first wild
Piura): the sparring fight is unwinnable by design and has no game-over branch,
so a hard-hitting attack could one-shot the party and soft-lock a fresh game, and
the early wild enemies are fragile by design. The **story bosses** (Gimard,
Caruban, Zeto, Songi, Berserker, Tetsu, Dohati, Xain, the three Delilas, Gaza,
Zora, Jette, Cort - every version of each): their set-piece fights are tuned around
scripted HP/phase triggers, so scrambling their stats can make a mandatory fight
unwinnable, and leaking a boss's extreme stats onto a trash mob would wreck
balance. This is the stat-side companion to the encounter randomizer already
leaving those formations scripted. Under `Shuffle` the column multisets are still
exactly preserved (the pinned values are conserved in place).
