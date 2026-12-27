# legaia-asset-viewer

Combined GUI viewer for everything the extraction pipeline produces.
One binary: `asset-viewer`. Driven by `winit` 0.30 + `wgpu` 30 via
[`legaia-engine-render`], with audio playback via [`legaia-engine-audio`].

## Subcommands

`tmd`, `field`, `dialog`, `battle-scene` and `world` read the `legaia-extract`
output tree (`--extracted-root` defaults to `extracted`, resolved against the
current directory); the rest take explicit file paths. `field` and
`dialog` additionally need the dialog font under `extracted/font/`, written by
`legaia-extract` or `font-extract --disc <bin>`.

```bash
asset-viewer tim   <input.tim> [--offset H] [--clut N]
asset-viewer save-icons <PROT_899> [--tile N] [--scale N]  # save-slot portraits
asset-viewer tmd   <input> [--shape character] [--sort-by-size] [--bundle battle] [--scene <CDNAME>]
asset-viewer stage <PATH>                       # wireframe stage geometry
asset-viewer vab   <PROT_entry> --offset <H> --sample <N>
asset-viewer seq   <file.seq> <file.vab> [--vab-offset H] [--looped]
asset-viewer prot  <PROT.DAT> [--cdname <CDNAME.TXT>] [--scus <SCUS_942.54>]
asset-viewer field <SCENE> [--record N] [--cycle-records] [--max-actors N]
asset-viewer dialog <MAN_blob> [--message N]    # typewriter-paced dialog line
asset-viewer battle-scene [--queued-action N]   # battle-action SM driver
asset-viewer world <SCENE> [--max-actors N]     # engine-core World composite demo
```

`asset-viewer <FILE>` browses a disc image (`.bin` / `.cue`), an extracted
folder or a `PROT.DAT` (`src/source.rs`); `prot` takes the same. With no
argument the viewer browses `extracted/PROT.DAT` in the current folder, else
`PROT.DAT` there, else `extracted/PROT.DAT` beside the binary, else the
archive it showed last. With none of them its first screen comes up
(`src/home.rs`): the discs the launcher and Legaia Explorer already use
(`source::known_discs`), a file window for a disc image or an extracted
folder, and Legaia Explorer
(`legaia_app_theme::release_layout::find_explorer`). `O` brings the screen
back over an open archive, a dropped file opens, and a file that does not open
says on that screen what is wrong with it. The screen is painted in software in
the `legaia_app_theme` palette, in the theme the launcher's *Menu colours* row
sets. A controller works the browse views (`src/pad.rs`). On Windows the viewer
is a `windows`-subsystem program, so a double-click opens no console window
at all; a start from `cmd.exe` or PowerShell attaches to that terminal
(`AttachConsole`) so help, log and errors print there, and the prompt comes
back while the window runs (`start /wait` waits for it;
[releases](../../docs/tooling/releases.md#windows-the-console-window)). `prot` names
its entries from the `CDNAME.TXT` beside `PROT.DAT` unless `--cdname` is
given. A failure prints one `asset-viewer: <what>: <cause>` line, and a
window or renderer that cannot start ends the run with that line instead of
a panic.

`save-icons` paints the sixteen 16x16 save-slot tiles that sit row-interleaved
across one 256x16 strip, each through its **own** 16-colour palette - which is
exactly what the plain `tim` mode cannot do. Tile N is the memory-card icon
for save N+1; tile 15 is blank padding.

`--cycle-records` is a bare flag (on by default): when the active record
reaches Halt or Unknown the runner advances to the next record, so a single
session exercises every record in order.

### `tmd` - textured 3D meshes

Renders Legaia TMDs spinning. Uploads every sibling TIM into the shared
software VRAM model so meshes that reference textures across multiple VRAM
pages render correctly; the textured path draws the TMD's baked colour words
through the retail texture blend and depth cue, with no light source. A mesh
whose surface is mostly baked near black on the disc
(`legaia_tmd::mesh::tmd_dark_baked_share`, e.g. `town01`'s dark-sky shell in
PROT 6) says so in the window title; `--no-textures` draws the bare geometry
under the viewer light, which ignores baked colours and shows the shape.

Useful flags:

- `--bundle battle` - overlay the empirically-tuned extraction 865–890
  `tim_scan` set traced from `FUN_800520f0` (battle / `level_up` /
  `monster_se` meshes share its character-body palettes).
- `--scene <CDNAME>` - overlay the `tim_scan` dirs of every PROT entry in
  that CDNAME block, the set the field / town loader co-loads for a scene.
- `--vram-extra-dir <dir>` - workaround for character meshes whose CLUT
  rows live in *different* PROT entries from their TMD source.
- `--no-textures` (alias `--flat-shaded`) - skip the VRAM path entirely
  and render bare flat-shaded geometry under a single directional light (a
  viewer aid, not retail shading). Use this when you want to see
  what a mesh's silhouette looks like without battling palette guesses;
  the runtime LoadImage trace for field / town scenes isn't captured
  yet, so some palette rows always render as garbage in textured mode.

When VRAM is built from one or more TIM directories, the `tmd` viewer
drops primitives whose texture page region or whose own CLUT entries no
loaded TIM has populated - those would otherwise rasterise as solid
`CLUT[0]`, a flat green / cyan tint over correctly-textured geometry that
obscures the rest of the model. It does **not** judge a prim by how wide
its CLUT row is: a row legitimately holds up to 64 packed palettes, so
width cannot separate a spilled texture from a dense palette bank (see
`docs/subsystems/renderer.md`).
The diagnostic logs distinguish each failure mode:

```
skipped N prim(s) (M/N kept)
  missing CLUT data for K prim(s) across rows [r0, r1, ...]
  missing texture-page data for K prim(s) across tpages [t0, t1, ...]
```

Primitive-section walks are lenient: a malformed group near the end of an
object's prim section does not hide the valid groups before it, so a
multi-object TMD renders every part of the model that walks cleanly.

For offline diagnostics the same targeted-upload + per-prim verdict
logic is also exposed by the `tmd` CLI: `tmd prims <input> --vram-dir
<dir>` prints a per-prim status tag (`Ok` / `MissingClut` /
`ClutDepthMismatch` / `MissingTexturePage`), and `tmd vram-dump <input>
-o vram.png [--annotate]` writes the simulated post-upload VRAM as a
PNG so collisions are obvious without firing up the GUI.

### `stage` - wireframe stage geometry

Renders the 12-byte-prefix + 8-byte u16 quad records identified by
`legaia_scene_formats::stage_geom`, through `legaia-engine-render`'s `Lines`
pipeline. `stage-scan` (in the `asset` CLI)
finds candidate entries; this viewer renders one. OBJ export is
supported via `asset stage` proper.

### `prot` - PROT entry browser

Walks `PROT.DAT` end-to-end and pages through every entry, showing
classifier output (TIM hits, TMD hits, scene-bundle membership) and
naming each entry from `CDNAME.TXT`.

Keys (the same in the `tmd` and `stage` directory walks): `N` / `P` or the
arrows step, `PgDn` / `PgUp` step 10, `Home` / `End` go to the first and last
item, and digits followed by `Enter` jump straight to a number (`goto`): a
PROT index here, the 1-based position the title shows in a directory walk.
In `prot` the step keys go on past entries with nothing to draw or play
(`Display::is_blank`); a typed number, `Home` and `End` open any entry.
The keys are drawn in the window, over the preview, at start and on `H` or
`F1` (any key closes them), with the entry's full name, which the title bar
cuts short; the font is the dialog font of the first extracted tree at or
above a path the viewer was given, or `extracted/` in the working directory.
With no font found the built-in one is used. While a number is
typed the title shows it; an out-of-range number says the valid range there.
`Esc` cancels a typed number, and otherwise quits. An entry with nothing to
draw (a table, a script, a sound bank) is not left as an empty window: the
window names it, says whether a sound is playing or nothing can be shown, and
names the keys onward, with a number being typed under them
(`blank_note_lines`).

The title says what the entry shows (*Picture*, *3D model*, *Sound*, *Nothing
to show*) and the number of the last entry; the class, size and parts are the
second line of the help. `--start N` opens at an entry; without it an archive
opens at the entry it showed when the viewer last closed. The browse windows
also come back where they were and as large, held to the connected monitors
(`remember`, `legaia-asset-viewer/settings.json` in the platform config
folder).

The text of every view grows with the window (`text::scale`): one step for
each 460x300 pixels, so a window at 200% desktop scaling reads as at 100%.

A `scene_tmd_stream` entry is previewed the way retail *places* it rather than
drawn raw: object 1 dropped, and a second copy under the stage's transform
(`legaia_scene_formats::battle_backdrop`). The transform comes from `SCUS_942.54`,
found beside `PROT.DAT` or named with `--scus`; without it the preview uses
retail's default and the status line says the transform is unresolved.

### `field` - field-VM scene runner

Boots a CDNAME scene and steps the field VM through the scene's event-script
records. The viewer's frame tick mirrors `World::tick`'s mode dispatch but calls
`engine-core::World::step_field` itself, so the HUD can observe each
`StepResult`. The HUD surfaces:

- Step-outcome tally (`adv / yld / halt / pending / unknown`).
- Last opcode dispatched + a per-opcode top-5 histogram so naturalistic
  playthroughs surface which ops a scene's prescript actually exercises.
- Per-`FieldHost`-callback counter (`Bgm / PlaySfx / OpenDialog / ...`)
  drained from `World::drain_field_events` each tick.

The session-end summary (printed on Esc / window close) dumps the full
top-10 opcode histogram and host-callback tally to stderr - useful
for closing the loop on remaining `Pending` sub-cases by observing
what real scenes do.

## Architecture

The viewer composes Track 1 (asset crates) with Track 2 (engine crates):

```text
psx-iso ─┐                                      ┌─ winit  (input)
legaia-prot ┼─ format crates ┬─ psx-tim ──────┐  │
            │                ├─ legaia-tmd ──────┼──┴─ legaia-engine-render
            │                └─ psx-vab ──────┐
            │                                    └─── legaia-engine-audio
            └─ asset-viewer (this crate)
```

## See also

- [`docs/tooling/extraction.md`](../../docs/tooling/extraction.md) - how
  to populate `extracted/` first.
- [`docs/subsystems/renderer.md`](../../docs/subsystems/renderer.md)
- [`docs/subsystems/asset-loader.md`](../../docs/subsystems/asset-loader.md)
  - explains why `--vram-extra-dir` exists and what's blocking its
  removal (overlay sweep of field/town scene-init).
