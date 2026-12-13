# Full-game ladder: talks and mazes

Part of [the full-game ladder](../full-game-ladder.md): talks the story reaches from elsewhere and a maze of stones and closers.

## Talks the story reaches from elsewhere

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
  ([an errand the story waits on](story-waits.md#an-errand-the-story-waits-on)): `koin2` P1[19], Emperor Etora,
  gives the password from the throne room at (20, 9), off another `kor` door.

What it still does not do: sell outside an errand, use magic outside
battle, or leave the cheapest route for a chest that sets no flag an anchor
carries.

## A maze of stones and closers

`korb3`'s maze ([route notes](route-notes.md#sol-tower)) and the two box tests on the way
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
  reached `nilboa` barred ([Nivora](route-notes.md#nivora)).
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
