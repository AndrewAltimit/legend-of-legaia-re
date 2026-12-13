# RAM map: overlay slot B, the stack, the scratchpad and I/O

Part of [the RAM map](../memory-map.md): overlay slot B, free RAM and how deep the stack goes, the scratchpad, the I/O registers and struct fields.

## Overlay slot B (`0x801F69D8+`)

Slot B holds one small module at a time above slot A: PROT 0900 (screen-effect widgets and the top-view grid), PROT 0901 (world-map render), PROT 0967..0969 (battle tutorial and the two boss-stage modules), PROT 0978 (the staged background loader) and the 64 summon / cast images PROT 0903..0966, the largest of them `0x4000` bytes. The pager is `FUN_8003EC70`.

Because the band starts inside PROT 0898's extent, a module paged during battle keeps the battle image's last `0x640` bytes out of its own first ones, and a module loaded in the field (0901) has its head overwritten when the battle overlay comes in. A module-local address means something only for the module named in its row ([`cast-module.md`](../../subsystems/cast-module.md), [`slot-b-module-layout.md`](../../formats/slot-b-module-layout.md)).

| Address | Type | Purpose |
|---|---|---|
| `0x801F69D8` | u32 + code | **Slot-B link base.** The first word of whichever slot-B image is resident: PROT 0900's jump-table head, PROT 0901's `FUN_801F69D8` (world-map render), and - while a capture-class cast runs - the paged per-spell module, whose word-0 entry VA this word then holds (`0x001000E2` when empty). See [cast-module.md](../../subsystems/cast-module.md) and [overlay-va-aliases.md](../overlay-va-aliases.md). |
| `0x801F6AA8` / `0x801F6AD8` | jump tables | The staged background loader's **two** dispatchers, inside PROT 0978 at the slot-B base. `FUN_801F6B24` picks between them with `beqz _DAT_8007BAC0` at `0x801F6BA8`: zero takes the 19-arm field-restore table at `0x801F6AD8` (`sltiu 0x13`), non-zero the 12-arm `int.tim` panel-still table at `0x801F6AA8` (`sltiu 0xC`). Both run from phase 2, because SCUS's `FUN_80025358` owns states 0 and 1. |
| `0x801F73F8` | u32 | PROT 0968 stage-module-local dt countdown (module base `0x801F69D8` + `0xA20`); its expiry hands `ctx[+0x06]` back to `0x0B` at `0x801F713C`. |
| `0x801F7A9C..0x801F8F28` | code | PROT 0900's **screen-effect widget family**: the sprite widget `FUN_801F7A9C` and its spawner `FUN_801F8004`, the iris mask `FUN_801F811C` and its control API `FUN_801F8D4C`, the letterbox `FUN_801F8A34` / `FUN_801F8F28`; spawn descriptors at `0x801F8FE4` / `0x801F8FFC`. Field-VM op `0x43` subs `0x10` / `0x11` call into them ([`move-vm.md`](../../subsystems/move-vm.md#screen-effect-widget-family-prot-0900)). |
| `0x801F8534` / `0x801F853C` |  | Slot-B module PROT 0907 (`summon_nighto`): its two roll sites. `0x801F8534` is `rand() % 8` - zero kills the victim, anything else confuses it - and `0x801F853C` is the resist roll `rand() % (0x13 - level) >= 9`. The resist is **forced** rather than rolled when the fight is scripted and the victim's monster record carries `+0x20`, and forced again on `rand() % 3 == 0` for character index 3. Only the kill roll forks the module's phase. |
| `0x801F864C` / `0x801F83EC` / `0x801F7A04` |  | Slot-B band: three more of the per-module arm countdowns. One VA per image, not one cell: `0x801F864C` is PROT 0940's (and, at the same address in a different image, PROT 0913's move-VM stager), `0x801F83EC` is PROT 0941's and `0x801F7A04` is PROT 0943's. Each is drained by its own arm's multiplier of the scratchpad frame byte, the same shape as PROT 0955's `0x801F9D28` below. |
| `0x801F8BA8` / `0x801F9200` |  | Slot-B modules PROT 0908 / 0904: the victim latch each writes. A module-local word holding the seat the arm resolved, so later arms of the same cast act on it without re-resolving. Both sit inside their own image's content. |
| `0x801F8EE0..0x801F8EF4` |  | Slot-B PROT 0901 (world map): a **save / restore** of the scratchpad walk box and view-window bytes. It saves `0x1F800384` / `0x1F800385` and `0x1F8003E8..EB` at `0x801F6AA0` and restores them at `0x801F7344` (two references each); the world map reads the same box the field publishes, so the dev menu's CAMERA readout lacks only its row, not a box. |
| `0x801F9D28` / `0x801F9D2C` |  | Slot-B module PROT 0955 (`cast_white_shield`): the two words its tick bodies share. Module-resident (`base + 0x3350` / `+0x3354` of a `0x3800`-byte image), read and written by 48 sites inside 0955 alone. `0x801F9D28` is the per-arm **frame countdown**, drawn down by the `scratch[0x37D] * scratch[0x393]` product; `0x801F9D2C` is the accessory **slot index** the Void Accessories arm rolls. The countdown's frame values are measured for the player-Seru half of the band; for the fourteen trampoline-reached capture-class arms they are unmeasured ([`cast-module.md`](../../subsystems/cast-module/timing.md#frame-gating-measured)). |

## Free RAM and stack (`0x801FA9D8-0x801FFFFF`)

Above the largest slot-B image nothing is loaded. The largest slot-B modules (0923, 0934, 0957, 0966) are exactly `0x4000` bytes and end at `0x801FA9D8`. PROT 0900 and 0901, the field-time modules, end lower, at `0x801F91D8`. No instruction in `SCUS_942.54` or any PROT entry forms an address from `0x801FA9D8` up; the stack top comes from a data word (below).

The BIOS enters the executable with `sp = 0x801FFFF0` (the EXE header's `s_addr`), but the startup code replaces it: `0x80026C6C` loads the `__ramsize` word at `0x80026CD8` (`0x00200000`) and `0x80026C74` ORs in `0x80000000`, so the stack grows down from `0x80200000`. The same code passes `0x80200000 - 0x8000` (the stack-size word at `0x8007A8C8`) as the top of the BIOS malloc arena, which therefore stops at `0x801F8000`.

Nothing asynchronous runs on this stack. The PsyQ interrupt callbacks run on their own stack: `ResetCallback` (`FUN_8005FF20`) stores `0x8007A7F0` in the `sp` slot (`0x80079814`) of the `jmp_buf` it hands `HookEntryInt`, so the exception exit `longjmp`s into the dispatcher `FUN_8005FFFC` on that private stack ([`0x800797D8` - the callback stack](cells.md#0x800797d8---the-callback-stack)).
Four routines move their own calls off it onto the scratchpad: each stores `sp` in a slot word and continues at `slot - 4`. They are the render-pass wrapper `FUN_8001D140` (slot `0x1F8002BC`), the `"ME"` archive reader `FUN_8002B28C` (`0x1F8002DC`), and switches inside `FUN_80021DF4` and `FUN_80026CEC` (`0x1F8002A4`), so the actor render dispatcher `FUN_8001ADA4` and everything under it never touches the main stack.

### How deep it goes

Measured by canary fill (probe [`autorun_stack_highwater.lua`](../../../scripts/pcsx-redux/autorun_stack_highwater.lua)): each run fills `0x801FA9D8` up to 64 bytes below the live `sp` with `0xDEADBEEF`, plays a path on the retail disc, and takes the lowest overwritten word as the high-water mark. Write breakpoints just above that mark then name the routine that reaches it. Measured from `0x80200000`:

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

The minigame rows start at the first vsync after the field VM's warp (game mode `0x18`) of a retail walk to the venue ([capture coverage](../../tooling/capture-coverage.md#filling-the-worklist)) and run 3600 vsyncs of seeded pad noise; each figure is the mark before the noise left the venue. The slot machine and Baka Fighter reach theirs while the minigame loads (mode `0x18`), fishing once play starts, the dome in a leg's battle; the dance's VAB open is the deepest use after boot and the FMV decoder.

The boot figure is the `0x801FE420` that every save state carries as its lowest non-zero word, and the run that reaches it is the only one that does: `FUN_8001D424` is called from `0x80016024`, ahead of `main()`'s loop (`0x80016170..0x8001620C`), so it runs once per power-on. After boot the deepest use is the FMV decoder's, `0x801FF138`.

So the band's tenants are clear of the stack. The patcher's Super Arts Pack block (`0x801FD000..0x801FDEB4`) is first written at a battle load, after boot, and sits 4740 bytes below the deepest later use; even the boot path stops 1388 bytes above it. The Conkram freeze fix keeps its stand-in render node at `0x801FAA00..0x801FAA9C` ([`randomizer-internals.md`](../../tooling/randomizer-internals.md#conkram-freeze-fix)); it stays zero until a render-node allocation fails.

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
| `0x1F80035C` | i16[16] | **Scene floor-elevation ladder** (`= 0x1F800314 + 0x48`) - the sixteen heights a collision byte's low nibble indexes. Not an "inverted-Y mirror table", and not at `0x1F800314` - [details ↓](cells.md#0x1f80035c---the-floor-elevation-ladder). |
| `0x1F80037C` | u8 | Current walk-region kind (SCUS `FUN_800180EC`); `0` disables the camera scroll clamp. |
| `0x1F80037D` | u8 | **Game-speed rate scalar** (`0x1F800314 + 0x69`) - not a second per-frame byte. Reloaded from `DAT_8007B7BE` beside `0x1F800391` / `0x1F800393` by the mode-INIT core state reset (`sb a2,0x69(v1)` at `0x80025D70`, in the `bne` delay slot), and written to the literal `8` at `0x80055FBC`. Every consumer that wants elapsed time takes the **product** `*(0x1F800393) * *(0x1F80037D)` - frames x rate - which is why the cast band's per-arm drain is that product, twice the frame byte, or once it ([`cast-module.md`](../../subsystems/cast-module/timing.md#frame-gating-measured), [`move-vm.md`](../../subsystems/move-vm.md)). |
| `0x1F80037E` | u16 | Scratchpad **near cutoff** (`0x1F800314 + 0x6A`), `0x10` from the scene init (`FUN_8001D424`). Every TMD prim handler behind `FUN_80043390` drops a primitive whose `OTZ` is below it ([renderer](../../subsystems/renderer/culling.md#the-per-primitive-near-reject)); the segment emitter `FUN_801D5C2C` rejects a segment whose two transformed Z both fall inside it. |
| `0x1F800384..87` | 4 × u8 | Current walk-region AABB in tiles, store order `rec[0], [3], [2], [1]`; default `0, 0, 0x7F, 0x7F`. |
| `0x1F800388..0x1F80038E` | 4 x u16 | Draw-context **2-D clip rect** (`0x1F800314 + 0x74..0x7A`) used by `FUN_801D56E4`: x-min, y-min, x-max, y-max. The PROT 0900 mask widget reads the same `0x1F800388` / `0x1F80038E` as its screen x-origin and height. |
| `0x1F800393` | u8 | **Per-frame tick byte** - how many display frames the last loop iteration took; the previous frame's value is kept at `0x1F800392`. Written by the frame pacer inside `FUN_80016B6C`. [Details ↓](cells.md#0x1f800393---the-per-frame-tick-byte) |
| `0x1F800394` | u32 | **Field-VM transient flag word** - 32 bits, **not** persisted, distinct from the saved story-flag bitmap. `GFLAG_SET` / `GFLAG_CLR` / `GFLAG_TST` (ops `0x2E` / `0x2F` / `0x30`) address bit `1 << (idx & 0x1f)`; the lower 16 bits are re-seeded on every mode switch. [Named bits ↓](cells.md#0x1f800394---the-transient-flag-word) |
| `0x1F800394` bit 0 | flag | **Kingdom-overworld flag.** Set on every non-battle kingdom-overworld state (`map01` / `map02` / `map03`, field-run and pause menu) across the mednafen save-state library and clear on every other state, battles fought on an overworld included (capture). The ambient-particle spawner `FUN_801D629C` (PROT 0897) reads it twice (`lw v0,0x80(s4)` with `s4 = 0x1F800314`): at `0x801D6448` it adds a camera-space depth test before the slot pop, and at `0x801D651C` a further `-0x28` height lift; the emitter `FUN_801D6058` switches to its dense profile on it ([`field-ambient-fx.md`](../../subsystems/field-ambient-fx.md#the-pool-on-the-kingdom-overworld)). |
| `0x1F800394` bit 23 | flag | Forks op `0x34` sub-0 (`lui v1, 0x80` at `0x801DFD1C` / `0x801DFEB0` in PROT 0897): set -> `FUN_80024E80`, clear -> `FUN_801DE2B0`. No store the disc executes sets it, so retail always takes the clear arm ([settled](../re-settled-threads/field.md)). |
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

Neither `+0x74` nor `+0x78` is a position channel, so op `0x0C` is not a glide ([falsified](../re-do-not-re-walk.md#field--locomotion)). The ribbon literals in `FUN_8005112C` are a *different* word, reached through `FUN_80048310` -> `FUN_800485BC` at byte 2.
