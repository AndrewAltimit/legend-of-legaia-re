# Full-game ladder: diagnostics and solid NPCs

Part of [the full-game ladder](../full-game-ladder.md): the trace switches and the pad tier's solid NPCs.

## Diagnostics

| Variable | Prints |
|---|---|
| `LEGAIA_FGL_TRACE=1` | One line per played beat: what ran, how it ended and the flags it set. As `[hop]`, the hop failure that sent the pass to the beats, which the final stall would otherwise hide. A `[battle]` line at each fight's start and end (formation, both sides' HP, the action-SM state). Each pad segment's frames and planner cost. In part C, an `[aim]` line for each target cursor the aim gave up on, with where the cursor stood. On success, the seated tier's trail, so a pad stall can be read against the route the seated tier took. |
| `LEGAIA_FGL_TRACE_BATTLE=1` | A `[battle]` line every 1000 ticks. |
| `LEGAIA_FGL_TRACE_HITS=1` | Each HP change with its actor and action state, each commit, and at each round's command window the round history, statuses, Spirit gauges, MP and the foes' HP. |
| `LEGAIA_FGL_TRACE_ACTS=1` | With the two above: each change of the acting seat or the action state, with its clip, queue and target. How a string that ends on its first swing shows up. |
| `LEGAIA_FGL_CAPS=1` | Each script context the engine's anti-hang timeline cap ends (`World::cutscene.capped`): scene, modal or helper, record length, PC and opcode. Retail has no such cap, so each line is a record the engine cut short; over both passes there are none. |
| `LEGAIA_FGL_PAD_DEBUG=1` | In a fight where no foe has lost HP for 6000 ticks, the fighter's pad and the command, spell and item windows' phases every 97 ticks: what a battle that will end `unresolved` was being asked. |
| `LEGAIA_FGL_SHOP_DEBUG=1` | Each pad edge of a shop screen with the hand's next buy and sale, the screen state, the purse and the bag's heals in Healing Flowers' worth. |
| `LEGAIA_FGL_HEAL_DEBUG=1` | Each pad edge of the field heal with the Items screen's focus, list rows, usable rows and target rows. |
| `LEGAIA_FGL_WALK_DEBUG` | A stalled walk's wall map, the scene's teleports, tile triggers and door colliders. With `LEGAIA_FGL_STALL_PRESSES=1` as well, it holds each of the eight presses for 20 ticks from the stall and prints where each leaves the player (the walk is disturbed from then on: a diagnosis, not a run). |
| `LEGAIA_FGL_PLAN_DEBUG` | Each object-door edge the planner adds. |
| `LEGAIA_FGL_ROUTE_DEBUG` | Each fresh pad-walk route as tiles, jumps marked `=>`, and each leg of a committed teleport-maze route with its position in the route. |
| `LEGAIA_FGL_COMP_DEBUG` | The tile map of every walk component a plan failed inside (`o` reached, `A` avoided door tile, `b` actor box, `G` the goal), with the overworld's installed entities, the live NPCs, the solid props with their bind records, and the self-opening doors. Beside it, a sub-cell flood of the wall bits alone. |
| `LEGAIA_FGL_FRAME_DEBUG=<scene>` | Every pad-walk frame in that scene: where the player stood and went, the pad, the stall count, the route head, the pad holder and the player's `+0x10` word. How a walk that presses and does not move is read. |
| `LEGAIA_FGL_JUMP_DEBUG` | Every pad-walk frame that moves the player more than 64 units (a door or lift ride), with the live arrival bracket. |
| `LEGAIA_FGL_CLOCK_DEBUG` | Each flip of a clock flag the follower watches (frame, whether it was timed, the shortest run of each phase), and each frame a walk steps toward a clock pad in the phase it wants; and each overworld clock a talk on the route wants, with its live value. |
| `LEGAIA_FGL_POS_TRACE` | Every tick of a scripted run that moves the player or changes the pad holder's park site. |
| `LEGAIA_FGL_PROBE_AT=<scene>:<x>,<z>;U;R;...` | Seats the player at the start of the first pad hop in that scene and holds each listed direction for 40 frames, printing where it went. |
| `LEGAIA_FGL_EDGES=<scene>,...` | Part A: each named scene's out- and in-edges (`*` marks a scripted one). |
| `LEGAIA_FGL_GAINED=<id>,...` | Part A: every flag each named milestone's anchor gained or lost over its predecessor, with its disc SET sites - the evidence a waypoint is chosen from. |
| `LEGAIA_FGL_SITES=0x19F,...` | Part A: every disc site that sets or clears each named flag - how a flag in the carried-state diff is traced to the record that wrote it. |

Without any switch, every fight that forbids running prints one `[fight]`
line as it ends: scene, boss id, the foes' summed max HP, how it ended (`won`,
`wiped`, `unresolved`), the rounds, the frames, the lowest per mille of its max
HP any standing member reached, the lowest per mille of the party's summed HP,
the members that fell, and the foes' HP at each of the first six command
windows. Across the seed set these lines are the margin table: a fight won with
a member at 14 per mille is one re-deal from a reload. Under `LEGAIA_FGL_TRACE`,
a race also prints a `[race]` line at each member's command window with the
planner's choice, the total it expects and the member it planned for.

Two reading notes. When the `COMP_DEBUG` wall-bit flood stops short of the goal too, the gap is a join the walls do not show - a script or a story gate - not the planner. And `PROBE_AT` is the way to ask the engine, rather than the lattice, whether a spot can be walked off.

## Solid NPCs

The ladder arms `npcs.solid` in every session it opens, as both play hosts do (`LEGAIA_FGL_SOLID_NPCS=0` disarms it). A body then stops the walk exactly as it stops a player, and the pad hand has to go round it or be let past by the story:

- **A person is walked round, not spoken to.** A press held against an NPC re-plans from where the body stands instead of tapping the action button. In the mist `town0b`'s villagers answer a tap with a fight, so a stall tap would fight one per lean. A door still gets its tap, and a committed teleport-maze route is dropped along with the path.
- **A bystander explains a stall only for a while.** The lean test asks whether a body stops the player on any side, since a held diagonal slides. A body beside the walk but not ahead of its step stops counting after two seconds without progress: what the walk is pressed against is then a corner or a door that wants its tap, and the once-a-second re-plan and the tap come back.
- **The planner reads the bodies the walk collides with** (the placements `World::field_moving_actor_centres` boxes), not the talk map: a placement tracked only by its script channel stops the player too, and one hidden does not.
- **A body the camera window hides now is still planned round; one outside the region box is not.** The cull (`+0x10` bit 1, `FUN_801D79E8`) has two halves. The tile window follows the camera, so a body off it is solid again by the time the walker reaches it. The region box is latched at a landing and no walk re-latches it ([the latch](../../subsystems/field-locomotion/trigger-block.md#the-region-type-mask-is-a-latch)), so a body outside it stays passable until the next warp. Some window-culled placements are plugs: `jouinc`'s item P1[17] and P1[16] ([below](#what-stopped-the-arm)).
- **A body on the goal tile is the destination.** A talk's first walk aims at the NPC's own tile, so that box is left out of the search.
- **Bodies that seal a route are dropped in stages.** A plan the bodies keep from its goal is searched again with only the bodies within eight tiles of the walker, then with none. The last stage is what lets a walk press on toward a body that may yet move.
- **A failed plan is remembered only while the bodies stand where they stood.** One walking past un-seals what it sealed.
- **A talk side inside a wall is skipped.** Walking at one can slide into a pocket a body closes: south of `cave01`'s Terra the probes ahead of a step south clear her box from a row where the probes ahead of a step north do not, so the way in is one-way.
- **A lean a third body stops short steps along the counter and leans again** (`koin4`'s baker P1[3], a customer a tile to the south).
- **An NPC no side faces is talked to through its talk proxies** (under the players' footprint). A proxy is an undrawn placement whose touch runs another actor's conversation (`World::field_interact_probe_hit`); the hand walks beside each and leans on it only once the NPC's own tile and sides have failed, so a talk that worked before is unchanged. `koin4`'s baker P1[3] stands in a pocket whose mouth the customer P1[2] fills, and the footprint holds the player too far west of the pocket's wall for the probe to reach him; his proxies are P1[10] on that wall and P1[9] in the counter north of him, and the hand talks to him through P1[9] from the shop floor (48, 98).
- **A probe that lands on another NPC walks round it.** The steps along the counter are taken about the NPC, and a body square between the player and it is still between after each: `koin1b` P1[9]'s probe lands on P1[18] from every one of them. The hand then leans to a point a tile to either side of the body in the way, across the line to the NPC, and leans in from there. The same holds with `npcs.solid` off, where bodies overlap and the probe still finds the nearer one.
- **A wall corner the planner reads open is stepped off sideways.** The locomotion's leading probes reach past the player's own column, so a walk standing a few units off a one-tile corridor's line presses into the wall beside it while the lattice route runs straight ahead. After eight frames pressed without moving, the walk takes a frame's step to the side whose probe and the forward probe from there are both clear. `rugi` P2[67]'s warp leaves the party at (5176, 8198), against the wall east of the corridor north of (40, 64), and every later beat of the scene stalled there until the stretch's frame budget ran out. The rule is armed with the bodies only, so the walk with them off is unchanged.
- **A walk held off its line by a person steps back onto it.** A body can stop a walk standing a few units off the lattice line that the line itself passes clear: the actor probes reach 32 units to each side, and the body's box is 40. The hand steps back onto the line for a prop's box on either arm; with the bodies solid it does so for a person too, since one who stands still holds the walk for good. `bubu1` P1[6] at (8500, 3904) stopped the walk north at (8568, 4006), eight units west of the line at x 8576, until the stretch's budget ran out.
- **A door contact that lands on the tile it is pressed from is not an exit.** With two assistants beside the player on `doman`'s (103, 100), P1[15]'s contact read as the only way out and the walk pressed into it for good; the open step is east.
- **A contact a walk pressed for and was not carried by is no route.** A walk that stalls waiting on a contact's ride drops the contacts within a tile and a half that land there, until a story flag moves. The same P1[15] contact, at (13312, 12992), lands on (103, 100); a party the talk's side-steps left at (13232, 13008), a tile south of that landing, read the ride as its only way out of the corner the bodies close on the lattice, and every later beat of the scene stalled pressing at it while the step north stood open. With the contact dropped the plan the bodies seal is searched again without them, and the walk leaves.

A body can also be a story gate, and then no route is the right answer. `deene` P1[4] and P1[5] stand in the only way to the rest of the town until the `0x6C6` branch moves them, and `kor`'s guard dogs hold the `korb2` doorway until `0x40A` ([an errand the story waits on](story-waits.md#an-errand-the-story-waits-on)). A milestone whose seeded route would need to walk through one names the chain that moves it as `pad_via`, the waypoints the seeded pad tier plays instead of `via`.

### What stopped the arm

Five places stopped a run with the bodies solid. Two were places where the plan and the cull disagreed:

- **`jouinc`'s item in the wall.** The scene entry script (P1[0]) opens tile (82, 39) (`4C 70 52 27 52 27`, mask `0`) while `0x5D` is clear, and the item P1[17] stands in that gap at (10624, 5056), drawn at scale `0` (`4C 40`). Taking it (`50 5D`, `39 EA`) writes no `+0x10` bit, and `FUN_801CF754` drops a candidate only on `+0x10 & 3`, so its box stays.
  Retail agrees: [`autorun_item_gap_probe.lua`](../../../scripts/pcsx-redux/autorun_item_gap_probe.lua) on the `jouinc` library state, with the corridor's region box latched, stops a walk east into the gap at x 10552 before the pickup and at 10522 after it. Behind the item is only the open ground outside the castle walls, and P1[16] plugs the corridor's foot at (10432, 7680) the same way; the way to `jouind` is the pad at (70, 60) to (119, 30) and the stairs up to (110, 9). A plan that left the two plugs out while the camera window culled them leaked into the open ground, spent the search's node budget there, and sent the walk back and forth along the corridor.
- **`rugi`'s hub.** West of P2[40] a walk can come to rest at (10754, 7038) with all four wall probes walled, and stays there until the stretch's frame budget runs out; every later beat then reads its way out from (86, 52) as crossing a band that leaves the scene. A plan that also routed round the bodies outside the latched region box took the walks to P1[33] through that corner.

The other three were the hand's own, and the bodies only showed them:

- **`doman`'s contact that carries nobody.** The lab corner above: a route through P1[15]'s contact, pressed at until the stretch gave up, on a stream whose talk left the party a tile south of where the others stood.

- **`rugi`'s clock, timed across a ride.** A walk reached the same corner of the hub when a pad sent it the wrong way: it stepped onto P2[44] reading `0x462` as clear for another lap, the pad tested it set, and the party landed on the hub pad (86, 59) and was carried back to (86, 53) instead of on to (82, 48). The follower had timed the clear phase across a rise it never saw ([the clock pads](pad-tier.md)). Which streams it happened on was the bodies' doing only in that they move every frame count before it.
- **`kor`'s guard dogs before the eighth loaf.** The dogs (P1[9] / P1[10]) hold the `korb2` doorway until `0x40A` ([an errand the story waits on](story-waits.md#an-errand-the-story-waits-on)). A run whose gold training on the way down Sol ended with the purse short of the eight loaves walked on to `korb2` with chests unfed, and stood at (18, 31) against the dogs, replaying `kor`'s beats until the stretch's budget ran out. With the bodies off the same walk passes through the dogs, so a run that never fed the chests scored the stretch: the story gate is one the walk-through configuration cannot see. The hand now [goes back to a bed](story-waits.md#an-errand-the-story-waits-on) for the rest of the gold.
