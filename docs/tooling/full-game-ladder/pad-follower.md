# Full-game ladder: the pad follower and its beats

Part of [the full-game ladder](../full-game-ladder.md): the follower, pad beats, budget and plan memory, overworld diagonals and scene crossings.

## The follower

- **A walk after a fight is judged afresh.** The stall test counts a frame as progress only on a new cell or a nearer one, and the route re-planned from where a fight left the walker can run back over its own cells. After a fight the walk forgets the cells it crossed and measures from where it stands: `jouinc`'s corridor to `jouind` after two fights in a row walked west round the P1[16] plug at eight units a frame and read as a stall.
- **Every fight hands the walk back under the post-load hold.** The return runs the map install's tail, and the pad is off for `0x28` vsyncs ([the post-load hold](../../subsystems/field-locomotion/timed-warp.md#the-post-load-hold)): a walk pressing through it stands for 39 ticks, fewer when a heal or a repel in the field menu came first. It is retail, not a wedge; the stall test's 300-frame window clears it.
- **Cross-axis offset.** The follower leaves a cross-axis offset of a few units alone while the other axis still has ground to cover. Chasing its own overshoot flips the diagonal every frame, and along a terrace edge the side-step toward the drop is a ledge hop (`tunnela`'s corridor at (89, 79) drops the party to (89, 80), a one-way hop it cannot climb back).
- **A script that fires and changes no flag** more than a couple of dozen times on one walk makes that walk a stall. `retock` P2[26], the Mt. Letona checkpoint, turns the party back every time it is crossed without Lord Saryu's key. The count is per record as well as per park site: `jouinc`'s camera bands P2[3..57], one every three tiles of the way to `jouind`, all park at the same `pc` and op, and are distinct records, not one script firing repeatedly.
- **A script that carries the walker to a landing it has carried it to before**, leaving the same flags, is a loop after the third time, even when the flags it toggles keep the first count from building. `chitei2`'s transport rides between (98, 102) and (94, 22), each ride flipping the car's flags (met on a walk to P2[9]).
- **A ride a touch sets going.** A touch's prop record takes its first slice in the tick that posted it, so a record that spawns a ride and ends (`chitei2`'s lift P0[5], `44 56` then `21`) is over before the follower looks, and the ride is a helper context installed at the tick's end that has not stepped yet. The follower lets go of the pad for it as for any script it sets off. Pressing on through the ride, the walk landed on the far lift and touched it straight back, ten rides a stretch, until the frame budget ran out.
- **Teleports and notches.** The follower presses a teleport waypoint until the jump lands, from the waypoint's cell or the cell beside it: a lattice cell can straddle the tile edge (`conc3`'s inn exit (21, 95), whose waypoint cell is centred on the tile's west edge), and pressed toward the cell centre from beside it, the room's slanted wall slid the walker on and off the cell without ever entering the tile. It also backs out of a diagonal-wall notch where all four lattice steps read blocked. The lattice cannot say which neighbouring cell the free movement reaches, so each second the walk stays wedged it heads for the next open cell in turn: on `retona`'s stair landing at (16, 99) the nearest one lies west, and the slide toward it carries the player straight back.
- **The action button.** Held against something for a second, the follower tries the action button. In a field the tap waits for a frame the player did not move: the stall counter also counts a run step that stays inside one cell, and a tap there would stand the player still one frame in every few. A tap that opens the same talk twice on one walk without changing a flag ends the tapping for that walk: `jiji`'s inn counter (P0[8..10], the witch's "Want to stay?") opened on every tap of the walk past it, two thousand frames each, and spent a stretch's budget on the walk to P1[19]'s pickup.
  Walking its props (the default), beside an interact-class door with the probe on nothing, it first leans toward the door until the probe lands on it: a walk along the north face of `dolk`'s Lightning Gate (P0[16]) stops at the box's corner, where the probe of the walk's own facing falls past the box.
- **A notice nobody scripted.** The walk tick that drains the Incense window's last count locks the player's movement and shows a one-line panel, and the panel waits for a confirm or cancel edge (retail `FUN_801D0B90`'s zero edge and `FUN_801F1E48`; [`field-menu.md`](../../subsystems/field-menu.md)). No script runs under it, so none of the pad holders the hand pages is up. The walk and the lean answer it as a player does - pad released, Cross, until it is gone (`answer_notice`).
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

## Pad beats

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
  ([the shortcuts](shortcuts.md)). `LEGAIA_FGL_PAD_PROPS=0` places it on every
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

## Budget and plan memory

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
good (`taiku`'s escape, [route notes](route-joins.md)). The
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

## Overworld diagonals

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

## Crossing scenes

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
