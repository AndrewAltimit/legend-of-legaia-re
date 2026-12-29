# Page sound

[Host drift](../host-drift.md) / Page sound

`scripts/ci/page-sound-web.mjs` records what the browser play page plays while it runs by itself, and
`scripts/ci/page-sound-compare.py` compares the recording with what the page's engine produced and
with the native window's mix. The [host pair run](host-pair.md#comparing-the-sound) steps the page by
hand and compares the two mixes sample by sample, so it does not cover the output path behind the
mix.

```bash
scripts/ci/build-wasm.sh --fast --only play
node scripts/ci/page-sound-web.mjs --out /tmp/page-sound --scene town,map,switch --gl egl
python3 scripts/ci/page-sound-compare.py /tmp/page-sound --engine target/release-test/legaia-engine
```

The recorder needs `LEGAIA_DISC_BIN` and a built play bundle, and passes with a `[skip]` line without
them. Its output is made from the disc's data and stays in a scratch folder.

## What is recorded

The page skips its loading window and changes its launch when `navigator.webdriver` is true, so the
recorder makes it read false. It clicks and presses keys as a visitor would, and leaves the page's
animation frames, its worklet and the sample rate of its audio context alone. It writes two streams:

| File | Contents |
|---|---|
| `posted.f32` | Every block the engine hands to the worklet |
| `played.f32` | What reaches the context's destination, recorded by a second worklet |
| `page.json` | The page's ticks against the context's clock, the marks of each step and the queue's statistics |

`--script` uses the `ScriptProcessorNode` path, `--load 40/100` blocks the main thread for 40 ms every
100 ms, and `--idle` waits on the boot screens before the scene is picked. The scenes are the `SCENES`
table of the script: field music, a door, a second track, the pause menu, a fight, a cast, two
minigames, the sound switch, the settings sheet, a hidden tab and the title.

## Reading the comparison

The played stream is the posted stream times the output gain, so the two match sample for sample at a
fixed distance. The comparison prints each place where the distance changes:

| Event | Meaning |
|---|---|
| `gap` | The queue ran dry and the output played silence. No sample is lost. |
| `skip` | Blocks that were handed over and never played. The loading window cuts the queue this way. |
| `silent` | The output gain is 0 (the sound switch). |
| `differs` | Neither fits. |

With `--engine` it also compares the played stream with the native window's mix, second by second, in
the measures of [the played-sound films](../../subsystems/audio/pcm.md). The page runs on the display's clock and
the output device's clock, and those two drift apart, so this comparison is not sample-exact.

## Results

- Apart from the listed gaps and cuts, the page plays the posted samples unchanged times the gain.
- A town, the pause menu, a cast and the slot machine match the native window within 0.3 dB in level.
  The page's sound is 0.3 to 0.5 s later, which includes the time the page takes to start the scene. The
  delay grows on a machine that does not keep the frame rate.
- A live fight or a Baka Fighter bout goes another way on the page than in the window, because the
  presses land on other ticks. Compare those with `host-pair.mjs --audio`.
- The script processor's blocks are not posted, so
  only the comparison with the native window applies to it. It matches as the worklet does.

The browser decides these on its own:

- The context stays suspended until the first click or key press.
- The page mixes on its main thread, so a main-thread stall longer than the queue is a gap. The queue
  adapts between 25 and 190 ms, and is filled further ahead of a battle and a door
  ([AudioWorklet queue](../../subsystems/audio/port-spu-output.md#audioworklet-queue)).
- The loading window drops what is left of the previous track when the new scene is ready.
- A hidden tab gets no animation frames, so the game and its sound stop together and continue from
  the same sample.
