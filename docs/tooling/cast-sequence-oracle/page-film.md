# Cast-sequence oracle: films of the browser page

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the browser play page filmed against
the same retail recordings as the window, and scored by the same scorer.

## Running it

```bash
scripts/ci/build-wasm.sh --fast --only play
scripts/ci/film-strict.py --gate --page --jobs 1 --only tunnelc_xain_strike__5C --out DIR
```

`--page` films each cast in the window as usual, then once more with the page drawing beside it. Each
film prints its page score next to its window score; the page's frames, report and
`moments.png` are under `<film>/page/`. The gate's sets, `--sets`, `--only` and `--propose` work as
they do for the window's films. A single film with its frames kept is
`cast-sequence.py ... --page`.

It needs a disc, the recordings, Node with `playwright-core`, and a play bundle. The bundle supplies the
page's JavaScript glue only: the runtime code under test is compiled into `legaia-page-film`, so
an edit to `crates/web-play` needs the program built again and not the bundle, and an edit to
`site/js` needs neither.

## How it works

The window's films stand on seats: values read from the retail state and written into the engine at the
film's gate, by more than a hundred `LEGAIA_*` variables that `play-window` reads
([the engine child's seeds](engine-seeds.md)). The page has no environment, and a second copy of the
seats would itself need checking. So the page does not replay the fight. It draws the window's.

| Piece | Role |
|---|---|
| [`film_host.rs`](../../../crates/engine-shell/src/window/film_host.rs) | Calls a hook on every tick the recorder shot, with the window's session. |
| [`crates/page-film`](../../../crates/page-film/README.md) | `legaia-page-film`: the engine's program with that hook, the page's `LegaiaRuntime` compiled natively, and an HTTP server for its exports. |
| [`film_draw.rs`](../../../crates/web-play/src/film_draw.rs) | Trades the window's game into the page's session and brings the page's own battle state to that tick. |
| [`page-film.mjs`](../../../scripts/ci/page-film.mjs) | Opens `play.html` in headless Chromium, sends the runtime's exports to the server, and runs the page's `_frame` for each tick. |

On each tick the window ticks, draws and shoots. The hook then swaps the scene host and camera into the
page's `BootSession`, the page draws its frame (its own JavaScript, draw lists, shaders and overlay
canvas, in retail mode with the PlayStation pixel look, at 320x240), the picture is posted back, and
the game is swapped back.

The film is refused unless the window's frames beside the page are byte-identical to the frames of the film
that was scored. That check shows that lending the game out changed nothing in it.

## What it does not measure

- **The page's tick.** `play_frame_ticks` is answered without ticking, so the order in which the page
  runs a tick, its input and its own battle entry are not part of a film.
  [`host-pair.mjs`](../host-drift/host-pair.md) runs both hosts on their own ticks.
- **The battle VRAM steps.** The page takes the window's battle VRAM each tick. Both hosts run the same
  step functions, but the window's tick has already drained their queues.
- **wasm arithmetic.** The runtime is a native build.
- **A GPU's rasteriser.** Chromium runs on SwiftShader; `page-film.mjs --gl egl` uses the GPU.
