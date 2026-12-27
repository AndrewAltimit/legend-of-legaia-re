# Cast modules: capture-band camera arms and bodies

Part of [cast modules](../cast-module.md): what each capture-class cast module does with the camera, the fighters and its hits, one body at a time.

A module runs as a chain of numbered **arms**, each a gate plus the writes it makes. A **pass** is one call of the module and covers a frame step of one to four vsyncs; a **body** is the tick of one spell inside a module. `s = scalar` per vsync, and a **case** is a framing of the battle camera `FUN_801D5854`. Film scores such as `.983` compare the port with a retail recording. `--retail-steps` runs the port on the recording's frame steps and `--rand-track` on its `rand()` stream. Grades are `disassembly` + `capture` unless a paragraph says otherwise.

<a id="the-camera-reaches-the-hit-through-the-ribbons"></a>

## Thunder Storm (Gilium)

In Gilium's Thunder Storm the camera position changes how much damage the cast does, because it changes how many random numbers the lightning ribbons use. A ribbon draws `7` words for its bottom segment and `4` for each chained one, and the number of segments depends on where its projected anchor is under the GTE view the pass inherits ([the streak ribbon](../battle-actor-rendering.md#move-fx-streak-ribbon-fun_801e1d98)). The ring's radius, its height and the camera's TR z therefore all change the count, and the hit at the end of arm 5 rolls on the words that are left.

The port computes the same anchors, corners and seeds as retail call for call (`thunder_storm::ring_step`, `World::seat_storm_scatter_pairs`, the early draw at the arm's hit), checked against a `--ribbon-trace` recording that logs each call's seed, anchor, corners and GTE view ([oracle](../../tooling/cast-sequence-oracle.md#the-rand-stream)). Three details matter:

- The ring word steps by the whole frame step once a pass. Stepped one a tick, a step-`4` pass leaves the ring three words short.
- Each scatter height is `0x80 - rand() % 257`; a `% 255` reading of the divide gives other heights.
- On a pass whose countdown opens on its first tick, the scatter draws ahead of the hit.

On `--retail-steps --rand-track` both recordings of `battle_jouind_gilium_lv3_thunder_storm_mid_cast` give retail's three damage numbers, `134` / `128` / `160` and `148` / `148` / `156` (`159` / `160` / `147` without those three). The GTE view at the call is the pose the previous pass left, and the port reads the same pose.

### Scatter sparks

Arm 6 creates its scatter pairs (`jal 0x80050ED4` at `0x801F7834` / `0x801F784C`) ahead of the loop that stores the fade word into every pooled part (`sh a0,0x78(v0)` at `0x801F78D4`). A pair created on the pass therefore takes the fade over the level its own `CTRL_74` set. The two sides' `parts.csv` agree: every retail spark reads the fade plus one ramp step. Created after the store, fresh sparks would stay at full brightness through the fade-out as a ring of blue discs. In the right order arm 6 reads `.855` against `.772` on `chitei2_gilium_thunder_storm`.

The scatter's density follows the frame step. Retail reads step `4` through arms 4 to 6 and the engine's default is `2`, so the engine creates twice retail's sparks a vsync ([the frame step](../battle-stage-camera/camera-action-shots.md#the-battle-frame-step-is-the-frames-own-cost)).

### Frames that build on each other

During arms 4 to 6 the screen is not cleared between frames, so the ribbons accumulate into a white cloud on a lavender wash. Each of the three arms starts the wash every pass: `0x202020` on arm 4 (its high half set in the switch's delay slot, [presentation calls](port-presentation.md)), `0x102010` on arms 5 and 6 (`0x801F7324`, `0x801F76C4`). The farthest bucket then holds the subtractive quad instead of the opaque clear. A retail ordering table of arm 4 rasterised on black shows only thin ribbons on a dark field. Built on the previous frames, arm 4 reads `.838`, `.835` and `.839` on the three Gilium films (`chitei2`, `jouind_lv3`, `noaru_lv2`), against `.58` on a cleared target.

The first pass that keeps the buffer builds on a page from before the arm, because arm 3's exit pass draws on the opaque clear and arm 4's body starts the wash from the pass after. Retail's frames therefore alternate between the white page arm 3's exit drew and the dark one before it. Read off `noaru_lv2`'s left edge, retail's passes go `208`, `144`, `160`, `52`. With the frame ring seeded from the last frame only, the engine's read `214`, `231`, `165`, `136`. With the ring kept from the module's residency ([renderer-port](../renderer-port/overlay.md#a-casts-frames-build-on-earlier-ones)) the early pairs read `159` against `160` of luma and arm 4 `.862`.

<a id="prot-0959-megaton-press"></a>

## 0959 Megaton Press

Megaton Press (`cast_module_camera::megaton_press_camera`) plays the whole cast on the line between the two fighters. Arm 0 places the caster at `(0, 0x140)` facing `0x800` and the victim at `(0, -0x140)` facing `0`, stores yaw `0`, TR z `0x1000` and the focus at the origin into the globals, then starts a `0xC`-frame shot behind the caster at `3/4` of the framing depth. The later arms move the globals directly. The anim-rate stores are part of the same seat writes, and the director's table carries each one.

| Arms | Camera and seats |
|---|---|
| 1..6 | TR z `+s/2`; arm 3 spins the yaw `4s` a vsync, a full turn over its `128`-vsync dwell, and cuts back to `0x800 - caster` as it passes |
| 4..6 | Three one-frame cuts on the caster's body point; arm 4 also hides the victim (`+0x04 = 0`, `+0x21C = 0xFF`) and arm 6 shows it again |
| 7, 8 | Climb: TR z `+16s`, TR y `-4s`, pitch `+s/8` |
| 9 | Shake: the word `0x801F9628`, seeded `0x100` by arm 8, decremented by the frame step and added to TR y with an alternating sign once a battle frame |
| `0xA` | Cut onto the sinking victim |
| `0xB` | The caster's jump, height `-(sin(12 w) * 1920 / 4017)` off the same word, now a clock |
| `0xD` | Dive: focus z `+2s`, TR z `+28s`, the caster moved `-s/4` in z |
| `0xE`, `0xF` | The victim rises back to the floor; cut to its landing |
| `0x11` | Places the pair at `z = 0x200` / `-0x200` |

**Victim height in arm `0x0A`.** The arm's last pass sinks the victim by its whole step ahead of the gate (`0x801F75BC..0x801F75C8`) and only then stores its height `-0x780` (`0x801F7674`). The port's pass changes arm on its first tick and repeats the held arm's seat moves for the ticks it owes (`World::repeat_module_seat_moves`), so a passing tick's store takes that axis out of the repeat. Repeated, the victim would sink again after the store: Gala would be `24` units under Che through arms `0x0B`..`0x0E`, which shows as Che drawn `8` pixels off.

On retail's steps the film's arms `0x0B` and `0x0C` read `.999` against `.950` and `.899` with the repeat, the cast `.978` against `.966` (checked against a `LEGAIA_RAM_AT` image of the victim's `+0x36`).

**Staged clips.** The body's `+0x1DA` stores are arm 4 (`0x0A`, `0x801F6F40`), arm 7's victim knockdown (`0x801F7278`), arm `0x0A` (one up, `0x801F768C`), arm `0x0F` (`0`, `0x801F7FDC`) and arm `0x11` (the victim, `0x801F81AC`). Arms 5 and 6 bump `+0x1DC` with the byte unchanged (`0x801F7038`, `0x801F7120`). Bit 0 commits the staged byte, so clip `0x0A` restarts on each and is still playing through arm 10. Only arm 7 stages a reaction, so the hits at `0x801F7A90` and `0x801F7EBC` land on the victim still in its get-up clip and make no sound. `nivora_duel_pre_megaton_press` reads `.730` with cues `1.00` with these stores, against `.647` with cues `.46` without; `--rand-track` `.772` against `.671`.

### Hits

The cast lands eleven hits. Arms 7 and `0xD` land one each at power `0x80`. Arm `0xF` lands a hit (`FUN_801DD6B4(0x30)`) on every pass the threshold word is at or above the countdown, and lowers the word `scalar << 5` each time; with arm `0xE`'s `+ scalar << 8` that is nine hits.

The director names each hit (`CaptureCamArm::hit_site`) and the band lands it in-tick, `FUN_801DD6B4(power, ctx[+0x13], 0)` on seat 0 with the shape-A clamp, pushing the raw roll as its popup first; the fold is waived. Every hit stores `0` into the readout flag `DAT_8007B64C` and arm `0xF`'s pass raises it to `0x78`, so the cluster opens once, already reading `11 HIT` ([battle-hud.md](../battle-hud.md)).

The damage depends heavily on the Spirit stance. In the captured duel Gala is in the stance (`+0x1DE == 4`): the defender roll doubles in `FUN_801DD864` and the finisher halves the net, which puts the `0x80` hits at `67` / `71` and the `0x30` hits at `24..30`, `378` in all. Unguarded, from `nivora_duel_che_vs_gala_start` (the monster-pick probe), it lands `218`, `238` and nine hits of `~145` on a full `1446`-HP Gala and defeats him. Che casts it on every round whose mode counter `ctx[+0x28A]` reads `2` mod 3 (the monster AI's `0xA2..=0xA4` arm), so a player guards that round.

### Close and jump rate

Arm `0x11` closes the cast: caster to `z = 0x200`, victim to `-0x200`, both rates back at `8`, and a living victim staged to idle with the `+0x1DC` bump (`0x801F81A8..0x801F81B4`, behind the HP test at `0x801F8158`; `MEGATON_PRESS_CHAIN`). The bump cuts the knockdown the victim has held frozen since arm 9, so state `0x71`'s settle test, which waits for a live target on clip `0`, passes on its first pass.

The engine plays a reaction on its own channel, so the view cuts it to idle when a non-acting seat comes back staged `0` with the bump (`World::cut_battle_reaction_to_idle`). Without the cut the engine's `0x71` holds `54` ticks on the knockdown, and the Done band opens on case 6's endpoint instead of easing from the module's last shot (`nivora_duel_pre_megaton_press`: `0x51` `.889` against `.678` uncut).

Che jumps at rate `4`, not the `2` that arm `0x0A` stores. The arm stores the caster's `2` on every pass (`0x801F7598`) and, on the one that leaves, bumps her next clip (`0x801F768C`). The action SM runs the module, the anim tick commits the clip after it, and the commit raises any rate but `8` to `4` (`0x8004B080`). A retail film's `rates.csv` holds seat 3 at `4` from the arm-`0x0B` clip's first vsync, and its cursor reaches `368` by the jump's end.

The port commits a tick body's bump at once (`World::write_cast_actor_state`), ahead of the director's seat writes, so it applies the decay to a rate the director stores on a seat whose bump the same tick committed (`CastFxState::module_bump_commits`). Without that rule the jump would play at half pace (cursor `184`), with Che low and near the camera through the arc and the landing.

With it, `nivora_duel_pre_megaton_press` (`--retail-steps --rand-track`) reads arm `0x0B` `.95` against `.78`, `0x0C` / `0x0D` `.90` / `.92` against `.92` / `.93`, and `0x0E..0x11` `0.83..0.93` against `0.70..0.87`. Of the other enemy films only Koru's Thunder Needle meets the case, and its film does not change. Arms 9 and `0x0A`, the rock rings, read `.98` / `.99` under `--rand-track` and `.71` without it, so the difference left on the other seats is the `rand()` stream.

<a id="prot-0958-blazing-slash"></a>

## 0958 Blazing Slash

Blazing Slash (`cast_module_camera::blazing_slash_camera`) has the same design: 26 arms off the 256-word table at the image head, then `0xFF`, with eleven `FUN_801D829C` shots. Arm 0 places the caster at `(0, 0x80)` facing `0x800` and the victim at `(0, -0x80)` facing `0`, stores yaw `0`, TR z `0x1000` and the focus at the origin, and starts a `0xC`-frame shot behind the caster at half the framing depth.

| Arms | Camera and seats |
|---|---|
| 1..5 | TR z `+s/4`, then `+s/8`, through a `0x40`-frame rise, a full yaw turn on arm 3 and two one-frame cuts on the caster's body point (TR z `depth / 8`, then `depth`) |
| 6 | Pulls in (TR z `-4s`, pitch `-s/2`) and cuts to the victim as the first hit lands |
| 7, 8 | Arm 7 places the caster at `z = 0x180` on clip `0x0C`; arm 8 zeroes its body radius so the runs pass through the victim |
| 9, 10 | First run: caster `-8s` a vsync with the focus `-7s`, yaw `-2s`, TR z `+8s`, TR y `-3s` |
| 11 | Cut to the victim's body point; caster at `z = -0x580` facing `0` |
| 12, 13 | Second run back: `+7s`, yaw `+4s` |
| 14 | Cut; caster at `z = 0x140` facing `0x800` |
| 15, 16 | Third run: `-7s`, yaw `+3s` |
| 18, 19 | Caster at `(-8, -0x400)` on clip `0x0A` behind a cut; arm 19 raises the camera |
| 21 | The caster hops forward (`+2s` a vsync) and lands at `z = -0x200` with cue `0x56` and two records |
| 22 | Zooms out (TR z `+4s`) over the paced flames, then flushes the pool and cuts to the caster at `(0, 0x1C0)` on clip `0x0D` |
| 24, 25 | Arm 24 waits for the victim to leave its knockdown clip; arm 25 clears both stages, zeroes `ctx[+0x6DA]` and cuts to the closing framing |

Each run's first arm stages the victim's own knockdown (`+0x1F1`) as it passes, turned (`0x800`, then `0`) and pushed `0x300` along z on the second and third. The stage carries the `+0x1DC` bump, so the seat's node tick cuts the clip it is in and steps the body by that entry's pro-rated `+0x0E` (`0x80047950..0x80047A28`, `World::commit_bumped_clip`). The later shots frame the body where the step left it. Arms 10, 13 and 16 hold the victim's cursor at `0x10` or past.

The hop's height is `-(sin(8 w) / 8)` off the countdown word `w`, stored once a pass from the word the pass opens on (`lw` at `0x801F85FC` ahead of the pass's one drain, `sh +0x36` at `0x801F8640`). In arm 22 the flame record `0x801F9348` is created again each time the countdown falls to the pacing word `0x801F93BC` (seeded `84 s`, lowered `12 s` a call).

<a id="arm-24-puts-the-victims-fire-out"></a>

## Blazing Slash: burning victim

The victim burns from arm 6 to arm 24. Arms 6 and 7 store the impact selector `+0x21F = 1` on the victim every pass (`0x801F7440`, `0x801F7574`), which makes it emit fire puffs through the rest of the cast. Arm 24's leaving pass clears it (`sb zero,0x21f(s1)` in the delay slot at `0x801F8B88`) when the victim still stands: HP `+0x14C` non-zero, or a defeated party victim whose character record's `+0x6C0` word carries `0x80`. Any other defeated victim takes the other branch, which raises the battle-end signal and closes the move label (`FUN_800319A8(0x21)`), and keeps its selector.

A `--retail-parts` recording of `nivora_duel_mid_blazing_slash` holds Vahn's selector at `1` from arm 6 through arm 24 and `0` from arm 25 on (`tint.csv`). Port: the table row `ImpactSeat::StandingVictim` (`cast_module_impact`). Arm 25 reads `.943` against `.902` with the puffs left burning over the closing framing.

### Records and flames

The records are arm 0 `0x801F8EB8`, arm 5 `0x801F9164`, arms 9 / 12 / 15 `0x801F91EC` / `0x801F9260` / `0x801F92D4`, and arm 21 `0x801F9164` and `0x801F9348`, all on the caster's live trio; arms 4, 6 and 22 flush.

The flames under the caster come from the module's stager (`FUN_801F8D30`, `blazing_slash_stager_spawns`), paced by two emitters:

- `0x801F8EB8` calls arm 0 thirty-one times, eleven vsyncs apart. Each call creates the cone pair `0x801F8ED4` / `0x801F8F30`, which rises and dies inside `38` vsyncs, so four pairs are present at staggered levels through arms 1..4.
- `0x801F9164` calls arm 2 once (five flame rows and the ring `0x801F9188`) and then arm 1 thirty-one times (the ring alone).

A retail `--retail-parts` film holds the staggered pairs. On `--retail-steps --rand-track` arms 1..4 read `0.976..0.990` against `0.765..0.857` with everything created at once, arm 6 `.965` against `.836` and arm 22 `.862` against `.623`. The stager differential creates what retail creates on every arm.

### Hits

The six `FUN_801DD6B4` sites are the module's own hits, all of one shape (`0x801F74EC`, `0x801F7854`, `0x801F7CA4`, `0x801F80E4`, `0x801F8754`, `0x801F88D8`): the wrapper's roll with `ctx[+0x13]` as the attacker, the popup `FUN_801F44A0(roll, 0)`, the unsigned clamp to the live HP of `0x801C9370[0]`, the roll added to that seat's `+0x10` and taken off its HP, and the readout flag `0x8007B64C` cleared. Arms 6, 9, 12, 15 and 21 land theirs as they pass, beside the knockdown each stages. Arm 22 lands the sixth on every paced flame call, so the victim takes it once a flame. Arm 23 stores `0x78` into the readout flag as it passes, which opens the damage cluster. The director names each site on its pass (`CaptureCamArm::hit_site`) and the band waives its fold, as for PROT 0959.

Arm 7 zeroes the caster's committed-clip ring `+0x1FB..+0x21A` beside its `0x0C` stage, so the dash leaves no after-image of the wind-up. A frozen seat (`+0x21D = 0`) takes no root-motion step, so the victim the module freezes mid-knockdown does not move. `nivora_duel_mid_blazing_slash` reads `.766` with cues `.74`, against `.504` with cues `.00` without the hits and these writes.

<a id="arm-22-paces-on-the-whole-passs-drain"></a>

## Blazing Slash: paced flames in arm 22

Arm 22 compares its pacing word with the countdown after the whole pass has been subtracted. The arm's one `subu` takes `scalar * step` off the word and the compare reads the stored word (`0x801F8878..0x801F888C`), so a paced call lands on the pass whose whole drain reaches the pacing word. The port drains a tick at a time and compares on the word less the pass's rest; compared on the opening tick's word, the call would come a battle frame late.

A `--watch 0x80009010` recording shows the effect. Retail's call (`FUN_801DD6B4` at `0x801DD70C` / `74C` / `7EC`) is on the frames whose burning caster emits one puff (`0x8004A634`, the accumulator alternating one and two a frame on step `3`), where the opening tick's compare would fall on the two-puff frames. Each hit would then roll on other words and its numeral stack over the last. With the right compare the draws and HP match the recording frame for frame: arm 22 reads `.983` against `.804` and the film `.988` against `.977` on `--retail-steps --rand-track`, `.988` against `.958` on `--retail-steps`, `.923` against `.917` plain.

### Arms `0x0D` and `0x0E`

These arms read `.967` / `.948` on `--retail-steps --rand-track` (the film `.972`). With the camera on retail's to a tick but the two items below unmatched, they read `.44` / `.42`.

**Flame puffs** depend on the random stream. A `--retail-parts` film puts the same number of effect-pool children per arm on both sides, their centroids within the spread of the rolled offsets (`fxpool.csv`, arm `0x0D` six against five about `(11, -268, -717)` and `(-35, -224, -745)`). Grade `capture`.

**The damage number** is first drawn low on the screen and then climbs, because of the close camera. Retail's number is a primitive in the ordering table, linked at slot 1 (`*(0x1F8003F4) + 4`, `jal 0x8003D2C4` at `0x801DFC14`). The film shows it about four frames after the hit, low over Vahn, rising to the top over the next two, with the earlier hit's number beside it until then. A `--popup-trace` recording reads the arm-13 hit's numeral pass by pass:

| Ring timer | Drawn |
|---|---|
| `64` | A `7`-pixel square at `(153, 146)`, too small to read |
| `128` | Depth `74`, under the near arm's `0x80`, so a `32`-pixel square at `(50, 144)` |
| next | `(98, 55)` at depth `126` (near again) |
| next | `(89, 14)`, clamped to row `32` |

The square starts small, its anchor rises `3/2` of the timer a frame, and the near arm decides where the second and third draws go. With that arm ported ([the numeral renderer](../battle-action-helpers.md#fun_801df6b8---damage-number-popup-renderer)) the engine's numeral for that hit is on the near square too (view Z `1137`), and with that change alone the film's arms 13 and 14 read `.43` / `.41`, so most of the difference is the scene and not the number.

The recording also gives the numeral's clock. Every hit's first draw is at timer `0x10 * step` (`64` on step `4`, `48` on step `3`) and the next one a battle frame later, so the timer steps once a frame, in the draw. Aged a vsync at a time from `1`, the numeral would draw `0x50` on the push and run up to a battle frame ahead; on the frame clock arms `0x0A..0x10` gain `0.003..0.005`.

<a id="prot-0960-plasma-strike"></a>

## 0960 Plasma Strike

Plasma Strike (`cast_module_camera::plasma_strike_camera`) has the same design as Megaton Press. Arm 0 places Lu at `(0, 0x80)` and the victim at `(0, -0x80)` with the same global stores and a `0xC`-frame shot at half the framing depth, staging Lu's `0x0E` at rate `1`.

- **Arms 1..4** move TR z `+s/4` a vsync (arm 3 spins the yaw a full turn). Arm 4 stages `0x0C`, stores `0x1000` into both backdrop records' `+0x78` and the stage byte `3`, so the backdrop leaves the screen for the rest of the cast. It also zeroes Lu's ring ids (`sb zero,0x1fb(v0)` over `0x20` bytes, `0x801F7AA4..0x801F7AB4`), so no after-image of the previous clip remains. The decoder reads arm 4's stage byte as `0` (its `s6` is loaded by the phase switch ahead of the arm), so the director stores it.
- **Arm 5** cuts to the pair's midpoint every pass and waits for Lu's clip `0x0D` to reach cursor `0x90`; **arm 6** waits for its loop counter to leave `0xFF`. As arm 5 passes it also stores zero into the root speed `+0x0C` of Lu's action entry for clip `0x0D` (the record off `0x801C9348`, `+0x80`; `0x801F7BF4..0x801F7C08`). The anim tick's root-motion term reads that each tick, so her charge stops at `z = -0xC0` while the clip plays on (`CaptureCamArm::caster_clip_speed`).
- **Arms 7, 9 and `0xB`** climb (TR z `+16s`, yaw `-s`) and cut onto Lu's body at TR y `-5` times its display height, with one-pass arms 8 and `0xA` between.
- **Arm `0xD`** waits for cursor `0x160`, fires the `0x1C0` burst and creates four records on the victim's floor point.
- **Arm `0xE`** hides the victim and cuts to TR `(-0x80, 0x200, 0x340)` on Lu.

### Lu's closing clip

Lu's closing clip `0x0F` is staged on arm `0xD` and starts as arm `0xF` opens. Arm `0xD`'s pass stages the victim's knockdown with the `+0x1DC` bump and Lu's close without one: the bump at `0x801F8208` is the victim's (`s3`), and `li v0,0xF; sb v0,0x1da(s2)` (`0x801F820C..0x801F8214`) stores the caster's byte alone. Lu therefore keeps playing `0x0D` from cursor `0x160` (its end is about `0x26A`) through arm `0xE`. With a bump the close would cut in at the burst. `nivora_duel_pre_plasma_strike` (`--retail-steps --rand-track`) reads arm `0xE` `.46` against `.36` bumped and arm `0xF` `.95` against `.82`.

Arm `0xE`'s exit pass makes the bump that the close waits for: `lbu v0,0x1dc(s2)` / `addiu v0,v0,1` / `sb v0,0x1dc(s2)` on Lu (`0x801F83D8..0x801F83E8`), with no `+0x1DA` store. The staged `0x0F` then cuts `0x0D` on the pass arm `0xF` opens rather than at its end. On retail's steps `0x0D` is at cursor `608` when the arm changes, so waiting for the natural end would put the close two passes late, and every after-image of arm `0xF` would trail a pose two passes old (Lu's ring of `8` and `16`: `--ghost-trace` against `LEGAIA_DIAG_CAST_GHOSTS`). With the cut (`CaptureSeatWrite::cut`) the film reads `.9893` against `.9798` on `--retail-steps`. The plain seat is unchanged (`.9293`), its `0x0D` already at its end when the arm changes.

### Burst and flurry

The burst shows its number at once, and the `DAMAGE` cluster follows an arm later. Behind the wrapper call the arm pushes the popup `FUN_801F44A0(roll, 0)` on the raw roll (`jal` at `0x801F817C`, ahead of the clamp, the `+0x10` accumulate and the HP write), then clears the readout flag `0x8007B64C` (`0x801F81BC`). Arm `0xF` raises it to `0x78` as it passes (`0x801F84B8..0x801F84BC`), which opens the cluster. Retail's film shows the burst's number over Noa through arm `0xE` and the cluster through the Done band. The port pushes the popup with the roll and holds the cluster (`BattleState::combo_cluster_held`) from the cast's start to arm `0xF`'s pass. No earlier arm raises the flag, and the flurry's accumulated hits write neither it nor HP.

Whether the flurry's hits land depends on the random stream. A `--hit-trace` recording of the cast shows all seven of Lu's hits blocked by Noa's Spirit stance (`blocks.csv`, every row `blocked 1`; category `4`, block entry `11`), so retail lands nothing until the burst and draws no number before it. The engine rolls the same inputs (SPD `165` / `193`, ATK `123` / `127`, `LEGAIA_DIAG_BLOCKS`) on its own `rand()` words and lets one of the seven through, whose `37` and cluster then appear in frames that have none in retail. Grade `capture`.

<a id="capture-walk-in-bodies"></a>

<a id="the-walking-bodies"></a>

## Walk-in bodies

Several bodies begin with the caster walking up to its victim. PROT 0950 `0x5A`, 0951 `0x36` and `0x5B`, 0952 `0x5C` and `0xB8`, 0955 `0x6F` and 0962's charge bodies share this walk-in. Arm 0 turns both seats (`+ 0x800` onto the caster, the victim back onto it) and stores phase `1`, and arms 0 and 1 frame the caster through case 6 every pass. The bodies in 0951 and 0952 also store the yaw counter `ctx[+0x6DA] = 0x200` on arm 0. The port's approach leg holds the module while the caster walks, so it makes these calls on the body's behalf (`capture_approach_follows`, `capture_approach_yaw_base`) and runs the walk on phase `1`.

**Framing style.** The camera side changes after the first pass. Arm 0 rolls the style, `ctx[+0xD] = rand() % 4` (`0x801F71D0..0x801F71F8` in PROT 0952 `0x5C`; the same at `0x801F6AC4`, and in PROT 0951 at `0x801F6AE0` and `0x801F78A0`), next to the counter's `0x200`, and its case 6 frames on the roll. Every later pass of `0x70` stores `1` in the delay slot of its module call (`0x801E50CC`), so arm 1's case 6 frames from the opposite side. `battle_tunnelc_xain_bloody_horns_mid_cast`, taken on the arm-0 pass, holds endpoint yaw `3658` (`0x202 - 3000 + 0x800`, roll `1`). A PCSX-Redux film of the same cast from `battle_tunnelc_xain_strike` holds `1917` on its arm-0 pass (roll `0`, heading about `2690`).

**Caster already in reach.** Arm 0 makes its stores and its case 6 on both sides of its range poll. It turns both seats (`0x801F7250..0x801F7270`), polls (`0x801F7278`), and reaches the case 6 at `0x801F72E4` from the in-reach side (the thirty-two pushes below, phase `2` at once) or from the walking side. The port's approach leg makes the arm's turn, stores and case 6 ahead of its own poll, so a caster already in reach takes them too (`World::open_capture_walk_pass`). The film's counter then reads `516` on arm 2 as retail's does, instead of the seed's `2092`.

The camera's own copy of `ctx[+0xD]` is a pass behind either store, so the step gives the `0x70` store to the host (`BattleActionHost::camera_variant_pinned`) and the leg passes the live byte to `BattleCamera::arm_module_follow`. PROT 0941's Steal frames on other arms and keeps its own director.

**Arrival.** The caster is pushed back off the victim on the pass it arrives. The pass that reads the range metric at zero runs `FUN_80050BB8(caster, victim)` thirty-two times, which steps the caster back off the victim's body while their body pairs overlap, and puts the victim's saved pair back at the arm's tail. The walk clip stays staged for that pass, so its root motion steps once more before arm 2 stages the wind-up. Scythe Wind's recording reads `(376, -502)`, `(-64, +127)` of push, `(+38, -50)` of walk: `(350, -425)`.

`capture_cameras::the_walk_in_arrives_and_stands_off_as_the_hosts_leg_does` compares the leg with the walk-in arms of all nine bodies. The range poll answers "out of reach" for up to three polls and `FUN_80050BB8` runs live in the module image. Each hold keeps the arm with the caster on the walk clip `1`, the leg's `CAPTURE_WALK_ENTRY`. The arrival pass leaves the arm with the caster's live pair where `World::settle_capture_approach` puts it, pushed or not. Grade `disassembly`.

**Exceptions.** Rolling Flare (PROT 0950 `0x5A`) stops farther out than the others. Its arm 0 stores the caster's size class `0x34` (record `+0x1F`) and body radius `0x680` (`+0x58` behind `+0x22C`), so the range poll stops the walk at `0x340` units. Arm 2 and the finish store `8` / `0x100` and `0x25` / `0x4A0` as literals, not a saved copy (`capture_approach_reach`, `rolling_flare_camera`). Melt Spray (PROT 0955 `0x6F`) shares the walk, and its arm 4 jumps straight to `0xFF` on the victim's settle (`0x801F8664`); a chain that only advances would climb a pass at a time through 250 phases that name no arm.

<a id="prot-0962-koru-charge-bodies"></a>

## 0962 Koru's charge bodies

Blade Breath, Thunder Needle and Gigaton Press (`blade_breath_camera`, `thunder_needle_camera`, `gigaton_press_camera`) share the walk-in. Arms 0 and 1 turn the caster onto the victim's body pair (`FUN_80019B28`, `+ 0x800`; arm 0 also turns the victim back) and frame it through the action SM's case 6 every pass (`jal 0x801D5854` with `a1 = 6`), which the port's approach leg does on the body's behalf (`capture_approach_follows`).

Arm 2 cues the voice, stages the wind-up clip and starts one `0xC`-frame shot on the victim's live pair: pitch `-0x20`, yaw `0x500 - facing` for `0xA2`; pitch `0x20`, yaw `0x800 - facing` for the other two; TR `(0, 0x400, 0x800)` for all three. The hit lands on arm 3's pass, mid-band (`CaptureCamArm::folds_hit` folds the pending cast there), so the victim's reaction plays out under arm 4 as retail's does.

### `0xA2` Blade Breath

Arm 3 (`0x801F7AE4`) drifts TR z `-s/2`, pitch `-s/8` and yaw `-s/4` every pass and waits for the caster's cursor `0x300`. Its pass flushes the pool, creates four records on the victim, lands the `0x200` hit, colours the victim `0x3FF` and frames through case 8. Arm 4 holds case 8 until the victim's `+0x1D9` reads `0` or `8`.

### `0xA3` Thunder Needle

TR z moves `+s` on arms 3 and 4 (`0x801F74A0`). Arm 3 waits for cursor `0xF0` (three records on the victim, the hit, victim colour `0x3FF00000`), and arm 4 for cursor `0x1C0`, then bumps the caster's `+0x1DC`. The body calls no case 8, and the caster's node holds its floor clip through phases 2 to 4.

Arm 4 also draws a ring of lightning that widens and turns for 64 vsyncs. It draws sixteen streaks (`FUN_801E1D98`, trail `0xC`) on every pass, ahead of its gate, while its word `0x801F89B0` is under `0x41` (zeroed on arm 2, stepped by the frame step once a pass ahead of the ring, `0x801F796C..0x801F7978`). Streak `i` is on the ground at angle `(i << 8) + (w & 0xFF)` and radius `w` about the caster's live pair (each lane `table * w >> 7` off the sine and cosine views). Port: `thunder_needle_ring`; the hosts draw it beside the clip-tag ribbon.

The host draws the ring on a pass's first tick, so the word steps there by the whole frame step. Stepped one a tick, each ring would be `step - 1` short of retail's and its streaks would draw fewer `rand()` words, shifting every later bolt's zigzag (Koru's Thunder Needle film, arm 4 `.949` against `.876` stepped one a tick).

### `0xA4` Gigaton Press

Arm 3 (`0x801F6D54`) drifts TR z `+2s` and lifts the caster on `-sin(16 w) / 8` off a word stepped by the frame step, waiting for cursor `0x100`. Its pass creates five records on the caster at the pass's jump height (`sh v0,0x36(s2)` at `0x801F70E0`, the records off `caster + 0x34` at `0x801F70FC..0x801F7178`), and only then grounds it (`sh zero` at `0x801F72AC`) and lands the hit.

**Pillar height.** The strike comes late in the jump, where the height is below the floor, so the pillar and its disc are placed below the floor too. Placed on the floor, the disc would be edge-on under arm 4's low camera (`CaptureCamArm::spawn_caster_y`; Koru's Gigaton Press film, arm 4 `.887` against `.875` on the floor). The height is the passing pass's: the word steps by the whole frame step ahead of the cursor gate, so on a step-`4` pass the records use `w = 128 + 4` (`50` deep, a `--retail-parts` recording's pillar at `y = 50`). Read on the pass's first tick, `w = 129` (`12`) would put the pillar's base `38` units high, with the floor covering it.

**Shake.** Arm 4 shakes TR y by a word seeded `0x100`, its sign flipping a pass and the word falling `s d / 2`, until the victim settles: its playing clip `+0x1D9` on idle `0` or the down clip `8`, regardless of HP (`0x801F7440..0x801F7454`, and Blade Breath's arm 4 the same). The host feeds that rule (`capture_victim_settle`, `World::capture_victim_settled`), where the other capture bodies take a standing victim on `0` and a fallen one on `8`.

**Falling rocks.** Arm 3's pass also creates sixteen rocks after the five caster records and before the hit (`0x801F717C..0x801F7294`, `gigaton_press_debris`). Point `i` is on a ring of radius `0x400` round the victim's ground pair at angle `i << 8`, on the floor, unturned, and each rock is one of four records (`0x801F8588..0x801F866C`) by its own `rand() % 4`. The four differ only in their start height (`-0x500` to `-0xB00`) and in how long they fall, so the random stream decides which rock falls where and when. A retail RAM read on the arm's pass holds the BIOS seed (`0x80009010`) one draw ahead of the picks. The cast-sequence oracle's `--rand-at 0x70:3` holds the engine's stream on that word; without it the engine's frames have another fall pattern.

<a id="prot-0960-neo-star-slash"></a>

## 0960 Neo Star Slash

Neo Star Slash (`neo_star_slash_camera`, the Sim-Seru Gaza's `0xA6`) frames the caster throughout:

- Arm 0: a `0xC`-frame shot at TR `(0, 0x800, depth / 2)`.
- Arm 2: a low cut (pitch `0xC0`, TR z `3 depth`) with seven records on the caster.
- Arm 3: a cut (pitch `0x60`, TR `(0, 0x300, 3 depth / 4)`) that also hides every party seat (`+0x04 = 0`, `+0x21C = 0xFF`).
- Arm 4: the flush, white and red fades, and the party shown again.
- TR z drifts `+s/2` (arms 1, 2), `-s/2` (3), `+8s` (4, 5) and `+4s` (6).

**Damage.** Its one damage site is `FUN_801DD4B0(0x2C6, ...)` per live party seat at arm 6 (`0x801F7280`), not the `0x1C0` of the image's other body (`capture_site_power`).

**Spawns.** Arm 5 creates two records on the caster, three on each point of a ten-point ring about it (`SpawnAnchor::CasterRing`: angle `(i << 12) / 10`, radius `0x1000 / 3`) and three on every live party seat. They all come after its countdown's expiry (`bgtz t0,0x801F74B0` at `0x801F708C`), so they appear on arm 6's first pass. The two caster records are radius-`0x800` cylinders textured off page `0x9` / `0x8A` (op `0x1F` ORs texture mode `2` into `+0x9E`): `0x801F8D44` with word `0xC1000000`, which keeps the dispatcher's winding test, and `0x801F8DA8` with `0xC9000000`, which draws both sides ([renderer](../renderer/culling.md#the-field-pass-culls-back-faces)).

**Frozen caster.** Arm 4's pass freezes the caster (`sb zero,0x21d(s4)` at `0x801F6F8C`, past its gate and the two fades). A recording holds Gaza on cursor `288` at rate `0` through arms 5 and 6, the `0xFF` arm, `0x71` and `0x50`, and the Done band's restore runs the clip on from there on `0x51`. The band's close does not wait on a frozen caster, whose clip cannot end (`World::close_caster_stages`).

<a id="prot-0965-doomsday"></a>

## 0965 Doomsday

Doomsday (`doomsday_camera`, the evolved Cort's `0xB6`) is the longest capture body, about 1900 vsyncs.

| Arms | What happens |
|---|---|
| 0 | Stages Cort's clip `7` and starts a `0x20`-frame shot behind it (pitch `0x100`, TR `(0, 0x200, 0x1800)`) |
| 2, 3 | Pull out (pitch `-12d`, TR y `+192d`, TR z `-224d` a pass) while arm 2 lifts Cort on `-sin(lift) / 2` and fades to white |
| 3 | Flushes the pool, stores the stage byte `3`, removes the backdrop and hides the party and Cort |
| 7..`0x0A` | Cut between the origin and Cort (TR z `0x4650`, the `0x2C00` overhead, the `-0x1964` and `-0xA8C` reverse shots, the last set every pass over `0x20` frames), changing the hidden state of the party and Cort and the stage byte with them |
| `0x0B` | Shows the party, lines it up at half of the seat table `0x800775E0`'s x for the party count with `z = 0` and heading `0x800` (`DOOMSDAY_LINE_UP_X`), and lands the `0x600` sweep |
| `0x0C` | The tick stores `0xFF` on this arm's pass (`DOOMSDAY_LAST_ARM`), so the phase does not go past the body's last arm |
| `0xFF` | Puts every seat back |

**Rings.** The spawns are at the origin, except in arm 8, whose stack still holds its cut when it spawns. Its two records and the ten its loop creates (`0x801F7EE4`) take the cut's trios, the caster's negated pair `(-x, 0, -z)` and the angles `(-0x200, 0x800 - facing, 0)`. The loop stores ring words into each part, `+0xB6 = 0x240 k`, `+0xB4 = 0x300 k` and the level `+0x78 = 0x180 k` for `k = 1..10` (`0x801F73C4..0x801F73F8`, `doomsday_ring_part_words`), which gives ten nested rings.

Arm 6's `0x801F7DF0` is the other ring source. Its program calls the stager `FUN_801F7B74` (op `0x20`, arm 1) every twenty-four frames, and each call creates one `0x801F7E0C` on it, a ring that widens off its own `+0xB4` / `+0xB6` rates. These are the expanding rings behind arms 7 and 8 (`doomsday_stager_spawns`; a retail state 120 vsyncs into arm 8 holds eight of them, `+0xB4` stepped `0x300` apart).

**Fades.** Three arms spawn their fade through one call site, `0x801F7624`, laid out in arm `0x0A`:

- Arm `0x0A` falls into it with its own words (kind `1`, a `0x20`-frame white rise after a `0x20` delay, held).
- Arm 2 stores kind `1`, `0x40` frames, no delay, held, and jumps to `0x801F7620`.
- Arm 6 stores kind `2` (subtractive), `0x20` frames after a `0xE0` delay, held, and jumps to `0x801F7624`. This is the fade to black that closes arm 7, `0xE0` vsyncs into its `0x100`.

The presentation decoder ([`cast_presentation`](../../../crates/overlay-images/src/cast_presentation.rs)) places a site in every arm laid out over it or jumping into its straight block, and follows such a forward `j` when it folds the template, so each arm spawns its own fade.

<a id="what-outlives-the-body"></a>

## Doomsday: parts left after the cast

Arm `0x0B`'s flush halts every module part of Doomsday, and the cast scene ends on the pass after (the port drops it once every part is halted). The parts that a `--retail-parts` recording (`cort_evolved_card_pre_doomsday__B6`) still lists past arm `0x0C` are the battle overlay's:

- the party's hit flashes (`0x801F5484`, colour `0xC9000000`, level `1024`, one on each lined-up member at `(296, -402, 195)`, `(-291, -324, 50)`, `(6, -359, 177)`), created on the pass arm `0x0B` rolls the damage;
- three widening rings (`0x801F5EB0`, colour `0xD9000000`) `21` vsyncs on.

The port creates both in its effect-script scene on the same pass, at the same points, and their programs ramp and halt where retail's do (the rings at level `4608`, `33` vsyncs in).

Retail's list keeps two of them linked after their halt to the end of the recording. Each is on a node the flush freed (the flash at `0x800821A4` keeps the flushed ring's `+0xB4` / `+0xB6`, `7872` / `5904`) and the probe's walk lists it twice a vsync. The halt's unlink therefore frees one link and the walk still reaches the node, halted at level `4608` (its tick goes to the halt handler at `0x80023040`; whether that links anything is not traced). Grade `capture`; the double link is inference from the doubled listing. Doomsday's Done band costs `531..538` on nine `0x51` frames where the engine prices `484..493`. Those nodes outlive that stretch, so they are not its cause.

## Bodies with countdown tables only

The rest of the measured set has no camera arms and carries its gate as a countdown table (`cast_module_camera::capture_countdown`: per arm, the drain form and the store that starts the next count): PROT 0940's `0x50` / `0xAE`, 0941's `0x51` and `0xB9`, 0943's `0x40` and `0xB5`, 0944's `0x53`, 0950's `0x5A` and `0xAB`, and 0956's `0x71`. Dividing each seed by the capture's per-tick drain reproduces the [measured dwells](timing.md#capture-class-walks) arm for arm. PROT 0962's `0xA2` / `0xA3` / `0xA4` drain no module word: their gates are the caster's cursor and the victim's settle, which their directors carry.
