# Execution census

Which retail routines play actually runs, how often, and from how many save states, joined against what the project has cited, ported and compared.

The [port catalog](port-catalog.md) is a census of addresses someone has cited: dumped, documented, ported, live, compared. [`differential-coverage.py`](retail-kernel-differential.md) says which ported routines a differential runs. Neither says what retail executes. A routine nobody has cited is absent from every list, and a routine that runs every frame ranks with one that runs once at boot. The execution census closes that: it runs retail from the save-state corpus and records every routine entry with a hit count, so the coverage rounds can aim at what play runs.

## Contents

- [The question](#the-question)
- [Method](#method)
- [Why the interpreter](#why-the-interpreter)
- [The corpus and its denominator](#the-corpus-and-its-denominator)
- [The three lists](#the-three-lists)
- [Running it](#running-it)
- [Limits](#limits)

## The question

For each routine retail enters during play, the census answers four things:

| Column | Meaning |
|---|---|
| `hits` | Calls over the whole corpus |
| `states` | Distinct save states whose run reached it |
| `where` | The code image it lives in: `scus`, an overlay `label:prot`, `kernel`, `bios` |
| `play_only` | Branch directions play takes there that no differential takes |

Ranking by `hits` finds the routines that run every frame; ranking by `states` finds the ones every scene runs, which a single test seat is least likely to stand for.

## Method

`retail-exec census` ([`crates/retail-exec/src/census.rs`](../../crates/retail-exec/src/census.rs)) stands the R3000 interpreter on a PCSX-Redux state and resumes it at the saved `pc`, the way the [frame runner](retail-frame-cost.md#the-frame-runner) does, with the vblank interrupt taken: the master loop, every mode's per-frame handler, the kernel's syscalls and dispatch, and libetc's vblank callbacks all run as retail runs them.

- **Routine entries are executed `jal` / `jalr` targets.** The function list in the Ghidra dumps is incomplete by construction, so the census does not consult it: whatever a call lands on is an entry, cited or not.
- **An entry is keyed by its address and its image hash**: FNV-1a over the 32 bytes at the entry, the key [`branch_cov`](retail-kernel-differential.md#branch-coverage) names routine images by. Two overlays that put different routines at one address never merge, and a census row joins the differential's own branch record on the same key. `execution-census.py` names the image by hashing the extracted overlays (`extracted/overlays/`, bases from `crates/asset/data/static-overlays.toml`) and `SCUS_942.54` at that address; `scus?` / `overlay?` mean no extracted image matches.
- **Frames are cut at the master loop's per-frame call** `FUN_8003D254`, which runs before every dispatch through the mode table ([boot](../subsystems/boot.md)), so one cut serves the field, battle, world map, menu and minigame modes alike. A run ends when it has taken the vsyncs asked for.
- **The pad is scripted.** The SIO exchange is stubbed (nothing answers the port), so the census writes the exchange's receive buffer `0x800840F8` before each read by the pad packer `FUN_8001822C`. Each phase has a script (`PadScript`): the first 60 vsyncs hold nothing, then the field walks a square with a Cross tap every 30 vsyncs, a battle taps Cross with a direction between, a menu cycles Down, Cross, Right and Circle, anything else taps Cross every 20.
- **A frame that does not end is a stall.** Nothing answers the CD-ROM, so a frame that waits on a read (a scene load, a module stream, an XA start) spins. Past a budget of about a hundred vsyncs of instructions the run ends as `stalled@<pc>`, and the routines that frame reached count once each rather than once per spin of the wait.
- **Branch directions come free.** Built with `branch-cov`, the interpreter walks each entered routine image's control flow and notes which way each conditional branch went, writing the table format `branch-coverage.py --record` writes, under the state's label. `execution-census.py` sets that against the differential's table, scope rows and divide guards out.

## Why the interpreter

Three mechanisms could take the census:

| Mechanism | Entries | Cost | Repeatable |
|---|---|---|---|
| PCSX-Redux Lua, an exec breakpoint per known function start | Only the functions already known | A Lua callback per call; thousands of breakpoints | No: the SPU thread moves the frame step ([headless runs](pcsx-redux-automation.md#a-recording-is-not-byte-repeatable-at-any-speed)) |
| PCSX-Redux PC sampling on the vsync callback | One PC a vsync | Cheap, and blind to anything short | No |
| The `retail-exec` interpreter resumed from the state | Every `jal` / `jalr` target, exactly counted | A few seconds a state for a few hundred vsyncs | Yes: same state, same table |

The interpreter is the only one that sees every call, counts it exactly and runs the same way twice, and it records branch directions in the format the differential already joins. What it gives up is everything outside the CPU and the vblank: the CD-ROM, the pad port and the GPU's time (see [limits](#limits)).

## The corpus and its denominator

`--record` takes every scenario in `scripts/scenarios.toml` whose PCSX-Redux state is on disk, less every state that is not retail ground truth: a `resident_patch` or `resident_disc` row, a `ram_poked` row (unless `--include-poked`), the `delilas_` and `shiny_refactor_` families and `cort_evolved_pre_battle`. The runs table (`scripts/ci/execution-census-runs.tsv`) states each run's state fingerprint, phase, pad script, vsyncs asked for and run, game frames and instructions, and how the run ended, so every figure the report prints has its denominator beside it. A run tells the corpus's saturation too: tripling the field, menu and minigame runs adds few routines and few branch directions, so a hole in list (c) wants a new state, not a longer run.

## The three lists

`execution-census.py` reads the committed summary (`scripts/ci/execution-census.tsv`) and the catalog's collectors (dumps, doc citations, `// PORT:` tags, the ignore list, `differential!` declarations), plus a scan of every address committed code and scripts mention. Flags in the tables: `d` documented, `c` mentioned in code, `P` ported, `X` differential, `D` dumped, `I` ignore row.

**(a) Executed, never cited**: no doc, no code mention, no PORT tag, no ignore row. Logic the project has not looked at. Beside it, **(a2) executed, not ported and not library**: the ignore rows play reaches. A row in a section that says no routine begins at the address (`ghidra_phantoms`, `worklist_phantom`, `worklist_interior`, `worklist_shared_tail`) is marked `CONTRADICTED` when a call lands there, since an executed call target is a routine entry.

**(b) Executed and ported, driven narrowly**: ported routines whose differential takes fewer directions than play does, or that no differential declares, or whose recorded differential image is not the image play runs (`tested` = `other`: the test runs another overlay's routine at that address, which is how a PORT tag naming the wrong image shows). The detail section lists, for the top routines by hits, each branch with the direction play takes and no test takes: `801CFCC8T` is the taken arm, `F` the fall-through.

**(c) Ported, or dumped and documented, never executed**: grouped by the overlay its dump names, else the crate its PORT tag lives in, else its first subsystem page. A group whose image ran somewhere in the corpus is a rare path or dead code; a group whose image never ran is a corpus hole first. An overlay that loads only behind a CD read (a summon or cast module before its cast, the FMV decoder, a shop or save overlay entered from the field) is a hole the interpreter cannot fill from the states as they stand: a state saved after the load is the fix.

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
# One state by hand:
cargo run --release -p psx-retail-exec --features branch-cov -- census \
    --scenario son_field_door_hop --vsyncs 300 --pad field --out /tmp/census.tsv
```

`--record` resumes into the tables it finds, so a run cut short continues; `--fresh` starts over. The raw tables (`census.tsv`, every call by state; `play-branches.tsv`, every branch by state) stay in the `--data` directory, outside git. The committed summary holds addresses, image hashes, counts and labels only.

## Limits

- **Corpus-bounded.** A routine the corpus never enters is absent, and rare content under-counts: an encounter, a cast or a dialogue branch weighs as much as the states that hold it. List (c) is where that shows.
- **No CD-ROM.** A run stops at its first read, so nothing behind a load runs (the next scene, a module streamed for a cast, FMV). A state saved before a load reaches only the routines up to the read.
- **Entries are calls.** A routine reached only by `j` or a jump table (a dispatcher's leaves, the field VM's op arms) is not a census entry; its branches still count toward the routine that holds it.
- **The pad is a script, not play.** It moves cursors and walks; it does not pick an art or solve a puzzle. The branch directions it reaches are a floor of what play takes.
- **No GPU time, no DMA window, no SPU.** The frame pacing a state sees can differ from the emulator's by a vsync on frames that cross one ([frame runner](retail-frame-cost.md#limits)), which moves `hits` but not which routines run.
- **Citations are by address.** An overlay address cited in a doc may be another overlay's routine at the same VA ([VA aliases](../reference/overlay-va-aliases.md)); `tested` = `other` in list (b) is the census's evidence of that for ported code.
