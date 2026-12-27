# Kernel differential findings: field movement, scripts and actors

Part of [the retail kernel differential](../retail-kernel-differential.md): the field's walk step
and floor, triggers and object spawns, the field VM, the motion and move VMs, placements, fog and
the world map. Each entry states what retail's routine does and, where a run exposed one, the
defect in the port. The defects are fixed unless the entry says that the port differs on purpose.
A name in parentheses is the test under `crates/retail-exec/tests/`.

## Movement and collision

### Walk step

`FUN_801D01B0`, with its helpers, uses the mask that the slide resolver returned for everything
after the resolver. The port read the held mask, so sliding along a wall neither turned the player
nor removed the quarter that a diagonal step loses. The quarter also depends on the camera mode,
which the port did not test, and the slow terrain tile had no port. The scene control byte of that
tile is set by field-VM op `4C DF`. Walking with a held pad among moving and static actors matches
(`FUN_801CFC40`, `walk_step`).

### Wall probes

`FUN_801CFE4C` matches, except that a negative coordinate wraps through the grid's masks. The port
treated it as a wall.

### Bearing

`FUN_80019B28` reads an arctan table at `0x8006F4C8` that truncates. The port computed the table
by rounding, so 1037 of its 2049 entries were one high and about half of all inputs over the `i16`
plane differed by one unit. Every battle facing, approach and separation step reads the bearing.
The motion VM's face-target ramp and the field NPC facings used a rounded `f32` `atan2` with the
same error.

The port keeps one table and one integer bearing, in `legaia_engine_system::trig`
(`bearing_12bit_approx`), and the separation pair `FUN_80050BB8` matches `push_apart` over it. The
move VM's sub-op `0x3A` also calls it; the port measured that op from `+X` (`atan2(dz, dx)`),
which mirrored every angle it wrote.

### Floor sampler

`FUN_80019278`, with the kind-2 lookup `FUN_801D5630` live beneath it, matches on every tile of
the grid, ramps and stairs included. Off the grid the port returned a floor of `0`. Retail halves
the sub-cell toward zero (a position in `-64..0` is on tile `0`), wraps the object cell through
its masks, and reads the corner block on into the descriptor table or the object map.

### Walk regeneration

`FUN_801D0B90` (PROT 0897) matches `tick_walk_regen` over the present party's records: the step
counter, the HP / MP / AP Walk gains with their clamps (a current value above its cap is reduced
to the cap), a fallen member's gain, and the moment when the Incense wears off, with its event
pointer and flag.

### Order of the player tick

`player_tick` runs `FUN_801D1344` whole with its callees logged. It checks the countdown of the
pad hold, the walk gate and [the order of the frame's
legs](../../subsystems/field-locomotion/frame-law.md#the-player-ticks-legs). Retail runs the
walk-regeneration tick before the pad controller, only past the walk gate, and tests the system
lock `0x1F800394 & 0x400` there. The port ran it after the step on every field frame, without the
lock.

The tick's intro-skip arm reads a held Select (`_DAT_8007B850 & 0x100`, the packed held word).
Both play hosts used a press of Cross, so a player who pressed Cross to speed up the opening's
narration skipped the whole opening.

## Encounters and triggers

### Encounter roll

`FUN_801D9E1C` keeps its anti-repeat latch across scenes. The port cleared it on every scene
entry. The counter, the rate shifts, the story-group walk and the region's battle setup match, and
so does the counter's scene-entry top-up (`0x8003AC78..0x8003ACB4`, `encounter_top_up`).

### Hold after a talk

The touch post `FUN_801D5B5C` sets an encounter hold, `_DAT_8007B604`. The system entity's idle
state counts it down once a game tick instead of running the region reader, so for eight ticks
after a talk or a prop touch (four after a record spawn, `FUN_8003BDE0`) no step is sampled,
counted or rolled. The port had no such hold.

### Walk-on triggers

The idle half of `FUN_801D1EC4` runs over every field scene's real `.MAP` and fallback window,
with the grid-mark refresh `FUN_80017BEC` run first (`walk_on`).

- **Fallback stamp.** The map init's `FUN_8003AEB0` (`0x8003AFA8..0x8003B018`) ORs `0x400` into
  every `.PCH` kind-1 tile, 2317 cells over the disc that the `.MAP` and the refresh leave clear.
  The sub-area window sweep reads that bit as "already handled by the init sweep", although no
  spawnable object's anchor is among those cells. The port had no stamp, and its dispatch skipped
  the `cell & 0x600` filter instead. With both stamps, the filter does not stop any table tile on
  the disc.
- **Spawn gate.** The kind-1 arm spawns on any non-zero gate (`0x8003BDF0`) and resets the clip
  base on every hit, gate `0` included. The port spawned on gate `1` only.
- The crossing and re-poll arms, `walk_on_crossing` / `walk_on_repoll`, match over every trigger
  tile in both lock states.
- The timer half (`0x801D1EEC..0x801D2064`), from a running warp to its landing, matches
  `tick_warp_timer` and the landing that the World applies: the balloon tag every frame, the hold
  after the warp, the release of the lock, the step counter (rolled again only when it is used
  up), the position, the crossing tile and the landing tile's record.

### Partition-2 records

The dispatcher `FUN_8003BDE0` matches over every such record of every scene MAN on the disc: the
record that it finds, its C1-any and C2-all story-flag gates, and the script entry that it
installs.

### Choice of the actor to talk to

The probe `FUN_801CF9F4`, run over crowds of actors around the probe point, confirms the port's
box. The port chooses differently on purpose. Every hit overwrites the caller's `+0x98` link, so
retail talks to the last actor in list order, and the port takes the nearest. In the casino's
`koin1`, slot order turns the door `P1[56]` into a talk with `P1[63]`, so the port keeps the
nearest until a capture shows that scene's spawn order.

The probe boxes a placed object `0x50` either side of the footprint offset that its record names
(`collision_footprint_offset`), passes over an actor with a bit of `+0x10 & 3`, and reads the wall
bit that `World::field_tile_is_wall` reads. Its result word keeps bit `1` for any touch-class hit,
but the link is the last hit of any class, and the caller's touch goes to that actor. The port
agrees on these points.

The contact broad phase `FUN_801CF754` matches (`contact_candidates`).

## Scene objects and placements

### Object sweep

The scene-init sweep `FUN_8003A55C` (`object_spawn`) runs over the same scenes with the kind-1
lookup live beneath it. It matches `parse_map_objects` joined with the lookup on all 2291 binds:
which objects spawn, the position, the level of the floor ladder, the angles and the record.

The test also checks the port's own bind list (`object_script_bind_objects`: position, height,
angles, record) and the object contexts that `World::seed_object_channels` spawns from it over the
scene's real MAN, in order: one context per bound object, script id `+0x50`. 855 of them run a
record that an earlier object also binds, and the five `edbalden` objects whose record lies past
the MAN's count run the default record ([one context per
object](../../subsystems/field-locomotion/trigger-block.md#one-context-per-object)).

The sweep's spawn template is compared as well: retail spawns `jiji`'s five counter records on
draw kind `0`, so they are not drawn, where the port drew them.

### Placement spawner

`model_select` runs the spawner whole: every placement of every scene in spawn order, with the
real field VM pre-running each `0x24` / `0x25` prologue, on an empty flag bank and on a random
one. Positions, headings, retire bits and the pcs at which it stops match the World's own pre-run
(`World::pre_run_field_channel_prologues`). The test sets up what the scene init sets up around
the loop:

- the actor list that the context resolver `FUN_8003C83C` walks, with the placements already
  spawned
- the spawn bracket `*(_DAT_801C6EA4) + 8` (`0x8003B73C`), without which every cross-context op on
  a halted actor stalls the pre-run
- the node pool that `FUN_800203EC` seeds, because ops that free and append nodes relink the actor
  lists

Generated scenes point cross-context ops at earlier placements, later ones and ids that no context
has. Retail's resolver returns zero for an id with no context and for a placement not spawned yet.
The dispatcher then returns the pc that it was given and the pre-run ends. The World ran the first
on the calling actor, so a move or turn landed on the wrong placement, and ran the second as if
the placement existed.

### Cull and visible window

The actor cull `FUN_801D79E8` (`actor_cull`) and the window rebuild `FUN_801D7B50` over every
field scene's `.MAP` (`window_rebuild`) match. The visible-tile crop's decoration pass
`FUN_801F7088` (`view_window`), run whole over random maps, focus words, windows and region boxes,
draws the cells that `view_cells` and `ViewCells::decoration_visible` accept, passes the clamped
window to its ground emitter and restores the scratchpad bytes afterwards.

### Actor pool

The pool allocator `FUN_80020DE0` sets the clip rate `+0x6A = 0x10`, the neutral colour
`+0x74 = 0x808080` and the `+0x10` bit that it ORs onto every descriptor. `Actor::init_allocated`
left them at zero. Retail does not clear the whole record: `+0x16`, `+0x50`, the move PC `+0x70`
and the tail past `+0x8F` keep the last occupant's bytes.

The actor render bind `FUN_80020F88` (`actor_bind`) returns before it stores the node bit `0x800`
when the node allocation fails. The port left the bit set.

### Part tick

`FUN_80021DF4` returns directly from the sound emitter's arm on the tick on which it gets a stop
request. It then runs neither the move VM nor the clamps. Its mode-4 VRAM scroll matches, with
StoreImage / MoveImage / LoadImage applied to a stand-in VRAM.

## The field VM

### Instruction sweep

`FUN_801DE840` runs one instruction at a time over every distinct instruction in the disc's scene
scripts, with its calls stubbed. The operand widths of the port's `step` are right wherever the
sweep can compare them. `Cpu::stub_outside` counts toward the step budget because a call can land
on an empty function pointer.

A second set of runs (`field_calls`) adds a context with a seeded actor table. A test with one
context cannot tell the directions of some branches apart: those on an actor lookup, on a player
target, or on a flag that only decides about a call into the executable. Further runs use
generated operands with generated story flags, pad, region mask and halted or player contexts.

| Op | Retail | Port's defect |
|---|---|---|
| `23` | Masks its tile bytes `+0x8C` / `+0x8D` with `0x7F` | Kept the half-tile bit |
| `35 .. .. 07` | Stores the battle sound set `_DAT_8007B880` as `-1` when the operand's high byte is `0xFF` (`lbu v1,0x1(s6)` over the little-endian halfword), else as the signed halfword | Tested the low byte and stored unsigned; differs on `0x00FF` or `0x80xx`, not on a shipped operand (`0..=8`, `0xFFFF`) |
| `36 FF FF` | Waits until a field XA one-shot's drive word `_DAT_8007BC20` is clear | Did not wait |
| `3D` | Keeps the leader byte when it empties the list | Cleared it |
| `3E` | The minigame warp clears `0x80000` on the player object (`0x801E07BC..0x801E07D8`) | Cleared it on the running context, so the player's walk lock stayed set after a door's warp |
| `43 02` | Skips the three-actor talk when any of its talkers is missing | Staged it anyway: the party collapse, the talk flags and the lock |
| `4A`, 7-byte `4E` | Operands are signed (reader `FUN_8003CE9C` sign-extends) | Read unsigned; no shipped operand reaches `0x8000` |
| `4B` | Writes its keyframe count at `+0x6C` (`0x801E08AC`) | Wrote it over `+0x6D`, the face-rotation byte |
| `4C 4E` / `4C 4F` | The nibble-4 head steps six bytes first | Halted |
| `4C 53` | Waits for the staged mode switch `FUN_801D65D8` | Continued after one frame |
| `4C 80` | Walks past the child records | Left the parent's PC on them |
| `4C C9` | Waits while a BGM swap is in progress | Did not wait |
| `4C DC` | Does not match an empty bag slot | Matched item id `0` |
| `4C EA` | Runs once and advances | Re-ran at its own PC |
| `4C Fx` | Only `4C FF` advances | All advanced |
| Local-flag ops | A bit of 16 or more is dropped, by a 32-bit shift stored with `sh` | Wrapped onto the low bits |
| Acquiring ops | Stop the caller as well when the target is the player, for the `4C` acquires (`4C 61`, `4C 80`, `4C 85`, `4C 8E`, `4C 8F`) as for the yielding ones | `step_with_caller` stopped the caller only on a yield |

Every other arm that the first sweep could not compare agrees in both directions of its branch. A
test with no actor and no item covers the skip paths. The clone `4C 14`, the reflection `4C 86`,
the re-seat `4C D2`, the morph lanes `4B`, the rumble words `4C 46` / `4C 47` and op `36`'s cue
push, delay, release and XA start agree. Op `43`'s arc jump passes `FUN_801D25EC` the landing,
apex and frames that `ScriptArcRequest::landing` builds. The inn's restore ops `4C 82` and `3A`
match; `4C 82` writes the two HP and MP words that the port writes.

Two stores have no port, and nothing in the port reads their values. The post-box byte
classification `FUN_80038050` (`talk_dispatch`) stores a `4C FE xx` operand to the pager's
box-gone count (`0x80038144..0x8003814C`), an arm that no shipped script reaches. The fog spawner
writes halfword `1` at record `+0x12`.

### Context stores and host globals

`field_ctx` runs the same instructions in retail and in `step` on a context of generated bytes,
and compares every store that `step` makes. A field that the port leaves to its host is counted
and not compared, because the host does nothing in this test.

The test of the host globals compares op `0x3F`'s scene-change packet (name, entry words
`0x80073EF4` / `0x80073EF8` and arrival facing `0x80073EFC`) with the scene host's own conversion.
The entry operand that the host arms before the destination's initialiser took the whole entry
byte as the tile. On the 25 shipped scene changes whose entry byte asks for the far half of the
tile (bit 7), the operand was `0x3FC0` off the map until the player was placed again after the
initialiser.

### Seat and warp ops on a real World

Some ops are done completely by the port's host. These are run on the real `World`, as an op of a
live placement channel.

- **Tile warp `23`** (`a_tile_warp_lands_on_the_context_it_names`), with a random player pointer
  and per-scene MAN flag. It writes its tile, world pair and walk byte to the context that it
  names. Its floor gate was not ported, so the context kept its old `+0x16`, and the player
  context got the NPC arm's tile bytes. The first is not visible on screen, because the actor
  driver's height arm sets the floor height of every placement again on every tick
  (`field_npc_height`). The second only reaches a script op that reads the player context's
  `+0x8C` / `+0x8D` after a `0x23`.
- **Seat `4C 51`.** The tile on the context and on the drawn seat, the party-bank bit, `+0x62`,
  `+0x5C` and the stored heading match for every seat. Tile `(127, 127)` is a hiding place with no
  early return: the arm writes it like any tile (`0x801E1880`, `0x801E1898`) and the cull hides
  the actor. `town01`'s blackboard tour hides the villagers in this way and places them again with
  `CC <id> C3`, which the talk runner runs on the placement and not on the talker's own context.
  The player arm keeps its guard, which has not been measured against the follow camera.
- **Floor under `4C 51`.** The seat takes the floor height again if the scene's overworld byte is
  set (`_DAT_8007B6A8`), as op `23` does, and otherwise only with a `0x20200` class bit. The World
  discarded a placement's height whatever its class word, and never read the byte.
- **Tint `4C 81`.** All three forms (the running placement, `CC <id> 81` on another, `CC F8 81` on
  the player) give the same values in `actor_tints` as in retail's `+0x74` / `+0x78`. Its tweens
  run through the real ramp pool (`FUN_8003C5F0` installs, `FUN_80036D80` ticks, at frame steps 1
  to 3). The pool computes `end + (start - end) * remaining / total`; the port computed `start +
  (end - start) * elapsed / total`, a unit off on most frames, with the colour lanes off by kind
  3's scaled-lane rule. The ticks word is signed, so a `0x8000..` count ends at once, where the
  port tweened for minutes.

This test does not cover what the host does by itself: the floor sample and the cull that a warp
calls, and the cross-context ops whose target state the port keeps off the context: the halt bit
and ramps of the rotate `B8` and arc `C3` legs, `4C C3`'s re-seat on the placement, and the
player-aimed `3E` / `4C DA` / `4C E3` stores.

### Script runner

`FUN_80039B7C` ends its pass on a stalled `A1 <id>`, because the masked byte is `0x21`. Its
state-2 arm was run over the start of every text in the disc's records. After a text has been
shown, retail also skips zero padding and other yield bytes. The port resumed at the page's
dispatch byte. The run-to-next-text helper `FUN_8003CF7C` matches, and the script target resolver
`FUN_8003C83C` is ported as a kernel.

The scene-entry install `FUN_8003AB2C`, with its dispatcher live over marker scripts, leaves the
PC at the same place as `World::run_entry_script_install_slice`, retires the first actor whose
handler is the system tick, and uses the executable's fallback script for a MAN with no record
past partition 0. The port agrees.

### Flag window and hub panels

- The flag-window picker `FUN_801EF014` behind `49 04` is the Uru Mais lift's floor list. With the
  list cursor live beneath it, it and its painter `FUN_801E6984` (`flag_window`) match the port's
  tick, row loop and legend pens over the disc's two descriptors and generated ones.
- The op-`0x49` hub family (`hub_actors`) is the dispatcher `FUN_801F159C`, the six panel machines
  it indexes and the seven window painters, with every draw and call logged. The release arm reads
  the board flag `_DAT_8007B450` after the handler has run (`0x801F1678`). The port read the
  frame's snapshot, so when a handler cleared the cell and the completion gate was already clear,
  the port stored the flag instead of running the busy-bit arm.
- The panel-script interpreter `FUN_801E9B3C` and the shared list cursor `FUN_801E9DC8`
  (`panel_script`), and the brightness flash, sub-list, records slide and fill fade actors
  (`panel_actors`), match. The flash's phase 0 also clears a byte at `0x801F2AA8` that nothing in
  the field overlay or the executable reads.
- The submode open `FUN_801D9C3C` seeds twelve words of the context block one by one, `0x801F3530`
  and `0x801F3534` among them after the tail clear. The port listed ten. The scene actor spawn
  `FUN_801DE478` matches.

## Motion, move and ramp interpreters

### Motion VM

`FUN_8003774C` runs leg by leg, frame by frame, over all six ops. The tile walk `0x47` takes as
many steps as the frame step, and reads the deltas again before each. The port took one step of
the whole distance, so on the frame on which the dominant axis was finished, it did not start the
diagonal, and an approach mode's second axis waited a frame. Retail also ends a leg only on the
first iteration of the frame after it reaches the target. The port ended it on the frame of
arrival, so every scripted walk, and the script waiting for it, resumed a frame early. The compass
walks, the compass ramp, the hold and the face-target ramp match.

### Ambient motion VM

`FUN_80038158` runs tick by tick over generated streams of every op that stays off the GPU, the
model loader, the floor sampler and the ramp pool, with the same results from the two overlay
probes and `rand()` on both sides.

- When the requested move is set again from the default-move record, the record's byte is stored
  to both `+0x88` and `+0x5C`. The port kept the pair that an earlier `0x02` had written, so the
  height pass and the ambient lifetime read an old word.
- The directional steps do not probe the player when the VM's own flag bit `0` is set
  (`0x80038484..0x80038490`).
- A variant swap resets the actor's default-move record and wander state. The port kept them.
- Op `0x0D` compares unsigned.

The wander, the home step, the facing ramp, the touch-woken wait and the flag, cue and bit ops
match. The player box `FUN_801CF8AC` and the wander fan `FUN_801D5A68` match `AmbientPlayerProbe`
(`ambient_probe`) on the class arm that every placement takes.

### Move VM

`FUN_80023070` runs over short random programs on a record of random bytes (`move_vm`).

- An opcode past `0x46` does not end the frame. The bound check branches to the epilogue
  `0x80024150`, which adds the width that the previous opcode left in `$a2` and loops. Op `0x0B`'s
  jump-table word is the same epilogue. The port ended the frame on the first and looped for ever
  on the second. `move_vm::FrameStep` keeps the width from one frame to the next, for both
  `run_until_break` and the ambient part tick.
- Op `0x46` stores three words: `+0xB8 = 1` and the sign-extended operand at `+0xBC` and `+0xC0`
  (`0x80024134..0x8002414C`). The port wrote two halfwords.

Every other opcode matches over the whole record, including op `0x3C` / `0x3D`'s pose block, op
`0x1D`'s global and op `0x21`'s deformation row.

### Overlay escape of the move VM

`FUN_801D362C` runs over every sub-op, with a host that reads each global from a copy of the RAM
that the arm uses (`move_ext`).

| Sub-op | Retail | Port's defect |
|---|---|---|
| `0x11`, `0x25`, `0x26` | Move the 8-byte position vector `+0x14..+0x1B` with `lwl` / `lwr`, so a slot's fourth halfword is the vector's pad `+0x1A` | Saved and restored the `+0x2A` mirror |
| `0x0E`, `0x12` (Bezier `FUN_801E45BC`) | Split each weight into whole and fraction in 32-bit words over an `lhu` parameter | A widened form that agreed only inside `0..=0x1000` |
| `0x29` | Negates its operand as a word (`negu` at `0x801D4418`), so `-0x8000` ramps toward `+0x8000` | Negated a halfword |
| `0x3C` | Ramps toward the operand's `lh` | The fade request has only a byte; no larger operand is generated |

Sub-op `0x29` writes level `op[2]` of the scene's floor-height ladder at `0x1F80035C`, and its arm
for a non-zero duration installs a property ramp (`FUN_8003C5F0`, `0x801D43F0..0x801D4428`). The
engine's world host stored the end value in an array that nothing read, so the ladder neither
moved nor ramped. It now writes `FieldTerrain::floor_height_lut` and ramps through a
`RampScheduler` that the field frame ticks.

After `0x0E` / `0x12`, `+0x1A` is not compared: the curve's point is copied as a whole SVECTOR,
and its pad is stack memory that the arm never wrote. The hop arc's tick `FUN_801D5C08` over the
same Bezier (`hop_arc`) and the ledge-hop probe `FUN_801D1878` (`ledge_hop`) match.

### Property ramps

The ticker `FUN_80036D80` walks a list instead of the slots. The installer `FUN_8003C5F0` links
each new slot at the tail through `+0x1A` / `+0x1C` (`0x8003C664..0x8003C688`), whichever free
slot it found first. When two ramps change the same word, the value of the newer one therefore
remains. The port walked slot order, so an older ramp in a higher slot overwrote it.
`RampScheduler` keeps the install order, and `ramp_pool` shares destinations.

## Fog, colour and the world map

### Fog

The spawner `FUN_801D629C` runs its overworld arm (`0x1F800394 & 1`) with the frame's camera
matrix in the GTE. Retail compares the GTE's integer `MAC3` with a depth limit of `0x4000`. The
port measured the depth in `f32` through the host view and refused a sheet at `0x3FFD`. This
matters because a refusal makes two `rand()` draws and a spawn five. The port now takes the depth
from `FieldGteView`'s integer matrix. The arm's `0x28` lift and the empty free stack's refusal
match.

In the particle pass (`fog_render`), the walk `FUN_8003F348`, the per-particle step `FUN_8003F3FC`
and the half-sheet emitter `FUN_8003F86C` run whole and step by step over random cameras from the
matrix build, pools, windows, tints and both arms of the overworld bit. They match record for
record and packet for packet, with each packet's ordering-table bucket, when the port projects
through the [integer view](findings-frameless.md#field-camera-and-integer-projection).

Through the hosts' `f32` view the corners matched on fewer than one half in twenty, and of the 104
sheets in a `map01` capture, 6 were exact, against 103 on the integer view. The `f32` path also
dropped a particle at or behind the eye, where retail draws the saturated corners. Its overworld
`NCLIP` bent all three corners, where retail bends only the one that it writes back (`SXY2`).

### Geometry colour grade

Op `4C E6` uses the object walk `FUN_801D5E20` and the resident-table walk `FUN_801D8280`
(`colour_grade`), which are run over TMDs from the disc. A record's colours are its first words.
The port's notes took the added stride for an over-run, but it skips the group's footer slot. The
port used a flat list of colour words. The count table at `0x801F26F0` covers selectors
`0xC..=0x13`.

### World-map entity

`FUN_801DA51C` (`world_map_entity`) runs over every state, with recording hooks in place of its
callees.

- The Activating state sets bit `0x80000` on the player, and the transition clears it
  (`_DAT_8007C364[+0x10]`, `0x801DA5C0..0x801DA5E0`, `0x801DA730..0x801DA74C`). The port wrote the
  entity's own word and therefore blocked the wrong actor.
- The encounter roll receives the BGM poll `FUN_800243F0`'s return (`0x801DA548`), which
  `FUN_801D9E1C` requires to be non-zero (`0x801DA16C`). The port passed `0`.

### World-map text box, horizon and controller

- The text box `FUN_801EE90C` sends an out-of-range phase to the epilogue, which still runs the
  text-actor tick, so a negative phase does not skip the tick. The port skipped it.
- The horizon emitter `FUN_801D7EA0` matches packet by packet. Its multiplies wrap as `mflo` does,
  so a large staged scale cannot overflow a debug build.
- The controller `FUN_801E76D4` steps the focus Z word on Up / Down and X on Right / Left. The
  port had the two the other way round and panned the stored, negated words as world units, so the
  top-view debug camera moved along the other axis than in retail.
- The overworld sky band `FUN_801F73E4` matches over random overworld cameras (`world_map_sky`).

## Field routines that match

| Routines | Tests |
|---|---|
| System flag bank and the operand loaders that the field VM calls | `field_leaves` |
| Handler finder and retire sweep, text packet length, actor node pool | `actor_node_pool` |
| MAN record resolver `FUN_8003C8F0` over every scene MAN; default-move readers | `man_record`, `default_move` |
| Pad's camera ring remap and wall-slide resolver, called on their own | `pad_resolve` |
| Walkability probe and kind-2 elevation lookup over every field `.MAP` | `tile_lookups` |
| Camera height ease, floor-ladder oscillator, eased move; their spawners and the colour tween's | `field_timers`, `field_spawners` |
| Camera-zone record loader and its re-query | `zone_record`, `zone_requery` |
| Reflection controller, Ra-Seru mesh swap, morph envelope, clip cursor | `morph_envelope`, `clip_cursor` |
| Property-ramp pool; the arc hop's two spawners and its phase watcher | `ramp_pool`, `hop_spawn`, `hop_session` |
| Fog emitter, spawner and trig LUT install | `ambient_emitter`, `fog_spawn` |
| World map's entry fade; L1 map display's enter, tick, stepper and clamp (PROT 0981) | `map_display`, `map_display_tick` |
| Menu overlay's category check and preview mode | `menu_leaves` |
| Screen shutter `FUN_801DE754`, screen frame `FUN_801DE7BC`, countdown HUD install / remove `FUN_801D596C` (whole records) | `timer_spawns` |
| Field-load entry step | `field_load_entry` |
| CLUT-walk stepper on the actor walker's case `0xB` | `clut_walk` |
| Object-table stamp `FUN_80024D78`, three-actor talk spawner `FUN_801D2D38` | |
| Scene-transition actor `FUN_80021934`, over whole transitions, both stream arms and the name-buffer rotation | `scene_transition` |
| Ground emitter's cell loop `FUN_801F6D48`, stage placement `FUN_801D6D60` | |
