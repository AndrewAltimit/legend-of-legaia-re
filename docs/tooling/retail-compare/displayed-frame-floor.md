# The displayed frame: evidence in the RAM

Part of the [retail comparison corpus](../retail-compare.md): the values in a battle state's RAM that fix the pose of the frame on screen.

The screen shows the pass two before the RAM's
([the displayed frame](displayed-frame.md)), and no word of the state holds that
pass directly. Four things in the RAM still constrain it:

| Evidence | What it gives |
|---|---|
| The ordering table of the pass between | The camera its floor was drawn under |
| The camera's walker tasks | Earlier poses of the camera ([walker tasks](displayed-frame.md#the-walker-tasks-name-the-root)) |
| The actors' history rings | Earlier positions, cursors and clips |
| The increments left in a tween table | When the table was armed |

<a id="the-older-tables-floor"></a>

## Floor of the older ordering table

The state holds two finished ordering tables, each named by its display record
(`0x8007BF30 + n * 0x74`, `+0x70`): the RAM's own pass, and the pass before it.
The battle floor is static ground, so a table's floor quads record the camera
they were drawn under.

The corners can be recomputed exactly, because they come from whole numbers. The
grid pass folds the stored focus' low nine bits into the eye trio through `MVMVA`
(`FUN_80026F50`, `0x80027064..0x80027110`) and hands grid-local corners to
`RTPT`, with their `VY` at `-1` left of the grid's centre line
([the grid follows the focus](../../subsystems/battle-stage-camera/background.md#the-grid-follows-the-focus)).
`camera_pool::floor_hits` runs that calculation for a candidate pose and counts
the table's on-screen corners that it reproduces. With the words the table was
drawn with, every corner matches: about 1600 of 1600 on the RAM's own table, on
every battle state with a floor but one. With any of the fold's three words one
unit off, at least one corner in twenty is missed.

The test has two limits. It cannot separate an eye word from a focus word that
moves the view in the same way, and it gives nothing about the focus height,
which the grid does not use.

<a id="a-word-landed-inside-the-lag"></a>

## Words that reached their endpoint inside the lag

The walker tasks give every displayed camera word except one that an intervening
pass landed on its endpoint
([the walker tasks](displayed-frame.md#the-walker-tasks-name-the-root)). For such a
word the arms admit a few values. Each value is walked on, by the chain's own
tasks, to the pass before the RAM's, and only those that reproduce the older
table's floor are kept (`walker_tasks::stand_open_words_on_floor`).

**Landed on the RAM's own pass.** One value is left.
`cort_evil_seru_magic_mid_cast`'s focus x, admitted on `60..=62`, stands on `62`
(`21` differing pixels, against `4317` on the middle).

**Landed on the pass before the RAM's.** The floor is the same whichever value the
word came from, so it does not decide. Two rules are used:

- In the magic band (`0x28..=0x2E`) and the capture band (`0x70`) the replay walks the same framings onto the same endpoints, so its last step onto the endpoint gives the value (`LEGAIA_BATTLE_CAM_OPEN_WORDS`, `camera_align::pick_open_words`).
- Elsewhere the word is placed one unit off its endpoint. Five of nine stills hold it there.

| Still, magic or capture band | Word | Value | Differing pixels |
|---|---|---|---|
| `battle_balden_devil_pump_multi_cutter_mid_cast` | focus z | `513` | `3` |
| `battle_deene_ironman_jagged_earth_mid_cast` | focus x | `-767` | `34` |
| `battle_tunnelb_nova_scythe_wind_mid_cast` | focus x | `-785` | `1` |

The four stills that the one-unit rule gets wrong are
`battle_retona_hells_rat_strike`, `battle_map02_high_gomboo_strike`,
`battle_geremi_kabuki_rat_strike` and `rim_elm_gimard_victory`. Nothing found in
the RAM separates the two groups: `battle_chitei2_gilium_strike` and Kabuki Rat
walk TR z between the same endpoints at the same step, and stand one unit and
three units short.

A chain whose pose reproduces the floor to the last corner is correct whatever
armed its shots, so the image child uses it directly
(`RetailBattle::displayed_cam_proven`). An example is a results table re-armed
every pass (`noa_levelup_banner`, TR `(949, 1844)`, `95` differing pixels).

Grade `disassembly` for the grid and the builder, `capture` for the two rules.

<a id="a-table-built-once"></a>

## Tables armed only once

A framing re-armed every pass leaves increment `0` on a word already on its
endpoint (`ceil(|gap| / d)`, `0x801D8438..0x801D8474`). A table that still carries
an increment for a word that the older floor shows landed has therefore not been
armed since. It is walked back on its own increments and not on the re-arm's
widening share (`camera_align::table_holds_a_landed_word`).

Where the pool keeps the task that such a table was armed over, the same
increments date it (`walker_tasks::once_built_pose`). Each angle set out from
where that task left it, and each eye word set out no further short of that
task's endpoint than its slowest angle had vsyncs to run.

Example: on `battle_taiku_thermo_void_accessories_mid_cast` the pitch, `4064` to
`3936` on `-1`, had landed a pass back, so the table is at least `132` vsyncs old.
TR z, `1647` on `-7` from a task one vsync short of `2380` on `-192`, makes it at
most that. The frame on screen stood on pitch `3940`, TR z `1703`, with every
pixel identical.

<a id="the-strikers-heading"></a>

## Heading of the striker

An actor keeps rings of its position, cursor and clip, but not of its heading.
The camera's tasks hold the heading instead. Every pass of the strike loop `0x1E`
arms case 7 on yaw `ctx[+0x6DA] + 0x900 - heading`, half a turn off on an odd
style, and re-faces the attacker after it (`0x801E36E8`,
`0x801E36F0..0x801E371C`). A task's yaw endpoint therefore contains the heading
that the pass before it stored and drew, once the counter is taken back by the
prologue's drift, `max(1, 4 * step / 3)` a pass
(`walker_tasks::strike_heading_back`). `battle_jou_party_gala_chain_mid`'s Gala
reads `157` in the RAM and `130` a lag back, where a sweep of his heading peaks.

The image child uses this heading for the striker, party seat or monster:

| Still | Differing pixels |
|---|---|
| `battle_dohaty_nova_v2_strike` (`1321` for the RAM's `1328`) | `3` |
| `battle_jagaroom_van_saryu_strike` | `2` |
| `battle_ropeway_party_gala_flying_knee_mid` | `41` |

A turn of more than `0x80` between two passes belongs to another state's arm, and
keeps the ring rules ([the walk's heading](battle-walks.md)). Grade `disassembly`
for the rule, `capture` for the sweeps.

<a id="rings-that-stand-still"></a>
<a id="make-way-rings"></a>

## Actors whose state changed inside the lag

| Case | Rule | Still |
|---|---|---|
| A make-way step that ended inside the lag | The countdown `ctx[+0x6D6]` is spent in the RAM, but the bystanders still moved between the screen and it. Through the melee states the position ring alone identifies them ([a walk-in's bystanders](divergence-field.md)) | `battle_nilboa_aluru_v2_strike`, `7` differing pixels |
| A body under Stone or Numb, on its idle | Its tick leaves ahead of the history push (`j 0x800480B0` behind `0x80047640`), so its rings hold the passes before the freeze. The cursor and the position on screen are the RAM's own | `zora_glare_petrify_post`, `battle_korb2_warhalf_strike` |
| A dimmed body that has been released | Its lanes ease home by `8` a vsync with no blend left, so they are walked back like a draining flash's | `gaza2_card_battle_init`, identical |
| A win pose | It is a one-shot that no seed placed. It starts on the victory sequence's commit and plays through the results hold, so the child seats its cursor as it does an idle's | `battle_jou_gala_finisher_hold_retail`, `1` differing pixel |

<a id="is-it-the-camera"></a>

## Testing for a camera cause

[`scripts/ci/still-camera-fit.py`](../../../scripts/ci/still-camera-fit.py) tests
whether one still's loss comes from its camera. It runs the image child again
under `LEGAIA_DIAG_BATTLE_CAM_NUDGE=pitch,yaw,tx,ty,tz,fx,fy,fz`, which moves the
drawn pose by whole units after every seat, and searches for the pose with the
lowest colour error. If the loss falls to a handful of pixels at one offset, the
cause is the camera and the offset gives the pose. If it barely moves, the cause
is something else. The script is a probe only: a fitted pose is not used as a
seat.

```bash
LEGAIA_RC_CHILD_LOG=1 scripts/ci/retail-compare.py --images --fresh --filter =LABEL --out RUN
scripts/ci/still-camera-fit.py RUN LABEL
```
