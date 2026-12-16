# Cast modules: damage

Part of [cast modules](../cast-module.md): baked per-hit powers, the clamp shapes, row sweeps and the hit tint.

Each hit of a cast is one call into a roll wrapper with a **baked per-hit power** in `a0`, followed by an apply: clamp the roll against the victim's HP `+0x14C`,
accumulate into the damage-popup word `+0x10`, write HP back. The power is an
immediate compiled into the module image, so a cast never reads the
move-power table for its magnitude. Which wrapper a module calls is tabulated
on [battle-formulas.md](../battle-formulas.md).

## Baked power constants

<a id="the-baked-power-constants"></a>

Read off the `a0` set at each `jal` into `0x801DD0AC` / `0x801DD4B0` /
`0x801DD6B4`:

| Module / routine | Wrapper | Powers (call-site order) |
|---|---|---|
| 903 tick | `FUN_801DD0AC(.., 7)` at `0x801F74AC` | `0x12` |
| 904 tick | `FUN_801DD0AC` at `0x801F7D38` | `0x11` |
| 908 tick | `FUN_801DD0AC` at `0x801F76CC`, `0x801F7C14` | `0x12`, `0x10` |
| 910 applier `0x801F81DC` | `FUN_801DD0AC(0x12, 7)` at `0x801F887C` | `0x12`, four slashes from one site |
| 927 (Juggernaut) stager and tick | `FUN_801DD0AC` with `a1 = 7`, the shared kernel's summon branch | `0x12` at `0x801F8758` (stager) and `0x801F7E0C` (tick) |
| 935 (Earthquake) | capture wrapper at `0x801F7AFC` | `0x1AE` |
| 945 (Water Column) | `FUN_801DD4B0` | `0x30` |
| 949 tick | `FUN_801DD4B0` at `0x801F7318` | `0xC0`, baked at `0x801F72F8` |
| 957 tick `0x801F6A14` | `FUN_801DD4B0` | `0x100` |
| 958 (Blazing Slash) | `FUN_801DD6B4` | `0x30, 0x38, 0x38, 0x38, 0x40, 0x30` (the sixth site is `0x801F88D8`) |
| 959 (Megaton Press) | `FUN_801DD6B4` at `0x801F71E8`, `0x801F7A90`, `0x801F7EBC` | `0x80`, `0x80`, `0x30` (the last fires four times inside arm 15) |
| 960 (Plasma Strike) | `FUN_801DD6B4` | `0x1C0` |
| 966 stager `0x801F8D64` | `FUN_801DD4B0` | `0x100` |
| 966 tick body | `FUN_801DD4B0` at `0x801F8610` | `0x327` |

Further constants are in the [tick-body tables](routine-catalogue.md#tick-bodies).
`World::baked_module_power` seeds the engine's wrappers from these
(`cast_module_ticks::baked_power_for`, `CAPTURE_SITE_POWERS`), feeding
`capture_bypass_predamage` / `capture_respect_predamage`.

When reading a power off an image:

- The stager and the tick are two routines with their own sites. 966's stager bakes `0x100` and clamps
  shape B; its tick bakes `0x327` and clamps shape A at `0x801F863C`. 0927 has
  `0x12` on both sides and only the clamp differs. A module's entry number names its stager.
- The power can be set in the call's delay slot. PROT 0951's `0x5B` body sets `a0` after the call
  word: `jal 0x801DD4B0` at `0x801F7F88` with `addiu a0, zero, 0x80` in its
  delay slot.
- The power can come from a register used for something else. PROT 0918's arm gate
  `addiu v0, zero, 0x12; bne v1, v0` compares the phase byte against `0x12`
  and the call reuses the register (`move a0, v0` at `0x801F8798`), so the
  phase number and the baked power are one constant.

Measured rolls (`capture`, one driven cast each; see
[measured arm timing](timing.md#measured-arm-timing)):

| PROT | Call site | `a0` | Wrapper return | HP lost |
|---|---|---|---|---|
| 0903 | `0x801F74AC` | `0x12` | 247 / 417 | 76 (bar emptied) / 417 |
| 0904 | `0x801F7D38` | `0x11` | 371 | 371 |
| 0908 | `0x801F76CC` | `0x12` | 522 | 130 (a quarter) |
| 0908 | `0x801F7C14` | `0x10` | 541 | 405 (three quarters) |
| 0910 | `0x801F887C` | `0x12` | 427, 427, 380, 384 | 106, 106, 95, 96 |
| 0959 | three sites | `0x80`, `0x80`, `0x30` | 67 / 71 / 26 / 25 / 30 / 25 | applied unscaled |

PROT 0910 takes a quarter of the roll (`return >> 2`) per slash: the `srl s1, s1, 2` at `0x801F8898`
sits between the two operands of the running-total update at `0x8007BD14` and
rewrites the register the clamp at `0x801F88F0` and both stores at
`0x801F8900..0x801F8910` then use. The two heals match their formulas: at magic level `3`, PROT 0905 restored `320` (`3 * 0x20 + 0xE0`) into a seat on
`42` of `999` HP and PROT 0911 restored `640` (`(3 << 6) + 0x1C0`). MP costs
read off the same casts: `0x81` 10, `0x82` 24, `0x83` 6, `0x85` 13, `0x86` 36,
`0x88` 32, `0x89` 18.

## Astral Slash

<a id="astral-slash-rolls-no-wrapper"></a>

Astral Slash deals its damage through the melee kernel and not through a wrapper. PROT 0952's `0xB8` body (`0x801F6A0C`) has no damage site. Arm 2 stages clip
`0x0A` on the caster and parks the battle's strike cursor (`ctx[+0x15] = 0xFF`,
`0x801F6E74..0x801F6E78`), and the anim tick
`FUN_80047430` calls `FUN_801EC3E4` on the playing entry every frame
(`0x800478A0`), and Gaza's entry `0x0A` carries four beats (`14 15 16 17`) with
power bytes `0D 0E 0F 10`. Four melee hits accumulate and, the cursor parked,
the total lands in live HP on the fourth beat. The guard ladder is the kernel's
inlined copy, keyed on the attacking monster's element, so a Luminous Jewel
halves the cast against light-element Gaza
([melee ladder](../battle-formulas.md#underdog-rewrite-chip-floor-and-cap)).

**Camera.** The body arms its own. Arm 2 turns the caster onto the victim's body
pair (`0x801F6D58`) and frames the caster at pitch `0x40`, yaw `0xA00 - facing`,
TR `(0, 0x500, 0x600)` over `0xC` frames (`0x801F6DE8`), seeding the countdown
`scalar << 6`. Arm 3 re-aims on the caster every pass (`0x801F6F8C`): yaw
`cd / 8 + 0xBC0 - facing`, TR z `0x700 - cd / 2`, writing back both pairs. Arm 4
frames the victim's body pair (`0x801F70BC`): yaw `cd / 32 + 0xB80 - facing`, TR z
`0x900 - cd / 8`. A retail film of `battle_kor_gaza_165_astral_slash_mid_cast`
reads the arms pass for pass; `cast_module_camera::astral_slash_camera` is the
port.

**Black stage.** The strike plays on a black stage because of the clip's own data. Entry `0x0A` carries the solo byte `+0x87 = 2`; the commit `FUN_8004E13C`
writes it to `ctx[+0x243]` (`0x8004E2C0`), and the stage ramp of
`FUN_80050120` then lifts the backdrop pair's ceiling from `0x800` to `0x1000`
([the stage meshes](../battle-stage-camera/background.md#near-colour-and-depth-cue)). A
retail film with the pair's `+0x78` words watched reads the weight held at
`0x800` through the walk, climbing `step << 6` a pass from arm 2's commit to
`0x1000`, where the pair leaves the draw, and falling back from the `0x71`
exit's clear.

**Port.** `World::run_cast_module_code` parks the caster's strike index on arm
2 and marks the band's fold as owed nothing (`module_skips_fold`), so the
cast's outcome is the hits `World::tick_battle_hit_events` lands off the
staged clip. That word and the arm latch beside it (`module_hit_arm`) belong to one cast. Both arming seams clear them (`World::arm_summon_stager`, `World::arm_capture_cast_module`), so a split cast whose second hit arm raises the word after its fold has run cannot pass it to the next cast.

The clip commits from inside the action SM's step, which runs on a copy of the context. In the module band `World::step_battle` carries the
commit's stores (`CommitCtxStores`: the latch, the swing re-seed, the coin)
over the copy's write-back, as retail's commit writes the context in the anim tick. Without them the latch would stay `1` and the arena would be drawn behind the strike. Disc oracle: `engine-core/tests/astral_slash_clip_damage_disc.rs`.

## The three clamp shapes

<a id="the-three-clamp-shapes"></a>
<a id="the-two-clamp-shapes"></a>

The 64 images hold **83** `jal` words into the three wrappers, **79** inside a
frame-matched function of the image carrying them. The other four sit in an
inherited tail: PROT 0911's `0x801F887C` is 0910's, 0951's `0x801F8E04` is
0934's, 0952's `0x801F7F88` is 0951's and 0965's `0x801F853C` is 0964's. Of
the 79 own sites, **70 clamp shape A, seven shape C, two shape B**. All three
are ported in `cast_module_ticks`.

| Shape | Cap | Compare | Can kill | Negative roll | Sites |
|---|---|---|---|---|---|
| A | live HP | `sltu` (unsigned) | yes | reads as huge, rewritten to the whole bar: kills | 70, including 0945, 0957 (both bodies), 0958, 0960 |
| B | `HP - 1` | `slt` (signed) | no, leaves 1 HP | passes unclamped: the subtract raises HP | 2, both stagers: `0x801F8758` (0927), `0x801F8F08` (0966) |
| C | `HP - 1` | `sltu` (unsigned) | no | rewritten to `HP - 1` | 7, all tick bodies or their callees |

```text
shape A                    shape B                    shape C
a0 = victim[+0x14C]        v0 = victim[+0x14C]        v0 = victim[+0x14C]
sltu v0, a0, dmg           v1 = v0 - 1                v1 = v0 - 1
if v0 { dmg = a0 }         slt v0, v1, dmg            sltu v0, v1, dmg
victim[+0x10]  += dmg      if v0 { dmg = v1 }         if v0 { dmg = v1 }
victim[+0x14C] -= dmg      (same two stores)          (same two stores)
```

The wrapper's return is a signed word, so a negative roll behaves differently under a signed and an unsigned compare. The stager sweeps of 0927 and 0966 cannot kill, but their ticks clamp shape A and can.

Shape C sites:

| Wrapper site | Owner | Routine |
|---|---|---|
| `0x801F76CC` | 908 `summon_zenoir` | tick `0x801F69D8`, the `/4` splash arm |
| `0x801F7108` | 915 `summon_mushura` | tick `0x801F69D8` |
| `0x801F8114` | 928 `summon_palma` | tick `0x801F69F4` |
| `0x801F7E4C` | 929 `summon_mule` | tick `0x801F69FC`; the apply is 117 instructions later at `0x801F8020` |
| `0x801F7BA0` | 932 `summon_meta` | tick `0x801F6A34` |
| `0x801F7CCC` | 933 `summon_terra` | tick `0x801F6A30` |
| `0x801F8E04` | 934 `summon_ozma` | tick `0x801F6A40`; apply at `0x801F8F9C` |

0929 and 0934 park the return in a saved register across a branch, so a census
has to follow the roll register to its apply rather than window the call.

### Swordie's four slashes

PROT 0910 picks its cap at run time, so only the last of its four slashes can kill. The applier `0x801F81DC` counts its slashes in the module word `0x801F8DAC` and chooses the cap from that count:
`HP - 1` on slashes 1..3 (`0x801F88D8` / `0x801F88E4`), live HP on slash 4
(`0x801F88E8`), with one `sltu` at `0x801F88F0` either way. A cap of `HP - 1` on a victim already at `0` is `0xFFFFFFFF`
(`lhu` then `addiu -1`), so nothing clamps.

The applier is a per-slash state machine. Each slash has a progress word at
`0x801F8D9C + slash * 4`. A call returns at once when the word has reached
`speed << 6` (`0x801F8264`); otherwise it grows the word by `rate * speed`
(`0x801F8280`, `rate` = `0x1F800393`, `speed` = `0x1F80037D`) and lands the
hit (counter, wrapper roll, cap, reaction) only on the call that carries it
over the limit. The tick `0x801F69EC` calls it from three sites
(`0x801F78E8`, `0x801F7928`, `0x801F7A08`); the roll is
`addiu a0, zero, 0x12` / `addiu a1, zero, 7` / `jal 0x801DD0AC` at
`0x801F8874..0x801F887C`, and the HP store is `sh v1, 0x14C(s2)` at
`0x801F8910`. Arm `9` starts slash `i` once `ctx[+0x6D8]` passes
`(i + 2) * speed * 16`, so the four slashes overlap, and arm `0x0A` keeps
calling all four until the last has landed and a `speed << 7` countdown
(`0x801F8DB0`) has drained. Arm `9` tests its exit once a pass (`0x801F7960`), so at a
frame step of `4` it leaves on timer `800`, a whole pass past `96 * speed`; leaving on the first vsync over that would drop the pass's other slash steps and land the later three hits a pass late.
At four vsyncs a tick those gates give arm `7` 65
ticks and arm `9` 25, the measured dwell. Port:
`seru_magic_ticks::swordie_slash_step`, driven by
`World::run_cast_module_code` on the world's frame step. Each landing rolls for
real and applies its quarter, and the four are the cast's damage. Slashes 1..3
store `0` into the readout flag (`0x801F88DC`) and the fourth does not, so the
cluster opens on it as `4 HIT`.

## Row sweeps

<a id="the-two-aoe-sweeps"></a>

Some modules hit a whole row at once. Two stagers do it, driven by the move script through
opcode `0x20` rather than by the phase machine:

| | PROT 0927 (Juggernaut) `0x801F85A8` | PROT 0966 (Evil Seru Magic) `0x801F8D64` |
|---|---|---|
| seats swept | `actor_table[3 ..]`, the enemy row | `actor_table[0 ..]`, the party row |
| bound | `ctx[+1]` (monster count) | `ctx[+0]` (party count) |
| skips | `+0x14C == 0`, `+0x16E & 4` | the same two |
| wrapper | `FUN_801DD0AC(0x12, 7, seat)` | `FUN_801DD4B0(0x100, ctx[+0x13], seat)` |
| clamp | shape B | shape B |
| also writes | - | `+0x1DA = +0x1F1`, `+0x1DC += 1`, `+0x21D = 2` |

Cort's Evil Seru Magic sweep stages each victim's knockdown and slows every hit seat. Four tick bodies sweep the party row
`actor_table[0 .. ctx[+0]]` too, all with shape A, so they kill:

| Body | Sweep arm | Site |
|---|---|---|
| 938 `0x4E` Chaos Breath | phase `2` | `0x801F7750` |
| 938 `0xB7` Mystic Circle | phase `3` (table word 3 at `0x801F69E4`) | tests only `+0x14C == 0` (`0x801F70D0`), with no Stone guard, so it hits a petrified seat |
| 965 `0xB6` Doomsday | phase `0x0B` (the `beq v1,0x0C` / `slt` pair at `0x801F6AE8` sends it to `0x801F7648`) | |
| 966 tick | arm 26 | power `0x327`, see [PROT 0966](notes-enemy-casts-late.md#prot-0966-evil-seru-magic) |

**Draws between seats.** Only Chaos Breath draws `rand()` between its seats. Its seat body follows the wrapper with two calls for Venom and Toxic (`jal 0x80056798` at `0x801F7888` / `0x801F78B0`, `World::sweep_status_rolls`). Mystic Circle's (`jal 0x801DD4B0` at `0x801F70EC`, the numeral at `0x801F7100`) and Doomsday's (`0x801F77B4..0x801F7840`: the wrapper, the numeral, the clamp, the HP store and the knockdown stage) run from one wrapper call to the next with no draw.

A `--wrapper-trace` recording of Doomsday enters its three rolls on seeds exactly three draws apart, and on retail's seed the port lands the recording's `2243`, `2188` and `2308`. With the status pair drawn for all three bodies the later victims would roll on other words (`2370` and `2359`). Grade `disassembly` + `capture`.

**Numerals.** Every seat body of the three pushes the raw roll
through the popup push `FUN_801F44A0(roll, seat)` between the wrapper and the clamp:
`0x801F77D4` in Chaos Breath's, `0x801F7100` in Mystic Circle's and `0x801F77C8` in
Doomsday's. The bodies write the HP themselves and the band's fold is waived, so nothing else raises the numbers. With the pushes (`World::push_sweep_popups`) `dohaty_dohati_chaos_breath`'s
arm 3 holds retail's `366`, `343` and `358` over the row and reads `.936` against
`.926` on `--retail-steps`. Grade `disassembly` + `capture`.

<a id="the-hit-tint-colour-blend-and-impact-selector"></a>

## Hit tint

A hit colours the struck body and can make it burn or spark. Beside its HP write a hit arm stores the struck seat's colour word `+0x04`,
its blend `+0x0C = 0x1000` and the impact selector `+0x21F`. The selector controls particles: the anim decode `FUN_8004998C` emits an effect-`0x0B` fire puff off
a selector-`1` body once its node's red lane reaches `0xB0`, and an
effect-`0x10` spark off a selector-`2` one
([the emitter](../battle-action-helpers.md#the-burning-body-emitter-at-the-tail-of-fun_8004998c)), for as long as the tint state
machine keeps the byte. Blade Breath's burning victim, for example, comes from that emitter and not from a spawn record of the module: PROT 0962's arm 3 writes `1` (`0x801F7F68`) and the
fire comes off Gala's body on the anim tick's accumulator.

| Module | Arm, edge | Seat | `+0x04` | `+0x21F` |
|---|---|---|---|---|
| 0904 Theeder | 4, pass (`0x801F6EDC`); 5's pass clears it (`0x801F70AC`) | creature | - | `2` |
| 0908 Zenoir | 7, pass (`0x801F761C`) | creature | - | `1` |
| 0908 Zenoir | 8, pass (`0x801F7800`) | victim | `0x3FF` | `1` |
| 0908 Zenoir | 11, pass (`0x801F7D5C`, `0x801F7F64`) | victim, live row | `0x3FF` | `1` |
| 0909 Viguro | stager arm 0 (`0x801F7B74`, `0x801F7BA8`); arm 1 clears it (`0x801F7C60`) | creature | `0` | `2` |
| 0909 Viguro | 11, pass (`0x801F7260`) | live row | - | `2` |
| 0909 Viguro | 13, pass (`0x801F76F8`) | live row | `0x3FF00000` | `2` |
| 0914 Gola Gola | 12, pass (`0x801F7470`) | live row | - | `1` |
| 0914 Gola Gola | 13, pass (`0x801F7804`) | live row | `0x3FF` | `1` |
| 0916 Aluru | 18, pass (`0x801F8684`) | victim | - | `2` |
| 0923 Gilium | 20, pass (`0x801F8A24`) | live row | `0x3FF00000` | `1` |
| 0932 Meta | 18, pass (`0x801F7C78`) | live row | `0x3FF` | `1` |
| 0934 Ozma | 17, 18, every pass (`0x801F7F38`, `0x801F7F58`) | creature | - | `2` |
| 0934 Ozma | 21, pass (`0x801F85D4`); 22 and 23, every pass, at the arm's head (`0x801F86CC`, `0x801F8948`); 24, every pass, ahead of its countdown (`0x801F8D4C`) | live row | `0x3FF003FF` | `2` |
| 0937 Hyper Lightning | 7, every pass (`0x801F7580`) | victim | - | `2` |
| 0948 Cross Beam | 3, pass (`0x801F7044`) | victim | `0x3FF` | `1` |
| 0950 Rolling Flare | 3, countdown at most `0x40` scalars (`0x801F7F44`, `0x801F7F48`) | both seats | - | `1` |
| 0958 Blazing Slash | 6, 7, every pass (`0x801F7440`, `0x801F7574`) | victim | - | `1` |
| 0960 Plasma Strike | `0x0D`, pass (`0x801F8200`) | victim | `0x3FF00000` | `2` |
| 0962 Blade Breath, Thunder Needle | 3, pass (`0x801F7F68`, `0x801F78E8`) | victim | `0x3FF`, `0x3FF00000` | `1`, `2` |
| 0963 Genocidal Cannon | 14, pass (`0x801F7D20`) | party row | `0x3FF` | `1` |

The table is `legaia_engine_cast::cast_module_impact`, applied by
`World::apply_module_impacts` after the views' fold-back; PROT 0962 stores
through its chain (`BladeBreathShape::strike_sub_flag`), and PROT 0903 and 0904
through their tick ports. Theeder's arm 4 stores its creature's `2` right behind the
installer `FUN_801F19EC` (`0x801F6EC4..0x801F6EDC`), which the host runs after the tick,
so the store waits for the seat (`ModuleCamState::creature_impact`) as a clip staged on the same pass does.

The port tells a store from a word the tick left alone by comparing with the view's copy from before the tick, and the view of a creature not yet seated starts on the words the
installer leaves (`+0x04 = -1`, `+0x21C = 0`), not on what the slot last held. A hide that stores a colour word of `0` over a slot already at `0` is still a store, and a
flag-only store carries no colour.

### How long a body burns

A hit arm has to store the blend as well as the selector for the fire to last. The tint pass retires
`+0x21F` once `+0x0C` has drained to zero, so a hit arm that stamps the selector
without the blend gives a few frames of fire. Blade Breath's `0xA2` and `0xA3` hit
arms stamp `+0x04` and `+0x0C = 0x1000` beside it (`0x801F7F50..0x801F7F68`,
`0x801F78CC..0x801F78E8`): a write watch of the victim reads the blend draining `0x80`
a battle frame from the fourteenth frame on, the fire burning some forty. Plasma
Strike's arms 5 and `0x10` clear the victim's selector with its colour and state as
they pass (`0x801F7C0C..0x801F7C18`, `0x801F85CC..0x801F85D4`). Grade `disassembly` +
`capture`.

### Rolling Flare's burn

A selector-`1` body emits fire only once its red lane reaches `0xB0`, and a store of the selector alone does not change a body's colour. Rolling Flare's arm 3 also stores the tint state `+0x21C = 7`, the soft red,
through the last `0x60` scalars of its countdown (`0x801F7F00..0x801F7F28`), ahead of
the selector's last `0x40`, and its pass puts the state back to `0`
(`0x801F800C` / `0x801F8010`) while the selector stands: the red ramps down and the fire stops with it. The table carries a tint-state store beside the selector. With the red, the Gola Gola recording's draws match retail frame for frame and the film reads `.893` against `.878`; without it the two bodies would emit nothing, four draws a body a battle frame short. Grade `disassembly` + `capture`.

**Victim's turn.** The same pass turns the victim onto the caster: `FUN_80019B28(caster, victim) + 0x800` into
`+0x46` (`0x801F7FE4..0x801F7FFC`), behind the knockdown's stage, so the knockdown slides along
that heading and arm 4's shot on the victim's display pair follows it.
`rugi_gola_gola_v2_rolling_flare`'s Vahn turns `684` to `724` on the hit. The film reads `.9976` on `--retail-steps` (arm 4 `.994`), and `.9801` (arm 4 `.935`) without the turn, his slide `40` units of heading off. Grade `disassembly` + `capture`.

**Timing.** Both stores read the drained word. Arm 3 stores the word less `scalar * delta`
(`sw v1,-0x7950(s0)` at `0x801F7ED8`) and loads it back for each test (`lw` at
`0x801F7F10` and `0x801F7F30`), so the red and the selector land on the pass whose drain
takes the word to `scalar * 0x60` and `scalar << 6`. The pass also adds `scalar << 6` to the
drained word for arm 4 (`0x801F7F64..0x801F7F74`). Tested on the word the pass opened on, both stores would come a pass late and the fire would start a frame behind retail's: `rugi_gola_gola_v2_rolling_flare` reads `.956`
against `.906` on the opening word plain, `.971` against `.915` on `--retail-steps` and `.974` against `.972` on arm 3 with
`--rand-track`. Grade `disassembly` + `capture`.

### Element Strike's burn

PROT 0964's Element Strike body writes through the golem that stands in for the caster (seat 7) and through its hit loops. Its arm 1 branches into Flame (phases `2..=7`), Wind (`0x32..=0x37`)
and Thunder (`0x64..=0x69`), and the stores sit on each run's `k = 3` and `k = 4`:

| Run, arm | Edge | Seat | `+0x04` | `+0x21C` | `+0x21F` |
|---|---|---|---|---|---|
| Flame `k = 3` (`0x801F828C..0x801F829C`) | pass | creature | - | `3` | `1` |
| Flame `k = 4` (`0x801F82D0`) | every pass | creature | - | - | `1` |
| Flame `k = 4` (`0x801F8608..0x801F8618`) | pass, the hit loop | party seats with HP | `0x3FF` | - | `1` |
| Wind `k = 3` (`0x801F7AD0`) | pass | creature | - | `8` | - |
| Thunder `k = 3` (`0x801F7208..0x801F7218`) | pass | creature | - | `4` | `2` |
| Thunder `k = 4` (`0x801F7238`) | every pass | creature | - | - | `1` |
| Thunder `k = 4` (`0x801F7598..0x801F75A8`) | pass, the hit loop | party seats with HP | `0x3FF00000` | - | `2` |

`k = 4`'s every-pass store reads the prologue's stack word `1` (`lbu t3,0x28(sp)`),
on Thunder too. The hit loops skip a seat with no HP or with `+0x16E & 4` ahead of the
hit (`0x801F850C..0x801F8528`); the host reads the HP after the tick's hits and does
not read the status bit.

**What burns.** Seat 7 burns to the arm's end, and the party does not. The golem's `+0x21F` stays `1` (the `k = 4` every-pass store) under a red word `0x3FC`. Its strike clip `1` keeps the committed id `0x11` until its natural end, `265` vsyncs into the arm, so the after-image walk draws its two ghosts and each emits the body's fire.

A party seat's fire is short. Sampled each vsync on `battle_rugi_rogue_rogue_flame_mid_cast`, its `+0x21F` is `1` from the hit loop's pass to the moment its colour word reaches neutral: `+0x21C` is `0`, `+0x0C` is `0`, and the tint machine's decay arm eases the word from `(0x3FF, 0, 0)` by `32` a lane a battle frame (step `4`) and then retires the selector, `16` frames on and well before the arm ends. The engine's party seats follow the same rule.

**The golem's clip.** `k = 4` stages `0` without the bump (`sb zero,0x1da(v0)` at `0x801F8378`, Wind's at `0x801F7B78`, Thunder's at `0x801F72E4`, no `+0x1DC` store beside it), so the idle waits for the strike clip's end. The port holds the stage to the clip's end (`CLIP_GATED_MODULES`, the capture band's spell naming the module), and a creature the `k = 5` pass takes off draws no ghosts from the history it keeps (`battle_ghost_draws`). Committed at once, the golem would be on its idle from the arm's first pass.

**Draw counts.** The port still draws fewer words than retail in these arms. With the table's stores the Rogue Flame recording's arm-6 `rand()` draws read `293` against retail's `645` (`27` without them), and arm 7 `791` against `1590`.

A rand-word watch of the same cast (`--watch 0x80009010`, each draw with its caller) shows where retail's go. Through arm 7 retail runs `322` burning-body emits (`0x8004A61C`, four draws each, `ra` `0x8004A634`, `0x8004A670`, `0x8004A6B0`, `0x8004A744`) over its `49` passes, some six a pass to the arm's end, beside `200` draws from `0x801E01D4` and one frame-driver draw a pass (`0x80046D34`). On the engine's film arm 7's draws fall from `61` a pass to `11` by its fourteenth pass (`1178` against `1632`). Retail's ghost walk keeps drawing seat 7 through the arm's first `294` vsyncs, where the engine's stops twenty ticks in, because the engine's clip ends sooner in the arm. That is the arm's [frame span](../battle-stage-camera/frame-step.md#a-frames-span). Grade `disassembly` + `capture`.
