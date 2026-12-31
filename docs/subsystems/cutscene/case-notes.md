# Cutscene: case notes

Part of [cutscenes](../cutscene.md): measurements of individual scenes, animations and recordings that
support the general rules. The site's
[case-notes page](../../../site/_content/subsystems/cutscene-case-notes.html) describes the same cases and
adds the walk-out animation's clip sequence and the intro skip's timeline.

## Index

| Case | Behaviour it supports | Rule |
|---|---|---|
| [Glides in Nivora, `edson`, `edkorout` and the opening](#glide-waits) | A wait on a glide completes one pass after the mover's last step | [glide wait](timeline-port.md#glide-wait) |
| [Arcs, morphs and door clips](#arcs-and-morphs) | Which waits hold a record, and which do not | [arcs on an NPC](vignette-actors.md#arcs-on-an-npc), [morph and clip waits](vignette-actors.md#morph-and-clip-waits) |
| [Vahn's hand-raise](#vahns-hand-raise) | A clip restart is applied before the pose is drawn | [clip restart](vignette-actors.md#clip-restart-and-draw-order) |
| [APPLY and snap positions](#apply-and-snap-positions), [follow ease](#follow-ease-under-a-script), [walk-on spawns](#walk-on-record-spawns) | Which player position the camera reads | [immediate composition](timeline-model.md#immediate-composition-apply-and-the-snap-arms) |
| [`izumi` revisit](#izumi-revisit) | Smooth camera over a 120-frame glide | [arrival glide](timeline-model.md#izumi-arrival-glide) |
| [`town01`'s opening window](#town01s-opening-window) | The entry script's first ops run before an arrival record | [install slice](opening.md#install-slice-of-the-entry-script) |
| [Title card timing](#title-card-timing) | A title card waits for the dialog pager's automatic press | [title cards](narration.md#title-cards) |
| ["It was the Seru." caption](narration.md#the-it-was-the-seru-caption) | The caption is an image drawn by move-VM parts | [narration](narration.md#the-it-was-the-seru-caption) |
| [The mode switch in Nivora](#the-mode-switch-in-nivora) | The mode switch holds the record until the CD drive is idle | [mode switch](timeline-port.md#mode-switch-and-the-battle-pre-stage) |
| [Voiced frames](#voiced-frames), [Zeto's lines](#zetos-lines) | Frames under a voice clip take longer | [record pacing](record-pacing.md#frames-under-a-voice-clip) |
| [Door load times](#door-load-times), [departure reads](#departure-chunk-reads), [battle returns](#battle-return-times) | Duration of a scene change | [scene loads](credits-hold.md) |
| [Battle transition films](#battle-transition-films) | Look and timing of the transition styles | [field-to-battle transition](battle-intro.md) |
| [Spawns from a door or a talk](#spawns-from-a-door-or-a-talk) | A record a door or a talk starts first runs a game frame later | [pass order](timeline-port.md#pass-order) |
| [The attack on Rim Elm](#the-attack-on-rim-elm) | One scene carried over a movie and a scene change | below |
| [Rim Elm event order](#rim-elm-event-order) | `town01`'s story events run in a fixed order | below |

## Glide waits

The pass-keyed probe (`autorun_field_rand_callers.lua`, `LEGAIA_CTX_PASS=1`) shows a record moving
on one pass after the glide's last step on three records:

| Record | Glide | Ends in the pass at | Record moves on at |
|---|---|---|---|
| `nilboa` `P2[85]` | the third | vsync `829` | `831` |
| `edson` `P2[0]` | `320` frames | pass `278` | `279` |
| `edkorout` `P2[0]` | `530` frames | pass `161` | `162` |

### Fresh mover

`nilboa`'s third glide is `55` frames long at step `2`, armed at vsync `773`: its count runs out
on `828`, the camera takes its last step in the pass at `829` and the record moves on at `831`.
With both readings the port's `P2[85]` reaches each of its ops on retail's vsync through the box
at `1612`.

### Step change under a glide

The opening's `town01` `P2[3]` arms its `460`-frame glide on a step-`2` frame and runs on at step
`4`: the mover takes its last step in the walk at vsync `753` with two of the count left, and the
count runs out two vsyncs later, inside that frame. That is a last step already taken, not one the
next walk owes: retail's record moves on at `757`, and its next glide's mover, armed there behind
the dead one, steps in the same walk. The opening's sound film rings its cue at `1418`, on
retail's vsync.

### Dead mover

`edson`'s `148`-frame glide (armed the pass after the last one ended) and `edkorout`'s `530`-frame
glide (armed in the slice that snapped the camera) both read progress `3` at the next pass, where
`nilboa`'s third, armed with no mover behind the record, reads `0`.

## Arcs and morphs

- `edson` `P2[0]` runs on past the arcs it starts. `edson` `P2[0]` arcs flats `12` and `13` at
  `+0x1E7` / `+0x1F9` and reaches its `4A 34` in the same pass, and `nilboa` `P2[85]` runs on past
  each of its four arcs. `edson`'s flat `12` is clear of `0x400` the pass after the record's first
  slice and the arc it parked on runs.
- `eddoman` `P2[7]` arcs placement `0x16` over 36 frames (`C3 16 01 68 63 46 00 24 00`) and then
  verifies it with `B3 16 0A`; held there, its white flash stays up as long as the retail film's.
- `edson` `P2[0]` flies both Seru across its aerial shot on 470- and 370-frame arcs, waits for the
  320-frame glide (`4C CD`), then clears both halts (`B2 0C 0A`, `B2 0D 0A`) and re-stages them at
  once: the shot lasts the glide, about 300 vsyncs in the retail film, not the arcs (disc-gated
  `edson_aerial_shot_disc`).
- `deroa` `P2[9]` clears the player's halt bit under a `C1 F8 00 54` leg, re-seats Vahn with
  `A3 F8 0F 75` and the leg walks on from the seat, a step past it on the seat's own frame since
  the kernel steps after the slice. The retail film has every frame of it.
- `edlast`'s lily closes on the morph wait (`AC 00 0A`, `AB 00 0D`, `AC 00 0B`, `AD 00 0B`) and
  holds the shot about 520 vsyncs.
- `edkorout` `P2[0]` seats placement 9 on move `21` and waits about 95 vsyncs for it before move
  `22`.
- `edbylon` `P2[19]` swings the dojo door (`AC 04 07`, `AC 04 01`, `AB 04 03`, `B1 04 00`) and
  holds the door shot with `AC 04 08` / `AD 04 08` for the 30-frame swing, about 60 vsyncs, before
  the pull-back (`World::object_prop_clip_running`; disc-gated `edbylon_door_spin_disc`). The
  record closes the door with the same spin (`AB 04 07` reverses the clip, `AD 04 08` at
  `+0x393`), so the `AC 04 08` before it has to clear the latch the opening swing left. A retail
  film of the chain holds this shot `380` vsyncs against the engine's `380` ticks with both spins
  in place.
- `bylon` `P2[12]`, the dinner's opening, opens the meal hall door with `CC 04 36` (`|= 0x28A`,
  re-seat on the last frame and hold), and a context word still holding the spawn's `4C 35`
  restart moved only the reverse bit, leaving the door shut through the dinner (disc-gated
  `bylon_dinner_disc`).

## Vahn's hand-raise

The New Game opening's walk-out shows a clip restart step by step. Vahn raises a hand to his head
(scene record 45, clamped), holds it there (record 46), and lowers it by binding record 45 again
with restart and reverse raised. A PCSX-Redux film from `s2_rimelm_town01` draws record 45 from
cursor `8` on its bind frame, steps it `8` on every second vsync at frame step `2`, and draws the
reversed clip from cursor `136`. Emitted before its step, it drew record 45's frame `0`, the hand
at Vahn's side, for one vsync between the hand on his head and the hand coming down (disc-gated
`opening_hand_on_head`).

The record that waits on the raise sees the clip's end on the same frame. The spin on Vahn's
hand-raise (`AD F8 08`) sees the end latch the frame record 46 lands its last step and binds
record 47 on that frame (vsync `1558`). The poke of the idle base that ends the hand-lowering
binds the party clip at cursor `0` on the poke frame, as retail's `+0x5E = 2`, `+0x68 = 0` at
vsync `1628`. The opening's three beats then hold `38`, `34` and `36` vsyncs on both.

### NPC clips on the same rule

A walk film of `town01_npc16_dialogue_first_page` draws each villager's new clip from cursor `8`
on the frame it binds. In `vozz_ozma_hatching_hover`, `P2[17]` seats flat `7` on party clip `16`
with `CC 07 51 .. 80 10`, and retail draws it from cursor `16` on the seat's pass.

## APPLY and snap positions

`garmel`'s teleporters move the player across the map, apply, and glide on in one record. `retock`
`P2[17]` applies a 70-frame glide and then walks the player (`45 C0 46 00`, `C1 F8 04 45`), and
retail's focus holds `-13376` on Z for the whole walk. With the snap arms, `tunnelc` `P2[14]`'s
arms land the focus on the poke's seat, `-6592`, where a snap read behind the step would land on
`-6584`.

## Follow ease under a script

`conc2` `P2[13]` raises scratchpad bit `0x10000` around a walk, and the camera walks with the
party. `town01` `P2[4]` raises the bit and walks Vahn west from vsync `91`, and the retail ease
waits for the floor to fall at `109`.

## Walk-on record spawns

- `korb3` `P2[2]`: the walk-on frame's pin shows the frame that spawns a record still easing on
  the lock the tick read before its pad step.
- `garmel` `P2[0]`'s record moves Vahn from its first slice, and retail's focus holds the tick's
  `z` (`8000`) under the new zone's pitch while he stands at `8016`.
- In `tunnelc` `P2[5]` the tick's settle leaves Vahn at `y` `-24` and the ease composes there (eye
  Y `569`), then the record's `[4C 39]` stores the floor `-608` into `+0x16` (`0x801E10B8`) and
  snaps on it (eye Y `3671`). The source is a store-and-entry breakpoint film of the player words,
  the eye and the tick's entries (`autorun_field_walk_film.lua`'s `LEGAIA_WRITES`).
- `town0e` `P2[6]` opens on a `45` glide, and retail's spawn frame shows the focus on the player
  under the composer's pitch `470` and yaw `0` before the glide's first step leaves from there.

## Spawns from a door or a talk

The per-frame walk of actor list `0` (`FUN_8002519C`) reaches a record on the frame another node
spawns it, if the spawner has a node behind it. The scripts of a touched object and of a talk run on
list `2`, after the whole of list `0`, so a record they spawn with op `0x44` first runs on the next
game frame, and so does an actor or a camera glide they start. The camera mover is on list `0` too. If
one is still running when such a script writes the camera, it has already taken the frame's step, and
its first step toward the new target comes a frame later (`CameraRig::glide_arm_behind_mover`).
`vozz` `P1[7]` re-aims a running glide this way at vsync `1312`, and retail's yaw there still moves
toward the old target.

`town0b`'s house door `P0[34]` starts `P2[7]` (`44 66`), the house scene after the
attack. Retail holds the record on its first byte for a game frame. Run in the same frame, the
whole scene stood a frame ahead of the film.

In the same scene flat `0x4B` lands his walk while a text box is up, and the record moves him
(`CC 4B 51`) in the slice after the box. The landing holds him for the rest of that game frame only.

Port: `World::record_spawn_waits_a_walk`, `World::appended_actor_ticks_this_walk`,
`World::step_legs_under_box`. Grade: `disassembly` + `capture`.

## `izumi` revisit

A film of the revisit
([`autorun_camera_glide_film.lua`](../../../scripts/pcsx-redux/autorun_camera_glide_film.lua) on
`izumi_arrival_revisit`, 240 vsyncs) finds no mover live, step `2`, and the camera standing on
pitch `334`, yaw `0`, eye `(-111, 567, 14296)`, `H` `768` throughout, which is the pose the engine
seeded from that state also holds.

## `town01`'s opening window

`P1[0]` sets the walking tile window `46 24 F6 FA 08 0E` (`(-10, -6, 8, 14)`), and the opening
record `P2[3]` then sets `46 24 EF F3 0A 1F` (`(-17, -13, 10, 31)`), the window the
`rim_elm_zoom_intro` capture holds through the establishing pan. With the record stepped first,
the walking window stood for the whole pan, and the [crop and the actor
cull](../engine/fidelity.md#the-crop-and-the-cull-hold-under-a-scripted-shot) hid most of Rim Elm
while the camera closed on Vahn's house. Pinned by
`crates/engine-session/tests/town01_opening_view_window_disc.rs`.

## Title card timing

A per-vsync capture of the zero-input opening off `s1_newgame_field`
([`autorun_audio_timeline.lua`](../../../scripts/pcsx-redux/autorun_audio_timeline.lua) logging
the pager state `0x801F2734`, beside `autorun_opdeene_pacing.lua`'s record PC) holds `map01`'s
`P2[38]` on its card (`+0x72`) for 100 vsyncs: states `2`, `11` while the three lines type,
`0x19`, the press, then `4`, the rows held by the `0x24` continuation behind the page. The blank
card at `+0xF2` loads into those rows and scrolls them out (`5`, `12`, `11`, `15`, `0x19`) for 38
vsyncs; `opurud`'s blank page at `+0xA5` takes 20.

Retail recordings of `map01`'s card on the NA and the Spanish disc put the ink of its three lines
at `y = 92`, `107` and `122` (the pager's 15-line row pitch) from one shared left edge at
`x = 56`.

## The mode switch in Nivora

`nilboa` `P2[85]` holds its `4C 53` from vsync `930` to `940` in the retail film of
`nivora_cutscene_delilas_intro`, two of those passes on the stage-`1` CD-idle poll
(`FUN_8003DE7C(1)`). The port waits on that poll in the retail-faithful load holds, and its switch
holds over the same vsyncs. With the poll stepped past, the record cut to its next shot `12`
vsyncs early and left the switch at stage `1`.

In the film the loader is the music poller's post-swap pre-stage: the swap attaches at vsync
`838`, an `8`-sector read follows at `840`, and `FUN_80052770` reads `PLAYER1`'s head (`16`
sectors, `860`) and its first sections (`4`, `4` and `7` sectors at `888`, `904`, `920`) through
`FUN_800559EC`. The switch starts at `930` with the `7`-sector read in flight; the poll reads it
busy at `932` and `934` and done at `936` (disc probe of `FUN_8003DE7C`, `FUN_8003E800` and
`FUN_801D65D8` under the film's pad).

The read times come from a breakpoint film of both words with the CPU cycle on this film and on
`uru_field_run`: `7_706_5xx` for four sectors, `8_384_5xx` for seven, `10_416_6xx` for sixteen.
The scene-load law (`chunk_stream_vsyncs`, fitted on door hops from the frame the departure issues
its chunk) reads these reads `216_750` cycles longer and put each four-sector section a frame
late.

Other saved states give the same clock:

- `nilboa`'s Delilas intro: the attach on vsync `838`, the read from `840`.
- `uru` `P2[32]` restarts the loader at vsync `31`, and the head read issues on `35`, as retail's
  does. Every consumer of `FUN_8003DE7C(1)` reads that one drive: the mode switch, a departure's
  state `1`, the side-band slot's stages `0` and `1`, and the BGM slot's
  ([bgm-swap](../audio/bgm-swap.md)).
- `noaru`'s save stands `3` vsyncs into a `9`-sector section and its poll finds it done on row
  `13`; `conc2`'s stands `12` into a `PLAYER` head and is done on row `8`. The timeout word was
  watched under `noaru`'s pre-stage.

## Voiced frames

| Case | Frames | CPU time over own work | Own work, mean hblanks |
|---|---|---|---|
| `garmel` `P2[12]`'s line (Zeto's appearance) | 90 | `2.77` | `531` |
| `garmel` record 14's line (Zeto's defeat, `garmel_zeto_defeat_pre_line`, 171 vsyncs before its first line, Cross every 20 vsyncs) | 66 | `2.77` | `497` |
| `rugi` `P2[72]`'s flight in (`juui1_vortex_exit_flash`, Cross every 8) | 67 | `2.80` | `820` |
| `retock`'s inn stay | 34 | `2.82` | `301` |

A loaded frame also works more than its unloaded neighbours (each extra vsync's vblank among it):
the inn's `301` against `278`, Zeto's lines `40` to `80` over the unloaded frames after them.

Profiled pass by pass, the ratio of frame time to own work is `3.316` over Zeto's appearance (33
frames, own work `390..490` rising as his model draws, the actor render pass `FUN_8001D140` from
`209` to `353`), `3.347` over the inn (34 frames of `248`) and `3.369` over the flight into `rugi`
(24 frames of `576..660`). Priced that way, `rugi`'s flight holds clip `7` `712` vsyncs and starts
the leg at `398`, retail's own figures, and `inn_stay` reads `1` vsync.

`retock`'s inn stay also shows the seek before a one-shot. Its breakpoint trace
(`autorun_field_cd_trace.lua` from `retock_inn_stay_prompt`,
`captures/film-retail/_w79-s2/inn_stay_cd`) issues the `CdlSeekL` `22` hblanks into the one-shot's
frame and the next command `1811532` cycles later, PCSX-Redux's four sector times
(`FIELD_XA_SEEK_SETTLE_VSYNCS`); the one-shot's frame and the one after it cost `285` and `276`
hblanks and run two vsyncs each, and the polls load every frame from the third (`836..890`
hblanks, four vsyncs). `retock`'s inn stay (the rest cue's clip over `276`-hblank frames) runs
every loaded frame `4` vsyncs on retail (the ring's clamped `700`, so past `0x2D0` and under
`1052`).

## Zeto's lines

### Length of the appearance

`garmel` `P2[12]` (Zeto's appearance, from `chapter2_garmel_pre_zeto`, on the recompiler and the
interpreter alike) runs at step `2` and two vsyncs a frame up to the line at `+0x43F`, then at
step `4` and six to seven vsyncs a frame, its ring entries at the clamp (`700`), until the drive
word `0x8007BC20` clears `554` vsyncs after the start; its `270`-frame wait at `+0x544` takes
`393` vsyncs. Before the line, and in the opening chain, which has no voice, the waits fit the
[wait rule](record-pacing.md#wait-length). With a console's timing `garmel` `P2[12]`'s wait takes
`268` vsyncs and the beat from the seek to the `36 FF FF` after the wait `566`.

Retail runs Zeto's first loaded frames five vsyncs and the rest six or seven, straddling the
six-vsync rung by a few hblanks, so that line's length rides on a price error of about `5` per
cent.

### Span

The [span rule](record-pacing.md#span-of-a-loaded-frame) holds on 90 of the 92 loaded frames, the
other two at the step's floor, and on every unloaded one. No loaded frame stands within `7.9`
hblanks of a rung, so the line's length is set by the frames' price, not the span rule. From the
line's second half retail's frames run `1407..1484` hblanks (own work about `425..447`): the
unloaded price of the frames Zeto stands in past his rise. On a retail state at vsync `700` of the
line (`captures/film-retail/_w80-s3/garmel_zeto_states`) the actor render pass runs `267.7`
hblanks: its eight one-packet arcs cost their rings' columns, and the field cost terms price the
frame's models and placed meshes by their outcomes ([the terms
together](../engine/frame-cost-terms.md#the-field-cost-terms-together)). With both in the price,
the line's cue and music land on retail's vsyncs (`garmel_zeto`'s heard offset `2`, its cue `0`).

### First frame of the defeat line

The Zeto's-defeat trace reads the one-shot at vsync `166`, that frame's CPU time `1109` hblanks
against `347..361` for the frames before it and `1122..1167` for the frames after, and the frame
runs `5` vsyncs at step `2`. The pacer stores that time in its ring, so the next frame already
runs at step `4`. Priced unloaded, that frame would stay two vsyncs long and the step `2`, putting
every loaded frame of the line on another grid than retail's; with the stretch the filmed camera
rows off retail read `204` over Zeto's defeat (`700` vsyncs), `38` over the shorter defeat film
and `48` over the approach.

### CLUT fades

The record fades flat `29`'s CLUT cells twice in a row, `CC 1D 61 .. 08 00` at `+0x2EC` and again
at `+0x2FD`. Retail's record parks there three frames (`+0x9E` reads `0x2FD` from vsync `167` to
`182`), and the port's does too (`World::spawn_held_clut_cell_fx`, `ClutFadeHolder`), so the swap
of flats `29` and `30` and the morph arm keep retail's frames. With the morph's draw priced on the
frame that arms it, the record's ops land on retail's vsyncs and the line's `545` vsyncs run on
retail's frame grid; camera rows off read `122` and placements off `0`, and the other `garmel`
defeat film `0`.

### End of the line

The trace with the drive word's clear stamped reads the clear `381.3` vsyncs after the one-shot,
`18` past the clip's `0x16B`, as a battle module's line of that span reads
(`frame_clock::xa_read_tail_vsyncs`, which the field's drive word holds for; `garmel` `P2[12]`'s
`0x216` line keeps its `20`). The clear lands `3.4` vsyncs into the frame that opens `378` vsyncs
after the one-shot, and that frame runs `5` vsyncs where one loaded to its end runs `6`. With both
the film's camera rows agree on all `699`.

### Cost of the appearance

The appearance's extra cost is the actor draw pass. A per-routine profile of the same line
([`autorun_field_frame_profile.lua`](../../../scripts/pcsx-redux/autorun_field_frame_profile.lua),
Cross every 20 vsyncs as the trace ran) reads `FUN_8001D140`, called once a frame for each of the
five actor lists. Before the line the lists cost `30`, `49`, `0`, `111` and `31` hblanks; through
the line the second costs about `150` and the first empties, about `60` over the frame's pre-line
work, with the decoration pass at its pre-line `108`. (The profile's interrupt split holds over
the line's first `200` vsyncs and not past them; there the calls are scaled by the decoration
pass's own ratio.)

### Models behind the camera

Two models leave the walk under the camera's dolly on both sides. The dolly carries the eye past
the party's two placements (flat `27` and `28`), whose view depth `+0x34` (the `MVMVA` of the
origin at `0x8001AE20`) falls under `0xA1` and then below zero, and the kind-`1` arm drops them
there (`slti v0,v0,0xa1` at `0x8001AE9C`; `+0x52 & 0x20` is clear): the walk film's actor columns
read `64` and `832` on the frame the first goes, `-2793` and `-3560` from the end of the dolly to
the cut. The engine's near reject drops the same two (`npc_models` `3` to `1`), and so do both
play hosts' NPC passes at retail's vantage (`field_view_window::npc_near_rejected`, the kernel
`World::field_npc_near_rejected` shares with the cost model); the frames agree: rendered at four
states through the crossing in PSX mode and the clean rasteriser, the port shows the same heads
leaving at the same frames (`0.999..1.000` and `0.992..0.997`). The retail pass drops `37` hblanks
there (`retail-exec frame-cost`, `299` to `262`).

### Clip arm

Zeto's clip arm costs more than the dispatcher's price. His actor's `+0x42` is up while he rises
out of the teleport pad, so each of his six objects goes through `FUN_8001C204` and the TMD
renderer `FUN_8002735C` (`0x8001BC34..0x8001BD88`), `90356..121407` cycles a frame, about three
times his price through the dispatcher. Priced by its own units
([engine](../engine/derived-frame-cost.md)), the engine's step-`4` frames over the line cost a
median `435` (retail `444`) and run `91` frames at `6.09` vsyncs (retail `90`, `6.12`). Grade
`capture` for the depths and the frames, `disassembly` for the arm.

## Door load times

| Door | Mode-`2` vsyncs | Step | Conditions |
|---|---|---|---|
| `juui1` -> `rugi` | `240` | `3` | the track word on the park sentinel, no source to close |
| `korb2` -> `doman` | `242` | `3` | |
| `retockin` -> `jagaroom`, `tunnela` -> `rayman2` | `241` | `2` | |
| `map03` -> `son` | `185` | `3` | music kept |
| `kor` -> `koin2`, `balden` -> `balden2` | `184` | `2` | music kept |

A scene change out of a movie reads the field overlay (PROT 0897) back over the movie player's
before its init runs, so the init's counter zero stands `42` vsyncs into mode `2`, as on a battle
return, where a door's stands `3` or `4` in. Two PCSX-Redux films agree on it. The reads a
door has already made account for the rest ([doors out of a movie](credits-hold.md#a-door-on-a-seeking-drive)):

| Movie's scene change | Mode-`2` vsyncs | From the zero |
|---|---|---|
| `town01` -> `town0b` (`MV2.STR`) | `339` | `297` |
| `garmel` -> `map01` | `391` | `349` |

The screen is black through all of it, and play skips the load
unless the load holds are on.

## Departure chunk reads

Door hops with [`autorun_door_hop.lua`](../../../scripts/pcsx-redux/autorun_door_hop.lua)'s
`depart.csv` (`LEGAIA_DEPART_CSV=1`, the countdown `gp+0x710` a vsync) read mode `0x02` `76`
vsyncs after the seed behind `jagaroom`'s `143` sectors, `84` behind `koin2`'s and `balden2`'s
`163` and `92` behind `rayman2`'s `181`, all at step `2`, each where the rule puts it.

`map02` -> `stone` (`127` sectors, `78` at step `3`) reads one frame past the rule, and the frame
is not the door's: breakpoints on the actor's states hold it in state 1 for `6` vsyncs there (none
on `ropeway` -> `map02`), behind a `4`-sector read of the battle-mesh assembly `FUN_80052770`
(through `FUN_800559EC`), which streams the party's battle data in steps for about `190` vsyncs
after a scene entry. The hop left `map02` inside that window; a departure taken later finds the CD
idle. On `korout_field_door_hop` retail's state 1 waits from vsync `9` to the chunk read at `17`;
the engine's spends seven vsyncs there.

`opurud` -> `map01` in the opening (`129` sectors, step `3` then `2`) is the door that shows which
sector the drive waits on. Counted from the vsync of the issuing frame
([`autorun_departure_read_phase.lua`](../../../scripts/pcsx-redux/autorun_departure_read_phase.lua)):

| Vsync | Event | Driver's sectors left |
|---|---|---|
| `8343.09` | state 2 issues the read; `CdlReadN` at `.11` | `129` |
| `8343.92` | first sector | `129` to `128` |
| `8355.92` | second sector, `12.8` vsyncs after the command | `128` to `127` |
| `8406.74` | last sector; `CdlPause` goes out | `1` to `0` |
| `8406.76` | the pause completes, the driver is idle | `0` |
| `8407.10` | state 3's poll finds the read done | |
| `8409.09` | state 4 hands off; mode `0x02` reads at `8410` | |

The issue and the poll sit `51_681` and `56_141` cycles into their frames, a hundredth of a vsync
apart, so where an actor ticks in its frame plays no part. The read is done a third of a vsync
ahead of the poll. Grade `disassembly` + `capture`.

## Battle return times

| Fight | Retail vsyncs | Model |
|---|---|---|
| `garmel` | `307` | `306` |
| `gaza2` (`korb3`) | `281` | `283` |
| `jou` | `324` | `324` |
| `map01` | `346` | `346` |
| `rugi` | `354` | `354` |
| `town0b` | `424` | `425` |
| `rikuroa` | `424` | `423` |
| `ropeway` | `429` | `431` |

`garmel`'s boss and `gaza2` read one track block; the three with a streamed pack (`town0b`,
`rikuroa`, `ropeway`) are the longest.

A return left on frames of three vsyncs starts its reads two vsyncs later: the frame that stores
mode `2` and the one the overlay's read ends in each run a step. `rugi` and `map03`'s flee leave so.
`ropeway` leaves on step `2` on retail and on step `3` in the port, whose exit-fade frames price over
the rung ([below](#battle-fade-step)), so its load runs two vsyncs longer than its reads say.
What the sum misses elsewhere is the decode: the walk of the main entry beside it is a flat
`5.72` vsyncs, and the traced returns scatter about it by a vsync or two.

### Battle fade step

`ropeway`'s calm fade frames cost `496..509` hblanks on retail and the last results-hold pass
`540`; that entry leaves the ring sixteen passes into the fade (vsync `739`), where the step drops
to `2`. The census prices the same frames `517..521`: the calm victory frames of the full-party
films read `15..25` hblanks over retail (`garmel`, `jou`, `ropeway`, `gaza2`) and the lone
members' `0..20` under. The HUD term (`hud_template_work`) holds half of the full parties' excess:
the victory's template tick links `18` packets against the intercept's `92`. Priced for the
sequencer's frames alone it moved `ropeway`'s results hold `255` to `350`, its step change
re-timing the `575` cue. On the flee the escape exit's passes run step `3` from `119` vsyncs past
the signal, where retail's cost crosses the edge (`460` rising to `534`), and the port holds step
`2` through the escape arm, so its exit pass lands a vsync early (`194` against `195`).

## Battle transition films

### Seeder draws in `kor`

A capture of a walked kor encounter (`scripts/pcsx-redux/autorun_battle_intro_rand.lua`, tile
shatter at sub-style `0`) counts 706 calls between the init's entry and its return, reads the seed
word `0x09632944` before and `0x0D59BDA2` after (the BIOS step applied 706 times), and counts none
from there to the battle mode. The tile records it dumps at the init's return carry all 256 seeded
delays (`+0x0A`) equal to `rand() % 5000` over that stream past the 450 corner draws.

### Spin-up films

The retail film of `vozz`'s Viguro pair (`3E FF 0A`, row `10`: flags bit `0x80`, monster `0x4A`,
the selector's spin-up arm) shows the uncleared display: the field stays up behind the confetti
and the centre turns into a white burst.

A PCSX-Redux run of the style (the scatter film's exit state, its selector inputs written on the
first frame) reads entity clocks `0, 2, 6, 9, 12, ...`. One call per clock unit put the additive
patches `53` px out on average at clock `36`, colour `88`, where retail's ordering table holds
them at `31..39` px, colour `115..117`. The init's two spin-up parts (`0x801D20F0` / `0x801D2134`)
already draw through the part runtime: their `+0x54` / `+0xB6` follow the same run's tick log
value for value, and the disc they draw matches the radial profile of retail's `GT3` packets (each
quad cut into sixteen on texture bank `3`).

### Scatter films

A PCSX-Redux film of formation `[136]` (slot-0 monster `0x88`) from `retona_field_card_boot`, made
with the harvester's `LEGAIA_INTRO_SHOTS` (a screenshot every vsync from the field exit, the frame
step and floor beside it, and a state at the exit), reads step `3` and floor `3` through the style
and the display changing every third vsync. A vacated pixel reads `31, 31, 25, 25, 19, 19` on
consecutive frames: six levels a buffer every two frames, the pairs the two-buffer model
reproduces. Grade `capture`.

The engine side of the film is the retail-compare child for `retona_field_card_boot` run with
`--battle 11` (the row the harvester's `LEGAIA_WANT=136` rolled), `--screenshot-every 1` and
`LEGAIA_BATTLE_ARM_TICK=120`, so the fight is armed out of a field the window has drawn.

With the display model held still between steps and the top-left fill rule in the rasteriser, the
scatter film reads `.629` at zero lag and `.687` at its best pairing (`.535` / `.589` before).
Grade `capture`: the CPU model, run over a retail frame's own packets and the buffer that frame
drew over (a PCSX-Redux state every vsync and its ordering table), lands within about one 5-bit
level of the buffer the frame left, radius by radius from the starburst's centre.

### Swirl films

The swirl film reads `.663` at its best pairing (`.641` when the port turned whole quads about the
origin). A retail film of the style (the `retona` exit state with slot-0 monster `0xB5` poked into
the selector input) scores `.641` against the engine's at its best pairing, `.636` composed from
scratch, with the late bands turned as whole quads.

Against the clock the two run close until the discs peak. Read on the style's own clock (the
retail film of `karisto_sol_pre_encounter` with slot-0 `0xB5`, its clock counted from the store of
mode `9`; the port's `play-window --scene map03 --battle cell:B5 --retail` with the arm held until
the field is drawn), the late phase's dark opens on both at clock `95` to `98` and the white tail
rises on both at `230`. Between them the port's centre disc grows from clock `125` where retail's
grows from `131`, peaks smaller (a white radius of `74` pixels at `149` against `91` at `158`) and
shrinks back to `22` by `176` where retail's holds `29` from `188`, so the second dark phase opens
nine to fifteen clocks early: retail's frames from `161` to `227` match the port's from `12` to
`33` clocks earlier. Both washes take the frame's mean down at the same rate once it starts, so
the difference is where the discs stop redrawing the centre, not the drain. The discs' waits are
retail's (`0x28` to `0xA0` on the second to fifth, stored in the delay slots of the following
spawns, `0x801CF048..0x801CF0A8`). Grade `capture`.

### One fight under every style

From `karisto_sol_pre_encounter` the scatter's and the swirl's frames stand on the port's, patch
for patch, and the curtain's row and column grids, its stretch and its fade match, the port a few
vsyncs ahead where its fight is armed without a walked roll. On a walked `map03` fight filmed
under each style, the field brightens to yellow-green where its patches cross, on retail and in
the port.

### Walked and scripted entries

- A PCSX-Redux trace from the exit state reads the handler one vsync after the mode-`8` store, the
  pixel loop over the next three and a half, and the entity's first tick five vsyncs after the
  store, in the vsync the init stores mode `9`. The films of the two `retona` intros and the Queen
  Bee ambush have no CD read in flight.
- Matched on the radial brightness profile of the starburst, the engine film then runs about
  thirteen vsyncs ahead of retail's, six fewer than without the window; about three of those are
  the frame retail's double-buffered display shows a draw after the tick that built it, and the
  starburst's halo, larger and brighter in the engine at the same transition clock, accounts for
  most of the rest of the profile fit.
- A per-vsync PCSX-Redux log of a walked `teien` fight reads the order against the first vsync
  showing mode `8` (`T`): the field sequence stopped at `T + 4`, mode `9` at `T + 8`, the
  battle-start cue's voices at `T + 10`, mode `0x14` at `T + 141`; the window is longer than the
  six-vsync minimum there, the state loaded eleven vsyncs before the roll.
- `karisto_sol_pre_encounter`, a world-map roll at step `3` through the same reader, rolls on
  vsync `36`, reads mode `8` from `39` and stores the battle-start cue on `46`, which the port
  matches.
- In `vozz_genesis_tree_songi` (a scripted fight) the ambient emitter draws its `84` words there,
  on the frame that stores mode `8`.

### Starburst on film

On the scatter film the parts are the white starburst with a blue core that grows at the screen
centre from about the twenty-fifth vsync until it fills the frame. A breakpoint on the part tick
logs their state frame by frame, and the packets the film's ordering table holds 42 vsyncs past
the exit sit where the transition's GTE file puts that state (the eight-ray star's tips 131..133
pixels out, the tinted rings' 53..59). On the shatter (a film of formation `[33, 68]` from the
same state), its one part is the fan of thin rays behind the flying tiles. Grade `capture`.

## The attack on Rim Elm

The attack starts at the Wall, with the Elder, and runs over a movie into another scene.

| Step | Where | What starts it |
|---|---|---|
| The Elder's talk | `town01` `P1[40]` | the player, once flag `0x146` is up |
| Zeto appears at the Wall | `town01` `P2[25]` | the talk's `44 72` |
| The Wall falls | `MV2.STR` | the record's `4C E2 01` |
| The Mist comes in | `town0b` `P2[26]` | the entry script |
| Gimard | battle | the end of `P2[26]` |

On a film of the whole scene, with the engine seated on retail's frames, the camera differs on `5`
of `4084` vsyncs and no actor stands, turns or animates differently.

## Rim Elm event order

After the naming, `town01`'s story events run in a fixed order. Each is a partition-2 record gated on
the system flags the previous one raised, so if the port plays them in another order, one of the gates
is wrong.

| Event | Record | Starts on | Raises |
|---|---|---|---|
| The Elder at the Genesis Tree | `P2[3]` | the opening chain's walk-on trigger | `0x225` |
| Mei finds Vahn below the garden gate | `P2[4]` | the walk-on band at `(18..22, 26)` / `(18, 24..25)` | `0x226` |
| The measuring at Vahn's house | `P2[5]` | Vahn's front door, `P0[29]` (`44 5E` while `0x226` is up and `0x227` is not) | `0x227` |
| The hunters' return | `P2[6]` | Tetsu's talk, `P1[10]` (`44 5F` on "Nothing in particular" once `0x20C` is up) | `0x22E` |

`P2[6]` ends by seating Vahn on tile `(92, 62)`, whose walk-on trigger starts `P2[20]`: the Elder
leaves Mei's house, then Val and Nene talk before its door.

`P2[3]` also raises `0x234` and `0x235` as its last writes (`+0x90D`), and no field script on the disc
clears either. The Elder's talk in his house (`town01` `P1[40]`) tests them before anything else:
with both down it turns the camera to `(3936, 11860)`, outside the house, and speaks over it. That
arm cannot be reached in a New Game. It runs only in a scene entered without the opening (the scene
picker, a debug seat), and the picture behind the text box is black there. Retail draws the same
black picture when the two bits are cleared by hand in a state inside the house.

Stepping out of the house after the measuring starts nothing. `P2[6]` opens on two gates of its
own, `0x227` and `0x20B` (Tetsu's spar, set as his third answer starts it), and its only spawner
is Tetsu's conversation, gated on `0x20C`. The spar's return raises `0x20C` only when `0x227` is already
up (`72 27 05 00` / `26 04 00` / `52 0C` at `P1[10]` `+0x7FB`), so the event requires a spar
fought after the measuring. The retail state `v0_1_pre_battle_tetsu` stands outside the
house with `0x227` set and `0x22E` clear.

A spar fought before the measuring leaves `0x20B` up and `0x20C` down, and Tetsu's third answer
then only says there is nothing more to learn. Nothing on the disc raises `0x20C` again, so
the party cannot leave Rim Elm in retail. The port's Tetsu spar order fix lets that spar count; see
[`field-sequence-breaks.md`](../../reference/glitches/field-sequence-breaks.md#sparring-with-tetsu-before-the-measuring).

Two of the events depend on specific ops:

- `P2[4]` opens Mei's front door (`P0[1]`) as she walks out and closes it behind her with
  `CC 01 A0 00 05 00` (skip the `JmpRel` while the door's `+0x10` bit 0 is up),
  `CC 01 8C 18 00` (close only once its clip cursor `+0x68` is off zero) and the reverse swing.
  See [`script-vm-menuctrl.md`](../script-vm-menuctrl.md#0x4c-nibble-a---skip-on-a-flag-bit).
- `P2[5]` seats Mei inside with `CC 46 51 62 8E 01 3E`, whose floor re-sample stands her on the
  house floor rather than at the height she had at her own door.

The garden's blackboard (`P1[51]`, the panoramic map) is a conversation that leaves the field view. It
raises the screen tint, waits on the staged mode switch (`4C 53`), seats the player and the
villagers off the map for the overview, and on "Forget it" switches back (`4C 54`) and re-seats
everyone. The conversation waits on both polls; see
[`script-vm-menuctrl.md`](../script-vm-menuctrl.md#0x4c-nibble-0x500x5f---the-five-sub-op-table).
