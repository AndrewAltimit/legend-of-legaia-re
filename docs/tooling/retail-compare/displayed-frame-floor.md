# The displayed frame: what the RAM proves

Part of the [retail comparison corpus](../retail-compare.md): the RAM evidence that places a battle still's displayed pass without a guess.

The screen shows the pass two back of the RAM's
([a drive's frame](displayed-frame.md)), and no word of the state holds that
pass. Four things in the RAM still lead to it: the ordering table of the pass
between, the camera's walker tasks, the actors' history rings, and the
increments a tween table still carries.

## The older table's floor

The state holds two finished ordering tables, each named by its display record
(`0x8007BF30 + n * 0x74`, `+0x70`): the RAM's own pass, and the pass before it.
The battle floor is static ground, so a table's floor quads hold the camera
they were drawn under. Their corners come out of whole numbers only: the grid
pass folds the stored focus' low nine bits into the eye trio through `MVMVA`
(`FUN_80026F50`, `0x80027064..0x80027110`) and hands grid-local corners to
`RTPT`, their `VY` `-1` left of the grid's centre line
([the grid follows the focus](../../subsystems/battle-stage-camera/background.md#the-grid-follows-the-focus)).
`camera_pool::floor_hits` runs that and counts the table's on-screen corners it
lands on. Under the words the table was drawn with, every corner is held: about
1600 of 1600 on the RAM's own table, on every battle state with a floor but one. One unit off
any of the fold's three words drops at least one corner in twenty.

What a floor cannot part is an eye word from a focus word that moves the view
alike, and it says nothing of the focus height, which the grid never takes.

<a id="a-word-landed-inside-the-lag"></a>

## Words that reached their endpoint inside the lag

The walker tasks name every displayed word but one an intervening pass landed
on its endpoint ([the walker tasks](displayed-frame.md#the-walker-tasks-name-the-root)):
the arms admit a few values for it. Each is walked on, by the chain's own
tasks, to the pass before the RAM's, and only those whose floor is the older
table's stay (`walker_tasks::stand_open_words_on_floor`). A word the RAM's own
pass landed is left one value: `cort_evil_seru_magic_mid_cast`'s focus x, admitted
`60..=62`, stands on `62` (`21` differing pixels, `4317` on the middle).

A word the pass before the RAM's landed has the same floor whichever value it
came from. Two picks stand in there:

- In the magic band (`0x28..=0x2E`) and the capture band (`0x70`) the replay walks the same framings onto the
  same endpoints, so its last step onto the endpoint names one
  (`LEGAIA_BATTLE_CAM_OPEN_WORDS`, `camera_align::pick_open_words`):
  `battle_balden_devil_pump_multi_cutter_mid_cast`'s focus z `513` (`3` differing
  pixels), `battle_deene_ironman_jagged_earth_mid_cast`'s focus x `-767` (`34`),
  `battle_tunnelb_nova_scythe_wind_mid_cast`'s `-785` (`1`).
- Elsewhere the word stands one unit off its endpoint. Five of nine stills hold
  it there; `battle_retona_hells_rat_strike`, `battle_map02_high_gomboo_strike`,
  `battle_geremi_kabuki_rat_strike` and `rim_elm_gimard_victory` do not, and nothing
  found in the RAM parts them: `battle_chitei2_gilium_strike` and Kabuki Rat walk
  TR z between the same endpoints at the same step, one short and three.

A chain that leads onto the floor to the last corner is proven whatever armed
its shots, so the image child stands on it outright
(`RetailBattle::displayed_cam_proven`): a results table
re-armed every pass too (`noa_levelup_banner`, TR `(949, 1844)`, `95` differing pixels).
Grade `disassembly` for the grid and the builder, `capture` for the picks.

## A table built once

A framing re-armed every pass leaves increment `0` on a word already on its
endpoint (`ceil(|gap| / d)`, `0x801D8438..0x801D8474`). So a table that still
carries an increment for a word the older floor shows landed has not been armed
since: it walks its own increments, not the re-arm's widening share
(`camera_align::table_holds_a_landed_word`). Where the pool keeps the task it was
armed over, the same increments date it (`walker_tasks::once_built_pose`): each
angle set out from where that task left it, each eye word from no further short
of that task's endpoint than its slowest angle had vsyncs to run.
`battle_taiku_thermo_void_accessories_mid_cast`: pitch `4064` to `3936` on `-1` was
landed a pass back, so the table is at least `132` vsyncs old, and TR z `1647` on
`-7` from a task one vsync short of `2380` on `-192` makes it at most that. The
frame on screen stood on pitch `3940`, TR z `1703`: every pixel identical.

## The striker's heading

An actor keeps rings of its position, cursor and clip, and none of its heading.
The camera does. Every pass of the strike loop `0x1E` arms case 7 on yaw
`ctx[+0x6DA] + 0x900 - heading`, half a turn off on an odd style, and re-faces
the attacker after it (`0x801E36E8`, `0x801E36F0..0x801E371C`). So a task's yaw
endpoint holds the heading the pass before it stored and drew, with the counter
taken back by the prologue's drift, `max(1, 4 * step / 3)` a pass
(`walker_tasks::strike_heading_back`). `battle_jou_party_gala_chain_mid`'s Gala
reads `157` in the RAM and `130` a lag back, where a sweep of his heading peaks.

The image child faces the striker by it, party seat or monster:
`battle_dohaty_nova_v2_strike` (`1321` for the RAM's `1328`) reads `3` differing pixels,
`battle_jagaroom_van_saryu_strike` `2`, `battle_ropeway_party_gala_flying_knee_mid` `41`.
A turn past `0x80` between two passes is another state's arm, and keeps the ring
rules ([the walk's heading](battle-walks.md)). Grade `disassembly` for the law,
`capture` for the sweeps.

<a id="rings-that-stand-still"></a>

## Make-way rings

- A make-way that ended inside the lag. The countdown `ctx[+0x6D6]` is spent in
  the RAM, and the bystanders still moved between the screen and it. Through the
  melee states the position ring alone says who ([a walk-in's
  bystanders](divergence-field.md)): `battle_nilboa_aluru_v2_strike` `7`
  differing pixels.
- A Stone or Numb body on its idle. Its tick leaves ahead of the history push
  (`j 0x800480B0` behind `0x80047640`), so its rings hold the passes before the
  freeze. The cursor and the pair on screen are the RAM's own
  (`zora_glare_petrify_post`, `battle_korb2_warhalf_strike`).
- **A dim let go.** Its lanes ease home by `8` a vsync with no blend left, so they
  are walked back like a draining flash's (`gaza2_card_battle_init`, identical).
- **A win pose.** A one-shot no seed placed: it starts on the victory sequence's
  commit and plays through the results hold, so the child seats its cursor as it
  does an idle's (`battle_jou_gala_finisher_hold_retail`, `1` differing pixel).

## Is it the camera?

[`scripts/ci/still-camera-fit.py`](../../../scripts/ci/still-camera-fit.py) answers
that for one still. It runs the image child again under
`LEGAIA_DIAG_BATTLE_CAM_NUDGE=pitch,yaw,tx,ty,tz,fx,fy,fz`, which moves the drawn
pose by whole units after every seat, and walks down the colour error. A still
whose loss falls to a handful at one nudge has a camera cause and the nudge names
the pose; one that barely moves has another. It is a probe: a fitted pose is never
a seat.

```bash
LEGAIA_RC_CHILD_LOG=1 scripts/ci/retail-compare.py --images --fresh --filter =LABEL --out RUN
scripts/ci/still-camera-fit.py RUN LABEL
```
