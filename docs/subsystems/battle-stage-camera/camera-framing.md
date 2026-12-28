# Battle camera: projection, framing cases and the tween

Part of [battle stage and camera](../battle-stage-camera.md): the projection, how a frame's camera is chosen, the framing cases, the ease-out tween, the idle orbit and the entry sweep.

## Projection and pose

The battle view matrix is rebuilt each frame from one pitch, one yaw and one translation. In game
mode `_DAT_8007b83c == 0x15`, `FUN_80026ce4` -> `FUN_80026f50` builds the view matrix each frame
through the Euler kernel `FUN_80026988` (cos table `DAT_8007b7f8`, sin table `_DAT_8007b81c`),
composed with the identity base matrix `DAT_80010b84` and stored at `DAT_8007bf10`. For a PSX
(Y-down) world vertex `v`:

```
screen = H * (R*v + TR) / Ze          R = Rx(pitch) * Ry(yaw)
```

The reference pose is the far (round prompt) framing: `pitch = 32` (≈2.8° down-tilt), `roll = 0`,
`TR = (0, 1280, 7680)`, `H = 256`, look-at at the world origin, and `yaw` the free orbit azimuth.
[`scripts/pcsx-redux/autorun_battle_render_capture.lua`](../../../scripts/pcsx-redux/autorun_battle_render_capture.lua)
confirms it byte-exact on a `map01` battle save, reading at the `func_0x801d02c0` breakpoint (at
frame 0 the globals hold stale field state): `mode=0x15 pitch=32 roll=0 TR=(0,1280,7680) H=256`, a
28×28 grid, battle actors at scale `+0x72 = 0x1000` (1.0), and the dome registered at
`DAT_8007C018[2]`. `H = 256` and the base matrix hold through every phase; only the pose moves.

The port composes this as `Proj_H * T(TR) * R * F` (`F` = the renderer's
Y-flip). `battle_cam_script::battle_vp` is the shared matrix. In `play-window`:

| | `retail_battle_mvp` | `battle_dome_camera_mvp` |
|---|---|---|
| Pose | the fixed `TR = (0, 1280, 7680)` | the live phase-scripted pose |
| Role | camera-RE reference and regression target | every battle draw |
| Reached by | tests only (`#[allow(dead_code)]`) | the play-window battle path |

`retail_battle_mvp` matches the hand-rolled projection and the savestate framebuffer to 0.0002 px.
`battle_dome_camera_mvp` falls back to the far framing at its minimum depth on the first frame.
Both build on `battle_mvp_with_tr`, which keeps the pinned projection a valid oracle for the live
one.

<a id="how-a-frames-camera-is-chosen"></a>
## Choice of the frame's camera

Three routines set the camera in turn: the SCUS frame driver's entry sweep, the battle tick with
its menu driver, and the action state machine. Each calls `FUN_801D5854(actor, case)`, which
builds three tween-target vectors and passes them to the tween builder `FUN_801D829C`. The walker
task `FUN_8002149C` then moves the live pose.

```mermaid
flowchart TD
    F["Battle frame"] --> E{"Entry counter gp+0x330 parked at 0xFF?"}
    E -- "no" --> SW["Entry sweep: drift, then case 2"]
    E -- "yes" --> A{"Action SM running?"}
    A -- "no, flow byte ctx+6 owns the frame" --> M{"Surface"}
    M -- "Begin/Run 0x1E, confirm 0x6E" --> C9["Case 9 far framing + idle orbit"]
    M -- "ring 0x28, arts 0x50, item/magic" --> C0["Case 0 member close-up"]
    M -- "target cursor" --> C13["Case 1 enemy / case 3 ally"]
    A -- "yes, ctx 7" --> S{"State band"}
    S -- "setup 0x00 0x0A 0x0B" --> OR["Last framing stands, yaw orbits"]
    S -- "seed 0x0C, action 0x14..0x48" --> C6["Case 6 action framing"]
    S -- "strike 0x1E..0x20" --> C78["Case 7 two-shot or case 8"]
    S -- "done 0x50 0x51, gate 0x5A" --> DN["Category fork: 6, 8 or orbit"]
    S -- "0x52 0xFD" --> C8["Case 8"]
    S -- "party run's seed, 0x6B" --> C9
    S -- "monster flight 0x68 0x69" --> C6
    C6 --> T["Shared tail"]
    C78 --> T
    C8 --> T
    DN --> T
    C0 --> T
    C13 --> T
    C9 --> T
    SW --> T
    T --> AC{"Option not Far and target index below 8?"}
    AC -- "yes, art has an arm" --> PA["FUN_801D71B8 re-arms a shorter tween"]
    AC -- "no" --> W["FUN_8002149C walks the step table"]
    PA --> W
```

### A run

A Run's seed skips case 6 (`0x801E2D3C`). The party arm calls case `9` on that pass instead
(`0x801E2DA0..0x801E2DD8`), over its `0xE` frames, and neither `0x64` nor `0x65` calls a framing
case. The walker therefore keeps the seed's increments, `ceil(gap / 0xE)` a vsync times each
pass's step, until every lane lands on the group framing.

A monster's flight frames nothing on its seed. `0x68` adds `0x780` or `0x800` to the yaw counter
`ctx[+0x6DA]` and arms case `6` on the heading the monster stood on (`0x801E5AA8..0x801E5AD8`);
the takedown `FUN_801E7824` zeroes that heading next, so the case `6` of every `0x69` pass turns
to the new one. The hold `0x6A` arms nothing, and the shot stands while the monster runs out of
it. The pass that leaves `0x6A` and every pass of `0x6B` arm case `9` and turn the yaw by
`-2 * step` (`0x801E5BD4..0x801E5C38`).

Port: `BattleCamera::set_phase_on_state`, `FLIGHT_HOLD_STATE`, `FLIGHT_END_STATE`.

### Between two actors of a round

Between two actors of a round the camera stays on the last shot. The end-of-action gate `0x5A`
arms the finished actor's framing once more (`0x801E6428..0x801E6470`): case `8` for an Attack
with `ctx[+0x6CE]` still zero, nothing for a Run, case `6` otherwise. The setup states `0x00`,
`0x0A` and `0x0B` arm nothing: the tween walks on and the yaw turns.

How the yaw turns depends on the state:

- In `0x00` / `0x0B` the prologue's store (`0x801E2A3C..0x801E2A6C`) orbits it by `-2 * step` a
  pass.
- The wait arm `0x0A` forks on the round's turns-begun counter `0x801F69D0` (`lw v0,0x69d0(v0)` at
  `0x801E2B9C`; zeroed by `0x00`, raised by each seed). On the round's first turn it orbits the
  same way (`0x801E5BE4..0x801E5C04`). Behind an earlier turn it adds the yaw counter's drift
  `4 * step / 3` instead (`0x801E2BC0..`), so the shot that stands turns forward with the counter.

The pass that begins a round orbits twice: it opens in the commit confirm, which the battle tick
`FUN_801D0748` orbits (`0x801D0784..0x801D07CC`), and the commit runs the action SM in the same
frame, whose prologue orbits `0x00` again. The next actor's seed `0x0C` then tweens from that shot
to its own case 6 (`0x801E2D50`).

Only a round's first actor stands on the far framing in those states, the one the prompt's case
`9` left. Over the library's states parked in `0x0A` with a spent key on `ctx[+0x13]`, every tween
table holds the last actor's endpoints with the walker landed:

| State | Last actor | Shot |
|---|---|---|
| `kor_ghost_knight_pre_v_windhash` | Noa, Spirit, style `2` | case 6: pitch `128`, `TR (0, 1024, 3276)`, focus her seat |
| `noaru_barra_v2_pre_multi_cutter` | a monster's spell | case 6: pitch `0`, `TR (0, 1280, 4915)`, focus its seat |
| `chitei2_kemaro_v2_pre_lava_breath` | a monster's strike on Noa | case 8: pitch `128`, `TR (0, 768, 2457)`, focus her body pair |
| `taiku_topaz_pre_hyper_heal` | none this round | case 9: pitch `32`, `TR (0, 1280, 8712)` |

Port: `battle_cam_script::end_of_action_phase` and `BattleCamera::set_phase_on_state`, which notes
a held wait arm (`WAIT_ARM_STATE`) so the camera step drifts the yaw there instead of orbiting.
Retail's state byte reads `0xFF` through the command band, and the engine's SM rests on its
round's last pass instead (the Done band's `0x51` as the camera reads it, since the pass that
claims `0x5A` rewrites the byte), so `battle_cam_inputs` hands any action state to the framing
only while the round is executing. With the leftover state passed through instead, the Begin / Run
prompt and the commit confirm took the Done band's framing instead of case 9, and the `Auto`
target cursor - which opens under no member surface - its slow case-6 orbit instead of case 1
(`the_command_band_ignores_the_last_rounds_action_state`).

The gate's pass frames the seat it ran on, not the next one. The port's host can arm the next
actor (state `0x00`, a new `ctx[+0x13]`) in the tick the Done or gate pass ran, before the camera
steps on that pass, so the camera keeps the seat of the pass it frames
(`BattleState::sm_ran_actor`, `battle_cam_inputs::ran_pass_actor`). The films that show the hold
are in the [case notes](case-notes.md#shot-held-between-actors).

## Framing cases

`FUN_801D5854`'s case argument indexes a ten-entry jump table at `0x801CEA00`
(PROT 0898 file `0x1E8`).

| Case | Entry | Shot | Pitch | Yaw | TR | Focus | Tween `a3` |
|---|---|---|---|---|---|---|---|
| `0` | `0x801D59E0` | member close-up (ring, arts input, pickers) | `32` | `0x8F0 - actor[+0x46]` | `(-512, height[char], 2457)` | the member | `0xC` |
| `1` | `0x801D5A6C` | target cursor on one enemy; submenu-exit swing | `0x100` | `0x800 - bearing(target -> focus)` | `(0, 0x600, prescale(0x800))` | the commanding member | `0xC` |
| `2` | `0x801D5BB0` | menu-driver transition; the entry sweep's close-in | `0` | `0` | `(0, 0x600, 0x700)` | acting actor (the origin in the sweep) | `0xC` |
| `3` | `0x801D5BD4` | menu-driver transition; target cursor on one ally | `32` | `0x900 - ally[+0x46]` | `(0, height, 2457)` | the ally | `0xC` |
| `4` / `5` | `0x801D7138` | none - straight to the shared tail (whole-side cursors) | - | - | - | - | - |
| `6` | `0x801D5CE8` | per-action framing (in-fight arm; the battle-over arm only under `DAT_8007BD71 == 0xFE`) | `0` | `ctx[+0x6DA] - actor[+0x46]` | `(0, 0x500, ctx[+0x6D0])` | acting actor, live position | `0xC` |
| `7` | `0x801D65DC` | post-strike two-shot | `0` | as case 6, then a one-way unwrap | `(0, 0x500, ctx[+0x6D0])` | attacker-target midpoint | `0xC` |
| `8` | `0x801D67D0` | end of action, on the target | by target state | case 7's base `- 0x100` | by target state | the target | `0xC` |
| `9` | `0x801D6EF4` | far framing (round prompt) | `32` | passed through (orbit) | `(0, 1280, max(span * 3, 0x800))` prescaled | formation centre | `0xE` (`0x801D712C`) |

`a3` is a duration in display frames, and a camera step is two frames, so `0xC` is a 6-step tween
and `0xE` a 7-step one. `height[char]` is the per-character table `0x801F4D2C`; it and the focus
trio are detailed under [case
0](../battle-action-helpers.md#case-0---the-submenu-close-up-framing).

#### Camera trace of one fight

The table below gives the same cases as one solo fight plays them, from a PCSX-Redux camera trace
on the `s5_tetsu_battle` anchor (rotation trio `0x8007B790` and translation trio `0x800840B8`
logged every vsync, cross-checked against the catalogued mednafen Tetsu states):

| Phase | pitch | yaw | TR | Motion |
|---|---|---|---|---|
| tutorial dialogue up | 0 | 0 | `(0, 1280, 1638)`, focus the speaking monster's seat `(0, 800)` | held static |
| dialogue dismiss | 0→32, `+6`/step | orbit resumes | z 1638→7680, `+864`/step | rate-clamped glide |
| Begin/Run menu | 32 | free | `(0, 1280, z)` | idle orbit `-4` yaw/step |
| command submenu | 32 | **2288** | `(-512, 1152, 2457)` | 6-step glide in, then held |
| submenu exit | swings 32→256→32 | eases to 0 | via `(0, 1536, 3276)`, back to menu TR | 6-step swing + 7-step return |
| target cursor (cursor `0x5A`) | 256 (enemy) / 32 (ally) | per case 1 / 3 | `(0, 1536, 3276)` / `(0, height, 2457)` | 6-step glide, re-armed per cursor move |
| action executing | 0 (or floor-tilted) | `0x800 − facing`, or `ctx[+0x6DA] − facing` | `(0, height, 0x500)` party / `(0, 0x500, ctx[+0x6D0])` monster | 6-step glide in, 7-step out, then held |

The traced numbers are one fight's values of the formulas: the submenu yaw `2288` is
`0x8F0 - actor_facing`, and the menu depth lands on `7680` for the solo Tetsu seats. Per-seat
variation lives in the focus trio, which a solo trace cannot tell from a constant.

<a id="the-tween-is-an-ease-out"></a>
## Ease-out tween

Every framing eases out, because it is **re-armed each pass**. The three target vectors are
rebuilt from the live actor record each display frame and `FUN_801D829C` re-emits the step table.
The target is never frozen at the state change. Each rebuild divides the remaining gap by `a3`
again, and `FUN_8002149C` adds `increment * frame_step` before the next pass. A pass therefore
covers about a sixth of what remains at the 30 Hz tick, and the camera is still closing in long
after the twelfth frame.

The step table at `ctx[+0x118C]` confirms this in two captures. `nivora_duel_mid_blazing_slash`
reads yaw / TR z increments `59` / `55` with `589` / `547` to go; `battle_noa_miracle_art_combo`
reads `66` / `86` with `587` / `772`. Each is exactly `ceil((rem + frame_step * step) / 0xC)`: a
table one pass old with one walk applied. A drifting yaw trails its counter by a few units while
the gap stays under `0xC` - the eight units the `0x19` parks read.

Case 9 is the exception while the round prompt unfolds. The menu SM's state arm re-arms
case 9, but while any widget glide is in flight the SM returns before that arm
(`0x801D0B2C..0x801D0BA0`), so the prompt's first frames walk the table the round's
opening armed, once, linearly.
`gaza2_card_first_menu`, ten vsyncs into `0x1E`, reads TR z increment `353` with `1050` to go and
TR y `19` with `47`, which is `ceil(gap / 0xE)` of a table armed eleven frames earlier from the
entry sweep's close-up (TR `(0, 0x600, 2867)`), not a re-arm's `ceil(1050 / 0xE) = 75`.

Port: `BattleCamera::retarget_action_glide` / `retarget_post_action_glide` /
`retarget_menu_glide` are the re-arms, each a `Glide::chase` over the case's
frame count. `retarget_menu_glide` skips only the two segments that are not a
walk to the far framing: the rate-clamped dialogue dismiss and the scripted
submenu-exit swing. The glide-table kernel itself is `battle_camera`
(`FUN_801D829C`).

<a id="the-resting-yaw-is-the-orbit-and-battle-init-zeroes-it"></a>

## Idle orbit and resting yaw

The yaw is a clock that starts at zero in every fight. Battle init `FUN_80055B6C` overwrites the
shared rotation trio: pitch `0x3C`, yaw and roll `0` (`sh zero,-0x486e(at)` at `0x80055E84` is the
yaw), TR `(0, 0x500, 0x1C00)` (`0x80055E50..0x80055E90`). From there the yaw is a clock. The entry
sweep leaves it alone, case 9 passes it through, and two writers decrement it by
`DAT_1F800393 * 2`:

| Writer | Code | Gate |
|---|---|---|
| battle tick `FUN_801D0748` | `0x801D07AC..0x801D07CC` | flow byte `ctx[+6]` is `0x1E` / `0x32` / `0x6E` / `0xFE` |
| action SM `FUN_801E295C` | `0x801E2A3C..0x801E2A6C` | `ctx[7]` is `0x00` or `0x0B` |

The two never add up, because the action SM does not run while the flow byte is in charge of the
frame. A 240-vsync PCSX-Redux trace parked at `battle_gaza2_prompt`
(`scripts/pcsx-redux/autorun_battle_cam_orbit.lua`, Exec breakpoints on both stores) counts the
tick's store once per battle tick and the SM's never. The prompt orbits at `-2` per display frame,
which is `-4` per camera step (one step per 2 vsyncs, -120 units/s).

There is therefore no single resting yaw. Five battle save states at the identical far framing
(`ctx[7] == 0x00`, pitch `32`, `TR (0, 1280, 7680)`, focus at the origin, `±800` seats) read yaws
`224`, `2632`, `3136`, `3808` and `3882`, because they were taken at five different times.

### Entry yaw in the port

At yaw `0` the eye looks down the seat axis and the two rows project to the same screen X. Retail
opens every fight there and orbits out of it.

The port's default reaches the prompt off that axis: the far framing's orbit starts on the azimuth
the field camera left, moved off the seat axis by `battle_entry_yaw`. This is a port judgement,
carried by `BattleCamInputs::entry_yaw`, which `battle_cam_inputs` fills from
`World::locomotion.camera_azimuth`.

The opening keeps retail's yaw. The [entry sweep](#the-battle-entry-sweep) and the name
hold run on retail's yaw `0`, so the whole enemy party is in frame under the intro
banner, and the hand-over to case 9 swings the yaw out to the set-aside azimuth over
its own glide
(`BattleCamera::start_entry_sweep`, `hand_over_from_entry_sweep`). Opened on the field azimuth
instead, the close-in on the origin left most of the enemy row out of frame.

Two cases keep retail's zero throughout: the sparring fight, whose sweep, name hold and caption
close-up are all framed on it, and every fight in the retail-faithful mode (the toggle is
`WorldToggles::battle_entry_off_axis`, which `pin_retail` lowers). Both PCSX-Redux openings
(`gaza2_card_battle_init`, `cort_evolved_card_battle_init`) read yaw `0` under the sweep, and so
does a walked random encounter filmed vsync by vsync from battle init through the sweep's park and
90 vsyncs past it (`scripts/pcsx-redux/autorun_battle_intro_rand.lua` from
`kor_field_route_walk`).

<a id="the-battle-entry-sweep"></a>
## Battle-entry sweep

The entry sweep is the first camera move of a fight: the camera rises, pulls in and closes on the
stage centre. The SCUS frame driver `FUN_80046A20` runs it before the battle tick takes over. Its
entry counter `gp+0x330` (`0x8007B648`) counts the load up to `0x80` and then, advancing by the
frame step `0x1F800393` a pass, runs the sweep (`0x80046EEC..0x8004700C`):

| Counter | Camera |
|---|---|
| `0x80..0xA1` | TR y `+= 0x30 * fs`, TR z `-= 0x40 * fs` from battle init's pose: the camera rises and pulls in |
| `0xA2..=0xC0` | `FUN_801D5854(0, 2)` every pass: case 2 builds its rotation target from the prologue's zeroed words (`0x801D58AC..0x801D58B4`), so it aims at yaw `0` |
| past `0xC0` | parked at `0xFF`; the battle tick `FUN_801D0748` runs from then on |

### Step of the sweep's passes

The sweep does not open on the fight's own step. The game-mode transition `FUN_80016230` zeroes
the frame-time ring (`0x80016234..0x80016274`), so the sweep opens on the step the transition's
last frame left and then on `1` until a pass long enough to raise it has been pushed, and the
stage loader's pass (the first at `0x84` or more, `0x80046F04`) is the last of those.

The first pass's step is the one the intro's completion frame left in `0x1F800393`: that frame
carries the completion arm's attach of the battle track (`FUN_8001E54C(5, ..)`,
`0x801CF91C..0x801CF930`), whose byte copies of the bundle's header and score (`FUN_8001A8B0`,
`14` cycles a byte) dominate it. The port prices the frame from the intro's style and the bundle
its phase 2 read (`World::seat_opening_first_step`, `frame_clock::intro_completion_frame_cost`)
and opens the sweep on its step (`BattleCamera::set_entry_first_step`): `2` on the Queen Bee, `4`
on `vozz_genesis_tree_songi` and `1` on the walked random fights, as retail does. A fight no
priced intro led into opens on `ENTRY_FIRST_PASS_STEP` (`2`) ([`rand()` order of the opening](camera-opening.md#the-openings-rand-order)).

Port: `BattleCamera::entry_sweep_opening_step` (`ENTRY_MEASURED_FROM`); the stage colour ramp
takes the same step on those passes. The pacer prices the sweep's passes and the name hold's as it
does every frame: the ones ahead of the loader read `95..98` hblanks on every filmed opening, and
a full party's first fifteen after it `549..617`, so its ring holds step `3` for about thirty
passes. The port prices them too (`WorldToggles::battle_opening_frame_cost`,
`ENTRY_PRE_LOAD_PASS_COST`), and the passes from the loader to the round start match retail's
count on the Queen Bee, `vozz_genesis_tree_songi` and a walked `noaru` fight. The counter values
of the filmed entries are in the [case notes](case-notes.md#entry-sweep-captures).

### End of the sweep

The camera stays on the close-in, the first monster in frame, through the battle tick's first
passes and the name hold. The next framing is the `0x14` arm's. From there the tutorial cuts to
its dialogue close-up and any other fight re-arms case 9.

Port: `BattleCamera::start_entry_sweep`, armed on a fight's first camera frame
(`BattleCamInputs::entry_sweep`), and `BattleCamInputs::open_held` for the stay.
The port's round open waits for it as retail's flow does: no press reaches a
command surface (`BattleState::battle_command_pad_held`) and the HUD projectors
report no handle (`battle_hud_phase` is `Idle`, `battle_command_chips` is `None`),
so `Begin | Run` and its status windows open, and unfold, after the sweep and the
[entry fade](camera-opening.md#the-battle-entry-fade) it overlaps. The enemy-name labels and their
`ctx[+0x6D6]` hold belong to the battle tick's flow `0x0A` / `0x0B`, which the frame
driver reaches only past the sweep (`0x80046EF8` / `0x80047014`), so the port neither
shows nor drains them until the sweep is over
(`BattleState::battle_entry_sweeping`).

Every fight keeps retail's order: the flow reaches `0x14` only past the sweep and the name hold,
so the port holds the first round start - and the battle loop with it - until both are done
(`BattleState::battle_open_held`, [the open's
timeline](../battle-command-flow.md#the-opens-timeline)). The sparring fight's side-band arms
Tetsu's caption on that `0x14`: `s5_tetsu_battle`, caught under the sweep at flow `0x00`, shows
the bare arena, and `v0_1_battle_start_tetsu`, at `0x14`, the caption over the close-up.
