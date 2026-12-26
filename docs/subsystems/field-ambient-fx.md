# Field ambient animation - the moving parts of a "static" scene

Field maps are not static: water shimmers, waterfalls roll, mist drifts, and
jou's fused Juggernaut ground pulses under lightning. None of that is animated
vertex data in the environment pack. It is a small set of runtime mechanisms
that repaint the scene's VRAM (palettes and texels) or bend its meshes at draw
time, all authored per scene on the disc and started when the scene loads.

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

The CLUT-walk `MoveImage` table documented for the world-map ocean
([`world-map.md`](world-map.md) "Ocean / water animation",
[`clut_walk`](../../crates/scene-formats/src/clut_walk.rs)) is **not kingdom-only**.
The asset-type dispatcher installs any bundle's type-byte `0x06` slot at
`DAT_8007B7C8` (`FUN_8001F05C` case 6) and field init spawns one walker actor
per entry. Each walker copies successive frames from a "park" CLUT row onto a
destination cell, so the palette - and every texel drawn through it -
cycles. Twelve bundles have a filled table:

| Scenes | Table shape |
|---|---|
| `map01` / `map02` / `map03` | 8 entries (ocean head + shimmer cells), byte-identical |
| `garmel`, `dohaty` | 1 entry: dest `(80, 506)`, 8 frames from park row 505 |
| `geremi`, `rayman`, `rayman2`, `tunnelb`, `tunnelc`, `son`, `edson` | 2 entries: dest `(0, 505)` from row 504 + dest `(160, 506)` from row 503 - the shared waterfall / water table |

Every other scene's type-6 slot is a 4-byte placeholder (`count = 0`).
The field carriers' park strips ride the same slot-0 TIM_LIST raw CLUT-block
records the kingdoms use; resolution is **by type byte**, not slot position -
the `rayman`-family carrier is the MAN-less count-4 table variant
(`[1, 2, 6, 0x14]`).

A walker is only meaningful against the image its strips were parked in. A
host that keeps the stepper beside the scene must retire it on the tick the
scene image is swapped, not at its next render-state rebuild: one step of the
old scene's walker against the new image copies blank source cells onto the
destination cells, and the new scene may own those. The kingdom table's
destination `(32, 509)` is a ground palette in `izumi` (the dark strips along
the hedges) and in `town0c` (the house floors), so a stale step there turns
that ground into transparent texels for the whole visit. The play page drops
its animator when the tick reports a scene entry
(`crates/web-play/tests/door_entry_vram_page.rs`); the native window steps
its animator against its own copy of the image and replaces both together.

The map viewer has the opposite case: it keeps the walker while its live
preview re-enters the viewed scene (a script that walks out of it, `edson`'s
ending record for one), and the scene loader rebuilds the image from the
bundle's TIMs, which do not carry the walker's strips. The viewer's animator
remembers its source cells at the install and parks them again on every
re-entry (`FieldSceneAnim::remember_sources` / `repark`), and a preview that
stops after its last re-entry stops on the viewed scene, so the image the
page draws is never the one the script left for.

## Mechanism 2 - the ambient move-VM effect tree

Most ambience is a tree of small invisible actors ("stager parts") running
move-VM bytecode out of the scene's prescript bundle. For the effects below a
part draws no mesh of its own; instead its render tail edits VRAM every
frame - re-tinting a captured palette rect (mode 3) or rotating a texel
rect (mode 4) - or it fires sound cues. A part whose model selector names a
scene-pack mesh does draw it: `noaru`'s ice floor is one, a bowl the part
keeps on the camera focus with ext `0x24`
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

Scene entry is not a second mechanism. `FUN_8003A1E4` carries no install code
of its own: it calls `FUN_801DE840` - the field VM - for one frame slice per
just-spawned placement, and the install happens in that dispatcher's op `0x34`
sub-3 arm at `0x801E00B0`. A load-slice install and a runtime install are the
same instruction reached at two moments.

The arm also fixes the **seat**: `FUN_800252EC(bytecode[1] + 1, s5 + 0x14,
s5 + 0x24)` where `s5` is the executing script's context, retargeted by the
`0x80` cross-context prefix. `FUN_80021B04` copies `ctx[+0x14..+0x1A]` into
the part's world position (`0x80021B94..`) and `ctx[+0x24..+0x2A]` into its
render banks (`0x80021D8C..`), so a scripted install stages where its actor
stands - not at the player. The stager spawns its parts through
`jal 0x80020de0` at `0x80021B78` (template `0x8007062C`, tick `FUN_80021DF4`,
list `0x8007C350`) and tests the result (`bnez s0` at `0x80021B84`), so a
failed spawn drops the part.

The carrier is not a distinguished kind of script. Many scenes put the
install on a dedicated effect-actor record (`install id N` + infinite loop -
the Shift-JIS-named "effect" actors of the prescript consumer census,
[`scene-bundles.md`](../formats/scene-bundles.md#scene_event_scripts---prescript-only)),
but a fully scripted, dialogue-bearing placement installs exactly the same way,
and on the retail disc that is the majority case: of the scenes that install an
ambient tree at entry, 22 carry it on a pure effect-actor record and 41 on an
ordinary placement. What decides it is
[which ops the load slice reaches](#which-installs-fire-at-scene-entry).

#### Which installs fire at scene entry

`FUN_8003A1E4`, the pre-run the placement spawn loop calls per just-spawned
placement, carries its own copy of the per-actor script runner's frame slice.
Two raw-branch facts settle which installs run:

- **The pre-run is gated on the record's first opcode.** `0x8003A480` reads
  `bytecode[pc0]` and runs `addiu v0,v1,-0x24; sltiu v0,v0,0x2; beq v0,zero`
  past the whole VM loop - unless the first byte is `0x24` or `0x25` the
  record's script never runs at load. Every placement authored to install
  something at entry opens with `25`.
- **The slice runs while `(opcode & 0x7F) >= 0x20` and breaks *after* executing
  an opcode whose full byte is `0x21`** (`0x8003A4C4` `beq s1,s4` against
  `li s4,0x21` - the raw byte, so the cross-context `0xA1` does not break), or
  when the dispatcher returns an unchanged PC. `FUN_80039B7C`'s per-frame slice
  (`0x80039E20`) is the identical pair of tests.

`0x21` and `0x25` are both "nop" to a disassembler and only one of them ends the
slice. A record written `25 / 34 30 00 / ...` fires its install in the load
slice whatever follows, and the `21` further down is where the placement parks.
A second install *after* that `21` (`edkorout` P1[15]) belongs to a later
slice, which a free-roam placement never gets - the per-actor ticker only
dispatches script stepping for an actor carrying the script-engaged bit.

A static reader can take this as the record's **unconditional entry prefix**:
walk from the record's first opcode and stop at the first branch, jump,
blocking op or `0x21`. That under-approximates on purpose - a flag-gated
install deeper in a record (`nilboa` P1[3]'s second install, both of `suimon`
P1[4]'s) depends on runtime state.

#### Fan-out and loops

Installer records fan out with move-VM op `0x25` (spawn child from the
prescript bundle); each child is also first-run inside the parent's spawn op,
which is what sequences the self-modifying fan-outs below. The child's
`rand()` draws land between the parent's, and the parent's later ops read the
bundle words the child wrote. `uru2`'s rain record `0x6A2` spawns a splash
(`25 0C`), then draws three picks (`2F 30`) that choose the system flag its
second spawn (`25 0D`) tests; the port runs the child inside the op too
(`ambient_actor_tick`), where a child run after the parent's whole pass made
the picks draw the splash's values and the second spawn go the other way. The counted-loop
pair op `0x18`/`0x19` (and `0x1A`/`0x1B`) drives repeated spawns: `0x18`
latches the PC and a counter, `0x19` decrements and jumps back to the saved
PC + 2 **while the decremented count has not underflowed** (retire is the
underflow past zero, advancing 1 word; a counter of N runs the body N + 1
times; the `0x4000` bit marks a never-decrementing infinite loop).

### The part pool and the halted-part free

A stager part is an ordinary actor from the scene's shared actor pool, which is
small and has a fixed size. `FUN_800203EC` seeds the free stack with `0x8E`
down to `0` - **143 slots**, `0xD8` bytes apart - `FUN_80020454` pops one per
spawn (returning null when the stack is empty, which `FUN_80020DE0` treats as
an error: it increments the failed-spawn counter `0x8007B8A0`, logs through
`FUN_800567A8` and returns null; the frame driver `FUN_80016444` prints
`WORK ERR%d` with that counter every frame it is non-zero - see
[`field-oddities.md`](../reference/glitches/field-oddities.md#work-err-on-mt-rikuroa)),
and `FUN_800204A4` pushes it back. Every actor in the scene uses that pool, not only the ambient tree.

```mermaid
stateDiagram-v2
    [*] --> Live: pop (FUN_80020454)
    Live --> Live: walk ticks the part
    Live --> Halted: move-VM op 0x08 sets +0x10 bit 0x8
    Halted --> Marked: next walk sets +0x10 bit 0x02000000
    Marked --> [*]: next walk - FUN_80024DFC teardown, push (FUN_800204A4)
```

The per-frame actor-list walk `FUN_8002519C` returns the slots. Per live
actor it tests `actor[+0x10] & 0x8` - the bit move-VM op `0x08` HALT sets
(`0x800251E8`) - **before** dispatching the actor's tick word, and only the
not-halted branch reaches the `jalr`. So a part's render tail runs for the last
time inside the call that halts it, and its CLUT-cell write and strip rotation
stop there.

The walk is the frame driver's actor pass, so a part ticks only on the game
pass, together with the placements and the walkers.
A PCSX-Redux breakpoint on `FUN_80021DF4` and on the `rand()` thunk over idle
field states (`deroa_field_door_hop`, `koin1_field_route_walk`, every two and
every three vsyncs) logs the part ticks and their move-VM draws (return address
`0x801D371C`, the ext op's `jal`) on the pass vsyncs only (grade: capture). The
port banks one part tick where its actor pool fires (`World::tick`); a counter of its own
had drifted off the pass, and a part's `rand()` op then drew on a vsync between
passes where retail draws nothing.

Inside the pass the parts tick before the placements. The parts are actor list
`1` (`0x8007C350`) and the placements list `2` (`0x8007C354`), and
`FUN_80016444` hands `FUN_8002519C` list `0` (camera, emitter, the script
handlers), then list `1`, then lists `3` and `2` (`0x800165A0..0x8001661C`; with
`0x1F800394 & 0x10` up, lists `5` and `4` instead). So on a pass where a part's
random operand and a wanderer's `0x18` pick both draw, the part draws first
(grade: disassembly). The port runs the banked part ticks in the world tick just
ahead of the placements' streams (`World::run_banked_ambient_part_ticks`) and
leaves only their VRAM half, the strip rotations and the cycler captures, to the
host's `World::step_ambient_fx`. Ticked in the host's frame tail instead, after
the placements, each wanderer took the value retail hands a part: `koin6`'s flat
`12`, in a one-tile-wide box, drew the `-Z` pick the box rejects where retail's
drew `+X` and walked, and the stream parted from retail's ten vsyncs into the
film.

A part a script context seats takes its walk tick on the pass that seats it.
The stager links each new part at the tail of list `1` (`FUN_80021B04` calls
`FUN_80020DE0` with `_DAT_8007C350`, `0x80021B6C..0x80021B78`), and the record
contexts and the system script run on list `0`, ahead of it. The walk covers
list `1` whether or not it held anything when the pass began, so the part runs
twice on its first pass: the spawn-time run, then its walk tick, and the walk
reaches every child those runs spawn. `nilboa` `P2[11]` installs record `10`,
which spawns the spark spawner `47`; on that pass retail draws `54` move-VM
`rand()` words (`ra 0x801D371C`), the spawn-time run's three sparks, the
spawner's walk tick with three more, and the walk ticks of all six (grade:
disassembly and capture). The port banks a part pass even when the list was
empty when the actor pool fired, once the list-`0` scripts have seated parts
(`World::bank_part_walk_for_new_parts`). A placement's record runs on list
`2`, after the part walk, so a part it seats waits for the next pass.

The slot is freed one walk after the part stops. The code for a halted actor tests bit
`0x02000000` and, while it is **clear**, branches past the entire teardown to
set it (`0x800251F4` `and`/`beq` against `lui s3, 0x200`) - so the first walk
that sees a halted actor only marks it. The next one runs `FUN_80024DFC`,
releases the heap buffers (including the mode-3 capture at `+0xA8`, keyed on
the tick word being the stager render tail `FUN_80021DF4` with `+0x5A == 3`,
and firing the `+0x5A == 5` cue through `FUN_800250D4`), and pushes the slot
back with `FUN_800204A4`.

That free is what keeps the counted-loop fan-outs finite. Several scenes have
**emitters**: parts that run an infinite `0x18 0x4000` loop around a wait and
an op-`0x25` spawn, and whose children halt within a few ticks.
The live population is
spawn-rate times lifetime - single digits to a few dozen, no scene near the
143 ceiling - while the number of parts *created* over a minute of standing
still runs into the thousands. Read without the free path, those scenes look
like enormous authored trees.

A part can also halt itself as soon as it is spawned. Ext op `0x37` (`2F 37 <n>
<delta>`) skips the next word, a `HALT`, while fewer than `n` actors are live.
It reads the top of the free stack `_DAT_8007C348` (`0x8E - top` live,
`0x801D4764`). Every shipped `0x37` guards at `0x80..=0x87` live,
so the guard counts the whole pool (placements, script handlers and parts).
`garmel`'s cave sparks (record `15`, `0x728`, four per
spawner pass) start with `2F 37 0082`, so a difference of a few nodes decides
whether a group stays.

Walked list by list (`0x8007C34C`, `0x8007C350`, `0x8007C354`, `0x8007C36C`;
`0x8007C364` is the player pointer, not a list), every field and overworld
state reads the same shape: list `0` holds six handler nodes in every scene
(the player tick `FUN_801D1344`, the submode driver `FUN_801D84D0`, the
scheduler `FUN_80036D80`, `FUN_801E76D4`, the world-map entity tick
`FUN_801DA51C` and the ambient emitter `FUN_801D6058`) plus what the scene
adds there: one CLUT-walk actor per entry of the scene's CLUT-walk table
(tick `FUN_8002504C`, draw kind `0xB`, spawned by the field init
`FUN_801D6704` at `0x801D6CA4..0x801D6CD4`), the morph-weight actors
`FUN_8002174C` a script spawns, a `FUN_8003BC08` node for each running record
context, the op-`0x49` subsystem actor `FUN_801F159C` while a pause menu, its
session or a travel art runs, and a travel art's opener program
`FUN_801D4A60`. The rest is list `1`'s parts, list `2`'s placement contexts,
list `8`'s window objects (the static objects of the window sweep
`FUN_801D7B50`) and seven nodes on no list, the list sentinels:

| State | List `0` | Parts | Placements | Window objects | Live |
|---|---|---:|---:|---:|---:|
| `town01_field_card_boot`, `jou_field_card_walk` | the six | `2`, `19` | `89`, `29` | `0`, `3` | `104`, `64` |
| `garmel_field_card_boot` | the six, one CLUT walker, two morph-weight actors | `29` | `69` | `0` | `114` |
| `map01_field_door_hop`, `map03_field_door_hop` | the six, eight CLUT walkers | `5`, `44` | `14`, `39` | `0`, `5` | `40`, `109` |
| the Door of Wind film at vsync `300` | the six, eight CLUT walkers, the subsystem actor, the opener | `53` | `39` | `5` | `120` |

The states of Zeto's line have a record context and six window objects (`116`
to `129` live). A spark group spawned while Zeto's rising effect (records `10`
and `13`) fills the pool therefore halts at once, and the states have `25` live
sparks where the spawn rate alone would give `36`. The cave before Songi has a
record context and no window objects (`123` live), the card-boot state has
neither (`114`), and there all the sparks stay (grade: capture).

The port's count is `World::actor_pool_top`: its world actors (the player,
the submode driver, the scene actor, the morph-weight actors and the opener
programs), parts, script arcs and lights, plus in a field scene its live
field-VM channels, its running record contexts (the cutscene timeline and
helpers), the window sweep's spawns, the scene's CLUT-walk actors
(`FieldTerrain::clut_walk_actors`, the table's entry count, seated by the
scene load), the subsystem actor while a pause session runs, and a constant
`10` for the four other handler nodes and the seven sentinels, less the scene
actor, which no retail list holds in these states. Each row of the table reads
its retail count. The CLUT walkers are what the overworld's count had been
missing: eight nodes short there, the travel art's sparkle guard (below) let
about a third more sparkles stand than retail's.

The port frees a halted part where its walk reaches it and on the second walk
to find it halted, as `FUN_8002519C` does (`World::tick_ambient_fx`,
`WorldToggles::part_teardown_walk`, on; `LEGAIA_PART_TEARDOWN_WALK=0` frees
every halted part ahead of the walk), so the slot is in the count a guard
reads until then. A part a guard refused at its seat holds its slot through
the next walk too, and that is what decides a Door of Wind's lift on `map03`:
the travel art stages a sparkle a vsync (`2F 37 0078`), `map03`'s smoke
emitter skips its spawn while more than `0x78` actors are live (`2F 36 0078`),
and a retail state at vsync `300` of the lift reads the free-stack top at
`0x15`, `0x14` and `0x13` across the frame's three stages and `0x13` at the
emitter (`retail-exec frame-cost --marks 801D4778` / `801D4758`): the refused
sparkles are still allocated when the emitter looks, so the smoke falls from
`41` parts to about `22` while the sparkles stand at about `23`. Freed ahead
of the walk, the emitter never saw the refused stages, the smoke held at `39`
and only `15` sparkles stood (grade: disassembly + capture).

An op-`0x25` operand of **0** cannot be used: table entry 0 is the [SFX
descriptor
bank](#the-master-ambient-record-0---the-per-scene-sfx-descriptor-bank), not
bytecode, and the install op always calls `FUN_800252EC` with `arg + 1`.

### The pool's control block `0x8007C348`

The words in front of the pool are a heterogeneous control block, not a table
indexed by channel. Its layout comes from the pool helpers' own stores and
from the stage init that fills it:

| Offset | Content | Written by |
|---|---|---|
| `+0x00` | free-stack **top index** (`0x8E` when full; the pop's `bltz` refuses at `-1`) | `FUN_800203EC` seed, `FUN_80020424` / `FUN_80020454` pop, `FUN_800204A4` push |
| `+0x04`, `+0x08`, `+0x0C`, `+0x10`, `+0x18`, `+0x14`, `+0x24` (pop order) | seven actor-list **sentinel nodes**, each a pool slot popped by `FUN_80020424` and left pointing at itself | per-stage init `FUN_8001E1B4` (`0x8001E324..0x8001E364`) |
| `+0x1C` | the **player** actor | field MAIN_INIT `FUN_801D6704` at `0x801D6D7C`: the return of the spawn allocator `FUN_80020DE0(0x800705FC, *(block + 4))` |
| `+0x28 + 4*i` | the free stack itself, 143 slot pointers | `FUN_800203EC`, then the pop / push pair |

The reseed `FUN_800203EC` and the seven sentinel pops are skipped when the
field resumes from a battle - resume word `0x8007B8B8 == 2` and next mode
`0x8007B83C == 2` (`bne` at `0x8001E308`, `beq` at `0x8001E31C` to
`0x8001E36C`). The failed-spawn counter is still cleared (`0x8001E304`). In
capture the pool comes back from the Golem battle on `rikuroa` with every
pre-battle actor live (33 free against 44 before the trigger). `FUN_80016230`
parks the block in VRAM on the way out (`0x800163E0..0x80016430`) and MAIN INIT
copies it back at `0x801D69FC..0x801D6A48`. A capture of the return from the
Gimard fight in Rim Elm finds the player object as it went away.

The other side of the same branch is the way **into** a battle: the reseed
runs, every list sentinel points at itself, and no field part - ambient tree
or stager - is on a list the battle's draw walks. The port keeps its field
parts across the fight, since the return brings them back, and stops drawing
them while the mode is a battle (`World::field_pool_drawn`, read by
`World::active_effect_kind4_draws` and `World::active_field_fx_part_draws`,
the lists both hosts draw). Drawn there, `map01`'s mist sheets sat at their
overworld coordinates in the battle frame and stacked into a white bar on the
horizon under Kemaro's low camera.

So the channel resolver `FUN_8003C83C` (and the inline copy of it in
`FUN_8003A9D4`) does not index this block by channel either: `0xF8` reads
`+0x1C`, `0xFB` walks the `+0x04` list for the node whose tick word is the
world-map entity SM `0x801DA51C`, and any other id walks the `+0x0C` list
comparing actor `+0x50`. Read as `0x8007C348 + 4*i`, index 7 lands on the
player only because the player word happens to sit at `+0x1C`.

### The CLUT-cell HSV cycler (the "pulsating flesh")

A `model_sel = 0x4000` render-mode part (`actor[+0x5A] = 3`) whose program
runs op `0x2C` `[x, y, w, h]` captures that VRAM rect into a per-actor
buffer (`FUN_8005842C` descriptor init + StoreImage; `w >= 0x11` heap, else
the inline `+0xAC` buffer) and arms the gate `+0x9C = 1`. The actor render
tail (`FUN_80021DF4` mode-3 arm, `0x800226D8..`) then every frame:

1. integrates the **H / S / V adds**: `+0x90/92/94 += (+0x96/98/9A *
   DAT_1F800393 * DAT_1F80037D) >> 6` - the tween source/scale registers,
   repurposed; ops `0x2B` (absolute), `0x2E` (velocities), `0x2D` (add)
   steer them;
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

The arm runs **before** the part's move VM (`0x80022B94`), after the wait
drain at the top of the tick (`0x80021E40`): a velocity an op `0x2E` sets moves
the adds from the next tick, and the spawn-time run (`FUN_80021B04`, the VM
alone) neither integrates nor uploads, so a fresh capture uploads on the
second part tick.

A battle part's first tick comes on the frame that seats it: the seat is made
from a list-0 callback and the walk reaches list 1 afterwards. Its program has
stored the rates and armed the gate by then, so a cycler leaves its seat frame
one step of its rates on with `+0x9C = 2`. PROT 0921's two backdrop cyclers
read `+0x90 = 4` on the frame arm 3 seats them, a step-`1` frame at a rate of
`4` a vsync (`--retail-parts`); `World::seat_run_battle_fx` runs the arm on
each part it seats.

So the "pulsating flesh" never moves a vertex: it is **palette-space HSV
cycling on the texture's CLUT rows**, re-uploaded every frame from the
part's capture.

`DAT_1F80037D` is the game-speed rate byte, `8` in the field (SCUS plants it
at boot; `town01` and `koin1` captures read `8`), so the adds move
`velocity * frame_step / 8` a tick and the part's `WAIT_SET v` holds `v`
vsyncs (`+0x54` drains `frame_step * 8`). `koin1`'s spotlight-cone cycler
(cell `(16, 507)`) shows both: a loop of op `0x2E` (V velocity `-2 << 3`),
`WAIT_SET 5`, op `0x2E` (`+2 << 3`), `WAIT_SET 5`, whose capture holds `v = -12`, velocity `16`, wait `16` one tick
after a `WAIT_SET 5` at frame step 3, with its two previous uploads still in
RAM at `v = -18` and `v = -12` - a triangle wave twelve deep, two ticks a
side, whose phase two ticks back equals the newest upload's.

`kor5`'s looping ambient cue shows the wait half: its record stores cue
`0x204` (op `0x1D`), then `WAIT_SET 0x3C`, and a key-on census of a retail
`kor5` state sees the cue every 63 vsyncs - 60 vsyncs of wait plus the ticks
the loop spends. The byte is not per scene or per mode: the core-state reset
reloads it from a boot-time copy on every mode change
([`move-vm.md`](move-vm.md#0x0a---keyframe_load)), and every library save
state reads `8`. The port's ambient tick and the cycler integrator take the
byte from `legaia_engine_field::clut_cell_fx::SPEED_SCALAR`.

#### A capture reads the rows another part recoloured

A capture is the rect as the GPU holds it when op `0x2C` runs, so it takes
whatever upload another part has made there. The New Game opening is built on
that. `opdeene`, `opstati` and `opurud` each seat four cyclers over the CLUT
rows `(0, 473, 320, 2)` and `(0, 476, 320, 34)`: two run `2B 00 FC00 00`
(saturation `-0x400`, grey), wait, upload once or twice and halt, spawning as
they halt two that run `2B 38 80 00` (hue `+0x38`, saturation `+0x80`). Those
capture the grey rows, tint them on two uploads and halt in turn. A halted part
uploads nothing more and its buffer is freed, so the last tint stays in VRAM
for the rest of the scene: the opening's sepia
([cutscene](cutscene/tint-sepia.md#full-scene-sepia-grade-the-gold-prologue-look)). A PCSX-Redux stamp of
`FUN_80019D50`'s arguments off `s1_newgame_field` reads the tint parts'
buffers grey where the grey parts' read the disc colours (`(13, 10, 9)` became
`(13, 13, 13)`), and the uploads on `opstati`'s game frames 1, 3 and 4 and
`opurud`'s 1, 2, 4 and 5 (grade: capture).

Each wide upload converts `4066` non-zero texels and costs `1150..1316`
hblanks, which is what makes those frames run past their step
([engine](engine/field-frame-cost.md#the-field-frame-cost-model)).

The tint parts' frames also show that the walk reaches a child on the pass
that spawns it. A grey part halts on frame 1 and spawns its tint part, whose
spawn-time run stops on `09 0000`; the tint part's op `0x2C` then has to run on
frame 1 for its uploads to land on frames 3 and 4, the second and third arm
runs after it. The walk reads each node's successor before its tick
(`0x800251D8`), so the seater links the child behind the walk's cursor.

The port keeps a capture per part (`AmbientPart::cycler`), taken after the
tick whose op `0x2C` ran, from the rect's newest upload by another part when
there is one and from VRAM otherwise (`World::take_cycler_captures`); the walk
ticks a child spawned on the pass. A capture keyed by rect and taken at a
part's first upload had given the tint parts the disc colours, and the
recolour skipped every rect wider than `256`.

### The self-modifying spawn stepper

jou's cycler record opens with ext op `0x2F 0x1E` - the in-place add
`bytecode[pc + op2 + 4] += op3` - targeting **its own following op-`0x2C`
`x` operand** in the shared prescript bundle. Each spawned instance
increments the shared word by 16 and then captures its own (stepped) cell,
so fifteen spawns of one record tile a whole CLUT row in 16-halfword cells.
Ext `0x1E`'s size is **4** (it skips its own operand words). Because the op
writes the bundle in memory, the op-`0x2C` after the `0x1E` reads the bumped
`x` in the same run: the fifteen cyclers take cells `0x10..=0xF0` of row 502,
and the lightning director's own capture holds cell `0x00`, so the row is
covered end to end.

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

Partition-2 cutscene timelines install args 1..9 (records 2..10) - the
story-beat effects (op `0x13` effect-descriptor children, op `0x1F` morph
installs, op `0x14` colour ramps at absolute world positions). These are
cutscene-driven, not entry-ambient.

### Rogue's Tower: one texture, two looks

`rugi`'s walls and torches change between brick with candles and rock with purple flames, with the same geometry. The 4-bit wall pages (`(704, 0)`, `(768, 0)`) are authored so that two images share each texel, and CLUT row `508` decides which one shows: palette 0 draws the bricks, palettes 11..15 (`x = 176..240`) the rock. Row `506`'s palette 0, the flame sprites' (`(576, 0)`), is opaque black in the brick look, so the additive flames vanish.

Prescript record 34, installed through `P1[1]`'s `34 30 00`, runs the change once system flag `0x594` is set (the flag a save past the tower's entry carries):

1. clear `0x462` / `0x463`, wait for `0x594`, then loop forever;
2. wait 600 vsyncs, raise `0x463`, and step palettes `2..15` onto palette 0, `MoveImage((x, 508, 16, 2), (0, 508))` every 3 vsyncs;
3. clear `0x463`, raise `0x462` (the rock hold), and cycle palettes `11..15` three times, 16 vsyncs on `11`;
4. step back down to palette 1 and clear `0x462`, unless flag `0x46A` holds the rock.

Records 35 and 36 step the page frames (`(800, 0)`.. onto `(768, 0)`) on the same clock, and records 23 / 25 / 26 / 28 ease the torch rows `506` / `507` on `0x462` / `0x463`. The port runs all of it through the move VM's op `0x40` (`rugi_illusion_flicker_disc`: rock 639 ticks after entry, brick again at 869).

A battle does not interrupt the cycle. The tree's parts stay in their lists through the fight without ticking, and the battle's return reloads the scene's whole TIM list (images and CLUTs back to the disc), so the first field frame draws bricks and the resumed part steps the rock palette back in within a hold step. The reload is the return's field init walking the scene's main entry again: `FUN_801D6704` calls the descriptor walk `FUN_80020224` at `0x801D6B0C` on every entry, the re-entry one included, and the walk hands each chunk to the dispatcher `FUN_8001F05C`, which uploads the TIMs (disassembly).
A PCSX-Redux run of `battle_menu_rugi_barra_retail` to its field return reads all 17 TIM images at the disc bytes on the second field frame, row 508 back at rock by frame 100 with `0x462` still set, and bricks with both flags clear by frame 300 (capture).

The port does the same on both hosts: the field entry keeps the rects the scene's own TIMs load into with the texels the load put there (`SceneResources::scene_tim_rects`, `World::seat_field_tim_reload`), the scene host's battle return arms the reload, and the next field VRAM pass writes them back (`World::reload_field_tims`, at the head of `World::step_field_vram_effects`, which the native window, the browser page and the headless drivers all run). `rugi_battle_return_reloads_the_brick_palette_and_the_hold_steps_rock_back` holds it: a return inside the rock hold draws the disc's brick palette, and the hold's next step copies a rock palette back in. The overworld's kingdom loader is a different walk and keeps its VRAM.

A replay resumed from a battle state seats a fresh tree, so its record 34 would start at step 1 and draw bricks after the flee where retail, saved inside the hold, draws rock. The tree is in the state all the same: the battle's mode-entry prologue `FUN_80016230` parks the field's whole actor-pool block (`0x8007C348`, `0x7B0C` bytes) in the VRAM rect `(960, 0, 64, 256)` and the return copies it back, so a battle state's VRAM holds the field's parts as the fight stopped them (sixteen on `battle_menu_rugi_barra_retail`).
The battle repoints the stager-bundle word `0x8007B8D0` at its own bundle (`0x8009D69C` there, `0x8014BD30` on the field), so the parked parts' record addresses are rebased on the scene's own record offsets (`World::rebase_part_vm_seeds`). The retail comparison reads them (`retail_stashed_part_vm`) and the child seats them over its fresh tree on the first field frame after the return (`LEGAIA_DIAG_RETURN_PART_VM`, `World::seat_ambient_part_vm`): the program words, and for a mode-3 cycler its adds, rates, white and gate, which the torch rows ease on. The `rugi_flee` battle-end film's field state reads `.992` with it, rock and purple flames on both sides.

### The VRAM-rect scroller (render mode 4)

Mode 4 is the sibling of the CLUT-cell cycler, and it animates **texels in
place**: an authored VRAM rect is rotated under whatever meshes sample it,
with no vertex, UV or CLUT touched. It is what makes waterfalls fall.

Move-VM op `0x1E` seats it in one instruction - `+0x5A = 4` then seven
operands into `+0xC4` (period reload), `+0xCC` / `+0xCE` (per-period
horizontal / vertical step) and the rect `+0xD0..+0xD6` (`x, y, w, h`), in
that order (`FUN_80023070` `0x80023694..0x800236F0`). The countdown `+0xC6`
is *not* seated, so a freshly spawned part fires on its first tick.

The render tail then runs, per game tick (`FUN_80021DF4`
`0x80022CB8..0x80022EE0`):

1. `+0xC6 -= DAT_1F800393` - the adaptive frame step **alone**; unlike the
   mode-3 arm this one does not fold in the `DAT_1F80037D` speed scalar.
   The branch is `sll v0,0x10; bgez`, so the arm fires exactly on the tick
   the stored halfword's sign bit sets, i.e. on underflow.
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

Sixteen of the seventeen scroll **vertically only**, upward, over a rect in
the upper texture band (`x >= 0x200`) - falling water and energy columns.
`tunnelc`'s second seat is the exception: a full-width one-row rect at
`(0, 508)` stepping right by 16 halfwords is a **CLUT row**, so the same
rotate primitive walks a palette when the authored rect is a palette. Nothing
in the mode distinguishes the two cases - `StoreImage` / `MoveImage` /
`LoadImage` do not care what the texels mean.

None of them retires: jou's record 23 is the shape to read, three lines long -
the `0x1E` seat, then an infinite `0x1A` / `0x1B` wait loop - so the VM parks
and the render tail scrolls forever. Unlike the mode-3 write (recomputed each
frame from a cached capture), the rotate is **destructive**: each fires on
the VRAM the previous one left.

The arm belongs to the part tick, not to the ambient tree, so a battle effect
part runs it too. PROT 0903's fire tunnel (the Gimard summon's attack) seats
one on `(0x1F8, 0x70, 0x08, 0x80)` - the flame band its inner layer samples
on page `(448, 0)` through CLUT `(208, 476)` - stepping up one row per
period; in `gimard_burning_attack` the part sits on the effect list with
`+0xCE = 1` and the band is rotated against the summon-start copy. The
engine runs the same integrator over every live part of the battle effect
scenes (`World::queue_battle_part_scrolls`, after each scene's tick) and
applies the fired rotations to the battle VRAM with the stage module's
`MoveImage`s (`World::apply_battle_vram_moves`), which both hosts call. The arm's
strip is `+0xCE * step` and a period-`0` scroller fires every pass, so it moves
`+0xCE` rows a vsync at any frame step: Iota's two pages read `92` and `184` rows
over `96` vsyncs at step `4` for `+0xCE` of `1` and `2`. The step is the battle
frame's, the vsyncs its pass spans. The display clock's `frame_step` reads `3` in a
battle and is not it.

### The master ambient record 0 - the per-scene SFX descriptor bank

Town prescripts' record 0 is the fixed run of 8-byte rows
`[u8 p][u8 t][u8 l][u8 n][u16 3][u16 0]` (the "768-byte master ambient
stager"). It is not move-VM bytecode: it is the **per-scene extension of the
sound-effect descriptor table** ([`sfx-table.md`](../formats/sfx-table.md)),
covering cue ids `>= 0x200`.

The addressing pins it. In field mode the bundle base `_DAT_8007B8D0` is the
scene buffer + `0x12800` - the prescript bundle (`field_asset_loader`
`0x8001F840..0x8001F864`, `lw v0,0xd8(s3)` with `s3 = 0x1F800314`). Both SFX
consumers then reach the bank through the bundle's own offset table:

```text
id <  0x200:  desc = DAT_8006F198 + id*8               ; the static table
id >= 0x200:  desc = _DAT_8007B8D0 + offsets[0]        ; = record 0
                     + (id - 0x200)*8
```

`FUN_800250D4` (`0x800250FC..0x8002514C`) keys `+3 & 0x1F` voices on;
`FUN_80016B6C` (`0x80016C24..0x80016CB0`) drains the cue ring and, on the
same descriptor, prints the designer's `"setbl p:%d t:%d l:%d n:%d id:%d"`
line from bytes `+0..+4`. `offsets[0]` is the identical word
`FUN_800252EC` reads for stager id 0 - so "record 0" and "the runtime SFX
bank" are two names for one address.

| Byte | Field | Observed |
|---|---|---|
| `+0` | program | - |
| `+1` | tone | consecutive within a program |
| `+2` | level | clustered in the low 60s, where the static table's `l` sits |
| `+3` | voice count | `1..=2` |
| `+4..+5` | category | always **3** - the variable VAB slot a per-scene bank keys |
| `+6..+7` | trailer | zero, as in the static table |

The record is sized per scene: jou reserves 96 rows and populates 40
(`0x200..=0x227`); `rugi` carries 21, all populated. jou's lightning director
cues `0x20B` and its ambient SFX loop cues `0x20E..0x211`, i.e. rows 11 and
14..17 of its own record 0, all inside the populated span. What each row's
`p` / `t` selects inside the scene's VAB is the open half - the same question
the static table leaves open.

Two knock-ons. First, `0x8007B8D0` is a shared *current-bundle* slot, not
one subsystem's pointer: the **battle** sound-bank loader `FUN_8001FA88`
(sole caller `0x80051A3C` inside battle init `FUN_800513F0`) puts its own
`0x1800`-byte buffer there and saves that bank's record-0 address at
`gp+0x678`, because the next scene load overwrites the slot; the battle cue
router `FUN_8004FE5C` writes each cue's category through that pointer
([`bse-dat.md`](../formats/bse-dat.md)). Second, record 0 being data is why
it must **not** be spawned as a stager - walking it as move-VM bytecode reads
the `0x0003` category word as `WORLD_ROTATE_ADD` and dies on the next row.

## Mechanism 3 - strip cycling and vertex morphs

- **Texture strip cycling** (op `0x40` `MOVE_IMAGE`): a move program stamps
  authored VRAM frames over the displayed texel rect - the field 4-frame
  strip cycles live-traced in [`move-vm.md`](move-vm.md#0x40---move_image-size-7).
- **Vertex morphs** - the type-7 **VDF pack** chain, next section.

### The VDF vertex-morph chain

Every scene bundle reserves a type-7 **VDF pack** - per-vertex delta sets
that are blended onto a mesh at draw time:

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

61 bundles populate it (jou: 17 sub-entries of ground-vertex deltas; the
`jouina`/`jouind`/`jouine` interiors carry the largest packs; `rikuroa`
carries its pack as a streaming `DATA_FIELD` VDF chunk instead of the bundle
slot). Dispatcher case 7 installs the decoded pack at `DAT_8007B7DC` and
`FUN_8001FBCC` builds the sub-entry pointer table at `0x80083E58`.

**Arming from the ambient tree.** A stager part **with a mesh** - `model_sel`
binds scene-pack TMD `model_sel - 5` (the retail global-TMD table
`DAT_8007C018` keeps the five character meshes ahead of the pack,
`DAT_8007B6F8 = 5`) - runs op `0x0A`
`[reset][count][(vdf_idx, up, down) x count]`, which writes the lane
sub-entry indices (`+0xB0 + i`, bytes), the per-lane ramp velocities
(`+0xB8`/`+0xC8`), and sets the actor flag bit `0x1000`. The ramp envelope
`FUN_80020740` then moves each lane's weight (`+0xA0 + i*2`) per frame,
steered by the `+0x62` envelope flags the record sets with op `0x32`
(rikuroa `0x0400` = hold at peak; town0e `0x1000` = recycle the pulse).
Op `0x1F` is the direct-install sibling (writes the index bytes + four
weights outright).

Corpus census of op-`0x0A` carriers: `rikuroa`/`rikuroa2` records 69/70
(spawned from the entry install behind system flags `0x281`/`0x282` - the
generator sacs swell only in that story state), `town0e` records 10/11
(spawned x3+1 from its record-1 tree - see
[below](#town0es-installer-is-a-placed-actor-not-an-effect-actor)),
`jagaroom` records 20/21 (not referenced by any op-`0x25` in the table -
non-entry installs). **jou arms nothing at plain entry**: no `0x0A`
anywhere in its 47 stager records; its flesh-growth morphs ride the P2
cutscene chains (op `0x1F` in record 13).

**Render substitution** (`FUN_8001ADA4` `0x8001B424..`, per drawn group):
when the part's flags carry bit `0x1000`, `FUN_8001C604(actor, group)`
copies the group's rest-pose GTE vertices into scratch at the top of the
`_DAT_8007B85C` buffer, applies every armed lane's matching records
scaled by the lane weight (`FUN_8005B038`: `dst += delta * weight >>
12`, GPF saturation), retargets the group-table vertex pointer at the
scratch for that draw, and the caller restores the authored pointer
afterwards - the rest pose is never mutated.

Nothing carries over from one draw to the next: the copy
(`0x8001C680..0x8001C6A0`) runs on every draw before any lane is added, and
each lane adds its records scaled by its live weight (`lhu a3,0xa0(s4)` into
`FUN_8005B038`). So an envelope that has drained every lane to `0`, or a
dropped gate, draws the authored mesh. Both hosts re-stage a slot at rest
when its last live lane goes: the native window re-uploads the rest mesh over
its morphed one (`take_field_morph_rebuilds`), and the page's
`field_morph_reach` turns negative and `field_morph_positions` builds the rest
positions. Holding the last live frame left `vell`'s grown Bridge Grass one
envelope step short of its rest pose.

The substitution belongs to the part's own draw, not to every mesh of its
pack slot: `FUN_8001ADA4` copies the drawn actor's `+0x10` to the scratchpad
(`0x8001ADF4..0x8001ADFC`) and tests that copy per group. So a mesh-bearing
stager part draws its own staged vertices (`World::part_morphed_tmd`, which
both hosts' field-FX passes take), whatever the placed objects sharing its
slot draw.

**rikuroa's rockfall rocks** are the case where that is the whole picture.
The two rockfall records install effect trees (`P2[44]` and `P2[45]`, both
`34 30 0D`) whose mesh parts are stager records `54` / `55` (`model_sel` `63`
/ `64`, pack slots `58` / `59`). Each mesh at rest is a stalactite hanging
150 to 650 units above the part's origin. The record seats the part `0x400`
above its spawner, lets it fall for 63 vsyncs, then op `0x0A` arms lanes `9..=0xC` / `0xD..=0x12`, and
the envelope ramps them to full weight, which lays each rock across the cave
path: rows `119..120` for the first, rows `109..110` for the second, under
the walls each record paints. The part then loops on `X_IF_NOT_FLAG 0x300`
and stays drawn until the Golem record `P2[47]` raises `0x300` ("the cave is
about to collapse"). A scene entered with `0x281` / `0x282` set reseats both
rocks from the entry tree (records `69` / `70`: the same lanes, the same
loop). Drawn from the rest mesh, the rock hung invisibly in the roof while
Terra said "That was close", and the player hopped over a bare path. A
retail film of the second rockfall (poked seat from
`rikuroa_field_card_walk` with `0x282` and `0x300` cleared) shows the rock on
the path after the beat. A card-loaded state holding `0x300` keeps both
parts in the pool with `+0x10` bit `0x8` up, and a film walked over the
rows from it shows the path bare. Pinned by
`engine-session/tests/rikuroa_rockfall_rock_disc.rs` and
`web-play/tests/rikuroa_rockfall_rock_page.rs`.

**Field actors arm the same lanes through field-VM op `0x4B`**
(`0x801E0820..0x801E08C0` in `FUN_801DE840`): `[4B count base (up:u16
down:u16) x count]` writes sub-entry `base + i` to `+0xB0 + i`, the two
velocities to `+0xB8` / `+0xC8`, a zero weight to `+0xA0`, raises
`+0x10 & 0x1000` and rewrites `+0x62 = (+0x62 | 0x1000) & 0xD3FF` - nothing
there selects a clip, and the actor tick's anim step `FUN_800204F8` runs the
envelope before its cursor work. A census over the disc's MAN scripts finds
the op in most towns and dungeons, as a placement's own prologue or as a
cutscene's cross-context poke. The deltas land per TMD object in
object-local space, ahead of the bone transform, as `FUN_8001C604` runs per
group before the draw.

Two worked examples on this side:

- **rikuroa's Genesis tree** - three `.MAP` placed objects bound to
  `P0[2..4]`, whose bind-time prologues arm `4B 07 00 ..` / `4B 01 08 ..` /
  `4B 01 07 ..` while story flag `0x142` is clear and raise HOLD (`2B 0A`)
  behind it, so the envelope primes every lane to `0x1000` and the tree draws
  withered. A pre-Caruban state holds those weights with `+0x62 = 0x415`; a
  post-Genesis state holds them at `0` and draws the full tree.
- **Rim Elm's Genesis tree** - placement `P1[50]` in `town01`, clip-less,
  holds sub-entries `3..=6` at peak until the tree revives, so the withered
  tree is drawn over an authored mesh that is the revived one.
- **jouind's flesh walls** - placed objects `9..=12`, whose bind prologues
  arm `4B 01 ..` and then drop `+0x10` bit 12 again (`32 0C`, `2C 0C`,
  `2B 0A`, `2C 0D`), so the bind leaves the walls standing. The entry
  script `P1[0]` re-raises the bit on each from the system context
  (`B1 <id> 0C` with `AC` / `AB` beside it) while flag `0x4C0` is set and
  `0x4C1` clear, and the held envelope primes the lane to `0x1000`: the walls
  lie collapsed. The draw substitutes the morph only under that bit
  (`FUN_8001ADA4` tests `+0x10 & 0x1000` before `jal 0x8001C604` at
  `0x8001B43C`). `jouind_field_card_boot` holds all four at `0x08009881`; the
  engine lands the system context's `B1` / `B2` on a placed object's context
  as on a placement's (`World::step_field_cross_context_cflag`).

#### A record that drives its own object's morph

`vell`'s Bridge Grass is a placed object bound to `P0[1]` whose bind-time
prologue arms a swaying pulse (`+0x62 = 0x5000`: recycle `0x1000` plus
reset-on-complete `0x4000`). Its examine body, after Yes to "Do you wish to use
the Fertilizer?", re-arms the lanes (`4B 07 00 ..`), raises the gate on its own
actor (`B1 01 0C`), clears the recycle and hold bits (`AC 01 0C`, `AC 01 0A`),
primes the envelope (`AB 01 0D`) and waits on ADVANCE (`AC 01 0B` / `AD 01
0B`). With recycle clear the envelope sets `0x800` when lane 0 reaches zero
(`0x80020A78`), about 160 frames later, and the grass is then fully grown
across the river.

Retail has one actor, so the words the script writes are the words
`FUN_80020740` steps. The port keeps the object's clip-control word on its
prop and its envelope on its object-bind channel, and a prop record runs on a
context of its own. The prop runner therefore loads the envelope bits
(`+0x62 & 0xFC00`) and the gate (`+0x10 & 0x1000`) from the object's channel
before each slice and stores them back after it
(`World::load_object_morph_words` / `store_object_morph_words`). Disc-gated
`engine-session/tests/vell_bridge_grass_disc.rs` tests this scene.

The grass is two models. The bind prologue swaps the object to the sprout
(`4C 50 29 00`, model `41`) before it arms the sway (`4B 04 07 ..`, lanes
`7..=10`). The Yes branch swaps it to the bridge (`4C 50 28 00`, model `40`,
its `.MAP` slot) and arms the growth lanes `0..=6`; the envelope primes them
to full and drains them one by one, so the bridge grows out of its folded
pose and stands at rest when the last lane reaches `0`.
`vell_dead_genesis_tree`, a retail state walked on from the beat, holds the
object at `+0x64 = 45` (model `40` over the bank base `5`), seven lanes at `0`
and `+0x62 = 0x4815`.

Both ops write the executing actor, which in retail is the object, so the
prop runner marks the object executing for its record's own `4C 50` and `4B`,
as the bind channel does. The lanes then stage onto the model the object
draws now (`World::object_morph_draw_slots`): `FUN_8001ADA4` substitutes into
the drawn actor's own TMD (`0x8001B424..0x8001B43C`), not into its `.MAP`
slot. Run on the record's own context, neither op reached the object, and
the sprout stood where the bridge should have grown. Disc-gated
`web-play/tests/vell_bridge_grass_page.rs` pins the page's draw.

A talk drives another actor's morph the same way, by target byte. `ropeway`'s
ruins report (`P1[45]`, the book in Octam's shrine) seats the player on the
vision spot and pages four lines, each behind a morph of placement `42`
(channel `0x40`): `CB 40 05 01 ..` arms five lanes, `B1 40 0C` raises the gate,
`AC 40 0C` / `AB 40 0A` / `AC 40 0D` drop recycle and raise HOLD, and
`AC 40 0B` / `AD 40 0B` waits for ADVANCE, which `FUN_80020740` raises when the
last lane peaks under HOLD (`0x80020948..0x80020960`). The same raise runs
ahead of the lane loop on every tick, with no lane-count test: a finishing
envelope whose lane 0 reads `0` raises ADVANCE, so one armed with no lanes
raises it on its first tick (`0x8002081C..0x80020874`). Then it seats the player
back at the bookcase (`A3 F8 A2 DD`) and hands the shot back. `jagaroom` `P1[8]`
(placed object `0x12`) and `station` `P1[8]` (object `0x06`) are the same shape
on a placed object. The talk runner steps these ops on the target's own channel
context (`World::talk_morph_word_channel`), as the dispatcher prologue swaps the
resolved actor into `s5`. Run on the talk's stand-in, no lanes were armed, the
wait ran into the runner's spin net, and the player was left on the vision spot.
Disc-gated `engine-session/tests/ropeway_ruins_report_disc.rs` pins the walk
back; `talk_spin_net_census_disc.rs` runs every talk with a `2D` wait and lists
any that reach the net.

#### Two objects on one mesh

`jou`'s flesh moves in retail through its placed objects, not its ambient
tree. Nine `.MAP` objects bind partition-0 records whose prologues arm op
`0x4B` lanes over the scene's VDF pack: records `0` and `11` both draw env-pack
slot `1`, the mound beside the save statue, on sub-entry `0` (up `204`, down
`204` and `136`); records `1` and `2` draw slots `4` and `5` on sub-entries
`1..=5` and `6..=10` (`+0x62 = 0x5000`, recycle plus reset-on-complete);
records `3..=6` share slot `8` on `11..=13`; record `9` draws slot `14` on
`14`, `15`.

The draw walk `FUN_8001ADA4` copies each actor's `+0x10` into scratchpad
`0x1F8002C0` (`0x8001ADF4..0x8001ADFC`) and, per TMD group, calls
`FUN_8001C604(actor, group)` when that copy carries `0x1000`
(`0x8001B434..0x8001B448`). `FUN_8001C604` copies the group's rest vertices
into scratch below the asset buffer top (`0x8001C680..0x8001C6A0`), points the
group at the copy (`0x8001C6C0`), and blends the actor's own lanes into it: the
`+0x6C` count, each `+0xB0` sub-entry through the pointer table `0x80083E58`
and its `+0xA0` weight (`0x8001C6C4..0x8001C734`, `FUN_8005B038`). So every
actor draws its own lanes on its own draw, and an envelope's trough (every
weight `0`) draws the rest pose.

The port's draws of one pack slot share one mesh, which carries the lanes of
the first armed object in record order (`World::object_morph_lanes_for`),
whatever its weights: at its trough the slot draws the rest pose. A placed
object whose own lanes part from that owner's draws a mesh of its own
(`World::object_morph_splits`, `object_own_morph_lanes`); objects on equal
lanes (`town01`'s tide, `jou`'s four slot-`8` mounds) keep the shared mesh.
Both hosts build one mesh per distinct `(mesh, lane set)`: the native window
keys its uploads by a hash of the lane set, and the play page asks
`field_object_morph_draws` which placements changed and re-stages their
positions through the memoised hybrid build.

Before either, the slot took the first owner with a non-zero weight, so on the
one frame record `0` drained it drew record `11`'s envelope: a snap every `41`
vsyncs that rose and fell as the two envelopes beat (about `205` vsyncs), and
record `11`'s own draw followed record `0`'s rhythm. A PCSX-Redux film of
`jou_field_card_walk` moves smoothly through every trough.

`FUN_80020740` steps each lane by its rate times the frame step
`DAT_1F800393`, read at `0x800208D4` / `0x80020A0C`, once a game frame from the
actor tick `FUN_800204F8` (`0x8002051C`). The port steps the placed objects'
envelopes on the same game-frame grid at the same scale
(`World::tick_npc_morphs_scaled`). The walk film reads each object's `+0x62`,
`+0x7C` and `+0xA0..` on the retail side (`walk_film_actors.csv`) and seats
them on the engine side (`RetailObs::morphs_ram`): over 400 vsyncs of
`jou_field_card_walk` at frame step `3` every jou object's lane-`0` weight
equals retail's on 399 vsyncs, with troughs every `39` vsyncs for record `0`,
`51` for record `11` and `18` for record `1`. Stepped once a vsync at rate
times one, the same film matched on 26 to 271 vsyncs, the troughs every `41`,
`52` and `26`.

A disc sweep of every field scene (`shared_morph_slot_census_disc.rs`) finds
slots with more than one armed owner in `jou`, the `jouin*` interiors,
`noaru`, `jagaroom`, `concnow`, `deroa`, `balden`, and the `town01` family's
shoreline slot `82`; owners part from the shared lanes in `jou`, `jouinb`,
`jouinc`, `noaru`, `jagaroom`, `concnow` and `deroa`.

#### town0e's installer is a placed actor, not an effect actor

The install op is the same one every other ambience uses - `0x34` sub-3
with arg 0, i.e. stager record 1 - but it does not sit on a dedicated
effect-actor script. It is the **second instruction of partition-1
placement 29**, a full placed actor with its own dialogue: `25` (nop),
`34 30 00` (install), then a `SysFlag.Test 0x1A` that either parks the
actor at the off-map `(0x7F, 0x7F)` tile and self-loops, or seats it on a
real tile and runs its script.

Both halves of the [entry-slice rule](#which-installs-fire-at-scene-entry)
apply: the record opens `25`, so the pre-run runs at all; the install sits
ahead of the `SysFlag.Test`, so it is in the unconditional prefix and fires
whichever way the flag reads. A census that discriminates on script *shape*
(a record of nothing but nops, flag writes, the install and a self-loop)
reports town0e as having no ambient install - the record is not pure, but
the install is there. The moment inside scene load is read off the bytes too:
MAIN INIT `FUN_801D6704` calls the MAN loader `FUN_8003AEB0` with
`a0 = (s4 & 4) != 0` (`0x801D6D98..0x801D6DA8`), where `s4` ORs the bundle
walk's and the streamed walk's dispatch returns and the MAN arm of
`FUN_8001F05C` contributes the `4` (`ori s4,s4,4` at `0x8001F304`); the loader
runs its spawn-and-pre-run loop over placements `1..count-1` only behind that
flag (`sll v0,s5,0x10; beq` at `0x8003B89C`, loop `0x8003B8BC..0x8003B8EC`).
town0e's bundle carries its MAN, so the install fires inside that loop. No live
capture of this scene has shown it.

The tree it installs is small and entirely about the VDF morphs: record 1 fans
out into two render-mode nodes, three copies of the mesh record binding
env-pack slot 112 and one binding slot 113, and it is the slot-113 part whose
op-`0x0A` arms lanes 10 / 11 under the `0x1000` recycle envelope.

#### Scene-entry VDF pulse (enhancement)

Not retail. For a scene whose pack is populated but whose stager table never
arms morph lanes in any story state (jou), the port can install a rolling
envelope over the pack at entry - one lane per sub-entry, cascading up and back
down forever, each sub-entry targeting the pack meshes its records fit exactly
(`dst + count == n_vert`). The delta arithmetic is the retail kernel chain; the
arming is the engine's own, so jou's fused-Juggernaut ground throbs at plain
entry instead of only during its cutscene set pieces. jou's placed objects
already morph most of those meshes in retail
([two objects on one mesh](#two-objects-on-one-mesh)), and the pulse stands
aside on every slot they own. It is **opt-in per
scene** (the jou family and Rim Elm's shoreline slots): most populated packs
hold set-piece morphs that retail arms from a cutscene, a placed object's op
`0x4B`, or an op-`0x4C 0xD8` morph-weight actor spawned at rest, and keep still
otherwise (pulsing them all throbbed `chitei2`'s rail and the walls of `balden`
/ `balden2`). Scenes with retail arming, and slots owned by an op-`0x4B`
object, are left alone.

### map01's mist bank is ambient sprite-arm sheets

The white bank north of Rim Elm on `map01` is neither the fog pool nor the
ground's depth cue: it is the ambient tree's draw-kind-4 sprite-arm nodes
(`+0x56 == 4`, `+0x9E & 0x4000`, keyframe mode `+0x5A == 6`), eight sheets per
node at `x = 9152` along the ridge, texpage `0x06` with ABR 1 (additive) and
CLUT `0x774A`. A captured state near the keikoku chest holds nine such nodes
with `+0x74 = 0xC9000000` (black far colour, ABE + ABR 1) and `+0x78` levels
between `0` and `0x1080` - the move VM fades each node in and out - and its
ordering table carries the matching additive `POLY_FT4`s at packet colours up
to `0x7F7F7F`. Additive sheets of that texture stacked eight to a node
saturate to white where they overlap, so a player walked up to the bank sees a
white screen on retail's rules too.

### Sol Tower's mist sheets face the screen

The haze across `kor`'s stairwell is the same draw-kind-4 sprite arm, on nodes that
turn with the camera. Each node is a still `512 x 96` sheet (`+0xB4` / `+0xB6`, plane bits
`+0x9E & 3 == 0`, speed `+0x98` zero, render mode `+0x5A == 2`) with `+0x52 = 0x180`,
colour word `0xC9000000` and a level `+0x78` the move VM fades. Its packets are
`POLY_GT4`s (command `0x3E`) on the fog pool's wisp cells: texture page `0x27`, CLUT
`0x7640`, `v 88..111`.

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

On that still, with its follow-ease and heading seats corrected, the nearer group's sheets
hold most of the remaining difference. These pixels are one 5-bit step above or below
retail's in equal numbers, in vertical streaks. That is the pattern of one texel-column
boundary crossing to the next pixel:

- Moving the group one world unit along X takes the lower sheet's pixels from 1002 to 3,
  and the upper sheet's from 173 to 293.
- One unit along Z takes the upper sheet's from 173 to 0, and the lower sheet's to 2239.
- Levels from 1632 to 1696 on one group, and from 751 to 767 on the other, leave the
  frame unchanged.

So a corner stands one pixel from retail's, and the raster and the colour arithmetic are
not the cause. The chain is exact on the RAM's words, so the corner comes from the words
the still is seated on. Those are the displayed pass's, rewound from the RAM's, and the
corrected follow-ease seat is itself a sweep result.

### A spawned sheet drifts along its spawner's yaw

`garmel`'s cave mist is the same family on a different tree: stager record
`14` re-seats itself at `(3008, y, 8128)` with a random `y` and a random yaw
(`2F 05` writes `rand` into the `07` and `06` operands that follow it) and
spawns record `15`, a sheet that sets a `+0x98` speed and nothing else. Forty
of them drift out from the one spawn point in every direction because the
stager seeds a child's **motion heading** `+0x96` from the yaw it inherits:
`FUN_80021B04` copies its second argument (`actor+0x24`) into the child's
`+0x24 / +0x26 / +0x28` (`0x80021D8C..0x80021DB8`), and for every render mode
but `0x4000` / `0x4001` it also stores that yaw `& 0xFFF` at `+0x96`
(`0x80021D54..0x80021D7C`, `a3 = actor + 0x80`). The motion block then runs
the speed along that heading. Port: the ambient pool's child spawn carries the
spawner's banks (`World::push_ambient_part`). A retail frame holds whichever
sheets the `rand()` stream has put where, which no seed replays, so a frame
comparison of the mist scores its placement, not its presence.

## Mechanism 4 - the ambient particle emitter

The fourth carrier is neither a bundle slot nor a move-VM record:
`FUN_801D6058`, the `+0x08` handler of the `0x18`-byte plain template at
`0x801F271C` in the field overlay's own template table. Field MAIN INIT
`FUN_801D6704` spawns exactly one per field entry - `jal 0x80024c88` at
`0x801D6FD8`, then `+0x1A = 1` to select its **scene** arm - behind a `bnez`
on the field-entry mode word `_DAT_8007B8B8`, so a warp entry (a return from
battle, a minigame or an FMV) skips it.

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

The handler runs once per pass of the actor sweep, so the scene arm's draws are
per game tick (a `vell` retail breakpoint on the wrapper: `72` draws at `801D61CC`,
`801D61E8` and `801D6200` per two-vsync pass), not per vsync. The port steps it on
the game tick alone; the frame-scaled timers beside it keep the frame step.

The emitter does not outlive the field's game mode. The battle intro's init
`FUN_801CE8CC` calls the mode initialiser `FUN_8001DCF8`, whose `FUN_8001E1B4`
rebuilds every actor list (`0x8001E324..0x8001E364`, skipped only for a mode `2`
re-entry), so no emitter pass and no emitter draw happens during the transition.
The port holds the emitter for the session's `Transition` phase.

The scene arm takes twenty-four independent draws per pass, each with a one
in sixteen chance of bursting `(rand & 3) + 1` particles at one point sampled
inside the camera's visible-tile span `DAT_1F8003E8..EB`, centred on
`-(_DAT_80089118 >> 7)` / `-(_DAT_80089120 >> 7)` (`0x801D6194..0x801D61B0`):
the camera translation, the negated focus whatever camera wrote it. Under the
follow camera that is the player; under a scripted shot it is the shot's
focus, which a door cut can stand tiles from the player (`taiku2_field_door_hop`:
focus `(6802, 2514)`, player `(6976, 2112)`). The port reads the pair the
cull view carries (`FieldCullView::focus_stored`); centred on the player it
drew its bursts on other tiles from the cut on, and the spawner seated sheets
retail's rejected. What decides
whether any of that happens is the master gate `_DAT_8007B854`, read by the
handler's first instruction (`0x801D605C`). The gate is **script-driven**,
not per-scene data: field-VM op `0x4C`, outer nibble `3`, sub-`0` sets it
(`0x801E0F38`) and sub-`1` clears it (`0x801E0F44`), off the 16-entry jump
table at `0x801CEEB8`. Its only other reader is the field render pass at
`0x80026EBC`, which stages the four 16-byte UV rows at `0x8007322C` into
scratchpad `0x1F8002D0` when the game mode is `3` and the gate is set - and
then draws the pool (below).

The gate and the emitter meet on the pass a script raises the word. The MAN
installer `FUN_8003AEB0` clears it on every entry (`sw zero,-0x47ac` at
`0x8003B690`), the scene's script raises it on its first pass, and the
emitter's handler runs behind the scripts in the list walk, so the first
pass after an arrival already draws: `doman_arrival_from_korb2` reaches mode
`3` on vsync `298` and draws the emitter's `72` and two bursts there. The
port's element pass runs ahead of its script slices, so it runs once more
behind them on the pass the gate rises.

The pool's live count is older than the scene on that pass. The word
`_DAT_8007BCA8` is written by the render walk alone, and neither the init
nor the installer stores it, so the arrival pass's spawner compares the
count the scene before left: `doman`'s first pass holds `map03`'s `30`
against its own cap of `24`, calls the spawner for six points and seats
none, and the walk behind that pass zeroes the word. The port carries the
count across its scene-entry reset the same way.

The emitter names tiles; it draws nothing. Each burst point goes to
`FUN_801D629C(tile_x, tile_z)` (the `a2` / `a3` velocity it also loads are
never read), and everything from there on is the **fog pool** - retail's
own name for the system is the dev trace `fog_set %d %d` the emitter can
print, whose two numbers are the pool's live count and its cap.

The emitter and the spawner draw BIOS `rand()` (`FUN_80056798` is the
`A(2Fh)` thunk), which returns the **high** half of its LCG state,
`(seed >> 16) & 0x7FFF`, and both test low bits of the result (`rand & 0xF`
for the burst gate, `& 7`, `& 0x7F`). A raw 32-bit LCG state in its place has
a low nibble that cycles with period 16: the burst gate then fails on almost
every frame and passes on all 24 draws of one frame.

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
`rate * [0x1F800393]`, the frame step the pacer `FUN_80016B6C` measured in
VSyncs (grade: disassembly; the chain is in
[`renderer.md`](renderer/vram-passes.md#field-fog-sheets-fun_8003f348)). The walk draws
nothing from `rand()`; only the spawner does. The port walks it on the game
pass alone: the pass banks its frame step as the walk's `dt`, and a vsync
between passes walks nothing (grade: capture - a PCSX-Redux film of the pool on
`deroa_field_door_hop` shows every age stepping `rate * 2` on the pass vsync and
holding on the next, and a record aged past the fade-out on one pass freed on
the following pass). Walked every vsync with `dt = 1`, a record left alive at
`0xC00+` by one pass was freed on the vsync after it, so the next pass's
spawner read a free slot retail's did not have and drew a burst of spawns
early.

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

A raised gate does not by itself put fog on screen: the region a tile falls
in must also be **enabled**, and that byte is script state. Op `4C C1`
rewrites every region's `+0` from the inverse of its story flag
([menu-ctrl](script-vm-menuctrl.md#0x4c-nibble-0xc00xcf---small-per-actor--per-scene-writes)),
and most scene entry scripts run it. Retail's `retock` inn states hold the
gate raised, all three regions off under flag `0x51C` and an empty pool;
`rikuroa` and `garmel` key their spent regions on `0x007`. The MAN's raw
enable bytes alone would draw a full fog field over the inn.

The region flags `0x51A..0x521` are the per-area **Mist lifts**: each is set
by the scripted event that clears its area (a kingdom overworld `P2` record
that then scene-changes into the cleared scene - `map03` `P2[12]` sets
`0x51F` and enters `bubu1`). Frozen `bubu2` and thawed `bubu1` both key every
Mist region on `0x51F`, and `map03`'s door `P2[2]` picks `bubu1` only while
`0x378` is set, a flag every retail card save carries together with `0x51F`
(Nilboa's twins `nilboa` / `nilboa2` share the gate). Retail therefore never
draws the pool in `bubu1`; entering it without that story state means staging
both flags. Flag `0x007`, on the other hand, is the one-shot the town
cupboards share (`town01` `P0[14]` and its siblings) - player state, not
story - so a scene keying a region on it shows the Mist until any of those
cupboards is opened.

**Cap.** The MAN installer `FUN_8003AEB0` stores `MAN[1] & 1` into
`_DAT_8007B6A8` (`0x8003AF54`, the per-scene save-allow / overworld flag),
then at `0x8003B6BC..0x8003B6E8` writes `0x48` into `_DAT_8007BCB0` when
`MAN[1] & 4` or that flag is set, `0x18` otherwise. So every kingdom
overworld runs the pool at `0x48`, and a field scene reaches it only through
header bit 2. Across the 101 scene MANs on the disc four raise it: `map01`,
`map02` and `map03` (bit 0) and `opurud` (bit 2).

**Live count.** The walk zeroes the live-count word before it counts
(`sw zero,0x990(gp)` at `0x8003F398`) and adds as it goes (`sw v0,0x990(gp)`
at `0x8003F3C8`), so a read that lands inside the walk sees a partial count.
The spawner compares that word as the last walk left it, so one frame's
spawns can overshoot the cap by what one frame can spawn.

<a id="a-raised-gate-can-hold-an-empty-pool"></a>

**A raised gate can hold an empty pool.** The emitter samples the whole
visible-tile window, but the update frees a record whose two halves both cull
(`0x8003F7E0..0x8003F804`), so a sheet that projects off the screen lives one
walk. A scripted shot that frames a small part of the window therefore keeps
few sheets however fast the emitter spawns. `urudre2`'s dark-floor shot (camera
`H = 240`, pitch `470`) is the case: its state holds the gate up, the scene's
one region enabled, the live word at `0` and no alive record, with 33 slots
written earlier in the beat. A PCSX-Redux probe from that state counts, over the
next 29 walks, 67 slot pops and 67 frees, and of the 172 halves those walks
submit to `FUN_8003F86C` 78 cull left of the screen (`0x8003F930`), 54 right
of it (`0x8003F950`), 21 above or below, and 19 link (capture).

**Sheet size and art.** The half-width is `(0x180 + (age >> 4)) >> 1`.
Retail adds a byte from `FUN_8003F838` here, but it seeds that PRNG's state
with the record's age rate first, and the step
`v = state * 12 + 2; state = (v << 16) + (v >> 16)` leaves a zero low byte
for every rate the spawner can write - the random term is dead code. The art
is two cloud wisps in the effect-texture pool: texture page `0x0027` (VRAM
`(448, 0)`, 4bpp, ABR `1` additive) through CLUT `0x7640` (`(0, 473)`); the
left half samples staged row 1 (`v 0x58..0x6F`), the right half row 0
(`v 0x40..0x57`), each `u 0..0x3F`. Rows 2 and 3 are staged and unread.

A battle does not carry the sheets back. The field init allocates the pool afresh on every entry, the battle return's included: all of `FUN_801D6704`'s arms join at `0x801D7324`, which allocates `0x824` bytes, seeds the free stack (`FUN_8001FA00` at `0x801D7384`) and clears each record's alive byte (`0x801D73AC..0x801D73D4`), so the field comes back with no fog and the spawner fills it from the first pass (disassembly).
The gate, the regions and the cap are the field reset's, and the live word `_DAT_8007BCA8` is the render walk's, so only the records go.
The port clears them on the scene host's battle return (`World::reset_fog_for_battle_return`); it used to keep the fight's sheets.
On the battle-end films the `ropeway_noa_javelin_kill` field state reads `.998` and Gimard's (`gimard_solo`) `.922`; where each new sheet stands is the spawner's `rand()` draw, which those films do not share with retail.

### Where the fog texels come from

The page halfword is the upper half of word 1 of a staged UV row
(`0x0027403F` at `0x80073230`, row 0 of the `0x8007322C` table; row 1's
`0x0027583F` at `0x80073240` names the same page), a GP0 texpage: bits `0..3` give X `7 * 64 =
448`, bit 4 - the Y-base bit - is clear, bits `5..6` are ABR `1`. So the
sheets sample `(448, 0)`, not `(448, 256)`, and the cells they read are
rows `0x40..0x6F` of the `(448, 0)` 64x256 page of the PROT 0874 section-2
effect-texture pool, whose CLUT strip also lands on row 473. Retail keeps that
pool resident in field and world-map VRAM: the fog cells and the row-473 CLUT
are byte-identical across captured states in `retona`, `town01`, `chitei2`,
`dolk`, `map01`, `son`, `vozz`, `map03` and `vell`.

The pool is resident **before** the scene loads, and where a scene TIM covers
a pool rect the scene's texels win: `dolk`'s TIMs reach into the `(448, 0)`
page, and its capture holds the scene's texels on all 1010 halfwords where the
two differ. A disc-wide census of every CDNAME scene finds that overlap in
`dolk` and `dolk2` (the `(448, 0)` page), `bubu2` (the CLUT rows), the `ed*`
ending scenes (mostly the `(320, 256)` page) and the non-field `other4..6` /
`befect_data` blocks; every other scene's TIMs miss the pool entirely.

"Scene wins" means every word a scene upload **wrote**, not only its non-zero
words. Retail's `LoadImage` replaces the whole rect, so a scene TIM's
transparent background - index-0 texels, a written `0x0000` word - hides the
pool as completely as its ink does. The ending scenes show it: their credit
caption TIMs (`edteien`'s `(320, 416)` 40x32 card among them) sit on the
pool's `(320, 256..)` kanji sheet. Conversely, VRAM without the pool draws the
fog quads against zero words, and a textured fragment on a zero word is
transparent: the pool is live, the quads are emitted, and nothing reaches the
frame.

### Pool density against retail

A per-vsync poll of the pool in `vell` (1800 vsyncs standing at the `map01`
entrance, gate raised, cap `0x18`) reads the alive-record population at 21 to
38, mean 25.9, with the frame step `DAT_1F800393` at `2` on every sample -
`vell` runs at 30 frames a second. Every PCSX-Redux `map01` / `map03` library
state holds the overworld cap `0x48`.

### The pool on the kingdom overworld

The overworld is a game-mode-3 field-run scene, so the render pass's gate
at `0x80026EA4..0x80026EC4` (`_DAT_8007B83C == 3` and `_DAT_8007B854 != 0`)
passes there exactly as in a field, and retail draws the fog over the
continent. In a captured `map01` state near the keikoku chest the gate is
raised and all `0x48` records of the raised cap are alive, every one at a
height in `-0x28 - 0x7F ..= -0x28`: the spawner's overworld arm wrote them.

That arm keys on scratchpad `_DAT_1F800394` bit 0 - the overworld flag (set on
every non-battle kingdom-overworld state in the mednafen library and clear on
every other, battles fought on an overworld included). It changes three
things in `FUN_801D629C`:

- **Depth test before the pop.** After the height draw the spawner builds an
  `SVECTOR` of `(tile_x << 7, y, tile_z << 7)` on its stack and transforms
  it with `FUN_8003D344` (`0x801D6460`) - one `MVMVA` of `V0` by the
  rotation matrix plus the translation, i.e. the resident camera
  (the routine loads no matrix of its own; on all 307 spawns of a `map01`
  run the GTE's rotation and translation equal the frame's view matrix at
  `0x1F8003C8`). A result depth past `0x4000`
  (`slti v0,v0,0x4001` at `0x801D6470`) ends the spawn before the slot pop,
  having consumed two draws.
- **A further lift.** After the record is filled, `0x801D651C..0x801D653C`
  subtract `0x28` from its height.
- **The emitter's dense profile.** `FUN_801D6058` switches its burst span
  bias and offset from `(2, 1)` to `(6, 0x0E)` on the same bit.

What puts the fog *ahead* of the player is the emitter's span. The burst arm
samples its tiles across the visible-tile window `0x1F8003E8..EB`, read
afresh every frame (`lb` of `0xD4..0xD7(s0)` with `s0 = 0x1F800314`,
`0x801D6158..0x801D6168`), and `map01`'s entry script (`P1[0]`) sets that
window to `(-18, -12, 18, 32)` (`46 24 EE F4 12 20`) two ops before it raises
the gate (`4C 30`, unconditional). The field default `(-8, -6, 6, 10)` with
the dense profile places every burst behind the player; the overworld window
reaches 32 tiles ahead. In the keikoku-chest capture the pool spans 1075 units
behind to 1337 ahead of the player.

Because retail links the sheets into the same ordering table as the meshes,
each half-sheet is depth-ordered against the scene. On the field the key is
the particle's own `SZ` (the sheet links at `SZ >> 5`): a particle whose fixed
height puts it inside a raised ledge is covered by the ledge. On the overworld
the key is the sheet's ordering-table bucket - see
[closing the draw order](#closing-the-draw-order-flat-per-primitive-terrain-depth).

**Camera vertical offset.** The render step subtracts the camera vertical
offset `_DAT_8007BCAC` from every particle height. In the keikoku-chest
capture it reads 252: the ease walks toward
`scene_ctrl[+0x4A] - player[+0x16]`, the control word reads `60` and the
player stands on the `-192` floor. The `60` is `map01`'s own entry script.
`P1[0]`'s per-frame park loop (`+0x142..+0x1BD`) opens on `CD F8 00 00 7E 7E`,
a whole-map box test on the player, and its first pass after an entry (system
flag `0x528` is cleared by the prologue and set by that pass) runs `2E 18`,
`4C 49 3C 00 00 00`, `2F 18` at `+0x1B0`. The prologue's `2E 19` at `+0x2E`
has already raised `_DAT_1F800394` bit 25, and op `0x4C` sub-9 tests that bit
before bit 24 (`0x801E1488`), so the op takes the delta arm: `sh s0,0x4a(v1)`
at `0x801E14BC` stores `60`, and `0x801E14D4` stores `60 - player[+0x16]`
straight into `_DAT_8007BCAC`. The scene reset `FUN_8003A024` zeroes the word
at `0x8003A0D4`, and the only later store is `0x801E14BC`, once, two frames
into game mode 3, from `P1[0]` `+0x1B2`. The box test needs the system
context's position anchor seated on the player in overworld mode as well as
field mode, or it fails every frame and the op is never reached.

The ease `FUN_801DA390` has one caller, the head of the entity tick `FUN_801DA51C`
(`jal` at `0x801DA52C`), so it steps once a game pass: one unit while the player's
height and depth stand still, the gap over sixteen (at most twelve) while they move.
Its fast arm pins the step at twelve while scratchpad bit 17 is raised (`2E 11`: the
Sol Tower scenes `kor` / `kor3` / `kor4` / `korb2`, and `jouinc`) and the held pad
word `_DAT_8007B850` carries a direction. The `kor3` film reads `148, 136, 124` a pass
down to `0` after the stair warp with Up held. `World::tick_camera_offset_ease` runs on
the actor game tick with the held pad; it had run once a vsync with the pad word zero,
which crept one unit a vsync there.

The entity tick's node sits behind the player's in the actor walk and ahead of every record slice, so "stand still" means the player's `+0x16` / `+0x18` as the player's tick left them still equal `+0x1E` / `+0x20`, the pair as the previous pass ended.
A record that walks the player is never motion to the ease: `deroa` `P2[9]`'s retail film creeps one a pass while a record walks the player 8 a pass along Z, and takes the footing's 24-a-pass fall on the passes it lands.
The port runs the ease behind the player's tick, in the field and on the overworld alike, and copies the pair at each pass's tail. Ahead of the tick, against its own previous reading, it eased a frame late and stepped twelve a pass under the walk, which lifted the fog sheets' height offset until the spawner kept a sheet retail frees and the `rand()` stream parted.
The offset is a fog input alone, so a trailing ease shows only in the sheets: a retail `map01` film reads the footing `-48, -49, -51` and the word `108, 109, 110` on the same passes, and an ease one pass behind puts every sheet a unit off its height wherever the ground slopes. Grade `capture` + `disassembly`.
A scripted arc (op `0x43`, the helper `FUN_801D5C08`) is motion to the ease, because the player's settle `FUN_801D1BA0` still glides `+0x16` toward the floor on each arc frame (the locked arm's `sh v0,0x16(s1)` at `0x801D1D68`) and the helper puts the arc's height back only later in the pass (`0x801D5D18..0x801D5D24`). `deroa` `P2[9]`'s film reads both stores on every frame of its `C3 F8 0A` arc from vsync `1243` (`captures/film-retail/_w83-s1c/deroa_p2_9_arc_writes`), and the ease steps `2, 3, 4, 5` a pass where a settled player creeps one. Grade `capture` + `disassembly`.
The port runs the glide and the tail on an arc's pass frames and holds the arc's height on the vsync between passes.

The seat `4C 51` re-samples the floor ahead of its player / NPC split and skips an actor under the script-held height `0x20000000` (`bne` at `0x801E190C`), so a seat right behind a `4C 42` sub-2 pin keeps the pinned `-(+0x8E)`: `deroa` `P2[9]` seats Vahn at `+0x0D26` on `Y = 180` and the ease reads him settled on the next pass. Grade `disassembly` + `capture`.

#### The texture blend is 5-bit

A fog half is a texture-blended `POLY_FT4` (command `0x2E`) on an additive
page (`ABR 1`), and every entry of its row-473 CLUT has `STP` set, so every
non-zero texel blends. The GPU multiplies the texel by the packet colour over
`128` and writes the product at the framebuffer's 5-bit depth: `(t5 * c8) >>
7` per channel, saturated at `31`. The fraction is dropped *before* the
additive blend. The wisp is mostly faint - in the keikoku-chest VRAM the
texels of rows `0x40..0x6F` sit at `1..14` of `31`, most of them `1..4` -
and the packet colours are dim (median `39`), so a texel of `1..3` adds
nothing at that colour and a whole sheet delivers about half the light an
unquantised multiply gives (about a third at colour `20`, three quarters at
`90`). Over a hundred overlapping sheets an unquantised blend lays a film of
fractional steps across the whole frame, where retail's haze shows only where
the brighter texels and the brighter, older particles overlap - the band above
the ridges. The law is exact at the neutral `0x80`. The GPU's dither, when on,
spreads the dropped fraction over a 4x4 pattern instead; the average light is
close to the truncated figure.

#### The sheet is a view-space billboard

`FUN_8003F3FC` transforms the particle through the field view (`0x1F8003C8`)
and stores the result as the translation of the matrix at `0x1F800334`, whose
rotation the walk `FUN_8003F348` set up: the base matrix `_DAT_8007BF10`
(`S * I`, `S = 6`) with `RotMatrixX(0x400)` folded in (`0x8003F374..94`) -
`[[S,0,0],[0,0,-S],[0,S,0]]` in the capture's scratchpad. `FUN_8003F86C` then
`RTPT`s `(dx0, 0, 0x80)` and `(dx1, 0, 0)` through it (`0x8003F86C..E8`), so
the two corners are the particle's view point plus `(dx0 * S, -0x80 * S, 0)`
and `(dx1 * S, 0, 0)`: screen-aligned, both at the particle's depth,
`H * 0x80 * S / vz` pixels tall whatever the camera pitch. Not world-space
corners `0x80` units above the particle - that reading foreshortens the sheet
by the pitch's cosine (about `0.84` at `map01`'s pitch) and moves its bottom
edge.

The port runs both steps on the integer GTE camera
(`legaia_render_kernels::gte::FieldGteView`, `fog_particles::fog_half_corners`):
`FUN_8003D344`'s `MVMVA` into the translation, then the two points with the
GTE's divide and saturation. Nothing culls a particle at or behind the eye:
its `SZ` saturates to `0` and the divide to its ceiling, and the row and
column tests decide on the saturated corners, as retail's do. The `NCLIP` runs
on `SXY0` / `SXY1` as the `RTPT` left them and on `SXY2 = (x1, y0)` written
back with the curvature term in, so on the overworld only that third corner
is bent. The half-width's PRNG byte (`FUN_8003F838`) is the low byte of
`(rate * 12 + 2) >> 16`: zero for every rate the spawner draws.

On the overworld (`_DAT_1F800394 & 1`, `0x8003F958..0x8003F9A0`) the emitter
also drops a half nearer than `SZ 0x310`, links it at `(SZ - 0x10) >> 5`, and
adds the entry at `*_DAT_8007BB04 + (SZ >> 5) * 2 + 2` to both corners' `SY`
before the row tests. That table is the overworld's screen-Y curvature
([`renderer.md`](renderer.md#frame-setup--present), `FUN_800271A8`); without
it the far sheets at the top of the frame - retail's band above the ridges -
fail the "both above row `0`" test and are never drawn. The continent's mesh
takes the same table per vertex; a sheet takes one entry at its particle's
depth.

#### Closing the draw order: flat per-primitive terrain depth

Retail compares the fog and the ground once per *primitive*, by
ordering-table bucket: a continent cell in a nearer bucket covers every sheet
linked behind it wherever the two overlap, whatever the per-pixel depths.

**The continent's key.** The walk-view ground is not drawn through the
overworld mesh leaves: it is `FUN_801F89B8` (PROT 0901), `jal`'d from
`0x801F733C` at the end of the decoration sweep `FUN_801F69D8`, one
`POLY_FT4` per map cell. Each column step `RTPT`s two new corners and keeps
the previous step's two `SZ` values in the scratchpad, takes the largest of
the four (`0x801F8DC8..0x801F8E04`), and links the cell at bucket
`(max(SZ) >> 5) + 2` of `*0x1F8003F4` plus `0x30` bytes
(`0x801F8E08..0x801F8E20`) - `(max(SZ) >> 5) + 14`, with no `>> shift`: the
`0x1F8003A4` shift only forms the routine's unused far-bucket pointer
(`0x801F89E8..0x801F89F8`). The fog links at `(SZ - 0x10) >> 5` of the same
base pointer, so the two keys are on one scale. The `gp - 0x2D1` bit-`0x10`
choice between `max(SZ) >> shift` and `AVSZ` that
[`world-map.md`](world-map/render-paths.md#per-slot-delta-vs-scus-sibling) records is the
mesh leaves' (the landmarks'), not the ground's.

```text
ordering table (far -> near is high bucket -> low bucket; low buckets draw last)

  bucket k:   [fog half] [fog half] ... [ground cell] [ground cell]
               linked after the ground, so drawn before it:
               a cell covers every sheet in its own bucket
```

**Ties.** In a walked table, in every bucket holding both a sheet and a cell,
every sheet precedes every cell in the chain - the fog links after the ground,
so a cell covers a sheet in its own bucket. On a walked overworld frame the
continent covers about one percent of the fog's light; the rest of what makes
the haze read as a band above the ridges is the
[5-bit blend](#the-texture-blend-is-5-bit).

## Photosensitivity guard

An engine enhancement, not retail behaviour. Retail koin3 (the casino dance
venue) is the corpus's worst flasher: its entry-ambient tree spawns ~24 live
parts, 21 of them mode-3 CLUT-cell cyclers over the venue palettes (CLUT rows
504-508), and the strobe row's records re-key `v_add` **-256 <-> 0 on
consecutive game ticks** - a full-swing bright/black palette strobe at 15 Hz
cycles on retail hardware (the photosensitivity guideline ceiling is 3 flashes
per second).

The `reduce_flashing` option (default **on**) shapes only the **written
brightness** of each mode-3 cell (`clut_cell_fx::SoftenedCell`): the move-VM
parts always advance retail-exact, and each texel's brightness follows the
running mean of what the cycler writes (an eighth of the way per game tick, by
at most 16 of 255). The first write is the cycler's own, so scene-entry state
is exact, and a held level is reached exactly. Hue and saturation pass through
untouched - the venue's coloured cone sweeps and hue wheels keep their full
motion - and the bright/black strobe settles half lit with a low-amplitude
shimmer. The mean is taken of the texel and not of `v_add`: the kernel clamps
`V`, so the middle of a `-256 <-> 0` swing is black for every texel up to
mid-grey, and the dance floor, pillars and beams would never show.
A drained backlog steps proportionally. Turning the option off restores the
retail-exact steps. The scripted `4C 61` CLUT family needs no guard: its
fades are already ramps and its one-shots are singular event stamps, not
oscillators.

## Port notes

- Walker tables: `legaia_scene_formats::clut_walk::{from_scene_bundle, scene_park_strips}`
  feeding `engine-scene::clut_walk_anim`. VDF packs: `legaia_scene_formats::scene_vdf`.
- Ambient tree: `engine-core::world::ambient` (pool capped at the retail 143,
  op-`0x25` record 0 refused), installed by the scene-entry prologue pre-run
  (`World::pre_run_field_channel_prologues` executing each op-`0x34` sub-3,
  once, at the executing context's position) - the static census
  `engine-field::man_field_scripts::scene_entry_ambient_installs` names the
  same records and is a tool for tests and the `.glb` export, not a second
  installer; render tails
  `engine-field::clut_cell_fx` (mode 3) and `engine-field::vram_scroll`
  (mode 4); morph kernels `scene-formats::vdf_morph` (record walk + delta
  blend), `engine-vm::vdf_morph` (actor lanes + envelope) and
  `engine-core::world::npc_morph`; enhancement pulse `engine-field::vdf_pulse`.
- Fog: `engine-field::fog_particles::FogPool` (cap from the MAN header),
  emitter `engine-field::ambient_emitter::AmbientEmitter`, overworld
  flat bucket depth `engine-field::overworld_draw_order`, 5-bit blend
  `render-kernels::screen_prim::psx_texture_blend`. World draws stand in for BIOS
  `rand()` through `engine-system::rand::bios_rand_shape`. The
  effect-texture pool is underlaid beneath each scene build on unwritten
  cells only. A separate non-retail volumetric ground fog never touches this
  pool ([renderer](renderer/ground-fog.md)).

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
  (field, battle, world map and minigame), the six sentinels at `+0x04..+0x18`
  are the same six pool slots every time (`0x80083D7C` down to `0x80083944`,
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

**Not these readings:** `FUN_801D629C` is not "a per-particle actor" of a
separate template family - it allocates no actor and returns at once - and
the pass draws textured sheets, not line packets (the `0x09` in the packet's
first word is the `POLY_FT4` tag length, and the command byte is `0x2E`). The
`overlay_0896_801d629c.txt` dump at the spawner's VA is a 71-instruction
fragment of another routine (no prologue, `v0` read before any write) and is
not this function. The battle bank loader `FUN_8001FA88` is not a boot loader.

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
