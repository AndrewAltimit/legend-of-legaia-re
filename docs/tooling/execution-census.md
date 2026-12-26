# Execution census

The execution census lists which of the original game's routines run in play, how often, and from how many save states. It compares that with what the project has cited, ported and tested.

The [port catalog](port-catalog.md) is a census of addresses someone has cited: dumped, documented, ported, live, compared. [`differential-coverage.py`](retail-kernel-differential.md) says which ported routines a differential runs. Neither says what retail executes. A routine nobody has cited is absent from every list, and a routine that runs every frame ranks with one that runs once at boot. The execution census runs retail from the save-state corpus and records every routine entry with a hit count, so that work can start with the routines that play uses most.

## Contents

- [Purpose](#purpose)
- [Method](#method)
- [Why the interpreter](#why-the-interpreter)
- [The CD-ROM stand-in](#the-cd-rom-stand-in)
- [The memory-card stand-in](#the-memory-card-stand-in)
- [The corpus](#the-corpus)
- [The three lists](#the-three-lists)
- [Dispatch arms and pointer callers](#dispatch-arms-and-pointer-callers)
- [Running it](#running-it)
- [Limits](#limits)

<a id="the-question"></a>

## Purpose

For each routine that retail enters during play, the census records:

| Column | Meaning |
|---|---|
| `hits` | Calls over the whole corpus |
| `states` | Distinct save states whose run reached it |
| `where` | The code image that contains it: `scus`, an overlay `label:prot`, `kernel`, `bios` |
| `play_only` | Branch directions play takes there that no differential takes |

Ranking by `hits` finds the routines that run every frame; ranking by `states` finds the ones that every scene runs, which a test from a single state is least likely to cover well.

## Method

`retail-exec census` ([`crates/retail-exec/src/census.rs`](../../crates/retail-exec/src/census.rs)) loads a PCSX-Redux state into the R3000 interpreter and resumes it at the saved `pc`, as the [frame runner](retail-frame-cost.md#the-frame-runner) does, with vblank interrupts enabled: the master loop, every mode's per-frame handler, the kernel's syscalls and dispatch, and libetc's vblank callbacks all run as retail runs them.

- **Routine entries are executed `jal` / `jalr` targets.** The function list in the Ghidra dumps is never complete, so the census does not use it. Every address that is called counts as an entry, whether or not it has been cited.
- **An entry is keyed by its address and its image hash**: FNV-1a over the 32 bytes at the entry, the key [`branch_cov`](retail-kernel-differential.md#branch-coverage) names routine images by. Different routines at one address in two overlays are counted separately, and a census row can be matched with the differential's branch record by the same key. `execution-census.py` names the image by hashing the extracted overlays (`extracted/overlays/`, bases from `crates/asset/data/static-overlays.toml`) and `SCUS_942.54` at that address; `scus?` / `overlay?` mean no extracted image matches.
- **Frames are cut at the master loop's per-frame call** `FUN_8003D254`, which runs before every dispatch through the mode table ([boot](../subsystems/boot.md)), so frames are divided in the same way in the field, battle, world map, menu and minigame modes. A run ends after the requested number of vsyncs.
- **The pad is scripted.** The serial port is not emulated, so the census writes the receive buffer `0x800840F8` before each read by the pad packer `FUN_8001822C`. Each phase has a script (`PadScript`): the first 60 vsyncs hold nothing, then the field walks a square with a Cross tap every 30 vsyncs, a battle taps Cross with a direction between, a menu cycles Down, Cross, Right and Circle, anything else taps Cross every 20.
- **The CD-ROM answers from the disc.** With `LEGAIA_DISC_BIN` set (or `--disc`), a [drive stand-in](#the-cd-rom-stand-in) behind the controller's registers reads the image, so a scene load, a module stream or an XA start completes and the run continues.
- **A frame that does not end is a stall.** A frame that waits on something nothing answers spins; past its budget (about twelve hundred vsyncs of instructions with a drive, enough for a whole scene load, a hundred without) the run ends as `stalled@<pc>`, and each routine that the frame reached is counted once instead of once per loop. `PSX_RETAIL_EXEC_CENSUS_TAIL` prints a stalled frame's last calls and the return addresses on its stack.
- **Branch directions are recorded too.** Built with `branch-cov`, the interpreter follows the control flow of each routine it enters and records which way each conditional branch went. It writes the same table format as `branch-coverage.py --record`, under the state's label. `execution-census.py` sets that against the differential's table, scope rows and divide guards out.

## Why the interpreter

Three mechanisms could take the census:

| Mechanism | Entries | Cost | Repeatable |
|---|---|---|---|
| PCSX-Redux Lua, an exec breakpoint per known function start | Only the functions already known | A Lua callback per call; thousands of breakpoints | No: the SPU thread moves the frame step ([headless runs](pcsx-redux-automation/setup.md#a-recording-is-not-byte-repeatable-at-any-speed)) |
| PCSX-Redux PC sampling on the vsync callback | One PC a vsync | Cheap, but misses short routines | No |
| The `retail-exec` interpreter resumed from the state | Every `jal` / `jalr` target, exactly counted | A few seconds a state for a few hundred vsyncs | Yes: same state, same table |

Only the interpreter sees every call, counts it exactly and gives the same result twice. It also records branch directions in the format that the differential uses. The disadvantage is that it has no real devices outside the CPU. The census has substitutes for the CD-ROM, the SPU's handshake and the pad, and does not count the GPU's time (see [limits](#limits)).

## The CD-ROM stand-in

All of the game's reads go through three libcd routines: the command writer `FUN_8005CF80`, the interrupt-cause reader `FUN_8005C4AC` and the sector fetch `FUN_8005D9A0` ([CD-read API stack](../subsystems/boot.md#cd-read-api-stack)). Legaia's own chunk reader, the overlay loaders, the XA clip player and the head-position polls all sit above them. The stand-in therefore replaces the hardware below them and not any one loader: `cdrom::Drive` ([`crates/retail-exec/src/cdrom.rs`](../../crates/retail-exec/src/cdrom.rs)) models the controller's four registers at `0x1F80_1800`, its interrupt (`I_STAT` bit 2) and DMA channel 3.

- **Commands answer as the drive does.** A command at index 0 of `0x1F80_1801` answers `INT3` with the status byte; the ones that finish later (`Pause`, `Init`, the seeks, `GetID`, `MotorOn`, `Stop`) answer `INT2` after a delay. Responses queue, and the next is presented a few thousand cycles after the previous one is acknowledged, so that the interrupt handler that acknowledged it has returned before the next interrupt.
- **Reads run at the mode's speed.** `ReadN` / `ReadS` read from the `Setloc` target at 75 or 150 sectors a second, with one `INT1` per sector. A request write with bit 7 loads the sector into the data FIFO (2048 bytes, or 2340 with mode bit `0x20`); a second request with bit 7 set does not reload it, which matters because the game's data-ready callback `FUN_8003EF14` takes a sector's 12-byte header and its 2048-byte body in two DMA reads, each behind its own request. With the XA-ADPCM mode bit, an audio sector goes to the SPU without an interrupt, so an XA stream moves the head but delivers no data.
- **The head is where the state left it.** The drive starts from the save state's `CDRom` message: mode, filter, status, the pending interrupt and its unread result bytes, and the head from the transfer buffer's header (the next sector is the one after it, which the message's binary `SetSectorPlay` agrees with). A command response scheduled at the save (`PSXINT_CDR` in the registers message's `interrupt` mask) is delivered as the run starts.
- **`GetlocL` / `GetlocP` answer from the last sector the head read**, an XA audio sector included, so a clip player that waits for the head to pass its end sector continues at the right time.

The same runs needed four smaller stand-ins (`Memory::stand_ins`, census only). libspu's transfer handshake reads `SPUCNT`'s mode bits back through `SPUSTAT` and then waits on the event the SPU DMA's completion interrupt delivers, so the SPU's registers hold what is written and channel 4 raises the DMA interrupt through a modelled `DICR`. An interlaced `VSync` (the publisher logos) waits for `GPUSTAT` bit 31 to flip, so the stand-in flips it each vblank. A transfer the state saved mid-flight has its busy bit cleared, because every transfer here completes at once. RAM repeats through the 8 MiB window the memory controller maps, as on the console, so a read just past its end does not stop the run.

What the drive leaves out: seek time by distance, CD-DA play, a sector lost when the host is slow to acknowledge (it waits instead), and the audio. It is a stand-in that lets loads finish, not a timing model; the runs table counts the sectors each run read.

## The memory-card stand-in

Nothing answers the serial port a card sits on, so the BIOS's `_card_info` (`A0:AB`) delivers `SwCARD` / `EvSpTIMOUT` on every probe and the title's Continue and the pause menu's Save / Load poll their card check for ever. `memcard::CardStandIn` ([`crates/retail-exec/src/memcard.rs`](../../crates/retail-exec/src/memcard.rs)) answers a level above the port, through a conditional hook on the `A0` / `B0` vectors (`Cpu::intercept`): every other BIOS call runs as it is.

| Call | Answer |
|---|---|
| `A0:AB` `_card_info`, `A0:AC` `_card_load` | `SwCARD` `EvSpIOE` with a card in the port, `EvSpTIMOUT` without |
| `B0:32..36` `open` / `lseek` / `read` / `write` / `close` on `buPS:` | the file's block chain on the image; an async open (`0x8000`) delivers `SwCARD` `EvSpIOE` per transfer |
| `B0:41` `format`, `B0:45` `delete` | on the image; `format` delivers `HwCARD` `EvSpIOE`, the event the menu's format waits on |
| `B0:42` `firstfile`, `B0:43` `nextfile` | the directory into the caller's 40-byte `DIRENTRY` |

An event is delivered as `DeliverEvent` marks it: the enabled control block of that class and spec goes ready (`0x4000`). Port 1 holds a blank formatted card by default (`--card blank`); `--card PATH` reads a 128 KiB image (never written back) and `--card none` leaves the BIOS's timeout. The `continue` pad script taps Cross and steers onto Continue on the title menu and onto the going-on row of its load prompt (`TITLE_LOAD_PROMPT`, cursor `0x801F01FC`).

What it leaves out: the card's own timing (every call completes at once), a card pulled or swapped mid-run, and the BIOS card driver's internal state, which never runs.

<a id="the-corpus-and-its-denominator"></a>

## The corpus

`--record` uses every scenario in `scripts/scenarios.toml` whose PCSX-Redux state is on disk, except those that do not show the unmodified retail game: a `resident_patch` or `resident_disc` row, a `ram_poked` row (unless `--include-poked`), the `delilas_` and `shiny_refactor_` families and `cort_evolved_pre_battle`. The runs table (`scripts/ci/execution-census-runs.tsv`) lists each run's state fingerprint, phase, pad script, vsyncs requested and run, game frames and instructions, and how the run ended. The report uses it to print the total beside every figure. A run tells the corpus's saturation too: making the field, menu and minigame runs three times as long adds few routines and few branch directions. To fill a gap in list (c), add a new state.

## The three lists

`execution-census.py` reads the committed summary (`scripts/ci/execution-census.tsv`) and the catalog's collectors (dumps, doc citations, `// PORT:` tags, the ignore list, `differential!` declarations), plus a scan of every address committed code and scripts mention. Flags in the tables: `d` documented, `c` mentioned in code, `P` ported, `X` differential, `D` dumped, `I` ignore row.

**(a) Executed, never cited**: no doc, no code mention, no PORT tag, no ignore row. Logic the project has not looked at. Beside it, **(a2) executed, not ported and not library**: the ignore rows play reaches. A row in a section that says no routine begins at the address (`ghidra_phantoms`, `worklist_phantom`, `worklist_interior`, `worklist_shared_tail`) is marked `CONTRADICTED` when the census sees a call to it, because a call target that runs is a routine entry.

**(b) Executed and ported, tested less than play uses it**: ported routines whose differential takes fewer directions than play does, or that no differential declares, or whose recorded differential image is not the image play runs (`tested` = `other`: the test runs another overlay's routine at that address, which can mean that a PORT tag names the wrong image). The detail section lists, for the top routines by hits, each branch with the direction play takes and no test takes: `801CFCC8T` is the taken arm, `F` the fall-through.

**(a3) Dispatch arms executed, never cited** and **(a4) arms no differential enters**: see [below](#dispatch-arms-and-pointer-callers).

**(c) Ported, or dumped and documented, never executed**: grouped by the overlay its dump names, else the crate its PORT tag lives in, else its first subsystem page. If the group's image ran somewhere in the corpus, the routine is on a rare path or is unused; if it never ran, the corpus probably lacks a state for it. An overlay that loads only behind a CD read (a summon or cast module before its cast, the FMV decoder, a shop or save overlay entered from the field) is not reached from the existing states: a state saved after the load is the fix.

A group named after a capture dump (`overlay_shop_save_*`, `overlay_muscle_dome_*`) is not an image label that the census knows, so its row says `capture label`, and shows whether any extracted overlay that covers one of its addresses ran. Such dumps are RAM captures, and their routines mostly belong to the field, menu or battle images.

## Dispatch arms and pointer callers

Code that is reached only through a jump table is not the target of a call, so the routine-entry lists do not include it: a field-VM op arm, a battle state-machine case, a cast module's phase arm. The census also records every `jr` through a register other than `ra` as `(site, target, target image hash)`, and every `jalr` as `(site, target)`. `execution-census.py --write-summary` writes them to two more committed tables:

- `scripts/ci/execution-census-arms.tsv`: one row per game-code dispatch site and target image, `kind` `arm` (a jump-table or computed target) or `tail` (a tail call through a pointer to a routine entry). Each arm is assigned to the dispatcher that contains it (the closest census entry below the `jr` in the same image) and is called cited when its address, or a cited range holding it (`0x801E4108..0x801E4138` in a doc or a PORT tag), appears in the docs, code or scripts. An uncited arm belongs to the port in a ported dispatcher, and to the library in ignore-listed library code; the rest are in list **(a3)**, the arms that nobody has looked at. Citation is by address, so the arms of an opcode VM appear as uncited if its docs name them by opcode number (the report counts these separately).
- List **(a4)** is the arms of ported dispatchers that no differential enters: the arm's span (to the next arm the same `jr` reaches) holds conditional branches the walk found, and no test takes any of them. An arm with no conditional branch cannot be judged in this way and is counted separately.
- `scripts/ci/execution-census-callers.tsv`: one row per `jalr` site and target. List (b)'s detail names the pointer callers of each routine, so that a test for a routine in a function table can be set up from a real call site.

## Running it

```bash
# The corpus (disc and states; a few seconds a state, four at a time):
python3 scripts/ci/execution-census.py --record --data captures/<dir> --vsyncs 300
python3 scripts/ci/execution-census.py --record --limit 5          # the first five states
# A longer pass over the phases where a scripted pad keeps finding new paths,
# its states replacing the first pass's:
python3 scripts/ci/execution-census.py --record --data captures/<dir>/long --vsyncs 900 \
    --phase field,menu,minigame,title,boot
python3 scripts/ci/execution-census.py --merge captures/<dir>/merged captures/<dir> captures/<dir>/long
# Fold the raw tables into the committed summary (after branch-coverage.py --record,
# so the differential's directions are current):
python3 scripts/ci/execution-census.py --data captures/<dir>/merged --write-summary
# The lists, from the committed summary (no disc needed):
python3 scripts/ci/execution-census.py --top 40
python3 scripts/ci/execution-census.py --data captures/<dir> --worklist out.md
python3 scripts/ci/execution-census.py --data captures/<dir> --addr 801CFC40
# One state by hand (the drive reads LEGAIA_DISC_BIN; --no-cd runs without it):
cargo run --release -p psx-retail-exec --features branch-cov -- census \
    --scenario son_field_door_hop --vsyncs 300 --pad field --out /tmp/census.tsv
# The drive's commands, responses and sectors, and a stalled frame's stack:
PSX_RETAIL_EXEC_CD_TRACE=1 PSX_RETAIL_EXEC_CENSUS_TAIL=1 target/release-test/retail-exec census ...
```

`--record --no-cd` runs without the drive, so a run stalls at the first load.

`--record` adds to the tables it finds, so an interrupted recording continues; `--fresh` starts over. The raw tables (`census.tsv`, every call by state; `play-branches.tsv`, every branch by state) stay in the `--data` directory, outside git. The committed summary holds addresses, image hashes, counts and labels only.

## Limits

- **It covers only the corpus.** A routine that the corpus never enters is missing, and rare content is counted too low, because the count of an encounter, a cast or a dialogue branch depends on how many states contain it. Such routines appear in list (c).
- **The drive is a stand-in.** Loads complete at the mode's sector rate with fixed command delays and no seek model, so a load-bound frame's length differs from the console's, and XA audio is never decoded. The MDEC has no stand-in, and no state in the corpus reaches an FMV, so the decoder stays in list (c).
- **Entries are calls; arms are `jr` targets.** A routine reached only by `j` (not through a register) is in neither table; its branches still count toward the routine that contains it. An arm is identified by its target address, so two dispatchers that share a target have the same arm. The dispatch site column separates them.
- **The pad input is a fixed script.** It moves cursors and walks; it does not pick an art or solve a puzzle (the `newgame` script, Start and Cross in turn, takes the boot and title states into the opening; on the title menu with the cursor on Continue, where a state saved with a card in the slot rests, it taps Up first, since Continue leads into a card check the stubbed SIO never answers). Real play takes at least the branch directions that it reaches.
- **No GPU time, no DMA window, no SPU.** The frame pacing a state sees can differ from the emulator's by a vsync on frames that cross one ([frame runner](retail-frame-cost.md#limits)), which changes `hits` but not which routines run.
- **Citations are by address.** An overlay address cited in a doc may be another overlay's routine at the same VA ([VA aliases](../reference/overlay-va-aliases.md)); `tested` = `other` in list (b) shows where this happens for ported code.
