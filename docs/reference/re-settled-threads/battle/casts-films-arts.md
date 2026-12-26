# Settled threads: Battle - Art and enemy-cast films

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [battle area's pages](../battle.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

This page covers questions that came up when recordings of Arts and enemy signature casts were
compared with retail: their states, effect parts, flashes, sound cues and damage.

Some terms are used throughout. A *film* is a recording of consecutive frames that the port is
compared with, and a *still* is one captured frame. The numbers such as `.946` are the share of
the picture that matches. An *arm* is one state of a cast module, a PROT overlay that runs one
attack. A *seat* is a slot of the battle actor table. A *pass* is one run of the battle's frame
loop, and its *step* is the number of vsyncs it covers. The tools can force retail's steps
(`--retail-steps`) and retail's `rand()` words (`--rand-track`) on the engine, to find out which
of the two causes a difference. The normal game uses neither.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [Spine flag `0x142` (Caruban beat / dolk-dolk2 switch) writer](#spine-flag-0x142-caruban-beat--dolk-dolk2-switch-writer)
- [Drake Castle deep interiors (`jouinc`/`jouind`) depth decode](#drake-castle-deep-interiors-jouincjouind-depth-decode)
- [Evolved Cort's battle intro](#evolved-corts-battle-intro)
- [Noa's position in Scythe Wind](#noas-position-in-scythe-wind)
- [Camera position on the Windcutter frames](#camera-position-on-the-windcutter-frames)
- [Death Game's replayed random numbers](#death-games-replayed-random-numbers)
- [Yaw offset in Caruban's Fire Breath stills](#yaw-offset-in-carubans-fire-breath-stills)
- [Xain's frame at Bloody Horns' band entry](#xains-frame-at-bloody-horns-band-entry)
- [Megaton Press's band entry `0x6E`](#megaton-presss-band-entry-0x6e)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| Why does Kemaro's first clip play again when arm 9 ends? | resolved (the next clip is stored and the cursor set to zero, without the flag that starts it at once) | `disassembly` + `capture` | The end of the arm raises the stored clip number and sets the node's cursor to zero next to it (`sb v0,0x1da(s3)` at `0x801F782C`, `sh zero,0x68(v1)` at `0x801F7830`), but leaves `+0x1DC` alone. Clip `0` therefore plays through once more, and clip `1` starts when it ends. In the `0x90` recording the creature's cursor is `432`, then `16` on that frame, and `+0x1D9` is still `0` through arm 10. [cast module](../../../subsystems/cast-module/notes-summon-holds.md#prot-0918-0922-and-0927-directors) |
| How often does Deadly Rain's rain routine run? | resolved (once a battle frame, on the last tick of the pass) | `capture` | The draw tick makes the call, once a frame because of `ctx[+0x272]` (`0x80048104..0x800481B0`), and passes the frame step to it. A `0x92` recording draws `1033` random words on the frame that leaves arm 5 and `1031`, `1025`, `1024` on the next three. With a single call per frame, the film without forced values keeps retail's words through arm 9 (`.9964`). [PROT 0920](../../../subsystems/cast-module/notes-summon-holds.md#prot-0920-slippery) |
| Can a monster's Earthquake hit the monsters? | resolved (not in retail; with a charmed enemy as ally it can) | `disassembly` | Archive ids `123`, `124` and `137` cast it. The AI chooses targets by spell `+2 & 0x60` (`0x801EA5A4`). Earthquake has `0x60`, so class `8`, the party, is stored (`0x801EA934..0x801EA93C`). The `switch` has no case for `0x7B` / `0x7C`, and `0x89` casts `0xBA` on itself. Only `FUN_801E7320` changes `8` into `9`, for actors with `+0x16E & 0x380`: party members in Rage in retail, and a charmed monster with the patcher ([monster AI](../../../subsystems/battle-round-loop.md#monster-ai-fun_801e9fd4-action-picker--fun_801e7320-target-resolver)). |
| What still differs in the film of Zenoir's Fire Claw? | resolved (the order of the effect pool and the phase of the smoke puffs; without forced values, the frame cost) | `disassembly` + `capture` | When Zenoir lands, retail's pool takes the flight's `0x11`, the landing's `0x11` and the victim's burning `0x0B` (`--fx-spawns`), and the port now does the same ([the cast tick](../../../subsystems/battle-stage-camera/frame-step.md)). The puffs of a step-`3` pass follow the accumulator `ctx[+0x328]`, which the film takes from the state ([burning puffs](../../../tooling/cast-sequence-oracle.md#a-monsters-physical-attack)). With `--retail-steps`, `0x2B` / `0x2C` / `0x2D` read `.990` / `.945` / `.960`. Without it, `33` frames run at step `3` where retail's run at `2`, because of the frame cost. |
| When does the clip of a knocked-down party member end? | resolved (at its frame count; Evil Seru Magic ends the get-up clips a pass early) | `disassembly` + `capture` | The anim tick compares the advanced cursor `+0x68 >> 4` with the stream's frame byte `stream[1]` (`0x80047A48..0x80047A60`), and the [differential](../../../tooling/retail-kernel-differential.md) checks the port against the routine at every advance. The early ends in Evil Seru Magic's first sweep come from arms 12..15 of PROT 0966. They store the idle clip and raise `+0x1DC` once a get-up reaches `frames - 2`, and the tick in the same pass ends the clip ([PROT 0966](../../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0966-evil-seru-magic)). A watch on the seats' `+0x1DA` / `+0x1DC` shows both in one pass. |
| Do the captions of steals and of Fatal Decision slide in? | resolved (every caption appears in mode `0`; Fatal Decision's leaves in mode `1`) | `disassembly` + `capture` | The two captions of a steal in melee pass `a1 = 0` (`0x8004B37C`, `0x8004B628`), as do Fatal Decision's prompt and its steal and gold lines (`0x801F7598`, `0x801F82EC`, `0x801F8374`). When arm 6 stops, it passes `1` (`0x801F7708`), and the bar sinks to position A. The call at `0x801F7CD4` belongs to the label with the move's name. [The bar](../../../subsystems/battle-hud/banners.md#the-bottom-message-bar-record-0x5b) |
| Why did Doomsday's second and third targets take different damage from retail's? | resolved (the port drew two `rand()` words for a status that this body does not draw) | `disassembly` + `capture` | Only the `0x4E` body of PROT 0938 calls `rand()` after its damage wrapper (`0x801F7888`, `0x801F78B0`). In the loops of Mystic Circle and Doomsday the rolls of the seats follow each other three draws apart, as a `--wrapper-trace` recording shows seed by seed. [Row sweeps](../../../subsystems/cast-module/damage.md#row-sweeps) |
| Why did the Done state after Plasma Strike run at half speed? | resolved (arm 16's last three stores also raise `+0x1DC`) | `disassembly` + `capture` | `sb zero,0x21b` / `sh zero,0x176` / `sb zero,0x1da` and `+0x1DC += 1` at `0x801F8568..0x801F857C` end the close-up clip and start the idle. `FUN_801E93C8` then finds that the caster has left its solo clip and restores every rate. [A staged caster clip](../../../subsystems/cast-module/damage-draws.md#a-staged-caster-clip-between-its-stage-and-its-idle) |
| Which way does the camera pan after Fatal Decision? | resolved (from half a turn round, because arm 10 set the counter to zero) | `disassembly` + `capture` | Arm 10 stores `sh zero,0x6da` / `sb zero,0xd` (`0x801F7D68..0x801F7D6C`). Later states restore the style, and the `0xFF` arm does not clear the counter, so state `0x50` aims at `ctx[+0x6DA] - facing + 0x800`. [PROT 0954](../../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0954-fatal-decision) |
| Where does Scythe Wind's caster stand at the end of her walk? | resolved (at retail's position when the engine uses retail's frame steps) | `capture` | In the recording from `dohaty_nova_v2_pre_scythe_wind`, retail's arm 0 leaves Nova at `(61, -497)`, and the turn in clip `9` reads `2175`. With `--retail-steps` the engine leaves her at `(62, -497)` and turns to `2180`. With its own constant step `3` it gives `(48, -529)` and `2168`. The port's walk rule is therefore right. The film without forced values differs because of the two step-`2` passes that retail runs once `0x6E`'s expensive entry leaves the frame-time history, which belongs to [the frame-step thread](../../open-rev-eng-threads.md#battle--rendering). |
| Why are the rays of Element Change darker in the port than in the capture? | resolved (because of the capturing emulator's dither, not the rays) | `capture` | The still's ordering table was drawn under both rules, and the capture matches PCSX-Redux's. The fans are `(165, 94, 39)` in the buffer, `(162, 93, 39)` under the emulator's rule and `(145, 75, 30)` under the console's, and each fan's data and draw calls match the engine's. Compared under the emulator's rule, the fans are within `2` per cent of retail's and the state reads `.945`. The rest is the outline of the crystal and the rays' `rand()` values. Owning page: [retail-compare](../../../tooling/retail-compare/divergence.md#a-pcsx-redux-frame-keeps-what-the-console-floors). |
| Why was Xain `56` units away from retail's position in the film of his forced strike? | resolved (the recording did not store his heading on the ground) | `capture` | In a `--range-trace` recording, the first range test (`0x801F7278`) fails. It uses the target's body pair `(78, 373)`, which is `19` units behind its live pair on heading `839`. The root motion then adds one walk step of `(-56, -36)` (`0x80047D58`), and the next test succeeds. Without the heading, a replay puts the body pair `19` ahead, and its first test already succeeds. With a recording whose `ground=` includes the heading, the film reads `.981`. Owning page: [cast-sequence oracle](../../../tooling/cast-sequence-oracle/enemy-set.md#a-rate-audit-over-a-film-set). |
| What sets the speed of the golem in the Rogue strikes? | resolved (a flag left on its empty seat by the previous strike) | `disassembly` + `capture` | The `0xFF` arm of PROT 0964 stores seat 7's idle and raises `+0x1DC` after the golem's node is gone (`0x801F8880..0x801F8898`). The next golem's install does not clear the byte, so its first tick starts the clip (`0x800478F4`) and raises the rate from `2` to `4`. In a `--watch` recording of `rugi_rogue_pre_rogue_wind` both stores are on the vsync of the install, and seat 7 has `+0x1DC = 1` before the cast. In the Flame state it is `0`, and the golem runs at `2`. Port: `BattleState::creature_seat_restage`. Owning page: [cast-module](../../../subsystems/cast-module/notes-enemy-casts.md#prot-0964-element-change-rogue-wind--thunder--flame). |
| What removes the label with Death Game's name from the screen? | resolved (the module destroys the label's window) | `disassembly` + `capture` | When the faces appear, arm 2 calls `FUN_800319A8(0x21)` (`li a0,0x21; jal 0x800319A8`, `0x801F7F34..0x801F7F40` in PROT 0957), which destroys a window. `0x21` is the window that `FUN_801D8DE8` opens for the label with `(0x4C, 0)`: byte `+0x00` of placement record 76 (`0x80077330`). PROT 0966 (Evil Seru Magic) does the same in arm 10 (`0x801F7058`). The recording of `battle_jou_puera_v3_death_game_mid_cast` shows the label through arm 1 and not after the faces appear. Port: `ModuleCamState::move_label_closed` ([cast-module](../../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0957-death-game)). |
| Why is Xain's rate byte `4` during Terio Punch? | resolved (starting the punch's own clip sets it) | `disassembly` + `capture` | Arm 0 of PROT 0953 stores `+0x21D = 1` (`0x801F6CA0`), stores clip `0xA` and raises `+0x1DC`. Xain's anim tick starts that clip in the same pass, and starting a clip changes any rate except `8` to `4` (`0x8004B080..0x8004B090`). A `--watch 0x800ED481` recording from `battle_tunnelc_xain_bull_charge_mid_cast` has both stores on one vsync: `1` from `0x801F6CA0` and `4` from `0x8004B090`, with the old `1` in `v1`. Later clips leave it at `4`. The cursor moves `8` in a step-`4` pass, as rate `4` gives. Owning page: [cast-module](../../../subsystems/cast-module/camera-capture-band.md). |
| Why do Caruban's two swings hit in the engine where retail's are blocked? | resolved (the random word of a blocked swing was missing from the comparison) | `capture` | The tool had read the random words from frames with spark bursts, and a blocked hit, such as Flap's, has none. A `--hit-trace` recording of `battle_rugi_caruban_3_strike` logs the seed at the start of the damage routine's hit code (`0x801EC5A8`) for all four hits, blocked ones included. With those words (`--strike-deal`) the engine blocks the same hits as retail, and the film's cues match `12` of `12`. No rule of the port changes ([oracle](../../../tooling/cast-sequence-oracle.md#a-monsters-physical-attack)). |
| Is a part of Dragon Fangs' beam missing in the engine (`jou_noa_dragon_fangs_super_open`, state `0x20`)? | resolved (no; the bodies drift because of the frame steps) | `disassembly` + `capture` | Node `0x8008293C` is a reused slot with the first of four hit sparks (record `0x801F54B4`), and both sides have the same six parts. A spark is drawn at a rotated offset from the live position of the body that was hit. A write watch on both x words finds two writers, root motion (`0x80047E18`) and the separation pass (`0x80050CDC` / `0x80050D0C`), and both are ported. With the recording's frame steps (`--retail-steps`) the engine's bodies follow retail's path to the unit. [action_effect_script.rs](../../../../crates/engine-effects/src/action_effect_script.rs) |
| Does the cost model miss any work in Dragon Fangs' step-`4` pass (`745` against retail's `716`)? | resolved (no; the amount of work matches, and the extra cost is that of the voice line) | `disassembly` + `capture` | `retail-exec battle-cost`, run on a state that the recording wrote during the strike, executes this very pass. The numbers of linked, off-screen and culled primitives are within a few of the port's count. The frame driver calls `VSync(1)` after `DrawSync(0)` (`gp+0x3AC`, `0x800174E0..0x800174EC`), and the rule reads both values as retail does. Kind-4 nodes drawn as sprites (`+0x9E & 0x4000`) run `FUN_8002A5A4`, not `FUN_80028158`. [battle-stage-camera.md](../../../subsystems/battle-stage-camera/frame-cost-hud.md#the-knife-edge-on-retails-own-code) |
| Why does Rogue Thunder take about twice retail's HP in the film? | resolved (the film left out the party's Spirit guard; the damage formula is retail's) | `disassembly` + `capture` | In the `rugi_rogue_pre_rogue_*` states the party is guarding with Spirit (`+0x1DE == 4`), so the engine has to as well. `FUN_801DD4B0(0x580, ..)` (`0x801F74C0..0x801F74CC`, PROT 0964) doubles the defender's roll for the guard, the bonus code sets the attacker's to `def + 0x580 + rand % 0x161`, and the last step halves the result: `704..880` per target. Retail's Thunder, Flame and Wind hits and the engine's guarded ones are in that range. The tool now applies the probe's `guard=` seats. [cast-sequence-oracle.md](../../../tooling/cast-sequence-oracle/other-films.md#what-a-harvested-state-needs-passed) |
| What were the pale quads that the engine drew in arms 5..8 of Spikefish? | resolved (parts that the port created too early) | `disassembly` + `capture` | The port created all of PROT 0925's records at once at the start. Arm 7's five additive shells (`0x801F7DB0..0x801F7EE0`) were therefore on screen from arm 1 on (`parts.csv` has them live from the first module tick). Retail creates the records per arm ([cast-module.md](../../../subsystems/cast-module/notes-summon-holds.md#summon-countdown-holds)). |
| What is blended into a party member's mesh when a clip morphs it? | resolved (records in the equipment sections, which the loader links to the clip entries) | `disassembly` + `capture` | Each decoded equipment section starts with a table of records at `+0x10` (`0x80053394`). The code at `0x800533A4..0x80053528` copies a record (`FUN_80055854`) into field `+0x04`, or else `+0x08`, of every slot below `section + 0xD` whose entry has the record's key at `+0x77`. A record without a match goes to the art bank's. `FUN_800495C8` / `FUN_80049858` blend and restore them on any seat. Both hosts draw them (`World::battle_morphed_tmd`), and the cost model counts them. [`battle-data-pack.md`](../../../formats/battle-data-pack.md#clip-morphs-equipment-sections--entry-0x04--0x08). |
| Does a monster's one-shot clip blend into the clip queued after it? | resolved (yes, and the actor moves during the blend) | `disassembly` | On the last frame of the stream the next entry is frame 0 of the queued clip, if HP `+0x14C` is non-zero and `+0x1DA < 0x10`. The current entry's `+0x0E` is added to the Z delta unless `+0x228` is set (`0x80049A7C..0x80049BD0`, `0x80049D64`). At the natural end (`frame >= frames`) `+0x34/+0x38` move by that `+0x0E` along the facing (`0x80047A68..0x80047B2C`). When an event ends the clip early they move in proportion (`0x80047950..0x80047A28`). Port `World::battle_tween_target`, `MonsterAnimPlayer::set_tween_target`, `motion::end_root_step`. |
| What ends Koru's four turns, and how long is the text strip shown? | resolved (Koru's own AI code; during the command phase) | `disassembly` | No code compares `ctx[+0x28A]` with a limit. The AI switch at `0x801CF1CC` sends entry 178 to `0x801EB52C`. A second switch there on the round (`sltiu v0,v1,5` at `0x801EB540`, table `0x801CF49C`) casts `0xA2..0xA5` on rounds 0-3 and the finisher `0xA1` on round 4. The strip is text actor 1 on the `gp+0x148` list. It is removed by `FUN_800355F0` at `0x801D0EB4`, and through `FUN_801D99BC` (`0x801D9A24`) when a round is played. |
| Which texture is used for the lips of Kiss of Death in the Lip King fight? | resolved (the caster's own readef pages, loaded on its turn) | `capture` + `disassembly` | The lips use tpage `0x88`, CLUT `0x7A00`, which is the page at `(512, 0)`. `FUN_801DABA4`, which chooses whose turn it is, has the page loaded for the acting monster's group (`3 * record[+0x1C]`). Loaded once in seat order, the page keeps the second seat's placeholder from development ("BACK READ") in `[0x21, 0x44]`, so the port loads the group on every monster turn. [details](../../../subsystems/cast-module/notes-enemy-casts.md#prot-0955-kiss-of-death) |
| What draws the starfield in arm 8 of Terio Punch? | resolved (record `0x801F799C`, over a stage that byte `3` keeps dark) | `capture` + `disassembly` | It is a camera-space sprite at `z = 0x1000` on tpage `0x88`, with the stars that Xain's group loads to `(512, 0)` (both VRAMs agree). The stage stays dark because arm 8 runs `sb zero,0x278` (`0x801F75E4`) only after its conditions are met, not when it starts. [details](../../../subsystems/cast-module/camera-capture-band.md) |
| Why do Xain's "Bloody Horns" and "Terio Punch" ignore elemental guards? | resolved (they skip the resistance tests) | `disassembly` + `capture` | They keep their element. Capture-class modules (PROT 944..966) use one of two damage wrappers. With `FUN_801DD4B0` (fifth argument `0`: `sw zero,0x10(sp)` at `0x801DD67C`) the resistance tests run. With `FUN_801DD6B4` (`1` at `0x801DD82C`) the `bne a3,zero` at `0x801DDBD4` skips the jewel and guard tests for party members. The two attacks (952, `0x801F7948`; 953, `0x801F7410`) use the second. The enemy's Evil Seru Magic (966, `0x801F8610`, `0x801F8F08`) uses the first, so Cort's counts as Dark. See [battle-formulas.md](../../../subsystems/battle-formulas.md) and [spell-table.md](../../../formats/spell-table.md#cast-classes-record-byte-0). |
| What applies Astral Slash's damage? | resolved (the ordinary melee code, on four frames of the clip) | `disassembly` + disc data | In PROT 952 the `0xB8` tick `0x801F6A0C` has no wrapper `jal` and no HP store. Arm 2 starts clip `0x0A` on the caster (`0x801F6D88`) and stops the strike cursor (`ctx[+0x15] = 0xFF`, `0x801F6E78`). `FUN_80047430` calls `FUN_801EC3E4` for the playing clip every frame (`0x800478A0`). Entry `0x0A` of Gaza (165) has power bytes `0D 0E 0F 10` on frames `14 15 16 17`, so four melee hits add up and the total is subtracted on the last. The port does the same and adds no damage of its own for the cast ([cast-module.md](../../../subsystems/cast-module/damage.md#astral-slash-rolls-no-wrapper)). |
| In which order do the Delilas siblings' signature moves play their clips? | resolved (the order comes from captures) | `capture` | The modules use `actor[+0x1DA]` as the number of an archive entry, and recordings of whole duels, frame by frame, give the order. Lu (0960): `0x0E -> 0x0C -> 0x0D`, closing `0x0F`, all constants. Che (0959): `0x0A -> 0x0B`. Gi (0958): `0x0A -> 0x0B -> 0x0C -> 0x0A -> 0x0B`, closing `0x0D`. The `addiu v0,v0,-2` at `0x801F839C` goes back two clips **on purpose** in the middle of the cast. Sites and order: [monster-animation.md](../../../formats/monster-animation.md#a-special-attack-can-be-a-chain-of-entries); structure: [cast-module.md](../../../subsystems/cast-module.md). |
| Why do some arms of the Delilas and Cort casts score low in every film? | resolved (with retail's steps and random words they do not; otherwise the frame step is the cause) | `disassembly` + `capture` | In Blazing Slash, arm `0x16` times its flame hits by the whole pass (`0x801F8878..0x801F888C`, [cast module](../../../subsystems/cast-module/camera-capture-band-arms.md#prot-0958-blazing-slash)). With `--retail-steps --rand-track` the target loses the same HP as in the recording on every hit, arm `0x16` reads `.997`, and every module arm of the six films reads `.94` or more. Without them, arm `0x16` lasts `153` ticks against retail's `96` vsyncs, because the [voice line](../../../subsystems/battle-stage-camera/frame-cost-hud.md#a-lines-frames-carry-the-offset) ends late. |
| What sets story flag `0x142` (the Caruban scene, and the switch between dolk and dolk2)? | resolved (two scripts on the disc; ported and tested) | `capture` | [details ↓](#spine-flag-0x142-caruban-beat--dolk-dolk2-switch-writer) |
| What are the flags and doors of Drake Castle's deep interiors (`jouinc`/`jouind`) for? | resolved (for moving the characters through doors, not for the story) | `capture` | [details ↓](#drake-castle-deep-interiors-jouincjouind-depth-decode) |
| What ends state `ctx[+0x06] = 0x0C` in the battle against the evolved Cort? | resolved (the module of the boss stage, after a countdown; no input is involved) | `capture` + `disassembly` | [details ↓](#the-evolved-cort-flow-park) |
| Which capture-class casts still start their clips before the arm that should? | resolved (none) | `disassembly` | Each `sb ...,0x1DA` on a caster is now in the arm that runs it (`caster_stages::CAPTURE_CASTER_STAGES`): Hyper Crush `0x0D` / `0x0B` and Hyper Lightning `0x0D` / `0x0C` in arms 0 and 2, Chaos Flare `8` and Melt Spray `7` in arm 2, Power Charge `0x0A` in arm 0, Bloody Horns `9` / `0x0A` in arms 2 and 3, and Genocidal Cannon `8` in arm 2 (`0x801F6EC8`, after the countdown test `bgtz` at `0x801F6DB4`, table word 2 `0x801F6D00`). Nothing starts early at the beginning of the cast. [cast-module](../../../subsystems/cast-module.md). |
| What still differs in the film of Koru's Ultra Charge? | resolved (the cast's `rand()` values) | `capture` | `nilboa_koru_pre_ultra_charge` reads `.811`, `.809` with `--retail-steps` and `.931` with `--rand-track` (phase 1 `.930`). The frame steps make no difference, and with retail's random words the cast matches ([cast-sequence oracle](../../../tooling/cast-sequence-oracle.md#the-rand-stream)). |
| Why does Plasma Strike's target burn through arm 5 in the engine? | resolved (the cast's `rand()` values) | `capture` | Lu's charge clips make seven hits through arm 5 on both sides. Retail blocks all seven, while with the engine's own random words three connect and set the target on fire. With retail's words (`--retail-steps --rand-track`), `nivora_duel_pre_plasma_strike` matches all `24` cues (`.917` with either setting alone), arm 5 reads `.905`, and the same hits are blocked. The rule for blocking is therefore right ([cast-sequence oracle](../../../tooling/cast-sequence-oracle.md#the-rand-stream)). |
| Why did Thunder Storm's ribbons not reach the centre as retail's do? | resolved (the arm turns on the screen wash, so its frames build on each other) | `disassembly` + `capture` | Arm 4 sets the wash to `0x202020` on every pass; `lui a0,0x20` in the delay slot of the switch's branch (`0x801F6AD4`) gives the high half. The frame is then not cleared: the farthest bucket holds the subtractive quad, and each pass draws its ribbons over those of the passes before. Arm 4 reads `.838`, `.835` and `.839` on the three Gilium films. [cast-module](../../../subsystems/cast-module/camera-capture-band.md#prot-0957-thunder-storm) |
| Why do five enemy casts lose sound cues with the console's CD timing? | resolved (because of the `rand()` values, and one pass of PCSX-Redux's timing; no test for a cue reads the step) | `capture` | Engine films with `LEGAIA_BATTLE_CD_TIMING=console` were compared with the PCSX-Redux recordings. Glare keeps its cue. With retail's `rand()` words, Kiss of Death (`--rand-at 0x70:4`) plays `3` of `3`, Plasma Strike (`--rand-track`) reads `.917` as with the default timing, and Doomsday (`--rand-track`) plays `11` of `11`. Aluru Cannon keeps every cue, one of them `7` ticks away from retail's. [The table](../../../subsystems/battle-stage-camera/frame-cost-cd.md#the-cd-stop-watch). |
| What gives off the rest of the fire in Element Strike? | resolved (the golem's two after-images, until its strike clip ends) | `disassembly` + `capture` | The party's fire ends when their tint has returned to neutral, `16` battle frames into arm 7, in retail and in the port. Seat 7 keeps `+0x21F = 1` and its clip `1` (committed id `0x11`) for `265` vsyncs of the arm, so its after-images give off fire. The plain `sb zero,0x1da` of `k = 4` (`0x801F8378`) takes effect only when the clip ends. [PROT 0964](../../../subsystems/cast-module/notes-enemy-casts.md#prot-0964-element-change-rogue-wind--thunder--flame). |

### Spine flag `0x142` (Caruban beat / dolk-dolk2 switch) writer

*Status:* resolved (two scripts on the disc; ported and tested). Evidence: `capture`.

Two records set the flag as part of the story. A count of matching opcodes gives six.

- **Writers.** The first is rikuroa's `P2[50]`, after the victory, in the MAN from the streaming
  entry (PROT 0157). The condition of this record is `0x142` itself, so it runs once. The second
  is dolk2's `P1[0]`, which sets the flag again.
- **Not writers.** The other four clean `51 42` / `61 42` ops are rows of the **developers' flag
  menus**. rikuroa `P1[10..12]` sets nine flags one after the other and has a second list that
  clears them, and dolk2 `P1[1]` / dolk `P1[26]` have the same form. Counting opcodes cannot tell
  a story event from a menu row, because both decode without errors.
- **Live.** A trace of all flag writes shows the store (`ra 0x801E3598`), and the script heap in
  RAM is byte-identical to that MAN. A search has to read the streaming entries to find it; test
  `man_variant_carrier_census_disc.rs`.

Port: the engine sets the flag by running rikuroa `P2[50]` from its own script bytes when the
battle returns to the field (`organic_beat_records_disc.rs`).

### Drake Castle deep interiors (`jouinc`/`jouind`) depth decode

*Status:* resolved (for moving the characters through doors, not for the story). Evidence:
`capture`.

- **`jouinc`** has 58 partition-2 records with the condition `C1=[0x00F]`. Each sets `0x00F` first
  and clears it last, so the flag is a **lock** that lets only one of them run at a time. The
  records move the characters through the individual doors.
- **`jouind` `P2[10..13]`** use flags `0x4BE..0x4C2` for the **state of doors and lifts during one
  visit**. `jouina P1[0]` clears them on entry, so they do not mark a later chapter.
- **`jouinb P2[6..8]`** are the story scenes of the interior (flags `0x44E..0x450`, each set once,
  and the local state flag `0x461`).
- The decode depends on the disassembler using the right operand widths for nibbles 9/A/C/D/F of
  `0x4C`.

Owning page: [script-vm.md](../../../subsystems/script-vm.md) § door-choreography record families.

<a id="the-evolved-cort-flow-park"></a>

### Evolved Cort's battle intro

*Status:* resolved. Evidence: `capture` + `disassembly`

The module of the boss stage ends flow state `0x0C`; the flow state machine does not.

- State `0x0A` always writes `0x0B` and then overwrites it with `0x0C` for formation `0xB5`
  (`0x801D0DE0..0x801D0E14`). The state machine does nothing in `0x0C`.
- PROT 0968 (loader-B tracker `0x49`) runs an intro in 7 phases by `ctx[+0x289]` (jump table at
  `0x801F69D8`). It writes `0x0B` back at `0x801F713C` (`ra = 0x800564A0`) when a countdown in its
  own word `0x801F73F8` ends. In the capture this is 3207 vsyncs later, and `0x0B → 0x14 → 0x1E`
  follow at once.
- Pressing each of ten buttons causes no write, so no input shortens the intro.
- Probe `autorun_w4d_cort_flow_writer.lua`.

Owning page: [`battle.md`](../../../subsystems/battle.md#flow-0x0c-is-the-boss-stage-modules-baton).

<a id="noas-stand-in-scythe-wind"></a>

### Noa's position in Scythe Wind

Grade: capture. The frame of `battle_jou_nova_v3_scythe_wind_mid_cast` is not on the camera that
the replay reaches. Arms `3..=5` of PROT 0951 aim the camera again on every pass, so the replay's
alignment matched on no component and threw away the pose it was given (changing the yaw does not
help). Noa was then drawn `60` px away from retail's position. With the pose stepped back pass by
pass the state reads `.942`, and the two other Scythe Wind states improve too.

Owning page: [`retail-compare.md`](../../../tooling/retail-compare/displayed-frame-shots.md#a-shot-that-re-aims-every-pass).

<a id="what-stands-the-camera-on-the-windcutter-frames"></a>

### Camera position on the Windcutter frames

Grade `capture`, with the camera move `disassembly`. Both Windcutter frames show the case-6 camera
move before a one-frame shot. Which body fills `battle_doman_boogie_pump_windcutter_mid_cast`
depends on where that move starts. Seats 1 and 2 have both used Spirit, the selector
`FUN_801DABA4` does not record the order, and the rule used seat 2 by default.

Starting from that seat's framing, after ten step-`3` passes the eye is still `94` units nearer
Gala along the shot. She is farther away than the near limit `0xA1` (`0x8001AEE8`), so she is
drawn and fills the frame. Starting from seat 1 she is nearer than the limit and is not drawn, and
the frame matches with the same TR z. `FUN_8004DC68` keeps her solid, which is correct and has
nothing to do with this.

`battle_rugi_barra_windcutter_mid_cast` shows the same move from the first action of the round. It
starts at the prompt's far framing, whose orbit runs on a clock that RAM does not record, so the
yaw is read from the frame. RAM does not show either which of two Spirit seats acted last (the
seats' actor records differ only in the phase of their idle clip, and no rule for that has been
tested). For each of the two captures, the [starting point is fixed by
hand](../../../tooling/retail-compare/displayed-frame-shots.md#a-shot-armed-after-the-displayed-frame),
which changes no game state.

Owning pages: [`retail-compare.md`](../../../tooling/retail-compare.md), [`battle-action.md`](../../../subsystems/battle-action.md).

<a id="why-death-games-replayed-deal-differed-from-retails"></a>

### Death Game's replayed random numbers

Grade `capture`, with the rule for the cards `disassembly`. The replay used the same random stream
from a different position. A breakpoint on `rand()` (`0x80056798`) over the first vsync of
`battle_jou_puera_v3_death_game_mid_cast` logs eight calls: one whose result the battle frame
driver discards (`$ra` `0x80046D34`), six for the cards (`0x801F7BEC`), and one after
(`0x8004E2C4`). Six draws starting one after the state's own seed word `0x80009010` give retail's
`[1,1,1,2]`. Starting at the word itself they give `[2,1,1,1]`.

The engine also makes the driver's draw before its module tick. A replay that sets the stream to
the state's word at action state `0x70`, module phase `0` (`LEGAIA_CAST_RAND_SEED=112:0:<word>`),
therefore gives `[1,1,1,2]`, and the labels of the four cards match retail's pixels. If the seed
is set only when the encounter starts, the cards come from another position.

Owning pages: [`cast-module.md`](../../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0957-death-game), [`cast-sequence-oracle.md`](../../../tooling/cast-sequence-oracle.md).

<a id="caruban-fire-breath-stills-four-yaw-units-off"></a>

### Yaw offset in Caruban's Fire Breath stills

*Status:* resolved (stepping the camera back has two exact solutions, and the four units came from
choosing between them). Evidence: `capture`

On `battle_rugi_caruban_2_` / `_3_fire_breath_mid_cast`, stepping the yaw back has two solutions:
at step `3` the oldest pass of case `0xA` allows two increments, `3` units apart. The comparison
runs a replay forward to choose
([retail-compare](../../../tooling/retail-compare.md#battle-states)). Both stills take yaw `3565`
(not the lower `3562`) and read `.994` / `.995`.

A new capture of the same fight with `LEGAIA_SAVE_PRE` (`rugi_caruban_2_pre_fire_breath`, with its
second state `battle_rugi_caruban_2b_fire_breath_mid_cast`) shows which pass it is. The film from
the state before the cast has the second state's RAM pose (`55` / `3501`, eye `(1065, 5921)`) on
vsync `38`, `43` / `3516` one step-`3` pass earlier, and `22` / `3570`, eye `(1194, 5246)`, focus
`(487, 473)` on vsync `32`. That is the first pass of the case, which starts from `0` / `3632` of
the `0x2A` table. The two solutions there are `22` / `3570` / `1191` / `5246` / `(487, 473)` and
`19` / `3573` / `1194` / `5243` / `(490, 470)`. The frame on screen is one of them on every
component: the first on all but the eye's height. Each component is therefore chosen separately,
and no other value is off. The second state reads `.996` with the replay's choice and with the
film's pose, and the engine's film matches retail's camera to the unit through these states.

On the original stills the best yaw is `3566` (`.996` / `.996`, against `.994` / `.995` on
`3565`). No step-`3` solution reaches it from `3508`: `3 * ceil(g / 6)` would need
`3566 - 3508 = 58`, which three does not divide. That unit therefore comes from the position of
the bodies near the camera, not from the camera.

### Xain's frame at Bloody Horns' band entry

*Status:* resolved (the frame shows a camera move from two arms earlier, and only a state from
before the cast in the same run contains it). Evidence: `capture` + `disassembly`

`battle_tunnelc_xain_bloody_horns_mid_cast` is one pass after arm 0 of Bloody Horns: the yaw
counter `ctx[+0x6DA]` is `0x202`, one step past the `0x200` that arm 0 stores (PROT 0952
`0x801F7204`). Arm 0 frames case 6 with a random style (`ctx[+0xD] = rand() % 4`,
`0x801F71D0..0x801F71F8`), and every later `0x70` pass stores `1`, half a turn round
([cast-module](../../../subsystems/cast-module/camera-capture-band-arms.md#capture-walk-in-bodies)).
The frame on screen is two step-`2` passes back, so neither of the tables in RAM describes it. It
belongs to the ease of `0x6F` at the start of the cast. Stepping back along the table in RAM goes
past arm 0 to the side that is half a turn round (yaw `2714`).

A new capture of the same fight with `LEGAIA_SAVE_PRE` (`tunnelc_xain_pre_bloody_horns` at `0x0A`,
and `battle_tunnelc_xain_bloody_horns_2_mid_cast` seven vsyncs later) shows each pass. Its film
has the second state's RAM pose (`26` / `2991`, eye `(1224, 5090)`) on vsync `28`. From vsync `26`
arm 0 turns toward `1612` (style `0`: `0x200` less the heading `2996`). The displayed frame, vsync
`24`, is at `12` / `3105` on the `0x6F` table, where stepping back gives `2719`.

The engine's own rule is right through all of this. Its film from the state before the cast
matches retail's camera to the unit through `0x28`, `0x6E`, `0x6F` and the first passes of the
walk. A still, however, needs to know where the cast started, because the ease of `0x6E` / `0x6F`
still depends on it a dozen passes later. With the start taken from the state before the cast
(`cast_start_source`, `LEGAIA_BATTLE_CAM_START`), and with its replay's pose and ghost bits, the
second state reads `.935`, with Noa drawn as a ghost as in retail
([retail-compare](../../../tooling/retail-compare.md#battle-states)).

The original still has no state from before the cast, and a recording cannot be repeated byte for
byte. Its RAM is within `10` units and `5` yaw units of the second state's, so that run's start is
used instead. It then reads `.918`: its replay eases to yaw `3056` against retail's about `3100`,
and Noa is solid where retail draws a ghost
([retail-compare](../../../tooling/retail-compare.md#battle-states)). The other difference is
Xain's pose. The walk clip starts within the display lag (cursor history `16, 0, 0, 288`), and
with the idle pose one slot older the still reads `.871`.

After the start, the film differs only in timing, which is an open frame-step thread ([battle /
rendering](../../open-rev-eng-threads.md#battle--rendering)). From the mid-cast state it reads
`.947`, and `.986` with retail's frame steps. Retail starts the walk at step `2` (the state's
history has `371..495`), the engine at `3` (its walk frames cost `600` and more). Xain's walk
therefore stops one step further on, `(-420, 111)` against `(-401, 119)`, which changes every
close-up of arms 3 to 5. Voice line `0x158`, which arm 2 starts (`0x801F751C`, `317` vsyncs),
makes the frames expensive. Retail's arms 3 to 5 run seven-vsync frames while it plays and reach
arm 6 after it has ended (cost `563` from vsync `384`, step `3`). The engine's arms 3 to 5 run
frames of four vsyncs, and arm 6 spends about `100` ticks at step `4` while the clip still plays.

Owning page: [`retail-compare.md`](../../../tooling/retail-compare.md#battle-states).

### Megaton Press's band entry `0x6E`

*Status:* resolved (it runs at retail's step with the measured costs). Evidence: `capture`

On `nivora_duel_pre_megaton_press` the first passes cost `347`, `349`, `354`, `369` with the
per-routine costs, against retail's `355`, `369`, `355`, `362`. All are under the `0x1FF` limit,
so the first `0x6E` pass runs at retail's step `2` and yaw `2655`, with and without the
recording's steps. (With step `3` on the first pass, case 6's ease would be a pass ahead, yaw
`2810`.) `0x6E` reads `.957` in both cases, `0x6F` `.986` and the module's arm 0 `.986`.

The forced step track is not the cause of any of this. What still differs in the film are the arms
whose voice line fixes the step ([a module line's
frames](../../../subsystems/battle-stage-camera/frame-cost-hud.md#a-lines-frames-carry-the-offset)):
`.957` without forced steps against `.985` with the recording's.
