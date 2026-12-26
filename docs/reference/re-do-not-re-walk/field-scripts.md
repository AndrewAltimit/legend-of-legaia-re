# Do not re-walk: Field / locomotion - the field VM, motion VMs and scene scripts

One area of the [falsified RE readings](../re-do-not-re-walk.md) register: what each reading claimed, why it looked right, and what is true instead.

This page covers the opcodes of the field VM and the motion VMs, script flags, and the records of
the MAN (a scene's script file).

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
| `korb3` `P2[2]` softlocks when the player presses the button rapidly through its text boxes | falsified (the film's button presses came at a fixed interval) | Plausible: a press every eight vsyncs leaves the record waiting. Eight is a multiple of the scene's frame of four, so every press comes at the same point of the text pager's cycle and none is read. When the button is pressed while the pager waits for it, the record runs to its end on both sides ([cutscene films](../../tooling/walk-film.md#cutscene-films)). |
| The effect actors of `korb3` `P2[2]` cost `7` hblanks a frame more than the port calculates | falsified (two placed objects cause the difference) | Plausible: the shortfall appears in the actor pass when the cast adds its effect parts. Measured one by one (`retail-exec actor-draws`, film state at vsync `3760`), the seven parts are less than one hblank short. Two objects account for the rest. One was scaled to `0` by its script and still links all `72` of its primitives; the other has a depth-cued colour word. The port gave both the cost of their spawn values ([film pacing](../../subsystems/cutscene/film-pacing-notes.md#the-actor-pass-of-korb3)). |
| Op `0x49` sub-op `8` (`FUN_801F1138`) is a start / confirm menu | falsified (it is the Genesis Tree notice) | Plausible: the tick counts entries, sizes a panel and waits for a face button. The entries are the op's three operands, one of them a Ra-Seru, and `FUN_801E71D0` draws a heading with their names and levels ([sub-op `8`](../../subsystems/script-vm/overlay-0897.md#sub-op-8-the-genesis-tree-notice)). |
| `4C 32` clears `0x80085718..0x80085918`, which is party and inventory state | falsified (disassembly) | Plausible: these are 512 bytes next to the bag. The loop's base is `0x80084140 + 0x1618`, so it clears `0x80085758..0x80085958`, which is the flag bank. The shipped uses are behind dev menus (`rikuroa` P1[13]: "Clear all flags"). |
| Motion-VM ops `0x37` / `0x41` are TranslateY / TranslateX | falsified (one compass-walk routine) | Plausible: each op seems to move an actor along one axis. Both run the same code in the walk routine `FUN_8003774C` (`0x8003789C..0x800379F8`). The direction comes from the table at `0x80073F14[b0 & 7]`, the rate is `0x80` or `0x40`, and the distance is `(b1 & 0x3F) * (4 << sel)`. |
| The scene-entry banner is `FUN_801EE5D4`'s panel script `0x801F32B4` | falsified (the MAN loader spawns it) | Plausible: the actor reads the scene name `_DAT_801C6EA0` right next to the script call. The script is one `op 5` (close every panel) and a terminator, and the actor copies the name into `_DAT_8007B44C` for the save screen. The banner is the `4C E1` balloon that `FUN_8003AEB0` spawns at `0x8003BB40..0x8003BBDC` when system flag `2` is set. |
| `0x800228B0..0x80022B80` is the animation tick's handler for dispatch `5` | falsified (it is the default motion block, which cases 3 and 5 skip) | Plausible: the range follows the chain of dispatch compares. Cases 3 and 5 both branch past it (`beq` to `0x80022B80` at `0x800228A8` / `0x800228B0`), and case 5 is `0x80021FB4..0x800226D8`. A port that follows the reading also runs the block for dispatch 3 whenever `+0x9C` is zero, which retail does not. |
| When op `0x43` fails to acquire an actor, the script skips the op | falsified (it waits and retries) | Plausible: going past the op keeps a script moving. A failed acquire branches to `0x801DEE4C` (`move s8,s4`), which leaves the PC on the op. |
| Op `0x3E` with `op0 < 100` is the field interaction that starts an actor's talk script | falsified (it starts a scripted battle, with the same code as `op0 = 0xFF`) | Plausible: `0x3E` with `op0 >= 100` is a door and `0xFF` a boss fight, so the rest looks like the talk case, and the pointer stored in `sys[+0x94]` looks like a script. The code reads `op0` only at `0x801E06FC` / `0x801E0704`, to separate the door warp. The pointer is a row of the MAN formation table, and the code ends in the reroll and the request for battle mode. None of the ten sites without `0xFF` opens dialogue ([settled](../re-settled-threads/field.md)). |
| P2[5] of `kor5` needs about 17,500 vsyncs to write `0x436` | falsified (it writes 3,336 after `0x464` clears) | Plausible: a probe run waits that long without seeing the write. Its `!464` step counts its own pokes instead of reading the flag. After the battle's reload it therefore pokes the trigger tile again, starts P2[4] a second time over the running P2[5] and locks the player. |
| `4C 86` appears in talk records and installs the reflection when the player presses the button | falsified (it runs before the first wait, at scene entry) | Plausible: the player starts these records, and they are next to talk scripts. All ten uses run before the record's first `0x21`, where the script waits. A run in which only one of three controllers appears is a port bug, not evidence of a button press: the code that steps a channel moved the channel list out while a script ran, so no cross-context id could be resolved. |
| Writing the player's tile directly cannot get the player across the world map, and `kor5`'s P2[4] / P2[5] never spawn | falsified (both work; the writes were made while the player could not move) | Plausible: such writes fail while the player is locked, and a crossing made during the lock is used up, not delayed. A write after the lock ends starts P2[4] at once, and `korb2 -> kor -> korout -> map03 -> doman` can be crossed this way alone. The record that writes `0x6C4` is P2[8], not P2[4] / P2[5]. |
| Motion-VM ops `0x37` / `0x41` chase a target along one axis | falsified (an eight-direction compass walk) | Plausible: each moves the actor toward something, and reading them as one axis gives believable walks. The step comes from the compass table at `0x80073F14`. |
| Field-VM `4C 14` is seven bytes, like every other sub-op of its nibble | falsified (it is eight) | Plausible: outer nibble 1 advances `s8` by seven before it branches, so every sub-op under it seems to have the same width. The `0x14` code at `0x801E0E80` reads `lbu a0,6(s6)` and exits `j 0x801E3624` with `addiu s8,s8,1` in the branch delay slot, so the eighth byte is consumed even when the source id resolves to nothing. With a width of seven, 94 sites in six scenes go out of step. The disassembler decodes eight, so its listings never show the error. The VM has no opcode `0x08`. |
| `4C 87` registers a callback, and both it and `4C 9F` make the script wait until it is called | falsified (both remove actors, and both advance) | Plausible: `FUN_8003CF40` takes an actor list and the address of a handler, as a registration function would. The routine goes through the list and ORs `8` into `+0x10` of every match, which marks the actor for removal, and writes nothing else. The shared exit `0x801E2DC4` has `addiu s8,s8,2` in the call's delay slot, so the PC has already advanced. Fifteen scenes use `4C 9F`, 140 times, and a port that waits on it stops in every one. |
| `4C 9F` and `4C 87` remove actors with the same handler | falsified (the handlers differ) | Plausible: the two ops are the same five instructions. The addresses they form differ: `0x801E2548` forms `LAB_801DA930`, which moves floor heights up and down, and `0x801E2284` forms `0x801E5154`, the tick of the reflection controller. Read as the floor-height handler, `4C 87` would make a scene's removal of a mirror look like a change of floor height. |
| An all-zero op-`0x34` sub-0 operand is a ramp target (fade to black) | falsified (it clears the effect) | Plausible: the op's other operands are an RGB target, so all-zero looks like "target black", a fade-out. The code stores zero to the live-actor cell instead (`sw zero,-0x49d4`) and returns without spawning, so the effect stops at once. A white target under blend 2 also loses an eighth of its duration: a capture reads 57 frames for the word `0x41`. |
| No script writes flag `0x5D6` | falsified (`koin4` `P1[15]` sets it itself) | Plausible: the script survey, a search of native flag helpers, the move-VM ext sub-ops and the motion-VM survey all find nothing. The script survey stops at the record's first `0x1F` text segment, and a raw search for the bytes `D6 05` misses the encoding `55 D6`. After the text come `48` and `55 D6`, and `P2[3]` has the same. The search of native code is still correct. |
| `Insn::extended` is the sub-op of field-VM op `0x43` | falsified (it marks an op that targets another context) | Plausible: the field is set on exactly the instructions that have a sub-op, so a survey that uses it returns a believable list. The value is `0x80`, which means "this op targets another context". The sub-op is `InsnInfo::ActorCtrl`. Counted by sub-op, the family has 311 sites across ten ending scenes. |
| "~270 field-overlay functions have not been dumped" (from the recomp's list of dispatch entries) | falsified (the list does not show missing functions) | [details ↓](#270-undumped-field-overlay-functions-recomp-dispatch-entry-seeds) |
| Scene-bundle type-6 descriptors are "all small placeholders" | falsified (12 are walker tables) | Plausible: most are a 4-byte `count = 0` filler (85 of 97 bundles), and the tables of the three kingdoms look like a special case, "kingdom slot 5". The 80 / 172 / 516-byte type-6 payloads (`garmel`, `dohaty`, the `geremi` / `rayman` / tunnel / `son` / `edson` family) parse as the same CLUT-walk table, installed in the same way for every bundle: the shimmer of water and waterfalls. The `rayman` family has the count-4 form without a MAN, which the strict detector rejects, so find the slot by its type byte ([field-ambient-fx.md](../../subsystems/field-ambient-fx.md#mechanism-1---the-scene-walker-table-bundle-type-6-slot)). |
| Move-VM loop op `0x19` "retires past itself (size 2), loops back to the saved PC" | falsified (the decompiled C has both halves the wrong way round) | Plausible: the decompiled C shows it that way. The raw code (`80023070.txt` `0x800235DC` + the `0x80024150` epilogue) loops while the decremented count has not underflowed, and ends the loop on underflow with size 1. It loops back to saved + 2 (the epilogue adds `a2 = 2` after the PC store); running the `0x18` again would reset the counter forever. jou's 15 cycler instances confirm this on the disc. Likewise ext `0x1E` returns size 4, which the C hides behind a `func_0x801d4a3c()` label call ([move-vm-overlay-ext.md](../../subsystems/move-vm-overlay-ext.md#self-modifying-bytecode-ops-0x04--0x1b--0x1e)). |
| Field-VM op `4C` nE sub-3 "syncs the resolved actor's position to the active camera" | falsified (it copies in the other direction) | Plausible: the end of the handler (`0x801E3178..0x801E31AC`) refreshes the camera-scroll globals, but only when the context is the player's. The main code (`0x801E3108`) copies the position `+0x14/16/18` and facing `+0x26` of the actor named by the operand into the executing context. Scenes use it to rearrange a crowd in the middle of a visit (dolk2 `P2[11]`'s eight `CC <crowd> E3 <day>` pairs). See [script-vm.md](../../subsystems/script-vm/flag-actor-lists.md#mid-visit-npc-re-arrangement-beats-dolk2-market-swap--garmel-boss-staging). |
| Field-VM op `0x43` sub-3..6 is a **sound** register ramp: four target values, a `ticks` duration and a `curve` | falsified on all four counts (it ramps a camera register across a *zone*) | [details below](#op-0x43-sub-36-as-a-timed-sound-register-ramp) |
| `0x801D44CC` is a per-dancer facing script | falsified (it chooses the mesh of a step marker for each animation frame) | Plausible: it runs once per dancer per frame and reads the dancer record, so an update of the facing would fit. It reads the marker actor's `+0x50`, the `clip - 6` value written when the floor pass spawns a step marker, and selects a mesh row from it. Dancers are posed elsewhere. See [`minigame-dance.md`](../../subsystems/minigame-dance.md#the-sprite-part-emit-dispatch). |
| The world-map controller calls `FUN_801D362C` (the move-VM `0x2F` extension dispatcher) directly | falsified (one reference on the disc, in the move VM) | Plausible: the world map animates through the overlay's helpers that the extension sub-ops call, so a direct call would be shorter. The address has one reference on the whole disc, SCUS `0x80023AE0`, inside the move VM's op `0x2F`. The world map reaches the dispatcher only by running a move-VM script. See [`move-vm-overlay-ext.md`](../../subsystems/move-vm-overlay-ext.md#one-caller-and-it-is-ported). |
| Actor `+0x8A` bit 0 enables the scripted motion VM | falsified (it disables it) | Plausible: a per-actor byte tested at the top of a VM tick looks like an enable, and moving actors have a non-zero byte. The test is a `beq` at `0x80038194`, so a zero byte runs the bytecode. The bit controls the early returns for player engaged / actor busy / off map at `0x8003819C..F4`. With the test inverted, every actor without the flag stands still. |
| Motion op `0x06` repeats the pad input | falsified (it wanders within one tile of a home position) | Plausible: the op reads a changing source and writes a direction, as an op that follows the player would. It draws `rand() & 6` and steps within a box of signed 7-bit tile deltas taken from the actor's home at `+0x8C` / `+0x8D`, so the actor never goes further than one tile from where it was placed. |
| Motion op `0x0C` controls a glide | falsified (it fades a tint and a draw mode) | Plausible: the op schedules a two-word ramp on the actor, and the neighbouring ops ramp a position. The words are `+0x74`, the packed RGB tint, and `+0x78`, the draw mode (scheduler kind 3). The speed multiplier the locomotion code reads is `+0x72`, one field away. |
| The scene data uses motion ops `0x0F`, `0x15` and the wander `0x06` | falsified (a count over every MAN finds none) | Plausible: the ops are decoded, dispatched and ported, and a decoded op with a table slot is easily assumed to be used. Over all 573 MAN tail-section-1 variants, `0x0E` appears 215 times in four scenes and `0x13` and `0x16` in one scene each. `0x15` appears zero times, as do `0x00`, `0x06`, `0x0F`, `0x10`..`0x12`, `0x1A`..`0x1F` and `0x20`. No disc data reaches them, so nothing is missing from the port when it does not handle them. |
| Nibble-3 sub-8 and sub-D are one helper that tests the sub-op | falsified (they call different routines) | Plausible: the two sub-ops share the tile arithmetic, and one hook that passes the sub-op byte works for sub-8. Sub-8 is `FUN_801DE3E0`, the camera-zone query. Sub-D is `FUN_800180EC`, which refreshes the walk-region attributes and never touches the camera. |
| The bound of the outer `0x4C` dispatch is tested at `0x801E0C44` | falsified (one instruction later) | Plausible: the `srl v1,s3,4` that forms the nibble is at `0x801E0C44`, the first instruction of the op, and is easily cited for the whole test. The `sltiu v0,v1,0x10` is at `0x801E0C48`, its `beqz` exit goes to the error code of nibble B, and the table base `0x801CEE60` is the `lui`+`addiu` pair at `0x801E0C50`/`54`. |
| The two error branches of `0x4C` start with the same code | falsified (they end with the same code) | Plausible: both print one string through `jal 0x8001A068`, so a shared start looks natural. Each branch forms its own string pointer (`0x801CEC98` for nibble F, `0x801CECAC` for B), and F jumps into B's last three instructions at `0x801E3558`. No scene has a coherent `4C Bx`, and in all 27 occurrences of `4C FF` the decoder is out of step. |
| A cold entry into `conc` in retail runs `P0[34]` / `P0[36]`, which clear flag `0x6DE` | falsified (these are walk-on trigger scripts that a cold entry never reaches) | Plausible: the engine runs them on a fresh entry, and they contain the clear. In a write watch on retail's entry from a memory card, the clears come from the start of `P1[1]` and from the entry script `P1[0]`. `P1[0]`'s per-frame body then sets the flag again every other frame, from a player bounding-box test. A state in which the flag is set therefore only shows where the party stood. |
| Setting a system script's position once at scene load gives the same result as reading the player each time | falsified (installing the script resets the position to the origin) | Plausible: the player does not move during a load, so one read looks enough. Installing the script resets the position of context `0xFB` to the origin (an earlier value survives only in the load-frame run of three opening scenes). Every per-frame `CD F8` box test on the disc would then answer from tile `(-1, -1)`. Retail resolves `0xF8` to the live player at each evaluation. |
| The model operand of `4C D8` is a slot in the global TMD pool, and `balden`'s `99` / `100` / `109` / `110` are simply not in it | falsified (it is a **scene-bank** index) | Plausible: `FUN_801D77F4` reads `DAT_8007C018[slot]` with no adjustment. The op has already added `*(u16 *)0x8007B6F8` at `0x801E2DE0..0x801E2DE8`, and with that all seventeen blocks fit their mesh vertex for vertex. Read as raw slots, `jagaroom` / `garmel` use battle effect models at seven of eight sites. |
| Op `0x42` mode 1 tests a screen mode | falsified (it tests the held pad) | Plausible: `_DAT_8007B850` is among the display globals, and the op's other mode tests a flag. The word is the packed state of held buttons. It is compared `& 0xF000` with a compass table at `0x801F28D0`, and with the face buttons for `op1` `8..11` ([settled](../re-settled-threads/field.md)). |
| Move-VM op `0x13` spawns a render-mode-6 keyframe-mesh child | falsified (it sets draw kind 4) | Plausible: the block the op sets up looks like a child actor. It writes `+0x5A = 2` and `+0x56 = 4`. `+0x56` is the draw kind that `FUN_8001ADA4` switches on (`lhu v0,0x56(s0)` at `0x8001AE60`), and `+0x5A` is the part-tick mode. The `+0x9E` bits then choose the drawing routine (`0x4000` -> `0x8002A5A4`, `0x2000` -> `0x801CFA48`). |
| The offsets listed for the move VM's animation-block stores below `+0xAC` are correct | falsified (for six ops the offsets had been wrapped to 8 bits) | Plausible: each store's displacement looks like an actor offset. Six ops of `FUN_80023070` (`0x13`, `0x1F`, `0x23`, `0x24`, `0x26`, `0x42`) address the block through `s1 = actor + 0x80` (`0x80023088`). An offset wrapped to 8 bits (`0xFC` for `+0xA8`) sends every store below `+0xAC` to a slot that nothing reads. Take the offsets from the `sh` / `sw` stores. |
| For the cut view of `conc2` `P2[12]`, the port's cost of the decoration and ground passes is about ten hblanks too low | falsified (the frame's length was counted from the wrong starting point) | Plausible: on the frame where the text box closes, `retail-exec frame-cost` reads the decoration pass rising `87` to `196` hblanks and the ground `26` to `66`, and the port ran the frame a vsync short. The costs of the passes match retail's. The frame is `522` hblanks from the return of `VSync`, which is past the vblank at `526` hblanks into the pair, so it runs three vsyncs ([settled](../re-settled-threads/field/camera-render.md#threads)). |
| The remaining difference of `uru` `P2[30]` / `[32]` / `[34]` is one actor pass, about eight hblanks short over ten bodies | falsified (every pass is a little short, and the reference state was too high) | Plausible: the busiest scene draws ten bodies, and the model reads below retail there. On states of that scene the tick passes read `46` against `51` hblanks, the actor pass `380` against `384`, the decoration `112` against `114`, the ground `162` against `163.5`. The reference state was saved with the emulator's interpreter core and is `7` hblanks above the films, which hid the difference ([open](../../subsystems/cutscene/film-pacing-notes.md)). |
| `nilboa`'s Delilas intro needs a button press to change the leader | falsified (the script sets the leader's flag) | Plausible: the leader-swap controller `FUN_801D27E0` reacts to Square, and the port's leader stayed whoever walked in. Its state 0 also reacts to the leader's presence flag while a script is running (`0x801D294C..0x801D2990`), and the intro's spawner sets that flag ([settled](../re-settled-threads/field/scripts.md#threads)). |
| When the lag of a cutscene film jumps on one op, that op is the cause | falsified for three jumps (frame cost caused them) | Plausible: the film reads the lag where the record waits, so each jump points at an op. The `95` vsyncs of `noaru` `P2[31]` at `+0xC00` are a `WaitFrames` on frames of `6` vsyncs against the port's `5`. The steps of `bubu2` `P2[2]` are frames at step `3`, in which tinted models draw through the depth-cued routines. |

<a id="op-0x43-sub-36-as-a-timed-sound-register-ramp"></a>

### Op-`0x43` subs 3..6

**The reading.** `FUN_8003C6A4` scales four byte operands `* 0x80 + 0x40` and stores two trailing
halfwords, read as "four targets, a `ticks` duration and a `curve`". The destinations are unnamed
`0x8007Bxxx` globals, and the neighbouring sub-ops do sound work.

**Why it is wrong.** The actor's tick shows what the values are. The descriptor at `&DAT_80074304`
has handler `0x80037018` in its `+8` word, which `FUN_80020DE0` copies to the new actor's `+0x0C`.
That routine uses `+0x88`/`+0xC8` and `+0x8A`/`+0xCA` as a box around the player's position,
`+0x80`/`+0x84` as two endpoints, and `+0x8C` as the width of the store (`1` = `sb`, `2` = `sh`,
`3`/`4` = `sw`). It counts nothing down. To understand such an actor, read both the spawn and the
tick.

**What is true.** The op ramps a camera register across a zone. The byte operands are a tile
rectangle, and the two halfwords are the endpoints. The register is interpolated from the player's
Z as he crosses the zone, in both directions. The four destinations are field camera registers
that the field overlay reads when it builds the camera descriptor: `B60C` pitch, `B610` yaw,
`B614` eye-space Z, `B618` GTE `H`. `_DAT_8007B60C`'s `0x1B8` default is the pitch that
`FUN_80025C24` sets at field entry. Details:
[script-vm.md](../../subsystems/script-vm/opcodes-actor-ctrl.md#0x43-sub-36---the-camera-register-zone-ramp),
[motion-vm.md](../../subsystems/motion-vm.md#fun_80037018-is-not-a-slot-of-this-pool).

<a id="270-undumped-field-overlay-functions-recomp-dispatch-entry-seeds"></a>

### The 270 undumped field-overlay entries

**The reading.** A PSXRecomp capture of the slot-A overlay window, from boot to the first town,
gives ~312 "call targets" in the `0x801CC000+0x29000` range. About 270 of them (~270) are absent
from `ghidra/scripts/funcs/` and [`functions.md`](../functions.md). PROT 0897 would then have a
large number of functions that have not been dumped.

**Why it is wrong.** Compared with the overlay images on the disc and the bytes that were resident
in the captures, the list fails in three ways:

- **They are dispatch entries, not call targets.** The capture records every PC at which the
  recomp's dispatcher starts interpreting. These are indirect-call targets, return addresses
  (after a `jal` + delay slot), PCs resumed after an interrupt (most often in hot loops) and
  `jr`-table case labels. In the resident image only ~1/4 look like call targets; the rest are in
  the middle of a function or a loop.
- **The PC tables cover several overlays; only the byte snapshot belongs to one moment.** PCs
  accumulate over the whole session, so PCs of the title overlay, the cutscene overlay (0970) and
  the menu are mixed with field ones. One source capture's resident bytes match the disc 0897
  image at only ~16% (it was taken while the title overlay was loaded), and dozens of listed PCs
  are inside 0897's data head (debug strings + pointer tables). Two entries marked as already
  known are the cutscene overlay's STR dispatch `FUN_801CEA3C` and the actor-VM jump table
  `0x801CED70`: another overlay's function and a data address.
- **No image has functions there.** A search of all mapped slot-A overlay images and the slot-B
  field library for prologues / static `jal` targets at the listed addresses finds two
  coincidental hits (both in the slot-machine image, which was never resident) and a handful of
  `j`-target labels.

**What is true.** The list does not show missing functions, and there is no gap. To use a list
from a recomp's interpreter dispatcher, first find out which image was resident for each hit (for
example with a `dirty_exec_hot` window limited to one mode). Call an address a new function only
if the image that was resident has a prologue there or a static call to it. The [port-catalog
dashboard](../../tooling/port-catalog.md) shows which 0897 code has not been dumped.

<a id="fun_801dfb10-is-a-scripted-player-turn-state-machine"></a>

### `FUN_801dfb10`

**The reading.** A dump at `0x801DFB10` decodes to a coherent routine: it locks the player's
input, rotates the `+0x16` angle each frame and tests story flag `0xb`. That description of the
behaviour is accurate.

**Why it is wrong.** No routine exists at `0x801DFB10`. The address comes from the
`overlay_0897_xxx_dat` import, whose base is wrong by `+0xE818`. In every image that covers the
printed address, it is inside another function: the fall-through of `bnez v0,0x801dfb28` in the
battle overlay, a branch label in the field overlay, and the delay slot of `jal 0x8003ce64` in the
menu overlay.

**What is true.** The bytes are field (0897) `0x801EE328`, the world-map `ON RULA` travel-art
actor, documented and ported under that address. The `overlay_0896` batch prints the same routine
at `0x801E8B10` (its delta is `+0x5818`). Both wrong addresses resolve to the same real one, which
confirms the correction; see [`phantom-print-index.md`](../../tooling/phantom-print-index.md).

<a id="a-scene-with-no-0x3f-in-its-man-has-no-door"></a>

### Scenes with no `0x3F` in their MAN

**The reading.** Five scenes have no exit. The search of each MAN partition by the chapter-1
frontier ladder finds no `0x3F` in `uru` / `urudre1..3` and nothing in `jouine`, its tile sweep
triggers no transition, and 160 executed record bodies reach no scene change.

**Why it is wrong.** Each of the three methods has a limit that hides the exit:

- `uru`'s `0x3F` is `(2, "MAP03")`, in upper case, and the label test accepts only lower case.
- The others are `0x2DC` (`urudre1`) / `0x124C` (`urudre2`) / `0x2034` (`urudre3`) bytes into
  record bodies, after inline `0x1F` text at which the linear decoder goes out of step. `jouine`'s
  FMV op is at `0x1A8F`.
- The tile sweep stops at 48 distinct gate-1 tiles, while `uru` has 118, with its exit at
  positions 63..66.
- A limit of 24 ticks after each step cannot reach code behind 300+ frames of explicit waits.

**What is true.** All five scenes have exits, listed in the scene's `.PCH` file, and `uru`'s has
been seen working. `jouine` has no `0x3F` because its exit is the hand-over to an FMV, `4C E2 08`,
in the FMV dispatch table. Read the `.PCH` before concluding that a scene has no exit. See [the
uru / mais chain and jouine
exits](../re-settled-threads/field/scenes-assets.md#the-uru-mais-chain-and-jouine-exits).

<a id="field-vm-op-0x45-sub-0xc0-returns-the-operand-s16-as-the-next-pc"></a>

### Field-VM op `0x45` sub `0xC0`

**The reading.** The decompiled C shows the code as "APPLY ... then absolute jump", so the `s16`
operand looks like the next PC.

**Why it is wrong.** Retail's code at `overlay_0897` `0x801DF210` exits `j 0x801E3624` with
`addiu s8, s8, 4` in the delay slot. The `s16` at `operand+1` goes to `FUN_801DE084` as the apply
trigger, in the same call that CONFIGURE makes with its `s16` at `operand+2`. The other sub-ops
advance the same way (`0x40` by `+0x14`, `0x80` by `+2`).

**What is true.** Sub `0xC0` is a four-byte instruction, and the script continues after it. The
field VM stores no absolute PC, so every control-flow field moves with its record, and `man_edit`
may resize a record that contains this op. A port that jumps restarts every record whose trigger
is `0` from byte 0, which makes `urudre2` one-way and disables four `keikoku` records. The reading
would also make the op an `AbsoluteRef`, which cannot be relocated.

<a id="op-0x43-subs-01ab-resume-at-an-operand-s16"></a>

### Op `0x43` subs 0/1/A/B

**The reading.** The op has three `s16` operands, and one looks like a PC at which to resume,
which gives instruction widths of 5 / 9 bytes.

**Why it is wrong.** The sub-op table at `0x801CEDA8` sends subs 0/1/A/B to `0x801DF384`, whose
shared exit `0x801DF5B4` is `j 0x801E3624` / `addiu s8, s8, 8` (plus `+2` at `0x801DF534` for
`sub >= 0xA`).

**What is true.** The three `s16` values are arguments of `FUN_801D25EC`. The `+7` operand of
sub-A/B is negated and becomes the target's Y (`0x801DF524..0x801DF530`). Instruction widths are 8
/ 10 bytes (9 / 11 extended).
