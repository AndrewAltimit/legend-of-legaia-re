# Full-game ladder: talks and mazes

Part of [the full-game ladder](../full-game-ladder.md): the rules for talks, props, switches and
box tests, most of them found in `korb3`'s maze, `doman` and `nilboa`.

<a id="talks-the-story-reaches-from-elsewhere"></a>

## Talks that depend on other scenes

- **Talks with nothing to say yet.** A talk that ran and raised nothing is remembered with the
  state of the system flags that its record tests. It is tried again in the same round once a
  later talk has moved one of them, before the round's walk-ons can carry the party off. `doman`'s
  P1[3] has nothing to say until Dr. Usha (P1[15]) has raised `0x379`, and the band walked after
  her talk rides the lift up to the street.
- **Dreams** count as visits. A waypoint whose arrival script carries the party straight back
  where it came from counts as visited when the stay moved a system flag (`urudre3` P2[0] raises
  `0x3F4`, on which `uru`'s entry script plays the waking).

- **Talks in another room.** At a waypoint, a story talk outside the player's walk component is
  reached by a round trip through a neighbouring scene that lands on its side, errand talks first
  ([required errands](story-waits.md#an-errand-the-story-waits-on)). `koin2` P1[19], Emperor
  Etora, gives the password from the throne room at (20, 9), off another `kor` door.

The continuous hand does not sell outside an errand, use magic outside battle, or leave the
cheapest route for a chest that sets no flag that an anchor carries.

## Talks that test a box

Some records run their story only while the player stands in a box of tiles.

- **Arming the box.** A partition-1 record whose first instructions box-test the player (`CD F8`)
  runs once its talk has armed it. When it raises a still-clear flag that the next anchor carries
  or a partition-2 record of the scene tests, the hand talks to it, steps into the box, and then
  goes straight onto the band that waits on what it raised.
- **Where to stand.** The `CD` box test compares `(x - 0x40) >> 7`, the actor's own tile, half a
  tile off the dispatch tile in which a walk arrives, so the hand steps onto the box tile's
  middle.
- **Boxes that only call a lift.** A box record whose only raise is a flag that the scene lowers
  again is stood in only while a story talk waits in another walk component.

- **A lean that misses.** Which stand's lean lands the facing probe on the actor depends on where
  the walk left the player and on the frame on which the step lands. With retail's tick order, the
  lean on `jouinc` P1[8] (box (3..4, 9..10)) from (4, 9) misses on some streams, and a placement
  there releases the talk with no flag. The hand walks to each other stand and leans from there
  before it places anyone, and the placement starts from where the first lean began.

### Dr. Usha's intercom

`doman` P1[18], the intercom at (40..41, 81), asks for the password (the code lock, then `0x36E`)
and calls the lift (`0x371`). The lift band P2[7] (41..43, 83) loops on `0x371` and rides the
party down to the lab. Walked in record order, P2[3] would send the lift back up first; after the
ride the round's other walk-ons wait for the next round, whose talks come first.

The stand for it is a six-unit strip. The scratchpad flag `0x20000` is up in `doman`, so the box
test takes the `x >> 7` form, and the box row ends at z `10495`. The facing probe reaches the
intercom (centre z `10624`) only from z `10490`. A lean from inside the box steps eight a frame,
so one that starts at z `10448` lands on `10488`, then `10496`, outside. The hand then backs off
one step at the other speed (R1 inverts Field Move, twelve a frame) and leans again, which moves
the landing by four. A run that leaves `doman` short of Dr. Usha's `0x370` reaches `nilboa` barred
([Nivora](route-notes.md#nivora)).

### Split parties

- **A member standing in a box.** When a talk's record tests a clear flag that the entry script
  raises inside a player box test, the talk is played from a split party (`43 02`). The leader
  walks to the box's middle (the entry script carves its edges out with half-tile `4C E4` tests)
  and hands control on with Square, each member in turn, until the flag stays up behind it.
- **A box for a named member.** When the entry script tests a named member's actor on the same box
  as the leader's (`nilboa`'s `CD 31`), that member takes control and walks in, and control passes
  on until the leader is a member who can walk to the talk. The talk's actor is read again after
  every swap, since the swap's own record moves it.
- **Stones before bands.** Inside an armed three-actor talk a gate stone may be in another
  member's part of the map, and the band at the end of a member's tunnel ends that member's part:
  the swap passes it by from then on. Each round therefore plays the gate stones before its
  walk-on bands, handing control on with Square until a member can walk to the stone. `nilboa`'s
  Shield Control Panel (P0[6], `0x458`) and the snowball over the gap (P0[10], `0x475`) are in the
  Wind Ravine member's tunnel and clear the walls in the other two. Left until after that member's
  tunnel end P2[2], neither is reached again, and P2[1] / P2[3] lie outside every member's walk
  component.

<a id="a-maze-of-stones-and-closers"></a>

## The `korb3` maze

`korb3`'s maze ([route notes](route-notes.md#sol-tower)) opens gate by gate from the hall in which
the party arrives. A gate stone is a prop whose touch clears walls (`4C 70`).

### Gate stones

- **Only from where it can walk.** A stone is examined from a tile beside it that the walk reaches
  from where the party stands. One that it cannot reach waits for a round in which an opened gate
  leads to it. Other props are examined from any side, as the segmented passes do.
- **Seats.** A seat beside the tile on which the prop's centre lies counts too, walked up to until
  the facing probe reaches it (`korb3` P0[3] is examined from the corridor at (47, 31)). After
  every other seat, so does a tile two out on each axis: an object's box (`0x50` either side of
  its footprint centre) can fill the seat beside it, and the probe still reaches it from the tile
  beyond (under the players' footprint; the centre test walks into the seat beside it). `balden`'s
  prop at (12912, 11336) is in a nook walled west and north and closed by a ledge to the south,
  its box fills (101, 88), and the pad hand examines it leaning west from (102, 88).
- **Through a wall.** A stone that was leaned on from every reachable seat without being reached
  waits as well, because under the players' footprint those seats face it through a wall.
  `korb3`'s ring stones are in the ring corridor, and the hall's seats face them through the inner
  wall's diagonal runs. A placement there would press the stone through the wall.
- **Already open.** A stone whose walls are all clear is left alone: it would only arm the band on
  the near side, which walls the gate up in front of a party walking through.
- **Off the centre line.** A walk that a prop's box holds a few units off the corridor's centre
  line, where the tile's centre is clear, steps back onto the line (the follower's dead band
  otherwise ignores so small an offset; P0[3] stops a walk 8 units west of it).

### Bands that close a gate

A walk-on record that raises no system flag, lowers one that the next anchor carries and walls
tiles up (`4C 71`; `korb3` P2[4..13]) is never walked as a beat, but a walk may cross one, because
the bands one step past each gate are on the only way through it. A band that lowers a flag
without walling anything keeps the ordinary rules (`rikuroa`'s terrace hops).

## Switches and doors

- **A switch stays solid after its press.** `korb3`'s switch P0[18] opens its partner with
  `B1 13 00`, which `FUN_8003C83C` resolves to object `0x13` (P0[19]) and not to the switch, so
  the switch's own box (centre `(4800, 4720)`, half-extent `0x50`) still blocks. A walk north from
  the hall stops at Z `4862`, where the leading probes 64 units ahead touch the box, short of the
  centre `4832` of the cell from which the lattice turns east. The planner therefore enters a cell
  only when the probes from its own centre clear the bodies ahead in the direction from which it
  is entered, the goal cell excepted.
- **Switches first.** A prop whose script, under the live flags, runs `B1 <object> 00` at a placed
  object that stands solid is a switch. Each beat round examines the switches first, so that the
  doors they open are open for the walks that follow. `jiji` P0[3] opens the corridor door P0[1],
  and `bylon`'s wing switches P0[12] / P0[13] open the south doors P0[16] / P0[18] that the north
  entrance shut (the way out to West and East Voz).
- **Switches for a crossing.** A crossing that a far door's hop cannot finish presses the scene's
  switches and tries the hop again, before it settles for any door, and once more from where the
  walk stalled. The pad hand walks to each lever, nearest first, skips one that it cannot walk to,
  and hands back to the crossing at the first press that opened or shut a door. `bylon`'s west
  wing is an airlock whose hall door P0[19] shuts the south door P0[16] as the party walks in.
  Walked to, the switch P0[12] is reached through P0[19] and opens P0[16] with the party inside;
  pressed from outside, it works the airlock the wrong way round.
- **A door that opens itself.** A door's touch may aim its `31 00` at its own id (`B1 <own> 00`):
  `bylon` P0[19] opens that way once `0x2A0` is up, and the planner counts it open like a bare
  `31 00`. A touch loop that only pokes another actor's channel opens nothing: `bylon` P0[20] runs
  `B1 45 08` and stays shut until the tree revives.
- **A key before its lock.** A prop whose record tests a flag that another listed prop raises
  plays after that prop: `dolk`'s Sunrise Gate P0[15] inserts the key only once the case P0[19]
  has given it (`0x26B`). A flag write in a partition-0 record counts as script, and not as a text
  byte that happens to spell the op, when the record's control flow reaches it (`dolk` P0[19]'s
  `52 6B`).
- **A prop that carries the party away** waits. A prop on a teleport's source tile is played only
  at the end of a round that gained nothing else. `taiku`'s Mist Generator door P0[5] plays its
  one-shot "locked" scene (P2[25], latch `0x518`) and leaves the party north of the lift lever
  P0[7]; played first, it starts the escape where no walk reaches the lift before its clock
  (`0x396`) runs out.
- **Leaves that open nothing.** A prop whose touch body is only `21` and jumps is not counted open
  over the teleport on which it stands: `cave01`'s rock P0[0] opens from P2[13] (`B1 00 00`), not
  from contact. Nor is one whose touch only puts up a line (`1F` text pages and the one-byte
  no-ops). Night Conkram's house doors (`conc3` P0[2..=9]) do that on every touch and never run
  `31 00`; counted open, the route to `conc2`'s door (29, 66) would run through P0[3]'s box, which
  takes the street at (20, 35).
- **NPC bodies never seal a pocket by themselves.** The probe test around a standing NPC is
  coarser than the locomotion, which slides past a body at sub-cell offsets that the lattice does
  not hold. `deene`'s entry corridor reads sealed by P1[4] and P1[5] at (18, 46) / (17, 46), yet
  the player leaves it between them at (17, 47). A plan that the NPC bodies alone keep from its
  goal is searched again without them, and the follower's stall handling answers a body that does
  block.
