# PCSX-Redux automation: fast whole-playthrough capture

Part of [PCSX-Redux automation](../pcsx-redux-automation.md): the two-tier capture model for a whole playthrough.

Some questions - "which story flag/item/party change happens in which scene" across a long play session - are answered by a *human playing the game*, the one thing the harness can't automate. Two probes split that work by cost:

- **Tier 1 - `autorun_state_poll.lua` (fast, `--fast`/dynarec, ~full speed):**
  arms **no breakpoints**. Every `GPU::Vsync` it diffs a fixed set of
  progression cells against the previous frame - the story-flag bank
  (`0x80085758`, idx space identical to the exec-bp writer's `a0`), the
  battle-id staging byte (`0x8007B7FC`), gold (`0x8008459C`), item inventory
  (`0x80085958`, consumables + start of the key-item page), and party
  count/ids (`0x80084594`/`0x80084598`) - plus scene (`0x8007050C`) and mode
  (`0x8007B83C`) transitions. On each field->battle mode edge it also emits one
  **`battle`** row carrying the formation table (`0x8007BD0C[4]`, the
  first-monster ids that identify boss vs random - sampled once the battle
  scene is active so they are the new fight's) plus a best-effort read of the
  staging id. Per-frame diffing naturally filters intra-frame churn. The
  staging byte, unlike everything else, is written and consumed *within one
  frame*, so the per-vsync `battleid` diff comes up empty and the `battle`
  row's staging field usually reads 0 - the writer needs the exec-bp firehose
  (Tier 2), not this poll; the poll's win here is the formation identity. Because it uses no breakpoints it runs under the recompiler at full
  speed (dynarec even sustains 3x), so it is the probe to hand to community
  volunteers for a whole-playthrough sweep. Output `state_poll.csv`
  (`tick,kind,idx,value,delta,mode,scene,note`) carries no Sony bytes - only
  flag/item ids, scene names, ticks. Trade-off: it captures *what* changed and
  *where*, not the writer. Maintainer cruise knob (off by default, so volunteer
  runs stay pure read-only): `LEGAIA_POINT_CARD_MAX=1` pins the Point Card
  counter `_DAT_800845B4` at its cap every vsync (ported from the firehose), so
  a Point Card (item `0xFE`) strike one-shots any boss when you want to blow
  through fights on your own capture pass. It writes only that counter, none of
  the CSV cells.
  The poll also captures, per frame, several context streams (all default-on,
  each toggleable) so a single playthrough answers more at once: a **`pos`**
  row on every player tile-crossing in field mode (player ptr `0x8007C364`, X
  `+0x14` / Z `+0x18` s16, `tile = (pos-0x40)>>7`) - which pins each flag beat
  to *where* it fired (door/trigger attribution with no second pass); a
  **`bgm`** row on each global BGM-id change (`0x8007BAC8`, the music_labels
  census join); an **`fmv`** row on each FMV-trigger-id change (`0x8007BA78`,
  the field-VM op `0x4C 0xE2` target - live-confirms the disc-mined per-scene
  trigger assignment `man_field_scripts::scene_fmv_triggers`,
  [str-fmv-table.md](../../formats/str-fmv-table.md)); **`input`** rows for pad
  press/release edges (`0x8007B850`) and
  a **`pick`** row sampling the dialogue picker cursor (`*(0x801C6EA4)+0x0C`) at
  a confirm press (branch/answer attribution). It tags a flag frame
  `note=bulkload` when it flips `>= LEGAIA_BULK_FLAGS` flags (a save-load/init
  dump, not a beat) so the analyzer filters the noise. And it **auto-snapshots**
  a fingerprinted save state on rare events - a never-seen scene, a lone-boss
  formation, a first-time target-set flag (`LEGAIA_SNAP_FLAGS`, default the
  known spine gates **plus** the open writer-less gates `0x50A`/`0x5D6` (a
  non-bulk organic SET of either brackets a code-path-writer hunt) and the
  statically-resolved `0x370` (writer pinned: the `doman` variant P1[15] Usha
  self-latch - the autosnap here is a play-order confirmation of the known
  writer, not a writer hunt)),
  a first nonzero battle-id staging byte (which would settle
  the open "does any retail battle write `DAT_8007B7FC`?" question), a
  first-run `0x400` status set (below), or a first-per-slot arts-input press
  (an arts-command-input-open bracket on whatever card the volunteer plays) -
  capped at `LEGAIA_SNAP_MAX`, so every
  volunteer run grows the mid-beat state library for free (`LEGAIA_AUTOSNAP=0`
  to disable).
  Character-progression cells beyond level/spell are diffed too: per-roster-slot
  cumulative **`xp`** (record `+0x0`; the per-battle grant the level byte only
  shows at a threshold) and **`equip`** bytes (`+0x196..0x19D`, one row per
  changed equip slot), plus persistent **`counter`** cells on change (fishing
  points `0x8008444C`, casino coins `0x800845A4`, Point Card `0x800845B4`) -
  live validation for the loot/level/equip/minigame table RE on any run.
  While a battle scene is active a **battle-detail stream** diffs each
  battle-actor slot (pointer table `0x801C9370`, 0..2 party / 3..7 monsters):
  a **`status`** row on each `+0x16E` mechanical-status-word change (Venom /
  Toxic / Stone / Rot / AI-delegation / Curse timelines; a first-run raise of
  the **`0x400` guard-disable bit** auto-snapshots - the exact before/after
  bracket the open applier hunt needs), an **`hp`** row on each `+0x14C`
  current-HP change (a per-hit damage/heal/DoT timeline; note carries max HP),
  and an **`aq`** row on each change of a *party* actor's action-parameter
  queue window (`+0x1DF..+0x1F2`, slots 0..2; note = the full 20-byte window
  hex). Arts inputs land in that window as raw direction bytes `0x0C..0x0F`
  and a commit rewrites it into starter form (`0x19` art starter / `0x1A`
  Super-Art special starter), so any Super Art the player performs hands back
  its committed queue bytes - the byte-exact `replace`-string validation the
  Super-Art capture batch otherwise needs dedicated sessions for
  ([super-art-queue-capture.md](../super-art-queue-capture.md)).
  Baselines drop on battle exit so cross-fight pointer reuse can't fake rows.
  On the kingdom overworld scenes (`mapNN`, field mode) a **`wmcam`** row
  captures the walk-view camera tuple - rotation trio `0x8007B790/92/94`,
  projection H `0x8007B6F4`, eye-space TR trio `0x800840B8/BC/C0`, view-mode
  flag `0x801F2B94` - once on entry, then on any change (min 10-frame gap, so
  a held zoom logs a ~6/s trajectory). The retail pitch/TR zoom dynamics are
  pinned at only two save-state anchors
  ([world-map.md](../../subsystems/world-map.md) walk-view camera); any volunteer
  zoom/rotate fills in the path between them. A **`dt`** row logs the
  scratchpad frame-step byte `0x1F800393` (the multiplier every dt-scaled
  timer/animation consumes: world-map CLUT cadence, fishing tension,
  battle-action waits) - one baseline row per run, then whenever a new value
  holds 30 consecutive frames (so unstable load-time pacing can't chatter).
  Toggles: `LEGAIA_TRACE_POS`/`_BGM`/`_INPUT`/`_BATTLE` (`0` = off).
  **Regression self-test** (run after ANY edit to the poll probe or
  `lib/probe/*`, before volunteer handoff): `bash
  scripts/pcsx-redux/run_state_poll_selftest.sh` - a wrapper lua
  (`autorun_state_poll_selftest.lua`) `dofile()`s the real probe on a field
  save state and pokes every watched RAM cell (Lua pokes bypass the CPU),
  walks via pad override for organic `pos` rows, then loads a battle state
  mid-run (exercising the battle-entry latch + bulk-load tagging; the full
  state load also wipes every field-phase poke) and pokes the battle-actor
  streams. `check_state_poll_selftest.py` then asserts every CSV stream and
  every autosnap trigger fired (target-flag snap redirected to the
  retail-unused flag 4001 via `LEGAIA_SNAP_FLAGS`). A couple of minutes end
  to end, no human at the pad; a silently broken stream otherwise costs a
  volunteer's whole playthrough.
- **Tier 2 - `autorun_flag_firehose.lua` (slow, interpreter+debugger, ~10 fps):** exec-breakpoints on `FUN_8003CE08`/`_CE34` capture the writer `ra` for the specific flags Tier 1 fingered. Run in short targeted bursts, not a full playthrough.
- **Tier 2 provenance - `autorun_flag_reader_watch.lua` (slow, interpreter+debugger):**
  the full story-flag provenance probe. Arms all THREE flag helpers
  **unfiltered** - `FUN_8003CE64` (TEST -> reader `ra`) plus
  `FUN_8003CE08`/`_CE34` (SET/CLEAR -> writer `ra`, the firehose merged in) -
  deduped per `(kind, flag, ra)` with count-suppressed rows, so one
  interpreter trek banks reader+writer provenance for EVERY flag the segment
  touches, answering questions not yet asked. (The static census cannot
  backstop runtime reads: its bytecode walker desyncs in dialogue-heavy MANs,
  so "zero TEST sites" is not proof of no reader - see
  `flag_test_bytescan` in `crates/engine-field/src/man_field_scripts/`.)
  `LEGAIA_FLAG` takes a **comma list** of target flags; targets additionally
  get a per-byte read-watch (inlined readers that bypass the helper),
  prioritized call-context detail, and a **first-hit auto-snapshot**. Every
  row carries mode/scene plus the player tile (`note` column, field mode).
  New-scene auto-snapshots bank a state at the mouth of each area reached so
  a follow-up run resumes adjacent instead of replaying the trek, and
  `manifest.txt` records the config + source sstate (the resume/provenance
  chain between runs). Two further streams ride the same session:
  a **write-watch allowlist** (`LEGAIA_WATCH_WRITES="0xADDR:width[:name],..."`,
  default the battle-id staging byte + formation table - the firehose's two
  watches, so this probe supersedes it) whose `write` rows carry the writer
  `pc`/`ra`, the pre-store value at the hit, and the committed value re-read
  at the vsync drain (the bp fires mid-store, so hit-time reads are stale);
  and a **VRAM upload log** - exec-bps on the libgpu writers LoadImage
  `FUN_800583C8` / MoveImage `FUN_80058490` emitting `vram`/`vrammove` rows
  with the rect + uploader `ra`, deduped per `(ra, rect)`, giving
  texture/CLUT upload provenance for every scene crossed. The VRAM bps
  **auto-disarm** while the game-mode byte sits in the STR/FMV modes
  (`0x1A`/`0x1B`) and re-arm on the next field frame - a hot LoadImage
  exec-bp during XA/FMV streaming segfaults the emulator. Each fight also
  emits one **`battle` identity row** once the battle scene is active
  (committed formation ids + entry mode + the **last field tile** before
  the mode left field = the encounter's spawn spot; lone-formation fights
  auto-snapshot as boss-shaped) - the committed-value complement to the
  `form` watched write, whose `ra` is the encounter-provenance deliverable.
  **Overlay residency** rides along too: a 512-byte FNV-1a checksum of each
  runtime overlay slot (A `0x801CE818`, B `0x801F69D8` - the bases in
  `crates/asset/data/static-overlays.toml`), re-taken on scene/mode changes
  plus a slow heartbeat, emitted as `overlay` rows on change. The
  field/menu/battle/cutscene/minigame overlays all VA-alias slot A, so a
  bare overlay-region address is ambiguous; the checksum names the sibling
  resident when each hit fired (`LEGAIA_TRACE_OVERLAY=0` off).
  And **field-VM script-PC capture**: when a flag helper's caller is
  overlay-resident, the probe scans the saved registers for a pointer whose
  bytes decode as the very flag op being executed (class nibble + operand
  == `a0` - self-validating across every sibling's VM copy and call site;
  at the primary flag-op cluster `s0` = the opcode VA and `s8` = the
  dispatcher's `pc_offset`, see
  [`script-vm.md`](../../subsystems/script-vm.md)). Hits gain `vm=`/`vmo=`
  note tokens - the exact script-buffer VA and byte offset of the bytecode
  op - joining runtime provenance to MAN offsets, the ground truth the
  static census cannot give where its opcode walker desyncs.
  Toggles: `LEGAIA_ALL_TESTS`/`LEGAIA_WRITERS`/`LEGAIA_DIRECT_READ`/
  `LEGAIA_AUTOSNAP`/`LEGAIA_TRACE_VRAM` (`0` = off),
  `LEGAIA_WATCH_WRITES=off`.

**Core contract (dynarec vs interpreter).** Lua breakpoints fire ONLY under
`-interpreter -debugger`; the recompiler runs them past silently. The
separation is enforced in three layers so a mismatch can't produce silent
garbage: (1) `run_probe.sh` forces the core explicitly in both directions
(`--fast` passes `-dynarec` because the persisted `pcsx.json` otherwise wins;
the default passes `-interpreter -debugger`) and **exports `LEGAIA_CORE`**;
(2) the breakpoint probes (`autorun_flag_reader_watch.lua`,
`autorun_flag_firehose.lua`) **hard-refuse to arm** when `LEGAIA_CORE=dynarec`
or `interpreter-nodebug`,
and the poll tier logs an advisory when launched on the interpreter (works,
just ~10x slow); (3) for hand launches with no `LEGAIA_CORE`, the provenance
probe runs a **liveness canary** - with the unfiltered TEST bp armed,
field-mode gate tests fire every frame, so a long post-arm silence triggers
loud repeating "BPs are dead, relaunch without --fast" warnings. Every run's
`manifest.txt` records the core it actually ran on.

A third mode, **`--timing`**, runs the interpreter with the debugger hook
OFF (`-interpreter -no-debugger` - the explicit `-no-debugger` matters, since
omitting the flag falls back to the persisted `pcsx.json` value): the
interpreter's guest-visible cycle accounting at much better host speed than
the default core. Lua breakpoints do not fire, so it is for poll-only
probes - specifically for testing whether a repro is **timing-sensitive
across CPU cores** (a bug that reproduces under the loose dynarec cycle
accounting but not under the interpreter, or vice versa, is racing an
emulated-timing window). Exports `LEGAIA_CORE=interpreter-nodebug`; mutually
exclusive with `--fast`.

The flag window is capped at `0x200` bytes (idx `0..4095`) deliberately: the char-record slot-3 tail ends exactly at the flag base and the item inventory begins exactly `0x200` above it, so `0x200` is the largest window that is pure story-flag bytes with no overlap onto volatile record/inventory cells. Widening re-introduces inventory double-counting.

**Version guard (`lib/probe/version.lua`).** Every probe hard-codes
USA-`SCUS_942.54` addresses; a JP/EU/PAL or wrong-revision disc would arm on
the wrong code and log silent garbage. Both the poll tier and the firehose
call `version.check()`, which fingerprints 6 always-resident code words at
each of `0x8003CE08`/`_CE34`/`_CE64`. Residency is gated on the fingerprinted
*code* being loaded (not merely an anchor string, which lands during boot
before `.text`), so it never latches on the all-zero partial-load window.
Modes: **locked** (`USA_FINGERPRINT` set - the shipped default; mismatch =
hard refusal), **unlocked** (empty - warns but still fail-closes on a
non-Legaia anchor), **record** (`LEGAIA_FP_RECORD=1` - prints the fingerprint
and refuses to arm, for relocking after a rebuild). The volunteer-facing
runbook is [`scripts/pcsx-redux/COMMUNITY-CAPTURE.md`](../../../scripts/pcsx-redux/COMMUNITY-CAPTURE.md).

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

**Offline analysis (`analyze_state_poll.py`).** A `state_poll.csv` is a raw
per-frame event log; `scripts/pcsx-redux/analyze_state_poll.py <csv-or-dir>`
turns it into the timelines a reverse-engineer actually reads: a **scene
timeline** (contiguous occupancy windows), **battle windows** (the frames the
game-mode byte sat in the battle-orbit modes `0x14`/`0x15`) annotated with the
per-fight **`battle` identity rows** (formation ids, with a `*` on lone-enemy
fights = the likely bosses), a **story-flag census** that separates one-off
story beats from the bulk flag dumps a
save-load / scene-init writes in a single frame (any tick flipping `>= 20`
flags **or** carrying the probe's `note=bulkload` tag is treated as a load
frame and reported separately, not as a beat), and the item / gold / party
change lists. Each story-flag beat is annotated with the **player tile** it
fired at (joined from the `pos` stream, scene-scoped) and a **known-flag
label** - a sticky beat with no label is surfaced as a `[lead]` (a candidate
unmapped gate; extend the label map with `--labels FILE`). Extra sections cover
the **BGM timeline**, **picker choices**, **auto-snapshots**, **XP grants +
equipment changes**, the **counters** (fishing points / casino coins / Point
Card), the **FMV triggers** (fmv-id changes joined to the firing scene -
the live confirmation column for the disc-mined trigger corpus), the
**battle status timeline** (each `+0x16E` word decoded to its named
bits, with any raise of the open `0x400` guard-disable bit called out as a
report-this lead), the **arts commits** (aq-stream rows whose queue window is
in starter form, Super Arts flagged for tail-matching against
`crates/art/src/super_art.rs`), and (opt-in) the per-scene **walk track**, raw
**input edges**, and the per-hit **HP timeline**. `--json` emits the same structure
for downstream tooling; `--only scenes,battles,flags,status,counters,...`
selects sections. The
analysis functions are pure and importable, exercised by
`test_analyze_state_poll.py` on synthetic rows (`python3
scripts/pcsx-redux/test_analyze_state_poll.py`, no capture or disc needed).

**Offline analysis (`analyze_reader_watch.py`).** The provenance probe's
sibling: `scripts/pcsx-redux/analyze_reader_watch.py <csv>` aggregates a
`flag_reader_watch.csv` into per-flag **site tables** - each distinct
`(kind, flag, pc, ra)` with its count (exact inside the unsuppressed prefix,
`>=N` past it), first tick/scene, and tiles - and **labels every site against
the already-cataloged functions** (the flag helpers, the field-VM op-`0x70`
TEST handler return `0x801E35E8`, the walk-on tile-trigger dispatch
`0x801D218C` and its `FUN_8003BDE0` gate-bit reads, the bulk `lbu;sb`
save-scan memcpy). Anything uncataloged prints `[NEW]` with a coarse region
(SCUS-resident vs overlay + the containment-attribution pointer), so a new
reader/writer function is visible at a glance. `byteread` sites carry a
reminder that the byte holds 8 flags (verify the mask at `pc`). Watched
writes get their own section (name, writer sites, pre/committed values), as
do VRAM uploads (per-uploader rect lists, with single-row narrow rects
tagged `[CLUT?]` and `y>=448` rects `[CLUT-region]`) and battles (one line
per fight, boss-shaped lone formations starred). `--only
targets|background|writes|vram|battles|snaps`, `--labels FILE` (`0xADDR
text` lines), `--json`.

Two capabilities make it a cumulative database rather than a per-run report.
**Cross-run merge**: pass several csvs or run *directories* (scanned
recursively) and the sites union - counts sum per run, every site lists the
runs that saw it, and `--merged-out FILE` persists the merged JSON. Each
trek permanently grows one provenance map instead of answering one
question. **Overlay-residency attribution**: the probe's `overlay` rows
carry per-slot checksums; the committed
[`overlay-map.txt`](../../../scripts/pcsx-redux/overlay-map.txt) (FNV-1a32 of
each raw overlay's first 512 as-loaded bytes - derived checksums only, no
Sony bytes, same policy class as the TOML's sha256 fingerprints; regenerate
with `--gen-overlay-map <extracted-dir>` after a static-overlays.toml
change) resolves them to labels, so every overlay-region hit prints
`resident=[menu (PROT 899 ...)]` - the VA-alias disambiguation, with no manual `attribute_overlay_hits.py` pass. An unmapped
checksum degrades visibly (`csum:XXXXXXXX?`). `--overlay-map FILE`
overrides the committed map.
Pure functions, exercised by `test_analyze_reader_watch.py` on synthetic rows.
