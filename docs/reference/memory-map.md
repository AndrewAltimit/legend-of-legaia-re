# RAM map + key globals

This page lists what each part of the PlayStation's memory holds while *Legend of Legaia* (USA, `SCUS_942.54`) runs. Every address is a **VA**, a virtual address as the CPU sees it, written `0x8xxxxxxx`. The page is ordered by address: the [region map](#region-map) gives the region a VA falls in, and each region's section lists its globals from the lowest address up.

Four terms recur:

- **`gp`** is the MIPS global-pointer register, set once by the entry stub to `0x8007B318`. Most of the executable's globals are reached as `imm(gp)`, which a search for the absolute address does not find; `gp+0xNNN` in a row is that form.
- **PROT** is `PROT.DAT`, the disc archive that holds the game's assets and its runtime code images, addressed by entry number (`PROT 0897`).
- **Overlay slot A / slot B** are two RAM windows, `0x801CE818+` and `0x801F69D8+`, that code images from PROT are loaded into at runtime. Every slot-A image links at the first base and every slot-B module at the second, and one of each is loaded at a time, so an address in either window means different things in field, battle and menu mode. The overlay sections are split per image; see [Overlay slot A](#overlay-slot-a-0x801ce818).
- **The scratchpad** is 1 KB of separate on-chip RAM at `0x1F800000`, outside the 2 MB of main RAM. Legaia keeps the field-VM's transient flag word and several per-frame cells there, so a flag a script tests may be stored there rather than in main RAM. See [PSX scratchpad](#psx-scratchpad-0x1f800000-0x1f8003ff).

Rows cite their source: a `FUN_` address, a `ghidra/scripts/funcs/` dump path, or the cheat code that identified them. Where a global's semantics are only partly understood the row says so.

## Region map

The PlayStation has 2 MB of main RAM, which the game addresses through the cached KSEG0 window `0x80000000..0x801FFFFF` (the same bytes also appear at `0x00000000` and, uncached, at `0xA0000000`). There is nothing above `0x801FFFFF`: on a retail console the next 6 MB of the window mirror the 2 MB, and only the 8 MB development hardware the heap init probes for has RAM there. The layout below is fixed by the `SCUS_942.54` header (`t_addr = 0x80010000`, `t_size = 0x6B800`, initial `sp = 0x801FFFF0`, which the startup code replaces with `0x80200000`), the heap init in `main()`, and the overlay load bases in `crates/asset/data/static-overlays.toml`.

| Range | Size | Region |
|---|---|---|
| `0x80000000..0x8000FFFF` | 64 KB | [Kernel RAM](#kernel-ram-0x80000000-0x8000ffff): exception vectors and the BIOS's own tables. |
| `0x80010000..0x80015E8F` | 24 KB | [`SCUS_942.54` image head](#scus_94254-image-head-0x80010000-0x80015e8f): jump tables, constant matrices, strings. |
| `0x80015E90..0x8006F17F` | 357 KB | [`SCUS_942.54` code](#scus_94254-code-0x80015e90-0x8006f17f): game code and the statically linked PsyQ libraries. |
| `0x8006F180..0x8007B7FF` | 50 KB | [`SCUS_942.54` data segment](#scus_94254-data-segment-0x8006f180-0x8007b7ff): static game tables, then the `gp` small-data block from `0x8007B318`. |
| `0x8007B800..0x800917FF` | 88 KB | [Static work area](#static-work-area-0x8007b800-0x800917ff): uninitialised globals, in the four parts below. |
| - `0x8007B800..0x8007BFFF` | 2 KB | [`gp` globals](memory-map/gp-globals.md#gp-globals-0x8007b800-0x8007bfff): mode and pad words, debug flags, battle / camera / sound globals. |
| - `0x8007C000..0x8008413F` | 32 KB | [Actor and mesh tables](memory-map/work-area.md#actor-and-mesh-tables-0x8007c000-0x8008413f): the global TMD pointer table, the actor allocator, the VDF table. |
| - `0x80084140..0x80085B57` | 6.5 KB | [Save block](memory-map/work-area.md#save-block-0x80084140-0x80085b57): the `0x1A18` bytes a save is composed from - character records, flags, item bag. |
| - `0x80085B58..0x800917FF` | 47 KB | [Work buffers](memory-map/work-area.md#work-buffers-0x80085b58-0x800917ff): the sound-driver work area, CDNAME table, pad history. |
| `0x80091800..0x801C5FFF` | 1234 KB | [Heap](#heap-0x80091800-0x801c5fff): scene bundles, models, sound banks, the battle context and actor pool. |
| `0x801C6000..0x801CE817` | 34 KB | [Resident buffers](#resident-buffers-0x801c6000-0x801ce817): the in-RAM PROT TOC, the XA clip table, libcd / SsAPI state. |
| `0x801CE818..0x801F7017` | up to 162 KB | [Overlay slot A](#overlay-slot-a-0x801ce818): one per-mode image at a time - field, battle, menu, a minigame, boot, FMV. |
| `0x801F69D8..0x801FA9D7` | up to 16 KB | [Overlay slot B](#overlay-slot-b-0x801f69d8): small paged modules - summon / cast, world-map render, battle stage. |
| `0x801FA9D8..0x801FFFFF` | 22 KB | [Free RAM and stack](#free-ram-and-stack-0x801fa9d8-0x801fffff): the stack grows down from `0x80200000`. |
| `0x1F800000..0x1F8003FF` | 1 KB | [Scratchpad](#psx-scratchpad-0x1f800000-0x1f8003ff): separate on-chip RAM, not part of the 2 MB. |
| `0x1F801000+` | - | [Hardware I/O registers](#hardware-io-registers-0x1f801000): DMA, MDEC, GPU, SPU. |

Slot A and slot B overlap in the table because the images overlap in memory. Slot B begins `0x640` bytes below the top of PROT 0898's extent, so the battle image and a slot-B module share `0x801F69D8..0x801F7017`, and those bytes hold whichever was loaded last. The heap's top end and the resident buffers are directly next to each other.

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

The first 64 KB belong to the BIOS: the exception vectors (`0x80000080` general exception), the kernel's process / event tables and its own work area. The game reaches the kernel only through the BIOS call vectors (`A0` / `B0` / `C0`), via the PsyQ wrappers linked into `SCUS_942.54`, and no game global is stored here.

One kernel word is part of the game's state: `0x80009010` is the BIOS `rand()` seed. `A(2Fh)` (`0xBFC02200` in the SCPH-5501 ROM) loads it, multiplies by `0x41C64E6D`, adds `0x3039`, stores it back and returns `(seed >> 16) & 0x7FFF`; `A(30h)` `srand` (`0xBFC02230`) only stores it. Every `jal 0x80056798` in the game uses it, so its value in a save state is the position in the game's random sequence. Engine `legaia_engine_system::rand::BIOS_RAND_SEED_ADDR`.

## `SCUS_942.54` image head (`0x80010000-0x80015E8F`)

The executable loads at `0x80010000`, and its first 24 KB contain no code - the first `jr ra` in the image is at `0x80016228`, inside `main()` (`FUN_80015E90`). This part holds data that the code uses: jump tables, constant matrices, PsyQ debug-name strings, and a few state words.

| Address | Type | Purpose |
|---|---|---|
| `0x80010B84` | `MATRIX` (ROM) | The **constant** base matrix the non-field view build `FUN_80026F50` uses in place of the per-mode one (`0x8007BF10`): `16384 * I`, a 4x scale. The two view builders belong to different modes. |
| `0x800111C4` | u32 | CD / XA **transport state word** - the 11 states of `FUN_8003D764`. Engine mirror `xa_transport`. |
| `0x80014FA0` | u32[132] | Battle-applier **selector jump table**. 132 slots over 15 distinct targets; 116 of them point at the shared epilogue `0x800421A8`, so almost all slots above `0x0E` are empty. The only one with code is slot `0x82` at `0x800421A0`, the Incense window top-up `FUN_80046870` (see `0x8007B600`), not a brightness ramp. |
| `0x800156EC` | text | The literal ASCII `MoveImage`, materialised by `FUN_80058490` for the PsyQ debug-name registration `FUN_80058170`. It identifies `FUN_80058490` as a `MoveImage` wrapper, not a sound-driver routine, so the table at `0x801F6418` holds VRAM **x** coordinates rather than cue ids. |

## `SCUS_942.54` code (`0x80015E90-0x8006F17F`)

Game code from `main()` up, the entry stub `FUN_80026C28` (the header's initial PC) in the middle, and the statically linked PsyQ libraries (libsnd, libspu, libcd, libgpu, libapi) towards the top; the last `jr ra` is at `0x8006F178`. Function entry points are catalogued in [`functions.md`](functions.md), not here. This section lists the instruction words that third-party cheat codes patch, which are useful starting points in Ghidra.

A GameShark code that writes `0x2400` to an instruction's **upper** halfword (`addr % 4 == 2`) turns it into `addiu $zero, $zero, imm` - the usual way to write a `nop` with this device ([`cheats.md`](cheats.md#codepatch)).

| Address | Effect | Cheat |
|---|---|---|
| `0x800422F4` | Writes `0001` over the `bne r2, r0, +2` inside the inventory-add clamp (`slti r2,r2,100` / `addiu r3,99` / `sb`); shortening the displacement makes the clamp always run, so every add stores 99. | `Bought Any Item / Find Items You Will Get 99 Quantity` |
| `0x8004309E` | `0x2400` over the inventory count-decrement instruction. | `Infinite Items All Slots` |
| `0x8004390E` | `0x2400` over a draw-call site. | `Remove Vahn's Chest` |

The fourth `CodePatch`-class code, `Maxed HP for All Characters`, writes `0x2400` to `0x8007EA96` - which is in the [static work area](#static-work-area-0x8007b800-0x800917ff), past the image's end, so whatever it patches is not `SCUS_942.54` code. The field overlay's `Walk Thru Walls` sites are listed under [the field overlay](memory-map/overlay-slot-a.md#field--dialog--world-map-prot-0897).

## `SCUS_942.54` data segment (`0x8006F180-0x8007B7FF`)

- [RAM map: the `SCUS_942.54` data segment](memory-map/scus-data.md) - the executable's tables and globals from `0x8006F180` to `0x8007B7FF`.

## Static work area (`0x8007B800-0x800917FF`)

- [RAM map: the `gp` globals](memory-map/gp-globals.md) - the static work area's `gp`-relative globals, `0x8007B800-0x8007BFFF`.
- [RAM map: actor tables, the save block and work buffers](memory-map/work-area.md) - the rest of the static work area, `0x8007C000-0x800917FF`.

## Heap (`0x80091800-0x801C5FFF`)

`main()` passes everything from `DAT_8007B414 = 0x80091800` to `InitHeap` through `FUN_8002B3D4(2, 0x80091800, 0x134800)` - `0x200000` instead on the 8 MB development console ([`boot.md`](../subsystems/boot.md)) - and the allocator `FUN_80017888` places the scene bundles, model packs, sound banks and the battle structures there. A heap address therefore depends on the allocation order. The rows below are the ones that are the same in every captured state.

| Address | Type | Purpose |
|---|---|---|
| `0x800EB654` | struct | The **battle context** `0x8007BD24` points at while a battle is loaded (`0` in the field) - a heap block, stable across the captured battles. Field map in the `0x8007BD24` row. |
| `0x800EC9E8` | u8[0x2D4] × N | Battle actor pool, party-slot stride `0x2D4` (a heap block, stable across the captured battles; HP at `+0x14C`). The actors are reached through the pointer table `0x801C9370`. Cheat: `Infinite HP/MP (Vahn/Noa/Gala)` target slots 0..2. |

## Resident buffers (`0x801C6000-0x801CE817`)

The `0x8818` bytes between the heap's end and the overlay load base are fixed buffers that no mode change overwrites: the in-RAM PROT TOC the loader resolves entries through, the XA clip table, the libcd directory cache, the SsAPI sequencer slots, the battle actor table and some battle scratch. One overlay can therefore leave data here for the next.

| Address | Type | Purpose |
|---|---|---|
| `0x801C6220` |  | Shop buy-list **staging array**, written by the SCUS row builder (`0x80030F1C..0x80030F90`) while the menu overlay runs. The builder splits the walked rows at `record_count - 3`: rows below the split are stored here with the tag `0x3000` and are appended after the rows at or above it (tagged `0xA000`, ink 5). The three rows moved to the top are the **Platinum Card** stock, read only while `FUN_80042F4C(0xFF)` finds item `0xFF` in the bag or an equipment block (capture: 13 rows with the card, 10 without, on Retock's Items Shop; [`shop.md`](../subsystems/shop.md#the-last-rows-come-first)). |
| `0x801C6460` | u16[64] | 64-entry × u16 scratchpad slot table. Written by op 0x4C nibble-C sub-A; adjusted by sub-B / sub-C. A field return (`_DAT_8007B8B8 == 2`) puts the winnings tally in entry 3. |
| `0x801C66A0` | record[64] | 64-slot ramp scheduler pool (stride 0x20). Installed by `FUN_8003C5F0`, walked by `FUN_80036D80`. |
| `0x801C6EA4` | ptr | Current world / scene struct pointer. `scene[+0x2E]` is the submode stamp and `scene[+0x40]` the **stored return state** that the op-`0x49` enter writes (`0x801F1400` / `0x801F148C`) - a write-only word: no image loads it at any width, and a live read watch across a submode enter records none ([settled](re-settled-threads/field.md)). |
| `0x801C6ED8` | [CdlLOC, u32] x 34 | CD-XA streaming-clip table: 34 slots of `[CdlLOC][u32 byte_len]` on an 8-byte stride, indexed by clip id. **Slot `i` = file `XA<i+1>.XA`**, lengths byte-exact against the disc. Filled at boot by `FUN_801CFA78` (PROT 0895 `init.pak`); read by the XA cue starter `FUN_8003D53C`. [Details ↓](memory-map/cells.md#0x801c6ed8---the-cd-xa-clip-table) |
| `0x801C70F0` | TOC | In-RAM PROT TOC - populated at boot by `FUN_8003E4E8`. Different stride from on-disc. |
| `0x801C8980` | table | **Resident `monster.snd` bank index** (PROT 0891), staged by `init.pak`'s `memcpy` of `0x400` bytes at `0x801CEF74`: `[u32 reserved][u32 count][u32 start_sector[count + 1]]`. The per-monster SE bank streamer `FUN_8003E104` checks its argument against the count at `0x801C8984` (a print only; the read goes ahead) and reads sectors `[table[i], table[i + 1])` relative to raw TOC entry `0x37D`'s start LBA, so the trailing word is the archive's own sector length rather than a bank. `see ghidra/scripts/funcs/8003e104.txt`. |
| `0x801C8FE0` |  | Enemy **Steal** result band, resident scratch below slot A. PROT 0941's `0x51` writes the stolen item id at `0x801C8FE0 + (seat - 3) * 4` and a per-seat counter at `+ (seat + 5) * 4`; the message pointer it pairs with is `0x800774AC` (`ctx[+0x18] = 0x5B`). Seat 4's cell is `0x801C8FE4`, which PROT 0964 uses for something else, so this is scratch memory that two slot-B modules use independently, not a dedicated structure. |
| `0x801C8FE4` |  | **Element-cycling counter**, resident scratch: the last accepted `rand() % 3`. PROT 0964's element-change tick (`0x801F88EC`) redraws until the roll differs from it, then writes the enemy record's `+0x1D` element and its `+0x1C` ME group from the in-image table `0x801F9B70`. It is the only routine on the disc that mutates a live enemy record's element. |
| `0x801C9060` | i16[6] | `FUN_8004998C`'s per-part unwrap journal (`next` / `cur` pairs at `+0/+2`, `+4/+6`, `+8/+A`), where the re-blend retry rewrites the next frame's triple. |
| `0x801C9370` | ptr[8] | **Battle actor pointer table**: party in slots 0..2, monsters in 3..7; every battle helper reaches an actor through `DAT_801C9370[slot]` ([`level-up.md`](../subsystems/level-up.md), [`arts-command-gauge.md`](../subsystems/arts-command-gauge.md)). The pointers name the actor pool in the heap. |
| `0x801CB408` | record[128] | Libcd directory-entry cache, up to 128 entries of stride `0x2C`, populated by `FUN_8005DEA0` (`lui at,0x801d` + `sw ...,-0x4bf8(at)`; the cap is the two `slti a3,0x80` tests at `0x8005E0E0` / `0x8005E100`). Not `0x801C4BEC`: the routine forms no address in `0x801C4***`, `0x4BEC` occurs at no word in SCUS, and the only relation the bytes carry to that figure is `0x801D0000 - 0x4BEC = 0x801CB414`, a record's `+0x0C` name field. |
| `0x801CD2B8` | u16 | SsAPI 16-bit slot-allocation bitmap. Bit `i` = sequencer slot `i` allocated. |
| `0x801CD2C0` | ptr[16] | SsAPI 16-entry per-slot pointer table. Each entry → `0xB0`-byte sequence-state struct. |

## Overlay slot A (`0x801CE818+`)

- [RAM map: overlay slot A](memory-map/overlay-slot-a.md) - what each slot-A overlay keeps at `0x801CE818+`.

## Overlay slot B (`0x801F69D8+`)

- [RAM map: overlay slot B, the stack, the scratchpad and I/O](memory-map/slot-b-stack-scratchpad.md#overlay-slot-b-0x801f69d8) - overlay slot B, free RAM and how deep the stack goes, the scratchpad, the I/O registers and struct fields.

## Free RAM and stack (`0x801FA9D8-0x801FFFFF`)

See [RAM map: overlay slot B, the stack, the scratchpad and I/O](memory-map/slot-b-stack-scratchpad.md#free-ram-and-stack-0x801fa9d8-0x801fffff).

## PSX scratchpad (`0x1F800000-0x1F8003FF`)

See [RAM map: overlay slot B, the stack, the scratchpad and I/O](memory-map/slot-b-stack-scratchpad.md#psx-scratchpad-0x1f800000-0x1f8003ff).

## Hardware I/O registers (`0x1F801000+`)

See [RAM map: overlay slot B, the stack, the scratchpad and I/O](memory-map/slot-b-stack-scratchpad.md#hardware-io-registers-0x1f801000).

## Struct fields

See [RAM map: overlay slot B, the stack, the scratchpad and I/O](memory-map/slot-b-stack-scratchpad.md#struct-fields).

## Global / cell details

- [RAM map: global and cell details](memory-map/cells.md) - one section per global whose meaning needs more than a table row.

## See also

- [`docs/reference/functions.md`](functions.md#see-also) - the functions that read and write these globals.
- [`docs/subsystems/boot.md`](../subsystems/boot.md#see-also) - how the PROT TOC and key globals get installed at `0x801C70F0`.
- [`docs/tooling/ghidra.md`](../tooling/ghidra.md#see-also) - the search for LUI+ADDIU writers that identifies these addresses.
- [`docs/tooling/static-overlay-pipeline.md`](../tooling/static-overlay-pipeline.md#see-also) - how each overlay's load base is recovered from the disc.
