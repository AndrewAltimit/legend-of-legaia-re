# Full-game ladder: the spine

Part of [the full-game ladder](../full-game-ladder.md): the main-story milestone sequence and how each milestone is anchored.

The spine is the main-story milestone sequence, New Game (`opdeene`) to the
credits crawl (`edlast`). Each milestone names its scene and a **retail
anchor**: a save on one of the library's memory cards, by card file and save
name, or a catalogued save state, by `scripts/scenarios.toml` label and backup
fingerprint. The anchor's bytes are read at test time and never committed.

The ladder reads the anchor's **SC save window**: `0x2000` bytes from RAM
`0x80084140`, the size of a memory-card save block
(`block_offset = ram - 0x80084140`; [`save-record.md`](../../formats/save-record.md)).
The game's save composer copies the first `0x1A18` of those bytes - the
[save block](../../reference/memory-map/work-area.md#save-block-0x80084140-0x80085b57),
`0x80084140..0x80085B57` - to the front of the card block, and its loader
copies only those bytes back, so a card save and a live state agree on that
span, and everything the
ladder reads lies inside it: party records, bag, gold, the system-flag bank at
`0x80085758`, the scene label at `0x80084548`, and the field position
snapshot at `0x80084568` / `0x8008456C`.

The order is the anchors' own:

- The two playthrough cards are one run. Their play-time counters
  (`0x80084570`) and system-flag populations rise together across every save,
  so they order themselves.
- Chapter 1 before Mt. Rikuroa has no card save. Its anchors are states from
  several sessions, ordered by flag inclusion: a state whose set flags are,
  save a few optional ones, a subset of another's comes first.
- The ending anchor is a debug credits run, so it anchors the scene and is
  excluded from the order check (`order_check = false`).
- `west_voz_forest` (scene `vell`) is placed by the flag its entry writes,
  not by its anchor. `0x489` (setters `vell` P1[0] and `map02` P2[13]) is
  clear in every anchor through `dolk2_market_noa` and set in every card
  save from `PRO-01` on, so the playthrough's first visit falls between
  `drake_castle_revisited` and `voz_forest`. The anchor, `vell_fog_field`,
  is a door-tile poke from a state standing outside Rim Elm, so its flags are
  that state's plus `vell`'s three entry writes: it anchors the scene but
  neither the order (`order_check = false`) nor the next segment's seed
  (`seeds_next = false` - `voz_forest`'s segment seeds from
  `dolk2_market_noa`, the last save the run made before it).

Part A (`part_a_spine_is_anchored_ordered_and_routed`) re-derives all of it:
every anchor loads and sits in the scene the spine names, the flag-inclusion
order holds pair by pair, every reach flag is set in its own anchor, and the
route between consecutive milestones exists in the disc's scene graph. It
prints that route with its hop kinds:

| Arrow | Hop |
|---|---|
| `>` | A `0x3F` scene change a walk-on `.MAP` band reaches. |
| `=>` | A `0x3F` only a talk, touch or scripted record carries. |
| `~fmv~>` | An FMV hand-off (`4C E2 id`) from a walk-on record; the destination is retail's post-play dispatch (`FUN_801CEA3C`). |
| `~fmv=>` | An FMV hand-off from a record no walk-on band reaches. |

Routes are cheapest-first with walk-on hops preferred, so a `=>` in a route
means no all-walk-on route exists.

What "reached" means is per milestone: `scene` (in the scene, walking),
`control` (and the pad is back), or `flags` (and every reach flag is set).
`flags` is for two consecutive milestones in one scene. Each reach flag is one
the anchor gained over its predecessor that a clean **partition-2** SET site in
that scene writes, per the disc-wide system-flag census; entry-script writes
are excluded because they fire on every visit. Part A prints the candidates.
A `scene` milestone a scripted chain only passes through is reached on the
landing: the ending's `edteien` is one link of the credits chain that runs on
to `edlast`, and its anchor is a state taken mid-cutscene there.

A milestone may also name `via` scenes: story waypoints the anchors show the retail run passed through between the previous milestone and this one, and that the cheapest route skips. They are visited in order, each with its beats pass played, before the route heads for the milestone's own scene. Each carries a comment in the spine naming the flags that put it there:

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

A milestone may instead name `continuous_via`: the waypoints part C plays in place of `via`, where a seeded segment starts past the story or its seated hand cannot play it. Dr. Usha's research and Nivora are its case, the chain the [Nivora route notes](route-notes.md#nivora) list: `korb3`, `map03`, `koin2` for the first (Sol's stone maze and Gaza's second fight, the Genesis Tree, Etora's password), and `doman`, Uru Mais and its three dreams, and `doman` again for the second; Gaza's second fight is that stretch's risk.

West Voz Forest and Voz Forest are another: `bylon` is a waypoint of both
stretches in part C, before and after the West Voz Genesis Tree, and the
ravine `keikoku` is crossed on both sides of the first Biron visit. Its mist
beats P2[5] / P2[8] (`0x2B9`) test Biron's `0x29E` clear (a field-VM flag
test jumps when the flag is set), so they come before it; P2[6] (`0x2BA`)
tests the tree's `0x2B0` clear and stands south of the mist wall P2[7],
whose post-Rikuroa arms only ever turn the party back, so it is reached from
the ravine's south entrance on the way to `vell`. Biron's
first-visit talks (P1[36], P1[18], P1[5], P1[32], P1[33], P1[28]:
`0x297`..`0x2A0`) each branch to the mist once `vell` P1[3] has raised
`0x2A1`, so they play on the way to `vell`; on the way back the mist chain
plays (`0x2A2`..`0x2A7`: the mist arrives, Gala goes ahead into it and
rejoins). The seeded segments start at Drake, before the tree, and with
`bylon`'s doors spawning as retail does neither crosses it without that
chain: the hall door P0[19] opens on its touch only once `0x2A0` is up, and
East Voz's door P0[20] only once the tree has raised `0x2A1`. So the seeded
pad tier plays the chain as well, as `pad_via`: `keikoku`, `bylon`,
`keikoku` on the way to `vell`, and for `voz_forest` on through `vell`
(the tree) and back through `bylon`. The `vell_fog_field` anchor is a poke
that seeds nothing (`seeds_next = false`), so the stretch that ends at it
steers its beats by the anchor after it as well, in part C and in the
seeded pad tier alike: the poke names the scene, not what the retail run
had played on the way there.

Zora Castle is another case: its seeded segment starts from an anchor whose flags the save bridge carries forward, but a run of its own has to raise the chain that opens `deene`'s dock (`nilboa`, `bubu1`, `koin1b`, `bubu1`, `deene`, `son`; [route notes](route-joins.md)), and Conkram's Past takes `son` for the crossing to `concnow`.

A waypoint whose own arrival script carries the party on counts as visited: `concend`'s P2[0] is its beat, and it ends in the hop to `town0d`. One that carries it straight back to the scene it came from was a stay, not a visit: `jiji`'s inn sleeps the party over in `ropeway`, whose arrival cutscene returns it to `jiji`. Part A checks every waypoint is a disc scene.
