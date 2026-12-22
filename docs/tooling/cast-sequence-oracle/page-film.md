# Cast-sequence oracle: films of the browser page

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the browser play page drawing the
same games as the window's films, frame by frame.

## Running it

```bash
scripts/ci/build-wasm.sh --fast --only play
scripts/ci/film-strict.py --gate --page --jobs 1 --only tunnelc_xain_strike__5C --out DIR
```

`--page` films each cast in the window as usual, then once more with the page drawing beside it.
`--sets`, `--only` and `--propose` work as they do for the window's films, and a committed
`scripts/ci/film-page-baseline.json` holds the page's films where there is one. For one film with its
frames kept, add `--page` to its `cast-sequence.py` command.

It needs a disc, the recordings, Node with `playwright-core`, and a play bundle. The bundle supplies
only the JavaScript glue: the runtime code under test is compiled into `legaia-page-film`. An edit to
`crates/web-play` therefore needs that program built again and not the bundle, and an edit to
`site/js` needs neither.

## Reading it

Each film prints one line, worst film first:

```text
tunnelc_xain_strike__5C: 1.0000 / 1.0000  worst 0.9987 at [409, 619, 479]  258/405; retail 0.8086 0.8086
```

| Field | Meaning |
|---|---|
| `1.0000 / 1.0000` | Mean share of pixels equal to the window's, and within one 5-bit step of them. |
| `worst` | The lowest frame's share within a step, and the ticks of the three worst moments. |
| `258/405` | Frames identical to the window's. |
| `retail` | Mean `step` against the retail recording: the page's, then the window's. |

Under `<film>/page/`, `worst.png` shows window, page and difference (times four) at up to six moments,
`engine/pair.csv` has every tick, and `browser.log` has the page's warnings.

**Both hosts use the console's arithmetic here.** The window's own films run under the PCSX-Redux
instrument ([the retail image](../retail-compare/image.md)), because the recordings come from that
emulator, whose dither table and rounding differ from the console's. The page's shaders have no such
instrument. So the page is compared with the window drawing the same tick on the console's rules, and
both are scored against retail on those rules. That retail score is low on both hosts for the emulator's
reasons; what it shows is whether the page stands further from retail than the window does.

`LEGAIA_DIAG_PAGE_FILM_TICKS=a..b` draws the page on ticks `a` up to `b` only; the window still runs the
whole film. `LEGAIA_DIAG_PAGE_FILM_INSPECT` takes a JavaScript expression over `view` and `tick`. It is evaluated after
every frame and printed when its value changes. `LEGAIA_DIAG_PAGE_FILM_GL` picks `egl` (the GPU) or
`swiftshader`.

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

The film is refused unless the window's recordings of the game beside the page (`meta.csv`, `cam.csv` and
`body.csv`) are byte-identical to those of the film that was scored. That check shows that lending the game out
changed nothing in it.

## What it does not measure

- **The page's tick.** `play_frame_ticks` is answered without ticking, so the order in which the page
  runs a tick, its input and its own battle entry are not part of a film.
  [`host-pair.mjs`](../host-drift/host-pair.md) runs both hosts on their own ticks.
- **The battle VRAM steps.** The page takes the window's battle VRAM each tick. Both hosts run the same
  step functions, but the window's tick has already drained their queues.
- **wasm arithmetic.** The runtime is a native build.
- **Frames outside the fight.** A battle-end film's results and field frames are left out, and such a film
  has no score against retail.
