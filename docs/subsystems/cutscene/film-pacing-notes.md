# Cutscenes: films that end off retail

Part of [cutscenes](../cutscene.md). Case notes: the filmed cutscenes whose length or camera still differs from the recording, and the frames where they part.

A field frame lasts as many vsyncs as its work needs. If the port prices a frame on the wrong side of a step threshold (`0x1FE` and `0x2D0` hblanks here), the rest of the scene plays a vsync early or late and the camera follows it. The question is [open](../../reference/open-rev-eng-threads.md#field--locomotion).

## Measurement

[`cutscene-films.py`](../../../scripts/ci/cutscene-films.py) plays the same scene in the port and in retail, and measures the engine's lag at every stop of the record's program counter ([cutscene films](../../tooling/walk-film.md#cutscene-films)). A negative lag means the engine is ahead. Costs are in hblanks. The *anchor* is the starting cost the model takes from the save state's ring of recent frame costs.

## Films that differ

Over the set the camera is off on `4464` of `194607` vsyncs with the anchor and on `2737` without it, which is how a player runs the model. On retail's own frames (`--seat step`) it is off on `19`, so what is left is frame length. Every field cost term is on by default ([the terms together](../engine/frame-cost-terms.md#the-field-cost-terms-together)). These films still differ:

| Film | Camera off, anchored | Unanchored | Where it differs |
|---|---|---|---|
| `bubu2` `P2[2]` | `1295` | `116` | vsync `3159`, `511` where retail's frame costs `505` |
| `bylon` `P2[17]` | `483` | `1` | vsync `3596`, `241` where retail's frame costs `235`, over the `0xF0` threshold |
| `conc2` `P2[12]` | `74` | `56` | frames of `508..514` about the `0x1FE` threshold |
| `korb3` `P2[2]` | `472` | `479` | from vsync `495`; [below](#korb3-on-its-own-anchor) |
| `nilboa` `P2[11]` | `150` | `0` | vsync `6608`: a press on a dialogue box is read a frame early, the frame `2` hblanks long |
| `ropeway` `P2[31]` | `361` | `1` | vsync `3410`, `721` where retail's frame costs `718` |
| `uru` `P2[30]` | `470` | `684` | from vsync `822`; [below](#frames-that-decide-the-uru-films) |
| `uru` `P2[32]` | `500` | `499` | from vsync `468` |
| `uru` `P2[34]` | `652` | `894` | from vsync `449` |

Grade `capture`.

### Price against retail's frames

A camera count is a poor measure of the price: one frame a hblank over a threshold moves the rest of a film. Run on retail's own frames, the price can be set against the recorder's figure frame by frame. Over the `91189` frames of the set that the ring does not clamp:

| Price | Within `3` hblanks | Within `8` | Median error |
|---|---|---|---|
| the model's own | `62.6%` | `88.6%` | `-1` |
| with the anchor | `58.0%` | `86.3%` | `+1` |

The anchor now adds more error than it removes. It is the difference between the state's ring and the model on the film's opening frames, so a shortfall there is carried to every later frame: `bubu2` opens about `15` hblanks under the interpreter's work, and the anchor's `+7` carries frames over the threshold that the model's own price keeps under. Grade `capture`.

## Starting cost of the save states

Two of the save states carry higher frame costs than the films recorded from them, so the model starts those films about `7` hblanks too high. `uru_field_run` and `korb3_field_walk` were saved on PCSX-Redux's interpreter core, where a profile of the same frames (`autorun_field_frame_profile.lua`) reads `453..455` and `436..438` hblanks. The recompiler's films read `446..448` and `430..432` ([a frame's interrupts](../engine/frame-cost-terms.md#a-frames-interrupts)).

Starting from the film's own opening level instead (`cutscene-films.py --film-anchor`) helps two films and hurts two: the camera of `korb3` `P2[2]` is off on `292` vsyncs and that of `uru` `P2[32]` on `487`, while `uru` `P2[30]` and `P2[34]` get worse ([the film anchor](../../tooling/walk-film.md)). Grade `capture`.

## `korb3` on its own anchor

On the film's own anchor `korb3` `P2[2]` reaches vsync `495` on retail's frame: the `+4` there is the state's anchor and nothing else. The film ends on retail's vsync and parts in two places between, each on a rung of the frame step. Both sides are read off the ring samples, retail's from the recording and the port's from `LEGAIA_RC_WALK_COST=1` (`engine.cost.csv`, the re-priced sample of each frame). Grade `capture`.

| Band | Retail's samples | The port's samples | Effect |
|---|---|---|---|
| Step `3`, vsyncs `671..804` | `505..507` on a frame that ends before its second vblank, `527..535` on one that takes it; none in between | `502..509`, one `514` at `708` | Retail's frames take the second vblank to vsync `756` and it falls to step `2` sixteen samples later, at `802`. The port takes it once, at `708`, and falls at `758` |
| Step `4`, vsyncs `3763..3874` | over `0x2D0` on every frame (the ring stores the clamp `0x2BC`) | `720..723` from vsync `3757` | The port takes step `3` on three of its first eight frames |

States saved on the film's own core at vsyncs `744..777` and `3764..3788` (`LEGAIA_SAVE_AT`, the recorder's recompiler) give the work of these frames on the interpreter (`retail-exec frame-cost`). Grade `capture`:

| Vsync | Interpreter's work (its ring, no interrupt) | Film's sample | The port's work |
|---|---|---|---|
| `700` | `489..493` | `528..531` | `488` |
| `759..771` | `487..488` | `505..507` | `485` |
| `777..786` | `478..489` | `495..499` | |
| `3764..3788` | `707..712` | past the clamp | `698` |

So the port's work is `2` to `11` hblanks low, not high: the actor pass is `7` of the `11` in the second band (`407` against `400`), and that is [one placed object](#the-actor-pass-of-korb3), since priced. What stood over retail in the first band was the score's volume fade, charged at `13.5` hblanks a vblank where the calc costs `7.9` ([the fade term](../engine/frame-cost-terms.md)); it is now charged at the calc's own cycles. A one-vblank frame outside the fade samples `10..11` over the interpreter's work on this film, against the `13.8` the model charges.

The decoration pass is not short: the interpreter's `208..211` hblanks include the ground emitter's `14`, which the port prices apart (`194..197` without it). The CLUT-cell cycler's `41` hblanks run inside the tick pass on both sides.

## The actor pass of `korb3`

The `7` hblanks are two placed objects, not the effect actors. On the film state at vsync `3760` (`retail-exec actor-draws`) the seven effect parts cost `287071` cycles against the port's `285422`, and the port's price of each placed object is within `350` cycles of retail's except for these:

| Object | Retail | Port, at its spawn values | Cause |
|---|---|---|---|
| `(4800, 0, 3520)`, `72` primitives | `24764` | `12519` | Its script has set the render scale `+0x72` to `0`. Every corner lands on one point, no winding rejects a quad, and all `72` primitives link unseen. |
| `(4800, 0, 2752)`, `82` quads | `15864` | `13030` | Its colour word reads `0x10808080`. The mode byte sends its quads through the depth-cued leaves. |

`WorldToggles::field_cost_placed_live` reads both words off the actor ([derived model](../engine/derived-frame-cost.md)). With it the actor pass reads `311` against `312` at vsync `3930`, where it read `304`. Grade `capture` for the costs, `disassembly` for the two branches (`0x8001B240`, `0x8001B46C`).

## Price against the film states

Set pass by pass against `retail-exec frame-cost` on the hundred-odd states kept inside these films, the port's decoration, ground, fog and actor passes stand within `1` to `3` hblanks of the interpreter on frames that stand at the same place in the scene. `uru`'s tinted bodies read `4` to `6` over. What moves by more is the tick pass: a frame on which several scripts run their ops costs `5` to `20` hblanks over its neighbours, where the port charges every waiting or running script actor one mean (`350` or `551` cycles). Grade `capture`.

A film's camera is not a good measure of a term this small. Pricing a placed object's own path by the branches it takes (`field_cost_placed_static_arm`, opt-in) moves a frame by about one hblank and brings each object to within `92` cycles of retail's. Alone among these terms it sends `bubu2` `P2[2]` from `3` camera vsyncs off to `228` and `conc2` `P2[12]` from `0` to `40`, because both films hold frames within a hblank of a threshold, and it takes `uru` `P2[34]` from `547` to `460`. Grade `capture`.

## The emitter beat in `uru`

On the film's own level the model prices the emitter beat (vsyncs `718..810` of `P2[34]`) `10..13` hblanks under retail, which the anchor's extra `7` hides. `retail-exec frame-cost`, run on a state inside the beat (`captures/film-retail/_w81-s3/uru_p2_34_states`, vsync `790`), shows that every pass is a little short:

| Pass | Port | Retail |
|---|---|---|
| Tick passes (the parts' ticks; an emitter's spawning tick costs `3515` cycles against `838` idle) | `46` | `51` |
| Actor pass | `380` | `384` |
| Decoration | `112` | `114` |
| Ground | `162` | `163.5` |
| Work outside the passes | `4` | `6` |

In the other direction, a frame that spans two vblanks costs `19.5..20` hblanks over its interrupt-free work in these films, and the model charges `22.6`. Grade `capture`.

## Frames that decide the `uru` films

Three frames on the default anchor decide the three `uru` films. Grade `capture`.

| Film | Frame | Port | Retail | Effect |
|---|---|---|---|---|
| `P2[34]` | vsync `716` | `514` | `528` | One hblank short of its second vblank. |
| `P2[32]` | vsync `470` | `511` | `506` | Crosses the `0x1FE` threshold a frame early. The ops from vsync `512` to `761`, the spike frame at `699` included, follow from it. |
| `P2[30]` | the emitter beat's lighter frames | `715`, step `3` | over the `0x2D0` threshold on every frame | Runs them a step short. |
| `P2[30]` | vsyncs `1509..1600`, the spawned record's opening | `721..728`, step `4` throughout | `717..719` on half the frames, over `0x2D0` on the rest | Runs them a vsync long, and from `1888` the two sides sit on opposite halves of a step-`4` frame. |

The `P2[34]` frame at vsync `716` is a difference between two emulator cores. The film was recorded on PCSX-Redux's recompiler, which charges the heavier frames `8..14` hblanks more than the interpreter does. The port stays within `5` hblanks of the interpreter through the beat. The interpreter figures come from `retail-exec frame-cost --interrupts` on the film's own states (`captures/film-retail/_w81-s3/uru_p2_34_states`). Costs of the beat's frames from vsync `701`:

| Source | Frame costs |
|---|---|
| Interpreter | `454`, `451`, `475`, `492`, `515`, `565`, `580`, `576`, `600`, `596` |
| Port | `455`, `455`, `474`, `494`, `514`, `562`, `581`, `581`, `601`, `601` |
| Recompiler's ring (the film) | `457`, `454`, `477`, `500`, `528`, `573`, `587`, `585`, `608`, `610` |

On the interpreter the frame from `715` costs `515` and takes two vsyncs (`525.9` hblanks with the waits), as the port's `514` does. The recompiler's `528` takes three. Grade `capture`.

A correct term can move these films off retail as often as on while the anchor is `7` too high. `P2[34]`'s frame at vsync `434` opens on a four-note vblank and prices `503` on the anchor. Any term that adds `4` hblanks to it, such as a spawned child's `3.6` ([the derived model](../engine/derived-frame-cost.md)), makes it take three vsyncs where retail's `504` takes two. On the film's own level the same frame prices `499` and keeps its length.
On that level, with the parts' ticks and spawns priced, the film keeps retail's frames to vsync `716`, where it costs `509` against the `515` the second vblank needs. Its two-vblank frames cost `528` against `538..542`, because the mean costs per class of pass are `8` hblanks short between them. Grade `capture`.

## The cut frame in `tunnelc` `P2[14]`

`tunnelc` `P2[14]` cuts the camera at `+0x4D2..+0x4FD`, and retail stores `512` hblanks for that frame (vsync `1755`), past the `0x1FE` threshold. Both of the scene's VRAM scrollers fire on that frame: `retail-exec actor-ticks` on a film state at vsync `1752` reads their ticks at `5306` and `5304` cycles where a waiting tick reads `720`, and the interpreter's profile shows each firing tick's GPU syncs. The port priced every scroller at the class mean and fired them a game frame late. It now prices a scroller by whether it fires, and the walk film seats each countdown off the state ([a scroller's tick](../engine/derived-frame-cost.md#a-scrollers-tick)). The cut prices `513`, the film steps `3` from there with retail, and its `rand()` stream agrees end to end. Grade `capture`.

## Smaller differences

- `dolk` `P2[9]`, vsync `846`: not a difference in the game. Retail's vblank falls inside one long tick, whose fade op has run and whose camera op has not, and the recorder samples the words half-written; the next vsync agrees. At `2365` the port's fade-restore frame prices `516` against retail's `504`, across the `0x1FE` rung. Grade `capture`.
- `garmel_songi` (states `_w80-s1/songi_box`), the box frames before Songi: the interpreter reads `250..254` hblanks of work and the port `250`. The interpreter's ring, `252..261`, is `3.1..3.9` over its work, which is the pacer's own measure. The port's passes are `1.8` hblanks under (decoration `-1.7`, actor pass `-1.1`, fog walk `-1.0`, tick pass `+2.1`) and its work outside the passes is `2` under. The fog walk links the same `34` quads on both sides. Grade `capture`.
  The field-sound film's recorder runs PCSX-Redux's recompiler, and its ring reads `263..274` over the box from vsync `117`, where the port prices `249..251`: under the vblank, the port's pad sample lands a vsync earlier, the Cross at vsync `124` is read a frame later, and the box closes one press period late, so both of the record's `0x20B` / `0x209` cues key `8` vsyncs late. Grade `capture`.
- `film_117`, first frame: `retail-exec field-units` itemises the decoration pass at `274048` cycles against the port's `272408`. Box cells with a record that the gate does not draw take a `139`-cycle path which the model prices at `99` (`16` of `17` such cells can be counted from the table). The fog walk keeps `48` half-sheets where the model counts the `34` it links; the `14` below row `0xF0` are kept but not drawn. Pricing the record cells adds `0.2` hblanks and moves neither cue.

## Explanations ruled out

- Charging the work outside the passes at its measured `5.5`. It helps the set with the anchor (the camera is off on `3825` vsyncs, not `4464`) and hurts it without (`3279`, not `2737`: `bylon` `P2[17]`, `nilboa` `P2[11]`, `ropeway` `P2[31]` and `kor5` `P2[3]` leave retail's steps), so it is the anchor's error that it makes up for. Grade `capture`.

Questions the films have answered are in the settled register ([scripts](../../reference/re-settled-threads/field/scripts.md), [camera and drawing](../../reference/re-settled-threads/field/camera-render.md)), and the readings they disproved are in the falsified one ([field scripts](../../reference/re-do-not-re-walk/field-scripts.md), [measurement](../../reference/re-do-not-re-walk/measurement.md)).

## Next step

In this order:

1. The opening frames of `bubu2`: the fog walk is about `4` hblanks under the interpreter's, the actor pass `3`, the interrupts of a frame that spans two vblanks `3`.
2. The anchor: with the model's own price nearer retail than the anchored one, the films can be scored without it.
3. `uru`'s emitter beat: the parts' ticks and the spawning tick. The scene's placed objects that face the camera (`+0x12 & 0x380`, six drawn in the beat) also take the `646`-cycle matrix of `FUN_8001CF50` where the model prices every placed object at the plain `176`.
