# Cast-sequence oracle: the pairing rule

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): how engine ticks pair with retail frames, and the flip on a wait end.

Frames pair on the action-SM clock, never on wall time:

1. **Segments.** Each side's rows fold into runs of one key. The key is the
   action state, except inside the slot-B module (`0x35` / `0x36`) and the
   capture module (`0x70`), where it is the module phase `ctx[+0x279]`. The
   module paces its own arms ([cast-module.md](../../subsystems/cast-module.md)),
   and which of the two band states an arm runs in is a separate observable:
   the report counts pairs whose states differ under one phase key.
2. **Alignment.** The two segment lists align by longest common subsequence
   on their keys. A state one side visits and the other skips leaves the rest
   aligned and shows up as a one-sided segment row.
3. **Display lag.** A retail grab shows the image two passes old
   ([Replayed casts](../retail-compare/battle-casts.md#replayed-casts)), counted in the
   flip routine's wait ends rather than in vsyncs or counter bumps
   ([below](#the-flip-on-a-wait-end)): the image up between two wait ends is
   the one built by the pass whose state stood up to the wait end before
   them. On an on-time step-`1` or step-`2` frame this is the row `2 * step`
   vsyncs earlier; a slow frame keeps its image up for every vsync it
   overran, and the grab on a late frame's bump still shows the image
   before. `horn_summon` enters module phase 9 on a seven-vsync step-`4`
   frame, and its close-up reaches the screen fourteen vsyncs later, not
   eight: the vsync rule scored the phase-8 shots still on screen against
   the engine's phase-9 close-up. A
   capture without the frame counter falls back to `2 * step` read off the
   grab's own row; with it, a grab of the pass ahead of the first row has no pair.
   A first row read inside a pass, between two of its draws, opens none: the word
   moves on the second row while the camera stands on that pass's pose already
   (`Side::opens_inside_a_pass`, and `_one_pass` for the step track).
   `garmel_vera_v2_heal` paired a pass late without it (`.964`, `.998` with). `--retail-lag <n>` fixes it instead. The engine renders the tick it
   just ran and takes no lag. On a cast whose close-up the engine already
   matches, `auto` scores those segments higher than a fixed lag of `0`, `2`,
   `6` or `10`; a re-score with `--score-only --retail-lag` repeats that check.
   A screen fade reads its own table
   ([retail-compare](../retail-compare/battle-effects.md#the-double-buffers-phase-is-a-draw-tick-phase)): where
   the grab's `fade_back` is `1` and the paired engine frame shows a fade
   (the recorder's `fade_level` above `0`), the pair is keyed one game frame
   back instead of two (`FADE_FRAMES_BACK`, the report's `fade_pairs`). A
   recording without the column keeps the two-pass law. A run of `fade_back`
   `1` rows that ends with no fade is the fade's end, not a younger one: the
   table being built no longer links the quad, and the pair stays on the
   scene's own pass (`fade_spent_at`). On the
   `battle_kor_spoon_strike` Zenoir film the summon's white rise scored `.44`
   under the law and `.80` at a fixed lag of `0`, which read like a display
   rule; the state's RAM says otherwise. Every vsync of the rise links the
   fade in the current table (`fade_back` `2`), and the flash-in's block on
   the first `0x34` row already holds delay `17` of its `20`: the actor ticks
   on its spawn pass, and the engine's fade stood one pass behind retail's
   until it did too (`spawn_screen_fade`).
4. **Offset.** A retail frame `k` vsyncs into its segment, measured on the
   [game clock](clock-and-waits.md#the-game-clock), pairs with the engine frame `k` ticks into
   the aligned segment, clamped to that segment's last tick. An engine arm
   that ends early is compared at its last frame for the rest of retail's
   arm, which is what a viewer would see. The offset runs from the key's first
   row, inside the frame whose pass moved the key, so on a step-`4` arm the pair
   reads a retail image up to one step older than the engine tick it scores:
   Ozma's arm 6 shows a constant `2` in pitch and a flipped shake bit. Counting
   from that frame's last row zeroes those camera words and drops `within` on
   the same casts (Iota `.508` to `.477`, Ozma arm 18 `.567` to `.347`), because a
   part or fade spawned by the pass already took that frame's whole step in
   retail and one tick in the engine. The rule stays; read a small camera residual
   on a slow arm against it.
5. **CD-seek waits.** A summon module's seek and poll arms are paired inside a
   tolerance window instead of strictly ([CD-seek waits](clock-and-waits.md#cd-seek-waits)).
   Everywhere else the rule above holds as written.

Each pair is scored with the corpus metric (`within`, the fraction of `8 x 8`
blocks within `24` per channel; [The image channel](../retail-compare.md#the-image-channel)).
A pair whose retail frame has mean luma above `230` (a white flash) or below
`8` (a fade) goes into its own count and stays out of the mean. The cast's
number is the **mean `within` over the remaining scene pairs**.

<a id="the-flip-on-a-slow-step"></a>

## The flip on a wait end

The flip routine `FUN_80016B6C` runs once a frame's pass has built its
ordering table. It bumps the frame counter (`0x80016BA8`), waits `VSync` on
the step that pass drained by (`0x800171C0`), flips, and draws the table. The
next pass starts when the wait ends. Three things follow, and the pairing
reads all three off the `frame` and `step` columns (`Side::wait_ends`):

- **A wait ends** on the bump's own row when the pass ran past its step, and
  otherwise that step after the wait end before it. The `rand` column says
  which: the battle frame driver draws at the head of the pass the wait lets
  go, so the first row past a bump whose seed word moved is the vsync after
  the wait end. The counter alone cannot tell a step-`2` frame that keeps
  its step from one that runs a little past one vsync, and the second is the
  common case: a step of `2` is what a frame costing over a vsync sets. A
  recording without the column falls back on the counter.
- **The recording's first run** is cut by its start: its bump fell before the
  first row, so its wait is counted back a step from the next bump, and a wait
  that falls before the first row is not in the recording. On the on-time
  step-`3` frames of `battle_jouind_gilium_lv3_strike` the head draw sits on
  the row after every bump, so each wait ends on its bump's row. Counted
  forward from the first row as if it were a bump, the pass ahead of the first
  wait end took a whole step in a row or two, and every pair of a `--physical`
  film's opening segment, which starts on the state's own first vsync, sat a
  pass late: that film read `.875` against `.975`, and Tri-Somersault's cues
  `.607` against `1.000`. A cast film starts at its inject, ahead of every
  segment it scores, and reads the same.
- **A pass's state** stands on the rows from the vsync after the wait before
  it to its own wait end. A pass that takes longer than a vsync therefore
  shows its state a row or more ahead of its bump, and a row's counter does
  not say which pass its RAM belongs to.
- **The image up** between wait ends `k` and `k + 1` is the table of the pass
  whose state stands up to wait end `k - 1`.

A RAM image on every vsync of PROT 0904's arm 4 (`LEGAIA_RAM_AT`) shows all
three. The arm's held rise is a ten-frame fade whose block (the actor parked
at `ctx[+0x102C]`, block at `+0x7C`) steps by the frame step, and the frames
go from one vsync to three as the rise lands:

| vsync | counter | step byte | block, tenths | grab shows |
|---|---|---|---|---|
| 554 | 1596 | 1 | 1 | |
| 555 | 1597 | 1 | 2 | |
| 556 | 1598 | 1 | 3 | |
| 557 | 1598 | 1 | 4 | 2 |
| 558 | 1599 | 2 | 4 | |
| 559 | 1599 | 2 | 6 | 3 |
| 561 | 1600 | 3 | 6 | 3 |
| 562 | 1600 | 3 | 9 | |
| 563 | 1600 | 3 | 9 | 4 |
| 565 | 1601 | 3 | 9 | 6 |

The grabs on 567 and 569 still show `6` and the one on 571 shows `9`; a
grab's tenths are its mean luma read against the engine's frame at each
tenth.

The block reads `4` on vsync 557 while the counter still reads `1598`: the
pass has run and its bump has not. Counted in counter runs, the grab on 559
keyed on the row two bumps back (555, the block at `2`) where the screen
holds `3`, and the game clock gave the two rows of counter `1598` one pass
between them where they hold two. Arm 4 scored `.054` that way against an
engine whose block matches retail's row for row from the spawn pass; on wait
ends it scores `.907`. Aluru's arm 4, on the same ramp of frame cost, scores `.775` on wait ends against `.277`, and Theeder's arm-11 flash, a step
ahead otherwise, `.899` against `.850`. The band's `0x33` state, step-`2` frames a little over a vsync long, reads `.997` on
every film of the set, against `.880`.

The pair's engine tick is the last one of the pass, as the keyed row is the
last of retail's. Where the engine's two ticks of one pass draw different
frames the score says so: on the lone-caster Vera recording the monster near
the camera drew as a ghost on the first tick of the `0x28` pass and solid on
the second, where retail holds one look a pass, and `0x28` read `.910`. The
engine ran the near-camera ghost pass `FUN_8004DC68` every tick; it is the
controller node's, once a pass (`World::tick_battle_camera_ghost`), and run so
`0x28` reads `.999`. Palma's arm 5 is the other arm the count of counter
runs had flattered: its five-vsync step-`4` frames read `.789` pass for
pass, and `.899` against the engine tick four earlier. The camera channel
named the cause: the arm-4 exit's pan sets out from TR x `-0x2000` and TR z
`0x2000`, which the module stores straight, and the engine's stored-value drift
was repeated for the rest of a pass that handed over on its first tick
(`ArmDirection::rest_drift`); with the arm's first pass on retail's step `2`
the arm reads `.943`.

On frames that keep one length the two counts agree, which is why the
earlier measurements hold. On the lone-caster Odd Dimension recording
(`0x93`), of the `596` pairs of grabs two vsyncs apart on step-`4` rows,
`579` change exactly when a bump lies between the rows before them: a frame
there runs past its step, its wait ends on its bump's row, and the flip
shows on the next vsync. A RAM image taken on the last row of a step-`4`
frame `F`, its current ordering table rasterised with `ot-raster.py`,
matches the grabs one and three vsyncs past frame `F + 2`'s bump and not the
grab on it.
