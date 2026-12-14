# Full-game ladder: route notes

Part of [the full-game ladder](../full-game-ladder.md): split parties, pickers and staged fights, Sol Tower and Nivora.

Scene-specific facts the route and the pad hand depend on. Each is a property of the disc's scripts, cited by scene and record.

## Split parties, pickers and staged fights

- Inside an armed three-actor talk (`43 02`) each party member stands in
  its own part of the map, and the pad hand presses Square - the edge the
  talk controller `FUN_801D27E0` reads - to hand control to the next member
  when a walk-on beat is out of the leader's walk component. A tunnel end
  hands control on by itself: its record raises the leader's presence flag
  and the controller arms on that under the running script
  ([the leader swap](../../subsystems/cutscene/script-helpers.md#a-script-hands-control-on-by-raising-the-leaders-flag)).
  Three rules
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

## Sol Tower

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
  ([a maze of stones and closers](story-gates.md#a-maze-of-stones-and-closers)); with `0x403` up every stone's
  spawn pass raises its flag at once, the arrival burst the retail captures
  show.

## Nivora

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
  actor holds the flag up ([a maze of stones and closers](story-gates.md#a-maze-of-stones-and-closers)).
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
  ([the spine](spine.md)). Without it the run reaches `doman` and `nilboa`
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
  in the bag ([an errand the story waits on](story-waits.md#an-errand-the-story-waits-on)), and a party that
  meets it with one Healing Flower loses it.
- Past the tunnels, the Delilas duels (P2[3]'s branch once all three tunnel
  ends are reached: Che against Gala, Lu against Noa, Gi against Vahn) are
  fought one member at a time out of the party's one bag
  ([guards and boss reads](boss-reads.md)).
- Koru (P2[20]'s challenge, F32, 20000 HP) is a race against its round-4
  finisher ([`KORU_MONSTER_ID`](boss-reads.md)), won on Miracle Arts and the
  AP to pay for them. A Miracle costs nine presses at the arm's price (30), 270 from the
  action gauge, and a Fury Boost lifts the gauge to `base * 7 / 5 + 8`, so it
  fits from a base AGL of 188. The anchors' party holds that at level 25
  (Vahn 202, Noa 189, the AGL Boost accessory's +20% included). AGL grows by
  its own divisor in the level-up applier (`0x18C0` against every other
  stat's `0x24C0`, [`level-up.md`](../../subsystems/level-up.md)). The run's party
  reaches `nivora_late` at AGL 191 / 211 / 173 and, carried past the ledge,
  beats Koru on its first attempt, dressed for the race at the door. The ledge band P2[20] is
  reached from its other tiles ([how the pad tier
  walks](pad-tier.md)), and the stretch then plays the chain
  that opens `deene`'s dock ([overworld and dungeon
  joins](route-joins.md)) on its way to the `son` boat.
