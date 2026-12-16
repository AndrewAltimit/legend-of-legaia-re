# Full-game ladder: how the pad tier walks

Part of [the full-game ladder](../full-game-ladder.md): the pad tier's walk planner.

The pad tier repeats the route from a fresh seed with the random-encounter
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
  arrival bracket (see [`field-locomotion/doorways.md`](../../subsystems/field-locomotion/doorways.md#the-arrival-bracket)),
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
  sub-ops `0x1C` / `0x1D`, [`move-vm-overlay-ext.md`](../../subsystems/move-vm-overlay-ext.md)),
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

<a id="a-door-past-an-exit"></a>

## Doors behind an exit

A door tile reads as a wall from inside, so a plan toward a door band
routinely ends a tile or two short and the follower presses on at the band.
One case looks the same and is not a door frame: a band whose tile is open
floor in the part of the map beyond one of the scene's own exits. The lattice
enters such a tile once the wrong doors are no longer kept off, by a route
that crosses one of them, and the plan from inside stops against the wall
between the two.

`concnow` is the case. Its `.PCH` names P2[18], the record that changes scene
to `conc2`, on (15, 41) and (37, 104). Both stand outside the town: every
route onto either crosses the band to `map03` at (27..34, 15), and the walk
from inside ends at (15, 42) and (35, 104), against the town wall. The story
reaches P2[18] through P2[17]'s spawn (`44 62`), after the vision P2[16].

The hop (`pad_hop`) tests each door band it would walk to
(`past_an_exit`): when the plan ends short, it plans again from that cell
with nothing kept off, and a route that reaches the tile itself, runs sixteen
tiles or more and crosses a tile the first plan avoided puts the band behind
every door a walk can try. When the best band left is such a one, the hop
fails without a walk and the scene's beats are played, which is where the
record's own story route is. A walk to both of `concnow`'s tiles crossed the
map twice through its random fights before the beats ran.
