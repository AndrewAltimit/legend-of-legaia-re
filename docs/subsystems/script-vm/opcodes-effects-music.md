# Field script VM: opcodes 0x22..0x36

Part of [the field script VM](../script-vm.md): control flow, flag triplets, `EFFECT`, `BGM`, `SOUND_CUE` and the stream gate.

## Shared NOP cluster

| Op | Encoding | Effect |
|---|---|---|
| 0x21 / 0x24 / 0x25 / 0x48 | 1 byte | PC += 1. Four opcode bytes share one handler. |

The dispatcher does nothing with them, but the *runners* read three of the
four as markers: an executed `0x21` ends the slice and the engagement, and a
record whose first opcode is `0x24` / `0x25` gets its spawn section pre-run at
scene load ([per-frame scheduling](scheduling.md)). `0x48` has no
marker role on this page's evidence; the dialog-end classifier steps over it
like `0x24` / `0x25`.

## 0x22-0x26 (action / control flow)

| Op | Mnemonic | Encoding | Effect |
|---|---|---|---|
| 0x22 | `EXEC_MOVE` | `[22, move_id]` | Schedule move-table playback on the current ctx. Sets `ctx[+0x5C] = move_id`, `ctx[+0x5E] = 0xFFFE`, then calls `func_0x800204F8(ctx)` - the **clip driver** that binds clip `move_id` from the scene's ANM clip bank (`_DAT_8007B888`, retail's "MOVE" buffer; [`mdt.md`](../../formats/mdt.md), [`anm.md`](../../formats/anm.md#binding-a-clip)), not move-VM bytecode. Player path has special cases around `+0x10` bit 0x1000000 (move chaining) and `move_id == 99` (auto-cancel). |
| 0x23 | `MOVE_TO` | `[23, x_byte, z_byte]` | Teleport ctx to grid position. World coords: `(b & 0x7F) * 0x80 + 0x40`, plus 0x40 if high bit set. Any context then takes the floor sample `FUN_80019278` into `+0x16` unless `+0x10` carries `0x20000000`, when it carries `0x20200` or the per-scene MAN flag `_DAT_8007B6A8` is set (`0x801DEC28..0x801DEC68`, `dispatch_leaves::op23_refloors`). The player path is the context the player pointer `_DAT_8007C364` names (an identity compare, `0x801DEC7C`), and it calls `func_0x80017EC8` (camera/scroll) and writes no tile bytes. NPC path stores the two tile bytes (`& 0x7F`) at `+0x8C/+0x8D` and zeroes `+0x8B`, calls `FUN_801D81E0` and `FUN_801D79E8` (the per-actor visibility cull, [motion-vm.md](../motion-vm.md)). PC += 3. |
| 0x26 | `JMP_REL` | `[26, lo, hi]` | Relative jump: `PC = pc_offset + 1 + (lo + hi*0x100)`. Unconditional. |

## 0x2B-0x33 (flag manipulation triplets)

The cleanest group - three separate 1-bit-flag banks each with set / clear / test+skip:

| Op | Mnemonic | Encoding | Effect |
|---|---|---|---|
| 0x2B | `LFLAG_SET` | `[2B, bit]` | `ctx[+0x62] \|= 1 << (bit & 0x1F)`. Per-script local flag bank (16 bits): the shift is a 32-bit `sllv` stored with `sh`, so a bit of 16 or more sets nothing. |
| 0x2C | `LFLAG_CLR` | `[2C, bit]` | `ctx[+0x62] &= ~(1 << (bit & 0x1F))`. A bit of 16 or more clears nothing. |
| 0x2D | `LFLAG_TST` | `[2D, bit]` | If `ctx[+0x62] & (1 << bit)` is 0, return `pc_offset` (halt); else continue. A bit of 16 or more always reads clear. |
| 0x2E | `GFLAG_SET` | `[2E, bit]` | `_DAT_1F800394 \|= 1 << (bit & 0x1F)`. Shared flag word (32 bits, in PSX scratchpad). |
| 0x2F | `GFLAG_CLR` | `[2F, bit]` | `_DAT_1F800394 &= ~(1 << (bit & 0x1F))`. |
| 0x30 | `GFLAG_TST` | `[30, bit]` | Busy-wait with `0x33`'s polarity: hold the PC while `_DAT_1F800394 & (1 << bit)` is set, advance once it is clear (`0x801DEE14` loads the word and joins `0x33`'s test at `0x801DEE3C`). |
| 0x31 | `CFLAG_SET` | `[31, bit]` | `ctx[+0x10] \|= 1 << (bit & 0x1F)`. Ctx flag word (32 bits). Bit 8 (engage) is stored like the rest (`0x801DEDB0`), and the arm then also copies `ctx[+0x26] → ctx[+0x5A]`. |
| 0x32 | `CFLAG_CLR` | `[32, bit]` | `ctx[+0x10] &= ~(1 << (bit & 0x1F))`. The bit-0x400 form is the only opcode that bypasses the dispatch-prelude halt check on extended opcodes. |
| 0x33 | `CFLAG_TST` | `[33, bit]` | Busy-wait: hold the PC while `ctx[+0x10] & (1 << bit)` is set, advance once it is clear (`0x801DEE2C..0x801DEE54`: `s8 += 2`, `beq` on a zero mask takes it, a set bit restores the entry PC `s4`). |

The three banks line up with conventional event-script roles:
- **`ctx[+0x62]`** - per-script local flags (sub-routine state, conditional dialog branches).
- **`_DAT_1F800394`** - state shared by every script and the engine (PSX scratchpad means cheap to access). It is not part of a save, so it holds no story progress; that is the [flag bank](flag-bank.md).
- **`ctx[+0x10]`** - script context flags (halt state, move-chain state, render-gate state).

<a id="0x2d-is-a-spin-not-an-end"></a>

### `0x2D` as a wait

`ctx[+0x62]` is also the **clip-control
word** the actor tick `FUN_800204F8` reads (hold / clamp / reverse / end /
restart - the bit table is in
[`field-locomotion/object-records.md`](../field-locomotion/object-records.md#the-door-swing-how-a-bind-script-drives-the-clip)),
and bit `8` (`0x0100`) is the "end" flag that tick *latches* when a clip cursor
reaches an end. So the recurring triple

```text
A2 <target> <clip>   ; SET_ANIM on the target actor
AC <target> 08       ; clear the end latch
AD <target> 08       ; spin here until the tick sets it again
```

is "play it, and wait for it". The dispatcher returns at that PC every frame
and the caller re-enters (`FUN_80039B7C` for a dialog record,
`FUN_80021DF4`'s list walk for a live actor) until the latch lands - the
return is a yield, and a host that reads it as "this script is finished"
truncates every scripted gesture beat at its first wait. Doors and cupboards
reach the latch through the prop's own `PropAnim` tick; an NPC conversation
poking the **player** channel (`0xF8`) needs the player's clip player to be
the one that latches (`engine-field::inline_dialogue`, and see
[`inn.md`](../inn.md#the-trigger-the-pickers-own-jump-table) for the flow this
gates).

## 0x34-0x36 (effects, music, scene transitions)

These are sub-dispatchers - the operand byte selects a sub-command.

### 0x34 EFFECT (nibble-dispatched)

`op0 >> 4` selects sub-op:

| Sub | Encoding | Effect |
|---|---|---|
| 0 | `[34, op0, r, g, b, intensity_lo, intensity_hi]` (7 bytes) | Effect-global colour + intensity setup. Rewrites `_DAT_8007BCCC..BCE0` colour-mode globals. Fade pipeline gated on `_DAT_1F800394 & 0x800000`. |
| 1 | `[34, 1x, r, g, b, ext_w: s16, ext_h: s16, lift: s16, 2 unread]` (13 bytes, 14 extended); a spawn also consumes a following `0x40` block | **Attached light** spawn - see [below](#0x34-sub-1-is-an-attached-light). |
| 2 | 2 bytes (`[34, 2N]`); the byte after is peeked, not consumed | **Re-script the attached light** (`0x801E001C..0x801E0098`). Walks `_DAT_8007C354` for a light (handler `FUN_801E4470`) whose `+0x90` is the context's actor; when one is found and the next byte is a `0x40` block header, `+0x94` = the block body, `+0x9E` = `+0x9C` = `0`, and the PC steps past the block (`pc + 4 + len`). No yield: both arms leave through `0x801DF098` (`s8 += 2`); on a miss the block runs as op `0x40`, which skips itself. 465 clean sites in 43 scenes (`B4 F8 20` on the player's light most of all). Port `World::rescript_field_attached_light`. |
| 3 | 4 bytes | Play 3D animation via `func_0x800252EC(operand1+1, ctx+0x14, ctx+0x24)`. Looks up an offset in the buffer at `_DAT_8007B8D0` (in the field that is the scene's `efect.dat` prescript window, `*(0x1F8003EC) + 0x12800`; the `bse.dat` battle bank is the *other* occupant of the same pointer - see [`bse-dat.md`](../../formats/bse-dat.md)) using `*(u16*)(buf + 2 + idx*2)`, then spawns an actor via `FUN_80021B04(pos, ?, buf+ofs, 0x1000)`. Buffer layout matches the [ANM container shape](../../formats/anm.md). |
| 4..=15 | - | No `case` arm in `FUN_801de840`; falls through `if (bVar35 != 2) { if (bVar35 != 3) { return param_2; } }` - halts at PC. |

<a id="0x34-sub-1-is-an-attached-light"></a>

#### 0x34 sub-1: attached light

The sub-1 arm (`0x801DFEFC..0x801E0018`) walks the actor list at
`_DAT_8007C354` for an actor ticked by `FUN_801E4470` whose `+0x90` is
already the target (`FUN_8003CF04`), and skips the spawn when one exists.
Otherwise `jal 0x801E5668` at `0x801DFFE0` allocates from template
`0x801F28B8`: `+0x90` = the target, offset `(0, -lift, 0)`, `+0x3C` /
`+0x3E` = the two extents, and the packed colour into `+0x74` with `+0x88 = 0`
and `+0x5A = 1` when op0 bit 0 is clear, or into `+0x88` with `+0x74 = 0` and
`+0x5A = 2` when it is set. A following `0x40` byte makes `+0x94` point past the
block header and the instruction grow by `2 + len`; on the skip path the block
stays in the stream as its own `0x40` op. The exit adds `0xD` to an `s8` the
prologue has already moved past any extended channel byte, so the extended
form is fourteen bytes.

The tick `FUN_801E4470` projects the parent-plus-offset point with the two
extents as view-space half sizes (`FUN_800195A8`) and hands the rect to
`FUN_801E3984`, which draws **no sprite**: an untextured, semi-transparent
ellipse - a gouraud fan from `+0x74` at the centre to a quarter mix at half
radius, a ring out to `+0x88` at the rim, and, when `+0x88` is non-zero, flat
`+0x88` fills from the rim to both screen edges and the bands above and below
- all at blend mode `+0x5A`. Mode 1 is an additive glow (the night-time lamp
pools a `town01` placement script lights on flag `0x147`); mode 2 is a
subtractive darkness mask with a lit hole (`cave01`'s `B4 F8 11 80 80 20 ...`
round the player). `+0x94`, when set, is a keyframe script `FUN_801E3E00`
steps once per drawn frame: `0x02` records `[dur][ext_w][ext_h][A rgb][B rgb]
[lift]` interpolated by `t / dur`, `0x40` block headers stepped over, `0x01`
restart, `0x00` retire - the lamp pools breathe.

The pool links at bucket `2`, where the scene's grade washes (sub-0) link too.
The light's actor hangs on list `0x8007C354` (`lw a1,-0x3cac(v0)` at
`0x801E5690`) and a grade's tween on `0x8007C34C`, which ticks first, so the pool
links later, draws first and is darkened by the grade with the rest of the
scene (`town0b_room_32_83`). Port: `screen_layers::compose_screen_prims`.

The tick folds the parent's position and `+0x14..+0x18` onto the stack
(`0x801E44C0..0x801E44F8`) **before** it calls the keyframe script
(`0x801E450C`), and reads the extents and colours after it, so a light whose
keyframe moves its lift draws at the lift the previous frame's step left, with
this frame's size and colours. `dream`'s two lights rise from `-240` to `-230`
while they fade: one unit of lift is about one screen row at their rims, so the delay is visible.

Of the parent's state, the tick reads only two bits of `+0x10`
(`0x801E4490..0x801E44B8`): `8` retires the light, `2` - the visibility cull
`FUN_801D79E8` - skips its frame. A parent's zero render scale is not a test, so a
light may hang on an invisible marker: `dream` `P2[1]`, Noa's first dream, hangs
her mother's voice, the light she follows, on `P1[2]` (`B4 08 10 ..`), whose
prologue zeroes its scale (`4C 40 00 00`).

The engine seats the light on the op's target (the player for channel `0xF8`,
else the running placement's NPC) in `World::script_actors`
(`engine-core::world::field_script_actors`) and both play hosts draw it
through `legaia_render_kernels::screen_prim::light_pool_prims`. The ports:
`legaia_engine_vm::field_actor_billboard`. `34 10` has 415 clean sites in 43
scenes (`asset field-op-census`).

<a id="the-extents-are-view-space-units-retail-capture"></a>

#### Units of the extents

`FUN_800195A8` adds the two extents to the parent point **after**
`FUN_8003D344` has MVMVA'd it through the field view matrix, then projects
the four corners through an identity rotation (`FUN_8003D178`,
`FUN_8005BAC8`). The view matrix `FUN_800172C0` composes at `0x1F8003C8`
includes the base-matrix scale `_DAT_8007BF10` (`24576 * I`, six times world
scale - [`renderer.md`](../renderer.md)), so the rim radius on screen is
`H * ext / vz` with `vz` the eye depth in that scaled space: an extent of
`0x1000` is a sixth of `0x1000` world units. `FUN_801E4470` then passes the
full projected span and `FUN_801E3984` halves it through the `0x1000` entry of
its cosine table (`0x801F2904`), so the radius is the extent itself, not half
of it.

Two retail states pin the law, each holding one `FUN_801E4470` actor
(callback word `+0x0C`) on the player with `+0x74 = 0`, `+0x5A = 2`, offset
`(0, -0x60, 0)` and no keyframe script; in both the engine's spawn of the same
op matches every field:

| State (scene) | Extents | `+0x88` | Rim in the frame's packets | `H`, `vz` |
|---|---|---|---|---|
| `drake_castle_to_worldmap` (`dolk`) | `(0x1000, 0x1000)` | `0x909060` | `201` px round `(153, 93)` | `768`, `15635` |
| `cave01_attached_light` (`cave01`, `P1[0]`'s `B4 F8 11 80 80 20 00 0C 00 0C 60 00 00 00`) | `(0xC00, 0xC00)` | `0x808020` | `180` px round `(155, 116)` | `512`, `8710` |

Both rims equal `H * ext / vz` exactly (`512 * 0xC00 / 8710 = 180`; a
world-unit reading of the extents would give `1080` px). In `dolk` the ring
reaches the screen corners and the rim-colour fills darken everything beyond
it. `FUN_801E4470` rebuilds the field view matrix (`FUN_800172C0`) immediately
before the call, so `vz` is the parent point's eye depth in the scaled view
and `H` is the live GTE `H` (`_DAT_8007B6F4`).

`World::field_light_draws` projects the same way: the engine's eye space is the
`1x` reduction of retail's (`tr_eye / S`), so the extents divide by the same
`S` before the `H / z` scale. With the camera globals and player position of the `dolk` state, the engine puts the rim at `201` px round
`(154, 94)`, within a pixel of the packets. Both hosts draw the pool beneath
the party HUD, as the capture's frame shows it, sorted in one ordering-table
list with the fog sheets and move strips (the page's single screen-prim pass;
the native window's `under_overlay` list). Tested against retail and the engine by `crates/parity/tests/attached_light_retail_capture_disc.rs` and
`crates/parity/tests/attached_light_cave01_retail_capture_disc.rs`.

`jiji` has one such site, a white light on the player (`P1[0]` `+0x73`,
`B4 F8 11 FF FF FF A0 0F E4 0C B1 FF 00 00`). The script takes the arm that spawns it while
story flag `0x2AD` is clear (the test at `+0x56`), beside track `2005`; with the flag set it
skips the light and plays `2002`. `jiji_field_door_hop` holds the actor with extents
`(4000, 3300)`, and its rim, `172` by `142` px, is `H * ext / vz` on each axis, so the second
extent sets the height. The engine's spawn matches every field.

### 0x35 BGM

`[35, lo, hi, sub]`. Operand 2 selects sub-op:

| Sub | Effect |
|---|---|
| 1 | Start field BGM - sets `_DAT_8007BAC8 = signed16(operand0, operand1)` and clears flag bit 1 (`0x801E0104`), then debug-prints `"Field BGM %d"`. The BGM-id-to-PROT mapping is asynchronous in `FUN_800243F0` (see [BGM lookup](../script-vm.md#bgm-lookup-table)). |
| 2 | **Stop** - sets flag bit 1 and hands slot `0x8007052C` to `FUN_800266E0` (arm `0x801E0138`, `jal` at `0x801E014C`): the notes are killed and the read cursor goes back to the sequence start. |
| 3 | **Pause** - sets flag bit 1 and calls `FUN_80026740` (arm `0x801E015C`, `jal` at `0x801E0170`): the next calc keys the notes off and the cursor is left where it is. |
| 4 | **Replay** - clears flag bit 1 (`li v1,-0x3; and` at `0x801E0190`) and calls `FUN_80026478` (arm `0x801E0180`, `jal` at `0x801E0198`), whose libsnd leaf resets the read cursor to the sequence start before raising the play flag. Not a mid-phrase resume: see [`audio.md` § the control words](../audio/bgm-control.md#the-control-words-stop-pause-replay). |
| 5 | **Arm the timed sound-source auto-release** for `signed16(operand0, operand1)` vsyncs: `func_0x800267A8(0, operand)` at `0x801E01B4`, whose tick half `FUN_800267FC` runs from the frame-begin driver. Not a volume set - the volume the arm applies is a *side effect* of the libsnd wrapper it tail-calls, and the operand is a deadline. Port: `engine-core::World::arm_sound_release`. |
| 6 | **Keep the audio across the next field init** - raises sound-flag bit 2 (`0x801E01D8`), which makes `FUN_801D6704` skip its BGM level ramp and its key-off of voices `0x10..0x17`; the init clears it. Port: `World::release_field_init_voices`. |
| 7 | Target-sound-set (`_DAT_8007B880`). |
| 8 | Re-attach + volume re-apply (`func_0x80019898`): re-attaches the BGM slot's sound source (`FUN_80026478(0x8007057C)`) then re-applies the field volume global `DAT_8007B6EC` - level `(raw << 15) >> 16` - to both channels of the slot's voice via `FUN_80064890`. Port: `engine-scene-host::scene_host::bgm_reattach_volume`. |
| 9 | **Select behind a load barrier** - stalls the script until the previous BGM load has settled, then makes sub-op 1's own track select and raises sound-flag bit 0, which holds the selected track off until the `0xA` commit. [Detail](#sub-op-9-selects-its-commit-starts-the-track). |
| 10 | **Swap-commit** - waits on flag bit 3 (the resolver's load-settle bit), releases the paused BGM slot (`FUN_800266E0` + `FUN_80026520`), sets ack bit 4, clears pause bit 1. [Detail](#sub-op-0xa-is-the-swap-commit). Port: `BgmDirector::unhalt_pause` via `SceneHost::route_bgm_events`. |
| 11 | `_DAT_8007BA9C = -1` - arms sub-op 9's barrier (no resolved index equals `-1`). |

PC += 4.

<a id="sub-op-9-selects-its-commit-starts-the-track"></a>

#### Sub-op 9: track selection

Sub-op 9 is the op a **cutscene** changes music with part-way through a
scene - the scene's *entry* track is sub-op 1. Its arm at `0x801E0224` is two
halves:

```text
801e022c  lw a0,-0x4548(v0)     ; a0 = *0x8007BAB8  (index the resolver produced)
801e0230  lw v0,-0x4564(v1)     ; v0 = *0x8007BA9C  (index actually loaded)
801e0238  bne a0,v0,0x801dee4c  ; not settled -> `move s8,s4`, i.e. re-run this same PC
801e0240  jal 0x8003ce9c        ; read the u16 operand
801e024c  lw a0,-0x48b0(v1)     ; flag word 0x8007B750
801e0254  sw v0,-0x4538(a1)     ; *0x8007BAC8 = id
801e0258  ori a0,a0,0x1         ; ... | 1
```

`0x801DEE4C` is `move s8,s4` - the dispatcher's restore-PC idiom, so the
mismatch arm re-executes this instruction next frame rather than advancing.
That is a **wait barrier** on the asynchronous asset load, not a hand-off to
some later trigger. Once it clears, `sw v0,-0x4538(a1)` is byte-for-byte the
store sub-op 1 makes: the track is selected there and then. The other
difference from sub-op 1 is the flag word - sub-op 1 clears bit 1 (the pause
bit), sub-op 9 only sets bit 0 (`0x801E0240..0x801E0260`) - and bit 0 decides when the selected track is
heard. A slot that a script paused before the select therefore stays paused until the commit. Retail's flag word goes from `2` to `3` at the select in the `attack_wall` cutscene. The swap poller `FUN_800243F0` leaves the field-BGM source alone while
it is up (`0x80024630..0x80024640`) and, once the load has settled, returns
without installing until the commit's release-ack bit 4
(`0x800246D4..0x800246FC`). The old track therefore keeps the slot from the select to the [commit](#sub-op-0xa-is-the-swap-commit), and the new one starts at the commit. 204 of the disc's 205 sub-op 9 starts are committed
later in their own record, 91 of them after a sub-op 5 timed release that
fades the outgoing score out (`engine-scene-host/tests/bgm_swap_commit_disc.rs`).

Sub-op 11 prepares the wait: `_DAT_8007BA9C = -1` can never equal a
resolved index, so a following sub-op 9 blocks until a load completes.

The engine port resolves BGM bytes synchronously (`SceneHost::music_bank_entry_bytes`
is a plain PROT read), so the barrier is satisfied on arrival.
`route_bgm_events` resolves the selected track at sub-op 9 and holds it; the
commit releases the occupant and starts it, and a select whose window a scene
load ends (the MAN loader clears bit 0) is attached then. Reading sub-op 9 as
"queue for the next scene entry" is wrong the other way: it leaves a committed
cutscene score silent in its own scene and starts it over whichever scene the
player enters next. Starting it at the select plays it over the beat the
script keeps for the outgoing one: two retail states sit inside such a window
(`chapter2_garmel_pre_songi`, `chapter2_garmel_pre_zeto`, sound flags `0x9`,
the slot holding `2043` stopped and `2033` / `2052` pending).

<a id="sub-op-0xa-is-the-swap-commit"></a>

#### Sub-op 0xA: swap-commit

Sub-op 9 selects a track and sub-op `0xA` commits it. The arm of `0xA` is at `0x801E0264`:

```text
801e0268  lw v0,-18328(v0)      ; _DAT_8007B868 != 0 -> whole op is a no-op
801e027c  lw v0,-18608(s1)      ; flag word _DAT_8007B750
801e0284  andi v0,v0,0x8        ; bit 3 clear ->
801e0288  beq v0,zero,0x801dee4c ;   restore-PC: re-run this op next frame
801e0294  jal 0x800266e0        ; detach the BGM slot 0x8007052C
801e029c  jal 0x80026520        ; close it (SsSeqClose the handle)
801e02ac  ori v0,v0,0x0010      ; set bit 4  (release-ack)
801e02b0  and v0,v0,v1          ; clear bit 1 (the pause bit sub-op 2 set)
801e02b8  sw v0,-18608(s1)
```

Bit 3 has exactly one setter in the whole static corpus: `0x800246D0` inside
`FUN_800243F0`, the BGM resolver/poller - it fires when a track swap's
payload is staged and the settle delay has elapsed. And after setting it,
the poller **stalls its own install** while bit 0 (set by sub-op 9) is set and bit 4 is not (`0x800246E0..E8`) - so under a scripted swap the old, paused
track holds the slot until this op releases it. That is the whole design:
the cutscene decides the exact beat the outgoing score dies on. The full
protocol, the flag word's bit map, and the `FUN_800266E0`-vs-`FUN_80026520`
split live in [`audio/bgm-swap.md`](../audio/bgm-swap.md#the-track-swap-handshake-fun_800243f0--op-0x35-sub-op-0xa).

The wait has no other way out. When the track sub-op 9 names is already the loaded
one, the poller starts no swap, bit 3 never rises and the record stays on its `0xA`.
`doman` `P2[7]` does this if its lift is ridden with track `2022` loaded. The story
cannot reach that state, because `P2[1]` selects `2017` first. The port lets such a
`0xA` through.

The `_DAT_8007B868` early-return mirrors the callees: the entire actor-sound
family no-ops behind the same gate, and no static writer ever sets that word
non-zero (its lone store, in `FUN_8001DCF8`, clears a bit) - it is the
dev/dual-mode flag, zero in retail play.

The engine port: the host is synchronous, so the bit-3 wait is satisfied on
arrival and `route_bgm_events` routes the op to `BgmDirector::unhalt_pause` -
release the source only if the pause latch is still set (no start
intervened), then clear the latch unconditionally. Dropping the op instead
leaves the score paused after every cutscene that pairs sub-op 2 with a
later sub-op `0xA` (`town01`'s opening records carry the op;
`crates/engine-scene-host/tests/bgm_midscene_change_disc.rs` pins the pairing).

### 0x36 SOUND_CUE

`[36, lo0, hi0, lo1, hi1]`, PC += 5. Reads two signed-16 operands through `FUN_8003CE9C`:
`sel` (first) and `arg` (second). Despite the historical `SCENE_FADE` label - which the
engine's `FieldScreenHost::scene_fade` hook still carries - **every arm of this op is sound**.
Read off the disassembly at `0x801E02CC..0x801E0444` in `FUN_801DE840`.

`sel == 0xFFFF` waits on the load flag `_DAT_8007BC20` (zero falls through, non-zero halts
at PC). Otherwise bit 15 of `sel` picks the arm:

| `sel` | Arm |
|---|---|
| bit 15 clear, `sel & 0x7FFF != 0` | `func_0x8003D53C(arg >> 3, arg & 7, sel)` - start a CD-XA voice clip `(clip, channel)` out of the `0x801C6ED8` clip table. |
| bit 15 clear, `sel & 0x7FFF == 0` | `func_0x80019794(arg >> 3)` - the seek-ahead starter; a non-zero answer halts at PC ([below](#the-seek-ahead-holds-the-script)). |
| bit 15 set, sub `0` | `func_0x80035B50(arg)` - enqueue SFX cue `arg` into the four-slot pending ring, parking its slot at `gp+0x15A`. |
| bit 15 set, sub `1` | `_DAT_8007BABC = arg` - **guarded**, see below. |
| bit 15 set, sub `2` | Gate only: halt unless `_DAT_8007BABC == _DAT_8007BAA0`. |
| bit 15 set, sub `3` | `FUN_801D8450()` - the side-band stream **teardown**: `FUN_800653C8(0x17)` then `(0x16)`, `FUN_8001FF58(6)` (close VAB slot 6 - the field bank, or a side-band bank streamed over it), then `_DAT_8007BA88 = 0` and the field-bank latch `_DAT_8007BAFC = 0`, so the next field init reloads PROT 0876 ([`sfx-table.md`](../../formats/sfx-table.md#one-region-per-mode-slot-2-and-slot-6)). Ungated, and it *yields the frame* rather than falling through. |
| bit 15 set, sub `4` | `func_0x80035BAC(arg)` - store `arg` as the parked slot's delay, scheduling the cue instead of firing it. Ungated. Port: `engine-system::scus_leaf_kernels::SfxCueDelays`. |

<a id="the-seek-ahead-holds-the-script"></a>

### Seek-ahead wait

`FUN_80019794` is a five-stage starter on the state word `0x8007B9C8`, stepped
once per call through the jump table at `0x800103E4`. Stage `0` arms the busy
byte `0x8007B648` (`0x80`), `1` waits out a read in flight (`FUN_8003DE7C(1)`),
`2` issues the seek (`FUN_8003EAE4`) and `3` waits for it to settle
(`FUN_8003F2B8(1)`); each answers `1` and steps on, and stage `4` answers `0`
and stays. On entry, a busy byte that is not `0x80` restarts it at stage `0`
(`0x800197A8..0x800197BC`). A seek therefore keeps its script at the op for at least four passes, and the script continues with the fifth. A second seek directly after it does not wait. The one-shot starter zeroes the state word
(`0x8003D5C0`), and a field entry clears the busy byte (`0x80025D18`, the
mode-init core reset), so the next seek after a voice line or a scene change waits again. The field scripts on the disc use the seek about forty times, each time before the line it belongs to.

The port has no drive: `World::field_xa_seek_ahead` keeps the stage count, and
stage `1` waits on the reads it models, a track swap's and the battle
pre-stage's ([sequence](../cutscene/timeline-port.md#pre-stage-sequence)). Stage `3` holds for the seek under
PCSX-Redux's CD timing (`WorldToggles::field_cd_timing`, what every film and
comparison child runs): a `CdlSetloc` more than `16` sectors from the head
marks the seek pending, and `CdlSeekL` then completes four 1x sector times
later (`cdReadTime * 4`, `3.2` vsyncs; `cdrom.cc`), so stage `3` reads it
running on the visit two vsyncs on and settled on the one four on
(`FIELD_XA_SEEK_SETTLE_VSYNCS`). A breakpoint film of `rugi`'s arrival record
`P2[72]`, spawned from the first mode-`3` walk, issues its seek on the third
walk, reads it running on the fourth and seats the party on the sixth; under
a console's timing with the load pauses skipped the port holds the four passes. It restarts on a clip start and at field entry but not on the
busy byte's other writers (the side-band loader and two field-VM arms clear it
too). `retail-exec`'s `a_seek_ahead_holds_the_script_as_retail_holds_it` runs
the op against the executable's starter, pass by pass. A cutscene timeline holds
the op too, as it holds op `0x35`: its release is a clock, not a flag a
sub-context raises, so it is not stepped past by width.

On a drive whose head takes time to travel (a console's or Mednafen's timing, load pauses kept) stage
`3` holds for the way from the head's place to the clip's file, and the drive word is held through the
line's seek, its read and the `Pause` behind it (`World::field_xa_seeking_span`). Frame-stepped on
Mednafen from `garmel_zeto_threshold`, Zeto's `534`-vsync line starts `22` vsyncs after its seek goes out
from the music block, and the drive word clears `542` vsyncs after the op. The parked head's own seek is
part of that: it waits `618 976` cycles for the drive to start again from its pause (half of
`READ_RESTART_CYCLES`, the drive being at single speed there). The script's `36 FF FF` reads the word once
a frame, so one vsync more or less can move the page of text behind it by a whole frame.

Measured on PCSX-Redux (`autorun_seek_ahead_hold.lua` from
`chapter2_garmel_pre_zeto`), `garmel` `P2[12]`'s seek at `+0x3EE` waits five passes at frame step `2`: the four passes of the stages and one more in which stage 3's wait returned `1`. The engine holds four, so the beat's voice line
(`36 16 02 39 00` at `+0x43F`) lands two vsyncs early where it landed ten early
before. The film's `cues` column tags the stage (`seek<n>`) and a one-shot's
start (`xa`). The seek also raises the drive word `0x8007BC20` to `1` (`FUN_8003EAE4`,
`0x8003EB78`) until the one-shot zeroes it and raises it to `2` for the clip's
read (`0x8003D5D8`, `0x8003D65C`): `554` vsyncs for that line's `0x216`. A mode
init clears it as well (`0x8001DD9C`). The engine holds the `1` from the seek
stage until a clip start or a field entry (`World::field_xa_busy`), so a
`36 FF FF` between a seek and its line waits as retail's does; no poll runs
behind it.

<a id="the-stream-gates-on-op-0x36"></a>

### Waiting on the stream

Two globals ride on top of that sub-switch, and both the bit-15-set and the
bit-15-clear arms consult them (disassembly `0x801E030C..0x801E0444`): the
gate covers subs `0`/`1`/`2`, leaves sub `3` ungated, and also sits on the
bit-15-**clear** arm.

`_DAT_8007BABC` / `_DAT_8007BAA0` are a **request / acknowledge pair** for the
variable `vab_01` side-band bank ([audio.md](../audio/loading.md#vab-slots---one-installer-twelve-records)
slot `3`, installed by `FUN_800243F0`, which is also the routine that latches the
acknowledge cell from the request at `0x8002448C` / `0x800244F0`). `-1` on the
acknowledge cell is the *idle* sentinel: the field overlay seeds the pair `(8, -1)`
at `0x801D6880..0x801D688C` and resets it to `(-1, -1)` at
`0x801D74AC..0x801D74B8`, and a busy-wait around a direct `FUN_800243F0` call at
`0x801D72E4..0x801D7300` waits for the same equality. Sub `3`'s teardown clears
`_DAT_8007BA88` - the cell `FUN_800243F0` reads at `0x800244C0` to force the
latch - so the three subs are one small protocol: request, wait, tear down.

| Arm | Gate |
|---|---|
| bit 15 set, `_DAT_8007B868 != 0` | The whole sub-switch is skipped and the op advances (`bnez v0,0x801DF898` at `0x801E031C`). |
| bit 15 set, sub `0` | Halt at PC unless `_DAT_8007BABC == _DAT_8007BAA0` (`0x801E0340`). |
| bit 15 set, sub `1` | Store only when the pair is equal **or** `_DAT_8007BAA0 == -1`; otherwise halt at PC (`0x801E0374..0x801E037C`). |
| bit 15 set, sub `2` | Halt at PC unless the pair is equal (`0x801E03A8`). |
| bit 15 clear | Halt at PC unless the pair is equal - **unless** `_DAT_8007B868 != 0`, which bypasses the test (`0x801E03E8..0x801E0410`). |

`_DAT_8007B868` therefore has opposite effects: it disables the bit-15-set arm and removes the wait from the bit-15-clear one. In retail the word starts as `0` and no code sets it to a non-zero value (it is the dev/dual-mode flag - see the op-`0x35`
sub-op `0xA` note above), so in play the sub-switch always runs and the XA arm always
waits on the bank.

The port models the pair as `engine-system::scus_leaf_kernels::SoundStreamRequest` on
`World::audio.sound_stream`, with `World::audio.dual_mode_gate` pinned at `0`; the arms live in
the field host's op-`0x36` handler and the gates are covered by
`engine-core::world::tests::sound_stream_gates`. A sub-`1` stores the request only
(`World::request_side_band`); the acknowledge is the swap poller's, a CD read later,
and until it lands the pair reads apart, so a sub-`0` or sub-`2` behind the request
holds its script as retail's does
([`audio/bgm-swap.md`](../audio/bgm-swap.md#the-side-band-slots-walk)).
