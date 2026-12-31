# Battle round loop: case notes

Recordings and save states behind the rules in [`battle-round-loop.md`](../battle-round-loop.md), grouped by topic. A **film** here is a frame-by-frame PCSX-Redux recording of a save state played on to the end of its battle. "Step" is the frame step, the number of vsyncs one pass covers.

## Scripted entry captures

The Zeto capture identifies the code that writes the formation: the formation-store `ra` is in `FUN_801DA51C`'s record-copy body, while `0x8007B7FC` is not read. Poll-tier playthrough captures give the values. At battle entry `0x8007BD0C` reads the lone boss id for all three rows (`0x49` in `rikuroa`, `0x4C` then `0x4B` in `garmel`). Evidence grade: capture.

## Heal items without a numeral

Filmed heals leave the damage-number ring empty while the HP figure rolls up. The films are a Healing Berry off `battle_item_target_gaza2_retail`, and a Healing Leaf and a Healing Flower off `battle_item_window_gaza2_retail`. The Leaf's figure counts `300` up to `500`, a quarter of the remaining difference a frame, while a monster hit later in the same round pushes its `326` onto the ring.

## Load wait lengths

The three waits between the signal and the results, in vsyncs:

| Recording | Cause `0` (the stream, then phase 0's pass) | Cause `2` (the voice clip) | Cause `4` (PROT 0889) | Signal to results |
|---|---|---|---|---|
| PCSX-Redux, two vsyncs a pass, five end films | `30` | `16` or `18` | `34` | `80` or `82` |
| PCSX-Redux, three a pass, two end films | `33` | `18` and `21` | `33` | `84` and `87` |
| Mednafen, `noa_levelup_fight_pre` | `44` | `28` | `45` | `117` |
| Mednafen, `party_battle_gobu_gobu` played on by Cross taps | `44` | `28` | `45` | `117` |
| Mednafen, `rim_elm_gimard_seru_capture_before` | `44` | `26` | `44` | `114` |

**PCSX-Redux.** It answers a seek at once, so its figures are the read times. The voice wait follows the clip: Vahn's `0x12` reads `16`, his `0x14` and Gala's `0x11` `18`, and Noa's `0x12` `21` at three vsyncs a pass. The clip is the voice bank's span in `monster.snd`'s index table, and `--cd-trace` end films read it as `6`, `12`, `13` and `21` sectors for those four. Each read ends `13` vsyncs past its pass plus two for every five sectors (`victory::victory_cd_wait_vsyncs`): the first sector arrives after a seek's `12` or so, the rest at the double speed's `2.5` a vsync, and the wait ends on the first pass after it. PROT 0889's read is `50` sectors on all seven films and `33` vsyncs.

**Mednafen.** Each wait starts with a seek of `19` to `23` vsyncs (`DriveStatus` `2`) ahead of its read (`scripts/mednafen/drive-timeline.py --end-out`, frame-stepped; `--tap KP_2:24` plays a state parked on a menu to its win).

The first wait depends on where the head stands. The `0x51` band of the killing action has just read the win pose's own slot of `readef.DAT`, and the [seek-ahead selector](../battle-stage-camera/frame-cost-cd.md#an-arts-shouts-seek) then acts on the seat the round's last pick drew. With every turn spent that pick is a tie of the seven seats, so it can be an empty party seat, which has no voice file, and the head stays. `minigame_muscle_dome` and `overworld_battle_bg_angle_a` end that way: the pose's voice read starts `26` and `25` vsyncs past the signal, against `46` in the fights of the table, whose head had left for a voice file.

The port shortens the wait by the read law's difference between the two heads (`victory::victory_load_window_from`).

The same `noa_levelup_fight_pre` recording reads `119` from the `0x5A` store to the results frame's cue `0x50`, two vsyncs ahead of the signal and one behind the frame.

## Results hold and jingle

**Hold.** On `rim_elm_gimard_victory` the battle runs at two vsyncs a pass. The hold word reads `2` on the results frame (v402), `254` at v655 and `256` with the fade template loaded (`0x40` frames) at v657, and `game_mode` reads `2` at v723. The fade starts 255 vsyncs after the results frame.

**Pad.** Three recordings of that state (no input, Cross tapped every twenty vsyncs from the signal, Cross held throughout) have the same lengths on retail and on the port: results hold `256`, exit fade `66`, return load `424`. `garmel_levelup_vahn`, which has a level-up, runs the same lengths as `garmel_vahn_tornado_flame_kill`.

**Jingle.** A key-on census from `rim_elm_gimard_victory` with Vahn's cumulative EXP set one short of his threshold (`autorun_keyon_census.lua`, `LEGAIA_XP_TO_LEVEL=80084708`, `LEGAIA_TRACK=8007BD6C,8007B83C`; a RAM poke, no state saved) reads the results frame at v406 (the hold word reset to `2`). Cue `0x50` is keyed at v407 on two voices of VAB slot `11` (the reward bank, tones `0` and `1`), the victory voice on slot `7` at v428, and nothing else until mode `2` at v728.

The port queues the cue with no delay on its results frame (`FUN_8004FCC8(0x50)` at `0x8004F6E8`), through the same scheduler whose strike and enemy cues the film-cues channel scores at `0` vsyncs. The level-up cue itself is not on a film (inference, not measured on the engine side).

## Cost of the win-pose pass

Every PCSX-Redux end film shows one long pass where the win pose commits, mostly the results frame itself: the pacer's clamp `0x2BC`, step `4` on the next pass and `3` for the fifteen after it while the clamp is in the history.

The `cpudone` stamps of the `--cd-trace` end films, in hblanks, against `270` to `510` for the passes around it:

| Film | Pose | Commit pass, retail | Port |
|---|---|---|---|
| `gimard_solo` | Vahn's `0x12` | `732` | `731` |
| `garmel` | - | `875` | - |
| other films | Vahn's `0x14`, Gala's `0x11` | `913` to `943` | Gala's `931` against `926` |
| `ropeway` | Noa's `0x12` (a five-vsync frame) | `1079` | `1079` |

Breakpoints on the stream reader's entry and the commit's return from it (`0x8004BCD0`), and on the sequencer's call and return in the frame driver (`0x800470E4` / `0x800470EC`), split that pass. The reader runs `417.6` to `632.1` hblanks (`386200` instructions for Vahn's `0x12`). The sequencer spends `31` to `34` on the results frame, where an ordinary pass spends `2`; the pass that installs the party's voice banks spends `33` to `35`. That is phase 2's (`jal 0x8001E54C` at `0x8004ED68`), one pass behind the pose pick: in ten won films the frame `29` to `43` hblanks over its neighbours is the one on which the phase word goes from `2` to `4`, and the pick's own stands within `10` of them.

The port stages a priced pass on each sequencer pass. The commit's decode term (`frame_clock::me_decode_work`) is added to it at `2.275` cycles an instruction (two an instruction and one a data access, the retail interpreter's clock over every `readef.DAT` entry). The sequencer's two heavy passes carry their own work (`frame_clock::VICTORY_BANK_PASS_WORK`, `VICTORY_RESULTS_PASS_WORK`). The work the census does not count adds a vblank interrupt for each vblank edge it carries the frame past (`frame_clock::with_uncounted_work`). With these terms every won film's results hold runs retail's length.

The rate and the sequencer's terms are PCSX-Redux measurements and apply on its timing (`WorldToggles::battle_cd_timing`). On a console's and Mednafen's timing, which the play hosts use, the decode runs at `1.165` cycles an instruction and the two sequencer passes add their banks' transfers to the SPU ([the reader on the console's clock](../battle-stage-camera/frame-cost-console.md#the-me-reader-on-the-consoles-clock)). Grade `disassembly` + `capture`.

## Escape exit

**Camera.** A PCSX-Redux run of a granted flee off `battle_menu_rugi_barra_retail` (step `2`) reads TR.z `7786` after the roll's pass (`0x2000 - 64 - 342`), `406` less a pass through the wait, `0` for the four passes the yaw still turns, then `64` less a pass, and `128` on the teardown's pass.

**Teardown read.** An end film of the same flee reads the loading byte `ctx[+0xB]` set from `2` vsyncs past the signal to `192` past it, and the phase halfword held at `0x44` / `0x45` from `66`. Game mode `2` follows on the next pass, `195` vsyncs past the signal, with the screen black from the fade's end. A flee from a walked `map03` fight, at three vsyncs a pass throughout, sets the byte from `3` to `210` and leaves at `213`. Every state store of both recordings falls on the vsync the port's walk gives it (`the_teardown_staging_walks_retails_states`). The last read is `145` sectors in the first and `144` in the second. On five end films of won fights the byte is set for `179` to `191` vsyncs from six vsyncs past the results frame, inside the results hold.

## Win-pose pick

**Pose seat.** The three-member `noa_levelup_banner` capture reads `ctx[+0x13] == 0` with seat 0 carrying the staged pose: Vahn finished that fight. `battle_jou_gala_finisher_results_retail` and `battle_jou_noa_finisher_hold_retail` read `2` and `1` on wins Gala and Noa finished, each posing.

**Draw order.** A retail Muscle Dome leg enters `0x5A`, holds sixteen passes, and stores its pose at `gp+0xA4C` on the seventeenth (capture). Picking when the signal rises draws the pick sixteen words early and gives pose `0x11` where retail posed `0x14`.

**Landing pass.** End films read the request down on the pass `28` vsyncs past the signal and the pose stored at `30` at two vsyncs a pass, and down at `30` and stored at `33` at three. The archive lands between `27` and `28` vsyncs in, and the pick waits for the next pass. Testing the hold's vsync count instead picks on the dropping pass at three vsyncs a pass, one pass and one `rand()` word early; with that test the Gaza 2 film posed `0x13` on retail and `0x11` on the port. Evidence: capture + the frame driver's order.

**Loop.** On `rim_elm_gimard_victory` Vahn's `0x12` advances half a keyframe a vsync from the results frame and rewinds `49 -> 20` every 58 vsyncs, the fade included (`autorun_battle_end_film.lua`'s node cursor). The authored loop points of Vahn's eight records are within `47` angle units of each other, so the rewind does not jump.

## Victory camera captures

**Yaw step.** `autorun_victory_timeline.lua` from `rim_elm_gimard_victory` (column `yaw6da`) holds the counter at `68` while the side-band request is up (vsyncs `322..350`), then steps it `1` a pass at step `2` to `93` before the results frame stores `0x780` at vsync `402`. On a wipe the retail RAM reads the counter `1984` at the results frame and `2044` 126 vsyncs into the hold. The battle-end films whose framing agrees at the gate (`gimard_solo`, `rikuroa_absorb`, `gobu_s81_kill`, `jou_gala_ironhead_kill`, the wipe) read a yaw gap of `0` through the stream and load holds.

**Load-window stills.** `rim_elm_gimard_victory_load_window` (vsync `366`, counter `76`) and `_late` (`392`, `89`) are stills from inside the window. Their image test finds the frame by the counter: the capture's ground is seated on the window's first tick, the gate is the first tick whose engine counter has reached retail's word, and the frame is the display lag (two passes) before it, framed on the engine's own case-8 law with no camera alignment (`ScreenshotConfig::seats_load_window`, `battle_drive::loading_counter_reached`). The still therefore scores the window's drift.

The ground has to be seated with the camera. Retail's Done band arms the same case 8 sixty vsyncs before the window: a film of the fight starts the glide at vsync `262` and ends it at `318`, and the window opens at `322`. The replay's own glide has ended there too, on its own ground, so the test moves it to the stand-off position over the capture's ground.

Both stills read `1.000`. Taken at the RAM's word, with the camera still gliding in from the replay's ground, the near floor drifts sideways and the first reads `.988`. The floor's projection is not at fault: the grid's drawn corners fit the pose `(yaw, focus)` to `0.03` pixels, and retail's packets fit the same law on the yaws `2387` / `2386` its two tables hold.

**Scripted shot.** `battle_jou_gala_finisher_results_retail`, `3` vsyncs into the hold on a step of `3`, holds the table's endpoints on `(0, -5 * y, prescale(0x500))` with the accumulator at `96`; the film it was cut from commits the pose clip two vsyncs later. `noa_levelup_banner` reads the results framing directly: Vahn posing `0x14` with `ctx[+0x87C] = 616`, pitch `-0x20` and yaw `0x800 - actor[+0x46]`, TR one tween step short of the script's `(0, 928, prescale(1126))` and moving down toward it from the stand-off pose.

**Focus.** In `battle_jou_party_wipe_hold_retail` the focus is Jou's live `(-870, 850)` while the taunt moves his body pair. In `noa_levelup_banner` Vahn's live position is `(2, -3)` and his body pair `(78, -15)`, 38 frames into pose `0x14`.

## Level-up and rank-up saves

A magic-rank-up + character-level-up save triplet, diffed with the `mednafen-state diff` toolkit ([mednafen-automation.md](../../tooling/mednafen-automation.md)), shows which bytes change inside Vahn's character record (`0x80084708`, stride `0x414`):

| Event | Offset | Before -> After | Interpretation |
|---|---|---|---|
| Magic-rank up | `+0x08` | `0x30 -> 0x3C` | `spell_counter[0]` (+12), the u32 array entry - not a flag word |
| Magic-rank up | `+0x9C` | `0x09 -> 0x0A` | Monsters Defeated (+1): the cast felled a monster ([records words](../../formats/save-record.md#the-battle-records-words)) |
| Magic-rank up | `+0x10A` | `0x1B -> 0x11` | low byte of `mp_cur` (cast cost spent) |
| Magic-rank up | `+0x161` | `0x02 -> 0x03` | spell-level array (`spell_levels[0]` +1) |
| Level-up | `+0x00` | `0x4F -> 0x73` | low byte of the cumulative XP `u32` (+36 from the fight) |
| Level-up | `+0x04..+0x06` | `0x016D -> 0x02DA` | next-level threshold, rewritten `365 -> 730` (Vahn's L3 and L4 thresholds) |
| Level-up | `+0x10E` | `0x3A -> 0x42` | low byte of `ap_cur` (AP / arts gauge refill, +8) |
| Level-up | `+0x11C..+0x12C` | six per-byte +1..+4 | per-stat increments at byte stride 2 |
| Level-up | `+0x130` | `0x02 -> 0x03` | displayed character level (+1) |

The level-up is one level, `2 -> 3`. The applier `FUN_801E9504` compares the cumulative XP at record `+0x00` against the threshold (`lw v0,0x5C8(s7)`; `sltu v0,v0,a2` at `0x801E9F68..0x801E9F70`, looping while the XP still reaches it), stores the next threshold to `+0x04` on exit (`sw a2,0x5CC(v0)` at `0x801E9FA0`) and zeroes it at level 99 (`0x801E9698`). `0x80084140 + slot * 0x414 + 0x5C8` is the record's `+0x00`.
