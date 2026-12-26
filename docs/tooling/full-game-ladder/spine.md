# Full-game ladder: the spine

Part of [the full-game ladder](../full-game-ladder.md): the list of story milestones, the retail
save behind each one, and the waypoints between them.

## Milestones and anchors

The spine is the sequence of main-story milestones, New Game (`opdeene`) to the credits crawl
(`edlast`). Each milestone names its scene and a **retail anchor**: a save on one of the library's
memory cards, by card file and save name, or a catalogued save state, by `scripts/scenarios.toml`
label and backup fingerprint. The anchor's bytes are read at test time and never committed.

From either kind the ladder reads the same span, the SC save window: `0x2000` bytes from RAM
`0x80084140`, the size of a memory-card save block (`block_offset = ram - 0x80084140`;
[`save-record.md`](../../formats/save-record.md)). The game's save composer copies the first
`0x1A18` of those bytes (the [save
block](../../reference/memory-map/work-area.md#save-block-0x80084140-0x80085b57),
`0x80084140..0x80085B57`) to the front of the card block, and its loader copies only those bytes
back, so a card save and a live state agree on that span. Everything that the ladder reads is
inside it: party records, bag, gold, the system-flag bank at `0x80085758`, the scene label at
`0x80084548`, and the field position snapshot at `0x80084568` / `0x8008456C`.

### Order

The order comes from the anchors:

- The two playthrough cards are one run. Their play-time counters (`0x80084570`) and system-flag
  populations rise together across every save.
- Chapter 1 before Mt. Rikuroa has no card save. Its anchors are states from several sessions,
  ordered by flag inclusion: a state whose set flags are, except for a few optional ones, a subset
  of another's comes first.
- The ending anchor is a debug credits run, so it anchors the scene and is
  excluded from the order check (`order_check = false`).
- `west_voz_forest` (scene `vell`) is placed by the flag that its entry writes. `0x489` (setters
  `vell` P1[0] and `map02` P2[13]) is clear in every anchor through `dolk2_market_noa` and set in
  every card save from `PRO-01` on, so the playthrough's first visit falls between
  `drake_castle_revisited` and `voz_forest`.

The anchor of `west_voz_forest`, `vell_fog_field`, is a state standing outside Rim Elm that was
moved onto the door tile, so its flags are that state's plus `vell`'s three entry writes. It
anchors the scene, but neither the order (`order_check = false`) nor the next segment's seed
(`seeds_next = false`): `voz_forest`'s segment seeds from `dolk2_market_noa`, the last save that
the run made before it.

### What part A checks

Part A (`part_a_spine_is_anchored_ordered_and_routed`) derives all of this again: every anchor
loads and is in the scene that the spine names, the flag-inclusion order holds pair by pair, every
reach flag is set in its own anchor, every waypoint is a disc scene, and the route between
consecutive milestones exists in the disc's scene graph. It prints that route with its hop kinds:

| Arrow | Hop |
|---|---|
| `>` | A `0x3F` scene change a walk-on `.MAP` band reaches. |
| `=>` | A `0x3F` that is only in a talk, touch or scripted record. |
| `~fmv~>` | An FMV hand-off (`4C E2 id`) from a walk-on record; the destination is retail's post-play dispatch (`FUN_801CEA3C`). |
| `~fmv=>` | An FMV hand-off from a record no walk-on band reaches. |

Routes are cheapest-first with walk-on hops preferred, so a `=>` in a route
means no all-walk-on route exists.

### When a milestone is reached

| Kind | Condition |
|---|---|
| `scene` | in the scene, walking |
| `control` | and the pad is back |
| `flags` | and every reach flag is set; used for two consecutive milestones in one scene |

Each reach flag is one that the anchor gained over its predecessor and that a clean partition-2
SET site in that scene writes, per the disc-wide system-flag census. Entry-script writes are
excluded because they fire on every visit. Part A prints the candidates. A `scene` milestone that
a scripted chain only passes through is reached on the landing: the ending's `edteien` is one link
of the credits chain that runs on to `edlast`, and its anchor is a state taken mid-cutscene there.

## Waypoints

A milestone may also name `via` scenes: story waypoints through which the retail run passed
between the previous milestone and this one, as the anchors show, and which the cheapest route
skips. They are visited in order, each with its beats pass played, before the route heads for the
milestone's own scene. Each carries a comment in the spine naming the flags that put it there:

| Milestone | Waypoints | Why the cheapest route is not the story's |
|---|---|---|
| Fire Path | `geremi`, Vidna, `ropeway2`, `geremi`, `stone` | `stone` holds the Star Pearl that opens the `tunnela` door; the cheapest route rides `ropeway2`'s elevator, whose door opens only after Xain. Zalan hands the pearl over only once `0x321` is up: Cara's meeting, which `ropeway2` P0[16] spawns (P2[18]). |
| Rogue Tower | `conc3` | Its P2[10] sets the `0x3E5` the `juui1` hand-off in `conc2` waits on. |
| Zora Castle | `nilboa` (its own start scene), then `deene` and `son` | Koru's fight thaws the overworld's way south ([route notes](route-notes.md)). |
| Noaru Valley | `chitei2` (its own start scene), then `concend`, `jou` and `retockin` | `chitei2`'s chain ends on the `0x4C8` that opens the `map03` portal to `concend`; the way back from Drake was by land and cart, not the Uru Mais warp. |
| Sol Tower | `dohaty` (its own start scene) | Its P2[13] sets the `0x1D4` every `station` placement, the ticket seller among them, waits on. |
| Sol Tower B2 | `kor5` (its own start scene), then `koin2`, `koin4`, `koin2` | Gaza's first fight on Sol's roof ([route notes](route-notes.md#sol-tower)), then the [Sage's Gate errand](story-waits.md#an-errand-the-story-waits-on): the chests in `koin2`, the bread in `koin4`, then the chests again. |
| Zeto's dungeon | `vozz` (its own start scene) | A run that walks in from Drake arrives at `vozz`'s east mouth and can walk straight back out to `map01`, on the side `garmel`'s door is not; the way on is the Genesis Tree beat (`vozz` P1[7]), whose flight lands by `bylon`. |
| Sky Gardens | `garmel` (its own start scene) | `garmel`'s transport pads join the Songi band to the `map01` door, so the cheapest route leaves the dungeon; the story's way out is the Zeto fight (`garmel` P2[12], `0x198`). |
| Ratayu | `retona` (its own start scene) | A run that arrives at Mt. Letona's trailhead has reached the `mt_letona` milestone on its first step and would turn round; the anchor gained the summit chain (`0x354`..`0x357`, `0x367`). |
| Dohati Castle | `retock` (its own start scene), then `jagaroom` twice | Ratayu's west gate (`retock` P2[27]) turns the party back until `0x33E` is set. `jagaroom`'s entry script raises it only once Eliza's scene (`retock` P2[33], `0x33C`), the talk `jagaroom` P1[8] (`0x351`), the door cutscene `jagaroom` P2[8] (`0x33B`) and the return `jagaroom` P2[9] (`0x34F`) have played in that order. |

A milestone may name `continuous_via`, the waypoints that part C plays in place of `via`, where a
seeded segment starts past the story or its seated hand cannot play it. A `pad_via` does the same
for the seeded pad tier.

| Stretch | Waypoints in part C | Why |
|---|---|---|
| Dr. Usha's research | `korb3`, `map03`, `koin2` | Sol's stone maze and Gaza's second fight, the Genesis Tree, Etora's password ([Nivora](route-notes.md#nivora)). Gaza's second fight is the stretch's risk |
| Nivora | `doman`, Uru Mais and its three dreams, `doman` again | the same chain |
| West Voz Forest and Voz Forest | `bylon` on both stretches, `keikoku` on both sides of the first Biron visit | [below](#voz-forest-and-biron) |
| Zora Castle | `nilboa`, `bubu1`, `koin1b`, `bubu1`, `deene`, `son` | The seeded segment starts from an anchor whose flags the save bridge carries forward, but a run of its own has to raise the chain that opens `deene`'s dock ([route notes](route-joins.md)) |
| Conkram's Past | `son` | the crossing to `concnow` |

<a id="voz-forest-and-biron"></a>

### Voz Forest and Biron

`bylon` (Biron) and the ravine `keikoku` change with the West Voz Genesis Tree, so the order of
visits matters. A field-VM flag test jumps when the flag is set, so a record that "tests clear"
plays only before the flag is up.

| Where | Records | Condition | When |
|---|---|---|---|
| `keikoku` | mist beats P2[5] / P2[8] (`0x2B9`) | Biron's `0x29E` clear | before Biron |
| `bylon` | first-visit talks P1[36], P1[18], P1[5], P1[32], P1[33], P1[28] (`0x297`..`0x2A0`) | each branches to the mist once `vell` P1[3] has raised `0x2A1` | on the way to `vell` |
| `keikoku` | P2[6] (`0x2BA`) | the tree's `0x2B0` clear | on the way to `vell`, from the ravine's south entrance: it is south of the mist wall P2[7], whose post-Rikuroa arms only ever turn the party back |
| `bylon` | the mist chain (`0x2A2`..`0x2A7`: the mist arrives, Gala goes ahead into it and rejoins) | after the tree | on the way back |

The seeded segments start at Drake, before the tree, and cannot cross `bylon` without that chain.
The hall door P0[19] opens on its touch only once `0x2A0` is up, and East Voz's door P0[20] only
once the tree has raised `0x2A1`. The seeded pad tier therefore plays the chain as `pad_via`:
`keikoku`, `bylon`, `keikoku` on the way to `vell`, and for `voz_forest` on through `vell` (the
tree) and back through `bylon`.

`vell_fog_field` names the scene and not what the retail run had played on the way there, so the
stretch that ends at it steers its beats by the anchor after it as well, in part C and in the
seeded pad tier.

A waypoint whose own arrival script carries the party on counts as visited: `concend`'s P2[0] is
its beat, and it ends in the hop to `town0d`. One that carries it straight back to the scene from
which it came was a stay, not a visit: `jiji`'s inn sleeps the party over in `ropeway`, whose
arrival cutscene returns it to `jiji`.

### Waypoints of the continuous run
