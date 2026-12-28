# Cutscene: timeline execution in the port

Part of [cutscenes](../cutscene.md): how the port executes the timeline and why the ending vignettes refuse the pad.

The engine **executes** the timeline as a spawned field-VM context. Camera beats, the intro-skip
arming and the scene chain all happen by execution, not by a static walk of the MAN. Four kinds of
record are installed:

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
  static walk) is a fallback for a scene whose timeline record cannot be resolved, and a safety
  net arms the skip if execution cannot reach the arming op within the frame cap, so the prologue
  cannot stall.

## Narration blocks

The stepper installs each narration block on the roller and steps over its bytes, because the
inline page bytes are data and not opcodes.
[`World::install_cutscene_timeline_record`](../../../crates/engine-core/src/world/narration.rs)
parses each block into a `NarrationSite` (`op_offset` +
[`byte_span`](../../../crates/scene-formats/src/cutscene_text.rs) end + pages + kind). When the PC
reaches a crawl site the stepper installs the pages on the roller and **advances the PC past the
block**, for every block including the last.

The two holds are the retail ones ([waiting for a crawl](narration.md#where-a-record-waits-for-its-crawl)): `CutsceneTimeline::narration_pc` /
`narration_pending_open` hold a block reached while a prior roller is still scrolling, and a
`B3 F8 0A` holds while pages are up. A card site installs `World::cutscene.card` (blank pages
clear it) and the parent continues. `World::tick` advances the roller independent of the timeline;
the host renders `visible_lines()`.

## Camera params

The op-`0x45` events go to the `Camera` controller, which holds the ten live globals as
`RetailCamGlobals`, seeded on scene entry with the `FUN_80025C24` field defaults (angles
`(0x1B8, 0x64, 0)`, `tr_eye = (0, -256, 16420)`). A Configure with `apply == 0` writes the masked
slots through; `apply != 0` arms the shared `camera_mover` over the beat's duration in display
frames.

The host also **merges** each beat's masked slots into a persistent `World::camera.state.params`
set, mirroring `FUN_801DE084`'s per-slot writes. A wholesale replace would lose state: one of
`opdeene`'s nine op-`0x45` beats sets **only slot 9 (H)** (`[(9, 792)]`), and a wholesale replace
would drop that shot's focus / pitch / eye depth. The set is cleared on scene entry.

- Each focus slot applies on its own presence, except focus Y, which the commit always clears to
  retail's `0` (the vertical framing rides the eye-space Y offset in the translation trio).
- In free-roam the follow camera owns the focus globals (`FUN_801DBE9C`, negated anchor XZ); once
  a scene executes any Configure the script keeps them, matching retail's step-shaped focus across
  a shot.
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

### Differences from retail

The port's cutscene camera differs from retail in three places:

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

## Two ops in the cutscene-dialogue overlay

The live opening run settles how two sub-ops of `4C` behave on this path:

- Op `4C 49` (nibble-4 sub-9) never jumps in the cutscene-dialogue overlay. Its case 9
  (`overlay_cutscene_dialogue_801de840.txt`, around the `_DAT_1f800394 & 0x1000000` test) selects
  a **write variant**: bit 25 → Delta (write/ramp target slot + the delta global), bit 24 →
  **player-relative write** (`+0x4A = value + player_anchor[+0x16]`), else Default - always
  advancing 6 bytes. The field-overlay-0897 dump's absolute-jump arm does not apply to the opening
  path (live probe: `opurud`'s entry script reaches its `44 32` at `+0x7A` with bit 24 set).
  Engine: [`Sub9State::PlayerRelative`](../../../crates/engine-vm/src/field/types.rs).
- `4C 9F` (nibble-9 sub-F, `LAB_801DA930` via `0x8003CF40`) never fires during the opening (live
  probe: zero exec hits). It is a floor-height-ladder retire sweep: `LAB_801DA930` handles
  descriptor `0x801F27EC`, whose tick animates one rung of the scene elevation LUT at
  `0x1F80035C`, and `FUN_8003CF40` only sets `node[+0x10] |= 8` on a live actor with that handler
  ([`script-vm/flag-actor-lists.md`](../script-vm/flag-actor-lists.md#the-two-actor-list-leaves-the-vm-keys-on-0x0c)).
  The PC advances two bytes whatever the sweep finds - see [the
  arm](../script-vm-menuctrl.md#4c-86--4c-87-are-the-reflection-controllers-install-and-teardown).

## The `town01` opening

The `town01` opening (`P2[3]`) runs the same way. It installs on two routes, and both share the
retail one-shot:

- The natural chain arrival fires the walk-on tile trigger at `(0x1D, 0x5B)`.
- The intro skip
  ([`World::take_prologue_handoff`](../../../crates/engine-core/src/world/narration.rs)) sets
  `entering_town01_opening` so the field entry installs the record via
  [`World::install_town01_opening_timeline`](../../../crates/engine-core/src/world/narration.rs),
  which honors the record's C1/C2 gates.

The one-shot writes itself: the record's opening `52 25` bytes SET its own C1 gate flag `0x225`
(549) when the timeline executes (disc-gated `organic_beat_records_disc.rs`), the same self-latch
shape as the rikuroa post-victory record. Two differences from the `opdeene` prologue:

- It does not chain onward. `town01` is the destination, so completion drops the timeline
  (reverting the cutscene camera to field gameplay) and un-parks the townsfolk the establishing
  shot hid.
- It opens name entry at op `0x49`. The retail order is establishing pan → name entry → Vahn's
  walk-out. The op `0x49` at body `0x02c6` opens the *"Select your name."* overlay through the
  op-49 host hooks (`op49_invoke_setup` →
  [`World::open_name_entry`](../../../crates/engine-core/src/world/narration.rs); `op49_state`
  reports Armed while the overlay is up, Done once a name commits). The timeline is frozen while
  name entry is open and resumes - playing the walk-out - when the player names the lead. See
  [`boot.md`](../boot.md#name-entry-overlay).

<a id="waits-the-stepper-honours-and-skips"></a>
## Waits in the stepper

`step_cutscene_timeline` parks on some waits and steps past others. It parks on `0x4A`
WAIT_FRAMES, on `0x49` STATE_RESUME and on the channel and player handshakes of the [vignette
actors](vignette-actors.md). It steps past, by encoded width, the conditional waits a spawned
sub-context would satisfy and the engine does not model: `0x4C` nibble-C `script_alloc` /
globals-gate and the `0x2D` / `0x30` flag-tests.

It holds the `0x4C` polls with clocks of their own: `4C CD` on the glide, `4C C5` / `4C C6` on a
system flag, and `4C 53` / `4C 54` on the staged mode switch `FUN_801D65D8`, whose arm joins
`0x801E28C4` and restores the PC for each of the switch's four stages.

<a id="what-the-mode-switch-waits-on"></a>
## Mode switch and the battle pre-stage

The staged mode switch `FUN_801D65D8` waits for the CD drive, and the read it usually waits for is
the field's own pre-load of the party's battle files.

- Stage `0` writes `0x80` to `DAT_8007B648` (`0x801D663C`), the state byte of the party
  battle-file loader `FUN_80052770`, which parks it.
- Stage `1` polls the drive until the read the loader already issued is done.
- A switch back to `0` (stage `2`, `0x801D66A8`) writes `0` there, which restarts the loader from
  its first file.

The loader runs as the music poller's post-swap battle pre-stage (`FUN_800243F0`,
`0x80024BB0..0x80024C64`, [field-oddities](../../reference/glitches/field-oddities.md)). Each read
runs `7_029_100` cycles plus `225_800` a sector after the first from the queue's issue
(`gp+0x988 = 1`, `0x8003F158`) to the driver's idle state `6` (`gp+0x980`, `0x8003DC7C`). The
loader issues and polls from the same early point of its frame, so a four-sector section (`13.65`
vsyncs) is polled done `14` vsyncs after its issue. The sequence in one scene, with the cycle
counts, is in the [case notes](case-notes.md#the-mode-switch-in-nivora).

### Pre-stage sequence

The port models the pre-stage (`World::tick_battle_prestage`,
`WorldToggles::field_battle_prestage`, on). With no track swap or side-band load in flight, the
poller's block `0x80024B38..0x80024C64` runs in field mode from its third frame after a field
entry (the settle counter `_DAT_8007B858`): stage `0` reads the battle effect file
(`FUN_8003E360`, PROT 0979, `8` sectors), stage `1` waits for the drive and stage `2` calls the
loader every frame. The loader reads, for each of the battle party table's first three bytes, the
member's `PLAYER` file head (`0x8000` bytes, `16` sectors) and the five sections its case 4
selects by the member's equipment, each read issued the frame after the last one's poll reads it
done, with three frames of table walk between the head and the first section.

The loader restarts or parks on these events:

| Event | Effect |
|---|---|
| field entry (`FUN_801D6704`) | zeroes the stage, the settle counter and the loader |
| swap or side-band walk | zeroes the stage and parks the loader; its landing re-arms both (`0x800247E4`, `0x80024ACC`), or parks the loader while the mode switch stands off `0` (`0x800247D0..0x800247FC`, `0x80024AB8..0x80024ADC`) |
| side-band bank loaded over slot `6` (`_DAT_8007BA88` up) | the poller parks the loader every frame until the bank's teardown (`0x80024B8C..0x80024BA8`) |
| mode switch | parks it at stage `0` and restarts the loader at stage `2` on a return to `0`, as the settled `4C 54` does (`0x801E1B24`) |
| a departure's state `0` | parks it (`0x800219A0`) |
| a voice line's start (`FUN_8003D53C`) or a seek-ahead's stage `0` | parks it (`0x8003D57C`, `0x800197FC`); a read in flight runs on |
| a voice line's stop (`FUN_8003EE00`) | re-arms stage and loader (`0x8003EE50`, `0x8003EE58`), or parks the loader while the mode switch stands off `0` |
| field leader swap (`FUN_801D27E0`) | writes the new leader into the party list's head, rebuilds the battle party table from it and restarts the loader (`0x801D2B08..0x801D2B3C`) |

Two scenes play without a pre-stage read for these reasons: `town0b`'s attack swaps its track under
the mode switch, and `vozz`'s Genesis Tree scene plays under a slot-`6` bank.

The reads start over behind every voice line. In `garmel`'s record 14 (Zeto's defeat) the first
line stops on vsync `667`, the effect file's read starts on `669`, and the seek for the second
line, at `+0x473`, waits four passes for the member section it finds on the drive.

The scene host builds the read plan at a field entry (`select_sections` over PROT 863..866) and
rebuilds it when a member's equipment changes, since case 4 selects from the live roster bytes as
it walks each head. In the retail-faithful load holds, the switch's stage `1` and a departure's
state `1` wait out the read in flight. The walk film seats the machine and its read off the state
(`seat_battle_prestage`).

### Pass order

The poller is called once a game frame from the field's frame (`0x801DA548`), after the player
tick and ahead of the field VM, and the pre-stage block is its third branch, taken only when the
BGM slot and the side-band slot are both settled. The port spends the read in flight every vsync
at the top of the world tick (`World::tick_battle_prestage_drive`) and runs the poller's pass on
the frame's own clock, ahead of the second slot's pass (`World::tick_battle_prestage`).

A re-armed stage or a restarted loader first acts on the next frame's call. The call that runs the
BGM slot's stage 6 returns there, so the re-armed stage `0` reads the battle effect file on the
next frame's call, and a loader restart a script stores (`4C 33`'s `DAT_8007B648 = 0`) meets its
first pass on the next frame. Every consumer of `FUN_8003DE7C(1)` reads that one drive: the mode
switch, a departure's state `1`, the side-band slot's stages `0` and `1`, and the BGM slot's
([bgm-swap](../audio/bgm-swap.md)).

### Read age of a saved state

A harness that starts from a saved state reads the age of the read in flight from the driver's
timeout `gp+0x958` (`0x8007BC70`). The response dispatcher stores `0xF0` as the read command
starts (`0x8003DC54` in `FUN_8003DAA8`) and the word falls by one a vsync until the read ends (a
watch of the word under `noaru`'s pre-stage). The read has its whole time less those vsyncs left.

The sector count `gp+0x968` does not give the age, because it reads one less than the sectors
asked for from the issue until the second sector lands, `12` vsyncs on.

<a id="the-glide-wait-releases-a-pass-after-the-movers-last-step"></a>
## Glide wait

A record waiting on a glide (`4C CD`) resumes one pass after the mover's last step. The camera
mover `FUN_801DC0BC` links at the tail of list `0`, behind the record contexts, so on the frame it
takes its last step a record's `4C CD` has already found it live: the record moves on the next
pass. The port holds the record when its count runs out on the vsync that opens a frame
(`FieldVmState::glide_landed_on_frame`). Three records show it in the [case
notes](case-notes.md#glide-waits).

<a id="a-count-that-runs-out-inside-a-frame-depends-on-how-the-glide-was-armed"></a>
## Glide count inside a frame

The port counts a glide down one vsync at a time, while the mover credits a frame's whole step in
its walk. The two agree on each frame's opening vsync, and a count that runs out inside a frame
has to be read according to how the glide was armed:

| Mover at the arm | First step | A count that runs out inside a frame |
|---|---|---|
| Fresh | not on its arming walk | is one walk ahead of the mover: the last step is the next walk's, and the records in that walk still find it live (`FieldVmState::glide_count_trails_mover`) |
| Re-armed | on its arming walk | is a vsync behind the mover: that frame's walk already took the step |

That agreement holds only while each frame's step is the arming frame's: the mover banks a frame's
whole step on its opening vsync, and the count spends it over the frame's vsyncs, so after a step
change the count trails the mover by the difference. The port reads a trailing count as owing the
step only while the mover's credited frames since the arm are under the glide
(`FieldVmState::glide_arm_credited`). The count can also lead the mover, when a fresh glide is armed
on a long frame and the next ones are shorter: it then runs out on an opening vsync with a step
still owed (`map03` `P2[13]`'s `418`-frame glide, armed at step `4` and run at `3`), and the record
waits for the walk that takes it. Both trailing cases are worked through in the [case
notes](case-notes.md#glide-waits).

<a id="a-dead-mover-is-still-linked-for-a-frame"></a>
## Dead movers

A glide armed in the frame after a mover dies takes its first step at once. A mover marked dead
(by its last step, or a snap's kill) stays in list `0` until the walk frees it a frame later, and
`FUN_801DD310`'s lookup (`FUN_8003CF04`) skips dead nodes, so a glide armed meanwhile allocates a
fresh mover behind a live link: the walk reaches it and it steps on the arming frame. The port
tracks this with `FieldVmState::dead_mover_slices`.

<a id="an-arc-on-a-placement-does-not-halt-the-record"></a>
## Arcs on a placement

An arc on a placement does not hold the record that starts it. The `0x43` halt-acquire (sub `0` /
`1` / `A` / `B`) raises `0x400` on its target (`0x801DF3D0..0x801DF3E0`) and on the caller only
when the target is the player (`0x801DF3E4..0x801DF408`), then spawns the arc and runs on.

A helper context's first slice off the game-frame grid also gives the face legs it arms their
first frame (the targets tick behind it in that walk). The modal timeline a scene entry installs
runs its first slice in the load instead. Examples are in the [case
notes](case-notes.md#arcs-and-morphs).

<a id="the-ending-vignettes-refuse-the-pad"></a>
## Pad lock in the ending vignettes

The end-credits scenes (`ed*`) each spawn one long vignette record from their entry script, and
retail holds the pad for as long as it runs.

The player's engaged bit (`*(0x8007C364) + 0x10 & 0x80000`) stays up through a vignette, and the
pad controller `FUN_801D1344` skips locomotion while the bit is up (`0x801D1694..0x801D16A0`, PROT
0897). Five mednafen states captured inside the credits (`ending_vignette_rimelm_walkaway` on
`map01`, three `edteien` states, `ending_vignette_biron` on `edbylon`) all hold the bit with the
running count at `*(0x801C6EA4) + 0xA` between 24 and 476. The sixth, `ending_scene_load_gap`,
sits in the mode-`0x02` scene init between two vignettes with the bit clear and the count at zero.

The engine's helper pad lock reproduces this, and the chapter-1 ladder's ending scenes score no
walk rung for that reason.

### Camera before the first shot

A vignette's record moves the player to his mark on its first slice, then waits before its first
Configure. The player tick, which eases the follow camera, runs ahead of the record on that frame
and is held on every later one. The camera focus therefore stays where the arrival left it, while
the move has already latched the region box at the mark. If the view window around that focus shares
no cell with the box, no map cell is drawn and the wait is black. The port reproduces both parts:

- The follow camera reads the player as the tick left him when a script takes him later in the
  frame (`taken_behind_tick` in [`camera/tick.rs`](../../../crates/engine-field/src/camera/tick.rs)).
- The [tile crop](../renderer/culling.md#visible-tile-crop-and-framing) holds with a focus outside
  the box while a script holds the player.

Example: `edbylon` `P2[19]` moves the player to tile `(94, 43)` and waits `30` frames. A PCSX-Redux
film holds the focus at `(-14208, -13568)` for the whole wait, with the box `(77, 34)..(104, 50)`,
and shows black. Evidence: capture. `ending_vignette_arrival_focus_disc.rs` tests it.

## Tests

Disc-gated: `opening_full_chain_e2e.rs` (the whole zero-input chain to `town01` name entry, each
hand-off, the narration cadence, and the confirm-skip path); `opdeene_timeline_execution.rs`
(installs with the skip bit clear, arms by execution, follows the terminal SceneChange);
`town01_opening_name_entry_wiring.rs` (install → camera/wait beats → name entry at op `0x49` →
freeze → commit → resume → drop); `town01_opening_timeline_trace.rs` (the op-`0x49` site).
Disc-free: `cutscene_timeline_synthetic.rs` exercises both paths.
