# Field script VM: opcodes 0x37..0x42

Part of [the field script VM](../script-vm.md): the yield (motion) family, items, scene changes, scripted battles and the minigame warp.

| Op | Mnemonic | Encoding | Effect |
|---|---|---|---|
| 0x37 / 0x41 / 0x47 | `YIELD` family (**motion ops**) | `[op, b0, b1]` (resume pc+3); `[47, xb, zb, b2]` (pc+4) | Park the script and hand the op to the walk kernel. [Detail](#0x37--0x41--0x47-yield-family-motion-ops). |
| 0x38 | `CAM_CFG` | `[38, op0, op1]` | Actor facing. If `op1 & 0x7F == 0`: simple path - copy `*(short*)(0x80073F04 + (op0 & 0xF) * 2)` into the resolved actor's `+0x26` (`0xF8` = the player; port hook `FieldActorHost::face_compass`). Else: halt-acquire path - same predicate as op 0x43 sub-0/1/A/B (`saved_pc != 0 \|\| ctx==player`) AND (`!(flags & 0x400) \|\| scene_busy`); on success set HALT + saved_pc + wait_accum=0 (mirror to caller when ctx is player) and advance by 3 for every target (`li s7,3` in the delay slot at `0x801DEEFC`) - the target turns while the record runs on. On fail the PC stays on the op. |
| 0x39 | `GIVE_ITEM` | `[39, item_id]` | Adds one inline item `item_id` to the inventory; the **treasure-chest item-give** path (the granted item is this single operand byte, **not** a per-scene table). Full behaviour in [§ 0x39 GIVE_ITEM](#0x39-give_item) below. |
| 0x3A | `ADD_MONEY` | `[3A, b0, b1, b2]` | 24-bit signed delta: `_DAT_8008459C += sext24(operand)`. Clamp to `[0, 9999999]`. |
| 0x3B | `SET_EQUIP_SLOT` | `[3B, sel, item]` | Set an equipment slot: `*(byte*)(0x80084140 + 0x75E + (sel & 0xF) + (sel >> 4) * 0x414) = item`, i.e. character record `sel >> 4`, slot byte `+0x196 + (sel & 0xF)`, then `FUN_80042558` to rebuild that record's ability bits and live stats. Shipped scripts use it for Ra-Seru stage changes (`3B 03 xx` Vahn slot 3, `3B 12 xx` Noa slot 2, `3B 23 xx` Gala slot 3). The store is in the delay slot of the `FUN_80042558` call (`0x801E0810` / `0x801E0814`), so the op that writes a final form (`3B 03 09` in `korb3`, `3B 12 11` in `rikuroa`, `3B 23 19` in `vozz`) is also the one that inserts Meta / Terra / Ozma through the grant scan ([glitch page](../../reference/glitches/summons-and-jette.md)). |
| 0x3C | `PARTY_ADD` | `[3C, char_id]` | Add character to party (sorted insertion into `_DAT_80084598..` array, count at `DAT_80084594`). Caps at 4 members. Updates `_DAT_8007B8F8` (party leader) when count was 0. Calls `FUN_801DE190()` (refresh display). Special: if count becomes 2 with `_DAT_80084598 == 0x100`, calls `func_0x800423E0()` and returns. |
| 0x3D | `PARTY_REMOVE` | `[3D, char_id]` | Remove character (linear search, shift, count--). Updates leader if affected. Refresh via `FUN_801DE190()`. |
| 0x3E | `SCRIPTED_BATTLE / WARP` | `[3E, op0, op1, …]` | If `op0 == 0xFF` or `op0 < 100`: **scripted-battle install** of formation-table row `op1` on the system context (`func_0x8003C83C(0xFB)`): `sys_ctx[+0x94] = formation_table + op1 * stride + 1`, step-counter reroll, `func_0x8003CE08(0xE)`; `op0` is not read further - see [§ 0x3E scripted battle](#0x3e-scripted-battle-op0--100). Else (`op0 >= 100`): **minigame door-warp** - `_DAT_8007BA34 = op0 - 100` (sub-id), `_DAT_8007B83C = 0x18` (mode 24 OTHER INIT), zero the session-winnings accumulator `_DAT_80084440` and `0x8007BAC0`, clear `player[+0x10] & 0x80000`, call `func_0x8003CE08(0xE)`. The op carries **no destination name**; full pre-warp/return behaviour in [§ 0x3E WARP](#0x3e-warp-mode-24-minigame-door-warp) below. |
| 0x3F | `SCENE_CHANGE` (named warp) | `[3F, idx_lo, idx_hi, name_len, [name_len name bytes], entry_x, entry_z, dir]` | **Named scene-change ("warp by name"), NOT a dialog op.** Full encoding + behaviour in [§ 0x3F SCENE_CHANGE](#0x3f-scene_change-named-warp) below. |
| 0x40 | `DATA_BLOCK` | `[40, len, ...len bytes]` | Skips `len` bytes after header - embeds raw inline data. PC += 2 + len. |
| 0x42 | `COND_JMP` | `[42, mode, op1, op2, op3]` | Multi-mode conditional. `mode == 0`: test `_DAT_8007B8F4 & (1 << (op1 & 0x1F))` - if clear, return `pc + 5` (skip). `mode == 1`: test the **held pad** (`_DAT_8007B850`, packed: d-pad in `0xF000`, face buttons in `0x10..0x80`) - `& 0xF000` equal to the compass entry `_DAT_801F28D0[op1*4]` (Down, Down+Left, Left, Left+Up, Up, Up+Right, Right, Right+Down) for `op1 < 8`, Circle `0x20` for `op1 == 8`, Cross `0x40` for 9, Square `0x80` for 10, Triangle `0x10` for 11 (the jump is taken on a match); **`op1 >= 0xC` falls through to the unconditional take-jump path** (no test). `mode >= 2` hits the dispatcher's default arm - halts at PC. Successful jump target = `pc + 3 + LE_u16(op2,op3)`; skip target = `pc + 5`. |

## 0x37 / 0x41 / 0x47 YIELD family (motion ops)

A touched record runs on the touched actor's own context, however the touch arrived: a player's Cross, or another record's `B1 <id> 08`. Its plain actor ops (`22`, `23`, `37`, `38`, `41`, `47`) therefore move that actor, and `33 0A` waits for the walk to end. `cave01` P1[2] is an example: the walk-on `P2[9]` engages Terra, and each quiz stop ends with her own `22 09`, `37`, `23`, `22 0A`.

All three park the running script: they save the op's own PC into `ctx[+0x94]`,
clear the cursor `ctx[+0x54]`, and set `ctx[+0x10]` bit 0x400 (HALT). If the context is the player's, the caller is halted too.

The parked op is then interpreted **in place, each frame, by the walk kernel
`FUN_8003774C`** (which resolves the `0x80` ext-target convention). The operand
decode differs per op:

- **0x37 / 0x41** - glide-step. Axis `DAT_80073F14[b0 & 7]`, base step `4 << ((b0>>5 & 4) | (b1>>6))`, distance `(b1 & 0x3F) * base`.
- **0x47** - walk-to-tile. Base step `4 << (b2 & 7)`, approach mode `b2 >> 4`.

The landing frame clears the walked actor's cursor `+0x54` and halt bit, and when that actor is the player it clears the **caller's** too (`0x80037FF8..0x80038028`). The caller's `+0x54` is also the op-`0x4A` accumulator, and the kernel runs after the record's slice in the caller's tick (`FUN_8003BC08`: runner at `0x8003BD34`, kernel at `0x8003BD50`), so a record that runs on past a player leg into a `4A` loses what it counted while the player walked and counts its whole span again from the landing.
A walk that ends in the frame in which it starts (onto the tile the player is already on) clears the count made by `4A` in that frame: `tunnelc` `P2[5]` runs `C7 F8 37 11 33` onto the player's own tile and its `4A 2D` lasts `46` vsyncs at step `2`, a frame more than the wait alone.
`tower`'s lift (`P0[17]`) runs `B7 F8 04 C1`, fades to white and waits `4A 3C` before `A3 F8 1F 2B` moves the player: retail's move lands `60` vsyncs after the glide, `90` after the fade began (capture: `autorun_field_walk_film.lua`, the record's `+0x9E` holding `+0x147` from the glide's first frame to the move). Port: the prop runner and the timeline slices zero `wait_accum` after the slice in which a player walk ends. For the same reason the record's next cross-context op on the player runs on the pass after the landing, not on the landing pass: the slice that pass already found the leg in flight (`tower`'s lift, whose later legs had each started a pass early).

**No "synthesised motion bytecode" exists** - the record bytes *are* the stream the
walk kernel reads. See [`motion-vm.md`](../motion-vm.md).

The **cross-context form** (`0x80`-flagged op + target byte, e.g.
`C7 <id> <tx> <tz> <mode>`) hands the walk to the **target** actor: the
dispatcher saves the yield-op pointer into the target's `+0x94` and sets its
`0x400` walk bit (`0x801DEFC0..0x801DF054`). Whether the *poking record* waits
depends on the target. `li s7,4` sits in the delay slot at `0x801DF030`, so
the record advances past the op for every target. A **player** target also
raises the caller's halt and seats the op on it (`0x801DF034..0x801DF044`), but
the runner keeps stepping a halted caller (grade: capture, `town01`
`s3_rimelm_freeroam`: the record runs past `C7 F8 12 1A 33` in the frame the
walk starts at vsync 460, and sits on its next player op until the walk lands at
553). So a record that walks the player runs on like one that walks an NPC,
and its next cross-context op on that target waits at the dispatcher's
halted-target refusal until the leg lands - `opurud`'s Seru-tamer beat starts four channel walks back to back and
they overlap. The refusal holds from the op right after the walk, in the same
frame: `dolk2`'s market beat (`P2[11]`) runs `C7 1F 46 5B 32` and then the
`B3 1F 0A` halt-bit verify, which keeps Noa's "Vahn..." line back until she
has reached her tile beside Vahn. This is how a partition-2 beat
choreographs its cast - the town01 post-naming Mei beat (`P2[4]`) drives
`C7 46 11 1B 33` / `C7 46 11 1A 33` to walk Mei (channel `0x46`, placement 34)
from her position at the door to the conversation tile `(17,26)`, and `C7 F8 12 1A 33` to walk the player to the scene's camera-focus tile `(18,26)`. The paired
cross-context `A2 <id> <move_id>` ExecMove (`0x801DE998`) selects the clip
the anim clock (`FUN_800204F8`) plays while the kernel moves the actor - the
walk cycle (Mei: clip 61 walking, 60 idle). It stores `+0x5E = 0xFFFE` ahead of
the bind (`0x801DEAAC`), so the clip restarts at frame `0` even when it is the
one playing; the port restarts it the same way (`World::restart_npc_clip`). Engine port:
`CutsceneTimeline::npc_walks` for an NPC (the record continues) and `CutsceneTimeline::walk_wait` for the player (the record waits), using the motion-VM glide (`engine-core`), with the NPC anim cue surfaced from
`exec_move`. A talk record's `B7` / `C1 <id>` compass walk on a placement
runs the same way outside a timeline (`FieldNpcState::glide_legs`): the
talk advances past the op, and a later cross-context op on the walking
placement waits for the landing - `town0c` `P1[21]`'s two `C1 3B` legs in
the queen-bee beat.

The walk outlives the record that armed it. The leg is the target's: its
`+0x94` and `0x400` drive the kernel from the target's own tick
(`FUN_8003BC08`) and do not depend on what the poking record does next, so a record that
ends while its NPC legs are in flight hands them to the placement legs of
`FieldNpcState` (`World::hand_npc_legs_to_kernel`), which the
field tick steps from the next game frame. Turns (`B8 <id>`) and face-ats
(`CC <id> 85`) work the same way: `conc`'s night guard starts his turn on the
record's last op before `21` and turns for five passes after the record ends. `juui1`'s vortex exit (`P2[0]`)
glides flats `9..=11` toward the player under its closing flash and then
runs `3F` to `rugi` and parks on `26 FF FF`; the port ends the record there,
and with the legs left on it the three stood four passes short of retail's
seats for the rest of the scene.

The talk runner keeps one stand-in context for the record, and a cross-context
op reaches the target only where the runner routes it there, so each op the
dispatcher prologue swaps onto another actor needs a route. The routes are the
walk (`C7 <id>`, the leg `rayman` and `doman` stage helpers with), the seat
(`A3 <id> x z`, including the `7F 7F` hide tile), and the flag word (`B1` /
`B2 <id> <bit>`, sharing `World::poke_channel_cflag` with the system script, so
bit 8 engages the target and a placed object's word is written too). `CC <id>
A0` / `A1` read the target's words for the same reason: `retock` `P1[46]` sets bit 0 with `B1 0D 00` and tests it with `CC 0D A0 00 05 00`. A talker naming its
own id keeps its own context, and bit 3 (the retire) and bit 10 (halt) stay off
this route. A morph-word op is the last route: `CB <id> ..` arms the target's
VDF lanes, and `AB` / `AC` / `AD <id>` on bits `10..=15` reach its envelope
word, so a talk's `AD <id> 0B` waits on the ADVANCE the target's envelope
raises ([field-ambient-fx.md](../field-ambient-fx.md#a-record-that-drives-its-own-objects-morph)). Every placement leg holds later cross-context ops on that actor, a
walk-kernel `motions` leg included; `B2 <id> 0A` is the op's one carve-out
(`0x801DE90C..0x801DE944`).

A talk that engages another context has done its work, so the raw `0x21` after
it ends the talk and the record's first text segment is not shown instead. `uru`'s
sleepers (`P1[7..=14]`) tick a counter, run `B1 2E 08` and end, and the spirit
`P1[25]` speaks, one block per engagement. The press that closes a script box
is spent for the tick (`DialogState::input_consumed`), as a talk box's is, so
it does not read as a new talk with whoever the player faces.

A walk is exclusive. The park leaves the target's halt bit `0x400` set until
the kernel lands it, and the dispatcher prologue (`0x801DE90C..0x801DE944`)
returns the unchanged PC for any cross-context op whose target has `0x400` set while the scene word `*(_DAT_801C6EA4) + 8` is zero, unless the
caller's `+0x50` is `0xFB`. A spawned record never is: `FUN_8003BDE0` stamps
its global record index there (`0x8003C094`). If a second record uses an actor that another record is walking, turning or gliding, it therefore waits at that op until the first movement ends. `dolk2`'s post-Caruban beat runs P2[12] to P2[15] at once, and
both P2[12] (`C7 F8 48 53 23`) and P2[15] (`C7 F8 46 4C 33`) walk the player;
the second walk starts only when the first lands. The engine keeps the same
rule for the modal timeline and the helper contexts
(`FieldVmState::halted_elsewhere`).

The acquiring arms test the target again themselves, and that test reads no caller:
38 (with `op1 & 0x7F`), 37 / 41, 47, the 43 arcs, the extended 4C 61 with a count,
4C 80 and 4C 85 / 8E / 8F keep the PC when the target holds `0x400` while the bracket
word is zero, or runs no script and is not the player (`0x801DEE90`, `0x801DEF28`,
`0x801DEFC0`, `0x801DF384`, `0x801E1BC0`, `0x801E1ECC`, `0x801E2148`). So the system
script waits too, on a leg already running. The second case never occurs, because every addressable context is created with `+0x94 = -1`. The port runs the first clause in
`FieldHaltHost::field_halt_acquire_predicate` and, for the system script's facing ops,
in `World::facing_acquire_refused`. A turn with a budget of zero ends within its own call and blocks the target only for the rest of that game frame, as retail clears the bit on the
target's own tick after the system node, so `town0e`'s and `geremi`'s per-frame snaps
acquire on every pass.

A placed object takes the same compass arm. `taiku2`'s arrival `P2[0]` walks its sky dome,
partition-0 record `0x14`, with `C1 14 84 4A` as the shot starts; the leg spends the frame
step once a game frame, so at step `2` the `64 * 2 / 128` step moves one unit a game frame
(`World::arm_object_glide_leg`).

A leg on the player holds the actor whose record armed it as well. When the target is the player, the arms seat the
op on the caller's `+0x94` and raise the caller's `0x400` too (`0x801DEF04..0x801DEF14`,
`0x801E21BC..0x801E21CC`), and the landing clears both. Plain ops and text run on; an op that names the caller by
its id waits. `tunnelc` `P1[4]` (Xain) turns Vahn with `CC F8 85 0C 00 0C` and then pokes his own clip word with
`AC 0C 07`, and retail stands on that op (`+0x9E = 0x58`) for the twelve vsyncs of the turn. Port:
`caller_leg_target` in the record runner, and the same refusal in the talk runner.

The same park holds for the compass-walk ops against the **player**. `B7 F8 b0 b1`
(op `0x37`, rate `0x80`; `0x41` is the `0x40` twin) moves the player along the
direction `b0 & 7` names in the axis table at `0x80073F14`, for
`(b1 & 0x3F) * (4 << sel)` speed units, one per vsync. The arm does not
park the record on a player target: it seats the op on the player's `+0x94`,
raises the player's `0x400` and returns past the op (`s7 = 3` at
`0x801DEEFC`), so the record runs on and its next cross-context op on the
player waits in the prologue until the leg lands. `map01`'s credits record
(`P2[40]`) shows it: retail sits on `B8 F8 82 08` at `+0x97` while the
`C1 F8 03 C4` leg at `+0x93` still walks Vahn, and the `45 0B` camera glide
after `+0x6E` starts with that leg, not after it. `map01`'s cave-mouth record
walks the player out of the cave this way; the disassembler prints the op as
`Yield (Standard)`, which is its dispatch class, not what it does. A record
that waits for a player gesture pokes the clip and spins on its end latch
(`A2 F8 <clip>` / `AC F8 08` / `AD F8 08`), and the spin lasts the clip's
frames whichever bank it binds from: `FUN_800204F8` sets the latch at the end of a pass, for clamped and looping clips (`0x800206E4..0x8002072C`,
grade: disassembly), and the bank only picks the pointer (`0x80020524..0x800205A8`).
`town01`'s Tetsu scene waits 14 vsyncs on `A2 F8 04` under the party-bank bit,
a 7-frame clip at rate 8 (grade: capture). A talk's lead waits on the
talker's **own** latch the same way (`2C 08` / `2D 08`); where the port holds
no clip cursor for that talker the wait is a clip of no length and the
record runs on from the op behind it, since the grant and the flag a chest
or a giver writes sit between the wait and the first box (`vozz` P1[1]:
`39 AA`, `50 79`). Engine port:
`CutsceneTimeline::player_glide` and `player_clip_wait`, on the modal
timeline and on concurrent helpers alike, and `InlineDialogue::player_glide`
for a touched object's record (`tower`'s floor doors glide the player into
the doorway before the `A3 F8` jump and out of the far doorway after it,
which the walls seal on every side; `balden`'s elevator cars walk the
player out of the upper car with `C1 F8 00 43`) (both hold the pad, as retail's
engaged bit does); the length accounting and the pad rule are in
[`field-locomotion/scripted-actor.md`](../field-locomotion/scripted-actor.md#where-the-294-vsyncs-go).

An **NPC** target takes the same arm. The run-on exit is not a player
special case: `0x801DEEDC..0x801DEF00` seats the op on whatever context the
target byte resolved to and leaves `s7 = 3` for every target; only the extra
halt on the caller (`0x801DEF04..0x801DEF14`) is player-only. `B7 <id> b0 b1` therefore glides a placement while the record continues, and the record's next cross-context op on that actor waits for the end of the glide. `bylon`'s first Maya
meeting (`P2[9]`) starts this way: `A3 3F 53 32` places Maya (channel `0x3F`,
placement 28) at the top of the shrine stairs and `B7 3F 00 84` walks her
512 units down into the room before her first line. Engine port:
`CutsceneTimeline::npc_glides`.

## 0x39 GIVE_ITEM

`[39, item_id]` - adds one of inline item `item_id` to the inventory: `func_0x8004313C()` (select the active inventory window/page bounds) then `func_0x800421D4(item_id, 1)` (the capacity-checked add-item-by-id primitive). PC advances by 2 (`addiu s8,s8,0x2` at `0x801E044C`; `lbu a0,0(s6)` reads the inline id at `0x801E0450`). This is the **treasure-chest item-give** path: the granted item is this single inline operand byte, not a per-scene table, and the op is not a sound op.

`FUN_801D71F0` is not a second add-item site: that VA is a mis-based print of the equip applier [`FUN_801E5A08`](../field-menu/equip.md#manual-equip-applier-fun_801e5a08), whose `FUN_800421D4` call is a refund.

Two record shapes carry it. A **chest** grants after its "now has" box (`48`, `39 <item>`, `50 <flag>`, `21`) and a **pickup spot** grants before it (`51 <flag>`, `39 <item>`, `36 00 80 2C 00`, box); both sound the item-get SFX cue `0x2C` through op `0x36`, and both rely on the talk resuming the record's cursor so a second touch reaches the "empty" / silent tail ([the interaction cursor](dialogue.md#the-interaction-cursor-one-record-two-consecutive-scripts)).

The chest's announcement *text* ("There is a {item}...") names the item from a **separate** `0xC2 <id>` MES item-name token (display only). Editing one without the other makes the on-screen message disagree with what lands in the bag (see [randomizer.md](../../tooling/randomizer.md)).

## 0x3F SCENE_CHANGE (named warp)

`[3F, idx_lo, idx_hi, name_len, [name_len name bytes], entry_x, entry_z, dir]` - **Named scene-change ("warp by name"), NOT a dialog op.**

- Copies the `name_len`-byte destination scene NAME from operand+3 into a local buffer (null-terminated) and calls `func_0x8001FD44(name, idx)` - the **scene-change packet** (writes the name into the active scene-name buffers `0x8007050C` / `0x80084548`; sets the transition flag `_DAT_1F800394 |= 0x40`).
- `idx` is the sign-extended `i16` at operand[0..2] (a story/entry id; distinct from the `0x3E` 7-id `map_id`).
- Writes the destination entry tile via `_DAT_80073EF4`/`_DAT_80073EF8` (formula `(b & 0x7F) * 0x80 + 0x40`, `+0x80` if the high bit is set - the far half of the tile) and the arrival facing into `_DAT_80073EFC` from `dir & 7` through the 8-entry i16 compass table at SCUS `0x80073F04` (`[0, 0x200, .. 0xE00]` - facing = `(dir & 7) * 0x200` in the 12-bit angle space), which the destination's entry script copies onto the player with `4C 3A` ([script-vm-menuctrl.md](../script-vm-menuctrl.md#0x4c-nibble-0x380x3e---the-camera-zone-arms)). Engine: `World::seat_player_on_arrival_tile` + `World::face_player_sector` apply both on warp arrival, the heading a half-turn round in `render_26`.
- PC += 7 + name_len.

A scene's controller script lists every reachable destination as one of these ops - see [world-map § scene destinations](../world-map.md). (This op only *looks* like dialog when the over-approximating walk desyncs on a literal `?` = `0x3F` inside message text. Field **dialogue** has no dedicated opcode - see [§ Field dialogue](dialogue.md).)

## 0x3E scripted battle (`op0 < 100`)

Both `op0 == 0xFF` and every `op0 < 100` run one body, the **scripted-battle
install** - not a field interaction, and not a dialogue opener. The arm
(`FUN_801DE840`, field overlay PROT 0897, from `0x801E06D4`) reads `op0` only twice: `beq v1,0xFF` at `0x801E06FC`, and `sltiu v0,v1,0x64` in its
delay slot feeding `beqz` at `0x801E0704`, which sends `op0 >= 100` to the
door-warp below. Nothing after that reads the byte, so `3E 00 02` installs row 2, as `3E FF 02` does. The body, in order:

1. Both arms first store `0xFF` to `player[+0x8E]` and `player[+0x8F]`
   (`0x801E06E4` / `0x801E06F0`; player = `*(0x8007C348 + 0x1C)`) - the
   region reader's cached tile, forced stale.
2. `FUN_801D9E1C(player, 0)`. With `a1 = 0` the region reader determines the player's region again and stores its battle setup, then returns at `beqz fp`
   (`0x801DA16C`) before the step roll - see
   [the region battle setup](#the-region-battle-setup).
3. `_DAT_8007B868 != 0` (the dev word) skips the rest; so does a missing
   system entity (`FUN_8003C83C(0xFB)` returning null). Either way the PC
   still advances by 3 (`0x801E00B8`).
4. `sys[+0x8A] = 1`; `sys[+0x94] = *(ctrl+0x20) + op1 * ctrl[+0x5D] + 1`
   with `ctrl = *0x801C6EA4` - the formation-table row, the same table
   `FUN_801D9E1C` rolls into (`*(ctrl+0x20)` leads with the row count).
5. `_DAT_8007B5FC = FUN_801DDF48()` (the step-counter reroll), then
   `FUN_8003CE08(0xE)` (the battle mode request); PC += 3.

The disc has ten clean non-`0xFF` sites (`asset field-op-census --only
3E`): `town0b` `3E 00 02` five times, `stone` `3E 00 03` four times and
`jagaroom` `3E 01 00` once, each behind a flag SET and a wait or a battle
BGM cue - the shape of every `3E FF` boss entry. Engine:
`FieldSceneHost::scripted_battle` → `World::trigger_scripted_battle` for every
`op0`; `engine-scene-host/tests/scripted_battle_low_op0_disc.rs` steps one site per
scene into `SceneMode::Battle` against the given MAN row.

## The region battle setup

The half of the region reader ([`FUN_801D9E1C`](../../reference/functions/world-map.md#fun_801d9e1c-world_map-overlay))
that runs on every region hit, whether or not the call then rolls (`0x801DA058..0x801DA12C`). The random-roll path reaches it
on each player tile step; op `0x3E` reaches it with `a1 = 0` after presetting
the player's `+0x8E` / `+0x8F` to `0xFF` so the same-tile early-out cannot
fire; so does `0x801F12F8`. Every shipped region record is 12 bytes. What it
stores, and who reads each:

| Store | From | Reader |
|---|---|---|
| `_DAT_8007BD60` | `region[+8] & 0x1F` | battle init `FUN_800513F0` loads the backdrop from entry `0x80084540 + variant` via `FUN_8001FA88`, raw TOC `+5` = extraction `+3` |
| `0x1F800394 \|= 0x300000` | every hit | the item list dims Door of Light (`0x100000`) / Door of Wind (`0x200000`) (`0x8003093C..0x80030970`) |
| clear `0x100000` / `0x200000` | `region[+8]` bit 7 / bit 6 | the same two rows, re-opened |
| `_DAT_8007B64B` | `(region[+8] >> 5) & 1` | `FUN_800513F0` keeps the backdrop's object 1 when set (`0x80051ABC`) |
| `0x80084628` / `0x80084624` / `0x8008462C` | `region[+9] \| (region[+5] & 0x7F) << 8`, `region[+0xA]`, `region[+0xB]` | the world-map return point: the map word is the overworld scene's CDNAME index, the pair its tile |

The data on the disc confirms this: every `map01` region carries `0x40` (Door of
Wind only), every `cave01` region `0x80` or `0xA0` (Door of Light) with a
return point on `map01` (`0x55`), and `town01` neither. The pinned
per-scene backdrops are this arithmetic - `town01`'s village regions carry
variant `1` (CDNAME `3` + 1 + 3 = entry 7), `map01`'s variant `0`
(`85 + 0 + 3 = 88`).

Engine: `region_encounter::region_battle_setup` over the bytes
`region_encounter_table_from_man` keeps per region;
`World::on_field_step` and `World::trigger_scripted_battle` store it in
`World::encounters.region_setup` (a short record would leave `_DAT_8007B64B`
and the return triple as they were, and the store does too).
`SceneHost::battle_stage_entry` and `battle_stage_keeps_object_1` are what
both play hosts build the battle backdrop from; `WorldBagRows::bag_use_rows` reads
the Door gates. Not modelled: the world-map return triple's consumer
(the world map keeps its own visit table) and the world-map region tracker's
setup half. Tests `engine-scene-host/tests/region_battle_setup_disc.rs`.

## 0x3E WARP (mode-24 minigame door-warp)

The `op0 >= 100` arm of op `0x3E` is the **minigame entry warp**. Unlike the named `0x3F` scene-change, it carries **no destination scene name** - the destination is a code overlay selected by `sub_id = op0 - 100`, and the "destination-name handling" is a backup/restore of the *current* scene so the minigame can warp back. The whole chain is **SCUS-resident** (no overlay capture needed):

1. **VM arm** (`case 0x3e` in `FUN_801DE840`, field overlay PROT 0897): `_DAT_8007BA34 = op0 - 100`; `_DAT_8007B83C = 0x18` (mode 24 OTHER INIT); `_DAT_80084440 = 0` (session-winnings accumulator); `_DAT_8007BAC0 = 0`; clears `player[+0x10]` bit `0x80000`. `see ghidra/scripts/funcs/overlay_0897_801de840.txt`.
2. **Mode-24 OTHER INIT** `FUN_80025980` (static `SCUS_942.54`): **backs up the active scene name** - `memcpy(0x8007BAE8, 0x80084548, 8)` - and the companion scene-id word `_DAT_80084540` into the gp-pool slot `0x8007BAC4` (`gp+0x7ac`, `gp = 0x8007B318`). Then loads the per-sub-id minigame overlay into slot A via `FUN_8003EBE4(sub_id + 0x4D)` (`sub_id >= 6` adds 2 first), calls the sub-id's init entry in the freshly loaded overlay (switch on `_DAT_8007BA34`, bracketed by the `"other init"` / `"other init end"` debug prints), and hands off to mode 0x19 (OTHER MODE run). `see ghidra/scripts/funcs/80025980.txt`.
3. **Return warp** `FUN_80026018` (static SCUS; the minigame overlays call it on exit): **restores the scene name** - `memcpy(0x80084548, 0x8007BAE8, 8)` - and `_DAT_80084540` from `0x8007BAC4`, commits the session winnings into the casino-coin bank (`_DAT_800845A4 += _DAT_80084440`, saturating at 9,999,999), and sets `_DAT_8007B83C = 2` (mode 2 MAIN INIT), whose per-scene initializer `FUN_801D6704` reloads the restored scene - completing the round trip. `see ghidra/scripts/funcs/80026018.txt`.

The return also sets the field-entry word `_DAT_8007B8B8 = 2` (`0x80026094`), the warp arm a battle's return takes ([field-locomotion](../field-locomotion/spawn.md#what-the-initializer-does-with-it)): the actor lists are re-hydrated rather than respawned, so placements stand where the departing record left them, and the MAN loader re-runs the scene-entry script `P1[0]`. That re-run is how a minigame's outcome reaches the field.

`koin3`'s how-to record `P2[5]` stages Noa, raises `0x59B` and warps (`3E 6A`); on the return the entry tests `0x59B` at `+0x16C`, clears it and spawns `44 56` = `P2[8]`, the Disco King's points line, while Noa is still where `P2[5]` placed her (`koin3_disco_king_points_box`). The flags `0x59C` / `0x59D` of the contest start the judging in the same way.

The return makes no scene-kind test of its own (it stores mode `2` at `0x80026038` when the word was up), so an overworld departure - the fishing doors on `map02` / `map03` - comes back to the overworld; the port's return warp restores `SceneMode::WorldMap` for a kingdom-map label (`engine-session/tests/overworld_fishing_return_disc.rs`). The port raises `MinigameState::entry_rerun_pending` in `World::minigame_return_warp` and `SceneHost::tick` reloads `P1[0]` over the resident field, the same reload a battle's return gets (`engine-session/tests/koin3_dance_return_disc.rs`).

Sub-id → overlay dispatch (init VAs are entries in the loaded overlay at slot-A base `0x801CE818`; each verified by the init VA landing on a function prologue in exactly that PROT entry):

| sub_id | init VA | PROT entry | Content |
|---|---|---|---|
| 0 | `0x801CF070` | 0972 | Fishing minigame (dev `other1`) |
| 1 | `0x801CE8A0` | 0973 | 1-sector dev module `OTHER2`: a render-mode viewer ([dev modules](../../reference/functions/minigames-debug.md#dev-modules-other2--other3-prot-0973--0974)) |
| 2 | `0x801CEE80` | 0974 | 7-sector dev module `OTHER3`: a BGM sound test ([dev modules](../../reference/functions/minigames-debug.md#dev-modules-other2--other3-prot-0973--0974)) |
| 3 | `0x801CEC94` | 0975 | **Casino slot machine** (dev `other4`; the documented reel-SM overlay - `FUN_801CF0D8`/`FUN_801D13E8` land on prologues in this entry, and the `"insert 3 coins"` / `"game_coin %d"` help text sits inside the runtime slice; see [`minigame-slot-machine.md`](../minigame-slot-machine.md)) |
| 4 | `0x801CF00C` | 0976 | Baka Fighter (dev `other5`; live-confirmed - the mode-24 entry capture holds `_DAT_8007BA34 = 4`, `autorun_minigame_overlay_capture.lua`) |
| 5 | `0x801CEA6C` | 0977 | Muscle Dome contest hub (dev `other6`; course ladder, monster roster and settlement - [`minigame-muscle-dome.md`](../minigame-muscle-dome.md); the dome's command-screen SM `FUN_801D0748` is not in this image) |
| 6 | `0x801CEF54` | 0980 | Noa dance rhythm minigame (Disco King) |

<a id="these-vas-alias"></a>

### Aliased addresses

Every sub-id loads into the *same* slot-A base
`0x801CE818`, so a single init VA names a different function in each
overlay image - and in the field overlay it usually names no function at
all, just bytes inside an unrelated one. A `ghidra/scripts/funcs/` dump
filed under one of these addresses is only the minigame's code if it was
produced against that sub-id's PROT entry; a dump taken from the field
image decompiles to a fragment with uninitialised `in_v0`-style inputs.
Check the overlay tag in the dump header before using such a dump, and see [`static-overlay-pipeline.md`](../../tooling/static-overlay-pipeline.md)
for extracting the right image.

The PROT indices follow the overlay-loader arithmetic - `prot_index = param + 0x37F` in extraction index space (see [boot.md § overlay loaders](../boot.md#game-mode-state-machine)): the in-RAM TOC at `0x801C70F0` is raw `PROT.DAT` from byte 0 (byte-verified against the `door_warp_town01_to_map01` save state), so the resolver's `toc[idx+2]` start-LBA read is 2 entries above the extraction's per-entry indexing. The runtime image for each sub-id is the slice `[entry_start, next_entry_start)` (the resolver's size return), so the minigame entries' larger extraction footprints over-read into their neighbours.
