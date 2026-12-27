# Field script VM: opcodes 0x44..0x4F

Part of [the field script VM](../script-vm.md): `SPAWN_RECORD`, `STATE_RESUME`, `INVENTORY_CMP` and the `MENU_CTRL` outer dispatch.

## 0x44-0x4F (record-spawn / camera / render / state / move-block)

| Op | Mnemonic | Notes |
|---|---|---|
| 0x44 | `SPAWN_RECORD` | `[44, global_index]`, 2 bytes. Spawns a MAN partition-2 record as a new field-VM context. [Detail](#0x44-spawn_record). |
| 0x45 | `CAMERA` | Sub-dispatch on `op0 & 0xC0`: `0x00` = configure 10 sub-words (`5 + 2 * set_bits` bytes), `0x40` = LOAD (`FUN_801DBC20`, 20 bytes), `0x80` = SAVE (`FUN_801DE004`, 2 bytes), `0xC0` = APPLY (`FUN_801DAB90` + `FUN_801DAA50`, 4 bytes). Every arm falls through - see [Detail](opcodes-actor-ctrl.md#0x45-camera-arm-widths). |
| 0x46 | `VIEW_WINDOW` | Camera visible-tile-window setter (`0x1F8003E8..EB`, signed `[nearX, nearZ, farX, farZ]` tile offsets from the camera tile - see [`encounter.md`](../../formats/encounter.md#the-scratchpad-window-0x1f8003e8eb)). Long form `46 24 n0 n1 f0 f1` writes the four bytes directly; short form `46 a b` builds a window of half-width `a >> 1` in X about offset `-1` and `b >> 1` in Z about `+2`. Not fog. |
| 0x49 | `STATE_RESUME` | Tristate state machine on `_DAT_8007B450`, sub-cases 0..0xD. [Detail](#0x49-state_resume). |
| 0x4A | `WAIT_FRAMES` | `ctx[+0x54] += scratch_delta; if (sum < operand) return; else PC += default`. Frame timer. The operand is a signed halfword and the sum wraps at 16 bits (`sh`, re-read signed, `0x801E09D4..0x801E09F0`), so a negative operand passes at once. |
| 0x4B | `ANIMATE` | **VDF morph-lane arm** - the field sibling of move-VM op `0x0A`, not a clip select. Writes sub-entry `base + N` to `ctx[+0xB0+N]`, the up / down ramp velocities to `+0xB8` / `+0xC8`, weight 0 to `+0xA0`; sets `+0x10` bit 0x1000, `+0x62 = (+0x62 \| 0x1000) & 0xD3FF`, `+0x6C = count`. PC += 3 + count*4. See [field-ambient-fx](../field-ambient-fx.md#the-vdf-vertex-morph-chain). |
| 0x4C | `MENU_CTRL` | Outer-nibble-dispatched (16 sub-dispatchers). See [`script-vm-menuctrl.md`](../script-vm-menuctrl.md). |
| 0x4D | `BBOX_TEST` | Inside-box advances PC by 7; outside-box jumps to `pc + header_size + 4 + LE_u16(operand[4..6])` via `FUN_801E3614`. |
| 0x4E | `INVENTORY_CMP` | Compare-and-jump on party state; every sub-op 0..9 is the 7-byte compare-and-skip. [Detail](#0x4e-inventory_cmp). |
| 0x4F | `SCENE_REGISTER_WRITE` | Writes three `u16` values to `_DAT_801C6EA4 + 0x10/+0x12/+0x14`: the dialog box's frame style and origin. |

### `0x44` SPAWN_RECORD

Spawns a MAN partition-2 record as a new field-VM context. It unpacks a packed
triple via `func_0x8003D064`, then calls `func_0x8003BDE0` (ra `0x801DF098`) with
the gate forced to 1.

The operand is a **GLOBAL** record index, re-based into partition 2 (`- N0 - N1`) by
the dispatcher itself. The record's own C1/C2 story-flag gates still apply.

Live-probe-pinned: the opening chain's `opdeene` / `opstati` / `opurud` entry
scripts launch their prologue timelines this way (`44 23` / `44 21` / `44 32`). See
[`cutscene/opening.md`](../cutscene/opening.md#record-spawn-mechanisms-live-probe-pinned).

This opcode was once described as a counter, which is wrong.

The new record takes its first slice in the game frame that spawned it.
`FUN_80020DE0` appends its context to the actor list, and the list walk
`FUN_8002519C` reads each node's link before it ticks the node (`lw s1,(s1)` at
`0x800251D8`), so the walk reaches the record behind its spawner. The one
exception is a spawner that stands last on the list: its link reads zero, and
the record waits for the next frame.

What stands behind a record is whatever was appended since it was: the camera
mover `FUN_801DC0BC` of a live glide, an arc's helper and watcher, a colour
tween, a later record. A node that marked itself dead stays linked for two more
walks. Four films show both cases: `uru` `P2[30]` and `P2[34]` spawn with their
glide dead, and the new record reads its opening PC for a frame; `uru` `P2[32]`
spawns with `85` frames of its glide to run and `conc2` `P2[11]` behind other
nodes, and theirs is past its first slice on the vsync it appears. The system
script never stands last. Port: `World::record_spawn_waits_a_walk`, then
`World::step_last_helper_in_spawn_pass` or `CutsceneTimeline::waits_next_walk`.

### `0x49` STATE_RESUME

A tristate state machine on `_DAT_8007B450`, with sub-cases 0..0xD:

- **Idle** (`== 0`): arms it - spawns an effect-actor `func_0x80020DE0(0x8007065C,…)` and sets `_DAT_8007B450 = operand_ptr`.
- **Armed** (`!= 0, != 1`): `return param_2` - re-enters the SAME PC each frame until the actor writes `_DAT_8007B450 = 1` (the Done writer is field-overlay `FUN_801F159C`-class).
- **Done** (`== 1`): clears it and advances the PC.

A talk that reaches the op parks on it like any other context, and runs on from the Done edge when the screen closes.

A partition-2 record reads the Done edge a pass late: the op links the submode driver `FUN_801F159C` at the tail of list `0x8007C34C`, behind the record contexts in the walk `FUN_8002519C`, so a parked record reads the `1` the driver wrote on the next pass. A talk runs from its placement's node on a later list and reads it on the same pass: across `doman` `P1[18]`'s code lock `_DAT_8007B450` goes from the operand pointer to `0` in one vsync, and the next line opens there *(disassembly + capture)*. `bubu1` `P2[1]`'s Ra-Seru notice (`49 08 07 06 05`) retires on the pass from vsync `278` and the record leaves the op on the pass from `280` *(disassembly + capture)*; the port holds a record's park Armed for that pass (`SubmodeScreen::retired_this_pass`).

`doman` P1[18] acts on its `49 02` code lock in the same pass: it raises `0x36E` and `0x371` and sends Dr. Usha's assistants off.

Done sub-6/8/9/C/D jump through `LAB_801df898` (PC += 5). Done sub-0
(`0x801E08DC..0x801E0910`) reads its length from the **third** operand byte:
with `s6` the operand pointer (`s6 = op + 1`, the sub-op at `s6[0]`), it loads
`length = s6[2]`, walks an inline MES-shape payload from `s6 + length + 3`
with `FUN_8003CA38` (bytes above `0x1E`, a `0xCx` prefix taking its pair
byte) and advances PC by `5 + length + walked`. `s6[1]` is not read.

The town-shop form of the sub-0 payload - `49 00 00 [count][ids..][ASCII name\0]`
([`shop.md`](../shop.md#gold-shop-stock-source), parser `legaia_scene_formats::shop_stock`)
- is that layout: `length` is the id count (padding ids included) and the walk
is the shop name, so the Done arm itself resumes the talk on the line after
the record ("Thank you!"). `ropeway` P1[24] (`49 00 00 11`, seventeen ids,
"Items Shop") resumes 32 bytes on. If the length is read from `s6[1]` (`00` in every shop), the script continues five bytes in, inside the id list, and the bytes from the second id on decode as an extended `SysFlag.Set` (`DE DF E0`, index `0x8EE0`). The disassembler recognises the record with the same validation as the shop scanner and calculates its size in the same way.

The Armed park is the town01 name-entry hand-off (P2[3] `+0x02C6`); see
[`playthrough-coverage.md`](../../tooling/playthrough-coverage.md#s3-captured-the-town01-opening-is-the-name-entry-screen).

#### The name-entry screen (op-`0x49` `49 03 <char>`)

Retail's handler table maps sub `03` to the name-entry handler `FUN_801F03F0`
with no test of how the record was reached, and the port opens the screen
wherever the sub executes - the opening install and a replay of the record
(a card load, the comparison corpus's resume) alike, and in whichever context
runs it: `cave01`'s Noa prompt (`49 03 01`) sits in a record that plays as a
concurrent helper context, not as the modal timeline, and while the screen is open only that context waits. The operand is the party slot (`_DAT_8007B450 + 1`
after the `03` sub: `00` = Vahn at the town01 hand-off, `01` = Noa); the
field overlay's SM runs the screen and writes
the typed name **live** into the character record's name field at `+0x2A7`
(record base `0x80084708 + n*0x414`). Renderer `FUN_801E6B34`
(`ghidra/scripts/funcs/801e6b34.txt`), cursor cell at `_DAT_8007BB88`, SM
state at `_DAT_8007BB94` (1 = editing, 4 = the Yes/No confirm).

Traced geometry (draw-stream-pinned, 320x240 framebuffer pixels; overlay
base `(32, 99)` from the context's `+0xA/+0xC`):

- Two windows in the pause-menu filigree skin: the grid window at footprint
  `(24, 91, 272, 120)` and the name-field window at `(196, 71, 88, 28)` -
  the latter is the renderer's own `FUN_8002C69C(base_x+0xAC, base_y-0x14,
  0x48, 0xC)` centre rect plus the 8 px skin border.
- Charset grid (7 rows x 17 at `0x801F29F0`): glyphs from `base + (4, 4)`,
  15 px column pitch, 14 px row pitch, ink 7 white; `|` separators at
  columns 5/11 skipped; blank cells are selectable space glyphs.
- Working name at `(208, 79)` ink 7; a teal (`ink 5`) `_` caret 6 px after
  the name, blinking at 75% duty (`frame & 0x18`), limited to the 57 px field.
- Control bar at `y = 191`, ink 6 gold, three buttons resolved through a
  **`grid[cell + 2]`** sentinel read (`0x66`/`0x64`/`0x65`): "BS" at
  `x = 36` (backspace), the quoted default name at `x = 148` (**restores
  the template name** - live-verified against `+0x2A7`; there is no space
  button), "Select" at `x = 244` (end). Cursor anchors = cells 102/108/114;
  the SM opens on Select (initial cell `0x74`).
- Prompt "Select your name." at `(176, 32)`; the confirm state replaces it
  with "Is this name okay?" at `(172, 24)` + stacked teal "Yes" `(204, 38)`
  / "No" `(204, 50)` rows, hand on **No** at open, up/down moving it.

After the Done resume the timeline's post-naming beats animate the lead:
`A2 F8 30` then `A2 F8 31` (op-`0x22` ExecMove, P2[3] `+0x030B`/`+0x0352`)
land the player's `+0x4C` anim pointer on the scene ANM bundle's records
47/48 (`record = move_id - 1`, the same record space as op-`0x4B` NPC
cues). The first runs clamped (`AB F8 03` before it, `AD F8 08` waiting on
its end latch); the clamp is cleared right after the second, so it would
loop, but the `4A 3C` wait ends before one pass does and `A2 F8 01` hands
back to the walk. A retail capture from `s2_rimelm_town01`
([`autorun_player_clip_beat.lua`](../../../scripts/pcsx-redux/autorun_player_clip_beat.lua),
per-vsync player `+0x5C` / `+0x62` / `+0x68`) reads clip 48 (15 frames,
`+0x62 = 0x1D`) from cursor 8 to 232 in 58 vsyncs, then clip 49 (20 frames,
`0x15`) from 16 to 232 in 58 vsyncs - cursor 319 is its last position - then
clip 1. How the player's `+0x62` steers these clips is in
[`field-locomotion/clip-base-settle.md`](../field-locomotion/clip-base-settle.md#the-players-clip-control-word).
Engine port: `engine-menus::name_entry` (SM),
`engine-ui::menu::screens::name_entry` (draw builders + traced constants), and
the scripted-clip cue `World::locomotion.player_move_cues`.

### `0x4E` INVENTORY_CMP

Compare-and-jump on party state. **Every sub-op 0..9 is the 7-byte
compare-and-skip** - a raw jump table at `0x801CEE30` whose value loaders all join a
shared compare:

| Sub-op | Compares |
|---|---|
| 0 / 1 | char HP / MP `(cur, max)` pair - the only `max * arg >> 8`-scaled form |
| 2 | level byte `+0x130` |
| 3 | gold vs u16 (the inn gold gate, `legaia_scene_formats::inn_costs`) |
| 4 | **BIOS `Rand() & 0xFF`** (random-chance branch) |
| 5..8 | **slot table `0x801C6460[sub - 5]`** (read side of the `4C CA/CB/CC` writes) |
| 9 | coins vs u16 |
| 10 / 11 | gold / coin u32 compare (9 bytes) |
| 12..=15 | fall through |

Sub-ops 5..8 are not absolute jumps and sub-op 4 is not "rand = next PC";
both readings come from the collapsed decomp switch
([threads doc](../../reference/open-rev-eng-threads.md), op-0x4E details).
Ported: `field_disasm::decode_subops` + `engine-vm` `flow::op_4e`; the world host answers every loader - HP / MP and level from the roster records, `rand()` from the world's one stream, the slot table, gold and coins. The shipped forms lean on the slot table (loader 7 compare 1 is the commonest), gold (loader 3) and the random-chance branch (loader 4).

## 0x4C MENU_CTRL - outer-nibble dispatch

The 0x4C dispatcher's **outer high nibble** of `op0` selects 16 sub-dispatchers (party-leader change, menu sub-dispatch, party-view-swap, immediate-or-ramp slot writes, the collision-grid wall-paint at nibble 7, the large multi-purpose nibble-8 cluster, the inverted-Y / actor-spawn nibble-D cluster, the FMV-trigger and emitter nibble-E cluster, and more).

The **full** per-outer-nibble table, the 16×16 sub-dispatch coverage matrix, the actor-allocator + materializer wiring (`0x4C nibble-8 sub-0`), the immediate-or-ramp nibble-4 cluster, and the VRAM STP-bit nibble-D sub-4/sub-5 ops are in **[script-vm-menuctrl.md](../script-vm-menuctrl.md)**.
