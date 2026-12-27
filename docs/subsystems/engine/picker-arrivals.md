# Engine: picker arrivals and selector beats

Part of [the engine reimplementation](../engine.md): picker door arrivals, reviewed picker seats, selector entry beats and pass-through scenes.

## Picker door arrivals

Every retail scene change carries its arrival: the field VM's `0x3F` op names the destination scene, the entry tile and a facing sector. `legaia_engine_scene::scene_arrivals::ArrivalCatalog` walks every scene's MAN for those ops (`man_edit::scene_change_sites`, the enumeration the door randomizer edits) and keys them by destination. The catalog is built once per `SceneHost`, on the first picker entry. Each arrival is classed:

- **Entrance** - an overworld (`map01..03`) entrance into the scene, the town or dungeon gate: a walk-on tile, or an object-bound mouth whose partition-0 record a gate-0 trigger binds (`man_edit::site_record_slots`; `map01` `P0[6]` is the Garmel mouth, [world-map.md](../world-map.md#scenes-and-entrances));
- **Walk door** - a field-scene door whose carrying partition-2 record a `.MAP` gate-1 walk-on trigger spawns (`man_edit::site_p2_slots` joined to the source scene's trigger table);
- **Scripted** - any other `0x3F`, a scene change a script or cutscene runs.

`ArrivalCatalog::ranked` orders one scene's arrivals:

1. Class first: entrance, then walk door, then scripted.
2. Then the arrival tile more inbound sites share.
3. Then disc order: source scene in CDNAME order, then the op's offset. Arrivals that share a tile collapse onto the first.

The entry seat is the first ranked arrival that `World::picker_arrival_seat` accepts once the scene's grids are loaded. The position must be clear of the wall bits and must not be on a kind-0 teleport pad or a gate-1 walk-on trigger, and the player must be able to walk away from it. It must also stand in a room: an open region reaching fewer than three map edges, of at least `PICKER_ARRIVAL_MIN_REGION_SUBCELLS`. That rejects the open space around a map, where cutscene hops park the party at tile `(0x7F, 0x7F)`, and sealed pockets. The arrival itself is taken when either rule accepts it:

1. Retail's standing rule, the collision grid's wall bits alone (the wall-bit regions `World::picker_arrival_seat` builds). This seats the arrivals the port's walk-visible floor filter leaves off its authored area, Rim Elm's gate among them.
2. The authored-floor rule the cold seat uses (`field_spawn_is_valid`). This covers the towns whose wall grid leaves the land beyond their gates open to the map edges.

A door tile is often a wall cell (a door is a gap in a wall) or a trigger, so an arrival neither rule takes is rescued within the seat-rescue radius, strictest first: the nearest whole tile whose four sub-cells pass both rules, seated at its centre `(tile << 7) + 0x40` as retail seats; then the nearest sub-cell passing both; then the wall rule alone; then the floor rule alone. The whole-tile tier keeps a rescue off the door frame. `garmel`'s entrance tile `(0x14, 0x09)` is the gate-1 trigger of its arrival beat `P2[10]`, with the exit-to-`map01` row one tile north; a sub-cell of the jamb beside it passes the wall rule, and the whole-tile tier seats the party one tile into the hall instead.

Unlike the cold seat, an arrival need not be in the scene's largest region: a dungeon whose floors are disconnected rooms is entered through a door into one of them. The party faces along the arrival's sector, as through the door itself.

When every arrival is rejected, or no door leads to the scene, the scene's own scripts name the next seats: a `MOVE_TO` aimed at the player (`A3 F8 xb zb`) or a `4C 51` run-to-tile poke on it (`CC F8 51 xb zb ..`), in disc order (`ArrivalCatalog::own_seats`, class `OwnSeat`). They are tried the same way, but only when retail's cold seat `FIELD_COLD_SPAWN_XZ` does not stand there; where it does (`town0b`, a Rim Elm variant) the cold seat is kept.

`town0e`, the ending's Rim Elm, is the scene this serves: retail enters it only from FMV 8's hand-off, which writes no entry tile, and its epilogue `P2[5]` places the hero at `(0x20, 0x5A)` with `CC F8 51 20 DA`. A picker visit uses that position. The cold resolver would relocate it to a corner one tile above the walk-out trigger row of `P2[6]`, whose record selects `2001` and leaves for `map01`. An own seat inherits no home track: it is no door.

Rim Elm (`town01`) is the exception: it is the one scene retail enters without a door, at the New Game seat in Vahn's yard, so a picked Rim Elm keeps the cold seat. The arm stands down when an entry operand is already armed (a door, a card load's saved seat), and while the opening chain or a cutscene timeline owns the entry. `SceneHost::picker_seat` reports the outcome: the arrival used (an own seat included), an override row, or the cold fallback. The browser's page-side relocation (`LegaiaRuntime::seat_player`) runs only on a fallback.

The disc-gated sweep `crates/engine-scene-host/tests/picker_door_arrival_disc.rs` enters every scene the play page lists and holds every seat, whatever chose it, to one test: off the wall bits, not walled in, off every gate-1 trigger and kind-0 pad (`taiku2` and `rugi` seat on their beat's trigger by design; the selectors' [entry beats](#selector-entry-beats) are a separate arm the sweep does not take), still in the scene after the first ticks, and, for a seat away from its arrival's tile, not boxed into a pocket by walls and trigger rows. (two tiles of walled path north of `garmel`'s exit row fail it). It prints the scenes that fall back to the cold seat.

<a id="reviewed-picker-seats"></a>

## Reviewed arrival positions

A few scenes defeat the ranked rule, and `PICKER_SEAT_OVERRIDES` (`engine-scene-host`, `scene_entry::entry_seat`) seats them instead. Each row is one scene, a `PickerSeatRule` and a comment saying why the default fails and where the seat comes from:

- `Arrival { from, tile, step }` - a named `0x3F` arrival from the catalog, stepped whole tiles, taken without the enclosure and trigger tests. The party faces the arrival's sector and inherits the home track, as on a ranked arrival. If the disc does not have that arrival, the ranked rule is used.
- `ManMoveTo { tile }` - a tile the scene's own MAN moves the player to (`A3 F8 xb zb`), for the dream scenes, whose only arrival is the map-centre placeholder `(0x40, 0x40)`.
- `Tile { tile }` - a tile read off the walkability grid, for a scene whose only arrival is the `(0x7F, 0x7F)` hide box and whose own scripts do not place the player anywhere usable.

The failures the rows answer come in four shapes. A door that puts the player behind a closed grille (`conc`) passes the grid's tests, because the grille is a prop body, not a wall bit. An arrival on its own gate-1 trigger is stepped off by the ranked rule, sometimes across a warp or exit row (`geremi`), sometimes skipping the arrival beat the door plays (`rugi`; its override places the player on the door, so that the first tick runs the beat). A room whose doorway opens onto the unwalled map edge fails the enclosure test (`koin1b`). And a placeholder arrival is accepted by the grid but lands somewhere unplayable (`urudre2`, `urudre3`, `juui1`). The sweep checks that every row places the player on a standable tile that is not walled in, at its floor height, and that the player stays there.

<a id="selector-entry-beats"></a>

## Opening a scene on its cutscene

The ranked rule steps off every gate-1 trigger and raises no door's flags, so a picked scene never opens on the cutscene a door plays there. For the play hosts' selectors that is the wrong first impression: walking into Garmel, the Rogue's Tower or Noaru through the story entrance opens on a beat. Retail starts a scene's opening beat in one of three ways, and the selector stages each:

| `BeatTrigger` | How retail starts it | How the selector stages it |
|---|---|---|
| `ArrivalTile` | The door's entry tile is a gate-1 trigger; the first post-arrival frame's stale-tile compare spawns its record | Seats the party on the tile, faced along the arrival |
| `EntryScript` | The entry script tests a flag the door's record raised before its `0x3F` and spawns a record with `0x44` | Raises the door's flags; the party takes the default seat |
| `NearArrival` | A gate-1 trigger a step or two past the entry tile, on the party's first steps | Seats the party on that trigger |

The walk-on path is `FUN_801D1EC4` -> `FUN_801D5630` -> `FUN_8003BDE0`, and `FUN_8003BDE0` gates every spawned record on its C1 (any set blocks) and C2 (all must be set) flag lists. The entry-script path is how the Uru Mais dreams and the Bio Castle's last room open. `uru` `P2[33]` raises `0x3F7` and changes scene to `urudre2`, whose entry script tests `0x3F7`, clears it and spawns `P2[9]` (`44 37`), King Nebular naming his daughter. `jouind`'s door raises `0x512`, and `jouine`'s entry script spawns `P2[5]` behind it.

`SceneHost::arm_picker_story_entry` stages a scene listed in `PICKER_ENTRY_BEATS` (`engine-scene-host`, `scene_entry::entry_beats`) by its row (`SceneHost::arm_picker_beat`). It takes the seat the row's trigger names, reported as `PickerSeat::EntryBeat`, and raises the row's flags through `World::seed_picker_beat_flags`. Those flags are the arriving door's hand-off flags (the `0x5x` sets its record makes before the `0x3F`) and the record's C2 flags the staging does not hold.

Only flags that were clear are raised, and the next picker staging clears them again, so a pick never leaks its beat into the next one. Whether the beat plays is still the record's own gate against the live flags: a session past it sees nothing fire, as in retail. Both hosts make the same two calls (`World::stage_picker_entry`, then the arm), and `crates/web-play/tests/scene_select_cutscene_page.rs` holds the page and the window to the same seat, flags and first-tick beat.

The table is generated, not curated. The disc-gated `crates/engine-scene-host/tests/picker_entry_beats_disc.rs` walks every selector scene's ranked arrivals and builds candidates of the three kinds, every `ArrivalTile` candidate before any `EntryScript` candidate and those before any `NearArrival` one. A trigger record that contains a `0x3F` is a door and does not count as a beat. It stages a fresh picker visit on each in turn and takes the first that passes four tests:

- It engages the player on the first ticks. The test is `World::script_context_engages_player`: a walk-on trigger installs the modal timeline, an entry-script spawn a helper context that holds the player.
- It runs its own record. The running context's body is matched against the partition-2 records.
- It is a story beat. It runs at least 20 ticks, and it speaks or runs 300. A silent record shorter than that is a door or lift animation (`kor3`'s lift, `jouinc`'s door).
- It hands control back in the scene. The exceptions are the scenes in `PICKER_BEATS_THAT_LEAVE`, the one curated input: cutscene scenes retail never hands the player control in. `urudre2`'s `P2[9]` ends in an unconditional `0x3F` to `map01`, and every arm of `dream`'s return record `P2[5]` ends in a `0x3F` back to the inn its `0x58x` flag names.

An `EntryScript` candidate is only built for a scene the overworld does not enter. A scene with an overworld entrance has its story entrance there, and a beat its entry script plays behind another door's hand-off is a later return: `rikuroa` from `noaru`, `bylon` from `garmel`. The test fails when the committed block and the disc disagree, and `LEGAIA_PICKER_BEATS_WRITE=1` rewrites it. A second test stages every row through the hosts' arm and checks its record engages the player on the first ticks, and `crates/engine-scene-host/tests/scene_selector_cutscenes_disc.rs` follows one scene of each kind (`bubu1`, `bubu2`, `jouine`, `urudre2`, `juui2`) through its whole beat.

The party a beat runs with is the selector's own (Vahn, Noa and Gala, Vahn leading), and that is retail's for every row. No record on the way into a row's scene changes the party: the disc's party ops (`0x3C` add, `0x3D` remove, `4C 0x` leader) sit in a handful of story records. The last of them before these scenes leaves the three together, Vahn first: `uru` `P2[30]` / `P2[32]` / `P2[34]` after each Uru Mais dream and `nilboa` `P2[28]` after the Nivora split. Each op keeps its presence flag in step (`0x10..0x12`).

Retail memory-card saves loaded in `noaru`, `rugi`, `jouind`, `deene` and `conc2` read the same three members, Vahn leading, in the party word at `0x80084594`. A line addressed to Noa (Terra's in `juui2`) speaks to a member of that party, since the field draws only the leader. A row whose own scripts change the lead keeps that change: Noa's Dreams' entry script hands Noa the lead (`4C 01`). The two tests above assert the leader and party list at each beat on both hosts.

Candidates the selector does not stage sit in `PICKER_ENTRY_BEATS_HELD` with a `HeldReason`, and their scenes keep the ranked seat:

- **Blocked by flag `7`.** The MAN loader's always-set flag, which marks developer leftovers: `rayman2`'s `tunnela` door, `rikuroa`'s `rikuroa2` door and the triggers beside it, `izumi`'s near trigger.
- **Leaves the scene.** The beat ends in a scene change that carries the party on: `korout`'s `kor` door, the hand-offs into `taiku2`, `koin1b` and `juui1`.
- **Does not end.** `town01`'s gate record `P2[3]` is the New Game opening, which runs on into name entry; a picked Rim Elm keeps Vahn's yard. `urudre3`'s dream waits on the player.
- **Does not play.** The trigger's record installs nothing, ends at once, or is no story beat from a fresh state (`bylon`, `balden2`, `stone`, `jagaroom`, `ropeway2`, `retockin`'s `jagaroom` door, `rikuroa`'s `noaru` door).

## Pass-through scenes

A scene can be a passage rather than a place: every arrival lands on a gate-1 walk-on trigger whose partition-2 record contains a `0x3F` out of the scene. Retail hands the player no control there. The first post-arrival frame's stale-tile compare (`FUN_801D1EC4` -> `FUN_8003BDE0`) spawns the beat, and the beat ends in the scene change. `SceneHost::picker_pass_through` recognises the shape from the disc, and a picker visit to such a scene seats on the first arrival as the door seats it, unrescued and on its trigger, so the first tick plays the beat.

`taiku2` (Zora's Floating Castle, second form) is the disc's one pass-through. Its only inbound `0x3F` is Sol Tower's door (`korout` `P2[2]`, entry tile `(0x2F, 0x15)`), which is the trigger for `P2[0]`: the castle banner, the throne-room scene with Songi and Zora, then `0x3F` to `MAP03`. The retail `taiku2_field_door_hop` state runs exactly that from the arrival. The scene reuses `taiku`'s map, but its pack replaces every room mesh the beat never frames with a three-vertex stub ([renderer.md](../renderer/culling.md#a-cutscene-scenes-stub-meshes)), so the ranked rule's step off the trigger would let the player of a picked `taiku2` walk around on floors with no walls.

Pinned by `crates/engine-scene-host/tests/picker_pass_through_disc.rs`: the seat is the arrival, `P2[0]` installs on the first tick, and the paged beat leaves for `MAP03`.

A relocated picker seat is snapped onto its floor after the scene's floor-height ladder is installed, since the grid's tier nibbles read through no ladder before it.
