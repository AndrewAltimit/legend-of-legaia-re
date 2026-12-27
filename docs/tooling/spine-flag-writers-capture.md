# Capturing the chapter-1 spine story-flag writers

Three chapter-1 story-progression writes happen in RAM overlays that are not
imported into Ghidra, so static analysis cannot find the code that performs
them. In this procedure a person plays forward from a save while a probe watches
all three at once and logs the return address (`ra`) of each write:

| Target | What it controls | Watch method |
|---|---|---|
| `DAT_8007b7fc = 0x4B` | Zeto battle-id (disproved, see the correction below) | Write-watch `0x8007b7fc`, width 1 |
| system flag `0x142` | the step after the Caruban fight in rikuroa | Exec-bp `0x8003CE08`, `a0 == 322` |
| system flag `0x482` | Drake mist walls | Exec-bp `0x8003CE08`, `a0 == 1154` |

> **Correction: Zeto does not use `DAT_8007b7fc`.** A run that logged every write
> from `chapter2_garmel_pre_zeto` (interpreter, this same write-watch at width 1
> **and** width 4) recorded nothing in three reproducible Zeto fights.
> Zeto (`0x4B`, name confirmed from the bytes in PROT 867) fights in scene
> **`garmel`**, and its formation `[0x4B,0,0,0]` is installed by `FUN_801DA51C`
> from the record at `actor[+0x94]`. The battle-id value `DAT_8007b7fc`
> reads `0` everywhere and may be unused. The references to `jou` below are out
> of date. The **flag** targets (`0x142` / `0x482` / `549`) are not affected, and
> this page still applies to them. Full detail:
> [`formats/encounter.md`](../formats/encounter.md#scripted-battle-id-path-fun_8005567c).

The probe is
[`autorun_spine_flag_writers.lua`](../../scripts/pcsx-redux/autorun_spine_flag_writers.lua).
It installs a plain Vsync listener that **never exits on its own**, because a
person controls the session. It turns on the watches once the game is in field
mode, and writes every hit to a CSV.

> **Find the scene first with a fast run.** These exec-bp watches only work in the
> interpreter (~10 fps). Before a targeted session, a `--fast` dynarec run of
> [`autorun_state_poll.lua`](../../scripts/pcsx-redux/autorun_state_poll.lua)
> (the [two-tier model](pcsx-redux-automation.md#fast-whole-playthrough-capture-two-tier-model))
> logs *which scene* each flag changes in at full speed. Then run the exec-bp
> probe in that scene to get the writer's `ra`. Both probes share the USA-build
> version guard (`lib/probe/version.lua`).

## Derived watch addresses

Flag-bank geometry (SCUS-resident): base `0x80085758`,
`byte = base + (idx >> 3)`, `mask = 0x80 >> (idx & 7)`.

| Flag | idx (dec) | Bank byte | Mask | Fallback Write-watch |
|---|---|---|---|---|
| `0x142` (after Caruban) | 322 | `0x80085780` | `0x20` | byte `0x80085780` bit `0x20` |
| `0x482` (mist walls) | 1154 | `0x800857E8` | `0x20` | byte `0x800857E8` bit `0x20` |

The exec breakpoint is preferred. It identifies both the flag and the writer's
`ra`, which a byte watch cannot do because eight flags share one byte.
Set `LEGAIA_FLAG_FALLBACK=1` to turn on the byte watches as well, in case the
setter breakpoint misses a flag write (then decode the `ra` by hand).
The Zeto byte watch is width 1; if it never fires, set `LEGAIA_ZETO_WIDTH=4` to
widen it to the full word.

## Which emulator

**PCSX-Redux**, not mednafen. These are live watchpoints, which need the
interpreter + debugger. `run_probe.sh` sets `-interpreter -debugger` by default;
**do not** pass `--fast` - Lua breakpoints do not fire under the recompiler.

## Which save to load for each story step

The chapter-1 ladder card `saves/library/cards/playthrough-ladder-pro00-14.mcr`
holds 15 active slots (PRO-00..14, blocks 1..15). Story-flag state was read
directly from each SC block's bitmap (block offset `0x14C0`, mirroring RAM
`0x80085600`). Load the slot nearest the story step you want, then play forward:

| Story step / write | Load save | Why | Fallback |
|---|---|---|---|
| Zeto write (`0x8007b7fc=0x4B`) | **PRO-01** | keikoku + dolk done, Zeto not beaten; the closest slot before the trigger | PRO-05 |
| flag `0x142` (after Caruban) | **PRO-00** | no flags set yet; play through Mt. Rikuroa until Caruban is beaten | - |
| flag `0x482` (mist walls) | (not on this card) | `0x482` is unset in all 15 slots; no catalogued save reaches it | see note below |

Load saves **by name** on the in-game load screen, never by block position: the
card's physical block order does not follow the PRO numbering (verify with
`save-tool saves <card>`; e.g. PRO-01 sits mid-card, after PRO-03/04/05).

PRO-00 alone is also a good start for a run past the Caruban fight (`0x142`).

**Mist walls.** Flag `0x482` is unset in every slot of this card, and in every
other state in the library. No two saves on this card are before and after the
change, so you have to keep the watch on and play *past* Zeto to the Drake
mist-wall story event, or find a card that is closer to it. This is the only
target that needs a long stretch of new play. The other two are a short walk from
their load slot.

## Logging every flag write

[`autorun_flag_firehose.lua`](../../scripts/pcsx-redux/autorun_flag_firehose.lua)
is not limited to the three spine targets. It logs **every** story-flag SET (`FUN_8003CE08`) and CLEAR (`FUN_8003CE34`)
with the writer `ra`, every battle-id staging write (`0x8007B7FC`), and every
scene-name / game-mode transition as one timeline in one CSV
(`flag_firehose.csv`: `tick,kind,value,pc,ra,mode,scene,count`). To limit its
size, repeats are thinned out: the first 8 of each `(kind,flag,ra)` are logged,
then every 64th with a running count. A long session stays in the hundreds of KB.
Use it for any session longer than one story step, because it records who writes
every flag along the way and nothing has to be captured again. It is started in
the same way, needs the same emulator settings, and its rows are matched to
overlays with the same script, `attribute_overlay_hits.py`.

## Results

- **Flag `0x142`: caught, then confirmed in the script data.** It is set after
  the **Caruban fight in rikuroa** (the name "dolk clear" was wrong), with
  `ra 0x801E3598`, which is in the field-VM dispatcher's own `0x5x` SET arm. The
  script bytes are `51 42` in the scene's **streaming variant MAN** (PROT
  `0157_rikuroa`), in the post-victory record `P2[50]`, which sets the flag that
  stops it from running again. `P1[10..12]` of the same MAN have the same op, but
  those records belong to a developer flag menu and not to this story step
  ([script-vm.md](../subsystems/script-vm/flag-bank.md#a-second-script-byte-carrier-the-streaming-variant-man)).
  The states before and after it are catalogued as `rikuroa_pre_caruban` /
  `rikuroa_post_caruban`.
- **What writes story flags (from the captures).** In every chapter-1
  scene played, only the `0x5x`/`0x6x` script ops write story flags. The other
  callers of the setter are engine systems that use low indices (`0`/`3` entity
  state-machine staging, `0x35` battle-end victory in `FUN_8004E568`,
  `0xB`/`0xC`/`0x18` interaction locks, `0xE` dispatcher spawn ops).
- **Matching a caller to code:** the static field-overlay image is wrong at the
  writer addresses (over-read/alias). Disassemble the **bytes that are in RAM in a
  save state of the same mode**, and not a static overlay dump.
- **Flag `0x1BE`:** a search of all the script data found its writer. It is set
  once on arrival at Jeremi (scene `geremi`), and was never a gate for Zeto.
- **Flag `0x482` (Drake mist walls):** still to be captured. Every match for it
  in the script data is SJIS text decoded as script by mistake (each class was
  checked by hand; the search now marks whether each match decodes cleanly,
  `GFlagSite::clean`). It is set by a direct code path. To catch it, keep a
  write-watch on through the Drake revival event after Zeto, starting from
  `chapter2_garmel_pre_zeto`.
- **`DAT_8007B7FC` battle-id write:** disproved in a live run (see the correction
  above) and no longer a target.
- **Flag `549` (`0x225`):** found in the script data. `town01` `P2[3]` sets it
  with `52 25` at body `+0x3`
  ([flag writers](../subsystems/script-vm/flag-writers.md)).

## Running the probe

Run it under `timeout --kill-after`. The probe never exits on its own, so the
emulator would otherwise stay open.

The normal way is to start from a memory-card save. Configure PCSX-Redux to use the ladder
`.mcr` as memory card 1 (persisted in its GUI settings, or copied into the
emulator's memcards dir before launch), then cold-boot and load the slot from
the in-game load screen:

```bash
LEGAIA_NO_SSTATE=1 \
xvfb-run -a timeout --kill-after=15s 1800s \
bash scripts/pcsx-redux/run_probe.sh \
    --lua scripts/pcsx-redux/autorun_spine_flag_writers.lua
```

(Drop `xvfb-run -a` if you want to see the window and drive it yourself; the
`timeout` window should comfortably cover the play session - raise `1800s` for a
long forward run.)

You can also start from a save state. If you already have a `.sstate` near a story
step, leave out `LEGAIA_NO_SSTATE` and point `LEGAIA_SSTATE` at it:

```bash
LEGAIA_SSTATE=/path/to/pre-zeto.sstate \
xvfb-run -a timeout --kill-after=15s 900s \
bash scripts/pcsx-redux/run_probe.sh \
    --lua scripts/pcsx-redux/autorun_spine_flag_writers.lua
```

## Order of story steps in one full session

With PRO-00 loaded (or the closest slot for each step), the flags are set in
story order, so one session can catch several:

1. **keikoku** - walk through Kikoku Cliff (sets `0x193`, which is not watched but
   shows that you are on the spine).
2. **rikuroa (Caruban trigger)** - enter Mt. Rikuroa; Caruban is `0x142`-gated.
      (The `zeto_battle_id` watch on `DAT_8007b7fc` records nothing, as the
   correction above explains. How Caruban's own formation is installed has not
   been captured, and is worth checking with `autorun_flag_firehose.lua`.)
3. **Caruban victory** - win the fight; the post-victory record `P2[50]` sets
      `0x142` (the write that `autorun_flag_firehose.lua` caught), and the
   `flag_0x142_dolk_clear` row fires (the label keeps an old, wrong name).
4. **mist-wall event** - continue to the Drake mist-wall story event; the
      `flag_0x482_mist_walls` row fires (this needs a long stretch of new play; see
   "Mist walls" above).

## Reading a hit

Output lands under `captures/spine_flag_writers/<run-ts>/`:

- `spine_flag_writers.csv` - one row per hit: `tick,label,addr,pc,ra,value`.
- `spine_flag_writers.detail.txt` - call-context (GPRs + code + stack) for the
  first N hits of each label (`LEGAIA_MAX_DETAIL`, default 8).

A **caught** write is a CSV row whose `ra` column is **non-zero**. That value is
the writer's return address:

- `zeto_battle_id` - `value` should read `75` (`0x4B`); `pc` is the store site
  and `ra` its caller.
- `flag_0x142_dolk_clear` / `flag_0x482_mist_walls` - `pc` is the setter
  `0x8003CE08`, `value` is the flag index (`322` / `1154`), and `ra` is the
    game code that called the setter. Run `attribute_overlay_hits.py` on that `ra`
  to find the overlay that contains it.

The `[spine] HIT ...` lines in `pcsx.log` repeat each CSV row as it is written, so
you can follow the session without opening the CSV.

## Save a state before and after each story step

The states `rikuroa_pre_caruban` and `rikuroa_post_caruban` are before and after
flag `0x142`, but they were saved on a patched disc. No catalogued states are
directly before and after flag `0x482`, so a session is a chance to add them. At
each step (before and after the Caruban fight, before and after the mist-wall
event), save a PCSX-Redux state, then
fingerprint and catalogue it:

```bash
scripts/manage-states.py fingerprint     # compute the RAM fingerprint
scripts/manage-states.py library         # confirm it's backed up + catalogued
```

Load states by **fingerprint**, not slot number (slots get overwritten). The new
states are useful even if the watches catch nothing.
