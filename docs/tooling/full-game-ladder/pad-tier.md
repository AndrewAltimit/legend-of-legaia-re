# Full-game ladder: how the pad tier walks

Part of [the full-game ladder](../full-game-ladder.md): the pad tier's walk planner.

The pad tier plays the route from a fresh seed with random encounters on, with pad input only,
through the same waypoints and beats as the seated tier. It plans with an A* search over the
collision lattice (`World::field_dir_blocked` and the actor boxes) and follows the plan with a
walker that converts map directions to pad directions for the current camera (a shortened `critical_path_replay` walker).

The separate parts of a field map are joined by doors, hops, pads and lifts, since a town's house
interiors are in the same map as its street. The planner turns each into an edge:

| Link | What it is | Leads to |
|---|---|---|
| [kind-0 teleport](#doors-over-a-teleport) | a map tile, often under a closed door prop | its landing cell |
| [object door](#object-doors) | a walk-touch placement whose record moves the player | where the record leaves the player |
| [ledge hop](#ledge-hops) | a walk-on record that arcs the player (op `0x43`) | the last arc's landing |
| [warp pad](#warp-pads) | a walk-on record that snaps the player | the last snap |
| [transporter](#transporters) | a walk-on record that walks the player (op `0x47`) | the last leg's tile |
| [lift](#lifts) | a walk-on record of compass legs (ops `0x37` / `0x41`) | the band tile plus the legs |
| [clock pad](#clock-pads) | a pad whose landing changes with time | one edge per phase |

All of them are read under the live story flags. The walk-on links are gate-1 tiles whose
partition-2 record the live flags let spawn, and whose player moves are on the `0xF8` channel.

## Doors over a teleport

A closed door prop over a teleport is solid from every side. The planner counts it as open,
because pressing into it is the touch that opens it (`31 00`). A prop is over a teleport when its
box centre is within the tile's half-tile margin, or its anchor tile is one step from it (`dolk`'s
inn stair door is anchored at (76, 121), in front of the (76, 122) teleport).

Other props that open and count as open:

- A touch-class door whose touch reaches `31 00`, wherever it stands: `jiji` P0[0], the door
  across the corridor to the `map02` mouth at (66, 96).
- An interact-class prop (`31 1E` in its spawn prologue) whose resumed record reaches `31 00`. It
  opens on the action button, which the follower taps: `chitei2` P0[2], the gate at (41, 122) in
  front of the kind-0 teleport at (41, 124) into the Jette pocket.
- A prop whose resumed record parks itself on the hide tile (`23 7F 7F`): `vozz` P0[1], the
  thickets across East Voz's paths, once `0x079` is up, the flag that P1[1] raises with the item
  that cuts them.

The touch is read from the record's resume point (past its first `21`), with story-flag tests
followed against the live flags. A door whose opening is behind a box test of the player opens
only from a cell inside that box: `ropeway` P0[2], the Octam station door, opens for a player on
tiles (27..30, 33..34) and is a wall from the corridor south of it.

## Object doors

An object door is an edge wherever the leading actor probe reaches its contact box, including
through the wall that the door is set in. A second door leaf beside the contact also counts as
open. A lift ride lands on the partner's platform under the engine's arrival bracket
([`field-locomotion/doorways.md`](../../subsystems/field-locomotion/doorways.md#the-arrival-bracket)),
so its edge ends on each cell just out of the platform's reach that the landing's pocket opens
onto. A plan that starts under a live bracket walks the platform freely.

## Ledge hops

A hop's body arcs the player to one landing tile (op `0x43` sub-0/1/A/B). Mountains join their
terraces this way: the way down from `rikuroa`'s summit is a kind-0 teleport into the west strip
and then the P2[6..25] hops. A chain of hops without a branch lands where its last arc does:
`nilboa`'s stepping stones (P2[8], P2[9], P2[12], P2[13], two or three arcs each) join the ledge
pocket below Nivora's summit to the teleports toward the `map03` door.

A record with branches is followed as the dispatcher would run it:

- A box test of the player is followed from the band tile that is stepped on: inside the box falls
  through and outside skips (case `0x4D`).
- A random branch (`4E 00 40`, `Rand() & 0xFF`) is followed both ways and gives a landing only
  where both agree.
- A record that forks around more than one arc on a picker or a flag it cannot read is left out.

`rikuroa`'s terrace pair uses the first two: once `0x282` is up, P2[45] hops the party down from
row 109 to 111 and P2[60] hops it back up to 108, each out of whichever box the tile is in, or
after a random stumble to the same row.

The beats pass does not walk a band as a beat when every tile of it is a link and its record, with
what it spawns, raises no flag that the world lacks apart from those it lowers again. Otherwise
that pair sends the party up and down until the walk gives up, possibly on the wrong side.

## Warp pads

A warp pad has no arc. Its player snaps (`0x23` MOVE_TO / `4C 51`, on every story-flag branch) all
land on one tile, and it leaves the scene by neither `0x3F` nor a movie. Rogue Tower's floors are
joined only by these: `rugi` P2[0..37] fade out, test `0x462` and snap the party to one landing on
either branch.

A pad without a fork that seats the player somewhere else on the way lands where its last snap
does, provided that it lowers every story flag it raises: `garmel`'s transport pads P2[0] / P2[1]
/ P2[8] / P2[9] show the tank room at (8, 117) and then seat the party on the far pad. A record
that leaves a flag up is a story beat (`rayman` P2[19] seats the player three times and raises
`0x1FC`).

## Transporters

A transporter's player moves are walk legs (op `0x47`, `C7 F8 x z mode`), such as `deroa`'s shaft
platforms (P2[12] / P2[13] / P2[14]), which carry the player across the walls between its rooms. A
record whose only forks are story-flag tests is followed under the live flags: the hub P2[11]
sends its platform to one of three rooms by the `chitei2` Rapid Transport switches' `0x4EF` /
`0x4F0`.

On that path a player snap (`A3 F8 x z`) counts as a landing too. Rogue Tower's upper pads (`rugi`
P2[40..61]) walk the party onto the pad and then snap it to the partner pad while `0x462` is
clear, or back to the hub (86, 59) while it is set (see [clock pads](#clock-pads)). A leg's
encoded point can be inside the pillar beside the platform (the hub's west leg, `0xB6`), so a
landing in a wall cell is moved to the nearest open cell.

## Lifts

A lift's player moves are compass legs (`B7 F8 d n` / `C1 F8 d n`), with no fork, and it lowers
every story flag it raises. Each leg moves the player `rate * (n & 0x3F)` units along compass `d`
(rate `0x80` for `0x37`, `0x40` for `0x41`; the axis signs are the table at `0x80073F14`, the walk
kernel `FUN_8003774C`'s arm). Legs that end within a tile of where they began are a step back off
a band, not a ride.

`dohaty`'s stairs (P2[3..8]) join the castle's floors this way. Without them, a run that walks in
from `map02` stands in the entry hall, cut off from P2[9] / P2[10], whose `0x345` is what the
entry script spawns the closing beat P2[13] on (`0x1D4`, which every `station` placement waits
on).

## Clock pads

A clock pad's landing forks on a flag that the scene's own ambient move-VM stagers write
(`2F 1C flag` / `2F 1D flag` in the prescript records, ext sub-ops `0x1C` / `0x1D`,
[`move-vm-overlay-ext.md`](../../subsystems/move-vm-overlay-ext.md)) and no field script does, so
the landing changes with time. It is an edge to each phase's landing, and the phase that the flag
is not in now costs more by the wait.

In Rogue Tower the flags are `0x462` and `0x463`. The cycler idles until `0x594`, raised by the
entry cutscene P2[72]. One lap (prescript record 34, `asset move-disasm prescript`) is `WAIT 600`,
fourteen `WAIT 3` with `0x463` up, then `0x462` up across a count-3 loop (four turns of one
`WAIT 16` and four `WAIT 3`) and one `WAIT 16` with five `WAIT 3`, then ten `WAIT 3`. At the
field's two-vsync step a `WAIT n` holds `n / 2 + 1` passes, so `0x462` is up for 87 passes of
every 436, which is 174 frames of every 872 on `World::frame`, the count that the follower uses.

The upper pads P2[40..61] land on their partner while `0x462` is down and on the hub (86, 59)
while it is up. The hub's own pad P2[62] lands on (86, 53), which is P2[40]'s tile, so the step
onto a pad tile that the player landed on is planned from the cell beside it.

### Timing the step

The follower keeps the shortest run of each phase it has seen, and steps onto the pad only if the
wanted phase will still hold when the pad tests it (`PHASE_TEST_LEAD`: the walk leg onto the pad,
its fade, and the 80 wait frames before P2[40]'s `74 62 69 00`). A phase shorter than that is not
planned through, so the hub landing is not used once `0x462`'s run is known. A flag that has not
changed for 4000 frames is not waited on; Rogue's fight P2[38] raises `0x46A`, on which the cycler
stops.

The continuous hand does not walk clock pads as beats when their records raise no flag that the
world lacks. Walked as beats, `rugi`'s twenty-two upper pads P2[40..=61] each cost a few thousand
frames, and a run whose first walk to Rogue's band P2[38] failed had used up its frame budget
before it reached `deroa`.

A phase can be timed only while the flag is watched, and the follower does not watch it while a
script runs. A pad ride is three hundred frames of script, longer than `0x462` stays up, so
afterwards the flag may be clear in a later lap. The known start of a phase is therefore kept
across a gap only when both phases have been timed and less than a lap has passed since; otherwise
the follower waits for the next change. A run is timed only between two changes that were both
seen. Without this rule, a walk that rode a pad every lap timed the clear phase at 2442 frames and
then 1570, where a fully watched lap gives 698, and stepped onto P2[44] as the phase was ending.

<a id="a-door-past-an-exit"></a>

## Doors behind an exit

A door tile is a wall from inside, so a plan toward a door band usually ends a tile or two short
and the follower presses on at the band. A band can also be unreachable in a way that looks the
same: its tile is open floor beyond one of the scene's own exits. The only route to it crosses
another door, and the plan from inside stops against the wall between.

`concnow` is such a case. Its `.PCH` names P2[18], the record that changes scene to `conc2`, on
(15, 41) and (37, 104), both outside the town. Every route to either crosses the band to `map03`
at (27..34, 15), and the walk from inside ends at (15, 42) and (35, 104), against the town wall.
The story reaches P2[18] through P2[17]'s spawn (`44 62`), after the vision P2[16].

`pad_hop` tests each door band for this (`past_an_exit`). When the plan ends short, it plans again
from that cell with no doors avoided. A route that then reaches the tile, runs sixteen tiles or
more and crosses a tile that the first plan avoided shows that the band is outside. If that is the
best band left, the hop fails without a walk and the scene's beats are played, and the
story reaches the record through them.
