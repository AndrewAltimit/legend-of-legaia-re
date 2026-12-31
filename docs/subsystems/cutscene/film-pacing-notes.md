# Cutscenes: films that end off retail

Part of [cutscenes](../cutscene.md). Case notes: the filmed cutscenes whose length or camera still differs from the recording, and the frames where they part.

A field frame lasts as many vsyncs as its work needs. If the port prices a frame on the wrong side of a step threshold (`0x1FE` and `0x2D0` hblanks here), the rest of the scene plays a vsync early or late and the camera follows it. The question is [open](../../reference/open-rev-eng-threads.md#field--locomotion).

## Measurement

[`cutscene-films.py`](../../../scripts/ci/cutscene-films.py) plays the same scene in the port and in retail, and measures the engine's lag at every stop of the record's program counter ([cutscene films](../../tooling/walk-film.md#cutscene-films)). A negative lag means the engine is ahead. Costs are in hblanks. The *anchor* is the starting cost the model takes from the save state's ring of recent frame costs.

## Films that differ

Over the set the camera is off on `442` of `194607` vsyncs, on the model's own price, which is the one used in play and in the baseline. On retail's own frames and `rand()` words (`--seat step,rand`) it is off on `16`, so what is left is frame length. Most field cost terms are on by default; the ones that are off are listed with their reasons in [decided defaults](../engine/decided-defaults.md). Starting from the save state's anchor (`--state-anchor`) puts more films off than it brings back. These films still differ by more than two vsyncs:

| Film | Camera off | Where it differs |
|---|---|---|
| `korb3` `P2[2]` | `216` | vsyncs `668..804`; [below](#korb3-on-its-own-anchor) |
| `uru` `P2[32]` | `209` | vsync `1434`, `721` hblanks against retail's `720`; [below](#frames-that-decide-the-uru-films) |
| `uru` `P2[30]` | `5` | [frames near a rung](#frames-that-decide-the-uru-films) |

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

On the film's own anchor `korb3` `P2[2]` reaches vsync `495` on retail's frame: the `+4` there comes only from the state's anchor. The film ends on retail's vsync and parts in two places between, each on a rung of the frame step. Both sides are read off the ring samples, retail's from the recording and the port's from `LEGAIA_RC_WALK_COST=1` (`engine.cost.csv`, the re-priced sample of each frame). Grade `capture`.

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

A film's camera is not a good measure of a term this small. Pricing a placed object's own path by the branches it takes moves a frame by about one hblank and brings each object to within `92` cycles of retail's. Alone it moved the camera count the wrong way, because `bubu2` `P2[2]` and `conc2` `P2[12]` hold frames within a hblank of a threshold. With the other passes counted as well, neither film changes. Grade `capture`.

Some objects are priced on the wrong arm. Eleven objects of `genesis_vozz_gala` that retail draws through the static arm at `260` cycles each carry a posed bone's price, about `1119`. The frame at vsync `454` then prices `511` where retail's ring reads `503..505`, and the film's camera runs `22` vsyncs off. The static arm's own price puts that film at `0`, and [the counted paths](../engine/derived-frame-cost.md#counted-paths-and-the-recompilers-clock) include it. Grade `capture`.

With the counted paths, `P2[32]` runs `105` vsyncs off instead of `500`, `P2[34]` `145` instead of `355`, and `P2[30]` `293` instead of `105`. Each of them turns on a frame within a few hblanks of a threshold. Grade `capture`.

## The emitter beat in `uru`

The model prices the emitter beat (vsyncs `718..810` of `P2[34]`) `4..12` hblanks under the film, `7` in the median. `retail-exec frame-cost`, run on a state inside the beat (`captures/film-retail/_w81-s3/uru_p2_34_states`, vsync `790`), gives each pass beside the price the class means gave it:

| Pass | Port | Retail |
|---|---|---|
| Tick passes (the parts' ticks; an emitter's spawning tick costs `3515` cycles against `838` idle) | `46` | `51` |
| Actor pass | `380` | `384` |
| Decoration | `112` | `114` |
| Ground | `162` | `163.5` |
| Work outside the passes | `4` | `6` |

In the other direction, a frame that spans two vblanks costs `19.5..20` hblanks over its interrupt-free work in these films, and the model charges `25.8` on the recompiler's clock. Grade `capture`.

## Frames that decide the `uru` films

On the model's own price, run on retail's frames, these are the frames of the three films whose price stands on the other side of a threshold. Grade `capture`.

| Film | Frame | Port | Retail |
|---|---|---|---|
| `P2[30]` | vsync `543` | `514` | `506` |
| `P2[32]` | vsyncs `756` and `758` | `507` | `511` and `513` |
| `P2[34]` | vsync `459` | `510`, one vblank | `528`, two |

`P2[32]` cuts its scene at vsync `1377` and closes its box over the eight frames behind it, and from there to vsync `1499` its frames stand between `717` and `728` hblanks, on both sides of the `720` where the ring stores the clamp and the `721` where the step grows.

Two terms decided that stretch while they were priced by a mean. The cut runs `14` record ops, two of them the actor placement `0x23`, which samples the floor and costs up to `3,651` cycles more than a flag or a jump. The folding box was priced with its rows. Both are now [counted](../engine/derived-frame-cost.md#record-ops-a-folding-box-and-the-ramp-pool).

What is left is the frame at vsync `1434`: retail's own code run from the state before it reads `720` (`retail-exec frame-cost --recompiler-clock --interrupts --pad-exchange --gpu-dma`), the port `721` by less than a tenth of a hblank, and its longer step holds the camera a vsync apart for `209` vsyncs.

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

The port's passes on the `P2[32]` frame were `2` hblanks short in the decoration and ground walks. Both causes are branches in the disassembly, and pricing them ([the counted paths](../engine/derived-frame-cost.md#counted-paths-and-the-recompilers-clock)) lands the two passes on the interpreter's figures. Over the set, on retail's own frames, it takes the share priced within one hblank from `33.4%` to `36.0%` and within three from `66.1%` to `67.4%`.

## The cut frame in `tunnelc` `P2[14]`

`tunnelc` `P2[14]` cuts the camera at `+0x4D2..+0x4FD`, and retail stores `512` hblanks for that frame (vsync `1755`), past the `0x1FE` threshold. Both of the scene's VRAM scrollers fire on that frame: `retail-exec actor-ticks` on a film state at vsync `1752` reads their ticks at `5306` and `5304` cycles where a waiting tick reads `720`, and the interpreter's profile shows each firing tick's GPU syncs. The port priced every scroller at the class mean and fired them a game frame late. It now prices a scroller by whether it fires, and the walk film seats each countdown off the state ([a scroller's tick](../engine/derived-frame-cost.md#a-scrollers-tick)). The cut prices `513`, the film steps `3` from there with retail, and its `rand()` stream agrees end to end. Grade `capture`.

## Smaller differences

- `dolk` `P2[9]`, vsync `846`: not a difference in the game. Retail's vblank falls inside one long tick, whose fade op has run and whose camera op has not, and the recorder samples the words half-written; the next vsync agrees. At `2365` the port's fade-restore frame prices `516` against retail's `504`, across the `0x1FE` rung. Grade `capture`.
- `garmel_songi` (states `_w80-s1/songi_box`), the box frames before Songi: the interpreter reads `250..254` hblanks of work and the port `250`. The interpreter's ring, `252..261`, is `3.1..3.9` over its work, which is the pacer's own measure. The port's passes are `1.8` hblanks under (decoration `-1.7`, actor pass `-1.1`, fog walk `-1.0`, tick pass `+2.1`) and its work outside the passes is `2` under. The fog walk links the same `34` quads on both sides. Grade `capture`.
  The field-sound film's recorder runs PCSX-Redux's recompiler, and its ring reads `263..274` over the box from vsync `117`, where the port prices `249..251`: under the vblank, the port's pad sample lands a vsync earlier, the Cross at vsync `124` is read a frame later, and the box closes one press period late, so both of the record's `0x20B` / `0x209` cues key `8` vsyncs late. Grade `capture`.
- `film_117`, first frame: `retail-exec field-units` itemises the decoration pass at `274048` cycles against the port's `272408`. Box cells with a record that the gate does not draw take a `139`-cycle path which the model prices at `99` (`16` of `17` such cells can be counted from the table). The fog walk keeps `48` half-sheets where the model counts the `34` it links; the `14` below row `0xF0` are kept but not drawn. Pricing the record cells adds `0.2` hblanks and moves neither cue.

## Story films

The [story list](../../tooling/walk-film.md#cutscene-films) holds the long scenes the main set leaves out. Its camera is off on `3334` of `144697` vsyncs, and `24` of its `27` films end within four vsyncs of retail. With retail's steps and `rand()` words seated the same films are off on `18`, so most of it is frame length too. The largest, on PCSX-Redux's recompiler clock:

| Film | Camera off | Lag on the last op |
|---|---|---|
| `conc3_ceremony` | `1174` | `1` |
| `credits_walkaway` | `662` | `-1` |
| `genesis_vozz_touch` | `636` | `-3` |
| `rugi_flyin` | `358` | `-6` |
| `juui1_vortex` | `304` | `-5` |
| `zeto_defeat` | `142` | `1` |

A camera that is one mover step behind on a slow glide counts as off on every vsync of it, so one frame can decide a film's whole count. `credits_edbylon` is the example: the frame at vsync `3511` spans an eight-note vblank, and retail's time and the port's price both stand within half a hblank of `721`. A price a tenth lower puts the film `942` vsyncs off, where it is `4` off now. The count is therefore a poor measure of the price.

Set frame by frame against the recorder, on retail's own steps, the price reads as follows. Frames the ring clamps are left out. Grade `capture`.

| Films | Frames | Within `1` hblank | Within `3` | Within `8` | On the wrong step |
|---|---|---|---|---|---|
| main set | `91089` | `72.2%` | `91.3%` | `96.8%` | `157` |
| story films | `66884` | `77.0%` | `94.6%` | `98.0%` | `176` |

### Retail against its own recordings

Three of these films do not repeat on the emulator. Two more recordings of each, from the same state with the same pad, part from the first and from each other. The rest repeat their camera on every vsync, but for one step in `son_doman`. Grade `capture`.

| Film | Camera apart between recordings, in vsyncs | First at |
|---|---|---|
| `credits_walkaway` | `44` to `590` | `6667` |
| `credits_edbylon` | `43` to `104` | `3220` |
| `conc3_ceremony` | `9` to `41` | `6534` |

No price can hold these films closer to one recording than the recordings hold to each other.

### Frames under a voice line

`juui1_vortex`, `rugi_flyin`, `zeto_defeat` and `zeto_pre` part on frames of five to ten vsyncs. A CD-XA voice line is being read there. `FUN_8003D764` is the read's completion callback: it sends `GetStat` and `GetlocL` by turns, and each answer sends the next. A profile counts `103` CD interrupts a vsync, about `70%` of the CPU, so a frame's work takes `3.3` times as long. The port's lengths are within `1%` of retail's in the median. What decides a film is a whole vsync: `juui1_vortex` runs `2085` hblanks against the port's `2115` at vsync `2923`, with an edge at `2098`. Grade `disassembly` + `capture`.

The frame that starts the clip pays only for the work behind the start. `FUN_8003D53C` runs `9798` to `30294` cycles into the frame on the four lines profiled, and the work ahead of it runs at full speed (`World::field_xa_polled_cost`). Priced under the polls as a whole, `zeto_pre`'s frame at vsync `712` ran six vsyncs where retail's runs five. Grade `capture`.

The clip's end falls inside a frame too, and there the port's law holds only to about a vsync: the emulator holds a data sector back while a command's interrupt is pending, so the pause comes `5.76` vsyncs into `rugi_flyin`'s frame at vsync `180` where the port has it at about `5`. The film's `358` vsyncs follow from that frame. Grade `capture`.

`zeto_defeat`'s frame at vsync `2006` has `0.04` of a hblank left at its fifth vblank. Two retail recordings that hold the same `rand()` word there run it five and six vsyncs, and part the other way on the next one, so the film's `142` vsyncs are the recording's own spread. Grade `capture`.

### Actors the pool guard counts

`garmel`'s cave sheets start with a guard on the number of live actors (`2F 37 0082`, [the pool](../field-ambient-fx.md)). `zeto_defeat` held one or two sheets too many from vsync `1556` on. Two sheets are `2.5` hblanks of work and `8` under a voice line. The cause was that the port's count left out two actors:

- a camera mover, one node of list `0` for as long as a glide runs (`FUN_801DD310`), which `World::actor_pool_top` counts;
- the cave's looping sound emitter (record `4`), which `P2[12]` installs before the save. A film's start seats it (`World::seat_missing_emitters`). In play the record has run and the emitter stands.

With both, the port's part list and its count equal retail's on all `14` states sampled between vsyncs `1420` and `2100`. Grade `disassembly` + `capture`.

The two sets have `28` loads behind a door or a scripted departure. In a free run `21` end on retail's vsync, six end one off and `map01`'s in `genesis_vozz_touch` ends five early. With retail's steps seated all `28` begin on retail's vsync, `23` end on it and the other five end one off, so what `genesis_vozz_touch` loses it loses in the frames before the load. Behind some loads the port's score also stands one or two vblanks from retail's (`juui1_vortex` and `kor5_raise` a vblank late, by their note vblanks), and near a threshold a note on the other side of a frame's opening changes its step: `juui1_vortex`'s frame at `3643` prices `725` where retail's code reads `720`. Grade `capture`.

The seated run cannot show the length of a load behind a movie, because the harness ends that load on the recording's own vsync. Two free runs measure one. Grade `capture`:

| Load behind a movie | Port | Retail |
|---|---|---|
| `town0b` (`attack_wall`) | `339` | `339` |
| `map01` (`zeto_defeat`) | `391` | `391` |

Both are the sum of their reads and the work between them ([doors out of a movie](credits-hold.md#a-door-on-a-seeking-drive)).

### What the camera count does not show

- `zeto_defeat`'s movie hands over to `map01`. The port entered it as a field scene, so every camera word was right and the picture was not: without the overworld's [curvature table](../renderer/frame-setup.md#the-overworld-curvature-table-fun_800271a8) the land lay flat, some `26` rows too high, with no sky. The hand-off now enters a kingdom map as a door does. Grade `capture`.
- The mist over `map01`'s castle in `genesis_vozz_touch` stands in another shape at any one vsync. Its emitter (move-VM record `0xCA6`) writes a random wait into its own operand on every loop (op `0x2F` sub `5`, `24` to `55` ticks), and the first wait is drawn during the scene load, so its phase is a matter of the random stream. Grade `disassembly` + `capture`.

`urudre2_jette` left retail through its random stream. At vsync `2875` one pass raises the particle gate and cuts the camera. Retail's emitter runs behind the system script, so it seats its sheets round the new focus. The port's emitter used the old focus, and its first fog walk aged the new sheets by all the time the gate had been closed. Both orders now follow retail and the film matches it on every vsync. Grade `disassembly` + `capture`.

`op_newgame`'s load of `map01` takes `230` vsyncs against retail's `229`, and the film ends on retail's vsync. Grade `capture`.

## Explanations ruled out

- One more default flip closes the set. Raising the placed objects' branches, the cells' branches or the outside work's measured cost on top of the shipped terms brings single frames nearer retail and moves more films over a rung than it brings back; every combination of the four opt-in terms tried on the eleven films that part reads higher than the plain parts' ticks alone. Grade `capture`.
- Charging the work outside the passes at its measured `5.5`. It helps the set with the anchor (the camera is off on `3825` vsyncs, not `4464`) and hurts it without (`3279`, not `2737`: `bylon` `P2[17]`, `nilboa` `P2[11]`, `ropeway` `P2[31]` and `kor5` `P2[3]` leave retail's steps), so it is the anchor's error that it makes up for. Grade `capture`.

Questions the films have answered are in the settled register ([scripts](../../reference/re-settled-threads/field/scripts.md), [camera and drawing](../../reference/re-settled-threads/field/camera-render.md)), and the readings they disproved are in the falsified one ([field scripts](../../reference/re-do-not-re-walk/field-scripts.md), [measurement](../../reference/re-do-not-re-walk/measurement.md)).

## Next step

In this order:

1. The frames of `juui1_vortex` and `rugi_flyin` whose ring sample stands `14` to `33` hblanks over the port's price around `0x2D0`. That gap is the size of a vblank's work, and neighbouring frames agree within `3`.
2. The actor pass of `ropeway` `P2[31]`, `2900` to `3500` cycles low, and the tick pass of `nilboa` `P2[20]`, `5700` to `9400` low. Neither has a frame near a threshold.
3. `uru`'s emitter beat: the parts' ticks and the spawning tick. The scene's placed objects that face the camera (`+0x12 & 0x380`, six drawn in the beat) also take the `646`-cycle matrix of `FUN_8001CF50` where the model prices every placed object at the plain `176`.
