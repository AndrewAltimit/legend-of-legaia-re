# Settled threads: Battle - Camera, stage, effects and sound

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [battle area's pages](../battle.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

This page covers the battle camera, the battle stage and the start of a battle, the coloured
flashes and after-images of fighters, and sounds. A *framing* is a camera position and direction
chosen for one step of an action; the numbered *cases* are the camera routine's framings. A *walk*
is a gradual move from one framing to the next, toward its *endpoint*. A *seat* is a fighter's
place in the battle (0..2 party, 3 and up enemies), and `ctx` is the battle's main memory block.
The *Done band* is the pair of action states `0x50` / `0x51` that end an action. A *still* is a
saved state used as one frame of the picture comparison, and its *score* is the share of matching
pixels (`1.000` = all). The picture on the screen is two passes older than the RAM in a saved
state, so the comparison *walks back* the camera by two passes.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [Random framing style of a Spirit](#random-framing-style-of-a-spirit)
- [Battle hit tint](#battle-hit-tint)
- [Sound of a normal party attack](#sound-of-a-normal-party-attack)
- [Battle-intro tile shatter - the side-face shade page](#battle-intro-tile-shatter---the-side-face-shade-page)
- [Battle-intro transition length - `DAT_801D2458`](#battle-intro-transition-length---dat_801d2458)
- [Battle ground grid depth cue - the far colour](#battle-ground-grid-depth-cue---the-far-colour)
- [Endless camera orbit - the `0x19` attack-approach park](#endless-camera-orbit---the-0x19-attack-approach-park)
- [The Done band framing and the two orbit writers](#the-done-band-framing-and-the-two-orbit-writers)
- [Tutorial prompt machine exclusivity](#tutorial-prompt-machine-exclusivity)
- [The display object's sound-bank category](#the-display-objects-sound-bank-category)
- [The case `0xA` yaw clock](#the-case-0xa-yaw-clock)
- [Drawing of a hidden seat](#drawing-of-a-hidden-seat)
- [Yaw offset of a walked-back pose](#yaw-offset-of-a-walked-back-pose)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| Where does the port's battle camera differ from retail's? | resolved (nowhere, if it runs with retail's frame steps and random numbers; in a normal run it differs where the frame step does) | `disassembly` + `capture` | With the frame steps and `rand()` words of the recordings, the mean sustained error of the camera is `0.000` px over `170` strike films and `29` Seru films, `0.001` over `163` of enemy casts and `0.011` over `71` of arts. The last errors came from the order of camera and fighter moves in a cast module: arm `0xC` of PROT 0933 reads the mean position of its row before the cut (`0x801F7CC4..0x801F7DA0`). In a normal run the fight's pace moves it, by up to `18` px in the Seru films. [Films against retail](../../../subsystems/battle-stage-camera/camera-film-notes.md) |
| Why does the screen stay black between the intro of a battle and its first picture? | resolved (retail reads the disc in two stretches, about `160` vsyncs together) | `disassembly` + `capture` | The init of mode `0x14` reads the first monster species (`37` vsyncs until the first pass of the camera sweep). The stage loader `FUN_800513F0` then takes `95` to `125` vsyncs in one pass to put the party's models together and read each further species, two sectors of the sound index and the stage data of the region. During this time `rand()` is not called and no sound cue is processed. The port's retail-faithful mode waits equally long, within `5` vsyncs in six filmed battles ([the battle load](../../../subsystems/battle-stage-camera/intro.md#the-battle-load)). |
| Which style of framing did the Spirit of an earlier actor use? | resolved (a random choice made when the Spirit is prepared; no variable keeps it after the next action is prepared) | `capture` + `disassembly` | A write watch on `ctx[+0xD]` over two Spirits and two strikes finds two writers during a fight, in the same pass: the random value stored when any action is prepared (`0x801E2D30`) and, for a Spirit, `(rand() % 2) * 2` (`0x801E3024`). The byte keeps its value through the end of the Spirit until the next action is prepared. [Write-up](#random-framing-style-of-a-spirit). |
| Why does a party member outside the picture push a monster aside at the end of an action? | resolved (a body that is not drawn keeps the position at which it was last drawn) | `disassembly` + `capture` | Only `FUN_8004998C` stores the drawn position `+0x3C` / `+0x40`. It runs inside the draw `FUN_80048A08` (`0x80048A84`), which needs a colour word other than zero (`0x800481CC`) and a view depth of at least `0xA1` (`0x8001AEE8`). After Doomsday lines up the party, Noa is behind the camera and keeps that position (a `--watch` shows no store after arm 12). The code that keeps fighters apart then pushes Cort until his drawn position is clear of it. Port `World::refresh_drawn_battle_body_pairs` ([body pair](../../../subsystems/battle-action/port.md#where-an-action-leaves-its-combatants)). |
| Where are the see-through bodies near the camera drawn in two strikes on the overworld? | resolved (where the camera of the displayed frame puts them; that camera followed the attacker's earlier positions) | `disassembly` + `capture` | The captures of Lip Kid's and Death Wings' strikes are from the pass in which the attacker arrives. In that pass case 6 takes the attacker's position before the pass moves it. If the camera is walked back over the attacker's stored earlier positions, the bodies are where retail draws them (`.999`, `.994`). [Write-up](#a-walked-back-pose-about-twenty-units-of-yaw-off) |
| Which limbs are drawn dark in battle, and how? | resolved (the limbs of a party member that have Rot, per mesh object) | `disassembly` | `FUN_80048A08` loads the colour word `+0x74` and the blend `+0x78` again for each object (`0x80048BEC..0x80048C00`). For a party member (`+0x5A < 3`) it replaces both if the actor's `+0x16E` has a Rot bit and the object is in the range of that bit. The ranges come from a row of five bytes at `0x80077998 + (0x8007BD10[seat] - 1) * 5`: bit `0x08` is objects `row[0]..=row[1]`, `0x10` is `row[2]..=row[3]`, and `0x20` everything from `row[4]` up ([`renderer.md`](../../../subsystems/renderer/battle-actor.md#rotted-limbs-draw-dark)). |
| Does the code that picks a shout for an art remember the last pick for each character? | resolved (no; it keeps one byte for the whole party) | `disassembly` | `FUN_8004C140` picks again while the result equals `gp+0xA4A` = `0x8007BD62` (`beq` back to the `rand` call at `0x8004C3F8`) and stores the pick there. It then uses channel `0xC` if the formation id `gp+0x9F4` is `0x4F` (`0x8004C400..0x8004C414`). A list with only one entry whose channel was the last pick would loop forever. |
| Does the port draw retail's Rot and Curse marks over commands that are not available? | resolved (yes, in the native and the web player) | `disassembly` | The ring puts Rot on the Attack chip if `+0x16E & 0x38 == 0x38` (`FUN_801DBD04(0xA0, 0x42)`) and the Curse plate on the Magic chip if `+0x16E & 0x1000` (`FUN_801DBEC4(0xF8, 0x42)`), at `0x801D1314..0x801D1360`. The arts entry marks each direction with Rot through `FUN_801DBDDC(x, y, cost)` (`0x801D1DA8..0x801D1E54`). The pictures are the blue "Rot" and "Curse" of the `etim` page, drawn from `engine-battle-vm::battle_party_panel`. No state in the library has a party member with Rot or Curse, so no retail frame confirms the drawing. See [`arts-command-gauge.md`](../../../subsystems/arts-command-gauge.md#status-limb-gating). |
| Does retail check the size of the sprite list to which its fog sheets are added? | resolved (no) | `disassembly` | `FUN_8001FA68` adds an entry with eight instructions; the store is in the delay slot of the `jr ra`. Its caller loads the capacity into `a2` (`lh a2,2(a0)` at `0x8003F7FC`), but the function never reads it. Port `cutscene::sprite_stack_push`; `u16_list_append::list_append_u16` is the same address. |
| Which texture shades the side faces of the tiles when the screen shatters at the start of a battle? | resolved (one that the field always keeps in VRAM; the transition uploads nothing) | `capture` | [details ↓](#battle-intro-tile-shatter---the-side-face-shade-page) |
| How long is the transition from field to battle (`DAT_801D2458`)? | resolved (132 frames; 252 for the swirl) | `disassembly` | [details ↓](#battle-intro-transition-length---dat_801d2458) |
| Toward which colour does the ground grid of a battle fade with distance? | resolved (read at the moment of drawing; the port fades the grid the same way) | `capture` | [details ↓](#battle-ground-grid-depth-cue---the-far-colour) |
| Does the ground grid choose its tiles at random? | resolved (no; it goes through a table of four) | `disassembly` | `func_0x801d02c0` writes sixteen constant UV words to the scratchpad at `0x1f800034` (`0x801d0304..0x801d03a0`), and the drawing loop uses group `n` for quad `n`, `0x10` further each time. They are four fixed 32x32 tiles of the window `(192..=255)^2` in the order `sub_row * 2 + sub_col`, copied as they are, neither random nor mirrored. The origin of the grid has an extra `-0x200` on `z`. Pass 1 leaves out quads by a range of view `z` and has **no** test on screen position; pass 2 has that one. See [battle.md](../../../subsystems/battle.md#the-grids-own-constants-read-off-the-emitter). |
| Why does the camera circle forever in some fights (the Gaza 2 freeze in state `0x19`)? | resolved (caught in play, cause found, disc fix available) | `capture` + `disassembly` | [details ↓](#endless-camera-orbit---the-0x19-attack-approach-park) |
| Which framing do states `0x50` / `0x51` use, and how fast does the camera circle at the Begin/Run prompt? | resolved | `capture` + `disassembly` | [details ↓](#the-done-band-framing-and-the-two-orbit-writers) |
| Which `scene_tmd_stream` is the battle stage of a scene? | resolved | `capture` | A scene bundle has one stage stream per area, and the one for battle is not always the first. `map01` uses bundle slot 5 (entry 88), Rim Elm `town01` slot 6 (entry **7**). Engine `ProtIndex::battle_stage_entry_for_scene`. [details ↓](../../../subsystems/battle.md#which-stage-stream-a-scene-fights-in) |
| The model of a battle stage covers only half the horizon. Is the other half drawn, and how? | resolved (yes, by a second actor with a transform chosen per stage; object 1 is dropped) | `capture` + `disassembly` | `FUN_800513F0` creates **two** actors from one TMD (`0x80051A7C..0x80051AC0`, `ctx+0x106C` / `+0x1070`), and both are drawn. The second gets a half turn (`0x80051BC0`), or is mirrored in X (`0x80051CC4..0x80051CE4`) if the stage is in the table `DAT_80078B50` (`0x80051BCC..0x80051C18`). 15 battle saves agree with this. It is not "drawn once" ([re-do-not-re-walk.md](../../re-do-not-re-walk/containers.md#the-backdrop-shell-is-drawn-once-so-no-completion-exists)). [details ↓](../../../subsystems/battle.md#backdrop-shell---two-copies-of-one-mesh). |
| How is the code overlay of a battle stage loaded (`+0x47`)? | resolved | `disassembly` | `FUN_800520F0` loads one into slot B through `FUN_8003EC70(_DAT_8007B64A + 0x47)` (`0x8005267C..0x800526A0`). Id `0` loads nothing, which is the case in every catalogued battle except the Tetsu tutorial. Engine `engine-scene::overlay_loader::battle_stage_overlay_entry`. [details ↓](../../../subsystems/battle.md#stage-overlay-dispatch-the-0x47-loader-band) |
| What shows the tutorial boxes at the start of the sparring fight with Tetsu? | resolved (the routine is found, ported and in use) | `disassembly` (the routine exists in one file only, by byte comparison; the texts are shared with 0968) | [details ↓](#tutorial-prompt-machine-exclusivity) |
| What sets the battle-stage id to `1` (the sparring tutorial)? | resolved | `disassembly` + disc bytes | A system flag that is used once sets it, not the formation, the scene or the monster. The end of `FUN_801DA51C`, where it enters a battle, sets the stage id to `0` in a delay slot and tests flag `0x19`. If the flag is set, it writes `1` and clears the flag (`0x801DA67C..0x801DA6B0`). The only place on the disc that sets the flag is Tetsu's record in town01 (`50 19`, two ops before its op `3E FF`, which starts the battle). Port `battle_tutorial::TUTORIAL_ARM_FLAG`. [details ↓](../../../subsystems/battle.md#who-writes-stage-id-1---the-one-shot-arm-flag-0x19) |
| What writes the stage id `_DAT_8007B64A` a second time, in the middle of a battle? | resolved (one store; the earlier address was wrong) | `disassembly` | The end of `FUN_801E6968` (`sb` at `0x801E6D2C`, battle state `0x50`), after the Final Heal of the Lost Grail. If the formation still starts with `0xB5` (Cort) and the first monster is dead, it becomes `3` (entry 969, the change of form), and the module is loaded in the same frame. Port `engine-battle::battle_stage_module::boss_transition_stage_id` through `World::battle_stage_id`. `0x801fd514` is from a dump with a wrong base; see [re-do-not-re-walk.md](../../re-do-not-re-walk/field.md#a-second-stage-id-writer-at-0x801fd514-in-the-0897-band). [details ↓](../../../subsystems/battle.md#stage-overlay-dispatch-the-0x47-loader-band) |
| Is object 1 of the stage model, the dust on the ground, drawn in the arena? | resolved (no; the battle loader in SCUS removes it unless `_DAT_8007B64B` is set) | `disassembly` + `capture` | `FUN_800513F0` creates two background actors. If `_DAT_8007B64B` is zero (`0x80051ABC`), it lowers both part counts by one and shifts each list from index 1 down (`0x80051AD4..0x80051BAC`). The only writer on the disc is `FUN_801D9E1C` at `0x801DA0AC`. In the arena the byte stays clear: `autorun_w4d_dome_decal_flag.lua` reads `0x00` at `0x80051ACC` the one time the loader runs for a contest, and logs no write to it ([`minigame-muscle-dome.md`](../../../subsystems/minigame-muscle-dome.md#object-1-is-trimmed-by-the-loader-_dat_8007b64b)). |
| What is the byte at `actor[+0x22C] + 0x80` that is added to the category of a sound cue? | resolved (the sound-bank category of the actor's display object, values `{0, 7, 8}`; it is not an element) | `disassembly` | [details ↓](#the-display-objects-sound-bank-category) |
| Are the renderer's primitive kinds 8..11, which can be lit, ever used? | resolved-negative (no lighting is ever run) | `capture` | `0x8004409C` / `0x8004423C` / `0x80044434` / `0x800445B0` were not reached once in 1111 overworld frames of `map03`, 347 + 470 field frames (`map02`, `ropeway`) and ~1160 battle frames. The control depends on the scene. A kingdom overworld never uses the SCUS primitive routines (13 breakpoints, no hits). It draws through eight replacements in PROT 0901, and all of those were reached in the same run. Probe `autorun_w4d_light_kind_hits.lua`; [`renderer.md`](../../../subsystems/renderer.md). |
| Does the waiting step of the battle tutorial draw anything? | resolved-negative (widget kind `0xD` draws nothing) | `disassembly` | The record of the waiting step at `0x801F75F0` has widget kind `0xD`. `FUN_80031D00` branches on the kind alone and has no drawing code for it, so the pause between two texts is only a timer. |

<a id="a-spirits-framing-style-is-a-coin-no-word-keeps"></a>

### Random framing style of a Spirit

Grade: `capture` + `disassembly`. A write watch on `ctx[+0xD]` (`autorun_battle_end_film.lua` with
`LEGAIA_WATCH_CTX=0xD`, from `battle_jou_party_gala_chain_mid`, two Spirits and an Attack a round)
lists every store over `2600` vsyncs. Two of them happen during a fight, in the same pass. When an
action is prepared, the byte becomes `rand() % 4` (`sb v0,0xd(a0)` at `0x801E2D30`). For a Spirit
it is then replaced by `(rand() % 2) * 2` (`0x801E3024`). The only other stores are three places
in the results code (`0x8004E628`, `0x8004EE24` / `0x8004EF40` storing `1`, `0x8004FC8C` storing
`0`).

One Spirit got `0` and was framed at pitch `0`, TR y `1280`. The next got `2` and was framed at
pitch `128`, TR y `1024`, which is the code for style `2` in [the style
fork](../../../subsystems/battle-action/inner-dispatch.md#ctx0xd---the-per-action-camera-angle-variant).
Each kept its byte through `0x48`, `0x50`, `0x51`, `0x5A`, `0x0A` and `0x0C`, and was overwritten
when the next actor's action was prepared in the `0x0C` pass. After that only the camera's current
position shows the style of the earlier Spirit, and the walk of the later action gradually removes
it.

A capture taken during that walk shows a frame two passes older than its RAM. The camera-walk
tasks that are still in the actor pool give the pose of that frame, including pitch and TR y ([the
walker tasks](../../../tooling/retail-compare/displayed-frame.md#the-walker-tasks-name-the-root)),
so the comparison does not need to know the style.

<a id="the-battle-hit-tint---what-a-landing-hit-writes-and-how-it-reaches-the-pixel"></a>

### Battle hit tint

*Status:* resolved. Evidence: `capture` (the three words, the speed at which they change and the
rule for the pixels, read from two consecutive save states; every write and test also in
disassembly).

A hit that connects writes three colour words on the actor that was hit. They are chosen by
`+0x7A` of the acting record (party melee and arts) or by `+0x0A` of the move-power record
(monster specials). The code that shows hits then moves them back to neutral, and the draw passes
them to the GTE as far colour + `IR0`, which multiplies the texel.

- **Writing the words.** `FUN_801EC3E4` `0x801EE3D4..0x801EE43C` stores
  `+0x04 = 0x801F53D4[sel - 1]`, `+0x21F = sel` and `+0x0C = 0x1000`, with `sel = record[+0x7A]`.
  A `beq zero` skips it for selector zero, and `sltiu v0,v0,0x6` limits the selector. Nothing
  returns earlier, so every hit that connects gets here, including one absorbed by Stone.
- **What the limit is for.** It does not protect the table. Six archive entries have the value
  `6`, which means a chance of Curse without a tint (`0x801EE690`, a 1-in-4 `+0x16E |= 0x1000`
  roll). Test: `battle_afterimage_gate_real.rs`.
- **Other places that write them.** `FUN_801E09F8` `0x801E15AC..0x801E15EC` does the same for
  monster specials from `move_power[+0x0A]`, in the impact phase of each arm
  (`ctx[+0x24E + i] == 3`). The code for clip `0x18` in `FUN_8004CE2C` stores the same three words
  (`0x8004D1D4..0x8004D1E4`, `0x8004D28C..0x8004D29C`).
- **Return to neutral.** State 0 of `FUN_80050120` (`0x800501A4..0x80050210`) moves the word
  toward `0x20080200` by `1 * dt * 8` per colour and frame, then lowers `+0x0C` by `dt << 5`, then
  clears `+0x21F`. The jump table at `0x8001532C` gives states `1` / `3` / `4` / `6..=10` fixed
  colours with `+0x0C = 0x1000`, state `2` the fade of a capture, and state `5` no change.
- **Capture.** `battle_gimard_tail_fire_b` -> `_a` have Vahn at `+0x21F = 1`, `+0x0C = 0x1000`,
  with red `0x35F` and then `0x31F`, which is eight frames of the return. `battle_melee_hit_spark`
  (Vahn's Somersault on Gimard) has Gimard at the neutral word, `+0x0C = 0`, `+0x21F = 0`:
  selector `0` gives no tint.
- **All records on the disc.** Every basic attack in the player files and every art like
  Somersault has selector `0`. Only five records of Vahn's arts (selector `1`) and two of Gala's
  (selector `2`) tint their target.
- **The pixels.** `FUN_8004A908` packs the colours into `+0x74` of the render node and copies
  `+0x0C` into `+0x78`. `FUN_80048A08` passes them on as far colour + `IR0` (`gp[0x9D8]` /
  `gp[0x9DC]`). Vahn, when hit, has red `160..248` and green / blue `8..80` across his texture, so
  the colour is multiplied with the texture and does not cover it.

Port: `engine-battle-vm::battle_formulas::tint_sm_step`, `World::arm_impact_tint` at the three
places where a hit connects, and `MonsterAnimation::impact_class` for `+0x7A`. Both players use
`IR0 = blend / 0x1000` toward the unpacked colours (`battle_impact_fx::tint_ir0`).

This is described in full in
[battle.md](../../../subsystems/battle.md#how-the-tint-words-reach-the-pixel).

<a id="what-a-normal-party-attack-sounds-like"></a>

### Sound of a normal party attack

*Status:* resolved. Evidence: `disassembly` throughout; the first condition also by `capture` (N =
4, probe `autorun_w4d_melee_grunt_gate.lua`).

A normal attack plays **neither** of the two possible sounds. The grunt from `XA30` needs a strike
that sets the defender's reaction from `+0x1F3`. The sting `0x10C` needs an effect handle in
`_DAT_8007BD84` that is not null.

- **Which sound** (`FUN_801EC3E4`, by `_DAT_8007BD84`). If it is zero,
  `FUN_8003D53C(0x1D, chan, dur)` plays the grunt at `0x801EEB44` (per character `(0,0x26)` /
  `(4,0x2E)` / `(6,0x1A)` from `DAT_8007BD10[seat]`), and a second read at `0x801EEB60` skips the
  sting. If it is not zero, the code jumps over the grunt (`0x801EEAC8`) to
  `FUN_8004FE5C(0x10C, seat)` at `0x801EEBE8`, whose voice part needs `FUN_8003DE7C(1) == 0`
  (`0x8004FE9C`). The seat for the grunt is in `s6` (`0x801EEA70`), for the sting in `s4`.
- **The condition before both.** `0x801EEA88` / `0x801EEAA0` require `s7 != 0` and
  `s7 == actor[s4][+0x1F3]`. `s7` is the pose byte that is written to `+0x1DA` at `0x801EEC6C`. Of
  the fourteen instructions that can set it before the comparison, one loads `+0x1F3`. That
  reaction depends on `sltu s0,s1` at `0x801EC878`, the [block roll](../../../subsystems/battle-formulas.md#block-roll):
  the pose is loaded when the attacker's score `s0` is below the defender's `s1`.
- **A third condition.** `0x801EEAB8 slti v0,v0,0x2` reads `_DAT_8007BC20`, a debug counter that
  the executable calls `xa_flag`. It is the state of the XA drive (`FUN_80016B6C` prints it at
  `0x80016EB8..0x80016EC0`, `FUN_8004DA00` clears it in five places) and not a character's level.
- **`_DAT_8007BD84` is the handle of an effect** and not a mode. It is also the word the damage
  code reads when it halves damage for an enemy defender. A search for every form of access (the
  `gp` form `0xA6C(gp)` gives none) in SCUS, all 1233 PROT entries and the overlay images finds
  three stores. `0x8004D658` and `0x80056080` are `sw zero` (start of a battle, start of a round).
  The third is PROT 0940 file `+0xCA0` = `0x801F7678`, where the stager of Cort's "Mystic Shield"
  keeps the handle that `FUN_80021B04` returned. `FUN_8004CE2C` uses the handle (`0x8004D548`; it
  writes `+0x56` / `+0x72` and reads `+0x10`) and releases it at `0x8004D658` together with cue
  `0x10D`. A normal attack loads no capture module, so the word is null.
- **Sound banks** (read from the disc). `XA27` is a bank of stings with eight stereo channels,
  `XA30` a bank of grunts with ten mono channels.
- **In a running game.** All four captured party attacks fail the condition: `s7` comes from the
  reaction poses at `+0x1EF` / `+0x1F0` / `+0x1F1` and never from `+0x1F3`, and neither
  `FUN_8003D53C` nor `FUN_8004FE5C` is called.

Port: `World::fire_melee_impact_cue` + `read_battle_xa_clip_bank`.

### Battle-intro tile shatter - the side-face shade page

*Status:* resolved. Evidence: `capture`.

The shading texture belongs to the field and is always in VRAM. The transition does not upload it.

- **The texture.** The four semi-transparent side faces of each tile use the 4bpp page at VRAM
  `(448, 0)`. It is the top-left `64 x 64` corner of **entry 0** of
  `legaia_actor_formats::field_char_textures` (PROT 0874 §2), a `256 x 256` 4bpp TIM at `(448, 0)`
  that stays in VRAM while the field runs.
- **CLUT and blend.** `clut 0x7641` = `(16, 473)`, CLUT index 1 of the 16 CLUTs of the same entry
  (a `256 x 1` ramp from black to bright with STP set). `tpage 0x0027` is ABR mode 1, so the side
  faces **add** the ramp to the opaque faces next to them.
- **Capture.** `scripts/pcsx-redux/autorun_tile_shatter_page.lua` walks
  `karisto_sol_pre_encounter` into a random encounter, stops on `FUN_801D0D24`, which runs style
  2, saves states on frames 1 / 8 / 24 of the shatter and logs every `LoadImage` / `MoveImage`
  rectangle. The rectangle at `(448, 0)` and the CLUT on row 473 are byte-identical to the pack
  entry before and during the transition and across two field scenes. **No upload touches them
  during the transition.**
- **Inputs of the drawing code (same capture).** The view matrix of each tile at scratch
  `0x1F8003C8` is the identity without translation from the second frame of the shatter on. In the
  first frame it is still the field camera's, so no tiles are drawn (`_DAT_8007B6CC` marks "not
  the first frame"). The near limit for the FT4s at `0x1F80037E` is `0x10`. `ZSF4` is `0x400`, so
  the OT depth is the plain average of the four corner depths.

This is described in full in
[`cutscene/battle-intro-styles.md`](../../../subsystems/cutscene/battle-intro-styles.md#what-style-2s-emitter-builds).

### Battle-intro transition length - `DAT_801D2458`

*Status:* resolved. Evidence: `disassembly`.

The transition lasts 132 display frames in every style except the swirl, which lasts 252.

- The init of the intro overlay always stores `0x84` (`addiu v0,zero,0x84` at `0x801CED14`,
  `sw v0,0x2458(v1)` at `0x801CED2C`), two instructions before the `sltiu v0,a0,0x5` that selects
  the style from `DAT_801D2460`. Slot `4` of the jump table (the swirl; table `0x801CE840`, code
  `0x801CEFEC`) then stores `0xFC` at `0x801CEFF4` / `0x801CEFFC`.
- This was read from the instruction words of PROT 0979 at load address `0x801CE818`. The
  decompiled `FUN_801ce8cc` goes past the end of that dump, so the C code alone does not settle
  it.
- The whole transition is timed by this number: the start of the fades, the ready bits at `- 0x1E`
  / `- 6`, and the tiles, which wait until `delay < elapsed * 0x3C` with `delay = rand() % 5000`.
  It takes ~84 frames until all tiles have started.

Port: `render-kernels::battle_intro_styles::intro_duration_frames`. This is described in full in
[`cutscene/battle-intro.md`](../../../subsystems/cutscene/battle-intro.md#how-long-a-transition-runs-dat_801d2458).

### Battle ground grid depth cue - the far colour

*Status:* resolved. Evidence: `capture` (control registers read at the grid draw).

The far colour of the grid is the one that is set for the background. The grid has no colour of
its own.

- **The drawing code.** `func_0x801d02c0` runs `DPCS` for each projected vertex with
  `IR0 = SZ >> 2`, without a limit (`srl` + `mtc2`; past `SZ = 0x4000` the blend goes beyond the
  far colour until `DPCS` limits its output). It contains **no `ctc2`**, so it uses whatever far
  colour is in the GTE's control registers when it starts. A save state cannot show which one that
  was: snapshots read `(0, 0, 0)` or `(4096, 4096, 4096)`, depending on what ran last.
- **The probe.** `scripts/pcsx-redux/autorun_grid_far_colour.lua` stops at the start of the
  routine and at its first `DPCS` (`0x801d061c`) and prints control registers 21-23 at that
  moment.
- **The rule.** In every battle `FC` is the background's far colour at `0x8007BB48`, times 16 for
  the 28.4 control registers.
- **Values.** `(0x40, 0x40, 0x40)` on ordinary stages (two battles in town01, stage ids `0x15` /
  `0x0C`) and `(0xFE, 0xFE, 0xFE)` in an overworld battle (stage id `0x55`, one of the 13 ids in
  the outdoor table `DAT_80078C1C` at SCUS file `0x6941C`). Both come from the neutral `0x808080`
  in `FUN_80050120`: `>> 1` indoors, `(c - 0x010101) * 2` outdoors.
- **Fade at the start.** The fade-in of a battle raises the colour from nearly black by
  `+0x020202` per frame for ~28 frames. A sample from the Queen Bee battle with `(6, 6, 6)` is
  frame 1 of this fade.
- **Other constants.** `DQA = -64` / `DQB = 320 << 16` every time. The field never runs this
  routine: the field overlay has other code at the same address, which runs with the field's white
  far colour `(4096)^3`.

Port: `legaia_engine_battle_vm::battle_ground_grid` has the rules (`grid_ir0`, `grid_far_colour`,
`OutdoorCueTable`, the constants of the fade), and
`crates/engine-battle-vm/tests/battle_grid_cue_scus_real.rs` checks the SCUS table.
`engine-render` sets a `DrawCue` for each draw, as retail sets the `DPCS` inputs for each object.
The play page in the browser takes the same far colour from `play_battle_ground_cue_json`.

### Endless camera orbit - the `0x19` attack-approach park

*Status:* resolved; a disc fix of one word is available as
`legaia-patcher --approach-softlock-fix`. Evidence: `capture` (the scenario
`battle_gaza2_park_0x19`, caught in ordinary play with the polling script
`autorun_gaza2_park_hunter.lua`; a replay in the interpreter with `autorun_gaza2_range_wedge.lua`;
tables read from the RAM of the frozen save) + `disassembly`
(`overlay_battle_action_801e295c.txt`, `0x801E31F4..0x801E32DC`).

Players report a camera that circles forever in the Gaza rematch, and the Japanese version shows
it too. The battle code is then stuck in state `0x19`, while the idle camera (`FUN_801D0748`)
keeps circling.

- **How it gets stuck.** State `0x14` prepares the approach of an attack. If the target is out of
  range, it looks up the walk animation (action tag `0x20`) through `FUN_80050E2C`. Bosses usually
  have none; Gaza's 12 tags are `[00 01 02 03 04 05 0B 0E 13 0C 23 23]`. In that case it starts
  the "Move" clip (tag `1`) and goes to `0x19`, which tests the range again each frame. **State
  `0x19` has no movement code and no time limit.** While the target is out of range it only
  increments `ctx[+0x6D4]`, which nothing but the roll of the arms resolver reads.
- **Why it usually works.** The Move clip itself still moves the boss closer during `0x19`, by ~19
  units/vsync. In the captured freezes the clip stops after ~12 vsyncs (both clip bytes back to
  `0/0`), and the boss stays out of reach.
- **Trigger.** A summon followed immediately by the boss's melee attack (scenario
  `battle_gaza2_park_0x19_summon_melee`). The field with the old value is bit 2 of actor `+0x1DC`
  ([details ↓](casts.md#the-summon-then-melee-park-trigger---the-stale-field-is-0x1dc-bit-2)). The
  disc fix works regardless of it.
- **Old target codes.** The party members who are idle still have `+0x1DD == 8`, the code for "all
  targets", from an earlier action. Only the boss's action is blocking the round.
- **The similar freeze in `0x51`**, where the battle waits for HP to settle, has been decoded but
  was seen **only when a script changed memory**. Three retail captures (twelve revivals by the
  Lost Grail, no HP written by a script) rule out both possible causes
  ([re-do-not-re-walk.md](../../re-do-not-re-walk.md#battle--arts--level-up)). The freeze in
  `0x19` explains the players' reports without any difference in HP. No sequence in retail is
  known to cause the `0x51` freeze, and nothing that was observed requires one.

The details, the fix and a note for the port are in
[battle-action-exit-gates.md](../../../subsystems/battle-action-exit-gates.md#the-0x19-attack-approach-park---a-second-distinct-softlock-class).

### The Done band framing and the two orbit writers

*Status:* resolved. Evidence: `capture` + `disassembly`.

When an action is over, `FUN_801E295C` stays in `0x50` / `0x51` while `ctx[+0x6D8]` counts down
(`0x3C` display frames by default). Its framing there is **chosen by the category of the action**
and is not the far framing. At the Begin/Run prompt the camera turns by `−2` yaw units per display
frame (`−4` per camera step of two frames).

- **The choice.** Both states read `actor[+0x1DE]` before they set the framing
  (`0x801E5E90..0x801E5EF4` in `0x50`, `0x801E5FC0..0x801E6018` in `0x51`), again in every pass:

| Condition | Framing |
|---|---|
| category `5` (Run) | none; the camera circles |
| category `3` (Attack) | `li a1,0x8` |
| a party slot whose target's live HP `+0x14C` is zero | `li a1,0x8` |
| anything else | `li a1,0x6` |

- **The far framing** returns with the prompt of the next round. Between two actors the last shot
  stays: `0x5A` sets the framing of the category again (`0x801E6428..0x801E6470`), and the states
  that prepare an action set none.
- **A capture at the end of an action.** `zora_glare_petrify_post` (mednafen, `ctx[7] == 0x51`,
  slot 3 acting after a spell, `ctx[+0x6D0] = 0xC00`, `ctx[+0x6DA] = 1966`, Zora at `(649, −47)`
  facing `3297`) has pitch `0`, yaw `2735`, `TR (0, 1275, 4820)` and the focus at the negated
  `(624, 0, −40)`. That is one step before the end of the walk to case 6's pose `(0, 0x500, 4915)`
  on the caster, with the yaw moving toward `(1966 − 3297) & 0xFFF = 2765`.
- **The first actor of a round.** `evil_medallion_rage_battle` (`ctx[7] == 0x0A`, flow byte
  `0xFF`) has pitch `32`, `TR (0, 1280, 7920)` and the focus at the origin. This is case 9 over
  seats at `±825`, the framing of the prompt.
- **A later actor.** `kor_ghost_knight_pre_v_windhash` (`ctx[7] == 0x0A`, `ctx[+0x13] = 1`, whose
  order key is used up) has pitch `128`, `TR (0, 1024, 3276)` and the focus on Noa. This is case 6
  of her Spirit after its walk has ended.
- **What turns the camera.** `scripts/pcsx-redux/autorun_battle_cam_orbit.lua` ran on
  `battle_gaza2_prompt` (240 vsyncs, `ctx[+6] == 0x1E`, `ctx[7] == 0x00`) with breakpoints on both
  `sh v0,0x2(a0)` stores. The one in the action code at `0x801E2A6C` was never reached. The one in
  the battle tick at `0x801D07CC` was reached once per tick, and the yaw fell by
  `2 × DAT_1F800393` each time (`−6` per 3 vsyncs at the interpreter's `step = 3`).

Port: `legaia_engine_battle_vm::battle_cam_script::done_band_phase` with `DoneBandInputs`
(category, whether the actor is in the party, whether the target is dead), filled by both players.
`DONE_STATES` is separate from `ACTION_END_STATES`, and the speed of the circling is
`ORBIT_STEP = 4` per camera step.

### Tutorial prompt machine exclusivity

*Status:* resolved; the routine exists only in 0967, and its texts are shared with 0968. Evidence:
`disassembly`

The texts of the sparring tutorial come from stage overlay 967. The battle code alone never shows
them.

- The routine `FUN_801F6B70` is at file `+0x198` of entry 967 (`0x801F69D8 + 0x198` gives the
  address). It is called for `ctx[+0x06]` through a jump table of 91 entries, nine of them in use,
  and each of those branches on `ctx[+0x28A]`.
- To show that no other file has it, five byte patterns of 48 to 2316 bytes were searched in every
  PROT entry, SCUS and DMY.DAT (967 is stored raw). Each was found once. One of them is a range of
  116 bytes without `lui` / `j` / `jal`, which would also match a copy linked to another address.
- Entry 0968 has the first 852 bytes of the texts, byte-identical and at the same offset `0xCAC`,
  inside a run of `0x5D8` bytes that both entries share. It has its own jump table with 7 entries
  and no copy of the routine.
- Port: `engine-battle::battle_tutorial`. This is described in full in [`battle.md`](../../../subsystems/battle.md#the-sparring-tutorial-prompt-machine-overlay-967).

### The display object's sound-bank category

*Status:* resolved. Evidence: `disassembly`

`actor[+0x22C]` points at the display object created for the actor, and the object's `+0x80` is
its sound-bank category.

- The pointer comes from `FUN_80024C88` → `FUN_80020DE0` and is stored at `0x800515E8` /
  `0x8005196C` in `FUN_800513F0`.
- `+0x80` is cleared when the object is created (`0x80020F50`). When the battle is set up it
  becomes `7` for the party (`0x80051548`) and `7` / `8` for the four enemies (loops at
  `0x80052238..` and `0x800522D0..`). Each loop also calls `jal 0x8003E104` with the same number
  in `a1`, the slot into which the bank is loaded.
- The code that plays a cue copies it into the category column of the descriptor
  (`0x8004FFD8..0x8004FFE4`, `0x80050070..0x8005007C`). The element of a monster is another field,
  record `+0x1D`.

### The case `0xA` yaw clock

Grade: disassembly and capture. Case `0xA` turns the camera with the animation of the caster. The
word that `0x801DC8B8` reads is the cursor `+0x68` of the animation node, signed, in sixteenths of
a keyframe. Every captured state of a cast that runs this case is at an endpoint of
`ring[1] * 2 + 0x700 - facing`, where slot `1` of the stored cursors is the value the pass had
before its animation tick. The case and `FUN_801D71B8` both use the sixteenths. If the cursor is
rounded down to a whole keyframe, the camera is `17` units off in Rugi's Poisonous Breath and `24`
in Devil Pump's Multi Cutter.

Because the endpoint moves, walking the camera back to the displayed frame must take that movement
into account. `clip_clock_end_shift` in the capture channel moves the endpoint by `24` a pass. The
yaw `3350` of Poisonous Breath, with endpoint `3368`, is then walked back to `3320`, the value
that a scan of the picture finds independently.

This is described in full in
[`battle-stage-camera.md`](../../../subsystems/battle-stage-camera/camera-action-shots.md#the-cast-drivers-clip-clock).

<a id="what-a-hidden-seat-draws"></a>

### Drawing of a hidden seat

Grade `disassembly`. When a fighter is hidden, its after-images are hidden too, because the draw
tick `FUN_800480D8` draws them only after its test that the colour word is not zero
(`0x800481CC`). If a port hides the body but keeps drawing the after-images, V-Windhash shows a
pink double of the caster in the far shot and an olive colour over the whole frame when the camera
passes it.

This is described in full in
[`cast-sequence-oracle.md`](../../../tooling/cast-sequence-oracle/clock-and-waits.md#the-capture-bands-reads)
and
[`battle-actor-rendering.md`](../../../subsystems/battle-actor-rendering.md#the-after-image-ghost-walk-fun_80049348).

<a id="a-walked-back-pose-about-twenty-units-of-yaw-off"></a>

### Yaw offset of a walked-back pose

Grade `capture` unless a paragraph says otherwise.

The frame on screen in a capture is two passes older than the camera in its RAM. To compare a
still, the tooling walks the camera back by those two passes. The yaw moves by `ceil(gap / 12)` a
vsync toward an endpoint, and the endpoint moves as well, so each pass has its own. Walking back
with the RAM's endpoint for both passes is therefore wrong by some units. With the endpoint of
each pass the result is the camera of the displayed frame.

#### Yaw

`battle_map01_gomboo_steal_mid_cast` (action state `0x6F`) is at yaw `3757`, moving by `21` toward
`3940`. Its frame matches best at yaw `3610`, but walking back with a fixed endpoint gives `3631`.
A PCSX-Redux film started from the state (`autorun_cast_sequence.lua`, `LEGAIA_PHYSICAL=1`,
recompiler) shows why. The next pass sets case 6 again before it moves, with an endpoint four
units further (`3944`, step `ceil(187 / 12) = 16`, the yaw `3805`). In every pass the endpoint is
the yaw counter `ctx[+0x6DA]` plus `1864`, and the counter rises by `4` a pass at step `3`. The
pass before the RAM's therefore moved toward `3936` from `3694`, and the pass before that was at
`3610` (step `ceil(326 / 12) = 28`). The capture channel now gives this value (`image` `1.000`).

The endpoint of a case-6 framing that is set again in every pass also moves with the drift of the
counter, by one pass's drift for each pass walked back. With this correction the ghost of
`battle_taiku_topaz_hyper_heal_mid_cast` matches retail's, except for a difference of one unit at
Vahn's edge
([retail-compare](../../../tooling/retail-compare/displayed-frame-shots.md#a-case-6-framings-yaw-walks-with-the-counter),
`1.000`). Grade `disassembly`.

#### Focus

The focus follows the same rule, and its endpoint moves with the fighters. In a film of
`battle_ropeway_party_gala_flying_knee_mid` from the strike to the fade-out, `42` of `48` steps
between passes in `0x1E`, `0x1F` and the return `0x20` satisfy
`focus = previous + step * ceil((endpoint - previous) / 12)`. The other steps end within a unit of
the endpoint, or are one pass split over two rows. Walked back two passes with the endpoint of
each pass, the focus is within `8` units of the frame's. With the RAM's endpoint alone it is up to
`36` units off during the return.

During the return, case 8 is set in each pass on the target that was knocked back. The endpoint of
the focus is the target's position as that pass read it, so it moves as far as the target slides.
`walker_end_shift` also handles the return state, with the whole step of the target for case 8 and
half of it for case 7, as in the strike
([retail-compare](../../../tooling/retail-compare.md#battle-states)). Of the four captures in
`0x20` this changes two: `battle_melee_hit_spark` reaches `image` `.954` and
`rim_elm_gimard_seru_capture_before` `.984`.

#### Near-camera ghosts

A body close to the camera is drawn see-through (a *ghost*). Which body that is depends on the
position of the camera in the displayed frame
([battle-actor-rendering](../../../subsystems/battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68)).

In `battle_map02_lip_kid_strike` and `battle_map02_death_wings_strike` the near body is about
`500` world units from the camera, so the camera's position decides the ghost and its yaw does
not. Both captures are from the pass in which the attacker arrives. There case 6 is set before the
pass moves the animation and turns the attacker. Each earlier pass used the attacker's position
one slot further back in the list of stored positions (`arrival_end_shift`). For Lip Kid the focus
is `(255, 687)` with the RAM's endpoint and `(243, 657)` with the stored positions. With the
stored positions the ghost agrees with retail: `image` `.999` for Lip Kid and `.994` for Death
Wings, `camera` `1.000` for both
([retail-compare](../../../tooling/retail-compare/battle-walks.md#the-walk-phase)). Grade
`disassembly` for the order, `capture` for the stills.

`battle_ropeway_party_gala_flying_knee_late` scores `.985` when it is walked back with the heading
of the arm before, which a retail film shows (yaw `2152`). No RAM image of the capture contains
that heading, because the target is turned when it is hit and the stored positions keep no older
one. The `_mid` state of the same run does. With it, the target's older slot is at the film's
`(28, -21)` and the walk back gives `2149`
([retail-compare](../../../tooling/retail-compare.md#battle-states)). If the attacker's slot is
chosen by the pairing that rebuilds the heading, the result is the film's `2152`.

#### Strikes whose difference is elsewhere

| Capture | Cause | Reads |
|---|---|---|
| `battle_rikuroa_party_vahn_chain_open` | The bystander stepping out of the way is still moving in the two passes between RAM and picture, and it is the one drawn as a ghost ([retail-compare](../../../tooling/retail-compare/divergence-field.md#bystanders-the-make-way-step-is-still-moving)). | - |
| `battle_geremi_ogre_strike` (`190` against `168`) | The nearest body is an attacker with a locked heading, at stored position `3`. The displayed pass is the last of its walk, and its camera followed the bearing of the walk ([retail-compare](../../../tooling/retail-compare.md#battle-states)). | walk back on `189` |
| `battle_jou_cort_181_strike` | Cort's body, which is drawn at the stored position of the displayed frame once it is placed there ([retail-compare](../../../tooling/retail-compare.md#battle-states)). The best match is about `10` units past the walk back. | `.957`; a yaw sweep `.963` at `826` |
| `battle_nilboa_aluru_v2_strike` | The bar and the actor's plate are one pass before the end of their slide onto the screen ([retail-compare](../../../tooling/retail-compare/battle-standing.md#hud-glides-the-capture-had-landed)). | `0.988` |
| Both Bloody Horns stills | The attacker walks in, and the capture is one pass past arm 0, so the walk back crosses arm 0. It is tried once for each style that arm 0 may have chosen, and the replay shows which one it was ([retail-compare](../../../tooling/retail-compare/displayed-frame.md)). | `1.000` |
| `battle_noaru_gilium_lv2_strike` | The best match is already at the walk back (`652`, with the idle clip at cursor `0`, confirmed by trying `0..40`). | - |
| `battle_korb2_medusa_strike` | The best match is already at the walk back. | - |

The frame step does not cause the lower scores of these strikes. Lowering it
(`LEGAIA_BATTLE_PARTY_STEP=0`) changes nothing for Aluru, Cort 181, Poisonous Worm, Gilium Lv2,
`battle_melee_hit_spark` and Moldy Worm. The difference of Moldy Worm is the endpoint of the walk
back ([retail-compare](../../../tooling/retail-compare.md#battle-states)).

#### `battle_map02_poisonous_worm_strike`

The camera is right here too: the still matches best at its walk back (`3328`; moving the focus by
`+-20` is no better). The difference is a see-through body where retail has none, monster seat `4`
(`+0x08 = 0x83000000`). With the camera at `3328` it is in the middle of the frame (root `SX`
about `182`, `SZ` about `1939`, far from every GTE limit). In the older of retail's two ordering
tables (OT `0x800F4B08`, CLUT row `485`) it is at the right edge, `x = 262..339`.

That table belongs to the frame between the displayed one and the RAM's. The packets of its ground
grid (`POLY_GT4`, CLUT `0x77C0`) fit a camera with a yaw between `2880` and `3050` (the fit has
more than one minimum). Those of the newer table (`0x800F099C`) fit the RAM's own `2551` to under
a pixel. The VRAM buffer at `y = 4` shows that framing, while the displayed one at `y = 244` shows
`3328`, the walk back. The packets of the displayed frame are no longer in RAM, so the position of
the ghost must be read from the picture. The picture confirms the walk back. Moving the focus by
`+-120` around `(-298, 331)` at yaw `3328` gives the best match there (`.867`, the next best
`.863`), and the yaw follows the rule (`2551` walked back two passes of `ceil(gap / 12)` a vsync
at step `3` gives `2882`, then `3323`; the grid of the older table fits `2883`).

#### The overworld sky

The three strikes on `map02` share a sky that was too bright. Without the depth cue of the
background, the top rows of every battle state on `map01` / `map02` / `map03` are about `+7` per
channel over retail's (an offset and not a factor: `e = 0.99 r + 7.3` on red). Every other stage
is within `2`, including bright ones (`town01`, `noaru`, `stone`). The offset alone is within the
tolerance of a block, but under the ghosts near the camera it is not.

The background is drawn with `IR0 = weight | 1`, and `DPCS` rounds down, so its `0x80` words reach
the GPU as `0x7F`, one 5-bit step darker than the texel ([cue
depth](../../../subsystems/battle-stage-camera/background.md#the-grids-near-colour-and-cue-depth)).
With this cue applied the offset is gone. Grade `disassembly` + `capture`.

#### Floor brightness

The same cue darkens a block by one unit in captures that are not on the overworld (most in
`battle_jou_vera_v3_heal_mid_cast`), in blocks that are already `10` to `20` darker than retail's.
That darkness has more than one source. In `jou_vera_v3_heal` it is the floor grid. The `POLY_GT4`
packets of retail's newer table predict the buffer at `y = 4` to under half a 5-bit step. The
displayed buffer at `y = 244` is `1.6` steps brighter, so the frame on screen was drawn with a
higher ambient base than the RAM's minimum `0x20`. `displayed_ambient_base` keeps a base that is
at its minimum as it was read, and the weight of the background (`576`, three passes at step `3`)
only limits the starting value from above. In the `bylon` / `kor` / `taiku` captures the blocks
are at the edges of the mist on the horizon in slot 1.

`battle_jou_vera_v3_heal_mid_cast` scores `.997` when it is drawn with the base that a Spirit or
Item displays (`56`; the word in RAM is `96`), which [placing the capture in its
state](../../../tooling/retail-compare/battle-drive-capture.md#placing-a-capture-inside-a-state)
gets by running the dimming during the replay. Every band of 16 rows is then within `1` luma of
retail's, and the floor within `.5`.

This is described in full in
[`retail-compare.md`](../../../tooling/retail-compare.md#battle-states).
