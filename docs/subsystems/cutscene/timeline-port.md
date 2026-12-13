# Cutscene: timeline execution in the port

Part of [cutscenes](../cutscene.md): how the port executes the timeline and why the ending vignettes refuse the pad.

The engine **executes** the timeline as a spawned field-VM context - camera beats, skip arming
and the scene chain all happen by execution, not by a static walk of the MAN.

| Record kind | Installed by | Behaviour |
|---|---|---|
| `opdeene` opening | [`World::load_cutscene_timeline_from_man`](../../../crates/engine-core/src/world/narration.rs): finds the P2 record that issues `GFLAG_SET 26` (via `man_field_scripts::walk_partition_gflag_sites`) and resolves its named-record span | modal [`CutsceneTimeline`](../../../crates/engine-field/src/cutscene_timeline.rs): camera seize + locomotion lock |
| `opstati` / `opurud` | the op-`0x44` spawn, [`World::install_spawned_record`](../../../crates/engine-core/src/world/narration.rs) | modal timeline |
| `map01` / `town01`, gated walk-on beat records | the walk-on tile trigger / `install_gated_p2_record` | modal timeline |
| an ordinary scene's mid-play op-`0x44` spawn | [`World::install_spawned_helper_record`](../../../crates/engine-core/src/world/narration.rs) | **concurrent helper context** in `World::field_vm.helper_contexts` (a bounded table mirroring retail's small fixed context set), stepped by `step_helper_contexts`; no camera seize, does not read as `cutscene_timeline_active()` |

The timeline is a second `FieldCtx`, separate from the scene-entry system script on
`World::field_ctx`, seeded on the system channel (`script_id = 0xFB`) so cross-context
(`0x80`-bit) ops keep running after the record's first yield sets the context halt bit. Pending
spawns queue (FIFO) rather than dropping while another record executes.

A helper still holds the pad while it runs (`World::script_context_engages_player`): retail's
script runner `FUN_80039B7C` raises the player's engaged bit for every context it steps, modal
or not ([`field-locomotion/scripted-actor.md`](../field-locomotion/scripted-actor.md#where-the-294-vsyncs-go)).

[`World::step_cutscene_timeline`](../../../crates/engine-core/src/world/narration.rs) runs the
context through the same `legaia_engine_vm::field::step` each frame, run-until-yield, bounded by
a per-frame step budget and a frame cap:

- Camera Configure (`0x45`) and `MoveTo` (`0x23`) emit the same
  [`FieldEvent`](../../../crates/engine-field/src/field_events.rs)s the runtime
  [`Camera`](../../../crates/engine-field/src/camera.rs) folds in.
- `GFLAG_SET 26` arms the **intro skip** through the same host path the main field VM uses.
- The terminal `0x3F` SceneChange chains the next leg.
- [`World::arm_prologue_handoff_from_man`](../../../crates/engine-core/src/world/narration.rs) (a
  static walk) remains as a fallback for a scene whose timeline record cannot be resolved, and a
  safety net arms the skip if execution cannot reach the arming op within the frame cap, so the
  prologue cannot stall.

## Narration blocks

The inline page bytes are data, not opcodes, so the stepper never walks
the VM into them.
[`World::install_cutscene_timeline_record`](../../../crates/engine-core/src/world/narration.rs)
parses each block into a `NarrationSite` (`op_offset` +
[`byte_span`](../../../crates/scene-formats/src/cutscene_text.rs) end + pages + kind). When the PC reaches
a crawl site the stepper installs the pages on the roller and **advances the PC past the
block** - for every block, the last included. The two holds are the retail ones
([where a record waits for its crawl](narration.md#where-a-record-waits-for-its-crawl)): `CutsceneTimeline::narration_pc` /
`narration_pending_open` hold a block reached while a prior roller is still scrolling, and a
`B3 F8 0A` holds while pages are up. A card site installs `World::cutscene.card` (blank pages
clear it) and the parent continues. `World::tick` advances the roller independent of the
timeline; the host renders `visible_lines()`.

## Camera params

The op-`0x45` events flow to the `Camera` controller, which holds the ten
live globals as `RetailCamGlobals`, seeded on scene entry with the `FUN_80025C24` field defaults
(angles `(0x1B8, 0x64, 0)`, `tr_eye = (0, -256, 16420)`). A Configure with `apply == 0` writes
the masked slots through; `apply != 0` arms the shared `camera_mover` over the beat's duration
in display frames. The host also **merges** each beat's masked slots into a persistent
`World::camera.state.params` set, mirroring `FUN_801DE084`'s per-slot writes: one of
`opdeene`'s nine op-`0x45` beats sets **only slot 9 (H)** (`[(9, 792)]`), and a wholesale replace
would drop that shot's focus / pitch / eye depth. The set is cleared on scene entry.

- Each focus slot applies on its own presence, except focus Y, which the commit always clears to
  retail's `0` (the vertical framing rides the eye-space Y offset in the translation trio).
- In free-roam the follow camera owns the focus globals (`FUN_801DBE9C`, negated anchor XZ);
  once a scene executes any Configure the script keeps them, matching retail's step-shaped focus
  across a shot.
- The follow frame (`camera_view::field_follow_view`) projects through those globals too, not
  through the lead actor: a Configure from a record that is **not** the modal timeline - a
  helper spawned by op `0x44`, as `jouine`'s evolved-Cort arrival is - stages its shots through
  the follow frame.
- The hand-back `45 C0 <trigger>` composes the follow pose from the camera block the MAN load
  queried (`FUN_801DE3E0` at `0x8003B800`), which retail loads before any script runs. A record
  that holds the player from a scene's first tick never lets the port's follow tick run, so the
  camera loads that block and counts the arrival actor (`FUN_801DBE9C`, engaged leg
  `0x801DC078..0x801DC0A4`) down under the scripted shot too (`Camera::load_scene_zone_block`,
  `Camera::tick_arrival_under_script`); a hand-back with no block loaded would glide toward the
  reset block's `H = 0` and shrink the scene to a point.

## Camera model

Both hosts render a cutscene shot with the **retail GTE model** whenever a
timeline is installed. The shell's `compute_scene_camera` hands the glided view to
`camera_view::resolve_field_camera`, whose `Cutscene` arm draws through `FieldCameraView::vp` -
the same `screen = H·(R·(v − focus) + tr_eye)/Ze` builder the field follow camera uses -
composed with `FIELD_WORLD_FLIP` like every resolver arm. The browser play page resolves the
same frame.

- `cutscene_view` decodes **focus** `(-param6, param7, -param8)`, **pitch/yaw/roll** from params
  0/1/2 (`4096` = full turn), **H** from param 9, and **tr_eye** from params 3/4/5. There is no
  eye-distance heuristic: the depth is a decoded param.
- Retail folds a `6x` world scale into `R` while the engine renders geometry at native `1x`, so
  `tr_eye` is divided by `6` - the perspective divide makes `6x`-geometry-at-`z` and
  `1x`-geometry-at-`z/6` project to identical pixels (the same trick as the follow view's
  `FIELD_CAM_DEPTH = 1200 = 7200/6`).
- The rendered pose is the live globals (`frame_step::scripted_view`), which the mover walks
  toward each new beat: `apply == 0` snaps (a hard cut), `apply > 0` glides over `apply` display frames with the
  beat's curve on **every** slot. `opdeene` mixes both: the entry shot snaps, but the
  mid-prologue forest dolly is `apply 840` paired with a `760`-frame `WaitFrames`, so the
  camera glides continuously while the crawl scrolls. `opurud`'s `apply 2300` eye glide is
  still ~3/4 short of its target when the next snap beat lands, as in retail.
- The framing is pinned by the disc-free `cutscene_framing_tests` (focus → `(172, 180)`; a
  `133`-unit character subtends the retail ~1/6-frame height, upright).

Three places where the port's cutscene camera differs from retail:

- It arms glides **per component** (re-arming only an axis whose target changed), where retail
  re-seeds all ten axes and restarts the shared progress on every apply beat. Under the retail
  rule a single-slot follow-up poke re-times the whole glide over the new `apply`. Closing this
  needs a beat-sequence counter on `CameraState` so the interp can tell a re-stage from an
  unchanged frame.
- Angles glide along the shortest arc; retail lerps the raw 12-bit words with no wrap handling.
  No opening-chain beat stages a wrap crossing.
- The eye-space translation trio has no representation outside `RetailCamGlobals` and the
  shell's `cutscene_view`, so headless consumers (`sim-trace`, the state-trace oracle) frame a
  scripted shot from the follow orbit while the angles move correctly around it.

The orbit-radius framing
[`window::cutscene_camera_mvp`](../../../crates/engine-render/src/window.rs) is kept only as a
unit-tested reference; no render path uses it.

**Two overlay-variant pins from the live opening run:**

- **Op `4C 49` (nibble-4 sub-9) never jumps in the cutscene-dialogue overlay.** Its case 9
  (`overlay_cutscene_dialogue_801de840.txt`, around the `_DAT_1f800394 & 0x1000000` test)
  selects a **write variant**: bit 25 → Delta (write/ramp target slot + the delta global), bit
  24 → **player-relative write** (`+0x4A = value + player_anchor[+0x16]`), else Default - always
  advancing 6 bytes. The field-overlay-0897 dump's absolute-jump arm does not apply to the
  opening path (live probe: `opurud`'s entry script reaches its `44 32` at `+0x7A` with bit 24
  set). Engine: [`Sub9State::PlayerRelative`](../../../crates/engine-vm/src/field/types.rs).
- **`4C 9F` (nibble-9 sub-F, `LAB_801DA930` via `0x8003CF40`) never fires during the opening**
  (live probe: zero exec hits). It is a **floor-height-ladder retire sweep**: `LAB_801DA930`
  handles descriptor `0x801F27EC`, whose tick animates one rung of the scene elevation LUT at
  `0x1F80035C`, and `FUN_8003CF40` only sets `node[+0x10] |= 8` on a live actor with that
  handler ([`script-vm/flag-actor-lists.md`](../script-vm/flag-actor-lists.md#the-two-actor-list-leaves-the-vm-keys-on-0x0c)). The PC
  advances two bytes whatever the sweep finds - see
  [the arm](../script-vm-menuctrl.md#4c-86--4c-87-are-the-reflection-controllers-install-and-teardown).

**The `town01` opening** (`P2[3]`) runs on the same machinery. It installs two ways: the natural
chain arrival fires the walk-on tile trigger at `(0x1D, 0x5B)`, and the intro skip
([`World::take_prologue_handoff`](../../../crates/engine-core/src/world/narration.rs)) sets
`entering_town01_opening` so the field entry installs the record via
[`World::install_town01_opening_timeline`](../../../crates/engine-core/src/world/narration.rs),
which honors the record's C1/C2 gates - both routes share the retail one-shot. The one-shot
writes itself: the record's opening `52 25` bytes SET its own C1 gate flag `0x225` (549) when
the timeline executes (disc-gated `organic_beat_records_disc.rs`), the same self-latch shape as
the rikuroa post-victory record. Two differences from the `opdeene` prologue:

- **It does not chain onward.** `town01` is the destination, so completion drops the timeline
  (reverting the cutscene camera to field gameplay) and un-parks the townsfolk the establishing
  shot hid.
- **It opens name entry at op `0x49`.** The retail order is establishing pan → name entry →
  Vahn's walk-out. The op `0x49` at body `0x02c6` opens the *"Select your name."* overlay
  through the op-49 host hooks (`op49_invoke_setup` →
  [`World::open_name_entry`](../../../crates/engine-core/src/world/narration.rs); `op49_state`
  reports Armed while the overlay is up, Done once a name commits). The timeline is frozen
  while name entry is open and resumes - playing the walk-out - when the player names the lead.
  See [`boot.md`](../boot.md#name-entry-overlay).

## Waits the stepper honours and skips

`step_cutscene_timeline` keeps `0x4A` WAIT_FRAMES and
`0x49` STATE_RESUME parking, and the channel / player handshakes
[per-actor channels - the vignette actors](vignette-actors.md). It steps past, by encoded width, the
conditional waits a spawned sub-context would satisfy and the engine does not model: `0x4C`
nibble-C `script_alloc` / globals-gate and the `0x2D` / `0x30` flag-tests.

It holds the `0x4C` polls with clocks of their own: `4C CD` on the glide, `4C C5` / `4C C6` on a
system flag, and `4C 53` / `4C 54` on the staged mode switch `FUN_801D65D8`, whose arm joins
`0x801E28C4` and restores the PC for each of the switch's four stages. `nilboa` `P2[85]` holds its
`4C 53` from vsync `930` to `940` in the retail film of `nivora_cutscene_delilas_intro`, two of
those passes on the stage-`1` CD-idle poll (`FUN_8003DE7C(1)`), which the port does not wait on;
stepped past, the record cut to its next shot `12` vsyncs early and left the switch at stage `1`.

## What the mode switch waits on

Stage `0` of `FUN_801D65D8` writes `0x80` to
`DAT_8007B648` (`0x801D663C`), the state byte of the party battle-file loader `FUN_80052770`,
which parks it; stage `1` then polls the drive until the read the loader already issued is done,
and a switch back to `0` (stage `2`, `0x801D66A8`) writes `0` there, which restarts the loader
from its first file. In the Nivora film the loader is the music poller's post-swap battle
pre-stage (`FUN_800243F0`, `0x80024BB0..0x80024C64`, [field-oddities](../../reference/glitches/field-oddities.md)):
the swap attaches at vsync `838`, an `8`-sector read follows at `840`, and `FUN_80052770` reads
`PLAYER1`'s head (`16` sectors, `860`) and its first sections (`4`, `4` and `7` sectors at `888`,
`904`, `920`) through `FUN_800559EC`. The switch starts at `930` with the `7`-sector read in
flight; the poll reads it busy at `932` and `934` and done at `936`
(disc probe of `FUN_8003DE7C`, `FUN_8003E800` and `FUN_801D65D8` under the film's pad).
Each read runs `7_029_100` cycles plus `225_800` a sector after the first from the queue's issue
(`gp+0x988 = 1`, `0x8003F158`) to the driver's idle state `6` (`gp+0x980`, `0x8003DC7C`):
`7_706_5xx` for four sectors, `8_384_5xx` for seven, `10_416_6xx` for sixteen, read off a
breakpoint film of both words with the CPU cycle on this film and on `uru_field_run`. The
loader issues and polls from the same early point of its frame, so a four-sector section
(`13.65` vsyncs) is polled done `14` vsyncs after its issue. The scene-load law
(`chunk_stream_vsyncs`, fitted on door hops from the frame the departure issues its chunk) reads
these reads `216_750` cycles longer and put each four-sector section a frame late.

The port models the pre-stage (`World::tick_battle_prestage`, `WorldToggles::field_battle_prestage`,
on). With no track swap or side-band load in flight, the poller's block
`0x80024B38..0x80024C64` runs in field mode from its third frame after a field entry (the settle
counter `_DAT_8007B858`): stage `0` reads the battle effect file (`FUN_8003E360`, PROT 0979,
`8` sectors), stage `1` waits for the drive and stage `2` calls the loader every frame. The loader
reads, for each of the battle party table's first three bytes, the member's `PLAYER` file head
(`0x8000` bytes, `16` sectors) and the five sections its case 4 selects by the member's equipment,
each read issued the frame after the last one's poll reads it done, with three frames of table walk
between the head and the first section. Its arms: a field entry (`FUN_801D6704`) zeroes the stage,
the settle counter and the loader; a swap or side-band walk zeroes the stage and parks the loader,
and its landing re-arms both (`0x800247E4`, `0x80024ACC`); the mode switch parks it at stage `0`
and restarts the loader at stage `2` on a return to `0`, as the settled `4C 54` does
(`0x801E1B24`); a departure's state `0` parks it (`0x800219A0`); the field leader swap
(`FUN_801D27E0`) writes the new leader into the party list's head, rebuilds the battle party table
from it and restarts the loader (`0x801D2B08..0x801D2B3C`). The scene host builds the read
plan at a field entry (`select_sections` over PROT 863..866) and rebuilds it when a member's
equipment changes, since case 4 selects from the live roster bytes as it walks each head. In the retail-faithful load holds the
switch's stage `1` and a departure's state `1` wait out the read in flight, and the engine's Nivora
switch holds from vsync `930` to `940`, as retail's does. The walk film seats the
machine and its read off the state (`seat_battle_prestage`).

The poller is called once a game frame from the field's frame (`0x801DA548`), after the player
tick and ahead of the field VM, and the pre-stage block is its third branch, taken only when the
BGM slot and the side-band slot are both settled. The port spends the read in flight every vsync at
the top of the world tick (`World::tick_battle_prestage_drive`) and runs the poller's pass on the
frame's own clock, ahead of the second slot's pass (`World::tick_battle_prestage`). The call that runs the
BGM slot's stage 6 returns there, so the re-armed stage `0` reads the battle effect file on the next frame's
call (`nilboa`'s Delilas intro: the attach on vsync `838`, the read from `840`). A loader
restart a script stores (`4C 33`'s `DAT_8007B648 = 0`, `uru` `P2[32]` at vsync `31`) meets its
first pass on the next frame and the head read issues on `35`, as retail's does. Every consumer of
`FUN_8003DE7C(1)` reads that one drive: the mode switch, a departure's state `1`, the side-band
slot's stages `0` and `1`, and the BGM slot's ([bgm-swap](../audio/bgm-swap.md)).

The seat reads the read's age off the driver's timeout `gp+0x958` (`0x8007BC70`): the response
dispatcher stores `0xF0` as the read command starts (`0x8003DC54` in `FUN_8003DAA8`) and the word
falls by one a vsync until the read ends (a watch of the word under `noaru`'s pre-stage). The read
has its whole time less those vsyncs left. The sector count `gp+0x968` cannot say it: it reads one
less than the sectors asked for from the issue until the second sector lands, `12` vsyncs on.
`noaru`'s save stands `3` vsyncs into a `9`-sector section and its poll finds it done on row `13`;
`conc2`'s stands `12` into a `PLAYER` head and is done on row `8`.

## The glide wait releases a pass after the mover's last step

The camera mover `FUN_801DC0BC`
links at the tail of list `0`, behind the record contexts, so on the frame it takes its last step
a record's `4C CD` has already found it live: the record moves on the next pass. The pass-keyed
probe (`autorun_field_rand_callers.lua`, `LEGAIA_CTX_PASS=1`) shows it on three records:
`nilboa` `P2[85]`'s third glide ends in the pass at vsync `829` and the record moves on at `831`;
`edson` `P2[0]`'s `320`-frame glide ends in pass `278` and the record runs on in `279`;
`edkorout` `P2[0]`'s `530`-frame glide ends in pass `161` and the record moves on in `162`. The
port holds the record when its count runs out on the vsync that opens a frame
(`FieldVmState::glide_landed_on_frame`).

## A count that runs out inside a frame depends on how the glide was armed

The script-side count
spends a frame's step a vsync at a time, where the mover credits the whole step in its walk. A
fresh mover takes no step on its arming walk, so its count agrees with the mover on each frame's
opening vsync, and a count that runs out on a later vsync of the frame is one walk ahead of the
mover: the last step is the next walk's, and the records in that walk still find it live
(`FieldVmState::glide_count_trails_mover`). `nilboa`'s third glide is `55` frames long at step `2`,
armed at vsync `773`: its count runs out on `828`, the camera takes its last step in the pass at
`829` and the record moves on at `831`. A re-armed mover steps on its arming walk, so its count
runs a vsync behind the mover, and a count that runs out inside a frame stands for a step that
frame's walk already took. With both readings the port's `P2[85]` reaches each of its ops on
retail's vsync through the box at `1612`.

The two agree on an opening vsync only while each frame's step is the arming frame's: the mover
banks a frame's whole step on its opening vsync, and the count spends it over the frame's vsyncs, so
after a step change the count trails the mover by the difference. The opening's `town01` `P2[3]`
arms its `460`-frame glide on a step-`2` frame and runs on at step `4`: the mover takes its last
step in the walk at vsync `753` with two of the count left, and the count runs out two vsyncs later,
inside that frame. That is a last step already taken, not one the next walk owes: retail's record
moves on at `757`, and its next glide's mover, armed there behind the dead one, steps in the same
walk. The port reads a trailing count as owing the step only while the mover's credited frames since
the arm are under the glide (`FieldVmState::glide_arm_credited`); the opening's sound film rings its
cue at `1418`, on retail's vsync.

## A dead mover is still linked for a frame

A mover marked dead (by its last step, or a snap's
kill) stays in list `0` until the walk frees it a frame later, and `FUN_801DD310`'s lookup
(`FUN_8003CF04`) skips dead nodes, so a glide armed meanwhile allocates a fresh mover behind a live
link: the walk reaches it and it steps on the arming frame. `edson`'s `148`-frame glide (armed the
pass after the last one ended) and `edkorout`'s `530`-frame glide (armed in the slice that snapped
the camera) both read progress `3` at the next pass, where `nilboa`'s third, armed with no mover
behind the record, reads `0` (`FieldVmState::dead_mover_slices`).

## An arc on a placement does not halt the record

The `0x43` halt-acquire (sub `0` / `1` /
`A` / `B`) raises `0x400` on its target (`0x801DF3D0..0x801DF3E0`) and on the caller only when the
target is the player (`0x801DF3E4..0x801DF408`), then spawns the arc and runs on. `edson` `P2[0]`
arcs flats `12` and `13` at `+0x1E7` / `+0x1F9` and reaches its `4A 34` in the same pass, and
`nilboa` `P2[85]` runs on past each of its four arcs. A helper context's first slice off the
game-frame grid also gives the face legs it arms their first frame (the targets tick behind it in
that walk): `edson`'s flat `12` is clear of `0x400` the pass after the record's first slice and
the arc it parked on runs. The modal timeline a scene entry installs runs its first slice in the
load instead.

## Tests

Disc-gated: `opening_full_chain_e2e.rs` (the whole zero-input chain to `town01` name
entry, each hand-off, the narration cadence, and the confirm-skip path);
`opdeene_timeline_execution.rs` (installs with the skip bit clear, arms by execution, follows
the terminal SceneChange); `town01_opening_name_entry_wiring.rs` (install → camera/wait beats →
name entry at op `0x49` → freeze → commit → resume → drop); `town01_opening_timeline_trace.rs`
(the op-`0x49` site). Disc-free: `cutscene_timeline_synthetic.rs` exercises both paths.

## The ending vignettes refuse the pad

The end-credits scenes (`ed*`) each spawn one long vignette record from their entry script, and
retail holds the pad for as long as it runs.

Five mednafen states captured inside the credits (`ending_vignette_rimelm_walkaway` on `map01`,
three `edteien` states, `ending_vignette_biron` on `edbylon`) all hold the player's engaged bit
(`*(0x8007C364) + 0x10 & 0x80000`) with the running count at `*(0x801C6EA4) + 0xA` between 24
and 476. The sixth, `ending_scene_load_gap`, sits in the mode-`0x02` scene init between two
vignettes with the bit clear and the count at zero. The pad controller `FUN_801D1344` skips
locomotion while the bit is up (`0x801D1694..0x801D16A0`, PROT 0897). The engine's helper pad
lock reproduces this, and the chapter-1 ladder's ending scenes score no walk rung for that
reason.
