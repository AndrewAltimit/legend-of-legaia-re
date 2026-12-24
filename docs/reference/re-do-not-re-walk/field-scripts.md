# Do not re-walk: Field / locomotion - the field VM, motion VMs and scene scripts

One area of the [falsified RE readings](../re-do-not-re-walk.md) register: what each reading claimed, why it looked right, and what is true instead.

Field-VM and motion-VM opcodes, script flags and MAN records.

## Detailed write-ups

Readings that need more room than a table cell. Every other reading is a row under [Threads](#threads).

- [Op-`0x43` subs 3..6](#op-0x43-subs-36)
- [The 270 undumped field-overlay entries](#the-270-undumped-field-overlay-entries)
- [`FUN_801dfb10`](#fun_801dfb10)
- [Scenes with no `0x3F` in their MAN](#scenes-with-no-0x3f-in-their-man)
- [Field-VM op `0x45` sub `0xC0`](#field-vm-op-0x45-sub-0xc0)
- [Op `0x43` subs 0/1/A/B](#op-0x43-subs-01ab)

## Threads

| Thread | Verdict | Why |
|---|---|---|
| `korb3` `P2[2]` softlocks when its boxes are mashed | falsified (the film's press grid) | Plausible: a press every eight vsyncs leaves the record standing. Eight is a multiple of the scene's frame of four, so every press falls on the same pager phase and none is read. Pressed when the pager waits for the pad, the record runs to its end on both sides ([cutscene films](../../tooling/walk-film.md#cutscene-films)). |
| `korb3` `P2[2]`'s effect actors cost `7` hblanks a frame over the port's price | falsified (two placed objects) | Plausible: the shortfall appears in the actor pass as the cast adds its effect parts. Entry by entry (`retail-exec actor-draws`, film state at vsync `3760`) the seven parts are under one hblank short. An object its script scaled to `0` links all `72` of its primitives, and another holds a depth-cued colour word; both were priced at their spawn values ([film pacing](../../subsystems/cutscene/film-pacing-notes.md#the-actor-pass-of-korb3)). |
| Op `0x49` sub-op `8` (`FUN_801F1138`) is a start / confirm menu | falsified (it is the Genesis Tree notice) | Plausible: the tick counts entries, sizes a panel and waits for a face button. The entries are the op's three operands, one a Ra-Seru, and the painter `FUN_801E71D0` draws a heading and their names and levels ([sub-op `8`](../../subsystems/script-vm/overlay-0897.md#sub-op-8-the-genesis-tree-notice)). |
| `4C 32` clears `0x80085718..0x80085918`, party and inventory state | falsified (disassembly) | Plausible: 512 bytes beside the bag. The loop base is `0x80084140 + 0x1618`, so it clears `0x80085758..0x80085958`, the flag bank exactly; the shipped sites sit behind dev pickers (`rikuroa` P1[13]: "Clear all flags"). |
| Motion-VM ops `0x37` / `0x41` are TranslateY / TranslateX | falsified (one compass-walk arm) | Plausible: two ops that each move an actor along one axis. Both land in one arm of the walk kernel `FUN_8003774C` (`0x8003789C..0x800379F8`): the axis pair comes from the table at `0x80073F14[b0 & 7]`, the rate is `0x80` or `0x40`, and the budget is `(b1 & 0x3F) * (4 << sel)`. |
| The entry banner is `FUN_801EE5D4`'s panel script `0x801F32B4` | falsified (the MAN loader spawns it) | Plausible: the actor reads the scene name `_DAT_801C6EA0` right beside the script call. The script is one `op 5` (close every panel) and a terminator; the actor copies the name into `_DAT_8007B44C` for the save screen. The banner is the `4C E1` balloon `FUN_8003AEB0` spawns at `0x8003BB40..0x8003BBDC`, armed by system flag `2`. |
| `0x800228B0..0x80022B80` is the anim tick's dispatch-`5` handler | falsified (it is the default motion block that arms 3 and 5 skip) | Plausible: the range follows the dispatch compare ladder. Arms 3 and 5 both branch past it (`beq` to `0x80022B80` at `0x800228A8` / `0x800228B0`); arm 5 is `0x80021FB4..0x800226D8`. The handler reading also runs the block for dispatch 3 whenever `+0x9C` is zero, which retail does not. |
| A failed op-`0x43` acquire skips the op | falsified (it waits and retries) | Plausible: advancing past the op keeps a script moving. A failed acquire branches to `0x801DEE4C` (`move s8,s4`), leaving the PC on the op. |
| Op `0x3E` with `op0 < 100` is the field interact that arms an actor's interaction script | falsified (it installs a scripted battle, the same body as `op0 = 0xFF`) | Plausible: `0x3E` with `op0 >= 100` is a door and `0xFF` a boss fight, so the rest looks like the talk case, and the pointer stored in `sys[+0x94]` looks like a script. The arm reads `op0` only at `0x801E06FC` / `0x801E0704` to fork off the door-warp; the pointer is a MAN formation-table row, and the body ends in the reroll and the battle mode request. None of the ten non-`0xFF` sites opens dialogue ([settled](../re-settled-threads/field.md)). |
| `kor5`'s P2[5] needs about 17,500 vsyncs to write `0x436` | falsified (3,336 after `0x464` clears) | Plausible: a probe run stalls that long without the write. Its `!464` leg counts its own pokes rather than reading the flag, so after the battle's reload it pokes the trigger tile again, re-dispatches P2[4] over the running P2[5] and locks the player. |
| `4C 86` sites are talk records that install the mirror on an interact press | falsified (they install from the spawn prologue at scene entry) | Plausible: the records are player-raised and sit next to talk scripts. All ten sites run before the record's first `0x21` park. A run seating only one of three controllers is a port defect (a channel stepper that moves the channel list out while a script runs resolves every cross-context id to nothing), not evidence of a press. |
| A tile poke cannot cross the world map, and `kor5`'s P2[4] / P2[5] never spawn | falsified (both walk; the pokes landed during the movement lock) | Plausible: pokes fail while the player is locked; a crossing under the lock is consumed, not deferred. A poke after the lock clears dispatches P2[4] at once, and `korb2 -> kor -> korout -> map03 -> doman` crosses by pokes alone. The `0x6C4` writer is P2[8], not P2[4] / P2[5]. |
| Motion-VM ops `0x37` / `0x41` chase a target along one axis | falsified (an eight-direction compass walk) | Plausible: each moves the actor toward something, and a one-axis reading gives plausible walks. The step comes from the compass table at `0x80073F14`. |
| Field-VM `4C 14` is seven bytes, like every other sub-op of its nibble | falsified (it is eight) | Plausible: outer nibble 1 advances `s8` by seven in its own prologue, so every arm under it looks fixed-width. The `0x14` arm at `0x801E0E80` reads `lbu a0,6(s6)` and exits `j 0x801E3624` with `addiu s8,s8,1` in the branch delay slot, so the eighth byte is consumed even when the source id resolves to nothing. A seven-byte executor desyncs 94 sites in six scenes (the disassembler decodes eight, so listings never show it), and the VM has no arm for opcode `0x08`. |
| `4C 87` registers a callback, and both it and `4C 9F` park the script until it fires | falsified (both retire, both advance) | Plausible: `FUN_8003CF40` takes an actor list and a handler VA, the shape of a registration API. The routine walks the list and ORs `8` into `+0x10` on every match - a retire sweep that writes nothing else - and the shared exit `0x801E2DC4` carries `addiu s8,s8,2` in the call's delay slot, so the advance has already run. Fifteen scenes issue `4C 9F`, 140 times; a parked reading strands every one. |
| `4C 9F` and `4C 87` sweep the same handler | falsified (they sweep different ones) | Plausible: the two arms are the same five instructions. The VA each forms differs - `0x801E2548` forms `LAB_801DA930`, the floor-height-ladder oscillator, and `0x801E2284` forms `0x801E5154`, the reflection controller's tick. Reading `4C 87` as a ladder retire attributes a scene's mirror teardown to an elevation LUT. |
| An all-zero op-`0x34` sub-0 operand is a ramp target (fade to black) | falsified (it clears the effect) | Plausible: the arm's other operands are an RGB target, so all-zero reads as "target black" - a fade-out. The arm stores zero to the live-actor cell instead (`sw zero,-0x49d4`) and leaves without spawning, so the beat ends rather than ramping. A white target under blend 2 also loses an eighth of its duration: a capture reads 57 frames for the word `0x41`. |
| Flag `0x5D6` has no script writer | falsified (`koin4` `P1[15]` self-latches it) | Plausible: the script census, a native flag-helper sweep, the move-VM ext sub-ops and the motion-VM census all return clean. The census walk stops at the record's first `0x1F` text segment, and a raw scan for the bytes `D6 05` misses the encoding `55 D6`. Behind the text sit `48` and `55 D6`, with a `P2[3]` twin. The native negative stands. |
| `Insn::extended` carries the field VM's op-`0x43` sub-op | falsified (it is a cross-context target marker) | Plausible: the field is set on exactly the instructions with a sub-op, so a census keyed on it returns a plausible site list. The value is `0x80`, a marker meaning "this op targets another context"; the sub-op is `InsnInfo::ActorCtrl`. Counted by sub-op the family has 311 sites across ten ending scenes. |
| "~270 undumped field-overlay functions" (recomp dispatch-entry seed list) | falsified (not a function inventory gap) | [details ↓](#270-undumped-field-overlay-functions-recomp-dispatch-entry-seeds) |
| Scene-bundle type-6 descriptors are "all small placeholders" | falsified (12 are walker tables) | Plausible: the modal slot is a 4-byte `count = 0` filler (85 of 97 bundles), and the three kingdom tables read as a "kingdom slot 5" special case. The 80 / 172 / 516-byte type-6 payloads (`garmel`, `dohaty`, the `geremi` / `rayman` / tunnel / `son` / `edson` family) parse as the same CLUT-walk table, installed identically for every bundle - the water / waterfall shimmer. The `rayman`-family carrier is the count-4 MAN-less variant the strict detector rejects; resolve by type byte ([field-ambient-fx.md](../../subsystems/field-ambient-fx.md#mechanism-1---the-scene-walker-table-bundle-type-6-slot)). |
| Move-VM loop op `0x19` "retires past itself (size 2), loops back to the saved PC" | falsified (both halves inverted by the C rendering) | Plausible: the decompiled C renders it that way. The raw arm (`80023070.txt` `0x800235DC` + the `0x80024150` epilogue) loops while the decremented count has not underflowed, retires on underflow with size 1, and loops back to saved + 2 (the epilogue adds `a2 = 2` after the PC store) - re-running the `0x18` would re-seed the counter forever. jou's 15-instance cycler fan-out is the disc witness. Likewise ext `0x1E` returns size 4, hidden behind a `func_0x801d4a3c()` label-call return ([move-vm-overlay-ext.md](../../subsystems/move-vm-overlay-ext.md#self-modifying-bytecode-ops-0x04--0x1b--0x1e)). |
| Field-VM op `4C` nE sub-3 "syncs the resolved actor's position to the active camera" | falsified (copy direction inverted) | Plausible: the handler tail (`0x801E3178..0x801E31AC`) refreshes the camera-scroll globals, but only as a player-ctx side path. The op body (`0x801E3108`) copies the operand-resolved actor's `+0x14/16/18` position and `+0x26` facing into the executing ctx - the seat primitive of every mid-visit crowd swap (dolk2 `P2[11]`'s eight `CC <crowd> E3 <day>` pairs). See [script-vm.md](../../subsystems/script-vm/flag-actor-lists.md#mid-visit-npc-re-arrangement-beats-dolk2-market-swap--garmel-boss-staging). |
| Field-VM op `0x43` sub-3..6 is a **sound** register ramp: four target values, a `ticks` duration and a `curve` | falsified on all four counts (it is a camera-register *zone* ramp) | [details below](#op-0x43-sub-36-as-a-timed-sound-register-ramp) |
| `0x801D44CC` is a per-dancer facing script | falsified (it is the step-marker mesh flipbook) | Plausible: it runs once per dancer per frame and reads the dancer record, so a facing update fits. It indexes the marker actor's `+0x50` - the `clip - 6` value the floor pass stamps when it spawns a step marker - and selects a mesh row from it. Dancers are posed elsewhere. See [`minigame-dance.md`](../../subsystems/minigame-dance.md#the-sprite-part-emit-dispatch). |
| The world-map controller calls `FUN_801D362C` (the move-VM `0x2F` extension dispatcher) directly | falsified (one reference disc-wide, and it is the move VM's own arm) | Plausible: the world map animates through the overlay-resident helpers the extension sub-ops wrap, so a direct call is a short path. The address has one reference on the whole disc - SCUS `0x80023AE0`, inside the move VM's op-`0x2F` arm. The world map reaches the dispatcher only by running a move-VM script. See [`move-vm-overlay-ext.md`](../../subsystems/move-vm-overlay-ext.md#one-caller-and-it-is-ported). |
| Actor `+0x8A` bit 0 enables the scripted motion VM | falsified (it suppresses it) | Plausible: a per-actor byte tested at the top of a VM tick reads as an enable, and moving actors carry a non-zero byte. The gate is a `beq` at `0x80038194`, so a zero byte runs the bytecode; the bit gates the player-engaged / actor-busy / off-map early returns at `0x8003819C..F4`. The inverted polarity makes every un-flagged actor inert instead of ordinary. |
| Motion op `0x06` echoes the pad | falsified (a home-relative one-tile wander) | Plausible: the arm reads a live input-shaped source and writes a direction, a follow-the-player op's shape. It draws `rand() & 6` and steps within a box of signed 7-bit tile deltas taken from the actor's home at `+0x8C` / `+0x8D`, so it never leaves one tile of where it was placed. |
| Motion op `0x0C` is a glide channel | falsified (it fades a tint and a draw mode) | Plausible: the op schedules a two-word ramp on the actor, and the neighbouring ops ramp position. The words are `+0x74`, the packed RGB tint, and `+0x78`, the draw mode - scheduler kind 3. The speed multiplier the locomotion code reads is `+0x72`, one field away. |
| Motion ops `0x0F`, `0x15` and the wander `0x06` have authored carriers | falsified (a census over every MAN finds none) | Plausible: the ops are decoded, dispatched and ported, and a decoded op with a table slot reads as used. Over all 573 MAN tail-section-1 variants, `0x0E` appears 215 times in four scenes and `0x13` and `0x16` in one scene each; `0x15` appears zero times, as do `0x00`, `0x06`, `0x0F`, `0x10`..`0x12`, `0x1A`..`0x1F` and `0x20`. No disc data reaches them, so a missing consumer is not a port gap. |
| Nibble-3 sub-8 and sub-D are one helper with a sub-op discriminator | falsified (they call different routines) | Plausible: the two arms share the tile arithmetic exactly, and one host hook keyed on the sub-op byte is right for sub-8. Sub-8 is `FUN_801DE3E0`, the camera-zone query; sub-D is `FUN_800180EC`, the walk-region attribute refresh, which never touches the camera. |
| The `0x4C` outer dispatch bound is tested at `0x801E0C44` | falsified (one instruction later) | Plausible: the `srl v1,s3,4` that forms the nibble is at `0x801E0C44`, and a reader citing the arm's first instruction lands there. The `sltiu v0,v1,0x10` is at `0x801E0C48`, its `beqz` exit lands on the nibble-B error arm, and the table base `0x801CEE60` is the `lui`+`addiu` pair at `0x801E0C50`/`54`. |
| The two `0x4C` error arms share a preamble | falsified (a tail) | Plausible: both print one string through `jal 0x8001A068`, so a shared head looks natural. Each arm forms its own string pointer (`0x801CEC98` for nibble F, `0x801CECAC` for B) and F jumps into B's last three instructions at `0x801E3558`. No scene carries a coherent `4C Bx`; the 27 `4C FF` totals are all decode-desynced. |
| Retail's cold entry into `conc` runs `P0[34]` / `P0[36]`, whose body clears flag `0x6DE` | falsified (those are walk-on trigger scripts a cold entry never reaches) | Plausible: a fresh engine entry executes them and the clear is in their bodies. A write watch across retail's card-boot entry sees the clears come from `P1[1]`'s spawn prologue and the `P1[0]` entry script, and then `P1[0]`'s per-frame body re-SETs the flag every other frame from a player bounding-box test - so a state holding it set says where the party stood. |
| Seeding a system script's position anchor once at scene load is equivalent to reading the player each time | falsified (the script install resets it to the origin) | Plausible: the player does not move during a load, so one seed looks enough. The script install resets the ctx-`0xFB` context's anchor to the origin (a seed survives only in three opening scenes' load-frame pre-run), so with a one-time seed every per-frame `CD F8` box test disc-wide answers from tile `(-1, -1)`. Retail resolves `0xF8` to the live player on each evaluation. |
| `4C D8`'s model operand is a slot in the global TMD pool, and `balden`'s `99` / `100` / `109` / `110` are simply not in it | falsified (it is a **scene-bank** index) | Plausible: `FUN_801D77F4` reads `DAT_8007C018[slot]` with no adjustment. The op's arm has already added `*(u16 *)0x8007B6F8` at `0x801E2DE0..0x801E2DE8`, and read that way all seventeen blocks fit their mesh vertex for vertex. Read as raw slots, `jagaroom` / `garmel` bind battle effect models on seven of eight sites. |
| Op `0x42` mode 1 tests a screen mode | falsified (it tests the held pad) | Plausible: `_DAT_8007B850` sits among the display globals and the op's other mode tests a flag. It is the packed held pad, compared `& 0xF000` against a compass table at `0x801F28D0` and against the face buttons for `op1` `8..11` ([settled](../re-settled-threads/field.md)). |
| Move-VM op `0x13` spawns a render-mode-6 keyframe-mesh child | falsified (it sets draw kind 4) | Plausible: the op stages a child-looking block. It writes `+0x5A = 2` and `+0x56 = 4`; `+0x56` is the draw kind `FUN_8001ADA4` switches on (`lhu v0,0x56(s0)` at `0x8001AE60`), and `+0x5A` the part-tick mode. The `+0x9E` bits then pick the emitter (`0x4000` -> `0x8002A5A4`, `0x2000` -> `0x801CFA48`). |
| The move-VM's anim-block stores below `+0xAC` land where their offsets say | falsified (six arms wrapped their offsets to 8 bits) | Plausible: each store's displacement reads as an actor offset. Six arms of `FUN_80023070` (`0x13`, `0x1F`, `0x23`, `0x24`, `0x26`, `0x42`) address the block through `s1 = actor + 0x80` (`0x80023088`); an offset wrapped to 8 bits (`0xFC` for `+0xA8`) sends every store below `+0xAC` to a slot nothing reads. Take the offsets from the `sh` / `sw` stores. |
| `conc2` `P2[12]`'s cut view is priced about ten hblanks low in its decoration and ground passes | falsified (the frame's length was counted from the wrong edge) | Plausible: `retail-exec frame-cost` reads the decoration pass rising `87` to `196` hblanks and the ground `26` to `66` on the frame the box collapses, and the port ran the frame a vsync short. The passes price to retail's; the frame is `522` hblanks from the `VSync` return, which is past the vblank `526` hblanks into the pair, so it runs three vsyncs ([settled](../re-settled-threads/field/camera-render.md#threads)). |
| `uru` `P2[30]` / `[32]` / `[34]`'s residual is one actor pass, about eight hblanks short over ten bodies | falsified (every pass is a little short, under a biased anchor) | Plausible: the heavy beat draws ten bodies and the model reads under retail there. On states of the beat the tick passes read `46` against `51` hblanks, the actor pass `380` against `384`, the decoration `112` against `114`, the ground `162` against `163.5`; the anchor state, saved on the interpreter core, is `7` hblanks over the films and hid it ([open](../../subsystems/cutscene/film-pacing-notes.md)). |
| `nilboa`'s Delilas intro needs a press to swap the leader | falsified (the script raises the leader's flag) | Plausible: the swap controller `FUN_801D27E0` answers a Square edge, and the port's leader stayed whoever walked in. Its state-0 arm also fires on the leader's presence flag under a stepping script (`0x801D294C..0x801D2990`), which the intro's spawner sets ([settled](../re-settled-threads/field/scripts.md#threads)). |
| A lag that jumps on one op of a cutscene film is that op | falsified for three jumps (they were frame cost) | Plausible: the film reads the lag at the record's stops, so a jump names an op. `noaru` `P2[31]`'s `95` vsyncs at `+0xC00` are a `WaitFrames` on frames of `6` vsyncs against the port's `5`, and `bubu2` `P2[2]`'s steps are frames at step `3` where tinted models draw through the depth-cued leaves. |

<a id="op-0x43-sub-36-as-a-timed-sound-register-ramp"></a>

### Op-`0x43` subs 3..6

**The reading.** `FUN_8003C6A4` scales four byte operands `* 0x80 + 0x40` and stores two
trailing halfwords - "four targets, a `ticks` duration and a `curve`". The destinations are unnamed
`0x8007Bxxx` globals and the op's sub-dispatcher neighbours do sound work.

**Why it is wrong.** The tick decides it. The descriptor at `&DAT_80074304` carries handler
`0x80037018` in its `+8` word, which `FUN_80020DE0` copies to the new actor's `+0x0C`. That routine
reads `+0x88`/`+0xC8` and `+0x8A`/`+0xCA` as an AABB over the player's position, `+0x80`/`+0x84` as
two endpoints, and `+0x8C` as the destination store width (`1` = `sb`, `2` = `sh`, `3`/`4` = `sw`).
Nothing counts down. The spawn and the tick are two halves of one actor.

**What is true.** It is a camera-register zone ramp: the byte operands are a tile rectangle, the two
halfwords are the ramp's endpoints, and the register lerps on the player's Z as he crosses the zone
(and back when he returns). The four destinations are field camera-configuration registers the
field-overlay camera composer reads into the camera descriptor: `B60C` pitch, `B610` yaw, `B614`
eye-space Z, `B618` GTE `H`; `_DAT_8007B60C`'s `0x1B8` default is the pitch `FUN_80025C24` seeds at
field entry. Details:
[script-vm.md](../../subsystems/script-vm/opcodes-actor-ctrl.md#0x43-sub-36---the-camera-register-zone-ramp),
[motion-vm.md](../../subsystems/motion-vm.md#fun_80037018-is-not-a-slot-of-this-pool).

<a id="270-undumped-field-overlay-functions-recomp-dispatch-entry-seeds"></a>

### The 270 undumped field-overlay entries

**The reading.** A PSXRecomp runtime capture of the slot-A overlay window over a boot-to-town
session yields ~312 "call targets" in the `0x801CC000+0x29000` band, ~270 of them absent from
`ghidra/scripts/funcs/` and [`functions.md`](../functions.md) - a large undumped-function backlog for
PROT 0897.

**Why it is wrong.** Triaged against the disc overlay images and the captures' own resident bytes,
the premise fails three ways:

- **They are dispatch entries, not call targets.** The capture records every PC where the recomp's
  dispatcher enters interpretation: indirect-call targets, return sites (after a `jal` + delay
  slot), interrupt-resume PCs (weighted by hot loops) and `jr`-table case labels. Only ~1/4 are
  call-shaped against the resident image; the rest sit mid-function or mid-loop.
- **The PC tables span overlay generations; only the byte snapshot is coherent.** PCs accumulate
  over the whole session, mixing title-overlay, cutscene-overlay (0970) and menu PCs with field
  ones. One source capture's resident bytes match
  the disc 0897 image at only ~16% (a title-era occupant); dozens of listed PCs land inside 0897's
  data head (debug strings + pointer tables); and two entries marked as already known resolve to the
  cutscene overlay's STR dispatch `FUN_801CEA3C` and the actor-VM jump table `0x801CED70` - another
  overlay's function and a data address.
- **No image claims them as functions.** A sweep of all mapped slot-A overlay images plus the slot-B
  field library for prologues / static `jal` targets at the listed addresses yields two coincidental
  hits (both in the never-resident slot-machine image) and a handful of `j`-target labels.

**What is true.** The list is not a function inventory and the gap does not exist. A seed list from
a recomp's interpreter dispatcher needs per-hit resident-image resolution (for example a
mode-gated `dirty_exec_hot` window) before any identity claim, and a "new function" claim needs a
prologue or a static-call witness in the image that was resident. The undumped-code question for
0897 is answered by the [port-catalog dashboard](../../tooling/port-catalog.md).

<a id="fun_801dfb10-is-a-scripted-player-turn-state-machine"></a>

### `FUN_801dfb10`

**The reading.** A dump at `0x801DFB10` decodes to a coherent routine - a player-input lock, a
per-frame `+0x16` angle rotation, a story-flag `0xb` gate - and the behaviour it describes is
accurate.

**Why it is wrong.** No routine exists at `0x801DFB10`. The address is a phantom of the
`overlay_0897_xxx_dat` import's `+0xE818` base error. The printed VA is interior in every image
that covers it: the fall-through of `bnez v0,0x801dfb28` in the battle overlay, a branch label in
the field overlay, and the delay slot of `jal 0x8003ce64` in the menu overlay.

**What is true.** The bytes are field (0897) `0x801EE328`, the world-map `ON RULA` travel-art
actor, documented and ported under that VA. The `overlay_0896` batch prints the same routine at
`0x801E8B10` (its `+0x5818` delta), and the two phantoms resolving to one VA is the check that pins
it - see [`phantom-print-index.md`](../../tooling/phantom-print-index.md).

<a id="a-scene-with-no-0x3f-in-its-man-has-no-door"></a>

### Scenes with no `0x3F` in their MAN

**The reading.** The chapter-1 frontier ladder's per-partition walk finds no `0x3F` in `uru` /
`urudre1..3` and nothing in `jouine`, its tile sweep fires no transition, and 160 executed record
bodies reach no scene change. Three instruments agree that the five scenes are sealed.

**Why it is wrong.** Each instrument is right only about what it measures:

- `uru`'s `0x3F` is `(2, "MAP03")`, upper-case, which a lower-case-only label gate rejects.
- The others sit `0x2DC` (`urudre1`) / `0x124C` (`urudre2`) / `0x2034` (`urudre3`) bytes into record
  bodies, past inline `0x1F` text the fall-through walk desyncs on; `jouine`'s FMV op is at `0x1A8F`.
- The tile sweep stops at 48 deduped gate-1 tiles, while `uru` carries 118 with its exit band at
  positions 63..66.
- A 24-tick post-step budget cannot reach a tail behind 300+ frames of explicit waits.

**What is true.** All five scenes have exits, carried by the scene's `.PCH` sidecar; `uru`'s fires
live. `jouine` has no `0x3F` because its exit is the FMV hand-off `4C E2 08`, on the FMV dispatch
table. Ask the `.PCH` before calling a scene sealed. See
[the uru / mais chain and jouine exits](../re-settled-threads/field/scenes-assets.md#the-uru-mais-chain-and-jouine-exits).

<a id="field-vm-op-0x45-sub-0xc0-returns-the-operand-s16-as-the-next-pc"></a>

### Field-VM op `0x45` sub `0xC0`

**The reading.** The decompiled C renders the arm as "APPLY ... then absolute jump": the `s16`
operand looks like the next PC.

**Why it is wrong.** Retail's arm at `overlay_0897` `0x801DF210` exits `j 0x801E3624` with
`addiu s8, s8, 4` in the delay slot, and the `s16` at `operand+1` goes to `FUN_801DE084` as the
apply trigger - the same call the CONFIGURE arm makes with its `s16` at `operand+2`. The sibling
arms advance the same way (`0x40` by `+0x14`, `0x80` by `+2`).

**What is true.** Sub `0xC0` is a four-byte instruction that falls through. The field VM stores no
absolute PC, so every control-flow field shifts with its record and `man_edit` may resize a record
containing this op. The jump reading restarts every record whose trigger is `0` from byte 0 (making
`urudre2` one-way and four `keikoku` records inert) and makes the op an unrelocatable `AbsoluteRef`.

<a id="op-0x43-subs-01ab-resume-at-an-operand-s16"></a>

### Op `0x43` subs 0/1/A/B

**The reading.** The arm carries three `s16` operands, and one reads as a resume PC, giving
instruction widths of 5 / 9 bytes.

**Why it is wrong.** The sub table at `0x801CEDA8` vectors subs 0/1/A/B to `0x801DF384`, whose
shared exit `0x801DF5B4` is `j 0x801E3624` / `addiu s8, s8, 8` (plus `+2` at `0x801DF534` for
`sub >= 0xA`).

**What is true.** The three `s16`s are `FUN_801D25EC` arguments; the sub-A/B `+7` is negated into
the target's Y (`0x801DF524..0x801DF530`). Instruction widths are 8 / 10 bytes (9 / 11 extended).
