# Full-game ladder: overworld and dungeon joins

Part of [the full-game ladder](../full-game-ladder.md): the overworld and dungeon joins.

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
  ([`field-oddities.md`](../../reference/glitches/field-oddities.md#no-encounters-in-jettes-absolute-fortress)):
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
  ([how the pad tier walks](pad-tier.md)). While the clock runs
  it also flees every random fight. Zora itself (Glare petrifies, and a
  petrified member counts as down for the whole battle) is the remaining
  risk: the hand buys no Stone Amulet (Sol's bakery), and a stream can lose
  it on every reload. From the landing at (90, 85) no walk reaches
  `concnow`'s portal (66, 101); `son` P1[4], on `0x380`, spawns the
  crossing that lands beside it, hence `conkram_past`'s `son` waypoint.
- From `zora_castle`, `concnow`'s way into Conkram's past is the walk-on
  P2[17], which spawns P2[18] (`0x3F` to `conc2`) once the visions P2[13]
  .. P2[16] have run. The `.PCH` also names P2[18] on (15, 41) and
  (37, 104), and neither is a way in: both tiles stand outside the town,
  every route onto them crosses the band to `map03` at (27..34, 15), and a
  walk from inside stops against the town wall at (15, 42) and (35, 104).
  The hop reads a door band that way before it walks
  ([doors behind an exit](pad-tier.md#a-door-past-an-exit)). The gate
  guards P1[12] / P1[13] stand at `(11520, 15232)`, inside the gate's wall
  line (collision rows 118..121, cols 88..91), which their talk paints
  open (`4C 70`, cols 89..90) once `0x3EF` is up, raising `0x5F8`. The
  facing probe cannot reach them from either side (the wall stops the
  player at `z = 15038` north and `z = 15424` south; the probe reaches 64
  ahead plus a 72-unit box). What it reaches is P1[26], an undrawn
  placement one tile in front of them at `(11520, 15104)` whose
  interaction is `B1 3D 08`, the touched mark on guard P1[13]: a talk
  proxy (see [`field-locomotion.md`](../../subsystems/field-locomotion.md)).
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
