# Full-game ladder: the pad follower and its beats

Part of [the full-game ladder](../full-game-ladder.md): the follower, pad beats, budget and plan memory, overworld diagonals and scene crossings.

## The follower

### Deciding that a walk has stalled

- After a fight, progress is measured again from where the fight left the walker. A frame counts
  as progress only on a new cell or a nearer one, and the new route can go back over cells already
  crossed (`jouinc`'s corridor to `jouind` runs west round the P1[16] plug after a fight).
- The first route after a fight is planned one tick after the hold, once the scene's entry script
  has opened the walls the story opens (`map03`'s way south, flag `0x378`), and it counts bodies
  outside the region box too. The return latches the box where the fight was, and each warp pad
  latches it again, so a body left out of the plan can be solid by the time the walker reaches it
  (`jouinc`'s item in the gap at (82, 39)).
- A walk stands still for 39 ticks after every fight, fewer when a heal or a repel in the field
  menu came first. The return runs the map install's tail, and the pad is off for `0x28` vsyncs,
  as in retail ([the post-load
  hold](../../subsystems/field-locomotion/timed-warp.md#the-post-load-hold)). The stall test's
  window is 300 frames, so this does not count as a stall.
- A script that fires without changing a flag more than a couple of dozen times on one walk makes
  the walk a stall. `retock` P2[26], the Mt. Letona checkpoint, turns the party back every time
  without Lord Saryu's key. The count is per record as well as per park site, because `jouinc`'s
  camera bands P2[3..57], one every three tiles of the way to `jouind`, all park at the same `pc`
  and op.
- A script that carries the walker to the same landing a third time, with the same flags, is a
  loop. This catches rides that toggle flags, such as `chitei2`'s transport between (98, 102) and
  (94, 22).
- A script that runs on the way and changes nothing (an examined prop with nothing to say) leaves
  the route as it was.
- A player who is held is not blocked by a body. With the engaged bit (`+0x10 & 0x80000`) up and
  no script running, no press moves the player and the interact probe is shut, so the idle tap is
  not withheld for a nearby body. The stall line names the hold
  (`the player is held ... with no script running`).

### Following the route

- A cross-axis offset of a few units is left alone while the other axis still has ground to cover.
  Correcting it every frame flips the diagonal, and along a terrace edge the side-step toward the
  drop is a ledge hop (`tunnela`'s corridor at (89, 79) drops the party to (89, 80), which it
  cannot climb back).
- A teleport waypoint is pressed until the jump lands, from the waypoint's cell or the one beside
  it, because a lattice cell can straddle the tile edge. At `conc3`'s inn exit (21, 95) the
  waypoint cell is centred on the tile's west edge, and a walker pressing toward the centre from
  beside it slides along the slanted wall without entering the tile.
- In a diagonal-wall notch where all four lattice steps read blocked, the walk heads for each open
  neighbouring cell in turn, one a second. On `retona`'s stair landing at (16, 99) the nearest is
  to the west, and the slide toward it carries the player straight back.
- The follower lets go of the pad for a ride that a touch sets off. A touch's prop record takes
  its first slice in the tick that posted it, so a record that spawns a ride and ends (`chitei2`'s
  lift P0[5], `44 56` then `21`) is over before the follower looks, and the ride is a helper
  context that has not stepped yet. Pressing on would land the walk on the far lift and touch it
  back.

### Pressing the action button

- Held against something for a second, the follower taps the action button. In a field the tap
  waits for a frame in which the player did not move, because a run step can stay inside one cell
  and a tap there would stop the player. A tap that opens the same talk twice on one walk without
  changing a flag ends the tapping for that walk (`jiji`'s inn counter, P0[8..10], "Want to
  stay?", on the walk to P1[19]'s pickup).
- Beside an interact-class door with the probe on nothing, it first leans toward the door until
  the probe lands. A walk along the north face of `dolk`'s Lightning Gate (P0[16]) stops at the
  box's corner, where the probe of the walk's own facing falls past the box.
- It confirms a notice that no script opened. When the Incense window runs out, the walk tick
  locks the player's movement and shows a one-line panel that waits for a confirm or cancel
  (retail `FUN_801D0B90`'s zero edge and `FUN_801F1E48`;
  [`field-menu.md`](../../subsystems/field-menu.md)). `answer_notice` releases the pad and presses
  Cross until it is gone. The idle tap cannot be relied on for this, because it is withheld beside
  a person: `kor3`'s resident P1[9] stands at (18, 38) in the stair doorway.
- It never taps at a minigame cabinet, a talk record that runs the minigame door-warp (`3E` with
  `op0 >= 100`) itself or through a record it spawns. `koin1`'s slot machines (P1[51..56]) are
  props that the interact probe reaches but no NPC slot carries, beside the walk to the Prize
  Counter (P1[5]). A session that lands in a minigame anyway leaves it with Start.

### Walk-on bands and door tiles

Walks avoid live walk-on bands unless one is the only way through. Two kinds are walkable: a band
whose record is shut by its story gates, and an inert band that only sets the camera, the view or
an object's draw flags, such as `retona` P2[0] across the summit's passes and `chitei2`'s pillar
bands (P2[0] / P2[1] / P2[9] / P2[10], `CC <ch> D6` alone), which would otherwise close off the
pocket east of (108..109, 115..117). A band that turns the party back (`retona` P2[24], until
`0x367`) stays avoided.

- A door tile whose centre is wall is aimed at through its open sub-cell, which shows the side a
  player steps in from (`teien`'s way down at (42..43, 29) is entered from the corridor above).
- A walk-on band whose record clears a C1 latch of the target door's own record is crossed first:
  `ropeway` P2[25] clears `0x514`, the latch of the gate to `ropeway2`, and re-opens the door
  frame in front of it.
- On a door band whose crossing was used up, because the dispatch drops a tile change made while a
  script holds the player, the hand steps off and back on from each side.

- A walk whose route runs out short of its goal heads straight for the goal, except into a walk-on
  band that leaves the scene. When a live one closes the only corridor (`deene` P2[13] at (16..18,
  23), the cutscene out to `map03`, live on some random streams by the time the hand walks to
  P1[12]), the walk reports no path and the beat pass moves on.

## Pad beats

The pad hand's beats are those of the seated tier, played with the pad:

- A **talk** walks up to the NPC (reading a moving NPC's position again), leans toward it until
  the retail interact probe lands, presses Cross, pages the conversation and steps away. Talks go
  nearest first. A record that tests a box of the player's tiles before it speaks (`CD F8` at the
  cursor the talk runs from, its jumps followed) is spoken to from a tile of that box, in both
  tiers: `rayman` P1[44..=46] stand on column 108 and answer only a player on column 107.
- a **walk-on** walks to an inert tile beside the band, then onto it. A band
  is often several tiles wide and boxed in on some of them (`retockin`
  P2[42], Lord Saryu's audience, spans (104..107, 50) and (107, 50) is walled
  in): when the walk finds no path to its tile, or stalls at its edge, the
  band's other tiles are tried, nearest first;
- an **examined** or **touched** prop is walked to: the hand walks to its
  seats in the seated tier's order of sides and leans in until the probe
  lands or the prop's record starts, and places the player on a seat only
  where the walk reaches none, each placement counted
  ([the shortcuts](shortcuts.md)). `LEGAIA_FGL_PAD_PROPS=0` places it on every
  seat instead;
- an **object door** or a **boss stager** is walked up to and leaned on. A
  stager's fight fires on the next field step, so the walk that step belongs
  to fights it instead of fleeing it;
- Before a boss, and whenever a walk sets out with the weakest member below four fifths of its HP,
  the hand heals through the pause menu: Start, Items, Use, the first HP restorative, the weakest
  member, Circle back out. (An encounter can open on a back attack, and a group of three can stop
  several escapes in a row.) The list's hand steps through every bag row, usable in the field or
  not.
- If the party is still below half HP, in a scene with encounters, with an Incense (`0x8A`) in the
  bag and its window `_DAT_8007B600` run out, the hand uses one: Start, Items, Use, the Incense
  row, Yes. This gives `0x40` walk-regen ticks (`0x800` walking vsyncs) without an encounter.
- When leaving a scene without encounters with the weakest member still below half HP and nothing
  to heal it with, the hand rests. It walks onto a live walk-on band whose partition-2 record runs
  the `4C 82` restore (a bed), or talks to an NPC whose record or a record it spawns does (an
  innkeeper, whose record checks the gold). In a scene with encounters the walk to the bed costs
  as much as the walk out, so it leaves.

## Frame budget

A pad segment has a frame budget (`PAD_SEGMENT_FRAMES`), and one that runs out stalls with
`pad frame budget (N) spent`. The budget is for walking. A fight's frames count against it only
past a battle allowance (`PAD_BATTLE_ALLOWANCE`), since each fight has its own tick cap: in
`nilboa`'s Three Tunnels each member faces a 9500..12000 HP boss alone, and those three fights
alone exceed the walking budget.

<a id="budget-and-plan-memory"></a>

## Plan memory

A plan that cannot reach its goal searches the start's whole walk component, and a stalled walk
plans again every second. A failed plan is therefore remembered, with the cells it reached and the
one nearest the goal, keyed by scene, goal, avoid set and story flags, and a start inside it plans
straight to that cell.

### Turning a step into a press

The follower inverts the camera remap exactly. In the field, the engine rotates the held direction
by the camera azimuth in eighth turns (`World::remap_pad_direction`, index
`((azimuth + 0x100) >> 9) & 7`), and the follower presses the direction whose remapped bits are
the step's. On the overworld it picks, of the eight pad directions, the one whose world bits are
the step's. A rounded quarter turn would press a cardinal for a diagonal whenever the camera is
off an axis.

### Rejoining the route

A slide that leaves the player a cell or two off the route rejoins it at the nearest route cell.
That cell can be one that the follower cannot press toward: the player's own cell, or one a
diagonal step away across a wall corner. The walk onto `nilboa`'s Koru ledge (P2[20]) stalls this
way at (12634, 13762) aiming at (12608, 13792). A general fix in the follower (inserting the open
corner cell, dropping the first cell, planning again on every stall) changes other measured
stretches, so the fix is in the beats pass: when the walk onto a band whose record stages a fight
stalls up to three tiles short (two for other bands), the continuous hand, outside a split party,
tries the band's other tiles. P2[20] is entered from its south side.

### Teleport mazes

Planning again from every cell has the opposite problem in a teleport maze, where several routes
cost nearly the same and the walk can alternate between them for good (`taiku`'s escape, [route
notes](route-joins.md)). The continuous hand therefore commits to a plan that crosses two or more
jumps. Off the route it plans only to the route's next jump, and a jump aimed at three times
without landing on the route ends the commitment.

A ride through an object door counts as taken once the walker stands within two tiles of its
landing, because the ride's walk-off can leave it a cell or two off. `tower`'s lift at (32, 41)
lands on (32, 14), and a walk that aims at it again rides the circuit of lifts round to (32, 41).
A band teleport does not count that way: it sets the walker where its record says, and one that
set it elsewhere refused the route (`nilboa`'s split-party bands send the wrong member back).

## Overworld diagonals

On the overworld the pad tier walks diagonals through tile corners, as a player does, because that
halves the encounter steps. An encounter step is a change of 128-unit tile, and a change of one
tile on both axes at once is one step: `FUN_801D9E1C` caches the tile and reads a region only when
the new one differs by at most one on each axis (`slti 0x2` at `0x801D9EF0` / `0x801D9F08`). The
lattice's four-way staircase pays two steps per diagonal tile, which can make two fights into
three for a weakened lone member.

The tile route is eight-connected over tiles whose four wall sub-cells are open (a diagonal also
needs both tiles whose corner it cuts), to the open tile nearest the goal. The lattice finishes
from there, and takes over when the route presses without moving. A diagonal is held only once
both axes are the same number of 2-unit sub-steps from their tile edge, so that both edges fall in
one sub-step. Until then the farther axis walks alone, tapping when close: a released pad zeroes
the overworld walk carry, so the next pressed tick commits one sub-step.

## Crossing scenes

A door that the start's walk component cannot reach is tried through a crossing scene: one that
the current scene has a door to and a door back from. It is entered, and left by its reachable
door farthest from where the player came in.

### Choosing the crossing

With every door tile taken as a boundary, the lattice splits the scene into walk components. A
crossing joins the component its door touches to the components that hold the entry tiles of its
own `0x3F`s back (a town with two gates has two landings). A breadth-first search over those joins
finds the shortest chain to the wanted door's component, and the chain is walked one round trip at
a time, planned again from each landing.

Only the `0x3F`s of partition-2 door records count as landings. A talk record's `0x3F` belongs to
that conversation and its own story gate: `dolk2` P1[47], the castle's old machine, lands on
`map01` `(65, 50)`, but the playthrough never takes it and drains `suimon` instead (`0x27B` is
set, P1[47]'s other write `0x17D` is not, in every card save from `PRO-01` on).

### Taking it

- Leaving the crossing, the hand prefers the door whose own record lands on the planned side, and
  takes any door when that one is out of reach.
- A crossing that returns to the same side is taken once more with its own beats played first, and
  is then left out, because the side it leads to depends on story state (`suimon`'s two chambers
  join only once its water gate is drained).
- Candidates that the lattice cannot place are tried in turn after the planned one.
- An arrival script that carries the party straight back out counts as a round trip.
- A detour that ends in a third scene leaves the player on another side of the first one, and a
  further detour is taken from there (up to three per hop): from `rim_elm_restored`, `rikuroa`
  turns the party away and the walk out lands by `cave01`, on the side of `map01` that holds
  `keikoku`'s west entrance.
