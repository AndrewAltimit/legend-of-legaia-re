# RAM map + key globals

What lives where in the PlayStation's memory while Legend of Legaia (USA, `SCUS_942.54`) runs. Every address is a **VA** - a virtual address as the CPU sees it, written `0x8xxxxxxx` - and the page is ordered by address: the [region map](#region-map) says which region a VA falls in, and each region's section lists its globals lowest address first, so **grep it for your address**.

Four terms recur:

- **`gp`** is the MIPS global-pointer register, set once by the entry stub to `0x8007B318`. Most of the executable's globals are reached as `imm(gp)`, which an absolute-address search never sees; a row's `gp+0xNNN` is that form.
- **PROT** is `PROT.DAT`, the disc archive that holds the game's assets and its runtime code images, addressed by entry number (`PROT 0897`).
- **Overlay slot A / slot B** are two RAM windows, `0x801CE818+` and `0x801F69D8+`, that code images from PROT are loaded into at runtime. Every slot-A image links at the first base and every slot-B module at the second, and one of each is resident at a time, so an address in either window means different things in field, battle and menu mode. The overlay sections are split per image; see [Overlay slot A](#overlay-slot-a-0x801ce818).
- **The scratchpad** is 1 KB of separate on-chip RAM at `0x1F800000`, outside the 2 MB of main RAM. Legaia keeps the field-VM's transient flag word and several per-frame cells there, so a flag a script tests may not be in the 2 MB map at all. See [PSX scratchpad](#psx-scratchpad-0x1f800000-0x1f8003ff).

Rows carry their provenance: a `FUN_` address, a `ghidra/scripts/funcs/` dump path, or the cheat code that pinned them. Where a global's semantics are only partly understood the row says so.

## Region map

The PlayStation has 2 MB of main RAM, which the game addresses through the cached KSEG0 window `0x80000000..0x801FFFFF` (the same bytes also appear at `0x00000000` and, uncached, at `0xA0000000`). There is nothing above `0x801FFFFF`: on a retail console the next 6 MB of the window mirror the 2 MB, and only the 8 MB development hardware the heap init probes for has RAM there. The layout below is fixed by the `SCUS_942.54` header (`t_addr = 0x80010000`, `t_size = 0x6B800`, initial `sp = 0x801FFFF0`, which the startup code replaces with `0x80200000`), the heap init in `main()`, and the overlay load bases in `crates/asset/data/static-overlays.toml`.

| Range | Size | Region |
|---|---|---|
| `0x80000000..0x8000FFFF` | 64 KB | [Kernel RAM](#kernel-ram-0x80000000-0x8000ffff): exception vectors and the BIOS's own tables. |
| `0x80010000..0x80015E8F` | 24 KB | [`SCUS_942.54` image head](#scus_94254-image-head-0x80010000-0x80015e8f): jump tables, constant matrices, strings. |
| `0x80015E90..0x8006F17F` | 357 KB | [`SCUS_942.54` code](#scus_94254-code-0x80015e90-0x8006f17f): game code and the statically linked PsyQ libraries. |
| `0x8006F180..0x8007B7FF` | 50 KB | [`SCUS_942.54` data segment](#scus_94254-data-segment-0x8006f180-0x8007b7ff): static game tables, then the `gp` small-data block from `0x8007B318`. |
| `0x8007B800..0x800917FF` | 88 KB | [Static work area](#static-work-area-0x8007b800-0x800917ff): uninitialised globals, in the four parts below. |
| - `0x8007B800..0x8007BFFF` | 2 KB | [`gp` globals](#gp-globals-0x8007b800-0x8007bfff): mode and pad words, debug flags, battle / camera / sound globals. |
| - `0x8007C000..0x8008413F` | 32 KB | [Actor and mesh tables](#actor-and-mesh-tables-0x8007c000-0x8008413f): the global TMD pointer table, the actor allocator, the VDF table. |
| - `0x80084140..0x80085B57` | 6.5 KB | [Save block](#save-block-0x80084140-0x80085b57): the `0x1A18` bytes a save is composed from - character records, flags, item bag. |
| - `0x80085B58..0x800917FF` | 47 KB | [Work buffers](#work-buffers-0x80085b58-0x800917ff): the sound-driver work area, CDNAME table, pad history. |
| `0x80091800..0x801C5FFF` | 1234 KB | [Heap](#heap-0x80091800-0x801c5fff): scene bundles, models, sound banks, the battle context and actor pool. |
| `0x801C6000..0x801CE817` | 34 KB | [Resident buffers](#resident-buffers-0x801c6000-0x801ce817): the in-RAM PROT TOC, the XA clip table, libcd / SsAPI state. |
| `0x801CE818..0x801F7017` | up to 162 KB | [Overlay slot A](#overlay-slot-a-0x801ce818): one per-mode image at a time - field, battle, menu, a minigame, boot, FMV. |
| `0x801F69D8..0x801FA9D7` | up to 16 KB | [Overlay slot B](#overlay-slot-b-0x801f69d8): small paged modules - summon / cast, world-map render, battle stage. |
| `0x801FA9D8..0x801FFFFF` | 22 KB | [Free RAM and stack](#free-ram-and-stack-0x801fa9d8-0x801fffff): the stack grows down from `0x80200000`. |
| `0x1F800000..0x1F8003FF` | 1 KB | [Scratchpad](#psx-scratchpad-0x1f800000-0x1f8003ff): separate on-chip RAM, not part of the 2 MB. |
| `0x1F801000+` | - | [Hardware I/O registers](#hardware-io-registers-0x1f801000): DMA, MDEC, GPU, SPU. |

Two adjacencies are real rather than errors in the table. Slot B begins `0x640` bytes below the top of PROT 0898's extent, so the battle image and a slot-B module share `0x801F69D8..0x801F7017` and whichever loaded last owns it. And the heap's top end and the resident buffers are adjacent, with nothing between them.

The two overlay windows are filled independently. The slot-B modules pair with the slot-A image whose mode pages them:

```mermaid
flowchart LR
    subgraph A["Slot A at 0x801CE818 - one image at a time"]
        F["0897 field"]
        B["0898 battle"]
        M["0899 menu and title"]
        O["0895 boot, 0970 FMV, minigames, debug"]
    end
    subgraph S["Slot B at 0x801F69D8 - one module at a time"]
        W["0900 and 0901, field-time"]
        C["0903..0966 cast, 0967..0969 stage"]
        L["0978 background loader"]
    end
    F --- W
    B --- C
```

## Kernel RAM (`0x80000000-0x8000FFFF`)

The first 64 KB belong to the BIOS: the exception vectors (`0x80000080` general exception), the kernel's process / event tables and its own work area. The game reaches the kernel only through the BIOS call vectors (`A0` / `B0` / `C0`), via the PsyQ wrappers linked into `SCUS_942.54`, and no game global lives here.

One kernel word is game-visible state: `0x80009010` is the BIOS `rand()` seed. `A(2Fh)` (`0xBFC02200` in the SCPH-5501 ROM) loads it, multiplies by `0x41C64E6D`, adds `0x3039`, stores it back and returns `(seed >> 16) & 0x7FFF`; `A(30h)` `srand` (`0xBFC02230`) only stores it. Every `jal 0x80056798` in the game draws through it, so a save state's word there is the position of the game's one random stream. Engine `legaia_engine_system::rand::BIOS_RAND_SEED_ADDR`.

## `SCUS_942.54` image head (`0x80010000-0x80015E8F`)

The executable loads at `0x80010000`, and its first 24 KB carry no code - the first `jr ra` in the image is at `0x80016228`, inside `main()` (`FUN_80015E90`). What is here is data the code indexes: jump tables, constant matrices, PsyQ debug-name strings, and a few state words.

| Address | Type | Purpose |
|---|---|---|
| `0x80010B84` | `MATRIX` (ROM) | The **constant** base matrix the non-field view build `FUN_80026F50` folds in place of the per-mode one (`0x8007BF10`): `16384 * I`, a 4x scale. The two view builders belong to different modes. |
| `0x800111C4` | u32 | CD / XA **transport state word** - the 11 states `FUN_8003D764` walks. Engine mirror `xa_transport`. |
| `0x80014FA0` | u32[132] | Battle-applier **selector jump table**. 132 slots over 15 distinct targets; 116 of them point at the shared epilogue `0x800421A8`, so the space above `0x0E` is almost entirely empty. The one body above `0x0E` is slot `0x82` at `0x800421A0`, the Incense window top-up `FUN_80046870` (see `0x8007B600`), not a brightness ramp. |
| `0x800156EC` | text | The literal ASCII `MoveImage`, materialised by `FUN_80058490` for the PsyQ debug-name registration `FUN_80058170`. It identifies `FUN_80058490` as a `MoveImage` wrapper, not a sound-driver lane, so the table at `0x801F6418` holds VRAM **x** coordinates rather than cue ids. |

## `SCUS_942.54` code (`0x80015E90-0x8006F17F`)

Game code from `main()` up, the entry stub `FUN_80026C28` (the header's initial PC) in the middle, and the statically linked PsyQ libraries (libsnd, libspu, libcd, libgpu, libapi) towards the top; the last `jr ra` is at `0x8006F178`. Function entry points are catalogued in [`functions.md`](functions.md), not here. What this section lists is the instruction words third-party cheat codes patch, which make useful Ghidra anchors.

A GameShark code that writes `0x2400` to an instruction's **upper** halfword (`addr % 4 == 2`) turns it into `addiu $zero, $zero, imm` - the device's `nop` idiom ([`cheats.md`](cheats.md#codepatch)).

| Address | Effect | Cheat |
|---|---|---|
| `0x800422F4` | Writes `0001` over the `bne r2, r0, +2` inside the inventory-add clamp (`slti r2,r2,100` / `addiu r3,99` / `sb`); shortening the displacement makes the clamp always run, so every add stores 99. | `Bought Any Item / Find Items You Will Get 99 Quantity` |
| `0x8004309E` | `0x2400` over the inventory count-decrement instruction. | `Infinite Items All Slots` |
| `0x8004390E` | `0x2400` over a draw-call site. | `Remove Vahn's Chest` |

The fourth `CodePatch`-class code, `Maxed HP for All Characters`, writes `0x2400` to `0x8007EA96` - which is in the [static work area](#static-work-area-0x8007b800-0x800917ff), past the image's end, so whatever it patches is not `SCUS_942.54` code. The field overlay's `Walk Thru Walls` sites are listed under [the field overlay](#field--dialog--world-map-prot-0897).

## `SCUS_942.54` data segment (`0x8006F180-0x8007B7FF`)

The initialised data: static game tables (the mode table at `0x8007078C`, the trig and arctangent LUTs, the TMD descriptor table, the screen-element placements, the steal table), then from `0x8007B318` the `gp` small-data block, whose first `0x4E8` bytes are inside the image and whose rest continues into the static work area. Everything here means the same thing in every mode. Data segment start `0x8006F180` is the first byte past the last code: `50816` bytes to the image end, zero `jr ra`, `disc-coverage.py`'s `data_floor` for SCUS.

| Address | Type | Purpose |
|---|---|---|
| `0x8006F4C8` | i16[2049] | **Arctangent table.** Quarter-turn ratios for the bearing resolver `FUN_80019B28`, which quadrant-selects on the signs of `dx` / `dz`, divides the minor axis by the major and indexes here. Reproduced entry-for-entry by the engine's `camera_zone::atan_q11`. |
| `0x8007050C` | char[] | **Resident scene-name string** - an *output* of the scene-change request, not an input: the name-based packet `FUN_8001FD44` copies the destination name here (`0x8001FD94..0x8001FDB8`) before it spawns the streaming actor, so it flips at the request, a fade-out hold before the destination loads, and overwriting it leaves the replacement in place while the original scene loads. A probe that times scenes off it charges each fade-out to the destination. |
| `0x80070536` | i16 | Bound voice id of the field-BGM sound source (`0x8007052C + 0xA`; the id `FUN_80026478` resumes). Runtime-written at track attach (`0` in the static image); read by `FUN_800267A8` and the battle-intro phase 0 (`FUN_801CF5BC`) as the `SsSeqSetVol` slot argument. |
| `0x8007057C` | record | Second sound-source record, sibling of the field-BGM record `0x8007052C`; op `0x35` sub-op 8 (`FUN_80019898`) replays its sequence. Its id is whichever of 1 / 2 the BGM record does not hold, and every catalogued state holds it unstreamed or inactive. |
| `0x80070644` | actor template | Third record of the static actor-template table at `0x800705FC` (`+0x02` id `0x15`, flag word `0x80`, initial state `1`, `+0x08` tick `FUN_801D820C`). Materialised by exactly one site on the disc - the `lui`+`addiu` pair at `0x801D8370` inside the actor-clone helper `FUN_801D835C` - so the clip timer runs on the clone field-VM op `0x4C` sub-1 sub-op `0x14` spawns and nothing else. See [`functions/game-modes.md`](functions/game-modes.md#801d820c). |
| `0x80070764` |  | Baka Fighter: camera-glide record (ten step / target pairs), filled by the overlay's `FUN_801D6910` / `693C` / `6968` / `6994` and consumed by SCUS `FUN_80021248`. |
| `0x8007322C` | 4 x 16 B | **Field-fog quad UV rows.** Four 16-byte rows, one per fog sheet, sitting between the trig LUT's end and the TMD descriptor table at `0x8007326C`; the field render pass stages them into scratchpad `0x1F8002D0` and the emitter `FUN_8003F86C` copies word `k` into the packet's vertex-`k` UV slot (`+0x0C` / `+0x14` / `+0x1C` / `+0x24`). Each row carries CLUT `0x7640` and texture page `0x27`. |
| `0x8007326C` | u8[8] x 6 | TMD per-mode descriptor table (8-byte stride x 6 entries) - [`tmd.md`](../formats/tmd.md). |
| `0x8007329C` | ptr[2] | The two words between the TMD descriptor table's last row and the widget class table `DAT_800732A4`: pointers `0x8007B41C` and `0x8007B418`. Role unidentified; recorded so they are not mistaken for the head of the class table. Everything below them back to `0x8007326C` is that descriptor table's own six rows, not a separate block. |
| `0x800732A4` | 12 B/row | Nine-slice **style descriptor table**. Row = `[kind, clut byte, tile-set index, ...]`; kind picks the emitter arm, the CLUT byte becomes `0x7FC0 + n` (style `0x03` -> `0x7FC2`, styles `0x01`/`0x02` -> `0x7FC4` / `0x7FCC`). |
| `0x80073A00` | tiles | Nine-slice **tile set 0** - the eight corner/edge/centre tiles style `0x03` lays, byte-identical to the 36-`SPRT` capture of a post-battle report band. Sets 3 and 4 are the HUD plaques'. |
| `0x80073F00` | i16 | Dialog pager **automatic-press countdown**. Field-VM op `4C 89` writes it (its only writer, 37 sites in 12 scenes); while it is positive each state-`0x19` call of `FUN_801D84D0` subtracts the frame step, and the call that reaches zero clears it and presses confirm (`0x801D8F4C..0x801D8F88`). Engine `DialogState::auto_press`. |
| `0x80073F14` | u8[8] | Compass **axis bitmask** table read by motion-VM ops `0x37` / `0x41`'s eight-direction walk, indexed `b0 & 7`: `1` = `+Z`, `2` = `-Z`, `4` = `+X`, `8` = `-X`, combined for the diagonals (bytes `02 0A 08 09 01 05 04 06`). Bitmasks, not signed steps ([`motion-vm.md`](../subsystems/motion-vm.md)). |
| `0x80073F20` | u8 | The string writer's **width-table entry for byte `0x04`** (`0x80073F1C + 4`): `0x0C` after the field-subsystem reset `FUN_800353E0` (through the setter `FUN_8003C110`), `0x10` where a menu painter widens it around a draw. It moves only a string that carries byte `0x04`; the port drops it with the menu painters ([`field-menu/windows.md`](../subsystems/field-menu/windows.md#ported-painters)). |
| `0x80074358` | u32[4] | Global ability bitmask, 128 bits. Written by `FUN_80042558` (ORs the per-character ability blocks `char+0xF4` of all three character records into it - `k < 3` at `0x80042D8C`, no party-membership test, so a member who has left still contributes); read by `FUN_800431D0` (bit test) - [accessory passives](../formats/accessory-passive-table.md). |
| `0x8007668C` | u32[12] | Bank-3 cluster-A primitive-handler table, kinds 8..19 (`0x8004409C` .. `0x800453BC`, last slot `FUN_80045BB4`). |
| `0x800766FC` | u32[8] | **Camera-relative direction ring** `DAT_800766FC` (`SCUS_942.54` file `0x66EFC`): `1000 3000 2000 6000 4000 C000 8000 9000`, walked by `FUN_800467E8` with the scene-authored octant `gp+0x2D8` (`0x8007B5F0`). Eight **words** - the remapper loads with `lw` and steps by `addiu 4` (`0x80046818` / `0x80046834`). |
| `0x80076BBC` | 4 x 12 B | Muscle Dome **direction-chip seat** array (SCUS file `0x673BC`, immediately before the placement table). Seat x per command slot = `176 / 216 / 216 / 256`; case `9`'s four-iteration loop reads `+0` per slot and then subtracts `(cost - 30) * K[slot] / 2`. See [`minigame-muscle-dome.md`](../subsystems/minigame-muscle-dome.md#the-pennant-geometry-is-linear-in-the-commands-ap-cost). |
| `0x80076C10` | u8[0x18] x 103 | **Screen-element placement table** - 103 initialised records of `0x18` bytes, running to `0x800775B8`. Three subsystems index it and each named it after itself; they are one table. [Details ↓](#0x80076c10---one-table-three-names) |
| `0x80077498` | placement record 91 | HUD element `0x5B`, the battle message bar (payload pointer `0x800774AC`) that carries the steal / thief-return captions; slides from `(16, 236)` to `(16, 194)`. |
| `0x80077828` | u8[] | **Per-monster steal table** (`DAT_80077828`). Indexed by 1-based monster id at `+id*2`; each entry is `[steal_chance_pct: u8, steal_item_id: u8]` (chance first). What the Evil God Icon steals - NOT in the PROT 867 record. See [`docs/formats/steal-table.md`](../formats/steal-table.md); parser `legaia_game_tables::steal_table`. |
| `0x80077998` | u8[5] per character | **Rot limb object ranges** for the battle per-actor draw `FUN_80048A08`, one five-byte row per roster character, indexed `0x8007BD10[seat] - 1` (`addiu t1,t1,0x7998` at `0x80048C48`, row stride formed as `(id - 1) * 5`). For a party seat whose battle actor's `+0x16E` carries Rot bit `0x08` the draw dims mesh objects `row[0]..=row[1]`, bit `0x10` dims `row[2]..=row[3]`, bit `0x20` dims every object from `row[4]` up. See [`renderer.md`](../subsystems/renderer/battle-actor.md#rotted-limbs-draw-dark). |
| `0x80077A38` / `0x80077A4C` / `0x80077A64` / `0x80077A70` | caption templates | Steal "took" / "recovered" / steal-result / "recovered all" templates composed by `FUN_8004AD80`'s death-spoils arm, with tails at `0x8007B690` / `0x8007B694` / `0x8007B698`. |
| `0x80078630` | u8[6] per character | **Rot CLUT windows** for the status CLUT pass `FUN_8004CE2C`: three `[lo, hi)` byte pairs per roster character, indexed `0x8007BD10[seat] - 1` (`addiu s7,v0,-0x79d0` at `0x8004D698`). Rot limb bit `0x08 << n` tints entries `lo..hi` of party CLUT row `481 + seat` blue. See [`battle.md`](../subsystems/battle.md#per-frame-actor-maintenance-fun_8004ce2c). |
| `0x800788B8` | u16[0x110] | Streamed-**voice** clip duration table (index = cue id - `0x100`), read by both the arts shout and the Seru cast voice; `FUN_8004FE5C` and `FUN_8004FCC8` convert to sectors as `(raw*60 + 99)/100`. Live rows run to index `0x10F` with interior zero runs (`0x37..0x40`, `0x78..0x88`, `0xE8..0x10A`), and **neither reader bounds the index** - the only test is `id >= 0x100` - so a consumer that stops short drops the high rows silently. |
| `0x80078DFC..0x80078E0F` | u32[5] | Statically-linked libgpu `MoveImage` packet template: `[tag 0x04FFFFFF][GP0 0x80000000][src yx][dst yx][wh]`. `FUN_80058490` (MoveImage) patches src/dst/wh in place per call, then submits through the driver vtable at `*(0x80078D4C)+8`. The frame-clear fill template (`x=0, y=4`, 320×224) sits just above at `0x80078DC0`. |
| `0x80078E84` | i16[192] | **Square-root mantissa table** for the PsyQ-shaped `SquareRoot0` leaf `FUN_8005B0B8` (`lh t5,-0x717c(t5)` at `0x8005B11C`), which seeds GTE `LZCS` with the argument, reads the leading-zero count back off `LZCR` and shifts the looked-up mantissa by half the exponent. |
| `0x800797D8..0x8007A83F` | struct + stack | **PsyQ interrupt-callback state and its private stack.** `ResetCallback` (`FUN_8005FF20`) zero-fills the block at boot (`FUN_8006046C(0x800797D8, 0x41A)` at `0x8005FF78`) and stores the callback stack top `0x8007A7F0` at `0x80079814`, so bytes patched into the image here do not survive. [Details ↓](#0x800797d8---the-callback-stack) |
| `0x8007A6BC` | u16 | Shared "currently-acting character" HP/MP scratch. Cheat: Every "Infinite HP/MP" cheat hits this first. |
| `0x8007A894` | u16 | Frame-pacing logic timer. Cheat: `Slow Motion` writes `0x68FB`. |
| `0x8007A940` | table | SsAPI per-note pitch / per-voice volume exponential lookup table (read by `FUN_80066E50` / `FUN_80067550`). |
| `0x8007B318..0x8007B31B` | u8[4] | The four **trigger-block per-kind record strides** `gp[0..3]` = `4, 4, 4, 8`, read by the sub-table walker `FUN_801D5AE0` - the first bytes at the `gp` base itself. Kind 2 is the height-override band; its one runtime writer is field-VM op `0x4C` sub `0x83` at `0x801E20A8`. |
| `0x8007B380` | u8[12] | Per-extension flag / mode bytes ahead of the sound path strings (`00 01 FF FF FF FF 00 00 00 02 00 00`). |
| `0x8007B38C` | text | Path prefix `"sound\"` for streaming-asset loads. |
| `0x8007B394` | text | `".spk"` extension. |
| `0x8007B39C` | text | `".LZS"`. |
| `0x8007B3A4` | u8[3] + u8[3] | Equipment-swap selector tables for `FUN_8001EBEC`: three equip-condition byte offsets at `+0x00` (`03 02 03`) and three patched-group indices at `+0x04` (`03 05 03`). They sit between the sound path strings but are not sound data ([character-mesh.md](../formats/character-mesh.md#10-group-cap--equipment-conditional-swap)). |
| `0x8007B3AC` | text | `"bse.dat"` master file name. |
| `0x8007B3B4` | text | `".dpk"`. |
| `0x8007B3BC` | text | `".MAP"`. |
| `0x8007B3C4` | text | `".PCH"`. |
| `0x8007B3D4` | text | `".pac"`. |
| `0x8007B3DC` | text | `"STR"`. |
| `0x8007B424` | u16[3] | The **Ra-Seru equip byte** per character, `3, 2, 3` (`lui 0x8008` / `addiu -0x4bdc` at `0x801DA5D0`); the exact complement of the weapon table below, so neither is a constant across the party. |
| `0x8007B43C` / `0x8007B440` | u32 / u32 | **Pause-menu exit code** and brightness level of the session `FUN_801ED308`: it ramps `0x8007B440` (clamped `0xF2`) and parks on the code, which the menu overlay writes `1..5` (`4` / `5` from the Door of Light / Door of Wind Use screens `FUN_801D8A58` / `FUN_801D8B90`) and raises by `3` on close (`0x801DC9E0`). |
| `0x8007B450` | ptr / u32 | **Op-`0x49` submode cell** (field-VM `STATE_RESUME`): `0` idle, `1` done, otherwise the operand pointer of the active submode descriptor - the arm stores the inline record's address here and re-enters until the actor writes `1` ([`script-vm/opcodes-spawn-state.md`](../subsystems/script-vm/opcodes-spawn-state.md#0x49-state_resume)). The Incense expiry installs record `0x801F2278` the same way, and the world-map destination picker reads its `[+1]` / `[+3]` entries. The cheat database calls it a "menu-request register" because poking a record pointer opens a submode. Cheat: `Save Anywhere`, `Status Modifier Menu`, `Shop Modifier`, `End of Game Stat Page`. |
| `0x8007B464` | u32 | Nine-slice **style** selector (`gp[+0x14C]`). `FUN_8002C69C` indexes `0x800732A4 + style*12` with it and `jr`s the table at `0x80010D18` on the descriptor's byte 0. Style `0x03` is the post-battle report band; `0x01` / `0x02` are the HUD plaques. |
| `0x8007B48C` | per-char | The **equip mask** the SCUS candidate builder reads for the armament rows (`lui`/`addiu` at `0x80031538`). It is the builder's own copy, not the menu overlay's `0x801E43F0`, and the Goods rows read no mask at all. |
| `0x8007B5FC` | u32 | Encounter step counter - one word across doors, not reset per scene. Written from five sites, every one a `FUN_801DDF48` roll: SCUS `0x8003AC90` (adds half a roll while below 487), `FUN_801D1EC4` at `0x801D1F6C` (when `<= 0`), op `0x3E` at `0x801E076C`, `4C EC` at `0x801E34F8`, and the copy inlined in `FUN_801D9E1C`; read and stored as a word. Outside the saved window: its `SCUS_942.54` file value is `0x3CE` (974), which it holds after power-on and a card load, so the first battle after a cold load in a rate-18 region is rolled on step 55. Cheat: `No Random Battles` writes `0x0377`. |
| `0x8007B600` | u32 | **Incense window** (`gp+0x2E8`), in walk-regen ticks. `FUN_80046870` (item class `0x82`, `jal` at `0x800421A0`) adds `0x40` and caps it at `0x100`; the walk tick `FUN_801D0B90` drains it (`0x801D0CD4`), on field and kingdom overworld alike (`FUN_801D1344`'s `jal` at `0x801D16EC`), and at zero installs record `0x801F2278` as `_DAT_8007B450`. While it is non-zero the region encounter roll `FUN_801D9E1C` skips its whole roll (`0x801DA174`); the Use list greys Incense from `0xE0` (`FUN_80046898`). See [`field-menu/items.md`](../subsystems/field-menu/items.md#command-sub-flows-use--throw-out--arrange). |
| `0x8007B604` | u8 | The encounter **roll hold**, an unsigned byte: the system entity's idle state (`FUN_801DA51C`, `0x801DA580..0x801DA598`) spends one game tick of it in place of the region reader. The touch post `FUN_801D5B5C` stores `8`, a record spawn `FUN_8003BDE0` stores `4`. |
| `0x8007B606` | u8 | **Field-camera ease enable** (`gp+0x2EE`) - the developer menu's CAMERA row prints it as `OFF` / `ON` (strings `0x801F318C`). Seeded by the new-game data init `FUN_80034A6C` as `_DAT_8007B868 == 0` (SCUS `0x80034B60`), so it is `1` in retail and `0` on the dev/dual-mode leg; its only other writers are the developer menu's CAMERA row (`0x801EAD38`, `0x801EA1C8`). While it is zero the per-frame ease `FUN_801DB510` takes its pin leg (`0x801DB820`): the focus is set to the negated player position and the shake tail runs, but nothing composes or eases - it does not return at once. See [`encounter.md`](../formats/encounter.md#man-section-3-the-camera-region-table). |
| `0x8007B607..0x8007B627` | block | **Field-camera parameter block** - one scene camera-region record after `FUN_801DBC20` has split it. `+0x00` mode/strength byte (high nibble picks the composer arm), `+0x01..+0x04` the sweep and floor-coupling bytes, `+0x04` high nibble the ease-shift code, then the mode's own words at `+0x05`, `+0x09`, `+0x0D`, `+0x11`. It is the composer's input, not the live camera: `FUN_801DAB90` turns it into the staging descriptor at `0x801F3580` and only the ease writes the live globals. |
| `0x8007B62C` | ptr | **Live screen-effect actor** - the pool slot field-VM op `0x34` sub-0 keeps its colour tween in. The arm retires whatever it names (`+0x10 \|= 8`) before spawning the walk-out, and an all-zero operand stores zero here and leaves without spawning, which is how a beat ends. See [`cutscene/tint-sepia.md`](../subsystems/cutscene/tint-sepia.md#the-arm-is-a-pair-and-the-sub-op-byte-carries-both-selectors). |
| `0x8007B648` | u8 | `gp+0x330`, the battle-load stage: below `0x80` the loader `FUN_80052770` runs; `0xFF` while the battle runs (`0x80046EEC`). The ghost pass's `lb` at `0x800470EC` reads it negative on every battle state. |
| `0x8007B64A` | u8 | Battle **stage id**, the byte that selects which stage image is paged into slot B: `2` / `3` page PROT `0968` / `0969` and `0` skips the load. Every access is `gp`-relative. [Details ↓](#0x8007b64a---the-battle-stage-id) |
| `0x8007B64B` | u8 | **backdrop last-object keep flag** (`gp+0x333`). Zero means the battle scene loader `FUN_800513F0` removes object index 1 from both backdrop actors' part lists (`0x80051ABC..0x80051BAC`) - the Muscle Dome arena's dust decal is trimmed this way. One writer: the field handoff `FUN_801D9E1C` at `0x801DA0AC`, `(s2[+8] >> 5) & 1`. Readers `0x80051ABC`, `0x80046D34`, 0979 `0x801CF700`. Capture-confirmed `0x00` through a Muscle Dome contest (zero writes). |
| `0x8007B650` | u8[4] | The `K` weights `[2, 1, 1, 0]` of that re-centring term (SCUS file `0x6BE50`, followed by the `Auto` / `Command` strings - which is what fixes the file/VA pairing). `K` makes the arm chip grow *away* from the D-pad glyph between the pair. |
| `0x8007B6A8` | u8 | Save-anywhere allow flag: `MAN[1] & 1`, stored by the scene installer `FUN_8003AEB0` (`sb` at `0x8003AF54`); the same bit raises the fog cap `0x8007BCB0` to `0x48` (every kingdom overworld). Cheat: `Save Anywhere (Press Select+X)` (writes a halfword). |
| `0x8007B6AC` | u32 | The clip override's **references**: written by `4C CE` (`0x801E2A30`) and zeroed at scene entry (SCUS `0x8003B6F0`); read by the settle, op `0x22`'s player arm (`0x801DEA04`), op `4C 51`'s player arm (`0x801E19B4`) and the unreferenced `FUN_801E58A8` - not by op `0x43` sub-1. |
| `0x8007B6B0` / `0x8007B6B4` | i32 / i32 | The **kind-0 warp timer** and the **post-warp pad hold**. `FUN_801D1EC4` arms the timer to `0x26` on a kind-0 crossing, counts it down by the frame delta, and at zero stores the hold `0x28` and parks the timer at `-1000`, which the system channel's `FUN_801DA51C` clears to `0` the same tick (`0x801DA7D8`); the player tick `FUN_801D1344` drains the hold and skips the pad controller while the timer is positive or the hold non-zero ([`field-locomotion/timed-warp.md`](../subsystems/field-locomotion/timed-warp.md)). |
| `0x8007B6C8` | u32 | **PROT 0978 staged-background-loader phase word.** SCUS's `FUN_80025358` owns phases `0` and `1` - phase 0 issues `FUN_8003EC70(0x53)` (extraction 0978) and bumps the word, phase 1 waits on `FUN_8003DE7C(1)` and bumps again - and from phase 2 it `jal`s the paged module's `FUN_801F6B24`, which uses the same word as the index into whichever of its two arm tables `_DAT_8007BAC0` selects. Zeroed by the mode-INIT core reset, the door warp `FUN_80025980`, the field MAIN INIT (`0x801D6C54`) and the arena init. `see ghidra/scripts/funcs/80025358.txt`. |
| `0x8007B6D0` | u32 | **World-map dev counter** (`gp+0x3B8`). Booted clear by `sw zero,0x3b8(gp)` at `0x80015F64`; its only non-zero writers disc-wide are the debug menu's store at `0x801CED54` (PROT 0971) and the pad-driven 12-bit ring at `0x801EA00C` / `0x801EA030` in the field overlay, which increments on pad bit `0x2000` and decrements on `0x8000`. While bit `1` is up, the actor allocator `FUN_80020DE0` stamps `actor[+0x42] = 2` at `0x80020EC0`, so every actor allocated under it draws through the table-driven mesh renderer ([`renderer.md`](../subsystems/renderer/mesh-leaf.md#the-disc-does-ship-writers-of-0x42)). |
| `0x8007B6D8` | u16[4] | Pending-SFX cue ring (counter = battle ctx `+0x9`, wraps past 3). Written by the cue router `FUN_8004FE5C` (and directly by minigame overlays), drained by `FUN_80016B6C` against the SFX descriptor table. Engine mirror `legaia_engine_battle::sfx_cue`. |
| `0x8007B6F4` | u16 | GTE `H` projection register (focal length / zoom), written through `setCopControlWord(2, ...)`; op `0x45` param 9 commits it, and the world-map top view steps it +/-4 per D-pad frame. A retail `dolk` field state holds `768`. The "camera mode word" / "small maps" labels are the cheat database's, off the same word outside world-map mode - see [`world-map.md`](../subsystems/world-map.md). Cheat: `Control Camera` and `Small Maps`. |
| `0x8007B6F8` | u32 | **Kingdom-TMD prefix offset**: the count of party-character TMDs that precede the scene's TMDs in `DAT_8007C018`, added to a model index by the world-map dispatcher, motion-VM op `0x0E` and field-VM `4C D8`. `dolk` field-scene snapshot = `5`. [Details ↓](#0x8007b6f8---the-kingdom-tmd-prefix-offset) |
| `0x8007B724` | u32 | `gp+0x40C`: the last **sustained** SFX id the drainer keyed, `-1` after the teardown `FUN_80017910`. The battle cue funnels' dedupe compare. |
| `0x8007B750` | u32 | Sound flag word coordinating the BGM track-swap handshake (bit 1 = pause, bit 2 = set by BGM sub-op 6 and read by the field per-scene initializer at `0x801D6A84` / `0x801D6B88` to skip its BGM ramp-and-close and the key-off of voices `0x10..0x17`, and by the poller `FUN_800243F0`, which latches any start without loading it while it is up, bit 3 = load settled, bit 4 = release ack; `FUN_80026478`'s re-attach also needs `_DAT_8007B438 == 0`, which holds in every library state); full bit map + writer census in [`audio/bgm-swap.md`](../subsystems/audio/bgm-swap.md#the-track-swap-handshake-fun_800243f0--op-0x35-sub-op-0xa). |
| `0x8007B75C` | ptr | **PROT 0874 section-1 buffer pointer** - the party / character animation-clip bank (`actor[+0x10] & 0x01000000`); live `map01`: `0x801589E4`, 23 clips. Allocated at `gp[+0x6C8]` bytes by `FUN_8001E1B4` immediately before its section-0 sibling (`sw v0,-0x48a4(at)` at `0x8001E2DC`). |
| `0x8007B76C` | u32 | The sibling of `0x8007BACC` on the same unreachable path. No writer is visible to the reference sweeps - which is weaker than "none", since `0x8007BACC`'s only store sits in a `jal` delay slot. |
| `0x8007B774` | u32 | Install counter for `DAT_8007C018`. Bumped by `FUN_80026B4C` on each install. `dolk` field-scene snapshot = `0x8F` (143 entries installed). |
| `0x8007B790` | u16[3] | Head of the live **camera rotation trio** - `0x8007B790` pitch, `0x8007B792` yaw, `0x8007B794` roll, the GTE `RotMatrix` angles (12-bit, `0x1000` = one turn). The field follow camera eases the pitch and the yaw toward the staging descriptor at `0x801F3580` (`FUN_801DB510`); the roll is not in that list. "Zoom-state register" is the cheat database's label for the word it pokes, not what the word is. Cheat: `Control Camera` reads here. |
| `0x8007B7AC` | mode | Mode-dispatch cell, read as the **outgoing / previous** game mode. `FUN_8001DCF8:370` tests `_DAT_8007B7AC == 1` beside its `_DAT_8007B83C` compares against `0x0E/0x02/0x18/0x14`, and the mode-entry prologue `FUN_80016230` gates its field-state snapshot (player XZ into `0x80084568`/`0x8008456C`, `_DAT_8007B8B8 = 1`, the actor-pool park into VRAM) on `== 3`, MAIN MODE. Inferred from the guards' purpose; no writer is pinned. Provenance: `ghidra/scripts/funcs/8001dcf8.txt`, `80016230.txt`. |
| `0x8007B7B0` | u32 | Ambient base colour: `0x808080` on every overworld state; field-VM `4C 10` writes it, and `FUN_80026CE4` copies it into `0x1F800398`. |
| `0x8007B7C0` | u32 | Previous-frame held mask: `FUN_8001822C` keeps the word it just built here (`s1 = 0x8007B7C0`, stored after the edge masks are formed). |
| `0x8007B7C4` | u32 | Changed-this-frame mask (`held ^ prev`, `FUN_8001822C`). |
| `0x8007B7CC` | u32 | Save / title block-grid cursor, linear `col + row*5` over the 5x3 grid; three references disc-wide (all PROT 0899), single writer `0x801DED2C`. |
| `0x8007B7DC` | `void *` | VDF buffer pointer. Set by asset-dispatcher case 7. `FUN_8001FBCC` walks each sub-entry and writes a parallel pointer table at `0x80083E58` (consumed by `FUN_801D77F4` for actor instance bring-up). The `4C D8` spawner indexes the buffer itself, not that table: a body is `base + u32_at(base + 4 + idx*4)`, and the body opens with its own `u32` record count. |
| `0x8007B7E0` | ptr | **Field-fog particle pool.** `+0x00` free-list top (`i16`), `+0x02` the record count the walker loops on, `+0x04` free entries, and eighty `0x18`-byte records from `+0xA4`. The pool walk `FUN_8003F348` reads the count at `+0x02`, strides `0x18` from `+0xA4` and runs `FUN_8003F3FC` on every record whose `+0x05` is non-zero. `see ghidra/scripts/funcs/8003f348.txt`. |
| `0x8007B7EC` | u32 | Append counter for the table above - the index `FUN_8001FBCC` writes at, post-incremented. The routine mirrors the index it just used into `gp+0x6FC` *before* bumping this word, so the two differ by one at every instant outside the routine. |
| `0x8007B7F8` | ptr | Pointer to the **cosine** view of the shared trig LUT - `0x8007122C`, the sine base offset by a quarter turn. Installed by `FUN_80026BE0` (`0x80026C0C`). |

## Static work area (`0x8007B800-0x800917FF`)

Everything from the image's end to the heap base is uninitialised global storage. The PS-X EXE header declares **no** BSS (`b_addr = 0, b_size = 0`), so the BIOS clears none of it: a cell here holds what the code stores, and a cell nothing stores is not guaranteed zero by the loader. The area holds four things, in address order: the rest of the `gp` block, the actor and mesh tables, the **save block** (`0x80084140..0x80085B57`, the `0x1A18` bytes a save is composed from), and the work buffers above it.

### `gp` globals (`0x8007B800-0x8007BFFF`)

<a id="debug-flags"></a>The second half of the `gp` small-data block: mode and pad words, the debug flags, the battle and camera globals, the sound handshake. `0x8007B83C` is the master mode selector; the pad words are `0x8007B7C0` (previous), `0x8007B850` (held), `0x8007B874` (newly pressed); the debug and build-mode switches are `0x8007B868`, `0x8007B8C2` and `0x8007B98C` / `0x8007B98F`.

| Address | Type | Purpose |
|---|---|---|
| `0x8007B806` | s16 | Record count of the define table above. |
| `0x8007B81C` | ptr | Pointer to the **sine** base `0x80070A2C` (`FUN_80026BE0` at `0x80026C00`). The table is `4096 * sin(2*pi*i / 4096)` over 5120 `i16` entries, `0x80070A2C..0x8007322C` - one revolution plus the quarter turn the cosine view needs, which is why consumers mask the angle with `0xFFF`. |
| `0x8007B820` | u32 | Title **row counter / 2-option cursor** for sub-mode `0x10`; `AttractIdle` steps it free-running and wraps it with `andi v1,v1,0x1` at `0x801DDC00`. Up/down are `pad & 0x1000` / `0x4000` (the packer's own map - `0x1000` Up, `0x2000` Right, `0x4000` Down, `0x8000` Left), confirm `0x844`. |
| `0x8007B824` | u32 | Per-pack start index into `DAT_8007C018`. Set when a new pack begins, read by `FUN_8001E928` / `FUN_8001E890` post-install to update `DAT_8007B6F8`. `dolk` field-scene snapshot = `0`. It is also the **second** model base the scripted motion VM's op `0x0E` binds against: the op splits its operand unsigned at `0xF0`, low operands resolving through `DAT_8007B6F8` and high ones through this word. `FUN_8001EBEC` reads it to address the three active-party battle-TMD pointers `DAT_8007C018[0x8007B824 + 0..2]` for the equipment-conditional mesh swap. |
| `0x8007B828` | u32 | TMD-magic-mismatch error bits, and the scripted motion VM's assert cell: the `b1 & 0xC0 == 0xC0` encoding of ops `0x10`/`0x11`/`0x12` stores `0x3039` here and then dereferences null, so the word is what a crashed frame leaves behind. Set by `FUN_80026B4C` when an input fails the `*(input)==0x80000002` check (only flags the error; does not reject the install). `dolk` / `geremi` field-scene snapshots = `0x00000000` - every installed entry passes the magic check. |
| `0x8007B83C` | u16 | **Next game-mode index** - the master mode selector (stored via `sh`) the per-frame dispatcher reads: `0x02` / `0x03` field INIT / MAIN, `0x14` / `0x15` battle INIT / MODE, `0x16` / `0x17` the menu and title (`CARD`), `0x1A` STR FMV. It also indexes the mode table at `0x8007078C`. [Details ↓](#0x8007b83c---the-front-end-mode-chain) |
| `0x8007B840` | ptr | MOVE2 buffer base - the type-`0x0B` high-id animation-clip bank (`actor[+0x5C] >= 0x400`). |
| `0x8007B850` | u32 | Per-frame **held** button mask (built by `FUN_8001822C`; the word field-VM op `0x42` mode 1 tests against the compass at `0x801F28D0`; retail truncates to port 0's low 16 bits - port 1 fills the high half only under `0x8007B98C != 0`). Packed layout, not the raw pad word: face/shoulder byte in bits 0-7, dpad/system byte in bits 8-15. Engine mirror `legaia_engine_system::retail_pad`. |
| `0x8007B854` | u32 | **Ambient-particle master gate.** Raised by field-VM op `0x4C` outer nibble 3 sub-`0` (`sw v0,-0x47ac(v1)`, `v0 = 1`, at `0x801E0F38`) and cleared by sub-`1` (`sw zero,-0x47ac(v0)` at `0x801E0F44`), both in a `j` delay slot off the 16-entry table at `0x801CEEB8`. Six references disc-wide: two SCUS clears (`0x800259AC`, `0x8003B690`), the field render pass at `0x80026EBC` which stages the particle table into scratchpad when the word is set and the game mode is `3`, the emitter's own load at `0x801D605C`, and the two script stores. Not an input lock. |
| `0x8007B85C` | ptr | **DATA_FIELD bundle base**, the `0x62C00`-byte staging buffer the per-stage init `FUN_8001E1B4` allocates. Scene bundles, the battle side-band part pool (`+0x44000`) and the streaming chunk requests all land in it. |
| `0x8007B868` | u32 | Dev/dual-mode gate the actor-sound family and several loaders check (`retail 0`). A disc-wide sweep finds two stores: the boot store of `FUN_8002B92C`'s result, which is always `0`, and the bit-1 clear in `FUN_8001DCF8` (`0x8001E008`). Baka Fighter's developer menu (state `0xC8`, `0x801D08E8`) and so its keyframe editor are gated on it, which is why neither is reachable on a retail disc. |
| `0x8007B874` | u32 | Newly-pressed edge mask, `held & ~prev` (`FUN_8001822C` at `0x80018540`) - the word most menus and minigames test for a press. |
| `0x8007B878` | `void *` | Base of the **second half** of the battle loader's contiguous `etmd`+`vdf` read (raw TOC 873 + 874). Formed as `gp[0xa8c] + sectors(raw 873) * 2048` and stored at `0x80052538` (three writers in all); the flat `[u32 count][u32 offsets[count]]` pack the VDF registration walks at `0x8005255C` starts here, offsets added to the base as **bytes**. That walk is excluded as the source of the wild read a rebuilt PROT 0874 produces, by the bytes its buffer holds ([`character-mesh.md`](../formats/character-mesh.md#what-can-reach-0x808425f8-and-what-cannot)); the rebuilt-disc cold boot that would reproduce the read itself is unmeasured. |
| `0x8007B87C` | index | Mode index rendered on the dev **CONFIG / test screen**. `FUN_800188C8:340`: `(&PTR_s_CONFIG_8007078c)[_DAT_8007B87C * 6]` - indexes the `0x8007078C` table at stride **6 words = 24 bytes** (independently re-confirms the 24-byte entry stride) to fetch the entry's CONFIG label string for `FUN_8001AA68` to draw. Provenance: `ghidra/scripts/funcs/800188c8.txt`. |
| `0x8007B880` | i32 | Battle sound set: stored by op-`0x35` sub-op 7 (-1 = none), zeroed by the scene map-init `FUN_8003AEB0`. The battle intro loads bundle `0x36F + id` from it (none for -1, [audio](../subsystems/audio/bgm-scene-entry.md#the-battle-sound-set-picks-the-fights-track)); the field initializer's `0x801D6B48` level ramp tests it for negative. |
| `0x8007B888` | `void *` | Type-`0x05` (MOVE) animation-clip bank pointer (set by `FUN_8001F05C` case 5 at `0x8001F3A8`; **not** installed into `DAT_8007C018`). On the world map it is kingdom slot 4 - the scene's ANM bank, read by the clip selector `FUN_800204F8` (1-based lookup) and the animated renderer `FUN_8001B964`; live `map01` pins it at `0x8011A624`. Six references image-wide, none in a render-dispatch path. Its high-id sibling is the MOVE2 bank at `0x8007B840`. |
| `0x8007B8A0` | s16 | **Failed actor-spawn counter** (`gp+0x588`) behind `WORK ERR%d`. Cleared by the per-stage init `FUN_8001E1B4` (`0x8001E304`) - on the battle return too, where the pool itself is kept ([`field-ambient-fx.md`](../subsystems/field-ambient-fx.md#the-pools-control-block-0x8007c348)) - incremented by `FUN_80020DE0` when the actor pool is empty (`0x80020E0C..0x80020E1C`), and read by the frame driver `FUN_80016444` (`0x800164B0`), which prints it every frame it is non-zero ([`field-oddities.md`](glitches/field-oddities.md#work-err-on-mt-rikuroa)). |
| `0x8007B8B8` | u32 | **Field entry-mode argument** - a one-shot argument, not a latch. Ten writers and 25 readers over 84 images: `0x80016414` inside the mode-transition pass `FUN_80016230` raises it when the mode being left is the field, `0x80026094` and `0x801CEF18` write `2`, `0x80046E28` writes `2` only when it is already non-zero, and six sites write zero. Nothing retains it across a load, so the field MAIN INIT `FUN_801D6704`'s `== 0` test at `0x801D6FD8` passes on ordinary scene entry and the `0x801F271C` template spawn is **per-scene**. |
| `0x8007B8C2` | u16 | Dev/retail loader-path flag. 40 `lh` reads in SCUS; written once, at cold boot, to `1` - [details ↓](#0x8007b8c2---build-mode-devretail-loader-selector). |
| `0x8007B8CC` | u32 | Read at exactly one site and written at none. It is above `SCUS_942.54`'s loaded extent, so nothing the disc executes stores to it and the arm that reads it is dead in retail. |
| `0x8007B8D0` | u32 | Sound subsystem current-bundle pointer (`gp+0x5B8`): `bse.dat`'s 0x1800-byte buffer during battle, repointed at the scene's prescript bundle on every field load (`FUN_8001F7C0` at `0x8001F864`). See [`bse-dat.md`](../formats/bse-dat.md). |
| `0x8007B8F8` | u16 | **Party leader** character id. `FUN_801E58A8` and `FUN_801D1BA0`'s tail step `_DAT_8007BDD8 + leader * 7` into the locomotion clip bank. |
| `0x8007B910` | u32 | **Live audio level** (`0..255`), halved into libsnd's `0..0x7F` by every reader; persistent reference at `0x8008457C`. Not screen brightness - that is `0x8007B440`. See [`battle-action.md`](../subsystems/battle-action.md#the-_dat_8007b910-ramps-are-an-audio-duck). |
| `0x8007B938` | u32 | AND of the whole `0x80089128` ring (`gp+0x620`) - bits held for the full 32-vsync window. |
| `0x8007B93C` | u32 | Auto-repeat pulse (`gp+0x624`): the AND-window mask on the frame the `0x8007B940` (`gp+0x628`) countdown underruns; rearms at `+8` vsyncs. Menu auto-repeat source. |
| `0x8007B98F` | u8 | In-game debug menu enable - byte 3 of the debug-mode word `0x8007B98C`. JP retail moves it to `0x8007D51F` (+`0x1B90`). |
| `0x8007B990` | ptr | Runtime SFX descriptor-bank record table (`gp+0x678`); `bse.dat`'s in battle. Written once by `FUN_8001FA88` at `0x8001FBC0`; read only by the cue router `FUN_8004FE5C` and the overlay-0971 debug sound test, both rewriting byte `+4` (category) of `record[cue_id - 0x200]`. Readers form it with `lui`+`lw`, invisible to the word scan. |
| `0x8007B9B4` | u32 | PROT 0874 **section-0 decoded size** (`gp+0x69C`), taken from the container header's `+0x08` word masked to 24 bits and rounded up to a word by `FUN_8001ED60` (`sw v0,0x69c(gp)` at `0x8001EE30`). It is what the section-0 buffer is allocated at, which is why a rebuilt container with a different decoded size is not constructible. |
| `0x8007B9B8` |  | One-shot latch gating the field init's slot-10 load (raw `0x428` then `0x422`) together with track `0x814` at `0x8007BAC8` (`0x801D71A0..0x801D7274`). The load sets it itself, in the delay slot at `0x801D71CC`; SCUS `FUN_800243F0` reads it at `0x800243F4`; its only clearer is the DEBUG MODE overlay's init (PROT 0971, `0x801CE9B4`). It is the **credits latch**: the load it gates is the credits theme, and while it is set `FUN_800243F0` returns at once (`0x8002440C`), so the ordinary BGM loader stands aside. |
| `0x8007B9C4` | u32 | PROT 0874 **load-state gate** (`gp+0x6AC`), the word `FUN_8001E890` branches on: `0` read the entry, decompress and register; `2` re-sum and decompress and register; `1` register only. Twelve writers, and they are why the register-only arm never runs over a reused buffer - the mode-transition pass `FUN_80016230` zeroes it on every mode step outside 2/3 (`0x800163B4`), PROT 0978's post-battle restore writes `0` and then `2`, and the core reset, the minigame warp and the field overlay all write `0`. `see ghidra/scripts/funcs/8001e890.txt`. |
| `0x8007B9D0` | u32 | **Container checksum** for PROT `0x36C` (`gp+0x6B8`) - the word sum the boot loader `FUN_8001ED60` takes of the raw entry. Exactly one reader disc-wide: `FUN_8001E890` at `0x8001E9F8`, comparing it against a re-sum of the same container read back out of VRAM, and reloading from the CD on a mismatch. Siblings in the same block: `gp+0x6AC` (`0x8007B9C4`) load state, `gp+0x6BC` (`0x8007B9D4`) the section-0 buffer, `gp+0x69C` / `gp+0x6C8` the two descriptor size words. See [`character-mesh.md`](../formats/character-mesh.md). |
| `0x8007B9D4` | ptr | **PROT 0874 section-0 buffer pointer** (the character pack), `gp+0x6BC`. Allocated at `gp[+0x69C]` bytes by the per-stage init `FUN_8001E1B4` (`sw v0,0x6bc(gp)` at `0x8001E2E8`, its only writer disc-wide); holds `0x8014D53C` on every measured entry route. [Details ↓](#0x8007b9d4---the-prot-0874-section-0-buffer) |
| `0x8007B9D8` | u32 (also read `lbu`) | Per-mode **frame-step floor** the adaptive frame step `DAT_1F800393` cannot drop below (`FUN_80016B6C`, `0x80017178..0x80017198`). Field init `FUN_801D6704` writes `2` (`0x801D6990`); a scene's own prescript raises it through move-VM ext sub-op `0x2F` (`0x801D45E4`, `opdeene`'s `3`); name entry `FUN_801F03F0` holds `1` while open. |
| `0x8007B9E0` | u32 | PROT 0874 **section-1 decoded size** (`gp+0x6C8`), the same treatment of the header's `+0x10` word (`0x8001EE2C`). |
| `0x8007BA34` / `0x8007BA36` | u16 / u16 | The mode-24 minigame warp's **sub-id** (`u16`; `4` Baka Fighter, `5` the Muscle Dome arena) and a separate word beside it - two fields, not one `u32` (capture). |
| `0x8007BA40` | i32 | `gp+0x728` - the scene-local BGM id `FUN_800243F0` parks when it substitutes the fallback track; its only reader is the `WARNING BGM NO %d` debug print (`0x800164EC`). |
| `0x8007BA6C` | u32 | `gp+0x754` - model-index base `FUN_80021B04` adds to a spawn record's `model_sel`; `party_count + 2` in battle ([`move-power.md`](../formats/move-power.md)), zeroed by the Baka Fighter init (`0x801CF1B0`) so its impact parts pick stage TMDs 1 / 2. |
| `0x8007BA88` | u32 | SFX **force-latch**: `FUN_800243F0` reads it at `0x800244C0`, and while it is non-zero every cue is forced onto mixer channel `6` ([`sfx-table.md`](../formats/sfx-table.md)). Cleared by the side-band stream teardown `FUN_801D8450` (field-VM op `0x36` sub `3`). |
| `0x8007BAA0` | i32 | Side-band `vab_01` bank **acknowledge** cell, latched from the request by `FUN_800243F0` at `0x8002448C` / `0x800244F0`. `-1` is the *idle* sentinel, not an error. It is also the **barrier** half of the second streaming slot: the block at `0x800244C0` applies the same `0x1000` park test the BGM slot uses, copying the request onto this word so the load is skipped. |
| `0x8007BAB4` | u32 | Title **pre-attract hold**, seeded `0x100` by the SCUS stager at `0x8002579C` (its only writer outside the tick) and spent at `8 * frame_scalar` per frame by sub-mode `0x11` `AttractDelay` - 33 frames before the menu comes up. |
| `0x8007BABC` | i32 | Side-band `vab_01` bank **request id** - the other half of the pair. The field overlay seeds `(8, -1)` at `0x801D6880..0x801D688C` and tears down to `(-1, -1)` at `0x801D74AC..0x801D74B8`; op `0x36`'s subs `0`/`1`/`2` are request, gated store and wait on the pair's equality ([`script-vm.md`](../subsystems/script-vm.md)). `FUN_800243F0`'s second streaming slot resolves the request into a slot-3 / slot-6 `vab_01` bank; `0x1000` parks. |
| `0x8007BAC0` | u32 | **Special-battle restriction word.** Bit `0x100` bars Item, `0x200` forbids the Ra-Seru chip (row below), course = `((word - 1) & 0xFF) >> 4`; any set bit suppresses the battle's spoils ([settled](re-settled-threads/battle.md)). [Details ↓](#0x8007bac0---the-special-battle-restriction-word) |
| `0x8007BAC0` bit `0x200` | flag | **Ra-Seru forbidden.** Battle init `FUN_800513F0` clears a word that is exactly `0x200`, then raises the bit for first monster `0xAF` (`0x800519C0..0x80051A04`); the formation roll `FUN_80051D84` raises it for monsters `0x3D..0x3F` on map `0x0C` / `0x15`, the Rim Elm ambush (`0x8005200C..0x8005205C`). Its only two bit readers are the round driver's ring: the cross-out at `0x801D12DC` and the refused arm at `0x801D1448`. ([`battle.md`](../subsystems/battle.md#the-ra-seru-forbidden-bit-of-the-special-battle-word)). |
| `0x8007BAC4` | u32 | The scene id the fishing overlay reads to pick its venue (`lw` at `0x801CF5A4` in PROT 0972): `0xF4` selects Vidna (venue 1), `0x187` Buma (venue 0), into `0x801D90D0`. That these ids are the departure overworlds is an inference from the two venues. |
| `0x8007BAC8` | u16 | **BGM request id**. The scene loader clears it and the scene's script installs it; `0x1000` is a **park sentinel**, not a track ([`audio/bgm-dispatch.md`](../subsystems/audio/bgm-dispatch.md#0x1000-is-a-park-sentinel-not-a-track)). [Details ↓](#0x8007bac8---the-bgm-request-id) |
| `0x8007BACC` | u32 | Gates a recentre-window form that is **unreachable**: its only store, `sw zero,-0x4534($v0)` at `0x801D6F50`, writes zero. The store sits in the delay slot of the `jal 0x800567A8` before it, a position a call-target sweep steps over ([falsified](re-do-not-re-walk.md#field--locomotion)). |
| `0x8007BAFC` | u32 | **Field-bank latch** (`gp+0x7E4`). The field init `FUN_801D6704` loads PROT 0876 into VAB slot 6 and sets it only while it is clear (`0x801D6FF4..0x801D7048`); battle mode init `FUN_8001DCF8` (`0x8001DFC0`, closing slots 6 and 3, only when the mode word `0x8007B83C` reads `0x14` - a minigame's call with `0x18` skips it), the minigame warp `FUN_80025980` (`0x800259A4`) and the side-band teardown `FUN_801D8450` clear it ([`sfx-table.md`](../formats/sfx-table.md#one-region-per-mode-slot-2-and-slot-6)). |
| `0x8007BB00` | u32 | Title **entry word**. Raised unconditionally by the boot `init.pak` itself (`li s2,0x1` / `sw s2,-0x4500(s0)` at `0x801CEB84`, `s0 = 0x80080000`), which is why a cold boot never shows title sub-mode `0x02` ([`boot.md`](../subsystems/boot.md#a-cold-boot-always-shows-sub-mode-0x10-never-0x02)). Reads `2` on a re-entry from the attract FMV. Both master-mode-`2` writers (`0x801DFC00` new game, `0x801DFAFC` load) clear it. |
| `0x8007BB04` / `0x8007BB08` | ptr | The overworld's **screen-Y curvature** pair, both `0x8000`-byte buffers `FUN_800271A8` allocates via `FUN_80017888` (each guarded by a `== 0` first-use check) when `FUN_8003AEB0` calls it as `(0x28, 0x2AB980)` under `_DAT_8007B6A8`. `0x8007BB08` holds a `0x4000`-entry quadratic drop ramp; `0x8007BB04` the `0x2000`-entry `i16` table of `SY - 0x78` for points `RTPS`ed along it, which `FUN_80043390`'s overworld leaves and `FUN_8003F86C` add to `SY` at index `(SZ >> 5) + 1` and `FUN_8001C394` at `(ΣSZ >> 2) >> 5`. It is not a depth ramp for a GTE reset ([`renderer.md`](../subsystems/renderer.md#frame-setup--present)). |
| `0x8007BB20` | u32 | Timed sound-source auto-release **armed flag** (`gp+0x808`); set by `FUN_800267A8`, cleared on expiry by `FUN_800267FC`. |
| `0x8007BB24` | u32 | Audio level latched at arm time (`gp+0x80C`) - the value of `_DAT_8007B910` when `FUN_800267A8` ran. |
| `0x8007BB28` | u32 | Caller tag stored at arm time (`gp+0x810`). |
| `0x8007BB2C` | u32 | Auto-release **deadline** in vsyncs (`gp+0x814`). |
| `0x8007BB34` | u32 | Auto-release **elapsed** accumulator (`gp+0x81C`); advanced by `DAT_1F800393`, so the deadline is cadence-invariant. |
| `0x8007BB38` | u32 | **Walker counter** - the id **just issued**: `FUN_80026B4C` publishes it through `gp[+0x820]` *before* the increment, so a walker bounding a loop with it as a count reads one entry long. `FUN_801D8280` bounds its table walk with it. The store is absent from Ghidra's xref database, because an `addu` sits between the gp-relative `lui+addiu` materialiser and the `sw`. `dolk` snapshot = `0x8E` (= install counter − 1). |
| `0x8007BB48` | u8[3] | `gp+0x830`: `0xF0F0F0` on the overworld; `FUN_80026CE4` stores it when `_DAT_8007BA90` is set and passes it to `SetFarColor`. The overworld ground's own far colour is the later literal `0x100` per channel. |
| `0x8007BB4C` | u32 | Selector between PROT **0900**'s depth-cued / flat ground-cell emitter **pair**: `FUN_801F69EC` (file `+0x14`, `GTE.dpcs` + `swc2 $22`) and `FUN_801F6D48` (`+0x370`, plain colour store), picked at `0x801F79A0`; the non-zero arm calls `SetFarColor` first. Both gate on `cell & 0x1000`; the decoration pass `FUN_801F7088` is a third routine gating on `0x2000`. |
| `0x8007BB80` | u32 | Menu window-slide latch: non-zero while a window is sliding; every menu sub-screen SM gates its interactive phase on `== 0`. |
| `0x8007BB84` | u32 | Menu pad-**edge** word (remapped d-pad bits `0x1000` Up / `0x4000` Down / `0x8000` Left / `0x2000` Right) read by the kind-4 list kernel `FUN_80032A44` and the quantity pickers. |
| `0x8007BB88` | u32 | List-kernel selected-row **payload** (low 12 bits of the row entry - the bag slot on the item lists). Doubles as the name-entry grid cursor. |
| `0x8007BB90` | i32 | List-kernel persisted **scroll top** (`gp+0x878`); clamped in place by the allocator `FUN_80030104`. |
| `0x8007BB94` | i32 | List-kernel **mode/result**: 0 idle, 1 browsing, 2 row confirmed, 3 cancelled, 4 parked behind the command window. |
| `0x8007BB98` | i32 | List-kernel persisted **selected row** (`gp+0x880`); clamped to `count-1` on rebuild. |
| `0x8007BB9C` | u32 | Selected row's **class nibble** (`entry & 0xF000`) - the screen-id key `FUN_80034250` dispatches descriptions on. |
| `0x8007BBA0` | i32 | List-kernel **row count** (mirrored from the allocator; bounds the sell-list scroll fix-up in `FUN_801DBD94`). |
| `0x8007BBA8` | u32 | `gp+0x890` - clip id of the last XA seek, stored by `FUN_8003EAE4`. Written only; no reader in SCUS or any overlay. |
| `0x8007BBE4` | u32 | Word holding the raw TOC index of the `vab_01` block (`1072`, CDNAME's `#define vab_01`, in every catalogued state checked); the side-band resolver adds the request's offset to it. |
| `0x8007BC20` | u32 | The executable's **`xa_flag`** debug counter (XA-drive state): `FUN_80016B6C` loads it at `0x80016EB8` for the debug printf at `0x80016EC0` (format string `0x80010238`); `FUN_8004DA00` zeroes it on five arms. The melee grunt gate `0x801EEAB8` reads it as `< 2`. Not a character level. Its values: `1` after a seek (`FUN_8003EAE4`, `gp+0x908`), `2` while a one-shot plays (`FUN_8003D53C`, until the read callback's stop `FUN_8003EE00` past the clip's end sector), `0` idle - the seek's callers re-zero it at once. The shout's CD-busy fallback (`FUN_800508DC`) reads it too. Engine mirror `AudioState::battle_xa_busy_frames`. |
| `0x8007BC34` | i32 | **Stream-read timeout** (`gp+0x91C`). The stream-queue load `FUN_8003DDA0` stores `0x78`. `FUN_8003DE7C` steps it down (`0x8003DF24..0x8003DF34`) only on the development path, `0x8007BA70 != 0`; on the retail path it rests where the load left it (`120` through every PCSX-Redux cast film, clips playing). The XA starter does not arm it: its span goes to `gp+0x918`. `see ghidra/scripts/funcs/8003de7c.txt`. |
| `0x8007BC3C` | u32 | World-map submode register. `FUN_80016444` gates its `jal 0x801D7EA0` on this being `2`. Six SCUS writers (`FUN_80016230` / `FUN_80025980` / `FUN_80025DA0` / `FUN_8001D424`). |
| `0x8007BC64` | u16 | The `music_01` bank's **raw define** (`990` in 12 of 12 sampled states): the global BGM pool base for ids ≥ 2000, and for a scene-local id (< 2000) the load index `+ 2` - global slot 2 - that `FUN_800243F0` substitutes at `0x800245A4..0x800245BC`. |
| `0x8007BCA8` | u32 | Fog **live count** (`gp+0x990`), recounted by the render walk every frame: zeroed at `0x8003F398`, bumped per live record at `0x8003F3C8`. The spawner compares the value the last walk left, so one frame can overshoot the cap by what one frame spawns. |
| `0x8007BCAC` | i16 | **Camera vertical offset** (not a yaw). Seeded `0x3C` by the field MAIN INIT `FUN_801D6704` at `0x801D67B8`; written alongside `ctrl[+0x4A]` by the bit-24 arm of field-VM op `0x4C` nibble-4 sub-9 at `0x801E1560`, and eased toward the player's Y by `FUN_801DA390` (`ctrl[+0x4A] - actor[+0x16]`, `0x801DA3B4` / `0x801DA3B8`). |
| `0x8007BCB0` | u32 | Fog **cap** the spawner tests the live count against: `0x48` when `MAN[1] & 4` or the `0x8007B6A8` byte is set, `0x18` otherwise (`FUN_8003AEB0`, `0x8003B6BC..0x8003B6E8`). Four scene MANs raise it - `map01` / `map02` / `map03` and `opurud`; it is not a debug switch. |
| `0x8007BCB8` / `B9` / `BA` | 3 x u8 | **Fog tint** (op `0x4C` sub-`0x12`), `0x80` neutral per channel. Not a screen fade: its one reader disc-wide is the fog particle update `FUN_8003F3FC`, so it tints the fog sheets only ([`cutscene/tint-sepia.md`](../subsystems/cutscene/tint-sepia.md#the-op-0x4c-0x12-tint-op-0x4c-0x12--the-effect-colour-op-0x34-sub-0)). |
| `0x8007BCCC` | u32 | Op `0x34` sub-0 **push kind** - the spawner's `a1`. Written `8` when the sub-op byte has bit 1, `0` on bit 2, else `2`; it is a selector the renderers read live, not a constant. |
| `0x8007BCCD` / `CE` / `CF` | 3 x u8 | Op `0x34` sub-0 **target colour**, B / G / R. The next instruction's walk-out reads them *before* they are overwritten, so they double as the previous target - which is what makes the arm a pair rather than a single spawn. |
| `0x8007BCD0..D8` | u32[3] | Source globals for the gate-arm scale / step / OT-layer params. `FUN_801D1344` reads these and forwards as args to `FUN_801D8258`. Field-VM op `0x4C` nibble-4 sub-9 dispatches the arm table `0x801E1480..0x801E162C` that writes them; subs `0xA` / `0xB` / `0xC` store the horizon gate in the **delay slot** of the `j` leaving the arm (`0x801E1648` / `0x801E1688` / `0x801E16C8`), and sub `0xD` scales `_DAT_8008457C >> 12` into `0x8007B910`. |
| `0x8007BCE0` | u32 | Op `0x34` sub-0 **blend** - `(op0 & 1) ? 2 : 1`. Blend `2` over a white target loses an eighth of the tween's duration, which is why a capture reads 57 frames for the operand word `0x41`. |
| `0x8007BD04` | u32 | **Auto-command stage gate**. While it is set, `FUN_801DA34C` reads the acting seat's staged command band at record `+0x1A7` / `+0x1B7` and `FUN_801DA59C` writes one back; the band is chosen by `sltu(+0x156, +0x154)`. |
| `0x8007BD0C` | u8[4] | **Formation cell** - the per-slot monster id, indexed by 0-based monster index (monster `m` is battle-actor slot `m + 3`, `0x801EA008`). Filled from the encounter record by `FUN_801DA51C`, or from a scripted battle id by `FUN_8005567C`; the AI picker `FUN_801E9FD4` switches on it. [Details ↓](#0x8007bd0c---the-formation-cell) |
| `0x8007BD10` | u8[] | **Per-seat character id**, 1-based (`1` Vahn, `2` Noa, `3` Gala, `0` empty), indexed by battle-actor slot: battle slot -> roster id. Selects the character record (the queue builder, actor seeding and strike loop index `0x80084140 + (id - 1) * 0x414` through it), the battle-mesh install slot (`FUN_800513F0`), the element row, the caption label, the Rot limb row at `0x80077998` and the attack camera's per-character jump table (`FUN_801D71B8` at `0x801D7290`). `4` is the **AI-companion** seat, which is what the selectable scans' `!= 4` term excludes - not an action state ([falsified](re-do-not-re-walk.md#battle--arts--level-up)). |
| `0x8007BD24` | u32 | Battle context pointer (`_DAT_8007BD24`): `0x800EB654` while a battle is resident, `0` in the field. `+0x07` is the action-state cursor the whole battle keys on. [Field list ↓](#0x8007bd24---battle-context-fields) |
| `0x8007BD30` | 5008 bytes | Effect-runtime pool: 16-byte head + 128 child slots + 32 master slots. |
| `0x8007BD5C` | u32 | Effect 2-pack wrapper buffer pointer (post-init). |
| `0x8007BD60` | u8 | Region **battle-stage variant**, `region[+8] & 0x1F`, written by the region re-read `FUN_801D9E1C` that op `0x3E` and the step roll both run; battle init `FUN_800513F0` loads the backdrop from entry `0x80084540 + variant` (raw TOC `+5`). The same re-read stores `_DAT_8007B64B` (keep backdrop object 1), the Door of Light / Wind gates in `0x1F800394` and the world-map return triple `0x80084624` / `0x80084628` / `0x8008462C` ([`script-vm/opcodes-yield-state.md`](../subsystems/script-vm/opcodes-yield-state.md#the-region-battle-setup)). |
| `0x8007BD62` | u8 | Arts-shout **last channel** (`gp+0xA4A`) - one byte for the whole party. `FUN_8004C140` re-rolls a draw that equals it and stores the pick (`0x8004C3E8` / `0x8004C400`). |
| `0x8007BD71` | u8 | Battle **run state** byte: `0xFF` while a battle is running, `0xFE` once it is ending, `0x00` while it is still opening (58 / 1 / 1 of 60 mednafen battle states). The low values are the battle scene loader's step counter (`FUN_800520F0`, `gp[+0xA59]`), parked at `0x11` while a stage overlay pages in - the side-band's stage-2 arm reads `>= 0x12` as "the module is resident". It is the second gate on SCUS's `jal 0x801F7B88` at `0x800481A0`, which is why that call is an in-battle path rather than a teardown one. |
| `0x8007BD74` | u32 | Battle **side-band streaming buffer** pointer (`_DAT_8007BD74`, `0x800B990C` in the battle captures): one `0x10800`-byte slot of `summon.dat` / `readef.DAT` at a time, filled by `FUN_801F17F8`; `FUN_8002B28C` decodes art `"ME"` keyframe streams out of whichever slot is resident at commit ([`battle-data-pack.md`](../formats/battle-data-pack.md#me-stream-archives-readefdat)). |
| `0x8007BDA8` | u8 | Outdoor-stage flag (13 stages); also the battle tint pass `FUN_8004A908`'s invert gate, which turns the distance fade toward a brighter copy on outdoor stages. |
| `0x8007BDB0` | u32 | Latch for the clip the XA drive is parked on, shared by `FUN_8004DA00` and the summon modules' seek-ahead arms. |
| `0x8007BDC0` | u32 | `gp+0xAA8`. The PROT 0920 (`summon_slippery`) **effect-drain counter** whose non-zero arm is the only thing that reaches SCUS `0x800481A0`'s `jal 0x801F7B88`. Five writers, all inside 0920: `0x801F6BBC` zeroes it, `0x801F6FEC` seeds `0x204`, `0x801F70CC` drains 8, `0x801F712C` **floors** it at 4 and `0x801F7B4C` clears it - so it never reaches zero on its own while the cast runs, and the call fires on ordinary in-battle frames (212 hits in one driven Slippery cast) ([`cast-module.md`](../subsystems/cast-module.md)). |
| `0x8007BDC8` / `0x8007BDCC` | i32 / i32 | The player's **last crossed tile** `(x, z)` (`world >> 7`), the compare `FUN_801D1EC4` runs a tile's triggers against; re-stamped at a warp landing. |
| `0x8007BDD0` / `0x8007BDD4` | i32 / i32 | The pending kind-0 warp's **destination** in half-tiles, `(rec[2], rec[3])`; the landing seats the player at `(dest_x * 64 + 64, (dest_z + 1) * 64)`. |
| `0x8007BDD8` / `0x8007B6AC` | u32 / u32 | The field clip **base** and the clip **override** op `4C CE` writes; `FUN_801E58A8` and the settle tail pick `base + override - 1` when the override is non-zero, `leader + 1` when the base is `99`. [Base writers ↓](#0x8007bdd8---the-field-clip-base-writers) |
| `0x8007BF10` | `MATRIX` | **Per-mode base matrix** folded into the view rotation by `FUN_8005B3A8` inside the view build. A live field state holds `24576 * I`, i.e. a uniform 6x against the GTE's `4096 = 1.0`. A renderer drawing geometry at `1x` reproduces retail's framing by dividing the eye trio by this scale - the perspective divide is invariant under a uniform scale of the whole eye-space vector. Anything added **after** the view transform lives in this scaled space: a field attached light's extents (`FUN_800195A8`) are a sixth of the same number in world units ([`script-vm/opcodes-effects-music.md`](../subsystems/script-vm/opcodes-effects-music.md#the-extents-are-view-space-units-retail-capture)). |

### Actor and mesh tables (`0x8007C000-0x8008413F`)

<a id="world-map-tmd-and-actor-tables"></a>The global TMD pointer table every scene load fills, the actor allocator and its list heads, and the VDF sub-entry table. The install counters and bases these tables are walked with (`0x8007B6F8`, `0x8007B774`, `0x8007B824`, `0x8007BB38`) are in the `gp` block above. The same `DAT_8007C018` table is filled identically by every field-scene load - towns, dungeons and the walk-view world map - through the single descriptor walk `FUN_80020224`.

| Address | Type | Purpose |
|---|---|---|
| `0x8007C018` | `void *[N]` | **Global TMD pointer table.** Installer `FUN_80026B4C @ 0x80026BA8` is the *sole* writer. - [details ↓](#0x8007c018---global-tmd-pointer-table) |
| `0x8007C348` | u32 | Actor allocator free-stack **top index** (`0x8E` when full); the stack itself is `+0x28 + 4*i`, 143 entries. Seven list sentinels follow at `+0x04..+0x24` (written by `FUN_8001E1B4` at `0x8001E338..0x8001E364`), with the player slot at `+0x1C` (written by field MAIN_INIT at `0x801D6D7C`). |
| `0x8007C34C..0x8007C36C` | u32[7] | Actor-list slot table consumed by `FUN_8002519c`. Seven linked-list heads at strides of 4 bytes (`+0x00`/`+0x04`/`+0x08`/`+0x0C`/`+0x10`/`+0x14`/`+0x20`). `FUN_80016444` walks five of them per frame as separate render passes; per-node entry-point is `node[+0x0C]` invoked via `jalr`. `_DAT_8007C354` and `_DAT_8007C364` are also read by `func_0x8003C83C` for the `0xF8`/`0xFB` motion-VM channel lookups (same list, two consumers). |
| `0x8007C364` | ptr | **Player field ctx pointer** (`0x8007C348 + 0x1C`, written by field MAIN INIT at `0x801D6D7C`). Corpus-stable at `0x80083794` across field and battle captures. `+0x10` carries the `0x80000` "encounter active" flag the entity SM raises during install and clears at the battle handoff. Op-`0x23` MOVE_TO and the `0x43` arm pick the player by comparing the executing ctx against it; `func_0x8003C83C` reads it (with `0x8007C354`) for the motion-VM `0xF8` / `0xFB` channel lookups. |
| `0x80083E58` | `void *[N]` | Parallel VDF sub-entry pointer table. First entry points into VDF buffer; subsequent entries point into the actor-instance area. Filled from **two** sources: the asset dispatcher's VDF case, one call per sub-entry, and the **battle** loader, one call per offset of the `vdf` pack (raw TOC 874 = extraction 872) at `0x80052584`. |
| `0x800840B8` | i32[3] | **Camera eye-space translation trio** - `0x800840B8` X, `0x800840BC` Y, `0x800840C0` Z. Written verbatim into the view matrix's `t` by `FUN_8005B4B8` and uploaded as the GTE `TR`, in GTE units the base matrix below does not scale, so it *is* the eye-space offset and there is no separate eye-back depth constant. The camera composer stages it and the ease walks it; two scene-entry writers seed it (`FUN_80025C24` then `FUN_801DE37C`, in that order), and the follow composer replaces both within one vsync. |
| `0x800840F8` | u32 | Pad driver receive buffer `FUN_8001822C` hands the libpad call (`0x80018F94`, `a1 = 0x800840F8`). |

### Save block (`0x80084140-0x80085B57`)

The live game state a save is composed from: the save composer `FUN_801E1934` copies `0x1A18` bytes from `0x80084140` to the front of the `0x2000`-byte card block (`jal 0x8001A8B0` at `0x801E1BD4`, `a2 = 0x1A18`), and a card load copies the same span back (`FUN_8001A8B0(0x80084140, 0x801E5120, 0x1A18)` at `0x801DFA98`, destination first), so a save-block offset is `VA - 0x80084140`. It holds the four character records, party and money, the fishing and arena records, the fourth flag bank (`+0x1618`) and the item bag (`+0x1818`) - [`save-screen.md`](../subsystems/save-screen.md), [`save-record.md`](../formats/save-record.md).

| Address | Type | Purpose |
|---|---|---|
| `0x80084448` | u32 | Muscle Dome arena leg outcome; `4` = the party ran (flow `0xFE`'s tail, `0x801D328C`). |
| `0x8008444C` / `0x80084458` / `0x8008445C` |  | Fishing: persistent **point record** - the points pool (capped) at `0x8008444C` and two record words, `0x80084458` the best catch the HUD row reads ([`minigame-fishing.md`](../subsystems/minigame-fishing.md)). |
| `0x80084450` |  | Fishing: persistent **equipped lure** row (`0..=2`, item `0x9D` + row), written by the tackle picker. |
| `0x80084454` |  | Fishing: persistent **rod** stat (`0..=2`), the divisor row of the reel tug. |
| `0x80084460` | u32 | Persistent **lifetime cast counter** (save block `+0x320`). Its low bit is the only thing that picks which way an obstructed cell drifts the lure (`0x801D2E28`), and its sole writer is the bite tick's hook arm at `0x801D296C`, so the drift direction alternates between casts. |
| `0x8008446C` |  | Fishing: persistent **purchased** bitmask of the point exchange - bit `row + venue * 8`. |
| `0x80084540` | u16 | The loaded scene's **raw CDNAME define** (the raw in-RAM TOC index of its block) - two above the extraction-frame `Scene::start`: `town01` `3`, `town0b` `0x0C`, `town0c` `0x15`, `map01` `0x55`, across 98 catalogued states. The battle formation roll's map arms key on it. Also the cheat database's "Map Modifier". Cheat: `View Credits` writes `0x030C` (the credits scene). |
| `0x80084548` | char[] | Current scene-name buffer; `FUN_8001FD44` copies the name it loads into it. |
| `0x80084570` | u32 | Game-time play counter - counts vsyncs (`+= DAT_1F800393` per game frame while `_DAT_1F800394 & 0x800`, `FUN_80016B6C`), 60/s, NOT per-second (the save screen divides it down for the `HH:MM:SS` display); a maxed save reads ~10.4M ≈ 48 h at 60/s. Cheat: `Game Time 0:00:00` zeroes it. |
| `0x80084594` | u8 | Party member count; `FUN_8004313C` sizes the item bag's active window off it. Cheat: `Character Activator` writes `0x03`. |
| `0x80084598` | u8[] | Party member IDs (sorted insertion, cap 4). |
| `0x80084599` | u8 | Noa "join the party" gate. Cheat: `Noa Activator` writes `0x01`. |
| `0x8008459A` | u8 | Gala join-party gate. Cheat: `Gala Activator` writes `0x02`. |
| `0x8008459C` | u32 | Party gold. Cheat: `Infinite Gold (Never Glitchy)`. |
| `0x800845A0` | u32 | `4C D3` clock, **remaining** ticks (save block `+0x460`); see [`script-vm-menuctrl.md`](../subsystems/script-vm-menuctrl.md). |
| `0x800845A4` | u32 | Casino coin bank. Cheat: `Infinite Coins` writes `0x05F5_E0FF`. |
| `0x800845B4` | u32 | **Point Card counter** (unmapped by every public cheat archive). The shop buy commit `FUN_801db7f4` (menu overlay) accrues `price/20 * qty` into it when item `0xFE` (the Point Card) is held (`func_0x80042f4c(0xFE)` inventory-has gate), capped at `9,999,999`. Menu display readers at `0x801d1008`/`0x801dce84`. Also the sink of applier selector `0x0E` (Point Card discharge), clamped to `min(counter, 0x270F)`. GameShark-style max: 16-bit pair `800845B4 967F` + `800845B6 0098`. `see ghidra/scripts/funcs/overlay_shop_save_801db7f4.txt`. |
| `0x800845B8` | u32 | `4C D3` clock **duration** (`+0x478`); non-zero = running. |
| `0x800845BC` | u32 | `4C D3` clock **threshold** (`+0x47C`). |
| `0x800845C0` | u32 | `4C D3` clock **flag pair** (`+0x480`): expiry flag in the high half, below-threshold flag in the low half. Played memory-card saves hold `0x03960382` after the Floating Castle and `0x00070007` after the Fortress collapse. |
| `0x800845DC` | u32 | Records-page play time (`FUN_801ED710`), zero until op `4C EE` copies `_DAT_80084570` into it in `edlast`; `0` in played retail states with the live counter running. Engine: `FrameClock::records_play_seconds`. |
| `0x80084624` / `0x80084628` / `0x8008462C` | 3 x i16/i32 | World-map **return triple**, stored by the region re-read `FUN_801D9E1C` (row `0x8007BD60`). `0x80084628` is also written by field-VM op `0x4C` nibble-8 sub-8. |
| `0x800846C4` | u32 | Saved **Auto / Command** battle-preference word - inside the saved block, alongside the button-mask config at `0x800846D0`. |
| `0x800846D0..DC` | 4 × u32 | Button-mask config words: `0x44` Cross\|L1, `0x21` Circle\|L2, `0x10` Triangle, `0x48` Cross\|R1 (the field run button, tested against the held mask `_DAT_8007B850`). Seeded once by the new-game data init `FUN_80034A6C`; inside the saved block; no other writer. |
| `0x80084708 + n*0x414` | u8[0x414] | Per-character record, four slots at `0x80084708`, `0x80084B1C`, `0x80084F30`, `0x80085344`; display name at `+0x2A7` ([`save-record.md`](../formats/save-record.md)). Slot 3 is Terra, the New Game template's fourth roster entry, never a battle-party member; its record ends exactly where the fourth flag bank begins (`0x80085344 + 0x414 = 0x80085758`). Cheat: hundreds of cheats. |
| `0x8008489E` | u8[8] per character | Equipment slot bytes (record `+0x196..+0x19D`, window `+0x75E`). Op `0x3B` target: `*(0x80084140 + 0x75E + (sel & 0xF) + (sel >> 4) * 0x414) = item`, followed by the stat rebuild `FUN_80042558` ([`script-vm.md`](../subsystems/script-vm.md)). Not the item bag, which is at `0x80085958`. |
| `0x80085600..0x80085800` | u8[512] | The cheat database's "story-flag" window. Its start lies inside record slot 3's tail (`0x80085600` = slot 3 `+0x2BC`); the flag bank proper begins at `0x80085758`, and the cheat that names the window, `Access All Towns`, writes `0x8008575C` / `0x8008575E` - the Door of Wind visited-towns mask inside the flag bank. Cheat: `Access All Towns` writes `0xF77F` / `0xF8FF`. |
| `0x80085758` | u8[] | **Fourth flag bank** - bitfield accessed via SET / CLEAR / TEST `(idx >> 3, 0x80 >> (idx & 7))` (`FUN_8003CE08`/`_CE34`/`_CE64`). The field-VM opcode encoding spans `idx = 0x000..=0xFFF` plus `0x8000..=0x8FFF` (extended-prefix opcodes `0xD0..=0xFF`), so it is **not** a fixed 256-bit array. It is save-block `+0x1618`, not a separate region; field-VM ops `0x50` / `0x60` / `0x70` and the move VM all reach it through these three helpers ([`script-vm.md`](../subsystems/script-vm.md)). Flag `0x6DE` (`0x80085833` bit `0x02`) is a live [position predicate](../subsystems/script-vm/flag-bank.md#a-system-flag-can-be-a-live-position-test-not-progress), not a latch. |
| `0x80085758` flags `0x491..0x49C` | flags | Per-spoke arrival latches, written at each spoke's entry script `+0x18` (`rayman` `0x491`, `bubu1` / `bubu2` `0x497`, `station3` `0x498`, `deroa` `0x49B`). Flags `0x56D..0x570` are `map03`'s one-hot story-stage word; `0x526..0x52E` is a one-hot band every entry clears. See [`script-vm/flag-bank.md`](../subsystems/script-vm/flag-bank.md#what-arriving-in-a-spoke-writes). |
| `0x80085758` bit `0x20` | flag | **System flag `2`** - the place-name banner's one-shot arm. The kingdom MANs' entrance records set it ahead of their `0x3F`; `FUN_8003AEB0` tests it before spawning the banner and clears it on every path (`0x8003BBD4`). See [`place-names.md`](../formats/place-names.md#site-3---the-scene-display-name). |
| `0x80085958` | u8[256 x 2] | **Item inventory** (= save block `+0x1818`), 2-byte stride `(id, count)`; the active window is 128 or 256 slots, installed only by `FUN_8004313C` - [details ↓](#0x80085958---item-inventory). Cheat: `Have 99 Items` and `Item Modifier`. |

### Work buffers (`0x80085B58-0x800917FF`)

Above the save block: the libsnd sound-driver work area handed to `FUN_800644C0` at boot (`0x80085B58`), the resident CDNAME table, the camera focus trio, the pad history ring and the SPU address table.

| Address | Type | Purpose |
|---|---|---|
| `0x80087AF8` | u32 | Result of `FUN_80020224` descriptor walker, set by town-overlay MAIN INIT. |
| `0x80088758` | record[] | Resident **CDNAME define table** (`FUN_80019788` returns it): `0x10`-byte records, a scene name with an `s16` define at `+0xC` (read by `FUN_8003CE9C`); 125 records in a retail image. The travel arts scan it for their destination - it is not a visited-map table. |
| `0x80089118` | i32[3] | **Camera focus trio** - `0x80089118` X, `0x8008911C` Y, `0x80089120` Z, each stored **negated** (`subu v0,zero,v0` at `0x801DAB64` / `0x801DAB80` in `FUN_801DAA50`, off the script-set focus tiles `0x8007B628` / `0x8007B62A`, which field-VM op `0x4C` fills from the operand tile or - operand `0xFF` - from the player's own `+0x14` / `+0x18`). In the **field** only X and Z are written, so `0x8008911C` reads `0` on every sampled frame and the vertical framing rides the eye trio instead. The world-map top view scrolls X with Left / Right and Z with Up / Down (`0x801E7834..0x801E78BC`), not the other way round. |
| `0x80089128` | u32[32] | 32 × u32 held-mask history ring, one entry per elapsed vsync (write index `gp+0x62C` = `0x8007B944`). |
| `0x800917B0` | u32 per VAB id | The fixed SPU address `FUN_8002630C` (`a3 = 0`) opens VAB `vabid` at through `FUN_80068D34` (`0x80026344..0x80026358`); `a3 = 1` sends more of the body instead (`0x80069230`). Seeded by `FUN_800265E8`; engine `legaia_engine_audio::spu_layout`. [Values ↓](#0x800917b0---the-spu-address-table) |

## Heap (`0x80091800-0x801C5FFF`)

`main()` hands everything from `DAT_8007B414 = 0x80091800` to `InitHeap` through `FUN_8002B3D4(2, 0x80091800, 0x134800)` - `0x200000` instead on the 8 MB development console ([`boot.md`](../subsystems/boot.md)) - and the allocator `FUN_80017888` serves the scene bundles, model packs, sound banks and the battle structures out of it. A heap address is therefore a property of the allocation order, not of the program; the rows below are the ones that are stable across the captured states.

| Address | Type | Purpose |
|---|---|---|
| `0x800EB654` | struct | The **battle context** `0x8007BD24` points at while a battle is resident (`0` in the field) - a heap block, stable across the captured battles. Field map in the `0x8007BD24` row. |
| `0x800EC9E8` | u8[0x2D4] × N | Battle actor pool, party-slot stride `0x2D4` (a heap block, stable across the captured battles; HP at `+0x14C`). The actors are reached through the pointer table `0x801C9370`. Cheat: `Infinite HP/MP (Vahn/Noa/Gala)` target slots 0..2. |

## Resident buffers (`0x801C6000-0x801CE817`)

The `0x8818` bytes between the heap's end and the overlay load base are fixed buffers that stay put across every mode change: the in-RAM PROT TOC the loader resolves entries through, the XA clip table, the libcd directory cache, the SsAPI sequencer slots, the battle actor table and some battle scratch. Nothing loads over them, which is why an overlay can hand data to its successor here.

| Address | Type | Purpose |
|---|---|---|
| `0x801C6220` |  | Shop buy-list **staging array**, written by the SCUS row builder (`0x80030F1C..0x80030F90`) while the menu overlay runs. The builder splits the walked rows at `record_count - 3`: rows below the split stage here tagged `0x3000` and are appended after the rows at or above it (tagged `0xA000`, ink 5). The three hoisted rows are the **Platinum Card** stock, walked only while `FUN_80042F4C(0xFF)` finds item `0xFF` in the bag or an equipment block (capture: 13 rows with the card, 10 without, on Retock's Items Shop; [`shop.md`](../subsystems/shop.md#the-last-rows-come-first)). |
| `0x801C6460` | u16[64] | 64-entry × u16 scratchpad slot table. Written by op 0x4C nibble-C sub-A; adjusted by sub-B / sub-C. |
| `0x801C66A0` | record[64] | 64-slot ramp scheduler pool (stride 0x20). Installed by `FUN_8003C5F0`, walked by `FUN_80036D80`. |
| `0x801C6EA4` | ptr | Current world / scene struct pointer. `scene[+0x2E]` is the submode stamp and `scene[+0x40]` the **parked return state** the op-`0x49` enter writes (`0x801F1400` / `0x801F148C`) - a write-only word: no image loads it at any width, and a live read watch across a submode enter records none ([settled](re-settled-threads/field.md)). |
| `0x801C6ED8` | [CdlLOC, u32] x 34 | CD-XA streaming-clip table: 34 slots of `[CdlLOC][u32 byte_len]` on an 8-byte stride, indexed by clip id. **Slot `i` = file `XA<i+1>.XA`**, lengths byte-exact against the disc. Filled at boot by `FUN_801CFA78` (PROT 0895 `init.pak`); read by the XA cue starter `FUN_8003D53C`. [Details ↓](#0x801c6ed8---the-cd-xa-clip-table) |
| `0x801C70F0` | TOC | In-RAM PROT TOC - populated at boot by `FUN_8003E4E8`. Different stride from on-disc. |
| `0x801C8980` | table | **Resident `monster.snd` bank index** (PROT 0891), staged by `init.pak`'s `memcpy` of `0x400` bytes at `0x801CEF74`: `[u32 reserved][u32 count][u32 start_sector[count + 1]]`. The per-monster SE bank streamer `FUN_8003E104` checks its argument against the count at `0x801C8984` (a print only; the read goes ahead) and reads sectors `[table[i], table[i + 1])` relative to raw TOC entry `0x37D`'s start LBA, so the trailing word is the archive's own sector length rather than a bank. `see ghidra/scripts/funcs/8003e104.txt`. |
| `0x801C8FE0` |  | Enemy **Steal** result band, resident scratch below slot A. PROT 0941's `0x51` writes the stolen item id at `0x801C8FE0 + (seat - 3) * 4` and a per-seat counter at `+ (seat + 5) * 4`; the message pointer it pairs with is `0x800774AC` (`ctx[+0x18] = 0x5B`). Seat 4's cell is `0x801C8FE4`, which PROT 0964 uses for something else, so this is scratch two slot-B modules address independently rather than a dedicated structure. |
| `0x801C8FE4` |  | **Element-cycling counter**, resident scratch: the last accepted `rand() % 3`. PROT 0964's element-change tick (`0x801F88EC`) redraws until the roll differs from it, then writes the enemy record's `+0x1D` element and its `+0x1C` ME group from the in-image table `0x801F9B70`. It is the only routine on the disc that mutates a live enemy record's element. |
| `0x801C9060` | i16[6] | `FUN_8004998C`'s per-part unwrap journal (`next` / `cur` pairs at `+0/+2`, `+4/+6`, `+8/+A`), where the re-blend retry rewrites the next frame's triple. |
| `0x801C9370` | ptr[8] | **Battle actor pointer table**: party in slots 0..2, monsters in 3..7; every battle helper reaches an actor through `DAT_801C9370[slot]` ([`level-up.md`](../subsystems/level-up.md), [`arts-command-gauge.md`](../subsystems/arts-command-gauge.md)). The pointers name the actor pool in the heap. |
| `0x801CB408` | record[128] | Libcd directory-entry cache, up to 128 entries of stride `0x2C`, populated by `FUN_8005DEA0` (`lui at,0x801d` + `sw ...,-0x4bf8(at)`; the cap is the two `slti a3,0x80` tests at `0x8005E0E0` / `0x8005E100`). Not `0x801C4BEC`: the routine forms no address in `0x801C4***`, `0x4BEC` occurs at no word in SCUS, and the only relation the bytes carry to that figure is `0x801D0000 - 0x4BEC = 0x801CB414`, a record's `+0x0C` name field. |
| `0x801CD2B8` | u16 | SsAPI 16-bit slot-allocation bitmap. Bit `i` = sequencer slot `i` allocated. |
| `0x801CD2C0` | ptr[16] | SsAPI 16-entry per-slot pointer table. Each entry → `0xB0`-byte sequence-state struct. |

## Overlay slot A (`0x801CE818+`)

Slot A is the per-mode code window. Every image below links at `0x801CE818` (the base the loader reads from `*DAT_8001038C`), the mode's INIT handler streams its PROT entry in with `FUN_8003EBE4`, and exactly one is resident at a time - the same VA is a dialog routine in the field and the battle state machine in battle. Images, extents and the modes that load them ([`boot.md`](../subsystems/boot.md#game-mode-state-machine), [`static-overlay-pipeline.md`](../tooling/static-overlay-pipeline.md)):

| PROT | Extent | Image | Loaded by |
|---|---|---|---|
| 0895 | `0x801CE818..0x801F4017` | Boot `init.pak` - publisher logos, front-end hand-off | the pre-loop boot call, mode 16 |
| 0897 | `0x801CE818..0x801F3817` | Field / town / dialog / world map | mode 2 `MAIN INIT` |
| 0898 | `0x801CE818..0x801F7017` | Battle | mode 20 `BATTLE` |
| 0899 | `0x801CE818..0x801F3817` | Menu: title screen, pause menu, save, shop, casino prizes | mode 22 `CARD INIT` |
| 0902 | `0x801CE818..0x801CF017` | Game over (unreachable in retail) | mode 18 |
| 0970 | `0x801CE818..0x801F3017` | STR / MDEC movie player | mode 26 `STR INIT` |
| 0971 | `0x801CE818..0x801D0017` | Debug menu | mode 0 `CONFIG INIT` |
| 0972 | `0x801CE818..0x801D9817` | Fishing | mode 24 minigame warp |
| 0973 / 0974 | `..0x801CF017` / `..0x801D2017` | Dev modules `OTHER2` / `OTHER3` | mode 24 |
| 0975 | `0x801CE818..0x801D4817` | Slot machine | mode 24 |
| 0976 | `0x801CE818..0x801DC817` | Baka Fighter | mode 24 |
| 0977 | `0x801CE818..0x801D2017` | Muscle Dome contest hub | mode 24 |
| 0979 | `0x801CE818..0x801D2817` | Field-to-battle intro (`efect init`) | mode 8 |
| 0980 | `0x801CE818..0x801D6817` | Dance | mode 24 |
| 0981 | `0x801CE818..0x801CF817` | World-map top-view debug image | mode 12 `MAPDSIP` |
| 0896 | links at `0x801D4DF0` | Foreign-build options / status image - nothing on this disc loads it | - |

The extents are the PROT entries' own sectors, the slice the loader streams. Where an image's code stops short of its extent, the rest is uninitialised data or bytes inherited from the packer's buffer ([`disc-coverage.md`](../tooling/disc-coverage.md)).

Because the loader streams exactly that many sectors (the TOC gap, unclamped), what sits above a short image is whatever the previous image left there. While the field (0897) or menu (0899) is loaded, `0x801F3818..0x801F69D7` holds leftovers - the battle image's bytes, or `init.pak`'s, whose extent runs to `0x801F4017` and which references the range 104 times. Neither 0897 nor 0899 forms an address in it; the SCUS references at `0x801F53D4` / `0x801F53D8` are battle-only ([`move-power.md`](../formats/move-power.md)). The menu overlay replaces the field overlay at the same base when the pause menu opens, so a menu-time address in `0x801CE818..0x801F3817` never names field code.

Neither a "title overlay at `0x801C0000`" nor a "menu overlay = PROT 0896 at `0x801C5818`" exists: the title screen is PROT 0899 code (its tick `FUN_801DD35C` is 0899 file `+0xEB44`), and `0x801C5818` is heap.

### Field / dialog / world map (PROT 0897)

| Address | Type | Purpose |
|---|---|---|
| `0x801CEC40` |  | `u32[8]` screen-frame **corner-writer table**. The eight `jr` targets `801DDA90` / `AB8` / `AE0` / `B00` / `B20` / `B4C` / `B78` / `BA0` that the per-actor frame emitter `FUN_801DD9D4` dispatches through, one per iteration; each writes four `POLY_F4` corner halfword pairs at `a1[+0x08..+0x16]` and `j`s the shared tail `0x801DDBC8`. These words are the family's only references. |
| `0x801CF344` | text | The world-map **dev-menu row strings**, PROT 0897 file offset `0xB2C`, formed by the `lui`/`addiu` pairs at `0x801EAE44` and `0x801EB320`. PROT 0981 aliases the VA as the other slot-A occupant and the two are never co-resident. |
| `0x801D065C` / `0x801D06BC` / `0x801D071C` / `0x801D078C` | code | `Walk Thru Walls` cheat sites. Each word is a `beq v0,zero,...` in the player movement controller `FUN_801D01B0`'s collision path (`0x10400025` / `0x1040000D` / `0x10400028` / `0x1040000C`); the cheat writes `0x06` over the low byte, i.e. it rewrites the branch displacement - a code patch, not a collision-state byte. |
| `0x801D5C08` / `0x801D5D60` |  | The `+0x08` handlers of two ledge-hop templates. The templates are at `0x801F227C` and `0x801F22AC` (`[0, 0xFFFF0000, handler, 0, 0, 0]`), spawned through `FUN_80020DE0` at `0x801D245C` / `0x801D2634` / `0x801D57C0` and `0x801D2760`. The handler addresses are referenced only as data words in those templates, which a five-form reference sweep run `--tables-only` drops as incidental code ([falsified](re-do-not-re-walk.md#field--locomotion)). |
| `0x801F21B4` / `0x801F2214` / `0x801F2254` |  | The **three probe tables**. Not one twelve-row table: the actor-collision probes at `0x801F21B4` (six rows, formed at `0x801CFE74` / `0x801D5A70`), the leading-edge wall probes at `0x801F2214` (four rows, `0x801CFEE8` / `0x801CFFC0` / `0x801D009C`) and the interact facing compass at `0x801F2254` (eight `±64` points, `0x801D0834`); the last ends at the `lw`/`sw` scalar `0x801F2274`. Together the head of the overlay's **data segment** (file `0x2399C..0x25000`), which is not one table. `legaia_disc_audit::field_probe_tables`. |
| `0x801F271C` |  | The one plain **actor template** MAIN INIT spawns. 24-byte descriptor whose `+0x08` handler is `FUN_801D6058`. Materialised once, by `addiu a1,0x271c` at `0x801D6FC0` -> `jal 0x80024c88` at `0x801D6FD8`, with `sh s0,0x1a(v0)` seeding the `+0x1A = 1` scene arm; gated on `_DAT_8007B8B8 == 0`, a **per-scene** gate rather than a boot-only one, so the template is spawned on every ordinary scene entry. Its spawn seat is `(0xA40, 0, 0xA40)` - the template's, not the player's. It is not a cutscene element. |
| `0x801F2738..0x801F3538` |  | The dialog pager's row window: `0x801F2738` row scroll (1/16 px), `0x801F273C` hide countdown, `0x801F2748` reveal counter, `0x801F274C` collapse ramp, `0x801F2750` scroll speed / skip latch (`0x24` / `0x25`), `0x801F275C` short-row hold, `0x801F3534` rows on the page, `0x801F3538` pending text pointer. See [`mes.md`](../formats/mes.md). |
| `0x801F2778` / `7C` / `80` / `84` | 4 × i32 | Write-only mirrors of the scratchpad visible tile window `0x1F8003E8..EB`; no reader on the disc. |
| `0x801F2798` / `0x801F279C` |  | The **camera ease descriptor list**. Six records of `(live global, staging field, width code)` the ease `FUN_801DB510` and the snap `FUN_801DB8EC` walk: pitch `0x8007B790` from staging `+0x02`, yaw `0x8007B792` from `+0x06`, the eye trio `0x800840B8` / `BC` / `C0` from `+0x0E` / `+0x12` / `+0x16`, and GTE `H` `0x8007B6F4` from `+0x26`. Roll is not in the list - the follow camera never rolls. |
| `0x801F2804` |  | The **ease shift table**. Sixteen bytes indexed by the parameter block's `0x8007B60B >> 4`. Each step is `delta >> shift` plus the sign of the delta; a code of `0` snaps in one frame and a code of `0x40 + n` takes the two-shift form `delta >> n` + `delta >> (n + 1)`. |
| `0x801F291C+` | records | Field-overlay effect-descriptor records `[0xFFFF0000][handler ptr][4 param words]`, in PROT 0897's data segment. Slot `0x801F2920` holds the CLUT cross-fade SM `FUN_801E4794` (the world-map palette-cycling writer); sibling slots point at `FUN_801E4D8C` / `FUN_801E5154` / `FUN_801E5338`. |
| `0x801F2948` |  | The **reflection-controller descriptor**. `[0xFFFF0000][0x801E5154][4 param words]`, one slot of the effect-descriptor run above. Materialised by the `lui`/`addiu` pair at `0x801E5780` inside the spawner `FUN_801E573C`, which field-VM `4C 86` calls; `4C 87` retires every actor on the same handler. The spawned actor carries `+0x90` = the executing script's context (the image) and `+0x94` = the actor its last operand byte named (the source), with the mirror line and tracking rect in `+0x80..+0x8A`. |
| `0x801F2B98` |  | **Panel-window descriptor table**, seventeen `0x1C`-byte records, painter pointer at `+0x18` (base formed at `0x801E9B70`). The world-map panel sizer `FUN_801ECA08` and the dev-menu panels index it ([`world-map.md`](../subsystems/world-map.md)). |
| `0x801F33B4` |  | The **subsystem-handler id table**. 52 words, `jalr`-dispatched by `FUN_801F159C` on the actor's `+0x50` id: `7` the state pick `FUN_801F1F4C`, `0x30` the pause-menu session `FUN_801ED308`, `0x29` / `0x2B` Riremito / Rula. Reached by value, so no address reference names a slot. |
| `0x801F3518` | u32 | Running camera angle for the cos-rotation POLY_FT4 batch. Advanced by `DAT_1F800393 * _DAT_801F3524` per `FUN_801D7EA0` call; masked to the 4096-entry trig LUT reached through `0x8007B81C` (the sine base). |
| `0x801F351C` | u32 | One-shot gate flag for the world-map POLY_FT4 batch emitter. `FUN_801D8258` sets it to `1`; `FUN_801D7EA0` clears it after one emission. It is field-overlay data (PROT 0897's image runs to `0x801F3818`), so it is reloaded with the overlay rather than surviving a swap. |
| `0x801F3520` | u32 | Render scale / range. Sourced from `_DAT_8007BCD4` via `FUN_801D8258`'s `param_2`. Used both as `local_3c` and `local_3c / 5`. |
| `0x801F3524` | u32 | Angle step per frame tick. Sourced from `_DAT_8007BCD8` via `FUN_801D8258`'s `param_3`. |
| `0x801F3528` | u32 | OT layer / draw priority. Sourced from `_DAT_8007BCDC` via `FUN_801D8258`'s `param_4`. |
| `0x801F3580` |  | The **camera staging descriptor**. The composer `FUN_801DAB90`'s output and the ease's input: pitch `+0x02`, yaw `+0x06`, roll `+0x0A` (always zero), the eye-space translation trio `+0x0E` / `+0x12` / `+0x16`, the focus trio `+0x1A` / `+0x1E` / `+0x22`, GTE `H` `+0x26`. Every store into it is a `sh`. |
| `0x801F35C0` |  | Tile-board **cell buffer pointer**. `DAT_801F35C0 = FUN_80017888(0, width * height)` at `0x801EF3E8..0x801EF3F4` - exactly one byte per cell and nothing pads it. Freed with the tile-actor table `DAT_801F35BC` by the walk SM's teardown state `0xE` (`FUN_80017B94`, `0x801EFE78` / `0x801EFE88`). See [`tile-board.md`](../subsystems/tile-board.md). |

### Battle (PROT 0898)

| Address | Type | Purpose |
|---|---|---|
| `0x801CED44` | u32[] | **battle action-SM jump table** (PROT 0898), indexed by `ctx[+0x07]`. It is what names an arm's owning state: the word at `0x801CEE38` holds `0x801E3DD8`, so that arm is slot `0x3D` - the Spirit / Item wait state and the only caller of the cast-cue dispatcher `FUN_801F3990` ([`battle-action.md`](../subsystems/battle-action.md)). |
| `0x801CF56C` | u32[32] | **capture-class cast-tick arm table** (PROT 0898 data; sibling of the `0x801CF4EC` table behind `FUN_801F1ED4`). Read by `FUN_801F2160`, indexed by the spell record's `+1` sub-id; arm `i` calls into PROT `935 + i`. |
| `0x801F4DFC` | ptr[3] | PROT 0898: the per-character Ra-Seru absorb-caption prefixes (index character id - 1); `0x801F4C28` is the shared suffix. Battle element `0x59` composes prefix + Seru spell name + suffix into `ctx+0x1F9`, the buffer elements `0x59` and `0x65` both render. Parser `legaia_game_tables::absorb_caption`. |
| `0x801F5CF8` / `0x801F5D90` | code | The `effect_id` special-case handlers of the battle effect cluster ([`effect-vm.md`](../subsystems/effect-vm.md)). |
| `0x801F6950` | u32 | **battle-action overlay PRNG state** (`FUN_801D0290`). Overlay-resident, so it is not the SCUS `rand()` seed and its draws do not perturb that stream. |
| `0x801F696C` |  | The arts queue builder's **special-trigger** flag: cleared at the head of `FUN_801EED1C` (`0x801EED88`), set to `1` by the Miracle arm, the Super tail match and `FUN_801F0450`'s auto-fill arm. Its one reader, `0x801E3840`, gates the strike loop's per-frame swing drift. [Details ↓](#0x801f696c---the-special-trigger-flag) |
| `0x801F6978` / `0x801F6980` |  | Battle-overlay data just below the slot-B base: `0x801F6980..0x801F6987` is the multi-cast **value-readout window** (four slots, count at `0x801F6974`, row `0x801F6834`) that `FUN_801E805C` renders and tears down. PROT 0915 also writes it (seven pairs), reaching *down* into PROT 0898's data ([`cast-module.md`](../subsystems/cast-module.md)). |
| `0x801F6990` | u32[16] | The arts queue-builder's per-token side array: `1` = an accepted art's starter (build loop), `4` = a Super tail-replace starter; read by the marked-starter reorder pass `0x801EF8A0..0x801EF968`, and by SCUS `FUN_8004AD80` at `0x8004B804`, whose store at `0x8004B80C` raises the Arts banner selector `ctx[+0x28B]` over the `3` written just before it. |

### Menu, title, save and shop (PROT 0899)

| Address | Type | Purpose |
|---|---|---|
| `0x801E43E8` / `0x8007B42C` |  | The two tables behind the equip browse column, which is a **slot map** rather than the equip-byte index. Row `0` is the **weapon** row and takes a per-character halfword from `0x8007B42C` (`2, 3, 2` in `SCUS_942.54` - Vahn and Gala's weapon byte is `2`, Noa's `3`); rows `1` and up index `0x801E43E8`, `00 01 00 04 05 06 07`, so the order is weapon, helmet, body, footwear, three Goods. The panel's `slti v0, s0, 4` guard silences exactly the four gear rows. The panel's window-25 row is the **browse row**, not the `EquipSlot` index. |
| `0x801E43F0` | u8[4] | The per-character equip **mask bits** `01 02 04 00`, `and`ed with the equipment record's `+6` character mask; read at `0x801CFA0C`, `0x801D5808`, `0x801DB580`. The byte below it, `0x801E43EF`, is alignment - no word, `lui`/`addiu` pair or branch in any image reaches it, which is what makes the `0x801E43E8` run three tables rather than one. |
| `0x801E43F4` | u16[8] | The per-row slot **pictogram ids** (four gear codes, `0x46` three times for the Goods rows, `0` terminator), read with `lh` at `0x801D22B4`, `0x801D252C`, `0x801D3F44`. |
| `0x801E4404` / `0x801E442C` / `0x801E44B8` / `0x801E4518` |  | The **options tables** and the casino prize table. The options display layout (ten `[u16 row_id, u16 advance]`), its shared string-pointer table, the eight-byte row-node list (zero-terminated; `lw` / `bnez` at `0x801D2A0C`), and the prize-exchange table (`0x60`-byte blocks of eight-byte rows). Each is formed by its consumer's `lui`/`addiu` pair ([`field-menu.md`](../subsystems/field-menu.md#options-screen)). The same VA `0x801E4404` in PROT 0897 is unrelated data ([`overlay-va-aliases.md`](overlay-va-aliases.md)). |
| `0x801E46B0` | i32 | Menu-overlay **selected / staged item id**. The window-34 description box (`FUN_801D4A80`) draws nothing at `<= 0`, and the window-25 compare panel `FUN_801D1290` returns outright at `== 0` (`beq` at `0x801D12BC`) - which is why that panel appears and disappears with the candidate list rather than persisting across the browse step. |
| `0x801E46B4` / `0x801E46B8` | u32 | Shop **quantity** under edit, and the stock cap it is clamped to. The pad handlers `FUN_801DB7F4` / `FUN_801DBD94` step the quantity by `+1` / `-1` (`addiu v0,v0,0x1` at `0x801DB9C0`) and `+10` / `-10` (`addiu v0,v0,0xa` at `0x801DBA58`), clamping against the cap and `1`; the cap is `min(gold / price, 0x63, 0x63 - held)`, derived in phase 0. So the quantity is a value with a stepper, not a cursor into a row list ([`shop.md`](../subsystems/shop.md)). |
| `0x801E46D0` | u32 | Menu-overlay packed **toggle state word** for window 46 (`FUN_801D603C`); bits `0x4000` / `0x2000` / `0x1000` and the low 12 bits select each row's marker kind. |
| `0x801E4DC0` | u8[8] | The equip browse step's **content-id table** (`00 17 15 16 18 1C 1D 1E`, PROT 0899 file `0x165A8`). The step writes one of these into window 23's descriptor `+0` per row, which is what sends the four gear rows and the three Goods rows to different candidate builders. |
| `0x801EF018` | struct | Title-overlay **state struct** base. `+0x154` (`0x801EF16C`) = title-attract countdown (init `0x8000`, decremented by `0x1F800393` per frame; underflow writes `0x8007B83C = 0x1A` -> STR FMV mode 26 -> `MV1.STR`); `+0x158` (`0x801EF170`) = title-overlay frame counter. |
| `0x801EF120` |  | `state[-0xEE0]` **pre-roll / fade ramp**. Counted **down** by `0x80 * frame_scalar` by `AttractIdle` (`0x10`) while the screen is still animating in, and counted **up** to `0x1000` by sub-mode `0x18` before it hands to `0x14`. |
| `0x801F0204` |  | `state[+0x204]` **sub-mode selector**. Drives `FUN_801DD35C`'s jump table; 56 stores across the graph. `0x801DD920` is the *instruction* address of the `sw v0,0x204(a2)` that writes it, not the word - see [`boot.md`](../subsystems/boot.md#a-cold-boot-always-shows-sub-mode-0x10-never-0x02). |
| `0x801F0208` |  | `state[+0x208]` **previous sub-mode**. The sub-mode the previous frame ran; the tick preamble compares it against `+0x204` to log a mode change. |

### Boot `init.pak` (PROT 0895)

| Address | Type | Purpose |
|---|---|---|
| `0x801F369C..0x801F3EB0` |  | `init.pak`'s own globals: `0x801F369C` six-record logo sprite-descriptor table; `0x801F3714` / `0x801F3764` effect-part tables; `0x801F3978..0x801F39A4` memory-card driver state; `0x801F3EA8` fade level; `0x801F3EB0` boot flags. All sit above the image's code, a cross-check that the slot-A base is right. |

### STR / MDEC movie player (PROT 0970)

| Address | Type | Purpose |
|---|---|---|
| `0x801D0D4C` |  | The one-shot init flag. Head of the **initialised** data segment, distinct from the uninitialised region above - the reason the entry has two separate runs. |
| `0x801D0D58` / `0x801D0DDC` |  | The two **MDEC command packets**. `0x801D0D58` = header `0x40000001` then the luma / chroma quant matrices at `0x801D0D5C` / `0x801D0D9C`, which `FUN_801CFCDC` copies from its caller; `0x801D0DDC` = header `0x60000000` then a static IDCT matrix. Both go out through `FUN_801CFFDC(pkt, 0x20)`. |
| `0x801D0E60..0x801D0E9B` |  | The **hardware-register pointer block**. Fifteen words, loaded by `FUN_801CFFDC` and its siblings: DMA channels 0-2 (`0x1F801080..0x1F8010B8`), MDEC0 / MDEC1 (`0x1F801820` / `0x1F801824` at `0x801D0E90` / `0x801D0E94`) and DPCR (`0x1F8010F0` at `0x801D0E98`). A pointer block, not a strided table. |
| `0x801D19A0` |  | The play loop's **decode context**. `0x50` bytes, formed by `801cf10c addiu a0,v0,0x19a0` as the argument to the ring/rect init and passed to every play-loop helper. Head of the image's uninitialised data region, which its loader transfers as part of the sector extent - so the region reads as a zero hole in the extracted entry. |
| `0x801D19F0` / `0x801D91F0` |  | The two **slice staging buffers**. `0x7800` bytes each, stored to `ctx+0x0C` / `ctx+0x10` and ping-ponged on `ctx+0x14`. |
| `0x801E09F0` / `0x801E0A00` |  | Four globals, then the **STRv2 VLC table**. The globals include the demuxer's end-frame latch and the decoder selector; the `0x11000`-byte table destination ends flush against its unpacker `FUN_801F1A00`, whose packed source is at `0x801F1AE8` in the same image. Port: `psx_mdec::strv2_table`. |

### Fishing (PROT 0972)

| Address | Type | Purpose |
|---|---|---|
| `0x801D90DC` / `0x801D912C` / `0x801D9194` |  | Shared tackle / prize sub-screen cursor (seeded from `_DAT_80084450` by hub rows 2 / 3); the hub menu cursor; the line's **projected second endpoint**, filled by `FUN_8003D368` at `0x801D1FB4` (projecting `*s4 + 0x128`) and copied to the fishing line packet's `+0x10` - that it is the rod tip is an inference. |
| `0x801D9168` |  | Tension gauge. |
| `0x801D9174` / `0x801D9178` / `0x801D917C` | 24.8 fixed | The fishing **lure's (x, y, z)** accumulators, seeded from the halfword triple below shifted `<< 8`. The `x` copy is drifted by `frame_delta << 11` each frame the walk-grid probe `FUN_801D7030` reports an obstructed sub-cell (`0x801D2E34..0x801D2E58`), the sign taken from the low bit of `_DAT_80084460`. |
| `0x801D9184` / `0x801D918C` |  | Two tracked 2-D points in the **fishing** overlay, read as `(i16 x at +0, i16 at +4)`; `FUN_801D765C` returns their separation in 64-unit sub-cells and `FUN_80019B28` the bearing between them. The second is the **lure**, and it is a 3-D triple: `0x801D918C` x, `0x801D918E` its **height** (the spawning actor's `+0x16` less `0x80`, `sh a0, 2(a2)` at `0x801CFCEC`), `0x801D9190` z - which is the `+4` the 2-D readers take, stepping over the height. |
| `0x801D91B4` |  | **Hooked latch**, set when the fish takes. It is the *only* gate on the catch HUD's depth readout and tension bar (`FUN_801d1580`), and the strike-splash seed reads it clear - so a host that adds an idle-phase gate of its own draws a different HUD from retail's between the strike and the hook. |
| `0x801D91B8` / `0x801D9108` | i32 | The **caught fish's size** and its copy. Summed from four terms, one of them the remainder of a random draw taken modulo the per-cell water weight (`div s0, s4` at `0x801D3728`, `mfhi` at `0x801D3750`), and stored at `0x801D3814`; `size + 0x400` becomes the spawned object's render scale (`sh a0, 0x72(s1)` at `0x801D381C`). |
| `0x801D91CC` |  | Active fish ID. |
| `0x801D91D0` | ptr | The **hooked object**: the actor the catch spawns through `jal 0x80024C88`, and the one the size above scales. |
| `0x801D91DC` / `0x801D91E4` |  | Fishing overlay **reel-cadence ring**: write index, then 16 `(button, duration)` records of two words. `FUN_801D746C` clears both; `FUN_801D3DB4` walks them. Not a catch log. |
| `0x801D9274` |  | Casting power. |
| `0x801D9298` |  | Fish life. |

### Dev module `OTHER3` (PROT 0974)

| Address | Type | Purpose |
|---|---|---|
| `0x801CEF40` |  | Dev module PROT 0974 (`other3`): the **roster table**. 81 records on a `0x84` stride, walked by `FUN_801CED68` (`801cee00 addiu s3,v0,-0x10c0` forms the base). Its text is Shift-JIS stored as little-endian `u16`; the image itself is a USA build, so the Japanese text is an encoding rather than a foreign link. Parser `legaia_disc_audit::other3_roster`. |

### Slot machine (PROT 0975)

| Address | Type | Purpose |
|---|---|---|
| `0x801D3CAC` |  | Punch-mode unlock. |

### Baka Fighter (PROT 0976)

| Address | Type | Purpose |
|---|---|---|
| `0x801D70C4` / `0x801D711C` / `0x801D7134` |  | Three data blocks at one end of the image. A `u32[22]` gold ladder (`0` to about 70k), a packed-pair block, and the help panel's eleven-word **string pointer table**. The last one's words descend from `0x801CE948` to `0x801CE818` - the slot-A base itself - because they address the image's own head string pool, laid out backwards; the lowest word is the leading NUL, so line eleven is a deliberate blank. |
| `0x801D7DC8` |  | Player special-camera table (three `0x20`-byte rows, indexed by actor `+0x5A`). |
| `0x801DBF06` |  | Gates the secret opponent's tally variant `0x6D` and the `0x33` / `0x34` camera variant. |
| `0x801DBFC4` |  | Player life. |
| `0x801DBFF0` |  | Rounds-won counter. |
| `0x801DC06C` |  | Computer life. |

### Muscle Dome contest hub (PROT 0977)

| Address | Type | Purpose |
|---|---|---|
| `0x801D1A78` |  | The contest hub's **arm word**, dispatched by `FUN_801CF870` through the 51-entry table at `0x801CE990`; the re-entry init seeds `0x0A` at `0x801CEE2C`, and a natural second visit reads `0x0A` beside latch `1`. |
| `0x801D1A7C` |  | The still's **level** - broadcast into all three colour bytes of each quad, the call skipped at zero (`beqz a0, 0x801D00B8`). Six hub arms own it: the re-entry init zeroes it at `0x801CECD0`; arm `0x0A` raises it `4 dt` to `0x80`, `0x0B` lowers it `2 dt` to `0x40` while tally lane 0 sits at its clamp, `0x0C` and `0x15` hold, `0x14` raises it again on the latch-`1` arm, and `0x16` drains it `2 dt` to `0` at `0x801D002C..0x801D0040` ([`ringside-still.md`](../formats/ringside-still.md#on-a-natural-re-entry)). |
| `0x801D1ABC` / `0x801D1AC0` / `0x801D1AC4` / `0x801D1AB8` |  | The tally screen's four per-lane **fade counters**, each clamped at `0x10` - the brightness source the six drawn rows pick from, using four of them (`[0, 1, 2, 0, 3, 3]`) rather than six. |
| `0x801D1AC8` |  | The shared **sink** lanes 0..2 drain into - the HP-restore accumulator - drawn as row **3**, between lanes 2 and 3 rather than under them. Lane 3's own sink is `_DAT_80084440`, the running contest tally, drawn as row 5. |
| `0x801D1ACC` / `0x801D1AD0` / `0x801D1AD4` / `0x801D1AAC` |  | The four per-lane **pending** values the count-up drains, drawn as rows 0, 1, 2 and 4. `0x801D1ACC` is lane 0's: `FUN_801D1184` re-forms the `0x801D` base into a different register between the product and the store (`0x801D11E0` / `0x801D11F0`), so the store's lane has to be read off the second base. |
| `0x801D1AE0` |  | **Panel-still latch** in the contest hub PROT 0977. Zero draws the hub's live six-tile scene; non-zero draws the ringside still as two `POLY_FT4` quads (`FUN_801D00F8`). Written only by the arena init `FUN_801CEA6C` - `0` at `0x801CEB54` on a first entry, `1` at `0x801CEC04` on every re-entry - so the still is a re-entry screen. |
| `0x801D1AE4` |  | Free-running **SFX voice counter**; `FUN_801D1288` round-robins one key-on per frame across voices `0x10..=0x13` on `counter & 3`. Not a brightness cell. |

### Dance (PROT 0980)

| Address | Type | Purpose |
|---|---|---|
| `0x801D46CC` | records | Dance-overlay **HUD widget table**, 34 records x 20 bytes (`addiu v0,v0,0x46cc` at `0x801D2F74`, index `(a2 & 0x3FF) * 20`). Record 0 is the count-in banner: CBA `0x7D0A` at `+0x06`, texel seat `(0x48, 0x90)` at `+0x08`, texel cell `0xA0` x `0x20` at `+0x0A`. The cell is a full extent, not a half-extent: `FUN_801D2F38` halves both at the caller's `0x1000` unit scale (`(w * scale) >> 13` at `0x801D3180..0x801D319C`) before centring on the seat, so the drawn banner is 160 x 32. Layout and the slide / hold callers (seats `0x77` / `0x78`) in [`minigame-dance.md`](../subsystems/minigame-dance.md#hud-widget-table-dat_801d46cc--emitter-geometry). |
| `0x801D53CC` |  | Dance-points counter. |

### PROT 0896 (never loaded)

| Address | Type | Purpose |
|---|---|---|
| `0x801D4DF0` |  | **PROT 0896's link base.** Recovered from the image's own call graph, not from a capture: ten corroborating `jal` targets, all 218 internal `j` landing in-file, and three in-image VA word runs, one holding the base itself. Nothing on this disc loads the image - zero of its 322 SCUS-range calls reach a `SCUS_942.54` function entry - so no runtime window ever holds these addresses ([`static-overlay-pipeline.md`](../tooling/static-overlay-pipeline.md#a-resolution-ratio-is-not-a-base-test)). |

## Overlay slot B (`0x801F69D8+`)

Slot B holds one small module at a time above slot A: PROT 0900 (screen-effect widgets and the top-view grid), PROT 0901 (world-map render), PROT 0967..0969 (battle tutorial and the two boss-stage modules), PROT 0978 (the staged background loader) and the 64 summon / cast images PROT 0903..0966, the largest of them `0x4000` bytes. The pager is `FUN_8003EC70`.

Because the band starts inside PROT 0898's extent, a module paged during battle keeps the battle image's last `0x640` bytes out of its own first ones, and a module loaded in the field (0901) has its head overwritten when the battle overlay comes in. A module-local address means something only for the module named in its row ([`cast-module.md`](../subsystems/cast-module.md), [`slot-b-module-layout.md`](../formats/slot-b-module-layout.md)).

| Address | Type | Purpose |
|---|---|---|
| `0x801F69D8` | u32 + code | **Slot-B link base.** The first word of whichever slot-B image is resident: PROT 0900's jump-table head, PROT 0901's `FUN_801F69D8` (world-map render), and - while a capture-class cast runs - the paged per-spell module, whose word-0 entry VA this word then holds (`0x001000E2` when empty). See [cast-module.md](../subsystems/cast-module.md) and [overlay-va-aliases.md](overlay-va-aliases.md). |
| `0x801F6AA8` / `0x801F6AD8` | jump tables | The staged background loader's **two** dispatchers, inside PROT 0978 at the slot-B base. `FUN_801F6B24` picks between them with `beqz _DAT_8007BAC0` at `0x801F6BA8`: zero takes the 19-arm field-restore table at `0x801F6AD8` (`sltiu 0x13`), non-zero the 12-arm `int.tim` panel-still table at `0x801F6AA8` (`sltiu 0xC`). Both run from phase 2, because SCUS's `FUN_80025358` owns states 0 and 1. |
| `0x801F73F8` | u32 | PROT 0968 stage-module-local dt countdown (module base `0x801F69D8` + `0xA20`); its expiry hands `ctx[+0x06]` back to `0x0B` at `0x801F713C`. |
| `0x801F7A9C..0x801F8F28` | code | PROT 0900's **screen-effect widget family**: the sprite widget `FUN_801F7A9C` and its spawner `FUN_801F8004`, the iris mask `FUN_801F811C` and its control API `FUN_801F8D4C`, the letterbox `FUN_801F8A34` / `FUN_801F8F28`; spawn descriptors at `0x801F8FE4` / `0x801F8FFC`. Field-VM op `0x43` subs `0x10` / `0x11` call into them ([`move-vm.md`](../subsystems/move-vm.md#screen-effect-widget-family-prot-0900)). |
| `0x801F8534` / `0x801F853C` |  | Slot-B module PROT 0907 (`summon_nighto`): its two roll sites. `0x801F8534` is `rand() % 8` - zero kills the victim, anything else confuses it - and `0x801F853C` is the resist roll `rand() % (0x13 - level) >= 9`. The resist is **forced** rather than rolled when the fight is scripted and the victim's monster record carries `+0x20`, and forced again on `rand() % 3 == 0` for character index 3. Only the kill roll forks the module's phase. |
| `0x801F864C` / `0x801F83EC` / `0x801F7A04` |  | Slot-B band: three more of the per-module arm countdowns. One VA per image, not one cell: `0x801F864C` is PROT 0940's (and, at the same address in a different image, PROT 0913's move-VM stager), `0x801F83EC` is PROT 0941's and `0x801F7A04` is PROT 0943's. Each is drained by its own arm's multiplier of the scratchpad frame byte, the same shape as PROT 0955's `0x801F9D28` below. |
| `0x801F8BA8` / `0x801F9200` |  | Slot-B modules PROT 0908 / 0904: the victim latch each writes. A module-local word holding the seat the arm resolved, so later arms of the same cast act on it without re-resolving. Both sit inside their own image's content. |
| `0x801F8EE0..0x801F8EF4` |  | Slot-B PROT 0901 (world map): a **save / restore** of the scratchpad walk box and view-window bytes. It saves `0x1F800384` / `0x1F800385` and `0x1F8003E8..EB` at `0x801F6AA0` and restores them at `0x801F7344` (two references each); the world map reads the same box the field publishes, so the dev menu's CAMERA readout lacks only its row, not a box. |
| `0x801F9D28` / `0x801F9D2C` |  | Slot-B module PROT 0955 (`cast_white_shield`): the two words its tick bodies share. Module-resident (`base + 0x3350` / `+0x3354` of a `0x3800`-byte image), read and written by 48 sites inside 0955 alone. `0x801F9D28` is the per-arm **frame countdown**, drawn down by the `scratch[0x37D] * scratch[0x393]` product; `0x801F9D2C` is the accessory **slot index** the Void Accessories arm rolls. The countdown's frame values are measured for the player-Seru half of the band; for the fourteen trampoline-reached capture-class arms they are unmeasured ([`cast-module.md`](../subsystems/cast-module/timing.md#frame-gating-measured)). |

## Free RAM and stack (`0x801FA9D8-0x801FFFFF`)

Above the largest slot-B image nothing is loaded. The largest slot-B modules (0923, 0934, 0957, 0966) are exactly `0x4000` bytes and end at `0x801FA9D8`. PROT 0900 and 0901, the field-time modules, end lower, at `0x801F91D8`. No instruction in `SCUS_942.54` or any PROT entry forms an address from `0x801FA9D8` up; the stack top comes from a data word (below).

The BIOS enters the executable with `sp = 0x801FFFF0` (the EXE header's `s_addr`), but the startup code replaces it: `0x80026C6C` loads the `__ramsize` word at `0x80026CD8` (`0x00200000`) and `0x80026C74` ORs in `0x80000000`, so the stack grows down from `0x80200000`. The same code passes `0x80200000 - 0x8000` (the stack-size word at `0x8007A8C8`) as the top of the BIOS malloc arena, which therefore stops at `0x801F8000`.

Nothing asynchronous runs on this stack. The PsyQ interrupt callbacks run on their own stack: `ResetCallback` (`FUN_8005FF20`) stores `0x8007A7F0` in the `sp` slot (`0x80079814`) of the `jmp_buf` it hands `HookEntryInt`, so the exception exit `longjmp`s into the dispatcher `FUN_8005FFFC` on that private stack ([below](#0x800797d8---the-callback-stack)). Four routines move their own calls off it onto the scratchpad: each stores `sp` in a slot word and continues at `slot - 4`. They are the render-pass wrapper `FUN_8001D140` (slot `0x1F8002BC`), the `"ME"` archive reader `FUN_8002B28C` (`0x1F8002DC`), and switches inside `FUN_80021DF4` and `FUN_80026CEC` (`0x1F8002A4`), so the actor render dispatcher `FUN_8001ADA4` and everything under it never touches the main stack.

### How deep it goes

Measured by canary fill (probe [`autorun_stack_highwater.lua`](../../scripts/pcsx-redux/autorun_stack_highwater.lua)): each run fills `0x801FA9D8` up to 64 bytes below the live `sp` with `0xDEADBEEF`, plays a path on the retail disc, and takes the lowest overwritten word as the high-water mark. Write breakpoints just above that mark then name the routine that reaches it. Measured from `0x80200000`:

| Path | High-water mark | Depth | Deepest routine |
|---|---|---|---|
| Boot: `CDNAME.TXT` load | `0x801FE420` | 7136 | `FUN_8001D8FC` under the boot initialiser `FUN_8001D424`: a `0x1120`-byte frame holding a 4 KB read buffer, on top of `FUN_8001D424`'s own `0x820` |
| FMV (`MV1.STR` attract) | `0x801FF138` | 3784 | PROT 0970's frame decoder `FUN_801D0378`, which reserves `(12 * macroblocks + 14) & ~7` bytes on the stack (`subu sp,sp,v0` at `0x801D03F8`) |
| Dance contest (the counter's warp into the `other7` hall, a chart to the tally) | `0x801FF9E0` | 1568 | `SsVabOpenHead`'s core `FUN_80068D94` (`0x438` frame), reached from the dance entry `FUN_801CEF54` (a `0x138`-byte frame of its own) through `FUN_8001E54C` -> `FUN_80026314` -> `FUN_80068D34` |
| Pause-menu Save to card | `0x801FFA28` | 1496 | BIOS card calls (kernel RAM `0x00003E84`) under the menu overlay |
| Battle results, then back to the field | `0x801FFA68` | 1432 | `SsVabOpenHead`'s core `FUN_80068D94`, a `0x438`-byte frame, reached from the results `FUN_8004E568` through `FUN_8001E54C` -> `FUN_80026314` -> `FUN_80068D34` |
| Field scene load (memory-card Continue, door, world map) | `0x801FFA70` | 1424 | the same VAB open, from the field init `FUN_801D6704` through `FUN_8001E54C` |
| Fishing (the signboard's warp into `other1`, casts) | `0x801FFA88` | 1400 | |
| Muscle Dome (the sign-up warp, the hub, two legs) | `0x801FFA88` | 1400 | the VAB open again, under a leg's battle loader `FUN_800520F0` (`FUN_80046A20` from the actor pass) |
| Baka Fighter (the cabinet warp, the title, two rounds) | `0x801FFAB8` | 1352 | |
| Slot machine (the cabinet warp, spins) | `0x801FFAD0` | 1328 | |
| Battle load (Mad Ogre + Demon Fly, `[108, 3]`), then a party wipe back to the CARD screen | `0x801FFA88` | 1400 | |
| Battle, every cast and Super Art reached | `0x801FFD38..0x801FFDB8` | 584 - 712 | battle main |
| Field dialogue, inn | `0x801FFD28..0x801FFE60` | 416 - 728 | |

The battle row covers boss and Seru casts (Gaza 2, evolved Cort, Koru, the Nivora duels, Gimard, the flutes, the evolved Seru), the three Super Arts and a 12000-vsync random-pad soak; field soaks of 9000 and 12000 vsyncs stay at the scene-load figure. Every movie on the disc is `320 x 224` (280 macroblocks, a 3368-byte reservation), so the FMV figure holds for all of them.

The minigame rows start at the first vsync after the field VM's warp (game mode `0x18`) of a retail walk to the venue ([capture coverage](../tooling/capture-coverage.md#filling-the-worklist)) and run 3600 vsyncs of seeded pad noise; each figure is the mark before the noise left the venue. The slot machine and Baka Fighter reach theirs while the minigame loads (mode `0x18`), fishing once play starts, the dome in a leg's battle; the dance's VAB open is the deepest use after boot and the FMV decoder.

The boot figure is the `0x801FE420` that every save state carries as its lowest non-zero word, and the run that reaches it is the only one that does: `FUN_8001D424` is called from `0x80016024`, ahead of `main()`'s loop (`0x80016170..0x8001620C`), so it runs once per power-on. After boot the deepest use is the FMV decoder's, `0x801FF138`.

So the band's tenants are clear of the stack. The patcher's Super Arts Pack block (`0x801FD000..0x801FDEB4`) is first written at a battle load, after boot, and sits 4740 bytes below the deepest later use; even the boot path stops 1388 bytes above it. The Conkram freeze fix keeps its stand-in render node at `0x801FAA00..0x801FAA9C` ([`randomizer-internals.md`](../tooling/randomizer-internals.md#conkram-freeze-fix)); it stays zero until a render-node allocation fails.

Three ranges could be filled with no hook at all, because the loader streams exactly the TOC's sector count (`FUN_8003EC70` passes the resolver's count straight to the CD read):

| Range | Size | Loaded by | Resident |
|---|---|---|---|
| `0x801F3818..0x801F69D7` | 12.4 KB | a grown 0897 **and** 0899 | while field or menu is loaded; every battle overwrites it |
| `0x801F91D8..0x801FA9D7` | 6 KB | a grown 0900 **and** 0901 | in the field and on the world map; the `0x4000` battle modules overwrite it |
| `0x801FA9D8..` | up to the stack | a grown 0900 / 0901 | from the first field load until power-off; nothing else reaches it |

Growing an entry is not a same-size patch. 0900 and 0901 are five sectors each and sit back to back on the disc with no slack, and neither ends in padding. Every later TOC word moves and `PROT.DAT` grows, so the change does not fit a same-size PPF. Both alternating images would have to carry the same tail.

## PSX scratchpad (`0x1F800000-0x1F8003FF`)

The PSX has 1 KB of fast on-chip RAM here, outside the 2 MB. Legaia uses the low end for a few GTE staging words and the high end for per-frame state. Most cells from `0x1F80035C` up are reached as displacements off `0x1F800314` (`lui 0x1F80; ori 0x314`, then `lb`/`lh`/`lw` at `+0x48`, `+0x8C`, `+0xD4`, ...), so an absolute-address scan never sees them.

| Address | Type | Purpose |
|---|---|---|
| `0x1F800038` | u32 | The `IR0` the 0901 overworld decoration handlers load before `DPCS` - each object's own depth cue toward `0xD0`. |
| `0x1F800314` | block base | Base of the scratchpad block every cell below is a displacement off - the `lui 0x1F80; ori 0x314` pair, then `lb`/`lh`/`lw` at `+0x48`, `+0x8C`, `+0xD4`, ... . An absolute-address scan never sees any of them. |
| `0x1F80035C` | i16[16] | **Scene floor-elevation ladder** (`= 0x1F800314 + 0x48`) - the sixteen heights a collision byte's low nibble indexes. Not an "inverted-Y mirror table", and not at `0x1F800314` - [details ↓](#0x1f80035c---the-floor-elevation-ladder). |
| `0x1F80037C` | u8 | Current walk-region kind (SCUS `FUN_800180EC`); `0` disables the camera scroll clamp. |
| `0x1F80037D` | u8 | **Game-speed rate scalar** (`0x1F800314 + 0x69`) - not a second per-frame byte. Reloaded from `DAT_8007B7BE` beside `0x1F800391` / `0x1F800393` by the mode-INIT core state reset (`sb a2,0x69(v1)` at `0x80025D70`, in the `bne` delay slot), and written to the literal `8` at `0x80055FBC`. Every consumer that wants elapsed time takes the **product** `*(0x1F800393) * *(0x1F80037D)` - frames x rate - which is why the cast band's per-arm drain is that product, twice the frame byte, or once it ([`cast-module.md`](../subsystems/cast-module/timing.md#frame-gating-measured), [`move-vm.md`](../subsystems/move-vm.md)). |
| `0x1F80037E` | u16 | Scratchpad **near cutoff** (`0x1F800314 + 0x6A`), `0x10` from the scene init (`FUN_8001D424`). Every TMD prim handler behind `FUN_80043390` drops a primitive whose `OTZ` is below it ([renderer](../subsystems/renderer/culling.md#the-per-primitive-near-reject)); the segment emitter `FUN_801D5C2C` rejects a segment whose two transformed Z both fall inside it. |
| `0x1F800384..87` | 4 × u8 | Current walk-region AABB in tiles, store order `rec[0], [3], [2], [1]`; default `0, 0, 0x7F, 0x7F`. |
| `0x1F800388..0x1F80038E` | 4 x u16 | Draw-context **2-D clip rect** (`0x1F800314 + 0x74..0x7A`) used by `FUN_801D56E4`: x-min, y-min, x-max, y-max. The PROT 0900 mask widget reads the same `0x1F800388` / `0x1F80038E` as its screen x-origin and height. |
| `0x1F800393` | u8 | **Per-frame tick byte** - how many display frames the last loop iteration took; the previous frame's value is kept at `0x1F800392`. Written by the frame pacer inside `FUN_80016B6C`. [Details ↓](#0x1f800393---the-per-frame-tick-byte) |
| `0x1F800394` | u32 | **Field-VM transient flag word** - 32 bits, **not** persisted, distinct from the saved story-flag bitmap. `GFLAG_SET` / `GFLAG_CLR` / `GFLAG_TST` (ops `0x2E` / `0x2F` / `0x30`) address bit `1 << (idx & 0x1f)`; the lower 16 bits are re-seeded on every mode switch. [Named bits ↓](#0x1f800394---the-transient-flag-word) |
| `0x1F800394` bit 0 | flag | **Kingdom-overworld flag.** Set on every non-battle kingdom-overworld state (`map01` / `map02` / `map03`, field-run and pause menu) across the mednafen save-state library and clear on every other state, battles fought on an overworld included (capture). The ambient-particle spawner `FUN_801D629C` (PROT 0897) reads it twice (`lw v0,0x80(s4)` with `s4 = 0x1F800314`): at `0x801D6448` it adds a camera-space depth test before the slot pop, and at `0x801D651C` a further `-0x28` height lift; the emitter `FUN_801D6058` switches to its dense profile on it ([`field-ambient-fx.md`](../subsystems/field-ambient-fx.md#the-pool-on-the-kingdom-overworld)). |
| `0x1F800394` bit 23 | flag | Forks op `0x34` sub-0 (`lui v1, 0x80` at `0x801DFD1C` / `0x801DFEB0` in PROT 0897): set -> `FUN_80024E80`, clear -> `FUN_801DE2B0`. No store the disc executes sets it, so retail always takes the clear arm ([settled](re-settled-threads/field.md)). |
| `0x1F800398` | u32 | Overworld ground `RGBC` loaded by `FUN_801F89B8` before its depth cue (`0x2C808080` on keikoku) - the base colour, not the far colour. `FUN_80026CE4` rewrites it every frame as `0x2C000000 \| (0x8007B7B0 & 0xFFFFFF)`. |
| `0x1F8003A0` | ptr | **Active primitive/packet write cursor** (`[0x1F800314]+0x8C`). The `POLY_*` emitters (`FUN_8003C43C` G4, `FUN_8003C510` G3, `FUN_8002BDC4` gradient tile, and the TMD per-primitive emitter `FUN_80027C6C`) allocate their packet here, post-increment by the packet size, then link it through `FUN_8003D2C4`. |
| `0x1F8003E8..EB` | 4 × i8 | Camera **visible tile window** `[nearX, nearZ, farX, farZ]`, signed tile offsets from the camera tile. Written by `FUN_801DBC20` and field-VM op `0x46`; read by the render library's cell emitters, `FUN_801DAA50`, `FUN_801D6058` and dev-menu rows `0x12..0x15`. Formed as `lui 0x1F80; ori 0x314; lb 0xD4(rX)`, so the word scan never sees it. |
| `0x1F8003EC` | u8[] | Tile-flag bitmap base used by op 0x4C nibble-7 (rectangle SET/CLEAR over `+0x4000` offset). |
| `0x1F8003F4` | u32 | Ordering-table base pointer the overworld ground emitter `FUN_801F89B8` (`(max corner SZ >> 5) + 14`) and the fog emitter (`(SZ - 0x10) >> 5`) both index. |
| `0x1F8003F8` / `0x1F8003FA` | i16 | Camera-scroll values used by op 0x23 player path. |

## Hardware I/O registers (`0x1F801000+`)

The memory-mapped hardware registers (GPU `0x1F801810` / `0x1F801814`, SPU `0x1F801C00..`, timers, CD-ROM, pads). Game code reaches them through the PsyQ libraries; the rows below are only the ones this map's other rows refer to.

| Address | Type | Purpose |
|---|---|---|
| `0x1F801080..0x1F8010B8` | regs | DMA channels 0..2 (MDEC in, MDEC out, GPU) base / block / control registers - reached by the STR overlay through its pointer block `0x801D0E60`. |
| `0x1F8010F0` | reg | DPCR, the DMA priority / enable register (pointer at `0x801D0E98`). |
| `0x1F801820` / `0x1F801824` | regs | MDEC0 (command / data) and MDEC1 (control / status), pointers at `0x801D0E90` / `0x801D0E94`. |

## Struct fields

Per-actor fields cited elsewhere in this map. Battle actors live in the pool at `0x800EC9E8`; field actors are allocated from the actor pool behind `0x8007C348`.

| Address | Type | Purpose |
|---|---|---|
| battle actor `+0x8` top byte | u8 | **Draw mode** of the body's tint colour word: bit 31 semi-transparent, bits 24 / 25 the blend rule. The near-camera ghost pass `FUN_8004DC68` sets and clears `0x83000000` (blend `3`), and `FUN_801DB9C4` clears the same bits; `FUN_80043390` ORs the word's ABE / ABR into every packet of the body. |
| battle actor `+0x227` | u8 | Read by the victory drop roll: a seat whose actor has it non-zero cannot supply the drop item (`0x8004F53C`). Written by the capture path; the "capture counter" name is inference. |

### Field actor `+0x72` / `+0x74` / `+0x78` - scale, tint, draw mode

Three per-actor fields that sit side by side and are easy to mis-assign:

- **`+0x72`** is the **render scale** `FUN_8001B964` reads, written by the scripted motion VM's op `0x14`. The field locomotion code reads the same halfword as a speed multiplier.
- **`+0x74`** is a packed `[R][G][B][mode]` word - **byte 0 is red**, split low byte first by `FUN_80043390` into `cr21/22/23` at `0x800434C8`. Motion op `0x0C` fades it through scheduler kind 3.
- **`+0x78`** is the **draw mode** the same op-`0x0C` fade carries alongside the tint.

Neither `+0x74` nor `+0x78` is a position channel, so op `0x0C` is not a glide ([falsified](re-do-not-re-walk.md#field--locomotion)). The ribbon literals in `FUN_8005112C` are a *different* word, reached through `FUN_80048310` -> `FUN_800485BC` at byte 2.

## Global / cell details

Full write-ups for the rows above whose detail outgrew a table cell. Linked from the section tables by **[details ↓]**.

### The camera re-query gate

The field's per-frame controller `FUN_801D1344` holds the only per-frame call
into the camera-zone query, at `0x801D17FC..0x801D1830`, and it is gated on
`_DAT_1F800394 & 0x400000`. With the bit clear the frame only eases
(`FUN_801DB510`) and clamps (`FUN_801DAA50`), so **a bare tile crossing never
re-queries the camera**; the block is held from wherever the player last crossed
a tile some *other* site queried.

The bit cannot arrive by accident. The word's per-mode reseed copies a `u16` out
of the mode table, so the whole upper half starts clear on every mode change, and
only a script raises it - ops `0x2E` / `0x2F` with operand `0x16`. Eight of the
disc's scenes carry such a site (`ropeway`, `station`, `tunnela`, `tunnelb`, `tunnelc`, `nilboa`, `nilboa2`, `noaru`). That makes "does this scene follow the camera
per frame" a property of the scene's own data rather than of the engine, which is
why a port must read it rather than pick a policy. The arms and the other seven
query sites are in
[`script-vm-menuctrl.md`](../subsystems/script-vm-menuctrl.md#0x4c-nibble-0x380x3e---the-camera-zone-arms).

The ease-and-clamp pair itself sits behind a second gate in the same routine:
the local raised at `0x801D1648` when `_DAT_1F800394 & 0x10000` is up, or at
`0x801D16C0` when the player's `+0x10 & 0x80000` (the movement lock) and the
word's `0x400` are both clear. With it down (`beq s3` at `0x801D17DC`) the frame
calls only the shake `FUN_801D9D30`, so a locked player - a conversation, a sit,
a scripted walk - holds the camera where the lock found it, focus included. The
ease writes the focus (`0x801DB820`) only when the player moved, so a player
carried while locked leaves the focus behind until it next walks.

### `0x1F80035C` - the floor-elevation ladder

Sixteen signed heights, indexed by the low nibble of a collision byte. Three
things install a ladder and three read one. It is not an "inverted-Y mirror
table", and it is at `0x1F800314 + 0x48`, not at `0x1F800314`.

**Writers.** Scene entry: `FUN_8003AEB0` copies the MAN header's sixteen
**negated** `short`s from `_DAT_8007B898 + 2`. Script: field-VM op `0x4C`
nibble-9 sub-`0xE` rewrites the whole ladder, subs `0..2` set one rung
oscillating through `FUN_801DDE34` -> `FUN_801DA930`, and sub-`0xF` retires the
oscillators. The fishing bring-up `FUN_801CF070` seeds its own sixteen rungs
descending `-0x20 * n` from `0x1F80037A`, so a fishing venue does not inherit
the field scene's ladder.

**Readers.** The object/actor spawn iterator `FUN_8003A55C`, the bilinear
ground sampler `FUN_80019278` (which is what makes it a *height* table - its
other two inputs are the actor's X and Z), and the bulk terrain-cell emitter
`FUN_801F89B8` at `0x801F8A7C`.

The nibble-9 arm's own write-up is in
[`script-vm-menuctrl.md`](../subsystems/script-vm-menuctrl.md#nibble-9-is-the-floor-height-ladder-not-a-fade).

### `0x8007B83C` - the front-end mode chain

Six stores carry a cold boot from the logo to the field, and each one lives in
the handler that hands off - there is no table field naming the next mode. A
trace that samples the mode word once, early, sees `0x10`; the title screen
runs under `0x17`.

| Store site | Writes | Meaning |
|---|---|---|
| `0x8001D5B8` | `0x10` | READ INIT - one frame of logo initialisation |
| `0x801CEC94` | `0x11` | the `init.pak` hand-off, in a `jal` delay slot |
| `0x801CF4D4` | `0x16` | (the alternate arm at `0x801CF4E4` is the dev CONFIG route on the entry word) |
| `0x80025974` | `0x17` | **CARD** - the mode the title screen actually runs under (`li v0,0x17` at `0x8002596C`) |
| `0x801DFC00` | `0x02` | MAIN INIT, from the menu overlay PROT 0899's NEW GAME arm |
| `0x80025E50` | `0x03` | MAIN - field per-frame |

See [`boot.md`](../subsystems/boot.md).

### `0x80085958` - Item inventory

Mechanism-first treatment (the window, the helper family, the design intent, the folklore): [`inventory.md`](../subsystems/inventory.md).

The array is save block `+0x1818`, on a 2-byte stride `(id, count)`; stacks cap at 99. The read / consume / merge accessors (`FUN_80042310`/`_42EE0`/`_42F4C`/`_423E0`/`_43048`) all scan and write within the active window `gp[+0x2D2]..gp[+0x2D4]` and fully bound the slot index on `gp[+0x2D4]`. The `Have 99 Items` cheat targets the count bytes over `0x80085958..0x800859E8`, which is that cheat's 72-slot general-item **page**, not an engine bound.

**The active window is context state, installed by `FUN_8004313C`** - the sole `SCUS_942.54` writer of either halfword (11 callers; `FUN_800423E0` calls it before normalizing). It branches on the party-member count at save block `+0x454` (`0x80084594`):

| members | window installed |
|---|---|
| `0` | none - the previous window stays intact |
| `1` | story flag 20 (`FUN_8003CE64`) set: `[0, 256)`; clear: the half chosen by `0x80084598` - `[128, 256)` when nonzero, else `[0, 128)` |
| `>= 2` | `[0, 256)`, no flag test |

The length also lands in `gp[+0x2D6]`, so `gp[+0x2D4]` is only ever `128` or `256`. A mid-game battle state with a three-member party reads `3` at `0x80084594`, `(start, end, len) = (0, 256, 256)` and 160 contiguous occupied slots.

**The menu has no raw-index sort / swap primitive.** Across the item-menu overlay (`overlay_menu.bin`, all 129 functions via `dump_menu_inventory_refs.py`) one routine writes the array directly: the Throw Out confirm `FUN_801D8734` zeroes the selected slot's id and count itself (`sb zero` at `0x801D88FC` / `0x801D8910`, see [`inventory.md`](../subsystems/inventory.md)). Every other inventory op calls the SCUS helpers, passing item ids or helper-returned slots.

**The add helper stores the id before its bound check.** In `FUN_800421D4` the id store at `0x800422BC` precedes the guard and only the count store is guarded (see [`functions.md`](functions.md)), so a full-window add writes the item id **one slot past** the window, at `0x80085958 + gp[+0x2D4]*2`. With `FUN_8004313C`'s only two `end` values that is `0x80085A58` (`end = 128`) or `0x80085B58` (`end = 256`) - the latter the first byte past the save block, where the sound-driver work area begins. It is not `0x800859E8` (save block `+0x18A8`), which is only the end of the 72-slot cheat page.

A hit on the `pc=0x800422BC` store is not out-of-window evidence by itself: it executes on *every* successful add, and the free-slot scan before it exits either at the first `id == 0` slot (ordinary, in-window) or at `i == end` (the primitive). Captured writes of `id=0x9C` at `0x800859E8` (casino prize exchange) and `id=0xD0` at `0x800859EA` (equip-unequip) are consecutive slots 72 and 73 - the ordinary id store for a bag whose first free slot was 72.

**The primitive is unreachable through the retail add call sites in normal play.** A `[0,256)` window holds at most 255 distinct ids (the merge pass keys on the id byte, `0` is the empty sentinel), so a hole always remains and the free-slot scan exits in-window; the half-windows are a transient solo phase whose real item population is well below 128. Only a non-add path (debug menu / cheat / crafted save) can force the `i == end` exit. See [`re-settled-threads.md`](re-settled-threads/title-boot-overlays.md#full-window-item-add-oob-reachability).

A memory-safe model of this accessor family, with the primitive surfaced as `AddOutcome::OobIdWrite { oob_target, written_id }`, lives in [`legaia_save::retail_inventory`](../../crates/save/src/retail_inventory.rs).

### `0x8007C018` - Global TMD pointer table

Installer `FUN_80026B4C @ 0x80026BA8` is the *sole* writer, across SCUS and every world-map overlay ([`find_addr_materializer_dat_8007c018.py`](../../ghidra/scripts/find/find_addr_materializer_dat_8007c018.py)). Every populated entry `[0..DAT_8007BB38]` is a post-fixup Legaia TMD: magic `0x80000002`, flags = 1, `group_count` at `+0x8`, group-descriptor array (`0x1C`-byte stride) at `+0xC`.

Only asset-dispatcher cases `0x02` / `0x09` reach `FUN_80026B4C`. The type-`0x05` slot-4 bank does **not** install into `DAT_8007C018`, so the slot-4 outer-pack signature is absent from steady-state RAM.

A settled **field-scene** state (scene `dolk`, `game_mode 0x03`, scene id `0x3c`) holds 143 entries:

- `[0..4]` - 5 character-mesh TMDs. Disc source: PROT 0874 `befect_data` section 0, byte-equality verified; see [`world-map-overlay.md` § Disc-side source of `[0..4]`](../formats/world-map-overlay.md#disc-side-source-of-04).
- `[5..142]` - 138 **scene-pack** TMDs, the scene's field-file TMD pack, installed as one contiguous pack by the single descriptor walk `FUN_80020224` → `FUN_8001f05c` case 2 → `FUN_80026B4C`. The `0x8011xxxx` addresses in it are TMDs from that pack, not slot-4 bodies.

A mid-load state (the `geremi` field scene, scene id `0xa5`) shows fewer installed entries. Entries past `DAT_8007BB38` are stale pointers from the previous game state, and no consumer reads them.

Consumers: `FUN_801F69D8` (world-map top view), `FUN_80021B04` / `FUN_80024D78` (SCUS actor allocators), `FUN_801D77F4` (overlay actor allocator), `FUN_801D8280` (table walker), `FUN_8001E890` (per-pack count override), `FUN_8001EBEC` (per-party-member group-descriptor patch - the equipment-conditional mesh swap for 3 party slots at `DAT_8007C018[DAT_8007B824 + 0..2]`).

### `0x80076C10` - one table, three names

Three subsystems index this array, each under its own name: a battle **pose-slot array**, the party-panel **publish target**, and the Muscle Dome's **element layout table** / "battle HUD block base". All three cite the same base and the same `0x18` stride; they are one table. Prefer "screen-element placement table".

A record is a **screen-element placement**, not a pose. `FUN_801D5778` clones a record and writes `dst[+0xA] = src[+0xA] - 0x140`; `0x140` is 320, the PSX display width, so the field it shifts is a **screen X** and the operation is the slide-in idiom "place this element one screen to the left". The initialised data agrees: `+0x0A`/`+0x0C` carry a second x/y that goes negative (e.g. `-44`) where `+0x02`/`+0x04` do not, and `+0x14` is either null or a pointer into the `0x8007B6xx` gp-pool band.

| Offset | Field |
|---|---|
| `+0x00` / `+0x01` | element id, seat A / seat B (usually equal; records 41 / 42 carry them byte-swapped) |
| `+0x02` / `+0x04` | seat A x / y |
| `+0x06` / `+0x08` | content width / box height (shared by both seats) |
| `+0x0A` / `+0x0C` | seat B x / y - the pair `FUN_801D5778` pushes by a screen width. "From / to" is the safe name: the plaque, chip and panel families park at B, record 42 parks at A |
| `+0x0E` / `+0x0F` | kind, seat A / seat B |
| `+0x10` | `13` on the framed-window and roster rows (kinds `0x03` / `0x07` / `0x44`), `0` elsewhere; no spawn arm reads it |
| `+0x12` | zero in all 103 records |
| `+0x14` | content **string** pointer - measured by the rendered-width kernel `FUN_80035F04` into `+0x06`; the battle name plaque points it at the acting actor's display-name buffer `actor+0x1BC` (not an animation descriptor) |

`+0x08` is not one constant: `0x0C` is the 12-pixel line height of the plate-run family (name plaque, party status bar, command chips), while the roster panels carry `50` and the framed windows `120` / `42` / `28` / `26`.

The record is a **two-seat pair**: `FUN_801D8DE8` has one spawn arm per seat (`0x801D92E8` for A, `0x801D935C` for B, chosen by `mode & 1`) and arms the glide `FUN_801DB7B0` toward the seat it did not spawn from. Three movers copy records around the table: `FUN_801D5718` (land: seat B into both seats), `FUN_801D5778` (launch: seat B pushed `-0x140`), `FUN_801D57E8` (clone). Records 41/42 (`+0x3D8` / `+0x3F0`) are the pair `FUN_801D5854` shifts inline: 42 inherits 41's string, width and seat-B x; 41 takes `actor+0x1BC`, is measured, and is re-seated at centre x 232 with a right clamp at 304 and a park at 328 or beyond.

The array holds **103 initialised records**, `0x80076C10..0x800775B8`; parser `legaia_ui_formats::screen_elements`, disc-gated oracle `crates/ui-formats/tests/screen_elements_real.rs`. The disc bytes bound the extent. It is not 200 records to `0x80077ED0`: index 129 is `0x80077828`, the per-monster [steal table](../formats/steal-table.md), so 129 is a hard ceiling, and the placement shape itself stops at 103 - every record below keeps all four coordinates within `+/-416` while record 105 already carries `-1000`.

A record is a **content box**, and the chrome around it is derived rather than stored - `pen = (x, y - 2)` and `plate = (x - 8, y - 6)` sized `(w + 16, 20)`. [`battle.md`](../subsystems/battle.md#one-placement-record-derives-every-plate) has the packet evidence and the per-surface table.

### `0x8007B8C2` - build-mode (dev/retail) loader selector

This halfword is the single most-consulted build-mode switch in the executable.
Every one of its 40 read sites is an `lh` (signed halfword) at `0x8007B8C2`, and
every one splits the same way:

- **`!= 0` - retail.** Open by PROT-TOC index from the in-RAM table at
  `0x801C70F0` (`FUN_8003E8A8` + `FUN_8003E800`, or `FUN_8003EB98`).
- **`== 0` - dev.** Open by filename through `FUN_800608F0`, whose entire body
  is `break 0x103` - a PsyQ dev-station host trap. Retail hardware cannot
  service it, and the `h:\` paths it opens are not on the disc.

Read sites include the `FUN_8001FD44` scene-change packet
([`subsystems/asset-loader.md`](../subsystems/asset-loader.md)), field
locomotion's streaming read
([`subsystems/field-locomotion.md`](../subsystems/field-locomotion.md)), the
battle-data archive open at `FUN_8003E8A8(0x365)`
([`subsystems/battle.md`](../subsystems/battle.md)), and the world-map overlay
pool fill ([`formats/world-map-overlay.md`](../formats/world-map-overlay.md)).

**Retail boots with the halfword at `1`.** `main()` (`FUN_80015E90`) writes it
once during cold-boot init:

```
80015f00  jal  0x8003F084      ; body is `jr ra` / `addiu v0,zero,0x1` - returns 1
80015f04  nop
80015f08  sh   v0,0x5aa(gp)    ; gp = 0x8007B318, so EA = 0x8007B8C2
```

`FUN_8003F084` is a two-instruction leaf that returns the constant `1`
unconditionally, and `0x80015F00` is its only caller - a stubbed-out build-mode
predicate the dev build presumably returned `0` from. The store is **gp-relative**,
so a sweep for only the absolute `lui 0x8008` / `-0x473e` form finds no writer (see
[`tooling/ghidra.md`](../tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims)).

The flag is **not** established by BSS zero-init: `SCUS_942.54`'s PS-X EXE header
carries `b_addr = 0, b_size = 0`, so the BIOS clears no BSS for this executable
at all (see [Static work area](#static-work-area-0x8007b800-0x800917ff)). The boot-time store is the only thing that sets it. Live save states
agree: the halfword reads `1` in all 60 captured states, across field, battle,
world-map, stock-disc and randomized runs.

The companion in-game debug-menu enable `0x8007B98F` is **not** stripped. It has no *byte-granular* reader because
it is byte +3 (MSB, little-endian) of the 32-bit debug-mode word `_DAT_8007B98C`,
and that word is the consumer surface - statically pinned at `FUN_8001822C` plus the
resident field-overlay gates. Poking `_DAT_8007B98F = 1` brings up the debug menu on
SELECT+triangle in the NA retail build. See
[`re-settled-threads.md`](re-settled-threads/title-boot-overlays.md#_dat_8007b98f-is-byte-3-of-the-debug-mode-word-_dat_8007b98c).
None of the 557 catalogued GameShark / Pro-Action-Replay codes in
[`legaia-cheats`](cheats.md) target `0x8007B8C2` or `0x8007B98F`.

**Not reachable from the script-VM flag ops.** The field-VM SET/CLEAR/TEST flag
ops (`0x50`/`0x60`/`0x70` → `FUN_8003CE08`/`_CE34`/`_CE64`, shared with the move
VM) write `(&DAT_80085758)[(int)idx >> 3]` (`sra`, i.e. arithmetic shift) into
the single fourth flag bank at `0x80085758`. The field-VM dispatcher constructs
`idx = (opcode & 0x8F) << 8 | operand` in full-width registers - always positive,
max `0x8FFF` - so its window is `[0x80085758, 0x80086957]`. The move-VM widget
wait-op instead reads its flag operand as an **i16**, whose sign-extended
negatives reach down to `0x80085758 - 0x1000 = 0x80084758`. Neither window
includes `0x8007B8C2` (it lies below both lower bounds) - there is no
out-of-bounds flag-index path from script bytecode to the build-mode selector or
the debug-menu enable. A from-scratch engine should treat both as build-time
constants and keep its flag-bank writes bounded.

### `0x800797D8` - the callback stack

`ResetCallback` (`FUN_8005FF20`) clears `0x800797D8..0x8007A83F` word by word at boot and points the PsyQ interrupt-callback stack at its top, `0x8007A7F0`.

- The stack is `0xFDC` bytes. The lowest non-zero byte in 274 of 275 library states is `0x8007A570`, about 640 bytes of use.
- The floor below that is zero on the disc and in every state. Because the block is cleared at boot, code placed there has to be copied in at run time, after `ResetCallback`; bytes patched into the image do not survive.
- The cheat-derived `0x8007A6BC` row (the acting character's HP/MP scratch) falls inside the used part of this stack.

### `0x8007B64A` - the battle stage id

The byte selects which boss-stage image the battle loader pages into slot B.

- **Reader.** The `0x8005269C` site hands the slot-B pager `FUN_8003EC70` this byte `+ 71`, and the pager's index is `a0 + 895` with no upper clamp, so `2` / `3` page PROT `0968` / `0969` and `0` skips the load.
- **Value writers.** The field entity tick `FUN_801DA51C` clears it at `0x801DA69C` and writes `1` at `0x801DA6A8` when system flag `0x19` is set; battle latches `3` at `0x801E6D2C`.
- **Zeroing sites.** SCUS `0x80046E74` / `0x800557AC` / `0x80056114`, field `0x801DA69C`, and both stage images at `0x801F7120` (PROT 0968 and 0969) when the module hands the flow back.

Every access is `gp`-relative, so an absolute-address sweep sees none of them.

### `0x8007B6F8` - the kingdom-TMD prefix offset

The count of party-character TMDs that precede the kingdom-bundle (scene) TMDs in `DAT_8007C018`. Three consumers add it to a model index:

- The world-map dispatcher does `DAT_8007C018[(actor_kind8 + DAT_8007B6F8) * 4]`, which shifts world-map actor-kind indices past the party prefix.
- The scripted motion VM's op `0x0E` uses it as the low-operand model base (the high-operand base is `0x8007B824`).
- Field-VM `4C D8` reads it as a halfword (`lhu s0, -0x4908(v1)` at `0x801E2DE0`) and adds its model operand, so that operand is a **scene-bank** index ([`script-vm-menuctrl.md`](../subsystems/script-vm-menuctrl.md#the-model-operand-is-a-scene-bank-index)).

Writers: `FUN_80020118` (field-load entry; resets to 0) and `FUN_8001E890` / `FUN_8001E928` (set to `DAT_8007B824 + *player_pack_count`).

### `0x8007B9D4` - the PROT 0874 section-0 buffer

The pointer to the decoded character pack. Its readers are `FUN_8001E890`'s decode arms and the model-pack registrar at `0x8001EAFC`, which takes the pack count off `+0x00` with no clamp and `jal`s `FUN_80026B4C` once per word offset.

It names the same heap block in 97 of 98 catalogued states. In the battle states it reads as another allocation, because the battle load reuses the block - but the registrar is never *entered* over a reused block, because its `gp+0x6AC` gate (`0x8007B9C4`) is reset first ([settled](re-settled-threads/battle.md)).

### `0x8007BAC0` - the special-battle restriction word

Any set bit suppresses gold, EXP, drop, steal, absorb, spell XP and a granted monster flee ([settled](re-settled-threads/battle.md)). Bit `0x100` also gates `0x801E7978` / `0x801E7B40`.

Two writer families:

- **SCUS battle init**, keyed on the first enemy monster id (`0x800519FC`; `0x8005200C` on map `0xC` / `0x15`).
- **The arena, seeding the word whole.** `FUN_801CEA6C` stores zero at `0x801CEB8C` and then `0x101` / `0x111` / `0x321` at `0x801CEBA0` / `0x801CEBB4` / `0x801CEBC8` on story flags `0x536` / `0x537` / `0x538`, last match winning. All three seeds carry `0x100`, the top one `0x200`.

### `0x8007BAC8` - the BGM request id

Four `sw` sites disc-wide, all in PROT 0897 and all `gp`-relative, so only a `gp`-relative sweep reaches them:

| Site | Writer |
|---|---|
| `0x801E012C` | field-VM op `0x35` sub-1 |
| `0x801E0254` | field-VM op `0x35` sub-9 |
| `0x801EAD1C` | the dev menu's `BGM CALL` row, installing a sound-test table id |
| `0x801D6844` | a conditional `sw $zero` inside the per-scene field initializer `FUN_801D6704` |

So the scene **loader clears** the id and the script installs it. The value `0x1000` is a park sentinel: the resolver compares against it at `0x8002454C` and copies the pending index onto the loaded-index barrier, skipping the load.

### `0x8007BD0C` - the formation cell

The cells run `0x8007BD09 + seat`, so seat 3 (monster 0) is `0x8007BD0C`.

- The AI picker `FUN_801E9FD4` switches on the cell (`0x801EB73C`), so each case is bespoke AI for one monster id. `see ghidra/scripts/funcs/overlay_battle_action_801e9fd4.txt`.
- The same body indexes the PROT 0898 179-arm `jr` table at `0x801CF1CC` with it (`lbu(0x8007BD0C + $s7) - 4` at `0x801EA9FC`, bound `0xB3`) and writes it back at actor `+0x1DE`.
- The battle draw tick `FUN_800480D8` reads `0x8007BD0D` as `gp+0x9F5`, zero meaning a lone monster.

### `0x8007BD24` - battle context fields

Offsets into the battle context block the pointer names (the battle-actor / AI ctx block):

| Offset | Field |
|---|---|
| `+0x07` | the action-state cursor the whole battle keys on |
| `+0x9` | the pending-SFX write counter |
| `+0x13` | active slot |
| `+0x27` | the steal latch, set by `FUN_8004AD80` at `0x8004B3E4` and cleared at each strike chain's exit (`0x801E3A84` in `FUN_801E295C`) |
| `+0x276` | the side-band applier's stage byte, written by `FUN_801DABA4`, `FUN_801E295C` and `FUN_801F12D0`; both CD-XA cue arms (`FUN_8004FCC8` and `FUN_8004FE5C`) test it. Not a tutorial flag |
| `+0x279` | module phase byte while a capture-class [cast module](../subsystems/cast-module.md) is paged |
| `+0x28A` | battle-mode counter |

### `0x8007BDD8` - the field clip base writers

- The pad controller `FUN_801D01B0` is the main writer (`0x801D0424..0x801D04A4`): idle `2`, walk `1`, run `3`, `99` under `0x8007B6A8`.
- The hop phase machine `FUN_801D2298` writes `6` / `7` / `1`.
- `FUN_801D1EC4` writes `2` on one arm (`0x801D21AC`).
- The system channel's `FUN_80039B7C` stores `2` every field tick at `0x80039D94`, after the settle has read the base, which is why the player idles whenever the pad step is skipped ([`field-locomotion/clip-base-settle.md`](../subsystems/field-locomotion/clip-base-settle.md#retail-capture-of-the-base-writers)).

### `0x800917B0` - the SPU address table

`FUN_800265E8` seeds the table as words (`sw` at `+0x4` .. `+0x2C`), as the values above `0xFFFF` require:

| Entries | SPU address |
|---|---|
| `[0]`, `[10]` | `0x1010` |
| `[1]`, `[5]` | `0x10010` |
| `[2]`, `[6]` | `0x33010` |
| `[3]` | `0x60010` |
| `[4]`, `[7]` | `0x65010` |
| `[8]` | `0x6C810` |
| `[11]` | `0x6F010` |

Entries 10 and 0 share a base, so the credits bank (`0x1010..0x641C0`) lands over the resident SFX banks of slots 0 to 3 but short of slot 4 / 7.

### `0x801C6ED8` - the CD-XA clip table

Each of the 34 slots is `[CdlLOC][u32 byte_len]`: `+0x0` is the 4-byte BCD-MSF `CdlLOC` disc start, `+0x4` the length, and zero marks an empty slot.

- **Fill.** `FUN_801CFA78` (PROT 0895 `init.pak`) sprintf-generates `\XA\XA%d.XA;1` per slot and stages `[BCD-MSF][size]` via the ISO9660 lookup `FUN_8005DBB4`. No XA LBA is stored absolutely, so the table survives a disc relayout.
- **Read.** The XA cue starter `FUN_8003D53C` converts the entry through `msf_to_lba` (`FUN_8005C42C`) and drives the CdSync-callback state machine `FUN_8003D764`, which issues `CdlSetfilter {file 1, chan}` per cue. See [`cutscene.md`](../subsystems/cutscene.md#xa-channel-selection).

### `0x801F696C` - the special-trigger flag

Three sites set the flag to `1` after `FUN_801EED1C` clears it at its head (`0x801EED88`):

- the Miracle arm (`sw` at `0x801EF5B8`, the delay slot of the `j` at `0x801EF5B4`);
- the Super tail match (`0x801EFBD4`);
- `FUN_801F0450` at `0x801F0518` - the head of its **auto-fill** arm, the first instruction past the `+0x16E & 0x404` veto, not its art insertion tail - so it is raised for every party slot that arm takes.

Its one reader, `0x801E3840`, gates the strike loop's per-frame swing drift for a clip that carries a header byte (port `swing_drift`). That reader is what makes Miracle-before-Super ordering observable. See [`battle-action.md`](../subsystems/battle-action.md).

### `0x1F800393` - the per-frame tick byte

The frame pacer is the block at `0x80016E4C` inside `FUN_80016B6C` (`see ghidra/scripts/funcs/80016e4c.txt`).

- **Vsync-locked leg:** `sb v0,0x393(at)` at `0x80017068`.
- **Measured leg:** picks `1` / `2` / `3` / `4` against the elapsed-time thresholds `0xF1` / `0x1FF` / `0x2D1` at `0x80017124..0x8001715C`, then caps the result against `_DAT_8007B9D8`.

Readers: op `0x4A` `WAIT_FRAMES`; the `0xFFFF` sentinel in op `0x4C` nibble-C sub-B/C; and the title-attract countdown at `0x801EF16C`, which subtracts it every tick ([`boot.md`](../subsystems/boot.md#tick-function)).

### `0x1F800394` - the transient flag word

The **lower 16 bits** are re-seeded on every mode switch from `mode_table[_DAT_8007B83C].param` (`+0x14`; the table row is `(&DAT_800707A0)[_DAT_8007B83C * 0x18]`) by `FUN_8001DCF8 @ 0x8001E17C`, the word's sole non-RMW writer ([`save-screen.md`](../subsystems/save-screen.md)). The upper half therefore starts clear on every mode change.

| Bit | Meaning |
|---|---|
| bit 0 | kingdom-overworld flag (own row in the scratchpad table) |
| bit 1 (`0x2`) | the frame's full-screen fill: the frame-begin driver `FUN_8001698C` latches it into `gp+0x3B4` (`0x800169E0..0x800169F8`), and while that word is set the frame-end driver `FUN_80016B6C` links one `GP0 0x60` rectangle at `(0, 0)` the size of the screen words `0x1F80038C` / `0x1F80038E`, in the colour bytes `0x80083F5D..0x80083F5F`, into the ordering table's last slot (`0x80016FA8..0x80017030`). Set in every play state the execution census runs; it is a mode `param` bit, not a debug switch |
| `0x800` | the play-time counter's gate: the frame-end driver adds the frame step to `0x80084570` while it is set (`0x80016ED0..0x80016EFC`; `GameMode::play_counter_runs`) |
| `0x40` | scene-transition pending, set by the scene-change packet `FUN_8001FD44`. Not a "dialog active" lock |
| bit 22 (`0x400000`) | the [camera re-query gate](#the-camera-re-query-gate) |
| bit 23 | forks op `0x34` sub-0 (own row in the scratchpad table) |
| `0x01000000` / `0x02000000` | gate op `0x4C` nibble-4 sub-9's tristate dispatch |

## See also

- [`docs/reference/functions.md`](functions.md) - the functions that read and write these globals.
- [`docs/subsystems/boot.md`](../subsystems/boot.md) - how the PROT TOC and key globals get installed at `0x801C70F0`.
- [`docs/tooling/ghidra.md`](../tooling/ghidra.md) - the LUI+ADDIU writer hunt that pins these addresses.
- [`docs/tooling/static-overlay-pipeline.md`](../tooling/static-overlay-pipeline.md) - how each overlay's load base is recovered from the disc.
