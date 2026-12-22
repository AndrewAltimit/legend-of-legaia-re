# legaia-page-film

`legaia-page-film` is `legaia-engine` with the browser play page drawing beside it. With
`LEGAIA_DIAG_PAGE_FILM=<dir>` set, every frame the cast-sequence recorder shoots is also drawn by
the site's own play page in a headless Chromium, from the same game at the same tick, and the two
pictures are compared. Without the variable it is the plain engine.

A development tool: nothing ships it. [`cast-sequence.py --page` and
`film-strict.py --page`](../../docs/tooling/cast-sequence-oracle/page-film.md) run it, and that page
covers how the game is lent to the page and what the comparison leaves out.

| File | Holds |
|---|---|
| `src/main.rs` | The hook on each shot tick, the calls served to the page, the page's frames and `pair.csv`. |
| `src/wire.rs` | The form of a call and its answer. |
| `src/server.rs` | The HTTP connections. |
| `build.rs` | Reads `LegaiaRuntime`'s exports out of `crates/web-play/src` and writes the call for each. |
