# Cast-sequence oracle: the pairing rule

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): how engine ticks pair with retail frames, and the flip on a wait end.

Frames are paired on the action state machine's clock and not on wall time. A *pass* is
one run of the game's per-frame logic, and its *step* is the number of vsyncs it covers. A
*segment* is a run of rows with the same key.

1. **Segments.** Each side's rows are grouped into segments. The key is the action state,
   except inside the slot-B module (`0x35` / `0x36`) and the capture module (`0x70`),
   where it is the module phase `ctx[+0x279]`, because the module times its own arms
   ([cast-module.md](../../subsystems/cast-module.md)). The report counts separately the
   pairs whose action states differ under one phase key.
2. **Alignment.** The two segment lists are aligned by longest common subsequence on
   their keys. A state that only one side visits becomes a one-sided segment row and
   leaves the rest aligned.
3. **Display lag.** A retail grab shows the image of two passes earlier ([replayed
   casts](../retail-compare/battle-casts.md#replayed-casts)). The details are in [display
   lag](#display-lag).
4. **Offset.** A retail frame `k` vsyncs into its segment, measured on the [game
   clock](clock-and-waits.md#the-game-clock), pairs with the engine frame `k` ticks into
   the aligned segment. If the engine's arm ends early, its last frame is compared with
   the rest of retail's arm, as a viewer would see it. The details are in [segment
   offset](#segment-offset).
5. **CD-seek waits.** A summon module's seek and poll arms are paired inside a tolerance
   window ([CD-seek waits](clock-and-waits.md#cd-seek-waits)).

Each pair is scored with the corpus metric (`within`, the fraction of `8 x 8`
blocks within `24` per channel; [The image
channel](../retail-compare.md#the-image-channel)). A pair whose retail frame has
mean luma above `230` (a white flash) or below `8` (a fade) is counted separately
and left out of the mean. The cast's score is the mean `within` over the
remaining scene pairs.

## Display lag

The lag is counted in wait ends of the flip routine, and not in vsyncs or frame-counter
bumps ([the flip on a wait end](#the-flip-on-a-wait-end)). The image on screen between two
wait ends was built by the pass whose state was current up to the wait end before them.
On an on-time step-`1` or step-`2` frame this is the row `2 * step` vsyncs earlier. A slow
frame keeps its image up for every vsync it overran, and the grab on a late frame's bump
still shows the image before it.

The rule is needed on slow frames. `horn_summon` enters module phase 9 on a seven-vsync
step-`4` frame, and its close-up reaches the screen fourteen vsyncs later, not eight.
Counting in vsyncs would compare the phase-8 shots still on screen with the engine's
phase-9 close-up.

- A capture without the frame counter falls back to `2 * step`, read from the grab's own
  row. With the counter, a grab of the pass before the first row has no pair.
- A first row read inside a pass, between two of its draws, does not open a pass: the word
  moves on the second row, while the camera already has that pass's pose
  (`Side::opens_inside_a_pass`, and `_one_pass` for the step track).
- `--retail-lag <n>` sets a fixed lag instead. On a cast whose close-up the engine already
  matches, `auto` scores those segments higher than a fixed lag of `0`, `2`, `6` or `10`;
  re-scoring with `--score-only --retail-lag` repeats that check.
- The engine renders the tick it just ran and has no lag.

### Screen fades

A screen fade is drawn from a younger table ([double buffer
phase](../retail-compare/battle-effects.md#the-double-buffers-phase-is-a-draw-tick-phase)).
Where the grab's `fade_back` is `1` and the paired engine frame shows a fade (the
recorder's `fade_level` above `0`), the pair is keyed one game frame back instead of two
(`FADE_FRAMES_BACK`, the report's `fade_pairs`). A recording without the column uses two
passes. Two kinds of `fade_back` `1` row keep the two-pass lag:

- **The end of a fade** (`fade_spent_at`): a run of `1` rows that ends with no fade. The
  table being built no longer links the quad.
- **A grab inside a long pass** (`fade_links_later_in_pass`): a `1` in a pass that reads
  `2` on a later row of its own. The pass runs past its step and is grabbed before it
  reaches its fade actor. Seru `0x9A`..`0xA0`'s arm-1/2 exits each open a 600-to-700-hblank
  pass on such a grab. It matches the scene's pass to `.987..1.0` and the younger row
  worse, down to `.03`. A one-row pass that reads `1` (`0x82`, `0x8E`) uses the one-frame
  lag.

A fade's block is already stepped on its spawn pass, because the actor ticks on that pass
(`spawn_screen_fade`). `battle_kor_spoon_strike`'s summon white rise links the fade in the
current table on every vsync (`fade_back` `2`), and the flash-in's block on the first
`0x34` row already holds delay `17` of its `20`.

## Segment offset

The offset is counted from the key's first row, inside the frame whose pass changed the
key. On a step-`4` arm the pair therefore reads a retail image up to one step older than
the engine tick it scores: Ozma's arm 6 shows a constant `2` in pitch and a flipped shake
bit. Counting from that frame's last row instead would zero those camera words but lower
`within`, because a part or fade spawned by the pass already took that frame's whole step
in retail and one tick in the engine. Allow for this when a slow arm has a small camera
residual.

On the game clock the segment starts at the head of the pass that contains its first row
(`Side::pass_head_clock`). A pass that runs past its step shows its new key only on the
rows after the change, while the clock spreads the pass's step over all of its rows. Seru
`0x9B`'s arm 2 starts two rows into the 700-hblank pass that arms it. If that row were the
start, the segment would begin a game vsync into the pass, and every other grab of the
white fade-out would pair with the engine pass before retail's, on the wrong `rand()`
word.

<a id="the-flip-on-a-slow-step"></a>

## The flip on a wait end

The flip routine `FUN_80016B6C` runs once a frame's pass has built its
ordering table. It bumps the frame counter (`0x80016BA8`), waits `VSync` on
the step that pass drained by (`0x800171C0`), flips, and draws the table. The
next pass starts when the wait ends. The pairing reads the following from the
`frame` and `step` columns (`Side::wait_ends`):

- **A wait ends** on the bump's own row when the pass ran past its step, and
  otherwise that step after the wait end before it. The `rand` column shows
  which: the battle frame driver draws at the head of the pass after the wait,
  so the first row past a bump whose seed word moved is the vsync after
  the wait end. The counter alone does not separate a step-`2` frame that keeps
  its step from one that runs a little past one vsync. The second is the
  common case, because a frame that costs over a vsync sets a step of `2`. A
  recording without the column falls back on the counter.
- **The recording's first run** is cut by its start: its bump fell before the
  first row, so its wait is counted back a step from the next bump, and a wait
  that falls before the first row is not in the recording. On the on-time
  step-`3` frames of `battle_jouind_gilium_lv3_strike` the head draw sits on
  the row after every bump, so each wait ends on its bump's row. Counted
  forward from the first row as if it were a bump, the pass ahead of the first
  wait end would take a whole step in a row or two, and every pair of a
  `--physical` film's opening segment, which starts on the state's own first
  vsync, would sit a pass late. A cast film starts at its inject, ahead of
  every segment it scores.
- **A pass's state** stands on the rows from the vsync after the wait before
  it to its own wait end. A pass that takes longer than a vsync therefore
  shows its state a row or more ahead of its bump, and a row's counter does
  not say which pass its RAM belongs to.
- **The image up** between wait ends `k` and `k + 1` is the table of the pass
  whose state stands up to wait end `k - 1`.

### Example: a fade on changing frame lengths

A RAM image on every vsync of PROT 0904's arm 4 (`LEGAIA_RAM_AT`) shows these rules. The arm's held rise is a ten-frame fade whose block (the actor parked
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

The block reads `4` on vsync 557 while the counter still reads `1598`: the pass has run and its
bump has not. Counted in counter runs, the grab on 559 would key on the row two bumps back (555, the
block at `2`) where the screen shows `3`, and the game clock would treat the two rows of counter
`1598` as one pass where they are two. Pairing on wait ends is correct for a frame-cost
ramp like this arm's (Aluru's arm 4, Theeder's arm-11 flash, and the band's `0x33` state, step-`2`
frames a little over a vsync long).

### Engine tick of a pair

The pair's engine tick is the last one of the pass, as the keyed row is the last of
retail's. Retail draws one image per pass, so an engine that draws a different frame on
each tick of a pass scores lower. The near-camera ghost pass `FUN_8004DC68`
therefore runs once a pass, from the controller node (`World::tick_battle_camera_ghost`). A pass
that hands over on its first tick does not repeat the stored-value drift for its rest
(`ArmDirection::rest_drift`): Palma's arm-4 exit pan sets out from TR x `-0x2000` and TR z `0x2000`,
which the module stores straight.

### Check against a long recording

On frames that keep one length, counting wait ends and counting bumps agree. On the lone-caster Odd Dimension recording
(`0x93`), of the `596` pairs of grabs two vsyncs apart on step-`4` rows,
`579` change exactly when a bump lies between the rows before them: a frame
there runs past its step, its wait ends on its bump's row, and the flip
shows on the next vsync. A RAM image taken on the last row of a step-`4`
frame `F`, its current ordering table rasterised with `ot-raster.py`,
matches the grabs one and three vsyncs past frame `F + 2`'s bump and not the
grab on it.
