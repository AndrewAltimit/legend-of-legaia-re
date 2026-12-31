# Widescreen sweep

[`scripts/ci/widescreen-sweep.py`](../../scripts/ci/widescreen-sweep.py) looks for defects
that exist only in a widened view. Widescreen is the default on every host, and every retail
comparison runs at 4:3, so a defect the widening makes moves no score.

The port's widescreen is horizontal-plus
([widescreen](../subsystems/renderer-port/widescreen.md)): a world point lands on the same
pixel at every aspect. That gives the sweep its measure. One tick drawn at two aspects is the
same picture over the columns both cover, so the two need no retail side to be compared.

```bash
scripts/ci/widescreen-sweep.py --out /scratch/ws                    # every case
scripts/ci/widescreen-sweep.py --out /scratch/ws --group films      # one group
scripts/ci/widescreen-sweep.py --out /scratch/ws --filter town01 --keep
scripts/ci/widescreen-sweep.py --out /scratch/ws --report           # rank what ran
```

`--shape` sets the window's width over its height (a 21:9 monitor is 2.389) and `--ui-layout`
the HUD preset, so a sweep can run in the mode a player has. The default is a phone's shape
with the original layout. The desktop shrinks a window wider than its work area, so on a small
display a 21:9 sweep needs `--lines 240`; the report's first line names the shapes that were
drawn. The run draws with the options a new install has, so the enhanced
lighting, the ambient occlusion, the occlusion fade and the *Far* camera are all on:

```bash
scripts/ci/widescreen-sweep.py --out /scratch/look --shape 2.389 --ui-layout wide-large \
    --looks nolight,nossao,nofade,plain --keep
```

`--wide-only` leaves the 4:3 and 16:9 twins out and takes a third of the time. It is for a
survey of what the margins show: only `edge`, `void`, `gap`, `flat`, `dark` and `streak` are measured.

`--looks` draws each captured tick again without one of those enhancements, or without the
three (`plain`), through `play-window --screenshot-looks`. A defect that is still there in
`plain` lies in the scene or the view, not in an enhancement.

The sweep draws on a magenta clear (`LEGAIA_DIAG_CLEAR_RGB`), a colour no scene holds. A pixel
that shows it is one nothing drew to, which a black clear hides behind a dark room.

It needs a display, a disc and a `release-test` build of `legaia-engine`. One window runs at
a time; `--shard 1/3` and its siblings split a sweep over runs that share an `--out`. Every
group together is over a thousand cases, a few hours on one run. A case with a result is skipped, so a stopped sweep goes on where it was; `--again`
runs it anyway. It is not a gate: it ranks suspects for a person to look at. Everything in
`--out` is Sony-derived: scratch only, never committed.

## Cases

| Group | Covers |
|---|---|
| `films` | Every beat of the cutscene film set, confirm tapped through its boxes |
| `beats`, `story` | The films of the `cutscene` and `cutscene-story` sets, each on the session its retail save state seeds (`LEGAIA_DIAG_FILM_WINDOW`), so the opening, the story scenes and the credits are drawn where the story reaches them. Needs a build with `--features oracles` and the local recordings |
| `scenes` | Every scene with a script bundle: its entry view and a walk four ways; the overworlds; the opening and credit scenes left to play |
| `battles` | Every party spell and enemy cast id dispatched at the first prompt, and fights confirmed through in scenes of each stage family |
| `screens` | The minigames, the pause menu's rows, the boot logos and title |
| `records` | Every other partition-2 record that stages the camera or the tile window, through `--play-record` |

A record runs against the launch's flags, so a beat that reads state its predecessors set may
stop early or stage an empty room. It also starts from the launch position: a room outside that
position's latched walk region does not draw, and its actors stand on the clear colour. The
4:3 twin shows the same.

## The twins

`play-window --screenshot-aspects 4:3,16:9` draws each captured tick again at those aspects
with no tick between, then once more at the run's own. The last is the control: if it differs
from the first, drawing a tick twice is not harmless there and the twins prove nothing. The
report names such a case.

| Test | Flags |
|---|---|
| `column` | The wide frame's centred 4:3 column against the 4:3 frame, past a band at its edge |
| `cull-edge` | The wide frame's 16:9 middle against the 16:9 frame, edge band included: a body or tile dropped at a widened edge is whole in the wider view |
| `void` | Clear colour in a margin well past the column's own share of it |
| `streak` | Rows of one colour across a whole margin beside a row that varies: a primitive pulled to the widened edge |
| `gap` | The marker clear colour in the column or either margin: nothing drew there |
| `edge` | The marker clear colour in a margin beside a column that has none, at the run's shape and in its 16:9 middle (`edge169`): the scene fills a 4:3 picture and ends inside the wide one |
| `flat` | One flat colour over most of the frame, black apart: the camera inside geometry |
| `dark` | A black frame |
| `light` | `--looks`: a block the enhanced lighting lifts, drops or blows out to white by a lot |
| `ssao` | `--looks`: a block the ambient occlusion darkens by a lot, or brightens at all |
| `fade` | `--looks`: a large share of the frame dissolved by the occlusion fade |

`gap`, `flat` and `dark` measure the wide frame alone. The first says nothing about the
widening until the three shares are read together: a gap in the column is retail's too, and a
gap in a margin only is either the end of the map or a tile the window left out. Running the
record again with `retail_view_window = false` in `legaia-options.toml` tells those two apart.

## Reading a suspect

Each case leaves `sheet.jpg`, the wide frame beside its column's difference for every tick,
and `result.json`. These readings are not defects:

- A `column` difference where the 4:3 frame is the one missing something. Retail's tile
  window, object culls and fog retire drop things just inside a 4:3 edge, and the wide view
  keeps them. Scenery the 4:3 frame lacks *away* from its edges is worth a look: the script
  may have ended its window to hide it
  ([the visible-tile window in widescreen](../subsystems/renderer-port/widescreen.md#the-window-grows-across-the-line-of-sight)).
- A soft glow in `column`. A lamp past the 4:3 edge lights the ground inside it only where the
  lamp is in view.
- `column` over a dialogue box or a panel under a layout that scales or spreads the HUD. The
  Wide Large box is larger than the 4:3 frame's.
- `void` or `gap` in a room or cave that ends past the 4:3 edge, the authored margins
  [listed there](../subsystems/renderer-port/widescreen.md), and beside the 2D-only screens.
- A thin `cull-edge` outline round everything at the default 480 lines: a 16:9 frame is
  853⅓ pixels wide there, so it stands a fraction of a pixel off. `--lines 720` has none.
- `streak` under a fade over a dark room: one flat colour over black is one colour.
