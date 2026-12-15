# Mid-script states

Part of the [retail comparison corpus](../retail-compare.md): field captures taken while a spawned record runs, and the gate that runs the engine to the same phase.

A field capture taken while a spawned record runs holds that record's
context on the SCUS actor lists (`_DAT_8007C34C..`, linked through
`+0x00`): the field actor tick `FUN_8003BC08` at `+0x0C`, the engaged bit
`+0x10 & 0x100`, the script base `+0x90` (the record's script start) and
the PC `+0x9E` that the runner `FUN_80039B7C` reads, the flat MAN record
index `+0x50` (`FUN_8003BDE0` stores `N0 + N1 + i`) and the op-`0x4A` wait
accumulator `+0x54`. The cutscene camera mover (tick `FUN_801DC0BC`) on the
same lists gives the shot's progress: `+0x9C` counts up to the duration
`+0x9E`, and `+0x10 & 0x8` marks it landed. The scene system script (tick
`FUN_801DA51C`) and the player are not candidates.

Such a capture is not sampled a fixed window after the entry. The seed runs
the engine until its own context for the record - found by the record's
first 48 bytes, so the partition and the index need no mapping - holds the
retail PC with at least the retail wait and at most the retail glide left,
or has just executed the op retail is parked on (the engine clears some
parks inside one slice that retail holds across frames: a channel flag
already up, a walk already at its tile). A PC the record stands on for one
frame only - a cross-context `A2` / `A3` / `AB` / `AC` / `B1` / `B2` straight
after a `4A` wait, which a completed wait yields onto and the next slice runs
(`script_gate::arrival_frame_pc`) - is met without the glide: waiting out
retail's frames left let the record run on and meet on the visit, after a
slice retail had not run. `conc3_mist_night_free` is parked on `P2[10]`
`+0x18C5` (`A3 24 7F 7F`) with `23` glide frames left; the engine stood
there at `26..24`, a step-`3` frame ahead of its glide, and met at `23` with
`+0x18C5..+0x18DE` run. A
`4A` wait retail holds one frame step short of its target is the record's last
frame on that PC too (`script_gate::last_wait_frame`), and is met without the
glide: `vozz_tree_revival_return` is parked on `P2[17]` `+0x24B` (`4A 46 00`,
count `68` at step `2`) with `56` glide frames left, the engine's glide `20`
frames behind there, and met on the visit the frame after, with the
`A2 09 23` behind the wait run, which binds flat `9`'s clip `35` a frame early.
A text segment is met once the
engine's box has typed its page and waits for the press - the press that
turns the page, or on the last page the press that closes the box - the
frame every such capture shows. Counting only the page-turn wait missed
every capture on a closing page (`garmel`'s Songi taunt), and the run
sampled the settle window instead. A capture caught while the pager still
types (`_DAT_801F2734` in state `0x0B`) is met on the typing row instead:
the same window row (`_DAT_801F3530`) with the reveal counter
`_DAT_801F2748` at least the capture's.
`casino_ticket_counter_dialog` shows "This is the P" with the rest of its
page still to type; met on the page's wait, its frame showed the whole page
and read `0.976`, met on the counter it reads `0.992`.

A capture in any other arm of a page is met on the arm too
(`ScriptGate::pager`): the fresh box's load (`2`), the `0x24` page's load
under the rows the last page left (`5`), a scroll (`0x0C`, `0x0E`, `0x0F`,
with the scroll word `_DAT_801F2738` at least as far) and a page a press
completed (`0x0D`). Each is met on the engine window's mirror arm over the
same row table: retail's `_DAT_801F3540[]` pointers, taken as offsets into
the record, against the window's row leads. A `0x0D` capture is one the
player pressed through while it typed, so the seed presses once the engine's
row has revealed as far as the capture's counter. The engine falls back to
the waiting page when it never stands in the arm.

**A picker on screen.** A prompt that ends on a picker byte waits in `0x19`
like any page, and only the confirm press opens the menu
([`mes.md`](../../formats/mes.md#dialog-window-pager---fun_801d84d0)), so a
capture in a slide arm (`0x11` / `0x13` / `0x15` / `0x17`) or an input arm
(`0x12` / `0x14` / `0x16` / `0x18`) shows a menu the player opened. The seed
presses once the prompt's page waits on the gate and meets the slide arm when
the engine's slide count (`PickerSlide::count`) is down to the pager actor's
`+0x54`, the input arm when the menu takes input. The input arm takes the
met tick's own frame, not the displayed one: the slide ended frames before
the capture, so retail's frame shows the box at rest with its hand.
`doman_mrs_usha_quiz_picker_slide` / `_open` (Mrs. Usha's first question)
read `0.831` / `0.769` on the waiting page and `0.997` / `0.998` on the arm.

**A later page of a box.** The dialog SM moves the record's PC onto each
page as the press turns to it: on pager state `3` / `6` / `9` it walks the
shown lines from `+0x9E` and stores the byte after them back in `+0x9E`
(`0x80039BD4..0x80039C68`), `FUN_80038050` steps past the `0x24`, and the
next line loads from that PC (`0x80039FA4..0x8003A000`). The engine pages a
box's `0x24` chain inside one panel and holds its PC on the first page's
lead, so a capture on a later page is met on the panel's current page and
the seed stops paging once it is there. Met on the PC alone, none was:
`concend` `P2[0]` parks on `+0x6E8` and `+0x73E`, `concnow` `P2[13]` on
`+0x969` to `+0xC72`, and each scored the settle-window sample (image
`.20`..`.36`, against `.94`..`.99` met on the page).

**A text gate against a glide.** The replay's drive pages each box as soon
as it can, which retail's recorded player did not, so every clock that ran
through a box - a camera glide, a placement's leg - stands behind the text
in the engine. A text gate caught mid-page (`typing` or another pager arm)
whose retail mover is still in flight is met on the pager alone, and the
capture frame stands the glide on retail's frames left
(`Camera::align_glide_frames_left`): `juui1`'s cutscene record types a line
at `+0x438` with retail's reveal counter at `4` and `196` glide frames left,
where the engine had `264`, and gated on both the box stood fully typed over
a frame that shows none. The
displayed gate adds the `0x48` collapse (pager state `0xA`) to a gate on a
non-text op just past the box, met the same way and past a walking
placement's leg too: `juui1_vortex_gala_box` is parked on `+0x23F`, a `33`
test on flat `8`'s face leg, one collapse call after the press, and gated on
the leg the engine's box had gone `22` ticks before the frame. The state channels keep the RAM gate and its legs.
The drive pages such a box the way the frame on screen shows it paged: the
displayed frame is the display lag before the press, with the page whole and
its mark up, so the recorded player let it type out and stand. The drive
presses through typing elsewhere (a press completes a page at once), and the
frame the lag back from its press still typed the box's first row. Under a
gate past the press it lets the page type and holds the press
`COLLAPSE_PAGE_HOLD_TICKS` past the page's first waiting call
(`ScriptGate::advance_pad`): `juui1_vortex_gala_box` shows both rows and the
mark (`634` pixels off, the mark's blink phase among them).

**A glide within the frame step.** Retail's mover credits the whole frame
step at once (`t += DAT_1F800393`, `FUN_801DC0BC`), so its frames left fall
in steps of the step on the same game frame as the record's wait; the
engine's count falls a vsync at a time between them. A gate that also waits
on the record's wait is met with the glide within `step - 1` of retail's, and
the capture aligns it exactly. `juui1_vortex_exit_flash` holds `87` left on
wait `36` at step `3`; gated on the glide alone the engine ran to wait `39`
and the three flying placements stood `48` units past retail's. A gate with no wait keeps the exact test:
there the glide is the clock, and met a vsync early `son_field_door_hop`'s
walkers had not finished the frame.

**A glide that ticked on its arming frame.** The engine's glide count starts
falling on the game frame after the arm, which is retail's rule only when the
arming record was its list's last node. The actor sweep `FUN_8002519C` reads
a node's `next` before it calls the handler (`lw s1,0x0(s1)` at
`0x800251D8`, the `jalr` at `0x800252B4`), and the spawn links the mover at
the tail (`FUN_80020454`), so a mover spawned by the tail record is passed
over until the next frame, while one spawned with another node behind the
record is reached on the same frame and credits the step there. The state
says which: a live mover right behind an engaged record ticked late
(`son_field_door_hop`, `vozz_genesis_tree_songi`), one behind any other node
ticked on time (`map01`'s credits record with the ambient emitter
`FUN_801D6058` spawned after it, `conc3_mist_night_free` with its grade
actor). For the second, a gate with no wait meets the glide on a game frame
the step above retail's frames left (`ScriptGate::glide_lead`):
`credits_rimelm_walkaway_pcsx` position `.971` to `1`,
`ending_vignette_rimelm_walkaway` `.982` to `1`, `conc3_mist_night_free`
facing `.941` and npcs `.929` to `1`, `juui1_vortex_party_flying` image
`.979` to `.999`.

A glide armed while a mover still lives is the engine's to time, not the
state's. `FUN_801DD310` looks the live mover up by its tick word (`jal
0x8003CF04` with `0x801DC0BC` at `0x801DD348`) and re-arms it in place
(`0x801DD39C..0x801DD49C`), so it keeps the node the first spawn gave it,
behind the record contexts, and a record context that re-arms it is walked
ahead of it: the mover credits the step on the arming frame. The engine's
script-side count does the same (`World::armed_glide_frames`), as its camera
mover already did. `dream_noa_purple`'s record re-arms a glide with `331`
frames left to `60` and walks the player beside it; counted from the frame
after, the gate stood the player one step past retail's.

**A fresh box behind a collapse.** After the `0x48` collapse the pager
counts `_DAT_801F273C` down from `0x18` with no box drawn, then loads the
next page (state `2`); the row table still holds the page before. A state in
that window carries the count as the pager phase's counter, and the gate is
met on the gate's own page once the engine's box has collapsed and counted
as far (`RowWindow::box_gone`). Met on any page up, `urudre3_zopu_hall`
(parked on Songi's line at `+0x3AD` with `20` of the count left and Zopu's
row `+0x39E` in the table) took its frame on Zopu's box still typing
(`.788`; `.993` on the count).

**A walk-to-tile's wait.** `B3 <t> 0A` tests the halt bit a walk-to-tile
on the same actor (`C7 <t> <x> <z> <mode>`) raised, so the record sits on
that PC for the whole walk. On the player (`0xF8`) the arm halts the record
and seats the op on the record's own `+0x94`; on a placement it halts and
seats the placement. `ScriptGate::tile_walk` carries the target, the tile
and the walker's distance left to it, and the gate is met once the engine's
walker stands as near; a walker that landed on the capture's frame has
dropped its halt bit with the record still on the test, and is met once the
engine's lands too. Three `concend` checkpoints 60 vsyncs apart had all
met on the player's first tick of the walk (position `.175`, `0`, `0`; met
on the walk, `1`), and `concnow` `P2[13]`'s wait on flat `50` at `+0x399`
read image `.34` on the PC alone and `.84` on the walk.

**A landed face leg.** `4C 85` / `8E` / `8F` aimed at a placement arms the
walk kernel's FaceTarget leg on it, and the record's next cross-context op
on that placement waits for the turn. The leg's terminal frame clears the
placement's `0x400` in its actor tick (`FUN_8003774C`, `0x80038004`), after
the record's slice, so a capture can hold the record on that op with the
turn already done. A gate whose op aims at a placement seated on a face leg
with its halt down carries `FACE_LANDED` in `ScriptGate::walk`, met once no
face leg turns that placement in the engine
(`World::npc_face_leg_in_flight`), and the child takes the displayed frame
the lag back from it. `credits_eddoman_fullscreen_pcsx` is parked on
`AC 14 07` behind `CC 14 85 0F 00 15`: on the PC alone flat `20` stood on
the turn's first frame (`0xD5C` against retail's `0x92E`; facing `.8`,
image `.985`), met on the landing both are `1.0` and `.992`.

**A face leg in flight.** With the halt still up, the leg's spent budget
frames `+0x54` (the frame step a tick, the arming frame's included) say how
far the turn has run, and the PC says nothing. `ScriptGate::face` carries the
target and that count; the gate is met once the engine's leg on the target
has spent as many, or landed (`World::npc_face_leg_accum`), and the child
takes the displayed frame the lag back from it. The count is not taken back
instead: a leg younger than the lag was armed after the displayed frame was
built, so the frame predates the record's arrival on the PC.
`conc3_ceremony_mist_monsters` is parked on `B2 40 18` with flat `64` six
frames into `CC 40 85 0F 00 3D` and flat `61` twelve into the
`CC 3D 85 0F 00 40` two passes before it. On the PC alone the engine met it on
flat `64`'s first turn frame and drew flat `61` a pass past the displayed
frame's turn (image `.943`, facing `.998`); met on the turn it
reads `.961` and `1.0`.

A capture with no camera mover on its
lists holds a landed shot (retail frees the mover when its glide ends), so
there the record's context is met on the gate PC only once the engine's glide
has landed too: `name_input_ui` is parked on the opening's `49 03` one op
after a 16-frame glide, and the first tick on that PC is the glide's first
frame. The run has a deadline of 9000 ticks; a gate it never
meets keeps the settle-window sample, and the `script` detail says which
it was.

The frame is gated two game frames earlier than the RAM. The field
double-buffers exactly as the battle does
([replayed casts](battle-casts.md#replayed-casts)): the display scans out the frame built two
frames before the one the RAM holds, so the image child's gate takes
`2 * step` vsyncs off the retail wait (`parity::retail_compare_script::displayed_script_gate_from_retail`,
the step rebuilt from the frame-duration history). The state channels keep
the RAM's wait. A gate with no wait to take back - one on the player's clip
latch, a text gate mid-page, a walk-to-tile's wait - keeps the RAM's phase,
and the child takes its frame `display_lag` ticks before the tick it meets
it on (`ScriptGate::takes_displayed_frame`, the `.retake` re-run). A box two
pager calls into its first row was not drawn yet, which no reveal counter
taken back names: `concend`'s box openings read `.79`..`.83` on the counter
and `.99`..`1.00` on the retake. `minigame_dance_pcsx` is parked `21` vsyncs into the wait
after `34 01 FF FF FF 1E`, a subtractive white walk-in (`27` vsyncs once a
white blend-`2` target loses its eighth), on a step-`3` frame; gated on the
RAM's wait the engine frame was darkened six vsyncs further than the one
on screen, and on the displayed wait the lit dancers match retail's to a
grey level. `rikuroa_post_caruban`'s Genesis tree, mid-morph six vsyncs into
a wait, had grown past the sapling retail shows. A camera glide in flight is
taken back the same way: the displayed frame had `2 * step` more vsyncs of
glide left (`kor5_post_436_organic`'s closing shot).

The gate is met on the first engine tick whose glide has no more left than
that, which is not the same progress: the mover credits the adaptive
frame-skip factor per logic tick (`t = min(t + DAT_1F800393, d)`,
`FUN_801DC0BC`), so how far a glide has come at a script phase is the
frame-skip history since its beat, and the engine's counter lands a frame
or two past retail's. On the frame it captures, the image child puts the
glide exactly the gate's frames short of its end
(`Camera::align_glide_frames_left`), keeping the engine's own start and end
poses. `kor5_post_436_organic` was one frame
further along an 80-frame linear glide (pitch `600` against retail's `590`,
eye Z `7622` against `7552`); on a tiled floor that one frame cost a quarter
of the image score.

The op-`0x35` sub-op `5` timed release is the same kind of history. The seed
replays the record from an op before the capture's PC, so a release it
re-arms has counted the engine's ticks since, and the dialogue the drive pages
is quicker than the player retail recorded. When the gate meets, the seed
stands the engine's release on the state's cells (`gp+0x808` / `+0x814` /
`+0x81C`): a release retail has spent, its field-BGM source stopped, fires
now; one retail still counts takes its elapsed vsyncs
(`retail_obs::seat_timed_release`). `chapter2_garmel_pre_songi` and
`chapter2_garmel_pre_zeto` are the cases: `P2[12]` runs `9 (2033) · 5 (100)`
and pages a line, and both states hold `2043` stopped behind the pending
commit.

A capture parked on the PC right after a record's `0x3F` scene change is
inside the departing scene's transition hold: the record spins on its
`26 FF FF` tail while the streaming actor (`FUN_8001FD44`) holds the old
scene. The engine retires the record on the tick it executes the `0x3F`, so
that PC is never one it holds; the gate is met once the record's context has
retired into a held transition, and then once the camera glide has no more
left than retail's. `son_arrival_from_doman` is such a capture: `map03`
`P2[13]`, the `son` portal cutscene, stages its shots with op `0x45`
configures (the last a 299-frame glide to pitch `814`, `H` `252`), and the
state is caught on its tail with that glide almost landed - the overworld's
"entry" camera there is that record's, not the zone camera's.

Three drives get the engine there without changing the retail state it
started from:

- **Resume.** A record the card-load entry does not start - its one-shot
  gate flag is already in the save, or its trigger is a walk-on tile the
  seat does not cross - is installed from its first opcode at the settle
  tick, ungated, as the modal timeline (a concurrent context when another
  timeline holds that slot). The record replays its own staging: its
  `MoveTo`s, camera beats and pokes run from the top. It is installed
  earlier when retail's system script says the record took the player
  before the scene's per-frame body ever ran
  ([below](#a-record-that-took-the-player-at-the-install-pass)). The system flags
  the record set in the straight-line run that ends on the gate PC (from
  its last jump, picker or flag test) are cleared first: retail executed
  that run to stand where it was captured, so its latches are already in
  the state, and a replay that tests them takes the other arm. `town0c`
  `P1[21]` sets `0x5C1` at `+0x7A` and tests it at `+0x76`; replayed with it
  up, the record went straight to the Queen Bee fight, past the shot
  `rim_elm_queen_bee_battle` is captured on. Engagement clears the same
  latches. They are also taken out of the save the seed lands
  (`RetailObs::seed_save`), so the scene entry never sees them: the
  record set them after that entry ran. `koin3` `P2[6]` sets `0x59C` two
  ops before the wait `minigame_dance_pcsx` is parked on, and the entry
  `P1[0]` reads that flag as "back from the dance floor" (`+0x178`): seeded
  with it up, the entry cleared it and spawned the judging record `P2[9]`,
  whose dialogue box sat over the frame. They are raised again at the
  settle tick, once the entry has run, so a record the seed never reaches
  still scores retail's flags; raised straight after the landing, an entry
  still running read them anyway. The comparand keeps the latches.
  A record the scene's
  own script **spawns** (op `0x44`) may be scored by the spawning arm rather
  than by itself: `rikuroa`'s `P1[0]` starts `2025` and spawns `44 5C`
  (`P2[50]`, the post-Caruban record) behind its `0x289` test, a marker
  `P2[50]` clears, so a card load takes the entry's other arm. The resume
  replays that arm's op-`0x35` words first
  (`man_field_scripts::walk_spawn_scores`: the last start within eight
  instructions of the `44`, through `World::replay_field_bgm_words`).
  A stop or pause counts as a start, and a start straight after one keeps
  it: `garmel`'s entry returns from the Zeto fight with `35 00 00 02` ahead
  of `44 41` (record 14, Zeto's defeat), and `kor5`'s returns from Gaza's
  with `35 00 00 02`, the park word `35 00 10 01` and `44 2A` (`P2[5]`).
  The park loads nothing, so the score stays stopped; replayed without the
  stop, both resumes sounded the entry's own track over a silent scene
  (`garmel_zeto_defeat_pre_line`, `kor5_p2_5_pre_raise`).
  A start counts only when no branch from elsewhere in the record joins
  between it and the spawn: `koin3`'s entry picks `2055` or `2018` on a box
  test and both arms meet at `+0x16C` ahead of the `0x59B` test that spawns
  `P2[8]`, so the `2018` start six instructions before `44 56` is one arm's,
  not the spawn's. Scored by it, `koin3_disco_king_points_box` replaced the
  `2055` the entry chose with `2018`.
  A record that runs *after* a spawned record has ended inherits that
  record's music the same way. `vozz`'s entry spawns the Songi aftermath
  `P2[14]` (`44 2A`) behind the fight's marker `0x2B5`; `P2[14]` clears the
  marker, raises `0x2B6` and swaps to `2025` (`35 E9 07 09` at `+0x456`,
  committed at `+0x4C9`), and the Genesis Tree touch `P1[7]` tests `0x2B6`
  (`+0x49`) and starts nothing before its own `2035` (`+0x3DF`). A card load
  over the same flags starts `2004`, so the touch states
  (`vozz_tree_vahn_touch_box`, `_closeup_noa_vahn`, `_rings`) held the wrong
  word. When the gate's record starts no track on its way to the gate PC and
  tests a flag such a spawned record raises, with that flag up and the
  marker down in the save, the seed replays the spawned record's last start
  and the control words after it first
  (`man_field_scripts::walk_marker_scores`).
- **Engagement.** A capture inside a conversation holds the talked-to
  placement's own context, engaged. The engine keeps a placement's idle body
  on a channel and runs a talk on its inline runner, so a record the engine
  finds only on its idle channel is engaged at the settle tick through the
  interaction probe's own dispatch (`World::trigger_field_interact`), on the
  placement whose interaction record carries the capture's head bytes. The
  runner holds its PC on a segment's start while the box is up - the PC
  retail's `+0x9E` holds - and the gate reads it like a timeline. The
  headless seed runs talks on the inline runner as both play hosts do
  (`WorldToggles::use_vm_dialogue`); without it the record never left its
  idle channel and the innkeeper states were sampled with no box on screen.
  A capture past a fight its talk staged is engaged where that fight's talk
  ended: retail's talk and the placement are one context, the talk ends on
  the `21` after the `3E` with the PC past it, and the engagement after the
  fight resumes there (`post_battle_resume`). `v0_1_post_battle_tetsu_town`
  is held on "You did well." at `town01` `P1[10]` `+0x804`, past the
  sparring fight's `3E FF 04` / `21` at `+0x7F7`; opened at the entry, the
  talk only reached that line through the fight, and the frame was sampled
  with no box. The same capture holds the system context on its install park
  (`+0x9F`): the return engaged Tetsu from the install slice (`B1 2E 08`
  behind the `0x23C` test), so the loop never ran a pass. An engagement is
  therefore taken early on the same rule as a resume
  ([below](#a-record-that-took-the-player-at-the-install-pass)) - left to the
  settle tick, the loop selected `0x19D` first.
  A placed object's record is engaged the same way: retail's touched object
  (`FUN_801D5B5C` raises its `+0x10 |= 0x100`) is a partition-0 context like
  a talk, and the engine keeps its idle body on the object-bind channel and
  runs a touch on the inline runner with a prop binding
  (`World::start_prop_interaction`). The seat stands the player where
  retail's stood, so no movement contact posts that touch; a gate the engine
  finds only on an object channel touches the prop whose record carries the
  capture's head bytes. `tower_field_walk` is caught in the lift's `P0[17]`
  at `+0xF4`, the `B3 F8 0A` arrival test after the player's walk onto the
  platform (`C7 F8 1F 0F 02`); left on its channel at `+0x14` the gate was
  never met in the deadline, and touched it is met a few ticks after the
  settle.
- **Paging.** From the settle tick on, while the record sits in a dialog box
  short of the gate PC, `Cross` is pressed every other tick - the presses
  the player made to page the conversation to where it was captured. A
  topic menu on the way is steered rather than confirmed blind: the cursor
  is walked onto the option whose branch target is the last one at or
  before the gate PC and confirmed there, with no press while the menu
  still slides in (one would commit its opening cursor). `Cross` alone took
  option 0 every time, and `v0_1_tetsu_dialogue_accept` looped on Tetsu's
  first topic, short of the spar arm (`town01` `P1[10]`, picker at
  `+0x17F`, third arm `+0x766`) it is captured in. Items the run gives on
  its way to the gate (op `0x39`, the same straight-line run whose flag
  sets are cleared above) are taken back before the replay, which grants
  them again: that arm gives item `119` at `+0x7A6`.

`play-window` takes the same gate as `LEGAIA_SCRIPT_GATE`, with the same
resume and paging, so the image channel frames the phase the state
channels scored; it is handed only when the headless run met the gate.

## A record that took the player at the install pass

The scene system script's context (tick `FUN_801DA51C`) is on the same actor
lists, and its PC `+0x9E` is where the entry script's last pass parked. The
system SM runs no pass while a record holds the player
([script-vm](../../subsystems/script-vm/engagement.md)),
so in a capture inside a cutscene that PC is the pass the record interrupted.
The opening's records interrupt the first one: `town01`'s system context sits
on `+0x9F` through `rim_elm_zoom_intro`, `vahn_walks_out` and
`name_input_ui`, and `map01`'s on `+0x13F` in `s2_rimelm_town01` - in both the
PC right after the install slice's last `0x21`, with the per-frame loop
(`town01` from `+0xA3`, `map01` from `+0x143`) never entered.

A resume at the settle tick runs that loop sixty times first, with a free
player at the seat, and the loop's first pass selects a region there: it
raised `0x19D` / `0x19E` in `town01` and `0x528` in `map01`, bits no retail
state of the opening holds, and picked the cave-brown clear colour under
`rim_elm_zoom_intro`. So the seed carries the system PC on the gate
(`ScriptGate::system_pc`, the `:s<pc>` tail of `LEGAIA_SCRIPT_GATE`) and
starts the record on the first tick the engine's own system script stands
on it (`ScriptGate::drive_resume`), before the next pass. The record's
latches are then left to the replay rather than raised at the settle tick.

Only an install park is taken early. A park inside the loop - one a later
jump comes back to, `legaia_engine_capture::script_gate::loops_back_to` - is a PC the
engine first stands on the tick *before* its own first pass, and retail's
body has run there: `rikuroa_post_caruban` and the `garmel` captures hold
the selector bit that pass raises, and keep the settle-tick resume.

What the replay exposes is the engine's own record execution, and two
shapes it has shown are worth knowing:

- **Talk bodies a cutscene never engages.** A placement's own script runs
  only while `+0x10 & 0x100` is up, and only a touch raises it; a poke, a
  walk or a placement from a cutscene record leaves it down
  ([`script-vm/engagement.md`](../../subsystems/script-vm/engagement.md)).
  An engine that stepped every placement a record addressed ran their talk
  bodies: `dolk2_market_noa`'s Noa (`P1[2]`) set `0x2FE`, and the `town01`
  opening states picked up `0x20A` / `0x23D` from `P1[10]` / `P1[11]`.
- **Where a record waits on a walk.** A player compass walk (`B7 F8` /
  `C1 F8`) does not park its record: the record runs on and waits at its
  next op on the player. A gate on that next op is met while the leg still
  plays, and an engine that parked on the walk itself met it only after the
  leg, with every beat after the walk late by a leg
  ([ending vignettes are mid-script](divergence-arrival.md#ending-vignettes-are-mid-script)).
