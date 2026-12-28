# Module notes: Theeder, Vera and Gizam (PROT 0904..0906)

Part of [cast modules](../cast-module.md): the rule by which a strike turns the seat it hits, which most Seru casts share, and the notes on PROT 0904 to 0906.

A module runs as a chain of numbered **arms**, each a gate on a countdown word plus the writes it makes. A **pass** is one call of the module, covering a frame step of one to four vsyncs. The port splits a pass into one-vsync **ticks**. A **director** is the port's version of an arm chain, and the **fold** is where the port's battle band applies a cast's damage. Film scores such as `.998` compare the port with a retail recording of the cast; `--retail-steps` runs the port on the recording's frame steps, and `--rand-track` holds it on the recording's `rand()` words.

<a id="a-strike-turns-the-seat-it-hits"></a>

## Struck seats' facing

Most hit loops turn the struck seat toward a point with a facing store, `+0x46 = FUN_80019B28(..)`. The reaction's knockback runs along the facing, so it carries the body straight away from that point. A strike without the store would throw the body along the facing that battle setup gave it.

| Module | Arm | Store | The seat faces | Port |
|---|---|---|---|---|
| 0904 Theeder | 12 | `0x801F7E58..0x801F7E7C` | the creature | `World::face_theeder_victims` |
| 0906 Gizam | 13 | `0x801F7460..0x801F7488` | the creature | `World::face_struck_seats` |
| 0908 Zenoir | 6 | `0x801F7328..0x801F7370` | the creature, which faces the victim back | `World::face_zenoir_pair` |
| 0908 Zenoir | 11 (splash) | `0x801F7FB4..0x801F7FDC` | the creature | `World::face_struck_seats` |
| 0909 Viguro | the sweep | `0x801F7708..0x801F7734` | the row's centroid | `World::face_struck_seats_to` |
| 0910 Swordie | each slash | `0x801F8984..0x801F89A0` | the creature | the Swordie slash hits |
| 0912 Freed | `0x11` | `0x801F810C..0x801F8128` | the stage origin | `World::face_struck_seats_to` |
| 0916 Aluru | `0x12` (damage path) | `0x801F8644..0x801F867C` | the creature | `World::apply_aluru_seat_writes` |
| 0920 Slippery | 9 | `0x801F7938..0x801F7968` | the camera's focus point | `World::slippery_hit_exit` |
| 0921 Iota | `0xA` | `0x801F7CEC..0x801F7D10` | `(0, 0x400)` | `World::apply_iota_writes` |
| 0923 Gilium | `0x15` | `0x801F896C..0x801F8990` | the stage origin | `World::turn_row_away_from` |
| 0929 Mule | `0x12` | `0x801F87D4..0x801F87FC` | the stage origin | the Mule seat writes |
| 0932 Meta | `0x15` | `0x801F7FF0..0x801F8014` | `(0, 0x200)` | `World::turn_row_away_from` |

The point form is `seru_magic_ticks::struck_seat_facing`. [The summon shadow's fold](../../tooling/retail-kernel-differential/cast-walks.md#the-fold-on-the-hit-arm) and [the tick-body walk](../../tooling/retail-kernel-differential/frame-steps.md#the-tick-body-walk) compare the stores with retail's. Grade `disassembly`.

**Stoned seats.** The loops that test Stone (`+0x16E & 4`) skip a Stoned seat's store together with its hit. In PROT 0921 the skip also leaves the seat where arm 9 lifted it, off the floor and shrunk, until arm `0xB` puts the row back.

**Iota's shadows.** Arm 9's shrink takes the node radius `+0x58` with the scale, `32 * delta` a pass while more than that is left (`0x801F7834..0x801F789C`), and no store restores it before arm `0xB` (`0x801F7F84`). The row therefore returns to full size in arm `0xA` over a ground shadow that is still small.

**Iota's sink.** The same arm drops each row record's size class `+0x1F` by the frame delta while more than that is left, with a floor of `1` (`0x801F785C..0x801F78B8`). Arm 0 saved the byte (`0x801F6B6C..0x801F6B74`) and arm `0xB` puts it back (`0x801F7F98`). The defeat fade sinks a body by `(class * delta) >> 2` a pass, which is `0` at class `1` under step `4`, so a foe that arm `0xA` kills fades where it lies. Port: `CastFxState::size_class_stores`. The `0x93` film reads `exact` `.9998`, against `.9996` with the row sinking through the floor. Grade `disassembly` + `capture`.

**Viguro's point.** PROT 0909 measures the row first (`FUN_801DCEAC(9, sp+0x30, ..)` at `0x801F7540..0x801F7560`), and each seat it strikes turns to face that centroid. A lone foe stands on it, so it is thrown straight along heading `0x800`. The centroid is the mean of the live seats' positions. Cast on the three foes of `nilboa_lucifer_pre_cross_beam`, the sweep stores `0xF6`, `0x758` and `0x9F4` at `0x801F7734`. The headings from the seats to their mean, `(386, 521)`, are `0xF7`, `0x758` and `0x9F5`; those to the creature would be `0xFF6`, `0x95B` and `0xA9B`. Grade `disassembly` + `capture`.

**Mule's point.** PROT 0929's turn reads its point off the stack, `sp+0x30` / `sp+0x34`, which on the hit arm's pass hold the prologue's zeros (`0x801F6A58..0x801F6A60`). The arm that stores the negated camera focus there (`0x801F8548..0x801F856C`) leaves through the epilogue (`j 0x801F8B0C` at `0x801F85D8`), so the stored value does not reach the hit arm, entered at `0x801F85E0`.

## PROT 0904 (Theeder)

Theeder comes down a column of light in front of the victim, fires lightning from its mouth, and then sweeps a beam across the monster row. The beam strikes every monster in its arc. Port: `seru_magic_ticks::theeder_tick` with `TheederFx`, and `cast_module_camera::theeder_direct`. The director carries the countdown gates, the settle word and the camera arms 0, 3, 6, 8, 9, 11, 12 and `0xFF`'s case 8; the tick body carries arm 7's wait and arm 14's poll.

### Arm gates

Every arm holds on `ctx[+0x6D8]` or on the creature:

| Arms | Hold |
|---|---|
| 1, 2 | Arm 1 requests the creature stream and steps to arm 2 while the band timer is still running. Arm 2 holds until the sustain `0x35` has drained it (`0x801F6C80`) |
| 3 | Arms `scalar * 10` |
| 4, 5, 6 | Each drains the word and holds while it reads non-negative, re-arming `scalar * 60` and `scalar * 180` on the way out |
| 7 | The creature's `+0x21B` leaves `0xFF` (`0x801F71C4`): the clip arm 6 staged has to commit and take its loop count |
| 8, 9 | `scalar * 0x78` |
| 10, 11, 12 | The [sweep's ramps](#sweep) |
| 13 | The trail is empty; then arms a settle word `0x801F9204 = scalar * 96` |
| 14 | The settle word, then the monster row: each alive and on idle, or dead with the node's `+0x74` colour gone. Then stores `0xFF` |

Clip 1 parks on frame 17, so arm 7 holds about 140 vsyncs ([the loop counter](port.md#the-creatures-loop-counter-0x21b)).

### Creature seat

Arm 4 seats the creature once (`0x801F6EEC..0x801F6F8C`, right after `FUN_801F19EC`): facing `atan2(victim -> caster) + 0x800`, half a unit (`sin / 2`, `cos / 2`) short of the victim on the caster-victim line. No later arm stores to the seat's `+0x34` / `+0x38`. Port: `seru_magic_ticks::theeder_seat_placement`, applied on every pass of arm 4.

Arm 4 writes its seat into slot 7 and every later shot frames slot 7, so the port keeps one seat: the body's placement is the director's creature (`ModuleCamState::creature`), and the director's own placement is used only where nothing has seated slot 7.

**Back-off.** The creature steps back during arm 11, moved by its clip. Arm 10 stores the root speed `-2` into the creature record's second part entry (`lw v0,-0x6CA8(v0)` the record pointer `0x801C9358`, `lw v1,0x50(v0)`, `sh v0,0xc(v1)` at `0x801F7774..0x801F7780`). That entry is clip `1`, the attack clip it holds on its last frame from arm 8 on. Arm 11's leaving pass stores `0` back (`0x801F794C`). A negative speed steps every pass without a range test (`bltz` at `0x80047D3C`), so the creature backs off along its facing.

A `--watch` of its live pair holds the root-motion stores (`0x80047DC0`, `0x80047E18`) at `-4` in `z` a step-`4` pass, from `(30, -2307)` to `(9, -2374)`, and no other writer after arm 4. Arm 12's sweep and its camera both read the moved position (`lhu v0,0x34(s4)` with `s4` the table's slot 7). Held on the arm-4 seat, the creature would stand `21` units forward through arms 11 to 14, and the fan framed on it would swing off retail's.

Port: `THEEDER_BACKOFF_SPEED`, `World::write_clip_root_speed`. `s82` reads `.9804` against `.9734` on the held seat on `--retail-steps --rand-track`, and `.9774` against `.9708` on its own steps. A retail-compare state taken past arm 11 holds a creature that has already backed off (`BattleState::summon_seat_seed`, off arm 4's placement), so the harness keeps that seat for the rest of the replay (`TheederFx::seat_past_backoff`). Grade `disassembly` + `capture`.

### Arrival

**Light column.** Arm 3 spawns record `0x801F8EE4` on the seat-to-be at `y = 0`, turned to the facing (`0x801F6D64`): the glow on the ground and the light column. On its leaving pass it raises a held `(0xC0, 0xC0, 0xFF)` additive fade over ten frames, parked at `ctx[+0x102C]` (`0x801F6DB4`). Arm 4's exit kills that fade before it spawns the `(0x80, 0x80, 0xFF)` fall to black over `0x5A` frames (`0x801F6E80..0x801F6EBC`). The two fades fire as [presentation calls](port-presentation.md).

**Bolts.** Every holding pass of arms 4 and 5 draws four streak ribbons (`FUN_801E1D98`, trail `0`, `0x801F70BC..0x801F7104`) on the camera focus `0x80089118` / `0x80089120` negated back to a world point, at height `-0x80` (arm 4) or `-0x15E` (arm 5). Arms 0 and 3 aim the focus at the seat-to-be, so the bolts stand where the creature appears. The pass that spends the countdown draws none: the arm takes the whole pass off the word in one `subu` ahead of the gate (`0x801F6E50..0x801F6E5C`).

**Mouth records.** Arm 7's pass seats records `0x801F8F70` and `0x801F9014` at the creature's mouth (`0x5C` ahead, `y = -0x11D`) on its angle trio. Ports: the director's `THEEDER_RISE_SPAWNS` and `theeder_bolt_hold`, and the host's arm-7 pass (`THEEDER_ATTACK_SPAWNS`).

**Stager.** The stager `0x801F8EAC` has one record, `0x801F90B0`, which arm 0 seats on its caller: a cyan pulse that fades in over fourteen vsyncs and out over fourteen more. Record `0x801F9014` calls it eleven times in a loop, nine vsyncs apart. The port runs these op-`0x20` calls on the caller's frame, as for the other Seru stagers (`theeder_stager_spawns`). The `0x82` film's arm 9 reads `.960` against `.950` without the calls. Grade `disassembly` + `capture`.

**Tint.** The creature comes down white and fades to blue as arm 5 ends. Arm 4 stores the tint arm `+0x21C = 4` after the installer (`sb v0,0x21c(s4)` at `0x801F6ED0`) and no colour word, so the blue arm eases the installer's `+0x04 = -1`. A store watch of seat 7 reads `0x3FCF3FCF` on the seat pass and `0x40` a lane off red and green each step-`4` pass after it, with the blend at `0x1000`. The exit of arm 5 stores the arm `0` back (`0x801F70A4`).

The host carries a seat-pass store of the colour word or of the flag only where the tick made it (`ModuleCamState::creature_tint`). Carrying the pair whole would write the seat's stale neutral word over the installer's, and the creature would be flat blue from its first frame. Grade `disassembly` + `capture`.

**Sparks.** The creature sheds sparks from its seat pass. Arm 4 stores the spark selector `+0x21F = 2` after the installer (`0x801F6EDC`), and the draw decode's burning-body emitter reaches the new body on that frame: the recording draws two sparks' words (`12`) on the frame that leaves arm 4. The port's hosts seat a creature after the pass's draw has emitted, so the seat pass runs the new body's share on the pass's own count (`World::emit_seat_pass_burn_sprites`). Grade `disassembly` + `capture`.

### Captions

The module prints its own lines. The director carries all four (`theeder_direct`); arms 7 and 13 are paced by the body, so their two land on the next arm's first pass, a tick after retail's.

| Arm | Line |
|---|---|
| 5, leaving | The spell name (measured at `0x801F7024`, printed at `0x801F707C` on centre `0xA6`) |
| 6, leaving | Cleared (`FUN_800319A8(0)` at `0x801F7140`) |
| 7, leaving | The attack name, once the creature's `+0x21B` has left `0xFF` (`0x801F71E4..0x801F7218`, centre `0xA0`) |
| 13, leaving | Cleared once the retract reports done (`0x801F7FC4`) |

### Sweep

Arms 10 to 12 are ramps on `ctx[+0x6D8]`:

| Arm | Ramp |
|---:|---|
| 10 | Zeroes the word (`0x801F7768`) |
| 11 | Adds `(step * scalar) >> 1` a pass and holds below `0x100` (`0x801F778C..0x801F77BC`), then retargets and zeroes it |
| 12 | Adds `(step * scalar) << 3` until `0x1000` (`0x801F7AE4` / `0x801F7EF0`). At step 4 and scalar 8 that is 256 a pass, 16 passes over 64 vsyncs |

In arm 12 the word is the sweep's **phase**. The ray runs from a root `0x5C` ahead of the summon (height `-0x11D`) to a tip `2/3` of a unit away, at the summon's facing plus `sin[phase & 0xFFF] / 16` (`0x801F7B90..0x801F7C4C`). It swings `+-0x100` (22.5 degrees) about the facing, and the cone (`+-0x30`, both bearings from the root) reaches only the monsters in that arc.

**Hits.** Every seat the cone reaches takes the arm's own hit (`FUN_801DD0AC(0x11, 7, seat)`, `0x801F7D38`), so Theeder strikes every monster in the arc although its spell record names one enemy. `theeder_summon_mid_cast`, frame-stepped under mednafen, takes seat 3 to `2949`, seat 5 to `2955` and seat 4 to `2950` at vsyncs `783`, `791` and `819`. A party cast rolls each hit in the host's cone callback (`World::summon_module_roll`) and skips the generic fold, which would strike the latched victim alone. A monster's cast of the id has no roll and keeps the fold.

**Reaction.** A hit stages the victim's knockdown id `+0x1F1` when its get-up id `+0x1F2` is non-zero (`0x801F7DF0..0x801F7E08`), and otherwise the flinch id `+0x1EF` / `+0x1F0` (`0x801F7E0C..0x801F7E24`). The playing-clip test at `0x801F7CF0` then keeps the second centre crossing from hitting a victim that is still reacting. After staging the reaction (`+0x1DA`, `+0x1DC |= 1`) the hit turns the seat to the creature, `+0x46 = FUN_80019B28(victim +0x38, +0x34, slot 7 +0x38, +0x34)` (`0x801F7E58..0x801F7E7C`; slot 7 is the actor table's `+0x1C`, read at `0x801F6A2C`). Every victim is thrown straight away from the creature (the rising frame's Gilium face `1420 / 1268 / 1632`). Port: `World::face_theeder_victims`.

**Lit row.** Arm 11's exit lights the monster row again before the sweep. Every live seat `3..7` takes the neutral word `+0x04 = 0x20080200` behind its HP test (`0x801F7934..0x801F7978`), its render flag left at the band's `0xFF`. The draw tick's tint pass refreshes each node's colour word `+0x74` from it, so the node tick's zero-colour skip lets the row's animations run through the sweep. A retail recording advances the victim's idle from arm 12's first pass and commits its reaction clip on the hit pass. With the row left dark the victim would be frozen and its reaction cue a pass late.

**Test timing.** Arm 12's pass ramps the word first (`scalar * delta << 3`, so `step * 0x40`, at `0x801F7AC8..0x801F7AF0`; the store is at `0x801F7ADC..0x801F7AF0`) and builds and tests its ray from the ramped word, so the `0x800` crossing strikes on the pass that reaches it. The port runs both ramps at 64 ticks (`theeder_ramp_per_tick`), builds the ray with `theeder_ray_tip`, and tests the cone only on the ticks that close a retail pass (`theeder_pass_tested`), at the step its clock runs the arm at (`World::module_frame_step`). The module's profile has the sweep as its outcome arm, so the band holds `0x36` until the phase has run its turn.

Retail's passes follow its frame step, and the two instruments run different steps:

- On PCSX-Redux arm 12 runs at step 4 and tests at `0x100 * k`. The film `s82` scores that clock, its five cues on retail's ticks.
- A Mednafen frame-stepped recording of `theeder_summon_mid_cast` runs arm 11 at steps 2 then 1, arm 12 at step 2 (the word `0x80` a pass, tested from `0x80`) and arm 13 at step 3. It strikes seat 3 (dead ahead) on arm 12's first test, seat 5 at `0x280` and seat 4 at `0x980` (vsyncs `+0 / +8 / +36`). Under a Mednafen step track the port tests at `0x80 * k`.

A phase fitted to the Mednafen vsync gaps but run on the step-4 clock (`0x40 + 0x100 * k`) would sound `s82`'s arm-12 and arm-13 cues 28 ticks early. Arm 13 retracts one trail entry a pass, so on retail's step 3 the trail empties in 45 vsyncs where the engine's step 4 takes 60.

### Closing arm

Arm 11 saves the victim in the module word `0x801F9200` (`0x801F7980`) and sets the caster's target byte `+0x1DD` to the row code `9`. Arm `0xFF` first calls the camera's case 8 on the caster (`0x801F80E4`), while the byte still names the row, and then puts the victim back (`0x801F811C..0x801F8124`). The way-out shot therefore frames the caster alone, and the action states after the module see one victim again.

Port: `theeder_tick` restores the byte, and `CastFxState::module_exit_target` keeps the row code for the shot. Grade `disassembly` + `capture`.

### Beam packets

The arms draw their own packets:

| Arm | Routine | What it draws |
|---|---|---|
| 8, 9 | `FUN_801F815C` | arm 8 seeds `ctx[+0x6D8] = scalar * 0x78`, arm 9 drains it, drawing two lightning prongs a pass: a textured `POLY_FT4` on texture page `0x27` / CLUT `0x7700`, one of four 32-texel cells by `rand() & 3`, from the beam root to points `0xA0` ahead and `0x5C` to either side |
| 10 | - | empties the trail ring at `0x801F90FC` (count `0x801F91FC`) |
| 11 | `FUN_801F83A4` | the charge beam: two `POLY_G4` glowing four pixels out from the line in `(L >> 5, L >> 5, L)`, `L` its ramp; on exit one call of the fan routine `FUN_801F8634` on the rest tip (`0x801F792C`) |
| 12 | `FUN_801F8634` | shifts the ray tip into the ring, fans a blue quad from each consecutive pair of past tips back to the root (`(16 - i) * 15`), edges it with a one-pixel line, caps the count at `0xF`, draws the core root-to-tip in `(0x40, 0x40, 0xC0)` |
| 13 | `FUN_801F8B84` | the same fan without the core, dropping the count by one a pass until empty |

Both hosts build the primitives with `engine-ui::cast_theeder` (`crates/engine-ui/src/cast_theeder.rs`) from `World::theeder_draw`, sampled once per retail pass.

**Trail ring.** The ring holds the rest tip before the sweep starts. Arm 11's exit pass calls the fan routine with the tip straight down the facing. The routine finds the count at `0`, draws the core alone and leaves the count at `1`. Arm 12's first pass then draws one pair, its new tip against the rest tip, and every later pass one more.

The port's ramp is per tick and reaches `0x100` on the last tick of its pass, so the exit's sample counts as a pass of its own (`TheederTrail::sample_pass`). Taken as a live tip it would never enter the ring, and the fan would be one sector short through the arm. The retract fans the count its pass opens on and drops it after the loop (`0x801F8BD4..0x801F8EA0`), so each tick of a pass draws that count (`TheederTrail::retract_pass`). Grade `disassembly` + `capture`.

<a id="the-packets-project-through-the-last-passs-view"></a>

**Projection.** The packets project through the previous pass's view. All four routines call the billboard projector `FUN_800195A8` from inside the module tick, which the action SM runs ahead of the frame's camera update, so the GTE still holds the matrix the previous pass drew through. Arm 12 turns its camera with the sweep, so the fan is a pass of that turn behind the scene it is drawn over. `World::theeder_draw_pose` keeps the pose the pass's module tick ran under, and the hosts project through the projector's port (`battle_trail::project_trail_point`), which returns the point's ordering-table entry as retail's does.

**Prong width.** The prong routine reads that depth. Each end is `1 + w` pixels thick either way, `w = (0x100 - z) >> 5` for an entry at most `0x100` (`0x801F823C..0x801F8280`), and the packet links at the two ends' average (`0x801F8340..0x801F8384`). Arm 9's shot is at the creature's mouth, where both ends are inside that band, so the prongs are thick bolts crossing in front of the body.

**The wedge on the sweep's first frame.** Arm 11's exit pass draws the core alone, through arm 11's close shot, which the rest tip stands behind: the projector clamps the tip to `(-1024, 1023)`. The core's left glow is the quad `[a - 2, a, b - 2, b]`, so its packet holds `x = -1026`, and the GPU reads a vertex coordinate as a signed 11-bit field: `1022`. The quad folds across the screen, its second half the triangle from the root to both bottom corners.

The console skips a triangle wider than `1023`. PCSX-Redux draws it: its `checkCoord4` measures from the last corner only where the first is negative too. The recording shows the wedge, in the core's colour at the root and fading to the right as the packet's Gouraud does (`(8, 8, 24)` over the ground at the apex, `(7, 7, 20)` at the right edge). The right glow `[a, a + 2, b, b + 2]` has a negative third corner and is dropped there.

Port: the screen composer wraps every packet whose coordinate leaves the 11-bit field and keeps or drops the quad by the rule the frame is drawn under, the console's span limit or the emulator's test (`screen_prim::gpu_wrap_packets`, from `compose_screen_prims` in PSX mode). The overlay shader shades each half of a folded quad as the half it was rasterised for (`screen_overlay`'s `gpu_fragment`). On a console the frame shows no core on that pass; the clean frame keeps the unwrapped line.

**Arm 14.** Arm 14 calls no packet routine. The port's director holds the tick body off the arm's countdown passes, so `World::theeder_draw` draws nothing after the retract's last pass, the one that leaves arm 13. That pass also takes the attack name down (`FUN_800319A8(0)` at `0x801F7FC4`).

**Film.** On retail's steps and words the `0x82` film reads `exact` `.9993`: the first sweep frame `.991`, arm 14 `.999`. Grade `disassembly` + `capture`.

**Random words.** The prong cells come from the game's own stream. `FUN_801F815C` draws `rand() & 3` for the cell and a second word it discards (`jal 0x80056798` at `0x801F8304` and `0x801F8310`), once a prong, after arm 9's drain and test (`0x801F73E0..0x801F73F4`). Every prong pass therefore takes four words, and the pass that spends the countdown takes none (`TheederFx::deal_prong_cells`). The `0x82` recording draws five words a frame through arm 9, the frame driver's and those four. Dealt off a private counter, the stream would be `120` words short by arm 10 and change the sweep's rolls and sparks. With these words and the seat pass's sparks the plain `0x82` film holds retail's stream through arm 10.

## PROT 0905 (Vera)

Vera appears over the hidden target, hovers through its cast and rises out of the shot.

**The target's return.** Arm 1 shows the target again and stores `0x20080200` in its colour word (`sw v0,0x4(s3)` at `0x801F6DA0`), so it stands in its own colours at once under the flash and does not ease up from black. Port: `seru_magic_ticks::vera`. Grade `disassembly` + `capture`.

**Effect parts.** Arms 4, 5 and 8 kill the parts that earlier arms spawned, through the handle block `0x801F8828`. Port: `cast_module_camera::vera_arm_kills`; the host tags each part a module arm seats with its record and marks the named ones done on the arm's pass.

| Arm | Kills | Site |
|---:|---|---|
| 4 | The four arm-0 glows | `0x801F6ECC..0x801F6F2C` |
| 5 | The three arm-4 parts | `0x801F71A0..0x801F71E8` |
| 8 | All ten handles | `0x801F78FC..0x801F7924` |

The last set holds arm 5's two glows, whose programs never halt (`0x18 0x4000` / `WAIT 4095` / `0x19`) and would otherwise stay on screen past the cast, and the eight sparks that the stager's arm 0 (`FUN_801F8078`, record `0x801F8568`) seats into handles 2..9.

**Target.** Arm 4 hides the target behind the cut's flash: render flag `0xFF` and `+0x04 = 0` (`0x801F6FC8..0x801F6FD8`). Arms 5 and 8 therefore frame the point over the target's head and the creature with nobody under it. Arm 8's exit shows the target again (`+0x04 = 0x20080200`, `+0x21C = 0` at `0x801F7A20..0x801F7A24`). Port: the tick body's `VERA_HIDE_ARM` and `VERA_CAST_ARM`.

**Creature clips.**

- Arm 5 steps the phase by three (`0x801F7434`), in the tick body. Its pass stages clip `1` beside the seat with the `+0x1DC` bump and rate `8` (`0x801F730C..0x801F733C`), so the creature opens on clip `1`.
- Every arm-8 pass, ahead of its gate, restages the hover clip `2` and zeroes `+0x21B` / `+0x176` (`0x801F78D0..0x801F78F4`), so the creature hovers until the countdown runs out. The exit stages clip `3`.

Arm 8's `2` has no bump, so it waits for clip `1`'s natural end, which PROT 0905's place on the band's clip-gated list gives it. The host seats the creature after the pass, so the director holds that `2` until the bumped clip has committed (`ModuleCamState::creature_stage`).

**Fades.** Arm 2's white rise and arm 4's warm and blue pair spawn on the leaving pass, and the fade actor's tick `FUN_80025000` runs later in that same pass. Each ramp has therefore taken the frame's step by the time the frame is drawn, and the port steps them on the spawn pass (the director-fade loop of `World::summon_stager_tick`), as it does the decoded exit fades. Arm 5 of the `0x83` film (the warm flash fading out over the cut) reads `1.000`. A pass behind, it would read `.853`, with the background `16` luma over retail's on every pair.

**Closing drift.** Arms 8..10 write the camera globals ahead of their gate, so the pass that leaves an arm drifts by the whole `p` too. The port's pass stops on the tick that leaves the arm and applies the rest of the pass's drift there (`World::nudge_rest_of_pass`): arm 9's last pass moves pitch `108` to `112`, TR y `-48` and TR z `+96`, where one tick's share would give `109`.

Arm 10 also lifts the creature by `p / 2` a pass (`lhu v0,0x36(s4)` / `sh v0,0x36(s4)` at `0x801F7FF0..0x801F8000`, `s4` the creature seat `*(0x801C938C)`), so Vera rises out of the shot as the camera pulls back. Retail's `creature.csv` moves `y` by `-16` a step-`4` pass. Port: `ModuleNudge::creature_y`. With both, the `0x83` film's arm 10 reads `.955` against `.877`.

## PROT 0906 (Gizam)

Gizam traps the monster row in a stream of bubbles, strikes every seat and leaves each one in Venom.

### The phase released by a record

No arm answers phase 5: the tick waits there until the stager's arm 2 (`ctx[+0x279] += 1`) moves it on. The stager is reached through move-VM op `0x20` from record `0x801F7B80`, one of the three parts arm 4 spawns. Its program is `WAIT 95, WAIT 63, WAIT 30, op20(0), WAIT 0, op20(1), WAIT 63, op20(2)`:

| Stager arm | Effect |
|---:|---|
| 0 | The white and blue flash pair (`0x801F7788..0x801F7804`) |
| 1 | The creature shown (`+0x21C = 0`, `+0x04 = 0x3FF00000`, `+0x0C = 0x1000` at `0x801F780C..0x801F7838`) |
| 2 | The phase step |

The port seats the record on arm 4 and runs all of the stager's arms off the part's own calls ([spawn reports](port-spawns.md#a-module-that-reports-its-spawns)). Arms 1 and 2 land on the pass of the call; arm 0's flash pair opens on the module's next tick, stepped once (`World::run_gizam_record_calls`).

**Length of the wait.** It is the record's own. Each wait is `v << 3`, drained `scalar * step` a pass until it runs out, so a wait that does not divide by the pass's step runs a pass over, and the phase lasts as many passes as the step history gives it. It lasts 309 vsyncs on the `0x84` recording, whose frames run past their step.

For a host that seats no record, `cast_module_camera::gizam_direct` keeps the same program as one 256-vsync clock (a wait `v` lasting `v + 1` frames, arms 0 and 1 on ticks 191 and 192). On a recording's own steps that clock runs `65` passes for retail's `66`, one frame-driver `rand()` short for the rest of the cast: the `0x84` film reads `.965` off the record, plain and on `--retail-steps`, and `.899` on both off the clock.

**Cost of the release pass.** Retail makes the release inside the caller's move-VM step, so that frame already runs arm 6: the recording's next frame opens on phase 6 at step `3` where arm 5's frames ran `4`. The port prices the pass again on the phase it leaves on (`World::reprice_pass_on_rendezvous`, as for PROT 0909). Priced under arm 5, the first arm-6 pass would run at step `4`, the yaw counter would drift `5` (`4 * step / 3`) for retail's `4`, and the Done band's case-6 tween (`ceil(|delta| / 12)`) would step `136` a frame for retail's `135`.

### Hiding and showing the creature

Arm 4 hides the creature with both its flag and its colour word (`+0x21C = 0xFF`, `sw zero,4(s4)` at `0x801F6D34`), so through phase 5 it neither draws nor ticks its node, and its clip waits on its first frames until stager arm 1 lights it. With the flag alone the creature would be drawn at the caster through arm 5: the Gobu Gobu film (`0x84`) reads `.985` with both and `.887` with one.

Both stores come right after the installer `FUN_801F19EC` on the same pass (`jal` at `0x801F6D10`), which the host runs after the tick, so they wait for the seat as Theeder's impact selector does (`ModuleCamState::creature_tint`). Written to the unseated slot, they would be undone by the installer's reset.

Arm 1's show lands on the pass of the call. Retail's record makes it inside the pass's part walk, ahead of that pass's body draw, so the creature already stands in that picture, in the pure blue the store left (`0x3FF00000`), under the white of arm 0's flash. The tint pass writes the node's `+0x74` from the new word, so the creature's node ticks from the next pass: on the recording the cursor leaves `2` there. The port stores all of it as the call drains (`World::show_gizam_creature`). Handed to the module's next tick, the creature came in a pass late, already one step of the ease down. Grade `disassembly` + `capture` (the draw list in RAM at that frame).

### Countdowns and the row

| Arm | Hold |
|---:|---|
| 3 | The band timer |
| 6, 8, 11, 12 | Arm `scalar * 180`, `170`, `40` and `<< 8` |
| 9 | Re-arms `scalar * 20` |
| 7, 9, 10, 12, 13 | Drain `ctx[+0x6D8]` and hold while it is non-negative |
| 13, leaving | Arms the settle word `0x801F7FD4 = scalar << 7` |
| 14 | Drains the settle word, then polls every monster seat `3 .. 3 + ctx[+0x01]`: alive with `+0x1D9 == 0`, or dead with `+0x04 == 0` (`0x801F7644..0x801F76DC`). Then `0xFF` |

**Arm 7** holds the clip bump (`0x801F6F4C`), clears the render flag of each living monster seat and lights it (`+0x04 = 0x20080200`). Both stores sit past the `beq` on the seat's HP at `0x801F6F74`, whose delay slot is a `nop`, so a foe that died before the cast keeps its defeat-fade state and its spent colour word. Clearing the dead seat's flag as well would hand it to the tint pass's decay arm, which never brings `+0x04` back to zero, and arm 14's poll would hold for good.

**Arm 13**'s loop rolls a seat's damage (`jal 0x801DD0AC` at `0x801F7370`) and then puts Venom on it (`0x801F749C`), so the poison does not weaken the defence of its own hit. The port's fold takes the roll after the module's tick, and the status waits for it (`CastFxState::module_hit_status`). A store watch on the same three foes logs each seat's HP loss (`0x801F73D0`), its turn to the creature (`0x801F7488`) and then the Venom bit (`0x801F74A0`), with the status word at `0` until that store. Grade `disassembly` + `capture`.

**Arm 13's depth.** Leaving arm 13, the module calls the target-distance routine only when the caster's target is one monster (`0x801F7514..0x801F7570`). A cast on the whole row measures the group instead and leaves `ctx[+0x6D0]` at the summon band's `0x600`, which state `0x37` then frames on. Grade `disassembly` + `capture`.

**Arm 12** ends on a loop over seats `3..7` storing render flag `4`, the tint pass's blue arm, on every seat whose `+0x14C` is non-zero (`0x801F72C4..0x801F72FC`), so the row turns blue under the bubbles.

**Arm 13's hits** remove the tint again: each stamps `+0x04 = 0x3FF00000`, `+0x0C = 0x1000` and `+0x21C = 0` (`0x801F7440..0x801F745C`). The stores are inside the live / targetable branch but outside the damage, so `gizam_tick` makes them even when the host folds the damage elsewhere. Without them a killed foe would enter its defeat fade from the full blue lane and hold arm 14's poll sixty ticks longer than retail's. The same branch turns the seat to face the creature (`0x801F7460..0x801F7488`, [struck seats' facing](#a-strike-turns-the-seat-it-hits)) and ends on `+0x16E |= 1` (`0x801F749C`): every seat the sweep reaches has Venom afterwards, whatever damage was rolled.

Arm 13's leaving pass also clears the caption after its exit shot (`FUN_800319A8(0)` at `0x801F75D4`).

### Camera

The director frames arms 0 and 1 on the caster and arms 7..12 on the creature. Arm 9 frames the creature's display pair `+0x3C` / `+0x40` (`0x801F7058`), the others its seat. No arm moves the creature: it stays where `FUN_801F19EC` leaves it, on the caster ([the creature seat](port.md#the-creature-seat)).

Arm 13's exit cuts to the struck target at yaw `-facing` of the creature (`0x801F7514..0x801F75CC`, `cast_module_camera::gizam_sweep_exit_shot`):

| Target | Focus | Pitch | TR y | TR z |
|---|---|---|---|---|
| Group (`caster[+0x1DD] >= 8`) | The negated centroid `FUN_801DCEAC` returns | `0x80` | `0x500` | Three times the group's extent |
| Single | The victim | `0x40` | `0x600` | Two thirds of `ctx[+0x6D0]` |

### Flash, bubbles and rays

**Flash.** The flash pair spawns from inside the part walk, which runs after the pass has ticked its fade actors, so the pair first steps and first draws on the next pass. The port runs the call on the module's next tick, whose fade step has already been taken, so it steps the pair once as it spawns (`World::run_gizam_record_calls`). The film reads `.977` against `.966` unstepped, where the flash's tail at the end of arm 5 is one step too bright on every pass (`.03` to `.86` within, the film's lowest pairs).

**Bubbles.** Arm 13's bubbles agree part for part with a `--retail-parts` recording of `0x84`: the six points and their `rand()` offsets in the same order, one bubble a pass, the sixteen-pass flipbook of `0x801F7C8C` (UVs, tpage and CLUT, read off the RAM at the frame), its closing `+0x78` / `+0x7A` ramps (`1024` and `32` a pass) and the nineteen live at once, over a VRAM page that matches retail's word for word. Their size on screen matches too. Where a bubble reads larger in a film pair, the pair is a pass apart because retail's frames run slow, and the engine frame a pass earlier holds retail's bubbles to the pixel.

**Ray fan.** Arm 7 seats the spray record `0x801F7EBC` on the creature's display trio and angle trio (`addiu a0,s4,0x3c` / `addiu a1,s4,0x44` at `0x801F6F28`), which lies on the arm-13 shot's view axis, so retail's twenty rays converge on the screen's centre. The record, and the part its stager arm 6 seats on it (`0x801F7F44`), are `+0x52 = 0x380` billboards. On the seat (`+0x34`), `133` units lower, every ray would converge twenty to thirty rows below. On the body point (`SpawnAnchor::CreatureBodyFacing`) arm 13 reads `.999` against `.927`, and the `0x84` film `.998` against `.979`.

PROT 0927's stager fades take the same path and the same step as the flash pair (`World::run_juggernaut_stager_calls`). Grade `disassembly` + `capture`.
