# Settled threads: Battle - Summon films, arm by arm

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [battle area's pages](../battle.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

This page collects questions that came up when recordings of summons and enemy casts were compared
with the port, spell by spell. The code of one spell is a *module*, a code overlay loaded into
memory area "slot B". It steps through numbered phases called *arms*, and the module or its
*stager* creates the visible *parts*. A film is named by its spell id (`0x82`, or `s83` for
`0x83`), and its *score* is the share of matching pixels (`1.000` = all). A run "on retail's
steps" (`--retail-steps`) uses the frame lengths of the recording; `--retail-parts` records the
position of every part. A *lane* is one colour component of a colour word. A *seat* is a fighter's
place in the battle (0..2 party, 3 and up enemies, 7 the summoned creature).

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [Seru-magic summon visual (e.g. Tail Fire)](#seru-magic-summon-visual-eg-tail-fire)
- [Monster steal item (Evil God Icon)](#monster-steal-item-evil-god-icon)
- [Terra slot-3 / story-flag overlap](#terra-slot-3--story-flag-overlap)
- [A scatter's density and Mushura's late rampage hit](#a-scatters-density-and-mushuras-late-rampage-hit)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| Why does the creature stay at animation cursor `0` for 256 vsyncs in `chitei2_cort_pre_mystic_circle`? | resolved (its animation rate is `0`) | `disassembly` + `capture` | The recording uses Evil Seru Magic (`0xAD`) and not Mystic Circle, which has no creature. Arm 10 of PROT 0966 stores `+0x21D = 0` after the creature is installed (`0x801F7140`), so Juggernaut's animation does not advance until arm 11 stores `8` (`0x801F73E0`). The port already does both ([cast port](../../../subsystems/cast-module/port.md)). |
| Why was a whole body one colour step off in films `s83`, `s86` and `s99`? | resolved (three separate rules were missing) | `disassembly` + `capture` | Arm 1 of Vera's module stores `0x20080200` on the victim (`0x801F6DA0`). The renderer of the shatter effect has only one set of drawing routines, so bit 26 does not make its pieces flat. The renderer that works through a table applies the depth colour to each corner (`0x80027654..0x800277D0`) before it clips (`0x80027878`), so a clipped point is rounded down between colours that already include it. [Films](../../../subsystems/cast-module/notes-seru-films.md) |
| What is the dark area over the sky in the close-up of Koru's Blade Breath? | resolved (a floor tile that is completely behind the camera) | `disassembly` + `capture` | `FUN_801D02C0`, which draws the floor, does not test `OTZ`, so the corners of the tile reach the GPU at the limits of the GTE. The tile is more than `511` rows high. The console skips such a primitive and PCSX-Redux draws it. The tiles overlap there in the order in which they were added. [Background](../../../subsystems/battle-stage-camera/background.md#a-tile-behind-the-eye) |
| Why was one row of the floor a step too bright in arms 4 and 7 of film `0x9C`? | resolved (the port stopped increasing the depth fade at the far limit) | `disassembly` + `capture` | The far limit tests one point of a cell, and the far corners of a cell that is kept can be up to one cell deeper. Retail does not limit its `SZ >> 2` weight there, so the corners of the row at the horizon are `0x28` where the port had `0x2A`. The way the emulator draws edges was not the cause. [Background](../../../subsystems/battle-stage-camera/background.md) |
| Why does Nova's creature appear bright and Orb's black? | resolved (some modules store a colour at `+0x04` after the creature is installed, others do not) | `disassembly` + `capture` | The code that installs the creature leaves its colour word white. Nova's arm stores nothing over it, so the tint fades to normal. Arm 3 of Orb stores zero (`sw zero,0x4(s4)` at `0x801F70E0`), and arms 2 and 3 of Swordie the neutral `0x20080200` (`0x801F6E58`, `0x801F6EB4`). [Films](../../../subsystems/cast-module/notes-seru-films.md#arms-settled-by-their-packets) |
| Why is the last burst of Kiss of Death not visible? | resolved (arm 2 stops it in the pass in which it creates it) | `disassembly` + `capture` | Arm 2 creates the burst before its test (`0x801F8AB8`) and then goes through the list of parts to stop them (`0x801F8B14..0x801F8B60`), including the new one. [Kiss of Death](../../../subsystems/cast-module/notes-enemy-casts.md) |
| Why was the camera cut in arm `0xC` of Terra's cast four TR y units off retail's? | resolved (the middle of the enemy row must be read in the pass of the cut) | `disassembly` + `capture` | Arm `0xC` of PROT 0933 adds up `-(+0x3E)` over the living monsters, shifts by two and divides by their number, between its test and the cut (`0x801F7C70..0x801F7DA4`). Arm 26 of PROT 0931 does the same (`0x801F80C8..0x801F812C`). The port read the mean one tick late (`4172` for `4176`). With the mean read before the camera code runs, the camera of `s9F` equals retail's in every vsync. [Open-threads write-up](../../../subsystems/battle-stage-camera/camera-film-notes.md). |
| Does the spear in Kemaro's cast leave the creature's jaws a pass before retail's? | resolved (no; in both games spear and ring move in the same pass) | `disassembly` + `capture` | Arm 13 starts both the movement of the spear and the ring and cross by the value of the counter at the start of the pass (`0x801F7C2C..0x801F7D38`). A `--retail-parts` recording of the `0x90` film (`captures/film-retail/_w84-s5/s90_parts`) and the engine's `LEGAIA_DIAG_CAST_PARTS` with retail's steps and words agree: the spear first moves in the pass that creates the ring (retail vsync `2293`, engine tick `2201`). Arm 13 scores `1.000` and the film `.9997` strict. |
| Why was the camera focus in Zenoir's arm 8 off by one and four units? | resolved (the last frame of the creature's clip blends toward the next clip) | `disassembly` + `capture` | When the creature is installed, `FUN_80054CB0` copies the record's `+0x0C` into the HP word of seat 7. The animation decoder therefore blends toward a waiting clip (`0x80049AAC`), and the last pass of clip 1 is mixed with the first frame of clip 2. Arm 7 cuts to the body position `(254, -2266)`. The `0x86` film scores `.9984` ([the HP word](../../../subsystems/cast-module/damage-draws.md#the-creatures-hp-word-opens-its-last-frames-blend)). |
| Why were the animations of Freed and Gizam off by a quarter of a keyframe and by one pass? | resolved (the pass in which the creature appears, and the pass in which its colour word is stored) | `disassembly` + `capture` | The creature of PROT 0912 has no animation node until arm 2 has seen its data loaded. In PROT 0906 the stager's arm 1 is called before the last pass is drawn, and that draw stores the node's colour word, which the next tick reads. When arm 4 of PROT 0917 hides Barra, it clears that word itself (`sw zero,0x74(v1)` at `0x801F6F20`), so the tick stops in the same pass. Arm 10 of the `0x8A` film scores `.9999` and the `0x84` film `.9989` ([seat arms](../../../subsystems/cast-module/port.md), [Gizam](../../../subsystems/cast-module/notes-seru.md#prot-0906-gizam)). |
| Does a body still move with its animation in the pass in which it is hidden? | resolved (yes; the test that skips it reads the colour word from the last draw) | `disassembly` + `capture` | If the colour is zero, the whole animation tick is skipped, including the movement (`0x800474E0`), but the test uses the word stored by the last draw. Aluru moves from `-3051` to `-3075` in the pass in which arm `0x11` of PROT 0916 hides it ([the skip](../../../subsystems/battle-actor-rendering.md)). |
| Why did the port show a creature coming down at the end of arm 5 of Meta's cast? | resolved (arm 4 turns on a clipping plane for the creature that the port did not have) | `disassembly` + `capture` | Arm 4 sets `+0x42 = 2` on the node and uses row 1 of the object effects, `[-0x400, 0, 0, -0x1E0, 0x7FFF]` (`0x801F6F00..0x801F6F2C`), in a coordinate space with the node's `0x1800` scale (`0x801F6EF8`). Arm 5 changes to the floor row and arm 9 clears it. With this clipping, arm 5 scores `.993` on retail's steps. |
| Why are no lightning bolts visible in the first arm-8 frame of Ozma's cast? | resolved (they are sorted behind the shell) | `capture` | The last pass of arm 7 creates its ring before the camera cut, through arm 7's view. `FUN_801E1D98` adds each ribbon to the ordering table at the depth of its anchor, `342..=570`, which is behind the shell's `174..=455`. With the ribbons sorted by that depth, arms 7 and 8 score `.983` / `.977` ([the ribbon's link](../../../subsystems/renderer-port/link-order.md#the-battle-sorts-by-each-primitives-link)). |
| Why is the sphere in arm 17 of Mule's cast drawn at a ninth of its scale? | resolved (a multiplication by 6 overflows a halfword) | `disassembly` + `capture` | Arm 17 creates five records on the camera focus and uses the global TR z `9830` as their scale (`0x801F8548..0x801F85D4`). `FUN_8001CF50` scales the node's matrix by `0x6000` with `ScaleMatrix`, which keeps only the low halfword, so `14.4` is drawn as `-1.6` ([the halfword lanes](../../../subsystems/renderer/view-matrix.md#camera-relative-nodes-fun_8001cf50)). |
| Why does Theeder's creature come down white and then turn blue? | resolved (arm 4 selects the blue tint but stores no colour, so the tint starts from the white left by the installation) | `disassembly` + `capture` | After the creature is installed, arm 4 stores `+0x21C = 4` (`sb v0,0x21c(s4)` at `0x801F6ED0`) and no colour word. A store watch on seat 7 reads `0x3FCF3FCF` in the pass that places it, and in each step-`4` pass after it red and green fall by `0x40`. The end of arm 5 stores `0` again (`0x801F70A4`). With this in the port, arm 5 of `0x82` scores `.999` on `--retail-steps`. [PROT 0904](../../../subsystems/cast-module/notes-seru.md#prot-0904-theeder) |
| What is in the buffer of Theeder's light trail when the sweep starts? | resolved (the resting position of the tip, because the end of arm 11 calls the drawing routine once) | `disassembly` + `capture` | The end of arm 11 calls `FUN_801F8634`, which draws the trail, with the tip at rest (`0x801F792C`). It finds the count `0`, draws only the core and leaves the count at `1`, so the first pass of arm 12 draws one pair against the resting position. When the trail is pulled in, the routine draws the count with which the pass starts and lowers it after the loop (`0x801F8BD4..0x801F8EA0`). [PROT 0904](../../../subsystems/cast-module/notes-seru.md#prot-0904-theeder) |
| Through which camera view are the beam, the prongs and the trail of Theeder's cast drawn? | resolved (that of the previous pass, because the module runs before the camera is updated) | `disassembly` + `capture` | All four routines project with `FUN_800195A8` inside the module's tick, when the GTE still has the matrix of the previous pass. The end of a prong is `1 + w` pixels thick, `w = (0x100 - z) >> 5` (`0x801F823C..0x801F8280`), and it is sorted at the average depth of its two ends (`0x801F8340..0x801F8384`). On `--retail-steps` the `0x82` film scores `.998`: arm 9 `1.000`, arm 12 `.988`, arm 13 `.991`. The first frame of arm 12 is still [open](../../../subsystems/cast-module/notes-seru-films.md). [PROT 0904](../../../subsystems/cast-module/notes-seru.md#prot-0904-theeder) |
| Which random numbers choose the pictures of Theeder's prongs? | resolved (the game's only `rand()` sequence: two words a prong, four prongs a pass) | `disassembly` + `capture` | `FUN_801F815C` takes `rand() & 3` for the picture and a second word that it does not use (`jal 0x80056798` at `0x801F8304` and `0x801F8310`), once per prong, after the countdown and test of arm 9 (`0x801F73E0..0x801F73F4`). The `0x82` recording uses five words a frame in arm 9: one of the frame driver and these four. The creature also gives off sparks from the pass in which it appears: arm 4 stores the selector `+0x21F = 2` (`0x801F6EDC`), and the recording uses the words of two sparks in the frame that leaves arm 4. [PROT 0904](../../../subsystems/cast-module/notes-seru.md#prot-0904-theeder) |
| At which angle are the discs of Mushura's trail drawn? | resolved (at all three angles of the creature, so each disc keeps the tilt of its pass) | `disassembly` + `capture` | In each pass of the chase the creature is tilted and a disc is created with its angles (`sh v0,0x48(s4)` at `0x801F7D10`, then `addiu a1,s4,0x44` / `jal 0x80021B04` at `0x801F7D68..0x801F7D74`; `a1` points at the angles `+0x44..+0x48`). In a `--retail-parts` recording each disc has `+0x28 = 0x100` or `0xF00` during the turns. On retail's steps arm `0xC` of `0x8D` scores `.998` and arm `0xD` `.997`. [cast module](../../../subsystems/cast-module/notes-summon-holds.md#prot-0918-0922-and-0927-directors) |
| When does Barra's module start its disc seek? | resolved (in the pass that leaves arm 1, after the camera has risen) | `disassembly` + `capture` | Arm 1 raises TR y to `0x800` (`slti` at `0x801F6CF8`), then tests the state of the disc loader `ctx[+0x276]` and starts the seek (`jal 0x8003EAE4` at `0x801F6D5C`). Arm 2 waits for the read (`jal 0x8003F2B8` at `0x801F6D7C`) before it creates its three records. In a `0x8F` recording arm 2 lasts four frames. With the seek at this point, the `0x8F` film uses the same `rand()` words as retail to the end of the cast on retail's steps. [cast module](../../../subsystems/cast-module/notes-summon-holds.md#prot-0918-0922-and-0927-directors) |
| Where are the parts of Barra's dive? | resolved (at the creature's depth; the first four then follow the victim) | `disassembly` + `capture` | Arm `0xB` creates five records at `z = -2 * word` (`0x801F7998..0x801F79B8`), where the word is the `z` of the creature. A `--retail-parts` recording has them at the creature's `456`, while its drawn position is `503`. The first four are listed at `0x801F932C`, and arm `0xC` and every pass of arm `0xD` copy the victim's position to each of them (`0x801F7BA0..0x801F7C30`, `0x801F7D34..0x801F7DC4`). On retail's steps the `0x8F` film scores `.999`. [cast module](../../../subsystems/cast-module/notes-summon-holds.md#prot-0918-0922-and-0927-directors) |
| At which position is the ball created that Viguro charges? | resolved (at the drawn position of the creature, not at its base position) | `disassembly` + `capture` | Arm 7 passes `a0 = creature + 0x3C` (`0x801F6F6C`). A `--retail-parts` recording has the ball at `(-3, -269, 386)`, the middle of the body, while the base position is `(0, 0, 492)`. On retail's steps arms 8 and 9 of `0x87` score `1.000`. [PROT 0909](../../../subsystems/cast-module/notes-seru-late.md#prot-0909-viguro) |
| Why is the victim of Nova's cast no longer red after the creature lands? | resolved (arm `0x13` ends the tint in the pass of the landing) | `disassembly` + `capture` | `sb zero,0x21c(s2)` at `0x801F83B8`, before the `+0x16E & 4` test and the damage roll, ends the red tint that arm `0x0F` started. The colour returns to normal during the knockdown. The code for the idle of a dead fighter needs tint state `0` and then fades out a dead victim. [Arm holds](../../../subsystems/cast-module/notes-seru-late.md#prot-09110913-arm-holds) |
| Why did arms 5 and 6 of Mule's cast score low in every film? | resolved (the port created the second group of bubbles one frame late) | `capture` | The end of arm 4 creates the bubble source `0x801F9194`. It calls stager arm 1 when it is created and again on each later step, which gives two groups of twenty-four in its first frame and one a frame for the next two. With the second group in the first frame, arms 5 and 6 score `1.000` and `.998`. [cast module](../../../subsystems/cast-module/notes-summon-holds.md#prot-0918-0922-and-0927-directors) |
| Can Zenoir's creature step right over the range in which it stops at a small victim? | resolved (no; the range includes the size of the creature) | `disassembly` + `capture` | `FUN_8004E2F0(7, victim)` reads the size of slot 7 from `0x801C9348[4]`, the record that `FUN_801F19EC` installs (Zenoir `30`, Gimard `18`), and adds that of the victim: `(30 + 14) * 3 / 5 = 26` for a Theeder, in range under `416`. Forced battles on `battle_jou_theeder_v3_strike` against all three Theeders, and one moved between two steps, give `1254`, `744`, `0`, so arm 8 always ends. [Stepping over the victim](../../../subsystems/cast-module/notes-seru-late.md#prot-0908-zenoir) |
| Why does Aluru's creature move backwards in arms 15..18? | resolved (arm 14 stores a movement speed in the clip that is running) | `disassembly` + `capture` | Arm 14 of PROT 0916 writes `-16` into the entry of the creature's running clip (`sh v0,0xc(v1)` at `0x801F79A8`). A negative speed moves the body in every pass without a range test. A `--watch` on the creature's `+0x38` sees the store in the animation tick (`0x80047DC0`): `-24` per step-`3` pass, `z` from `-2307` to `-3075`. Port: `World::apply_aluru_seat_writes`. This is described in full in [cast-module](../../../subsystems/cast-module/notes-summon-holds.md#prot-0916-aluru). |
| Why was the port's camera in `battle_vell_nighto_49_strike`, run without a window, `51` yaw units short of retail's? | resolved (the difference can no longer be reproduced; two units are left) | `capture` | Under `LEGAIA_RC_CAM_TRACE` the yaw counter starts at `588`, as in retail, and the heading of the strike gives the target `2805` against retail's endpoint `2803`. The camera move aligned on it gives retail's live `2794`, and the camera scores `1.000`. Nighto still faces `1911` against retail's `1930`, which the rule for the strike heading turns into those two units. [retail-compare](../../../tooling/retail-compare.md#battle-states) |
| Do the hit sparks in `battle_vell_nighto_49_strike` disappear sooner in the engine than in retail? | resolved (no; a new spark shows frame `0` in the pass that creates it) | `disassembly` + `capture` | The loop over the parts reads `next` before it ticks a part, and new parts are added at the end. The twelve sparks that op `0x17` of the last part creates are therefore not reached in that pass. They are drawn with frame `0` at the parent's position and tick one pass later. The two extra passes in retail's list draw nothing (`0x80022BB4`). A `--retail-parts` film and the engine's `fxparts.csv` agree in every pass. [functions/battle.md](../../functions/battle.md#801f30c4) |
| Why did the yaw counter run slow from `0x20` on in the film of `battle_vell_nighto_49_strike`? | resolved (the frame becomes expensive to draw, and retail then uses a longer step) | `capture` | The probe's `cost` column rises from `392` to `579` when the two after-images of the special attack (`+36` each) and the sparks of the four hits (about `2` a part) appear. Retail's step goes from `2` to `3`, and `ctx[+0x6DA]` rises by `4` a pass. The engine adds both costs (`World::battle_frame_load_cost`) and reaches step `3` there: the film scores `.728` against `.729` on retail's own steps. [draw load](../../../subsystems/battle-stage-camera/frame-cost-gpu.md#a-frames-draw-load). |
| Why did the white in arm 19 of Aluru's cast seem to rise twice as fast as in retail? | resolved (the colour over the screen ended too early; no fade speed is wrong) | `disassembly` + `capture` | Arms `0x12` and `0x13` share the code that removes the fade in `ctx[+0x102C]` and starts the fall from white. It runs only when `word > 3 * scalar << 6` (`0x801F86AC`), not in the first pass of the arm, where it would show the night stage too early. With the kill decided by retail's random word (`--rand-at 0x34:0`), arm 19 follows retail. [cast-module.md](../../../subsystems/cast-module/notes-summon-holds.md#prot-0916-aluru) |
| Why did the engine show lightning after Aluru's blast? | resolved (it created sparks on a hidden body) | `disassembly` + `capture` | They were sparks of effect `0x10` from the dead victim, which keeps the `+0x21F = 2` of arm `0x12` (`0x801F8684`) after it has been hidden. Retail creates these sparks while it decodes the pose. Only `FUN_80048A08` does that, and the draw tick `FUN_800480D8` calls it only for a body that is drawn (`0x800482E0` / `0x800482F8`). The port now uses the same decision, and the film shows no lightning. [battle-action-helpers.md](../../../subsystems/battle-action-helpers.md#the-burning-body-emitter-at-the-tail-of-fun_8004998c) |
| Why do the sound cues of Aluru's and Nighto's casts score only `.33` and `.40`? | resolved (the random number that decides the kill differs, not the cues) | `capture` | Both casts decide in arm 0 whether they kill. Retail's word gives Nighto `22235 % 8 = 3`, no kill, and the engine's `30808 % 8 = 0`, a kill, whose death animation plays the extra cues. For Aluru it is the other way round, and with `--rand-at 0x34:0` the engine kills as retail does and the cue score is `1.00`. Nighto's number is drawn later in that tick, where this option does not reach. |
| Why was the camera yaw of Vera's and Spoon's shots `34` off retail's? | resolved (the test started from a wrong facing; the cast is right) | `capture` | These arms use `0x800 - caster +0x46`. A cast on a group does not turn the caster, so the shot uses the facing `34` left by the fight. The test of cast sequences started with `0`. Starting with `34` gives yaw `2014` in both games and does not change the scores of the two casts. |
| Why did Zenoir's first hit play the cues `0x200`, `0x16`, `0x16`? | resolved (the port started the wrong reaction for the first hit) | `disassembly` + `capture` | The hit in arm 8 starts the reaction `+0x1EF`, or else `+0x1F0`, and has no case for a knockdown (`0x801F77B4..0x801F77D4`). The code shared by other casts does, and uses the knockdown for a monster that can get up. Retail's recording shows clip `2`. Then `sb zero,0x1da` in arm 9 leaves its cue `0x21C`. |
| What starts a steal during battle in retail? | resolved (the blow that kills, once per strike chain) | `disassembly` + `capture` | Neither a command nor an ordinary hit does. The code for spoils in `FUN_8004AD80` (`0x8004B29C..0x8004B65C`) runs when the knockdown animation of a monster ends at HP 0. It sets the mark `ctx[+0x27]` at `0x8004B3E4` **before** it tests who killed, so the first kill of an action uses up its attempt. The battle code clears the mark at the end of every strike chain (`sb zero, 0x16(s5)` at `0x801E3A84`, `s5 = ctx + 0x11`). The conditions, the chance (doubled by Items Up), the caption and the two readers of the table are on [`steal-table.md`](../../../formats/steal-table.md). |
| Which random decisions does PROT 0907 (Nighto) make? | resolved (one for the kill and one for resisting; for a boss the resistance is certain) | `disassembly` + `capture` | `0x801F8534` is `rand() % 8`: zero kills, anything else confuses. `0x801F853C` is `rand() % (0x13 - level) >= 9` for resisting. The target resists **always** when `ctx[+0x287]` is not zero *and* `0x801C9348[seat-3][+0x20]` in the monster's record is set (`0x801F6BF0..0x801F6C24`). Character index 3 alone also resists on `rand() % 3 == 0`. Gaza 2 shows this in a running game: `ctx[+0x287] = 4`, record `+0x20 = 1`, no effect on the boss. |
| What does the enemy spell Steal (`0x51` in PROT 0941) take? | resolved (an item from the bag, or one from the steal table; no damage) | `disassembly` | From a party member it picks random slots of the bag at `0x80085958` (`rand() % 0x100`, up to `0x400` tries) until one is valid. The slot must be at least `*(0x8007B5EA)` while `DAT_8007BD10[1] == 4`, which means that **seat 1 is character 4**, when the bag is divided (`lbu v1, 1($s5)` at `0x801F77E8`, `$s5` = `0x8007BD10` from `0x801F77B0`; it is not a `ctx` field). Then it calls `FUN_80042310(id, 1)`. From a monster it takes `rand() % 100` against `0x80077828 + id*2`, the table of the player's Steal. The stolen id is stored at `0x801C8FE0 + (seat-3)*4`, the pointer to the message at `0x800774AC`. |
| What moves in arm 12 of PROT 0904 (Theeder)? | resolved (an **angle**, not a radius) | `disassembly` | `ctx[+0x6D8]` grows by `frame_delta * 8`, and the arm ends when it passes `0x1000`, a full 12-bit turn. So the direction of a cone of `±0x30` turns; no ring grows. Seats `3..=6` are tested by their bearing (`FUN_80019B28`). A seat is skipped while `(|d| - 0x30) < 0xFB1` unsigned, which accepts both ends of the circle, and `+0x1D9` prevents a second hit when the cone comes round. Read at `0x801F7AC8..0x801F7AF0` (the addition), `0x801F7EF0` (`slti 0x1000`), `0x801F7E80..0x801F7E88` (seats) and `0x801F7CF0..0x801F7D14` (the two tests). Port `engine-cast::seru_magic_ticks`. |
| Why were arms 6 and 7 of Jedo's cast too dark? | resolved (the random sequence was one word off, because of the pass in which the disc loader advances) | `disassembly` + `capture` | The positions of the dark sparks in front of the creature come from `rand()`, and how far the sequence has advanced depends on the pass after the seek in arm 2. `FUN_801F12D0` lowers `ctx[+0x276]` after the action code has run, so it is the next pass that waits in `CdlSetloc` (`0x801F6D2C`), and not a later step of the same pass. Recordings of `0x9A`, `0x9C`, `0x9D` and `0xA0` all follow this rule, and with it arms 6 and 7 score `1.000` on retail's steps ([the side-band token](../../../subsystems/cast-module/cast-voice.md#the-side-band-token)). |
| Why did arm 10 of Terra's cast score low on retail's steps? | resolved (the shadows of the shrunk enemies were drawn at full size) | `disassembly` + `capture` | Arm 0 of PROT 0933 sets the enemies to `+0x72 = 0x800` and halves `+0x58` of each (`0x801F6C38..0x801F6C68`). `FUN_80048A08` draws the shadow through the scaled matrix of the body (`0x80048AF4`, `0x80049084..0x800490AC`), so the victim's shadow is a quarter of its size: about `20` pixels across in a retail ordering table of an arm-10 frame. With the scale applied, arm 10 of the `0x9F` film scores `.999` on retail's steps ([the ground shadow](../../../subsystems/renderer/battle-actor.md#the-ground-shadow)). |
| Which items does the enemy's Steal accept, and which part of the bag does it remove them from? | resolved (a **third** test looks at the shop price, and only the active part of the bag is searched) | `disassembly` + `capture` | Besides the random number and the test that the slot is in use, the item must have a **shop price** at `+2` other than zero. The 96 ids of 256 that are quest items or can only be found are therefore safe. `FUN_80042310`, which removes the item, starts by reading `gp+0x2D2` / `gp+0x2D4`, searches only `[start, end)` and returns `0x100` if it finds nothing. A steal outside the active part therefore shows a success and removes nothing. `gp` is `0x8007B318` in the running game, so `gp[+0x2D2]` is `0x8007B5EA`. |
| Where are the messages about the result of a steal put together? | resolved (in SCUS `FUN_8004AD80`) | `disassembly` | The three `jal FUN_8003CB54` on the disc are all in `FUN_8004AD80` (`0x8004B2F8`, `0x8004B338`, `0x8004B60C`). Each follows a `FUN_8003CA78` that copies a template from `0x80077A38` / `0x80077A4C` / `0x80077A64`. `FUN_8003CB54` adds the `0xC2` escape pair. The message is shown through `FUN_801D8DE8(0x5B)`. Port `engine-battle::battle_steal`, run from `World::tick_battle_animations` ([`steal-table.md`](../../../formats/steal-table.md)). |
| How does `FUN_801F81DC`, Swordie's slash routine, work? | resolved (it runs four timers, one per slash, instead of a single hit) | `disassembly` + `capture` | Each slash has a counter at `0x801F8D9C + 4*i` that grows by `rate * speed` per call and hits when it reaches `speed << 6`. Arm 9 starts slash `i` once `ctx[+0x6D8]` passes `(i + 2) * speed * 16`. At four vsyncs per tick the timers give the measured durations (arm 7 sixty-five ticks, arm 9 twenty-five). Engine: `seru_magic_ticks::swordie_slash_step`. |
| What is drawn when a player summons a Seru (for example Tail Fire)? | resolved (the player's side; ported and in use) | `capture` | [details ↓](#seru-magic-summon-visual-eg-tail-fire) |
| Where does the item come from that is stolen with the Evil God Icon? | resolved | `capture` | [details ↓](#monster-steal-item-evil-god-icon) |
| Does Terra's character record in slot 3 overlap the story flags? | resolved | `capture` | [details ↓](#terra-slot-3--story-flag-overlap) |
| What decides when the white pulses of Barra's arm 7 appear? | resolved (the number of passes: one cloud is created per pass) | `disassembly` + `capture` | The source `0x801F8B18` calls stager arm 1 once a pass, and arm 1 creates the next of four cloud records by the word `0x801F9364` (`(w + 1) & 3`, `0x801F83DC..0x801F848C`). A pulse therefore depends on the number of passes since arm 6 created the source and not on `rand()`. On `--retail-steps` arm 7 of the Gobu Gobu film (`0x8F`) scores `.995`, with every pulse at the same place, against `.75` on the engine's own steps. In a normal run the remaining difference is the engine's sequence of step lengths ([cast module](../../../subsystems/cast-module/notes-summon-creatures.md#barras-sky)). |
| What makes Barra's arm 7 brighter every ten to twelve vsyncs? | resolved (one of the four kinds of cloud reaching the camera) | `disassembly` + `capture` | The four records `0x801F8B40..0x801F8BE8` differ only in their part of the texture, a quarter of the cloud page each, a sprite `0x800` wide that flies at the camera for `31` vsyncs. One is created per pass in turn, so the frame whitens once every four passes: twelve vsyncs at step `3`, and irregular because retail's frames in arm 7 mix steps `3` and `4`. The sky of the same arm is a separate matter: the point from which its lines are sampled, `ctx[+0x285]` / `+0x286`, moves with the words `0x801F9360` / `0x801F9362`, which the port also does ([cast module](../../../subsystems/cast-module/notes-summon-creatures.md#barras-sky)). |
| Why did the flash in Theeder's arm 11 run a step ahead when a fade first moves in the frame that creates it, and why did Gizam's arm 9 get worse with the wait in `0x32`? | resolved (neither happens any more; what is left does not come from the flash) | `capture` | In the Gobu Gobu films the brightness of the frames follows retail's through both arms. Theeder's arm 11 is within `0.6` on average (at most `3`) in a normal run and `0.4` on `--retail-steps`, and Gizam's arm 9 within `0.4` (at most `1.6`) in both. Theeder's arm scores `.916` / `.907` on the two seats; the difference is the swaying of the creature and the lines of sparks over the first frames of the flash. Gizam's scores `.97`. |
| Where do the puffs of flame in Gimard's arm 11 start? | resolved (at the creature's position in each pass of its walk, two a pass, as in retail) | `capture` | The code for a burning body creates two puffs a pass at the creature's position in that pass. On `--retail-steps` (`LEGAIA_DIAG_CAST_PARTS` against a `--pose-objects` recording) the port agrees with retail in the number of puffs (`32`), in how many exist at once (`10`), in the speed of the animation, and in the walk's cursor and position per pass. Their mean position in each quarter of the walk is within one step of the walk (`111` units) of retail's. Single puffs differ by a random offset from `rand()` ([battle-action-helpers](../../../subsystems/battle-action-helpers.md#the-burning-body-emitter-at-the-tail-of-fun_8004998c)). |
| Why did the late arms of Gimard's cast differ from retail? | resolved (the random offsets of the puffs differed; a normal run now uses the same words as retail) | `capture` | A `--watch 0x80009010` recording counts the random words of arm 10 as `48` puffs (four words each), `46` words of the walker and `24` of the frame driver, and of arm 11 as `32`, `32`, `16`, `2`. The engine uses the same `262` and `176` words. Their values are retail's only if the number of passes before them is retail's (state `0x32` `7` passes, arm 2 `64`, arm 6 `99`; [the pass counts](../../../tooling/cast-sequence-oracle/seru-set.md#the-bands-pass-count)). With those counts, a normal run ends every state and arm on retail's random word, and arms 10, 11 and 12 score `.982`, `.984` and `.975`. |
| What decides the timing and the random words of Ozma's late arms? | resolved (for arm 21 its own drawing cost; arms 23 and 25 are within retail's own variation) | `capture` | In four recordings of the `0xA0` cast, arm 21 runs `194` vsyncs at step `4` and `161` at `3`, because its newest cost falls below the threshold `0x2D1`. The table of steps per arm has a row where a recording crosses a threshold, so the engine uses retail's passes there. A part created after a frame's random words were used for drawing takes its words in its own frame ([the pass counts](../../../tooling/cast-sequence-oracle/seru-set.md#the-bands-pass-count)). |
| Do arms 23 and 25 of Ozma's cast use the same random words as retail? | resolved (as closely as two retail runs agree with each other) | `capture` | The engine uses `4162` and `8574` words, the recording of the film `4159` and `8565`, and a second recording of the same cast (`--watch 0x80009010`) `4187` and `8560`. Over arms 16..25 the two recordings use `49553` and `49569` words, the engine `49565`. The two runs of the emulator differ from each other more than the engine differs from either. |
| What moves the stars in Genocidal Cannon? | resolved (the code that draws the colour over the screen, by one whole step a pass from the pass that starts it) | `disassembly` + `capture` | A write watch on `ctx[+0x32A]` finds one writer, `FUN_801F2410` (`0x801F2488`, wrapping at `0x801F2498`), called at the end of the dispatcher once a pass, which adds `step * rate`. The end of arm 1 starts the effect with the length of the frame's step (`sb v1,0x27a(t1)` at `0x801F6CC4`) and rate `1`, so the word is `4`, `8`, `12`. The port started with one vsync and was three lines behind. Started with the step, both films equal retail's in every frame on retail's steps ([Genocidal Cannon](../../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0963-genocidal-cannon)). |
| Does the camera of the Hell's Rat's steal differ from retail's in the yaw of case 6? | resolved (no; the camera equals retail's in every vsync) | `capture` | Compared with both recordings of the steal (`captures/film-retail/_w75-s3/rat_steal` and the one in the set), pitch, yaw, translation and focus are equal in all `184` vsyncs, on the port's own steps and on retail's, and every paired frame of the film is identical. |
| Why is the sky black under the white fade in one frame of arm 28 of Evil Seru Magic? | resolved (the sphere of Cort's Mystic Shield is still at the position of his previous draw for one pass) | `disassembly` + `capture` | The first pass of arm 28 moves Cort from his hidden position `(0, -896, 1024)` back to `(0, 0, 944)` and shows him. The sphere `0x80078644` takes his drawn position `+0x3C..+0x43` before the draw that updates it, so it is still at `(5, -1100, 1036)`, and its eleven additive faces (page `0x36`) are outside the picture. Drawing retail's ordering table of that pass gives the recorded frame to the pixel. Port: `World::battle_display_trio` ([the shield](../../../subsystems/cast-module/camera.md)). |

### Seru-magic summon visual (e.g. Tail Fire)

*Status:* resolved; the player's side is ported and in use, the enemy's "Fire Tail" is described

When a player summons a Seru, the game draws the **creature of the same name from `battle_data`**
with the ordinary battle animation. The slot-B overlay of the spell is a **stager**: it creates
move-VM records and does not draw the creature. PROT 0900 has screen effects and a grid seen from
above, and does nothing during a summon. The enemy's "Fire Tail" is a single part run by the move
VM.

**Which stager belongs to which spell**

- State `0x29` of `FUN_801E295C` handles spell ids `0x81..0x8b` through `PTR_801f6734[id-0x81]`
  and `FUN_8003EC70(id-0x79)`. `FUN_8003EC70(param)` loads extraction entry `param + 0x37F`
  ([`prot.md` § In-RAM TOC](../../../formats/prot.md#in-ram-toc)), so `0x81..=0x8b` → PROT
  `903..=913` (Gimard `0x81` → 0903, spell `0x83` → 0905). The overlays share the slot-B buffer,
  each linked at `0x801F69D8` (`*DAT_80010390`).
- Capture: one state during the cast of each spell (the `gimard_summon_*` +
  `<seru>_summon_mid_cast` scenarios in `scripts/scenarios.toml`) has the id of the loaded
  overlay, `0x8007BC4C`, at exactly `spell_id - 0x79` for all eleven ids, `0x81` Gimard → 903
  through `0x8B` Nova → 913.
- Groups of stagers (`legaia_overlay_images::summon_overlay`): `PLAYER_SUMMON_STAGER_PROT`
  0903..=0913; `EVOLVED_SUMMON_STAGER_PROT` 0914..=0923 (`0x8c..=0x95`, the same
  `(id - 0x81) + 903`; 8 of 10 confirmed by capture, `0x90` / `0x91` by arithmetic);
  `HIGH_SUMMON_STAGER_PROT` 0927..=0934; `ENEMY_BOSS_STAGER_PROT` = the six stagers of Cort, 0938
  / 0940 / 0944 / 0961 / 0962 / 0966. Casts of ordinary enemies are assigned in the same way: the
  Delilas brothers → 0958 / 0959 / 0960, Zeto → 0946 (`enemy_stager_binding`).
- Entry 0907 (Nighto) starts with the ASCII title `Hell's Music` before its code. That is the
  displayed name of the attack (string `Hell's Music|Kill or confuse enemy.` in the SCUS spell
  table; a name record in `summon.dat`, like Gimard's `Burning Attack`). The entry is not shared
  with the dance minigame. The dance overlay (0980) calls the slot-B loader in no form (jal /
  tail-call / pointer-word / lui+addiu). It reaches a loader only through `FUN_80025BA0` in SCUS
  (ids 5 / 6 → the pair 0900 / 0901 with move effects), and its music is ordinary sequenced BGM.

**The records of a stager**

- A stager creates each part with `FUN_80021B04` in SCUS (`a1` = world position, `a2` = pointer to
  the record, `a3 = 0x1000`). It sets `actor[+0x48]` to the start of the record and
  `actor[+0x70] = 2` (the program counter), and `jal FUN_80023070` runs the move VM on `record+4`.
  The stagers of high summons and enemies mostly use `FUN_80050ED4` (→ `FUN_80021B04`, pool
  `DAT_801C90F0`).
- A record is `[i16 model_sel][u16 reserved][move-VM bytecode @+4]`, of variable length, passed by
  absolute pointer (`lui 0x8020 / addiu`). `FUN_80021B04` treats `model_sel` as follows. Negative
  values are nodes that only have a transform (the most common; the move VM's animation ops attach
  the mesh). `0x4000` / `0x4001` are nodes with render mode `+0x5A = 3` / `5`. All others are
  `DAT_8007C018[model_sel + gp[0x754]]`, where `gp[0x754]` is one value per battle,
  `party_count + 2` (see [Per-spell magic power](actions.md#per-spell-magic-power--multiplier)).
- PROT 0905 calls `FUN_80021B04` in 22 places for 17 part records, all without a mesh, at file
  `0x180C..0x1E00` (runtime `0x801F81E4..`). The addresses fit only link base `0x801F69D8`. With
  `0x801F0000` they would be past the end of the `0x5800` file. The parser
  `legaia_overlay_images::summon_overlay::parse` finds the calls (direct and through the pool).
  Tests with a disc: `summon_overlay_real`, `summon_overlay_block`, `enemy_stager_real`; CLI
  `asset summon-overlay`.
- **The file must be cut to its real length before parsing.** The extracted `.BIN` of a stager
  reads past the start of the next entry. Its real length is
  `(next_start_lba - start_lba) * 0x800` (`unique_content_len`), confirmed byte for byte by
  comparing saves from Cort's casts with the image in slot B. In a file that is cut, the first
  word of a record is only `-1`, a small library index or `0x4000`. In a file that is not,
  "sentinels" like `0x1000` / `0x8000` and extra mesh records appear, which are bytes of the next
  stager.
- Few records have a mesh. Gimard's stager (0903) only has transforms (every record is `-1`), so
  its draw list is rightly empty. Nighto's (`0x85` → 0907) has one mesh record.
  `summon_scene_real` uses Gimard to test the tick and Nighto to test the drawing.
- Records with render mode `0x4000` are in five stagers, all of them player casts: Palma 0928 (4),
  Mule 0929, Jedo 0931, and the evolved casts 0916 (`0x8e`, 4) and 0921 (`0x93`, 6).
- No catalogued state has a live `0x4000` node. The parts in the states of Cort's casts all have
  `-1` records (`+0x56 = 4` / `+0x5A = 2` after the move VM has changed them). The three states of
  the player casting a Sim-Seru have no live part of a stager: the stager is in slot B, but
  nothing in RAM points at any of its records. An enemy that casts a Sim-Seru creature would
  create one (`crates/parity/tests/summon_render_mode_node.rs`). The node itself was decoded from
  the code (see below).

**Part render modes (`FUN_80021DF4`)**

- `FUN_80021DF4`, the tick of a part, has six modes, chosen by `+0x5A`. `2` / `6` change a
  parameter or a colour over time. `3` (the `0x4000` node) changes the hue of a CLUT
  (`FUN_80019D50`). `4` scrolls a rectangle of VRAM in a circle (`StoreImage` / `MoveImage` /
  `LoadImage` = `0x8005842C` / `0x80058490` / `0x800583C8`). `5` (the `0x4001` node) is a
  **sound** with a position in 3D and draws nothing. `7` copies the framebuffer. All others only
  have a transform. Fields and ports: [`move-vm.md` § Part
  render-tail](../../../subsystems/move-vm.md#part-render-tail-the-0x5a-render-modes-fun_80021df4).
- Port: `engine-effects::summon::RenderMode` classifies the nodes (`from_model_sel`,
  `// PORT: FUN_80021B04`). `SummonScene::special_render_nodes` / `part_draws` use it to keep the
  sound node out of the mesh drawing (tests `render_mode_classifies_only_the_sentinel_nodes`,
  `special_render_nodes_are_split_from_the_mesh_draw_list`). `move_vm::actor_tick` decides when
  the move VM is called.
- 239 nodes with a render mode exist in the field (read from a mednafen state on the overworld).
  They can be used to check the port outside of summons.

**PROT 0900: screen effects and the grid seen from above**

- When it is loaded: file `0x0640..0x2660` is byte-identical in RAM at `0x801F7018..0x801F9038` in
  `battle_gimard_tail_fire_a` (`0x801F8000` ↔ file `0x1628`). Its functions have the same
  instructions as in the dance and Baka Fighter dumps.
- `FUN_801F811C` handles the **screen mask (iris)** and not the transform of a part. Its four
  changing values are the edges of a rectangle on the screen, and its four quads (GP0 `0x28`) are
  the black borders. Each frame interpolates again from the fixed start and stops only at
  `+0x9C == +0x9E`.
- It is kind 1 of four kinds of 2D elements (sprite with a script `FUN_801F7A9C`, mask
  `FUN_801F811C`, picture `FUN_801F849C`, letterbox `FUN_801F8A34`), which field-VM sub-ops in
  `FUN_801DE840` control (the ten ending scenes use op `0x43`): [`move-vm.md` § screen-effect
  widget family](../../../subsystems/move-vm.md#screen-effect-widget-family-prot-0900).
- Port: `engine-effects::screen_fx` (mask, sprite, picture, letterbox and the interpolation with 4
  modes `FUN_801DE4C8`; test with a disc `screen_fx_disc`).
- The stagers 0910..0915 seem to refer to these functions. In fact the addresses are part records
  for `FUN_80021B04` in their own files, which happen to be at the same addresses because all of
  them are loaded into slot B. The port of the routine is `screen_fx::MaskWidget`;
  `summon::apply_translation_update` keeps the interpolation as a slide.
- The matrix code in PROT 0900 draws the **grid seen from above**: `FUN_801F7088` and a second
  similar routine (`RotMatrixX/Y/Z` x6, GTE `MVMVA`). For each grid cell,
  `TR = R_cam * cell_pos + TR_cam` and `R = R_base * Rx(rec+8) * Ry(rec+0xa) * Rz(rec+0xc)`.
  `R_base` comes from the camera angles `_DAT_8007B790/2/4`, each of which can be left out by the
  record flags `0x80` / `0x100` / `0x200`. The model `DAT_8007C018[rec+0x10 + base@0x8007B6F8]`
  goes to `FUN_80043390`. Summons and move effects do not use this code (it is never called during
  a player's summon, see below).

**The creature of a player's summon is a battle creature**

- Calls were counted in PCSX-Redux during a Gimard "Burning Attack" cast by the player (Vahn
  alone; scenarios `gimard_summon_start` / `gimard_summon_visible` / `gimard_burning_attack`),
  over all three phases: `FUN_801F7088` = 0; move VM `FUN_80023070` = 2-3; `FUN_80021B04` = 1; the
  battle's drawing routine for actors `FUN_80048A08` = 35-64 per frame. The creature is therefore
  drawn by `FUN_80048A08` → `FUN_8004998C`, which decodes a keyframe with a rigid transform per
  object, → `FUN_80043390`, with the angles of each object combined by `RotMatrixX/Y/Z` (ported in
  `crates/engine-vm/src/anim_vm.rs`). Probes `autorun_summon_rotation.lua` +
  `autorun_summon_path_reconcile.lua`; RAM dumps in `captures/summon_rotation/`.
- Which creature it is, from the RAM of `gimard_summon_visible` in frame 0 (`8aa0...`): slot 0 of
  the actor table `DAT_801C9370` is Vahn (HP 196) casting `0x81`. Slot 3 is an enemy Gobu Gobu (HP
  76, 13 parts / ~10 actions; actor `0x8008350C`, `+0x5a = 3`, mesh table with 13 groups at
  `+0x44`, archive `0x800B2694` at `+0x4C`, `+0x88` self-ptr → `+0x8C`, 13x18 = `battle_data` id 4
  action 0). A third entity with 11 parts and 2 actions has an idle animation (`0x800BBB20`,
  11x40) that equals action 0 of `battle_data` id 10 "Gimard" byte for byte.
- Creatures of the spells `0x81..=0x8b` (by name, without the enemy variants `"$2"` / `"$3"`):
  Gimard `0x81` → 10, Theeder `0x82` → 25, Vera `0x83` → 28, Gizam `0x84` → 55, Nighto `0x85` →
  49, Zenoir `0x86` → 64, Viguro `0x87` → 74, Swordie `0x88` → 86, Orb `0x89` → 83, Freed `0x8a` →
  92, Nova `0x8b` → 95 (`legaia_engine_effects::summon::summon_creature_id`, test with a disc
  `summon_creature_map_real`).
- Creatures of the evolved spells `0x8c..=0x95`, found by their meshes: the TMD in the actor
  record of each `summon.dat` group equals a record of the archive by the longest common start,
  8-17 KB each, for all of `0x81..=0x95`. Gola Gola `0x8c` → 98, Mushura `0x8d` → 101, Aluru
  `0x8e` → 80, Barra `0x8f` → 141, Kemaro `0x90` → 144, Spoon `0x91` → 147, Slippery `0x92` → 150,
  Iota `0x93` → 153, Puera `0x94` → 156, Gilium `0x95` → 159. Table
  `legaia_actor_formats::summon_creatures::SUMMON_CREATURES`, test with a disc
  `summon_creature_tmd_map_real`.
- The high spells `0x99..=0xA0` (Juggernaut / Palma / Mule / Horn / Jedo / Meta / Terra / Ozma)
  match no record of the archive. Their creatures have a mesh of their own in the raw part slot of
  the `summon.dat` group (the same test checks that they do not match).

**Enemy "Fire Tail"**

- In the frames `battle_gimard_tail_fire_a/_b`, taken during the cast (test
  `firetail_movefx_liveness`, needs the disc and the library), slot B contains PROT 0900 (loader
  id `5`) and not a stager for the spell. A walk over the list of effect actors finds no live 2D
  element.
- The live effect is one part in the pool `DAT_801C90F0`, run by the SCUS actor tick
  `FUN_80021DF4` (→ `FUN_80023070`; set at `actor[+0xC]`). Its record (`actor[+0x48]`) is in the
  data of the battle overlay (0898) at `0x801F5xxx`, below the start of slot B. `model_sel` is
  `-1` (transform only) / `5` (a library mesh).

**Assets and the engine**

- The CLUT rows are byte-identical in the two frames, so the geometry moves and the palette does
  not cycle. The flame texture is PROT 870 (three 64x256 4bpp TIMs → battle VRAM
  `(320/384/448, 0)`, CLUT rows 474..476). The flame mesh is in PROT 871 (`etmd.dat`, a pack of 30
  TMDs) at `DAT_8007C018[26]`.
- `FUN_80020050` (SCUS) loads the flame texture: it uploads PROT entry `0x366` into VRAM twice
  through `FUN_8001fc00` (→ `FUN_8003e8a8`), into an area prepared by `FUN_80017888` /
  `FUN_8001e54c` (param `0xf000`). It runs only if `_DAT_8007b868 == 0` (which `FUN_801dbe9c` also
  reads) and does not depend on `FUN_800520F0`, which loads the battle bundle `0x367..0x36d`.
- In the engine, PROT 871 is in `World::global_tmd_pool[3..=32]`. The flame texture is uploaded
  when a battle starts, and the flame is drawn with the CLUT on row 478
  (`GIMARD_TAIL_FIRE_MODEL_INDEX = 26`).
- Drawing a summon: a cast (`spell_id` in `0x81..=0x8b`) calls `World::request_summon_spawn` from
  both places that cast spells (`World::fold_battle_event` on `BattleEvent::SpellAnimTrigger`, and
  `cast_spell_on_slots`). The player program then takes `World::take_pending_summon_spawn`, and
  `spawn_summon_creature` creates the creature (mesh, texture and animation from PROT 867), which
  is animated as follows.
- Animation of battle actors: `legaia_actor_formats::monster_archive::idle_animation` (action 0,
  the 9-byte TRS stream at `+0x8c`) → `legaia_engine_battle::battle_anim::MonsterAnimPlayer` (a
  looping cursor in 8.8 fixed point that produces a `legaia_anm::PoseFrame`) →
  `legaia_tmd::mesh::tmd_to_vram_mesh_posed_rot` (`R*v + T`, `Rz*Ry*Rx`). `enter_battle_render`
  gives each actor its clip, and `World::tick_battle_animations` advances it. Test with a disc
  `battle_anim_real` (monster 1 = 28 frames x 15 parts).
- The parts of a stager: `engine_effects::summon::SummonScene` creates one move-VM `ActorState`
  per part (PC = 2 → `record+4`) and runs it in the move VM (`World::spawn_summon` / `tick_summon`
  / `active_summon_part_draws`; `summon::summon_stager_prot_entry` maps id → entry; `G` in
  `play-window` creates Gimard's stager for debugging). All of Gimard's parts run without an
  unimplemented opcode (test with a disc `summon_scene_real`). This runs the stager's records and
  does not draw the creature.

### Monster steal item (Evil God Icon)

*Status:* resolved; the source is the static SCUS table `DAT_80077828`

What the player steals with the Evil God Icon equipped comes from a table in `SCUS_942.54`, not
from the monster's record in PROT 867.

- `DAT_80077828` (file offset `0x68028`) is indexed by the monster id, starting at 1. The entry at
  `DAT_80077828 + id*2` is a pair of bytes `[steal_chance_pct, steal_item_id]`. **The chance is
  first and the item second**, the opposite of the drop fields `[item, chance]` in the monster
  record.
- Capture: during a steal from a Skeleton (id 13) the RAM has `1e 8a` = 30% Incense, which agrees
  with the message shown. The table equals the complete published steal table (item and chance)
  for every monster id that can be identified.
- It is not in the monster record. For the 185 monster ids that exist in PROT 867 and can be
  stolen from, no offset of the decoded monster blocks (13,030,964 bytes) or of the raw `0x14000`
  slots (15,155,200 bytes) has the pair in either order (best 2/185 either way).
- For the item alone, offset `0x48` agrees for 31/185. But `0x48` is `drop_item`, and steals and
  drops use the same 39 consumables. None of the 31 also agrees on the chance at `0x49`. The best
  other offset agrees for 7/185.
- Monsters `187..190` can be stolen from according to the table but have no slot in the archive
  (PROT 867 has 194 slots of `0x14000`, 186 in use).
- Parser `legaia_game_tables::steal_table`; randomizer `legaia_patcher::steal`. The `steal` field
  in `enemies.toml` is a label for checking; the SCUS table decides.

This is described in full in [`steal-table.md`](../../../formats/steal-table.md).

### Terra slot-3 / story-flag overlap

*Status:* resolved

The character records start at `game+0x3C8` (RAM `0x80084708`), and the displayed name is at
offset `+0x2A7` of a record. `0x66F` is the position of the *name* and not the size of the header.
Terra's record needs no special treatment.

- Six RAM captures from play: the stats at `record+0x104` / `+0x11C` give the expected HP / MP of
  each character for all four slots.
- The array of four slots reaches into other data. The end of slot 3 (record offset `>= +0x2BC` =
  `game+0x12C0`) is at the same addresses as the story flags and the inventory. The fields of
  Terra that matter (name, current stats, RecordStats) are before that point. Terra is the fourth
  character in the New Game template (HP 400) but never a member of the party that is saved, so
  the overlap does no harm.
- Code: `RETAIL_CHAR_RECORD_HEADER_SIZE = 0x3C8`; `legaia_save::CharacterRecord::name()` /
  `set_name()` at `NAME_OFFSET` (`+0x2A7`). `Party::from_retail_sc_block` reads the stats of a
  real save (checked against an SC block made from a RAM dump).

### A scatter's density and Mushura's late rampage hit

Grade: capture and disassembly. This section covers two casts: how many parts a module scatters,
and when Mushura's first hit of the rampage falls.

A pass runs as many module ticks of one vsync as the frame step says (`World::module_pass`). A
call that creates parts once per pass must run only in the first of these ticks
(`CastFxState::module_pass_repeat`). If it ran in every tick, there would be a multiple of the
records. Retail has five live parts of the `0x801F8108` trail of PROT 0915 in one RAM read, and
the sparks of PROT 0957 would double at step `2`.

Mushura's first hit falls in the same frame as retail's, because arm 9 stores the direction from
the creature to its target (`jal 0x80019B28`, `sh v0,0x46(s4)` at `0x801F7578..0x801F7594`). The
chase in arm `0xC` starts in that direction, and not in the one that the spin of arm 8 left in
`+0x46`. The sound cues score `1.000`.
