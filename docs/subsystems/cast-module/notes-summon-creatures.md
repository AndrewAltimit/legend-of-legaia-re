# Module notes: summon-creature directors

Part of [cast modules](../cast-module.md): the evolved and high summons whose creature the module directs. The first sections cover what the modules share, and the rest go creature by creature.

A module runs as a chain of numbered **arms**, each a gate on a countdown word plus the writes it makes. A **pass** is one call of the module, which covers a frame step of one to four vsyncs. A **director** is the port's version of such a chain. `p` is the pass's product of the module's scalar and the frame step. Film scores such as `.978` compare the port with a retail recording of the cast, and `--retail-steps` runs the port on the recording's frame steps.

<a id="summon-creature-directors"></a>

## Directors and hit arms

PROT 0914..0917, 0921, 0923 and 0928..0934 (with 0920, on the other Seru pages) are ported as directors rather than as tick bodies. Each director carries the body's whole phase chain, read off its own disassembly: `gola_gola_direct`, `mushura_direct`, `barra_direct`, `aluru_direct`, `iota_direct`, `gilium_direct`, `palma_direct`, `mule_direct`, `horn_direct`, `jedo_direct`, `meta_direct`, `terra_direct`, `ozma_direct` in `cast_module_camera::gola_mushura_barra`, `aluru`, `jedo_iota_mule`, `gilium_palma_horn` and `meta_terra_ozma`. The other summon modules run a ported tick body (`seru_magic_ticks` for 0903..0913, `cast_module_ticks` for 0918, 0919, 0922, 0924, 0925 and 0927) beside their hold tables. 0926 is a null stub.

On each pass a director:

- drains the countdown word by the module's own product (the delta alone, `8 * delta`, or the scalar times the delta);
- holds `0x36` while the gate holds;
- stores the arm's literal phase where it has one;
- lands each shot, per-pass drift of the camera globals and caption on the pass retail makes it.

A module whose last arm returns `0` without storing a phase (Iota, Horn, Jedo, Meta, Terra, Ozma) has the director stay at `0xFF` for it, so the band ends. The band folds the cast's outcome once the phase passes the hit arm:

| PROT | Hit arm | Outcome there |
|---|---|---|
| 0914 Gola Gola | `0xD` | the living row, `FUN_801DD0AC(0x12, 7)` |
| 0915 Mushura | `0xC` | the rampage; arm 7 lands a quarter pre-hit on the victim first |
| 0917 Barra | `0xD` | the dropped target, on landing |
| 0921 Iota | `10` | the living row |
| 0923 Gilium | `0x15` | the living row |
| 0928 Palma | `0x13` | the living row; arm `0xF` sweeps it once with a pre-hit first |
| 0929 Mule | `18` | the living row; arm 16's wave strikes each monster it passes first |
| 0930 Horn | `0xA` | the party's full heal and status clear (no damage call) |
| 0931 Jedo | `29` | a scripted fight's row hit; any other fight's kill of every living monster at arm 30's exit |
| 0932 Meta | `0x15` | the row; arm `0x12` sweeps it with a pre-hit first |
| 0933 Terra | `0x13` | the row; arm `0xC` sweeps it with a pre-hit first |
| 0934 Ozma | `0x18` | the row; the hit ladder strikes it three times first |

## Pre-hits

A **pre-hit** is the module's own non-lethal hit ahead of the fold: the summon branch of `FUN_801DD0AC` rolled per target, clamped to `HP - 1`, with the reaction staged in the `OR` form (`World::apply_summon_pre_hits`, `seru_magic_ticks::summon_pre_hit`). Three modules vary it:

- Mushura's is quartered and floored at `1`.
- PROT 0933's stages no reaction (`0x801F7D2C..0x801F7D3C`).
- PROT 0928's stages a flinch at rate `0` (`0x801F81C8`), whose cues arm `0xF`'s pass then skips by running the row's cue cursor `+0x1F6` off its eight-slot track (`0x801F8360`).

Neither of the last two therefore sounds a cue before the kill.

Ozma's closing hit stages the knockdown `+0x1F1` on every living target (`0x801F9024..0x801F9044`). The other summon modules take the flinch for a survivor whose record carries no get-up clip, so PROT 0934 is the one that lays such a monster down, with the knockdown's sound cues (`CastFxState::module_fold_knocks_down`). The `0x10` / `0x12` mode the wrapper is called with is read only on the monster branch, so a summon roll ignores it.

Each of Mushura's and Zenoir's rolls also adds to the readout's value window `0x801F6980` through the finisher, and the module replaces the raw roll there with the amount it applied. Every Mushura roll keeps the readout flag down until arm `0xC`'s pass raises it, which opens the [value rows](../battle-hud.md).

Every roll is a whole `FUN_801DD0AC`, which calls the finisher `FUN_801DDB30` on the way out (`0x801DD478`). The spell XP tail and the victim's spirit gauge therefore use the raw roll and not the damage the module applies afterwards. The pre-hits, Mule's wave and Ozma's ladder all roll through `World::summon_module_roll`, and the band's fold credits their XP beside its own hits'.

## Fades and waits on the creature

The fades are the presentation hook's, started from the image's decoded sites on the arm timing the director sets ([Presentation calls](port-presentation.md)).

Some arms wait on the creature rather than on a countdown. The host feeds them its playing clip, its node cursor `+0x68` and its loop counter `+0x21B`:

- **Cursor.** Gola Gola arms 4..6 and 8 wait until it reaches `0x100` / `0x200` / `0x300` / `0x200`, and Jedo arm 22 until `0x120`. Retail tests equality; the port tests "reached", since the engine's cursor steps in its own increments.
- **Loop counter**, against the `0xFF` sentinel: Gola Gola arm `0xB` and Palma arms 8..`0xA` wait until the clip has reached its park.

The arms that write those words are carried too: the park set again (`+0x21B = 0xFF`, `+0x176 = 0xFF0`; Gola Gola arms `0xC` and `0xE`, Gilium arms 9..`0xB`, Palma arms 8 and 9), Palma's cursor put back on keyframe 15 (`+0x68 = 0xF0`), and Gola Gola's rate ramp (`+0x21D = word >> 4 + 2`).

Every such wait is bounded (`HOST_WAIT_CAP` passes), so a creature the host stops animating cannot hold the band; with no clip fed the wait passes. Mushura arm `0xD`'s wait on the creature's tint word `+0x04` passes, because the writer that drains it is not identified.

## Camera framing

**Target size.** Ten bodies run the target-size framing `FUN_801F0348` at the head of an arm whose shot then reads `ctx[+0x6D0]`: 0903, 0906, 0907, 0910, 0913, 0914, 0916, 0917, 0918 and 0920. Without that call the shot reads the band's `0x600` and frames at half retail's depth or less.

**Straight stores.** Some arms store the camera globals directly instead of tweening them (Barra arms 3..6 and `0xC`, Palma arms 3 and 4). The port lands each store as a one-frame cut on the origin, the TR z through the inverse of the tween's prescale. The builder keeps its endpoints in halfwords, so a stored word past `0x7FFF` lands as a word store beside the cut (`ArmDirection::tr_z_store`). Barra's arms 3 and 4 store `0xFFFF` (`sw` at `0x801F6E68` / `0x801F6F3C`), which arms 4 and 5 pull in to `0x800` and `0xC00`. As a halfword endpoint it would wrap to `-13109` and the pull would run on past `-68000`. Meta's arm-6 and Ozma's arms 5..9 TR y stores are not carried.

**Differential.** The directors' camera and rumble writes are compared with the images pass by pass by the [retail kernel differential](../../tooling/retail-kernel-differential.md) (`crates/retail-exec/tests/summon_cameras.rs`). Every image above runs off its slot-B base from arm 0 to its Done. Each pass compares the hold, the phase, the tween's length and where the camera globals are headed after the pass with the director's shot, stores and drifts in the band's order. It runs every director on three seatings: the walk's own row, and retail's stage seats with the caster on a wing and the victim across a three- and a four-monster row, each also with a fallen seat.

Several of the writes it checks are easy to miss when reading the arm:

- Jedo's arm 30 exit lifts a TR y under `0x400` onto it (`0x801F8884..0x801F88A0`).
- Barra's arm `0xF` exit stores the focus words and the yaw onto the victim's saved seat after its last shot (`0x801F81B4..0x801F8204`), and its straight TR z stores land as stored, not through the builder's prescale.
- Palma's arm 3 stores the globals on its exit pass too. Its arm 6 exit shot keeps the arm-5 shot's TR x `0x240`, which the exit leaves on the stack (`0x801F77C0..0x801F77F8`). Its arm `0xD` pass jolts the controller through arm 18's tail (`j 0x801F880C` at `0x801F7E8C`).
- Ozma's arm 5 stores its shake on the exit pass as well.
- Vera's arm 8 and Slippery's arm 9 push the camera ahead of the gate, so an exit with a cut carries no push and one without carries it.
- Mushura's arm `0xC` turns the creature before it frames it, so the host runs the chase ahead of the director (`World::mushura_chase_ahead`).
- Ozma's arm `0x15` aims its exit cut at its spray's last point. The loop leaves the third record's `rand()` pair at `sp+0x30` / `sp+0x32`, the exit stores `z = 0x400` over the third word (`0x801F8534`) and passes `sp+0x30` to `FUN_801D829C` as the focus, which arms `0x16..0x19` keep (`ModuleCamState::ozma_spray_point`).

## Creature model table

Meta and Jedo give their creature a weapon by changing which mesh object a channel draws. Both write the creature's per-channel model table (`*(node + 0x44) + 4 + channel * 4`), which [the draw pass](../battle-actor-rendering.md#model-table) reads:

- **Meta** (PROT 0932) saves channels 14 and 16 on arm 4 and stores the second into the first on arm `0xC` (`0x801F7738..0x801F7758`). Object 16, which no stream's part count reaches on its own channel, is drawn on channel 14 from then on.
- **Jedo** (PROT 0931) saves channels 6 and 22 on arm 4, and the tail of every pass stores object 22 into channel 6 while the creature plays clip 4 or later (`0x801F89A0..0x801F89F0`).

The port carries the store as `CastFxState::creature_channel_object`, set from `engine-effects::summon::creature_channel_object` (the same rule the Seru-magic page's Model only view applies to the clips it plays on their own). The anim pass poses the object on the channel, and `battle_drawn_objects` swaps which of the two draws.

Both weapons are past every clip's part count (Jedo's clips have 22 parts over 23 objects, Meta's 15 or 16 over 17), so the anim pass grows the pose to reach the object before it copies the channel's entry there. Without the entry the native window would draw the weapon unposed at the body's origin, and the browser page, which poses an object only from its own entry, would draw nothing (`web-play` `summon_channel_object_page`).

## Meta, Terra and Ozma

These three Ra-Seru modules also write to other seats. The port's writers are `World::apply_meta_writes`, `apply_terra_writes` and `apply_ozma_writes`, and each writer's documentation tables its stores: the monster row placed in front of the creature and put back, hidden and shown, and the creature's animation rate arm by arm.

**Animation rate.** The rate stores that Meta, Terra, Ozma and Spoon make on their creature's `+0x21D` land as the module returns, ahead of the frame's anim tick, so the pass that stores a rate already advances the clip at it (`World::ra_seru_creature_rate`). Applying them with the next pass's seat writes would land every store a pass late. Ozma's cursor would then read `4` ahead of the recording from arm 9 and `4` behind from arm 19, which moves arm 10's clip commit and the random numbers behind it. On the recording's cursors the `0xA0` film reads `.9325` against `.9164` (arms 11..15 `.99` against `0.73..0.97`, arm 20 `.980` against `.862`), Meta `.9506` against `.9505` and Terra `.9852` against `.9841`.

**Row scale.** Meta's and Terra's placement of the row halves each living monster's node radius `+0x58` beside its half scale, and the restore arm doubles it back. This shrinks the row's ground shadows to a quarter ([the ground shadow](../renderer/battle-actor.md#the-ground-shadow)).

**Pooled parts.** The part stagers of Jedo, Meta and Terra create every record through the pool wrapper `FUN_80050ED4` (Terra's arms share the call at `0x801F8800`), so a pool flush halts them too (`CastPresentation::pooled`). On arm `0xB`'s pass (`0x801F78CC`) a `--retail-parts` recording holds the halt bit on all six of Terra's green rays.

### Meta

Meta's closing arms keep the creature on its idle clip and raise it (`y = (cursor - 800) * 16`) with two effect-`0xB` puffs per pair of retail frames. The tail reads the pass word `0x801F8F1C` for its low bit and increments it once a pass (`0x801F83EC..0x801F8400`), so the puffs follow the pass count at any frame step. Counted in vsyncs at a fixed step of `4`, the puffs would drift off retail's on the step-`3` and step-`2` frames of arms `9..0xF`: the `0x9E` film reads `.951` that way and `.978` on the pass count (arms `0xA`, `0xE` and `0xF` `.98` against `0.88..0.93`). Grade `disassembly` + `capture`.

### Terra

Terra turns the monster row in an orbit and raises a whirl of parts around it. Arms 6 and 7 walk the whirl: each pooled part's `+0x7A` and height climb, and a part is removed at a level of `0xA00` or under, so four are present after twenty have been created.

Both walks advance once a pass, by the frame step byte `0x1F800393`, not once a vsync. The whirl is `+0x7A += step`, `+0x16 += 4 * step` ahead of the gate (`0x801F70FC..0x801F7124`). The orbit is `speed += 3 * step`, then `angle += speed` and the row's facing `+= speed` once (`0x801F75D4..0x801F7790`). The port takes each on the tick that opens the pass. A `--retail-parts` recording of the Gobu Gobu cast holds the arm-7 whirl at the heights this gives (`96`, `192`, `288`, `+0x7A` `24` / `48` / `72`), and its `body.csv` holds the victim on the orbit's points through arms `0xA` and `0xB`.

Terra's arm `0xC` cut takes its TR y off the middle of the living row, as Jedo's arm 26 does (`0x801F7C70..0x801F7DA4`), which keeps the orbiting row in the whirl's centre through arm `0xE`.

Arms `0x13` and `0x14` walk the creature out by `0x20 * step` a pass, and the ring arm `0x11` keeps in the module word `0x801F9420` goes with it (`0x801F8168..0x801F817C`, `0x801F84E0..0x801F84F4`).

### Ozma

**Tint and loop.** The module eases the row blue (`+0x21C = 4`, `FUN_80050120`'s arm 4), and its arm `0x12` writes a loop window into clip `3`'s entry.

**Rise.** Arms 5..9 store TR y straight, a rise word with a shake on the low bit of a pass word, and draw eight streak ribbons on a ring. The pass draws the ribbons' `rand()` words ahead of its two rumble words ([effect VM](../effect-vm.md)); the rumble words are drawn once a battle frame.

**Four hits.** Arm `0x18` hits four times as its countdown falls. The word falls to a threshold that arm `0x17` leaves at `0x60`, and each hit lowers that by `0x20`. A hit strikes every living, targetable monster for a quartered roll plus `0x40 + rand() % 0x40`, clamped to `HP - 1`, with a flinch and a `0x10`-frame flash. The fourth, at threshold `0`, is the band's fold.

**Spray.** Every pass of arms `0x15..0x18` first draws the spray's six offsets (`rand() % 0x101 - 0x80`, x then y for each of three records, `0x801F8B74..0x801F8CD4` on arm `0x18`), so a hit pass rolls its ladder after them. The band creates the records after the module's tick, so `World::draw_ozma_spray` takes the draws ahead of it. Arm `0x19` flushes the pool only when its countdown runs out (`0x801F91D0`), so the rays stay up through the closing fade (the decoder marks the flush conditional, [port-presentation.md](port-presentation.md#sites-on-an-arms-way-out)).

## Gola Gola

Gola Gola strikes every living monster in the row, then shatters. The closing arms tint, hide and shatter (`World::apply_gola_gola_writes`):

- Arm `0xB` tints the creature (`+0x21C = 7`).
- Arm `0xC` blanks the row (colour `0`, `+0x21C = 7`).
- Arm `0xD` shows the row turned away from the caster and places the creature on `0x3FF`.
- Arm `0xE` hides the creature and shatters it.

Arm `0xB`'s pass also gives the attack clip its after-images. It stores the solo byte `1` into the creature record's fourth part entry, clip `3` (`lw v0,0x58(v0)` off the record `0x801C9358`, `sb s7,0x87(v0)` at `0x801F72FC`), over the disc's `0`. A `--ghost-trace` recording of `s8C` holds seat 7's ghosts at depths `2` and `4` from arm `0xC`'s rate ramp to the cast's end (`GOLA_GOLA_SOLO_FLAG`).

When arm `0xE` shatters the creature, its ghosts shatter with it ([shattering bodies](../battle-actor-rendering.md#the-after-image-ghost-walk-fun_80049348)). Drawn whole, they would appear across arm `0xE`'s shot as an olive copy of the body. The arm reads `.953` with them shattered and `.897` with them drawn whole. With both, `s8C` reads `.9605` against `.9601`. Grade `disassembly` + `capture`.

## Mushura

Mushura runs down the victim's lane, then chases the monsters around the stage and hits each one it reaches. The module has no other hit, so the band folds nothing for it. The chase's hits clamp to live HP and are what kills. Grades in this section are `disassembly` + `capture` unless noted.

### Opening clip

The seat arm increments the creature's `+0x1DC` right behind its installer call (`0x801F6E64..0x801F6E70`), over the clip bytes the installer zeroed. The new node's first tick therefore commits idle `0` at once, and the commit's decay raises the installer's rate `2` to `4`, as a bump an earlier cast left on the seat does. A retail recording holds seat 7's `+0x21D` at `4` from arm 6 on, the walk clip's cursor climbing `32` a pass. At rate `2` the walk's effect frames (`FUN_801DEA50`'s pool spawns, `ra 0x801DEEA4` on a write watch of the master slots) would emit half the dust, and the cast's `rand()` stream would differ from retail's from arm 6. With the bump, the stream is within a word or two of retail's at the start of arms 7, 8 and 9.

The bump is bit 0 over the playing clip's own id, so the node's first tick advances and then commits idle `0` again (the cursor zero at `0x8004B064..0x8004B068`). The seat pass ends on cursor `0`, as the recording's first creature row reads. A commit path that takes no staged byte equal to the playing clip would put the walk a pass ahead; `World::run_seat_pass_node_tick` makes the rewind. With both the `0x8D` film reads `.934` against `.931` (arms 6..8 `.98` to `.999`).

### Run and fall

`World::apply_mushura_run` carries the creature's fall and spin down the victim's lane in arms 6..8:

- **Victim.** Arm 6's pass steps it back a sixth of its body radius (`*(+0x22C)[+0x58] / 6` into `+0x38`, the `0x2AAAAAAB` divide at `0x801F6FB0..0x801F7000`: `112` on Gobu Gobu's `672`). Arm 7's pre-hit turns it down the lane (`+0x46 = 0x800` at `0x801F7254`, regardless of the clip it staged). The reaction staged there (clip 4, then 5) then slides it straight back to `z = 426` before arm 9's `+0xCA`, as a retail RAM image holds it.
- **Banking.** The fall of arms 7 and 8 banks the creature, `-sin(word * 32) / 8` (`0x801F70A8..0x801F70D4`), level on arm 8's pass.
- **Idle rate.** Arm 8's pass writes `3` into the rate byte `+0x78` of the entry the creature's cast record `0x801C9348[4]` points at from `+0x4C` (`0x801F7324..0x801F7338`), idle `0`'s. The entry is archive RAM, so every later commit keeps the byte, and from arm 9 on the idle advances `24` a pass instead of `32`, as the recording's cursors read. Its walk dust (`FUN_801DEA50`) falls with it. Without the store the cast emits seven more dust spawns in arm 9, `19` `rand()` words, and every later draw of the cast is offset from retail's.
- **Tint.** Arm 9's pass points the creature at its target and sets the soft-red word. Arm `0xA` sets the steady red word with the additive mode word `+0x08 = 0x81000000`, cleared on arm `0xB`'s pass.

### Chase

In arm `0xC` each monster in reach with no clip playing takes a quartered roll, and the creature closes on a target, replacing it with another once in reach: `do t = rand() % 4 + 3 while t == old` (`0x801F7ABC..0x801F7AE8`), over the four monster seats whether or not a monster is there.

**Once a pass.** The hit loop, the change of target and the turn run once on the pass's opening tick, the turn by the pass's own frame step. A `--watch` of the target word `0x801F8154` reads one store a pass, the seats `5, 3, 5, 4` and then `3` held for ten passes. Run on each of a pass's one-vsync ticks, an empty seat would come up several times a pass.

**Turn.** The bearing reads the target's body pair `+0x3C` / `+0x40` (`0x801F7B18`). The facing moves `(step * scalar) << 3` and holds when within that of the bearing rather than snapping (`0x801F7B8C..0x801F7C24`). The creature banks `+0x48` by `step * scalar` toward the turn, clamped at `-0x100` / `0x100` and levelled on the bearing (`0x801F7BC4..0x801F7D10`), and arm `0xD` levels it (`0x801F7DBC..0x801F7E64`).

**Reach.** The test is `FUN_8004E2F0(7, seat)`, whose attacker size is seat 7's record `0x801C9348[4]`, the cast record the seat arm copied in (`32` for Mushura in a retail RAM image). A monster is in reach under `3 * (32 + size) / 5 * 16`. A chase target on an empty seat reads its body pair as `(0, 0)` and, through the seat's null record pointer, its size from RAM `0x1F`, which holds `0x81` in every retail image. It is therefore in reach from anywhere near the field and is replaced on the next pass, so the creature keeps chasing the row (`World::mushura_chase`).

**Struck body.** The victim turns a quarter off the creature by the bearing onto its body pair `+0x3C` / `+0x40` (`0x801F79F8`). A body dead ahead (`bne a0,s1` at `0x801F7A40` not taken) draws one `rand()` it never reads and takes `+0xC00`, the side that a bearing past the creature's own takes (`0x801F7A48..0x801F7A60`). A `--range-trace` recording reads Gobu Gobu's facing `0xC00` off the first hit, which finds it straight down the creature's line. The port draws the `rand()` and takes `+0xC00` too. Turned `0x400` without the draw, its knock-back would walk it the other way, and the chase would read it in reach on different passes from retail.

**Fire trail.** Each pass of the chase creates a trail disc on the creature it has just banked (`sh v0,0x48(s4)` at `0x801F7D10`, then `addiu a1,s4,0x44` / `jal 0x80021B04` at `0x801F7D68..0x801F7D74`). The creature anchor's `a1` is the seat's whole angle trio `+0x44..+0x48`, so every disc keeps that pass's bank for its life: a `--retail-parts` recording holds each at `+0x28 = 0x100` or `0xF00` through the turns. Placed on the facing alone, the discs would lie flat and the trail would be wider and brighter than retail's. Any record a module creates on `creature + 0x34` / `creature + 0x44` takes the pitch and roll with the facing (`World::stage_module_arm_spawns`).

With the per-pass chase, the struck body's turn and the idle rate, the `0x8D` film holds retail's stream to the end of the cast and reads `.978` against `.934` (arm 9 `1.000` against `.975`, arm `0xC` `.954` against `.797`).

### Target byte during the chase

Arm 5 stores the row code `9` in the caster's target byte `+0x1DD` (`0x801F6E98`, `0x801F77D8`), and arm `0xFF` puts the victim back (`0x801F7F00`). While the byte names the row, the [near-camera ghost pass](../battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68) keeps every monster solid, however close the chase brings the camera. Theeder's arms 12 to 14 and Zenoir's arms 9 to 12 do the same. Port: `World::mushura_aims_caster_at_the_row`. Grade `disassembly` + `capture`.

### Closing shot

Arm `0xD` frames every pass on the focus pair `0x80089118` / `0x80089120` itself, the camera's own focus, so the focus holds where arm `0xC`'s last glide left it. Framed on the creature instead, the focus would move from `(720, 262)` to `(817, 520)` through the arm. Held, the `0x8D` film's camera error reads `0` px against `21.0`, image `.984` against `.978`. Port: `ModuleCamState::live_focus`. Grade `capture` + docs (the focus trio, [battle action helpers](../battle-action-helpers.md)).

## Spoon

Spoon heals the party. Its director (`spoon_direct`) carries the camera, captions and the spawns of arms 2 and 7 over its holds.

**Eye close-up.** Arm 4's pass stores rate `1` beside the clip it stages, and the commit raises it to `4` (`0x8004B080`), so arm 5 runs at `4` until arm 6 stores `1` again. The eye close-up depends on that cursor. The twenty parts of arm 4 follow the creature's decoded pose objects `ctx+0x6F4`, which no director can read, so the band places them on arms 5..7 (`seat_spoon_eye_parts`) from the same pool the creature's own draw reads.

**Heal.** Arm 7's pass raises the roster panels as Orb's arm 9 does (`0x801F83E4..0x801F8450`). Both arms pass the healed group's extent as their records' scale with `lh a3,0x2C(sp)`, which reads the stack TR z after the tween builder `FUN_801D829C` rewrote it in place (`(z << 8) / 0xA0`), so an extent of `0x400` places Spoon's column and fans at `0x666`.

Arm 7 turns those records to the arm's shot yaw, `0x800 - creature[+0x46]` (`0x801F7DF8..0x801F7E14`), and adds `0x400` after the second (`0x801F7E78..0x801F7E88`). The creature's facing is subtracted, where Orb's arm 9 adds it (`0x801F7984..0x801F7998`). The two share the shot-point anchor but not its turn (`SpawnAnchor::ShotPointAgainstFacing` for Spoon). Turned the Orb way, every fan and column of the heal, and every part they spawn, would be twice the facing off retail's yaw (`68` units on the Gobu Gobu cast, a constant offset part for part in a `--retail-parts` recording). The spinning heal of arm 8 reads `.737` that way and `.980` the Spoon way. Grade `disassembly` + `capture`.

## Jedo

Jedo kills every living monster, or strikes the row in a scripted fight. Its writes are `World::apply_jedo_writes`; a retail recording's `creature.csv` reads the creature's positions directly.

- **Arm 0** places the row at half its reach, frozen.
- **Arm 4**'s pass raises the creature node's `+0x42 = 2` over object-effect row 1, `[-0x400, 0, 0, -0x600, 0x7FFF]` (`0x801F6E98..0x801F6EC8`), and arm 6's pass clears it as it shows the creature (`0x801F7244`). Meta makes the same pair of stores, so both go through `World::ra_seru_creature_clip`.
- **Arms 5 and 6** advance the creature `+0x38 += step << 2` every pass (`0x801F70A0`, `0x801F7214`), from `-0x800` to `-0x400`, where arm 10's framing expects it.
- **Arm 7** shrinks its three rings every pass, the drained word `<< 12` over `192` into each part's scale `+0x72` (`0x801F7354..0x801F73B0`), and its pass halts them (`JEDO_ARM7_RING_RECORDS`).
- **Arm 23**'s pass places the creature at `y = 0x400`, facing `0x200`, and shows the row frozen under the neutral word (`0x801F7DC4..0x801F7E28`).
- **Arm 26**'s cut takes its TR y off the living row, `-4 * +0x3E` averaged (`0x801F80C8..0x801F812C`).

## Kemaro

Kemaro throws a spear across the screen at one victim.

**Victim tint.** Arm 16 darkens the victim and does not hide it (`+0x04 = 0x401004`, `+0x21C = 0xC8`, `0x801F81E0..0x801F825C`). The reaction arm 15 staged has to tick, and its cue is heard on arm 17. The flag is the tint pass's cursor-dim arm (colour `0x010101` at weight `0x1000`, [battle actor rendering](../battle-actor-rendering.md)), so the victim draws as a dark silhouette through arms 16 to 19.

**Focus height.** Arms 16 and 17 focus on the first arm-9 part's height, which arm `0xE`'s pass sets to `trunc(victim[+0x3E] * 4 / 3)` (`0x801F7F5C..0x801F7F7C`, read back at `0x801F8280` / `0x801F83A8`): `228` above the floor on Gobu Gobu (a retail RAM image of arm `0x12` holds the focus word). With the tint and the focus, arm `0x12` reads `.820` and arm `0x13` `.736` on the Gobu Gobu film, against `.638` and `.570` without. Grade `disassembly` + `capture`.

**Discs.** Arm 17's first two records, `0x801F911C` and `0x801F9160`, are static discs (`ROT_ADD` roll `-0x400`, op `0x13` radius `0` to `0x1800` / `0x2800`, both heights `-0x8000`) that do not change the picture. They are placed on the victim's position but on the stack's angle trio, not the victim's (`a0 = victim + 0x34`, `a1 = sp+0x20` at `0x801F85CC..0x801F8630`, the shot's yaw `0xC00` with its pitch zeroed); a `--retail-parts` recording holds them at rotation `(0, 0xC00, -0x400)` (`SpawnAnchor::VictimRot`).

Turned that way each disc is `0x8000` units out along the view axis, four times that in the battle's eye space, so every corner saturates `SZ` and `AVSZ4` links the `GT4`s in the table's last word. The band wash that the dispatchers' tail linked there first is drawn after them and covers the screen. A retail table of arm `0x12` holds the `32` packets in bucket `4095` between the fill and the wash's two `G4`s, and its raster with or without them is the same picture ([the far bucket under the wash](../renderer-port/link-order.md#the-far-bucket-under-the-cast-wash)). Grade `disassembly` + `capture`.

**Spear.** The streak that crosses the screen is the spear arm 9 places on the creature (`0x801F8ED8`, `0x801F8F48`, `0x801F8FB8`, handles at `0x801F92CC..0x801F92D4`). Arms 13 to 17 move it by handle (`World::kemaro_spear_writes`):

- Arm 13 lowers its `z` by `(scalar * step) << 5` a pass while the word, read ahead of the pass's drain (`0x801F7C2C`, the drain at `0x801F7D98..0x801F7DA8`), is at or under `scalar << 5` and the first record is at or past `-0x7FF`. Its pass sets `z = 0x1400`.
- Arm `0xE` sets `z = word * 32 - 0xA00` each pass, and on its pass `z = ctx[+0x6D0] / 8 + 0x800` at four thirds of the victim's height.
- Arms 15 and 16 lower it again. Arm 16's pass sets `z = -0xB00` and arm 7's record at `y = 0x200`.
- Arm 17 sets its height off the victim's `+0x3E` by monster id (`5 h / 4`, or `7 h / 8`, `h`, `9 h / 4`, `3 h / 4` for the ids the jump table at the slot-B base names, `0x801F8408..0x801F8524`).

Without the movement the spear stays at the creature through arms `0x12` and `0x13`. With it, and the discs under the wash, the Gobu Gobu film reads arm `0x12` `.982` and arm `0x13` `.973` on every seat, against `.825` and `.741`, and its meta, body and camera channels are the same tick for tick. Grade `disassembly` + `capture`.

## Slippery and Iota

Both creatures strike the living monster row, Slippery with rain and Iota with a vortex. Slippery's creature rises out of the floor. Arm 2's exit places it at `y = -(scalar << 8)` and stages clip 1 bare, arm 3 lifts it `4 p` a pass and puts it on the floor (`0x801F6D18..0x801F6DE0`, `World::apply_slippery_writes`), and arm 7's exit bumps clip 2.

Spoon and Mushura raise their creature's `+0x42 = 2` over object-effect row 1, as Juggernaut does, so the creature is clipped by a moving plane. Spoon's top starts at `-0x280` and climbs a frame product a pass on arm 3, so the creature rises through it. Mushura's is tilted `-0x400` and cut at the victim's plane less `0x800`.

Iota hides its creature until arm 3's seat and again from arm 8, and shrinks the row into the eye of its vortex on arm 9 (`World::apply_iota_writes`).

## Palma

Palma lifts the monster row into a starfield while the camera sweeps and rolls, then drops meteors on it ([its seats and starfield](notes-summon-spawns.md#palma)).

**Sweep height.** Arm 3 lifts the monster row and frames on the first seat's height. Below `T = scalar * 160` each pass raises every monster with HP by `2 p` (`+0x36 -= 2 p` behind a `+0x14C` test, `0x801F7108..0x801F7138`), then stores TR y as `0x200 - 4 * actor_table[3].y` (`0x801F714C..0x801F7170`). With the first monster seat down, nothing lifts it and the camera holds at `0x200` while the sweep runs. The director's TR y climbs `8 p` a pass while the lead monster is alive and holds while `ModuleCamState::lead_monster_down` is set (`feed_seru_cam`). The differential's four-monster row with seat 3 fallen covers this case. Grade `disassembly`.

**Roll.** The sweep also rolls the camera. Arms 3 and 4 store the roll global `0x8007B794` beside the others: `sin(2 t) / 64` in arm 3 below `t = 160 S` (`0x801F7208`), `sin(2 t) / 32` above it (`0x801F70B4`) and in arm 4 (`0x801F73B4`), each rounded toward zero, up to `0x80` either way. The camera matrix build `FUN_800172C0` reads it as the third angle (`FUN_80026988`, `Rx * Ry * Rz`), so the roll turns the lifted row about the world's Z axis rather than the screen. Without it, the lifted Gobu Gobu draws `10..25` pixels off retail's with the camera and its position matching.

The tween builder `FUN_801D829C` walks the roll as a third angle lane, but every battle shot passes it `0` and both arms end on `sin(0x1000) = 0`. The port therefore holds the global beside the pose and lands only the module's stores (`ArmDirection::roll_store`, `BattleCamera::store_module_roll`, `BattleCamPose::roll`). Each exit pass clamps its word onto the arm's end before its stores (`0x801F6EE8`, `0x801F72DC`). The `0x9A` film reads arms 3 and 4 `1.000` against `.949` and `.863` without the roll on retail's steps. Grade `disassembly` + `capture`.

**Pan after the sweep.** Arm 4's exit stores before it pans. The pass runs its per-pass stores at the word it reached, then TR x `-0x2000` and TR z `0x2000` straight (`0x801F7418..0x801F7424`), and only then starts its `0x160`-frame shot, whose tween sets out from those globals. The director lands the stores as a drift off the live pose (`ModuleCamState::live_pitch_tr`), applied ahead of the shot. Started off the sweep's last pose instead, the pan would begin a fifth of the way to the planet and arm 5's frames would fill the screen with it.

Two module words of other creatures are modelled on the director's `ramp`: Barra's TR z pull and its victim's fall, and Mule's world-anchor Z `0x80089120`, which the port otherwise does not keep (from `0`).

<a id="a-passs-own-sums"></a>

## Per-pass arithmetic

An arm's per-pass arithmetic is one store over the whole pass, while the port runs a pass as one-vsync ticks (`World::module_pass`). Two cases need the pass rather than the tick:

- **A test on a word the arm has just added to** reads the pass's sum. Barra's arm 6 adds `(p + 7) >> 3` and tests the sum against `0xA1` (`0x801F70D4..0x801F7104`), so every vsync of the pass that carries the word across the line climbs. Tested tick by tick, the `0x8F` film's turn-round pass would sink a vsync first, and every later pass of the arc would be `352` TR z units short (camera `2.7` px against `15.2` tick by tick on `--retail-steps`).
- **A one-shot store beside a rate** is not repeated over the rest of the pass that leaves the arm. Gilium's arm `0xF` exit drops TR y by `0x100` once (`addiu v0,v0,-0x100` at `0x801F81A8`) beside its `yaw += 4 delta` (`ArmDirection::rest_drift`). Repeated, arm `0x10` would open at TR y `-512` where the `0x95` film's retail camera reads `-256` (image `.986` against `.966` repeated, on `--retail-steps`).

Grade `disassembly` + `capture`.

<a id="barra-seat-writes"></a>

<a id="barras-seats"></a>

## Viguro's creature

PROT 0909 has no `FUN_801F19EC` call in its tick body. The call is in arm 0 of the stager `FUN_801F7AF4` (`0x801F7B2C`). The part record `0x801F7E18`, which the tick body's arm 2 spawns, reaches the stager through op `0x20`. Slot 7 therefore holds no node until that call, and nothing of the creature shows in the opening white. The port seats the creature earlier, because its director reads the seat, and keeps it hidden until the stager runs (`World::seat_summon_actor`, `World::seat_viguro_creature`). Grade: disassembly, and capture for the empty slot.

## Barra's victim

PROT 0917 carries its victim up, round and down with the creature, and the engine applies those writes beside the director (`World::apply_barra_writes`). Below, `w` is the module word `0x801F934C` and `drop` the word at `0x801F935E`; in the disassembly `s3` is the victim and `s4` the creature.

| Arm | Writes |
|---|---|
| 4 (pass) | Saves the victim's pose and facing and places it on the stage origin |
| 5 (pass) | Stores `0x801F935E = trunc(victim[+0x3E] * 4 / 3)` and shows the creature at `(0, drop - 0x1000, -0x2000)` |
| 6 | Flies the creature on an arc (`sin((w << 11) / 160) - 0x1000` up, `(w << 14) / 160 - 0x2000` out) while `w <= 0xA0`, the victim on it from `0x51`; its pass sets the victim `drop` under the creature and halves the victim's rate (`0x801F7338`) |
| 9 | Turns both round a circle, `z = 2 sin 8w`, `y = cos 8w - 0x1000`, the victim `drop` off it along the radius, both pitched `+0x44 = 8w`; its pass leaves them at `y = -0x800`, pitched `0xC00` into the dive |
| `0xB` | Lowers both `8 p` a pass; its pass tints both green (`+0x21C = 8`, the presentation tick's arm 8) and cuts onto the creature (focus `z = 2 drop`) |
| `0xC` (pass) | Holds both at `y = -0x2000`, removes the tint, and doubles the creature's rate `+0x21D` (`sll v1,v1,1` at `0x801F7B84`), so clip `3` runs out into clip `4` in time |
| `0xD` | Drops the victim `16 p` a pass to the ground and flies the creature on `y = trunc(15 sin 12w / 8) - 0x2000`, `z = 0x1000 - 2 drop - cos 12w`, pitch `12w + 0xC00`; the landing restores the victim's rate (`0x801F7EA4`) |
| `0xE` | Continues the creature's flight |
| `0xF` | Draws the creature off, and on its pass puts the victim back on its saved seat and facing |

**A victim that faded out.** When the cast kills its victim, the body has faded to black by arm `0xF`, and `FUN_80047430` skips the tick of a node whose colour word is zero ([frozen while hidden](../battle-actor-rendering.md)). The exit's stores reach the seat but not the node, so the dead body stays where arm `5` stood it, at `(0, 0, -170)` with yaw `0`, for the rest of the battle. RAM of a felled Zeto shows both (`World::hold_moved_black_nodes`).

Arm `0xF` also runs the target-size framing `FUN_801F0348` on every pass (`jal` at `0x801F805C`) before its shot reads `ctx[+0x6D0]` and frames the victim's display pair. The pitch is `BattleActor::render_pitch`, composed by both hosts as `Rx(-pitch)` outside the facing (the frame flip conjugates it).

<a id="barras-sky"></a>

## Barra's sky

From arm 7 on, the sky behind Barra scrolls. Arm 6's pass starts the colour wash in scanline mode `1` (`0x801F73D0..0x801F7400`, height `8`, no wobble, alpha `0x80`), so the sky is the uploaded page resampled line by line from an origin that moves. The tick keeps two words, `u` at `0x801F9360` and `v` at `0x801F9362`, which arm 0 zeroes and the arms move with `p`:

| Arm | Every pass | On the pass |
|---:|---|---|
| 7 | `v += 4p`, `u -= p` (`0x801F7484..0x801F74A8`) | |
| 8 | `u -= p` (`0x801F75A0`) | `v = 0x2000`, `u -= 0x6000` (`0x801F7650..0x801F7664`) |
| 9 | `v -= 4p` (`0x801F76A8..0x801F76BC`) | |
| `0xA` | `v -= 2p` (`0x801F7800..0x801F7818`) | |
| `0xB` | `v -= p` (`0x801F78B0..0x801F78BC`) | `v = 0`, `u -= 0x6000` (`0x801F793C..0x801F794C`) |
| `0xC` | `v += 8p` while the wash alpha it ramps down lasts (`0x801F7AEC..0x801F7AFC`) | |

The tick epilogue (`0x801F8230..0x801F82A0`) stores `u >> 8` as the wash's start `u` `ctx[+0x285]` and `v >> 8`, clamped to `0..=0x20`, as its start row `ctx[+0x286]` on every busy pass, and the Done arm stores both `0`. The words are register arithmetic the presentation decode cannot fold, so the port carries them by hand (`cast_module_camera::barra_backdrop_scroll`). Drawn from `(0, 0)` throughout, the sky would not move, and arms 7 to `0xB` of the Gobu Gobu film (`0x8F`) read `.75` to `.92` on retail's steps; with the scroll they read `.97` to `1.00`.

Each arm slides the words by the whole pass's `p` ahead of its gate, so the pass that leaves an arm slides too, by its full step. Arm 7's word counts `256` vsyncs down and its last pass overshoots: a watch on the two words (`--watch 0x801F9360..0x801F9363` on the Gobu Gobu film) reads `u = 0xF7F8` on arm 7's last store, `257` vsyncs of slide, and `0xF7D8` on arm 8's first. The port ticks the slide a vsync at a time and gives the tick the gate opens on the pass's rest (`World::apply_barra_writes`, `ModuleCountdown`). Stopped on that tick, the origin stood eight units short and crossed each byte a pass late on a third of its crossings, one frame of sky a 5-bit step off each time (`s8F` `exact` `.9966`, `.9997` with the rest). Grade `disassembly` + `capture`.

## Barra's drive seek and climb

Barra seeks the drive on arm 1's way out, and arm 2 waits for it. Arm 1 climbs TR y to `0x800` over some hundred and thirty passes (`slti` at `0x801F6CF8`), then tests the side-band stage `ctx[+0x276]` and seeks (`jal 0x8003EAE4` at `0x801F6D5C`). Arm 2 polls the read (`jal 0x8003F2B8` at `0x801F6D7C`) before it creates its three records; a `0x8F` recording holds arm 2 four frames. The port issues the seek on the pass that leaves arm 1 (`World::module_seek_on_arm_exit`, as PROT 0905's).

Issued as arm 1 opens, as for a module whose seek arm opens on the call, the poll would never hold, and every seat would be four passes and four `rand()` words short of retail's from arm 2 on. With the right pass the `0x8F` film holds retail's words to the end of the cast on retail's steps. Grade `disassembly` + `capture`.

The climb's gate reads the TR y global itself (`lw a1,0x4(0x800840B8)` at `0x801F6CF0`). Arm 1's first climb lands on the pass whose walker stores arm 0's one-frame cut back on its endpoint, so that climb is lost and the arm climbs `128` more times, leaving at TR y `2048` and pitch `3584`. The port's module-side copy (`ModuleCamState::tr_y`) reads the battle camera's TR y on every tick. A copy that keeps the lost climb would let the arm go a vsync early at `2040` / `3588`, an offset the rest of the cast holds. On the real word the `0x8F` film's camera holds retail's pose on every paired row. Grade `disassembly` + `capture`.

## Barra's dive parts

Barra's dive parts follow the creature's and the victim's seats, not their drawn poses. Arm `0xB` creates five records at `z = -2 * word` (`0x801F7998..0x801F79B8`), and the word is the creature seat's own `z`, which arm 6 walked back by it. A `--retail-parts` recording holds the five, and the streak rings that the fifth's stager creates through arm `0xC`, at the seat's `456`, where the display pair, carried ahead by the flying clip's root, reads `503`. Read off the pair, every streak of the dive would be `47` units off retail's, around a camera that is among them (arm `0xC` `.961` on retail's steps, `1.000` on the seat).

The first four of those records fall with the victim. They are kept in the handle block `0x801F932C`, and arm `0xC`'s pass and every pass of arm `0xD` copy the victim's position trio `+0x34..+0x3B` over each (`lwl` / `lwr` off the victim, `swl` / `swr` to the handle's `+0x14`, `0x801F7BA0..0x801F7C30` and `0x801F7D34..0x801F7DC4`). The cone falls from `-8192` and ends round the victim on the floor. Left on their first position the four would hang in the sky over the creature (`World::barra_dive_parts_on_victim`; on the victim, arms `0xD` to `0xF` read `1.000`, `.990` and `.999`). Grade `disassembly` + `capture`.

**Stage byte.** The module's stage byte `ctx[+0x278]` is ported by hand too (`cast_module_camera::barra_stage_byte`): `2` on the passes of arms 2, 4 and `0xC`, `3` on arm 3's, and `3` in arm 6 only on the passes whose arc word has reached `0xA1` (`slti` at `0x801F7100`, the store at `0x801F71F4`). Applied at arm 6's entry, as a decoded store is, it would remove the dimmed ground that retail keeps through the first half of the arc.

**Clouds.** The white pulses over arm 7 are clouds flying at the camera, one every four passes. The emitter `0x801F8B18` calls stager arm 1 once a pass (`SLOT_B_HOOK` then `WAIT 1`), and arm 1 creates one of four records `0x801F8B40` / `0x801F8B78` / `0x801F8BB0` / `0x801F8BE8` by the module word `0x801F9364`, stepping it `(w + 1) & 3` (`0x801F83DC..0x801F848C`). The four are one record but for their texture band: each draws a quarter of the cloud page (`v` `0..63`, `64..127`, `128..191`, `192..255`) as a `0x800`-wide sprite flying at the lens for `31` vsyncs. The frame whitens as a sprite of the cycle reaches the lens, so a pulse lasts twelve vsyncs at step `3` and sixteen at `4`, and is irregular because retail's arm-7 frames run a mix of the two.

The pulses follow the frame step and not the `rand()` stream, since their phase is the pass count since arm 6's pass created the emitter. On the engine's own steps they drift a frame or two off retail's and arm 7 reads `.75`; on `--retail-steps` they match pair for pair and it reads `.995`.

<a id="the-victims-display-pair"></a>

## The victim's display pair

A few summon shots focus on the victim's drawn position rather than its ground position. They read the display pair `+0x3C` / `+0x40`, the live pair plus the pose's facing-rotated centroid, where the walks and headings read the live pair `+0x34` / `+0x38`: Barra's arm `0xF` (`0x801F8068`), Aluru's damage-path framing of arms `0x13` / `0x14` (`0x801F873C`, `0x801F87D4`), Swordie's arm 9 and settle arm (`0x801F7980`, `0x801F7A9C`), and Zenoir's arms 9 and 10 (`0x801F7874`, `0x801F7984`; arm 10 also places the creature on the pair).

The two differ when a clip carries the body off its seat. Barra's knocked-down victim is about `370` units from its live pair in arm `0xF`, and framed on the live pair the camera would be inside the body: the arm reads `.630` on the Gobu Gobu film that way, `.941` on the display pair. The directors take the pair as `ModuleCamState::victim_body`, which the host feeds every summon director as it does the capture directors. Grade `disassembly` + `capture`.
