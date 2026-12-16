# PCSX-Redux automation: fast whole-playthrough capture

Part of [PCSX-Redux automation](../pcsx-redux-automation.md): the two-tier capture model for a whole playthrough.

Some questions, such as which story flag, item or party change happens in which scene, need a
person to play the whole game. Two kinds of probe split that work by cost, and each has an offline
analyser:

| Tier | Probe | Speed | Captures |
|---|---|---|---|
| 1 | `autorun_state_poll.lua` (`--fast`, dynarec) | about full speed | what changed and where; no breakpoints, so not which code did it |
| 2 | `autorun_flag_firehose.lua` (interpreter + debugger) | ~10 fps | the writer `ra` of chosen flags, in short targeted runs |
| 2 | `autorun_flag_reader_watch.lua` (interpreter + debugger) | ~10 fps | the readers and writers of every flag that a play segment touches |

Tier 1 is the probe to give to volunteers for a whole playthrough; their instructions are in
[`scripts/pcsx-redux/COMMUNITY-CAPTURE.md`](../../../scripts/pcsx-redux/COMMUNITY-CAPTURE.md).

## Tier 1: the state poll

On every `GPU::Vsync`, `autorun_state_poll.lua` compares a fixed set of cells with the previous
frame and writes a row for each change to `state_poll.csv`
(`tick,kind,idx,value,delta,mode,scene,note`). It arms no breakpoints, so it runs under the
recompiler, which holds even 3x speed. The file holds flag and item ids, scene names and ticks,
and no Sony bytes.

### What it records

| Row | Cells | Notes |
|---|---|---|
| story flags | bank `0x80085758` | same index space as the exec-breakpoint writer's `a0`; window of `0x200` bytes |
| gold, items, party | `0x8008459C`, `0x80085958` (consumables and the start of the key-item page), count and ids `0x80084594`/`0x80084598` | |
| scene, mode | `0x8007050C`, `0x8007B83C` | |
| `battle` | formation table `0x8007BD0C[4]` | one row per field-to-battle change, read once the battle scene is active; the first-monster ids tell a boss from a random fight |
| `battleid` | staging byte `0x8007B7FC` | written and consumed within one frame, so this usually reads 0; its writer needs Tier 2 |
| `pos` | player pointer `0x8007C364`, X `+0x14` / Z `+0x18` s16, `tile = (pos-0x40)>>7` | on every tile crossing in field mode, so each flag can be placed on the map |
| `bgm`, `fmv` | `0x8007BAC8`; `0x8007BA78`, the target of field-VM op `0x4C 0xE2` | the second confirms the trigger assignment `man_field_scripts::scene_fmv_triggers` ([str-fmv-table.md](../../formats/str-fmv-table.md)) |
| `input`, `pick` | pad edges `0x8007B850`; picker cursor `*(0x801C6EA4)+0x0C` at a confirm | which dialogue answer was chosen |
| `xp`, `equip` | record `+0x0`; `+0x196..0x19D` | per roster slot |
| `counter` | fishing points `0x8008444C`, casino coins `0x800845A4`, Point Card `0x800845B4` | |
| `status`, `hp` | battle actor `+0x16E` and `+0x14C` (pointer table `0x801C9370`, 0..2 party, 3..7 monsters) | status word changes and every hit, heal or damage over time |
| `aq` | party actors' action queue `+0x1DF..+0x1F2` | arts inputs arrive as direction bytes `0x0C..0x0F`, and a commit rewrites them into starter form (`0x19` art, `0x1A` Super Art); a Super Art performed this way gives the bytes that [super-art-queue-capture.md](../super-art-queue-capture.md) otherwise needs a session for |
| `wmcam` | rotation trio `0x8007B790/92/94`, H `0x8007B6F4`, TR trio `0x800840B8/BC/C0`, view-mode flag `0x801F2B94` | on overworld scenes (`mapNN`), at most every 10 frames; retail's zoom path is otherwise known at two save states only ([world-map.md](../../subsystems/world-map.md)) |
| `dt` | frame-step byte `0x1F800393` | one row per run, then when a new value holds 30 consecutive frames |

A frame that changes `>= LEGAIA_BULK_FLAGS` flags is tagged `note=bulkload`, since it is a save
load or a scene init. Battle baselines are dropped when a fight ends, so a reused pointer does not
produce rows. `LEGAIA_TRACE_POS`/`_BGM`/`_INPUT`/`_BATTLE` set to `0` turn a stream off.

The flag window stops at `0x200` bytes (idx `0..4095`) because the character record of slot 3 ends
at the flag base and the item inventory starts `0x200` above it; a wider window would count
inventory changes twice.

### Automatic save states

The poll writes a fingerprinted save state at rare events, up to `LEGAIA_SNAP_MAX` per run, so
every volunteer run adds states to the library (`LEGAIA_AUTOSNAP=0` turns it off):

- a scene not seen before, or a formation with a lone boss;
- the first set of a flag in `LEGAIA_SNAP_FLAGS`. The default is the known story gates, the gates
  without a known writer `0x50A`/`0x5D6`, and `0x370`, whose writer is known (the `doman` variant
  P1[15] Usha self-latch) and whose snapshot confirms the play order;
- the first non-zero battle-id staging byte, which would answer whether any retail battle writes
  `DAT_8007B7FC`;
- the first raise of status bit `0x400` (guard disable), whose applier is not known;
- the first arts input of each party slot.

### Options and self-test

`LEGAIA_POINT_CARD_MAX=1` is for a maintainer's own runs. It holds the Point Card counter
`_DAT_800845B4` at its cap, so a Point Card (item `0xFE`) strike defeats any boss in one hit. It
writes only that counter and is off by default, so volunteer runs stay read-only.

Run `bash scripts/pcsx-redux/run_state_poll_selftest.sh` after any edit to the probe or
`lib/probe/*`, because a broken stream would waste a volunteer's playthrough. It takes a couple of
minutes and needs no player. `autorun_state_poll_selftest.lua` runs the real probe on a field save
state, pokes every watched cell (Lua pokes bypass the CPU), walks by pad override, then loads a
battle state and pokes the battle actors. `check_state_poll_selftest.py` checks that every stream
and every snapshot trigger fired, with the flag snapshot redirected to the unused flag 4001.

## Tier 2: breakpoint probes

### Flag writers

`autorun_flag_firehose.lua` puts exec breakpoints on `FUN_8003CE08`/`_CE34` and records the writer
`ra` for the flags that Tier 1 pointed to.

### Flag readers and writers

`autorun_flag_reader_watch.lua` replaces the firehose when readers matter too. It breaks on all
three flag helpers without a filter: `FUN_8003CE64` (TEST, giving the reader `ra`) and
`FUN_8003CE08`/`_CE34` (SET/CLEAR, giving the writer). Rows are deduplicated per
`(kind, flag, ra)` with counts, so one run records the readers and writers of every flag that the
segment touches. The static census cannot replace this, because its bytecode walker loses its
place in MANs with a lot of dialogue, so "zero TEST sites" does not prove that nothing reads a
flag (see `flag_test_bytescan` in `crates/engine-field/src/man_field_scripts/`).

- **Targets.** `LEGAIA_FLAG` takes a comma list. A target also gets a read-watch on its byte,
  which catches readers that bypass the helper, a detailed call context, and a save state at the
  first hit.
- **Resuming.** Each new scene writes a save state at its entrance, so the next run can start
  there. `manifest.txt` records the configuration and the source state. Every row carries the
  mode, the scene and the player tile.
- **Write watches.** `LEGAIA_WATCH_WRITES="0xADDR:width[:name],..."` (default the battle-id
  staging byte and the formation table) gives `write` rows with the writer `pc`/`ra`, the value
  before the store, and the value read again at the next vsync, since the breakpoint fires before
  the store completes.
- **VRAM uploads.** Breakpoints on LoadImage `FUN_800583C8` / MoveImage `FUN_80058490` give
  `vram`/`vrammove` rows with the rect and the uploader's `ra`, once per `(ra, rect)`. They are
  disarmed in the STR/FMV modes (`0x1A`/`0x1B`), where a busy LoadImage breakpoint crashes the
  emulator, and armed again on the next field frame.
- **Battles.** Each fight gives one `battle` row with the formation ids, the entry mode and the
  last field tile. The `ra` of the formation table's `write` row shows which code started it. A
  fight against one monster also writes a save state.
- **Overlays.** The field, menu, battle, cutscene and minigame overlays share slot A, so an
  address alone does not say which one was running. The probe writes an `overlay` row with a
  checksum (FNV-1a, 512 bytes) of each slot (A `0x801CE818`, B `0x801F69D8`, the bases in
  `crates/asset/data/static-overlays.toml`) whenever it changes. `LEGAIA_TRACE_OVERLAY=0` turns it
  off.
- **Script position.** When the caller is in an overlay, the probe looks through the saved
  registers for a pointer whose bytes decode as the flag op being run (class nibble and operand
  equal to `a0`). At the main flag-op cluster `s0` is the opcode's address and `s8` the
  dispatcher's `pc_offset` ([`script-vm.md`](../../subsystems/script-vm.md)). The row then has
  `vm=`/`vmo=` notes with the script buffer's address and the op's byte offset, which locate it in
  the MAN.

`LEGAIA_ALL_TESTS`/`LEGAIA_WRITERS`/`LEGAIA_DIRECT_READ`/ `LEGAIA_AUTOSNAP`/`LEGAIA_TRACE_VRAM`
set to `0`, or `LEGAIA_WATCH_WRITES=off`, turn parts off.

## Choosing the CPU core

Lua breakpoints fire only under `-interpreter -debugger`. The recompiler ignores them without an
error. Three checks prevent a run on the wrong core:

1. `run_probe.sh` always names the core (`-dynarec` for `--fast`, because the saved `pcsx.json`
   would win otherwise, and `-interpreter -debugger` by default) and exports `LEGAIA_CORE`.
2. The breakpoint probes refuse to start when `LEGAIA_CORE` is `dynarec` or `interpreter-nodebug`.
   The poll logs a note when it runs on the interpreter, where it works about 10x slower.
3. When a probe is started by hand without `LEGAIA_CORE`, the reader watch expects field-mode TEST
   hits on every frame and prints a repeated warning after a long silence.

Every run's `manifest.txt` records the core that it ran on.

`--timing` runs the interpreter with the debugger off (`-interpreter -no-debugger`; the second
flag is needed because the saved `pcsx.json` value applies otherwise). It keeps the interpreter's
cycle timing and is much faster than the default, but breakpoints do not fire. Use it with polling
probes to test whether a bug depends on timing: one that appears under dynarec and not under the
interpreter, or the reverse, does. It exports `LEGAIA_CORE=interpreter-nodebug` and cannot be
combined with `--fast`.

## Version guard

Every probe uses addresses of the USA `SCUS_942.54`. `version.check()` in `lib/probe/version.lua`,
which both the poll and the firehose call, compares 6 always-resident code words at each of
`0x8003CE08`/`_CE34`/`_CE64`. It waits for the code itself to be loaded, since an anchor string
arrives earlier during boot. With `USA_FINGERPRINT` set, as shipped, a mismatch refuses to run.
With it empty, the guard only warns but still refuses a disc that is not Legaia.
`LEGAIA_FP_RECORD=1` prints the fingerprint and does not arm, for setting it again after a
rebuild.

## Commands

```bash
# Tier 1 - fast community sweep (verify top bar = CPU: Dynarec):
LEGAIA_NO_SSTATE=1 timeout --kill-after=15s 14400s \
  bash scripts/pcsx-redux/run_probe.sh --fast \
    --lua scripts/pcsx-redux/autorun_state_poll.lua

# Relock the version fingerprint after an emulator/disc change:
LEGAIA_FP_RECORD=1 LEGAIA_NO_SSTATE=1 \
  bash scripts/pcsx-redux/run_probe.sh --fast \
    --lua scripts/pcsx-redux/autorun_state_poll.lua
# -> paste [state_poll] fingerprint = <hex> into version.USA_FINGERPRINT
```

## Offline analysis

### State poll

`scripts/pcsx-redux/analyze_state_poll.py <csv-or-dir>` turns a `state_poll.csv` into these
sections (`--only scenes,battles,flags,status,counters,...` selects some, `--json` writes the same
data for other tools):

- The scene timeline, and the battles (frames in modes `0x14`/`0x15`) with their formation ids and
  a `*` on fights against one enemy, which are usually bosses.
- The story-flag census. A tick that changes `>= 20` flags or is tagged `note=bulkload` is listed
  separately as a load. Every other change shows the tile where it fired and a known-flag label;
  one without a label is marked `[lead]`, a possible unmapped gate (`--labels FILE` adds labels).
- Item, gold and party changes, XP and equipment, and the three counters.
- The BGM timeline, picker choices, automatic save states, and FMV triggers with the scene that
  fired them.
- Battle status words decoded to their named bits, with any raise of the `0x400` guard-disable bit
  highlighted.
- Arts commits, with Super Arts marked for matching against `crates/art/src/super_art.rs`.
- On request, the walk track per scene, the raw input edges and the per-hit HP timeline.

`python3 scripts/pcsx-redux/test_analyze_state_poll.py` tests it on synthetic rows.

### Reader watch

`scripts/pcsx-redux/analyze_reader_watch.py <csv>` lists the sites of each flag in a
`flag_reader_watch.csv`: every `(kind, flag, pc, ra)` with its count (`>=N` past the unsuppressed
prefix), first tick and scene, and tiles. Known functions are labelled (the flag helpers, the
field-VM op-`0x70` TEST handler's return `0x801E35E8`, the tile-trigger dispatch `0x801D218C` and
its `FUN_8003BDE0` gate-bit reads, the `lbu;sb` save copy). Others print `[NEW]` with their
region. A `byteread` site reminds the reader that a byte holds 8 flags, so the mask at `pc` has to
be checked.

Watched writes, VRAM uploads (narrow single-row rects marked `[CLUT?]`, `y>=448` marked
`[CLUT-region]`) and battles have their own sections. Options:
`--only targets|background|writes|vram|battles|snaps`, `--labels FILE` (`0xADDR text` lines),
`--json`.

Several runs can be merged: pass several files or run directories, and the counts are added, each
site lists the runs that saw it, and `--merged-out FILE` saves the result.

Overlay addresses are resolved with the committed
[`overlay-map.txt`](../../../scripts/pcsx-redux/overlay-map.txt), which maps the checksum of each
overlay's first 512 bytes to a label, so a hit prints `resident=[menu (PROT 899 ...)]`. It holds
checksums only. Regenerate it with `--gen-overlay-map <extracted-dir>` after a change to
`static-overlays.toml`. An unknown checksum prints as `csum:XXXXXXXX?`, and `--overlay-map FILE`
uses another map. `test_analyze_reader_watch.py` tests the analyser on synthetic rows.
