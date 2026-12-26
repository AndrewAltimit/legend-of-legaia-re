# Settled threads: Battle - Art and enemy-cast films

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [battle area's pages](../battle.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

Questions that came up when recordings of Arts and enemy signature casts were compared with retail: their arms, parts, flashes, cues and damage.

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
| What restarts Kemaro's appear clip at arm 9's exit? | resolved (a bare staged byte and a zeroed cursor, with no `+0x1DC` bump) | `disassembly` + `capture` | The exit bumps the staged byte and zeroes the node's cursor beside it (`sb v0,0x1da(s3)` at `0x801F782C`, `sh zero,0x68(v1)` at `0x801F7830`), so clip `0` plays through once more and clip `1` commits at that cycle's end. The `0x90` recording's creature row reads cursor `432`, then `16` on the exit's frame, with `+0x1D9` still `0` through arm 10. [cast module](../../../subsystems/cast-module/notes-summon-holds.md#prot-0918-0922-and-0927-directors) |
| How often does Deadly Rain's rain routine run? | resolved (once a battle frame, on the last tick of the module's pass) | `capture` | The call is the draw tick's, latched once a frame by `ctx[+0x272]` (`0x80048104..0x800481B0`), and its rate is the frame step. A `0x92` recording draws `1033` words on the frame that leaves arm 5 and `1031`, `1025`, `1024` on the next three. With the one call the plain film holds retail's words through arm 9 (`.9964`). [PROT 0920](../../../subsystems/cast-module/notes-summon-holds.md#prot-0920-slippery) |
| Does a monster's Earthquake ever strike the monster row? | resolved (not in retail; an enemy-ally charm reaches it) | `disassembly` | Casters: archive ids `123`, `124`, `137`. The AI core targets on spell `+2 & 0x60` (`0x801EA5A4`); Earthquake's is `0x60`, so it stores class `8`, the party (`0x801EA934..0x801EA93C`). The `switch` has no arm for `0x7B` / `0x7C`, and `0x89` casts `0xBA` on itself. Only `FUN_801E7320` turns `8` into `9`, for `+0x16E & 0x380` actors: Rage party seats in retail, a charmed monster under the patcher ([monster AI](../../../subsystems/battle-round-loop.md#monster-ai-fun_801e9fd4-action-picker--fun_801e7320-target-resolver)). |
| What is left of Zenoir's Fire Claw film? | resolved (pool order and the puffs' phase; plain, the frame cost) | `disassembly` + `capture` | On the landing pass retail's pool takes the flight's `0x11`, the landing's `0x11` and then the victim's burning `0x0B` (`--fx-spawns`), and the port takes them on that pass ([the cast tick](../../../subsystems/battle-stage-camera/frame-step.md)). The puffs a step-`3` pass sheds follow the accumulator `ctx[+0x328]`, which the film seats off the state ([burning puffs](../../../tooling/cast-sequence-oracle.md#a-monsters-physical-attack)). On `--retail-steps` `0x2B` / `0x2C` / `0x2D` read `.990` / `.945` / `.960`. Plain, `33` frames still run step `3` where retail's run `2`: the frame cost. |
| When does a knocked-down member's clip end? | resolved (at its frame count; Evil Seru Magic cuts its get-ups a pass early) | `disassembly` + `capture` | The anim tick's natural end compares the advanced cursor `+0x68 >> 4` with the stream's frame byte `stream[1]` (`0x80047A48..0x80047A60`), held to the routine at every per-pass advance by the [differential](../../../tooling/retail-kernel-differential.md). The early ends in Evil Seru Magic's first sweep are PROT 0966's arms 12..15, which stage idle with the `+0x1DC` bump once a get-up reaches `frames - 2`; the same pass's tick cuts it ([PROT 0966](../../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0966-evil-seru-magic)). A watch on the seats' `+0x1DA` / `+0x1DC` names the stores and the cut on one pass. |
| Do the steal and Fatal Decision captions glide? | resolved (every raise is mode `0`; Fatal Decision's stop is mode `1`) | `disassembly` + `capture` | The melee steal's two raises pass `a1 = 0` (`0x8004B37C`, `0x8004B628`), as do Fatal Decision's prompt and its steal and gold lines (`0x801F7598`, `0x801F82EC`, `0x801F8374`); arm 6's stop passes `1` (`0x801F7708`) and the bar sinks to seat A. The call at `0x801F7CD4` is the move-name label's. [The bar](../../../subsystems/battle-hud/banners.md#the-bottom-message-bar-record-0x5b) |
| Why did Doomsday's second and third victims take other damage than retail's? | resolved (two status draws the body does not make) | `disassembly` + `capture` | Only PROT 0938's `0x4E` body calls `rand()` after its wrapper (`0x801F7888`, `0x801F78B0`); Mystic Circle's and Doomsday's seat loops chain their rolls three draws apart, which a `--wrapper-trace` recording reads seed to seed. [Row sweeps](../../../subsystems/cast-module/damage.md#row-sweeps) |
| Why did Plasma Strike's Done band run at half rate? | resolved (arm 16's closing trio comes with the bump) | `disassembly` + `capture` | `sb zero,0x21b` / `sh zero,0x176` / `sb zero,0x1da` and `+0x1DC += 1` at `0x801F8568..0x801F857C` cut the close clip to idle, so `FUN_801E93C8` finds the caster off its solo clip and restores every rate. [A staged caster clip](../../../subsystems/cast-module/damage-draws.md#a-staged-caster-clip-between-its-stage-and-its-idle) |
| Which way does the camera pan after Fatal Decision? | resolved (half a turn round, from a counter arm 10 zeroed) | `disassembly` + `capture` | Arm 10 stores `sh zero,0x6da` / `sb zero,0xd` (`0x801F7D68..0x801F7D6C`); the band stores the style back and the `0xFF` arm has no clear, so `0x50` arms `ctx[+0x6DA] - facing + 0x800`. [PROT 0954](../../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0954-fatal-decision) |
| Where does Scythe Wind's caster stand when the walk-in arrives? | resolved (where retail's does, on retail's frame steps; the gap is the frame step) | `capture` | On the `cost`-column recording from `dohaty_nova_v2_pre_scythe_wind`, retail's arm 0 lands Nova at `(61, -497)` and the clip-`9` turn reads `2175`. On `--retail-steps` the engine lands her at `(62, -497)` and turns to `2180`; on its own constant step `3` at `(48, -529)` and `2168`. The walk rule is the port's; what parts the plain film is the two step-`2` passes retail runs once `0x6E`'s heavy entry leaves the ring, which is [the frame step's thread](../../open-rev-eng-threads.md#battle--rendering). |
| What dims Element Change's ray fan differently from the port's? | resolved (the capture emulator's dither, not the rays) | `capture` | Rasterised under both rules, the still's ordering table places the capture on PCSX-Redux's side: the fans read `(165, 94, 39)` in the buffer, `(162, 93, 39)` under the emulator's rule, `(145, 75, 30)` under the console's, and each fan's builder output and dispatcher calls match the engine's. With the image child on that rule the fans read within `2` per cent of retail's and the state `.945`; the rest is the crystal's outline and the rays' `rand()` deal. Owning page: [retail-compare](../../../tooling/retail-compare/divergence.md#a-pcsx-redux-frame-keeps-what-the-console-floors). |
| Why did Xain's injected strike stand `56` units off through its arms? | resolved (the recording's ground seed carried no heading) | `capture` | A `--range-trace` recording holds the body's first poll (`0x801F7278`) out of range on the victim's body pair `(78, 373)`, `19` units behind its live pair on heading `839`, then one walk step of `(-56, -36)` by the root-motion term (`0x80047D58`) and the next poll in range. Seeded without the heading, a replay stands the body pair `19` ahead and its first poll reads in range; against a recording whose `ground=` has the heading the film reads `.981`. Owning page: [cast-sequence oracle](../../../tooling/cast-sequence-oracle/enemy-set.md#a-rate-audit-over-a-film-set). |
| What paces the Rogue strikes' stand-in creature? | resolved (the last strike's stage bump, left on the bare seat) | `disassembly` + `capture` | PROT 0964's `0xFF` arm stages seat 7's idle with the `+0x1DC` bump after the golem's node is off (`0x801F8880..0x801F8898`); the installer leaves the byte, and the next golem's first tick commits on bit 0 (`0x800478F4`), which lifts the installer's rate `2` to `4`. A `--watch` recording of `rugi_rogue_pre_rogue_wind` holds both stores on the install vsync, and the state's seat 7 reads `+0x1DC = 1` before the cast; the Flame state reads `0` and its golem runs at `2`. Port: `BattleState::creature_seat_restage`. Owning page: [cast-module](../../../subsystems/cast-module/notes-enemy-casts.md#prot-0964-element-change-rogue-wind--thunder--flame). |
| What takes Death Game's move label off the screen? | resolved (the module destroys the label's window) | `disassembly` + `capture` | Arm 2's face pass calls `FUN_800319A8(0x21)` (`li a0,0x21; jal 0x800319A8`, `0x801F7F34..0x801F7F40` in PROT 0957), the destroy-window routine, and `0x21` is the window id `FUN_801D8DE8` opens the label under for `(0x4C, 0)`: placement record 76's `+0x00` byte (`0x80077330`). PROT 0966 (Evil Seru Magic) does the same on arm 10's pass (`0x801F7058`). `battle_jou_puera_v3_death_game_mid_cast`'s recording shows the label through arm 1 and none from the faces on. Port: `ModuleCamState::move_label_closed` ([cast-module](../../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0957-death-game)). |
| What holds Xain's rate byte at `4` through Terio Punch? | resolved (the commit of the punch's own clip) | `disassembly` + `capture` | PROT 0953's arm 0 stores `+0x21D = 1` (`0x801F6CA0`) beside its stage of clip `0xA` with the `+0x1DC` bump, and Xain's anim tick commits that clip on the same pass; the commit lifts any rate but `8` to `4` (`0x8004B080..0x8004B090`). A `--watch 0x800ED481` recording of the punch from `battle_tunnelc_xain_bull_charge_mid_cast` reads both stores on one vsync, `1` from `0x801F6CA0` and `4` from `0x8004B090` with the old `1` in `v1`, and later commits leave `4`; the cursor's `8` a step-`4` pass is rate `4`'s. Owning page: [cast-module](../../../subsystems/cast-module/camera-capture-band.md). |
| Why do Caruban's two swings land their hits where retail's do not? | resolved (a blocked swing's seed word, which the burst reading cannot see) | `capture` | Spark-burst frames cannot see a blocked hit's word, such as Flap's. A `--hit-trace` recording of `battle_rugi_caruban_3_strike` logs the seed at the head of the strike kernel's hit body (`0x801EC5A8`) for all four hits, blocked ones included; dealt those words (`--strike-deal`), the engine's block verdicts are retail's and the film's cues match `12` of `12`. No rule changes ([oracle](../../../tooling/cast-sequence-oracle.md#a-monsters-physical-attack)). |
| Does the engine miss a part of Dragon Fangs' beam (`jou_noa_dragon_fangs_super_open`, state `0x20`)? | resolved (no; the drift is the frame steps') | `disassembly` + `capture` | Node `0x8008293C` is a recycled slot holding the first of four hit sparks (record `0x801F54B4`); both sides seat the same six parts. A spark is at its rotated offset from the struck body's live pair. A write watch on both x words finds two writers, root motion (`0x80047E18`) and the separation pass (`0x80050CDC` / `0x80050D0C`), both ported: run on the recording's frame steps (`--retail-steps`) the engine's bodies follow retail's path unit for unit. [action_effect_script.rs](../../../../crates/engine-effects/src/action_effect_script.rs) |
| Is Dragon Fangs' step-`4` pass (`745` against retail's `716`) a unit the census misses? | resolved (no; the counts are retail's, the price is the line's) | `disassembly` + `capture` | `retail-exec battle-cost` on a state the recording wrote inside the strike runs the very pass: its dispatcher's linked / off-screen / culled counts land within a few primitives of the census. The frame driver pushes `VSync(1)` after `DrawSync(0)` (`gp+0x3AC`, `0x800174E0..0x800174EC`), and the rule reads both raw entries as retail does. Sprite-arm kind-4 nodes (`+0x9E & 0x4000`) run `FUN_8002A5A4`, not `FUN_80028158`. [battle-stage-camera.md](../../../subsystems/battle-stage-camera/frame-cost-hud.md#the-knife-edge-on-retails-own-code) |
| Why does Rogue Thunder's hit take about twice retail's HP in the cast-sequence film? | resolved (the film stood the party out of the state's Spirit stance; the roll is retail's) | `disassembly` + `capture` | The `rugi_rogue_pre_rogue_*` states hold the party at `+0x1DE == 4`, so the film's engine child must stand that guard. `FUN_801DD4B0(0x580, ..)` (`0x801F74C0..0x801F74CC`, PROT 0964) doubles the defender roll on the stance, the bonus arm rebuilds the attacker at `def + 0x580 + rand % 0x161` and the finisher halves: `704..880` a victim. Retail's Thunder, Flame and Wind hits and the guarded engine's all land there. The driver stands the probe's `guard=` seats. [cast-sequence-oracle.md](../../../tooling/cast-sequence-oracle/other-films.md#what-a-harvested-state-needs-passed) |
| What were the pale quads Spikefish's arms 5..8 drew in the engine? | resolved (the port's seat, not a part) | `disassembly` + `capture` | Seated as a whole set at the band's entry, PROT 0925's records put arm 7's five additive shells (`0x801F7DB0..0x801F7EE0`) on screen from arm 1 on (`parts.csv` live from the first module tick); retail seats them per arm ([cast-module.md](../../../subsystems/cast-module/notes-summon-holds.md#summon-countdown-holds)). |
| What does a party member's clip morph blend? | resolved (equipment-section records the load scan links into the entries' lanes) | `disassembly` + `capture` | Each decoded equipment section heads a table of records at `+0x10` (`0x80053394`); the scan `0x800533A4..0x80053528` copies a record (`FUN_80055854`) into the `+0x04`, else `+0x08`, lane of every slot below `section + 0xD` whose entry has its key at `+0x77`, an unmatched one into the art bank's. `FUN_800495C8` / `FUN_80049858` blend and restore them on any seat. Both hosts draw them (`World::battle_morphed_tmd`) and the census includes their cost. [`battle-data-pack.md`](../../../formats/battle-data-pack.md#clip-morphs-equipment-sections--entry-0x04--0x08). |
| Does a monster's one-shot clip tween into its queued clip? | resolved (yes, and the step it tweens across moves the actor) | `disassembly` | On the stream's last frame the next entry is frame 0 of the queued clip when HP `+0x14C` is non-zero and `+0x1DA < 0x10`, with the committed entry's `+0x0E` added to the Z delta unless `+0x228` is set (`0x80049A7C..0x80049BD0`, `0x80049D64`). The natural end (`frame >= frames`) moves `+0x34/+0x38` by that `+0x0E` along the facing (`0x80047A68..0x80047B2C`); the event-path cut moves it pro-rated (`0x80047950..0x80047A28`). Port `World::battle_tween_target`, `MonsterAnimPlayer::set_tween_target`, `motion::end_root_step`. |
| What ends Koru's four turns, and how long is the strip up? | resolved (Koru's own AI arm; the command phase) | `disassembly` | No code compares `ctx[+0x28A]` to a bound. The AI switch at `0x801CF1CC` sends entry 178 to `0x801EB52C`, whose round switch (`sltiu v0,v1,5` at `0x801EB540`, table `0x801CF49C`) casts `0xA2..0xA5` on rounds 0-3 and the finisher `0xA1` on round 4. The strip is text actor 1 on the `gp+0x148` list, drained by `FUN_800355F0` at `0x801D0EB4` and through `FUN_801D99BC` (`0x801D9A24`) when a round plays out. |
| What texture do Kiss of Death's lips draw from in the Lip King fight? | resolved (the caster's own readef pages, streamed on its turn) | `capture` + `disassembly` | The lips record samples tpage `0x88`, CLUT `0x7A00`: the side-band page `(512, 0)` the turn pick `FUN_801DABA4` has the applier stream for the acting monster's group (`3 * record[+0x1C]`). Written once in seat order, the formation's groups leave the page on the second seat's dev placeholder ("BACK READ") in `[0x21, 0x44]`, so the port streams the group on every monster turn. [details](../../../subsystems/cast-module/notes-enemy-casts.md#prot-0955-kiss-of-death) |
| What draws Terio Punch's arm-8 starfield? | resolved (record `0x801F799C` on the side-band page, over a stage the byte `3` keeps dark) | `capture` + `disassembly` | A camera-space sprite at `z = 0x1000` on tpage `0x88`, the stars Xain's group streams to `(512, 0)` (both VRAMs agree). The stage stays dark because arm 8's `sb zero,0x278` (`0x801F75E4`) is behind its gates, not at the arm's entry. [details](../../../subsystems/cast-module/camera-capture-band.md) |
| Xain "Bloody Horns"/"Terio Punch" ignore elemental guards (community mystery) | resolved | `disassembly` + `capture` | Not an element drop - a **resist-ladder bypass**. Capture-class modules (PROT 944..966) pick one of two damage wrappers: `FUN_801DD4B0` (fifth finisher argument `0`: `sw zero,0x10(sp)` at `0x801DD67C`, resist ladder runs) or `FUN_801DD6B4` (`1` at `0x801DD82C`; the finisher's `bne a3,zero` at `0x801DDBD4` skips the party-defender jewel/guard block). BH (952, `0x801F7948`) / TP (953, `0x801F7410`) use the bypass wrapper; enemy ESM (966, `0x801F8610`, `0x801F8F08`) uses the respecting one (hence Cort reads as Dark). See [battle-formulas.md](../../../subsystems/battle-formulas.md) and [spell-table.md](../../../formats/spell-table.md#cast-classes-record-byte-0). |
| Which call applies Astral Slash's damage? | resolved (the melee kernel, on the staged clip's four beats) | `disassembly` + disc data | PROT 952's `0xB8` tick `0x801F6A0C` has no wrapper `jal` and no HP store; arm 2 stages clip `0x0A` on the caster (`0x801F6D88`) and parks the strike cursor (`ctx[+0x15] = 0xFF`, `0x801F6E78`). `FUN_80047430` calls `FUN_801EC3E4` on the playing entry every frame (`0x800478A0`); Gaza's (165) entry `0x0A` has power bytes `0D 0E 0F 10` on beats `14 15 16 17`, so four melee hits accumulate and land on the last. Port: fold skipped, total lands on the beat ([cast-module.md](../../../subsystems/cast-module/damage.md#astral-slash-rolls-no-wrapper)). |
| How a Delilas sibling's signature move stages its clips | resolved (walk order capture-pinned) | `capture` | The modules drive `actor[+0x1DA]` as an archive entry index; per-frame capture of natural duel playouts orders the walks. Lu (0960): `0x0E -> 0x0C -> 0x0D`, closing `0x0F`, all literals. Che (0959): `0x0A -> 0x0B`. Gi (0958): `0x0A -> 0x0B -> 0x0C -> 0x0A -> 0x0B`, closing `0x0D` - the `addiu v0,v0,-2` at `0x801F839C` is a **mid-cast rewind**, not a stray step. Sites + walks: [monster-animation.md](../../../formats/monster-animation.md#a-special-attack-can-be-a-chain-of-entries); anatomy: [cast-module.md](../../../subsystems/cast-module.md). |
| What holds the Delilas and Cort casts' arms low on every film seat? | resolved (nothing on the step and rand seat; the plain seat's residue is the frame step) | `disassembly` + `capture` | Blazing Slash's arm `0x16` paces its flame hits on the whole pass's drain (`0x801F8878..0x801F888C`, [cast module](../../../subsystems/cast-module/camera-capture-band-arms.md#prot-0958-blazing-slash)). On `--retail-steps --rand-track` the victim's HP steps match the recording hit for hit, arm `0x16` reads `.997`, and every module arm of the six films reads `.94` or more. Plain, arm `0x16` runs `153` ticks for retail's `96` vsyncs: the [line's end](../../../subsystems/battle-stage-camera/frame-cost-hud.md#a-lines-frames-carry-the-offset) lands late. |
| Spine flag `0x142` (Caruban beat / dolk-dolk2 switch) writer | resolved (disc writers + engine port + oracle) | `capture` | [details ↓](#spine-flag-0x142-caruban-beat--dolk-dolk2-switch-writer) |
| Drake Castle deep interiors (`jouinc`/`jouind`) depth decode | resolved (door-choreography families, not story gates) | `capture` | [details ↓](#drake-castle-deep-interiors-jouincjouind-depth-decode) |
| What moves the evolved-Cort battle off flow `ctx[+0x06] = 0x0C`? | resolved (the boss stage module hands the flow back after its own intro countdown; no input involved) | `capture` + `disassembly` | [details ↓](#the-evolved-cort-flow-park) |
| Which capture bodies still replay their clips ahead of the arms? | resolved (none: every stage site sits in its arm) | `disassembly` | Each `sb ...,0x1DA` on a capture body's caster is placed in the arm that runs it (`caster_stages::CAPTURE_CASTER_STAGES`): Hyper Crush `0x0D` / `0x0B` and Hyper Lightning `0x0D` / `0x0C` on arms 0 and 2, Chaos Flare `8` and Melt Spray `7` on arm 2, Power Charge `0x0A` on arm 0, Bloody Horns `9` / `0x0A` on its director's arms 2 and 3, and Genocidal Cannon `8` on arm 2 (`0x801F6EC8`, behind the countdown gate `bgtz` at `0x801F6DB4`, table word 2 `0x801F6D00`). No row replays at the band's head. [cast-module](../../../subsystems/cast-module.md). |
| What is left of Koru's Ultra Charge film? | resolved (the module band's `rand()` deal) | `capture` | `nilboa_koru_pre_ultra_charge` reads `.811`, `.809` on `--retail-steps` and `.931` on `--rand-track` (phase 1 `.930`): the frame pacing takes no share, and seated on retail's words each pass the cast matches. Harness seats only ([cast-sequence oracle](../../../tooling/cast-sequence-oracle.md#the-rand-stream)). |
| Why does Plasma Strike's victim burn through arm 5? | resolved (the module band's `rand()` deal) | `capture` | Lu's charge clips resolve seven hit events through arm 5 on both sides; retail's block roll blocks all seven, while on the engine's own stream three connect and burn the victim. Seated on retail's words each pass (`--retail-steps --rand-track`), `nivora_duel_pre_plasma_strike` matches all `24` cues (`.917` on either seat alone) and arm 5 reads `.905`: the block rolls draw the same words and land the same verdicts, so the roll is the deal, not a rule. Harness seats only ([cast-sequence oracle](../../../tooling/cast-sequence-oracle.md#the-rand-stream)). |
| Why do Thunder Storm's ribbons fall short of retail's centre? | resolved (the arm's armed wash: its frames build on each other) | `disassembly` + `capture` | Arm 4 arms the wash with `0x202020` every pass, the high half set by `lui a0,0x20` in the delay slot of the switch's branch into the arm (`0x801F6AD4`), so the frame is not cleared: the farthest bucket holds the subtractive quad, and each pass's ribbons land on the passes before. Arm 4 reads `.838`, `.835` and `.839` on the three Gilium films. [cast-module](../../../subsystems/cast-module/camera-capture-band.md#prot-0957-thunder-storm) |
| Why do five enemy casts lose their cues under the console CD timing? | resolved (the module bands' `rand()` deal and one pass on PCSX-Redux's lattice; no cue test reads the step) | `capture` | Engine films under `LEGAIA_BATTLE_CD_TIMING=console` against the PCSX-Redux recordings: Glare keeps its cue, and with retail's `rand()` words seated Kiss of Death (`--rand-at 0x70:4`) plays `3` of `3`, Plasma Strike (`--rand-track`) `.917` as on the default timing, and Doomsday (`--rand-track`) `11` of `11`. Aluru Cannon keeps every cue, one `7` ticks off retail's. [The table](../../../subsystems/battle-stage-camera/frame-cost-cd.md#the-cd-stop-watch). |
| What sheds the rest of Element Strike's burn? | resolved (the golem's two after-image ghosts, while its strike clip runs to its natural end) | `disassembly` + `capture` | The party seats' selector retires when the tint decay arm eases their word back to neutral, `16` battle frames into arm 7, in retail as in the port. Seat 7 keeps `+0x21F = 1` and its clip `1` (committed id `0x11`) `265` vsyncs into the arm, so its ghosts shed fire; `k = 4`'s bare `sb zero,0x1da` (`0x801F8378`) waits for the clip's end. [PROT 0964](../../../subsystems/cast-module/notes-enemy-casts.md#prot-0964-element-change-rogue-wind--thunder--flame). |

### Spine flag `0x142` (Caruban beat / dolk-dolk2 switch) writer

*Status:* resolved (disc writers + engine port + oracle). Evidence: `capture`.

Two records write the flag for the story. A count of matching opcodes reports six.

- **Writers.** rikuroa's post-victory `P2[50]` in the streaming variant MAN (PROT 0157), whose own C1
  gate is `0x142` itself (the self-latching one-shot shape), and dolk2's carrier `P1[0]`, which
  re-asserts it.
- **Not writers.** The other four clean `51 42` / `61 42` arms are **developer flag-menu** rows:
  rikuroa `P1[10..12]` is a nine-flag Set ladder with its mirrored Clear ladder, and dolk2 `P1[1]` /
  dolk `P1[26]` have the same shape. An opcode census cannot tell a story event from a menu row, because both
  decode without errors.
- **Live.** Firehose-caught (`ra 0x801E3598`), and the resident script heap byte-matches the carrier.
  The census must walk the streaming carriers to see it; test `man_variant_carrier_census_disc.rs`.

Port: the engine sets it organically - rikuroa `P2[50]` executes from its own script bytes on the
Battle-to-Field edge (`organic_beat_records_disc.rs`).

### Drake Castle deep interiors (`jouinc`/`jouind`) depth decode

*Status:* resolved - door-choreography families, not story gates. Evidence: `capture`.

- **`jouinc`**'s 58-record `C1=[0x00F]` P2 family is a **busy-mutex door family**: each record SETs
  `0x00F` first and CLEARs it last, so the C1 gate is a mutual-exclusion lock, and the bodies are
  per-door walk-through choreography.
- **`jouind` `P2[10..13]`**'s `0x4BE..0x4C2` band is **per-visit door / lift state**, cleared by
  `jouina P1[0]` on entry - not a later-chapter revisit gate pair.
- **`jouinb P2[6..8]`** is the interior beat band (`0x44E..0x450` latches plus the jouinb-local
  `0x461` state flag).
- The decode depends on the disassembler's whole-nibble operand widths for `0x4C` nibbles 9/A/C/D/F.

Owning page: [script-vm.md](../../../subsystems/script-vm.md) § door-choreography record families.

<a id="the-evolved-cort-flow-park"></a>

### Evolved Cort's battle intro

*Status:* resolved. Evidence: `capture` + `disassembly`

The boss stage module, not the flow ladder, moves flow `0x0C` on.

- The `0x0A` arm writes `0x0B` unconditionally and overwrites it with `0x0C` for formation `0xB5`
  (`0x801D0DE0..0x801D0E14`); the ladder idles on `0x0C`.
- PROT 0968 (loader-B tracker `0x49`) runs a 7-phase intro cinematic off `ctx[+0x289]` (jump table
  at `0x801F69D8`) and writes `0x0B` back at `0x801F713C` (`ra = 0x800564A0`) when a dt countdown on
  its local word `0x801F73F8` expires - 3207 vsyncs later in the capture, with
  `0x0B → 0x14 → 0x1E` following at once.
- A ten-button sweep produces zero writes: no input shortens it.
- Probe `autorun_w4d_cort_flow_writer.lua`.

Owning page: [`battle.md`](../../../subsystems/battle.md#flow-0x0c-is-the-boss-stage-modules-baton).

<a id="noas-stand-in-scythe-wind"></a>

### Noa's position in Scythe Wind

Grade: capture. The frame of `battle_jou_nova_v3_scythe_wind_mid_cast` is not on the replay's camera: PROT 0951's arms `3..=5` re-aim every pass, so the replay's alignment agrees on no component and drops the pose it is given (and a yaw scan of the frame moves nothing). Noa is then drawn `60` px away from retail's. On the walked-back pose the state reads `.942`, and the two other Scythe Wind states follow.

Owning page: [`retail-compare.md`](../../../tooling/retail-compare/displayed-frame-shots.md#a-shot-that-re-aims-every-pass).

<a id="what-stands-the-camera-on-the-windcutter-frames"></a>

### Camera position on the Windcutter frames

Grade `capture`, with the walk `disassembly`. Both Windcutter frames show the case-6 walk ahead of a one-frame shot. The body that fills `battle_doman_boogie_pump_windcutter_mid_cast` depends on where that walk starts: seats 1 and 2 have both spent a Spirit, the selector `FUN_801DABA4` leaves no order behind, and the rule's default takes seat 2.

From that seat's framing, after ten step-`3` passes the eye is still `94` units nearer Gala on the shot's axis; she clears the near gate `0xA1` (`0x8001AEE8`) and fills the frame. From seat 1 she falls under the gate and the frame matches, with the walk's TR z untouched. `FUN_8004DC68` keeping her solid is correct and plays no part.

`battle_rugi_barra_windcutter_mid_cast` is the same walk from the round's first action, starting on the prompt's far framing, whose orbit is a clock the RAM does not date; the yaw is read off the frame. Which of two Spirit seats went last is not in the RAM either (the seats' actor records differ only in their idle clip's phase, and no rule over that is tested). Each capture has a [walk pin](../../../tooling/retail-compare/displayed-frame-shots.md#a-shot-armed-after-the-displayed-frame), which moves no game state.

Owning pages: [`retail-compare.md`](../../../tooling/retail-compare.md), [`battle-action.md`](../../../subsystems/battle-action.md).

<a id="why-death-games-replayed-deal-differed-from-retails"></a>

### Death Game's replayed random numbers

Grade `capture`, with the deal `disassembly`. The replay drew from a different position in the same random stream. A breakpoint on `rand()` (`0x80056798`) over the first vsync of `battle_jou_puera_v3_death_game_mid_cast` logs eight calls: the battle frame driver's discarded draw (`$ra` `0x80046D34`), the deal's six (`0x801F7BEC`), and one after (`0x8004E2C4`). Six draws from the state's own seed word `0x80009010`, one past the driver's, deal retail's `[1,1,1,2]`; from the word itself they deal `[2,1,1,1]`.

The engine also runs the driver's draw ahead of its module tick, so a replay with its stream set to the state's word at action state `0x70`, module phase `0` (`LEGAIA_CAST_RAND_SEED=112:0:<word>`) deals `[1,1,1,2]`, the four cards' labels on retail's pixels; seeded only at the encounter entry, it deals off another position.

Owning pages: [`cast-module.md`](../../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0957-death-game), [`cast-sequence-oracle.md`](../../../tooling/cast-sequence-oracle.md).

<a id="caruban-fire-breath-stills-four-yaw-units-off"></a>

### Yaw offset in Caruban's Fire Breath stills

*Status:* resolved - the displayed pass is an exact root of the walk back; the four units were the choice between its two roots. Evidence: `capture`

On `battle_rugi_caruban_2_` / `_3_fire_breath_mid_cast` the walk back has two yaw roots: at step `3` the oldest re-armed pass of case `0xA` admits two increments, `3` units apart. The image child's forward replay picks between them ([retail-compare](../../../tooling/retail-compare.md#battle-states)): both stills take yaw `3565` (not the lower root `3562`) and read `.994` / `.995`.

A harvest of the same formation with `LEGAIA_SAVE_PRE` (`rugi_caruban_2_pre_fire_breath`, its twin `battle_rugi_caruban_2b_fire_breath_mid_cast`) identifies the pass. The film from the pre-cast state reads the twin's RAM pose (`55` / `3501`, eye `(1065, 5921)`) on vsync `38`, `43` / `3516` one step-`3` pass back, and `22` / `3570`, eye `(1194, 5246)`, focus `(487, 473)` on vsync `32`, the case's first pass, armed off the `0x2A` table's `0` / `3632`.
The walk back's roots there are `22` / `3570` / `1191` / `5246` / `(487, 473)` and `19` / `3573` / `1194` / `5243` / `(490, 470)`: the frame on screen is a root on every component, the lower on all but the eye's height, so each component takes its own and no other value is off. The twin reads `.996` on the replay's pick and on the film's pose alike, and the engine's film holds retail's camera to the unit over the whole band entry.

On the original stills a yaw sweep peaks at `3566` (`.996` / `.996`, against `.994` / `.995` on `3565`). No step-`3` root reaches it from the pass the views give (`3508`: `3 * ceil(g / 6)` takes `3566 - 3508 = 58`, which three does not divide), so the unit is the near bodies' placement, not the camera.

### Xain's frame at Bloody Horns' band entry

*Status:* resolved - the band entry's own table, two arms back, which only a pre-cast state of the same run seats. Evidence: `capture` + `disassembly`

`battle_tunnelc_xain_bloody_horns_mid_cast` is one pass past Bloody Horns' arm 0: the yaw counter `ctx[+0x6DA]` reads `0x202`, one step past the `0x200` arm 0 stores (PROT 0952 `0x801F7204`). Arm 0 frames case 6 on a style it rolls (`ctx[+0xD] = rand() % 4`, `0x801F71D0..0x801F71F8`) and every later `0x70` pass stores `1`, half a turn round ([cast-module](../../../subsystems/cast-module/camera-capture-band-arms.md#capture-walk-in-bodies)), so the frame on screen, two step-`2` passes back, is on neither of the RAM's tables: it is the band entry's `0x6F` ease, and a walk back along the RAM's table runs past arm 0 onto the half-turned side (yaw `2714`).

A harvest run of the same fight with `LEGAIA_SAVE_PRE` (`tunnelc_xain_pre_bloody_horns` at `0x0A`, its twin `battle_tunnelc_xain_bloody_horns_2_mid_cast` seven vsyncs later) shows each pass. Its film reads the twin's RAM pose (`26` / `2991`, eye `(1224, 5090)`) on vsync `28`. Arm 0's pass heads for `1612` (style `0`: `0x200` less the heading `2996`) from vsync `26`, and the displayed frame, vsync `24`, is at `12` / `3105` on the `0x6F` table, where the walk back reads `2719`.

The engine's rule holds through the whole entry: its film from the pre-cast state matches retail's camera to the unit through `0x28`, `0x6E`, `0x6F` and the walk's first passes. A still needs where the cast set out from, which the `0x6E` / `0x6F` ease carries a dozen passes on. Seated from the pre-cast state (`cast_start_source`, `LEGAIA_BATTLE_CAM_START`) with its replay's own pose and ghost bits on the displayed frame, the twin reads `.935`, Noa ghosted as retail draws her ([retail-compare](../../../tooling/retail-compare.md#battle-states)).

The original still has no pre-cast state, and a recording is not byte-repeatable. Its RAM is within `10` units and `5` yaw units of the twin's, so the twin's pre-cast state stands in as its cast start: it reads `.918` (its own replay eases the seed's camera onto yaw `3056` against retail's about `3100`), Noa still solid where retail ghosts her ([retail-compare](../../../tooling/retail-compare.md#battle-states)). Its other residue is Xain's pose on the rings: the walk clip commits inside the lag (cursor ring `16, 0, 0, 288`); posed on the idle one slot older it reads `.871`.

Past the entry the film is pacing, an open frame-step thread ([battle / rendering](../../open-rev-eng-threads.md#battle--rendering)): from the mid-cast state it reads `.947`, and `.986` on retail's own frame steps. Retail opens the walk arm at step `2` (the state's ring holds `371..495`), the engine at `3` (its walk frames cost `600` and more), and Xain's walk stops one step further on, `(-420, 111)` against `(-401, 119)`, which moves every close-up of arms 3 to 5.
The line `0x158` arm 2 cues (`0x801F751C`, `317` vsyncs) loads the frame: retail's arms 3 to 5 run seven-vsync frames under it and reach arm 6 after the clip has ended (cost `563` from vsync `384`, step `3`), while the engine's table arms run their four and arm 6 uses about `100` ticks at step `4` under the clip's load.

Owning page: [`retail-compare.md`](../../../tooling/retail-compare.md#battle-states).

### Megaton Press's band entry `0x6E`

*Status:* resolved - the entry runs retail's step on the census's pricing. Evidence: `capture`

On `nivora_duel_pre_megaton_press` the band entry's passes cost `347`, `349`, `354`, `369` on the leaves' pricing against retail's `355`, `369`, `355`, `362`, all under the `0x1FF` threshold, so the first `0x6E` pass runs retail's step `2` on yaw `2655`, plain and on the recording's steps alike (a step-`3` first pass puts case 6's ease a pass ahead, yaw `2810`). `0x6E` reads `.957` on both, `0x6F` `.986` and the module's arm 0 `.986`.

No seat of the step track is involved. The film's residue is its line-clamped arms ([a module line's frames](../../../subsystems/battle-stage-camera/frame-cost-hud.md#a-lines-frames-carry-the-offset)): `.957` plain against `.985` on the recording's steps.
