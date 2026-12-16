# Full-game ladder: what it cannot measure

Part of [the full-game ladder](../full-game-ladder.md): what the ladder's tiers do not prove.

- The seated tier places the player. It tests doors, scripts, gates and the scene graph, and not
  locomotion, which the pad tier tests.
- The seated tier seats the player past NPC bodies. The pad tier arms `npcs.solid`, as both play
  hosts do, and walks round them ([solid NPCs](diagnostics.md#solid-npcs)).
  `LEGAIA_FGL_SOLID_NPCS=0` walks through them, and such a run's [gate replay](../gate-replay.md)
  stops on retail where a villager stands in the way.

<a id="the-hands-wall-test"></a>

- The hand tests walls with the player's footprint, three points 47 or 48 units ahead ([wall
  probes](../../subsystems/field-locomotion/collision.md#wall-probes)). See [walking with the
  footprint](#walking-with-the-footprint).
- The seated tier talks only to NPCs whose record reaches a flag the next anchor carries or a
  destination the route needs, and picks conversation options by rotation, without reading them.
  Neither segmented tier buys anything, and only the pad tier opens the pause menu (to heal, or to
  equip a guard against a boss's element on a retry). A beat that waits on a purchase or an equip
  is reported as a stall. The continuous run's hand does buy ([how the continuous hand
  plays](continuous-hand.md)).
- The segmented fighter guards only against a foe that hits hard every other round, takes the
  target cursor where it opens (only the continuous hand [aims](continuous-hand.md), at an
  elemental weakness or the lowest HP), changes equipment only against a boss's element after
  losing to it, and flees random encounters. A fight that needs more is reported as a wipe.
- The pad planner finds a crossing scene by trial. It does not read which side each door lands on,
  and a crossing whose side depends on story state needs that beat played first (see [talks that
  hand off](#talks-that-hand-off)).
- The segmented pad hand heals only with items it already carries and with a free or affordable
  rest in a scene without encounters, and avoids encounters only with an Incense it carries. It
  does not buy items or use magic.
- Routes follow `0x3F` names and FMV hand-offs, and prefer walk-on bands. A transport that an
  entry script spawns on a story flag is an edge of the scene it leaves to, taken on arrival, and
  the graph does not model it (`map01`'s P1[0] spawns the P2[31] / P2[32] flights on `0x2C3` /
  `0x2C5`; `station`'s spawns the P2[23] crossing to `map03` on `0x36B`). Op `0x3E` with
  `op0 >= 100` is the minigame door-warp and not a transport.
- Waypoints are set by hand in the spine from the anchors' flag differences. A stretch whose
  retail path left no flag that the census can place has none.
- The chapter-1 anchors come from several sessions, some with cheat-seeded parties, so each seeds
  its segment as that session was and not as one playthrough.
- A card save whose scene is off the route between two milestones (the endgame card's last save,
  on `deene`) anchors no milestone.

## Talks that hand off

A talk counts as a story beat when it sets a flag that the live state lacks and changes scene to
one whose entry script tests that flag. `suimon`'s Water Gate Controller (`P1[4]`) sets `0x2C6`
and enters `map01` at `(0, 0)`, which is retail's own landing for a cutscene visit. `map01`'s
`P1[0]` spawns the drain (`P2[15]`, `0x2C6` -> `0x2C7`), which returns the party to the drained
chamber, where `suimon`'s `P1[0]` sets the water gate's `0x27B`. Only the last of these flags is
in the next anchor, so a test of the anchor's flags alone never picks the controller. After a
crossing whose beat changed scene, the landing's arrival scripts run before the position is read.

## Walking with the footprint

`LEGAIA_FGL_EDGE_PROBES=0` tests the player's centre alone, which allows lines that no player can
walk. One such run rode `station`'s lift while the story holds it shut ([the
case](../../subsystems/field-locomotion/collision.md#a-wall-that-is-the-only-gate)), and it
examined `korb3`'s ring stones through the corners of the inner wall. The footprint stops the
player earlier than the centre would, and these rules apply under it (except where noted):

- **A beat that undoes another is not played.** This is one whose record clears a reach flag that
  the world holds and raises none that is missing. `chitei2`'s P2[3] raises `0x3C8` and P2[2]
  clears it; a pass that walked P2[2] again for its other flags kept P2[11] (`0x470`) waiting on
  P2[3] round after round.
- **The footprint is tested at every point of a lattice step.** A step that stops short of the
  next cell's centre costs more. One that leaves the player on another tile than the lattice names
  is refused, because the search kept clear of the bands on the named tile only.
- **A small offset from the route is corrected when it puts the player on another tile.**
  Otherwise a few units are ignored. `deroa`'s walk back past the transporter hub held `x = 7546`
  against a line at `x = 7552` and stepped onto the hub's band at (58, 103).
- **A walk-on record's landing includes a compass leg after its walk leg** (`B7` / `C1 F8 b0 b1`,
  `rate * (b1 & 0x3F)` along `b0`'s direction). `deroa`'s hub P2[11] walks the player onto a shaft
  room's platform and then a tile north, past a wall row that the footprint does not cross.
- **The seated hand steps off a touched door's tile and back on when the touch set nothing**,
  under either test. Vahn's front door (`town01` P0[29]) arms the measuring band P2[5] on the tile
  it is touched from, and a band fires on the step onto it.
- **A walk out stops when a script on it clears a flag that the next anchor holds**, and the
  scene's beats are played again first. `chitei2`'s P2[11], the fight at the switch room's mouth,
  clears the switch's `0x4F0`, by which `deroa`'s hub sends its platform; without the stop, the
  hub took the party to a shaft room with no way on. The switch room's only way out crosses that
  band, so the order is switch, fight, switch again, as in retail. The stop is taken once per
  place and set of flags in a stretch, since some beats raise the same flags again and the way out
  crosses the same script (`chitei2`'s car between (98, 102) and (94, 22) clears one on its ride).
