# Full-game ladder: what it cannot measure

Part of [the full-game ladder](../full-game-ladder.md): what the ladder's tiers do not prove.

- The seated tier places the player. It proves doors, scripts, gates and the
  scene graph, not locomotion; the pad tier is the locomotion claim.
- The seated tier seats the player past NPC bodies. The pad tier does not: its
  session arms `npcs.solid` as both play hosts do, and the walk plans round
  bodies ([solid NPCs](diagnostics.md#solid-npcs)). `LEGAIA_FGL_SOLID_NPCS=0` is the old walk through
  them, whose [gate replay](../gate-replay.md) stops where a villager's box stands
  on the walk on retail.
<a id="the-hands-wall-test"></a>

- The hand's step tests walls with the players' footprint, three points 47
  or 48 units ahead ([wall probes](../../subsystems/field-locomotion/collision.md#wall-probes)).
  `LEGAIA_FGL_EDGE_PROBES=0` tests the player's centre alone, and that walk
  can take a line no player can: one let it ride `station`'s lift while the
  story holds it shut
  ([the case](../../subsystems/field-locomotion/collision.md#a-wall-that-is-the-only-gate)),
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
  ([how the continuous hand plays](continuous-hand.md)).
- The segmented fighter guards only a foe that hits hard every other
  round, takes the target cursor where it opens (only the continuous hand
  [aims](continuous-hand.md), at a foe's elemental weakness or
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
