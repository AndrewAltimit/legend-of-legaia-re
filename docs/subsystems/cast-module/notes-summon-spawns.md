# Module notes: summon spawns, stagers and close-ups

Part of [cast modules](../cast-module.md): how the summon directors create their effect records, which stagers the port runs, then the creature choreography of Horn, Gilium, Palma, Mule and others, and how the band ends on a dead or stalled seat.

A module runs as a chain of numbered **arms**, each a gate on a countdown word plus the writes it makes. A **pass** is one call of the module, covering a frame step of one to four vsyncs, and `p` is the pass's product of the module's scalar and the frame step. The port splits a pass into one-vsync **ticks**. A **stager** is a module routine that creates more records when a part calls it through op `0x20`. Film scores such as `.998` compare the port with a retail recording of the cast; `--retail-steps` runs the port on the recording's frame steps, and `--rand-track` holds it on the recording's `rand()` words.

## Spawns

Each module's `FUN_80021B04` / `FUN_80050ED4` calls are seated on the pass their arm makes them (`cast_module_camera::creature_arm_spawns`, `ModuleProfile::stages_spawns`), with the record its `a2` names and the point, angles and scale its `a0` / `a1` / `a3` carry. The table comes from each image's disassembly: a straight-line walk of every arm from its entry (the stack trios the prologue zeroes, the halfword stores into them, the `lui` / `addiu` of the record), with the loops (Gilium's rings, Meta's ten steps, Ozma's columns, Horn's party loop) and the seat-relative points read by hand. A few calls run on every pass of their arm, including held ones: Mushura's rampage, Jedo's sparks, Ozma's flames.

**Points not carried.** Two kinds are approximated: a `rand()` spread, seated at the spread's centre, and a height off the victim's `+0x3E` (Barra arm `0xB`, seated at `z = 0`).

**Mule's arm 17.** Its five calls are placed on the live camera focus with the TR z global as the scale (`SpawnAnchor::CameraFocusTrZScaled`). The `0x380` sphere draws on the wrapped halfword lanes of [the camera-relative node matrix](../renderer/view-matrix.md#camera-relative-nodes-fun_8001cf50).

**Records of a stager.** The records only a module's own stager seats are seated whole on the stager's first tick, except where the stager is ported and runs off its parts' calls.

## Ported stagers

The stagers of PROT 0914..0917, 0919, 0921, 0928, 0929 and 0931..0933 run off their parts' calls (`cast_module_ticks::creature_stager_spawns`, arm by arm off each image's second dump). Most arms seat one record on the caller. These do more:

| Stager | Arms |
|---|---|
| Gola Gola | 3: thirty-two copies turned `0x80` apart about the caller's heading |
| Barra | 0, 2: a record per call argument; 1: four records in turn off the module word `0x801F9364` |
| Iota | a `rand()` spoke |
| Palma | 4: forty-eight records scattered off `rand()` over a far plane; 5: an eight-ray fan |
| Mule | 0, 1, 4: `rand()` scatters; 8: a ray fan; 3: seats nothing, two additive screen fades over one rewritten template |

Mule's arm 3 (`0x801F8E30..0x801F8EAC`) fades black to white over `0x20` frames and then, after a `0x20`-frame delay, white to black (`MULE_STAGER_FADES`), carried on the same stager-fade seat as PROT 0912's arm 6.

The stagers of PROT 0918, 0924, 0925 and 0934 run off the same calls (`cast_module_ticks::late_creature_stager_spawns`), and their records leave the module's whole-set seat:

- **PROT 0918 (Kemaro)**: arm 0 seats `0x801F8C40` and keeps its handle in `0x801F92C4`. The module's arm 4 lifts that part `6 * scalar * step` a battle frame to `-0x800`, ahead of its countdown gate (`0x801F712C..0x801F718C`). Arm 1 seats one record, arm 2 sixteen copies rolled `k << 8`. The tick's own arm 13 seats the bite's ring and cross once, on the creature's display trio (`addiu s1,s3,0x3c` at `0x801F7CF0`), at the jaws. The same arm also moves the spear and its clip row ([Kemaro's holds](notes-summon-holds.md#kemaro)). Arms 15 and 16 walk the spear a whole pass's step ahead of their gates, the leaving pass included (`0x801F7FF4..0x801F8004`).
- **PROT 0924 (Ultimate Rave)**: one record on the caller per arm.
- **PROT 0925 (Spikefish)**: arm 1 turns its caller's roll to `rand % 1025` plus a quarter turn off the table `0x801F8008` and seats on it. While the module is in arm 7 with fewer than sixteen ring parts it also moves the caller onto a circle of radius `rand % 129 + 0x40` at `z = 0x200` and seats a ring part there, kept in the handle table `0x801F809C`; arm 7's pass halts every one of them. The arm writes into its caller, so the engine runs it inside the caller's op-`0x20` step and seats what it returns right after that part tick, as for every [part-called stager arm](port-spawns.md#part-called-stager-arms).
- **PROT 0934 (Ozma)**: arm 0 seats three records on the caller's `+0x3C` trio. Arms 1..3 scatter sparks `0x801F9E28` and bolts `0x801F9F2C` off `rand()`, each with a random wait `+0x54`; arms 1 and 2 grow their volley with the word `0x801FA410` the module zeroes in arms 0 and 10.

## Horn

Horn heals the whole party and clears its ailments.

### Stager

`FUN_801F7EA4` (`cast_module_ticks::horn_stager_spawns`) seats sparkles and wisps.

**Arm 0.** Its record `0x801F857C` runs a `0x4000`-pass loop (op `0x18`) of an op-`0x20` call to arm 0 and a wait of `0x0B` (op `0x09`). Each call seats four sparkle triples `0x801F859C` / `0x801F85FC` / `0x801F865C`: a base angle `rand % 1024` and, a quarter turn apart, a radius `rand % 6 + 20` and a jitter `(rand % 4096) / 5`. Each record's halfwords `+6` / `+8` are overwritten with the spoke's `trunc(sin * r / 4096)` / `trunc(cos * r / 4096)` before the seat. The seat is placed at `-64` times those, depth `0x800`, on a stack trio rather than the caller's point (`0x801F7EFC..0x801F80B4`). `horn_summon_mid_cast` (arm 2, the stream wait) holds twelve of each live, three calls' worth.

**Other arms.** Arms 1 and 3 seat three wisps each with the Freed-shaped wait / spin / length / radius / roll writes, arm 3 three point pairs more. Arms 2, 5 and 6 seat one record each on the caller.

Against a retail Horn cast (PCSX-Redux, RAM written mid-arm) the engine's live parts match record for record. In arm 4 they are the stager's loop record, its three sparkle records twenty or fourteen each, arm 3's six pool parts and a dozen wisps `0x801F8900`. In arm 9 they are the nine records arm 4 and arm 8 seated, with `0x801F8BEC` ten or eleven times. Arm 9's camera matches too (pitch `0`, yaw `0`, TR y `0x158C`, TR z from `0x200` scaled, `+16` a vsync).

<a id="horns-ring-of-glows"></a>

### Ring of glows

Arm 6's loop (`0x801F7148..0x801F7330`) sends sixty-four glows out on sixteen spokes at two speeds. It makes sixteen passes of four calls, `0x801F8C44` / `0x801F8CA0` twice each, every call on the arm's zeroed stack trios. Pass `k` reads the SCUS sine pair at angle `0x100 k` (byte offset `k << 9`) and writes a drift into the part each call hands back:

| Call for each record | `+0x3C` | `+0x3E` | Arithmetic |
|---|---|---|---|
| First | `trunc(sin / 768)` | `trunc(cos / 1024)` | `mult 0x2AAAAAAB` with `sra 7`; `addiu 0x3FF` under a negative, `sra 10` |
| Second | `/ 384` | `/ 512` | `sra 6`; `addiu 0x1FF`, `sra 9` |

The glows are camera-relative (`+0x52 = 0x580`, world `(0, 0, 0x100)`) and drift through the motion block. A retail capture in arm 7 holds all sixty-four, each record thirty-two times, with these drifts (`cast_module_camera::horn_ring_drift`). Seated once per call site they would be four glows stacked in the centre.

**Part ticks.** The drifts are small and the motion block truncates per part tick (`(v << 12) * delta >> 18`), so the glows only move when the parts tick on the battle pass as retail's do: one part tick a battle frame, the delta `step * 8` (`World::summon_fx_pass_vsyncs`). Ticked every vsync at the one-vsync delta, a drift under `8` would never move. Retail runs Horn's arms 4 to 10 at step `4`, so a glow there moves `trunc(v / 2)` every four vsyncs. The engine's step-`2` frame moves it `trunc(v / 4)` every two, the same rate for the even drifts and short of it for the odd ones.

The mode-3 HSV adds and the mode-4 scroll countdown take the pass's span on both part lists, the summon scene's and the effect-script table scenes' (`World::queue_battle_part_scrolls_over`).

### Close-up

Arm 9's close-up is filled by the creature itself: the crystal blades are its mesh (CLUTs `0x7980..0x798B`, texture page `0x37` in the ordering tables), not the fans.

**Pose.** The pose is clip `1`'s wing spread. Arm 8 stages clip `1` with the `+0x1DC` bump (`+0x1DA` and `+0x1DC` both `+1`, `0x801F750C..0x801F7524`), so it cuts the idle at once. Arm 9 then stores `2` into `+0x1DA` without the bump on every pass (`sb v0,0x1da(s4)` at `0x801F7590`), which waits for the playing clip's natural end, and clip `2` takes over in arm `0xA`. Retail RAM through arm 9 holds `+0x1D9 = 1`, `+0x1DA = 2`, `+0x1DC = 0`, rate `4`, the cursor climbing `8` to `280`. The engine carries both stores (`ModuleCamState::creature_restage`, PROT 0930 among the clip-gated modules of `module_creature.rs`).

**Crowns and fans.** The parts' draw state matches part for part once each is paired by age (its wait word): the `+0x9C..+0xCC` block, draw kind `+0x56`, render mode `+0x5A` and the camera-relative word `+0x52 = 0x580` (op `0x15`).

- The crowns `0x801F8BEC` (mode `0x18`: shape 3, thirty-two columns, phase `4`) grow their radii `+0xB4` / `+0xB6` twelve units apart from crown to crown on both sides.
- The fans `0x801F8B0C` / `0x801F8B68` (mode `0x10`: shape 2, eight columns, radii `0x100` / `0x2000`) sit `0x2000` ahead of the eye on both.

Retail's ordering tables draw those fans as eight packets each running off every edge of the screen, and the crowns as rings of thin spokes over the whole frame. Built from the same RAM words, the engine's meshes project onto those packets corner for corner (within a pixel of the GTE's rounding). Each fan packet is a thin spike, one corner on the eye axis and one `0x2000` out, and the corners of the crowns and of the `0x801F8964` ring land where retail's do. The arm's armed wash (`FUN_8004695C(0x202020)` every pass) has to be composited under the scene, because over the finished frame it dims them ([the armed wash](port-presentation.md)).

Two differences in the part blocks have no effect on the picture. Retail's fans hold a non-zero `+0x22` (the keyframe cursor, `0x1BC0`) that no renderer reads: the node matrix is `FUN_80026988` of `+0x24..+0x28` alone, so the port's node rotation takes the banks only (`effect_ribbon::node_rotation`). Some parts with draw kind `0` carry a non-zero block in retail and a zero one in the engine; nothing draws from it, and it reads as words a previous actor left in the reused slot.

### Party seats

**Positions.** Arm 0 re-seats the party for the whole cast (`0x801F6B94..0x801F6C68`). Each seat below `ctx[+0]` keeps its pair and heading in module words, then takes two thirds of its formation point's `x` and half its `z` (the SCUS table `0x800775E0`, a row of three 8-byte entries per party count, both quotients toward zero), facing `0`. Arm `0xB`'s pass puts them back (`0x801F7D3C..0x801F7D88`) before its cut reads the caster, so the closing shot frames the caster's own seat.

A lone Vahn is at `(200, -400)` through arms 1..`0xB` (a recording's `body.csv`), and every record arm `0xA` seats on him moves with him. The `0x9C` film's arm `0xB` reads `.998` on `--retail-steps --rand-track`, and `.893` with the party left where the fight had it, which puts the burst a hundred units off (`World::seat_party_for_horn`, `ModuleCamState::caster_saved`). Grade `disassembly` + `capture`.

**Visibility** (`World::apply_horn_writes`):

| Arm | Writes |
|---:|---|
| 1 | Shows the party |
| 3, 4 | Seat the creature hidden, then show it white (`+0x04 = 0x3FFFFFFF` under the idle tint state, which eases it back) |
| 8 | Hides the party for the rise |
| `0xA` | Shows the party again. Relights the creature for the closing burst: `+0x04 = 0x3FFFFFFF`, `+0x0C = 0x1000` and `+0x21C = 0xFF` at `+0x36 = 0x480`, `+0x38 = -0x200` (`0x801F77A8..0x801F77EC`) |
| `0xB`, leaving | Zeroes the creature's word (`0x801F7D04..0x801F7D10`) |

The `0xFF` byte is the tint machine's hold state and leaves the white word drawn. A retail capture in arm `0xB` holds that word on the creature seat, and the white crystal silhouette fills the arm's frames.

**Idle rate.** Arm `0xA`'s pass also drops every party seat to rate `4` (`0x801F7AD8`) and stages the idle with the cut bit on one in another clip (`0x801F7AE4..0x801F7B00`), so the party idles at half speed behind the closing burst until the Done band's restore. Grade `disassembly` + `capture`.

### Heal and cure

Arm `0xA` heals every seat below `ctx[+0]` in full and clears its ailments. The loop stores `+0x14C += max - hp`, then clears the status word (`sh zero,0x16e` at `0x801F7ACC`) whatever it held, first reloading the seat's palette row and raising its limb bytes `+0x220..+0x223` for a Stone or Rot bit (`andi 0x3C` at `0x801F7A50`). The port clears each seat's status list on the arm's pass (`World::horn_cures_the_party`), and the summon walk compares it. Grade `disassembly` + differential.

## Gilium

Gilium flies in through a portal and fires a beam.

### Creature

`World::apply_gilium_writes` carries the flight and the growth:

| Arm | Position | Colour and scale |
|---:|---|---|
| 3, leaving | `(0, -0x100, -0x800)` | Colour word zeroed (`sw zero,0x4(s6)` at `0x801F6DD8`), which the tint pass's decay arm eases back up to neutral; node scale `+0x72` zeroed (`0x801F6DDC`) |
| 4, every pass | `24` a frame delta along `+0x38` and `2` down `+0x36` (`0x801F6E30..0x801F6E58`), the draining pass included, so it lands at height `0` | Scale grows `32 * delta` a draining pass |
| 4, leaving | `+0x38 = 0x400` (`0x801F718C`), the point a retail cast holds from arm 5 on | `0x1000` (`0x801F71A4`) |
| `0xB`, leaving | Hidden for the rest of the cast (`0x801F7D38..0x801F7D40`) | |

The battle draw `FUN_80048A08` scales a body's matrix by `+0x72` (`0x80048ABC..0x80048AF8`), and both hosts carry it (`BattleActor::render_scale`). Arm 3's stores run on the pass that seats the creature, after the installer, so the engine makes them in the seat arm (`module_seat_arm`). Arm 4's creature-anchored spawns (`0x801F7118..0x801F7168`) seat on the landed height `0`.

### Portal

The portal is an opaque black disc with an additive blue ring on the same plane. Retail's table paints the ring over the disc whole. On a clean frame both are depth-tested, and the rounding of their two matrices cut the ring into stripes for the half second of the flight. `effect_draws::lift_blended_sheets` moves a blended sheet that shares an opaque one's plane, and is painted after it, toward the eye along its own view rays, so it covers the same pixels and passes the test. PSX mode sorts by link and skips it.

### Stager

`cast_module_ticks::gilium_stager_spawns` carries the stager `FUN_801F8B90`:

| Arm | Effect |
|---:|---|
| 0 | Seats the fire bowl `0x801F9450` on its caller: the ring rising from radius `0x800` at the floor to `0x1000` at height `-0x400` that fills the frame from arm 5 on |
| 1 | Halts arm 8's last three parts (slots 12..14, `0x801FA4A8..0x801FA4B0`) and spawns an additive grey `(0x80, 0x80, 0x80)` fading to black over `0x80` frames (`0x801F8C08..0x801F8C84`, `cast_module_ticks::GILIUM_STAGER_FADE`) |
| 2 | Seats the ring `0x801FA414` at the caller's scale (`lhu a3,0x72(v1)` at `0x801F8C94`) |

**When they appear.** Neither the bowl (`FUN_80021B04(caller+0x14, caller+0x24, 0x801F9450, 0x1000)`) nor the ring exists before a part calls the stager, and the first arm-0 call comes from a part of arm 5. The port lists both as the stager's records (`creature_stager_records`), because its pager seats every record of a creature module that no arm names. Seated by the pager, the bowl's orange dome would cover the sky from arm 1, where a `--retail-parts` recording first holds it on arm 5. Arm 2 of the `0x95` film reads `1.000` against `.872` on both the plain and the `--retail-steps --rand-track` seats. Grade `disassembly` + `capture`.

**When the bowl goes.** Arm 0 parks its handle in slot 22 of the module's handle table `0x801FA478` (`0x801FA4D0`), which arm `0xB`'s halt loop walks with the tick body's own parked parts ([presentation calls](port-presentation.md)). The bowl goes with the ring and the arm-8 and arm-`0xA` parts, and the frame returns to the stage.

**When the bowl first steps.** The bowl is created inside its caller's step (`jal 0x80021B04` at `0x801F8BE8`). The caller `0x801F916C` has two nodes behind it on the part list, so the walk reaches the bowl on the same frame, and a recording first holds it at `+0x78 = 0xF00`, one step down its ramp, on the pass the caller retires. Seated on the module's next tick, it would run one pass behind through arms 5 and 6, a 5-bit step dark on the frame's lit pixels.

**Arm 21's rings.** Arm 21's pass seats the emitter `0x801FA3FC`, a seventeen-pass loop of the op-`0x20` call and a wait of `0x0B`. The emitter's own seat run makes the first call from inside its move-VM step, so retail's first ring is seated ahead of that frame's part-list walk and takes its first `+0x100` level step on the pass arm 21 opens (a `--retail-parts` recording holds it at `256` on the arm's first vsync).

The port seats arm 2's ring and arm 0's bowl on the caller's frame, reached by the walk where the caller has a node behind it (`SummonScene::seat_walk`). Arm 1's halts land on the caller's frame too: its three parts have ticked on that walk, and the draw walk behind it drops them. A retail RAM of the pass holds them halted at their new height, and its ordering table has none of their packets. Arm 0's stage byte and arm 1's fade stay on the module's tick. Run on the module's next tick, every ring would be one step small and dim through the arm (`.789` on every film seat). Arm 21 of the `0x95` film reads `.996`. Grade `disassembly` + `capture`.

**Arm 1's grey.** The fade (kind `1`, a `0x80`-frame ramp from `0x808080` to black, `0x801F8C4C..0x801F8C84`) is what the beam's flash leaves over arm 11. A retail RAM read in that arm holds it as the one live fade beside arm 10's two still-delayed ones.

It first steps, and first draws, on the pass after the call, one frame step down its ramp. The spawner `FUN_80024E80` links a fade onto actor list `0` (`lw a1,-0x3cb4(v0)` at `0x80024E9C`), the part that makes the call ticks on list `1` (`FUN_80021B04` links there, `0x80021B70`), and the frame walks list `0` first (`0x800165A0..0x8001661C`). A retail ordering table of that pass holds the additive quad at `0x7C` and the next at `0x78`.

The port takes arm 1's call on the module's next tick, which is that pass, and steps the fade as it seats it. Unstepped, the fade would be a 5-bit step too bright on every other frame for the rest of the arm. Arm 11 of the `0x95` film reads `exact` `.999`. Grade `disassembly` + `capture`.

### Stage byte

`cast_module_camera::gilium_stage_byte` carries it by hand: `0` in arm 0, and `2` on the passes of arms 3, 4 and `0x11`. The stager's arm 0 stores `3` on the op-`0x20` call of the part that reaches it, which a retail cast makes partway through arm 5. Taken off the module's phase, the stager's `3` would drop the stage from the cast's first tick.

## Palma

Palma sweeps a starfield past and drops meteors on the monster row.

### Waits and creature

- **Arm 1** holds on the side-band token `ctx[+0x276]` (`0x801F6D58..0x801F6D60`, [side-band token](cast-voice.md#the-side-band-token)). Its four-slot read outlasts most of the sustain; with the stage cleared at once, the arm-3 / 4 sweep would run a sustain early.
- **Arm 7** holds until the creature plays clip `2`, which arm 6 stages without the bump (`sb v0,0x1da(s4)` at `0x801F7828`). Retail commits it at the end of clip `1`, so the creature seat waits for its clip's boundary there, as PROT 0907..0909 and 0913's do.
- **Arms `0xB` and `0xC`** tip the creature nose-up every pass, pitch `+0x44 += (scalar * step) >> 1` (`0x801F7C60`, `0x801F7D0C`).
- **Arm `0x11`'s exit** puts the creature into the defeat fade (`+0x21C = 2`, `+0x225 = 2`, `0x801F7CA4..0x801F7CB0`) and seeds arm `0x12`'s `96 * scalar`, whose exit zeroes the creature's word (`sw zero,0x4(s4)` at `0x801F7D70`). The creature is gone by the time the meteors fall.

### Starfield

Arm 3 stores the stage byte `3` once its word has climbed to `scalar << 7` (`sb a1,0x278(v0)` at `0x801F6F1C`, `a1` the phase byte the switch loaded), so the stage drops away under the starfield that its scanline wash draws from arm 3 to arm `0x11`. The decoder reads that store with no value (`cast_module_camera::palma_stage_byte` carries it). Arm 3 stores the amplitude `ctx[+0x27B]` from `t0`, the `2` the dispatch tree loads in a branch delay slot on the way into the low arms (`li t0,0x2` at `0x801F6A9C`).

**Return after the flash.** Arm `0xE` brings the starfield back as its word drains, alpha `0x80 - word / scalar` off the `scalar * 120` arm `0xD` leaves (`0x801F7ECC..0x801F7F28`), full on the way out (`sb` at `0x801F7F58`). That is `8 + step` on the first pass and the frame step more on each; a recording reads `0x44`, `0x48`, `0x4C` on three passes. The byte is a quotient no decoded site carries (`cast_module_camera::palma_arm_e_wash_alpha`).

**Scroll.** The tick epilogue (`0x801F8C78..0x801F8E30`, every pass) moves the sample origin off three words of its own: a turn `0x801FA0D4` stepping `p / 4` a pass, and `u` `0x801FA0D8` and `v` `0x801FA0DC`, which arm 0 zeroes and arms 3..6, `0x10` and `0x11` slide by their own shares of `p`. It stores, unclamped:

- `ctx[+0x285] = (u & 0xFF) + sin(yaw) / 16 + sin(turn) / 64`
- `ctx[+0x286] = (v & 0xFF) + sin(pitch) / 16 + cos(turn) / 64 - TR y / 64`

It also turns the part in its handle `0x801FA0E0` by a roll `+0x28` built off the same angles (`cast_module_camera::PalmaSky`): arm 2's planet `0x801F9208` until arm 10, then the star disc `0x801F9C64` that the stager's arm 4 seats behind the meteors (`0x801F8F74`) until arm `0x11`. A `--retail-parts` recording holds the disc's `+0x28` at `3499`, `2097` and `870` in arms 15 to 17. The disc's program loops, so arm `0x11` ends the part itself on its way out (`ori v0,v0,0x8` through the handle, `0x801F8644..0x801F865C`).

The epilogue reads the camera after the pass's whole `k * delta` of moves, so the port stores the origin again once `World::module_pass` has run the pass's last tick. A shot the arm cuts to lands behind the epilogue. Arm 8 lowers TR y by `p / 2` and cuts, and a RAM read of that pass holds the row `162` off TR y `48`, ahead of the shot's `1152`; the port takes the origin off the drifted camera there as well (`World::store_handover_origin`). Six RAM reads of a Meteor Cluster recording hold the stored bytes exactly, and the two per-line arrays `ctx[+0x32E]` / `+0x4EE` read zero in each.

### Monster row

`World::apply_palma_writes` carries the row's choreography on seats 3..6:

| Arm | Writes |
|---:|---|
| 0 | Parks each living seat's ground trio and facing (`0x801FA0A8` / `0x801FA0C8`) and pulls its ground pair to an eighth (`sra 3` into `+0x34` / `+0x38`, `0x801F6C44..0x801F6CF0`) |
| 1, every pass | Shows every living monster, also on held passes (`+0x21C = 0`, `+0x04 = 0x20080200`, `0x801F6CFC..0x801F6D48`), ahead of the side-band token gate, so `palma_summon_mid_cast` frames the row while the stream fills |
| 4, leaving | Hides the row (`0x801F73BC..0x801F73FC`) as it seats the creature |
| `0xE`, leaving | Shows the living row on the far plane (`+0x38 = -0x4000`, facing `0`) and marks a dead seat by bumping a zero facing to `1` (`0x801F7F3C..0x801F7FD0`) |
| `0xF` | Holds the living row on that plane every pass and hides every seat once its word is under `0x1C1` (after the pre-hit). On its leaving pass lights each unmarked seat with the colour word `0x3C0` under the soft-red tint state `7`, at `+0x38 = \|+0x34\| / 4 - 0x400` (`0x801F82CC..0x801F8370`) |
| `0x10`, every pass | Keeps that position and pins each standing monster's node cursor at `+0x68 = 0x10` (`0x801F8474`) |
| `0x11`, leaving | Hides the living row |
| `0x13`, the hit | Puts each living seat's parked trio and facing back, turns it away from the creature (`FUN_80019B28` plus `0x800`) and shows it lit `0x3C0` (`0x801F892C..0x801F8B40`) |

**The pass that shows the row.** The seats' node ticks are still skipped on arm `0xE`'s leaving pass, because the node's colour word `+0x74` reads zero, yet the bodies draw where the arm puts them. The arm zeroes the node heading `+0x26` itself (`0x801F7FAC`), and the draw's after-image walk ends on a copy of the seat's place into the node (`0x80049570..0x8004958C`). RAM on that pass holds the node on the far plane with its clip cursor unmoved.

Not carried: the render node's colour word `+0x74 = 0x00F00000`.

## Mule

Mule swims past underwater, and its wave lifts, rolls and strikes each monster it passes.

### Monster row and wave

`World::apply_mule_writes` carries the row:

| Arm | Writes |
|---:|---|
| 0 | Re-seats the row on the alternate-family seat at half `x` and half `z` less `0x226`, facing `0x800`; the last arm puts it back (`World::mule_row_seat`) |
| 1, every pass | Shows every living monster, also on held passes (`0x801F6D04`, ahead of the stream-token gate) |
| 5, leaving | Hides the row |
| 11, leaving | Shows it turned to the party at half its render scale and half its rate (node `+0x72 >>= 1`, `+0x21D >>= 1`, `0x801F75BC..0x801F75E0`) |
| 16 | The wave; on its leaving pass hides the row and doubles the scale back (`0x801F842C..0x801F8460`; arm 17 opens at `0x801F8488`) |
| 18, the hit | Shows the monsters it strikes and doubles their rate back (`0x801F888C..0x801F8898`) |

**Wave.** Arm 16 lifts each monster its wave front has passed to `+0x36 = -0x100` and rolls it `16 * step * scalar` a pass about its forward axis (`+0x48`, which both hosts draw as `BattleActor::render_roll`). It strikes each idle one it has passed on every pass. The hit is a third of the summon roll (`rand() % 16 + 16` when that is zero) plus `rand() % (hit / 8 + 1)`, clamped to `HP - 1`, with its popup and its reaction staged and the readout flag `0x8007B64C` cleared so the combo cluster stays shut (`World::mule_wave_hit`, `0x801F7DD8..0x801F80A8`). The walk covers every monster seat, so a fallen one, like any seat the wave skips, has its staged clip `+0x1DA` cleared.

The wave stages each struck monster's `+0x1EF` (else `+0x1F0`) with no `+0x1F2` test, so the row flinches and does not fall. With the knockdown clip, a monster's root motion would carry it twice as far as retail's.

### Creature

**Stores.** Arm 11's pass lifts it to `+0x36 = -0x100`, arm 14's lights it white and holds the word (`+0x04 = 0x3FFFFFFF`, `+0x21C = 0xFF`, `0x801F7AB0..0x801F7AF0`), and arm 16's hides it (`0x801F83C4..0x801F83D0`).

**Swim-in.** The creature swims in on clip `1`. Arm 5 calls the seat installer `FUN_801F19EC` and then bumps `+0x1DA` and `+0x1DC` on the same pass. The cuts of arms 6 and 7 set its cursor to `0x78` and `0x20` (`sh` into the node's `+0x68`), and arm 9's `+0x1DA` decrement, without the bump, leaves clip `0` to wait for the swim-in's natural end, deep in arm 11. The host seats the creature after the tick that asks for it, so the director's creature writes wait for the seat (`World::apply_seru_seat_writes`), and the seat applies them on the pass that asked ([the seat pass](port.md#the-seat-pass-ticks-the-new-node)).

### Camera and waits

Arms 1..4 push the anchor `0x80089120` under arm 0's landed cut, which the view builder reads every frame. The director therefore re-arms that cut on the moved anchor each pass. Without it the row would fill the screen where retail frames it small in the distance. Arm 16's exit frames a lone target on its own `+0x34` / `+0x38`, unnegated, at ten times its body radius (at most `0x1800`).

Arm 1 waits on the side-band applier stage `ctx[+0x276]` and arm 2 on the band timer. The stage stays up for the engine's stand-in for the applier's reads ([side-band token](cast-voice.md#the-side-band-token)), so the two arms split their sum as retail's do.

**Underwater backdrop.** The backdrop pans as the shots turn. Mule's per-pass tail (`0x801F8B08..0x801F8BF8`) points the scanline backdrop's sample origin at the live camera once arm 9's pass has set the word `0x801F9A84`: `ctx[+0x285] = -((yaw & 0xFFF) / 8 + TR x / 24)` and `ctx[+0x286] = pitch / 16 - (TR y - 0x400) / 48`, clamped to `0..=0x20` (`cast_module_camera::mule_backdrop_origin`). Four retail RAM reads in arms 15 and 16 hold exactly those values.

The tail runs behind the arm, so a pass that hands over stores the origin off the globals the arm's whole drift left, with the shot it armed still to land in the walker. The port's handing-over tick stores it ahead of its own drift, so the pass re-stores it from the camera that tick opened on, walked by the tick's drift for the pass's ticks (`World::store_handover_origin`). Arm 15 turns two yaw units a vsync into arm 16; stored a pass short, the origin stood a texel off on arm 16's first frame (`s9B` `exact` `.637` on that frame, `1.000` with the re-store). Grade `disassembly` + `capture`.

### Parts

**Kills.** They are carried by the parked handles (`cast_module_camera::mule_arm_kills`): arm 12 halts arm 3's bubble volley, arm 14 arm 12's three creature-borne parts, arm 16 arm 15's far parts and arm 14's glows, and arm 19 arm 17's spray. Arm 16 also zeroes the loop counters of arm 14's two CLUT-cell cyclers, so each runs out its loop and halts (`0x801F82A8..0x801F82C0`).

**Domes.** Arm 14 seats its last four parts on the creature's display trio `+0x3C` (`SpawnAnchor::CreatureBody`), and arms 15 and 16 copy that trio over two of them on every pass (`MULE_CREATURE_RIDERS`), so the two camera-facing domes move with the creature. On its floor point they would sit low in the frame, and the backdrop would read dark under them.

**Swirl texture.** Arm 15's `0x801F9398` is a VRAM-rect scroller (op `0x1E`, rect `(0x2C0, 0, 0x3F, 0xFF)`, one halfword a step). It rolls page `0x2B`, the swirl texture the caustic nodes sample. Through arm 15 the replay's rect matches retail VRAM reads exactly. In arm 16, where retail's frames overrun their step most, it is `9` and then `12` halfwords off. That offset is probably the main reason the arm scores low, but the score has not been measured with the offset removed (grade `inference`).

**Bubbles.** Arm 4's exit seats the bubble emitter `0x801F9194`, which calls stager arm 1 from its seat run and from each walk step after: two volleys of twenty-four on its first frame, one a frame for the next two. Each bubble is a kind-`4` sprite stepping one of eight texture frames a pass (`+0xA8` by `0x20`), and all forty-eight of the first frame are one step along at its end ([a part seated during the walk](../move-vm.md#a-part-seated-during-the-walk)). Arms 5 and 6 read `1.000` and `.998`, and `.825` and `.923` with the second volley a frame behind. Grade `capture`.

## Juggernaut

Juggernaut (PROT 0927) sweeps the whole row. Its stager's spawn arms seat from inside the calling part's step, so the port seats them on the caller's frame. The fades, the shake word and the row sweep that the same calls make stay on the module's tick (`World::run_juggernaut_stager_calls`). On the `0x99` film arm 12 reads `.989` against `.889` and arm 27 `.947` against `.836` on `--retail-steps --rand-track`, the cues alike. Grade `capture` (the seat path is the one the disassembly gives the other stagers).

The last arm (28, `0x801F81D8`) zeroes the yaw ladder `ctx[+0x6DA]` on its way out (`sh zero,0x2(t3)` at `0x801F82CC`), so the Done band's case 6 frames the caster from `0`. Left at the body's value, the exit camera would swing `222` yaw units a pass off retail's (the `0x99` film's camera error `46.8` px against `0.1`). Grade `disassembly` + `capture`.

## Barra, Mushura and Jedo

- **Barra.** Arm `0xD` steps the countdown word by `p / 8` a pass as the creature arcs (`0x801F7CB0..0x801F7CE0`), and arm `0xE` climbs on from that value to `0x56`, a third of its length from zero. Arm `0xE`'s pass puts the creature into the defeat fade (`+0x21C = 2`, `+0x225 = 2`, `0x801F7FE4..`), so it is gone when arm `0xF` frames the struck row.
- **Mushura.** Arms 0 and 1 show the latched victim the band's freeze hid (`World::apply_mushura_writes`).
- **Jedo.** Its kill is the host's (`World::apply_summon_body_writes`): on a fight that is not scripted arm 29 makes no damage call, and arm 30 breaks every living monster up and kills it.

<a id="ozmas-close-up-is-drawn-whole"></a>

## Ozma's close-up

A retail frame of Ozma's arms 7 and 8 looks as if a row of quads were cut out of the creature, but the shell is drawn whole. The arms fly the camera along the shell, and the frame shows a straight-edged block of dark scales over a pale lower shell.

A retail ordering table of arm 7 (a RAM image, `ot-raster.py`) holds the creature's `GT3` packets on CLUTs `0x7980..=0x7987` in buckets `285..=572` with none past the GPU's size limit, and rasterised alone they draw the whole shell, seams included. The dark block is the nearest plate, painted last. The pale wash is the stager's sparks `0x801F9E28`, additive `GT4` billboards on CLUT `0x76C0` about `110` pixels across, linked at their own view depth (`+0x34 >> 4`, buckets `288..=368`) and so painted over every shell packet behind them.

The engine's shell and sparks match that table part for part and count for count (`parts.csv` on both sides; the sparks' level, rise and frame walk agree tick for tick). A retail frame and an engine frame of these arms differ only in where the volleys fall, which is `rand()`.

## Writes not carried

Across these modules the port does not carry some writes to the other seats (the monster row's hiding, orbits and restore, Mushura's walk and steering, Barra's seat swaps and arcs), the other modules' stage words `ctx[+0x27A..+0x286]` beyond what the presentation hook decodes, the camera block `0x80083FF8`, and pad rumble.

<a id="dead-seats-fade"></a>

## Defeat fade on frozen seats

The arms that wait on the monster row wait until every dead monster's colour word `+0x04` has drained in the defeat fade. The tint pass covers two cases where a dead body would otherwise stay lit:

- The fade gate compares the committed clip against the cached knockdown entry `+0x1F1` itself. This covers a knockdown committed on the action channel, as a seat seeded dead from retail RAM carries it.
- A dead, idle, lit monster that the death arm never reached, because the hit landed on a seat a module had frozen, enters the fade after eight passes.

The eight-pass wait is needed because a kill's HP lands passes before the knockdown commits (four on Gimard's), and a body put into the fade there would drain to black first. A seat whose colour word reads zero does not tick (`0x800474D4..0x800474E0`), so its knockdown would stop on frame `31` of `36`, and the death arm with its defeat cue `0x0D` (`0x8004B27C`) would never run. That is the cue retail plays in the last arm of the Gobu Gobu films of Gimard, Iota, Barra, Slippery and Gizam. With the knockdown played out Gimard's arm 12 reads `.943` against `.618`.

<a id="the-band-lets-go-of-a-stalled-module"></a>

## Stalled modules

The band ends a module that is still busy `SUMMON_LINGER_STALL_FRAMES` ticks after its outcome. Such a module is held on a poll the engine cannot answer, for example a dead seat whose defeat fade never runs, so its colour word `+0x04` never drains to the zero the row polls wait for. The summon stager's Linger phase then ends the band anyway. The bound is twice the longest post-hit tail a ported module runs (Palma's settle arm `0xC8`).
