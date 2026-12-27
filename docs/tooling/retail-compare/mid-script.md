# Mid-script states

Part of the [retail comparison corpus](../retail-compare.md): field captures taken while a script
record runs, and the gate that brings the engine to the same point of the record before it is
scored.

A *gate* is the condition on which the engine is sampled. A *glide* is a camera move over a fixed
number of frames, a *leg* is a placement's scripted walk or turn, and the *pager* is the state
machine that types and turns the pages of a dialogue box.

## What the state holds

A field capture taken while a spawned record runs has that record's context on the SCUS
actor
lists (`_DAT_8007C34C..`, linked through `+0x00`):

| Field | Meaning |
|---|---|
| `+0x0C` | the field actor tick `FUN_8003BC08` |
| `+0x10 & 0x100` | the engaged bit |
| `+0x90` | script base, the record's script start |
| `+0x9E` | the PC that the runner `FUN_80039B7C` reads |
| `+0x50` | flat MAN record index (`FUN_8003BDE0` stores `N0 + N1 + i`) |
| `+0x54` | accumulator of the op-`0x4A` wait |

The cutscene camera mover (tick `FUN_801DC0BC`) on the same lists gives the progress of the shot:
`+0x9C` counts up to the duration `+0x9E`, and `+0x10 & 0x8` marks it finished. The scene system
script (tick `FUN_801DA51C`) and the player are not candidates.

## The gate

The seed runs the engine until its own context for the record is at the retail PC, with at
least
the retail wait and at most the retail glide left. The record is found by its first 48 bytes, so
the partition and the index need no mapping. The gate is also met when the engine has just
executed the op that retail is parked on. Some ops that stop a record for several frames in
retail finish within one slice in the engine (a channel flag already up, a walk already at
its tile).

The run has a deadline of 9000 ticks. If the gate is never met, the settle-window sample is kept,
and the `script` detail says which it was.

`play-window` takes the same gate as `LEGAIA_SCRIPT_GATE`, with the same resume and paging, so the
image channel shows the point that the state channels scored. It is passed only when the headless
run met the gate.

The sections below give the rules for records that are waiting on something other than a plain
wait.

### PCs held for one frame

Two kinds of PC are met without waiting for the glide, because the engine would otherwise
run on and meet the gate later than retail:

- **An op straight after a `4A` wait** (a cross-context `A2` / `A3` / `AB` / `AC` / `B1` / `B2`),
  where the record stops for one frame when the wait completes, and which runs in the next
  slice (`script_gate::arrival_frame_pc`).
  `conc3_mist_night_free` is parked on `P2[10]` `+0x18C5` (`A3 24 7F 7F`) with `23` glide frames
  left. The engine was there at `26..24`, a step-`3` frame ahead of its glide, and met the gate at
  `23` with `+0x18C5..+0x18DE` already run.
- **The last frame of a `4A` wait**, one frame step short of its target
  (`script_gate::last_wait_frame`). `vozz_tree_revival_return` is parked on `P2[17]` `+0x24B`
  (`4A 46 00`, count `68` at step `2`) with `56` glide frames left. The engine's glide was `20`
  frames behind there, and the gate was met on the frame after, with the `A2 09 23` behind the
  wait run, which binds flat `9`'s clip `35` a frame early.

### Dialogue boxes

A text segment is met once the engine's box has typed its page and waits for the press.
Most such captures show this frame. It includes the last page, whose press closes the box.
Counting only the page-turn wait missed every capture on a closing page (`garmel`'s Songi
taunt),
and the run sampled the settle window instead.

Other phases of a page are met on the same phase in the engine (`ScriptGate::pager`), over the
same row table: retail's `_DAT_801F3540[]` pointers, taken as offsets into the record, against the
window's row leads. If the engine never enters the phase, the gate falls back to the waiting page.

| Pager state (`_DAT_801F2734`) | What the capture shows | Met when |
|---|---|---|
| `0x0B` | text still typing | same window row (`_DAT_801F3530`), reveal counter `_DAT_801F2748` at least the capture's |
| `2` | a fresh box's load | the engine's window is in the same arm |
| `5` | the `0x24` page's load under the rows that the last page left | the same |
| `0x0C`, `0x0E`, `0x0F` | a scroll | the same, with the scroll word `_DAT_801F2738` at least as far |
| `0x0D` | a page that a press completed | the player pressed while the page was typing, so the seed presses once the engine's row has revealed as many characters as the capture's counter |
| `0x11` / `0x13` / `0x15` / `0x17` | a picker sliding in | the engine's slide count (`PickerSlide::count`) is down to the pager actor's `+0x54` |
| `0x12` / `0x14` / `0x16` / `0x18` | a picker taking input | the engine's menu takes input |

- **Typing.** `casino_ticket_counter_dialog` shows "This is the P" with the rest of its page still
  to type. When the gate was met on the page's wait, its frame showed the whole page and
  scored `0.976`. Met on the counter it scores `0.992`.
- **Pickers.** A prompt that ends on a picker byte waits in `0x19` like any page, and only the
  confirm press opens the menu
  ([`mes.md`](../../formats/mes.md#dialog-window-pager---fun_801d84d0)), so the seed presses once
  the prompt's page waits on the gate. The input arm uses the frame of the met tick, not the
  displayed one, because the slide ended frames before the capture.
  `doman_mrs_usha_quiz_picker_slide` / `_open` (Mrs. Usha's first question) scored `0.831`
  / `0.769` on the waiting page and score `0.997` / `0.998` on the input arm.

- **Later pages of a box.** The dialog state machine moves the record's PC onto each page as the
  press turns to it. On pager state `3` / `6` / `9` it walks the shown lines from `+0x9E` and
  stores the byte after them back in `+0x9E` (`0x80039BD4..0x80039C68`), `FUN_80038050` steps past
  the `0x24`, and the next line loads from that PC (`0x80039FA4..0x8003A000`). The engine
  pages a box's `0x24` chain inside one panel and keeps its PC on the first page's lead, so
  a capture on a
  later page is met on the panel's current page, and the seed stops paging there. `concend`
  `P2[0]` parks on `+0x6E8` and `+0x73E`, `concnow` `P2[13]` on `+0x969` to `+0xC72`; with
  the PC alone as the test, each was scored on the settle-window sample (image
  `.20`..`.36`, against `.94`..`.99` on the page).
- **A fresh box after a collapse.** After the `0x48` collapse the pager counts `_DAT_801F273C`
  down from `0x18` with no box drawn, then loads the next page (state `2`), while the row table
  still has the page before. The gate is met on its own page once the engine's box has
  collapsed and counted down as far (`RowWindow::box_gone`). `urudre3_zopu_hall` is parked
  on Songi's line at
  `+0x3AD`, with `20` of the count left and Zopu's row `+0x39E` in the table. When any open
  page met the gate, its frame showed Zopu's box still typing (`.788`; `.993` on the
  count).

### Text during a glide

The replay pages each box as soon as it can, and the recorded player did not, so every clock that
runs through a box (a camera glide, a placement's leg) is behind the text in the engine.

- **Caught mid-page with a glide in flight.** The gate is met on the pager alone, and on
  the captured frame the glide is set to retail's number of remaining frames
  (`Camera::align_glide_frames_left`). `juui1`'s
  cutscene record types a line at `+0x438` with retail's reveal counter at `4` and `196` glide
  frames left, where the engine had `264`. With both as the test, the box was fully typed
  over a frame that shows none (`juui1_vortex_noa_close` `.999`).
- **Just past a box.** The displayed gate adds the `0x48` collapse (pager state `0xA`) to a gate
  on a non-text op there, met in the same way and past a walking placement's leg too.
  `juui1_vortex_gala_box` is parked on `+0x23F`, a `33` test on flat `8`'s face leg, one collapse
  call after the press. With the leg as the test, the engine's box had disappeared `22`
  ticks before the frame. The state channels keep the RAM gate and its legs.
- **Holding the press.** The displayed frame is earlier than that press by the display lag,
  and it shows the whole page with its mark, so the recorded player let the page finish
  typing. The drive usually presses while a
  page types, which completes it at once, and in the frame one lag before that press the
  box's first row was still typing. For a gate past the press the drive lets the page type
  and holds the press
  `COLLAPSE_PAGE_HOLD_TICKS` past the page's first waiting call (`ScriptGate::advance_pad`).
  `juui1_vortex_gala_box` then shows both rows and the mark (`634` pixels off, the mark's blink
  phase among them).

### Glides

- **Within the frame step.** Retail's mover adds the whole frame step at once (`t +=
  DAT_1F800393`, `FUN_801DC0BC`), so its frames left fall in steps on the same game frame
  as the record's wait, while the engine's count falls one vsync at a time. A gate with no wait
  keeps the exact test, because there the glide is the only clock. When it was met a vsync
  early, `son_field_door_hop`'s walkers had not finished the frame.

- **A wait identifies the frame.** A gate parked inside a `4A` wait is met on the wait
  alone, and the
  capture aligns the glide to retail's frames left. The two clocks do not have to agree. A
  glide started before a box keeps running for as long as the recorded player took to
  press, and that time is different in the replay. The engine's glide is therefore a
  constant number of frames off retail's on every frame of the wait, and no frame matches
  both. `juui1_vortex_exit_flash` has `87` left on
  wait `36` at step `3`; with the glide as the test the engine ran to wait `39`, and the
  three flying placements were `48` units past retail's. `vozz_tree_revival_return` has
  `60` left on wait
  `64` of `P2[17]`'s `4A 46 00` behind a paged line; with the glide as the test, the record
  left the wait and its `A2 09 23` bound flat `9`'s clip `35` over the `34` on screen
  (`.9914`; on the wait
  `.9946`).

- **Ticking on the frame it is armed.** The actor sweep `FUN_8002519C` reads a node's `next`
  before it calls the handler (`lw s1,0x0(s1)` at `0x800251D8`, the `jalr` at `0x800252B4`), and
  the spawn links the mover at the tail (`FUN_80020454`). A mover spawned by the tail record is
  therefore first ticked on the next frame, and one spawned with another node behind the record is
  ticked on the same frame. The engine's count starts on the next frame. The state shows which
  case it is:
  - a live mover right behind an engaged record ticked late (`son_field_door_hop`,
    `vozz_genesis_tree_songi`);
  - one behind any other node ticked at once (`map01`'s credits record with the ambient emitter
    `FUN_801D6058` spawned after it, `conc3_mist_night_free` with its grade actor). There a
    gate with no wait is met when the engine's glide has one frame step more left than
    retail's (`ScriptGate::glide_lead`): `credits_rimelm_walkaway_pcsx` and
    `ending_vignette_rimelm_walkaway` read position `1`, `conc3_mist_night_free` facing and npcs
    `1`, `juui1_vortex_party_flying` image `1.000`.

- **Armed again while a mover lives.** `FUN_801DD310` looks the live mover up by its tick word
  (`jal 0x8003CF04` with `0x801DC0BC` at `0x801DD348`) and arms it again in place
  (`0x801DD39C..0x801DD49C`). It keeps its node behind the record contexts, so it adds the
  step on the arming frame. The engine's script-side count does the same
  (`World::armed_glide_frames`),
  as its camera mover already did. `dream_noa_purple`'s record arms a glide again with `331`
  frames left to `60` and walks the player beside it; when the count started on the frame
  after, the gate put the player one step past retail's.
- **No mover on the lists.** Retail frees the mover when its glide ends, so such a capture has a
  finished shot, and the gate is met only once the engine's glide has finished too.
  `name_input_ui` is parked on the opening's `49 03` one op after a 16-frame glide, and the first
  tick on that PC is the glide's first frame.

### Walks and turns

- **A walk-to-tile's wait.** `B3 <t> 0A` tests the halt bit that a walk-to-tile on the same actor
  (`C7 <t> <x> <z> <mode>`) raised, so the record stays on that PC for the whole walk. On
  the player (`0xF8`) the op halts the record and uses the record's own `+0x94`; on a
  placement it
  halts the placement. `ScriptGate::tile_walk` has the target, the tile and the walker's
  remaining distance, and the gate is met once the engine's walker is as near. If the
  walker arrived on the capture's frame, its halt bit is clear while the record is still on
  the test, and the gate is met once the engine's walker arrives too. Three `concend`
  checkpoints 60 vsyncs apart had all met on the first
  tick of the walk (position `.175`, `0`, `0`; with this rule `1`), and `concnow` `P2[13]`'s 
  wait on flat `50` at `+0x399` scored image `.34` with the PC alone and `.84` with the
  walk.

- **A finished face leg.** `4C 85` / `8E` / `8F` aimed at a placement arms the walk kernel's
  FaceTarget leg on it, and the record's next cross-context op on that placement waits for the
  turn. The leg's last frame clears the placement's `0x400` in its actor tick (`FUN_8003774C`,
  `0x80038004`), after the record's slice, so in a capture the record can be on that op
  with the turn already done. Such a gate has `FACE_LANDED` in `ScriptGate::walk`. It is
  met once no
  face leg turns that placement in the engine (`World::npc_face_leg_in_flight`), and the child
  takes its frame the display lag before that. `credits_eddoman_fullscreen_pcsx` is parked on
  `AC 14 07` behind `CC 14 85 0F 00 15`. On the PC alone flat `20` was on the turn's first frame
  (`0xD5C` against retail's `0x92E`; facing `.8`, image `.985`); with the rule they are
  `1.0` and `.992`.

- **A face leg in flight.** With the halt still set, the leg's count `+0x54` shows how far
  the turn has run (the frame step a tick, the arming frame's included). `ScriptGate::face`
  has the
  target and that count. The gate is met once the engine's leg has spent as many or finished
  (`World::npc_face_leg_accum`), and the child takes its frame the display lag before that. The
  count itself is not taken back, because a leg younger than the lag was armed after the displayed
  frame was built. `conc3_ceremony_mist_monsters` is parked on `B2 40 18` with flat `64` six
  frames into `CC 40 85 0F 00 3D` and flat `61` twelve into the `CC 3D 85 0F 00 40` two passes
  before it. On the PC alone the engine met it on flat `64`'s first turn frame and drew flat `61`
  a pass past the displayed frame's turn (image `.943`, facing `.998`); with the rule it scores
  `.961` and `1.0`.

- **A face leg of the gate's record.** The resume replays the gate's record from its first opcode,
  so its face legs (`CC <flat> 85|8E|8F`) turn in the engine on the replay's own clock. A leg that
  landed inside the display lag is still turning on the frame the child takes the lag back, and the
  RAM's landed heading is newer than that frame. On such a gate
  (`ScriptGate::takes_displayed_frame`) the child takes no [heading
  seat](seeding.md#placement-headings) for a flat the record turns this way
  (`scripted_seats::record_face_flats`). `conc3_ceremony_mist_monsters_displayed`, recaptured two
  passes on from `conc3_ceremony_mist_monsters`, holds flat `61` landed on `2350`; seated there, the
  soldier stood a turn's last steps ahead of retail's (image `.9054`), and on the replay's turn the
  still scores `.9263`. A sidecar with `actor` rows names the displayed pass's heading, and the
  child takes that one ([the sidecar](seeding.md#the-displayed-frames-sidecar)): the recaptured
  still scores `.9622`.

### Scene changes

A capture parked on the PC right after a record's `0x3F` scene change is inside the
departing scene's transition hold: the record loops on its `26 FF FF` tail while the
streaming actor (`FUN_8001FD44`) keeps the old scene. The engine ends the record on the
tick on which it executes the `0x3F`, so it never has that PC. The gate is met once the
record's context has ended with the transition on hold and the camera glide has no more
frames left than retail's.

`son_arrival_from_doman` is such a capture. `map03` `P2[13]`, the `son` portal cutscene, 
sets up its shots with op `0x45` configures (the last a 299-frame glide to pitch `814`, `H`
`252`), and
the state was saved on its tail with that glide almost finished. The overworld's "entry" camera
there is that record's, not the zone camera's.

## The displayed frame

The image child's gate is two game frames earlier than the RAM. The field double-buffers as the
battle does ([replayed casts](battle-casts.md#replayed-casts)): the display shows the frame
built two frames before the one in the RAM. The child's gate therefore takes `2 * step`
vsyncs
off the retail wait (`parity::retail_compare_script::displayed_script_gate_from_retail`, with the
step rebuilt from the frame-duration history). The state channels keep the RAM's wait. A camera
glide in flight is taken back in the same way, with `2 * step` more vsyncs left
(`kor5_post_436_organic`'s closing shot).

- `minigame_dance_pcsx` is parked `21` vsyncs into the wait after `34 01 FF FF FF 1E`, a
  subtractive white walk-in (`27` vsyncs once a white blend-`2` target loses its eighth), on a
  step-`3` frame. On the RAM's wait the engine frame was darkened six vsyncs too far; on the
  displayed wait the lit dancers match retail's to a grey level.
- `rikuroa_post_caruban`'s Genesis tree, mid-morph six vsyncs into a wait, had grown past the
  sapling that retail shows.

A gate with no wait to take back (the player's clip latch, a text gate mid-page, a walk-to-tile's
wait) keeps the RAM's phase, and the child takes its frame `display_lag` ticks before the tick on
which it meets it (`ScriptGate::takes_displayed_frame`, the `.retake` re-run). A reveal
counter taken back cannot represent a box two pager calls into its first row, because the
box was not drawn yet: `concend`'s box openings scored `.79`..`.83` on the counter and
score `.99`..`1.00` on the retake.

### Final alignment

Two values are set to retail's on the captured frame, because they depend on how long
retail's frames were:

- **The glide.** The mover adds the frame step per logic tick (`t = min(t + DAT_1F800393,
  d)`,
  `FUN_801DC0BC`), so the engine's count is a frame or two past retail's when the gate is met. 
  The child sets the glide to the gate's remaining frames
  (`Camera::align_glide_frames_left`) and keeps the
  engine's own start and end poses. `kor5_post_436_organic` was one frame further along an
  80-frame linear glide (pitch `600` against retail's `590`, eye Z `7622` against `7552`), which
  cost a quarter of the image score on a tiled floor.

- **The op-`0x35` sub-op `5` timed release** of the music. The seed replays the record from an op
  before the capture's PC, so a release that it arms again has counted the engine's ticks since.
  When the gate is met, the seed sets the engine's release from the state's cells (`gp+0x808` /
  `+0x814` / `+0x81C`). A release that has already fired in retail, with its field-BGM
  source stopped, fires now; one that is still counting gets its elapsed vsyncs
  (`retail_obs::seat_timed_release`). In
  `chapter2_garmel_pre_songi` and `chapter2_garmel_pre_zeto`, `P2[12]` runs `9 (2033) · 5 (100)`
  and pages a line, and both states have `2043` stopped behind the pending commit.

## Reaching the gate

Three drives bring the engine to the gate: it resumes the record, engages a placement, or pages a
conversation.

### Resume

A record that the card-load entry does not start is installed from its first opcode at the settle
tick, without its trigger conditions. Either its one-shot gate flag is already in the save, 
or its trigger is a walk-on tile that the placed player does not cross. It runs as the
modal timeline, or as a
concurrent context when another timeline holds that slot, and replays its own staging (its
`MoveTo`s, camera changes and pokes) from the start. It is installed earlier if retail's
system script shows that the record took control of the player before the scene's per-frame
body ever ran
([below](#a-record-that-took-the-player-at-the-install-pass)).

**Latches.** The system flags that the record set in the straight-line run that ends on the gate
PC (from its last jump, picker or flag test) are cleared first. Retail executed that run before
the save, so its latches are already in the state, and a replay that tests them would take the
other arm. Engagement clears the same latches. They are also taken out of the save that the seed
loads (`RetailObs::seed_save`), because the record set them after the scene entry ran. They
are set again at the settle tick, so a record that the seed never reaches is still scored
with retail's flags. If they were set straight after loading, an entry still running would
read them. The comparison keeps
the latches.

- `town0c` `P1[21]` sets `0x5C1` at `+0x7A` and tests it at `+0x76`. When it was replayed
  with the flag set, the record went straight to the Queen Bee fight, past the shot on
  which `rim_elm_queen_bee_battle`
  was captured.
- `koin3` `P2[6]` sets `0x59C` two ops before the wait on which `minigame_dance_pcsx` is parked,
  and the entry `P1[0]` reads that flag as "back from the dance floor" (`+0x178`). With it
  set, the entry cleared it and spawned the judging record `P2[9]`, whose dialogue box
  covered the frame.

**Music of the spawning record.** A record that the scene's own script spawns (op `0x44`) may get
its music from the spawning arm. The resume replays that arm's op-`0x35` words first
(`man_field_scripts::walk_spawn_scores`: the last start within eight instructions of the `44`,
through `World::replay_field_bgm_words`).

- `rikuroa`'s `P1[0]` starts `2025` and spawns `44 5C` (`P2[50]`, the post-Caruban record) behind
  its `0x289` test, a marker that `P2[50]` clears, so a card load takes the entry's other arm.
- A stop or pause counts as a start, and a start straight after one does not cancel it.
  `garmel`'s entry
  returns from the Zeto fight with `35 00 00 02` ahead of `44 41` (record 14, Zeto's defeat), and
  `kor5`'s returns from Gaza's with `35 00 00 02`, the park word `35 00 10 01` and `44 2A`
  (`P2[5]`). The park loads nothing, so the score stays stopped. Without the stop, both resumes
  played the entry's own track over a silent scene (`garmel_zeto_defeat_pre_line`,
  `kor5_p2_5_pre_raise`).
- A start counts only if no branch from elsewhere in the record enters between it and the
  spawn.
  `koin3`'s entry picks `2055` or `2018` on a box test, and both arms meet at `+0x16C` ahead of
  the `0x59B` test that spawns `P2[8]`, so the `2018` start six instructions before `44 56`
  belongs to one arm. Used for the spawn, it replaced the `2055` of `koin3_disco_king_points_box`
  with `2018`.

**Music of an earlier record.** A record that runs after a spawned record has ended inherits that
record's music. `vozz`'s entry spawns the Songi aftermath `P2[14]` (`44 2A`) behind the fight's
marker `0x2B5`. `P2[14]` clears the marker, sets `0x2B6` and changes to `2025` (`35 E9 07
09` at
`+0x456`, committed at `+0x4C9`), and the Genesis Tree touch `P1[7]` tests `0x2B6` (`+0x49`) and
starts nothing before its own `2035` (`+0x3DF`). A card load over the same flags starts `2004`, 
so the touch states (`vozz_tree_vahn_touch_box`, `_closeup_noa_vahn`, `_rings`) had the
wrong word.
The seed replays the spawned record's last start, and the control words after it, when two
conditions hold (`man_field_scripts::walk_marker_scores`): the gate's record starts no track on
its way to the gate PC, and it tests a flag that such a spawned record sets, with that flag
set and the marker clear in the save.

### Engagement

A capture inside a conversation has the engaged context of the placement that the player
talked to.
The engine keeps a placement's idle body on a channel and runs a talk on its inline runner, so a
record that the engine finds only on its idle channel is engaged at the settle tick through the
interaction probe's own dispatch (`World::trigger_field_interact`), on the placement whose
interaction record has the capture's head bytes. The runner keeps its PC on a segment's
start while the box is open, as retail's `+0x9E` does, and the gate reads it like a
timeline. The headless
seed runs talks on the inline runner as both play hosts do (`WorldToggles::use_vm_dialogue`);
without this the record never left its idle channel, and the innkeeper states were sampled
with no box on screen.

- **Past a fight that the talk staged.** Retail's talk and the placement are one context, and the
  talk ends on the `21` after the `3E` with the PC past it, so the engagement resumes there
  (`post_battle_resume`). `v0_1_post_battle_tetsu_town` is on "You did well." at `town01`
  `P1[10]` `+0x804`, past the sparring fight's `3E FF 04` / `21` at `+0x7F7`. When the talk
  was opened at its start, it reached that line only through the fight, and the frame was
  sampled with no box.
- **From the install slice.** The same capture has the system context on its install park
  (`+0x9F`): the return engaged Tetsu from the install slice (`B1 2E 08` behind the `0x23C` test),
  so the loop never ran a pass. An engagement is therefore taken early by the same rule as a
  resume ([below](#a-record-that-took-the-player-at-the-install-pass)). When it waited for
  the settle tick, the loop selected `0x19D` first.
- **Placed objects.** Retail's touched object (`FUN_801D5B5C` raises its `+0x10 |= 0x100`) is a
  partition-0 context like a talk. The engine keeps its idle body on the object-bind channel and
  runs a touch on the inline runner with a prop binding (`World::start_prop_interaction`). 
  The seeded player is already where retail's was, so no contact starts that touch. If the
  engine finds the gate only on an object channel, the seed therefore touches the prop
  whose record has the capture's head bytes. `tower_field_walk` was saved in the lift's
  `P0[17]` at `+0xF4`, the `B3 F8 0A` arrival
  test after the player's walk onto the platform (`C7 F8 1F 0F 02`). When the object stayed
  on its channel at `+0x14`, the gate was not met before the deadline. With the touch it is
  met a few ticks after the settle.

### Paging

From the settle tick on, while the record is in a dialog box short of the gate PC, `Cross` is
pressed every other tick, as the player did to page the conversation.

In a topic menu on the way, the seed chooses the option. The cursor is moved onto the
option whose branch target is the
last one at or before the gate PC and confirmed there, with no press while the menu still slides
in, because a press would confirm the option on which the cursor starts. `Cross` alone took
option 0 every time, and
`v0_1_tetsu_dialogue_accept` looped on Tetsu's first topic, short of the spar arm (`town01`
`P1[10]`, picker at `+0x17F`, third arm `+0x766`).

Items that the run gives on its way to the gate (op `0x39`, the same straight-line run whose flag
sets are cleared above) are taken back before the replay, which grants them again. That arm gives
item `119` at `+0x7A6`.

<a id="a-record-that-took-the-player-at-the-install-pass"></a>

## Records that take the player at the install pass

The scene system script's context (tick `FUN_801DA51C`) is on the same actor lists, and its PC
`+0x9E` is where the entry script's last pass parked. The system script runs no pass while
a record controls the player ([script-vm](../../subsystems/script-vm/engagement.md)), so in
a capture
inside a cutscene that PC shows which pass the record interrupted.

The opening's records interrupt the first pass. `town01`'s system context is on `+0x9F`
through
`rim_elm_zoom_intro`, `vahn_walks_out` and `name_input_ui`, and `map01`'s on `+0x13F` in
`s2_rimelm_town01`. In both the PC is right after the install slice's last `0x21`, with the
per-frame loop (`town01` from `+0xA3`, `map01` from `+0x143`) never entered.

A resume at the settle tick would run that loop sixty times first, with a free player. The
loop's first pass selects a region: it set `0x19D` / `0x19E` in `town01` and `0x528` in
`map01`, bits that are not set in any retail state of the opening, and picked the
cave-brown clear colour under
`rim_elm_zoom_intro`. The gate therefore has the system PC (`ScriptGate::system_pc`, the
`:s<pc>` tail of `LEGAIA_SCRIPT_GATE`), and the record starts on the first tick on which the
engine's own system script is there (`ScriptGate::drive_resume`), before the next pass. The
record's latches are then left to the replay instead of being raised at the settle tick.

This applies only to a park in the install slice. The engine first reaches a park inside the loop
(one that a later jump returns to, `legaia_engine_capture::script_gate::loops_back_to`) on the
tick before its own first pass, while retail's body has already run there. `rikuroa_post_caruban`
and the `garmel` captures have the selector bit that this pass sets, and keep the
settle-tick resume.

## Engine faults found by the replay

The replay runs the engine's own record execution, and it has shown two general faults:

- **Talk bodies that a cutscene never engages.** A placement's own script runs only while
  `+0x10 & 0x100` is set, and only a touch sets it; a poke, a walk or a placement from a
  cutscene record does not
  ([`script-vm/engagement.md`](../../subsystems/script-vm/engagement.md)).
  When the engine stepped every placement that a record addressed, it ran their talk
  bodies:
  `dolk2_market_noa`'s Noa (`P1[2]`) set `0x2FE`, and the `town01` opening states picked up
  `0x20A` / `0x23D` from `P1[10]` / `P1[11]`.
- **Where a record waits on a walk.** A player compass walk (`B7 F8` / `C1 F8`) does not park its
  record: the record runs on and waits at its next op on the player. A gate on that next op
  is met while the leg still plays. When the engine parked on the walk, it met the gate
  only after the leg, and everything after the walk was late by the length of the leg
  ([ending
  vignettes](divergence-arrival.md#ending-vignettes-are-mid-script)).
