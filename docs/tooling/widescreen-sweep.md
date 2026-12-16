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

It needs a display, a disc and a `release-test` build of `legaia-engine`. One window runs at
a time; `--shard 1/3` and its siblings split a sweep over runs that share an `--out`. Every
group together is over a thousand cases, a few hours on one run. A case with a result is skipped, so a stopped sweep goes on where it was; `--again`
runs it anyway. It is not a gate: it ranks suspects for a person to look at. Everything in
`--out` is Sony-derived: scratch only, never committed.

## Cases

| Group | Covers |
|---|---|
| `films` | Every beat of the cutscene film set, confirm tapped through its boxes |
| `scenes` | Every scene with a script bundle: its entry view and a walk four ways; the overworlds; the opening and credit scenes left to play |
| `battles` | Every party spell and enemy cast id dispatched at the first prompt, and fights confirmed through in scenes of each stage family |
| `screens` | The minigames, the pause menu's rows, the boot logos and title |
| `records` | Every other partition-2 record that stages the camera or the tile window, through `--play-record` |

A record runs against the launch's flags, so a beat that reads state its predecessors set may
stop early or stage an empty room.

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

## Reading a suspect

Each case leaves `sheet.jpg`, the wide frame beside its column's difference for every tick,
and `result.json`. These readings are not defects:

- A `column` difference where the 4:3 frame is the one missing something. Retail's tile
  window, object culls and fog retire drop things just inside a 4:3 edge, and the wide view
  keeps them. Scenery the 4:3 frame lacks *away* from its edges is worth a look: the script
  may have ended its window to hide it
  ([the window grows across the line of sight](../subsystems/renderer-port/widescreen.md#the-window-grows-across-the-line-of-sight)).
- A soft glow in `column`. A lamp past the 4:3 edge lights the ground inside it only where the
  lamp is in view.
- `void` in a room or cave that ends past the 4:3 edge, the authored margins
  [listed there](../subsystems/renderer-port/widescreen.md), and beside the 2D-only screens.
- A thin `cull-edge` outline round everything at the default 480 lines: a 16:9 frame is
  853⅓ pixels wide there, so it stands a fraction of a pixel off. `--lines 720` has none.
- `streak` under a fade over a dark room: one flat colour over black is one colour.
