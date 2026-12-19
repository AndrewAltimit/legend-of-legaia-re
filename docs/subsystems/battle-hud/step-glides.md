# Battle HUD: every step's glide and the round boundary

Part of [the battle HUD and screen chrome](../battle-hud.md): each stepper step's glide, the flow byte, the film against retail and the closing glides.

<a id="every-steps-glide"></a>

## Glides per step

Every step of the command menu raises, moves and removes its HUD records by the same rule. `FUN_801D8DE8(record, mode)` raises the record's text actor on seat A for mode bit 0 clear and on seat B for bit 0 set, both at `y - 2` (`0x801D92E0..0x801D93DC`). Unless bit 1 is set, it registers a glide to the other seat with `FUN_801DB7B0(slot, ctx[+0x1C], ctx[+0x1B], x, y - 2)`.

`FUN_801D9BBC` then moves it `start + (target - start) * elapsed / total` a pass, `elapsed` growing by the frame step `*(0x1F800393)` (`0x801D9C14..0x801D9C28`), and snaps it onto the target on the pass whose remaining frames are within the step. A record not in the step's list is removed at once when the step's `anim` byte is `1` or `3` (the handle reset `FUN_801D99BC`).

Which seat is on screen depends on the record, so the table below sorts each glide by where it goes:

- **In** rises on an off-screen seat and lands on screen.
- **Out** goes from its current position to an off-screen seat.
- **Moves** goes between two on-screen seats.
- **Snap** is raised with no glide (mode bit 1).

The records by id:

| Id | Record |
|---|---|
| `00`-`05` | The round prompt's `Begin` / `Run` and their tab and exit twins |
| `06` / `4E` / `4F` | The roster panels |
| `07` | The active-actor bar |
| `08`-`0B` | The ring's Item / Attack / magic / Spirit arms |
| `0C`-`0E` | The chosen arm on the breadcrumb trail |
| `0F` / `52` | The arts entry's AP bar / the AP plate |
| `10`-`15` | The flee and commit confirm chips and their exit twins |
| `16`-`19` | The item and magic windows (list, description) |
| `1A` | The plaque behind the tab |
| `1B`-`1E` | The arts entry's direction chips |
| `1F` / `64` | The magic window's `MP` / `Lv` tabs |
| `29` / `2A` | The target plaque and its outgoing twin |
| `2B`-`2D` | The commit log's rows |
| `32` / `33` / `3B` / `3C` | The target steps' name plates |
| `34` / `53` / `58` | The bar's, the plate's and the magic arm's Spirit twins |
| `3F` / `40` | The lone tab's exit twins |
| `54` / `55` | The attack-mode prompt's `Command` / `Auto` |
| `56` / `57` | Their gold twins (the pressed chip leaves on its twin) |

| Step | Edge | In | Out | Moves | Snap |
|---|---|---|---|---|---|
| `0x00` | `0x14` -> `0x1E` | 06 4E 4F | - | 00 03 | - |
| `0x01` | `0x1E` -> `0x28` | 09 0A 08 0B 07 1A 52 | 05 06 4E 4F | 01 | - |
| `0x02` | `0x28` -> `0x1E` | 05 06 4E 4F | 07 08 09 0A 0B 1A 52 | 01 | - |
| `0x03` | `0x1E` -> `0x32` | - | 02 06 4E 4F | 10 13 04 | - |
| `0x04` | `0x32` -> `0x1E` | 02 06 4E 4F | 11 15 | 04 | - |
| `0x05` | `0x28` -> `0x3C` | 06 4E 4F 16 17 | 07 09 0A 0B 52 | 0C | 01 1A |
| `0x06` | `0x3C` -> `0x28` | 09 0A 0B 07 52 | 06 4E 4F 16 17 | 0C | 01 1A |
| `0x07` | `0x28` -> `0x46` | 06 4E 4F 18 19 1F 64 | 07 08 09 0B 52 | 0E | 01 1A |
| `0x08` | `0x46` -> `0x28` | 09 08 0B 07 52 | 06 4E 4F 18 19 1F 64 | 0E | 01 1A |
| `0x09` | `0x28` -> `0x50` | 0F 1B 1C 1D 1E | 07 08 0A 0B | 0D | 01 1A 52 |
| `0x0a` | `0x50` -> `0x28` | 0A 08 0B 07 | 0F 1B 1C 1D 1E | 0D | 01 1A 52 |
| `0x0b` | `0x50` press | - | - | - | - |
| `0x0c` | `0x50` -> `0x5A` | 29 | 1B 1C 1D 1E 52 | - | 01 0D 0F 1A |
| `0x0d` | `0x5A` cursor | 29 | 2A | - | 01 0D 1A |
| `0x0e` | `0x5A` commit, next ring | 09 0A 08 0B 07 1A 52 | - | 2B 2C 2D | 01 |
| `0x0f` | `0x5A` -> `0x50` | 1B 1C 1D 1E 52 | 29 | - | 01 0D 0F 1A |
| `0x10` | `0x28` back a member | 0A 07 52 | 34 53 58 | 2B 2C 2D | 09 08 0B 01 |
| `0x11` | Spirit, next ring | 0A 0B 07 1A 52 | 34 53 58 | 2B 2C 2D | 09 08 01 |
| `0x12` | `0x3C` -> `0x5B` / `0x5D` | 29 | 06 4E 4F 16 17 | 33 3B | 01 1A |
| `0x13` | `0x5B` / `0x5D` -> `0x3C` | 06 4E 4F 16 17 | 29 3C | 33 | 01 1A |
| `0x14` | `0x5B` cursor | 29 | 2A | - | 01 1A 3B |
| `0x15` | item / magic commit, next ring | 09 0A 08 0B 07 1A 52 | - | 2B 2C 2D | 01 |
| `0x16` | `0x3C` -> `0x64` | 07 29 | 06 4E 4F 16 17 | 33 3B | 01 1A |
| `0x17` | `0x64` -> `0x3C` | 06 4E 4F 16 17 | 07 29 3C | 33 | 01 1A |
| `0x18` | `0x64` cursor | 07 29 | 2A 34 | - | 01 1A 3B |
| `0x19` | `0x46` -> `0x5C` / `0x5E` | 29 | 06 4E 4F 18 19 1F 64 | 32 3B | 01 1A |
| `0x1a` | `0x5C` / `0x5E` -> `0x46` | 06 4E 4F 18 19 1F 64 | 29 3C | 32 | 01 1A |
| `0x1b` | `0x46` -> `0x65` | 07 29 | 06 4E 4F 18 19 1F 64 | 32 3B | 01 1A |
| `0x1c` | `0x65` -> `0x46` | 06 4E 4F 18 19 1F 64 | 07 29 3C | 32 | 01 1A |
| `0x1d` | `0x3C` -> `0x66` | 29 | 16 17 | 33 3B | 01 06 4E 4F 1A |
| `0x1e` | `0x66` -> `0x3C` | 16 17 | 29 3C | 33 | 01 06 4E 4F 1A |
| `0x1f` | `0x46` -> `0x67` | 29 | 18 19 1F 64 | 32 3B | 01 06 4E 4F 1A |
| `0x20` | `0x5A` commit -> `0x6E` | - | - | 10 13 2B 2C 2D | 01 |
| `0x21` | `0x6E` -> `0x28` | 09 0A 08 0B 07 52 | 11 15 | 2B 2C 2D | 01 |
| `0x22` | item / magic commit -> `0x6E` | - | - | 10 13 2B 2C 2D | 01 |
| `0x23` | Spirit -> `0x6E` | - | 08 09 0A 34 52 | 10 13 2B 2C 2D | 01 |
| `0x24` | `0x6E` -> `0xFE` | - | 12 14 3F | 2B 2C 2D | - |
| `0x25` | `0x32` -> `0xFE` | - | 12 14 40 | - | - |
| `0x26` | `0x50` cancel, wipe | - | - | - | 01 0D 0F 1A 1B 1C 1D 1E 52 |
| `0x27` | `0x1E` -> `0x6E` | - | 05 06 4E 4F | 10 13 01 | - |
| `0x28` | `0x6E` -> `0x1E` | 05 06 4E 4F | 11 15 | 01 | - |
| `0x29` | `0x6E` -> `0xFE`, no log | - | 12 14 3F | - | - |
| `0x2a` | `0x28` -> `0x78` | 55 54 | 08 0A 0B | 0D | 01 07 1A 52 |
| `0x2b` | `0x78` -> `0x28` | 0A 08 0B | 54 55 | 0D | 01 07 1A 52 |
| `0x2c` | `0x78` -> `0x50` | 0F 1B 1C 1D 1E | 07 55 56 | - | 01 0D 1A 52 |
| `0x2d` | `0x78` -> `0x5A` | 29 | 07 52 54 57 | - | 01 0D 1A |
| `0x2e` | `0x5A` -> `0x78` | 55 54 07 52 | 29 | - | 01 0D 1A |
| `0x2f` | `0x50` -> `0x78` | 55 54 07 | 0F 1B 1C 1D 1E | - | 01 0D 1A 52 |
| `0x30` | `0x28` -> `0x5A` | 29 | 07 08 0A 0B 52 | 0D | 01 1A |
| `0x31` | `0x5A` -> `0x28` | 0A 08 0B 07 52 | 29 | 0D | 01 1A |

The edges are read off each arm's `li a0,<step>` / `jal 0x801D388C` in
`FUN_801D0748` (`BattleState::surface_step_for_edge` lists the sites). Step
`0x0B` is the arts entry's own presses and holds nothing; steps `0x0D`,
`0x14` and `0x18` are cursor steps on a surface already up.

Some records are moved by the step's own case code before the shared tail spawns them, so the static seats do not give their motion. The breadcrumb chips land at `width(name) + 0x54` (`0x801D3968..0x801D39AC`), the arts chips are placed by their cost ([the arts entry](../arts-command-gauge.md)), the commit log's rows by their member, and the target steps' name plates by the name. The second argument of `FUN_801D388C` picks the battle camera's case (`0x801D41C0..0x801D43B0`), not anything the HUD draws.

Every glide runs on the battle pass: `elapsed` takes the frame step on each
pass and a pass spans that many vsyncs, so the sixteen-frame glide lasts
sixteen vsyncs at any cadence and draws only retail's pass positions.

Grade: `disassembly` (the spawner, the stepper and the call sites) and
differential (below).

**Port.** `engine-battle::battle_hud_state::SUBDRAW_TABLE` and `PLACEMENT_SEATS` carry the table and the seats (`engine-scene`'s `battle_hud_subdraw_disc` pins both against the disc and the SCUS image). `record_motion` / `RecordMotion::at` carry the spawner's seat pick and the stepper's arithmetic. `BattleState::start_surface_glide` names the step beside the surface hold: `set_battle_flow` on every flow edge, and the commit arms for the steps that do not change the byte (`0x0E`, `0x11`, `0x15`, `0x10`, and `0x20` / `0x22` / `0x23` into the confirm). The hold's own clock is the glide's.

`engine-battle-hud::surface_record_offset` gives any record's position this frame, which the shared builders draw: the bar, the panels, the AP plate, the tab plaque, every chip cluster, the cluster a step sends off (`battle_leaving_command_chips`), the trail's third tab (`battle_third_tab_glide`), the item and magic windows and their tabs (`engine-screens::battle_item_window_slide`), the arts entry's AP bar, and the entry an abort closed (`World::arts_input_closing_view`, steps `0xA` / `0x2F`). The glide changes no input timing, because it shares the hold the port already kept.

**Check against retail.** The differential `arts_entry_build::every_steps_records_glide_as_the_port_moves_them` runs each step whole through the tail with the spawner and the glide registration live, then the stepper pass by pass at frame step `1`. Every record of all fifty steps matches `record_motion` on all seventeen passes, and the HUD's read off a stepped `BattleState` matches retail's actor on every pass for every record not moved at its spawn end.

Steps `0x21` and `0x24` walk the member cursor back a member (`FUN_801D32BC(1)`: the previous seat with HP `+0x14C` and no `+0x16E & 0xF84` status, `ctx[+0x1F] - 1`) and raise the logged members' launched rows (`0x2E + i` for `i < 3 * ctx[+0x1F]`, `0x801D5570` / `0x801D56A0`). The differential therefore sets two members logged and the cursor on the third. On a zeroed context the walk leaves the count at `0xFF` and the raise runs into records the SCUS image never initialises.

The case code re-seats these records before the tail spawns them, and the
port draws each from the same seats:

- The chosen arm's chip on the trail (`0x0C` / `0x0D` / `0x0E`) lands at
  `width(name) + 0x54`, written into its seat B by steps 5 / 7 (`0x0C`,
  `0x0E`) and 9 / `0x2A` / `0x2C` (`0x0D`) and by no later step, so a step that
  sends it back (`0C/1`, `0D/1`, `0E/1` in steps 6, 8, `0xA`, `0x2B`, `0x31`)
  raises it there and glides it onto the arm's ring seat, standing in for the
  arm the step leaves out (`battle_trail_return_offset`).
- A target step's name plate: the item steps (`0x12`, `0x16`, `0x1D`,
  `0x801D4138`) and the spell steps (`0x19`, `0x1B`, `0x1F`, `0x801D42F0`)
  stage the item's or spell's name into records `0x3B` / `0x3C` (spell `0`'s
  name from `0x65` up) with its measure as their width, give both the trail's
  `x`, seat `0x3B` on the window's hand row (`*(0x8007BB64)` /
  `*(0x8007BB68)`, `(174, 45)` on row 0) and land the arm's tab copy (`0x33` /
  `0x32`, `FUN_801D5718`) on the trail with seat B at `y = -24`. So the open
  flies the name from the hand onto the trail while the arm's tab leaves off
  the top, and the cancel (`0x13`, `0x17`, `0x1E`; `0x1A`, `0x1C`) brings the
  tab back down and sends the name off the top (`3C/0`). Port:
  `battle_third_tab_glide`, the cancel's name `BattleState::target_step_pick`.

A step's records that leave with the surface draw on their way off: the item
and magic windows under the ring (steps 6 / 8, from
`BattleState::item_menu_closing` / `spell_menu_closing`, the window as it stood
before the cancel), the magic window under its target steps (`18/1 19/1 1F/1
64/1`), the target-select plaque on a cancel (`29/1`, back to the seat it slid
in from, `BattleHud::sync_target_select_leaving`).

The flee confirm's `Run` tab walking back (`04/1`, step 4) leaves the tab seat
as the round prompt's blue `Run` chip, not as the gold tab it stood as: a
PCSX-Redux film of `gaza2_card_first_menu` (Right, Cross, then Circle under
`autorun_hud_glide_film.lua`) shows the record blue from its first frame at
`(16, 12)` to its landing at `(180, 86)`, which is what the port draws.

The round prompt's pair leaves by halves. Step 1 sends `Run` off the right edge
(`05/0`, `(180, 88)` to `(328, 88)`) while `Begin` walks up to the tab seat, and
step 3 sends `Begin` off the left (`02/0`, to `(-44, 88)`) while `Run` does. The
same film shows both on the blue plate, and `battle_leaving_command_chips` draws
them.

Not drawn as retail yet: the logged members' launched rows steps `0x21` /
`0x24` raise (`0x2E..`) are the commit log's own launch.

## Flow byte on leaving a step

<a id="the-leaving-arm-stores-the-flow-byte-on-its-own-pass"></a>

Every arm that leaves a command surface for the ring or the attack-mode prompt stores `ctx[+0x06]` and runs its sub-draw step on the same pass: the target cursor's commit moving on to the next member (step `0x0E`), the item and magic windows' cancels (`6` / `8`), the arts entry's empty cancel (`0xA` / `0x2F`). The step's records spawn at `elapsed = 0` on that pass, the stepper moves them from the next, and the menu SM reads no press until they land.

The empty cancel's target depends on the option word. Under `Select` (`_DAT_800846C4 == 0`) it stores the attack-mode prompt `0x78` and runs step `0x2F`. Under `Automatic` / `Command` it stores the ring `0x28` and runs step `0xA` (`0x801D2178..0x801D21AC`).

Port: `World::return_to_battle_command` reopens the surface and records the change where the arm runs. Left to the ring's next tick, the change after a commit would fall on the first pass after the commit's own glide landed and run a second step (`0x31`, the cursor's cancel), so the next member's ring would slide in twice and the pad stay held sixteen vsyncs more. Grade `disassembly`.

<a id="which-record-stands-on-top"></a>

## Which record stands on top

Where two records cross, the one with the lower list key is on top, frame and
words alike. A placement record carries two keys, at `+0x00` and `+0x01` of
`0x80076C10 + id * 0x18`. `FUN_801D8DE8` hands `FUN_8003541C` the first when it
raises the record on seat A (`0x801D92E8`) and the second on seat B
(`0x801D935C`), and that routine links the text actor into a list sorted on the
key. `FUN_80031D00` walks the list from its head and links each actor's glyphs
and frame into one ordering-table slot. The slot draws its last link first, so
the head of the list is drawn last.

A step that brings a window in therefore raises it over what it sends off, and
the cancel puts it under what comes back:

| Step | On top | Below |
|---|---|---|
| 5, ring to item window | The description (`16`), then the list (`20`) | The ring arms (`21`-`24`), the commit log (`29` on) |
| 6, item window to ring | The ring arms (`15`-`18`), the list (`20`), the log (`29` on) | The description (`42`) |
| 1, round prompt to ring | The ring arms (`15`-`18`) | The leaving `Run` (`28`) |
| 1, round prompt to ring | The bar (`39`) | The panels (`43`-`45`) |

The sparring tutorial's box (key `1`) and the Triangle arts list (key `0`) lead
the list and stand over everything.

Grade: `disassembly`. The films of `gaza2_card_first_menu` under
`autorun_hud_glide_film.lua` agree: the list covers the arms as the item and
magic windows open, and the arms cross over the list on the cancel.

**Port.** `battle_hud_state::PLACEMENT_KEYS` carries the keys
(`battle_hud_subdraw_disc` pins them against the SCUS image), and
`engine-battle-hud::battle_record_keys` picks each record's by the step in
flight. Both hosts draw every sprite and then every glyph, so the battle
builders name which draws are which record's
(`battle_screens::BattleSpriteLayer::runs`, `BattleTextLayer::runs`), and
`engine-ui::hud_stack::stack` orders the plates by key and cuts the words a
lower key's plate covers. It runs on the lists as the UI layout placed them,
under every layout, and changes nothing while no two pieces cross. A glyph a
plate's edge splits into more than one part keeps its largest.

<a id="a-film-against-retail"></a>

## Film comparison

A film of the whole command menu puts every tracked element at retail's position at each elapsed value both films reach. The film is `gaza2_card_first_menu` through the ring, the item window and back, the attack prompt, the arts entry and its cancel, `Auto`'s cursor and back, the magic window, its all-allies target and back, and the window back to the ring. Each element is tracked by template in both films and paired by elapsed.

`autorun_hud_glide_film.lua` drives a battle state from a pad schedule and writes, each vsync, the flow byte, the frame step and every live glide record (`ctx[+0x11B4 + 0xC*k]`: total, elapsed, target, start; the actor at `ctx[+0x1074 + 4*k]` and its drawn seat) beside a screenshot. `play-window`'s sweep writes the engine's step and glide clock beside each frame under `LEGAIA_DIAG_HUD_GLIDE=1`.

Two differences come from the frame timing, not the HUD. Retail passes at step `3` there and the port's frame-cost model at `2`, so the films share every second or third position. Retail also displays the frame it built two passes earlier: its frame at vsync `v` shows the glide table of `v - 6`, where the port draws the tick it ran, so retail's motion shows six vsyncs later on screen.

<a id="the-closing-glides-and-the-round-boundary"></a>

## Closing glides and the round boundary

The next round can start a pass late because the last action's closing glides are still landing. The menu SM runs on every battle pass, ahead of the action SM: the frame driver calls `FUN_801D0748` at `0x80047014` and then, while the flow byte reads `0xFF`, `FUN_801E295C` at `0x80047048`. The stepper therefore moves the Done band's closing glides through the action phase like any other record, and its gate also holds the next round's `0x14` dispatch.

The teardown starts the closing glides on the first `0x51` pass that leaves the countdown `ctx[+0x6D8]` under `0xC` (`0x801E6154`), and the band exits on the first pass that leaves it negative (`0x801E60F0`). Both counts fall by the frame step on the same passes the stepper adds it to the glides' `elapsed`, and the change to `0x14` takes two more passes (`0x5A` stores `0xFF`, whose arm stores `0x14`). The sixteen-vsync glides therefore land within a pass of the `0xFF` pass, and the stepper returns non-zero on the pass a record lands. When that is the flow byte's first pass at `0x14`, the gate skips it and `0x14` dispatches a pass later:

| Recording | Cadence over the band | `0x14` |
|---|---|---|
| `party_basic_attack_vs_gobu_gobu` | `2` throughout | the glides snap on the `0xFF` pass (return `1`); `0x14` dispatches on its first pass, six vsyncs after the exit |
| `chitei2_kemaro_v2_pre_lava_breath` | `3` from the launch, `2` from the exit | the glides snap on `0x14`'s first pass (return `1`), which the gate skips; `0x14` dispatches a pass later |
| `battle_kor_spoon_strike` (a full party) | `3` throughout | `0x14` dispatches on its first pass (`autorun_cast_sequence.lua`'s flow log: `0x5A`, `0xFF`, `0x14`, `0x1E` three vsyncs apart) |

The first two read off `autorun_round_boundary_hold.lua` (one row per pass at `0x801D0B34`, the dispatch at `0x801D0C84` and the action SM's entry); all three are battles with no stage module. The level-up banner's press skip (`0x801E6078..0x801E60B4`, the countdown set to `-1`) exits on the launching pass itself, so a press there holds the next round's `0x14` for the glides' remaining passes: `ceil(16 / step) - 2` of them.

**Plaque and bar between actions.** Between the teardown and the next action's seed the band holds no actor plaque. The teardown's list wipe (`FUN_801D99BC` at `0x801E6170`) leaves only the closing glides it spawns, and the next seed raises `0x44` from the top edge (`FUN_801E6D84`). The readout bar (record 7) follows the same wipe. On an item turn it names the member in `ctx[+0x20]`, the item's target, and a Fury Boost raises the AP bar and plate (`0x0F` / `0x52`) over that target in its place ([state `0x3E`](../battle-action/states-spirit-run.md#state-0x3e---spirit---fire)).

A retail recording across a turn change (map01's Gobu Gobu strike into Evil Fly's turn, every vsync) agrees. The plaque slides out over twelve vsyncs, the band shows no plaque for twelve more (`0x0A`, the seed `0x0C`, `0x14`, `0x19`), and the next plaque slides in from above. The bar slides out, is absent for four vsyncs, and rises again.

**Cluster and target plaque past the exit.** The combo cluster (record 80) and the target plaque (record `0x51`) close on the same launch, so their last frames draw outside the action too. The battle-end recordings show both through the end gate `0x5A` and the stream hold's first pass at two vsyncs a pass (`jou_gala_ironhead_kill`: the plaque at `y = 212`, `217`, `223` on the last `0x51` frame and the two behind it, gone on the fourth). The port keeps a closed cluster until its slide lands (`BattleHud::arm_combo`) and draws the plaque on the seat its launch closed on (`BattleState::target_plaque_close_seat`) while the phase is idle; at a battle's end the results arm steps both glides, as the menu SM's stepper runs ahead of the sequencer. Grade `capture`.

**Port.** The wipe is `BattleState::action_hud_wiped`, kept until the next raise. Under it the plaque draws nothing once its closing glide has landed (`legaia_engine_battle_hud::battle_active_actor`), as the move label does, and the bar follows it (`battle_readout_bar_slot`). The stepper counts the closing launch in its return (`BattleState::step_action_plate_glides`). `BattleState::step_pass_glide_gate` reads the gate on the pass grid: a pass is gated when a glide was in flight as the last pass ended, and a staged battle uses the next ungated pass on the latch. The round boundary (`RoundFlow::boundary_hold`) holds its last pass, the `0x14` dispatch, while that gate is shut.
