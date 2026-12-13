# PCSX-Redux automation: offline analysis and bridges

Part of [PCSX-Redux automation](../pcsx-redux-automation.md): save-state to Python, the one-shot wrappers, the GDB-stub bridge and `probe.py`.

## Save-state to Python (offline analysis)

| Script | Input | Output |
|---|---|---|
| `dump_kingdom_ram_layout.py` | `.sstate` files for the three kingdoms | Per-kingdom RAM-layout JSON used by the `world-overview` page. |
| `walk_actor_lists.py` | `.sstate` for a world-map session | Walks the seven actor-list heads + dumps per-actor records (used by `resolve_actor_tmds.py`). |
| `resolve_actor_tmds.py` | `.sstate` + the kingdom slot-1 TMD pack | Walks `actor[+0x44]` mesh-head chains, finds the containing TMD via backward magic-word search, maps to a pack slot. Output is `site/world-overview-live.json`. |
| `verify_slot4_in_ram.py` | `autorun_dump_slot4.lua` output | Confirms the live RAM region matches the disc-decoded slot-4 sub-bodies byte-for-byte. |
| `diff_slot4_ram_vs_disc.py` | Live + disc slot-4 bytes | Generates the byte-level diff visualisation. |
| `match_prim_groups_to_disc.py` | Live prim-pool dump + disc TMD pack | Matches POLY_FT4 prim groups back to their source TMD bodies. |
| [`diff_field_pack_projection.py`](../../../scripts/pcsx-redux/diff_field_pack_projection.py) | `.post.NN.bin` + `.meta` from the field-pack projection probe; on-disc LZS-decoded PROT entry | Walks `town01`'s pack offset table (`CANONICAL_SCHEMA`, 96 members - the tool still calls it a "97-slot schema", counting the leading count word as a slot); for each member, compares runtime RAM bytes against on-disc bytes and prints a per-member diff sorted by changed-byte count, plus a hex preview of the first divergence. Both this tool and its probe predate the [field-pack correction](../../formats/field-pack.md): the window they capture is the scene's **primitive scratch**, not a projection of the pack. |
| [`analyze_capture_arm_gating.py`](../../../scripts/pcsx-redux/analyze_capture_arm_gating.py) | An `autorun_capture_arm_gating.lua` run directory | Per-arm dwell table - ticks, VSyncs, the countdown at the arm's first and last tick, the drain and the summed frame step - plus a CSV. The gate test sums the per-tick steps because the frame step `*(0x1F80037D) * *(0x1F800393)` is adaptive and changes inside one cast; scaling the arm's first step reports a countdown-gated arm as ungated. A run with no ticks is reported as an empty walk rather than skipped, because a zero reads exactly like "the body never ran". |
| [`decode_pcsx_screen.py`](../../../scripts/pcsx-redux/decode_pcsx_screen.py) | `<OUT>.screen` + `.screen.meta` from `autorun_countdown_trigger.lua` (or any probe that calls `PCSX.GPU.takeScreenShot()`) | PNG of the visible framebuffer at the capture moment. Decodes BGR555 (`bpp=16`) or BGR888 (`bpp=24`). Pillow required for PNG output; falls back to raw RGB888 if Pillow is missing. |
| [`decode_load_screen.py`](../../../scripts/pcsx-redux/decode_load_screen.py) | `load_screen_fb.raw` + `.meta` from `autorun_load_screen_dump.lua` | PNG of the rendered load-screen framebuffer. Dependency-free (uses stdlib `zlib` + manual PNG chunks); pixel coordinates match PSX 320×240 framebuffer 1:1. Pairs with the panel-source RE in `subsystems/save-screen.md`. |
| [`extract_audio_trace_from_sstates.py`](../../../scripts/pcsx-redux/extract_audio_trace_from_sstates.py) | The `LEGSPU01`-magic binary stream from `autorun_audio_trace.lua` | JSONL stream of `AudioTraceFrame` records consumed by `legaia-engine audio-trace --retail-jsonl` and the disc-gated `audio_trace_multi` integration test. Walks PCSX-Redux's SPU protobuf schema: 24 × Channel sub-messages (Chan::Data + ADSRInfo + ADSRInfoEx) plus the 512-byte SPU register file (MainVol_L / MainVol_R at offset 0x180/0x182, Reverb_Mode at 0x1AA). Voice "audible" = `ADSRInfoEx.EnvelopeVol > 0` - see [the audibility predicate](#the-audibility-predicate-is-the-envelope-not-the-key-state). |
| [`extract_vram_from_sstate.py`](../../../scripts/pcsx-redux/extract_vram_from_sstate.py) | A PCSX-Redux `.sstate*` file | 1 MiB raw BGR555 VRAM blob (`vram.bin`). Gunzips the save state and finds the GPU.vram protobuf field (canonical tag `0x1A 0x80 0x80 0x40` = field 3, wire-type 2, length 0x100000). Dependency-free. The PCSX-Redux equivalent of `mednafen-state vram-dump`: ground-truth VRAM at any parked state, useful for back-referencing sprite sources and CLUT rows against the extracted TIM corpus. |
| [`decode_vram.py`](../../../scripts/pcsx-redux/decode_vram.py) | `vram.bin` from `extract_vram_from_sstate.py` | 1024×512 PNG of the BGR555 VRAM. Stdlib-only. Pixel coords map 1:1 to PSX VRAM `(fb_x, fb_y)`, so CLUT rows at `fb_y=480+` and texture pages at `fb_x≥640` are visible at a glance. |
| [`overlay_residency.py`](../../../scripts/pcsx-redux/overlay_residency.py) | A PCSX-Redux `.sstate`, a 2 MiB main-RAM dump, or a window dump (`--window-base`); plus an as-loaded PROT overlay payload + its base VA | Per-chunk byte-match report answering "is this overlay RESIDENT at its base in this state?". Matches over non-zero payload bytes only; `--split <va>` separates an entry's unique head from its over-read tail (a 1.00-matching *suffix* usually means a *different* overlay is resident in the next slot window). Reads main RAM straight out of the sstate protobuf. Established the 0897/0899 slot-A swap across the casino prize-exchange flow + the PROT 0896 pre-transition negative. |
| [`scan_panel_prims.py`](../../../scripts/pcsx-redux/scan_panel_prims.py) | A 2 MiB main-RAM dump (e.g. `load_screen_ram.bin`) + optional `--rect X0 Y0 X1 Y1` framebuffer rect | Lists every GP0 textured-sprite primitive (cmd byte `0x64..0x67`) whose dst falls in the rect, decoded into `(dst_x, dst_y, u, v, clut_x, clut_y, w, h)`. Groups by CLUT so the unique source tiles each CLUT references stand out. Used to pin the 9-slice tile geometry of the load-screen panel (14 prims sampling CLUT row 2 of the system-UI TIM) - see [`subsystems/save-screen.md`](../../subsystems/save-screen.md#sprite-asset-sources-continue--load-screen). |
| [`ot_draw_state.py`](../../../scripts/pcsx-redux/ot_draw_state.py) | The retail save-state library (or given `.sstate` files, or `--ram` cast-sequence images) | Walks each drawn ordering table carrying the GPU's draw mode across packets, and lists where it differs from what the last `E1` alone says: untextured semi prims' ABR, sprites' page, polygons drawn with the dither bit off, and `E2`..`E6` packets inside a table ([renderer](../../subsystems/renderer-port.md#the-gpu-carries-its-draw-mode)). |
| [`decode_battle_mesh.py`](../../../scripts/pcsx-redux/decode_battle_mesh.py) | The 2 MiB RAM dump from `autorun_battle_mesh_dump.lua` | Decodes the assembled in-RAM battle meshes (per-seat part tables) for the battle-mesh differential - the offline half of the [memory-card capture tier](../pcsx-redux-automation.md#memory-card-capture-tier). |
| [`isolate_card_save.py`](../../../scripts/pcsx-redux/isolate_card_save.py) | A `.mcd` memory-card image | Copies one save into an otherwise-blank card, so a card-tier boot loads exactly the intended save regardless of what else the source card carries. The load grid places a save by its product-code suffix, not its card block, so `--restamp 0` rewrites the kept save's `...PRO-NN` suffix to `-00` and the calibrated CONTINUE ladder lands on it. |

### The audibility predicate is the envelope, not the key state

"Which voices is retail sounding right now" has four candidate answers in a
PCSX-Redux SPU snapshot, and three of them over-count. `Chan::Data.stop` is
set at key-off and **stays** set once the release tail has drained, so it
counts finished voices; `Chan::Data.on` is the keyed flag, which a voice can
hold while its envelope is already at zero; `ADSRInfoEx.state` sits at a
configured value for voices nothing is driving. Only `ADSRInfoEx.EnvelopeVol`
(the varint field whose values span `0..0x7FFF` and move on nearly every
voice) goes to zero when the voice does. Over a town-scene capture the four
give, per frame: `on || stop` 18-23 of 24 voices, `state != Stopped` 13-24,
`on` alone 7-22, and the envelope 3-19.

The same question has the same answer on the mednafen side, and it used to
have a different one there: `ADSR.Phase` in a mednafen PSX state is
`0 = Attack` .. `3 = Release` with **no** `Off` member, so a `phase != 0` test
calls every drained voice audible. Both readers now key on the envelope, which
is also where the engine mixer's own trace draws the line (`Phase::Off`), so
all three sides of the audio-trace oracle mean the same thing by "active".

## One-shot wrappers

[`run_probe.sh`](../../../scripts/pcsx-redux/run_probe.sh) is the single
canonical shell harness for every probe. It accepts both env vars
(`LEGAIA_LUA`, `LEGAIA_SSTATE`, `LEGAIA_OUT`, `LEGAIA_OUT_DIR`, …) and
matching `--lua` / `--sstate` / `--out` / `--out-dir` / `--scenario` /
`--iso` / `--spec` / `--fast` / `--timing` / `--isolate-config` /
`--log` flags. Output defaults to `captures/<probe-stem>/<iso-timestamp>/`
so each run gets a fresh per-run subtree; probes write through
`probe.out_path`, so `--out-dir` redirects every artifact of a run (CSV,
screenshots, RAM dumps) at once. The memory-card pair is env-only:
`LEGAIA_MCD1` / `LEGAIA_MCD2` (no flag form - `-memcard2` is broken in
this PCSX-Redux build, `main.cc` assigns `argPath1` to slot 2, so card
choice goes through the config the runner writes).

```bash
# Default world-map probe (interpreter mode, Lua BPs fire).
bash scripts/pcsx-redux/run_probe.sh

# Pick a different probe.
bash scripts/pcsx-redux/run_probe.sh --lua scripts/pcsx-redux/autorun_dump_slot4.lua

# Resolve the save state via a named scenario from scripts/scenarios.toml
# (a PCSX-Redux-backed scenario; mednafen-only backups can't load here -
# see `manage-states.py library --audit` for which scenarios qualify).
bash scripts/pcsx-redux/run_probe.sh --scenario party_basic_attack_vs_gobu_gobu \
    --lua scripts/pcsx-redux/autorun_battle_state_stream.lua

# Cold-boot a title/boot probe (no save state - runs from power-on).
LEGAIA_NO_SSTATE=1 bash scripts/pcsx-redux/run_probe.sh \
    --lua scripts/pcsx-redux/autorun_countdown_trigger.lua

# Cold boot through the title into the game: add -fastboot (the default
# boot path stalls on an early CD read in headless -run).
LEGAIA_NO_SSTATE=1 LEGAIA_FASTBOOT=1 bash scripts/pcsx-redux/run_probe.sh \
    --isolate-config --lua scripts/pcsx-redux/autorun_play_from_boot.lua

# Fast (recompiler) mode - FORCES `-dynarec` (overriding the persisted
# interpreter+debugger config; confirm top bar = CPU: Dynarec). Lua **BPs
# do NOT fire** under the recompiler, so this is for vsync-event-only
# probes: full-RAM dumps and the poll-diff progression capture below.
bash scripts/pcsx-redux/run_probe.sh --fast \
    --lua scripts/pcsx-redux/autorun_state_poll.lua
```

## GDB-stub bridge (`gdb_probe.py`)

[`gdb_probe.py`](../../../scripts/pcsx-redux/gdb_probe.py) is the
one-shot escape hatch. PCSX-Redux exposes a GDB Remote Serial Protocol
stub on TCP port 3333 (settings: *Emulator → GDB server port*); this
script speaks the protocol directly. Use it when the `.probe.toml`
state machine is overkill - ad-hoc reads, single-shot
"break-here-read-there" investigations, register dumps.

| Subcommand | Use |
|---|---|
| `read-mem ADDR LEN [--out F]` | Hex dump or raw bytes to file. ADDR is hex or a Ghidra symbol. |
| `read-regs` | Dump 38 PSX MIPS GPRs + PC. |
| `write-mem ADDR HEXBYTES` | Patch memory in-flight. |
| `when-pc-hits ADDR --read-mem A,L [--out F]` | One-shot: arm exec BP, continue, read on hit, disarm. |
| `watch ADDR LEN --kind {read,write,access}` | Insert a watchpoint, print the stop reply when it fires. |
| `selftest` | Run protocol-codec + client self-tests against an in-process mock server (no live emulator needed). |

When to use this vs `.probe.toml`:
* `.probe.toml` for **repeatable captures** that produce a CSV which
  `probe.py regress` can gate on.
* `gdb_probe.py` for **one-shot ad-hoc queries** - no schema, no
  scenario, no state machine to author.

```bash
# Read 512 bytes of the kingdom slot-4 region in-flight:
scripts/pcsx-redux/gdb_probe.py read-mem 0x8011A624 512

# Dump registers right now:
scripts/pcsx-redux/gdb_probe.py read-regs

# One-shot break-and-read: when the title overlay tick fires, dump the
# attract-countdown register:
scripts/pcsx-redux/gdb_probe.py when-pc-hits FUN_801DD35C \
    --read-mem _DAT_801EF16C,16
```

Symbol names resolve via the same `ghidra/scripts/symbols/symbols.json` the Lua
probe layer uses; misses raise with the regenerate-via hint. Hex
(`0x801DE840`, `801de840`) is always accepted.

## Analysing probe outputs (`probe.py`)

[`probe.py`](../../../scripts/pcsx-redux/probe.py) is the Python-side
companion to a `.probe.toml` run. It operates on the CSV outputs and
provides four operations the Lua side intentionally doesn't try to do
in-emulator:

| Subcommand | Use |
|---|---|
| `probe.py summary RUN` | Header + row count + canonical fingerprint. |
| `probe.py fingerprint RUN` | SHA-256 over canonicalised rows. Independent of row order and of `--ignore`d columns. |
| `probe.py diff BASELINE CURRENT` | Set-diff: added / removed rows. Useful for inspecting why two runs differ. |
| `probe.py regress BASELINE CURRENT` | Fingerprint compare. Exits 0 on match, 1 on regression. Foundation for Phase G CI gating. |

`--ignore COL[,COL...]` drops named columns before comparison /
hashing. Use it for fields that naturally vary between runs without
representing a regression - most commonly `tick` (the per-bp hit
counter is order-dependent) and sometimes `pc` (when the same code path
gets reached via different inlining decisions across overlay rebuilds).

```bash
# Re-run a probe spec, compare against a committed baseline:
bash scripts/pcsx-redux/run_probe.sh --spec scripts/pcsx-redux/probes/xp_table_readers.probe.toml
scripts/pcsx-redux/probe.py regress \
    captures/baselines/xp_table_readers.csv \
    captures/xp_table_readers/<latest>/xp_table_readers.csv \
    --ignore tick
```
