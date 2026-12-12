# Do not re-walk: Title / boot / overlays

One area of the [falsified RE readings](../re-do-not-re-walk.md) register: what each reading claimed, why it looked right, and what is true instead.

Boot order, the title screen and overlay identity.

## Detailed write-ups

Readings whose story needs more than a table cell. Every other reading is a row under [Threads](#threads).

- [The title sub-mode word lives at `0x801DD920`, and `0x02` is a screen a player can see](#the-title-sub-mode-word-lives-at-0x801dd920-and-0x02-is-a-screen-a-player-can-see)
- [The attract sequence can be armed from any title sub-mode](#the-attract-sequence-can-be-armed-from-any-title-sub-mode)
- [There is exactly one master-mode-`2` writer, at `0x801DFC00`](#there-is-exactly-one-master-mode-2-writer-at-0x801dfc00)
- [The title slider `state[-0xEB4]` is clamped to `[0, 0x2C]`](#the-title-slider-state-0xeb4-is-clamped-to-0-0x2c)
- [The title screen is loaded before the mode table is consulted](#the-title-screen-is-loaded-before-the-mode-table-is-consulted)
- [`FUN_801DD35C` lives in an unindexed PROT.DAT gap between entries 899 and 900](#fun_801dd35c-lives-in-an-unindexed-protdat-gap-between-entries-899-and-900)
- [`FUN_8003EAE4`'s flags are consumed by an untraced CD driver](#fun_8003eae4s-flags-are-consumed-by-an-untraced-cd-driver)
- [`0x801CE9C0` is an entry point in no image, so mode 16 is a stripped dev path](#0x801ce9c0-is-an-entry-point-in-no-image-so-mode-16-is-a-stripped-dev-path)
- [`FUN_801CE9C0` draws the publisher logos](#fun_801ce9c0-draws-the-publisher-logos)
- [SCEA unfolds as a 2x2 grid of 32-row strips](#scea-unfolds-as-a-2x2-grid-of-32-row-strips)
- [`0x801D06E0` is a SHARED_TAIL with no `jr ra`](#0x801d06e0-is-a-shared_tail-with-no-jr-ra)

## Threads

| Thread | Verdict | Why |
|---|---|---|
| The title-screen overlay capture interleaves PROT 0899 options data, PROT 0897 menu helpers and a separate title overlay over `0x0E818..0x25000` | falsified (one image: PROT 0899 at `0x801CE818`) | Plausible: the capture is genuinely mixed content, and 0897 and 0899 share slot A's base, so short fingerprints and address ranges placed overlapping regions. Comparing every 256-byte block of `overlay_title.bin` with the PROT entries: `0x0E818..0x33818` equals PROT 0899 over its whole `0x25000` bytes except 33 runtime-written data bytes, no block matches 0897, and the other two sources are the tail of PROT 1053's stream at `0x00000..0x00D88` and PROT 0891's head at `0x08980..0x09180` ([`overlay-capture.md`](../../tooling/overlay-capture.md#caveat-overlay-buffer-captures-are-mixed-content)). |
| `FUN_801D362C` is a cutscene dialogue routine | falsified (the move VM's `0x2F` extension dispatcher) | Plausible: it sits among routines a cutscene exercises. Its only reference is the move VM's op-`0x2F` arm; sub-op `0x2F` (`0x801D45D4`) stores the frame-step floor, which is how `opdeene`'s prescript installs its cadence of 3 ([`actor-vm.md`](../../subsystems/actor-vm.md)). |
| The narration crawl's geometry is a per-scene table, with 18 px line spacing in `opdeene` | falsified (a config block seeded by the script; pitch fixed at 16) | Plausible: a pixel capture fits each scene's window and speed, and `opdeene`'s lines measure about 18 px apart. The roller reads `*0x801C6EA4` `+0x4C..+0x52`, which `FUN_8003A024` resets and a `CC F8 E8` op seeds before each block; the pitch is `addiu s3,s3,0x10`, and no retail store produces 18. |
| The title menu's third row opens Options | falsified (the title menu has two rows) | Plausible: the port's `TitleOutcome` enum carries an `Options` arm. The tick wraps the cursor with `andi v1,v1,0x1` at `0x801DDC00` and the confirm branches on row 0 against everything else; retail reaches Options from the pause menu. |
| The native window draws the boot Options screen twice, and its tests read the unframed copy | falsified (it drew once, unframed; no test read it) | Plausible: two copies of one screen is a common host-drift shape. The defect is a single unframed draw: a bare session painted at a fixed pen that never reaches the framed screen. |
| Mode 18 has no hand-off store, so the front-end chain skips it | falsified (`0x801CE8DC` in PROT 0902) | Plausible: a three-form scan for stores to the mode word finds one for every other INIT handler and none for this one. The store is `li v0,0x13` at `0x801CE8D4` and the store at `0x801CE8DC`, inside `0x801CE844`; the scan's corpus has to reach PROT 0902 to see it. |
| The retail title screen runs under game mode `0x10`, which leads load / new-game -> field | falsified (the title's own mode is the **card** mode `0x17`) | Plausible: `0x10` is a real mode on the path from boot to the title, so a trace that samples the mode word early sees it. `0x10` is one frame of logo INIT. The chain is six stores, each written by the handler that hands off rather than by any table's `next` field: `0x8001D5B8` -> `0x10`, `0x801CEC94` -> `0x11`, `0x801CF4D4` -> `0x16`, `0x80025974` -> `0x17`, `0x801DFC00` -> `0x02`, `0x80025E50` -> `0x03`. |
| The Muscle Dome is not an OTHER-game mode | falsified for the **hub**, true for a round | Plausible: a dome fight is an ordinary battle under the battle mode. The dome *hub* - the contest screen between fights - is PROT 0977, sub-id 5, game mode 24, the OTHER-game mode. |
| A mode-change edge clears three `gp` words | falsified (four) | Plausible: three of the four sit adjacent at `gp+0x538` and `gp+0x55C` and read as one cleared block. The edge at `0x800161F4` also clears `0x8007B938`; `gp+0x564` and `gp+0x494` are mode **copies** and are not cleared. |
| The system-UI TIMs sit in an unindexed gap ahead of `init_data`, loaded by a SCUS boot routine through `FUN_8005D9A0`, and both halves stay resident | falsified (they are raw TOC entry 0, `init_data` itself; `init.pak`'s `FUN_801CECD0` loads it; raw entry 1 is the GAME OVER overlay's) | Plausible: the extraction index starts at raw entry 2, which the +2 label shift files as `0000_init_data`, so the region looks unnamed. Raw entries 0 and 1 are CDNAME's `init_data 0` / `gameover_data 1`. Arm 2 of PROT 0895's `FUN_801CECD0` reads raw 0 (`0x801CEDA8` / `0x801CEEF8`); PROT 0902 reads raw 1 (`0x801CE94C`), and 98 retail field / battle / menu states hold none of raw 1's CLUT ([`boot.md`](../../subsystems/boot.md#the-loader-fun_801cecd0)). |
| `init.pak`'s `title.pak` string is only a debug-print referent | falsified (a dev-branch load operand; its retail twin is extraction entry 0) | Plausible: `SCUS_942.54` never names `title.pak`, and the title art the overlay draws is fingerprinted to PROT 0890 / 0899. The string is `FUN_8003E6BC`'s operand at `0x801CEED8` in arm 6 of `FUN_801CECD0`, on the dev side of the gate whose retail side calls `FUN_8003EB98(2, ..)`; raw 2 is extraction 0. |
| Title sub-mode `0x10` selects between a prompt and a menu | falsified (it is one state) | Plausible: the screen visibly changes between a "press start" prompt and a two-row menu. Retail's `0x10` is a single state that polls the card, polls Start and runs the cursor; the prompt-vs-menu split is a port-side phase and is not retail's. |

### The title sub-mode word lives at `0x801DD920`, and `0x02` is a screen a player can see

*Falsified by disassembly, with a cold-boot capture agreeing.*

**Tempting reading.** `FUN_801DD35C`'s init writes sub-mode `0x02`, so `0x02`
is the cold-boot screen, and the word it writes is at `0x801DD920`, the address
the dump prints on that line. `0x02` really is a complete two-row menu (rows at
y 107 and 120, confirm mask `0x44`, advancing to `0x14`).

**Why it is wrong.** `0x801DD920` is the **instruction** address of the
`sw v0,0x204(a2)` that performs the store, with `a2 = 0x801F0000` from a `lui`
four instructions earlier. And the `0x02` store is overwritten with `0x11`
whenever the entry word `_DAT_8007BB00` is non-zero, which the boot `init.pak`
raises unconditionally at `0x801CEB84`.

**What is true.** The sub-mode word is `0x801F0204`, and a per-vsync cold-boot
poll never observes `0x02`. See
[`re-settled-threads.md`](../re-settled-threads/title-boot-overlays.md#a-cold-boot-always-shows-title-sub-mode-0x10).

### The attract sequence can be armed from any title sub-mode

*Falsified by disassembly.*

**Tempting reading.** The attract countdown at `0x801EF16C` is a state-struct
field, and several arms of the tick touch state-struct words, so any idle
sub-mode lets a global timer fire.

**Why it is wrong.** The countdown is decremented, and its underflow writes
`_DAT_8007B83C = 0x1A`, only inside the extent `0x801DDB0C..0x801DDD94`; every
other arm reaches the shared epilogue without touching it.

**What is true.** That extent is sub-mode `0x10` `AttractIdle` and nothing
else. The preceding sub-mode `0x11` spends a *different* accumulator
(`_DAT_8007BAB4`) and hands to `0x10`, which makes the two look like one timer
in a capture.

### There is exactly one master-mode-`2` writer, at `0x801DFC00`

*Falsified by disassembly.*

**Tempting reading.** `0x801DFC00` is in `LaunchGame` (`0x06`), the NEW GAME
exit, and a single "leave the title into the field" writer is the shape the
mode graph suggests.

**Why it is wrong.** `LaunchFade` (`0x16`) writes the same master mode at
`0x801DFAFC` on the **load** route (`state[-0xEA8] == 1`).

**What is true.** There are two writers, one per route, and both arms clear
`_DAT_8007BB00` as they go. The second is the CONTINUE path - the one a
save-file boot takes.

### The title slider `state[-0xEB4]` is clamped to `[0, 0x2C]`

*Falsified by disassembly.*

**Tempting reading.** `0x2C` appears as a bound in both of the slider's arms,
and a value bounded above by `0x2C` with a natural floor of `0` reads as a
range.

**Why it is wrong.** The decreasing arm subtracts `frame_scalar << 3`, then
`slti v0,v0,0x2c` / `beqz`: a result **below** `0x2C` is forced back **up** to
`0x2C` (`0x801DFC78..0x801DFC98`). The increasing arm adds the same step and
forces anything at or above `0x2D` back **down** to `0x2C`
(`0x801DFCA4..0x801DFCC4`). There is no `0` floor, and the seeds the graph
writes are `0x100` (`0x801DD88C`, `0x801DE094`) and `-0x16` (`0x801DECB8`) -
both outside the supposed range.

**What is true.** Both arms converge on the single value `0x2C` from their own
side: the cell is a settling animation parameter, not a bounded slider
position.

### The title screen is loaded before the mode table is consulted

*Falsified by disc bytes and `main()`'s disassembly.*

**Tempting reading.** None of the 28 mode-table rows carries a name resembling
"title", so the screen runs ahead of the dispatcher from its own
pre-mode-dispatch boot load.

**Why it is wrong.** The one pre-loop overlay load in `main()` is
`0x8001612C jal 0x8003ebe4` with `a0 = 0`, which is extraction 0895
(`init.pak`, the publisher logos) reached by mode 16 `READ`.

**What is true.** The title overlay PROT 0899 is loaded by mode 22 `CARD`
(`0x800258B4`, `a0 = 4`) and its tick runs as a spawned actor under mode 23.
See
[`re-settled-threads.md`](../re-settled-threads/title-boot-overlays.md#title-screen-mode-table-prot).

### `FUN_801DD35C` lives in an unindexed PROT.DAT gap between entries 899 and 900

*Falsified by TOC arithmetic and a byte search.*

**Tempting reading.** The tick's bytes sit past where entry 899 seems to end
and before 900 begins, so they occupy a gap the TOC does not index.

**Why it is wrong.** An entry's size is the sector span to the next, so the TOC
partitions `PROT.DAT` without gaps (899 ends at sector 47301, where 900
begins). The coordinate comes from the superseded entry-size expression.

**What is true.** The tick's 48-byte prologue occurs exactly once on the disc,
inside entry **0899** at file `+0xEB44`.

### `FUN_8003EAE4`'s flags are consumed by an untraced CD driver

*Falsified by disassembly.*

**Tempting reading.** The routine stores three flag cells and nothing visible
reads them, so a CD driver outside the dumped corpus must.

**Why it is wrong.** `gp+0x910` and `gp+0x890` have no reader anywhere in SCUS
or the 1233 PROT entries - every access is a store.

**What is true.** The CD-callback sequencer is `FUN_8003D764`, and it reads
none of the three cells; it dispatches on `gp+0x928`, which only
`FUN_8003D53C` writes and which `FUN_8003EAE4` merely reads as a no-op entry
gate. See
[`re-settled-threads.md`](../re-settled-threads/battle/timing.md#fun_8003eae4-is-a-seek-plus-bookkeeping---and-the-driver-is-not-untraced).

### `0x801CE9C0` is an entry point in no image, so mode 16 is a stripped dev path

*Falsified by disassembly.*

**Tempting reading.** SCUS `FUN_8002612C` (mode 16) jumps to `0x801CE9C0`,
which sits mid-way through the debug-menu overlay's `FUN_801CE97C`, so the mode
is a retail-stripped path jumping into slot A blind.

**Why it is wrong.** It is VA aliasing at the shared slot-A base: the debug
menu is only one tenant of that address.

**What is true.** `0x801CE9C0` is a clean function entry in PROT **0895**
(`init.pak`, file `+0x1A8`), the publisher-logo pass that mode 16 exists to
run. See [`boot.md`](../../subsystems/boot.md).

### `FUN_801CE9C0` draws the publisher logos

*Falsified by disassembly.*

**Tempting reading.** The routine handles all four logo TIMs, so it is the
logo draw.

**Why it is wrong.** Its four `FUN_800198E0` calls are `LoadImage` wrappers
over rects it forms from each TIM's header, and the routine contains no
primitive emit.

**What is true.** It uploads them. The quads come from the sprite-descriptor
table at `0x801F369C`, emitted by `FUN_801CFBB8`
([settled](../re-settled-threads/title-boot-overlays.md#the-publisher-logo-quads)).

### SCEA unfolds as a 2x2 grid of 32-row strips

*Falsified by disassembly.*

**Tempting reading.** A `(2, 2)` strip grid fits the visible content, and it
is pixel-equivalent on screen.

**Why it is wrong.** The fit is to the pixels, not to the descriptors retail
emits.

**What is true.** Retail's descriptors 2 and 3 are two 64-row halves of the
256x128 TIM, and PROKION's halves are 127 rows, not 128.

### `0x801D06E0` is a SHARED_TAIL with no `jr ra`

*Falsified by disassembly.*

**Tempting reading.** The worklist row classifies it as a tail exiting
`j 0x801dee50`, which is what the address holds in another slot-A tenant.

**Why it is wrong.** Same cause as the `0x801CE9C0` entry above: the address
is read in the wrong image at the shared base.

**What is true.** In PROT 0895 at the same base it is a 22-instruction leaf
with its own `addiu sp,sp,-0x18` frame, four `TestEvent` calls and its own
`jr ra` at `0x801D0730`.
