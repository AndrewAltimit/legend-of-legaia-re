# Cast modules: trampoline-arm and phase-chain bodies

Part of [cast modules](../cast-module.md). This page continues the [routine catalogue](routine-catalogue.md) with the capture-class tick bodies: fourteen reached through a module's trampoline, and fourteen that are ported as data. It then gives their arm gates, the casts that hit four times, and the waits that end a cast.

A body runs as a chain of numbered **arms**, each a gate on a countdown word plus the writes it makes. A **pass** is one call of the body, covering a frame step of one to four vsyncs, and the port splits a pass into one-vsync **ticks**. Film scores such as `.985` compare the port with a retail recording of the cast; `--retail-steps` runs the port on the recording's frame steps. The **fold** is where the port's battle band applies a cast's damage.

## Fourteen trampoline-arm bodies

<a id="the-fourteen-trampoline-arms-that-are-the-bands-other-tick-bodies"></a>
<a id="the-fourteen-trampoline-arms-that-are-unported-tick-bodies"></a>

These bodies are ported in `cast_arm_ticks`, keyed on `(entry, body)`. What each arm does is listed on [`functions/battle.md`](../../reference/functions/battle.md#slot-b-summon--cast-modules-prot-09030966).

| Body | Owner | Action id | Size | Damage wrapper |
|---|---|---|---|---|
| `0x801F7240` | 940 `cast_glare_divide` | `0xAC` | 1656 B | none |
| `0x801F78B8` | 940 `cast_glare_divide` | `0x50` / `0xAE` | 2416 B | none |
| `0x801F730C` | 941 `cast_steal` | `0x51` | 2604 B | none |
| `0x801F6A04` | 941 `cast_steal` | `0xB9` | 2312 B | one |
| `0x801F6EF4` | 943 `cast_curse` | `0x40` | 1840 B | none |
| `0x801F6A04` | 943 `cast_curse` | `0xB5` | 1264 B | none |
| `0x801F6A04` | 944 `cast_guilty_cross` | `0x37` | 2668 B | one |
| `0x801F7470` | 944 `cast_guilty_cross` | `0x53` | 2636 B | none |
| `0x801F79F8` | 950 `cast_rolling_flare` | `0x5A` | 1944 B | one |
| `0x801F6A24` | 950 `cast_rolling_flare` | `0xAB` | 4052 B | one |
| `0x801F7298` | 956 `cast_water_hazard` | `0x71` | 2996 B | two |
| `0x801F7AE4` | 962 `cast_blade_breath` | `0xA2` | 1436 B | one |
| `0x801F74A0` | 962 `cast_blade_breath` | `0xA3` | 1604 B | one |
| `0x801F6D54` | 962 `cast_blade_breath` | `0xA4` | 1868 B | one |

### Steal (PROT 0941 `0x51`)

The enemy Steal walks the caster up to its victim, turns its back and takes an item. It seats no records.

**Walk.** Arm 0 is one pass: it stages the walk entry (`FUN_80050E2C(table, 1, count)` at `0x801F7564`) and advances the phase (`0x801F7578..0x801F7584`). The walk therefore runs on phase `1`, where arm 1 turns the caster onto the victim and holds while `FUN_8004E2F0` reads non-zero (`0x801F75EC`). Arms 1 and 2 each play a voice through `FUN_8004FE5C` by the caster's monster id. The port runs no approach leg of its own ahead of the module (`capture_module_walks`). With one, the module would stay on phase `0` for the whole walk, and both voice cues would come up to 51 ticks off.

**Depth.** The module halves `ctx[+0x6D0]` from arm 0 until the steal. The halving store (`0x801F7434`) is ahead of arm 0's case 6 (`jal 0x801D5854` at `0x801F7450`), so the walk's first camera table already aims at the halved depth (TR z `4792`, `4189`, `3736` toward `2380`). Arm 1 doubles it back on its way out, after its own case 6 (`0x801F7B24`). Each case 6 call builds the table on the walker's per-frame increments, as [a module's case 8](../battle-stage-camera/camera-action-shots.md#a-modules-call-into-case-8) does. On `--retail-steps` the film reads `.9962` against `.9773`. Grade `disassembly` + `capture`.

**Order of framing and turn.** Arms 0 to 3 each call case 6 before they store the caster's facing, so the camera uses the heading of the previous pass:

| Arm | Case 6 call | Facing store |
|---:|---|---|
| 0 | `0x801F7450` | `0x801F7478` |
| 1 | `jal 0x801D5854` at `0x801F75A8` | `sh` at `0x801F75D0` |
| 2 | `0x801F7B54` | `0x801F7B78` |

The port therefore frames the seat as the pass's opening tick saw it (`CaptureCamArm::follow_ahead_of_writes`). Framed from a later tick, after the turn, the walk-in's yaw endpoint would be one unit over, its `ceil(gap / 12)` step `144` where retail steps `147`, and the frame would be three yaw units off for twenty vsyncs. The `0xFF` arm returns `0` and frames nothing (`0x801F7D00`), so the pass that leaves the module continues the tween arm 3 built. On retail's steps and random words `retona_hells_rat_steal` reads `.985` (`.933` without this order) and `jou_kemaro_v3_steal` `.986` (`.959`), each with the camera on retail's pose to the unit.

**Framing style.** Arm 2 stores `ctx[+0xD] = 0` ahead of its case 6 on every pass (`0x801F7B44`) and puts the `1` back after it on its leaving pass (`0x801F7BF8`), so the arm frames closely from behind the thief, on style `0`. No arm clears the style at exit (the module's `0xB9` body does, `0x801F72CC`). The Done band's case 6 therefore frames on style `1`, from the opposite side (`capture_exit_clears_style` is keyed on the action).

**Arrival.** On arrival arm 1 turns the caster to `FUN_80019B28(victim, caster)`, its back to the victim, and steps it along that heading until the range poll reads it out of reach. The distance of a step is the stride of the clip it is playing (`*(+0x22C)+0x4C` entry `+0xC`, the entry the root-motion term `FUN_80047430` reads) x the frame step x `+0x21D`, `>> 15` per axis. Each step is followed by the poll, and all of them happen in one pass (`0x801F7620..0x801F76E4`; `World::steal_back_off`). Both ends of the heading are the live pairs `+0x34` / `+0x38` (`0x801F75F4..0x801F7600`), not the victim's body pair. In `retona_hells_rat_steal` the rat backs off on heading `737`, to `(466, -836)`.

**Outcome.** The body calls no damage wrapper. Its ten distinct `jal` targets are `0x80019B28`, `0x8003CA78`, `0x8003CAC4`, `0x80042310`, `0x8004E2F0`, `0x8004FE5C`, `0x80050E2C`, `0x80056798`, `0x801D5854` and `0x801D8DE8`. The outcome is an inventory consume (`FUN_80042310`) or a roll against the static steal table ([`functions/cast-modules.md`](../../reference/functions/cast-modules.md)). The wrapper in this module belongs to its `0xB9` body.

### Mystic Shield (PROT 0940 `0xAC`)

Cort's Mystic Shield halves damage to the enemy side until Cort is at half HP. It is the only module effect that retail keeps across actions ([the Mystic Shield effect](camera.md#the-mystic-shield-effect)).

The body clears `actor_table[3]`'s run of reaction clips through a reassigned `s0`, and stores the handle of the effect it spawns into `_DAT_8007BD84` (`0x801F7678`). No other code writes a non-zero value there. While the handle is non-null:

- the damage finisher halves every hit on an enemy defender (`FUN_801DDB30`, `0x801DDB98..0x801DDBC8`);
- the `0xB4` pick's Evil Seru Magic arm, which tests the word for null, is not taken.

The shield breaks in the per-frame actor pass `FUN_8004CE2C` (`0x8004D534..0x8004D668`). With `0xB4` as the first formation id `0x8007BD0C`, once the first monster seat's HP falls to half its maximum, the pass restores the reaction run (`+0x1EF..+0x1F2 = 3, 2, 4, 5`), retires the effect, plays cue `0x10D` and clears the word. Port: `MonsterAiState::flag_bd84`, `World::raise_mystic_shield`, `World::tick_mystic_shield`. `World::battle_reaction_map` reads the map as blank while the word is set, so a hit on the shielded Cort restarts his idle and he never flinches or falls.

**Repeated hits under the shield.** Mushura (PROT 0915, lockout load `0x801F7870`) and Theeder (PROT 0904, `0x801F7CF0`) use `+0x1D9 == 0` as their only test against hitting the same seat again. With the reaction run cleared a hit stages clip `0`, so that test always passes. `capture`: on a forced `0xB4` fight with injected casts, Mushura's run-over hits on every contact tick (28 hits against 4 unshielded) and Theeder hits at both centre crossings (2 against 1). Restoring the run to `3, 2, 4, 5` with the handle still set returns both counts to normal. Mule (PROT 0929) tests the handle at `0x801F7E34` in front of its roll.

### Curse and Curse All (`0x40`, `0x53`)

These two are cast by the monster AI's switch, not from a monster record. No record's `+0x21..+0x23` magic slots name them; the AI picker's per-id switch queues Curse for Skull Knight (`0x0E`) and Curse All for Dead Bone (`0x0F`) ([spell table](../../formats/spell-table.md)). Both halves are disc-gated assertions in `crates/engine-cast/tests/cast_arm_retail_gating.rs`, and `battle_kor_dead_bone_curse_all_mid_cast` is a retail Curse All.

Arm 0 of both stages clip `0x0B` on the caster (`sb 0x0B, 0x1DA(s1)` at `0x801F6FBC`; Curse All's at `0x801F758C`). Only a monster record with twelve or more spell entries can resolve that clip, and both casters carry twelve ([measured arm timing](timing.md#clip-index-overrun)).

### Other arms

- **PROT 0943 `0xB5`** (Lapis Wave) sets every party seat's current and maximum MP to zero. It first stores the MP it takes in `+0x178`, the MP readout's accumulator (`0x801F6CF4..0x801F6CFC`), so the party boxes run down to `0` a quarter a pass. The body is at `0x801F6A04`. `0x801F69D8` in that image is the head table: eleven words holding two stacked five-arm tables (the `0xB5` body's at `0x801F69D8`, the `0x40` body's at `0x801F69F0`, one zero word between), with the first prologue at file `+0x2C`.
- **PROT 0940 `0x50` / `0xAE`** (the Glare split) is the only routine in the band that allocates a battle seat. The clone is seated at `3 + ctx[+1]`, with `ctx[+1] < 5` as the bound, and takes the caster's HP (`0x801F8090`). `0xAE` makes its one `rand()` draw after that (`0x801F8134`; `0x50` draws none), so when the draw weakens the caster the clone keeps full HP.
- **PROT 0956 `0x71`** (Water Hazard) draws random words seat by seat: the `0xD0` wrapper, then the 1-in-8 Venom `rand()` (`0x801F78D0`, `0x801F797C`), before the next seat. A target code that names a single monster seat still sweeps the whole monster row, except the caster's seat (`0x801F79D0..0x801F7B6C`).
- **PROT 0964 `0xAF`** (Element Change) draws one `rand() % 3`, and draws again only while it equals the last roll `0x801C8FE4` (`0x801F89F0`, `0x801F8A3C`).

## Fourteen phase-chain bodies

<a id="the-fourteen-phase-chain-bodies"></a>

These bodies contain only the structure every module shares: a switch on the phase, arms that stage clips and set `+0x21D` rates and `ctx[+0x278]`, one exit per arm, and at most one damage site per arm. The port holds them as data. `cast_module_ticks::chain_bodies` has one descriptor per body, with every arm's landing address and every stage, rate and wrapper site, and `run_chain_body` interprets them. The disc-gated test `crates/engine-cast/tests/cast_chain_bodies_real.rs` derives each descriptor from the owning image again and compares.

| Reached | Bodies |
|---|---|
| through a trampoline arm | PROT 0942 `0xAA`, 0956 `0x75`, 0959 `0x7A`, 0960 `0xA6` (Neo Star Slash), 0961 `0xA1` / `0xB4`, 0963 `0xB3`, 0964 `0xB0..=0xB2` |
| directly | PROT 0919 (Spoon), 0935, 0936, 0937, 0939, 0947, 0948 |

The fold applies the hit of every chain body, and the descriptor only records its site. The runner has two further rules:

1. **Caster stages.** For a body with a `CAPTURE_CASTER_STAGES` row, the band stages the caster's clips, either ahead of the arms or on the pass of the arm the row names (PROT 0961's arm 1). The runner does not stage those clips again.
2. **Rates.** A `+0x21D` store on the caster or the victim is carried only when the body itself returns the actor to rate `8`. PROT 0942's `0xAA`, 0960's `0xA6`, 0961 and 0963 leave their caster slowed or frozen and rely on a reset outside the module. Rates that pace the reactions are always carried: those on the seats a hit strikes (`ChainArm::hit_rate`) and an arm's per-pass store to the party row (`party_rate_sweep`). The Done tail's `FUN_801E93C8` puts them back. A store past a sweep's skip label applies to every party seat (`ChainArm::row_rate`, PROT 0963's arm `0x0E`). Earthquake's `0xFF` arm restores `8` on every living seat of the actor table's first seven rows, monsters included (`live_seat_rate_sweep`).

### Bodies that need more than a descriptor

- **PROT 0964** branches three ways inside one body. Its three ids run the same code, and nothing in it reads `+0x1DF`. Arm 1 picks one of three six-arm variants (phases `2..`, `0x32..`, `0x64..`) from `0x801C8FE4`, which holds the roll the module's own `0xAF` Element Change body last accepted.
- **PROT 0956 `0x75`** takes the victim's turn. After its hit it sets `+0x16E |= 0x400` on a live victim and runs the turn-steal sequence (`0x801F6FC4..0x801F70A8`). The record immunity bits (`+0x6BC & 0x18000000`) spare a victim, and the port applies them (`numb_guard`).
- **PROT 0919** heals. It writes `+0x14C` directly, with no wrapper.
- **PROT 0961** has the rules below.

### Dead End Crisis and Final Crisis (PROT 0961)

The body is two casts in one, chosen by the formation:

- **Formation `0xB5`**, the evolved Cort: it rolls `FUN_801DD4B0(0x880)` per party seat.
- **Any other formation**: the one other caster is Koru, whose round-4 finisher is `0xA1`. Arm 3 keeps the `9999` it loaded in the `bne` delay slot (`0x801F739C`), calls no wrapper and draws no random word, so every party seat goes to zero. Arm 5 then finds no one standing and raises the party-wipe end itself (signal `0xFE`, cause `5`), the same end the action SM's `0x5A` gate raises.

The port applies both through the fold (`World::dead_end_crisis_wipes`).

**Unused random word.** On every pass, ahead of its countdown test, arm 2 draws one `rand()` into the cut's roll (`0x801F6ED8`), and the cut on the leaving pass stores `0` over it (`0x801F7074`). The draw only advances the random stream. The port makes it once a battle frame (`capture_arm_pass_rands`). Final Crisis (`0xB4`) reads `.738` against `.704` with it.

**Party wipe.** A wipe stops the fallen members' animation. Arm 5's count (`0x801F75B0..0x801F7618`) takes a seat with HP or, in formation `0xB5` only, a fallen seat whose character record has bit `0x80` of its `+0xF8` word. With none, it stores rate `0` on actor rows `0..3` (`0x801F76E4..0x801F770C`) and raises the end (`0x801F7734..0x801F7740`). The frame driver runs the results sequencer from the next frame, and arm 6 never runs.

The wipe skips the branch a standing party takes (`0x801F7624..0x801F76E0`): the kill of the white that arm 4 parked at `ctx[+0x102C]`, its `0x100`-vsync fade out, the caster's clip and the camera cut. The screen therefore stays white behind the loss line until the exit fade. The branch destroys the party panels' windows `0x27..0x29` and the move label's `0x21` (`FUN_800319A8`, `0x801F7704..0x801F774C`) and leaves the caster's plaque up (`battle_end_cut_the_cast`). The `nilboa_koru_dead_end_crisis_wipe` recording shows both.

The seats the hit felled therefore commit their fall and then hold it without playing it. A mednafen run from `cort_evolved_final_crisis_mid_cast` commits Vahn's and Gala's clip `7` and plays none of its cues in the `490` vsyncs it holds, with the phase staying at `6`. The port raises the end on the arm's last pass with the same freeze (`World::dead_end_crisis_party_standing`). Run through arm 6, the Done band and the `0x5A` scan, the fallen members would play their falls and sound their cues.

**After-images.** The `0xB5` branch also turns the evolved Cort's after-images off. Arm 2's pass zeroes his ring ids (`0x801F7018..0x801F7028`) and the solo byte `+0x87` of clip `6` in his record (`0x801C9348[0]`, `lw v0,0x64(v0)`, `sb zero,0x87(v0)` at `0x801F7044`), and the `0xFF` arm stores `1` back (`0x801F786C`) (`CaptureCamArm::caster_clip_solo`).

### Arm gates

Every capture-class chain body opens its arms on a countdown. The tables are in `cast_module_camera::capture_countdown`, keyed `(entry, body)` behind a trampoline and the entry alone otherwise. Every body drains the countdown by `scalar * step` except PROT 0963, which drains the bare step and re-arms literals. These arms need more than one countdown word:

| Arm | Gate | In the table |
|---|---|---|
| PROT 0956 `0x75`, arm 3 | leaves on a ramp (`0x801F86A8 += (scalar * step) << 2`) that reaches `0x1000` long before its countdown would run out | the row runs the arm at the ramp's rate |
| PROT 0937, arm 7 | paces its four hits on a second word that arm 6 zeroes | the row carries that cadence on the main word, and the director names each hit as it lands ([below](#split-casts)) |
| PROT 0936, arm 4 | holds on its own tick counter reaching `6`, and drains the word without testing it | the row passes it at once and carries the six drains forward |
| PROT 0935, arms 1 and 3 | hold on the caster's `+0x21B` and on its model's `+0x68` | the rows keep only their seeds |

PROT 0937's arm 6 also re-arms the main word to `scalar << 7` as it leaves (`0x801F7550..0x801F7564`). Arm 7 tests the hit count as the pass opens (`0x801F7588`), ahead of the drain that makes the pass's hit. At a frame step above 1 the cut onto the victim therefore waits for the pass after the first hit (`ModuleCamState::pass_latch`).

### Slime Divide

Slime Divide (PROT 0940 `0x801F78B8`) shakes the caster from side to side and splits it in two, on the same countdown.

**Camera** (`slime_divide_camera`). Arm 0 cuts to the caster over `0xC` frames at `TR (0, 0x300, 0x600)` (`0xAE`: `(0, 0x400, 0x800)`), and arm 1, once its gate passes, lifts to pitch `0x100` at TR z `0x1000` over `0x100`. Arms 2 and 3 frame nothing.

**Shake** (`slime_divide_shake`). Arm 0 saves the caster's ground pair into the module words `0x801F865C` / `0x801F8660`, and arm 1's exit zeroes the counter `0x801F8650`. Each pass of arm 2 places the caster off that point by `axis * (0x200 - word) >> 12` along its side axis (the cosine view at `0xFFF - facing`, the sine base at `0x1000 - facing`), on the side given by the counter's parity, and then increments the counter.

**Split.** The leaving pass makes one more shake step and then pushes the point by `axis / 8` on the incremented counter, so the caster and the clone always end on opposite sides. The body seats the clone on the point (the spawn-node builder at `0x801F7F44`), with the caster's heading and the colour word `0x3FCFF3FC`, full white, which eases back to neutral. The caster stays where its last shake left it, so the two halves stand about a thousand units apart across the old seat.

**Side.** Which side each half takes depends on whether the arm ran an odd or even number of passes. The word drains by twice the frame step a pass, so the side follows the frame steps. On `--retail-steps` both films end retail's way. On the engine's own steps Divide does, while Clone runs one pass more than retail and ends mirrored, which belongs to [the open frame-step thread](../../reference/open-rev-eng-threads.md).

The port steps the shake once, on the tick that opens a battle frame. Stepped again on the tick where the word runs out, the caster would cross back and stand on its clone, about `1025` units off through arm 3 in both `battle_map01_green_slime_divide_mid_cast` and `battle_deroa_jette_clone_mid_cast`.

| Film | On retail's steps | Stepped twice | On the engine's steps | Stepped twice |
|---|---|---|---|---|
| Divide | `.990` | `.962` | `.972` | `.955` |
| Clone | `.979` | `.962` | `.949` | `.961` |

**Evidence.** `battle_map01_green_slime_divide_mid_cast` was played forward in PCSX-Redux. The caster faces `0x800` on `(26, -178)` and rocks out to `-485` by the leaving pass. The point moves to `537`, where the clone (pool slot 6) is seated, and the two separate a few units more on the next frame. Arm 1's flag `10` eases the caster toward white from its neutral colour word. The engine's resting word is `0`, which would draw as a blacked-out body under a raised flag, so the host seeds the neutral word when the flag goes up. Grade `disassembly` + `capture`.

### Spore Gas

Spore Gas (PROT 0939) surrounds the victim with a purple cloud and hits it four times; the hits are under [casts with four hits](#split-casts).

**Camera** (`spore_gas_camera`):

| Arm | Camera |
|---:|---|
| 0 | eases in over `0x80` frames: pitch `-0x20`, `TR (0, 0x600, 0x800)` |
| 1 | lifts to pitch `0x200` over `0x50` |
| 2 | drops to `-0x40` over `0x40` |
| 3 | hides the caster, shows the victim turned onto it, and cuts to the victim at `TR (0, 0x500, 0x400)` |
| 4 | adds `step * scalar` to the TR z global `0x800840C0` every pass ahead of its gate (`0x801F6FD0..0x801F7014`), so the shot pulls back through the hits |
| last | shows the caster again |

**Cloud.** On arm 1's gate the arm hides the victim and seats nine records `0x190` ahead of the caster at height `-0x1C2` (`0x801F6C60..0x801F6E24`), stepping one stack yaw between calls. Each of arm 4's hits adds a camera-locked burst (`0x801F74BC` at `(0, 0, 0x100)`, `0x801F70C8`): a `128`-square draw-kind-4 sprite (`+0x52 = 0x780`, colour word `0xC9000000`) that steps a `32`-texel flipbook and drifts `-32` in `z` toward the camera. This is the purple cloud around the victim during the knockdown. The hit itself makes the call, in the same pass after `FUN_801DD4B0(0x60)` (`0x801F70E0`), whenever the victim is up and not Stoned.

**Seating in the port.** The port seats each burst on the tick its hit lands (`module_debris_with_hit`). Calls of a held arm are otherwise seated on the pass's opening tick, and on retail's steps the fourth hit lands mid-pass, so that rule would lose the fourth burst. A `--retail-parts` recording of `rugi_berserker_2_pre_spore_gas` holds four bursts through vsyncs `588..635`; with three, those frames read `.70`. Seated with the hit, the film reads `.9996` against `.9918` on `--retail-steps` (min `.991` against `.695`). The plain run of that film, whose fourth hit lands on an opening tick, and both runs of `teien_berserker_pre_spore_gas` are unaffected. Grade `disassembly` (the call) + `capture` (the parts table).

### Other bodies with countdown gates

**Single-hit bodies without a descriptor.** Water Column, Water Crystals and Rolling Flare's `0x5A` gate on the same countdown with no chain descriptor (`capture_countdown::WATER_COLUMN`, `WATER_CRYSTALS`, `ROLLING_FLARE`). One hit lands as an arm passes (arm 5, arm 3 and arm 3), and the terminal arm then waits for the victim to settle (`gated_hit_arm`). Chaos Breath, Chaos Flare, Melt Spray, White Shield and Power Charge have the same shape. Without a countdown table every arm would take one pass: Chaos Breath's sweep would land `384` game frames early, and a body that stepped past its last arm would count on up to `0xFF`.

**Water Column's rates.** It runs its caster at half rate from arm 0 and halves the victim's beside the hit, so the knockdown's cues are twice as far apart. Arm 7 doubles both back.

**Water Column's last arm.** Arm 7's leaving pass also shows the caster. Beside the two rate stores it writes the neutral colour word and a clear render selector (`sw 0x20080200,0x4(s3)`, `sb zero,0x21c(s3)` at `0x801F76C0..0x801F76C4`), so Gizam is fully lit on the first frame of `0x51` with no fade.

Those stores are on the one path that clears the arm's return value. The arm first drains the countdown arm 6 re-armed (`scalar << 6` on `0x801F7E5C`) and returns `1` while it is positive (`bgtz` at `0x801F764C`), then holds on the victim test (`0x801F7654..0x801F769C`). The caster therefore stays hidden on every pass the arm holds. The retail kernel differential checks this (`capture_cameras`, band seats): on a held pass retail's routine leaves the caster at `(0, 0xFF)`, and a port that wrote early would leave `(0x20080200, 0)`.

The arm calls case 8 on the caster every pass ahead of that test ([the module's end frame](../battle-stage-camera/camera-action-shots.md#a-modules-call-into-case-8)), and the shot frames the victim's body pair through her knockdown. On `--retail-steps` `vozz_gizam_water_column` reads `.9935` with the rates, the show and the case 8 carried (arm 7 `.990`, `0x51` `.984`). Grade `disassembly` + `capture`.

**Water Crystals.** It hides the monster row by its count, a fifth monster at seat 7 included (`0x801F6D98..0x801F6E04`). Its arm 5 accepts a fallen victim on clip `8` or once its prim word `+0x04` reads `0` (`0x801F7460..0x801F7478`, `CaptureVictimSettle::RestOrFaded`).

**Summon ticks.** Four details of the summon-band bodies:

- Kemaro grows in while spinning. Its seat leaves the creature at node scale `0`, and arm 6 adds `4 * scalar * step` a pass up to `0x1000`, with the facing six times the scale.
- Kemaro's arm `0x12` hit stages no clip, not even a kill's knockdown, so the victim stays frozen on its flinch until arm `0x13`. In a scripted fight that arm lays a killed victim in front of the caster.
- Nighto's instant death, once resisted, waits out its own countdown before the cast ends. The wait drains the pass's whole `scalar * step`, one tick's share a tick.
- Gimard's walk-in hit (arm 11) skips a Stoned victim, as the hit loops in `STONE_SKIPPING_HITS` do (`0x801F7494..0x801F749C`): no roll, no reaction and no turn onto the creature. Its arm 4 sinks the creature by the pass's whole `step * scalar` before the gate, so the port's leaving tick adds the rest of that pass's sink.

<a id="split-casts"></a>

### Casts with four hits

Hyper Lightning and Spore Gas each make four wrapper hits on one victim. Every hit is rolled separately and cut to a share:

| Body | Site | Share | Clamp | Reactions | Pacing |
|---|---|---|---|---|---|
| 0937 `0x4C` Hyper Lightning arm 7 | `FUN_801DD4B0(0x26A)`, `0x801F76AC` | a quarter | hits 1..3 `HP - 1` (beside `sb zero,0x8007B64C`), hit 4 HP | `+0x1EF` x3, `+0x1F1` | the director's beat, `scalar << 3` apart; the arm holds until the count reads 4 (`0x801F77AC`) |
| 0939 `0x4F` Spore Gas arm 4 | `FUN_801DD4B0(0x60)`, `0x801F70E0` | a third | HP | `+0x1EF` x2, `+0x1F0`, `+0x1F1` | `SporeGasBeat`, plus each hit's Rot roll |

A hit rolls the body's site, shows its share as the damage number (`FUN_801F44A0`, ahead of the clamp), clamps, writes HP and the bar, stages its reaction with `+0x1DC = 1` and turns the victim onto the caster. A victim already down or Stoned takes nothing. The port applies each hit itself through one path (`SplitHits`, `World::land_split_hit`) and the fold adds nothing.

Landed in quarters, Hyper Lightning matches retail cue for cue, and arm 7 runs `147` ticks to retail's `144` vsyncs. Folded as one hit, the cast would apply one full roll on the arm's first pass and play one reaction (cue `0x62`, none of the first hit's `0x60`), and `battle_retona_songi_hyper_lightning_mid_cast` would read sound `.000`. The other multi-hit casts work differently: PROT 0959's three Megaton Press sites each have their own power (`hit_site`), and Swordie's four slashes (PROT 0910) and the summons' pre-hits are state machines of player summons.

**Timing of Spore Gas's hits.** Arm 3's pass seeds a beat word at `scalar << 5`. Arm 4 counts a hit each time it runs out and re-arms it at `scalar << 4`, so the hits land `33`, `49`, `65` and `81` passes in (`SporeGasBeat`). The hit still counts when the victim is down or Stoned, and a victim that dies takes the knockdown and ends the count. The caster's clip is staged on arm 1 (`0x801F6C54`).

**Rot from Spore Gas.** Hits 1 to 3 roll Rot on the left, right and low limb, on `rand & 1`, `rand % 3 != 0` and `rand & 3 != 0`, behind the record's two immunity bits (`+0x6BC & 0x11000000`). A newly rotted limb clears the head byte of both Auto command strings (record `+0x76F` / `+0x77F`, `0x801F7348..0x801F73A0`), as the melee arm's Rot does.

#### Victim movement between hits

Each hit stages its reaction with `+0x1DC = 1` (`0x801F775C..0x801F7764`), so the victim's own animation tick cuts the clip it is playing and moves the live pair by that entry's pro-rated `+0x0E`, along the heading the arm turned it onto ([the end-of-clip step](../../formats/monster-animation.md#the-end-of-clip-step-0x0e)). A hit that cuts the idle moves nothing, and one that cuts the previous flinch slides the victim back.

- **Hyper Lightning.** `retona_songi_hyper_lightning`'s Noa steps `(+12, +6)`, `(+25, +13)`, `(+25, +13)` on hits 2 to 4, and the arm's re-cut on her display pair follows her. With the step (`SplitHits::steps_on_cut`) the film reads `.9989` against `.9831` on `--retail-steps`, with the camera on retail's to the unit.
- **Spore Gas** stages the same way (`0x801F73C8..0x801F73D8`), but the module undoes each step a pass later. Arm 0 copies the victim's live `+0x34..+0x3B` into `0x801F7B00` (`0x801F6B70..0x801F6B94`), and every pass of arm 4 copies it back at its start, ahead of the hit (`0x801F7018..0x801F703C`).

A `--watch` recording of `rugi_berserker_2_pre_spore_gas` on Vahn's pair holds only those two writers: the cut's `sh v1,0x38(s2)` (`0x800479CC`, `-80` on hits 2 and 3, `-53` on the knockdown's) and the module's restore. Each hit's flash and flinch are therefore drawn at the stepped-back seat for the pass it lands on, and the knockdown slides from the seat the last restore left. The seat ends at `-207`; without the restore it would end at `-343`.

The port restores on the pass's opening tick only (`CastFxState::spore_gas_pin`). Vahn's live and display pairs then match retail's to the unit through the knockdown, and the film reads `.9918` against `.9842` on `--retail-steps`, `.9828` against `.9762` plain. Grade `disassembly` + `capture`.

### Settle waits

Several bodies wait, before they finish, for the seats they hit to stop reacting. The port carries these waits (`ChainSettle`, held by the band's caller). Each tests a seat the same way: a live seat (`+0x14C != 0`) has settled once its playing clip `+0x1D9` is back at `0`, and a dead one once it reads the down clip `8`.

| Body | Arm | Seats | Dead monster settles on |
|---|---|---|---|
| PROT 0935 Earthquake | 6 | the row the caster's `+0x1DD` names | prim word `+0x04` at `0` |
| PROT 0936 Hyper Crush, 0960 `0xA6` | 8, 6 | party seats `0 .. ctx[+0x00]` | - |
| PROT 0937, 0939, 0956 `0x75` | 7, 5, 3 | the victim | clip `8` |
| PROT 0947, 0948 | 5, 5 | the victim | clip `8` or prim word `0` |

Retail's waits have no bound. The port stops waiting after `SETTLE_TICK_LIMIT`, because an engine clip that never reported the expected id would hold the band forever. The engine's prim word is its colour word: a monster's defeat fade has finished when it reads `0`. PROT 0919 (Spoon) is not gated here. It is a summon-band module, and the stager decides that band's length.
