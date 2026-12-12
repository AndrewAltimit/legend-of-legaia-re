# Full-game ladder

The full-game ladder is a test that asks one question of the port: **from a cold New Game, how far through the whole story - to the ending credits - does the engine get, and where does it stop.** It cuts the story into segments between milestones, starts each segment from a real retail save taken at that point, and scores how far the engine gets toward the next milestone: does the save load, does the scene's entry script finish, can the story be advanced with the player placed on each door, and can it be advanced with pad input alone.

When a segment falls short, the report names the reason one level down - the script instruction that parked, the door gate that refused, the story flag that was never set and the disc records that set it - so a stall points at the next thing to fix.

- Test: [`crates/engine-shell/tests/full_game_ladder.rs`](../../crates/engine-shell/tests/full_game_ladder.rs)
- Spine: [`scripts/replays/full_game_spine.toml`](../../scripts/replays/full_game_spine.toml)
- Baseline: [`scripts/replays/full_game_baseline.toml`](../../scripts/replays/full_game_baseline.toml)

```mermaid
flowchart LR
    seed["seed segment i from milestone i's retail save"] --> t1{"lands in the milestone scene?"}
    t1 -->|no| none["tier 0: none"]
    t1 -->|yes| t2{"entry script settles?"}
    t2 -->|no| loads["tier 1: loads"]
    t2 -->|yes| t3{"milestone i+1 reached, player seated on doors?"}
    t3 -->|no| enters["tier 2: enters"]
    t3 -->|yes| t4{"reached again with pad input only?"}
    t4 -->|no| prog["tier 3: progresses"]
    t4 -->|yes| pad["tier 4: pad"]
```

## Contents

- [How it relates to the other ladders](#how-it-relates-to-the-other-ladders)
- [The spine](#the-spine)
- [Segments and tiers](#segments-and-tiers)
- [The continuous run](#the-continuous-run)
- [How to run](#how-to-run)
- [What the time goes to](#what-the-time-goes-to)
- [How to read a stall](#how-to-read-a-stall)
- [Seeding](#seeding)
- [How the seated tier plays a segment](#how-the-seated-tier-plays-a-segment)
- [How the pad tier walks](#how-the-pad-tier-walks)
- [How fights are played](#how-fights-are-played)
- [Input conventions in both passes](#input-conventions-in-both-passes)
- [Shortcuts](#shortcuts)
- [Diagnostics](#diagnostics)
- [Solid NPCs](#solid-npcs)
- [What it cannot measure](#what-it-cannot-measure)
- [Route notes](#route-notes)

Terms used throughout: a scene's script records live in **partitions**, written `P0[n]` (placed props and doors), `P1[n]` (NPC and entry records) and `P2[n]` (walk-on and spawned records). A **walk-on band** is a run of tiles that starts a `P2` record when stepped on. A **story flag** is one bit of the system-flag bank, written `0x227`. Op `0x3F` is the field VM's scene change.

## How it relates to the other ladders

| Instrument | Question |
|---|---|
| [`critical_path_replay`](../../crates/engine-shell/tests/critical_path_replay.rs) | How far a pad run gets along the chapter-1 route, with no seating. |
| `chapter1_frontier_ladder` (parity) | Which chapter-1 scenes load, script, walk and leave - breadth. |
| chapter-2 / chapter-3 / boss spine oracles | Whether the pinned gates of one arc sequence through the engine. |
| **this ladder** | How far each stretch of the **whole** story gets from a real save there, and how far a cold New Game gets without help. |

The chapter ladders are deeper where they reach; this one is shallow and
wide. A stall here names where to point the deep instruments.

## The spine

The spine is the main-story milestone sequence, New Game (`opdeene`) to the
credits crawl (`edlast`). Each milestone names its scene and a **retail
anchor**: a save on one of the library's memory cards, by card file and save
name, or a catalogued save state, by `scripts/scenarios.toml` label and backup
fingerprint. The anchor's bytes are read at test time and never committed.

The ladder reads the anchor's **SC save window**: `0x2000` bytes from RAM
`0x80084140`, the size of a memory-card save block
(`block_offset = ram - 0x80084140`; [`save-record.md`](../formats/save-record.md)).
The game's save composer copies the first `0x1A18` of those bytes - the
[save block](../reference/memory-map.md#save-block-0x80084140-0x80085b57),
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
| Zora Castle | `nilboa` (its own start scene), then `deene` and `son` | Koru's fight thaws the overworld's way south ([route notes](#route-notes)). |
| Noaru Valley | `chitei2` (its own start scene), then `concend`, `jou` and `retockin` | `chitei2`'s chain ends on the `0x4C8` that opens the `map03` portal to `concend`; the way back from Drake was by land and cart, not the Uru Mais warp. |
| Sol Tower | `dohaty` (its own start scene) | Its P2[13] sets the `0x1D4` every `station` placement, the ticket seller among them, waits on. |
| Sol Tower B2 | `kor5` (its own start scene), then `koin2`, `koin4`, `koin2` | Gaza's first fight on Sol's roof ([route notes](#sol-tower)), then the [Sage's Gate errand](#an-errand-the-story-waits-on): the chests in `koin2`, the bread in `koin4`, then the chests again. |
| Zeto's dungeon | `vozz` (its own start scene) | A run that walks in from Drake arrives at `vozz`'s east mouth and can walk straight back out to `map01`, on the side `garmel`'s door is not; the way on is the Genesis Tree beat (`vozz` P1[7]), whose flight lands by `bylon`. |
| Sky Gardens | `garmel` (its own start scene) | `garmel`'s transport pads join the Songi band to the `map01` door, so the cheapest route leaves the dungeon; the story's way out is the Zeto fight (`garmel` P2[12], `0x198`). |
| Ratayu | `retona` (its own start scene) | A run that arrives at Mt. Letona's trailhead has reached the `mt_letona` milestone on its first step and would turn round; the anchor gained the summit chain (`0x354`..`0x357`, `0x367`). |
| Dohati Castle | `retock` (its own start scene), then `jagaroom` twice | Ratayu's west gate (`retock` P2[27]) turns the party back until `0x33E` is set. `jagaroom`'s entry script raises it only once Eliza's scene (`retock` P2[33], `0x33C`), the talk `jagaroom` P1[8] (`0x351`), the door cutscene `jagaroom` P2[8] (`0x33B`) and the return `jagaroom` P2[9] (`0x34F`) have played in that order. |

A milestone may instead name `continuous_via`: the waypoints part C plays in place of `via`, where a seeded segment starts past the story or its seated hand cannot play it. Dr. Usha's research and Nivora are its case, the chain the [Nivora route notes](#nivora) list: `korb3`, `map03`, `koin2` for the first (Sol's stone maze and Gaza's second fight, the Genesis Tree, Etora's password), and `doman`, Uru Mais and its three dreams, and `doman` again for the second; Gaza's second fight is that stretch's risk.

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

Zora Castle is another case: its seeded segment starts from an anchor whose flags the save bridge carries forward, but a run of its own has to raise the chain that opens `deene`'s dock (`nilboa`, `bubu1`, `koin1b`, `bubu1`, `deene`, `son`; [route notes](#overworld-and-dungeon-joins)), and Conkram's Past takes `son` for the crossing to `concnow`.

A waypoint whose own arrival script carries the party on counts as visited: `concend`'s P2[0] is its beat, and it ends in the hop to `town0d`. One that carries it straight back to the scene it came from was a stay, not a visit: `jiji`'s inn sleeps the party over in `ropeway`, whose arrival cutscene returns it to `jiji`. Part A checks every waypoint is a disc scene.

## Segments and tiers

One pad run cannot cross the game, so the ladder is **segmented**: segment `i`
seeds the engine at milestone `i` and asks how far it gets toward milestone
`i + 1`. Segment 0 is seeded by `BootSession::start_new_game` - the cold
opening, not a save. Tiers are cumulative:

| # | Tier | Cleared when |
|---|---|---|
| 1 | `loads` | The seeded save lands in its milestone's scene, Field or WorldMap. |
| 2 | `enters` | The entry script settles: the pad comes back, or the script leaves the scene itself. |
| 3 | `progresses` | The next milestone is reached by **seated** traversal plus the beats pass. |
| 4 | `pad` | The next milestone is reached with pad input only. |

A segment whose seed fails or lands outside its milestone scene, or whose
seated pass panics, scores tier 0, `none`.

Tier 3 and tier 4 are two separate passes over the same route. The seated pass ([below](#how-the-seated-tier-plays-a-segment)) proves doors, scripts, gates and the scene graph; the pad pass ([below](#how-the-pad-tier-walks)) repeats it from a fresh seed as a player would, and is the locomotion claim.

The **headline** is how many milestones a cold New Game reaches contiguously
at `progresses` and at `pad` - the count of leading segments that each cleared
the tier - plus the tier sum over all segments.

## The continuous run

Every segment above starts from the retail save taken at its milestone, so
it plays with the party, bag and gold a retail player had there. That scores
each stretch's doors and scripts. It does not say whether the engine's own
run *arrives* at a stretch able to clear it - with the levels it earned,
what it bought, what it still holds.

Part C (`part_c_continuous_run`,
[`full_game_ladder/continuous.rs`](../../crates/engine-shell/tests/full_game_ladder/continuous.rs))
asks that. It seeds one session with `start_new_game` and plays the pad
pass toward each milestone in turn, never re-seeding:

- The story state is the engine's from the first frame. The next anchor's
  **flags** still steer the beats pass - they are route knowledge - but
  nothing of an anchor's party or bag reaches the session.
- At each milestone reached it takes the engine's own save
  (`World::save_full`). After a party wipe it reloads that save, as a
  player would, with the same guard retry the pad tier has and twice its
  reload allowance (a boss-door stretch counts its own; see
  [a milestone reached with a fight committed](#a-milestone-reached-with-a-fight-committed)). A walk that stalls with nothing holding the player (no
  script, the stall's next cell open) reloads it too, at most twice a
  stretch, on another hand of the stream: a corridor that wedged one deal
  of the dice is a reload for a player, not the end of the game. Every
  such reload is counted in the headline's reloads, and the trace names it
  (`[reload]`).
- It stops at the first milestone it cannot reach and prints the stall.

Its score is `[continuous] reached` in the baseline: the count of
milestones reached in order. The distance between that and the segmented
headline is the measurement - how much of each stretch's pass rests on
arriving with a retail player's party.

### What a continuous run exercises that a seeded one cannot

A seeded segment starts from state retail wrote, so anything the engine
would have had to write itself before that point is never asked of it. The
continuous run is the only pass in which those writes are load-bearing:

- **Scripted grants.** A flag, an item or an equipment change an earlier
  scene's script makes is in every later anchor, whether or not the port
  runs the op correctly. Op `0x3B` (`SET_EQUIP_SLOT`, how a Ra-Seru is put
  on and grows a stage) is the case in point: a port that mis-applied it
  still passed every segment, because each seed already wore the Ra-Seru.
- **Joins after a reload.** A member who joins takes a level-1 record from
  the SCUS starting-party template. A seeded segment's save already carries
  all four records (retail's New Game seeds them), so the join never reads
  the template. A run that reloads its own save, whose roster holds only
  the members who have joined, does - in a session where no New Game ran.
- **The pause menu's commits.** The seeded pad hand opens the Equip screen
  only to guard a boss's element. A hand that has to wear what it finds
  uses the Best Equipment row on top of the single-slot confirms.
- **Growth.** Levels, gold and the bag are whatever the run earned. The
  seeded passes flee every random encounter, which costs them nothing; a
  run that does the same reaches its first boss at level 1.
- **The shop screen.** No seeded pass talks to a merchant. A hand that buys
  drives the merchant's op `0x49` through the talk that reaches it, the buy
  list, the quantity stepper and the equipment recipient picker, and comes
  back to the same counter later. The picker's rows are the present party
  in party-list order (`FUN_801DB380`), and the talk parks on the shop op
  until the screen closes, then resumes past it.
- **The Point Card.** A run that opens Rim Elm's chest buys with the card
  held from chapter 1 on, so every purchase runs the accrual and the toast
  ([below](#how-the-continuous-hand-plays)).
- **Captured Seru.** A party that fights learns Seru magic and casts it, in
  rounds where another member's strike may land first: a cast queued at a
  monster that has since died goes through the turn picker's dead-target
  redirect (`FUN_801DB124`'s Magic arm) like a strike does.

### How the continuous hand plays

The continuous hand is the pad tier's hand plus what a player who means to
finish the game does between fights. Everything below is off in the
segmented passes, which play exactly as the sections further down describe.

**On arrival in a field scene**, before it heads for the next door, it runs
one upkeep pass, in this order:

1. **Shops.** It walks to each placed NPC whose record (or a record it
   spawns) carries a priced stock list (op `0x49` sub-0) and talks. The
   ladder plays the host's part for the screen: it opens the staged shop in
   a menu runtime of its own (`MenuRuntime::open_field_overlay_requests`),
   steps it on pad edges with the field frozen
   (`MenuRuntime::step_field_session`), and lets the merchant's record
   resume once the screen has closed. It buys three healing items for each
   present member first, then the affordable piece of equipment that
   improves a present member's slot the most (through the recipient
   picker, which equips it on the spot), then healing items up to fifteen
   for each present member. The stock is counted in Healing Flowers' worth
   (800 HP each), not in items: counted by the item, 38 Healing Leaves read
   as a full stock, and a run that bought seven Flowers at `rayman2` met Van
   Saryu (`jagaroom`) with none. A counter whose stock list sells a healing
   item is visited ahead of the others: `retock`'s arms dealer (P1[34])
   took 46800 of 49991 gold before its item counter (P1[36]) was reached,
   and the party met Dohati with one Healing Flower. At a counter that
   sells no healing item, a bag short of its three keeps 300 gold back for
   the counter that does. A merchant is visited again only with a
   different purse or bag, or once a counter the story had closed has
   opened ([below](#a-counter-the-story-has-closed)). A counter the visit could not walk to is asked again at the start of
   each round of the scene's beats: `doman`'s (P1[6]) stands in Dr.
   Usha's laboratory, a walk component the street does not join, which
   the intercom's cutscene (P1[18]) carries the party into and a later
   walk-on of the same pass walks it back out of. Visited only on arrival,
   the counter was reached only when a stalled walk's action tap beside
   it happened to face it, and otherwise the duels were fought out of
   what the bag already held.
   A heal is ranked by HP restored per gold, and a full restore (the
   Healing Berry, "Restores maximum HP") counts as a present member's
   maximum HP: `doman`'s counter, the last before Nivora's three solo
   duels, sells no other restorative. At a counter that sells a heal, a bag
   under its fifteen a member first sells the armament no member who has
   joined (present or not) is better off wearing, whole stacks, as the
   errand rule below does for gold. On the way into Nivora's duels, which
   are fought out of `doman`'s heals alone, it also sells the accessories it
   never wears (a Golden Book, a Zero Defense; guards are kept): a run that
   came to the counter with 18329 gold bought six Healing Berries, and with
   the Golden Book sold fourteen. A sale the screen does not complete is
   struck off that visit's list rather than ending the visit: ending it
   there left `rayman2`'s item counter with a purse of 20000 and two
   Healing Flowers bought.
   A purse that pays for that stock twice over buys up to four stocks, and
   MP restoratives beside them, each out of a part of the purse so the next
   town's armour keeps the rest: past Jette's fortress the run carried 650000
   gold through `ropeway` and `station3` with its stock full, met no counter
   after them, and fought Cort out of an empty bag with Vahn at 22 MP. What a
   stock costs is counted in the heal on the counter, not at 800 HP a coin:
   read that way `conc3`'s Healing Berries priced a stock at 135000 gold, and
   a run left the counter holding 361508 and met Jette on 15% of its HP with
   no MP.
2. **Equipment.** Start, Equip, each member, the Best Equipment row. That row ranks only the four armament slots, so the hand then fills each member's empty Goods slots from the bag, best passive first (HP, attack and arts boosts ahead of guards), never two of one passive on a member and never Rage, Zero Defense, Last Attack or No Escape.

   Best Equipment (`FUN_801CF760`) ranks a weapon by its stats alone, and a weapon outside the wearer's class raises the arm command's AP cost ([`arts-command-gauge.md`](../subsystems/arts-command-gauge.md)): the Astral Sword costs Vahn 54 a swing, his nine-command art no longer fits a turn, and Koru (`nilboa` P2[20]) outlasts him. So after the row the hand reads each member's arm cost off its player battle file, the way the battle loader does (`swing_command_costs`), and where a weapon in the bag swings cheaper than the one worn it puts that one on (Start, Equip, the member, the weapon row, the weapon, Yes), the best attack among equally cheap ones.
3. **Rest.** Under four fifths of its HP in a scene that rolls no
   encounters, it takes the scene's rest: a bed's walk-on band, or a
   keeper whose record runs the `4C 82` restore. A keeper's offer is a
   picker, answered with the option whose branch reaches the restore
   soonest. Where encounters roll, only a rest within 32 tiles is worth the
   walk, and only to a party under half.
4. **The scene's story.** It plays the beats pass
   ([below](#the-beats-pass)) without waiting for a door to refuse, for up
   to twelve rounds while a round still gains a flag (a staged talk plays
   one stage a contact: `cave01` P1[2], Terra, raises `0x158`..`0x15E` one
   talk at a time). Outside the milestone's own scene this pass walks only
   the bands that carry the story - a record that raises a still-clear flag
   the anchors ahead carry and that nothing in the scene lowers again. A
   room marker is raised on the way in and cleared on the way out, and
   crossing a dungeon for one costs fights and buys nothing.
   The extra rounds past the segmented pass's three go on only while a
   round raises a flag the pass has not seen up before: a room marker
   toggles with every walk across the scene (`bylon`'s `0x528` / `0x529`),
   and a round that only moved those gained nothing.
   When a hop out of a scene skimmed this way fails, the scene is owed the
   segmented pass's full one: `retona`'s wall switches P2[4] / P2[5] raise
   only room markers and are the way down from the summit, and `doman`'s
   P2[1] walk is what carries the party to the side of the `map03` door,
   and `taiku`'s way back to `map03` raises no anchor flag either.
5. **Training.** While a present member is more than a level short of the
   target, and the scene has a rest, it trains from that bed: out to where
   the encounters roll (the scene itself when its rest is close by, else
   the next scene of the route), walking legs and taking the fights it
   prices as winnable until a member is under 55%, then back to the bed. It
   spends nothing from the bag on those legs. When the levels are there it
   shops and rests once more and moves on. A walk that stalls ends the
   training, not the stretch, and an outing leg that does not arrive sends
   the next one somewhere else.
   A bed that stops working leaves the bag in its place
   ([below](#a-rest-that-stops-resting)): a party short of the levels the
   next boss is beaten with does better with them than with the
   restoratives it would otherwise carry in.

**At a waypoint** the hand plays the waypoint's story, not this upkeep -
except that a party walking in with under half its stock of heals (fewer
than seven a member) stocks up and rests first. `retock`'s beats lead
straight into the `jagaroom` fight (13245 HP); a party that arrived there
with no heal, next to no MP and 36000 gold lost it six times. `son` is the
dock the boat lands at on the way to `taiku`, the last counter before Zora
(F9, 22422 HP, a party-wide breath every other round): a party that passed
it with eight Healing Flowers and 52000 gold fought Zora out of an empty bag
and lost three times in four.

A talk or a stay that carries the party out of the scene (`dolk2`'s inn
plays Noa's dream and brings it back) leaves the rest of the pass for the
return: the scene's story and its training still follow. A stay taken
during the training itself (a keeper whose rest plays the same dream)
brings the party back to the training alone, without the arrival pass
again; a party whose training ended at that dream walked on to Voz levels
short and wiped on the Genesis Tree's fight.

The **level target** is the anchors' own curve: each character's level in
the anchor six milestones ahead (`LEVEL_LOOKAHEAD`), read only as far as every later anchor
agrees with it (several chapter-1 anchors are other sessions), and leaving
out the anchors outside the order check. Six ahead, because a party is
trained where the rests are, not inside the dungeon an anchor was saved in.
Near the end of the spine the sixth milestone ahead carries no party (the
ending's anchors are the debug credits), so the target is the furthest
anchor within six that does: Biron's castle, levels 50..53, for the
stretches from Jette's fortress on. Without it those stretches trained to
nothing and the run met Songi in `noaru` at level 40.

A scene whose beats include a staged fight trains before them, since the
beats walk into the boss, and so does a scene with a bed while a member is
five or more levels below the target. `conc3` is the last bed before
Rogue's tower, Jette's fortress and Cort (`chitei2`, 50000 HP), and its
boss band is already down when the run arrives: a party that left it at
level 35 lost to Cort six times, one trained there to 41 beat him first
time.

That makes `conkram_past -> rogue_tower` the longest stretch of a part C
run by far, and the reason is the target, not the engine. The party reaches
`conc3` about fifteen levels under Biron's castle's 50..53 and trains the
difference there, millions of frames of fights, where part B seeds the
anchor's party and crosses the same stretch in a few seconds. Every outing leg aims at `conc2`'s fields through
the north gate (28, 15), which `conc3` `P2[13]` holds shut: on each of its
arms (`0x3E1` / `0x3E5` pick which) a guard or a growl turns the player back, so each
leg stalls there (`a script on the walk carried it to the same spot`) and the
fights are `conc3`'s own rolls on the way to the gate.

**It opens the chests the retail run opened.** A placed chest (a
partition-0 record that gives an item) whose flag an order-checked anchor
up to five milestones ahead carries is a beat wherever the run stands,
not only when the next anchor carries it. The Point Card is the case:
`town0c` / `town0d` P0[17] (`0x10F`) lies in Rim Elm, and the playthrough
first holds it at Mt. Rikuroa, past every visit the next-anchor rule makes
there. Holding it, every buy credits the card's points
(`World::credit_point_card`, `FUN_801DB7F4`'s accrual arm) and parks the
shop on the card's toast (window 31) until a confirm, which the hand
presses. The run's `[point card]` line prints whether the card is held,
the bank and the toast edges pressed.

**Which beats it plays** is still the next anchor's flags. One exception:
standing early in the scene of the milestone after next, it plays toward
that milestone's anchor as well. Noa's stretch begins in `cave01` during the
stretch that ends at `ravine`, whose anchor is another session's and
carries none of the cave's flags.

**In a fight** it takes the random encounters it expects to win. At each
round prompt it prices the fight - what the foes still hold, times what the
run's fights have cost so far in party HP per foe HP, times `(n + 1) / 2`
for a group of `n` - and fights while that is under three fifths of what
the party has left. The exchange rate is learned across the whole run, so
the hand takes on larger groups as the party levels and gears up, and a
fight that turns goes back to Run on the next prompt. A member under a
quarter of its HP makes every encounter a run, whatever the sum says: the
first round that finds it drops it, and a fight's revive sets the fallen at
1 HP. Priced on the sum alone, `concnow` after Zora's fight was taken on
1 + 1 + 1708 HP, and the next surprise round wiped the party.

**Its MP is for the fights it cannot run from.** In a random encounter a
member casts only a spell that leaves it half its MP; a fight that forbids
running is cast at freely.

**It aims.** A strike, an Arts string or a damage cast at one foe goes to
the foe the hand picks, not the one the target cursor opens on (the
member's last target while it stands): a cast to
the standing foe the element matrix lands it hardest on
(`matrix[summon creature element][foe element]`, `FUN_801DD864`), a strike
and a tie to the standing foe with the least HP left. It steps the cursor
there with Right, which runs retail's angular attack-target ring
(`FUN_801D8A88` builds it from the seats, `FUN_801D8D00` steps it), and
confirms where the cursor stands after a dozen presses that have not
brought it there: the ring covers four seats, and a fifth foe (a Divide
clone) is one no cursor reaches while the four below it stand
([`battle-command-flow.md`](../subsystems/battle-command-flow.md#the-cursors-opening-and-the-fifth-seat)). The spell it casts is chosen against the same best foe. The
segmented hands confirm the opening slot, so in them the ring is never
stepped. The run's `[aim]` line counts the frames spent asking for a step
and the commits that landed off the opening foe, and checks the engine
underneath: a strike confirmed on a foe must dispatch
(`World::dispatch_pending_party_action`) against that foe while it stands -
the cursor, the commit and the actor's target byte `+0x1DD` are three writes
of one value. Each strike that dispatched elsewhere prints its member, the
foe confirmed and the actor struck; a foe that fell first is the dead-target
redirect's (`FUN_801DB124`), and a confused member's strike is retargeted at the dispatch (`FUN_801E7320`); neither is counted.

**Its bag is for the fights.** On the road a party of two or more spends a
restorative only under 45%, a lone member under 65%; it does not open the
menu on an empty bag. It heals with spells first: Start, Magic, the caster,
the spell, the weakest member or the group confirm, through the engine's own
field cast (`apply_spell_outcome`, the discounted MP debit and the heal),
picking the cast that restores the most across the party's deficits. A
caster spends only the MP above three fifths of its pool there - the line
the bag tops MP up to before a staged fight, so a cast on the road is never
paid for with a Magic Fruit at the boss's door - and all of it once the bag
holds no restorative: the run met Koru (`nilboa`) with an empty bag, two
members near death and every Spoon unspent. On the way to a boss an empty
bag's MP is the boss's, except when a member is under a quarter of its HP:
the Delilas duels hand `nivora_late` a party with Noa at 1 HP and no bed in
`nilboa`, and a hand that kept the MP lost Koru's race five times running
with her down from the first round. A rest is taken for low MP as
well as low HP (the lower of the two gauges reads against the line): a run
that reached Nivora's duels with Gala at 54 of 346 MP lost Che's on every
stream. Before a staged fight it wears what the last chest
held, takes a rest that is close by, and opens the bag only under three
fifths - for HP, and for MP when the member lowest on it is under three
fifths, since the casts are half of what a boss is beaten with.

**On the way to a boss it runs.** In a scene whose story waits behind a
staged fight on a walk-on band, the beats pass takes no random encounter
(training outings excepted): the party's HP and bag are the boss's.
Dohati (`dohaty` P2[10], 17200 HP, a party-wide breath every third round)
is met at the end of a castle the hand had been fighting its way through:
it arrived at a third of its HP with the Healing Flowers spent on the
road, and lost six times.

**Its options travel with its saves.** The options screen's words, Field
Move among them, are part of the save as on a retail card (SC `+0x58C`;
[`save-screen.md`](../subsystems/save-screen.md#what-a-card-load-restores)),
so a wipe's reload, a checkpoint kept under `LEGAIA_FGL_CHECKPOINT_DIR` and
a seed from an anchor all play the Field Move their save was written with.
Walking instead of running misses `jouind`'s timed switch pair on every try.

**It runs when walking is what holds it.** A New Game walks, and the
playthrough's player switched Field Move to Run by Mt. Rikuroa (every
order-checked anchor from `mt_rikuroa` on holds `1` at SC `+0x58C`). The
continuous player keeps walking until a stretch stalls short of a wipe in
a stretch whose anchor runs; then it sets Run where it stands, once, and
plays the stretch on in the same session and on what is left of its budget -
the option is a pause-menu toggle, and the reload it once took cost the Cort
stretch a second attempt on every dealt stream. It sets Run again on any
reload of a save from before the switch. Running from Mt. Rikuroa on re-dealt the whole
middle of the game, and a runner meets corners and stones differently: it
wedged in `ropeway` at (24, 27), and Sol's lower floors closed off Gaza's
second fight (`korb3` P2[2]). Held back, it first switches on at
`jouind`'s switch pair.

**It waits on a running clock.** A hop that fails while the field's op
`4C D3` countdown is armed (`FUN_801D2EBC`, read from the engine), with its
expiry flag still clear, is the story waiting on the clock: the hand stands
still until the countdown runs out, then looks at the scene again.
`chitei2`'s collapse is the case: its expiry flag `0x4C7` is what the entry
script's `0x4C8` hand-off tests, and no record on the disc sets it.
Not every expiry is story: `taiku`'s escape clock (`0x396`, armed by P2[16]
after Zora) makes the entry script spawn P2[20], which raises `0x501` and
`0x616` and changes scene to `map03`; `map03`'s cruise P2[9] then ends on
`4C EA`, the scripted game over, because `0x616` is set. The hand plays such
an arrival through before routing from it, and a game over reloads the
stretch's save as a wipe does.

### Talks the story reaches from elsewhere

- **A dry talk is asked again.** A talk that ran and raised nothing is
  remembered with the state of the system flags its record tests, and is
  tried again in the same round once a later talk has moved one of them,
  before the round's walk-ons can carry the party off. `doman`'s P1[3] has
  nothing to say until Dr. Usha (P1[15]) has raised `0x379`, and the band
  walked after her talk rides the lift up to the street.
- **A record that polls a box is stood in.** A partition-1 record whose
  first instructions box-test the player (`CD F8`) runs its story while the
  player stands in the box once its talk has armed it. When its record
  raises a still-clear flag the next anchor carries or a partition-2 record
  of the scene tests, the hand talks to it, steps into the box, and then
  straight onto the band that waits on what it raised. `doman` P1[18], Dr.
  Usha's intercom at (40..41, 81), asks for the password and calls the lift
  (`0x371`); the lift band P2[7] (41..43, 83) loops on `0x371` and rides the
  party down to the lab. Walked in record order, P2[3] would send the lift
  back up first; after the ride the round's other walk-ons wait for the next
  round, whose talks come first.
- **A talk gated on a member standing in a box** is played from a split
  party (`43 02`): when the talk's record tests a clear flag the entry
  script raises inside a player box test, the leader walks to the box's
  middle (the entry script carves its edges out with half-tile `4C E4`
  tests) and hands control on with Square, each member in turn, until the
  flag stays up behind it.
- **A dream is a visit.** A waypoint whose arrival script carries the party
  straight back where it came from counts as visited when the stay moved a
  system flag (`urudre3` P2[0] raises `0x3F4`, on which `uru`'s entry script
  plays the waking).

- **A story talk in another room is crossed to.** At a waypoint, a story
  talk outside the player's walk component is reached by a round trip
  through a neighbouring scene that lands on its side, errand talks first
  ([below](#an-errand-the-story-waits-on)): `koin2` P1[19], Emperor Etora,
  gives the password from the throne room at (20, 9), off another `kor` door.

What it still does not do: sell outside an errand, use magic outside
battle, or leave the cheapest route for a chest that sets no flag an anchor
carries.

### A maze of stones and closers

`korb3`'s maze ([route notes](#sol-tower)) and the two box tests on the way
to Nivora set four rules the continuous hand plays by:

- **It opens a gate only from where it can walk.** A gate stone (a prop
  whose touch clears walls, `4C 70`) is examined from a tile beside it that
  the walk reaches from where the party stands, so the maze opens gate by
  gate from the hall the party arrives in; a stone it cannot reach waits
  for a round in which an opened gate leads to it. Other props are examined
  from any side, as the segmented passes do. A seat beside the tile the
  prop's centre lies on counts too, walked up to until the facing probe
  reaches it (`korb3` P0[3] is examined from the corridor at (47, 31)), and
  after every other seat so does a tile two out on each axis: an object's
  box (`0x50` either side of its footprint centre) can fill the seat beside
  it, and the probe still reaches it from the tile beyond (under the players'
  footprint; the centre test walks into the seat beside it). `balden`'s prop
  at (12912, 11336) stands in a nook walled west and north and closed by a
  ledge to the south, its box fills (101, 88), and the pad hand examines it
  leaning west from (102, 88). A gate stone that every seat the walk reaches
  was leaned on from without reaching it waits as well: under the players'
  footprint those seats face it through a wall (`korb3`'s ring stones stand
  in the ring corridor, and the hall's seats face them through the inner
  wall's diagonal runs), and a placement there pressed the stone through the
  wall. A stone whose walls are all clear already is left alone: it would only arm
  the band on the near side, which walls the gate up in front of a party
  walking through. A walk that a prop's box holds a few units off the
  corridor's centre line, where the tile's centre is clear, steps back onto
  the line instead of pressing on (the follower's dead band otherwise
  ignores so small an offset; P0[3] stops a walk 8 units west of it).
- **A switch stays solid after its press.** `korb3`'s switch P0[18]
  opens its partner with `B1 13 00`, which `FUN_8003C83C` resolves to
  object `0x13` (P0[19]), not to the switch, so the switch's own box
  (centre `(4800, 4720)`, half-extent `0x50`) still blocks. A walk north
  from the hall stops at Z `4862`, where the leading probes 64 units ahead
  touch the box, short of the centre `4832` of the cell the lattice turns
  east from. The planner therefore enters a cell only when the probes from
  its own centre clear the bodies ahead in the direction it is entered
  from, the goal cell excepted.
- **A switch plays before the rest of the round.** A prop whose script,
  under the live flags, runs `B1 <object> 00` at a placed object that
  stands solid is a switch, and each beat round examines the switches
  first, so the doors they open are open for the walks that follow:
  `jiji` P0[3] opens the corridor door P0[1], and `bylon`'s wing switches
  P0[12] / P0[13] open the south doors P0[16] / P0[18] the north entrance
  shut (the way out to West and East Voz). A crossing that a far door's
  hop cannot finish presses the scene's switches and tries the hop again,
  before it settles for any door, and once more from where the walk
  stalled: `bylon`'s west wing is an airlock whose hall door P0[19] shuts
  the south door P0[16] as the party walks in, so the switch P0[12] is
  pressed from inside the wing. The pad hand walks to each lever before it
  pulls it, nearest first, skips one it cannot walk to, and hands back to
  the crossing at the first press that opened or shut a door. Pressed from
  wherever the walk had stalled, P0[12] worked the airlock from outside:
  it shut P0[19], and the walk in through P0[19] shut P0[16] again; walked
  to, it is reached through P0[19] and opens P0[16] with the party inside,
  and the walk to the next lever does not carry the party back out.
- **A door that opens itself on its own channel.** A door's touch may aim
  its `31 00` at its own id (`B1 <own> 00`): `bylon` P0[19] opens that way
  once `0x2A0` is up, and the planner counts it open like a bare `31 00`.
  A touch loop that only pokes another actor's channel opens nothing:
  `bylon` P0[20] runs `B1 45 08` and stands shut until the tree revives.
- **A key before its lock.** A prop whose record tests a flag another
  listed prop raises plays after that prop: `dolk`'s Sunrise Gate P0[15]
  inserts the key only once the case P0[19] has given it (`0x26B`). A
  flag write in a partition-0 record counts as script, not as a text
  byte that happens to spell the op, when the record's control flow
  reaches it (`dolk` P0[19]'s `52 6B`).
- **A prop that carries the party away waits.** A prop on a teleport's
  source tile is played only at the end of a round that gained nothing
  else. `taiku`'s Mist Generator door P0[5] plays its one-shot "locked"
  scene (P2[25], latch `0x518`) and leaves the party north of the lift
  lever P0[7]; played first, the escape that the talks then start began
  where no walk reaches the lift before its clock (`0x396`) ran out.
- **A leaf with an idle touch opens nothing.** A prop whose touch body is
  only `21` and jumps is not counted open over the teleport it stands on:
  `cave01`'s rock P0[0] opens from P2[13] (`B1 00 00`), not from contact.
  Nor is one whose touch only puts up a line (`1F` text pages and the
  one-byte no-ops): night Conkram's house doors (`conc3` P0[2..=9]) say
  so on every touch and never run `31 00`. Counted open, the route to
  `conc2`'s door (29, 66) ran through P0[3]'s box, which takes the street
  at (20, 35), and the walk leaned on the door reading its line until the
  stretch gave up: the stretch to Rogue Tower took a second attempt on
  every stream.
- **NPC bodies never seal a pocket on their own.** The same probe test
  around a standing NPC is coarser than the locomotion, which slides past
  a body at sub-cell offsets the lattice does not hold. `deene`'s entry
  corridor reads sealed by P1[4] and P1[5] at (18, 46) / (17, 46), yet the
  player leaves it between them at (17, 47). A plan the NPC bodies alone
  keep from its goal is searched again without them, and the follower's
  stall handling answers a body that does block. Without it the hand left
  the corridor only when a talk's step-away happened to cross the gap,
  which the run's timing decides: from the same tile, with the same NPCs,
  the lean onto P1[4] faced it on one display-frame parity and P1[5] on
  the other, so a fight that ran an odd number of ticks longer stranded
  the party there.
- **A closer is no beat and no obstacle.** A walk-on record that raises no
  system flag, lowers one the next anchor carries and walls tiles up
  (`4C 71`; `korb3` P2[4..13]) is never walked as a beat, and a walk may
  cross one: the bands one step past each gate stand on the only way
  through it. A band that lowers a flag without walling anything keeps the
  ordinary rules (`rikuroa`'s terrace hops).
- **A box test reads the actor's own tile.** A script's `CD` box test
  compares `(x - 0x40) >> 7`, half a tile off the dispatch tile a walk
  arrives in, so the hand steps onto the box tile's middle. `doman` P1[18],
  Dr. Usha's intercom, runs its password exchange (the code lock, then
  `0x36E` and the lift's `0x371`) for a player standing in (40..41, 81). A
  box record whose only raise is a flag the scene lowers again (the lift)
  is stood in only while a story talk waits in another walk component.
- **The intercom answers from a six-unit strip.** In `doman` the scratchpad
  flag `0x20000` is up, so the box test takes the `x >> 7` form, and the
  box row ends at z `10495`; the facing probe reaches the intercom (centre
  z `10624`) only from z `10490`. A lean toward it from inside the box
  steps eight a frame, so a lean that starts at z `10448` lands on
  `10488`, then `10496`, outside. The hand then backs off one step at the
  other speed (R1 inverts Field Move, twelve a frame) and leans again,
  which moves the landing by four. Without it the lift's `0x371` came up
  only when the walk into the box happened to leave the lean on the
  right step, and a run that left `doman` short of Dr. Usha's `0x370`
  reached `nilboa` barred ([Nivora](#nivora)).
- **A lean that misses leans again from the box's other stands.** Which
  stand's lean lands the facing probe on the actor turns on where the walk
  left the player and on the frame the step lands in. `jouinc` P1[8]
  (box (3..4, 9..10)) answered the lean from its first stand only while
  the player's tick ran after the field scripts; with retail's order the
  lean from (4, 9) missed on two streams and the placement it fell back
  on released the talk with no flag. The hand now walks to each other
  stand and leans from there before it places anyone, and the placement
  still starts from where the first lean began, so the intercom above
  keeps its one placement.
- **A box held by a member.** When the entry script tests a named member's
  actor on the same box as the leader's (`nilboa`'s `CD 31`), that member
  takes control and walks in, and control passes on until a leader stands
  who can walk to the talk; the talk's actor is read again after every swap,
  since the swap's own record moves it.
- **A split party's stones come first.** Inside an armed three-actor talk a
  gate stone may stand in another member's part of the map, and the band at
  the end of a member's tunnel ends that member's part: the swap passes it
  by from then on. So each round plays the gate stones before its walk-on
  bands, handing control on with Square until a member can walk to the
  stone. `nilboa`'s Shield Control Panel (P0[6], `0x458`) and the snowball
  over the gap (P0[10], `0x475`) stand in the Wind Ravine member's tunnel and
  clear the walls in the other two; walked after that member's tunnel end
  P2[2], neither was reached again and P2[1] / P2[3] lay outside every
  member's walk component.

### An errand the story waits on

A stretch can wait on an item the party has to buy. `kor`'s guard dogs
(P1[9] / P1[10]) stand in the `korb2` doorway until `0x40A`, which `kor`
P2[10] raises; the Sage's Gate (`kor` P1[13]) spawns it once all eight of
`koin2`'s Sage's Treasure Chests (P1[8..15]) have raised `0x40B..0x412`, and
each chest raises its flag only when it is handed a Soru Bread: it asks the
bag with `4C DC B2` and takes the loaf with `4C 52 B2`. The one gold counter
that sells the bread is Soru's Bakery in `koin4`, at 6000 a loaf. The
retail anchors carry the chests fed and a 99 999 999 purse; a run of its
own arrives with a few thousand.

The hand reads such **errands** off the disc: for every flag the next
anchor carries, the records of the stretch's waypoints and milestone scene
that set it, and of those, each one that takes an item from the bag. While
the bag is short of an errand's copies:

- **Its talks are played wherever they stand.** The chests stand in five
  rooms of `koin2`, each entered by its own `kor` door (P2[1..5]), so a chest
  outside the player's walk component is reached by a round trip through
  `kor` that lands on its side ([crossing scenes](#crossing-scenes)). The
  first contact hands over the chest's own item and raises its
  `0x413..0x41A`; a talk that runs and raises nothing is not crossed to again
  until the bag holds more of the errand's item.
- **So are a waypoint's boss bands.** A live walk-on band in a waypoint
  whose record raises a flag the next anchor carries and stages a fight
  (itself or through a record it spawns), standing outside the player's
  walk component, is reached the same way, up to three round trips a visit.
  Any band is too many: crossing to every far band of `uru` replays its
  dream bands out of order and walls off the `urudre1` door. `chitei2`'s Jette fight (P2[13] at (18, 89), `0x4C4`) lies past
  the car from the side `deroa` P2[3] re-enters at (93, 108); the `0x4C8`
  its aftermath raises opens `map03`'s portal to `concend`.
- **It sells what the party has outgrown.** At any counter, an armament
  piece no present member is better off wearing - worth less, summed over
  its stat bonuses, than what each member who can wear it wears in its slot,
  and for a weapon no cheaper to swing ([`arts-command-gauge.md`](../subsystems/arts-command-gauge.md))
  - is sold, the whole stack, before anything is bought. The slot is the
  record byte the piece's class names
  (`equip_session::record_byte_for_category`), and the hand walks each list
  by its own page: seven rows on the buy list, eleven on the sell list
  (`shop_cues::shop_list_page_rows`). Paged by sevens, a sale past the sell
  list's first page was struck off the visit, and the price the planner had
  already counted never reached the purse.
- **It keeps the heal reserve.** Three heals a member are bought before the
  errand's items, and a purchase that does not complete the errand leaves
  the reserve's price in the purse. Six of eight loaves bought out of 38225
  left a run with no heal for Gaza (`korb3` P2[2]).
- **It fights for the rest.** While the purse plus what the outgrown pieces
  sell for is short of the errands' price, it trains as it trains for
  levels, from a bed or, with no bed in reach and heals in the bag, from the
  bag; `kor` rolls the encounters the floors above it do not. The price it
  fights for includes refilling the bag to its fifteen heals a member, at
  the price of the heal that restores the most per gold: training from the
  bag spends the heals the next boss is fought with, and a run that stopped
  the moment the bread was paid for, then bought armour with the rest,
  met Gaza's second fight (`korb3`) with one Healing Flower.
- **It keeps the price back.** A counter sells it the errand's item first;
  heals and equipment come out of what is left over the price, and the
  item is never used as a heal (a Soru Bread restores HP). Equipment also
  leaves the heal refill's price in the purse, and once a counter has sold
  the errand its item the counters that sell heals are visited again with
  the change. Once only the refill is still owed, the fighting stops at the
  bag's three heals a member: training from the bag spends the heals it is
  fighting to buy back.

- **It goes back to a bed when the bag gives out.** Training out of the
  bag ends when the bag is down to its reserve, whatever the purse holds. At
  a waypoint that is not the item's own counter, a purse (with the outgrown
  armament sold) still short of the items and of the heal reserve a counter
  sells before them - three heals a member at the Healing Flower's price -
  sends the hand back to the scene whose rest last lifted the party, up to
  four doors away. It trains from that bed, and the outing goes on down the
  route past the scenes that roll nothing to the one the last outing fought
  in, and comes back the way it went. From a bed the fights cost the bag
  nothing, so it fights until the coin in hand pays for the items and the
  refill both. `kor5`'s keeper (P1[9]) is three doors above `kor`, the one
  floor of Sol's stairs that rolls: a run that came to `koin2` with 42 083
  gold and 7 480 of old gear went back up, fought four outings, and bought
  the eight loaves and nine heals at `koin4` out of 53 747. Without the
  walk back it bought seven loaves, the item counter having taken 3 600 for
  the reserve first, and met the dogs one chest short.

The waypoints put the stretch in order: `koin2` for the chests' first
contact (and the gold), `koin4` for the bread, `koin2` again to feed them.
`kor` P1[13]'s talk then raises `0x40A` and the doorway is clear.

### Arriving at a boss

Past Rogue's tower the anchors' party is level 30 and the run's is 48 to 53, so
a loss there is not a question of levels. What decides those fights is what the
party still holds when it reaches the door, and what a reload hands back:

- **It walks back to a rest before it leaves.** A hop out of a scene whose rest
  still works, with the lower of HP and MP under four fifths, walks to the rest
  first however far off it stands (no scene's clock running): the beats leave
  the party wherever the last talk stood, and `chitei2` has no rest past
  `deroa`'s keeper P1[7]. A lone member keeps to the rest's usual reach, since
  for it the walk is the danger: Vahn alone at level 2 crossing mist-era `dolk`
  for its bed wiped on most streams, on a stretch that walking straight out clears.
- **A fight on the lean does not end the talk.** An encounter rolled on the lean toward a keeper does not end the lean: the hand plays the fight and takes the lean up again. Ending it there would read the failure to face as a rest that lifts nobody ([below](#a-rest-that-stops-resting)) and strike `deroa` P1[7] off for the run. A keeper no
  walk reaches stays struck off: `bylon` P1[29] listed as a rest stops the
  bag standing in for one, and a run left `bylon` with Gala at level 8 of 20
  and 30000 gold poorer.
- **A party with no group heal fights for one where it is caught.** The Seru absorb is a per-kill roll on the monster record's catch rate (`FUN_801EC3E4`, `World::roll_seru_absorb`), so a run can kill `kor`'s and `koin2`'s monster 120 ten times and never learn Spoon. Dealt stream 7 then met Zora healing from a two-Berry bag and lost all twelve attempts. A party of two or more that knows no party-wide heal, standing in a scene whose encounter table holds a monster whose Seru teaches one, takes up to eight outings there (once a scene, `pad_hunt_group_heal`) before it plays the scene on.
  The hunt is the hand's own errand, as training is: it walks on its own frame budget, the stretch gets back the walking budget it had when the hunt began, and a walk that stalls ends the hunt rather than the stretch. A hunt that spent the stretch's budget once stalled the default stream at `rogue_tower -> jette_fortress`, its party low on MP, after it had learned the heal on its first outing.
- **A wipe ends the talk it happened on.** A fight that wiped the party on the walk to a talk used to send the next side's walk into the same game-over screen, which the fight loop reported as a fresh wipe ("wiped after 0 ticks", `taiku` P1[35]); the talk now returns the wipe, and a standing game over is not fought again.
- **Only a race walks for AP.** The walk for AP after a boss wipe
  (`pad_charge_for_race`) spent every heal in the dungeon, and the attempts it
  prepared left Zora higher than the attempt before it. Spirit turns earn the same
  in the boss's own rounds, so only Koru's race takes the walk: that race is lost
  on the rounds spent standing.
- **Every errand walks on its own budget.** The charge for a race, the heal hunt,
  training and the walk back to an errand's last bed (`pad_errand_from_rest`) each
  take a frame budget of their own (the charge's never shorter than what the
  stretch had left), and the stretch gets back what it had when the errand began.
  The race growing walks against a deadline a third short of the stretch's, and
  its fights draw on an allowance of their own. A walk that stalls or runs out of
  time ends the errand, not the stretch; only a wipe is the stretch's. A
  retail-correct engine change re-deals every later encounter, and on a shared
  budget one errand that ran long on the new deal spent the stretch.
- **A doomed save is not reloaded for ever.** A milestone's save counts as fit
  when nobody is under two fifths of its HP, the party holds a third of its MP or
  the bag's MP reserve, and the bag holds its heal reserve; a scene whose rest
  still works makes any party fit, since the save stands beside what mends it.
  The run keeps the last
  fit save within three milestones beside the latest one, as a player keeps an
  older slot. Once the latest save, unfit, has lost twice, the next reload is the
  fit one, and the stretches between are played again each as itself.
- **A lone trainee goes back to the bed early.** A member alone with a working
  rest ends an outing under four fifths of its HP, not 55%: nothing shares the
  hits, and a level-1 Noa who walked on at 90 of 150 from `cave01`'s Terra met
  three foes she could neither beat nor outrun.

### A rest that stops resting

A keeper's record carries the `4C 82` restore on one branch of its story,
and the hand finds rests by the op, not the branch. `cave01`'s Terra (P1[2])
restores on the `0x15C` stage; once `0x15D` / `0x15E` are up her talk sends
the party on toward Mt. Rikuroa and restores nothing, and the overworld
past the cave's mouth does not reach a town in that stretch. A rest the hand
takes under its line that lifts nobody is remembered as dry, keyed by the
state of the system flags its own record tests, so the hand stops walking
to it until one of those flags moves; a room marker or latch the record
never reads does not reset it.

Training from a home whose every rest is dry heals from the bag instead
(the field menu, to nine tenths) and goes on while the bag lasts. Before
this, Noa's training ended at the first outing that left her under three
fifths, and how far she got was the rand stream's: on eight dealt streams
from the run's own `snowdrift_cave` save she reached Caruban at level 5 or 6
on six and at 8 (the target) on two, and only those two cleared him. With
the bag standing in, all eight reach level 8, and seven clear him (six on
the first try); the eighth stalled before the fight on the mountain's
`P2[45]` / `P2[60]` terrace pair, which the planner reads as ledge hops
([below](#how-the-pad-tier-walks)). Caruban (1024 HP, about 150 a round on one member) outlasts a
level-6 Noa and level-5 Vahn by one or two rounds; a level-8 Noa ends the
fight first.

Two fights stand in `rikuroa`, and only the second is Caruban. The party the
continuous run carries in is Noa alone (`cave01` P1[0] removes every member
and adds her, `3D 00 .. 3D 02`, `3C 01`), and she meets the 640-HP formation
row 16 alone, staged by the walk-on bands P2[46] / P2[47]. The cutscene band
P2[48] then hands the party back to Vahn (`3D 00 .. 3D 02`, `3C 00`), and
P1[3]'s talk adds Noa (`3C 01`) and stages Caruban, row 17, against both -
`rikuroa_post_caruban` holds Vahn and Noa at level 6. Noa has no Ra-Seru in
that stretch (her record's equipment slot 2 is empty), so her Hyper Arts -
Vulture Blade and Frost Breath as well as Hurricane Kick, the bank walk's
groups 1..3 - swing plain arrows, and the hand plans her normal arts only.
Two hand rules carry row 16 across streams. A scene whose staging band is
still ahead runs from its random fights even while another band's flag gates
that band (P2[47]'s C2 is P2[46]'s `0x283`): fought, they took Noa to 272 of
423 before row 16 on a stream whose bag held one heal. And a member who stands
alone trains to the target level itself rather than one under it
(`pad_training::under_levelled`), since every hit lands on her; level 8 won
row 16 only on streams whose drops had left heals in the bag. The level
target looks six milestones ahead (`LEVEL_LOOKAHEAD`): at five, the stretch
into `cave01` aimed Noa at the level-6 anchors while Terra's rest still
worked, and the next stretch's level-9 target came after it had gone dry. And a
shop buys a weapon for a member the coming stretches seat who has not
joined yet, into the bag ahead of the present members' armour: retail's Noa
fights row 16 with the Nail Glove `dolk` sells, and she joins in `cave01`
unarmed with no counter on her stretch. The same counters stock heals for
that member too (`joining_members`: a character the anchors ahead show grown
past level 1), for the stretches she shares with the party. Alone she sees only
her half of the bag ([`inventory.md`](../subsystems/inventory.md#the-active-window)),
so none of those heals reach her `cave01` training, and past half her HP with
nothing to heal with she runs.

### A counter the story has closed

A merchant's talk can run and sell nothing. `dolk2`'s Arms Dealer (P1[11])
and Tool Dealer (P1[12]) each test `0x27D` ahead of their shop op and, while
it is up, call out their sale and loop back. The flag is the festival's:
the market's walk-on band P2[11] raises it (with its own latch `0x27C`) the
first time the party crosses `(69..71, 94)` after Caruban, which is on the
way to both counters. The keepers P1[13] and P1[46] test it too. Three records
lower it again: P2[14], the last stage of Noa's talk ladder (P1[2] raises
`0x2FE`, then `0x2FF`, then spawns it), and P2[16] / P2[15], which the gate
bands P2[0] / P2[1] spawn in place of their scene change while it is up.

So when a talk opens no shop screen, the hand reads the merchant's record
for a system flag it tests that is up and that some record of the scene
lowers, and plays what lowers it: first the NPC whose record, or a record
it spawns, does (one stage a contact, up to six), then a walk-on band whose
record does. It then goes back to the counters. A counter still closed
after that is remembered with the flags it was closed on, and the hand
looks in again before it leaves the scene once one of them has come down.

### Budget

A stretch has the pad segment's walking budget, a quarter of it again for
each waypoint (the stretch to Nivora has eight: `doman` twice, Uru Mais
three times and its three dreams), and four times its battle allowance: this hand takes the fights it can win, so a stretch's battles
run long past the fleeing hand's. Its hop budget counts hops only: a
scene's arrival pass and the scripted rides its rests and outings come back
on (`retock`'s inn plays the dream and returns) are bounded by the frame
budget instead, or a stretch that trains on the way (`dohaty` to `kor5`)
runs out of hops on the right route.

### The carried-state diff

Under `LEGAIA_FGL_TRACE` the run prints, at each milestone reached and at
the stall, the engine's own state beside the retail anchor's for the same
milestone: each member's level, XP, HP, MP and equipment bytes, the present
party, gold and the bag, then the flags each side holds that the other does
not. It is the instrument that tells an engine defect from a weak party:

| The diff shows | Reading |
|---|---|
| An equipment byte or bag item retail holds and the engine never gained | A scripted grant: find the op that writes it in the scene the anchors bracket. |
| A member present in the roster with no record line (zero max HP) | A join that found no template row. |
| Lower level and XP, same equipment | Growth: the hand fled or the fights paid nothing. |
| Flags the anchor has and the engine lacks | Beats retail played that the hand walked past; optional ones (a chest, a talk) show here too. |
| Flags the engine has and the anchor lacks | A beat retail had not played yet, or a latch. |

Chapter-1 anchors come from several sessions, some with cheat-seeded
parties (three members before the story joins them, a full bag), so a line
of the retail side is evidence only where the next anchor agrees with it.

### A milestone reached with a fight committed

A milestone can be reached between a record's `3E FF` and the fight it
commits: `jouine` P2[5] is the arrival cutscene, it commits Cort, and the
milestone (`cort_chamber`, reached on arrival) holds while the battle
intro has yet to run (`World::field_scripts_held_for_battle`). A save there
carries the flags the record set past the op but not the fight, and a
reload of it seated the party on the epilogue's walk-on band
(`jouine` P2[2]) with Cort unbeaten. No retail player saves on that frame,
so the run keeps the save it already had, and a wipe after it reloads that
earlier save and plays the stretches between again, each as itself, with
the failing stretch's attempts carried over. The scene is remembered as one
whose door leads to a boss - and the spine marks the one it knows of
(`arrival_fight = true` on `cort_chamber`), route knowledge like the
waypoints, so the first visit is ready too - and a hop into it goes through ready
(`pad_ready`: the last chest's gear on, a rest close by), and then full on
HP and MP from the bag, since the fight starts as the door lands.

Cort is the case. Its first turn of party-wide damage is about 2500 a member
(a `0x70` hit on all three seats; its MP falls 100 a cast and 255 for
Doomsday, as the boss table lists), and a party that walks in from
`jouind`'s fights at three fifths loses two members to it. The hand then
spends every turn reviving one member at a quarter HP into Cort's next
strike, and wipes. The reload walks in full: the same cast (2700..3100 a
member on that stream, the guard against Cort's element byte `7` worn or
not) leaves every member standing, and the bag heals between casts. That
is the hand's first sight of the fight, not an engine fault the trace
shows.

The stretch that starts at such a milestone is a **boss-door stretch**, and
it counts its reloads apart. A wipe before the boss falls draws on the
stretch's own allowance (`BOSS_DOOR_WIPE_ATTEMPTS`, never below the shared
one); once a fight that forbids running ends with the party standing
(`BOSS_WON`), a failure on the walk after it draws on a fresh allowance of
its own. The headline prints the boss-door reloads beside the total
(`N reload(s) of its own saves (M at boss doors)`), and under
`LEGAIA_FGL_TRACE` each one prints a `[boss door]` line with the attempts
lost to the boss and after it. Cort is the fight whose win depends most on
the deal - any change to monster targeting, the seat hides or status procs
moves how many goes it takes - so a change there reads in that count and
leaves the rest of the run's allowance alone. The split only moves the
limits: the re-deal on each reload is still salted by the stretch's total
attempt count, so a run that never reaches a limit plays the same frames.

Most of what re-deals at that door is the walk to it, not the boss. The
stretch that ends at `cort_chamber` starts from the `jouind` save with the
party as it arrived, and `jouind`'s Puera triples (F19, three 2000-HP
casters) wiped a party at seven tenths of its HP and left a member at 1 HP
from full; each wipe reloaded the stretch before Cort was met. A stretch
whose milestone is a boss door (`BOSS_LEAD_IN`) therefore runs from the
random encounters on the way, as a scene with a staged fight of its own
does (`SAVING_FOR_BOSS`), and the party meets the door with what the walk
left it, which `pad_ready` then tops up. It sets out healed to full, from the
restoratives the bag holds beyond the boss's reserve and with no field cast
(`lead_in_heal`): the top-up at the door spends the reserve and the MP, and a
heal that spent them before the walk traded fewer walk-in reloads for more
of Cort's.

A party with nothing left to heal with, in the bag or in MP for a group heal, and short of nine tenths of its HP runs from
random foes that hold more HP than it does (`worth_fighting`). `concnow` after Zora is where that bites: its F4 (3600 and
2000 HP) took such a party from 3670 HP to 1063 in one round, and the wipe replayed Zora's castle with it.

On the road the bag spends only what it holds above that reserve, and so does
any scene whose rests no longer work, except for a member under a quarter of
its HP: the reserve is for a fight the party still has to reach. `concnow`
after Zora held its last nine heals while the road's fights took Vahn to 380
of 1973 and Noa to 200 of 1757, and the party wiped with five Healing Fruits
in the bag.

The triples' cast is Death Game, and their deal is stacked: three of the four
cards are "the victim falls". The player steers the pick whoever cast it, and
the fighter follows the one good card through the shuffle and walks the pointer
onto it. The pointer reads the pad once a pass, one tick of each two- or
three-tick battle frame, so the fighter holds each press for four ticks: the
one-tick press it gives a command window could miss that tick every frame. It
did, until the engine built the pass's press from the held pad (see
[the Death Game pad](../subsystems/cast-module/notes-enemy-casts-late.md#prot-0957-death-game)):
read as the per-tick edge, a press that did not begin on the pass's own tick
was lost, the pointer stood still, and the timer took the leftmost card.

Running is not free: the escape roll is retail's (`FUN_801E791C`, party
`1.5 x SPD` against the foes' `SPD`, both raised by missing HP), and one
deal met a Puera triple with a string of failed runs that wiped a full
party it never struck back at. The policy was
chosen by measurement, resuming the stretch from each seed's own
`bio_castle` save on three deals apiece and playing it to the credits:
fighting as before, running, and healing to full at the stretch's start
and fighting. Running cost the fewest reloads and the smallest worst case.
Fighting lost to Cort himself the most often; healing first lost the most
often on the walk.

### A later start

`LEGAIA_FGL_CONTINUOUS_FROM` seeds the run once from a later milestone's
anchor. Its first stretch is the seeded pad pass played by the continuous
hand; every stretch after it starts where the engine's own run arrived,
which is the scene's door rather than the spot the retail save was taken
at. A stall on a second stretch is therefore read against the anchor's
position before its flags:

| The stall shows | Reading |
|---|---|
| The milestone was reached in a second or two and the next hop has no path | A `scene` milestone reached on arrival: the stretch's story lies deeper in the scene and the cheapest route walks back out. The start scene becomes a waypoint of the next milestone. |
| A reach band or a door a walk component short, in a dungeon the seeded segment starts inside | The way through is a link the planner does not model (a pad, a ride, a switch). |
| `party wiped` on a boss the seeded segment beats | The party the run carried in: levels, MP spent on the way, what it wears. |
| `battle unresolved` with no `[commit]` and no `[hit]` to the end | The engine parked: read the action state and the last commits. |

Only the last is an engine defect on its face. The flags a run holds that
its anchor lacks are mostly positional - the entry scripts' zone and camera
bands (`garmel` P1[0] keeps `0x527`..`0x52E` and `0x19D`..`0x1A5` for
where the player stands) - and `LEGAIA_FGL_SITES` names the record behind
any that is not.

[`scripts/ci/play-depth.py`](../../scripts/ci/play-depth.py) prints this
figure beside the retail-compare image floor, from the committed baselines.

## How to run

The extracted tree and the save library default to `extracted/` and `saves/library/` under the repo root. They live only in the main checkout, so a worktree points at them:

```bash
LEGAIA_EXTRACTED_DIR=/path/to/extracted \
LEGAIA_SAVES_LIBRARY=/path/to/saves/library \
cargo test -p legaia-engine-shell --profile release-test \
  --test integration full_game_ladder:: -- --nocapture --test-threads 1
```

`LEGAIA_DISC_BIN` must be set; without it, or without either tree, both parts print `[skip]` and pass. `LEGAIA_SCUS` defaults to the extracted tree's `SCUS_942.54`.

| Variable | Effect |
|---|---|
| `LEGAIA_FGL_ONLY=<id>,...` | Runs only the segments ending at those milestones, and does not assert the baseline. |
| `LEGAIA_FGL_NO_PAD=1` | Skips the pad tier. |
| `LEGAIA_FGL_RNG_SEED=<u32>` | Re-seeds the world rand stream once a pad segment is seeded, dealing it another hand. Part C takes it at its New Game (or the checkpoint it resumes) and mixes it into each wipe reload, and asserts the baseline's `[continuous_seeds]` row `seed_<n>` when it has one (see [the seed set](#the-seed-set)). |
| `LEGAIA_FGL_SEATED_RNG_SEED=<u32>` | The same for the seated pass - how a seated boss fight is checked across streams. |
| `LEGAIA_FGL_PIN_RETAIL=1` | Pins every fidelity toggle to retail's value (`WorldToggles::pin_retail`) in each session the ladder opens, so both parts measure the retail-faithful mode. The gameplay difference from the defaults is the ledge-hop landing guard, off; the rest is presentation. |
| `LEGAIA_FGL_EDGE_PROBES=0` | Tests the hand's step at the player's centre alone instead of the three-probe wall footprint both play hosts walk with, which is the default ([the hand's wall test](#the-hands-wall-test)). The centre test can walk a line no player can, so a run with it is a probe and not the measured configuration. |
| `LEGAIA_FGL_SOLID_NPCS=0` | Disarms `npcs.solid` in each session the ladder opens, so the pad tier walks through NPC bodies. The default arms it, as both play hosts do ([solid NPCs](#solid-npcs)); a run with it off is a probe and no longer the measured configuration. |
| `LEGAIA_FGL_CONTINUOUS_FROM=<id>` | Starts part C at that milestone, seeded once from its retail anchor and never again, and does not assert the baseline. A probe for a later stretch's carried state; the party it sets out with is retail's, so it is not the continuous score. |
| `LEGAIA_FGL_CHECKPOINT_DIR=<dir>` | Part C keeps the engine's own save at each milestone it reaches in that directory (`<id>.lgsf`, naming its scene in the resume trailer, so `legaia-engine`'s `--resume-save` lands there without `--scene`; the rand stream and learned exchange rate beside it). The saves hold disc-derived state: keep the directory under `target/`. |
| `LEGAIA_FGL_CONTINUOUS_RESUME=<id>` | Starts part C at that milestone from the save an earlier run kept there, and does not assert the baseline. The party is the run's own; the picker rotation and the shopping memory start fresh, so a stall it shows is confirmed on the full run. |
| `LEGAIA_FGL_PAD_PROPS=0` | Places the player beside each examined and touched prop and on each box talk's tile, as the seated tier does, instead of walking there: the placed mode, a probe ([shortcuts](#shortcuts)). |
| `LEGAIA_FGL_SHORTCUT_SITES=1` | Part C prints each shortcut's tally by the line of the hand that took it (`[shortcut-site]`), and each placement, refused placement and teleport back with its scene, its seats and why the walk to each fell short (`[placed]`, `[refused]`, `[restore]`). |
| `LEGAIA_FGL_PLACE_UNWALKABLE=1` | Places the props whose seat walks a script carried off, instead of refusing them ([shortcuts](#shortcuts)): a probe, which keeps no ratchet. |
| `LEGAIA_FGL_NO_SHORTCUTS=1` | Refuses every fallback placement the pad hand would make ([shortcuts](#shortcuts)): the run is played on the pad alone. |
| `LEGAIA_FGL_SKIP_OPENING=1` | Presses through the opening; the gate takes the intro hand-off on the first Cross, standing in for the hosts' held Select ([input conventions](#input-conventions-in-both-passes)). |
| `LEGAIA_FGL_RETAIL_DECODE=1` | Walks retail's quantised direction decode rather than the hosts' default precise movement ([shortcuts](#shortcuts)). |
| `LEGAIA_FGL_WATCH_FLAGS=0x403,...` | Prints each flip of those system flags, with scene, frame and the pad holder's park site. |
| `LEGAIA_FGL_LEAD_IN_HEAL=0` | Leaves out the heal before the walk to a boss door ([arriving at a boss](#a-milestone-reached-with-a-fight-committed)). |
| `LEGAIA_FGL_CONTINUOUS_UNTIL=<id>` | Ends part C once it reaches that milestone, and does not assert the baseline: with `LEGAIA_FGL_CONTINUOUS_RESUME` and a spread of `LEGAIA_FGL_RNG_SEED` values, how often one stretch clears. |

### The seed set

One stream's part C score can rest on a fight the hand only won by the
deal: a change that shifts one draw re-deals every later encounter and boss
turn. `[continuous_seeds]` in the baseline records the score on other
streams, one row per `LEGAIA_FGL_RNG_SEED` value, and a dealt run asserts
its own row `>=` (a seed with no row falls back to `[continuous] reached`).
Each run is a full New Game, so the set is run one
seed at a time:

```bash
for s in $(seq 3 16); do
  LEGAIA_FGL_RNG_SEED=$s cargo test -p legaia-engine-shell --profile release-test \
    --test integration full_game_ladder::continuous:: -- --nocapture --test-threads 1
done
```

Zora (`taiku`) is where the set was fragile: seed 5 stopped there at 26
before the fighter learned to guard against Stone
([the boss section](#a-boss-the-anchors-party-cannot-outlast)). Cort takes a
attempt of its own only when Cort wipes the party, as the Cort notes above
describe; the switch to Run at `jouind`'s switch pair is not one.

### What re-deals a seed

The deal is a function of the stream's seed, the pad and what the code means, and of nothing else. Each `[run N]` line ends on the deal so far, the session's frame and the world rand state on arrival (`frame 14337 rng 798B2BDE`): two runs that print the same pair at a milestone played the same hand to it.

- **Code that only moves does not re-deal.** Builds that differ by a dead function, a codegen change inside `World::next_rand`, an unrelated crate's new call, or the hand's line numbers play seeds 5 and 16 to the credits with every line of the stripped trace identical. So do runs of one binary under the trace switches, with no trace at all, and with part C sharing the process with part B on other test threads.
- **A change that re-deals moved a frame or a draw.** Retail has one `rand()` stream for every caller, the battle presentation's and the camera's among them, and the engine keeps it one stream, so a retail-faithful change to an effect's draws or a battle frame's length re-deals every encounter after it, as it would on the console. A hand change that moves one press by one frame does the same. Diff the two runs' `[run N]` lines: the first milestone whose pair differs bounds the stretch, and `LEGAIA_FGL_TRACE=1` on that stretch finds the frame.
- **A timing model re-deals too.** A run on the engine's default toggles plays PCSX-Redux's CD timing in field and battle alike, so pricing a voiced field frame under the clip's CD stop watch (`WorldToggles::field_frame_span_law`) re-deals every stream from its first voiced field beat (`mist_rim_elm` to `hunters_spring`), and a console's battle CD timing re-deals it from the Tetsu spar's first voiced art.
- **The guard.** `full_game_ladder::continuous::the_opening_deals_alike_in_two_processes` plays the opening stretches (New Game to Drake Castle) in two processes of one binary side by side and asserts the same pair at every milestone. Each process draws its own `HashMap` keys and addresses and the two contend for the cores, so a path that followed hash order, an address, the clock or a thread's timing fails it. It needs the disc, like the rest of the ladder.

The ratchet asserts every per-segment tier, both headline counts and the tier sum `>=` the baseline. Raise the baseline in a reviewed edit from the block the run prints; never lower it to make a red run green. The trace and debug switches are under [Diagnostics](#diagnostics).

### What the time goes to

Over part C the largest share is the pad tier's path search; the engine's tick comes second, most of that in battles, and LZS decoding of the party's and monsters' battle files third. The search is kept cheap in four ways, none of which can change a route:

- A search whose inputs have all been seen is answered from a memo: the walls, the blockers, the doors, the pads and their clock phases, the avoid set, the start and the goal hash to a key, and the route comes back with the press waypoints it recorded. A walk re-asking from where it stands is most of the calls.
- The frontier is one small heap per `f` value, popping in exactly `(f, g, x, z)` order.
- The per-cell table keeps a cell's stamp, parent and cost together, so a probe touches one cache line.
- A coarse grid answers the actor-box and door probes for a cell with nothing near it, which is almost every cell.

Profiles and how a speedup is proved: [`build-and-test-speed.md`](build-and-test-speed.md). The route is what stays fixed: with the wall-clock fields stripped, the trace of part C, and of part B, is byte-identical across runs of one binary on one stream.

That holds because nothing the hand does may follow a std `HashMap` or `HashSet`'s iteration order, which `RandomState` draws per process. `World::npcs.positions` is such a map, so the hand sorts every slot list it takes from it. The trap is real: `town0d` has three talks that lead to `jou` (P1[1..=3]), and the order `talk_hop` walks them moves every frame number after them, in a run that still reaches every milestone. A trace that moves between runs of one binary is checked first by pinning the keys: preload a `getrandom` that returns a fixed stream. If two pinned runs match and two pins differ, the keys are the cause; the time, threads and heap addresses that stay live under a pin are not.

## How to read a stall

Part B prints one table row per segment and a stall list. Each stall line is
one level down from the tier that failed:

| Line shape | Meaning |
|---|---|
| `seed: ...` / `seed landed A in <mode>, milestone scene is B` | The resume failed, or did not land walking in the milestone's scene (tier 0). |
| `entry script never released: <holder> at <ctx> pc=.. op=..` | The pad holder - cutscene timeline, dialogue, spawned record - parked on that instruction for a whole window. |
| `hop A -> B: no walk-on door to B (...)` | Scene A's `0x3F` to B is carried by a talk, touch or scripted record; seating cannot trigger it, and no talk the ladder can find leads there. |
| `no walk-on door to B; talks that lead there did not leave: ...` | A talk whose record (or a record it spawns) names B ran, and the scene stayed. |
| `hop A -> B: no overworld portal to B installed (...)` | The overworld seeder installed no portal to B under the live flags; the portal set is printed. |
| `N door(s) to B, none fired: ...; sites: P2[r] gates FAIL: 0x.. clear` | The door record's C1 / C2 story gates (retail `FUN_8003BDE0`) refuse it; the failing flags are named. |
| `B is reached by an FMV hand-off from record(s) {(p, r)}` | The hop is a movie whose trigger record is not on a walk-on band. |
| `reach flag(s) 0x.. never set` | The target scene was reached but the beat that separates the milestones did not play. |
| `battle unresolved ...: action SM ctx[7]=0x.. <state> actor N` | The battle action state machine (retail `FUN_801E295C`) sat in that state for the whole budget. |
| `party wiped: ...` | The fighter lost. It heals, casts, enters arts and guards a two-round cadence's heavy round. Equipment changes only on a boss retry (`pad (attempt N, element-E guards)`, see [the boss section](#a-boss-the-anchors-party-cannot-outlast)). |
| `no walkable path: the start's walk component ends N tiles short` | The lattice cannot reach the door from where the player stands, through the scene's teleports and object doors; a pad hop then tries a crossing scene. |
| `pad walk stalled at tile ..` | A path existed and the follower stopped making progress on it. |
| `PANIC: ...` | An engine panic, caught per segment. |

Under each failed seated segment, the ladder lists the flags the next anchor
has that the engine never set, each with the disc sites that SET it
(scene, partition, record) from the system-flag census. That is the "which
flag was never set" answer, and usually names the record to look at next.

### An unresolved battle: parked or outlasted

A `battle unresolved` line prints the action state the fight was in on the
tick the budget ran out, which is not evidence the state machine sat there.
A stall whose line reads `ctx[7]=0x70 ... no command session` with the round
phase at `Execute` and nothing pending is what any enemy cast looks like
mid-action. The budget ends a fight 36 000 ticks after a foe last lost HP
([Tick caps](#tick-caps)), so the two HP totals in the line are current, and
a fight that is still trading blows reaches it as readily as one that froze.

`LEGAIA_FGL_TRACE=1 LEGAIA_FGL_TRACE_HITS=1` settles which: it prints every
commit, every HP change and each round's party loss. A parked engine shows
no `[commit]` and no `[hit]` after some tick; a hand that is outlasted shows
commits to the end, nearly all of them `Item` and `Spirit`. The second is
the fighter's policy, and the fix belongs in what it chooses.

### A pad wipe that moves with an unrelated change

The pad tier is deterministic, but every random draw it meets - the
encounter step, the formation roll, the escape roll, enemy targeting - comes
off the one world rand stream, and so does any field system that draws per
frame (the fog spawner `FUN_801D629C` draws only once its region gate
passes). A change that alters how many draws happen before a fight -
gating a fog region off, say - deals every later fight a different hand.
Where a segment is seeded with a lone member near death and an empty bag,
that hand decides the tier: a back attack plus one caught Run is a wipe.

So a `party wiped` stall that appears or disappears with a change that does
not touch battle is first a rand-stream question. Trace it with
`LEGAIA_FGL_TRACE=1 LEGAIA_FGL_TRACE_HITS=1` (each HP change with its actor
and action state): a back attack shows as an enemy hit before the party's
first command, and the fight's opening formation and HP read off the
`[battle] start` line. If the draws are retail's, the move is the route's
fragility, not a regression.

`LEGAIA_FGL_RNG_SEED` measures that fragility directly: run the segment
under a spread of seeds and count the wipes. `rim_elm_restored` shows
what such a fragility usually is: a property of the anchor rather than of
the hand. The segment seeds from `player_steal_skeleton_banner`: Vahn alone
at 17 of 219 HP, mid-battle in a mist-era `dolk` whose every region rolls
(`0x142` clear), on the frame after his killing blow stole an **Incense**
from the skeleton. Its sibling `player_steal_skeleton_pre`, the frame
before the steal resolves, holds the same SC block without the Incense, and
seeded from it the pad tier is a draw: a pair of `map01` monsters
out-speeds a 17-HP fleer and deals more than 17 in one round whether the
Run is caught or not. Walking straight out clears on 23 of 30 dealt
streams, fighting every encounter instead on 13 of 21, and the one rest in
reach, `dolk` P2[9] (the bed behind the inn's stair door), wipes on 14 of
21 on the way there. From the post-steal frame the hand burns the Incense
before it sets out, no region rolls between `dolk` and Rim Elm, and the
pad tier clears on the default stream and on seeds 1..40 alike.

### A boss the anchor's party cannot outlast

`noaru_valley -> bio_castle` meets the third Songi fight (48000 HP, UDF
`402`, INT `324`) on the walk out of `noaru`. The hand's damage is not the
gap: Gala casts Gilium for about 3000 and drinks a Magic Fruit when it
cannot afford the next, and Vahn and Noa, Fury-boosted, type their Miracle
Arts for about 2400 a round. Every term of those rolls, and of Songi's, reads
off the disassembly (the summon branch of `FUN_801DD0AC`, the INT wrapper
`FUN_801DD4B0`, the melee kernel `FUN_801EC3E4`).

The `PRO-04` party is level 31 with 1683..1956 HP. Songi's turn is a
3..6-strike combo of about 700 a strike (ATK 477 with `x5/4` boss boost,
power-28 swings, plus `HP/256` = 187 off its own pool) or a single
928-power special of about 1300..1550, so most of its turns drop one member,
and a Phoenix brings that member back at a quarter of its HP for the next
turn to drop again. Below half HP, on a turn its core picked a strike, it
arms Genocidal Cannon half the time, and from then on every turn is the
cannon - about 1800 to each member, more than Vahn or Noa holds - for as
long as its 3000 MP lasts. The next anchor's save (`PRO-10`) holds the same
party at 3090..3583 HP. Unequipped, the hand beats Songi on 2 of 10 dealt
streams.

What a player does after that game over is equip for the fight. Songi's
element is Dark, the cannon goes through the resist-respecting wrapper, and
the anchor's bag holds 99 Ebony Jewels (Dark Guard, passive `0x23`: the
finisher halves a Dark hit on its wearer). So a pad segment that ends in a
party wiped by a boss (a fight that forbids running) is played once more
from the same seed, and before it sets out the hand equips the bag's guard
against that boss's element (passive `0x1D + element`, record `+0x1D`) on
every present member without one: Start, Equip, the member, the third Goods
row, the guard, Yes. The third row is the slot a player keeps the least for:
against Songi the Defender Chain's evasion, which Vahn and Noa carry second,
is worth more than their third-slot Wonder Amulet and Spirit Talisman, and
equipping the jewel there instead of over the chain wins on more streams.
The strike combo still drops a full member, so the heal arm ignores a
biggest-hit-seen larger than a member's whole HP when it sizes "in danger":
holding everyone near full against a hit no heal outlasts had the guarded
hand spending most turns on items.

A boss that **Stoned** a member is guarded against the stone instead of its
element. Zora (`taiku`, monster 169) alternates Darkness Typhoon with Glare,
whose opposed INT roll petrifies one member a cast
([battle-formulas.md](../subsystems/battle-formulas.md#selector-9---opposed-int-roll-stone)),
and the `0x5A` wipe scan counts a Stoned member as down: the party wipes
with HP to spare once the last member standing is turned (Noa at 661 beside
two statues). The reload wears Stone Guard (passive `0x1A`, Stone Amulet;
Master Guard, the Wonder Amulet, counts too) in the third Goods slot. The
fighter also treats a member that cannot take its turn (Numb, Sleep, Stone,
Faint) as out of the round: it is neither the "weaker healer" a group heal
is left to nor a heal target - the hand once left Spoon to a Stoned Gala
for two rounds while Typhoon took Vahn and Noa from 791 and 717. From the
seed-5 run's own `zora_castle` checkpoint the stretch clears on 9 of 9
dealt streams (14 reloads) where it cleared on 6 of 9 (32 reloads) before.

Part C does not wait to lose to her: the stretch to `conkram_past` wears the
Stone guard from its first attempt (`ZORA_STRETCH`), as a player who has met
her does, and a reload there deals a new hand as any other. Met without it,
seed 7's party wiped with `595` of `22422` left and seven members downed; its
guard retry on the same deal won in nine rounds, and worn from the start the
fight is won first time on seed 7 and on the default deal (ten rounds each).

Guarded, the hand still beats Songi only about half the time. The losses
are the cannon phase: below half HP Songi arms its party-wide cast
(`monster_ai`'s `0xB3` arm, on a physical-strike turn) and every turn after
is that cast, about 1300 a member unguarded; Songi (SPD 196) usually acts
ahead of the party (about 161), so a heal committed in a round lands after
that round's cannon. Raising the heal line to four fifths of max HP, or
handing out the Wonder Elixir (whose SPD share moves a member ahead of
Songi) in place of the Power Elixir, each win on some streams and lose
others. So a wipe after the guard retry, or a wipe with no boss element to
guard, is reloaded again with a fresh hand - the rand stream advanced by an
amount keyed on the attempt, standing in for the time a player spends on the
game-over and card screens - up to `PAD_WIPE_ATTEMPTS` (six) attempts in all, twice that in the continuous run. The
anchor itself points the same way: the playthrough's play-time counter
advances about five hours between `PRO-04` (`noaru`) and `PRO-10`
(`jouind`), over which the party's HP nearly doubles.

Three reads keep the cannon phase from being lost on the turn order. Once
the party-wide hit has landed two rounds running, the hit is the foe's every
turn, and one group heal is queued each round while some member could not
take two more of it, full HP or not: the hand that healed only once members
read low healed one round, swung with all three the next, and the cannon
that opened the round after dropped two members at once. The second group
heal a round (the backup against a caster drawn behind the foe) is cast only
with three members standing: with one member down, Noa and Gala cast Spoon
side by side round after round and dealt nothing until the battle stalled
out unresolved, which ends an attempt without the reload a wipe gets. And in
a fight down to one foe, a member whose next attack takes off at least what
the foe still holds swings ahead of every heal, revive, item and stance,
reckoned from the least each of its attack kinds (a spell it can still pay
for, or an Arts entry its gauge pays for now) dealt this battle: a lone Gala at
full HP revived Vahn into Songi's next strike round after round with Songi at
366 HP. An Arts entry is counted only while the gauge pays for it (`ART_DEALT`),
since the entry a member types is the longest its gauge pays for: Gala's
eight-press entry took 1000..2000 off Che Delilas at a full gauge, and read off
that measure at a gauge of 58 he swung for the kill into Che's special
unguarded, typed the five-press string the gauge allowed for 135, and fell with
Che at 274 of 12000. Together they
take the guarded hand from about two Songi wins in five to about three in
five.

Which hand the default stream deals moves with any change to how long a cast
runs: seating Gilium's creature on the pass that drains PROT 0923's arm-3
countdown (`bgtz` at `0x801F6D9C` ahead of `jal 0x801F19EC`) lands its
damage `0x200 / 8` = 64 ticks later and shifts every later draw, with each
cast's damage unchanged. A Songi stall that comes and goes with such a change
is the hand, not the port: measure it across `LEGAIA_FGL_RNG_SEED` streams
before reading it as a regression.

The pad heal outside battle re-enters the Items screen while the party is
still below its line: a use's result closes the screen back to the root
menu, and a hand that stopped there walked on with one member healed and
another at 1% of its HP into the `jouina` encounter that wiped it.

A retry is reported as `pad (attempt N, element-E guards)`, or `pad (attempt N)`
when there was no element to guard. The Jette
fight on `jette_fortress_late -> noaru_valley` is the same shape: a Dark
50000 HP boss the unguarded hand loses at about half its HP, and wins once
guarded. It is met in the **seated** pass too, so the seated pass takes the
same guard retry - once, from the same seed - and reports it as `seated
(element-E guards)`; unguarded, that one hand decided the segment's
`progresses` and `pad` tiers together, and any change to how long a battle
action runs moved it.

### Lifts that ask first

Past Songi the same segment crosses `jouinb`, whose floors join through
three lifts: P2[6], P2[7] and P2[8], each one partition-2 record laid on
bands more than sixteen tiles apart. Stepped on, a lift asks "ride?" (a
two-way picker); Yes walks the party into the car and rides it to the
landing the car flags `0x450` / `0x461` pick, and No walks the party a tile
or three back off the band. The planner does not route through a lift,
since where the car stands is story state the walk cannot read ahead, so
the hand rides one only when a beat or a walk steps on its band.

A walk-beat onto P2[8]'s west band at (46, 99) can ride the party to the
east pocket around (108..113, 110..114). The pocket's only way out is the
same lift's band at (108, 111), so every later plan from there fails with
`no walkable path`. When a hop fails that way and the scene's crossings
and beats have not opened it, the hand rides out (`crossings::ride_out`):
it walks to the nearest reachable lift band's side, presses onto it once,
and answers the picker with the option that does not just step it back
(`script_runner::ride_option`, live only during that ride). It then tries
the hop again, up to `MAX_CROSS_OVERS` times per scene. Pressing once and
no further matters: a walk that kept its goal after the car set the party
down walked straight onto the far landing's band and rode back.

Whether a beat reaches the pocket at all depends on the dealt stream (the
walks and fights before it), so this stall comes and goes with any change
to battle timing. Over the default stream and `LEGAIA_FGL_RNG_SEED` 1..32,
the stranded hand lost `noaru_valley -> bio_castle`'s `pad` tier on 10 to
13 of the 33, a different set whenever battle timing moved; riding out, it
loses none.

## Seeding

The seed goes through the host's own resume path,
`BootSession::resume_save`, so a segment is a load of a real save. The save
import carries everything the SC block holds that a segment depends on: the
whole system-flag bank up to the item array at `0x80085958`, the party count
at `0x80084594` and the roster at `0x80084598`, and the field position
snapshot at `0x80084568` / `0x8008456C`, where the resume seats the party.

The anchor's **Field Move** word (`0x800846CC`, SC `+0x58C`) comes in with
the block's other options words, as retail's card load restores it, so the
ladder's player runs or walks as the anchor's player did. Timed scripts are paced for it -
`jouind`'s switch pair resets unless the second switch is reached within 50
vsyncs of free walk (system script slot `0`, `4C CB 00 FF FF` against
`4E 00 50 32`), which a walking pad hand misses by a few frames.

The other thing the ladder adds is for a **state** anchor taken mid-field: its
live position is not the snapshot, so the ladder arms
`SceneHost::set_entry_seat` with the live one. A card save seats from its own
snapshot, as a card load does.

`BootSession::tick` routes the naming prompt's pad edges to
`World::step_name_entry_frame` and drains the per-tick queues, as both play hosts
do, so a headless driver that only ticks crosses the opening's op `0x49`.

## How the seated tier plays a segment

### Seated traversal

Seated traversal follows the route hop by hop. On a field scene it seats
the player one tile off a walk-on door and then onto it, so the engine's own
tile-change dispatch fires the door record; on an overworld it seats the
player on the installed portal. Scripted departures along the way are
followed. The engine does the scene change; the ladder only places the player.
A hop that still fails after the scene's beats have run marks its edge dead,
and the route is recomputed around it when another way exists: `station`'s
only `0x3F` to `map03` is P2[23], the chapter-3 cart crash, which the entry
script spawns only while `0x36C` is clear, so later crossings go through the
ticket talk's hop to `station3`.

### The beats pass

The **beats pass** runs once per scene visit - in the pad tier, again when
the story came back to the scene with new flags (`retona`: the Songi fight,
the `P0[1]` -> P2[17] hop to `map02` and P2[10]'s carry back, then the summit
scene P2[18], before the summit's wall switches P2[4] / P2[5] open the way
down; the flags it compares leave out the scene-transition scratch band
`0x522..=0x531`, which every scene's system loop moves as it watches the
player, and are read a game frame after the pass ends, once the scene's own
scripts have taken the frame they are owed) - when the scene is the target and its
reach flags are unset, at a waypoint, or when a hop's door does not fire. It
approaches every boss stager whose park gate is clear (the touch dispatch runs
its placement record) - every round, until a contact gains nothing, since a
stager's record is often a staged conversation (`tunnelc` P1[4], Xain) - and
plays four kinds of beat in rounds, repeating
while a round still gains flags, since each unlocks the other:

- **Talks.** A talk NPC is spoken to when its own partition-1 record, or a
  partition-2 record it spawns (op `0x44`, followed three levels), cleanly
  SETs a still-clear flag the next anchor carries. The hand stands on a tile
  beside the NPC, faces it so the retail interact probe (64 units ahead, the
  72-unit box) lands on it, presses Cross, pages the conversation to its end
  and steps back off, so the pulsing confirm cannot re-open the same talk.
  A talk that hands the frame to a record it spawned stays put instead: the
  beat owns the player (`station`'s P2[19] walks it from the counter to the
  cart).
  A record that branches on where the player stands is tried from each side.
  A venue cabinet - a record that runs the minigame door-warp (`3E` with
  `op0 >= 100`), `balden` P1[24]'s slot machine among them - is never a
  talk beat: the flags it raises are the minigame's.
- **Walk-ons.** The ladder steps onto every gate-1 walk-on tile whose
  partition-2 record the live flags let spawn and that is not a door. The
  tile must be the record's own - the dispatch takes the first
  primary-then-fallback entry on a tile - and the approach tile must carry no
  trigger of either kind, or a kind-0 teleport there arms a warp that carries
  the player off the tile under test.
- **Object doors.** A `.MAP`-bound partition-0 door record branches on the
  story flags, and one arm may run op `0x44` in place of its teleport. When
  that arm, resolved against the live flags, spawns a partition-2 record, and
  the door's own record or the spawned one (itself or through what it
  spawns) sets a wanted flag, the hand is seated on the door and nudges the
  pad, so the locomotion's own touch dispatch posts the contact. `town01`
  P0[29], Vahn's front door, spawns the P2[5] night beat that sets `0x227`
  once `0x226` is up - the flag the spar's post-fight branch in P1[10] tests.
- **Props.** A placed prop whose own bind record cleanly SETs a wanted flag,
  or spawns a partition-2 record that does (op `0x44`, three levels) - the
  latch rule below applies to the prop's record as to a talk's. `rikuroa`
  P0[2], the Genesis Tree, is the spawn case: examining it after Caruban
  spawns P2[53], which raises `0x28A` and carries the party down to `map01`.
  An interact-gated one (the cupboard class, contact result bit `1`) is
  examined the way a talk is: stand beside it, face it so the prop arm of the
  facing probe lands on its box, press Cross and page what opens - `chitei2`
  P0[33], a transport switch, raises the `0x4F0` that the P2[11] walk-on
  setting `0x470` waits on. A touch-class one (a door, bit `4`) is walked
  into from a tile beside it - `town0d` P0[1], the house door, sets `0x3B9`
  and spawns the P2[28] night scene.
  A prop whose touch moves its flags and still leaves the next anchor's
  wanted flag clear is a **dial**: it is touched again, after a short
  settle, until every flag its touches have moved agrees with the next
  anchor, up to six touches. `stone`'s four statues each step through four
  facings (`0x1D8..0x1DB`, `0x1DC..0x1DF`, `0x1E0..0x1E3`,
  `0x1E4..0x1E7`), and the way to `tunnela` opens on one combination;
  touched once a round, all four turned in step and the pass ran out of
  fresh flags short of it on half the dealt streams.
  A prop whose touch raised a flag its own record tests and never lowers,
  and lowered none, is **staged**: it is touched again while it still sets a
  wanted flag, even when every flag it moved agrees with the anchor. `vell`
  P0[1], the Bridge Grass, raises the first-visit `0x460` on the first
  examine and asks for the Fertilizer (`0x2AE`) only on the next. A dial
  lowers the old facing as it raises the new one, and a switch lowers on its
  next press what it raised (`taiku`'s switch at (69, 46), `0x386`), so
  neither is staged: pressed six times, that switch left the way out of
  Zora's castle shut and the escape clock ran out.

### Beats the ladder skips: latches

A beat is skipped when its record, itself or through a record it spawns, sets
a **latch** - a flag some partition-2 C1 gate of the scene reads - that the
next anchor does not carry: retail had not played it, and its latch shuts the
record the story takes (`conc2` P2[12] latches `0x3E1`, the C1 gate of the
`juui1` hand-off P2[20], and the walk-on P2[11] spawns P2[12] as its
epilogue). Three shapes are not overreach. A record that raises a
still-clear flag the next anchor carries - itself, through what it spawns,
or through the sequel the entry script spawns on a flag one of them raises
before a fight - is the beat retail played, its latch a hold or another
branch's: `nilboa` P2[20] holds `0x00F` (the C1 gate of the stepping-stone
hops) for its jump down to Koru, and its chain (P2[21], then P1[0]'s P2[25]
on `0x47A`) raises `0x56D`; `concnow` P2[15] raises `0x3EF` and jumps past
the `0x3D2` arm. `0x56D` is also one phase of `map03` P1[1]'s one-hot word
`0x56D..0x570` (Zora's Floating Castle's seat), which every overworld entry
steps round, so a phase already up counts as clear here: a run that sat on
`0x56D` from its `map03` entries alone otherwise skipped the challenge. A chain of arcs (two or more on the `0xF8` channel, the
stepping stones) that lowers its own hold again is a crossing, not a beat
retail skipped; a stair band (`dohaty` P2[3..8]) or a single-arc ledge
(`jouind` P2[0], P2[6..9]) with the same hold stays skipped, since walking
one strands the hand on the far side. And a flag the record hands to the
scene it changes to, whose entry script clears it, is no latch (`concnow`
P2[18] raises `0x423` for `conc2`). A
boss stager is skipped on the same evidence: its own record
sets a flag the next anchor lacks and no record of the scene clears, so
retail never fought there (`town0b` P1[36], a loss-allowed fight, raises
`0x5C0` before its `3E FF 03`). A walk-on band that stages a fight is held
to it too, counting the sequel the entry script spawns on the band's
pending flag after the fight: `deene` P2[18] raises `0x6B5` before a
64800 HP fight, and P2[19], which P1[0] spawns on it, raises the `0x6B6`
no later anchor carries.

### Fights and talk-carried hops

A talk or walk-on beat whose record ends on `3E FF` has committed a fight
that starts only after the record is gone, so the beat is fought before the
next one runs: what the story does next often hangs on the post-battle
return, where the scene system script re-runs and spawns the next record
(`chitei2` P2[13] stages the Jette fight; the return spawns P2[14], which
raises the `0x6D1` behind the `map03` hand-off setting `0x4C8`). A beat that
has already reached the milestone it is played for stops short of its fight
(`chitei2` P2[11] sets `0x470`, then stages a battle).

A hop no walk-on band carries is tried by talking to an NPC whose record, or
a record it spawns, names the destination in a `0x3F` or spawns the record
whose FMV hands off to it (`town01` P1[40] spawns P2[25], the mist-night
movie). Battles are fought with the pad ([below](#how-fights-are-played)).

## How the pad tier walks

The **pad tier** repeats the route from a fresh seed with the random-encounter
roll armed, and plays the same waypoints and beats with pad input only. It
plans with an A* over the collision lattice (`World::field_dir_blocked` and the
actor boxes) and follows with a walker that inverts the live camera remap - a
condensed `critical_path_replay` walker. The planner models the two ways a
field map joins its own parts, since a town's house interiors sit in the same
map as its street:

- a **kind-0 teleport** tile is an edge to its landing cell. A closed door prop
  standing over one reads solid from every side, and the planner counts it
  open: pressing into it is the touch that opens it (`31 00`). A leaf is
  over the teleport when its box centre lies within the tile's half-tile
  margin or its anchor tile is one step from it - `dolk`'s inn stair door
  is anchored at (76, 121) in front of the (76, 122) teleport, its box
  centre short of the margin. A touch-class door whose touch reaches `31 00`
  opens itself wherever it stands, so it counts open too: `jiji` P0[0], the
  door across the corridor to the `map02` mouth at (66, 96), stands over no
  teleport. An interact-class prop (`31 1E` in its spawn prologue, the
  button-gated contact) whose resumed record reaches `31 00` opens the same
  way on the action button, which the follower taps when held against it:
  `chitei2` P0[2], the gate at (41, 122) in front of the kind-0 teleport at
  (41, 124) into the Jette pocket. A prop whose resumed record parks itself
  on the hide tile (`23 7F 7F`) opens the same way: `vozz` P0[1], the
  thickets across East Voz's paths, once `0x079` is up - the flag P1[1]
  raises with the item that cuts them. The touch is read from the record's resume point (past its first
  `21`) with story-flag tests followed against the live flags; a door whose
  opening sits behind a box test of the player opens only from a cell inside
  that box (`ropeway` P0[2], the Octam station door, opens for a player on
  tiles (27..30, 33..34) and is a wall from the corridor south of it).
- an **object door** - a walk-touch placement whose record, resolved against
  the live flags, moves the player - is an edge wherever the leading actor
  probe points reach its contact box, including through the wall the door is
  set in. A second door leaf beside the contact counts as open for the same
  reason. A lift ride lands on the partner's platform under the engine's
  arrival bracket (see [`field-locomotion/doorways.md`](../subsystems/field-locomotion/doorways.md#the-arrival-bracket)),
  so its edge ends not on the landing but on each cell just out of the
  platform's reach that the landing's pocket opens onto; a plan that starts
  under a live bracket walks the platform freely.
- a **ledge hop** - a gate-1 walk-on tile whose partition-2 record the live
  flags let spawn and whose body arcs the player to one landing tile (op
  `0x43` sub-0/1/A/B on the `0xF8` channel) - is an edge like a teleport. A
  mountain joins its terraces this way: the way down from `rikuroa`'s summit
  is a kind-0 teleport into the west strip and then the P2[6..25] hops. A
  chain of hops in a record with no branch of its own lands where its last
  arc does: `nilboa`'s stepping stones (P2[8], P2[9], P2[12], P2[13], two or
  three arcs each) join the ledge pocket below Nivora's summit to the
  teleports on toward the `map03` door. A record that box-tests the player
  is followed from the band tile it is stepped on: inside the box falls
  through, outside skips, as the dispatcher's case `0x4D` does. A
  random-chance branch (`4E 00 40`, `Rand() & 0xFF`) is followed both ways
  and lands only where both arms agree. `rikuroa`'s terrace pair is the
  case: once `0x282` is up P2[45] hops the party down from row 109 to 111
  and P2[60] hops it back up to 108, each out of whichever box the tile
  sits in, and on a die roll after a stumble to the same row. A record
  that forks around more than one arc on a picker or a flag it cannot read
  is left out: its landing is not one place.

  The beats pass does not walk such a band as a beat when every tile of it
  is a link and its record, with what it spawns, raises no flag the world
  lacks outside the ones it lowers again. Stepped on as a beat, the pair
  traded the party up and down until the walk gave up, on whichever side
  the last hop left it: below the terrace, a stretch from Caruban.
- a **warp pad** - the same kind of walk-on record with no arc, whose
  player-channel snaps (`0x23` MOVE_TO / `4C 51`, on every story-flag branch)
  all land on one tile and which leaves the scene by neither `0x3F` nor a
  movie - is an edge the same way. Rogue Tower's floors join only through
  these: `rugi` P2[0..37] fade out, test `0x462`, and snap the party to one
  landing on either branch. A pad with no fork that seats the player
  somewhere else on the way lands where its last snap does, provided every
  story flag it raises it lowers again: `garmel`'s transport pads P2[0] /
  P2[1] / P2[8] / P2[9] show the tank room at (8, 117) and then seat the
  party on the far pad. A record that leaves a flag up is a story beat, not
  a way across (`rayman` P2[19] seats the player three times and raises
  `0x1FC`).
- a **transporter** - the same kind of record whose player moves are walk
  legs (op `0x47` on the `0xF8` channel, `C7 F8 x z mode`) - is an edge to
  its last leg's tile: `deroa`'s shaft platforms (P2[12] / P2[13] / P2[14])
  carry the walker across the walls between its rooms. A record whose only
  forks are story-flag tests is followed under the live flags: the hub
  P2[11] sends its platform to one of three rooms by the `chitei2` Rapid
  Transport switches' `0x4EF` / `0x4F0`. On that path a player snap
  (`A3 F8 x z`) is a landing as well as a walk leg: Rogue Tower's upper pads
  (`rugi` P2[40..61]) walk the party onto the pad and then snap it to the
  partner pad while `0x462` is clear, or back to the hub (86, 59) while it is
  set. `0x462` / `0x463` are not story state: no field script writes them,
  and the scene's ambient move-VM effect flips them as time passes (ext
  sub-ops `0x1C` / `0x1D`, [`move-vm-overlay-ext.md`](../subsystems/move-vm-overlay-ext.md)),
  so the pads change partner on a clock. A leg's encoded point can sit in the
  pillar beside where the platform parks the player (the hub's west leg,
  `0xB6`), so a landing in a wall cell is moved to the nearest open cell.
- a **lift** - the same kind of record whose player moves are compass legs
  (ops `0x37` / `0x41` on the `0xF8` channel, `B7 F8 d n` / `C1 F8 d n`), with
  no fork, lowering every story flag it raises - is an edge to the band tile
  plus the legs' summed displacement: each leg moves the player
  `rate * (n & 0x3F)` units along compass `d` (rate `0x80` for `0x37`, `0x40`
  for `0x41`; the axis signs are the table at `0x80073F14`, the walk kernel
  `FUN_8003774C`'s arm). `dohaty`'s stairs (P2[3..8]) join the castle's
  floors this way; without them a run that walks in from `map02` stands in
  the entry hall, a component away from P2[9] / P2[10], and P2[10]'s `0x345`
  is what the entry script spawns the closing beat P2[13] on (`0x1D4`, which
  every `station` placement waits on). A run of legs that ends inside a tile
  of where it began is a step back off a band, not a ride.
- a **clock pad** - a pad of the kinds above whose landing forks on a flag
  the scene's own ambient move-VM stagers write (`2F 1C flag` / `2F 1D flag`
  in the prescript records) rather than on story state - is an edge to each
  phase's landing, the phase the flag is not in now dearer by the wait.
  `rugi`'s prescript cycler idles until `0x594` (raised by the entry cutscene
  P2[72]), then each lap holds `0x463` for a moment and `0x462` for a
  stretch. The lap is the record's own waits (prescript record 34, `asset
  move-disasm prescript`): `WAIT 600`, fourteen `WAIT 3` with `0x463` up, then
  `0x462` up across a count-3 loop (four turns of one `WAIT 16` and four
  `WAIT 3`) and one `WAIT 16` with five `WAIT 3`, then ten `WAIT 3`. At the
  field's two-vsync step a `WAIT n` holds `n / 2 + 1` passes, so `0x462` is up
  87 passes of every 436: 174 frames of every 872 on `World::frame`, the
  count the follower times in, and clear for the other 698. The upper pads
  P2[40..61] land on their partner pad while it is down and on the hub
  (86, 59) while it is up, and the hub's own pad P2[62] lands on (86, 53),
  which is P2[40]'s tile. A plan that read only the live landing saw the hub
  as a dead end whenever it was made while `0x462` was up, and a pad tile the
  walker landed on was never entered again; the jump onto such a tile is now
  planned from the cell beside it.

  The follower times the step. It watches each clock flag's flips, keeps the
  shortest run of each phase it has seen, and steps onto the pad only while
  the wanted phase will still hold when the pad tests it (`PHASE_TEST_LEAD`:
  the walk leg onto the pad, its fade and the 80 wait frames before P2[40]'s
  `74 62 69 00`). A phase shorter than that is not planned through, so the
  hub landing is not used once `0x462`'s run is known. Rogue's fight P2[38]
  raises `0x46A`, on which the cycler parks; a clock that has not flipped for
  4000 frames is not waited on.

  A clock pad is a way across, not a beat. The continuous hand's beats pass
  leaves out a band whose every tile is such a pad and whose record raises
  no flag the world lacks: stepped on as beats, `rugi`'s twenty-two upper
  pads P2[40..=61] each cost a few thousand frames of waiting on `0x462` and
  riding, on every round of the tower's beats, and a run whose first walk to
  Rogue's band P2[38] failed spent the stretch's frame budget before it
  reached `deroa`.

  A phase's start is known only while the flag was watched. The follower
  does not look while a script runs, and every pad ride is three hundred
  frames of script, longer than `0x462` stays up: after such a gap the flag
  can read clear in a later lap than the one it was last seen clear in. So
  the start of the phase stands across a gap only when both phases have
  been timed and less than a lap has gone by since that start; otherwise
  the follower waits for the next flip it sees. A run is timed only between
  two flips with a known start, so a lap that was never watched whole is not
  measured from its pieces. Without this a walk that rode a pad every lap
  timed the clear phase at 2442 of its own frames, then 1570, where a lap
  watched whole gives 698, and stepped onto P2[44] as the phase was ending.

### The follower

- **A walk after a fight is judged afresh.** The stall test counts a frame as progress only on a new cell or a nearer one, and the route re-planned from where a fight left the walker can run back over its own cells. After a fight the walk forgets the cells it crossed and measures from where it stands: `jouinc`'s corridor to `jouind` after two fights in a row walked west round the P1[16] plug at eight units a frame and read as a stall.
- **Every fight hands the walk back under the post-load hold.** The return runs the map install's tail, and the pad is off for `0x28` vsyncs ([the post-load hold](../subsystems/field-locomotion/timed-warp.md#the-post-load-hold)): a walk pressing through it stands for 39 ticks, fewer when a heal or a repel in the field menu came first. It is retail, not a wedge; the stall test's 300-frame window clears it.
- **Cross-axis offset.** The follower leaves a cross-axis offset of a few units alone while the other axis still has ground to cover. Chasing its own overshoot flips the diagonal every frame, and along a terrace edge the side-step toward the drop is a ledge hop (`tunnela`'s corridor at (89, 79) drops the party to (89, 80), a one-way hop it cannot climb back).
- **A script that fires and changes no flag** more than a couple of dozen times on one walk makes that walk a stall. `retock` P2[26], the Mt. Letona checkpoint, turns the party back every time it is crossed without Lord Saryu's key. The count is per record as well as per park site: `jouinc`'s camera bands P2[3..57], one every three tiles of the way to `jouind`, all park at the same `pc` and op, and are distinct records, not one script firing repeatedly.
- **A script that carries the walker to a landing it has carried it to before**, leaving the same flags, is a loop after the third time, even when the flags it toggles keep the first count from building. `chitei2`'s transport rides between (98, 102) and (94, 22), each ride flipping the car's flags (met on a walk to P2[9]).
- **A ride a touch sets going.** A touch's prop record takes its first slice in the tick that posted it, so a record that spawns a ride and ends (`chitei2`'s lift P0[5], `44 56` then `21`) is over before the follower looks, and the ride is a helper context installed at the tick's end that has not stepped yet. The follower lets go of the pad for it as for any script it sets off. Pressing on through the ride, the walk landed on the far lift and touched it straight back, ten rides a stretch, until the frame budget ran out.
- **Teleports and notches.** The follower presses a teleport waypoint until the jump lands, from the waypoint's cell or the cell beside it: a lattice cell can straddle the tile edge (`conc3`'s inn exit (21, 95), whose waypoint cell is centred on the tile's west edge), and pressed toward the cell centre from beside it, the room's slanted wall slid the walker on and off the cell without ever entering the tile. It also backs out of a diagonal-wall notch where all four lattice steps read blocked. The lattice cannot say which neighbouring cell the free movement reaches, so each second the walk stays wedged it heads for the next open cell in turn: on `retona`'s stair landing at (16, 99) the nearest one lies west, and the slide toward it carries the player straight back.
- **The action button.** Held against something for a second, the follower tries the action button. In a field the tap waits for a frame the player did not move: the stall counter also counts a run step that stays inside one cell, and a tap there would stand the player still one frame in every few. A tap that opens the same talk twice on one walk without changing a flag ends the tapping for that walk: `jiji`'s inn counter (P0[8..10], the witch's "Want to stay?") opened on every tap of the walk past it, two thousand frames each, and spent a stretch's budget on the walk to P1[19]'s pickup.
  Walking its props (the default), beside an interact-class door with the probe on nothing, it first leans toward the door until the probe lands on it: a walk along the north face of `dolk`'s Lightning Gate (P0[16]) stops at the box's corner, where the probe of the walk's own facing falls past the box.
- **A notice nobody scripted.** The walk tick that drains the Incense window's last count locks the player's movement and shows a one-line panel, and the panel waits for a confirm or cancel edge (retail `FUN_801D0B90`'s zero edge and `FUN_801F1E48`; [`field-menu.md`](../subsystems/field-menu.md)). No script runs under it, so none of the pad holders the hand pages is up. The walk and the lean answer it as a player does - pad released, Cross, until it is gone (`answer_notice`).
  A walk that only held its direction stood there for good: the idle tap above used to close the panel by accident, a second into the stall, and that tap is withheld beside a person. `kor3`'s resident P1[9] stands at (18, 38) in the stair doorway, and a notice that came up within reach of the body stopped every walk through the doorway until the stretch gave up.
- **A held player is not leaning on anybody.** With the engaged bit (`+0x10 & 0x80000`) up and no script running, no press moves the player and the interact probe is shut, so a body in reach of the probes is not what stops the walk and the idle tap is not withheld for it. The stall line names the hold (`the player is held ... with no script running`).
- **Minigame cabinets.** The tap is never pressed at a minigame cabinet, a talk record that runs the minigame door-warp (`3E` with `op0 >= 100`) itself or through a record it spawns. `koin1`'s slot machines (P1[51..56]) are props the interact probe reaches but no NPC slot carries; a tap beside one on the walk to the Prize Counter (P1[5]) asked to play, the scripted-sequence hand answered, and the session sat at the slot machine. A session that lands in a minigame anyway leaves it with Start, the engine's shared minigame exit, which also closes the door-warp's round trip back to the field.
- **A script that runs on the way and changes nothing** - no flag, no cell, no scene (an examined prop with nothing to say) - leaves the route as it was rather than re-planning the walk component.
- **Walk-on bands.** Walks avoid the live walk-on bands unless one is the only way through. A band whose record's story gates shut it is walkable, and so is an inert band that only sets the camera, the view or an object's draw flags, such as `retona` P2[0] across the summit's passes and `chitei2`'s pillar bands (P2[0] / P2[1] / P2[9] / P2[10], `CC <ch> D6` alone), which once sealed a walk into the pocket east of (108..109, 115..117). A band that turns the party back (`retona` P2[24], until `0x367`) stays avoided.

A door tile whose centre is wall is aimed at through its open sub-cell, which
says the side a player steps in from (`teien`'s way down at (42..43, 29) is
entered from the corridor above). A walk-on band whose record clears a C1
latch of the target door's own record is the way in rather than a beat to
step around, and the hand crosses it first (`ropeway` P2[25] clears `0x514`,
the latch of the gate to `ropeway2`, and re-opens the door frame in front of
it). Standing on a door band whose crossing was consumed - the dispatch drops
a tile change made while a script holds the player - the hand steps off and
back on from each side.

A pad walk whose route runs out short of its goal heads straight for the
goal, except into a walk-on band that leaves the scene: the plan keeps those
clear, and once a live one closes the only corridor the goal is behind it
(`deene` P2[13] at (16..18, 23), the cutscene out to `map03`, live on some
streams by the time the hand walks to P1[12]). The walk reports no path
instead of stepping onto it, and the beat pass moves on - on those streams
the talk lay behind the band and the walk left the town without it.

### Pad beats

The pad hand's beats are the seated tier's, played as a player plays them:

- a **talk** walks up to the NPC (re-reading a routed NPC's position),
  leans toward it until the retail interact probe lands on it, presses Cross,
  pages the conversation and steps away. Talks go nearest first. A record
  that tests a box of the player's tiles before it speaks (`CD F8` at the
  cursor the talk runs from, its jumps followed) is spoken to from a tile of
  that box beside the actor, in both tiers: `rayman` P1[44..=46] stand on
  column 108 and answer only a player on column 107, and from the east side
  the talk ends on the record's `0x21` with nothing said, as in retail;
- a **walk-on** walks to an inert tile beside the band, then onto it. A band
  is often several tiles wide and boxed in on some of them (`retockin`
  P2[42], Lord Saryu's audience, spans (104..107, 50) and (107, 50) is walled
  in): when the walk finds no path to its tile, or stalls at its edge, the
  band's other tiles are tried, nearest first;
- an **examined** or **touched** prop is walked to: the hand walks to its
  seats in the seated tier's order of sides and leans in until the probe
  lands or the prop's record starts, and places the player on a seat only
  where the walk reaches none, each placement counted
  ([the shortcuts](#shortcuts)). `LEGAIA_FGL_PAD_PROPS=0` places it on every
  seat instead;
- an **object door** or a **boss stager** is walked up to and leaned on. A
  stager's fight fires on the next field step, so the walk that step belongs
  to fights it instead of fleeing it;
- before a boss, and whenever a walk sets out with the weakest member below
  four fifths of its HP (a travel leg's encounter can open on a back attack,
  a round before the party acts, and a three-monster group can catch Run
  several rounds running), the hand heals through the pause menu:
  Start, Items, Use, the first HP restorative, the weakest member, Circle
  back out. The list's hand walks every bag row, usable in the field or
  not, so the hand steps down to the restorative's row;
- still below half HP after that, in a scene that rolls encounters, with an
  Incense (`0x8A`) in the bag and its window `_DAT_8007B600` run out, the
  hand burns one: Start, Items, Use, the Incense row, Yes. The region roll
  skips while the window is open, so one use is `0x40` walk-regen ticks
  (`0x800` walking vsyncs) with no encounter, whatever the stream deals;
- leaving a scene that rolls no encounters with the weakest member still
  below half HP and nothing in the bag to heal it, the hand **rests**: it
  walks onto a live walk-on band whose partition-2 record runs the `4C 82`
  restore (a bed), or talks to an NPC whose record or a record it spawns
  does (an innkeeper; the gold gate is the record's own). In a scene that
  rolls, the walk to the bed costs what the walk out does, so it heads out.

### Budget and plan memory

A pad segment has a frame budget (`PAD_SEGMENT_FRAMES`); a segment the hand cannot finish inside it stalls with `pad frame budget (N) spent` rather than holding the run. The budget is for walking: a fight's frames come off it only past a battle allowance (`PAD_BATTLE_ALLOWANCE`), since each fight is already bounded by its own tick cap and the hand's fights are slow - `nilboa`'s Three Tunnels put each member alone against a 9500..12000 HP boss, and those three fights alone outrun the walking budget.

A plan that cannot reach its goal searches the start's whole walk component,
and a stalled walk re-plans every second, so a failed plan is remembered -
the cells it reached and the one nearest the goal, keyed by scene, goal,
avoid set and story flags - and a start inside it plans straight to that
cell. On the overworld the follower inverts the camera remap exactly (of the
eight pad directions, the one whose world bits are the step's): a rounded
rotation turns a cardinal step diagonal whenever the camera sits off an axis.
In the field it inverts the engine's own remap the same way: the held
direction nibble is rotated by the camera azimuth in eighth turns around the
eight-direction ring (`World::remap_pad_direction`, index
`((azimuth + 0x100) >> 9) & 7`), and the press is the one whose remapped bits
are the step's. On an axis-aligned camera that is the quarter-turn mapping;
on a diagonal one a quarter-turn rounding pressed a cardinal for a diagonal.

The follower walks the planned cells in order, and a slide that leaves the
player a cell or two off the route rejoins it at the nearest route cell
rather than re-planning. That rejoin can leave a route head the follower
cannot press toward: the player's own cell (aimed at its own centre, nothing
is left past the dead band) or a cell one diagonal step away (a diagonal
pressed into a wall corner pins the player). The walk onto `nilboa`'s Koru
ledge (P2[20]) stalls that way at (12634, 13762) aiming at (12608, 13792),
and a re-plan from the stall reaches the band. Every form of that remedy
tried moved measured stretches: inserting the open corner cell or dropping
the head on every frame cost two seeded segments their pad tier and
stranded a continuous run in `ropeway`, and re-planning on the stall alone
sent the Three Tunnels' walks down a costlier way that spent a dozen
Healing Berries before the Delilas duels, which then lost on every stream.
A walk across a teleport maze has the opposite failure: a fresh plan from
every cell the walker is carried to chooses between routes of nearly equal
cost from wherever it stands, and the walk can alternate between them for
good (`taiku`'s escape, [route notes](#overworld-and-dungeon-joins)). The
continuous hand commits to a plan that crosses two or more jumps: off the
route it plans only to the route's next jump and rides the rest as planned,
and a jump aimed at three times without landing on the route drops the
commitment. A ride through an object door counts as taken once the walker
stands within two tiles of its landing, whether or not on the cell the plan
named: the ride's walk-off can leave it a cell or two off the plan, and
aimed at again the ride is behind the walker. A band teleport does not
count that way, since it sets the walker where its record says, and one
that set it elsewhere refused the route (`nilboa`'s split-party bands send
the wrong member back). `tower`'s lift at (32, 41) lands on (32, 14),
and the leg back to (32, 41) took the rapid lift down to (14, 70) and the
circuit of lifts round to (32, 41) again, lap after lap, until the
stretch's budget ran out on the way to Sky Gardens.

The follower keeps the plain rejoin, and the remedy sits in the beats pass
instead, scoped to the one shape: when the walk onto a band whose record
stages a fight stalls up to three tiles short (two for every other band),
the continuous hand, outside a split party, tries the band's other tiles,
and P2[20] is entered from its south side. The Three Tunnels' walks and
the duels after them are left as they were.

### Overworld diagonals

On the overworld the pad tier walks diagonals **through tile corners**. The
encounter step is a change of 128-unit tile, and a change of one tile on both
axes at once is one step: `FUN_801D9E1C` caches the tile and reads a region
only when the new one differs by at most one on each axis (`slti 0x2` at
`0x801D9EF0` / `0x801D9F08`). The lattice's four-way staircase pays two steps
for every diagonal tile it gains, so a kingdom crossing drains the counter
about twice as fast as a player cutting corners does - the difference between
two fights and three for a lone member walking out of a dungeon worn down.
The tile route is eight-connected over tiles whose four wall sub-cells are
open (a diagonal also needs both tiles whose corner it cuts), one step per
move, to the open tile nearest the goal; the lattice finishes from there and
takes over outright when the route presses without moving. A diagonal is held
only once both axes are the same number of 2-unit sub-steps from their tile
edge, so both edges fall in one sub-step. Until then the farther axis walks
alone, tapping when close: a released pad zeroes the overworld walk carry, so
the next pressed tick commits exactly one sub-step.

### Crossing scenes

A door whose walk component the start cannot reach is tried through a
**crossing scene**: a scene the current one has a door to and a door back
from, entered and left by its reachable door farthest from where the player
came in. The crossing to take is read off the lattice first: with every door
tile a boundary, the scene splits into walk components, and a crossing joins
the component its door touches to the components holding the entry tiles of
its own `0x3F`s back (a town with two gates has two landings). Only the
partition-2 door records' `0x3F`s count as landings: those are the exits a
walk-on band or a played beat leaves by, and a talk record's `0x3F` is that
conversation's own exit on its own story gate. `dolk2` P1[47], the castle's
old machine, lands on `map01` `(65, 50)`; read as a landing, it made `dolk2`
the way to `vell`'s side while both of `dolk2`'s gate bands land where the
party came in, and the planner spent its crossings there. The playthrough
drains `suimon` instead (`0x27B` is set, P1[47]'s other write `0x17D` is
not, in every card save from `PRO-01` on). A
breadth-first search over those joins names the first crossing of the
shortest chain to the component of the wanted door, and the chain is walked
one round trip at a time, re-planned from each landing. Leaving the crossing,
the hand prefers the door whose own record lands on the planned side, and
takes any door when that one is out of reach. A crossing that
returns to the same side is taken once more with its own beats played first,
and after that it is left out of the plan: which side it delivers to is story
state the lattice cannot see (`suimon`'s two chambers join only once its water
gate is drained). Candidates the lattice cannot place are still tried in
turn behind the planned one. An arrival script that carries the party
straight back out counts as a round trip, landing and all. A detour that ends
in a third scene leaves the player on another side of the scene it set out
from, and a further detour is taken from there (up to three per hop): from
`rim_elm_restored`, `rikuroa` turns the party away and the walk out lands by
`cave01`, on the side of `map01` that holds `keikoku`'s west mouth.

## How fights are played

A battle is fought through the command ring, one pad edge at a time, by a fighter shaped like a player.

### The fighter's turn

For each member, in order of priority:

1. **Revive.** A member who is down gets a revive.
2. **Heal.** A member in danger gets a heal: a party heal when two or more are in danger, else the smallest single heal that lifts the worst-off member clear (in a solo duel, clear after the foe's next round too - see [Guards and boss reads](#guards-and-boss-reads)), aimed at that member. Heals the round's earlier members already committed count as landed, so two members never spend their turns on one wound.
3. **Cast.** Otherwise a member with an affordable damaging Seru spell casts the strongest one. A command ring that answers Magic by reopening itself (a fight whose special word forbids the Ra-Seru chip, or a caster with no spell session) is asked for two seconds and then not again that battle.
4. **Attack.** Otherwise it attacks through `Command`, entering the longest art its command pool pays for and spending the rest on plain directions. Whether a matched art fires is the queue builder's call, out of the Spirit gauge. The plan runs up to nine commands, the length of each character's Miracle Art. A member with all three limbs rotted (`+0x16E & 0x38`) takes the Spirit stance instead: the ring refuses its Attack arm (`FUN_801D0748`, `0x801D1560`) and stays up, and a fighter that kept pressing it left Sol's fights against monster 120 unresolved. The finishing blow is no exception: a fully rotted member passes on it.

   One or two rotted limbs leave the entry open but refuse their own directions (Left for `0x08`, Right for `0x10`, Up and Down for `0x20`; `rot_blocks`, `0x801D1E60..0x801D1F7C`), so the plan keeps to the open ones: a plan through a rotted arm waited on a Left that never landed, and a `jouinc` fight after a party-wide Rot ran out its budget with the entry half typed.

A plain string goes where it can land. A party swing whose power byte cannot reach the target's record `+0x1E` class misses outright (`FUN_801EC3E4`, `0x801EC488..0x801EC554`, [the limb-vs-height miss](../subsystems/battle-formulas.md#the-limb-vs-height-miss)), and the action ends with the swing: a class-2 foe takes nothing from a whole string of Low. Retail shows the "Miss" a player reads off the first swing; the hand reads the class it stands for and strings High there, Low everywhere else (`plain_order`). Zora and `taiku`'s monsters 112 and 91 are class 2, and a hand keeping its Spirit typed nine Low into Zora for 0 damage, every time.

A member is **in danger** when it is standing and either:

- under 45% of its HP - three fifths against a boss of eight times the party's largest HP or more, whose party-wide hit is unseen until it lands; or
- unable to take another loss the size of the biggest it took this battle between two of the party's command windows. That is a round, not a hit: a fast foe acts twice in one, and a cast lands its flurry and its burst as separate HP writes.

### Random encounters

A random encounter that interrupts a pad-tier walk is fled (the round prompt's Run), unless the fight forbids running. So is one the region roll raises while a script carries the party across a rolling region - the tick's step moved the region counter with no scripted formation armed (`jouinb` P2[6], the rapids, rolls several on one ride).

- After two failed runs with nothing to heal with, against foes whose combined max HP is at most four times the party's, the hand fights instead. A lone chapter-1 Vahn on `map01` can fail to flee a pair of 99 HP monsters six rounds running.
- A member in danger is healed before the run, unless the foes' last round took half or more of what the party still holds: a heal does not win that race, and the run is the better draw.

The foe row of a `[battle]` line lists every seated monster, and it can grow during a fight: a Green Slime's Divide seats a clone behind the monsters already there ([`cast-module.md`](../subsystems/cast-module.md), `World::apply_glare_divide_split`), up to the five monster seats. A two-monster `map01` formation that ends as `mobs[0/76 0/69 69/69 69/69]` is the Gobu Gobu and the first slime dead and two clones standing, not a second formation.

### Guards and boss reads

A foe that winds up is guarded against the turn its blow lands: a
capture-class charge body (Xain's Bull Charge, PROT 0953) sets its caster's
ability latch (`0x801C8FE0`) and deals nothing, and the next cast through the
body is the party-wide Terio Punch (power `0x274`), which reaches about 900
on each member of a party in the 800s. A talk whose record, or a record it
spawns, stages a fight is walked into at full strength, as a stager is.

The fighter also reads a boss's cadence the way a player does. It keeps each
round's total party HP loss, and when the last four rounds went heavy, quiet,
heavy, quiet (no two heavy rounds back to back all battle), the coming round
is the heavy one: a member whose HP, once the round's committed heals land,
the guard's halving lets live through it takes Spirit instead of attacking
(Rogue alternates Element Change with a party-wide hit, off its picker's
round parity). A cycle of three reads the same way over six rounds - heavy,
quiet, quiet, heavy, quiet, quiet - and guards the round after the second
quiet one: Dohati (`dohaty` P2[10]) breathes on the whole party every third
round, about 780 a member, and the party met its second breath at a fifth of
its HP. A foe on any other cycle gets no guard on cadence, but once a
party-wide hit has taken two fifths of a member or more (Van Saryu's
Earthquake), a member that hit would drop and the guard would not takes
Spirit, ahead of healing itself when no ally is worse off; not on the round
after a heavy one from a foe that has never hit hard twice running, never
against a foe that telegraphs its hit with a charge latch, and not again on
the round after a stance that met no party-wide hit. Gaza's second fight
(`korb3` P2[2]) lands its party-wide hit about every third round, and all
three members held the stance three rounds running at half their HP, healing
nothing and dealing nothing, until its single hits had worn them under the
band.

The cadence read needs four rounds, and Rogue (`rugi` P2[38], 28200 HP) does
not always leave them: its first party-wide hit, on the second stretch, takes
about 1700 from members holding 1560..1802, and when it drops two of the three
the party revives one at a quarter of its HP per quiet round into the next
hit, which drops it again. A lost attempt is therefore remembered: when a boss
wipes the party and its round history (the stretch the wipe ended included)
shows party-wide hits on every other stretch, on one parity, never two in a
row, the reload guards that boss's heavy stretches from the first one, sizing
the threat by the hit it learned. Only a reload of the same segment against
the same boss uses it; a fight the hand wins first time is played exactly as
before.

Songi in `noaru` (P2[30], `3E FF 04`, formation F4, monster 179, 48000 HP)
is a real fight, not a scripted loss. The band raises no scripted-loss latch
(system flag `0`) before the battle op, and the party that "wipes" at 1 HP
apiece is the annihilated arm's unconditional floor
([battle-round-loop.md](../subsystems/battle-round-loop.md)), so the loss is
a game over and the band, its C1 gate `0x448` raised on the way in, spawns
again on the reload. Songi hits one member a round for 1260..2380 and never
the party at once. Against members of 2258..2681 HP that keeps two of the
three turns on Healing Flowers most rounds, and the arts the hand types deal
about 900..1400 a round, so most attempts lose the race with 15000..35000
left. The same spell is not the same hit from every caster: Slippery (`0x92`)
took 3171 off Songi from Gala and 862 from Vahn, and Gala's party-heal
reserve keeps her from casting it a second time. The gap is the formula's
([battle-formulas.md](../subsystems/battle-formulas.md#scale---fun_801dd864-and-the-element-matrix)):
Gala held Slippery at magic level 7 and Vahn at 3, which scales the attacker
roll by 1.75 and 1.25 before the defender roll is subtracted, so a common
roll of about 4600 against a defence of about 4900 gives 3171 and 862.
A cast that spends its MP and takes nothing off the foes is a measurement
too: the round's command window records a zero for that caster and spell
(`unlanded_cast`), so the Magic row stops scoring it at its estimate. The
zero is kept out of the ratio that scales the caster's unmeasured spells,
and is not recorded in a round where a foe lost HP that no seat could be
credited with.
Treating a single-target hit within a quarter of a member's HP as one no heal
outlasts did not change the outcome on two streams.

The party was the difference. At `noaru` the run stood at level 40 (HP
2258..2681) against the retail anchor's 31, but the retail party reached
Biron's castle at 50..53, so it fought Songi well past 40, and the run's
level target for these stretches was empty (above). Trained to 49 on the
way, the run beats Songi on the first attempt on both streams. The retail
party also carries about twenty Seru spells a member to the run's five to
ten.

Koru (`nilboa` P2[20], monster `0xB6`, 20000 HP) is a race. Its pick arm casts by the
battle-mode counter - `0xA2`, `0xA3`, `0xA4`, `0xA5` on modes `0..=3`, then
Dead End Crisis (`0xA1`), which in this fight writes a flat 9999 to every
party seat - and the scene runs it with no scripted-loss latch, so the party
must deal 20000 inside five rounds while each round's cast takes 500..700 off
one member. The hand fights it without heal turns (`racing_a_finisher`), and
spends a turn on a heal only when a Miracle typist would not live through
Koru's biggest hit so far, never on the finisher's own round. A seated beat
whose band stages a fight tops a party not near full up first, as the pad walk
does, and both passes reload a boss wipe with a fresh hand up to
`PAD_WIPE_ATTEMPTS` times.

The race is won on Spirit as much as on damage. A Miracle Art's price is 99 AP
(`11 x 9`, ordinal 0 of the bank's walk) and the queue builder asks for it in
the walk (`FUN_801EED1C`, [`arts-command-gauge.md`](../subsystems/arts-command-gauge.md#what-an-art-costs-in-ap)): typed short of 99, the walk ends and all nine arrows
stay plain swings. A member earns about a hundred over the race, `+8` an action
and a third of the gauge for a hit of a quarter of its HP, so no member types one
every round. Measured against Koru at level 32: a Miracle about 2600..4500, a Super
(54 AP) about 1200, nine plain presses of Low about 1000..1750 for no AP at all.
So the hand:

- Reads the gauge before typing (`spirit_pays`, the builder's own gate over `legaia_art::tokenize_bank_gated`). No fight's plan names an art the gauge cannot pay, and a plain swing goes Low, the command with the largest power scalar (`0x801F64EC`: Left 12, Right 18, High 20, Low 22). Low beats the arm for Vahn by 1750 to 1050 and draws level for Noa.
- Saves its AP in a race: a member whose pool can type the Miracle swings until 99 is up. A member whose pool never can has nothing to save for, so Gala's Spirit buys Arts, about 1000 from five presses against 480 from plain swings.
- Plans each member's turn over the rounds the finisher leaves
  ([`fight_race.rs`](../../crates/engine-shell/tests/full_game_ladder/fight_race.rs),
  `race_choice`). At its command window a member's options are Attack (the
  Miracle where the pool and the gauge pay for it, else the presses the pool
  pays for), a cast of a damage spell the MP pays for, a Fury Boost, an MP
  drink, the Spirit stance and the Point Card. The planner walks every sequence
  of them to the finisher, carrying the pool (a boost raises every later round's
  to `base * 7 / 5 + 8`), the gauge (`+8` an action, `+0x20` the stance, about a
  tenth a round from Koru's hits) and the MP from turn to turn, and takes the
  first step of the sequence that deals the most; the finisher's own round
  counts a quarter, since it is the party's only when it acts ahead of
  Koru. A Power Elixir handed to another member is weighed against a fifth of
  that member's strikes after this round. So a boost is taken on whichever turn
  the rounds it leaves repay it, and a cast is priced on the casts the MP will
  really pay for. The rule it replaces took the boost only on the opening turn,
  against five casts of a catalog estimate: Noa at AGL 207 with three Fury
  Boosts in the bag cast Kemaro (about 950 a cast, two casts of MP) every turn
  and never typed her Miracle, and the race was lost twelve times running by
  500..4100 HP.
- Measures what it plans with (`RACE_SEEN`): each race action records its damage per member and kind (the Miracle, one press of any other entry, each spell), the kill's capped hit excepted, and the record outlasts the attempt. Until a kind is measured a spell is priced at the middle of its own roll through the port's kernels (`FUN_801DD0AC`'s summon branch, the scale `FUN_801DD864`, the finisher `FUN_801DDB30`), a Miracle at sixteen times the member's attack and a press at seven tenths of it. The catalog estimate a level-9 Kemaro was priced at overstated it three times over.
- Ramps the typist. Each Power Elixir ramps the attack scalars again
  ([`item-effect-table.md`](../formats/item-effect-table.md#stat-up--buff-items-class-567)),
  and an Arts hit is `Offense - Defense`, so two ramps took Vahn's Miracle from
  about 3100 to 7000 and four to 10700. The planner hands them out in the
  opening rounds and the boosted typist's Miracles carry the race: from the save
  the twelve losses were dealt (the run's own `nivora_late`), the race is won on
  its first attempt with Koru at about 6000 entering the fourth round and dead
  in it, on each of six dealt streams but one, where it fell in the fifth; the
  hand it replaces lost all twelve attempts on each stream. From four other
  runs' saves on six streams each, the kill comes in the fourth round on all of
  them, where that hand left it to the finisher's round on a third.
- Strikes with the Point Card, `min(bank, 9999)` off the shop-points bank ([`item-effect-table.md`](../formats/item-effect-table.md)), as one of those options; outside a race the card is taken whenever its strike beats the member's own turn (`wanted_point_card`, any fight that forbids running).
- Grows a Miracle wearer into a typist at the door of a race (`pad_grow_for_race`): one within 8 AGL of the 188 a Fury Boost needs for nine presses walks the scene's encounters before the hand dresses, since the dress plan reads who types, and after a lost race one within 12 (about three levels). A dealt run met Koru with Vahn at AGL 185 and lost twelve times with Noa typing alone. A placed run met it with Vahn at 179, a caster, and its stretch took 1/9/5/7 reloads on four dealt streams from its own save, 0/2/0/6 grown from twelve off; grown from twelve off before the first race as well, the default stream, which wins it ungrown, took 2/0/4 reloads on three dealt streams from its own save where it took none. A wearer further off (Gala at 172) is left a caster.
  The growing keeps a third of the stretch's budget for the race, and that reserve bounds each outing as well as the start of one: an outing walks against a deadline a third short of the stretch's, and reaching it ends the growing, not the stretch. Two outings begun with the reserve in hand once spent all of `nivora_late -> zora_castle` on `nilboa`'s 6700-frame legs (dealt stream 13).
  Nor is an outing begun with the bag at its heal reserve (three heals a member): Koru's door has no bed or keeper behind it, and outings that spent the last restorative opened the race with the weakest member at 3 per mille and 1 MP, five reloads running (dealt stream 10).
  Its outings fight what they meet, as training does, though the walk is a boss's lead-in, where every other walk runs: a fled fight earns no EXP, and an outing that fled every encounter at Koru's door (Gala at AGL 181, walked props, dealt stream 15) spent the bag and the MP on fights it ran from and met the race at a third of its HP, twelve times.
- Dresses at the door of a race (`race_goods_plan`, `race_ahead`): at the beat whose staged formation row seats Koru in the scene's formation table, or the beat a race was lost at (`RACE_LOST`). Met in the Goods the run chose, the race was lost on every dealt stream's first attempt, Koru at 2184..6684 of 20000 when Dead End Crisis landed.
  Dressed, each member who can type a Miracle under a Fury Boost takes Maximum AP, AP Used Down, ATK Boost, Arts Power and the AP Boosts from the bag and from whoever cannot, keeping any AGL Boost, which is what pays for the nine presses (Vahn 169 without it, 202 with it, at retail's level 25). AP Used Down makes Vahn's Miracle 45 AP, which is two or three in the race where an undressed run has one.
- Walks in charged at the door of a race against a timed finisher (`pad_charge_for_race`, `race_ahead`), the first attempt included. The gauge carries between fights through the record's AP cell, so where the scene rolls encounters the hand walks them first, taking the Spirit stance (`+0x20` a turn) until every typist holds 99, with no art spending what the turns earn. A party that walks into Koru off the duels holds 30..60 AP, and in a race that is the difference between a Miracle in the first round and one in the third. The stance deals nothing and costs no MP, so a charging party flees past half its HP, starts each outing healed, and meets the boss healed, by the casters' spells where the bag runs short.
  Charged only after a lost race, the reload went in behind the growing (above), whose fights spent the MP; gated on half the MP, the charge was then skipped, and the reload met Koru with its typists at ten to twenty AP and lost again, three to eight times running from some of the run's own saves. A charge with no restorative left met it at half its HP and left it at 682. From three `nivora_late` saves of the run's own on eight dealt streams each, the race took 21 attempts past the first charged only on a reload, and 6 charged from the first, at any MP, and healed after the growing and the charge.
  A boss above 15000 HP is a race too for what its typists save in the fight (`long_boss`), but takes no walk ([arriving at a boss](#arriving-at-a-boss)).

A status that takes a member out of the fight is cured ahead of a heal
(`wanted_cure_item`). Zora's Glare turns a member to stone: Stone lasts the
battle, its member deals nothing, and the `0x5A` wipe scan counts it as down, so
a party can wipe with two statues holding near-full HP and Medicine in the bag.
Medicine's class-3 arm stores the whole status word (`FUN_800402F4`,
`0x80040E64..`), and the member comes back with the HP it was Stoned at, which
beats any revive. The heal arm goes first only while a standing member sits
within one party-wide hit of death. A member down at 0 HP takes no cure even
when its status word still shows every limb rotted: the item window's target
step refuses the confirm on it, and a hand that kept pressing Cross there held
a `concnow` fight (monsters 121 and 130) to its tick cap.

Against a boss a member's first attack is its Arts string, and a cast after that
has to beat what the string took (`arts_measured_first`, `wanted_spell`). The MP
is the party's Spoons, and Gala's Gola Gola took about 550 off Zora for 40 MP
where her five presses took about 620 for none. Measured at level 33 against
Zora: Vahn's Miracle about 2900, Noa's about 2200, Gala's Kemaro about 2000 and
Nova about 1100. A race keeps its own sum (`race_choice`).

One boss's tell is its shield. Monster `0xB4` (the `chitei2` P2[13] fight)
opens behind a Mystic Shield that halves every hit on it, and its pick arm
(`FUN_801E9FD4`, `monster_ai::decide`) rolls Evil Seru Magic (`0xAD`) one time
in three only once the shield is down (at half HP), on the odd values of the
per-round battle-mode counter, and while it holds the 255 MP the cast spends.
The cast lands a flurry and a burst that together take about 1900 from each
member of the anchor's lv30 party - more than any member holds - and about
half that in the Spirit stance. So once the shield has dropped, on the rounds
the cast can come, every member above 55% of its HP takes Spirit; the others
are the heal arm's, and the even rounds are the party's to act on.

The evolved Cort (monster `0xB5`, `jouine` P2[5]'s fight) tells its heavy
cast the same way a capture body does. Its pick arm casts Ultra Charge
(`0xA5`) on itself one turn in four while it holds 200 MP and counts the phase
word `DAT_801C8FE4` up; its next turn counts the word down and casts `0xB4` on
the whole party, about 3100 a member at level 53, more than Noa's whole bar.
On a round the word is up, a member the stance lets live takes Spirit when the
cast, unguarded, would leave it under the boss heal line with an eighth's margin
(`wants_cort_guard`; before the cast has landed once, every member above a
quarter of its bar). A member left under the line spends its next turn on a
heal, so the stance costs no turn it would have swung, and the cast's share
swings by a fifth between members and casts: read against the 2508 the last cast
took, a full 3168-HP Noa swung into a cast of 3123 and stood at 45. Read as a
plain cadence, the charge was invisible: Noa took the cast at full HP and fell
to it on every charge, and the three Phoenixes the run carries in were spent
by the third. Its other party-wide cast, `0xB6` (255 MP, about 2400 a
member, on odd battle-mode rounds below half HP), comes unannounced and is
the heal arm's.

The shield also stops every plain swing whoever swings it (`FUN_801EC3E4`,
`0x801ECA84..0x801ECAF8`, a clip below `0x10`), and an art passes at half damage.
A member keeping its Spirit for the Miracle (`long_boss`) would otherwise type
nine plain presses for nothing, so behind the shield it takes the stance until
the gauge pays (`wants_miracle_stance`): `+0x20` a turn where a swung action
earns `+8`, and half of the foe's round.

Against any boss the stance also buys the Miracle's pool (`charges_miracle`).
Nine presses cost 270 AP at 30 each, and a level-32 Vahn holds 198. The round
after a Spirit turn opens on `base * 7 / 5 + 8`, at most 288
([the round AGL restore](../subsystems/battle-formulas.md#per-round-agl-restore-fun_801d88cc)),
which pays. So a member whose own pool is short takes the stance one turn and
types the Miracle the next, when the gauge will hold its price and it takes more
than two strings would: Vahn's took about 2200 off Zora where a string took 500,
and the stance halves the round it is held through. From one `zora_castle` save
on 24 deals, the fight against her went from 17.6 rounds, 44 members downed and
one loss to 12.5 rounds, 11 downed and none. A Fury Boost, the Mystic Shield, the solo
duels and the race against Koru keep their own rules.

The three Delilas duels (`nilboa`: Che against Gala, Lu against Noa, Gi against Vahn) are one member alone against a foe of
about six times its HP, fought out of one bag. The fight is retail's. Each sibling casts its special on every third round
(`FUN_801E9FD4`, `0x801EB7C0..0x801EB81C`), its swings take retail's rolls, and the pick, the block, the hit, the special,
the turn order, the items and the Spirit account all run beside the retail bytes in
[the kernel differential](retail-kernel-differential.md). What follows from the rolls is what the hand plays on
([`fight_duel.rs`](../../crates/engine-shell/tests/full_game_ladder/fight_duel.rs), `duel_choice`):

- **The special is met in the stance.** Unguarded, Megaton Press takes a full Gala's whole bar; guarded, about 380.
- **Defence buys nothing.** The siblings' swings sit under the member's defence, where the
  [underdog rewrite](../subsystems/battle-formulas.md#underdog-rewrite-chip-floor-and-cap) sizes a hit off the swing's own
  roll. Two more Shield Elixirs on Gala left Che's rounds at 112..428, as they were, and cost two turns. Attack is the ramp
  worth a turn. More than one Speed ramp made the duels longer and no safer.
- **An open turn needs HP for what comes before the next heal.** A heal can land behind the foe's own swing. So ahead of the
  special the member keeps this round's worst, the guarded special and a mean round; behind it, two of the worst, with a
  tenth of its bar over in both. The figures are the battle's own, over a prior until it has shown four open rounds.
- **A heal has to gain on the round it costs**, by an eighth of the bar. Spoon goes ahead of the bag. A bag down to Healing
  Leaves (200) is no heal: Vahn ate them at 160 a round until Gi's specials finished him, with 306 MP unspent.
- **Spells count.** A sibling can block a whole string on its first beat and never a spell, and each duellist walks in with
  150..350 MP. The turn goes on whichever is worth most: a Miracle, the entry, a spell, or the Point Card. A spell is priced
  through the port's own kernels, as in a race (Zenoir read 1003 on Che and took 973..1044), an entry by the mean of what it
  has taken, blocked strings included. A typist keeps its Spirit for the Miracle (about 1700 for 99 AP) and swings nine Low
  for nothing (about 800) between them.
- **The Point Card waits its turn.** Struck with on sight, ahead of the stance, the heals and the drinks, its 1200 off Lu
  pushed the Fury Boost and the Wonder Elixir back a cycle. The hand then read three rounds without a dent as a stalled duel
  and stopped healing: Noa fell in the seventh round on three attempts running.

Under `LEGAIA_FGL_TRACE` each turn prints a `[duel]` line with the choice, the costs it stood on and what each kind of turn
has taken. Any other solo duel alternates a Spirit round with an Arts round, and holds the stance below five eighths of the
member's HP or within three twentieths again of the foe's worst round.

A duel's heal is sized by the round it has to outlast, in any solo duel: it must leave the member clear of the line after
another round the size of the foe's worst so far, and when no item does that it is the largest in the bag. A Healing Leaf's
200 a round into 300..700 keeps a lone member alive and never attacking.

The rest is the same for every duellist:

- **Every heal is a single heal.** For a lone member a party heal (a
  Healing Fruit, all-party) restores the same as a single one, and it is on
  the heal arm's list.
- **The first duellist wears the bag's best Goods.** The upkeep only fills
  an empty Goods slot, so a run keeps on whatever its first chests held: the
  continuous run met Che with Gala in a Rot Guard and AP Boost 1 while the
  bag held a Power Ring, a War Soul and a Life Ring. Before the walk onto
  the duel band (and before any staged fight of the stretch to
  `nivora_late`), Gala trades his least wanted worn accessory for the bag's
  most wanted one he does not already wear, while the bag holds one worth
  more (the upkeep's own ranking of passives), and fights Che with ATK
  +20%, Arts Power and Max HP +10% (1891 to 2080). Only Gala: Che's duel is
  the one the bag runs out on, and Noa's and Vahn's are won out of an empty
  bag. An element guard stays on, since the damage finisher halves a monster
  special of the guarded element
  ([`battle-formulas.md`](../subsystems/battle-formulas.md#finisher---fun_801ddb30)):
  a dress that took Noa's Wind Guard and Vahn's Fire Guard off lost Lu's
  duel six times on one stream. What came off goes back on before the first
  staged fight past the duels: Koru and the road to Zora are met in the
  Goods the run chose for itself; a party that kept the dress lost Cort
  (`chitei2`) six times on two streams.
- **Elixirs first, one turn each.** Before its first Arts round the member
  drinks the one-battle Elixirs whose ramp it lacks - attack and speed, and
  defence outside the Delilas duels - taking first the one that covers the most of them: a Wonder Elixir (all
  four stats) is the three single-stat ramps for one turn of the foe's
  swings instead of three. Each ramp is drunk once, though a repeat
  compounds as in retail ([`item-effect-table.md`](../formats/item-effect-table.md#stat-up--buff-items-class-567)):
  a turn spent on a second ramp is a turn of the foe's swings with no Arts
  in it. A member whose Miracle string the
  boosted pool pays for drinks a Fury Boost first, and the Elixirs after
  it: with the boost taken, the arm once handed the member none, and Vahn
  fought Lu Delilas out of a bag of five Shield, five Power and two Wonder
  Elixirs and lost with Lu at about 2000. Resumed from that stream's own
  `nivora` save on four dealt streams, the duels' stretch took 0/0/0/0
  reloads where it took 8/1/1/1. Outside a duel the
  Fury Boost and the attack Elixir wait for a foe of ten times the party's
  largest HP, or for a race against a timed finisher (Koru) whatever that
  HP is: Koru's 20000 is ten times a 1891-HP Gala but not a 2080-HP one in
  a Life Ring, and a party that measured the race by HP alone typed short
  strings into it and lost six times.
- **The duellist walks in full.** At the door of a staged fight on the
  stretch to `nivora_late` the hand tops a party under nineteen twentieths
  up to full from the bag, whatever reserve the walk was holding for the
  boss: Che's duel is about thirty rounds out of one member's HP, and a Gala
  met at 1305 of 1818 (the road had spent his HP, and the bag sat at its
  boss reserve) fell with 470 of Che's 12000 left.
- **A kill waits a round it might come second in.** The finishing blow goes ahead of every heal and drink, but not into a
  special, and not with the member at the foe's worst round or under: the foe can act first, and a duellist has nobody
  behind it. A string that deals nothing there is the sibling's block, retail's rule
  ([block roll](../subsystems/battle-formulas.md#block-roll)): traced under `LEGAIA_DIAG_BLOCKS`, a twelve-hit string on
  Che lands one beat (`106`) between two granted blocks and their holds.

The spell heal is not only a duel's. In a party fight that forbids running,
a caster with an affordable group heal casts it (Spoon restores ~1150 on
each of three members, Orb ~700) for any member under the line once the bag
holds no restorative - Gaza's second fight (`korb3` P2[2]) ran the bag dry
with every member's Spoon unspent - and ahead of the bag and of the Spirit
stance whenever two members are under it. The line there is three fifths of
the member's HP or the foe's party-wide hit with a quarter's margin,
whichever is higher: Zora (`taiku` P2[19]) hits all three for ~1150 a
round, two thirds of Noa's HP. One group heal a round is counted as landed
for the members after its caster, with the same backup rule as the items
below. A member whose spell list holds no damage spell still opens the
Magic window for its heal: the window's "nothing to cast" is remembered per
battle for damage spells only.

The MP for those heals is kept. Against a boss, a member that knows a group
heal casts damage spells only out of the MP above two casts of it; and on
the way to a boss a staged fight short of one is cast at only out of the
upper half of the pool, like a random encounter (`taiku`'s P1[2] fight
otherwise took Vahn from 197 MP to 24 two rooms before Zora). The field
upkeep keeps it too: on the way to a boss and at its door a dry bag does not
turn into field casts out of the whole pool (four door casts took Vahn from
197 to 17 before Zora), and the road leaves the bag's last three heals a
member for the boss (`son`'s nineteen Healing Berries were drunk on
`taiku`'s road). The shop buys one MP restorative a member, the best MP per
gold on the counter, right after those three heals.

The heals follow the bag. A second member backs up a committed heal while
someone stands within one party-wide hit of death (turn order is drawn per
round, so the first may act after the foe), but never with the same item
when the bag holds fewer than ten, and never on the member the first single
heal or revive is already for. A walk in a scene with a live fight-staging
band (`jagaroom` P2[9]) starts at full strength too, since the route to
another beat can cross the band.

The heals go to the light hitter. In a boss fight with allies, a member
leaves the round's heal - an item, or the group heal spell - to a member
still to commit whose turn is worth under two thirds of its own
(`heal_delegated`, `expected_turn`): the most a damage kind of its took this
battle, or, where it has measured nothing, its Miracle where the pool and
the gauge pay for it, else the presses the pool pays for. Read off what each
member had taken alone, a member that healed every round measured nothing
and was always the party's weakest swing: Vahn, Fury-boosted for his
Miracle, spent all of one stream's Zora fight (`taiku` P2[19]) on Spoons and
items while Gala swung for about 600, and the fight ran 25 rounds with three
members falling. Delegated, the same saves clear Zora in 8..14 rounds.

### Tick caps

A fight runs at least 60 000 ticks and goes on past that while a foe's HP is still dropping, up to 600 000. It is unresolved only once 36 000 ticks pass with no foe losing HP (`BATTLE_TICKS`, `BATTLE_STALL_TICKS`, `BATTLE_TICKS_CAP`).

## Input conventions in both passes

- **Every press goes through the hosts' pad gate** (`HostPad::host_pad`, on `BootSession::world_holds_field_pad`). The play window and the browser page hand the field a neutral pad while a narration crawl or a title card is up (`BootSession::claim_tick`), and the hand does the same, so a surface that eats the pad on a real host stalls the ladder too. A hand that wrote the world's pad directly passed `uru` `P2[36]` while players could not: a card left up over Gala's waking box held the pad neutral under it ([cutscene.md](../subsystems/cutscene/narration.md#inline-narration-format)). With that fix reverted, the gated run parks on the box (`dialogue at helper pc=0x0BF1`). `LEGAIA_FGL_RAW_PAD=1` restores the direct write for bisecting.
- **The opening is watched, not skipped.** Once the opening chain arms its intro hand-off (`PROLOGUE_HANDOFF_FLAG`, retail `FUN_801D1344`), a held Select ends the opening on both play hosts (`world::prologue_skip_held`, read by `claim_tick` ahead of the neutral-pad rule, `TickOwner::PrologueSkip`). The hand never holds Select and presses no Cross while the hand-off is armed, so the run plays the whole chain at the narration's own pace. `LEGAIA_FGL_SKIP_OPENING=1` lets the presses through, and the gate takes the hand-off on the first Cross, a ladder shortcut standing in for the hosts' Select.
- **Scripted sequences** get Cross on a press-2-release-14 duty cycle - and nothing while no script holds the frame. A Cross then is a talk: a seat on `rayman`'s `tunnelb` door beside the gate guard opens his talk on the frame the walk-on band is due.
- **The naming prompt's Yes/No confirm** gets Up first (it opens on No).
- **A menu press waits out the field pad hold** (`_DAT_8007B6B4`): every map install seats `0x28` frames of it (`FUN_8003ADAC`), the field-back load after each fight included, and a conversation's release `0x10` (`FUN_80039B7C`). The player tick skips the pad controller and its menu accept while it drains, so a Start sent into it is lost; the heal and dress passes after a fight press only once it is out.
- **A press into an open menu waits for its windows to land** (`BootSession::field_menu_settled`): every menu screen reads nothing while a window slides, thirteen frames after a press that changes the screen ([field-menu.md](../subsystems/field-menu.md#the-window-slide-input-lock)), and the headless session runs that lock as the play hosts do. A heal pass that pressed into it read its own dropped Cross as an Items screen with nothing to use.
- **An all-party restorative** (Healing Bloom, Magic Fruit) is confirmed on its party-wide confirm, which picks no row.
- **A talk between boxes gets no Cross.** Nothing reads a confirm while a talk runs its ops, and in the retail-faithful mode (`WorldToggles::immediate_pad` off) a press reaches the field a frame late: one pressed while Tetsu's spar (`town01` P1[10]) ran the `21` past its `3E FF 04` landed after the talk had ended, on Tetsu, and re-entered the record at its loop head and menu.
- **The art-learned notice gets Cross.** `49 09 00 <char> <art>`, after every scripted Hyper Art grant, opens the prompt screen while its talk parks on the op with no box open, the shape the rule above reads as a talk running its ops. Unpressed, `cave01` P1[2]'s notice after Noa's rest held every walk in the cave, each one ending a 3600-frame window as `Parked("dialogue at talk pc=0x0F92 op=0x49")`, and Drake Castle's book (`dolk2` P1[49]) every walk across its library; the `dolk2` examine at (11712, 10480) was placed because of it.
- **The retail-faithful mode is played in game frames.** There the field reads the pad once a frame, latched at its end, and a frame is the two or three vsyncs the field frame-cost model prices. So the scripted-sequence Cross is held four ticks, not two, and a post-step wait ends on twelve idle ticks, not four: a two-frame gap in a system script's chain (`taiku`'s post-Koru `P2[27]`, `P2[12]`, `P2[29]`) is not the end. A pause menu's Start waits up to six ticks for the menu to open, a pad walk waits out a closing menu's exit hold before it takes its mode, and a walk interrupted by a fight waits out the battle-return hold (`World::field_init_hold`) before its stall test counts again. The default mode keeps the immediate pad and none of these waits.
- **One-shot presses span a game frame there too.** The talk press, the seated talk's Cross, a box talk's lean steps and a stalled walk's action tap are held four ticks, with four released before each Cross (one tick each, and no extra release, in the default mode): `suimon`'s ferryman (P1[4]) and `dolk`'s door prop at (100, 53) took no one-tick press. The heal that follows a fight mid-walk closes its menu under the walk, and the walk waits out that exit hold as well (`map01` on the way to `izumi`). The beats pass also waits out a closing menu's hold before it reads the mode: the arrival pass's Best Equipment left `garmel` read as no field, and unplayed.

The party's battle forms - the action clips the hit events are paced by and
the art records the arts input tokenizes - are the engine's to install at
battle entry (`SceneHost::ensure_battle_party_forms`, see
[`battle.md`](../subsystems/battle.md)), so a headless fight swings the same
clips and matches the same arts a windowed one does. Beyond that:

- Field dialogue runs through the inline-script field-VM runner, as it does
  in both play hosts (`World::toggles.use_vm_dialogue`); `BootSession` leaves
  it off, and without it a talk only types its first segment.
- A picker takes option `k` on its `k`-th opening, in a conversation and in
  a script's own box alike, counted by the record's bytes and the picker's
  offset across every talk of the run (the modal timeline's, else the first spawned
  record holding one). Option 0 is often "tell me again", a branch back to
  the same speech, so always confirming the default loops a talk forever
  (`town0d` P1[5], Tetsu's sparring offer). On a picker's first opening,
  when exactly one option's branch raises a still-clear flag the next
  anchor carries, that option is taken instead: `stone`'s four statues
  (P0[2..5]) each ask a four-way question whose options raise their own
  flags, and only the four right answers spawn the P2[5] that opens the
  Stone Flower. A reopened picker goes back to the rotation, since a staged
  conversation can want another answer first (`tunnelc` P1[4], Xain).

  A dial is the exception (`dial_option`): where every option raises a flag
  of its own and one of them is the anchor's, the question can be asked again
  and the last answer stands, so it gets the same answer at every opening. The
  walks between the four statues read them in passing, and the rotation's next
  answer turned one that stood right. With one statue wrong the Stone Flower
  stays shut, `tunnela` with it, and the hand wandered off through Octam.
- A picker whose one option clears collision-grid wall bits (op `4C` nibble
  7, sub 0 or 2) while another sets them (sub 1 or 3) is answered with the
  option that opens the way, as a player who wants through answers it.
  `balden` P2[6], the lower elevator car's call band, asks "Are you human?":
  Yes clears the car door's wall bits (`4C 72`) and arms the car, No paints
  them back (`4C 73`). The rotation's No on a later crossing shut the door,
  and the upper car (P0[14]) then set the party down inside the shut car at
  (11, 119), walled on every side, with the call band beyond the door.
- An op-`49 02` code lock (slot `0x21`, `FUN_801EED58`) gets its code
  from the parked operand, one face button per symbol (Cross `0`, Circle
  `1`, Square `2`, Triangle `3`). A player was told the password; Cross on
  every symbol is the wrong answer.
- A quiz is answered: of a picker with four options, the one whose
  branch goes somewhere of its own while every other option's goes to one
  shared reply. `doman` P1[3] asks four such questions before it raises
  `0x4FF`, and each wrong answer ends the talk.
- The continuous hand does not walk to a talk side off the scene's
  walk-visible floor. Retail's locomotion reads only the wall bits, so the
  black between a town's interior cutaways is open ground: `geremi` P1[68]
  stands in the gap in a house's south wall, and stepping round it put the
  party in the void.
- A record polling the held pad (`42 01 <i>`, the compass table - Rim Elm's
  "stand here and press Down" doors) gets that direction held.
  A band whose record polls once, on the tick it spawns, and that the pad
  walk crosses on its way elsewhere is crossed holding the walk's own pad
  for that tick, as a player walking through does: `balden`'s elevator call
  bands (P2[6], P2[7]) want Up toward the car, and answering their poll
  walked the player back off the band onto which the walk re-crossed it.
  A modal timeline that reaches its poll only on the tick a wait ends gets
  the direction held through the wait: the hand looks past yields, flag
  busy-waits and the flag, move and camera ops that cannot branch to the
  next `42 01` (a jump, a branch test or text ends the look). `jouinb`'s
  rapids (P2[6..8]) poll any compass point or Circle at each landing, on
  the tick the walk-to yield on the player ends, and jump off there; the
  ride otherwise loops its lap. A hand that held nothing rode about 75000
  frames a crossing, which spent the continuous run's walking budget in
  `jouinc`.
- An op-`49 04` flag-window picker (the Uru Mais warp pads) gets the row
  whose branch in the record names the hop's destination; the rows are drawn
  flipped, so Up raises the selection.
- A sparring tutorial validates each commit against its lesson, so the
  fighter takes the ring's up arm (Item, using the first item) for the Items
  lesson, its down arm for Spirit, and `Command` with the Somersault
  (`Up Down Up`) for the hyper-arts drill, where an Auto attack is refused.

## Shortcuts

A **shortcut** is a world write the pad hand makes that a player can make only
through the pad: a placement beside a prop, a facing set by hand, a teleport
back to where the player stood, an option set without its screen. Each is a
place where a defect only the hosts can show hides, as the card over Gala's
box did while the hand wrote the pad straight into the world. Each one is
named and counted (`full_game_ladder/shortcuts.rs`), and part C prints the
tally per stretch and for the run:

```text
[shortcuts] 2 use(s): examine_face=1 examine_seat=1
```

The tally is a ratchet. The baseline holds one row per prop mode and stream,
`[shortcuts.placed.default]`, `[shortcuts.walked.seed_15]` and so on, and part
C fails when a category rises above its row (a category the row does not name
stands at zero). The row is asserted only in the measured configuration: a run
under `LEGAIA_FGL_NO_SHORTCUTS`, the retail decode or options, the opening
skipped, NPCs walked through or the lead-in heal off keeps no ratchet. The
counts barely move with the deal: the dealt streams of one build fire within a
few uses of each other. Only the pad hand counts;
the seated tier places the player by definition.

| Name | What it stands for |
|---|---|
| `examine_seat`, `examine_face` | An examined prop with no seat the walk reaches: the player is placed on a seat and turned to it. |
| `touch_seat` | A touched prop with no side the walk reaches: the player is placed beside it. |
| `examine_far`, `touch_far` | A prop whose seats all lie beyond sixteen tiles of rolling path (cells in an encounter region with a rate and a formation range), placed as above, for a lone member or a party saving for a boss ahead: a lone member walked across `dolk` wiped reload after reload, and `taiku`'s far rooms, walked on the way to Zora, left the party to wipe on her. Any other party walks. |
| `box_face` | A placed box talk (`talk_from_box`) whose facing was set by hand, where no pad lean from any of the box's stands opened the talk. |
| `restore_xz` | The player put back where it stood after a placed interaction, or after a box lean that its pad step back did not return. A give-back to where the player already stands moves nobody and is not counted. |
| `run_switch` | The Field Move switch, where the pause menu's Options screen did not take it. |
| `door_object_seat`, `hop_seat` | The seated tier's door placements, should the pad hand ever reach them. |
| `prologue_skip` | The opening skipped on the hosts' hand-off (`LEGAIA_FGL_SKIP_OPENING=1` only). |
| `gate_order` | A press the pause menu or the naming prompt took while a card or a crawl held the field's pad, which the gate once dropped. |

The pad hand plays examines, touches and box talks on the pad (walked props,
the measured configuration; `LEGAIA_FGL_PAD_PROPS=0` places the player
instead): the hand walks to each seat in the seated tier's order of sides, leans in
until the probe lands, turns to an interact-class door before its tap, and
places the player only where no seat is in reach (for a lone member, or a
party saving for a boss, within sixteen tiles of rolling path, save that a
party of two or more walks to a door or a lift however far it stands). An
examine whose walk ran into its target has been played: the walk taps Cross
against an interact-class object, and `vell`'s Bridge Grass, grown by the
Fertilizer that tap asks for, answers no lean after, so its seats are not
placed. A box talk's lean that
leaves the box by a few units steps back on the pad toward where it stood,
pressing on any axis it is off by at all: the walk's own lean has a 16-unit
dead zone, and the `rayman` gate guards' and `doman` intercom's leans,
teleported back instead, were a third of the walked run's `restore_xz`.
A box lean presses straight at the speaker unless it is a probe reach (64
units) or more off on the other axis: the facing probe stands 64 ahead and
the speaker answers within 72 of its centre, so the straight lean lands,
while a diagonal one walks the player along the other axis too. `rayman`'s
gate guard P1[46] stands at z 9536, the first unit of its box row, and the
diagonal lean from z 9556 left the row the step before the probe reached
the guard, from every stand. A box talk a pad lean has opened is played,
flag or no flag: placed and faced by hand again from where the first lean
began, `doman`'s intercom, spoken to once more after its password is
given, only replayed the same conversation. A
box stand reached on the step that rolls an encounter is leaned on only
once the fight is over: the encounter session holds the player on its way
into the fight and back out of it while the field mode stays up, so a lean
under either hold moves nobody, and `jouinc` P1[9]'s talk was given up and
placed on every stream that rolled on its stand. A
prop whose beat was played from placed seats alone and moved no flag is not
placed again until some flag moves: `retona`'s prop at (64, 79), ringed by
walk-on bands that carry the walker back, was placed on all four seats on
every beats pass and gave nothing until the boss on that ring had raised
`0x355` / `0x356`, flags its record does not test. Walked, a prop answers
by the side it is reached from and by the fights met on the way, so the
run's story branches part from the placed run's: `stone`'s statues turn to face their examiner, and
`dolk`'s Lightning Gate rooms, which retail's player left alone, are a long
walk across a rolling castle.

Walked, part C reaches the credits on every stream of the seed set, as the
placed run does. What held seed 15 at Koru was the race's lead-in, not the
props: the walked party reached `nilboa` with Gala at AGL 181, seven short
of a typist, and the growing outings fled every encounter
([guards and boss reads](#guards-and-boss-reads)). The fallbacks left are
the placements whose walk reaches no seat. Most `examine_far` placements are
`stone`'s statues, `taiku`'s and `dolk`'s rooms beyond sixteen tiles of
rolling path. A seat counts as in reach only when the plan the walk would
make ends on it, or within the slack a walk presses on through: a plan to a
goal outside the walker's component comes back as the route to its nearest
cell, and a short such route once read as a seat in reach, so a seat in
another component was counted `examine_far` in a scene that rolls and walked
for nothing in one that does not. Such a seat is now counted
`examine_seat` / `touch_seat` and not walked.

A prop whose seat walks a script on the way carried off is refused, not
placed (`[refused]` under `LEGAIA_FGL_SHORTCUT_SITES=1`): the walk to it is
what set the prop or its band going, so a placement plays a beat the walk
already played, from a seat no player stands on. `town0b`'s house door at
(31..33, 81) opens on the walk and its exit band sets the walker back out at
(32, 83); `balden`'s lift at (97, 9), walked to from its own side, rides to
(29, 16). The refusal counts as a placement for the dry-placement memo, so the
beats pass does not walk the same seats again until a flag moves.
`LEGAIA_FGL_PLACE_UNWALKABLE=1` places them again, as a probe that keeps no
ratchet.

A prop whose every seat lies in a walk component the player's does not join
waits for the party to stand in it, and is refused, not placed: a door (a
touch that moves the player) for any party, any other prop for a full party.
Placed, the party crossed by a teleport no player makes. In both scenes that
did it the walls are not what parts the components. `town0b`'s door
object 194 at (17, 29) stands outside the house the elder's talk P1[37]
leaves Vahn in, whose doorway the villagers crowd (bodies on (31..33, 84) and
(32, 85)), so it waits until he is back outside, and the house's own door, at
(31..33, 81), waits with it. `bylon` P0[31]
at (34, 38) is the hall door back from West Voz, which seats the player in
the hall (`A3 F8 17 73`): it is reached from the West Voz side, not from the
hall the beats pass offered it in. `bylon`'s (90, 70), offered while the
party stands on the west side, is refused as well, and the crossing to West
Voz needs neither.

Three walks that a placement used to stand in for are played or waited out:

- **An encounter on the last step.** A seat reached on the step that rolls a fight, or a lean that rolls one, is leaned on
  again once the fight is over (`fight_rolled_encounter`, as for a box stand). `korb3`'s stone at (46, 23) was leaned on
  through the lead-in from both its seats and placed, which is what took a stream from 14 placements to 15 or 16 with no
  reload.
- **A door past its own band.** A door whose every side is out of reach, one of them past a band that leaves the scene, is
  refused for a lone member too: the band is the way through, not the door (`town0b`'s house door).
- **A way somebody keeps shut.** A walk that stalls on a talk that changes nothing refuses the placement, and the prop is
  walked to once the way is open: `bylon`'s guard P1[33] holds the gate to West Voz until Zopu gives leave, and the switch
  past it at (55, 43) was placed from the gate.

A lone member is still placed, as at a far seat: `dolk`'s Lightning Gate
switches at (12, 8) and (17, 12), which raise `0x276` and `0x26E`, are
played that way, and refusing them is not yet possible. The castle's rooms are separate map regions joined
by kind-0 teleports, and a gate opens on a `31 00` behind its key flag,
which the planner already follows: P0[15] at (17, 120) runs it once `0x270`
is up, and its examine raises `0x270` (taking the key) only once the switch
flag `0x26B` is. The pair's room is entered only by a one-way teleport,
(70, 122) to (14, 5), from a hall the walker's component joins only past the
gates. With the gates up (`0x270..0x272`, from a seeded `rim_elm_restored`
segment) the planner reaches all three seats, (17, 11), (11, 8) and (13, 8),
so nothing in the engine's walls or gates keeps the room shut: the beats
pass plays the pair while the gates are still down, as the first props it
comes to, and places them across components. Retail's anchors through
`rim_elm_restored` carry neither the switches' flags nor the gates', so a
player there has left them alone. Without the pair, the walk that crosses `dolk` back to `map01` in
part B's `rim_elm_restored -> ravine` goes another way, and the lone,
221-HP Vahn the segment is seeded with wiped on it.

Walked, part C once stopped in Uru Mais (`usha_research` -> `nivora`,
the hop to `urudre1` closed) at the end of a chain of story gates, each
read off the field scripts: `uru` P2[28], Gala's cutscene, spawns only once
`0x379` is up (its C1 gate), which `doman` P1[15] raises; P1[15] stands past
the door Dr. Usha's intercom (`doman` P1[18]) opens with the password
`0x36E`, given only to a party that has `koin2` P1[19]'s `0x36D`; P1[19]
stands only under `0x403`, which `map03` P2[11] raises after `korb3`'s band
P2[2] to `kor` has raised `0x41D`. Walked, the stones of `korb3`'s maze
lined up in another order, the walk to P2[2] stalled once, and the beats
pass never tried it again. A walk-on whose walk stalls is now re-armed for
the next round whose flags differ, and the chain completes. The engine took
the branch the scripts name throughout; the gap was the hand's. The
`0x21B`..`0x21D` that first part a walked run from a placed one in `town01`
are `P1[32]`'s talk counter (one set per conversation), not a branch.

`LEGAIA_FGL_NO_SHORTCUTS=1` refuses every fallback placement (and keeps the
props walked): a stretch is then played on the pad alone, and a
stall it shows is a candidate defect of the #653 class, to be reproduced
through `claim_tick` and fixed in the engine.

The hand keeps some writes on purpose, each marked `Harness` in the code: the
rand stream's deals, a reload from the engine's own save (the game-over hold,
the title and the card screen are not played), a segment's seed from retail's
save, the movie skip, and the shop screen, which the hand steps with the same
`MenuRuntime` calls both hosts make.

The ladder plays what players play. Each session it opens takes the hosts'
default options (`BootSession::apply_option_knobs`, which both hosts push every
tick; precise movement is on among them) and the players' CD timing
(`legaia_engine_session::native::play_cd_timing`: console pacing in the field
and in battle). `LEGAIA_FGL_RETAIL_DECODE=1` walks retail's quantised direction
decode instead, and `LEGAIA_FGL_PIN_RETAIL=1` pins the options' retail values
as well as the fidelity toggles.

## Diagnostics

| Variable | Prints |
|---|---|
| `LEGAIA_FGL_TRACE=1` | One line per played beat: what ran, how it ended and the flags it set. As `[hop]`, the hop failure that sent the pass to the beats, which the final stall would otherwise hide. A `[battle]` line at each fight's start and end (formation, both sides' HP, the action-SM state). Each pad segment's frames and planner cost. In part C, an `[aim]` line for each target cursor the aim gave up on, with where the cursor stood. On success, the seated tier's trail, so a pad stall can be read against the route the seated tier took. |
| `LEGAIA_FGL_TRACE_BATTLE=1` | A `[battle]` line every 1000 ticks. |
| `LEGAIA_FGL_TRACE_HITS=1` | Each HP change with its actor and action state, each commit, and at each round's command window the round history, statuses, Spirit gauges, MP and the foes' HP. |
| `LEGAIA_FGL_TRACE_ACTS=1` | With the two above: each change of the acting seat or the action state, with its clip, queue and target. How a string that ends on its first swing shows up. |
| `LEGAIA_FGL_CAPS=1` | Each script context the engine's anti-hang timeline cap ends (`World::cutscene.capped`): scene, modal or helper, record length, PC and opcode. Retail has no such cap, so each line is a record the engine cut short; over both passes there are none. |
| `LEGAIA_FGL_PAD_DEBUG=1` | In a fight where no foe has lost HP for 6000 ticks, the fighter's pad and the command, spell and item windows' phases every 97 ticks: what a battle that will end `unresolved` was being asked. |
| `LEGAIA_FGL_SHOP_DEBUG=1` | Each pad edge of a shop screen with the hand's next buy and sale, the screen state, the purse and the bag's heals in Healing Flowers' worth. |
| `LEGAIA_FGL_HEAL_DEBUG=1` | Each pad edge of the field heal with the Items screen's focus, list rows, usable rows and target rows. |
| `LEGAIA_FGL_WALK_DEBUG` | A stalled walk's wall map, the scene's teleports, tile triggers and door colliders. With `LEGAIA_FGL_STALL_PRESSES=1` as well, it holds each of the eight presses for 20 ticks from the stall and prints where each leaves the player (the walk is disturbed from then on: a diagnosis, not a run). |
| `LEGAIA_FGL_PLAN_DEBUG` | Each object-door edge the planner adds. |
| `LEGAIA_FGL_ROUTE_DEBUG` | Each fresh pad-walk route as tiles, jumps marked `=>`, and each leg of a committed teleport-maze route with its position in the route. |
| `LEGAIA_FGL_COMP_DEBUG` | The tile map of every walk component a plan failed inside (`o` reached, `A` avoided door tile, `b` actor box, `G` the goal), with the overworld's installed entities, the live NPCs, the solid props with their bind records, and the self-opening doors. Beside it, a sub-cell flood of the wall bits alone. |
| `LEGAIA_FGL_FRAME_DEBUG=<scene>` | Every pad-walk frame in that scene: where the player stood and went, the pad, the stall count, the route head, the pad holder and the player's `+0x10` word. How a walk that presses and does not move is read. |
| `LEGAIA_FGL_JUMP_DEBUG` | Every pad-walk frame that moves the player more than 64 units (a door or lift ride), with the live arrival bracket. |
| `LEGAIA_FGL_CLOCK_DEBUG` | Each flip of a clock flag the follower watches (frame, whether it was timed, the shortest run of each phase), and each frame a walk steps toward a clock pad in the phase it wants; and each overworld clock a talk on the route wants, with its live value. |
| `LEGAIA_FGL_POS_TRACE` | Every tick of a scripted run that moves the player or changes the pad holder's park site. |
| `LEGAIA_FGL_PROBE_AT=<scene>:<x>,<z>;U;R;...` | Seats the player at the start of the first pad hop in that scene and holds each listed direction for 40 frames, printing where it went. |
| `LEGAIA_FGL_EDGES=<scene>,...` | Part A: each named scene's out- and in-edges (`*` marks a scripted one). |
| `LEGAIA_FGL_GAINED=<id>,...` | Part A: every flag each named milestone's anchor gained or lost over its predecessor, with its disc SET sites - the evidence a waypoint is chosen from. |
| `LEGAIA_FGL_SITES=0x19F,...` | Part A: every disc site that sets or clears each named flag - how a flag in the carried-state diff is traced to the record that wrote it. |

Without any switch, every fight that forbids running prints one `[fight]`
line as it ends: scene, boss id, the foes' summed max HP, how it ended (`won`,
`wiped`, `unresolved`), the rounds, the frames, the lowest per mille of its max
HP any standing member reached, the lowest per mille of the party's summed HP,
the members that fell, and the foes' HP at each of the first six command
windows. Across the seed set these lines are the margin table: a fight won with
a member at 14 per mille is one re-deal from a reload. Under `LEGAIA_FGL_TRACE`,
a race also prints a `[race]` line at each member's command window with the
planner's choice, the total it expects and the member it planned for.

Two reading notes. When the `COMP_DEBUG` wall-bit flood stops short of the goal too, the gap is a join the walls do not show - a script or a story gate - not the planner. And `PROBE_AT` is the way to ask the engine, rather than the lattice, whether a spot can be walked off.

## Solid NPCs

The ladder arms `npcs.solid` in every session it opens, as both play hosts do (`LEGAIA_FGL_SOLID_NPCS=0` disarms it). A body then stops the walk exactly as it stops a player, and the pad hand has to go round it or be let past by the story:

- **A person is walked round, not spoken to.** A press held against an NPC re-plans from where the body stands instead of tapping the action button. In the mist `town0b`'s villagers answer a tap with a fight, so a stall tap would fight one per lean. A door still gets its tap, and a committed teleport-maze route is dropped along with the path.
- **A bystander explains a stall only for a while.** The lean test asks whether a body stops the player on any side, since a held diagonal slides. A body beside the walk but not ahead of its step stops counting after two seconds without progress: what the walk is pressed against is then a corner or a door that wants its tap, and the once-a-second re-plan and the tap come back.
- **The planner reads the bodies the walk collides with** (the placements `World::field_moving_actor_centres` boxes), not the talk map: a placement tracked only by its script channel stops the player too, and one hidden does not.
- **A body the camera window hides now is still planned round; one outside the region box is not.** The cull (`+0x10` bit 1, `FUN_801D79E8`) has two halves. The tile window follows the camera, so a body off it is solid again by the time the walker reaches it. The region box is latched at a landing and no walk re-latches it ([the latch](../subsystems/field-locomotion/trigger-block.md#the-region-type-mask-is-a-latch)), so a body outside it stays passable until the next warp. Some window-culled placements are plugs: `jouinc`'s item P1[17] and P1[16] ([below](#what-stopped-the-arm)).
- **A body on the goal tile is the destination.** A talk's first walk aims at the NPC's own tile, so that box is left out of the search.
- **Bodies that seal a route are dropped in stages.** A plan the bodies keep from its goal is searched again with only the bodies within eight tiles of the walker, then with none. The last stage is what lets a walk press on toward a body that may yet move.
- **A failed plan is remembered only while the bodies stand where they stood.** One walking past un-seals what it sealed.
- **A talk side inside a wall is skipped.** Walking at one can slide into a pocket a body closes: south of `cave01`'s Terra the probes ahead of a step south clear her box from a row where the probes ahead of a step north do not, so the way in is one-way.
- **A lean a third body stops short steps along the counter and leans again** (`koin4`'s baker P1[3], a customer a tile to the south).
- **An NPC no side faces is talked to through its talk proxies** (under the players' footprint). A proxy is an undrawn placement whose touch runs another actor's conversation (`World::field_interact_probe_hit`); the hand walks beside each and leans on it only once the NPC's own tile and sides have failed, so a talk that worked before is unchanged. `koin4`'s baker P1[3] stands in a pocket whose mouth the customer P1[2] fills, and the footprint holds the player too far west of the pocket's wall for the probe to reach him; his proxies are P1[10] on that wall and P1[9] in the counter north of him, and the hand talks to him through P1[9] from the shop floor (48, 98).
- **A probe that lands on another NPC walks round it.** The steps along the counter are taken about the NPC, and a body square between the player and it is still between after each: `koin1b` P1[9]'s probe lands on P1[18] from every one of them. The hand then leans to a point a tile to either side of the body in the way, across the line to the NPC, and leans in from there. The same holds with `npcs.solid` off, where bodies overlap and the probe still finds the nearer one.
- **A wall corner the planner reads open is stepped off sideways.** The locomotion's leading probes reach past the player's own column, so a walk standing a few units off a one-tile corridor's line presses into the wall beside it while the lattice route runs straight ahead. After eight frames pressed without moving, the walk takes a frame's step to the side whose probe and the forward probe from there are both clear. `rugi` P2[67]'s warp leaves the party at (5176, 8198), against the wall east of the corridor north of (40, 64), and every later beat of the scene stalled there until the stretch's frame budget ran out. The rule is armed with the bodies only, so the walk with them off is unchanged.
- **A walk held off its line by a person steps back onto it.** A body can stop a walk standing a few units off the lattice line that the line itself passes clear: the actor probes reach 32 units to each side, and the body's box is 40. The hand steps back onto the line for a prop's box on either arm; with the bodies solid it does so for a person too, since one who stands still holds the walk for good. `bubu1` P1[6] at (8500, 3904) stopped the walk north at (8568, 4006), eight units west of the line at x 8576, until the stretch's budget ran out.
- **A door contact that lands on the tile it is pressed from is not an exit.** With two assistants beside the player on `doman`'s (103, 100), P1[15]'s contact read as the only way out and the walk pressed into it for good; the open step is east.
- **A contact a walk pressed for and was not carried by is no route.** A walk that stalls waiting on a contact's ride drops the contacts within a tile and a half that land there, until a story flag moves. The same P1[15] contact, at (13312, 12992), lands on (103, 100); a party the talk's side-steps left at (13232, 13008), a tile south of that landing, read the ride as its only way out of the corner the bodies close on the lattice, and every later beat of the scene stalled pressing at it while the step north stood open. With the contact dropped the plan the bodies seal is searched again without them, and the walk leaves.

A body can also be a story gate, and then no route is the right answer. `deene` P1[4] and P1[5] stand in the only way to the rest of the town until the `0x6C6` branch moves them, and `kor`'s guard dogs hold the `korb2` doorway until `0x40A` ([an errand the story waits on](#an-errand-the-story-waits-on)). A milestone whose seeded route would need to walk through one names the chain that moves it as `pad_via`, the waypoints the seeded pad tier plays instead of `via`.

### What stopped the arm

Five places stopped a run with the bodies solid. Two were places where the plan and the cull disagreed:

- **`jouinc`'s item in the wall.** The scene entry script (P1[0]) opens tile (82, 39) (`4C 70 52 27 52 27`, mask `0`) while `0x5D` is clear, and the item P1[17] stands in that gap at (10624, 5056), drawn at scale `0` (`4C 40`). Taking it (`50 5D`, `39 EA`) writes no `+0x10` bit, and `FUN_801CF754` drops a candidate only on `+0x10 & 3`, so its box stays.
  Retail agrees: [`autorun_item_gap_probe.lua`](../../scripts/pcsx-redux/autorun_item_gap_probe.lua) on the `jouinc` library state, with the corridor's region box latched, stops a walk east into the gap at x 10552 before the pickup and at 10522 after it. Behind the item is only the open ground outside the castle walls, and P1[16] plugs the corridor's foot at (10432, 7680) the same way; the way to `jouind` is the pad at (70, 60) to (119, 30) and the stairs up to (110, 9). A plan that left the two plugs out while the camera window culled them leaked into the open ground, spent the search's node budget there, and sent the walk back and forth along the corridor.
- **`rugi`'s hub.** West of P2[40] a walk can come to rest at (10754, 7038) with all four wall probes walled, and stays there until the stretch's frame budget runs out; every later beat then reads its way out from (86, 52) as crossing a band that leaves the scene. A plan that also routed round the bodies outside the latched region box took the walks to P1[33] through that corner.

The other three were the hand's own, and the bodies only showed them:

- **`doman`'s contact that carries nobody.** The lab corner above: a route through P1[15]'s contact, pressed at until the stretch gave up, on a stream whose talk left the party a tile south of where the others stood.

- **`rugi`'s clock, timed across a ride.** A walk reached the same corner of the hub when a pad sent it the wrong way: it stepped onto P2[44] reading `0x462` as clear for another lap, the pad tested it set, and the party landed on the hub pad (86, 59) and was carried back to (86, 53) instead of on to (82, 48). The follower had timed the clear phase across a rise it never saw ([the clock pads](#how-the-pad-tier-walks)). Which streams it happened on was the bodies' doing only in that they move every frame count before it.
- **`kor`'s guard dogs before the eighth loaf.** The dogs (P1[9] / P1[10]) hold the `korb2` doorway until `0x40A` ([an errand the story waits on](#an-errand-the-story-waits-on)). A run whose gold training on the way down Sol ended with the purse short of the eight loaves walked on to `korb2` with chests unfed, and stood at (18, 31) against the dogs, replaying `kor`'s beats until the stretch's budget ran out. With the bodies off the same walk passes through the dogs, so a run that never fed the chests scored the stretch: the story gate is one the walk-through configuration cannot see. The hand now [goes back to a bed](#an-errand-the-story-waits-on) for the rest of the gold.

## What it cannot measure

- The seated tier places the player. It proves doors, scripts, gates and the
  scene graph, not locomotion; the pad tier is the locomotion claim.
- The seated tier seats the player past NPC bodies. The pad tier does not: its
  session arms `npcs.solid` as both play hosts do, and the walk plans round
  bodies ([above](#solid-npcs)). `LEGAIA_FGL_SOLID_NPCS=0` is the old walk through
  them, whose [gate replay](gate-replay.md) stops where a villager's box stands
  on the walk on retail.
<a id="the-hands-wall-test"></a>

- The hand's step tests walls with the players' footprint, three points 47
  or 48 units ahead ([wall probes](../subsystems/field-locomotion/collision.md#wall-probes)).
  `LEGAIA_FGL_EDGE_PROBES=0` tests the player's centre alone, and that walk
  can take a line no player can: one let it ride `station`'s lift while the
  story holds it shut
  ([the case](../subsystems/field-locomotion/collision.md#a-wall-that-is-the-only-gate)),
  and it examined `korb3`'s ring stones through the corners of the inner
  wall. The footprint stops the player short of where a centre test would,
  and under it the hand reads the walk that way (under the centre test the
  walk crosses the wall rows these readings rest on, and the hand reads it
  as before):
  - A beat whose record clears a reach flag the world holds, and raises none
    still missing, is not played: `chitei2`'s junction bands are a pair,
    P2[3] raising `0x3C8` and P2[2] clearing it, and a beats pass that walked
    P2[2] again for its other flags took `0x3C8` back, so P2[11] (`0x470`)
    waited on P2[3] round after round.
  - The planner tests a lattice step's footprint at every point of the step,
    not at the cell centre. A step the footprint stops short of the next
    centre costs more, and one that leaves the player on another tile than
    the lattice names is refused: the bands on the player's tile are not the
    ones the search kept clear.
  - The follower's dead-band (a few units off the route's line, left
    uncorrected) is corrected when it stands the player on another tile than
    the line's: `deroa`'s walk back past the transporter hub held
    `x = 7546` against a line at `x = 7552` and stepped onto the hub's band
    at (58, 103).
  - A walk-on record's landing follows a compass leg on the player
    (`B7` / `C1 F8 b0 b1`, `rate * (b1 & 0x3F)` along `b0`'s compass
    direction) after its walk leg: `deroa`'s hub P2[11] walks the player onto
    a shaft room's platform and then a tile north off it, past a wall row the
    footprint does not cross.
  - Under either test, the seated hand steps off a touched door's tile and
    back on when the touch set nothing: Vahn's front door (`town01` P0[29]) arms the measuring
    band P2[5] on the tile it is touched from, and a band fires on the step
    onto it.
  - A crossing's walk out stops when a script on it clears a flag the next
    anchor holds, and the scene's beats play again first: `chitei2`'s P2[11],
    the fight at the switch room's mouth, clears the switch's `0x4F0`, by
    which `deroa`'s hub sends its platform, and walked on, the hub took the
    party to a shaft room with no way on. Under the footprint the switch
    room's only way out crosses that band, so retail's order is the same:
    switch, fight, switch again. The stop is taken once per site and set of
    flags cleared in a stretch: on some deals the beats raise the same flags
    again and the only way out crosses the same script (`chitei2`'s car
    between (98, 102) and (94, 22) clears one on its ride), and a crossing
    stopped there every round ran the stretch out of budget.
- The seated tier talks only to NPCs whose record reaches a flag the next
  anchor carries or a destination the route needs, and picks conversation
  options by rotation, not by reading them. Neither segmented tier buys,
  and only the pad tier opens the pause menu (to heal, or to equip a boss's
  elemental guard on a retry); a beat that waits on a purchase or an equip
  reads as a stall at that beat. The continuous run's hand does buy
  ([above](#how-the-continuous-hand-plays)).
- The segmented fighter guards only a foe that hits hard every other
  round, takes the target cursor where it opens (only the continuous hand
  [aims](#how-the-continuous-hand-plays), at a foe's elemental weakness or
  its lowest HP), changes equipment only to guard a boss's element after
  losing to it, and flees a random encounter. A fight that needs anything
  else reads as a wipe.
- The pad planner finds a crossing scene by trial, not by reading which side
  each of its doors lands on, and a crossing whose side is story state
  (`suimon`'s water gate `0x27B`) needs that beat played first. The talk
  beats count a **hand-off** as a story beat: a talk that sets a flag the
  live state lacks and changes scene to one whose entry script tests it.
  `suimon`'s Water Gate Controller (`P1[4]`) sets `0x2C6` and enters `map01`
  at `(0, 0)`, which is retail's own landing for a cutscene visit: `map01`'s
  `P1[0]` spawns the drain (`P2[15]`, `0x2C6` -> `0x2C7`), which returns the
  party to the drained chamber, where `suimon`'s `P1[0]` sets `0x27B`. None
  of those flags but the last is in the next anchor, so a flag-reach test
  alone never picks the controller. A crossing whose beat changed scene lets
  the landing's arrival run before the position is read.
- The segmented pad hand heals only with items it already carries and with
  a free or affordable rest in a scene that rolls no encounters, and wards
  off encounters only with an Incense it carries; it does not buy items or
  use magic.
- Routes follow `0x3F` names and FMV hand-offs, and prefer walk-on bands. A
  transport an entry script spawns on a story flag (`map01`'s P1[0] spawns
  the P2[31] / P2[32] flights on `0x2C3` / `0x2C5`; `station`'s spawns the
  P2[23] crossing to `map03` on `0x36B`) is an edge of the scene it leaves
  **to**, taken on arrival, which the graph does not model. Op `0x3E` with
  `op0 >= 100` is the minigame door-warp, not a transport, so no story edge is
  lost with it.
- Waypoints are hand-set in the spine from the anchors' flag differences; a
  stretch whose retail path left no flag the census can place has none.
- Chapter-1 anchors come from several sessions, some with cheat-seeded
  parties; they seed a segment faithfully to that session, not to one
  canonical playthrough.
- A card save whose scene lies off the route between two milestones (the
  endgame card's last save, on `deene`) anchors no milestone.

## Route notes

Scene-specific facts the route and the pad hand depend on. Each is a property of the disc's scripts, cited by scene and record.

### Split parties, pickers and staged fights

- Inside an armed three-actor talk (`43 02`) each party member stands in
  its own part of the map, and the pad hand presses Square - the edge the
  talk controller `FUN_801D27E0` reads - to hand control to the next member
  when a walk-on beat is out of the leader's walk component. Three rules
  hold the split together, all keyed on the armed talk. A script's picker
  is answered with the first option whose branch spawns no record and
  changes no scene: `nilboa`'s tunnel mouths (`P2[4]` / `P2[5]` / `P2[6]`)
  ask "go back outside?", and their Yes spawns `P2[28]`, which regroups the
  party and clears the members' progress. A band that fires twice on one
  walk, changes no flag and moves the walker (the mouths' No, a step back)
  is a wall to every later plan in the segment, and the walk that met it
  ends as unwalkable, so the next member is tried; the members' tunnels join
  only outside, through the mouths. And a record that ran on a walk to
  somewhere else counts as played: the split cutscene `P2[0]` runs from the
  entrance band `P2[29]` (`44 4E`), and walking its own band afterwards
  sent every member across the map, the Fire Ravine member re-dressing the
  boulder room (`P2[26]`) across the way another member needs, which only
  `P2[27]` re-opens. Both have C1 `0x00D` and C2 `0x457`: live once the
  boulders are pushed and the party is whole again. A band no member can walk to stays on the beat list: a later
  beat may open the way, as the warp at the end of a tunnel (`P2[39]`)
  drops its member into the `P2[2]` pocket. The boulders `P1[13]` /
  `P1[14]` stay pushed (`0x457`) across `P2[27]`'s `4C C3` re-seats
  because the port re-runs their spawn sections.
- Each pass answers pickers from a fresh rotation, so a segment's pad tier
  does not depend on what its seated pass, or an earlier segment, opened.
  On the walk-on beat being played, its own picker is answered with the
  first option whose branch spawns a record: `nilboa` P2[20] spawns the
  Delilas family's challenge P2[21] only on "I'm ready!", and a band is
  walked once per visit.
- A route that crosses a band whose record stages a fight is a walk into a
  boss: a party under nine tenths of its HP is healed first (`taiku` P2[27],
  Zora's F9 fight on the way out: met at three quarters after a fled
  encounter the party falls, met full it wins). The fight opens after the
  walk that crossed the band has returned, so the band's formation rows are
  recorded as staged and the next walk fights the battle instead of fleeing
  it.
- A solid touch-class prop whose record walks the player (`C7 F8 <tx> <tz>`)
  is a ride: the planner takes it as an edge from its contact box to the
  last leg's tile under the live flags, unless the record then changes scene
  or teleports the player (`retockin` P0[0] walks the player into the
  doorway and leaves for `jagaroom`: a door). `taiku` P0[6] is the lift at
  (109, 78) that joins Zora Castle's east corridor to its south half (the
  way to the west wing's exit band P2[15] after the fight); it runs only
  while `0x38C` is set, and `0x38B` picks the direction.
- A prop whose bind record spawns the ride as a partition-2 record is a
  ride to where that record leaves the player: its last reposition (walk
  leg, `0x23` MOVE_TO or `4C 51` seat) plus the compass legs after it.
  `chitei2`'s cars are the case: P0[5] at (100, 102) spawns P2[7], which
  seats the party at (94, 24) inside the far car's box and walks it two
  tiles north (`C1 F8 00 84`) to (94, 22); P0[12] at (94, 24) spawns P2[8],
  back to (100, 102) and two tiles west to (98, 102). Neither record tests a
  flag: the cars run whatever the Rapid Transport switches (`0x4EF` /
  `0x4F0`) say, which route only `deroa`'s hub. The car is the one way from
  the side `deroa` P2[3] re-enters at (93, 108) to the column at (94, 5..24),
  the room behind it and the corridor down to the Jette gate (41, 122). The
  `.MAP` also carries a kind-0 teleport on the near car's tile to (94, 24),
  which no walk reaches past the car's box.
- A pad hop whose walk stalls against the door's own frame (two tiles or
  less short) treats the door as refused and tries the scene's other door
  to the same place, as for a door that turns the walk back.
- A door band's tiles share a reachability but not a side. `kor4`'s stair up
  to `kor5` is the square (16..17, 63..64), entered from the west. A walk
  that comes down the pad at (18, 62) picks (17, 63), the tile nearest it,
  which it meets only across the pad's own tile (17, 62); from the west
  every route to it ends on its sibling door tiles, which a walk to one door
  tile keeps off like any other door. When a hop's walk ends on "crosses a
  band that leaves the scene", the continuous hand walks to the band's other
  tiles in turn.

### Sol Tower

- Sol's warp pads (`kor3` P2[9..12] and their `kor` / `kor4` twins) are
  doors read off the record's own floor list: the pad raises its floor and
  one of two list variants (`0x136`, the full eight-floor list; `0x137`, the
  four rows from row 4 that leave out `kor`), parks on op `0x49` sub-op `4`,
  and branches on the picked row to one scene change per floor; a pad is a
  door to every scene a visible row names, and the pad hand moves the
  highlight to that row. On the way from `sol_tower` the pad rooms are shut:
  their doors `kor3` P0[3] / P0[5] answer "The power is out." while `0x403`
  is clear (the debug flag menu labels it Genesis Tree Resurrection), and a
  walk toward a pad stalls on that line. A band that turns the walk back
  under the live flags is remembered for the segment, and the hop tries the
  scene's other doors toward the same destination first.
- The way down `kor3` is the stair: the west doorway's teleport `(18..19, 39)`
  lands at `(115, 13)`, and the door to `kor`, `(115..116, 11)`, is reached
  around the pillar from the north, not across `(115, 12)`, which teleports
  back to the doorway. The corridor round the pillar crosses `(113, 5..6)`,
  the walk-on band of P2[14] (the Cara and Grantes beat into `koin1b`),
  whose C1 gate is `0x426`: once that is set the band is floor. A hop's
  hazard set holds only the doors whose records the live flags let spawn,
  so a spent beat's band does not wall off the corridor it lies in.
- Gaza's first fight is on `kor5`, after the `sol_tower` anchor and before
  `sol_tower_b2`'s: P2[3] at (32, 43) raises `0x43A`, P2[4] at (32, 41)
  raises `0x464` and stages monster 165, the scene's reload hands `0x464` to
  P2[5], which raises `0x436`, and P2[8] at (32, 86) raises `0x6C4`. `korb3`'s
  second fight waits on `0x436`, so `kor5` is the stretch's first waypoint.
- `korb3`, under Sol, is a stone maze. Its entry script walls up seven
  gates while `0x403` is clear (`4C 71`); each of the stones P0[3..9],
  P0[23], P0[24] holds itself shut at spawn and, examined, raises its flag
  (`0x43E..0x444`, `0x45C`, `0x459`) and clears one gate (`4C 70`), two
  stones per gate where the gate is on the way in. A band one step past each
  gate (P2[5..13]) walls it up again behind the party and clears the
  stone's flag; P2[4] at the hall's door resets them all. The two switches
  P0[18] (37, 37) and P0[21] (37, 18) raise `0x41C` / `0x41B`, on which the
  entry script clears the centre (34..40, 24..30), and P2[2] at (36, 21) -
  C2 `0x41B`, `0x41C` and `kor5`'s `0x436` - stages Gaza's second fight
  (formation 15, monster 166). Its hand-off P2[3] raises `0x511`, on which
  `map03`'s entry script plays P2[11] (the Genesis Tree, `0x403`).
  The hand plays the maze from where the party stands
  ([below](#a-maze-of-stones-and-closers)); with `0x403` up every stone's
  spawn pass raises its flag at once, the arrival burst the retail captures
  show.

### Nivora

- The `nivora` anchor is a save taken inside the Three Tunnels: the split
  cutscene (`0x47C`) has played, both boulders are pushed (`0x457`) and
  `P2[32]` (`0x47E`) is behind it. A run of its own meets the boulders
  unpushed. `P1[13]` / `P1[14]` push only while `0x4F2` is up, and
  `nilboa`'s entry script raises it each pass that the leader or member
  `0x31` stands in the box `(53..55, 62..64)` clear of the sub-boxes its
  `4C E4` tests exclude, and lowers it otherwise. Each leader swap ends in
  P2[17], which re-dresses the boulder room by the incoming leader's ravine:
  Fire Ravine (`0x010`) seats the boulders at (49, 65) / (51, 65), Wind
  Ravine (`0x011`) parks them at (127, 127), Thunder Ravine (`0x012`) leaves
  them. So member 1 walks into the box, control passes on to member 0
  (through member 2), and the Fire Ravine leader pushes while member 1's
  actor holds the flag up ([below](#a-maze-of-stones-and-closers)).
- `P2[32]`'s C2 gate is `0x370`, which Dr. Usha (`doman` P1[15]; P1[2]
  is a developer flag menu) raises in the lab, a walk component below the
  street the `map03` door lands on. The `usha_research` and `nivora`
  milestones are both reached on arrival, so the story between them is all
  waypoint play, and the retail anchors carry it as one chain:
  1. `korb3`, Sol's lower floors ([Sol Tower](#sol-tower)): Gaza's second
     fight P2[2] hands off to P2[3], which raises `0x511`, on which `map03`'s
     entry script spawns P2[11], which raises `0x403`.
  2. `koin2` P1[19], Emperor Etora, stands at (127, 127) until `0x403` is
     up; his talk raises `0x36D`, the password.
  3. `doman` P1[18], the intercom, asks for it (`49 02`, then `0x36E`) and
     calls the lift (`0x371`); the lift band P2[7] rides down to the lab.
     Usha's first talk raises `0x379`; P1[3]'s quiz then raises `0x4FF`.
  4. `uru`: P2[38] (C2 `0x379`, `0x4FF`) raises `0x3FC`, on which the entry
     script clears the walls in front of the three statues; each statue
     (P0[18..20]) carries the party to a corridor ending in a bed door
     (P2[29] / P2[33] / P2[31]) into `urudre1` / `urudre2` / `urudre3`. The
     entry script plays each waking (P2[30] / P2[32] / P2[34]) on the
     dream's return flag, and the wakings raise `0x39A..0x39C` in turn;
     P1[7] then spawns P2[36], which raises `0x36F` (and `map03`'s portal
     to `uru` becomes `uru2`).
  5. `doman` again: Usha's `0x36F` branch raises `0x370`.

  The continuous run plays the chain as the two milestones' `continuous_via`
  ([the spine](#the-spine)). Without it the run reaches `doman` and `nilboa`
  on arrival and stalls inside the tunnels on P2[32]'s `0x370`.
- `nilboa`'s mouth is barred until `0x370` as well. The `BLOCK` placements
  P1[27..42] stand round the landing at (10, 24), solid (`+0x10 & 3`
  clear), and only the entry script's `0x370` arm (P1[0] `+0xD2`) retires
  placements, nineteen of them (`4C EB <id> 05 00`, `B1 <id> 03` for
  targets `0x33..0x45`). A run whose hand walks through bodies never sees
  them; with `npcs.solid` armed, one that arrived without `0x370` stood
  boxed in at the landing, every beat stalled one step south of (10, 25),
  and `0x456` was never raised. Gaza's second
  fight is the stretch's risk: it is won out of what the Sol errand leaves
  in the bag ([above](#an-errand-the-story-waits-on)), and a party that
  meets it with one Healing Flower loses it.
- Past the tunnels, the Delilas duels (P2[3]'s branch once all three tunnel
  ends are reached: Che against Gala, Lu against Noa, Gi against Vahn) are
  fought one member at a time out of the party's one bag
  ([guards and boss reads](#guards-and-boss-reads)).
- Koru (P2[20]'s challenge, F32, 20000 HP) is a race against its round-4
  finisher ([`KORU_MONSTER_ID`](#guards-and-boss-reads)), won on Miracle Arts and the
  AP to pay for them. A Miracle costs nine presses at the arm's price (30), 270 from the
  action gauge, and a Fury Boost lifts the gauge to `base * 7 / 5 + 8`, so it
  fits from a base AGL of 188. The anchors' party holds that at level 25
  (Vahn 202, Noa 189, the AGL Boost accessory's +20% included). AGL grows by
  its own divisor in the level-up applier (`0x18C0` against every other
  stat's `0x24C0`, [`level-up.md`](../subsystems/level-up.md)). The run's party
  reaches `nivora_late` at AGL 191 / 211 / 173 and, carried past the ledge,
  beats Koru on its first attempt, dressed for the race at the door. The ledge band P2[20] is
  reached from its other tiles ([how the pad tier
  walks](#how-the-pad-tier-walks)), and the stretch then plays the chain
  that opens `deene`'s dock ([overworld and dungeon
  joins](#overworld-and-dungeon-joins)) on its way to the `son` boat.

### Overworld and dungeon joins

- From `rim_elm_restored`, `vell` has no walkable way: on `map01` Rim Elm's
  side and `vell`'s are separate walk components of the static collision
  grid (the grid in a retail RAM image of the overworld matches the disc
  `.MAP` except Rim Elm's gate paint), and every crossing open at that story
  point lands elsewhere - `suimon`'s two chambers join only once its water
  gate is drained (the controller, P1[4], wants `0x26F`, the Water Gate key,
  whose one clean setter is `dolk2` P2[7], after Caruban), and `keikoku`'s
  west lane is held by P2[7] at `(42, 89)` until `0x142`, the Caruban beat.
  That is why `west_voz_forest` sits after `drake_castle_revisited`, where
  the pad hand drains `suimon` and crosses `bylon` to the `vell` door.
- From `nivora_late`, the overworld's north half (where `nilboa`'s door
  P2[34] lands) and its south half (`deene`, `son`) join only once `0x378`
  is up: `map03`'s entry script P1[0] tests it and clears the walls at
  `(84..89, 70..74)` (`4C 70`). `0x378` is set by `map03` P2[15], the Koru
  cutscene the entry script spawns on `nilboa` P2[25]'s `0x592`, and P2[25]
  is the entry script's own post-battle hand-off on `0x47A` - the flag the
  Delilas family's challenge `nilboa` P2[21] raises before staging Koru
  (`3E FF 20`), which the ledge band P2[20] spawns on its "I'm ready"
  branch. So `zora_castle` names `nilboa` itself as its first waypoint.
  The `son` portal `(45, 84)` is walled in: it is the landing of the boat
  ride `map03` P2[13], spawned on `0x575`, which `deene` P2[14] raises
  (the anchor carries that record's `0x37E`), hence the `deene` waypoint.
  The party that walks into `deene` is boxed in the room it lands in, and
  the way out opens on `0x6C6` (tested by the entry script P1[0] and the
  objects P0[1] / P0[2]). Its one setter is the talk `deene` P1[4], and
  only on its `0x3D7` branch, a cutscene that ends by rewriting the
  collision round (15..19, 45..49) (`4C 71` / `4C 72` / `4C 73`); with
  `0x3D7` clear the talk is only words. `0x3D7` is `bubu1` P2[3]'s, a walk-on whose C2 gate is
  `0x3DA`; `0x3DA` is `koin1b` P2[6]'s, which the musician `koin1b` P1[4]
  spawns once `0x3D5` is set ("bring me the music"); and `0x3D5` is `map03`
  P2[12]'s, the cutscene the first arrival at `bubu1` plays. The
  `nivora_late` anchor carries none of `0x3D5..0x3DA` and the `zora_castle`
  anchor all of them, so the continuous run plays `nilboa`, `bubu1`,
  `koin1b`, `bubu1`, `deene`, `son` (`koin1b` is `kor3` P2[3]'s door, a
  walk-on the route reaches through `korout`, `kor` and `kor3`).
- From `zora_castle`, the stretch is Zora (`taiku`, monster 169, 22422 HP,
  whose Darkness Typhoon takes more than half of each member's HP) and then the
  Floating Castle's escape against the clock
  ([`field-oddities.md`](../reference/glitches/field-oddities.md#no-encounters-in-jettes-absolute-fortress)):
  six minutes, of which every fight on the way out costs twenty seconds
  besides its own length. The escape's success record raises `0x380` /
  `0x382` (the `zora_castle` anchor's successor carries both); on expiry
  `0x396` routes the party out through P2[20] (variant MAN), which raises
  `0x501` and `0x616` and lands on `map03` at (90, 85), where the cruise
  P2[9] tests `0x616` and ends in the scripted game over (`4C EA`) instead
  of its scene change. The exit is the walk-on P2[15] at (16, 28), whose
  `0x393` has the entry script spawn the success record P2[16], and the
  way to it from the Mist Generator crosses five teleports of `taiku`'s
  maze, the last at (84, 59). Re-planned from every cell the walker was
  carried off its route to, the walk switched between that route and one
  through the door P0[6] at (109, 78), which carries the walker across in
  both directions and re-walls its tiles on each crossing, and spent the
  clock going back and forth; the continuous hand now commits to a route
  that crosses two or more jumps, re-planning only to its next jump
  ([how the pad tier walks](#how-the-pad-tier-walks)). While the clock runs
  it also flees every random fight. Zora itself (Glare petrifies, and a
  petrified member counts as down for the whole battle) is the remaining
  risk: the hand buys no Stone Amulet (Sol's bakery), and a stream can lose
  it on every reload. From the landing at (90, 85) no walk reaches
  `concnow`'s portal (66, 101); `son` P1[4], on `0x380`, spawns the
  crossing that lands beside it, hence `conkram_past`'s `son` waypoint.
- From `zora_castle`, `concnow`'s way into Conkram's past is the walk-on
  P2[17], which spawns P2[18] (`0x3F` to `conc2`) once the visions P2[13]
  .. P2[16] have run; its other `conc2` bands lie behind walls. The gate
  guards P1[12] / P1[13] stand at `(11520, 15232)`, inside the gate's wall
  line (collision rows 118..121, cols 88..91), which their talk paints
  open (`4C 70`, cols 89..90) once `0x3EF` is up, raising `0x5F8`. The
  facing probe cannot reach them from either side (the wall stops the
  player at `z = 15038` north and `z = 15424` south; the probe reaches 64
  ahead plus a 72-unit box). What it reaches is P1[26], an undrawn
  placement one tile in front of them at `(11520, 15104)` whose
  interaction is `B1 3D 08`, the touched mark on guard P1[13]: a talk
  proxy (see [`field-locomotion.md`](../subsystems/field-locomotion.md)).
  Through it the pad hand opens the gate and reaches `conc2`.
- `chitei2`'s parts join only through `deroa`. The Rapid Transport System is
  `deroa`'s platform hub (P2[11]); `chitei2`'s three switches (P0[32..34]) only
  pick where it goes (`0x4EF` / `0x4F0`), and each parks the player on the
  car's track to watch it and puts it back. The entry room and the hub
  (P2[11], `0x470`) are one side; the junction's north-south band (P2[3],
  `0x3C8`) is reached by re-entering at (93, 108) from `deroa` P2[3], whose
  room the hub's west leg serves while `0x4F0` is up. So when a milestone's
  reach beat lies outside the player's walk component, the pad hand takes a
  round trip toward its band the way a hop takes one toward a door (the
  crossing lattice above), and a round trip that comes back to the side it
  left refuses the door it went out by, so the next leaves by another
  (`chitei2` P2[4] lands north of the hub, P2[5] south of it, where the ride
  starts). A reach beat that clears a flag the live state holds waits while
  another missing reach flag's band is out of reach: P2[11] clears the switch
  flags the `deroa` route needs, so the junction comes first.

  Three rules of the continuous hand keep the beats pass from circling here. It
  leaves a band alone when the record only sets how actors are drawn (`4C D6`):
  P2[0], P2[1], P2[9] and P2[10] see through the shaft's walls, and walking
  them crosses the fortress by car and can end back in `deroa`. A talk or band
  whose walk has stalled twice in a stretch waits for a flag neither stall had
  seen; P1[29] at (94, 32), past the car's far end, is the case. And a flag
  that moved after a pass replays the scene only where it stands as no earlier
  pass saw it, since the car flips the room markers `0x19D` / `0x19F` at the
  end of every ride.
- `korb3`'s gates open by stones and shut behind the party, so the walls as they
  stand are not the way through: a walk to the band P2[2] crosses the bands that
  shut them. The hand plans over its cell, the stones in use and the gates
  together, read off the scene's scripts (`full_game_ladder/gates.rs`): a stone
  raises a flag and clears walls (`4C 70`), a band lowers it and walls the gate
  up (`4C 71`).

  It uses that plan for a general rule: the continuous hand does not leave a
  scene while a band the story needs stands unwalked. The band is one a beats
  pass tried and did not get to, that is still live, and that raises a flag the
  next anchor carries, where the flag is the band's own latch or nothing in the
  scene lowers it. Left unwalked, P2[2] stops the run a stretch later: `koin2`
  P1[19] never gives Dr. Usha's password, and `uru` stays shut.
- The Karisto cart runs only from the side it stands on, and shuttles on a
  clock once Zora's castle has raised `0x38F`. `station` P1[15] sells the
  ride east (P2[24], which raises `0x466` and clears `0x467`) only while
  `0x467` is up and otherwise says no return is scheduled; `station3` P2[2]
  rides it back west. Neither ride is the only writer: the overworld moves
  the cart too. `map02` P1[0], while `0x38F` is up and the cart stands east,
  adds the frame tick to script counter 0 (`4C CB 00 FF FF`), and once it
  reaches 480 rolls `Rand() & 0xFF` against 1 each frame; on the roll it
  spawns P2[14], which raises `0x5A4`, and the cart actor's tail-section-1
  stream switches to its `0x5A4` variant, flies the cart west and raises
  `0x467` / drops `0x466` (motion-VM ops `0x07` / `0x08`). `map02` P2[15]
  (`0x5A5`) and `map03` P2[17] / P2[18] (`0x5A2` / `0x5A3`) are the other
  legs. A party that crosses the Karisto overworld for a few hundred frames
  finds the cart waiting at the station.

  The clock runs both ways, so a party that trains on `map02` can send the
  cart back east as easily as west. Before the hand leaves an overworld, it
  reads each talk along its route up to the next overworld: a flag that
  only this overworld's motion streams write, which the talk tests, and
  under one value of which (and not the other) the talk leads on - followed
  through the talk's picker, compare and box branches both ways - is a clock
  the hand stands still for until it shows. Short of the overworld, with the
  clock wrong, the hand steps out onto it first, and training outings head
  there rather than toward the talk. `station` P1[15] wants `0x467` up; the
  cart lands in a little over a thousand frames of standing on `map02`.
  The segmented pad tier waits and steps out the same way: its run from
  Jette's fortress toward Noaru reaches `station` with the cart wherever the
  fights' rand draws left it, and any change to a fight's draw count re-deals
  that.
