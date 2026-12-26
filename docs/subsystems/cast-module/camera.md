# Cast modules: camera

<a id="cast-modules-the-module-owns-the-camera"></a>

Part of [cast modules](../cast-module.md): the two camera kernels, the summon-band camera and the capture band's spawns.

Each module moves the camera itself. Neither band's tick state calls a framing case of the action SM. A module runs as a chain of numbered **arms**, each a gate on a countdown word plus the writes it makes, and a **pass** is one call of the module, covering a frame step of one to four vsyncs. It has two ways to move the camera, the shot and the drift.

## Shots and drifts

**Shot.** A shot is three stack trios and a duration in display frames, handed to the tween builder `FUN_801D829C`: `sp+0x20` pitch / yaw / roll, `sp+0x28` TR with TR z raw, `sp+0x30` the negated focus. The halfwords come from immediates, the negated creature seat `actor_table[7]`, a yaw `K - facing`, or a heading between caster and victim through `FUN_80019B28`.

The builder runs once, on the arm's leaving pass. Each component's per-vsync increment is `ceil(|gap| / frames)` (`0x801D845C..0x801D8464`). The walker adds it times the pass's frame step and lands each component on its own, so a gap that does not divide by `frames` runs on the rounded-up increment and lands early. For example, PROT 0905's arm-1 shot (yaw `1000` units over `0x60` frames) moves the yaw `11` a vsync, which a PCSX-Redux cast's `cam.csv` ([cast-sequence oracle](../../tooling/cast-sequence-oracle.md)) and `vera_summon_mid_cast`'s step table both read.

**Drift.** A drift is a value added straight into the pitch / yaw / TR globals on every pass an arm runs (pitch `0x8007B790`, TR x / y / z `0x800840B8` / `0x800840BC` / `0x800840C0`), behind the module countdown.

### A drift during a shot

A drift has no lasting effect on a component that a running shot moves, because the shot ends on its own endpoint. The walker `FUN_8002149C` adds `increment * step` and stores the endpoint back once the component reaches it (`0x800215C8` / `0x8002165C`), and its task lives until every component has landed. A component the shot leaves alone has increment `0`, which the walker skips, and keeps the drift. So does every component once the shot has landed (`BattleCamera::drift_module`).

**Angle lanes** land by arc length. The arming routine `FUN_80021248` stores each one's shortest arc to the endpoint (`0x80021330..0x80021364`). The walker takes the increment off that arc every pass and stores the endpoint on the pass the arc goes negative (`0x80021510..0x80021534`). The live angle is never compared, so a turn across the `0x1000` wrap ends after its own arc. For example, PROT 0962's arm-2 shot turns the yaw from `2484` onto `0x011` under arm 3's TR z drift and holds there.

**Translation and focus lanes** add the signed increment and land once at or past the endpoint, whichever side of it the value reads. A drift that starts as a shot lands (PROT 0913's arm 11 over arm 9's `0x80`-frame shot) comes back to the endpoint once and then runs free. A step toward the endpoint would chase the drift for the rest of the arm, with the task alive and the angle lanes held.

<a id="one-frame-cuts"></a>

### One-frame cuts

A one-frame cut lives two passes when the frame step is `1`. Over one frame the builder's increment is the whole gap, so on a step-`1` pass the walker takes the arc to `0`, which `bgez` at `0x8002151C` does not count as landed. The task lives one more pass, adds the increment again and stores every lane back onto the endpoint: the angles because their arcs go negative, and the translation and focus lanes because they are at or past it. Whatever the next arm drifts onto a lane the cut moved is lost on that pass. On a step of `2` or more the first pass overshoots the arc and the task ends there.

PROT 0918's arm 0 cuts TR z onto `3276`, and arm 1 adds `2 * scalar * step` from the next pass. A `0x90` recording holds `3276` on two vsyncs and climbs from the third, and the port reads it row for row. With this rule the rows whose camera differs from the recording's are fewer on eleven of the 29 Seru films and more on none (`0x90` `27` against `383`, Spoon's `0x91` `15` against `432`, Terra's `0x9F` `658` against `1299`).

### Direct stores

A module that stores the camera globals itself arms no task, so a drift after the store stays. PROT 0917's arms 3..6 and `0xC` and PROT 0928's arms 3 and 4 write them with `sw` / `sh` and call no builder (arm 5's stores at `0x801F6FB4..0x801F6FD4`). The port passes those stores in as shots of `0` frames, which land at once and arm nothing. Kept alive like a cut, Barra's arm-4 store would absorb the arm-5 pull, and its film would read `.938` for `.949`. Grade `disassembly` + `capture`.

### Port

`cast_module_camera` has one director per module (`ModuleCountdown`, `ModuleFollow`; the shot itself, `ModuleShot`, is `battle_cam_script`'s). A **director** runs on the phase the body is about to run and withholds the body's pass while an arm's gate holds. The battle camera steps the shot (`BattleCamera::arm_module_shot` / `arm_module_follow`) on both hosts. A module with no director arms no shot and keeps the held pose.

## Summon-band camera

<a id="summon-band-camera"></a>
<a id="the-module-owns-the-camera-and-the-bands-length"></a>

From the actor freeze `0x34` on, states `0x35` and `0x36` only re-enter the module through `FUN_801F1ED4`. The countdown is one word in the module's own image (`0x801F7960` in PROT 0903), armed as a multiple of `*(0x1F80037D)` and drained by `*(0x1F80037D) * *(0x1F800393)` per battle frame.

### Case-6 framing during a walk

A walk arm hands the camera back to the action SM's framing. PROT 0903's arm 11 calls `FUN_801D5854(7, 6)` (case 6 on the creature) every pass, with `6 * scalar * delta` added to the yaw base per pass. The yaw base `ctx[+0x6DA]` is the action SM's own counter, not a module copy. The prologue keeps drifting it, and once the module returns, the Done band's case 6 frames the caster from whatever the walk and the drift left. The port loads the director's `yaw_base` from the battle camera's counter before each pass and stores it back after, as it does for PROT 0966's `0x780`.

The same arm turns the creature onto its victim at the head of every pass, ahead of the camera call and the range poll that ends the arm: `FUN_80019B28(victim, creature) + 0x800` on the two live pairs `+0x34` / `+0x38` (`0x801F73A4..0x801F73C4`, the poll `jal 0x8004E2F0` at `0x801F740C`). The pass that finds the creature in range has therefore turned it once more from where the walk left it. The `0x81` recording's facing climbs `12` to `16` over the walk and reads `19` from the next pass. Port: `World::summon_walk_to_victim`. Grade `disassembly` + `capture`.

### Case-8 framing on a done arm

A done arm can hand the camera back the same way. Aluru (`0x801F8894`), Theeder (`0x801F80E4`) and Viguro (`0x801F78D4`) end on an arm that calls `FUN_801D5854(ctx[+0x13], 8)` and returns done on that pass, so `0x36` leaves for `0x37` there. The walker steps the case-8 tween in that frame, and `0x37`'s case 6 builds from that pose on the next pass.

An Aluru RAM image at the done arm holds the dead victim's colour word `0x20080200` and `+0x21C = 0xC8` (the arm hides it only after the call, `0x801F88BC`). Case 8 therefore takes the death framing, pitch `0x140` and TR y `0x300`, and the walker's first pass reads pitch `108`.

The port steps a case-8 frame the module armed on the band's last pass before it lets the shot go, and holds the next framing for that pass (`BattleCamera::release_module_shot`). The same holds for a module with no done-arm call: `0x36`'s exit pass frames nothing (`0x801E4CA8..0x801E4D4C`), so the walker steps the module's last shot there and `0x37`'s case 6 starts a pass later. `0x37` stores the exit depth `0x800` behind its case-6 call (`0x801E4D68`, `0x801E4E70`) and `0x38` calls no framing case, so the camera first reads `0x800` at `0x50`'s call.

### Directors

Each is read off its own tick's disassembly:

| PROT | Kind | Covers |
|---|---|---|
| 0903 Gimard | full | the whole choreography ([phase table](anatomy.md#worked-example-prot-0903-gimard)), its spawn calls and its two caption arms; the caption shows through `battle_hud::battle_move_name` until the band's `0x37` exit |
| 0904 Theeder | camera-beside, gating | the countdown gates of arms 2..6 and 14 and the camera arms beside the ported tick body, which paces arms 7..13 ([module notes](notes-seru.md#prot-0904-theeder)) |
| 0906 Gizam | camera-beside, gating | every countdown gate, the phase-5 stager record clock and the camera arms 0, 1 and 7..13 ([module notes](notes-seru.md#prot-0906-gizam)) |
| 0905 Vera | full | the whole choreography, plus a third kernel: arms 8..10 write the camera globals directly every pass (pitch `0x8007B790`, TR y / z), a drift on top of arm 8's cut. Its gate is the `bgez` form (hold while the word is non-negative). Arm 5 advances the phase by 3, so arms 6 and 7 are unreachable |
| 0907 Nighto | full, beside the ported body | the summoning on the victim's grid cell (the same arithmetic as Zenoir's), the TR z drift of arms 5..7, the creature framings of arms 8..12, the spell and attack captions of arms 7 and 8, and every countdown gate; arm 10's clip gate. [Notes](notes-seru-late.md#prot-0907-nighto) |
| 0908 Zenoir | full, beside the ported body | the framed point is the victim's `0x200` grid cell half a unit back toward the caster; arm 3 waits on the **band's** timer `ctx[+0x6D8]` (the sustain `0x35`'s own `0x78` frames) before arm 4 seats the creature and reuses that word as the module's countdown. Arms 6..12 gate on the creature's clip, its reach and its height, and arms 11 and 12 write the camera globals. [Notes](notes-seru-late.md#prot-0908-zenoir) |
| 0909 Viguro | full, beside the ported body | the countdown gates, arm 4's arrival gate, the creature and enemy-row framings (arm 13's on the live yaw) and the yaw drift of arms 11..14; its two waiting phases are released by its own parts. [Notes](notes-seru-late.md#prot-0909-viguro) |
| 0910 Swordie, 0911 Orb, 0912 Freed, 0913 Nova | body-paced | every camera arm, drift and caption, on the arm clock of [body-paced directors](notes-directors.md#body-paced-directors); the ported holds pace the band ([arm holds](notes-seru-late.md#prot-0911-0913-arm-holds)) |
| 0914..0917, 0920, 0921, 0923, 0928..0934 | whole chain | every gate, phase store, shot, drift, caption, the creature seat and its clips; steps the module phase to `0xFF`, paces the band and lands the outcome on its hit arm ([summon-creature directors](notes-summon-creatures.md), [Aluru](notes-summon-holds.md#prot-0916-aluru), [Slippery](notes-summon-holds.md#prot-0920-slippery)) |

Per-module details:

- **0903 walk-in.** The walk is the creature clip's root motion: arm 11 turns the
  creature onto the victim, whose seat is its target `+0x1DD`, and the anim
  tick's positive-speed term steps it while the range poll fails. The
  capture's creature runs at `+0x21D = 4`, half rate, on its record's walk
  clip, whose root speed is `56`: about 28 units a vsync. The port sets the facing and target and lets that term move the
  body; a 32-unit step remains for a creature whose clip carries no speed.
- **0923** counts its drift on the frame delta alone (`8 * delta` off the
  word, `4 * delta` off TR z). **0917**'s arm 1 gates on the camera itself,
  climbing TR y until it reaches `0x800`. **0931** and **0930** dispatch
  through a jump table at the image head (`sltiu 0x20`).
- **Terra and Meta** drain their countdown by the frame delta alone; **Iota**
  by `scalar * delta` while pulling TR z in by the same amount; **Aluru** moves
  the band timer `ctx[+0x6D8]` itself (`scalar * 20`, drained under `bgez`).
- **Meta**'s arm 1 is a swing written into the globals (pitch `-4 * delta`,
  TR y `+12 * delta`, TR z `-12 * delta`) that passes once its `0xC0` word
  falls below `0x41`. Its arm 4 writes five halfwords of the camera block at
  `0x80083FF8`, and Mule's arms 1 and 2 drift `0x80089120`; a module nudge
  carries neither.
- Aluru's arm 1 and Ozma's arm 2 skip the band-timer wait when the timer is
  already spent (a phase step of `2`), which the directors store as a jump.

Two gates the engine reads as already open: the creature stream load
(`FUN_8003EAE4` / the `0x8007BDB0` token) and the CD poll `FUN_8003F2B8(1)`.
The engine has the record resident, so a module that spends its opening frames
on the load (Nova sits in arm 2 on that poll through most of the sustain)
frames differently until a director models the read.

## Capture-band spawns

<a id="capture-band-spawns"></a>

A capture module's effect records appear from state `0x70` on. The capture band's pager (`0x6E`) only streams the module image in, and nothing of the module is on screen through `0x6E` / `0x6F` (`che_delilas_megaton_press_mid_cast` holds `0x6F` with no part alive).

A module whose arms are not ported seats its whole record set at the caster on the band's first `0x70` tick, where its first arm runs (`CastFxState::capture_fx_pending`). Seated at the pager, the records would draw through the fade and run out before the arms that seat them. The bodies below instead seat their spawn calls on the passes their arms make them inside `0x70` (`cast_module_camera::capture_arm_spawns`, keyed on the module and the body the trampoline picks, `capture_spawns_per_arm`), which also keeps the records of a cell's other bodies off the screen:

| Module, body | Arms that seat | Stager (op `0x20`) |
|---|---|---|
| 0966 Evil Seru Magic, `0x801F6A74` | 46 calls at literal points over arms 2, 4, 10, 23, 26 | not ported: the records only it seats go in as the body first ticks |
| 0938 Mystic Circle (`0xB7`), `0x801F69EC` | arm 0 the circle `0x801F7D5C` and the ray caller `0x801F7DC4`; arm 1 `0x801F7FE8` on the countdown's expiry; arms 2 and 3 on the caster, each pass flushing the part pool first (`jal 0x80050E74`) | `FUN_801F7AB8`: arm 2 seats a ray `0x801F7DF4` on the caller, which `0x801F7DC4` calls every eleven frames |
| 0962 Ultra Charge (`0xA5`), `0x801F69D8` | arm 0 the ring caller `0x801F86B8` on the caster and three camera-locked discs; arm 1 one ray `0x801F876C` on **every** pass, rolled `rand() % 0x1000` about Z (`capture_arm_spawns_every`) | `FUN_801F813C`: arm 2 seats three rings on the caller, which `0x801F86B8` calls every fifteen frames |
| 0940 Mystic Shield (`0xAC`), `0x801F7240` | arm 1 `0x801F82D4` and arm 3 four records on the caster as each passes; arm 2 every eighth pass `0x801F8370` and every fourth an `efect.dat` effect `3`, arms 4 and 5 every eighth pass `0x801F84EC`, off the body's pass counter `0x801F8650` (`capture_arm_counted`, keyed on the action: Glare runs arms of the same numbers and makes none of them); arm 4 the [sphere](#the-mystic-shield-effect); arm 7 flushes the pool | `FUN_801F82CC` is a bare `jr ra` |
| 0940 Glare (`0x3C`), `0x801F69F8` | arm 0 the sphere `0x801F858C` on the shot it built (the negated caster focus and the shot angles, scale `0x1000`, `0x801F6C58..0x801F6C6C`); arm 1's pass flushes the pool (`0x801F6DE4`), which ends the sphere and the two held fades arm 0 parked in the pool's tail words `0x801C92E8` / `0x801C92EC` (`capture_arm_spawns_for`, `capture_arm_flushes_pool_for` key both on the action) | shares Mystic Shield's |
| 0944 Guilty Cross (`0x37`), `0x801F6A04` | arm 1 two camera-locked records on the zeroed stack trios; arm 2, after flushing the pool, three on the victim, the third `0x801F81E8` then stored `+0x16 = -0x1200`, `+0x42 = 1` (`capture_spawn_pokes`); arm 3 three on the victim as the hit lands; arm 4 flushes the pool | `FUN_801F7F2C`: arm 0 `0x801F7FE8`, arm 1 `0x801F8244` and `0x801F8290`, arm 2 `0x801F8290`, each at the caller's scale; the arm-3 record `0x801F8210` calls arms 1 and 2 |
| 0946 Call Wave (`0x55`) / Big Wave (`0x56`), `0x801F69FC` | Call Wave's arm 0 the ray caller `0x801F78CC` on the caster's `+0x3C`; Big Wave's arm 4 the wave caller `0x801F7C44`, arm 5 nine records, arm 6 four, after halting every handle it keeps (`capture_arm_spawns_for` keys arm 0 on the action) | `FUN_801F76C4`: arm 0 three rings and eight rays `0x801F7970` with per-ray `rand()` waits, leans, lengths and rolls; arm 1 one wave `0x801F7BF8` into a sixteen-slot handle table while the phase is below `7`, whose ended waves the module's epilogue frees every pass (`0x801F7654..0x801F7690`) |
| 0959 Megaton Press (`0x7A`), `0x801F69F0` | arm 0 `0x801F884C` on the caster; arm 8 ten records on the caster; arm `0xB` five on the caster mid-jump, after a pool flush; arm `0xD` five on the victim's body point turned to the caster; arm `0xE` eleven on the victim's body point at floor height (scales `0xC00` / `0x800` / `0x1000`), after a flush; arms 4 and `0xF` flush | `FUN_801F8250`: arms 1 and 4 two rings of twelve rocks around the origin, rolled off `rand()`; arm 3 four rolled records and a held white parked at `ctx[+0x102C]`; arm 2 a flush, the kill of that white and a `0x40`-frame fade-out ([below](camera-capture-band-arms.md#prot-0959-megaton-press)) |
| 0960 Plasma Strike (`0x7B`), `0x801F74E4` | arm 0 `0x801F8768` on the caster; arm `0xD` four records on the victim's floor point turned to the caster; arm 4 flushes | `FUN_801F86B0`: arm 0 `0x801F8784` and `0x801F87E0`, arm 1 `0x801F8B40`, arm 2 `0x801F8C74`, each on the caller |
| 0961 Final Crisis / Dead End Crisis (`0xB4` / `0xA1`), `0x801F69D8` | arm 0 `0x801F7AB4` on the caster; arm 2 three records and arm 3, after flushing the pool, eleven, all on the caster's trio lowered `0x200` on height and depth in the evolved Cort's formation (`CasterShifted`, `capture_arm_spawns_in`); arms 1, 3 and 5 flush the pool on their pass | `FUN_801F78A4`: arm 0 `0x801F7AD0` and `0x801F7B1C`, arm 1 `0x801F7DB0`, arm 2 two records then four shards `0x801F7E80` with five `rand()` pokes each, arm 3 `0x801F8234` and `0x801F8278` |

The ported stagers run off the parts' own calls
(`chaos_breath_cell_stager_spawns`, `guilty_cross_cell_stager_spawns`,
`call_wave_stager_spawns`, `blade_breath_cell_stager_spawns`,
`dead_end_crisis_stager_spawns`, via
`World::run_part_stager_calls`) and
only for the bodies above; the cells' other bodies (Chaos Breath, Glare, Curse All and
the rest of their cells) keep the whole-set placement. Big Wave's arm 6 also
ORs `0x20` into `+0x52` of the first two records it seats
(`0x801F7204..0x801F723C`), which lifts the model draw's origin near reject
(`0x8001B1A8..0x8001B1DC`); a recording holds those two at view depths from `328`, so
the reject never fires on them and the engine does not model it. The sheet whose table holds fewer packets than its mesh is drawn with a [raised `+0x42`](../renderer/mesh-leaf.md#what-a-raised-0x42-draws).

The Call Wave rays grow their length channel `+0xC8` off the rate op `0x1C`
stores at `+0xCA` ([move-vm.md](../move-vm.md#opcode-reference)).

## Drift over a whole pass

Retail calls a module once a battle frame, at the rate of `VSync(step)`, and the call drifts the globals by `k * delta`, with `delta` the frame step. The port enters the module on every display tick, so a pass is `delta` one-vsync ticks and can end on any of them. The rules below make a pass's ticks add up to retail's one call. They are carried by `World::module_pass`.

### Once-a-pass work

A spawn that an arm makes once a pass is seated on the tick that opens a battle frame (`BattleFrameClock`). Ultra Charge's arm 1, for example, seats one ray per pass. Seated on every tick, `cort_evolved_ultra_charge_mid_cast` would hold 127 live rays where the state holds 33. The state's consecutive rays are four vsyncs apart (their waits differ by `32`, eight a vsync), because that pass runs past its step. The engine's two-vsync default does not reproduce the overrun, so it holds about twice retail's count.

A phase change also waits for the next pass. An arm that finishes stores the next phase and returns, so the next arm runs a battle frame later. A run of arms that each finish on their first pass (Big Wave's arm 0 cut, `0x801F6B08..0x801F6C34`, then arm 4's pan, `0x801F6E90..0x801F6F2C`) would otherwise walk one arm a vsync. The band holds after a phase change until the tick that opens the next battle frame. The arms keep their one-vsync drains, so an arm's own span is unchanged.

<a id="the-rest-of-a-handing-over-pass"></a>

### Drift on the leaving pass

The pass that leaves an arm still drifts the globals by `k * delta` before it stores the phase. Gola Gola's arm `0xB`, for example, adds `yaw += 4 p` and only then tests the park. The port's pass stops on the leaving tick, so `World::module_pass` re-applies that tick's drift (`CastFxState::module_tick_drift`) for the ticks of the pass it does not run. Without it Gola's arm 12 would open `96` yaw units short and stay `128` short to the band's end.

The pass whose last gate returns `0` drifts the same way, because the drift is ahead of the gate. Glare's arm 3 (PROT 0940, `0x801F71B4`) pulls TR z `-8` a vsync, and the recordings read `2032` on the pass that leaves `0x70` where one finishing tick would stop at `2048`. Iota's last arm reads `1620` on the pass that leaves `0x36` against `1612`. The finishing tick's drift and nudge are therefore re-applied too, in the capture band's `0x70` and the summon band's `0x36`. They are not re-applied where the summon stager leaves the sustain `0x35`, because the module runs on in `0x36`: there a pass of drift would land on `s9C`'s arm 4, and the film would fall from `.994` to `.862`. Grade `disassembly` + `capture`.

Two cases are left out of the repeat:

- A body-paced director's first tick in an arm carries the new arm's drift (`drift_after_shot`).
- A pass that drifts and then builds its shot from the drifted globals leaves the camera at the shot's pose. PROT 0933's arm 8 drifts ahead of its gate (`0x801F73C4..0x801F7424`), and its leaving pass then builds its shot (`0x801F7504`). Re-applied after the shot, the rest of the pass would put Terra's arm 9 `12` yaw units off the cut it opens on, and arms `0xA` / `0xB` `36` TR units off. The summon band drops the rest when the leaving tick armed a shot ahead of its drift.

Grade `disassembly` + `capture`.

### Shots built over the drift

A shot that reads a global back after the drift has to be armed over the whole pass's drift. The band drifts the rest of the pass and arms the shot again over it. A director raises `ArmDirection::drift_first` to ask for the same on a one-frame shot.

The same holds for any leaving pass that arms a shot of more than one frame, because the shot starts from the globals the drift left. Freed's arm 15 takes TR z down by the whole pass's `P / 2` (`0x801F7DC4`), ahead of its gate (`0x801F7DD4`) and its `0x40`-frame shot (`0x801F7E00`), and the `0x8A` film holds retail's TR z through arm 16. A one-frame shot lands on its own endpoint, so the drift ahead of it is not seen.

Gola Gola's hit arm `0xD` drifts yaw, pitch and TR z by the whole pass (`0x801F74F0..0x801F74FC`) and then reads the yaw global back for its `0x40`-frame framing of the target (`0x801F7630`). The shot's yaw therefore has no gap: its increment is `0`, and the walker leaves the lane to arm `0xE`'s drift. With the rest of the pass dropped, a pass that leaves on its first tick would open the lane `64` units short, walk them as a tween and store its endpoint over arm `0xE`'s drift. The `0x8C` film's yaw would fall back `252` units forty vsyncs into the arm. The film's arm `0xE` reads `.996` against `.956`, and its camera holds retail's yaw to the unit.

Spoon's arm 6 (PROT 0919, TR z `+= p >> 3`, then `jal 0x801D829C` at `0x801F7874`) and Nighto's arm 5 (PROT 0907, the `0x10`-frame shot at `0x801F764C`) build their shot over the whole pass's drift the same way. Armed off one vsync, their TR z lanes would open `3` and `8` units short until they landed. Grade `disassembly` + `capture`.

### Order in the capture band

In the capture band the drift goes ahead of the pass's stores and shot, the order [every capture body runs](camera-capture-band.md#capture-drift-ahead-of-the-gate). Each arm drifts the globals, tests its countdown, and only then makes its pass stores and its builder call `FUN_801D829C` (PROT 0959 arm `0x0A`: the drift at `0x801F756C..0x801F7590`, the `jal` at `0x801F7664`). A cut made over the whole pass's drift lands on its own endpoint. `World::module_pass` therefore re-makes the tick's pose stores and re-arms its shot (`CastFxState::module_tick_after_drift`) after the rest of the drift.

Drifted after the cut instead:

- Plasma Strike's arms 7, 9 and `0x0B` would each open a step-`2` or `3` drift past retail's (`yaw 496`, TR z `1075` against `512` / `819` on arm 8 of the `--retail-steps` film), and the offset would last through arm `0x0E`. `nivora_duel_pre_plasma_strike` (`--retail-steps`) reads arms `8..0x0D` `0.97..1.00` against `0.59..0.81` and arm `0x0E` `.90` against `.47`.
- PROT 0959's arm `0x0A` cut would carry three ticks of its own drift into arm `0x0B` (pitch `-12`, TR y `+96`). With the drift first, `nivora_duel_pre_megaton_press` (`--retail-steps --rand-track`) reads arms `0x0B..0x11` on retail's camera to the unit.

Of the other enemy films only the Thunder Storm, Dark Typhoon, Shadow Break and Earthquake (Saryu, Rock Lizard) casts reach a pass of this shape. `battle_jouind_gilium_lv3_thunder_storm_mid_cast` (`--retail-steps`) reads arms 5 / 6 `.90` / `.87` against `.80` / `.77`, and the rest move by `.003` or less. Grade `disassembly` + `capture`.

### Seat moves on the leaving pass

The seat moves an arm makes ahead of its gate scale with the pass too, and so does its focus z drift. PROT 0958's runs carry the caster `-8 s` a vsync on every pass of arms 9 / 10 (`0x801F76AC`, `0x801F78E0`), and a retail film moves it `-256` a step-`4` pass from `0x180` to `-0x540`, the leaving passes included. Without the rest of each leaving pass the caster would be about `330` units short as arm 11 cuts to the victim.

`World::module_pass` repeats the moves of the arm's last held tick (`CastFxState::module_held_moves`: the caster's and the victim's writes that store no position, and the focus z) for the same ticks. The leaving tick's own writes are not used, since they also carry the arm's one-off stores (a knockdown's `0x300` shove). Grade `disassembly` + `capture`.

## The Mystic Shield effect

<a id="the-mystic-shield-effect"></a>

The shield is a sphere round the first monster, and it outlives the cast that raised it. PROT 0940's arm 4 (`0x801F7640..0x801F7684`) seats two SCUS-resident records on the first monster seat - position its display trio `+0x3C`,
rotation `+0x44`, scale `0x1000` - and keeps the first as the shield word
`_DAT_8007BD84`:

- `0x80078644`, the sphere: a draw-kind-4 default-arm disc (`+0x9E = 0x100`,
  sixteen columns, radius ramping to `224`, heights `-256` / `-192`),
  camera-relative (`+0x52 = 0x380`), additive (`+0x74 = 0xC9000000`),
  textured off page `0x16` / CLUT `0x7940` - the [boss effect
  page](../battle.md#the-boss-effect-page);
- `0x80078720`, a render-mode-4 scroller rolling that page's rect
  `(0x180, 0x100, 0x20, 0xFF)`.

**Upkeep.** The sphere's program loops on a `0xFFF` wait, so only the actor pass `FUN_8004CE2C` (`0x8004D534..0x8004D674`) ends it. On every frame of an `0xB4` fight with the word up it reads the first monster seat's colour word `+0x04`:

- Non-zero: the sphere is drawn (`+0x56 = 4`), takes the seat's render scale and its display trio (`+0x3C..+0x43` over the node's `+0x14..+0x1B`), and the half-HP break test runs. The trio is the one the seat's last draw stored, so a body that moves leaves the sphere a pass behind.
- Zero: the sphere is hidden (`sh zero,0x56(v1)` at `0x8004D670`) and the test is skipped.

The break seats
the burst `0x800786C4` on the sphere, retires it, clears the word and sounds
`FUN_8004FE5C(0x10D, 3)` (`0x8004D648..0x8004D660`) - the cue funnel's high
runtime leg on the first monster seat's bank.

Port: `World::raise_mystic_shield` at the arm-4 seam and `World::tick_mystic_shield`
in the actor pass, over `CastFxState::mystic_shield_fx` - a scene of its own,
since the cast scene is retired when the next action opens.

**Scale.** The scale is the seat's node `+0x72` (`lw 0x22C` / `lhu 0x72` / `sh 0x72` at `0x8004D578..0x8004D590`), not the spawn's `0x1000`. [Evil Seru Magic](notes-enemy-casts-late.md#prot-0966-evil-seru-magic) shows the difference: arm 21 puts Cort at half scale and arm 27 restores him, so a shield still up from an earlier turn draws at half size through arms 22..26. A
`--retail-parts` recording holds the sphere at scale `0x800` from arm 22's first
pass. Grade `disassembly` + `capture`.

**Scroll rate.** The two parts are list nodes of the battle pass, so they take one part tick a battle frame, `step` vsyncs of it, like the cast's own parts. The scroller needs this. `FUN_80021DF4` drains `+0xC6` by the step and rolls the rect `(i16)+0xCE * step` rows on the pass the counter underflows, reloading the period `2`. A step-3 or step-4 pass fires every pass (one row a vsync), where a one-vsync tick would fire every third (a row every three vsyncs) and leave the sphere's colour bands a third as fast, blue where retail's sphere is purple.

The boss-stage effect trees (`CastFxState::stage_fx`) run on the same pass. The records are read
off the disc's executable (`DiscTables::scus`). The Guilty Cross and Mystic
Circle captures hold the sphere from an earlier turn, which their seed raises
([retail-compare](../../tooling/retail-compare/battle-walks.md#the-mystic-shield-a-capture-already-holds)).
