# Field locomotion: the frame denomination law

Part of [field locomotion](../field-locomotion.md): retail's two clocks, the player tick's legs, cadence invariance, when the game sees a press and walk speed.

Every per-frame number on this page is counted in one of two retail clocks. Mixing them up is the usual cause of a "1.67x fast / 0.6x slow" field bug.

<a id="retails-two-clocks"></a>

## Vsyncs and game ticks

- **The vsync.** The display frame, 60 per second.
- **The game tick.** One pass of the master frame driver `FUN_80016444`.

`DAT_1F800393` (scratchpad, `0x7f` off the `0x1F800314` base) is the number of vsyncs one game tick spans. `FUN_80016B6C` resolves it once per frame at `0x80017044..0x800171D8`: it samples the frame time with `VSync(1)` through `FUN_800173BC`, picks `1..4`, raises the result to the per-mode floor `DAT_8007B9D8` (`2` in field scenes, installed by the scene loader `FUN_801D6704`; `3` on the kingdom overworlds), then `VSync(n)`-waits on the previous frame's value. An ordinary field frame therefore runs the driver **30 times a second**.

The whole field frame lives inside that pass. `FUN_80016444` runs the actor-pool sweeps `FUN_8002519C`, which `jalr` each actor's `+0x0C` handler. The player's handler is `FUN_801D1344`, which calls the controller with `jal 0x801D01B0` at `0x801D16F4`. The only gates ahead of that call are the engaged flag, the system lock, the warp timer and the post-warp hold - not a cadence gate (see [the timed warp](timed-warp.md)).

<a id="the-player-ticks-legs"></a>

## Order of the player tick

`FUN_801D1344` is short enough to read whole, and its order is what the port's field frame follows. With every callee answered by a logging hook, one call makes these legs in this order:

| Leg | Call | When |
|---|---|---|
| Halt | `FUN_800196A4` | `_DAT_8007BAF4 != 0` (the overworld map display's fade-up): the player's lock `+0x10 \| 0x80000` is raised, this one leg runs and the tick returns |
| Horizon arm | `FUN_801D8258(0, a, b, c)` | either of the scene words `_DAT_8007BCD0` / `_DAT_8007BCD4` is non-zero |
| Party sync, party HUD | `FUN_801CF754`, `FUN_801D0D38` | always |
| Walk regen, pad controller | `FUN_801D0B90`, then `FUN_801D01B0` | the walk gate: the player's lock clear, the system lock `0x1F800394 & 0x400` clear, the warp timer not positive and the pad hold zero |
| Settle | `FUN_801D1BA0` | always |
| Clip change | `FUN_80024E08(player, want + base)` | the wanted clip `_DAT_8007B8F8` differs from the latch `_DAT_8007B8A2` |
| Zone re-query | `FUN_801DE234`, `FUN_801DE3E0` at `(coord + 0x40) >> 7` | the follow arm, with scratchpad bit 22 raised |
| Camera | `FUN_801DB510`, `FUN_801DAA50` | the follow arm: the player free (both locks clear), or scratchpad bit 16 raised |
| Camera, held | `FUN_801D9D30` | otherwise |
| Frame end | `FUN_800172C0` | always |

Whichever camera leg runs, the frame takes one shake step (`FUN_801D9D30`, or its copy at the ease's tail): the last jitter pair comes back out of eye X / Y and, with the amplitude `_DAT_8007B630` up, two `rand()` draws put the next one in. It runs under a scripted shot too, so a shot snapped while the screen shook loses the pair live at the snap on its next frame and stands that far off the script's eye until the next shot (`conc3_ceremony_noa_box`: `(2, -4)`).

The step is the game frame's, not the vsync's: a pass under a glide draws four values (the player's pair, then the mover's tail, which the actor walk reaches after the player) and two once the glide lands, as `jouind` `P2[4]`'s retail film reads `rand()`, and a vsync inside the frame draws none. The port's follow ease takes the step on a pass it runs, `Camera::held_shake` takes it under a scripted shot, and the mover stores only on the vsync that opens a frame.

The player is the first live node in the actor list, so its shake step runs before every script record and every other random draw of the frame. When a record's `4C 84` raises the amplitude, the player's step has already run on that frame and draws nothing (`jouind` `P2[4]`: raised on vsync `806`, `rand()` first moves on `808`). On later frames the pair comes before the frame's other draws (`deroa` `P2[9]`: the pair, then eighty-nine more).

A record that snaps a shot after the step overwrites eye X / Y, so the snap's eye stands and only the drawn pair is kept, to come back out on the next frame; a glide armed after it starts from the eye the step left (`FUN_801DD310` copies the live globals), which on `jouind`'s five-frame glide at vsync `1110` is `(-9, -2)` off an arm taken before the step.
The port's camera runs after the world tick, so the world stores the amplitude and draws the pair at the start of the frame (`FieldLocomotion::player_shake_draws`) and passes it to the camera. The camera keeps an axis that a script has just set, and includes the step it is about to take when it starts a glide. The mover's pair is drawn at the mover's own seat the same way (`FieldLocomotion::mover_shake_draws`): it is a node of record list `0`, so its two values come after the ambient emitter's draws and the record slices and ahead of the ambient parts' random-operand ops (`0x801D371C`). `deroa` `P2[9]`'s shake has a part's op behind the mover on every second frame (an exec trace on `rand`), and drawn after the world tick the mover took that value.

Ahead of the HUD call (`0x801D1660`) the tick drains the pad hold `_DAT_8007B6B4` by the whole frame step, clamped at zero (`0x801D1618..0x801D1630`), so the readout and the gate below both read it drained. After the call it counts the control byte `+0x62` of the scene block down the same way. With both locks clear it also drops bit `8` of the player's own `+0x62`, without testing the warp pair.

The walk-regen tick sits **inside** the gate and **ahead of** the controller, so a bump pays for the steps earlier frames banked and waits out every frame the player is held: a step that fills the accumulator and starts a fight is paid after the fight, and the Incense window still reads non-zero to the encounter roll on the frame its last step is walked. `World::step_field_locomotion` and the overworld's step take the gate as `field_warp_tile::player_tick_walks` and run the regen from that seat; the [retail kernel differential](../../tooling/retail-kernel-differential.md) holds the gate, the drain and the leg order to the routine.

## Cadence invariance

Because a pass covers a variable number of vsyncs, everything measured inside it is denominated **in vsyncs and scaled by `DAT_1F800393`**, never in passes:

| Site | What it scales | Address |
|---|---|---|
| `FUN_801D01B0` | the frame's travel budget | `0x801D0564..0x801D05C4` |
| `FUN_801D01B0` | the walk-regen accumulator `_DAT_801F2274` | `0x801D0910..0x801D0928` |
| `FUN_8003774C` | every NPC glide leg | `0x80037868` then each `mult` |
| `FUN_801D1344` | the post-warp pad hold `_DAT_8007B6B4` | `0x801D1618..0x801D1630` |
| `FUN_801D1344` | the field-control byte `+0x62` | `0x801D1670..0x801D1690` |
| `FUN_801D1BA0` | the vertical settle's glide rate | `0x801D1C30..0x801D1C68` |

The travel budget is the clearest case (`mult s4,v0`, `sra s4,t1,0xc`, `lbu v1,0x7f(a1)`, `mult s4,v1`):

```text
speed = ((base_step * player[+0x72]) >> 12) * DAT_1f800393
```

At the field floor the controller runs 30 times a second and spends `2 * base_step` each time; at cadence 1 it runs 60 times and spends `base_step`. Both cover the same ground per second. A cadence change moves the *sample rate* - how many intermediate poses exist - and never a duration or a speed.

<a id="the-engines-rule-one-tick-is-one-vsync"></a>

## Ticks in the engine

`World::tick` is denominated in **retail display frames**: one call advances the simulation by exactly one vsync. Both hosts drain wall time through one fixed-timestep kernel (`engine-field::frame_step::SimStepper`, `TICK_SECS = 1/60`, backlog capped at four ticks; the browser page reaches it through `play_drain_sim_steps`). See [`engine.md`](../engine/runtime.md#the-frame-model). `World::clock.display_frame_step` is `1` on every tick and `World::clock.display_frames == World::frame`; it survives as a unit marker on consumers whose durations are authored in display frames, not as a throttle.

The port takes the fine-grained half of retail's identity - the controller once per vsync with the scalar at `1` (`World::move_vm.ramp_ratio`) - instead of once per game tick with the scalar at `2`. Same wall speed, twice the poses. `World::clock.frame_step` still carries the retail cadence for the consumers that genuinely sample at game-tick rate (the actor pool, the CLUT / ambient game-tick banks).

Do not oversample: a sim rate above 60 with the retail frame derived from an accumulator withholds frames from the gated consumers while the ungated ones keep 60, and a wall-time test that divides by the same constant cannot see it. If oversampling ever returns, every consumer has to be re-derived, not just the constant.

<a id="when-the-game-sees-a-press"></a>

## Input latency

Retail reads the pad once a game frame, at the frame's end. The frame pacer `FUN_80016B6C` calls the pad builder `FUN_8001822C` after the frame body (`jal 0x8001822C` at `0x80017034`), ahead of the frame-time sample `FUN_800173BC` and the `VSync(step)` wait; the builder copies the libpad buffer `0x800840F8`, which the controller interrupt refreshes at every vblank, into the held word `_DAT_8007B850`, and the next frame's controller reads it. So a frame opened at vblank `B` samples the buffer as of the vblank its body ends after (`B + cost / 263`, the frame time in hblanks), and the frame opened at `B + step` is the first to act on it. A press shorter than a frame can land between two samples and never reach the game.

PCSX-Redux films measure it to the vsync. On `kor_field_route_walk` (step `2`, frames about `350` hblanks) a press forced at vsync `20` is in the held word by vsync `21`, the walk moves at `22`, a one-vsync tap at `61` is never seen, and one at `140` is. On `map02_field_door_hop` (step `3`, about `660` hblanks) a press at `10` reaches the held word at `13` and the walk at `14`. A Triangle tap at vsync `30` raises the player's engaged bit (the menu accept at `0x801D0250`) at `32`.

On the port's tick numbering (tick `t` is the state retail's RAM holds at vblank `t`) the frame that opens on tick `T` reads the host pad of tick `T_prev - 1 + k`, where `T_prev` opened the frame before and `k` is its body's whole vsyncs: two ticks late at the field's and the overworld's steps, held for the frame. `World::retail_frame_pad` runs that pipeline on the field, the overworld and in a fight ([battle-command-flow.md](../battle-command-flow.md#the-flow-reads-the-pad-once-a-battle-frame)) when `WorldToggles::immediate_pad` is off (`pin_retail` / `--retail`), and the pause menu's accept reads the same word (`World::preview_frame_pad`).

The body's end is the frame's own, counted from the vblank: the work starts on the `VSync(step)` return, a vblank handler into the vsync (`field_frame_units::VSYNC_RETURN_OFFSET_X100`), and later still when the opening vblank's score keyed notes (`World::delay_frame_for_opening_score`), so `k` is `(cost + return offset + opening hold) / 263`. The builder copies the pad `1130` cycles ahead of the frame time's read (`0x8001829C` against `0x800174CC`), so a vblank between the two is in the time and not in the pad, and `k` is one less (`PAD_COPY_LEAD_X100`): `kor5` `P2[5]`'s last box measures a frame of `527` hblanks whose Cross waits for the next one. The open reads the price of the frame before as a stand-in and `World::seat_field_pad_sample` re-seats the sample once the frame is priced.

`town0b` `P2[19]`'s picker (state `0x12`, the cursor handler `0x801D941C` and its commit `0x801D951C..0x801D95A8`, both on the edge word `_DAT_8007B874`) shows it: the Cross goes down on vsync `890`, the frame before opened on a five-note vblank and its `250` hblanks of work end past the next vblank (its ring sample reads `264`, that vblank's handler inside it, against `250` around it), so the builder latches the press a frame sooner than its neighbours would and the pager is at `1` by `892`.

The default hands the game the pad on the vsync it is pressed: two vsyncs more responsive, and no tap dropped, with nothing in the game keyed to the delay. The walk films stand on the retail pipeline, and `LEGAIA_RC_PORT_PAD=1` films the default instead.

The walk itself commits once a frame in retail too: the controller runs from the actor pass and walks the frame's whole step on the frame that opens, `16` units every two vsyncs in a town. The port's default pays the step out a vsync at a time (`8` a vsync), which draws a pose every vsync; `WorldToggles::smooth_walk` off (`pin_retail`) commits it on the frame, and the films above then hold retail's position on every vsync.

## Walk speed in units per second

With `player[+0x72] = 0x1000` (1.0, seeded by `FUN_8003AEB0`) cancelling the `>> 12`:

| base step | selector | units/vsync | units/second | tiles/second |
|---|---|---|---|---|
| `5` | forced slow | 5 | 300 | 2.34 |
| `8` | plain walk | 8 | **480** | 3.75 |
| `0xC` | run | 12 | **720** | 5.63 |
| `0x18` | debug turbo | 24 | 1440 | 11.25 |

One collision tile is `0x80` = 128 units. The diagonal normalise trims x0.75 on the quantised path. Retail computes its speed per game pass and walks it in 2-unit sub-steps, so it never walks an odd pass speed at step `2` (run diagonal `18`). A vsync's half of that can be odd (`9`), and the port carries the odd unit to the next vsync rather than rounding each vsync up to `10` (`FieldLocomotion::step_carry`). Pinned by `engine-core/tests/sim_cadence_wall_speed.rs`: displacement per second of held pad on the walk and run arms, the gated and ungated halves of the frame advancing the same number of retail frames, and the speed holding still while `World::clock.frame_step` sweeps `1..=4`.
