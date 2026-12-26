# Cutscenes: films that end off retail

Part of [cutscenes](../cutscene.md). Case notes: the filmed cutscenes whose length or camera still differs from the recording, and the frames where they part.

A field frame lasts as many vsyncs as its work needs. If the port prices a frame on the wrong side of a step threshold (`0x1FE` and `0x2D0` hblanks here), the rest of the scene plays a vsync early or late and the camera follows it. The question is [open](../../reference/open-rev-eng-threads.md#field--locomotion).

## Measurement

[`cutscene-films.py`](../../../scripts/ci/cutscene-films.py) plays the same scene in the port and in retail, and measures the engine's lag at every stop of the record's program counter ([cutscene films](../../tooling/walk-film.md#cutscene-films)). A negative lag means the engine is ahead. Costs are in hblanks. The *anchor* is the starting cost the model takes from the save state's ring of recent frame costs.

## Films that differ

Over the set the camera is off on `1185` of `194607` vsyncs on the model's own price, which is what play runs on and what the baseline holds, and on `5367` with the anchor (`--state-anchor`). On retail's own frames (`--seat step`) and `rand()` words (`--seat step,rand`) it is off on `18`, so what is left is frame length. Most field cost terms are on by default; the ones that are off are listed with their reasons in [decided defaults](../engine/decided-defaults.md). These films still differ:

| Film | Camera off, anchored | Unanchored | Where it differs on the model's own price |
|---|---|---|---|
| `bubu2` `P2[2]` | `703` | `2` | |
| `bylon` `P2[17]` | `483` | `1` | |
| `conc2` `P2[12]` | `74` | `0` | |
| `korb3` `P2[2]` | `480` | `214` | vsyncs `672..750`; [below](#korb3-on-its-own-anchor) |
| `nilboa` `P2[11]` | `150` | `0` | |
| `ropeway` `P2[31]` | `971` | `1` | |
| `town0b` `P2[19]` | `544` | `0` | |
| `uru` `P2[30]` | `262` | `105` | [frames near a rung](#frames-that-decide-the-uru-films) |
| `uru` `P2[32]` | `877` | `500` | vsyncs `466` (`511` against `509`) and `758` (`507` against `513`) |
| `uru` `P2[34]` | `816` | `355` | frames at the `0x2D1` rung, `3` to `6` hblanks low (vsyncs `770` and `1577..1673`) |

Every op of `uru` `P2[34]`'s emitter beat runs on retail's vsync; what the count holds is the film's tail (vsyncs `1922..2336`), one frame's phase off. Grade `capture`.

### Price against retail's frames

A camera count is a poor measure of the price: one frame a hblank over a threshold moves the rest of a film. Run on retail's own frames, the price can be set against the recorder's figure frame by frame. Over the `47711` frames both sides open and the ring does not clamp:

| Price | Within `1` hblank | Within `3` | Within `8` | Median error |
|---|---|---|---|---|
| the model's own | `31.1%` | `61.7%` | `90.8%` | `-2` |
| with the anchor | `22.0%` | `52.8%` | `88.3%` | `+2` |

The anchor adds more error than it removes. It is the difference between the state's ring and the model on the film's opening frame, so a difference there is carried to every later frame. The opening frame is priced before the engine has run a pass, so the harness has to seat every count the price reads: the fog pool's records and kept halves come from a walk over a copy of the pool (`walk_film.rs`), and a count left out would read as a free pass and raise the whole film by that pass's price. Grade `capture`.

## Starting cost of the save states

Two of the save states carry higher frame costs than the films recorded from them, so the model starts those films about `7` hblanks too high. `uru_field_run` and `korb3_field_walk` were saved on PCSX-Redux's interpreter core, where a profile of the same frames (`autorun_field_frame_profile.lua`) reads `453..455` and `436..438` hblanks. The recompiler's films read `446..448` and `430..432` ([a frame's interrupts](../engine/frame-cost-terms.md#a-frames-interrupts)).

Starting from the film's own opening level instead (`cutscene-films.py --film-anchor`) no longer helps any of them: the camera of `korb3` `P2[2]` is off on the same `214` vsyncs, and each `uru` film's is off on more ([the film anchor](../../tooling/walk-film.md)). Grade `capture`.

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

On the model's own price the second band keeps retail's step. The first still parts: twelve of its frames between vsyncs `672` and `750` price `506..507`, a few hblanks short of their second vblank, where retail's take it and store `527..530`.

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

A film's camera is not a good measure of a term this small. Pricing a placed object's own path by the branches it takes (`field_cost_placed_static_arm`, opt-in) moves a frame by about one hblank and brings each object to within `92` cycles of retail's. It moves the camera count the wrong way, because `bubu2` `P2[2]` and `conc2` `P2[12]` hold frames within a hblank of a threshold. Grade `capture`.

Some objects are priced on the wrong arm. Eleven objects of `genesis_vozz_gala` that retail draws through the static arm at `260` cycles each carry a posed bone's price, about `1119`. The frame at vsync `454` then prices `511` where retail's ring reads `503..505`, and the film's camera runs `22` vsyncs off. The static arm's own price puts that film at `0`, but over the main set it takes the count from `1185` to `2290` (`koin1b` `P2[5]`, `uru` `P2[32]` and `P2[34]`, `town0b`, `ropeway`), so it stays opt-in. Limiting it to placed objects or to characters does not help: the character half alone reads `2444`. Grade `capture`.

Two of the switches pull these films apart. With the recompiler's clock on, `P2[32]` runs `395` vsyncs off, not `500`, and `P2[34]` `547`, not `355`. With the static arm on, `P2[34]` runs `337` and `P2[32]` `604`. Neither row can be brought back without the terms that [the derived model](../engine/derived-frame-cost.md#reasons-for-the-switches-that-are-off) lists as missing.

## The emitter beat in `uru`

The model prices the emitter beat (vsyncs `718..810` of `P2[34]`) `4..12` hblanks under the film, `7` in the median. `retail-exec frame-cost`, run on a state inside the beat (`captures/film-retail/_w81-s3/uru_p2_34_states`, vsync `790`), gives each pass beside the price the class means gave it:

| Pass | Port | Retail |
|---|---|---|
| Tick passes (the parts' ticks; an emitter's spawning tick costs `3515` cycles against `838` idle) | `46` | `51` |
| Actor pass | `380` | `384` |
| Decoration | `112` | `114` |
| Ground | `162` | `163.5` |
| Work outside the passes | `4` | `6` |

In the other direction, a frame that spans two vblanks costs `19.5..20` hblanks over its interrupt-free work in these films, and the model charges `22.6`. Grade `capture`.

## Frames that decide the `uru` films

On the model's own price, run on retail's frames, these are the frames of the three films whose price stands on the other side of a threshold. Grade `capture`.

| Film | Frame | Port | Retail |
|---|---|---|---|
| `P2[30]` | vsync `543` | `514` | `506` |
| `P2[32]` | vsyncs `756` and `758` | `507` | `511` and `513` |
| `P2[34]` | vsync `459` | `510`, one vblank | `528`, two |

The `P2[34]` frame at vsync `716`, which prices `513` against the film's `528`, shows a difference between two emulator cores. The film was recorded on PCSX-Redux's recompiler, which charges the heavier frames `8..14` hblanks more than the interpreter does. The port stays within `5` hblanks of the interpreter through the beat. The interpreter figures come from `retail-exec frame-cost --interrupts` on the film's own states (`captures/film-retail/_w81-s3/uru_p2_34_states`). Costs of the beat's frames from vsync `701`:

| Source | Frame costs |
|---|---|
| Interpreter | `454`, `451`, `475`, `492`, `515`, `565`, `580`, `576`, `600`, `596` |
| Port | `452`, `453`, `473`, `492`, `513`, `561`, `580`, `580`, `601`, `601` |
| Recompiler's ring (the film) | `457`, `454`, `477`, `500`, `528`, `573`, `587`, `585`, `608`, `610` |

On the interpreter the frame from `715` costs `515` and takes two vsyncs (`525.9` hblanks with the waits), as the port's `513` does. The recompiler's `528` takes three. Grade `capture`.

States saved just ahead of each of the three frames, run on the interpreter with the vblank interrupt and the pad exchange (`retail-exec frame-cost --interrupts --pad-exchange`), give the third measure. Frame costs in order, from the state's vsync:

| Film, state | Interpreter | The film (recompiler) |
|---|---|---|
| `P2[30]`, `530` | `528`, `551`, `528`, `549`, `510`, `533`, `505`, `530` | `512`, `553`, `513`, `545`, `506`, `538`, `503`, `533` |
| `P2[32]`, `745` | `474`, `471`, `494`, `491`, `514`, `511`, `596`, `582` | `471`, `467`, `492`, `492`, `511`, `513`, `592`, `578` |
| `P2[34]`, `446` | `518`, `539`, `505`, `539`, `514`, `539`, `505`, `532` | `514`, `534`, `503`, `534`, `528`, `534`, `500`, `527` |

The two cores agree within `5` hblanks on `21` of these `24` frames and part by `14` to `16` on the other three. That gap is about one vblank interrupt, so one core probably takes a vblank there that the other does not. Several frames stand within `5` hblanks of the `0x1FE` threshold (`510`), so what decides them is smaller than the difference between the two cores. Grade `capture`.

The port's passes on the `P2[32]` frame were `2` hblanks short in the decoration and ground walks. Both causes are branches in the disassembly, and pricing them ([`field_cost_cell_branches`](../engine/derived-frame-cost.md), off) lands the two passes on the interpreter's figures. Over the set, on retail's own frames, it takes the share priced within one hblank from `33.4%` to `36.0%` and within three from `66.1%` to `67.4%`. The camera count goes the other way, `1161` to `1717`: `ropeway` `P2[31]` goes from `1` to `361` and `uru` `P2[34]` from `355` to `922`, while `uru` `P2[30]` and `P2[32]` fall to `105` each.

## The cut frame in `tunnelc` `P2[14]`

`tunnelc` `P2[14]` cuts the camera at `+0x4D2..+0x4FD`, and retail stores `512` hblanks for that frame (vsync `1755`), past the `0x1FE` threshold. Both of the scene's VRAM scrollers fire on that frame: `retail-exec actor-ticks` on a film state at vsync `1752` reads their ticks at `5306` and `5304` cycles where a waiting tick reads `720`, and the interpreter's profile shows each firing tick's GPU syncs. The port priced every scroller at the class mean and fired them a game frame late. It now prices a scroller by whether it fires, and the walk film seats each countdown off the state ([a scroller's tick](../engine/derived-frame-cost.md#a-scrollers-tick)). The cut prices `513`, the film steps `3` from there with retail, and its `rand()` stream agrees end to end. Grade `capture`.

## Smaller differences

- `dolk` `P2[9]`, vsync `846`: not a difference in the game. Retail's vblank falls inside one long tick, whose fade op has run and whose camera op has not, and the recorder samples the words half-written; the next vsync agrees. At `2365` the port's fade-restore frame prices `516` against retail's `504`, across the `0x1FE` rung. Grade `capture`.
- `garmel_songi` (states `_w80-s1/songi_box`), the box frames before Songi: the interpreter reads `250..254` hblanks of work and the port `250`. The interpreter's ring, `252..261`, is `3.1..3.9` over its work, which is the pacer's own measure. The port's passes are `1.8` hblanks under (decoration `-1.7`, actor pass `-1.1`, fog walk `-1.0`, tick pass `+2.1`) and its work outside the passes is `2` under. The fog walk links the same `34` quads on both sides. Grade `capture`.
  The field-sound film's recorder runs PCSX-Redux's recompiler, and its ring reads `263..274` over the box from vsync `117`, where the port prices `249..251`: under the vblank, the port's pad sample lands a vsync earlier, the Cross at vsync `124` is read a frame later, and the box closes one press period late, so both of the record's `0x20B` / `0x209` cues key `8` vsyncs late. Grade `capture`.
- `film_117`, first frame: `retail-exec field-units` itemises the decoration pass at `274048` cycles against the port's `272408`. Box cells with a record that the gate does not draw take a `139`-cycle path which the model prices at `99` (`16` of `17` such cells can be counted from the table). The fog walk keeps `48` half-sheets where the model counts the `34` it links; the `14` below row `0xF0` are kept but not drawn. Pricing the record cells adds `0.2` hblanks and moves neither cue.

## Story films

The [story list](../../tooling/walk-film.md#cutscene-films) holds the long scenes the main set leaves out. Its camera is off on `12479` of `144697` vsyncs, and `24` of its `27` films end within four vsyncs of retail. With retail's steps and `rand()` words seated the same films are off on `288`, so most of it is frame length too. The largest:

| Film | Camera off | Lag on the last op |
|---|---|---|
| `attack_wall` | `2485` | `-6` |
| `conc3_ceremony` | `2341` | `3` |
| `credits_walkaway` | `1388` | `2` |
| `genesis_vozz_touch` | `1145` | `-5` |
| `zeto_defeat` | `1133` | `2` |
| `urudre2_jette` | `1123` | `0` |
| `op_newgame` | `614` | `0` |

One cause spans the list: each film leaves retail on a frame priced on the wrong side of `0x1FE` or `0x2D0`. Three terms put it there: the note count of a score the slot has left, the score fade charged for eleven voices whatever sounds, and `1` to `3` hblanks of the passes. `WorldToggles::field_cost_counted_paths` counts the first two. With it and the other opt-in terms raised, `62.5%` of the frames price within a hblank of retail's against `32.8%`, and the cameras still get worse (`1185` to `2922`, `12858` to `13206`), because a film stands or falls on its few frames within a hblank or two of a rung. So the terms stay off until the passes are as exact. Grade `capture`.

`op_newgame`'s load of `map01` takes `229` vsyncs on both sides; the two vsyncs it ends late are carried in from the scene before. Grade `capture`.

## Explanations ruled out

- One more default flip closes the set. Raising the placed objects' branches, the cells' branches or the outside work's measured cost on top of the shipped terms brings single frames nearer retail and moves more films over a rung than it brings back; every combination of the four opt-in terms tried on the eleven films that part reads higher than the plain parts' ticks alone. Grade `capture`.
- Charging the work outside the passes at its measured `5.5`. It helps the set with the anchor (the camera is off on `3825` vsyncs, not `4464`) and hurts it without (`3279`, not `2737`: `bylon` `P2[17]`, `nilboa` `P2[11]`, `ropeway` `P2[31]` and `kor5` `P2[3]` leave retail's steps), so it is the anchor's error that it makes up for. Grade `capture`.

Questions the films have answered are in the settled register ([scripts](../../reference/re-settled-threads/field/scripts.md), [camera and drawing](../../reference/re-settled-threads/field/camera-render.md)), and the readings they disproved are in the falsified one ([field scripts](../../reference/re-do-not-re-walk/field-scripts.md), [measurement](../../reference/re-do-not-re-walk/measurement.md)).

## Next step

In this order:

1. `uru` `P2[34]`'s frames at the `0x2D1` rung, `3` to `6` hblanks low.
2. `uru`'s emitter beat: the parts' ticks and the spawning tick. The scene's placed objects that face the camera (`+0x12 & 0x380`, six drawn in the beat) also take the `646`-cycle matrix of `FUN_8001CF50` where the model prices every placed object at the plain `176`.
