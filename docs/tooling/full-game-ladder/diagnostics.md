# Full-game ladder: diagnostics and solid NPCs

Part of [the full-game ladder](../full-game-ladder.md): the trace switches and the pad tier's solid NPCs.

## Diagnostics

### Fights

| Variable | Prints |
|---|---|
| `LEGAIA_FGL_TRACE_BATTLE=1` | A `[battle]` line every 1000 ticks |
| `LEGAIA_FGL_TRACE_HITS=1` | Each HP change with its actor and action state, each commit, and at each round's command window the round history, statuses, Spirit gauges, MP and the foes' HP |
| `LEGAIA_FGL_TRACE_ACTS=1` | With `LEGAIA_FGL_TRACE` and `LEGAIA_FGL_TRACE_HITS`: each change of the acting seat or the action state, with its clip, queue and target. Shows a string that ends on its first swing |
| `LEGAIA_FGL_PAD_DEBUG=1` | In a fight where no foe has lost HP for 6000 ticks, the fighter's pad and the command, spell and item windows' phases every 97 ticks: what a battle that will end `unresolved` was being asked |

Without any switch, every fight that forbids running prints one `[fight]` line as it ends: scene,
boss id, the foes' summed max HP, how it ended (`won`, `wiped`, `unresolved`), the rounds, the
frames, the lowest per mille of its max HP that any standing member reached, the lowest per mille
of the party's summed HP, the members that fell, and the foes' HP at each of the first six command
windows. Use these lines across the seed set to judge the margin: a fight won with a member at 14
per mille can be lost on another seed. Under `LEGAIA_FGL_TRACE`, a race also prints a `[race]`
line at each member's command window with the planner's choice, the total that it expects and the
member that it planned for.

### Beats, scripts and menus

| Variable | Prints |
|---|---|
| `LEGAIA_FGL_TRACE=1` | [The general trace](#the-general-trace) |
| `LEGAIA_FGL_CAPS=1` | Each script context that the engine's anti-hang timeline cap ends (`World::cutscene.capped`): scene, modal or helper, record length, PC and opcode. Retail has no such cap, so each line is a record that the engine cut short; over both passes there are none |
| `LEGAIA_FGL_POS_TRACE` | Every tick of a scripted run that moves the player or changes the pad holder's park site |
| `LEGAIA_FGL_SHOP_DEBUG=1` | Each pad edge of a shop screen with the hand's next buy and sale, the screen state, the purse and the bag's heals in Healing Flowers' worth |
| `LEGAIA_FGL_HEAL_DEBUG=1` | Each pad edge of the field heal with the Items screen's focus, list rows, usable rows and target rows |

#### The general trace

`LEGAIA_FGL_TRACE=1` prints:

- one line per played beat: what ran, how it ended and the flags it set;
- as `[hop]`, the hop failure that sent the pass to the beats, which the final stall would
  otherwise hide;
- a `[battle]` line at each fight's start and end (formation, both sides' HP, the action-SM
  state);
- each pad segment's frames and planner cost;
- in part C, an `[aim]` line for each target cursor that the aim gave up on, with where the cursor
  stood;
- on success, the seated tier's trail, so that a pad stall can be read against the route that the
  seated tier took.

### Walks and routes

| Variable | Prints |
|---|---|
| `LEGAIA_FGL_WALK_DEBUG` | A stalled walk's wall map, the scene's teleports, tile triggers and door colliders. With `LEGAIA_FGL_STALL_PRESSES=1` as well, it holds each of the eight presses for 20 ticks from the stall and prints where each leaves the player. The walk is disturbed from then on, so use it for diagnosis only |
| `LEGAIA_FGL_PLAN_DEBUG` | Each object-door edge that the planner adds |
| `LEGAIA_FGL_ROUTE_DEBUG` | Each fresh pad-walk route as tiles, jumps marked `=>`, and each leg of a committed teleport-maze route with its position in the route |
| `LEGAIA_FGL_COMP_DEBUG` | The tile map of every walk component that a plan failed inside (`o` reached, `A` avoided door tile, `b` actor box, `G` the goal), with the overworld's installed entities, the live NPCs, the solid props with their bind records, and the self-opening doors. Beside it, a sub-cell flood of the wall bits alone. If that flood stops short of the goal too, the gap is a join that the walls do not show, a script or a story gate, and not the planner's |
| `LEGAIA_FGL_FRAME_DEBUG=<scene>` | Every pad-walk frame in that scene: where the player stood and went, the pad, the stall count, the route head, the pad holder and the player's `+0x10` word. Shows a walk that presses and does not move |
| `LEGAIA_FGL_JUMP_DEBUG` | Every pad-walk frame that moves the player more than 64 units (a door or lift ride), with the live arrival bracket |
| `LEGAIA_FGL_CLOCK_DEBUG` | Each flip of a clock flag that the follower watches (frame, whether it was timed, the shortest run of each phase), each frame that a walk steps toward a clock pad in the phase it wants, and each overworld clock that a talk on the route wants, with its live value |
| `LEGAIA_FGL_PROBE_AT=<scene>:<x>,<z>;U;R;...` | Seats the player at the start of the first pad hop in that scene and holds each listed direction for 40 frames, printing where it went. It tests with the engine, and not with the lattice, whether a spot can be walked off |

### Story data (part A)

| Variable | Prints |
|---|---|
| `LEGAIA_FGL_EDGES=<scene>,...` | Each named scene's out- and in-edges (`*` marks a scripted one) |
| `LEGAIA_FGL_GAINED=<id>,...` | Every flag that each named milestone's anchor gained or lost over its predecessor, with its disc SET sites. Waypoints are chosen from this |
| `LEGAIA_FGL_SITES=0x19F,...` | Every disc site that sets or clears each named flag, to trace a flag in the carried-state diff to the record that wrote it |

## Solid NPCs

The ladder arms `npcs.solid` in every session, as both play hosts do (`LEGAIA_FGL_SOLID_NPCS=0`
disarms it). A body then stops the walk as it stops a player, and the pad hand has to go round
it or wait until the story moves it.

### Planning with bodies

- **Which bodies count.** The planner reads the bodies that the walk collides with (the placements
  that `World::field_moving_actor_centres` boxes), not the talk map. A placement tracked only by
  its script channel stops the player too, and a hidden one does not.
- **Culled bodies.** A body that the camera window hides is still planned round; one outside the
  region box is not. The cull (`+0x10` bit 1, `FUN_801D79E8`) has two halves. The tile window
  follows the camera, so a body off it is solid again by the time the walker reaches it. The
  region box is latched at a landing and no walk latches it again ([the
  latch](../../subsystems/field-locomotion/trigger-block.md#the-region-type-mask-is-a-latch)), so
  a body outside it stays passable until the next warp. Some window-culled placements block a way
  for good: `jouinc`'s items P1[17] and P1[16] ([below](#the-plugs-in-jouinc)).
- **The goal tile.** A talk's first walk aims at the NPC's own tile, so that box is left out of
  the search.
- **Sealed routes.** If the bodies keep a plan from its goal, the search is repeated with only the
  bodies within eight tiles of the walker, then with none, so that the walk can press on toward a
  body that may yet move.
- **Failed plans** are remembered only while the bodies stand where they stood, since one walking
  past can open a way.
- **Talk sides inside a wall** are skipped. Walking at one can slide into a pocket that a body
  closes: south of `cave01`'s Terra the probes ahead of a step south clear her box from a row
  where the probes ahead of a step north do not, so the way in is one-way.

### Following a route past bodies

- **People.** The hand walks round people. When it is blocked by an NPC, it plans again from
  there and does not press the action button. In the mist `town0b`'s villagers answer a tap with a
  fight. A door still gets its tap, and a committed teleport-maze route is dropped along with the
  path.
- **A bystander explains a stall only for a while.** The lean test asks whether a body stops the
  player on any side, since a held diagonal slides. A body that is beside the walk but not ahead
  of its step stops counting after two seconds without progress. The walk is then pressed against
  a corner or a door that wants its tap, so the tap and the once-a-second new plan resume.
- **Wall corners.** A corner that the planner reads as open can stop the walk, because the
  locomotion's leading probes reach past the player's own column. After eight frames pressed
  without moving, the walk takes a frame's step to the side whose probe, and the forward probe
  from there, are both clear. `rugi` P2[67]'s warp leaves the party at (5176, 8198), against the
  wall east of the corridor north of (40, 64). The rule applies only with the bodies solid.
- **Walks off their line.** A body can stop a walk that is a few units off a lattice line which
  the line itself passes clear, since the actor probes reach 32 units to each side and the body's
  box is 40. The hand steps back onto the line, for a prop's box in either mode and for a person
  when the bodies are solid. `bubu1` P1[6] at (8500, 3904) stops a walk north at (8568, 4006),
  eight units west of the line at x 8576.
- **Door contacts that lead nowhere.** A door contact that lands on the tile from which it is
  pressed is not an exit. With two assistants beside the player on `doman`'s (103, 100), P1[15]'s
  contact reads as the only way out; the open step is east.
- **Contacts that did not carry the party.** A walk that stalls waiting on a contact's ride drops
  the contacts within a tile and a half that land there, until a story flag moves, and searches
  again without them. The same P1[15] contact, at (13312, 12992), lands on (103, 100); from a tile
  south of that landing, where a talk's side-steps can leave the party, the ride reads as the only
  way out of the corner that the bodies close, while the step north is open.

### Talking past other bodies

- **A counter with a customer.** If a third body stops a lean, the hand steps along the counter
  and leans again (`koin4`'s baker P1[3], a customer a tile to the south).
- **Talk proxies.** An NPC that no side faces is talked to through its proxies (under the players'
  footprint). A proxy is an undrawn placement whose touch runs another actor's conversation
  (`World::field_interact_probe_hit`). The hand walks beside each and leans on it only once the
  NPC's own tile and sides have failed. The same baker stands in a pocket whose mouth the customer
  P1[2] fills, and the footprint holds the player too far west of the pocket's wall for the probe
  to reach him. His proxies are P1[10] on that wall and P1[9] in the counter north of him, and the
  hand talks to him through P1[9] from the shop floor (48, 98).
- **A probe that lands on another NPC.** The steps along the counter are taken about the NPC, so a
  body squarely between stays between: `koin1b` P1[9]'s probe lands on P1[18] from every one of
  them. The hand then leans to a point a tile to either side of that body, across the line to the
  NPC, and leans in from there. The same holds with `npcs.solid` off, where bodies overlap and the
  probe still finds the nearer one.

### NPCs that block the way for the story

Some NPCs block a way until the story moves them, and the ladder should then find no route.
`deene` P1[4] and P1[5] stand in the only way to the rest of the town until the `0x6C6` branch
moves them, and `kor`'s guard dogs hold the `korb2` doorway until `0x40A` ([required
errands](story-waits.md#an-errand-the-story-waits-on)). A milestone whose seeded route would need
to walk through one names the chain that moves it as `pad_via`, the waypoints the seeded pad tier
plays instead of `via`.

<a id="the-plugs-in-jouinc"></a>

### Items that block a way in `jouinc`

Two items block a corridor for good, before and after they are taken. A plan that leaves them out
while the camera window culls them leaks into the open ground outside the castle walls and spends
the search's node budget there.

- P1[17] stands at (10624, 5056), drawn at scale `0` (`4C 40`), in the gap at tile (82, 39) that
  the scene entry script (P1[0]) opens (`4C 70 52 27 52 27`, mask `0`) while `0x5D` is clear.
  Taking it (`50 5D`, `39 EA`) writes no `+0x10` bit, and `FUN_801CF754` drops a candidate only on
  `+0x10 & 3`, so its box stays.
- P1[16] blocks the corridor's foot at (10432, 7680) in the same way.

Retail agrees.
[`autorun_item_gap_probe.lua`](../../../scripts/pcsx-redux/autorun_item_gap_probe.lua) on the
`jouinc` library state, with the corridor's region box latched, stops a walk east into the gap at
x 10552 before the pickup and at 10522 after it. The way to `jouind` is the pad at (70, 60) to
(119, 30) and the stairs up to (110, 9).

### Bodies outside the region box

West of `rugi`'s P2[40] a walk can come to rest at (10754, 7038) with all four wall probes walled; a plan that routes round the bodies outside the latched region box leads there on the way to P1[33], so the planner does not route round those bodies.
