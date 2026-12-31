# Field ambient animation - the moving parts of a "static" scene

This page describes how field maps animate their background: water shimmer, waterfalls,
drifting mist, and the ground of jou, which pulses under lightning. None of this is
animated vertex data in the environment pack. A small set of runtime mechanisms either
repaints the scene's VRAM (palettes and texels) or bends its meshes at draw time. Each
scene has its own data for them on the disc, and they start when the scene loads.

```mermaid
flowchart TD
    load["Scene load"] --> b6["Bundle type-6 slot<br/>(CLUT-walk table)"]
    load --> man["MAN partition-1 placements<br/>run one field-VM slice"]
    load --> b7["Bundle type-7 slot<br/>(VDF morph pack)"]
    load --> init["Field MAIN INIT<br/>spawns the particle emitter"]

    b6 --> walker["Walker actors<br/>MoveImage park-row frames<br/>onto a CLUT cell"]
    walker --> water["Water / waterfall shimmer"]

    man -->|"op 0x34 sub-3"| tree["Ambient move-VM tree<br/>(prescript stager records)"]
    tree --> m3["Render mode 3:<br/>CLUT-cell HSV cycler"]
    tree --> m4["Render mode 4:<br/>VRAM-rect scroller"]
    tree --> sfx["Ambient SFX cues<br/>(record-0 bank)"]
    tree -->|"op 0x0A"| lanes["Morph lanes"]
    m3 --> pulse["Palette pulses, lightning flashes"]
    m4 --> falls["Falling water, energy columns"]

    b7 --> lanes
    lanes --> morph["Draw-time vertex substitution"]

    init -->|"gate raised by op 4C 30"| fog["Fog pool<br/>(80 additive half-sheets)"]
    fog --> mist["Drifting ground mist"]
```

| Mechanism | Carrier | Stepper | What it animates |
|---|---|---|---|
| [Walker table](#mechanism-1---the-scene-walker-table-bundle-type-6-slot) | Scene bundle type-6 slot | `FUN_8001ADA4` case 0xB | CLUT-cell `MoveImage` cycling: water / waterfall shimmer |
| [Ambient move-VM tree](#mechanism-2---the-ambient-move-vm-effect-tree) | Prescript stager bundle + MAN P1 scripts | Move VM + `FUN_80021DF4` render tail | Palette pulses (HSV cycling), VRAM-rect scrolling, lightning, ambient SFX |
| [Texture strips / morphs](#mechanism-3---strip-cycling-and-vertex-morphs) | Move records (op `0x40`) / bundle type-7 VDF | Move VM / morph stager `FUN_8001C604` + envelope `FUN_80020740` | Texel strip frames; vertex deformation (render substitution) |
| [Particle emitter](#mechanism-4---the-ambient-particle-emitter) | Field-overlay template `0x801F271C` + MAN section 4 regions | `FUN_801D6058` + fog pool `FUN_8003F348` | Drifting fog / mist sheets |

Confidence: **Confirmed** (disassembly) for the walker-table chain, the
ambient install chain, the actor pool and its halted-part free, both
render-tail arms (the mode-3 CLUT-cell cycler and the mode-4 rect scroller),
the record-0 SFX bank, the VDF pack format and the fog pool; **Inferred**
where marked.

## Mechanism 1 - the scene walker table (bundle type-6 slot)

Each walker is an actor that copies successive frames from a "park" CLUT row onto a
destination cell. (A CLUT is a palette row in VRAM; the park row holds the prepared
frames.) The palette therefore cycles, and so does every texel drawn through it. The
table that drives the walkers is documented for the world-map ocean
([`world-map.md`](world-map.md) "Ocean / water animation",
[`clut_walk`](../../crates/scene-formats/src/clut_walk.rs)), but it is
**not kingdom-only**. The asset-type dispatcher installs any bundle's type-byte `0x06`
slot at `DAT_8007B7C8` (`FUN_8001F05C` case 6), and field init spawns one walker actor
per entry of this `MoveImage` table. Twelve bundles have a filled table:

| Scenes | Table shape |
|---|---|
| `map01` / `map02` / `map03` | 8 entries (ocean head + shimmer cells), byte-identical |
| `garmel`, `dohaty` | 1 entry: dest `(80, 506)`, 8 frames from park row 505 |
| `geremi`, `rayman`, `rayman2`, `tunnelb`, `tunnelc`, `son`, `edson` | 2 entries: dest `(0, 505)` from row 504 + dest `(160, 506)` from row 503 - the shared waterfall / water table |

Every other scene's type-6 slot is a 4-byte placeholder (`count = 0`). The field scenes
store their park strips in the same slot-0 TIM_LIST raw CLUT-block records as the
kingdoms. The slot is found **by type byte**, not by position: the `rayman` family uses
the MAN-less count-4 table variant (`[1, 2, 6, 0x14]`).

A walker is only valid for the image that contains its strips. A host that keeps the
stepper beside the scene must remove it on the tick when the scene image is swapped, not
at its next render-state rebuild. Otherwise one step of the old scene's walker copies
blank source cells onto the destination cells of the new image, and the new scene may
use those cells. The kingdom table's destination `(32, 509)` is a ground palette in
`izumi` (the dark strips along the hedges) and in `town0c` (the house floors), so a late
step there makes that ground transparent for the whole visit. The play page drops its
animator when the tick reports a scene entry
(`crates/web-play/tests/door_entry_vram_page.rs`). The native window steps its animator
against its own copy of the image and replaces both together.

The map viewer has the opposite problem. Its live preview can re-enter the viewed scene
when a script walks out of it (`edson`'s ending record, for example), and the viewer
keeps the walker. The scene loader then rebuilds the image from the bundle's TIMs, which
do not contain the walker's strips. The viewer's animator therefore remembers its source
cells at the install and writes them again on every re-entry
(`FieldSceneAnim::remember_sources` / `repark`). A preview that stops after its last
re-entry stops on the viewed scene, so the page always draws the image of the viewed
scene and not of the script's destination.

## Mechanism 2 - the ambient move-VM effect tree

Most ambience is a tree of small invisible actors called **stager parts** ("parts"
below). They run move-VM bytecode from the scene's prescript bundle. For the effects
below a part draws no mesh. Its render tail, the code at the end of its tick, edits VRAM
every frame: it re-tints a captured palette rect (mode 3) or rotates a texel rect (mode
4). A part can also fire sound cues. A part whose model selector names a scene-pack mesh
does draw that mesh. `noaru`'s ice floor is one, a bowl that the part keeps on the
camera focus with ext `0x24`
([move-vm-overlay-ext](move-vm-overlay-ext.md#world-position-lerp-0x24--0x2a-and-box-gates-0x06--0x07)).

### Install chain

At scene entry the placement installer runs each MAN **partition-1 placement**
through the field VM for one frame slice, and every op `0x34` sub-3 that slice
executes installs one stager record:

```text
field VM op 0x34 sub-3 (arg)
  -> FUN_800252EC(arg + 1)              ; record = _DAT_8007B8D0 + offsets[id]
  -> FUN_80021B04(parent+0x14, ..., record, 0x1000)
                                       ; seat the part, PC = 2, and run its
                                       ; move-VM bytecode ONCE immediately
  -> FUN_80023070 every game tick thereafter
```

Scene entry uses the same instruction as a running script. `FUN_8003A1E4` has no install
code of its own. It calls `FUN_801DE840`, the field VM, for one frame slice per
just-spawned placement, and the install happens in that dispatcher's op `0x34` sub-3 arm
at `0x801E00B0`.

The arm also sets the part's starting position. It calls
`FUN_800252EC(bytecode[1] + 1, s5 + 0x14, s5 + 0x24)`, where `s5` is the executing
script's context, or the actor named by the `0x80` cross-context prefix. `FUN_80021B04`
copies `ctx[+0x14..+0x1A]` into the part's world position (`0x80021B94..`) and
`ctx[+0x24..+0x2A]` into its render banks (`0x80021D8C..`). A scripted install therefore
starts where its actor is, not at the player. The stager spawns its parts through
`jal 0x80020de0` at `0x80021B78` (template `0x8007062C`, tick `FUN_80021DF4`, list
`0x8007C350`) and tests the result (`bnez s0` at `0x80021B84`), so a failed spawn drops
the part.

Any kind of script can contain the install. Many scenes put it on a dedicated
effect-actor record (`install id N` + infinite loop), the Shift-JIS-named "effect"
actors of the prescript consumer census
([`scene-bundles.md`](../formats/scene-bundles.md#scene_event_scripts---prescript-only)).
An ordinary placement with a script and dialogue installs in the same way, and on the
retail disc that is the majority case: of the scenes that install an ambient tree at
entry, 22 have it on a pure effect-actor record and 41 on an ordinary placement. Whether
an install runs at entry depends on
[which ops the load slice reaches](#which-installs-fire-at-scene-entry).

#### Which installs fire at scene entry

`FUN_8003A1E4` is the pre-run that the placement spawn loop calls for each just-spawned
placement. It has its own copy of the per-actor script runner's frame slice. Two
branches in it decide which installs run:

- **The first opcode decides whether the pre-run runs.** `0x8003A480` reads
  `bytecode[pc0]` and runs `addiu v0,v1,-0x24; sltiu v0,v0,0x2; beq v0,zero` past the
  whole VM loop. Unless the first byte is `0x24` or `0x25`, the record's script does not
  run at load. Every placement that installs something at entry opens with `25`.
- **The slice runs while `(opcode & 0x7F) >= 0x20` and stops *after* executing an opcode
  whose full byte is `0x21`** (`0x8003A4C4` `beq s1,s4` against `li s4,0x21`; it tests
  the raw byte, so the cross-context `0xA1` does not stop it). It also stops when the
  dispatcher returns an unchanged PC. `FUN_80039B7C`'s per-frame slice (`0x80039E20`)
  makes the same two tests.

A disassembler shows both `0x21` and `0x25` as "nop", but only `0x21` ends the slice. A
record written `25 / 34 30 00 / ...` runs its install in the load slice whatever ops
come after it, and the placement stops at the `21` further down. A second install
*after* that `21` (`edkorout` P1[15]) belongs to a later slice. A free-roaming placement
never gets one, because the per-actor ticker only steps the script of an actor with the
script-engaged bit.

A static reader can use the record's **unconditional entry prefix**: walk from the first
opcode and stop at the first branch, jump, blocking op or `0x21`. This deliberately
finds too few installs, because an install behind a flag test deeper in a record
(`nilboa` P1[3]'s second install, both of `suimon` P1[4]'s) depends on runtime state.

#### Fan-out and loops

Installer records spawn further parts with move-VM op `0x25` (spawn child from the
prescript bundle). Each child also has its first run inside the parent's spawn op. This
order matters in two ways: the child's `rand()` draws come between the parent's, and the
parent's later ops read the bundle words the child wrote. `uru2`'s rain record `0x6A2`
spawns a splash (`25 0C`), then draws three picks (`2F 30`) that choose the system flag
its second spawn (`25 0D`) tests. The port also runs the child inside the op
(`ambient_actor_tick`). If the child ran after the parent's whole pass, the picks would
get the splash's random values and the second spawn would test the wrong flag.

The counted-loop pair op `0x18`/`0x19` (and `0x1A`/`0x1B`) drives repeated spawns.
`0x18` stores the PC and a counter. `0x19` decrements and jumps back to the saved PC + 2
**while the decremented count has not underflowed**. The loop ends when the count goes
below zero, advancing 1 word, so a counter of N runs the body N + 1 times. The `0x4000`
bit marks an infinite loop that never decrements.

### The part pool and the halted-part free

A stager part is an ordinary actor from the scene's shared actor pool, which is small
and has a fixed size. Every actor in the scene uses that pool, not only the ambient
tree. `FUN_800203EC` fills the free stack with `0x8E` down to `0`: **143 slots**, `0xD8`
bytes apart. `FUN_80020454` pops one per spawn and returns null when the stack is empty.
`FUN_80020DE0` treats that as an error: it increments the failed-spawn counter
`0x8007B8A0`, logs through `FUN_800567A8` and returns null. The frame driver
`FUN_80016444` prints `WORK ERR%d` with that counter every frame it is non-zero (see
[`field-oddities.md`](../reference/glitches/field-oddities.md#work-err-on-mt-rikuroa)).
`FUN_800204A4` pushes a slot back.

```mermaid
stateDiagram-v2
    [*] --> Live: pop (FUN_80020454)
    Live --> Live: walk ticks the part
    Live --> Halted: move-VM op 0x08 sets +0x10 bit 0x8
    Halted --> Marked: next walk sets +0x10 bit 0x02000000
    Marked --> [*]: next walk - FUN_80024DFC teardown, push (FUN_800204A4)
```

The per-frame actor-list walk `FUN_8002519C` returns the slots. For each live actor it
tests `actor[+0x10] & 0x8`, the bit that move-VM op `0x08` HALT sets (`0x800251E8`),
**before** it dispatches the actor's tick word. Only the not-halted branch reaches the
`jalr`. A part's render tail therefore runs for the last time inside the call that halts
it, and its CLUT-cell write and strip rotation stop there.

The walk is the frame driver's actor pass, which runs once per game frame. A part
therefore ticks only then, together with the placements and the walkers, and not on
every vsync. A PCSX-Redux breakpoint on `FUN_80021DF4` and on the `rand()` thunk over
idle field states (`deroa_field_door_hop`, `koin1_field_route_walk`, every two and every
three vsyncs) logs the part ticks and their move-VM draws (return address `0x801D371C`,
the ext op's `jal`) on the pass vsyncs only (grade: capture). The port queues one part
tick when its actor pool runs (`World::tick`). A separate counter could drift away from
the pass, and a part's `rand()` op would then draw on a vsync between passes, where
retail draws nothing.

Inside the pass the parts tick before the placements. The parts are actor list `1`
(`0x8007C350`) and the placements list `2` (`0x8007C354`). `FUN_80016444` passes
`FUN_8002519C` list `0` (camera, emitter, the script handlers), then list `1`, then
lists `3` and `2` (`0x800165A0..0x8001661C`; with `0x1F800394 & 0x10` set, lists `5` and
`4` instead). On a pass where a part's random operand and a wanderer's `0x18` pick both
draw, the part therefore draws first (grade: disassembly).

The port runs the queued part ticks in the world tick just before the placements'
streams (`World::run_banked_ambient_part_ticks`), ahead of the talks and the
touched objects' records, which are list-`2` contexts too. It leaves only their VRAM half, the
strip rotations and the cycler captures, to the host's `World::step_ambient_fx`. If the
parts ticked in the host's frame tail, after the placements, each wanderer would take
the random value that retail gives to a part. In `koin6` flat `12`, in a one-tile-wide
box, would then draw the `-Z` pick that the box rejects, where retail's draws `+X` and
walks, and the random stream would differ from retail's from ten vsyncs into the film.

A part that a script context spawns takes its walk tick in the same pass. The stager
links each new part at the end of list `1` (`FUN_80021B04` calls `FUN_80020DE0` with
`_DAT_8007C350`, `0x80021B6C..0x80021B78`), and the record contexts and the system
script run on list `0`, ahead of it. The walk covers list `1` even if it was empty when
the pass began. The part therefore runs twice on its first pass, the spawn-time run and
then its walk tick, and the walk reaches every child those runs spawn.

`nilboa` `P2[11]` installs record `10`, which spawns the spark spawner `47`. On that
pass retail draws `54` move-VM `rand()` words (`ra 0x801D371C`): the spawn-time run's
three sparks, the spawner's walk tick with three more, and the walk ticks of all six
(grade: disassembly and capture). Once the list-`0` scripts have spawned parts, the port
queues a part pass even when the list was empty at the start
(`World::bank_part_walk_for_new_parts`). A placement's record runs on list `2`, after
the part walk, so a part it spawns waits for the next pass (`AmbientPart::behind_walk`), and a system
flag a part raises releases such a record's `4C C5` wait on the pass that raised it. `vozz` `P1[7]`,
the talk at the Genesis tree, does both: on retail's RAM at vsyncs `583` and `820` of its film each part
it spawned has run exactly as many passes as the port's (grade: capture).

A walk-on record is a list-`0` context as well, so the parts it seats take the walk of the pass
on which the player crosses its tile. The port runs that part walk behind the crossing's record
(`World::run_owed_field_npc_ambient`) and ahead of the placements' draws. If the parts waited a
pass, their cues would sound one pass late and the random stream would part from retail's there.
In `nilboa` `P2[1]` and `P2[2]` it did, at vsync `133` of the film (grade: capture).

A placed emitter's level is worked out from the camera focus that its own pass sees. The port
takes the stored focus with the step the camera is about to make on that pass
(`World::emitter_focus`), since its camera moves after the emitters run. The step
is the player tick's: the pin on where that tick found the player, held inside the region's edge
(`FUN_801DB510`, `FUN_801DAA50`). A move that a record makes later in the pass is not in it, so
the ground fog a record's walk brings in spawns around the player's previous spot
(`climb_wall`, grade: capture).

The slot is freed one walk after the part stops. The code for a halted actor tests bit
`0x02000000`. While it is **clear**, the code skips the teardown and sets it
(`0x800251F4` `and`/`beq` against `lui s3, 0x200`), so the first walk that sees a halted
actor only marks it. The next walk runs `FUN_80024DFC`, which releases the heap buffers,
and pushes the slot back with `FUN_800204A4`. The buffers include the mode-3 capture at
`+0xA8`, freed when the tick word is the stager render tail `FUN_80021DF4` with
`+0x5A == 3`. The teardown also fires the `+0x5A == 5` cue through `FUN_800250D4`.

Freeing the slots keeps the counted-loop fan-outs finite. Several scenes have
**emitters**: parts that run an infinite `0x18 0x4000` loop around a wait and an
op-`0x25` spawn, and whose children halt within a few ticks. The live population is the
spawn rate times the lifetime, from single digits to a few dozen, and no scene comes
near the 143 limit. The number of parts *created* over a minute of standing still is in
the thousands. A reader that ignores the free path would see enormous trees in those
scenes.

A part can also halt itself as soon as it is spawned. Ext op `0x37`
(`2F 37 <n> <delta>`) skips the next word, a `HALT`, while fewer than `n` actors are
live. It reads the top of the free stack `_DAT_8007C348` (`0x8E - top` live,
`0x801D4764`). Every shipped `0x37` uses a limit of `0x80..=0x87`, so the test counts
the whole pool (placements, script handlers and parts). `garmel`'s cave sparks (record
`15`, `0x728`, four per spawner pass) start with `2F 37 0082`, so one node more or less
decides how many of a group stay. A gliding camera's mover (`FUN_801DC0BC`, on list `0`)
and a sound emitter, which draws nothing, each count as one.

The table below counts the actors list by list in captured states (`0x8007C34C`,
`0x8007C350`, `0x8007C354`, `0x8007C36C`; `0x8007C364` is the player pointer, not a
list). Every field and overworld state has the same structure. List `0` has six handler
nodes in every scene: the player tick `FUN_801D1344`, the submode driver `FUN_801D84D0`,
the scheduler `FUN_80036D80`, `FUN_801E76D4`, the world-map entity tick `FUN_801DA51C`
and the ambient emitter `FUN_801D6058`. The scene adds to list `0`:

- one CLUT-walk actor per entry of the scene's CLUT-walk table (tick `FUN_8002504C`,
  draw kind `0xB`, spawned by the field init `FUN_801D6704` at
  `0x801D6CA4..0x801D6CD4`);
- the morph-weight actors `FUN_8002174C` that a script spawns;
- a `FUN_8003BC08` node for each running record context;
- the camera mover `FUN_801DC0BC` while an op-`0x45` glide runs, until the walk after
  its last step frees it;
- the op-`0x49` subsystem actor `FUN_801F159C` while a pause menu, its session or a
  travel art runs;
- a travel art's opener program `FUN_801D4A60`.

The rest is list `1`'s parts, list `2`'s placement contexts, list `8`'s window objects
(the static objects of the window sweep `FUN_801D7B50`) and seven nodes on no list, the
list sentinels:

| State | List `0` | Parts | Placements | Window objects | Live |
|---|---|---:|---:|---:|---:|
| `town01_field_card_boot`, `jou_field_card_walk` | the six | `2`, `19` | `89`, `29` | `0`, `3` | `104`, `64` |
| `garmel_field_card_boot` | the six, one CLUT walker, two morph-weight actors | `29` | `69` | `0` | `114` |
| `map01_field_door_hop`, `map03_field_door_hop` | the six, eight CLUT walkers | `5`, `44` | `14`, `39` | `0`, `5` | `40`, `109` |
| the Door of Wind film at vsync `300` | the six, eight CLUT walkers, the subsystem actor, the opener | `53` | `39` | `5` | `120` |

The states taken at Zeto's line of dialogue have a record context and six window objects
(`116` to `129` live). A spark group spawned while Zeto's rising effect (records `10`
and `13`) fills the pool therefore halts at once, and the states have `25` live sparks
where the spawn rate alone would give `36`. The cave before Songi has a record context
and no window objects (`123` live), and the card-boot state has neither (`114`). In
both, all the sparks stay (grade: capture).

The port's count is `World::actor_pool_top`. It adds up:

- its world actors (the player, the submode driver, the scene actor, the morph-weight
  actors and the opener programs), parts, script arcs and lights;
- in a field scene, its live field-VM channels, its running record contexts (the
  cutscene timeline and helpers), a gliding camera's mover, the window sweep's spawns, the scene's CLUT-walk
  actors (`FieldTerrain::clut_walk_actors`, the table's entry count, set by the scene
  load) and the subsystem actor while a pause session runs;
- a constant `10` for the four other handler nodes and the seven sentinels, less the
  scene actor, which no retail list has in these states.

The count equals retail's in each row of the table. The CLUT walkers matter on the
overworld: without those eight nodes, the travel art's sparkle limit (below) lets about
a third more sparkles stand than retail's.

The port frees a halted part where its walk reaches it, on the second walk that finds it
halted, as `FUN_8002519C` does (`World::tick_ambient_fx`,
`WorldToggles::part_teardown_walk`, on; `LEGAIA_PART_TEARDOWN_WALK=0` frees every halted
part ahead of the walk). Until then the slot is part of the count that a limit reads. A
part refused by a limit at its spawn also keeps its slot through the next walk.

This affects a Door of Wind's lift on `map03`. The travel art spawns a sparkle a vsync
(`2F 37 0078`), and `map03`'s smoke emitter skips its spawn while more than `0x78`
actors are live (`2F 36 0078`). A retail state at vsync `300` of the lift reads the
free-stack top at `0x15`, `0x14` and `0x13` across the frame's three spawns and `0x13`
at the emitter (`retail-exec frame-cost --marks 801D4778` / `801D4758`). The refused
sparkles are still allocated when the emitter reads the count, so the smoke falls from
`41` parts to about `22` while the sparkles stay at about `23`. If the port freed them
ahead of the walk, the emitter would not count them, the smoke would stay at `39` and
only `15` sparkles would stand (grade: disassembly + capture).

An op-`0x25` operand of **0** cannot be used: table entry 0 is the [SFX
descriptor
bank](#the-master-ambient-record-0---the-per-scene-sfx-descriptor-bank), not
bytecode, and the install op always calls `FUN_800252EC` with `arg + 1`.

### The pool's control block `0x8007C348`

The words in front of the pool are a control block with different kinds of fields, not a
table indexed by channel. The layout comes from the stores of the pool helpers and of
the stage init that fills it:

| Offset | Content | Written by |
|---|---|---|
| `+0x00` | free-stack **top index** (`0x8E` when full; the pop's `bltz` refuses at `-1`) | `FUN_800203EC` seed, `FUN_80020424` / `FUN_80020454` pop, `FUN_800204A4` push |
| `+0x04`, `+0x08`, `+0x0C`, `+0x10`, `+0x18`, `+0x14`, `+0x24` (pop order) | seven actor-list **sentinel nodes**, each a pool slot popped by `FUN_80020424` and left pointing at itself | per-stage init `FUN_8001E1B4` (`0x8001E324..0x8001E364`) |
| `+0x1C` | the **player** actor | field MAIN_INIT `FUN_801D6704` at `0x801D6D7C`: the return of the spawn allocator `FUN_80020DE0(0x800705FC, *(block + 4))` |
| `+0x28 + 4*i` | the free stack itself, 143 slot pointers | `FUN_800203EC`, then the pop / push pair |

The reseed `FUN_800203EC` and the seven sentinel pops are skipped when the field resumes
from a battle: resume word `0x8007B8B8 == 2` and next mode `0x8007B83C == 2` (`bne` at
`0x8001E308`, `beq` at `0x8001E31C` to `0x8001E36C`). The failed-spawn counter is still
cleared (`0x8001E304`). `FUN_80016230` saves the block in VRAM when the field exits
(`0x800163E0..0x80016430`) and MAIN INIT copies it back at `0x801D69FC..0x801D6A48`. In
a capture, the pool comes back from the Golem battle on `rikuroa` with every pre-battle
actor live (33 free against 44 before the trigger). In a capture of the return from the
Gimard fight in Rim Elm, the player object is unchanged.

On the way **into** a battle the reseed does run. Every list sentinel then points at
itself, and no field part, ambient or otherwise, is on a list that the battle's draw
walks. The port keeps its field parts across the fight, because the return brings them
back, and stops drawing them while the mode is a battle (`World::field_pool_drawn`, read
by `World::active_effect_kind4_draws` and `World::active_field_fx_part_draws`, the lists
both hosts draw). If they were drawn, `map01`'s mist sheets would appear at their
overworld coordinates in the battle frame and add up to a white bar on the horizon under
Kemaro's low camera.

The channel resolver `FUN_8003C83C`, and the inline copy of it in `FUN_8003A9D4`, does
not index this block by channel either. `0xF8` reads `+0x1C`, `0xFB` walks the `+0x04`
list for the node whose tick word is the world-map entity SM `0x801DA51C`, and any other
id walks the `+0x0C` list comparing actor `+0x50`. The formula `0x8007C348 + 4*i` gives
the player for index 7 only because the player word happens to be at `+0x1C`.

### The CLUT-cell HSV cycler (the "pulsating flesh")

Some scenes appear to have pulsing flesh. The effect is a palette cycler. It is a
`model_sel = 0x4000` render-mode part (`actor[+0x5A] = 3`) whose program runs op `0x2C`
`[x, y, w, h]`. The op captures that VRAM rect into a per-actor buffer (`FUN_8005842C`
descriptor init + StoreImage; `w >= 0x11` heap, else the inline `+0xAC` buffer) and sets
`+0x9C = 1` to start the cycler. The actor render tail (`FUN_80021DF4` mode-3 arm,
`0x800226D8..`) then does the following every frame:

1. It integrates the **H / S / V adds**:
   `+0x90/92/94 += (+0x96/98/9A * DAT_1F800393 * DAT_1F80037D) >> 6`. These are the
   tween source/scale registers, used here for another purpose. Ops `0x2B` (absolute),
   `0x2E` (velocities) and `0x2D` (add) change them.
2. ramps the white-blend amount `+0x68 += (+0x6A * dt) >> 6`, clamped at
   `0x100`;
3. once `+0x9C > 1` calls **`FUN_80019D50`**(mode `+0x9E`, white `+0x68`,
   h `+0x90`, s `+0x92`, v `+0x94`, buffer, descriptor): per captured
   15-bit texel - zero texels stay zero, STP preserved - RGB->HSV
   (`FUN_8001A78C`), `H += h` (mod `0x168`), `S += s`, `V += v` (clamped
   `0..0xFF`), HSV->RGB (`FUN_8001A6C8`, caps `0xF8`), and when
   `mode == 1` a white/invert blend `c += (255 - 2c) * white >> 8`; the
   channels are repacked with `addu`, not `or` (`0x80019FC8..0x80019FE0`),
   so under a negative white amount a negative channel carries into the
   next field; the row is emitted as a fresh `LoadImage` packet onto the
   captured rect (`FUN_800583C8`);
4. advances `+0x9C` (clamped 1000).

The arm runs **before** the part's move VM (`0x80022B94`) and after the wait countdown
at the top of the tick (`0x80021E40`). A velocity set by op `0x2E` therefore changes the
adds from the next tick on. The spawn-time run (`FUN_80021B04`, the VM alone) neither
integrates nor uploads, so a new capture uploads on the second part tick.

A battle part has its first tick on the frame that spawns it, because the spawn is made
from a list-0 callback and the walk reaches list 1 afterwards. By then its program has
stored the rates and started the cycler, so at the end of that frame the cycler has
moved one step and has `+0x9C = 2`. PROT 0921's two backdrop cyclers read `+0x90 = 4` on
the frame arm 3 spawns them, a step-`1` frame at a rate of `4` a vsync
(`--retail-parts`). `World::seat_run_battle_fx` runs the arm on each part it spawns.

The "pulsating flesh" therefore moves no vertex. It is **palette-space HSV cycling on
the texture's CLUT rows**, re-uploaded every frame from the part's capture.

`DAT_1F80037D` is the game-speed rate byte, `8` in the field (SCUS sets it at boot;
`town01` and `koin1` captures read `8`). The adds therefore move
`velocity * frame_step / 8` a tick, and the part's `WAIT_SET v` waits `v` vsyncs
(`+0x54` drains `frame_step * 8`).

`koin1`'s spotlight-cone cycler (cell `(16, 507)`) shows both. It loops op `0x2E` (V
velocity `-2 << 3`), `WAIT_SET 5`, op `0x2E` (`+2 << 3`), `WAIT_SET 5`. A capture one
tick after a `WAIT_SET 5` at frame step 3 has `v = -12`, velocity `16` and wait `16`,
with its two previous uploads still in RAM at `v = -18` and `v = -12`. The brightness is
a triangle wave twelve deep with two ticks a side, so the upload two ticks earlier
equals the newest one.

`kor5`'s looping ambient cue shows the wait. Its record stores cue `0x204` (op `0x1D`),
then `WAIT_SET 0x3C`. A key-on census of a retail `kor5` state has the cue every 63
vsyncs: 60 vsyncs of wait plus the ticks the loop takes. The byte does not vary per
scene or per mode. The core-state reset reloads it from a boot-time copy on every mode
change ([`move-vm.md`](move-vm.md#0x0a---keyframe_load)), and every library save state
reads `8`. The port's ambient tick and the cycler integrator take the byte from
`legaia_engine_field::clut_cell_fx::SPEED_SCALAR`.

#### A capture reads the rows another part recoloured

A capture is the rect as it is in VRAM when op `0x2C` runs, so it includes whatever
another part has uploaded there. The New Game opening uses this. `opdeene`, `opstati`
and `opurud` each start four cyclers over the CLUT rows `(0, 473, 320, 2)` and
`(0, 476, 320, 34)`. Two of them run `2B 00 FC00 00` (saturation `-0x400`, grey), wait,
upload once or twice and halt. As they halt they spawn the other two, which run
`2B 38 80 00` (hue `+0x38`, saturation `+0x80`). Those capture the grey rows, tint them
on two uploads and halt in turn. A halted part uploads nothing more and its buffer is
freed, so the last tint stays in VRAM for the rest of the scene. This gives the opening
its sepia colour
([cutscene](cutscene/tint-sepia.md#full-scene-sepia-grade-the-gold-prologue-look)).

A PCSX-Redux log of `FUN_80019D50`'s arguments from `s1_newgame_field` confirms it. The
tint parts' buffers are grey where the grey parts' have the disc colours (`(13, 10, 9)`
became `(13, 13, 13)`). The uploads are on `opstati`'s game frames 1, 3 and 4 and
`opurud`'s 1, 2, 4 and 5 (grade: capture).

Each wide upload converts `4066` non-zero texels and costs `1150..1316` hblanks, so
those frames take longer than their frame step
([engine](engine/field-frame-cost.md#the-field-frame-cost-model)).

The timing of the tint parts also shows that the walk reaches a child on the pass that
spawns it. A grey part halts on frame 1 and spawns its tint part, whose spawn-time run
stops on `09 0000`. For the uploads to come on frames 3 and 4, the second and third arm
runs after it, the tint part's op `0x2C` has to run on frame 1. The walk reads each
node's successor before its tick (`0x800251D8`), so the spawner must link the child
behind the walk's current position.

The port keeps one capture per part (`AmbientPart::cycler`), taken after the tick whose
op `0x2C` ran. It comes from the rect's newest upload by another part when there is one,
and from VRAM otherwise (`World::take_cycler_captures`). The walk ticks a child spawned
on the pass. Two shortcuts would break the opening: a capture keyed by rect and taken at
a part's first upload gives the tint parts the disc colours, and a limit of `256` on the
rect width skips the wide rows.

### The self-modifying spawn stepper

jou's cycler record opens with ext op `0x2F 0x1E`, the in-place add
`bytecode[pc + op2 + 4] += op3`. It changes **the `x` operand of the op `0x2C` that
follows it** in the shared prescript bundle. Each spawned instance adds 16 to the shared
word and then captures its own cell, so fifteen spawns of one record cover a CLUT row in
16-halfword cells. Ext `0x1E`'s size is **4** (it skips its own operand words). Because
the op writes the bundle in memory, the op-`0x2C` after the `0x1E` reads the new `x` in
the same run. The fifteen cyclers take cells `0x10..=0xF0` of row 502, and the lightning
director's own capture is cell `0x00`, so together they cover the whole row.

### jou worked example (prescript records, extraction 0630)

jou's MAN carries **one** ambient install (P1[1]: `34 30 00` -> record 1).
Record 1 clears system flag `0x364`, then spawns:

| Child | Parts | Role |
|---|---|---|
| record 20 | 1 | Lightning **director**: mode-3 cell `(0, 502)`, strike cadence randomised by ext `0x05` `RAND_ADD` (writes `min + rand % range` into the next wait's operand), player-bbox gates (ext `0x06`), sets flag `0x364`, screen flash (ext `0x3C` fade toward grey), thunder cue (op `0x1D` -> `DAT_8007B6DE = 0x20B`) |
| record 21 | **15** (loop `0x18 0x0E` + `0x19`) | The flesh-palette cyclers: mode-3 cells tiling CLUT **row 502**, idle at zero adds, 4-step bright/desaturate decay on flag `0x364` |
| record 22 | 1 | Mode-3 cell `(0x70, 504)` - the lightning palette: idles at `V-add = -255` (dark), jumps bright on flag `0x364`, decays |
| record 23 | 1 | Render-mode-4 setup (op `0x1E` - the [VRAM-rect scroller](#the-vram-rect-scroller-render-mode-4)) |
| record 45 | 1 | Ambient SFX loop: infinite `0x18 0x4000` loop of op `0x1D` cues `0x20E..0x211` with `0x09` waits |

Partition-2 cutscene timelines install args 1..9 (records 2..10), the effects of the
story scenes (op `0x13` effect-descriptor children, op `0x1F` morph installs, op `0x14`
colour ramps at absolute world positions). These start from cutscenes, not at scene
entry.

### Rogue's Tower: one texture, two looks

`rugi`'s walls and torches change between brick with candles and rock with purple
flames, with the same geometry. The 4-bit wall pages (`(704, 0)`, `(768, 0)`) are drawn
so that two images share each texel, and CLUT row `508` decides which one shows: palette
0 draws the bricks, palettes 11..15 (`x = 176..240`) the rock. Row `506`'s palette 0
belongs to the flame sprites (`(576, 0)`). It is opaque black in the brick look, so the
additive flames are invisible.

Prescript record 34, installed through `P1[1]`'s `34 30 00`, runs the change once system
flag `0x594` is set. A save made past the tower's entry has that flag set. The record
does the following:

1. clear `0x462` / `0x463`, wait for `0x594`, then loop forever;
2. wait 600 vsyncs, raise `0x463`, and step palettes `2..15` onto palette 0, `MoveImage((x, 508, 16, 2), (0, 508))` every 3 vsyncs;
3. clear `0x463`, raise `0x462` (the rock hold), and cycle palettes `11..15` three times, 16 vsyncs on `11`;
4. step back down to palette 1 and clear `0x462`, unless flag `0x46A` holds the rock.

Records 35 and 36 step the page frames (`(800, 0)`.. onto `(768, 0)`) on the same clock, and records 23 / 25 / 26 / 28 ease the torch rows `506` / `507` on `0x462` / `0x463`. The port runs all of it through the move VM's op `0x40` (`rugi_illusion_flicker_disc`: rock 639 ticks after entry, brick again at 869).

A battle does not interrupt the cycle. The tree's parts stay in their lists through the
fight without ticking, and the battle's return reloads the scene's whole TIM list
(images and CLUTs back to the disc). The first field frame therefore draws bricks, and
the resumed part copies the rock palette back in at its next step.

The reload happens because the return's field init walks the scene's main entry again.
`FUN_801D6704` calls the descriptor walk `FUN_80020224` at `0x801D6B0C` on every entry,
including the return from a battle. The walk passes each chunk to the dispatcher
`FUN_8001F05C`, which uploads the TIMs (disassembly). A PCSX-Redux run of
`battle_menu_rugi_barra_retail` to its field return reads all 17 TIM images at the disc
bytes on the second field frame, row 508 back at rock by frame 100 with `0x462` still
set, and bricks with both flags clear by frame 300 (capture).

The port does the same on both hosts. The field entry keeps the rects the scene's own
TIMs load into, with the texels the load put there (`SceneResources::scene_tim_rects`,
`World::seat_field_tim_reload`). The scene host's battle return requests the reload, and
the next field VRAM pass writes them back (`World::reload_field_tims`, at the head of
`World::step_field_vram_effects`, which the native window, the browser page and the
headless drivers all run). The test
`rugi_battle_return_reloads_the_brick_palette_and_the_hold_steps_rock_back` checks a
return inside the rock phase: it draws the disc's brick palette, and the next step
copies a rock palette back in. The overworld's kingdom loader is a different walk and
keeps its VRAM.

A replay resumed from a battle state starts with a new tree. Its record 34 would start
at step 1 and draw bricks after the flee, where retail, saved inside the rock phase,
draws rock. The save state does contain the old tree. The battle's mode-entry prologue
`FUN_80016230` saves the field's whole actor-pool block (`0x8007C348`, `0x7B0C` bytes)
in the VRAM rect `(960, 0, 64, 256)` and the return copies it back. A battle state's
VRAM therefore has the field's parts as they were when the fight began (sixteen on
`battle_menu_rugi_barra_retail`).

The battle points the stager-bundle word `0x8007B8D0` at its own bundle (`0x8009D69C`
there, `0x8014BD30` on the field), so the saved parts' record addresses are rebased on
the scene's own record offsets (`World::rebase_part_vm_seeds`). The retail comparison
reads them (`retail_stashed_part_vm`). The child process writes them over its new tree
on the first field frame after the return (`LEGAIA_DIAG_RETURN_PART_VM`,
`World::seat_ambient_part_vm`): the program words, and for a mode-3 cycler its adds,
rates, white and gate, which the torch rows use. A part the new tree has no twin for, such
as a mist sheet that a spent record launched, is stood up whole from the saved words and its
move buffer (`LEGAIA_DIAG_RETURN_PARTS`, `LEGAIA_DIAG_RETURN_PART_KEYFRAMES`), the parts take the saved angles, and a part of
the new tree whose record the saved pool does not hold is retired
(`World::retire_unparked_ambient_parts`). With this the `rugi_flee` battle-end
film's field state reads `.992`, with rock and purple flames on both sides.

### The VRAM-rect scroller (render mode 4)

Mode 4 changes **texels in place**: it rotates a VRAM rect under whatever meshes sample
it, and touches no vertex, UV or CLUT. Waterfalls move this way.

Move-VM op `0x1E` sets it up in one instruction. It writes `+0x5A = 4` and then seven
operands into `+0xC4` (period reload), `+0xCC` / `+0xCE` (per-period horizontal /
vertical step) and the rect `+0xD0..+0xD6` (`x, y, w, h`), in that order (`FUN_80023070`
`0x80023694..0x800236F0`). It does *not* set the countdown `+0xC6`, so a new part
rotates on its first tick.

The render tail then runs, per game tick (`FUN_80021DF4`
`0x80022CB8..0x80022EE0`):

1. `+0xC6 -= DAT_1F800393`, the adaptive frame step **alone**. Unlike the mode-3 arm,
   this one does not include the `DAT_1F80037D` speed scalar. The branch is
   `sll v0,0x10; bgez`, so the arm runs on the tick when the stored halfword goes
   negative.
2. On that tick `+0xC6` reloads from `+0xC4` and the two steps are read;
   otherwise both stay zero and both arms below are skipped.
3. Each non-zero step runs the same three-call strip rotate, horizontal
   first (`0x80022D08..`), vertical second (`0x80022DF8..`). With
   `sw = +0xCC * frame_step`: `FUN_8005842C` (`StoreImage`) captures
   `(x, y, sw, h)` into a scratch buffer bump-allocated off `0x1F8003A0` at
   `((sw*h*2) + 3) / 4 * 4` bytes; `FUN_80058490` (`MoveImage`) slides
   `(x + sw, y, w - sw, h)` onto `(x, y)`; `FUN_800583C8` (`LoadImage`)
   re-inserts the strip at `(x + w - sw, y, sw, h)`. Net: a **cyclic left
   rotation** by `sw` halfwords. The vertical arm is the transpose
   (`sh = +0xCE * frame_step`, top strip out, remainder up, strip back in at
   `y + h - sh`) - a cyclic up rotation.

```text
horizontal step sw:   [ A | B ............ ]   ->   [ B ............ | A ]
                        sw   w - sw                   w - sw           sw
```

Seventeen scenes put a live scroller on screen from their plain scene-entry
ambient tree, resolved by walking the records through the move VM (a
*linear* scan for the op word over-reports - the records jump):

| Scene | Rect `(x, y, w, h)` | Per-period step |
|---|---|---|
| `jou` | `(0x220, 0x80, 0x0E, 0x80)` | up 1 |
| `jouinb` | `(0x280, 0x100, 0x14, 0x80)`, `(0x280, 0x180, 0x14, 0x80)`, `(0x294, 0x100, 0x14, 0x50)` | up 3 / 6 / 7 |
| `jouind`, `jouine` | `(0x240, 0x100, 0x14, 0x80)`, `(0x240, 0x180, 0x14, 0x50)` | up 3 / 7 |
| `vell` | `(0x2AA, 0x28, 0x14, 0x80)`, `(0x2AA, 0xA8, 0x14, 0x50)` | up 3 / 7 |
| `korout` | `(0x280, 0x00, 0x40, 0x100)` | up 1 |
| `koin3`, `other7` | `(0x280, 0x00, 0x08, 0x100)` | up 2 |
| `keikoku` | `(0x240, 0x00, 0x20, 0x100)` | up 1 |
| `deroa` | `(0x268, 0xA0, 0x18, 0x60)` | up 1 |
| `noaru` | `(0x240, 0x00, 0x18, 0x60)`, `(0x258, 0x00, 0x08, 0x20)` | up 1 / 1 |
| `dolk` | `(0x2E0, 0xE0, 0x10, 0x20)`, `(0x2F0, 0xE0, 0x10, 0x20)` | up 1 / 2 |
| `dolk2` | the same two rects | up 1 / 1 |
| `jiji` | `(0x310, 0x00, 0x10, 0x20)` | up 1 |
| `dohaty` | `(0x2C0, 0xC0, 0x10, 0x40)` | up 1 |
| `station` | `(0x300, 0x100, 0x18, 0x60)` | up 1 |
| `tunnelc` | `(0x300, 0x100, 0x20, 0x80)`; `(0x00, 0x1FC, 0x100, 0x01)` | up 1; **right 0x10** |

Sixteen of the seventeen scroll **vertically only**, upward, over a rect in the upper
texture band (`x >= 0x200`), for falling water and energy columns. `tunnelc`'s second
scroller is the exception. Its full-width one-row rect at `(0, 508)` is a **CLUT row**,
stepping right by 16 halfwords, so the same rotation cycles a palette. The mode does not
distinguish the two cases, because `StoreImage` / `MoveImage` / `LoadImage` do not
depend on what the texels mean.

None of them retires. jou's record 23 is the typical form, three lines long: the `0x1E`
op, then an infinite `0x1A` / `0x1B` wait loop. The VM waits and the render tail scrolls
forever. The mode-3 write is recomputed each frame from a cached capture, but the
rotation is **destructive**: each one works on the VRAM the previous one left.

The arm belongs to the part tick and not to the ambient tree, so a battle effect part
runs it too. PROT 0903's fire tunnel (the Gimard summon's attack) sets one up on
`(0x1F8, 0x70, 0x08, 0x80)`, stepping up one row per period. This is the flame band that
its inner layer samples on page `(448, 0)` through CLUT `(208, 476)`. In
`gimard_burning_attack` the part is on the effect list with `+0xCE = 1`, and the band is
rotated compared with the copy at the start of the summon.

A strip with an odd number of texels ends in a half-filled 32-bit word. PCSX-Redux
answers that word's `StoreImage` read with `0x0400` instead of the texel, and the
`LoadImage` puts it back at the rect's far corner. Queen Twister's ray texture
(`63` texels wide, one row a vsync) gets a wrong halfword on each pass that spans three
vsyncs, and the rays that sample it differ by a pixel here and there. The evolved Cort's
arena rect `(832, 0, 63, 191)` ends up with `0x0400` in its whole last column. Mednafen
states of the same arena keep their texels there, so this is the emulator's read and not
the game's. The port keeps the texel, and repeats the loss only when it is compared with
a PCSX-Redux capture (`vram_scroll::set_pcsx_odd_readback`, under
`LEGAIA_PSX_CAPTURE_RASTER`).

The engine runs the same integrator over every live part of the battle effect scenes
(`World::queue_battle_part_scrolls`, after each scene's tick). It applies the resulting
rotations to the battle VRAM with the stage module's `MoveImage`s
(`World::apply_battle_vram_moves`), which both hosts call.

The arm's strip is `+0xCE * step` and a period-`0` scroller runs every pass, so it moves
`+0xCE` rows a vsync at any frame step. Iota's two pages read `92` and `184` rows over
`96` vsyncs at step `4` for `+0xCE` of `1` and `2`. The step is the battle frame's, the
number of vsyncs its pass spans. The display clock's `frame_step` reads `3` in a battle
and is a different value.

### The master ambient record 0 - the per-scene SFX descriptor bank

Town prescripts' record 0 is the fixed run of 8-byte rows
`[u8 p][u8 t][u8 l][u8 n][u16 3][u16 0]` (the "768-byte master ambient
stager"). It is not move-VM bytecode: it is the **per-scene extension of the
sound-effect descriptor table** ([`sfx-table.md`](../formats/sfx-table.md)),
covering cue ids `>= 0x200`.

The address calculation shows this. In field mode the bundle base `_DAT_8007B8D0` is the
scene buffer + `0x12800`, the prescript bundle (`field_asset_loader`
`0x8001F840..0x8001F864`, `lw v0,0xd8(s3)` with `s3 = 0x1F800314`). Both SFX consumers
then reach the bank through the bundle's own offset table:

```text
id <  0x200:  desc = DAT_8006F198 + id*8               ; the static table
id >= 0x200:  desc = _DAT_8007B8D0 + offsets[0]        ; = record 0
                     + (id - 0x200)*8
```

`FUN_800250D4` (`0x800250FC..0x8002514C`) keys `+3 & 0x1F` voices on. `FUN_80016B6C`
(`0x80016C24..0x80016CB0`) drains the cue ring and, on the same descriptor, prints the
debug line `"setbl p:%d t:%d l:%d n:%d id:%d"` from bytes `+0..+4`. `offsets[0]` is the
same word that `FUN_800252EC` reads for stager id 0, so record 0 and the runtime SFX
bank are at the same address.

| Byte | Field | Observed |
|---|---|---|
| `+0` | program | - |
| `+1` | tone | consecutive within a program |
| `+2` | level | clustered in the low 60s, where the static table's `l` sits |
| `+3` | voice count | `1..=2` |
| `+4..+5` | category | always **3** - the variable VAB slot a per-scene bank keys |
| `+6..+7` | trailer | zero, as in the static table |

The record's size varies per scene. jou reserves 96 rows and fills 40 (`0x200..=0x227`);
`rugi` has 21, all filled. jou's lightning director cues `0x20B` and its ambient SFX
loop cues `0x20E..0x211`, which are rows 11 and 14..17 of its own record 0, all inside
the filled range. `p` and `t` are the program and the tone inside the scene's VAB, as in
the [static table](../formats/sfx-table.md).

This has two consequences:

- `0x8007B8D0` is a shared *current-bundle* slot, not one subsystem's pointer. The
  **battle** sound-bank loader `FUN_8001FA88` (sole caller `0x80051A3C` inside battle
  init `FUN_800513F0`) puts its own `0x1800`-byte buffer there. It saves that bank's
  record-0 address at `gp+0x678`, because the next scene load overwrites the slot. The
  battle cue router `FUN_8004FE5C` writes each cue's category through that pointer
  ([`bse-dat.md`](../formats/bse-dat.md)).
- Record 0 is data, so it must **not** be spawned as a stager. A walk that treats it as
  move-VM bytecode reads the `0x0003` category word as `WORLD_ROTATE_ADD` and fails on
  the next row.

## Mechanism 3 - strip cycling and vertex morphs

- **Texture strip cycling** (op `0x40` `MOVE_IMAGE`): a move program stamps
  authored VRAM frames over the displayed texel rect - the field 4-frame
  strip cycles live-traced in [`move-vm.md`](move-vm.md#0x40---move_image-size-7).
- **Vertex morphs** - the type-7 **VDF pack** chain, next section.

### The VDF vertex-morph chain

Every scene bundle has a slot for a type-7 **VDF pack**. It contains per-vertex delta
sets that are blended onto a mesh at draw time:

```text
VDF pack
  u32 count
  u32 offsets[count]              -> sub-entry
sub-entry
  u32 record_count
  record[record_count]:
    u32 group                     TMD group the deltas apply to
    u32 dst_index                 first vertex
    u32 count
    count x 8-byte deltas
```

61 bundles fill it. jou has 17 sub-entries of ground-vertex deltas, and the
`jouina`/`jouind`/`jouine` interiors have the largest packs. `rikuroa` has its pack as a
streaming `DATA_FIELD` VDF chunk instead of the bundle slot. Dispatcher case 7 installs
the decoded pack at `DAT_8007B7DC`, and `FUN_8001FBCC` builds the sub-entry pointer
table at `0x80083E58`.

**Arming from the ambient tree.** A stager part can have a mesh: `model_sel` binds
scene-pack TMD `model_sel - 5` (the retail global-TMD table `DAT_8007C018` has the five
character meshes ahead of the pack, `DAT_8007B6F8 = 5`). Such a part runs op `0x0A`
`[reset][count][(vdf_idx, up, down) x count]`. Each `(vdf_idx, up, down)` entry is a
**lane**, one delta set with its own weight. The op writes the lane sub-entry indices
(`+0xB0 + i`, bytes) and the per-lane ramp velocities (`+0xB8`/`+0xC8`), and sets the
actor flag bit `0x1000`. The ramp envelope `FUN_80020740` then moves each lane's weight
(`+0xA0 + i*2`) per frame, controlled by the `+0x62` envelope flags that the record sets
with op `0x32` (rikuroa `0x0400` = hold at peak; town0e `0x1000` = recycle the pulse).
Op `0x1F` installs directly: it writes the index bytes and four weights at once.

These records on the disc contain op `0x0A`:

- `rikuroa`/`rikuroa2` records 69/70, spawned from the entry install behind system flags
  `0x281`/`0x282`, so the generator sacs swell only at that point of the story;
- `town0e` records 10/11, spawned x3+1 from its record-1 tree (see
  [below](#town0es-installer-is-a-placed-actor-not-an-effect-actor));
- `jagaroom` records 20/21, which no op-`0x25` in the table references, so they are not
  installed at entry.

**jou starts no morph at plain entry**: none of its 47 stager records contains `0x0A`.
Its flesh-growth morphs run from the P2 cutscene records (op `0x1F` in record 13).

**Render substitution** (`FUN_8001ADA4` `0x8001B424..`, per drawn group) runs when the
part's flags have bit `0x1000`. `FUN_8001C604(actor, group)` copies the group's
rest-pose GTE vertices into scratch at the top of the `_DAT_8007B85C` buffer. It applies
every armed lane's matching records, scaled by the lane weight (`FUN_8005B038`:
`dst += delta * weight >> 12`, GPF saturation), and points the group table's vertex
pointer at the scratch copy for that draw. The caller restores the original pointer
afterwards, so the rest pose is never modified.

Each draw starts from the rest pose. The copy (`0x8001C680..0x8001C6A0`) runs on every
draw before any lane is added, and each lane adds its records scaled by its live weight
(`lhu a3,0xa0(s4)` into `FUN_8005B038`). When the envelope has brought every lane to
`0`, or the flag bit is cleared, the original mesh is drawn. Both hosts upload the rest
mesh again when a slot's last live lane ends: the native window over its morphed one
(`take_field_morph_rebuilds`), and the page when its `field_morph_reach` turns negative
and `field_morph_positions` builds the rest positions. Keeping the last live frame
instead would leave `vell`'s grown Bridge Grass one envelope step short of its rest
pose.

The substitution applies to the part's own draw, not to every mesh of its pack slot.
`FUN_8001ADA4` copies the drawn actor's `+0x10` to the scratchpad
(`0x8001ADF4..0x8001ADFC`) and tests that copy per group. A stager part with a mesh
therefore draws its own morphed vertices (`World::part_morphed_tmd`, used by both hosts'
field-FX passes), independently of what the placed objects sharing its slot draw.

**rikuroa's rockfall rocks** are an example where the morphed mesh is the whole effect.
The two rockfall records install effect trees (`P2[44]` and `P2[45]`, both `34 30 0D`)
whose mesh parts are stager records `54` / `55` (`model_sel` `63` / `64`, pack slots
`58` / `59`). At rest each mesh is a stalactite hanging 150 to 650 units above the
part's origin. The record starts the part `0x400` above its spawner and lets it fall for
63 vsyncs. Op `0x0A` then arms lanes `9..=0xC` / `0xD..=0x12`, and the envelope ramps
them to full weight. This lays each rock across the cave path, rows `119..120` for the
first and rows `109..110` for the second, under the walls each record paints.

The part then loops on `X_IF_NOT_FLAG 0x300` and stays drawn until the Golem record
`P2[47]` raises `0x300` ("the cave is about to collapse"). A scene entered with `0x281`
/ `0x282` set places both rocks from the entry tree (records `69` / `70`: the same
lanes, the same loop). Drawn from the rest mesh, the rock would hang unseen in the roof
while Terra says "That was close", and the player would hop over a bare path.

A retail film of the second rockfall (player position written into
`rikuroa_field_card_walk`, with `0x282` and `0x300` cleared) shows the rock on the path
afterwards. A card-loaded state with `0x300` set has both parts in the pool with `+0x10`
bit `0x8` up, and a film walked over the rows from it shows the path bare. The tests are
`engine-session/tests/rikuroa_rockfall_rock_disc.rs` and
`web-play/tests/rikuroa_rockfall_rock_page.rs`.

**Field actors arm the same lanes through field-VM op `0x4B`** (`0x801E0820..0x801E08C0`
in `FUN_801DE840`). `[4B count base (up:u16 down:u16) x count]` writes sub-entry
`base + i` to `+0xB0 + i`, the two velocities to `+0xB8` / `+0xC8` and a zero weight to
`+0xA0`. It raises `+0x10 & 0x1000` and rewrites `+0x62 = (+0x62 | 0x1000) & 0xD3FF`. It
does not select a clip. The actor tick's anim step `FUN_800204F8` runs the envelope
before it moves the clip cursor. A census over the disc's MAN scripts finds the op in
most towns and dungeons, either in a placement's own prologue or in a cutscene's
cross-context op. The deltas apply per TMD object in object-local space, before the bone
transform, because `FUN_8001C604` runs per group before the draw.

Three examples of field actors:

- **rikuroa's Genesis tree** is three `.MAP` placed objects bound to `P0[2..4]`. While
  story flag `0x142` is clear, their bind-time prologues arm `4B 07 00 ..` /
  `4B 01 08 ..` / `4B 01 07 ..` and then raise HOLD (`2B 0A`). The envelope therefore
  starts every lane at `0x1000` and the tree draws withered. A pre-Caruban state has
  those weights with `+0x62 = 0x415`; a post-Genesis state has them at `0` and draws the
  full tree.
- **Rim Elm's Genesis tree** is placement `P1[50]` in `town01`, which has no clip. It
  keeps sub-entries `3..=6` at peak until the tree revives. The mesh on the disc is the
  revived tree, and the morph makes it look withered.
- **jouind's flesh walls** are placed objects `9..=12`. Their bind prologues arm
  `4B 01 ..` and then clear `+0x10` bit 12 again (`32 0C`, `2C 0C`, `2B 0A`, `2C 0D`),
  so after the bind the walls stand. While flag `0x4C0` is set and `0x4C1` clear, the
  entry script `P1[0]` raises the bit again on each wall from the system context
  (`B1 <id> 0C` with `AC` / `AB` beside it). The held envelope then starts the lane at
  `0x1000`, and the walls lie collapsed. The draw applies the morph only under that bit
  (`FUN_8001ADA4` tests `+0x10 & 0x1000` before `jal 0x8001C604` at `0x8001B43C`).
  `jouind_field_card_boot` has all four at `0x08009881`. The engine applies the system
  context's `B1` / `B2` to a placed object's context as it does to a placement's
  (`World::step_field_cross_context_cflag`).

#### A record that drives its own object's morph

`vell`'s Bridge Grass is a placed object bound to `P0[1]`. Its bind-time prologue arms a
swaying pulse (`+0x62 = 0x5000`: recycle `0x1000` plus reset-on-complete `0x4000`). When
the player examines it and answers Yes to "Do you wish to use the Fertilizer?", the
record arms the lanes again (`4B 07 00 ..`), raises the morph bit on its own actor
(`B1 01 0C`), clears the recycle and hold bits (`AC 01 0C`, `AC 01 0A`), starts the
envelope at its peak (`AB 01 0D`) and waits on ADVANCE (`AC 01 0B` / `AD 01 0B`). With
recycle clear, the envelope sets `0x800` when lane 0 reaches zero (`0x80020A78`), about
160 frames later. The grass is then fully grown across the river.

In retail the script and the envelope `FUN_80020740` work on the same words of one
actor. The port splits them: the object's clip-control word is on its prop, its envelope
is on its object-bind channel, and a prop record runs on a context of its own. The prop
runner therefore loads the envelope bits (`+0x62 & 0xFC00`) and the morph bit
(`+0x10 & 0x1000`) from the object's channel before each slice and stores them back
after it (`World::load_object_morph_words` / `store_object_morph_words`). The disc-gated
test `engine-session/tests/vell_bridge_grass_disc.rs` covers this scene.

The grass uses two models. The bind prologue swaps the object to the sprout
(`4C 50 29 00`, model `41`) before it arms the sway (`4B 04 07 ..`, lanes `7..=10`). The
Yes branch swaps it to the bridge (`4C 50 28 00`, model `40`, its `.MAP` slot) and arms
the growth lanes `0..=6`. The envelope starts them at full weight and lowers them one by
one, so the bridge grows out of its folded pose and is at rest when the last lane
reaches `0`. `vell_dead_genesis_tree`, a retail state walked on from this scene, has the
object at `+0x64 = 45` (model `40` over the bank base `5`), seven lanes at `0` and
`+0x62 = 0x4815`.

Both ops write the executing actor, which in retail is the object. The prop runner
therefore marks the object as executing for its record's own `4C 50` and `4B`, as the
bind channel does. The lanes then apply to the model the object draws now
(`World::object_morph_draw_slots`), because `FUN_8001ADA4` substitutes into the drawn
actor's own TMD (`0x8001B424..0x8001B43C`), not into its `.MAP` slot. On the record's
own context neither op would reach the object, and the sprout would stay where the
bridge should have grown. The disc-gated test `web-play/tests/vell_bridge_grass_page.rs`
checks the page's draw.

A talk can drive another actor's morph in the same way, with a target byte. `ropeway`'s
ruins report (`P1[45]`, the book in Octam's shrine) moves the player to the spot of the
vision and pages four lines, each after a morph of placement `42` (channel `0x40`):

1. `CB 40 05 01 ..` arms five lanes and `B1 40 0C` raises the morph bit.
2. `AC 40 0C` / `AB 40 0A` / `AC 40 0D` clear recycle and raise HOLD.
3. `AC 40 0B` / `AD 40 0B` waits for ADVANCE, which `FUN_80020740` raises when the last
   lane peaks under HOLD (`0x80020948..0x80020960`).

The same raise runs ahead of the lane loop on every tick, with no lane-count test. A
finishing envelope whose lane 0 reads `0` raises ADVANCE, so one armed with no lanes
raises it on its first tick (`0x8002081C..0x80020874`). Then the record moves the player
back to the bookcase (`A3 F8 A2 DD`) and returns the camera. `jagaroom` `P1[8]` (placed
object `0x12`) and `station` `P1[8]` (object `0x06`) do the same with a placed object.

The talk runner steps these ops on the target's own channel context
(`World::talk_morph_word_channel`), as the dispatcher prologue puts the resolved actor
into `s5`. On the talk's stand-in context no lanes would be armed, the wait would run
into the runner's limit on repeated steps, and the player would be left at the spot of
the vision. The disc-gated test `engine-session/tests/ropeway_ruins_report_disc.rs`
checks the walk back, and `talk_spin_net_census_disc.rs` runs every talk with a `2D`
wait and lists any that reach that limit.

#### Two objects on one mesh

In retail `jou`'s flesh moves through its placed objects, not its ambient tree. Nine
`.MAP` objects bind partition-0 records whose prologues arm op `0x4B` lanes over the
scene's VDF pack:

- Records `0` and `11` both draw env-pack slot `1`, the mound beside the save statue, on
  sub-entry `0` (up `204`, down `204` and `136`).
- Records `1` and `2` draw slots `4` and `5` on sub-entries `1..=5` and `6..=10`
  (`+0x62 = 0x5000`, recycle plus reset-on-complete).
- Records `3..=6` share slot `8` on `11..=13`.
- Record `9` draws slot `14` on `14`, `15`.

The draw walk `FUN_8001ADA4` copies each actor's `+0x10` into scratchpad `0x1F8002C0`
(`0x8001ADF4..0x8001ADFC`) and, per TMD group, calls `FUN_8001C604(actor, group)` when
that copy has `0x1000` set (`0x8001B434..0x8001B448`). `FUN_8001C604` copies the group's
rest vertices into scratch below the asset buffer top (`0x8001C680..0x8001C6A0`) and
points the group at the copy (`0x8001C6C0`). It then blends the actor's own lanes into
the copy: the `+0x6C` count, each `+0xB0` sub-entry through the pointer table
`0x80083E58` and its `+0xA0` weight (`0x8001C6C4..0x8001C734`, `FUN_8005B038`). Each
actor therefore draws with its own lanes. When all its weights are `0`, it draws the
rest pose.

In the port, the draws of one pack slot share one mesh. It has the lanes of the first
armed object in record order (`World::object_morph_lanes_for`), even when all its
weights are `0`; the slot then draws the rest pose. A placed object whose own lanes
differ from that owner's draws a mesh of its own (`World::object_morph_splits`,
`object_own_morph_lanes`). Objects with equal lanes (`town01`'s tide, `jou`'s four
slot-`8` mounds) keep the shared mesh. Both hosts build one mesh per distinct
`(mesh, lane set)`. The native window keys its uploads by a hash of the lane set. The
play page asks `field_object_morph_draws` which placements changed and rebuilds their
positions through the memoised hybrid build.

Choosing the first owner with a non-zero weight would be wrong. On the one frame when
record `0` reaches zero, the slot would draw record `11`'s envelope. The mound would
jump every `41` vsyncs, by an amount that rises and falls as the two envelopes drift
against each other (about `205` vsyncs), and record `11`'s own draw would follow record
`0`'s rhythm. A PCSX-Redux film of `jou_field_card_walk` moves smoothly through every
low point.

`FUN_80020740` steps each lane by its rate times the frame step `DAT_1F800393`, read at
`0x800208D4` / `0x80020A0C`, once a game frame from the actor tick `FUN_800204F8`
(`0x8002051C`). The port steps the placed objects' envelopes on the same game frames at
the same scale (`World::tick_npc_morphs_scaled`).

The walk film reads each object's `+0x62`, `+0x7C` and `+0xA0..` on the retail side
(`walk_film_actors.csv`) and writes them on the engine side (`RetailObs::morphs_ram`).
Over 400 vsyncs of `jou_field_card_walk` at frame step `3`, every jou object's lane-`0`
weight equals retail's on 399 vsyncs. The weights reach zero every `39` vsyncs for
record `0`, `51` for record `11` and `18` for record `1`. With one step a vsync at rate
times one, the same film matches on 26 to 271 vsyncs, with the zeros every `41`, `52`
and `26`.

A disc sweep of every field scene (`shared_morph_slot_census_disc.rs`) finds slots with
more than one armed owner in `jou`, the `jouin*` interiors, `noaru`, `jagaroom`,
`concnow`, `deroa`, `balden`, and the `town01` family's shoreline slot `82`. Owners have
lanes different from the shared ones in `jou`, `jouinb`, `jouinc`, `noaru`, `jagaroom`,
`concnow` and `deroa`.

#### town0e's installer is a placed actor, not an effect actor

town0e uses the same install op as every other scene, `0x34` sub-3 with arg 0 (stager
record 1), but the op is not on a dedicated effect-actor script. It is the **second
instruction of partition-1 placement 29**, a full placed actor with its own dialogue:
`25` (nop), `34 30 00` (install), then a `SysFlag.Test 0x1A`. The test either hides the
actor at the off-map `(0x7F, 0x7F)` tile in a self-loop, or places it on a real tile and
runs its script.

Both parts of the [entry-slice rule](#which-installs-fire-at-scene-entry) apply. The
record opens with `25`, so the pre-run runs. The install comes before the
`SysFlag.Test`, so it is in the unconditional prefix and runs for either value of the
flag. A census that looks for the *shape* of an effect script (a record of only nops,
flag writes, the install and a self-loop) misses this one and reports town0e as having
no ambient install.

The disassembly also shows when during the scene load the install runs. MAIN INIT
`FUN_801D6704` calls the MAN loader `FUN_8003AEB0` with `a0 = (s4 & 4) != 0`
(`0x801D6D98..0x801D6DA8`). `s4` ORs together the dispatch returns of the bundle walk
and the streamed walk, and the MAN arm of `FUN_8001F05C` contributes the `4`
(`ori s4,s4,4` at `0x8001F304`). The loader runs its spawn-and-pre-run loop over
placements `1..count-1` only when that flag is set (`sll v0,s5,0x10; beq` at
`0x8003B89C`, loop `0x8003B8BC..0x8003B8EC`). town0e's bundle contains its MAN, so the
install runs inside that loop. No live capture of this scene has shown it.

The tree it installs is small and consists of the VDF morphs. Record 1 spawns two
render-mode nodes, three copies of the mesh record that binds env-pack slot 112 and one
that binds slot 113. The slot-113 part's op-`0x0A` arms lanes 10 / 11 under the `0x1000`
recycle envelope.

#### Scene-entry VDF pulse (enhancement)

This is an engine enhancement, not retail behaviour. Some scenes (jou) have a filled
pack, but their stager table never arms morph lanes at any point of the story. For those
the port can install an envelope over the pack at entry. It has one lane per sub-entry,
and the lanes rise and fall one after another without end. Each sub-entry applies to the
pack meshes that its records fit exactly (`dst + count == n_vert`). The delta arithmetic
is retail's; the choice to run it is the engine's own. With it, jou's fused-Juggernaut
ground moves at plain entry and not only in its cutscenes. jou's placed objects already
morph most of those meshes in retail
([two objects on one mesh](#two-objects-on-one-mesh)), and the pulse leaves every slot
they use alone.

The pulse is **opt-in per scene** (the jou family and Rim Elm's shoreline slots). Most
filled packs contain morphs for particular scenes, which retail starts from a cutscene,
a placed object's op `0x4B`, or an op-`0x4C 0xD8` morph-weight actor spawned at rest,
and which are otherwise still. Pulsing them all would move `chitei2`'s rail and the
walls of `balden` / `balden2`. Scenes that arm lanes in retail, and slots used by an
op-`0x4B` object, are left alone.

### map01's mist bank is ambient sprite-arm sheets

The white bank north of Rim Elm on `map01` comes from the ambient tree, not from the fog
pool or the ground's depth cue. It is drawn by draw-kind-4 sprite-arm nodes
(`+0x56 == 4`, `+0x9E & 0x4000`, keyframe mode `+0x5A == 6`), eight sheets per node at
`x = 9152` along the ridge, with texpage `0x06`, ABR 1 (additive) and CLUT `0x774A`. A
captured state near the keikoku chest has nine such nodes with `+0x74 = 0xC9000000`
(black far colour, ABE + ABR 1) and `+0x78` levels between `0` and `0x1080`; the move VM
fades each node in and out. Its ordering table has the matching additive `POLY_FT4`s at
packet colours up to `0x7F7F7F`. Eight additive sheets of that texture add up to white
where they overlap, so a player who walks up to the bank sees a white screen in retail
too.

### Sol Tower's mist sheets face the screen

The haze across `kor`'s stairwell uses the same draw-kind-4 sprite arm, on nodes that
turn with the camera. Each node is a still `512 x 96` sheet (`+0xB4` / `+0xB6`, plane
bits `+0x9E & 3 == 0`, speed `+0x98` zero, render mode `+0x5A == 2`) with
`+0x52 = 0x180`, colour word `0xC9000000` and a level `+0x78` that the move VM fades.
Its packets are `POLY_GT4`s (command `0x3E`) on the fog pool's wisp cells: texture page
`0x27`, CLUT `0x7640`, `v 88..111`.

The `0x180` word sends the node through `FUN_8001CF50`'s skip arm (`0x8001B398`). Bit
`0x80` skips `RotMatrixX` of the camera pitch (`0x8001CF88`), bit `0x100` skips
`RotMatrixY` of the yaw (`0x8001CFAC`), and with `0x200` clear only `RotMatrixZ` of the
roll runs (`0x8001CFDC..0x8001CFE4`). The node matrix is then scaled by `0x6000`
(`0x8001CFFC..0x8001D008`). Under a camera with no roll, the sheet is a screen-aligned
rectangle at any pitch and yaw. Its translation is still the full camera's: the head
`MVMVA` of the walk (`0x8001AE20`) writes `+0x2C`, and `0x8001B3A8..0x8001B3C8` loads it
as `TR`.

The port places these corners on the integer chain (`ActorGtePlace::node`, onto the
pixels retail's `RTPS` writes). On the `kor_field_route_walk` state,
`FieldGteView::from_globals` over the RAM's camera words (angles `240, 1702, 0`, eye
`0, 681, 4768`, focus words `-1638, 0, -3748`) gives the state's `0x1F8003C8` matrix and
every sheet's `+0x2C` bit for bit (grade: capture and disassembly).

On that still, with its follow-ease and heading values corrected, most of the remaining
difference is in the nearer group's sheets. These pixels are one 5-bit step above or
below retail's in equal numbers, in vertical streaks. One texel-column boundary crossing
to the next pixel gives this pattern:

- Moving the group one world unit along X takes the lower sheet's pixels from 1002 to 3,
  and the upper sheet's from 173 to 293.
- One unit along Z takes the upper sheet's from 173 to 0, and the lower sheet's to 2239.
- Levels from 1632 to 1696 on one group, and from 751 to 767 on the other, leave the
  frame unchanged.

A corner is therefore one pixel from retail's, and the raster and the colour arithmetic
are not the cause. The arithmetic is exact on the words in RAM, so the error comes from
the words the still is compared with. Those belong to the displayed pass and are rewound
from the ones in RAM, and the corrected follow-ease value was found by a sweep.

### A spawned sheet drifts along its spawner's yaw

`garmel`'s cave mist uses the same kind of sheet in a different tree. Stager record `14`
moves itself to `(3008, y, 8128)` with a random `y` and a random yaw (`2F 05` writes
`rand` into the `07` and `06` operands that follow it) and spawns record `15`, a sheet
that sets only a `+0x98` speed. Forty of them drift out from the one spawn point in
every direction, because the stager sets a child's **motion heading** `+0x96` from the
yaw it inherits. `FUN_80021B04` copies its second argument (`actor+0x24`) into the
child's `+0x24 / +0x26 / +0x28` (`0x80021D8C..0x80021DB8`). For every render mode but
`0x4000` / `0x4001` it also stores that yaw `& 0xFFF` at `+0x96`
(`0x80021D54..0x80021D7C`, `a3 = actor + 0x80`). The motion block then applies the speed
along that heading.

In the port, the ambient pool's child spawn passes on the spawner's rotation
(`World::push_ambient_part`). In a retail frame the positions of the sheets depend on
the `rand()` stream, which no seed replays. A frame comparison of the mist therefore
scores where the sheets are, not whether the mist is there.

## Mechanism 4 - the ambient particle emitter

The fourth mechanism uses neither a bundle slot nor a move-VM record. `FUN_801D6058` is
the `+0x08` handler of the `0x18`-byte plain template at `0x801F271C` in the field
overlay's own template table. Field MAIN INIT `FUN_801D6704` spawns exactly one per
field entry: `jal 0x80024c88` at `0x801D6FD8`, then `+0x1A = 1` to select its **scene**
arm. The spawn is behind a `bnez` on the field-entry mode word `_DAT_8007B8B8`, so a
warp entry (a return from battle, a minigame or an FMV) skips it.

```mermaid
flowchart LR
    gate{"_DAT_8007B854<br/>(op 4C 30 / 4C 31)"} -->|set| emit["Emitter FUN_801D6058<br/>24 draws per pass,<br/>1 in 16 bursts"]
    emit -->|"tile in visible window"| spawn["Spawner FUN_801D629C<br/>walk box, region enable,<br/>cap, free slot"]
    spawn --> pool["Fog pool _DAT_8007B7E0<br/>80 records"]
    gate -->|"set and mode 3"| walk["Render pass 0x80026EBC<br/>walk FUN_8003F348"]
    pool --> walk
    walk --> upd["Update FUN_8003F3FC<br/>age, fade, colour"]
    upd --> half["Two half-sheets FUN_8003F86C<br/>additive POLY_FT4 billboards"]
```

The handler runs once per pass of the actor sweep, so the scene arm draws once per game
tick and not once per vsync. A `vell` retail breakpoint on the wrapper counts `72` draws
at `801D61CC`, `801D61E8` and `801D6200` per two-vsync pass. The port steps the emitter
on the game tick alone; the frame-scaled timers beside it keep the frame step.

The emitter stops when the field's game mode ends. The battle intro's init
`FUN_801CE8CC` calls the mode initialiser `FUN_8001DCF8`, whose `FUN_8001E1B4` rebuilds
every actor list (`0x8001E324..0x8001E364`, skipped only for a mode `2` re-entry). No
emitter pass and no emitter draw therefore happens during the transition. The port stops
the emitter for the session's `Transition` phase.

The scene arm takes twenty-four independent draws per pass. Each has a one in sixteen
chance of a burst of `(rand & 3) + 1` particles at one point. The point is sampled
inside the camera's visible-tile span `DAT_1F8003E8..EB`, centred on
`-(_DAT_80089118 >> 7)` / `-(_DAT_80089120 >> 7)` (`0x801D6194..0x801D61B0`). That pair
is the camera translation, the negated focus. Under the follow camera it is the player.
Under a scripted shot it is the shot's focus, and a door cut can put that tiles away
from the player (`taiku2_field_door_hop`: focus `(6802, 2514)`, player `(6976, 2112)`).
The port reads the pair from the cull view (`FieldCullView::focus_stored`). Centred on
the player, the bursts would be on other tiles from the cut on, and the spawner would
accept sheets that retail's rejects.

The master gate `_DAT_8007B854` decides whether any of this happens; the handler's first
instruction reads it (`0x801D605C`). A **script** sets the gate; it is not per-scene
data. Field-VM op `0x4C`, outer nibble `3`, sub-`0` sets it (`0x801E0F38`) and sub-`1`
clears it (`0x801E0F44`), through the 16-entry jump table at `0x801CEEB8`. Its only
other reader is the field render pass at `0x80026EBC`. When the game mode is `3` and the
gate is set, that pass copies the four 16-byte UV rows at `0x8007322C` into scratchpad
`0x1F8002D0` and then draws the pool (below).

The emitter already runs on the pass when a script sets the gate. The MAN installer
`FUN_8003AEB0` clears the word on every entry (`sw zero,-0x47ac` at `0x8003B690`), the
scene's script sets it on its first pass, and the emitter's handler comes after the
scripts in the list walk. The first pass after an arrival therefore already draws:
`doman_arrival_from_korb2` reaches mode `3` on vsync `298` and draws the emitter's `72`
and two bursts there. The port also runs its element pass after the system script's slice
(`World::step_owed_element_pass`).

The same order holds for a record that the load itself spawned (an op `0x44` in the scene
script's install slice). The load links it before the field init spawns the emitter, so it
runs first, and a camera cut it makes is in the globals that the emitter reads on that
pass. `station3`'s arrival record cuts at vsync `2153` of its film, and retail's three
puffs of that pass are around the new focus. A record that a script or a tile spawns after
the load runs behind the emitter. The port runs the emitter ahead of the records only when
such a later one is live (`World::records_behind_emitter_live`; grade: capture).

Nodes linked later run behind the emitter. The opener of a Door of Wind or a Door of
Light (`FUN_801D4A60`, spawned by `FUN_801D5A24`) and the pause session that starts it
are at the tail of the same list, so the opener's sparks take the `rand()` words that
the emitter leaves (`World::step_owed_program_pass`). A recording of every `rand()` caller
over `map03` has the emitter's draws first on each pass (grade: capture).

On that pass the pool's live count is still the previous scene's. Only the render walk
writes the word `_DAT_8007BCA8`; neither the init nor the installer stores it. The
spawner on the arrival pass therefore compares the count that the previous scene left.
`doman`'s first pass has `map03`'s `30` against its own cap of `24`, calls the spawner
for six points and spawns none, and the walk after that pass zeroes the word. The port
keeps the count across its scene-entry reset in the same way.

The emitter only chooses tiles and draws nothing. Each burst point goes to
`FUN_801D629C(tile_x, tile_z)` (the `a2` / `a3` velocity it also loads are never read).
The rest of the work is done by the **fog pool**. Fog is retail's own name for the
system: the emitter can print the debug trace `fog_set %d %d`, whose two numbers are the
pool's live count and its cap.

The emitter and the spawner draw BIOS `rand()` (`FUN_80056798` is the `A(2Fh)` thunk),
which returns the **high** half of its LCG state, `(seed >> 16) & 0x7FFF`. Both test low
bits of the result (`rand & 0xF` for the burst test, `& 7`, `& 0x7F`). A port must not
use the raw 32-bit LCG state instead. Its low nibble cycles with period 16, so the burst
test would fail on almost every frame and pass on all 24 draws of one frame.

### The fog pool: spawner, records, render pass

Three routines, one pool at `_DAT_8007B7E0` (see
[`fog_particles`](../../crates/engine-field/src/fog_particles.rs) for the
byte layout):

| Routine | Image | Role |
|---|---|---|
| `FUN_801D629C` | field overlay (0897, file `0x7A84`) | **Spawner.** Rejects a tile outside the walk-region box `0x1F800384..87`; finds the first MAN section-4 region whose open box holds the tile and stops if it is disabled; requires `_DAT_8007BCA8 < _DAT_8007BCB0` (live count under the cap); on the overworld drops a tile whose camera-space depth passes `0x4000` (see below); pops a slot off the pool's free stack (`FUN_8001FA34`); fills the record - drift from the region's angle base + random spread through the sin/cos LUTs times its speed, height `-(rand & 0x7F)`, grey `rand & 0x7F`, age rate `(rand & 7) + 8`. |
| `FUN_8003F348` | SCUS | **Walk.** Called only from the render pass's gated site (`0x80026F24`); pushes the matrix stack, folds `RotMatrixX(0x400)` into the camera rotation, then runs the update on every one of the 80 records whose alive byte is set. |
| `FUN_8003F3FC` | SCUS | **Per-particle update + draw.** Kills a record outside the walk box; brightness ramps `0..0xFF` over age `0..0x400`, holds to `0xC00`, then fades and kills; colour is `grey * tint * brightness >> 15` per channel with the tint the op `0x4C 0x12` global multiply (`_DAT_8007BCB8..BA`, `0x80` neutral); drift and age advance by `DAT_1F800393`; the player's `+-0x180 / +-0x80 / +-0x80` box ages it again, three times more with a d-pad bit held; then two halves through `FUN_8003F86C`, and a record whose two halves both cull is freed (`FUN_8001FA68`). |
| `FUN_8003F86C` | SCUS | **Half-sheet emitter.** One `POLY_FT4` (tag `0x09` words, command `0x2E`: textured, semi-transparent, texture-blended), a **view-space billboard** at the particle's depth - see [the sheet is a billboard](#the-sheet-is-a-view-space-billboard); culled when both corners are off the `[-8, 0x148)` columns, both above row `0`, or both below row `0x190`; kept but not drawn between rows `0xF0` and `0x190`; NCLIP-culled at a signed area past `0x1F40` quarter-pixels; linked at OT bucket `SZ >> 5`. On the overworld it also drops a half nearer than `SZ 0x310`, links at `(SZ - 0x10) >> 5` and adds the curvature table's `SY` term. |

The walk runs once per game frame, and the update ages each record by
`rate * [0x1F800393]`, the frame step the pacer `FUN_80016B6C` measured in VSyncs
(grade: disassembly; the chain is in
[`renderer.md`](renderer/vram-passes.md#field-fog-sheets-fun_8003f348)). The walk draws
nothing from `rand()`; only the spawner does.

The port walks the pool on the game pass alone. The pass passes its frame step to the
walk as `dt`, and a vsync between passes walks nothing. A PCSX-Redux film of the pool on
`deroa_field_door_hop` supports this (grade: capture): every age steps `rate * 2` on the
pass vsync and stays the same on the next, and a record aged past the fade-out on one
pass is freed on the following pass. A walk on every vsync with `dt = 1` would free a
record left alive at `0xC00+` one vsync after the pass. The next pass's spawner would
then find a free slot that retail's did not have and spawn early.

```text
fog particle lifetime (brightness vs age)
0xFF |      ______________________
     |     /                      \
     |    /                        \
   0 |___/                          \___ killed
     0       0x400            0xC00      age
```

**Regions.** The region table is MAN section 4 (`DAT_80073ED8`, count
`DAT_80073EDC`), `0xB`-byte records:

| Byte | Field |
|---|---|
| `+0` | enable |
| `+1..+4` | `x0, z0, x1, z1` tile box |
| `+5` | angle base |
| `+6` | angle spread |
| `+7` | speed |
| `+8` | unread |
| `+9..+10` | story flag index (`u16`; set means off) |

Setting the gate does not by itself put fog on screen. The region a tile falls in must
also be **enabled**, and scripts change that byte. Op `4C C1` rewrites every region's
`+0` from the inverse of its story flag
([menu-ctrl](script-vm-menuctrl.md#0x4c-nibble-0xc00xcf---small-per-actor--per-scene-writes)),
and most scene entry scripts run it. Retail's `retock` inn states have the gate set, all
three regions off under flag `0x51C` and an empty pool. `rikuroa` and `garmel` turn
their regions off with `0x007`. If the port used the MAN's raw enable bytes alone, it
would draw a full fog field over the inn.

The region flags `0x51A..0x521` record that an area's **Mist** has been cleared. Each is
set by the scripted event that clears the area, a kingdom overworld `P2` record that
then changes scene into the cleared one: `map03` `P2[12]` sets `0x51F` and enters
`bubu1`. Frozen `bubu2` and thawed `bubu1` both key every Mist region on `0x51F`.
`map03`'s door `P2[2]` picks `bubu1` only while `0x378` is set, and every retail card
save with that flag also has `0x51F` set (Nilboa's pair `nilboa` / `nilboa2` works the
same way). Retail therefore never draws the pool in `bubu1`, and a test that enters it
without that story state must set both flags.

Flag `0x007` is different. It is the one-time flag that the town cupboards share
(`town01` `P0[14]` and its siblings), so it depends on what the player opened and not on
the story. A scene that keys a region on it shows the Mist until any of those cupboards
is opened.

**Cap.** The MAN installer `FUN_8003AEB0` stores `MAN[1] & 1` into `_DAT_8007B6A8`
(`0x8003AF54`, the per-scene save-allow / overworld flag). At `0x8003B6BC..0x8003B6E8`
it then writes `0x48` into `_DAT_8007BCB0` when `MAN[1] & 4` or that flag is set, `0x18`
otherwise. Every kingdom overworld therefore has a cap of `0x48`, and a field scene gets
it only through header bit 2. Of the 101 scene MANs on the disc, four have the higher
cap: `map01`, `map02` and `map03` (bit 0) and `opurud` (bit 2).

**Live count.** The walk zeroes the live-count word before it counts
(`sw zero,0x990(gp)` at `0x8003F398`) and adds as it goes (`sw v0,0x990(gp)` at
`0x8003F3C8`), so a read during the walk sees a partial count. The spawner compares the
word as the last walk left it, so the spawns of one frame can exceed the cap.

<a id="a-raised-gate-can-hold-an-empty-pool"></a>

**The pool can be empty while the gate is set.** The emitter samples the whole
visible-tile window, but the update frees a record whose two halves both cull
(`0x8003F7E0..0x8003F804`), so a sheet that projects off the screen lives for one walk.
A scripted shot that frames a small part of the window therefore keeps few sheets,
however fast the emitter spawns. `urudre2`'s dark-floor shot (camera `H = 240`, pitch
`470`) is an example. In its state the gate is set, the scene's one region is enabled,
the live word is `0` and no record is alive, with 33 slots written earlier in the scene.
A PCSX-Redux probe from that state counts 67 slot pops and 67 frees over the next 29
walks. Those walks submit 172 halves to `FUN_8003F86C`: 78 are culled left of the screen
(`0x8003F930`), 54 right of it (`0x8003F950`), 21 above or below, and 19 are drawn
(capture).

**Sheet size and art.** The half-width is `(0x180 + (age >> 4)) >> 1`. Retail also adds
a byte from `FUN_8003F838`, but this random term is always zero. The code first seeds
that PRNG's state with the record's age rate, and the step
`v = state * 12 + 2; state = (v << 16) + (v >> 16)` leaves a zero low byte for every
rate the spawner can write. The art is two cloud wisps in the effect-texture pool:
texture page `0x0027` (VRAM `(448, 0)`, 4bpp, ABR `1` additive) through CLUT `0x7640`
(`(0, 473)`). The left half samples row 1 of the copied UV rows (`v 0x58..0x6F`), the
right half row 0 (`v 0x40..0x57`), each `u 0..0x3F`. Rows 2 and 3 are copied but never
read.

The sheets do not survive a battle. The field init allocates the pool again on every
entry, including the return from a battle. All of `FUN_801D6704`'s arms join at
`0x801D7324`, which allocates `0x824` bytes, seeds the free stack (`FUN_8001FA00` at
`0x801D7384`) and clears each record's alive byte (`0x801D73AC..0x801D73D4`). The field
therefore comes back with no fog, and the spawner fills it from the first pass
(disassembly). Only the records are lost: the field reset owns the gate, the regions and
the cap, and the render walk owns the live word `_DAT_8007BCA8`.

The port clears the records on the scene host's battle return
(`World::reset_fog_for_battle_return`). On the battle-end films the
`ropeway_noa_javelin_kill` field state reads `.998` and Gimard's (`gimard_solo`) `.922`.
Where each new sheet appears depends on the spawner's `rand()` draw, which those films
do not share with retail.

### Where the fog texels come from

The page halfword is the upper half of word 1 of a copied UV row (`0x0027403F` at
`0x80073230`, row 0 of the `0x8007322C` table; row 1's `0x0027583F` at `0x80073240`
names the same page). It is a GP0 texpage: bits `0..3` give X `7 * 64 = 448`, bit 4, the
Y-base bit, is clear, and bits `5..6` are ABR `1`. The sheets therefore sample
`(448, 0)`, not `(448, 256)`. The cells they read are rows `0x40..0x6F` of the
`(448, 0)` 64x256 page of the PROT 0874 section-2 effect-texture pool, whose CLUT strip
goes to row 473. Retail keeps that pool in VRAM in the field and on the world map: the
fog cells and the row-473 CLUT are byte-identical across captured states in `retona`,
`town01`, `chitei2`, `dolk`, `map01`, `son`, `vozz`, `map03` and `vell`.

The pool is in VRAM **before** the scene loads, so a scene TIM that covers a pool rect
overwrites it. `dolk`'s TIMs reach into the `(448, 0)` page, and its capture has the
scene's texels on all 1010 halfwords where the two differ. A disc-wide census of every
CDNAME scene finds that overlap in `dolk` and `dolk2` (the `(448, 0)` page), `bubu2`
(the CLUT rows), the `ed*` ending scenes (mostly the `(320, 256)` page) and the
non-field `other4..6` / `befect_data` blocks. Every other scene's TIMs miss the pool
entirely.

The scene upload replaces every word it **wrote**, not only its non-zero words. Retail's
`LoadImage` replaces the whole rect, so a scene TIM's transparent background (index-0
texels, a written `0x0000` word) hides the pool as completely as its visible texels do.
The ending scenes show it: their credit caption TIMs (`edteien`'s `(320, 416)` 40x32
card among them) cover part of the pool's `(320, 256..)` kanji sheet. Without the pool
in VRAM, the fog quads sample zero words, and a textured fragment on a zero word is
transparent. The quads are then emitted, but nothing appears in the frame.

### Pool density against retail

A per-vsync poll of the pool in `vell` (1800 vsyncs standing at the `map01` entrance,
gate set, cap `0x18`) reads 21 to 38 alive records, mean 25.9. The frame step
`DAT_1F800393` is `2` on every sample, so `vell` runs at 30 frames a second. Every
PCSX-Redux `map01` / `map03` library state has the overworld cap `0x48`.

### The pool on the kingdom overworld

The overworld is a game-mode-3 field-run scene, so the render pass's test at
`0x80026EA4..0x80026EC4` (`_DAT_8007B83C == 3` and `_DAT_8007B854 != 0`) passes there as
in a field, and retail draws the fog over the continent. In a captured `map01` state
near the keikoku chest the gate is set and all `0x48` records of the higher cap are
alive. Every one is at a height in `-0x28 - 0x7F ..= -0x28`, which shows that the
spawner's overworld arm wrote them.

That arm tests scratchpad `_DAT_1F800394` bit 0, the overworld flag. The flag is set on
every non-battle kingdom-overworld state in the mednafen library and clear on every
other, including battles fought on an overworld. It changes three things:

- **Depth test before the pop.** After the height draw, `FUN_801D629C` builds an
  `SVECTOR` of `(tile_x << 7, y, tile_z << 7)` on its stack and transforms it with
  `FUN_8003D344` (`0x801D6460`), one `MVMVA` of `V0` by the rotation matrix plus the
  translation. The routine loads no matrix of its own, so it uses the current camera: on
  all 307 spawns of a `map01` run the GTE's rotation and translation equal the frame's
  view matrix at `0x1F8003C8`. A result depth past `0x4000` (`slti v0,v0,0x4001` at
  `0x801D6470`) ends the spawn before the slot pop, after two draws.
- **A further lift.** After the record is filled, `0x801D651C..0x801D653C`
  subtract `0x28` from its height.
- **The emitter's dense profile.** `FUN_801D6058` switches its burst span
  bias and offset from `(2, 1)` to `(6, 0x0E)` on the same bit.

The fog appears *ahead* of the player because of the emitter's span. The burst arm
samples its tiles across the visible-tile window `0x1F8003E8..EB`, read again every
frame (`lb` of `0xD4..0xD7(s0)` with `s0 = 0x1F800314`, `0x801D6158..0x801D6168`).
`map01`'s entry script (`P1[0]`) sets that window to `(-18, -12, 18, 32)`
(`46 24 EE F4 12 20`) two ops before it sets the gate (`4C 30`, unconditional). The
field default `(-8, -6, 6, 10)` with the dense profile would place every burst behind
the player, while the overworld window reaches 32 tiles ahead. In the keikoku-chest
capture the pool spans 1075 units behind to 1337 ahead of the player.

Retail links the sheets into the same ordering table as the meshes, so each half-sheet
is depth-ordered against the scene. In the field the key is the particle's own `SZ` (the
sheet links at `SZ >> 5`): a particle whose fixed height puts it inside a raised ledge
is covered by the ledge. On the overworld the key is the sheet's ordering-table bucket;
see [closing the draw order](#closing-the-draw-order-flat-per-primitive-terrain-depth).

**Camera vertical offset.** The render step subtracts the camera vertical offset
`_DAT_8007BCAC` from every particle height. In the keikoku-chest capture it reads 252.
The word eases toward `scene_ctrl[+0x4A] - player[+0x16]`; the control word reads `60`
and the player is on the `-192` floor.

The `60` comes from `map01`'s own entry script. `P1[0]`'s per-frame loop
(`+0x142..+0x1BD`) opens on `CD F8 00 00 7E 7E`, a whole-map box test on the player. The
first pass after an entry runs `2E 18`, `4C 49 3C 00 00 00`, `2F 18` at `+0x1B0`; it is
recognised by system flag `0x528`, which the prologue clears and that pass sets. The
prologue's `2E 19` at `+0x2E` has already raised `_DAT_1F800394` bit 25, and op `0x4C`
sub-9 tests that bit before bit 24 (`0x801E1488`). The op therefore takes the delta arm:
`sh s0,0x4a(v1)` at `0x801E14BC` stores `60`, and `0x801E14D4` stores
`60 - player[+0x16]` straight into `_DAT_8007BCAC`.

The scene reset `FUN_8003A024` zeroes the word at `0x8003A0D4`. The only later store is
`0x801E14BC`, once, two frames into game mode 3, from `P1[0]` `+0x1B2`. The box test
needs the system context's position to follow the player in overworld mode as well as
field mode. Otherwise it fails every frame and the op is never reached.

The ease `FUN_801DA390` has one caller, the head of the entity tick `FUN_801DA51C`
(`jal` at `0x801DA52C`), so it steps once a game pass. The step is one unit while the
player's height and depth do not change, and a sixteenth of the gap (at most twelve)
while they do. Its fast arm fixes the step at twelve while scratchpad bit 17 is set
(`2E 11`: the Sol Tower scenes `kor` / `kor3` / `kor4` / `korb2`, and `jouinc`) and the
held pad word `_DAT_8007B850` has a direction. The `kor3` film reads `148, 136, 124` a
pass down to `0` after the stair warp with Up held. `World::tick_camera_offset_ease`
runs on the actor game tick with the held pad. Stepped once a vsync with the pad word
zero, it would move only one unit a vsync there.

The entity tick's node comes after the player's in the actor walk and before every
record slice. "Do not change" therefore means that the player's `+0x16` / `+0x18`, as
the player's tick left them, still equal `+0x1E` / `+0x20`, the pair at the end of the
previous pass. The ease does not count it as motion when a record walks the player:
`deroa` `P2[9]`'s retail film moves one a pass while a record walks the player 8 a pass
along Z, and follows the floor's 24-a-pass fall on the passes where it applies.

The port runs the ease after the player's tick, in the field and on the overworld alike,
and copies the pair at the end of each pass. Run before the tick, against its own
previous reading, it would ease a frame late and step twelve a pass during the walk. The
fog sheets' height offset would then rise until the spawner kept a sheet that retail
frees, and the `rand()` stream would differ. The offset affects only the fog, so a late
ease shows only in the sheets: a retail `map01` film reads the footing `-48, -49, -51`
and the word `108, 109, 110` on the same passes, and an ease one pass behind puts every
sheet a unit off its height wherever the ground slopes. Grade `capture` + `disassembly`.

A scripted arc (op `0x43`, the helper `FUN_801D5C08`) does count as motion. On each arc
frame the player's floor routine `FUN_801D1BA0` still glides `+0x16` toward the floor
(the locked arm's `sh v0,0x16(s1)` at `0x801D1D68`), and the helper puts the arc's
height back only later in the pass (`0x801D5D18..0x801D5D24`). `deroa` `P2[9]`'s film
reads both stores on every frame of its `C3 F8 0A` arc from vsync `1243`
(`captures/film-retail/_w83-s1c/deroa_p2_9_arc_writes`), and the ease steps `2, 3, 4, 5`
a pass where it would step one for a player at rest. Grade `capture` + `disassembly`.
The port runs the glide and the end-of-pass copy on an arc's pass frames and keeps the
arc's height on the vsync between passes.

Op `4C 51`, which places an actor on a tile, samples the floor before it splits into
player and NPC arms. It skips an actor whose height a script holds with `0x20000000`
(`bne` at `0x801E190C`), so an op `4C 51` directly after a `4C 42` sub-2 write keeps
that height, `-(+0x8E)`. `deroa` `P2[9]` places Vahn at `+0x0D26` on `Y = 180`, and the
ease reads him as at rest on the next pass. Grade `disassembly` + `capture`.

#### The texture blend is 5-bit

A fog half is a texture-blended `POLY_FT4` (command `0x2E`) on an additive page
(`ABR 1`), and every entry of its row-473 CLUT has `STP` set, so every non-zero texel
blends. The GPU multiplies the texel by the packet colour over `128` and writes the
product at the framebuffer's 5-bit depth: `(t5 * c8) >> 7` per channel, saturated at
`31`. The fraction is dropped *before* the additive blend.

This matters because the wisp is mostly faint and the packet colours are dim (median
`39`). In the keikoku-chest VRAM the texels of rows `0x40..0x6F` are at `1..14` of `31`,
most of them `1..4`. A texel of `1..3` adds nothing at that colour, and a whole sheet
gives about half the light of an unquantised multiply (about a third at colour `20`,
three quarters at `90`). With over a hundred overlapping sheets, an unquantised blend
would cover the whole frame with a thin haze. Retail's haze shows only where the
brighter texels and the brighter, older particles overlap, in the band above the ridges.
The rule changes nothing at the neutral `0x80`. The GPU's dither, when on, spreads the
dropped fraction over a 4x4 pattern instead, and the average light is close to the
truncated figure.

#### The sheet is a view-space billboard

`FUN_8003F3FC` transforms the particle through the field view (`0x1F8003C8`) and stores
the result as the translation of the matrix at `0x1F800334`. The walk `FUN_8003F348` has
set that matrix's rotation: the base matrix `_DAT_8007BF10` (`S * I`, `S = 6`) with
`RotMatrixX(0x400)` folded in (`0x8003F374..94`), which is `[[S,0,0],[0,0,-S],[0,S,0]]`
in the capture's scratchpad. `FUN_8003F86C` then `RTPT`s `(dx0, 0, 0x80)` and
`(dx1, 0, 0)` through it (`0x8003F86C..E8`). The two corners are therefore the
particle's view point plus `(dx0 * S, -0x80 * S, 0)` and `(dx1 * S, 0, 0)`. The sheet is
screen-aligned, both corners are at the particle's depth, and it is `H * 0x80 * S / vz`
pixels tall at any camera pitch. The corners are not world-space points `0x80` units
above the particle; that reading would shorten the sheet by the pitch's cosine (about
`0.84` at `map01`'s pitch) and move its bottom edge.

The port runs both steps on the integer GTE camera
(`legaia_render_kernels::gte::FieldGteView`, `fog_particles::fog_half_corners`):
`FUN_8003D344`'s `MVMVA` into the translation, then the two points with the GTE's divide
and saturation. No test rejects a particle at or behind the eye. Its `SZ` saturates to
`0` and the divide to its limit, and the row and column tests decide on the saturated
corners, as in retail. The `NCLIP` runs on `SXY0` / `SXY1` as the `RTPT` left them and
on `SXY2 = (x1, y0)` written back with the curvature term included, so on the overworld
only that third corner is bent. The half-width's PRNG byte (`FUN_8003F838`) is the low
byte of `(rate * 12 + 2) >> 16`, which is zero for every rate the spawner draws.

On the overworld (`_DAT_1F800394 & 1`, `0x8003F958..0x8003F9A0`) the emitter also drops
a half nearer than `SZ 0x310`, links it at `(SZ - 0x10) >> 5`, and adds the entry at
`*_DAT_8007BB04 + (SZ >> 5) * 2 + 2` to both corners' `SY` before the row tests. That
table is the overworld's screen-Y curvature
([`renderer.md`](renderer.md#frame-setup--present), `FUN_800271A8`). Without it the far
sheets at the top of the frame, which form retail's band above the ridges, fail the
"both above row `0`" test and are never drawn. The continent's mesh takes the same table
per vertex; a sheet takes one entry at its particle's depth.

#### Closing the draw order: flat per-primitive terrain depth

Retail compares the fog and the ground once per *primitive*, by ordering-table bucket. A
continent cell in a nearer bucket covers every sheet in a farther bucket wherever the
two overlap. The per-pixel depths do not matter.

**The continent's key.** The walk-view ground does not go through the overworld mesh
leaves. `FUN_801F89B8` (PROT 0901) draws it, called from `0x801F733C` (`jal`) at the end
of the decoration sweep `FUN_801F69D8`, with one `POLY_FT4` per map cell. Each column
step `RTPT`s two new corners and keeps the previous step's two `SZ` values in the
scratchpad. It takes the largest of the four (`0x801F8DC8..0x801F8E04`) and links the
cell at bucket `(max(SZ) >> 5) + 2` of `*0x1F8003F4` plus `0x30` bytes
(`0x801F8E08..0x801F8E20`), which is `(max(SZ) >> 5) + 14`. There is no `>> shift`: the
`0x1F8003A4` shift only forms the routine's unused far-bucket pointer
(`0x801F89E8..0x801F89F8`). The fog links at `(SZ - 0x10) >> 5` of the same base
pointer, so the two keys are on one scale. The `gp - 0x2D1` bit-`0x10` choice between
`max(SZ) >> shift` and `AVSZ` that
[`world-map.md`](world-map/render-paths.md#per-slot-delta-vs-scus-sibling) describes
applies to the mesh leaves (the landmarks), not to the ground.

```text
ordering table (far -> near is high bucket -> low bucket; low buckets draw last)

  bucket k:   [fog half] [fog half] ... [ground cell] [ground cell]
               linked after the ground, so drawn before it:
               a cell covers every sheet in its own bucket
```

**Ties.** In every bucket of a captured table that has both a sheet and a cell, every
sheet precedes every cell in the chain. The fog links after the ground and is therefore
drawn before it, so a cell covers a sheet in its own bucket. In a captured overworld
frame the continent covers about one percent of the fog's light. The haze looks like a
band above the ridges mainly because of the [5-bit blend](#the-texture-blend-is-5-bit).

## Photosensitivity guard

This is an engine enhancement, not retail behaviour. Of all scenes, retail koin3 (the
casino dance venue) flashes the most. Its entry-ambient tree spawns ~24 live parts, 21
of them mode-3 CLUT-cell cyclers over the venue palettes (CLUT rows 504-508). The strobe
row's records set `v_add` to **-256 and 0 on alternate game ticks**, a full bright/black
palette strobe at 15 Hz on retail hardware. The photosensitivity guideline limit is 3
flashes per second.

The `reduce_flashing` option (default **on**) changes only the **written brightness** of
each mode-3 cell (`clut_cell_fx::SoftenedCell`). The move-VM parts always advance as in
retail. Each texel's brightness follows the running mean of what the cycler writes (an
eighth of the way per game tick, by at most 16 of 255). The first write is the cycler's
own, so the state at scene entry is exact, and a constant level is reached exactly. Hue
and saturation are not changed, so the venue's coloured cone sweeps and hue wheels keep
their full motion. The bright/black strobe becomes half-bright with a small shimmer. The
mean is taken of the texel and not of `v_add`, because the kernel clamps `V`: the middle
of a `-256 <-> 0` swing is black for every texel up to mid-grey, and the dance floor,
pillars and beams would never show. When several ticks are processed at once, the step
is proportional. Turning the option off restores retail's exact steps. The scripted
`4C 61` CLUT family does not need this option, because its fades are already gradual and
its one-shots are single events, not oscillators.

## Port notes

- Walker tables: `legaia_scene_formats::clut_walk::{from_scene_bundle, scene_park_strips}`
  feeding `engine-scene::clut_walk_anim`. VDF packs: `legaia_scene_formats::scene_vdf`.
- Ambient tree: `engine-core::world::ambient` (pool capped at the retail 143, op-`0x25`
  record 0 refused). The scene-entry prologue pre-run installs it
  (`World::pre_run_field_channel_prologues` executing each op-`0x34` sub-3, once, at the
  executing context's position). The static census
  `engine-field::man_field_scripts::scene_entry_ambient_installs` names the same
  records; tests and the `.glb` export use it, and it installs nothing. Render tails:
  `engine-field::clut_cell_fx` (mode 3) and `engine-field::vram_scroll` (mode 4). Morph
  kernels: `scene-formats::vdf_morph` (record walk + delta blend),
  `engine-vm::vdf_morph` (actor lanes + envelope) and `engine-core::world::npc_morph`.
  Enhancement pulse: `engine-field::vdf_pulse`.
- Fog: `engine-field::fog_particles::FogPool` (cap from the MAN header), emitter
  `engine-field::ambient_emitter::AmbientEmitter`, overworld flat bucket depth
  `engine-field::overworld_draw_order`, 5-bit blend
  `render-kernels::screen_prim::psx_texture_blend`. World draws replace BIOS `rand()`
  through `engine-system::rand::bios_rand_shape`. The effect-texture pool is written
  beneath each scene build, on unwritten cells only. A separate non-retail volumetric
  ground fog never touches this pool ([renderer](renderer/ground-fog.md)).

## Evidence

Disassembly sources: `ghidra/scripts/funcs/8003a1e4.txt`, `80039b7c.txt`
(entry slice), `80023070.txt` (move VM; loop-back conditions at
`0x800235DC..` / `0x80024150`, where the decompiled C renders the loop-back as
a dead `goto` chain), `80019d50.txt` (HSV kernel), `80021df4.txt` (mode-3 and
mode-4 arms), `8005842c.txt` / `800583c8.txt` (capture / upload),
`overlay_0897_801d362c.txt` (ext `0x1E`, raw arm `0x801D3E18..` ending
`li s2, 0x4` before the shared `j 0x801D4A3C` size-return - the decompiled C
renders that return as a `func_0x801d4a3c()` label-call and drops the size;
see [`ghidra.md`](../tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims)),
`overlay_0897_801de840.txt` (field VM ops `0x34`, `0x4B`, `0x4C`). The
continent emitter was read off the PROT 0901 image based at `0x801F69D8`.

<details><summary>Captures behind the control block, fog density and overworld readings</summary>

- **Control block.** A PCSX-Redux write-watch over `+0x04..+0x27` across a door
  crossing (`korb2` -> `kor`, the `korb2_field_card_boot` save,
  [`autorun_w7c_kor5_tail.lua`](../../scripts/pcsx-redux/autorun_w7c_kor5_tail.lua)
  with `LEGAIA_POOL_WATCH=1`) sees exactly the table's stores: the seven
  sentinel stores at `0x8001E338..0x8001E364` in mode `0x02`, then `+0x1C` at
  `0x801D6D7C` about eighty vsyncs later. Read across ten library states
  (field, battle, world map and minigame), six of the seven sentinels, those at
  `+0x04..+0x18`, are the same six pool slots every time (`0x80083D7C` down to `0x80083944`,
  `0xD8` apart), `+0x1C` is `0x80083794` in every field state and
  `0x800830D4` in the battle, world-map and minigame ones, and every live
  free-stack entry lands on a slot boundary.
- **Fog texels resident.** Byte-identical fog cells and row-473 CLUT across
  nine PCSX-Redux states, read with `scripts/pcsx-redux/extract_vram_from_sstate.py`.
- **Fog density.** [`autorun_w1a_fog_pool_poll.lua`](../../scripts/pcsx-redux/autorun_w1a_fog_pool_poll.lua)
  in `vell`. With `rand()` shaped the BIOS way, the engine's `vell` pool over
  2400 ticks reads 19 to 35, mean 26.4, at most twelve spawns in one tick; an
  unshaped 32-bit LCG read 40 to 62.
- **Overworld flag.** `_DAT_1F800394` bit 0 is set on all nine non-battle
  kingdom-overworld states (`map01` / `map02` / `map03`, field-run and pause
  menu) and clear on the other 89.
- **Camera offset.** A PCSX-Redux run of `drake_castle_to_worldmap` across the
  castle-to-`map01` entry
  ([`run_w1a_halt_and_offset_watch.sh offset`](../../scripts/pcsx-redux/run_w1a_halt_and_offset_watch.sh))
  sees the zeroing store at `0x8003A0D4` and the single later store at
  `0x801E14BC` (the player there stands at `-276`, so the accumulator lands
  on `336`).
- **Fog packets.** In `keikoku_chest_preload`, each walked fog packet's
  modulation colour is `grey * tint * brightness >> 15` of its record rolled
  back two passes of the frame step (libgpu double-buffering the table): all
  104 packets match, median `rgb` 39. Fed that pool, its camera words, vertical
  offset and walk box, the billboard model reproduces 103 of the 104 packets
  within a pixel (the miss is a borderline NCLIP case on a sheet `363` pixels
  wide), every one at bucket `22 + ((SZ - 0x10) >> 5)` with the base pointer at
  bucket `22`. Of 584 reproduced opaque continent cells, 538 sit at
  `22 + (max(SZ) >> 5) + 14` and 32 one bucket off (rounded `SZ` across a
  bucket edge); eleven buckets hold both a sheet and a cell.
- **Coverage.** Grey-weighted fog coverage over the 320 x 240 stage: the
  continent covers 1.0 % of the fog's light in retail's walked table (88 k of
  8.96 M grey-pixels); per-pixel depth over-hides at 3.3 % (a sloping ridge's
  near pixels lie in front of a sheet whose bucket retail draws after the
  whole cell); flat bucket depth gives 1.1 %. An earlier "about a fifth"
  opaque-coverage figure was mostly the two `SPRT` families at the top of the
  frame (CLUTs `0x7F8D`, `0x7FC1`, 18.6 points), with only 1.4 points of
  continent cells.

</details>

**Readings that are wrong:** `FUN_801D629C` is not "a per-particle actor" of a separate
template family; it allocates no actor and returns at once. The pass draws textured
sheets, not line packets: the `0x09` in the packet's first word is the `POLY_FT4` tag
length, and the command byte is `0x2E`. The `overlay_0896_801d629c.txt` dump at the
spawner's VA is a 71-instruction fragment of another routine (no prologue, `v0` read
before any write). The battle bank loader `FUN_8001FA88` is not a boot loader.

## Related

- [`cutscene.md`](cutscene.md) - the element channel the particle emitter
  runs on, fuller spawn-site provenance, and why its two template-table
  neighbours are the hop-arc pair.
- [`world-map.md`](world-map.md) - the kingdom walker table (ocean).
- [`move-vm.md`](move-vm.md) / [`move-vm-overlay-ext.md`](move-vm-overlay-ext.md) -
  the opcode set the ambient records run on.
- [`effect-vm.md`](effect-vm.md) - the battle-side effect pool (a different
  subsystem; the field ambience never touches it).
- [`../formats/scene-bundles.md`](../formats/scene-bundles.md) - the
  prescript bundle + consumer census.
- [`../formats/asset-type.md`](../formats/asset-type.md) - the type-6 /
  type-7 slot dispatch.
