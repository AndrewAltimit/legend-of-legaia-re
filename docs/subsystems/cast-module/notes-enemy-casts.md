# Module notes: monster casts (PROT 0935..0964)

Part of [cast modules](../cast-module.md): Power Up, Windhash, Kiss of Death, Bloody Horns, Earthquake, Element Change and Stone Circle. The first section covers rules that several modules share, and the rest go module by module. The later monster casts are on [their own page](notes-enemy-casts-late.md).

A module runs as a chain of numbered **arms**, each a gate on a countdown word plus the writes it makes. A **pass** is one call of the module, covering a frame step of one to four vsyncs. The port splits a pass into one-vsync **ticks**. A **director** is the port's version of an arm chain, and the **fold** is where the port's battle band applies a cast's damage. Film scores such as `.848` compare the port with a retail recording of the cast; `--retail-steps` runs the port on the recording's frame steps, and `--rand-track` / `--rand-at` hold it on the recording's `rand()` words.

## Shared rules

<a id="prot-0943-0945-0949-and-0956-a-director-the-arm-tables-and-a-stager"></a>

### Records seated arm by arm

PROT 0943, 0945, 0949 and 0956 have one shape. The camera arms and the seat writes are in the body, each arm creates its records on its own pass, and the records' op `0x20` calls run the module's stager. `water_crystals_camera`, `water_column_camera`, `lapis_wave_camera` and `water_hazard_camera` carry the arms, with the tables `capture_arm_spawns` and `enemy_cast_stager_spawns`.

A body needs a row in `capture_spawns_per_arm` as well as a countdown table. With the countdown table alone its arms run on time, but the pager seats the whole image on the first tick, so every program runs out within a few ticks and the screen shows nothing of the cast.

### Caster turn onto the target

Most capture-class casts turn the caster onto the target in their opening arm, and every later shot's yaw is measured from that facing. The turn is the bearing `FUN_80019B28` plus a half turn. For the party code `8` the target point is the centroid that `FUN_801DCEAC` measures, and otherwise it is the victim seat. Port: `cast_module_camera::caster_turn_onto_target`.

Every capture-class image that calls `FUN_801DCEAC` turns its caster with it: PROT 0935, 0936, 0938, 0939, 0944, 0946, 0953, 0956 and 0963 (the disc test `capture_target_aim_sites` derives the list from the module bytes). PROT 0937 and 0954 turn onto the seat alone. Sites:

- Hyper Crush, `0x801F6B48..0x801F6B8C`.
- Hyper Lightning, `0x801F6B04..0x801F6B30`.
- Spore Gas, `0x801F6AC4..0x801F6B18`.
- Big Wave's branch of 0946, `0x801F6B04..0x801F6B58`, behind the caster's latch. Call Wave does not turn.
- Terio Punch, the centroid case.
- Water Hazard (0956), `jal 0x801DCEAC` at `0x801F73A0`, bearing at `0x801F73D4..0x801F73E4`.

Without the turn a live cast keeps the caster's previous heading and frames its shots off that. A `*_mid_cast` film does not show the difference, because the state already carries retail's facing. Grade `disassembly`.

Water Hazard shows the size of the error. Every later shot frames `0x800 - facing`, and on `battle_jou_gizam_v3_water_hazard_mid_cast` a turn onto the victim seat's pair instead of the centroid puts the camera `169` yaw units off retail's. Grade `disassembly` + `capture`.

### Compares after the drain

Retail drains a pass's `scalar * step` (or `step`, or `step << 1`) in one `subu`, and every compare after it reads the stored word. The port drains a tick at a time, so a compare made once a pass, or one whose effect belongs to the whole pass, has to read `ModuleCountdown::pass_end`: the word the pass opened on less the whole pass.

These arms compare against something other than zero:

| Arm | Retail | A tick-at-a-time read takes | Film on `--retail-steps`, pass end / tick read |
|---|---|---|---|
| Blazing Slash (0958) arm 22, the paced flame and hit | `0x801F8878..0x801F888C` | the opening tick's word | `.988` / `.958` |
| Megaton Press (0959) arm `0x0F`, the paced hit | `0x801F7EA4..0x801F7EAC` | every tick | `.962` / `.962` |
| Rolling Flare (0950) arm 3, the soft red and the burn | `0x801F7F10`, `0x801F7F30` | the word the tick opened on | `.971` / `.915` |
| Guilty Cross (0944) arm 3, the cross's fall | `0x801F7018..0x801F701C` | per tick: the crossing pass falls only past the crossing | `.9977` / `.9976` |
| Slime Divide (0940) arm 2, the shake's reach | `0x801F7B7C..0x801F7BB0` | one tick's `2` | `.9909` / `.9898` |
| Jedo (0931) arm 7, the spark | `0x801F7298..0x801F72A4` | one tick's drain | `.9809` / `.9808` |

The gates against zero do not need this reading, because a word that crosses zero within a pass crosses it on the same pass either way. Grade `disassembly` + `capture`.

### Last arms that drain twice

Three casts drain their last arm's countdown twice a pass: Bloody Horns' arm 6, Scythe Wind's arm 5 (PROT 0951 `0x5B`) and Rolling Flare's arm 4 (PROT 0950 `0x5A`). Each subtracts `scalar * delta` ahead of the shot, which aims on the drained word (`0x801F7A18..0x801F7A30`, `0x801F8058..0x801F806C`, `0x801F8088..0x801F8090`), and again behind it while the word is still positive (`blez` / `bgtz` at `0x801F7A8C`, `0x801F80C0`, `0x801F80C0`). Past that each waits on the victim's clip. On `dohaty_nova_v2_pre_scythe_wind`'s recording the arm-5 yaw `cd / 8 + 0x900 - facing` falls `6` on a step-`3` pass, where a single drain would give `3`.

The port makes the pass's whole arithmetic on its opening tick (`ModuleCamState::twice_drained_pass`): the aim, the second drain only while the first left the word positive, and the hold while the second does. The pass's later ticks repeat that answer. Draining a tick at a time would aim the shot one tick low at a step of `2`, and would drain again a word that the first drain had already taken below zero (`-24` against retail's `-8` at a step of `3`).

Below zero the aim's `cd / 8` rounds toward zero, as the `addiu 7` / `sra 3` does (`0x801F7C8C`, `0x801F7DC0`). Grade `disassembly` + `capture`.

## PROT 0942 (Power Up)

The caster charges and turns red while the camera pulls out slowly. `cast_module_camera::power_up_camera` carries the `0x52` body (`0x801F7D34`): the charge record and a twelve-frame shot on arm 0, then a `0x100`-frame pull-out under the red tint `+0x21C = 7`. The message bar is raised through the [presentation decode](notes-seru.md) off the image's own `FUN_801D8DE8` call, on the pass that leaves arm 0.

## PROT 0947 (V-Windhash and Neo Windhash)

The caster winds up and swings a blade of light across the stage. The body (`0x801F69F0`) is a chain body with a director, `cast_module_camera::v_windhash_camera`.

### Hidden seats

The caster and the victim are never on screen together. Arm 0 hides every party seat and live monster and shows the caster alone, and arm 2 shows the victim and hides the caster. Arm 0's hide and arm 5's show walk the monsters by count (`3 .. 3 + ctx[+0x01]`, `0x801F6C2C`, `0x801F77D0`), so a fifth monster at seat 7 hides and shows with the row. PROT 0948's two walks do the same (`0x801F6BE8`, `0x801F7140`). Grade `disassembly`.

### The blade

Arms 2 to 4 keep a moving point in `0x801F7B48` and seat the blade's two sides around it, `96` units across its heading: once on arm 2, and on every pass of arms 3 and 4, including held ones. The host seats them once a battle frame, as it does PROT 0962's rays, so the trail's density follows the frame step. Retail's recording runs these arms at step `4` ([the capture table](../battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is)). Arm 3's shot closes on the victim as the countdown falls.

The newest pair of sides sits on the shot's focus. Arm 3 drains the word by the whole pass's `scalar * delta` in one `subu` and only then works out the focus and the blade on it (`0x801F70FC..0x801F7398`). The port therefore seats the blade from the pass's last tick, one set a pass, the pass that leaves the arm included (`CaptureCamArm::spawns_at_pass_end` for arms 3 and 4, `World::module_tick_closes_pass`).

Seated from the first tick of a step-`4` pass, the newest pair would stand about `190` units past the focus, the older pairs would pass the eye, and their sixteen-way split quads would paint broad sheets beside the narrow V that retail holds. Arm 3 reads `.901`, `.862` and `.926` on the three PROT 0947 films, against `.730`, `.704` and `.752` from the first tick. Grade `disassembly` + `capture`.

### The hit

Arm 3's hit bakes one power per action. The `bne` on `+0x1DF != 0xA7` at `0x801F73D8` carries `li a0,0x7b` in its delay slot and lands on the `jal 0x801DD4B0` at `0x801F7414`, so V-Windhash (`0x57`) rolls at `0x7B`. Neo Windhash falls through, rolls a 1-in-4 Curse (`jal rand` at `0x801F73E0`, `rand() & 3 == 0` sets `+0x16E |= 0x1000`) and loads `0xEA` at `0x801F7410`. `CAPTURE_SITE_POWERS` keys the two by action. A module-wide `0xEA` would deal a Spirit-stance Vahn `120` to `133` where `battle_tower_guardian_v_windhash_mid_cast` takes `61`.

The Curse draw comes ahead of the damage call, so Neo Windhash's hit rolls one `rand()` word later (`ticks::chain_pre_hit_roll`, drawn by the band just before the fold). On the seated `battle_korb2_ghost_knight_neo_windhash_mid_cast` film retail draws five words on the hit pass and lands `771`, and the port's stream agrees through the Done band. With four draws the hit would land `807`. Grade `disassembly` + `capture`.

The arm also picks the reaction (`0x801F7474..0x801F74C0`). It is the knockdown `+0x1F1` when the victim's gate byte `+0x1F2` is set or the hit downs it, and otherwise the flinch `+0x1EF`, or `+0x1F0` when that is empty, with the bump `+0x1DC = 1`. The victim then turns away from the caster (`FUN_80019B28` plus a half turn, `0x801F74C4..0x801F74E8`).

The test `v_windhash_hit` runs the arm off the disc beside the port's pass and fold, with the wrapper `FUN_801DD4B0` live on both sides, and the two agree on reaction, HP, bar delta, spirit, Curse and facing. The finisher tests the whole status word for Stone (`+0x16E & 4`, `0x801DE2E4`), and the fold's absorb does the same, so a victim whose Stone bit is set only in the raw half absorbs the hit too. Grade `disassembly` + differential.

## PROT 0949 (Water Crystals)

Freed stands over a disc of sea and freezes the victim inside a shell of ice.

**Sea disc.** Arm 0 seats `0x801F7720` on the caster's own seat (`addiu a0,s4,0x34` / `addiu a1,s4,0x44` at `0x801F6C4C..0x801F6C50`), where its first thirteen calls take the stack's zeroed trios. A `--retail-parts` recording of `battle_jou_freed_v3_water_crystals_mid_cast` holds the node at the caster's `(-600, 0, 825)` from arm 1 on. At the stage origin the disc's far edge would fall short of the horizon and show the stage floor: the film reads `.981` against `.782` there on `--retail-steps --rand-track`, its long arm `.996` against `.726`. Grade `disassembly` + `capture`.

**Ice shell.** Arm 2 halts twelve records by handle (`0x801F8214..=0x801F8240`, walk `0x801F7024..0x801F713C`) and leaves the rest of the pool running. The backdrop `0x801F76BC` has no handle there. `0x801F7720` keeps running and is carried onto the victim's ground through the handle at `0x801F8210` (`0x801F6F48..0x801F6F64`). Port: `capture_arm_halts_records`, `capture_arm_moves_to_victim`.

Against a `--retail-parts` recording of `battle_tunnelc_freed_water_crystals_mid_cast`, the shell's sixteen arm-2 parts match retail's at each paired frame field for field: colour word, level and `+0x7A` ramps, radius and height channels, UV / tpage / CLUT and the `+0x26` spin. The shell's texture page `0x88` and CLUT rows `488` / `490` match the state's VRAM byte for byte.

**Freeze ramp.** The stager (`FUN_801F75BC`) slows and tints the victim and does nothing else: arm `n` stores `(n + 1) * 0x200` in the victim's tint blend `+0x0C` and `7 - n` in its animation rate `+0x21D`. The module's parts call it through op `0x20` inside their own step. One of the sixteen records of arm 2 opens its program on arm `0`, which `FUN_80021B04` runs before it returns, so the first step of the ramp lands in the module's arm-2 pass, ahead of the node ticks that advance the victim's clip. Each later step lands on its caller's pass.

The `--retail-parts` recording of `battle_doman_freed_water_crystals_mid_cast` advances Gala's cursor `32 -> 46` (rate `7`) on the arm-2 pass and steps the rate `7 -> 6` on the pass its clip commit lands. The port runs the stager in the same pass (`World::seat_run_module_placements`, `World::run_water_crystals_stager_now`; [a placed part steps in the placing pass](port-spawns.md#a-placed-part-steps-in-the-placing-pass)). Queued to the module's next tick, the ramp would trail by a pass and the cursor run two ahead. Grade `disassembly` + `capture`.

## PROT 0943 (Curse)

The module holds two bodies.

- **The party-wide cast (`0xB5`).** The cast seats its effect on every party member. Arm 2 seats two records on each party seat (`0x801F6C9C..0x801F6D30`, `capture_arm_party_records`). Its gate drains the bare frame step and its seeds are literals.
- **Curse on one member (`0x40`, `0x801F6EF4`).** Five arms with their own shots, hides and records (`cast_module_camera::curse_camera`).
  - Arm 0 hides every seat but the caster and frames her from the front; arm 1 seats the record `0x801F7770` and pulls back.
  - Arm 2 cuts to the target alone; arm 3 marks it, tints it with `0x3FF003FF`, seats the record `0x801F77D0` and widens the shot. Arm 4 shows every seat again.
  - No arm stores a heading: the caster keeps the one the action's seed gave it. Grade `disassembly` + `capture` (`retockin_skull_knight_curse`).

## PROT 0956 (Paralyzing Wave and Water Hazard)

### Paralyzing Wave (`0x75`)

Arm 2 paralyzes a live victim that is not guarded, and stages the reaction clip on any other. It marks the victim `+0x16E |= 0x400` and takes its turn only when its character record's `+0xF4` word carries neither Numb Guard nor Master Guard (`0x08000000` / `0x10000000` through `+0x6BC`, `0x801F6F80..0x801F6F98`). A guarded or downed victim gets its reaction instead.

- **Caption.** Only the marking branch raises it, and the line is picked by the victim's character id (`0x801F8664` / `0x801F8678` / `0x801F868C`, `World::raise_paralyzing_wave_caption`). Raised by the presentation decode, every victim would read "Vahn is paralyzed.". Retail marks no one on `battle_jou_iota_v3_paralyzing_wave_mid_cast`, where Noa wears Master Guard.
- **Reaction.** The `+0x1F1` store and bump (`0x801F6FA0..0x801F6FB4`) jump past the marking branch, which stages nothing. A marked victim therefore plays no reaction clip and sounds none of its cue track. The fold lands that hit without a reaction (`chain_hit_stages_no_reaction`): on `battle_deroa_iota_v2_paralyzing_wave_mid_cast` the marked Noa sounds no `0x62` or `0x15`, and retail's recording holds no cue at all. A victim the hit downs still takes the dead branch's knockdown.

### Water Hazard

Arm 0 turns the caster onto its target ([above](#caster-turn-onto-the-target)). Arm 2 seats a ring of twenty-four records at twelve bearings, a third and a sixth of `sin` / `cos` off the caster (`0x801F7704..0x801F7838`, `water_hazard_ring`).

Arm 3 waits twice before it latches `0xFF`: for its countdown, then for the seats its target code `+0x1DD` names (`0x801F7C2C..0x801F7DA4`). A party seat has to be idle, or on clip `8` once down. A monster seat has to be idle, or have its colour word `+0x04` at zero once dead. Code `8` waits on the party, and any other group code on the monster row. The host feeds the second wait as `ModuleCamState::target_unsettled` (`World::capture_target_settled`). Grade `disassembly`, held by the capture camera walk.

## PROT 0955 (Kiss of Death)

A pair of lips fills the screen over black, then one even-odd roll decides between a one-point hit and Numb on the victim. `kiss_of_death_camera` carries the body's records and tints beside its shots.

### Arms

| Arm | What it does | Sites |
|---:|---|---|
| 0 | Seats two records on the caster seat (`0x801F9440`, `0x801F94E8`, `a0 = caster + 0x34`, `a1 = caster + 0x44`, scale `0x1000`), the lips of arms 3 and 4. Hides every standing seat (`+0x04 = 0`, `+0x21C = 0xFF` behind the HP test) and shows the caster again | `0x801F87A4..0x801F87C8`, `0x801F887C..0x801F88B0` |
| 1, 2 | Bump a pass counter (`0x801F9D30`, zeroed by arm 0) ahead of the gate and seat the burst record `0x801F9568` on the caster whenever it read odd, keeping each handle in a list (`0x801F9B28`, count `0x801F9D2C`) | |
| 1, leaving | Sets the caster's tint state `7`, the soft red | `0x801F8A28..0x801F8A34` |
| 2, leaving | Halts every listed record, the burst this pass has just seated (`0x801F8AB8`) among them, so that one never shows | `0x801F8B14..0x801F8B60` |
| 3, leaving | Shows the victim (`+0x04 = 0x20080200`, `+0x21C = 0`) and hides the caster (`+0x04 = 0`, `+0x21C = 0xFF`), so arms 4 and 5 frame the victim alone | `0x801F8C24..0x801F8C50` |
| 4, leaving | Draws the roll, the body's only `rand()` | `jal 0x80056798` at `0x801F8CBC` |
| 5 | Waits out its word, then the victim: a standing one back on clip `0`, a fallen one on clip `8` (the hit can down a victim on `1` HP). Then stores `0xFF` | `0x801F8E14..0x801F8E80` |
| `0xFF` | Shows every combat slot whose HP `+0x14C` is non-zero | `0x801F8E8C..0x801F8ED4` |

The band holds arm 5's wait in `cast_module_ticks::gated_hit_arm`, settle `Victim`. The wait's monster-victim half is unreachable, because the target shape `0x44` aims at a party seat. Grade `disassembly`.

A `--physical` film of `battle_map01_lippian_kiss_of_death_mid_cast` reads `.815` frame by frame with the arms' records and tints (arm 4 `1.000`, arm 3 `.880`), and `.449` when the records go in together on the band's first tick and the victim is not hidden. Grade `disassembly` + `capture`.

### Roll

An odd word is a miss that marks Numb, and an even word is a hit (`andi v0,v0,0x1` / `beq` to the hit branch at `0x801F8CC8`). Both branches leave arm 4 for arm 5, so the generic presentation decode cannot tell them apart.

- **Miss.** It raises the message bar (`0x800774AC = 0x801F9A9C`, `FUN_801D8DE8(0x5B, 0)` at `0x801F8CD4..0x801F8CE0`) and throws no numeral. The port raises the line by hand (`MESSAGE_BAR_BODIES_PORTED_BY_HAND`, `KISS_OF_DEATH_MISS_LINE`).
- **Hit.** It writes one point of damage and throws a `1` over the victim: `FUN_801F44A0(1, seat)` at `0x801F8D6C`, behind the Stone guard at `0x801F8D60` that also gates the HP write (`World::run_cast_module_code`'s PROT 0955 arm). It is also the only branch that cues sound. The leg adds the point to `+0x10` and writes the HP itself (`0x801F8D78..0x801F8D9C`) with no damage finisher behind it, so nothing raises the readout flag `DAT_8007B64C` and no `DAMAGE` line opens: both recordings show the victim alone through arm 5 and the HP-bar settle. Port: `BattleHitFx::numeral_only`, which `BattleHud::push_numeral` takes without the cluster count. Grade `disassembly` + `capture`.

With the victim hidden until arm 3's cut, the line on the miss only and one draw on the leaving pass, the film reads `.848` (arm 5 `.883` against `.770`, the HP-bar settle `0x51` `.793` against `.688`). Grade `disassembly` + `capture`.

### Recordings of the roll

The two recordings land on different branches. Retail's roll on the `map01` film is `rand() = 20064`, even, the hit (probe at `0x801F8CC4`, from the seed word `0x4DE7668F`), and both sides play five matching cues. The `--physical` film of `battle_map02_lip_kid_kiss_of_death_mid_cast` is a miss: no cue on retail's side, and every HP as it was.

On the port's own stream the Lip King film rolls a hit instead (`9999` to `9998` on the victim) and plays three cues (`0x5C`, then `0x17` twice, from arm 5's first pass). Held on retail's word (`--rand-at 0x70:4`: the arm-4 draw reads `7791`, odd) the port plays none, and arm 5 reads `.914` against `.809`, the Done tail `.902` against `.804`. The difference comes from the replay harness's `rand()` stream and not from the cast. Grade `capture`.

### Frame steps

Retail runs arms 1 to 4 at frame step `4`, because the lips and burst records fill the frame, and arm 5, the victim alone, at `2`. The port takes the steps from the capture band's table (`cast_module_frame_step::CAPTURE_ARM_STEPS`). With the roll held on retail's draw the film reads `.859` on the ordinary step and `.886` on these (module phase 1 `.826` against `.692`, phase 2 under the pull-in `.689` against `.649`). Arm 0's table and countdown at the film's gate are the replay's, which keeps arm 1 a pass long. Grade `capture`.

The pass count decides which word the roll draws. Arm 3's gate re-arms the countdown `0x801F9D28` by `scalar << 7` (`0x801F8C34..0x801F8C40`), and arm 4 drains `scalar * step` a pass (`0x801F8C6C..0x801F8C98`, the step `0x1F800393`). Retail's arm 4 runs `34` passes. The last ones run at step `3`, once the caption's disc read stops loading the frame (vsync `445` on this film, `448` on Lip King's, `444` after the line's start) and the frame cost falls from the clamp to about `595`.

The table therefore drops the arm to `3` after `27` passes (`CAPTURE_ARM_READ_TAILS`); `26` to `28` roll retail's hit on both recordings, and both films read cue `1.000` ([the oracle](../../tooling/cast-sequence-oracle.md#what-each-side-records)). At `4` throughout, the arm would run `32` passes, draw the roll two words early and miss. This is the step table's per-arm reading ([the frame step](../battle-stage-camera/frame-step.md)). Grade `capture` for the count, `disassembly` for the drain and the roll.

### Lips texture

The lips sample the side-band page rather than the module image. Record `0x801F9440`'s sprite names tpage `0x88` (8bpp at `(512, 0)`) and CLUT `0x7A00` (row 488), which the applier fills from `readef.DAT` on the caster's own turn ([battle_sideband_textures](../../formats/summon-readef.md)).

In a mixed formation the page holds whatever monster acted last, so the port streams each monster's group on its turn. With the formation's groups written once in seat order, the Lip King fight (`[0x21, 0x44]`) would draw a development placeholder page in place of the lips (`.552`, against `.765` streamed on each turn).

## PROT 0952 (Bloody Horns)

The caster throws the victim into the sky, and the hit lands as the victim falls back. `cast_module_camera::bloody_horns_camera` carries arms 2 to 6 of the `0x5C` body (`0x801F7118`); arms 0 and 1 are the walk into reach.

| Arm | What it does |
|---:|---|
| 2 | Slows both seats to rate `1` and cuts to the caster on clip `9` |
| 3 | Re-aims its shot every pass and stages clip `0xA` for when `9` ends. On its gate the caster returns to full rate and the victim flinches |
| 4 | Turns the shot onto the victim, who rises three drains a pass for `0x40` passes |
| 5 | Sets the height to `-0x1400` and drops it at eight drains a pass, so the victim falls over `0x50` passes. On its gate the hit lands with the victim turned off the caster |
| 6 | Follows the victim's body through the knockdown |

The arms also hold both seats against the clips' root motion. Arm 0 saves the victim's pair (`0x801F7218..0x801F723C`) and arms 0 to 2 write it back. Arm 2 saves the caster's, and arms 3 to 5 write both back every pass.

Arm 6 drains [twice a pass](#last-arms-that-drain-twice). Its poll (`0x801F7AB4..0x801F7AE4`) passes a live victim on clip `0` and a fallen one on `8`. The hit clamps the roll to the victim's HP (`0x801F796C`), as `cast_module_ticks::apply_hit_floor_zero` does, compared on rolls either side of the HP.

### Scythe Wind's caster turn

In the sibling body Scythe Wind (PROT 0951), arm 2 writes the victim's saved pair back and turns the caster onto the victim's body pair: `FUN_80019B28(victim[+0x40], victim[+0x3C], caster[+0x38], caster[+0x34]) + 0x800` at `0x801F7B3C..0x801F7B64`. Its shot reads the turned heading, and arm 4's hit turns the victim off the caster (`0x801F7FEC..0x801F8004`).

Every later shot's yaw subtracts the caster's heading. A turn onto the live pair would leave the Done band's case 6 some `20` units of yaw off retail's. On retail's frame steps the `dohaty_nova_v2_pre_scythe_wind` film reads `.854` with the body-pair turn and `.841` without (arm 4 `.840` against `.822`, `0x51` `.824` against `.796`). Grade `disassembly` + `capture`.

## PROT 0935 (Earthquake)

Pairs of rocks burst from the ground while the camera shakes. The caster turns on its target and holds the shot pitch `0`, yaw `0x800 - facing`, TR `(0, 0x600, 0xA00)` while clip `9` plays.

| Arm | What it does |
|---:|---|
| 1 | Waits for the clip's window to run once, drops the rate to `0` and seats seven records around the caster |
| 2 | Pins the node cursor at `0x130` |
| 3 | Walks TR y and z until the node reaches `0x160` |
| 4, 5 | Shake TR y on the pass word's low bit and burst a rock pair a battle frame, at a point off two `rand() % 1023 + 0x100` draws whose quadrant walks with the same word |

Arms 3 and 4 re-arm their countdown by `step << 8`, not `scalar << 8`, so the rock arms last as long as retail's frame step says.

### Clip window

The window that arm 1 waits on is written by the module. Arm 0 writes clip `9`'s action entry through the caster's monster record (`*(0x801C9348 + (seat - 3) * 4) + 0x70`, entry `9` of the `+0x4C` array): `+0x85 = +0x86 = 0x13` (`0x801F6BCC..0x801F6C00`), which parks the clip on frame `0x13`. On the first pass the cursor reaches `0x130` the park spends the overshoot from the `0xFF`-cycle budget, `+0x21B` leaves `0xFF` (`0x800477A4..0x800477E8`), and arm 1 runs.

On its pass arm 2 puts the window back at `0x16..0x21` (`0x801F702C..0x801F7060`). It also moves the start to `0x20`, unless the first formation monster is Van Saryu (`0x89`, `0x801F7064..0x801F70A4`), so a Rock Lizard's clip loops on frames `0x20..0x21` through the rock arms.

The disc entry reads `0x16..0x21`. Without the park the clip would run on to frame `0x21` before the counter moves, arm 1 would hold `17` step-`4` passes where retail's holds `11`, and every later arm would open six passes late. On `nilboa_rock_lizard_pre_earthquake`'s film arm 1 runs retail's `43` game frames, and the `rand()` draws from the cast's begin agree with the recording's up to arm 4's opening. `battle_jagaroom_van_saryu_earthquake_mid_cast`'s film, which seats the state's own stream, reads `.977`. Grade `disassembly` + `capture`.

### Dust puffs

Each rock pass ends on a dust puff at the rocks' point and yaw: `FUN_801DFDF0(2, &point, yaw)` (`0x801F7698..0x801F76A0`, arm 5's at `0x801F7A40`). The puff's particles draw two `rand()` words each as they spawn (`0x801DFF64` / `0x801DFFCC`), and the pool walker draws more each frame (`0x801E01CC`). The module tick runs ahead of the frame's pool walk, so the port gives the new puff the sweeps that the tick's walker already gave the rest.

A `rand()` watch of the Rock Lizard recording reads `24, 26, 28, 28, ..` draws a battle frame through arm 4, and the port reads the same series. Without the puff it would draw `4`. Grade `disassembly` + `capture`.

## PROT 0964 (Element Change, Rogue Wind / Thunder / Flame)

A Rogue, which is a crystal, changes its element with `0xAF` and strikes with `0xB0`..`0xB2`. `0xAF` cuts to the caster, then hides every party seat each pass while TR z creeps. `0xB0`..`0xB2` run one body: arm 1 branches on the AI counter `0x801C8FE4`, the roll Element Change last accepted, into three six-arm variants of one shape. The camera walks and cuts sit on the same `k`, the arm's index within its variant, and only Wind's first two walks and first cut differ.

### The golem

During a strike another creature, a golem, stands in for the crystal. Arm 1's pass calls `FUN_801F19EC` on the stream of the [group Element Change wrote](../../formats/summon-readef.md). The golem takes seat 7 on the caster's seat, the pool is flushed and the crystal hidden (`+0x21C = 0xFF`, `+0x04 = 0`, `0x801F6E90..0x801F6EA0`). The group's texture page is what the flame, wind and bolt sheets of arms `k = 1` on sample (CLUT row 489, tpage `9`). The port writes it on the strike's arm 0, in place of the per-turn seed.

Arm `k = 5`'s pass flushes again, takes the golem off (node `+0x10 |= 8`, HP `0`) and lights the crystal in the element's colour with `+0x0C = 0x1000` (`0xFFC00`, `0x3FF00000`, `0x3FF`). The hold state `0xFF` keeps that word until the `0xFF` arm clears it.

<a id="the-golems-rate-is-the-last-strikes-leftover"></a>

**Animation rate.** The first strike of a battle opens the golem at a quarter rate, and every later one at half, because the previous strike leaves a staged clip behind:

- The `0xFF` arm stages seat 7's idle with the bump (`sb zero,0x1da` at `0x801F8880`, `+0x1DC += 1` at `0x801F888C..0x801F8898`) after `k = 5` took the node off. No tick consumes the bit, and the installer leaves `+0x1DC` alone.
- The next golem's first node tick, on the install pass, finds bit 0 up (`0x800478F4`) and commits the staged idle. The commit's decay row raises the installer's rate `2` to `4` (`0x8004B080..0x8004B090`), and the golem idles at `4` from cursor `0`.

A `--watch` recording of `rugi_rogue_pre_rogue_wind` holds the installer's store (`0x801F1DFC`) and the commit's on one vsync, and the state's seat 7 reads `+0x1DC = 1` before the cast. `rugi_rogue_pre_rogue_flame`'s state reads `0`, and its golem runs at the installer's `2`. Port: `BattleState::creature_seat_restage`, raised by the chain's `0xFF` stage on the bare seat and spent by `World`'s creature spawn. Grade `disassembly` + `capture`.

**First advance.** The install pass's own node tick spends the bit, so the golem first advances on the pass after its seat. `rugi_rogue_pre_rogue_thunder`'s recording seats the golem at vsync `286` and reads cursor `16` at `290`, then `28`, `40`, `52` a pass. The port gives the golem that seat-pass tick (`World::run_seat_pass_node_tick`) and reads `16`, `28`, `40` from the same seat. Ticked only from the next pass, the golem would stand one keyframe behind for the rest of the cast, its limbs up to `1.4%` wider on screen and a share of its semi-transparent packets linked a bucket deeper. Grade `capture`.

### Element Change's flame cones

The cones turn with the passes. Arm 0 seats the emitter `0x801F8EB8` on the caster's `+0x34` trio and `+0x44` angles (`jal 0x80050ED4` at `0x801F8AB0`). Its program sets the yaw rate `+0x82 = 0x10 << 3` (op `0x04`) ahead of its loop, so the part tick's motion block turns it `(+0x82 * delta) >> 6` on every pass. Every eleven units its op `0x20` has the stager `FUN_801F8BF8` seat a cone (`0x801F8EDC` / `8F38` / `8F94` by the roll) on the emitter's current `+0x24` angles (`0x801F8C88..0x801F8E18`), and the cone keeps that yaw. A cone's yaw therefore sums every frame step since arm 0.

On `battle_rugi_rogue_element_change_mid_cast` the battle primitive census (`LEGAIA_DIAG_BATTLE_PRIMS`) matches both of the state's tables packet for packet on the replay's own frames: the six cones' `192` additive `GT4`s, their colours and buckets. Each cone's quads lie up to `10` pixels off, ring by ring, because the RAM's emitter and cones stand `48` units (three vsyncs) ahead of the replay's while the waits, radii and levels are equal. The capture harness seats the cones and the emitter from the RAM (`ELEMENT_CHANGE_CONE_RECORDS`, the emitter only beside a live cone, since PROT 0958 shares its address), and the still reads `1.000` against `.974`. Grade `disassembly` + `capture`.

<a id="the-screen-holds-a-cone-neither-kept-table-links"></a>

**Dying cones in a capture.** The displayed frame can hold a cone that neither ordering table in the state links. Each cone fades out at `+0x90 = 512` (`64` a vsync on its `+0x78` level) and dies when its last wait runs out, the oldest first, one every three passes. A killed part stays on its list with `+0x10` bit `0x8` and is not ticked again, so its words are those of its death pass.

In that state the oldest cone holds wait `-8` and level `0x1000` beside siblings at `0x200 .. 0xE00`. The newest table draws six cones at the RAM's levels (inner red `111 .. 15`), the one before six at a pass younger (`119 .. 23`), and neither links the dead one, so it died on the pass before the RAM's. The displayed frame, two passes back, drew it one pass before its death at level `0xF00`. Without it the fan stands a red step or two short over its whole width. The capture harness seats such a cone with every word one pass short of the lag (`part_killed_on_screen` in `retail_compare_battle/ram_read.rs`), and the still then matches retail's frame pixel for pixel. Grade `capture`.

### Opening rays

Arm 1 holds the ray emitter `0x801F8FF0` through its countdown. Every eleven units its op `0x20` calls `FUN_801F8BF8`'s arm 1, which creates four `0x801F9008` rays on six `rand()` draws each.

**Origin.** Arm 0 seats the emitter on the caster's display trio (`FUN_80050ED4(caster + 0x3C, caster + 0x44, ..)` at `0x801F6C70..0x801F6C94`), not its live pair. `+0x3E` is the height the pose decoder raises by the pose centroid (`0x8004A430..0x8004A458`), so the rays fan out of the crystal's middle, `(28, -388, 1007)` in a `rugi` capture. From the floor seat their origin would be under the HUD.

**Flush.** The pool flush `0x801F6E34` and the white `0x801F6E74` sit past the countdown test `0x801F6E2C`, on the arm's leaving pass, so the fan lives the whole arm. The flush reaches only the pool's words. Arm 0 creates the white glow `0x801F9058` and the element's coloured one (`0x801F90BC`, `0x801F9120`, `0x801F9184` by the roll) straight through `FUN_80021B04` (`0x801F6CAC`, `0x801F6D28`) and not through the pool wrapper the emitter takes (`0x801F6C94`), so both glows outlive arm 1's flush and the `k = 5` ones (`ELEMENT_STRIKE_FLUSH_SPARES`).

A `--retail-parts` recording of `rugi_rogue_pre_rogue_wind` holds the glows at `(0, 0, 128)` through the Wind run's arm `0x32`, the green one's radius `+0xB6` shrinking `510` to `134`, while the flush pass halts every other part. Grade `disassembly` + `capture`.

**Shape.** Each ray is a default-arm fin (shape `1`, one column), whose three vertex pairs stand `+0xC8 >> 3` apart, so its length channel sets its width. The record's program fades it in and widens it at `+0xCA = 96` for one wait of `248`, then narrows it at `-96` while it fades out, and halts (`0x0D -128`, `0x1C 12`, `0x09 31`, `0x1C -12`, `0x0D 128`, `0x09 31`, `0x08`).

The arm's phase store sits behind the branch on the last roll, which the presentation decoder reads as `Every`. The decoder marks the flush and the white past the countdown test conditional ([port-presentation.md](port-presentation.md#sites-on-an-arms-way-out)).

### Thunder's closing arm

**Spray.** Thunder's `k = 5` arm (phase `0x69`, `0x801F75F8`) seats its spray every pass ahead of the countdown test, in two rounds (`s8 = 0, 1`, `sltiu v0,s8,0x2` at `0x801F7710`, port `THUNDER_SPRAY_ROUNDS`). Each round draws `x = 0x80 - rand() % 257`, then `y` the same way, and seats `0x801F9AD0` and `0x801F9B20` at `(x, y, 0x100)`. With both rounds all `48` passes end on retail's `rand()` word. With one, every pass draws two words short (`57` against `59`, `27` against `29` on `rugi_rogue_pre_rogue_thunder`), and the arm reads `.795` against `.823` on `--retail-steps --rand-track`. Grade `disassembly` + `capture`.

**Closing shot.** The cut on the leaving pass frames the spray's last point. The point is the arm's stack trio `sp+0x20`, and the cut hands the same trio to the shot builder as its focus (`move a2,s1` at `0x801F77B4`, `jal 0x801D829C` at `0x801F87C8`). The shared tail stores the caster's negated `x` and `z` over it (`0x801F8798`, `0x801F87A8`), and nothing stores `sp+0x22` after the last round's `y` (`0x801F76F4`), so the shot sits up to `128` units above or below the floor, on that pass's last draw. Flame and Wind draw nothing into the trio and cut to height `0`. With the height `rugi_rogue_pre_rogue_thunder__B1` reads `.9911` against `.9842` on `--retail-steps --rand-track` (arm `0x6A` `1.000` against `.920`). Grade `disassembly` + `capture`.

**Arc ring.** Arm `0x68`'s leaving pass seats eight `0x801F9A34` ribbons round the caster (`0x801F73C8..0x801F7460`) and gives each its own random seed, `+0xB8 = 0x56CE - (k << 5)` (`sh v1,0xB8(v0)` at `0x801F7458`), over the `0x3039` its `DK4_RIBBON` op wrote. The seed is the ribbon's own `rand()` stream, so it picks every segment of the arcs that fill the `k = 5` frame. Left on `0x3039`, the eight ribbons would draw the same arc.

A `--retail-parts` recording against `LEGAIA_DIAG_CAST_PARTS` holds seeds `22226, 22194, ..` (one channel-rate step on) where the op's seed reads `12349`. The port's store is `seated_ribbon_seed`, which also carries the runs of Ozma and Death Game (`ozma_ray_seed`) and Gilium's six-ribbon ring (`0x801F928C`, `0x801F6F50`). With it `rugi_rogue_pre_rogue_thunder__B1` reads `.936` against `.903` (arm `0x69` `.876` against `.736`), and `.968` against `.927` on `--retail-steps --rand-track` (arm `0x69` `.998` against `.828`); `s95` reads `.982` against `.981`. Grade `disassembly` + `capture`.

## PROT 0941 (Stone Circle, `0xB9`)

Standing stones rise in a circle and strike the party. Despite the name the cast petrifies no one: the image has no store to `+0x16E` and no call to the applier `FUN_800402F4`. Its strike calls the bypass wrapper `FUN_801DD4B0` with power `0xC0` on each party seat that stands and is not Stoned (`0x801F6F68..0x801F6FAC`).

**Arm 1.** The charge record's part calls the stager, which seats the column. Arm 1 hides the party, then cuts up to pitch `0x200` over the origin and seats three records at each of eight ring points, a `rand() % 8` slot landing on each one's `+0x54`. The hide is two stores per seat on every held pass, `+0x04 = 0` and `+0x21C = 0xFF` (`0x801F6B94`, `0x801F6BA0`), and the cut writes `0x20080200` and `0` back (`0x801F6C70`, `0x801F6C7C`). The draw tick reads the colour word, so the `+0x21C` byte alone would hide nothing.

**Dust.** Each stone's record spawns effect `3`, thirty-two puffs at its foot, eighteen to twenty-eight vsyncs after the last stone's. The pool's `128` children fill by the fourth stone, so which puffs are dropped depends on the order the masters take slots within a pass ([a spawn ahead of the walk](../effect-vm.md#a-spawn-ahead-of-the-walk)).

**Pool halts.** Arm 1's pass halts the part pool (`jal 0x80050E74` at `0x801F6BF0`) ahead of the cut and the ring, so the charge and its column are gone once the stones rise. Arm 3's pass halts it again (`0x801F71D0`). The port marks both passes `flushes_pool` (`stone_circle_camera`). Without the halts the column would stand beside the stones through arm 2 (arm 2 reads `0.790` with them against `0.784`, arm 4 `0.915` against `0.906`). The remaining difference is which stones are up, since each rises off its `rand() % 8` slot.

**Arm 2.** The pass seats six records, the emitter `0x801F8154` last (`0x801F6ECC..0x801F6F44`), then lands the hit and spawns two screen fades (`jal 0x80024E80` at `0x801F70E4` and `0x801F7120`), which link behind the emitter. Because the emitter is not the last part on the list when its first step calls the stager for a ground ring (`0x801F8184`) and a ray burst (`0x801F81C8`), the list walk reaches both on that frame. A `--retail-parts` recording first shows them one level step along, as every later pair is. The port marks the arm `capture_arm_fades_behind`. Without the mark the first ring and burst would run a frame behind through arm 3 (the film's arm-3 moment `2.07` against `0.68`, `exact` `.9685` against `.9744`).
