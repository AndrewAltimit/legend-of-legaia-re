# Settled threads: Battle - Camera, stage, effects and sound

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [battle area's pages](../battle.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

The battle camera's framings and orbits, the stage and intro, hit tints and ghosts, cues, voices and music.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [A Spirit's framing style is a coin no word keeps](#a-spirits-framing-style-is-a-coin-no-word-keeps)
- [The battle hit tint - what a landing hit writes and how it reaches the pixel](#the-battle-hit-tint---what-a-landing-hit-writes-and-how-it-reaches-the-pixel)
- [What a normal party attack sounds like](#what-a-normal-party-attack-sounds-like)
- [Battle-intro tile shatter - the side-face shade page](#battle-intro-tile-shatter---the-side-face-shade-page)
- [Battle-intro transition length - `DAT_801D2458`](#battle-intro-transition-length---dat_801d2458)
- [Battle ground grid depth cue - the far colour](#battle-ground-grid-depth-cue---the-far-colour)
- [Endless camera orbit - the `0x19` attack-approach park](#endless-camera-orbit---the-0x19-attack-approach-park)
- [The Done band framing and the two orbit writers](#the-done-band-framing-and-the-two-orbit-writers)
- [Tutorial prompt machine exclusivity](#tutorial-prompt-machine-exclusivity)
- [The display object's sound-bank category](#the-display-objects-sound-bank-category)
- [The case `0xA` yaw clock](#the-case-0xa-yaw-clock)
- [What a hidden seat draws](#what-a-hidden-seat-draws)
- [A walked-back pose about twenty units of yaw off](#a-walked-back-pose-about-twenty-units-of-yaw-off)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| What holds the screen black between a battle's intro and its first picture? | resolved (two stretches of reads, about `160` vsyncs) | `disassembly` + `capture` | Mode `0x14`'s init reads the first species (`37` vsyncs to the sweep's first pass), and the stage loader `FUN_800513F0` keeps its own pass for `95` to `125`: the party's assembly, each further species, two sectors of the sound index and the region's stage stream. Nothing draws `rand()` or drains a cue through them. The retail-faithful mode holds both within `5` vsyncs of six filmed entries ([the battle load](../../../subsystems/battle-stage-camera/intro.md#the-battle-load)). |
| Which framing style did the earlier actor's Spirit leave? | resolved (the Spirit arm's coin; no word keeps it past the next seed) | `capture` + `disassembly` | A write watch on `ctx[+0xD]` through two Spirits and two strikes reads two writers in a running fight: the seed's roll (`0x801E2D30`) and the Spirit arm's `(rand() % 2) * 2` (`0x801E3024`), on the same pass. The byte then stands through the Spirit's Done band and the next seed's roll overwrites it. [Write-up](#a-spirits-framing-style-is-a-coin-no-word-keeps). |
| Why does a party seat the camera does not draw push a monster in the Done band? | resolved (an undrawn body keeps its last pair) | `disassembly` + `capture` | Only the pose decode `FUN_8004998C` stores `+0x3C` / `+0x40`, inside the draw `FUN_80048A08` (`0x80048A84`), which the draw tick reaches for a lit colour word (`0x800481CC`) and the dispatcher at view depth `0xA1` or more (`0x8001AEE8`). Noa, behind the lens after Doomsday's line-up, holds that spot (a `--watch` shows no store after arm 12), so the separation pass pushes Cort until his drawn pair clears it. Port `World::refresh_drawn_battle_body_pairs` ([body pair](../../../subsystems/battle-action.md#where-an-action-leaves-its-combatants)). |
| Where do the near-camera ghosts of two overworld strikes stand? | resolved (on the walk back's focus, the walker's ring slots the earlier passes chased) | `disassembly` + `capture` | Lip Kid's and Death Wings' strikes sit on the arrival pass, whose case 6 arms on the walker's live pair before the pass moves it; walked back on those slots the ghosts stand where retail's do (`.999`, `.994`). [Write-up](#a-walked-back-pose-about-twenty-units-of-yaw-off) |
| Which battle limbs draw dark, and how? | resolved (a party seat's Rot limbs, per mesh object) | `disassembly` | `FUN_80048A08` reloads the colour word `+0x74` and blend `+0x78` for each object (`0x80048BEC..0x80048C00`) and, for a party seat (`+0x5A < 3`), overrides both when the seated actor's `+0x16E` carries a Rot bit and the object falls in that bit's range from the five-byte row at `0x80077998 + (0x8007BD10[seat] - 1) * 5`: bit `0x08` objects `row[0]..=row[1]`, `0x10` `row[2]..=row[3]`, `0x20` from `row[4]` up ([`renderer.md`](../../../subsystems/renderer.md#rotted-limbs-draw-dark)). |
| Does the arts-shout selector remember a last pick per character? | resolved (no - one byte party-wide) | `disassembly` | `FUN_8004C140` re-rolls while the draw equals `gp+0xA4A` = `0x8007BD62` (`beq` back to the `rand` call at `0x8004C3F8`), stores the pick there, then forces channel `0xC` when formation id `gp+0x9F4` is `0x4F` (`0x8004C400..0x8004C414`). A one-entry pool whose channel is the last pick would spin. |
| Does the port draw retail's Rot / Curse marks over refused arms? | resolved (yes, on both hosts) | `disassembly` | The ring stamps Rot on the Attack chip under `+0x16E & 0x38 == 0x38` (`FUN_801DBD04(0xA0, 0x42)`) and lays the Curse plate on the Magic chip under `+0x16E & 0x1000` (`FUN_801DBEC4(0xF8, 0x42)`), `0x801D1314..0x801D1360`; the arts entry stamps each rotted direction with `FUN_801DBDDC(x, y, cost)` (`0x801D1DA8..0x801D1E54`). The texels are the `etim` page's blue "Rot" and "Curse". Both hosts draw them from `engine-battle-vm::battle_party_panel`. No library state carries a Rot or Curse party member, so no retail frame pins the draw. See [`arts-command-gauge.md`](../../../subsystems/arts-command-gauge.md#status-limb-gating). |
| Does retail bound the sprite-stack append its fog sheets use? | resolved (no bounds check) | `disassembly` | `FUN_8001FA68` is an eight-instruction append whose store sits in the `jr ra` delay slot; its caller loads a capacity into `a2` (`lh a2,2(a0)` at `0x8003F7FC`) that the callee never reads. Port `cutscene::sprite_stack_push`; `u16_list_append::list_append_u16` is the same address. |
| Battle-intro tile shatter - the side-face shade page | resolved (a resident field asset, not a transition upload) | `capture` | [details ↓](#battle-intro-tile-shatter---the-side-face-shade-page) |
| How long does a field-to-battle transition run (`DAT_801D2458`)? | resolved (132 frames; 252 for the swirl) | `disassembly` | [details ↓](#battle-intro-transition-length---dat_801d2458) |
| Battle ground grid depth cue - the far colour | resolved (captured at the draw; port fogs the grid) | `capture` | [details ↓](#battle-ground-grid-depth-cue---the-far-colour) |
| Does the battle ground grid roll per-cell randomness? | resolved (no - a four-entry table walk) | `disassembly` | No. `func_0x801d02c0` builds sixteen literal UV words into scratchpad `0x1f800034` (`0x801d0304..0x801d03a0`) and the emit loop reads group `n` for quad `n`, advancing `0x10` each time. They decode to four fixed 32x32 sub-tiles of the `(192..=255)^2` window walked in `sub_row * 2 + sub_col` order, copied into the packet verbatim - no roll, no corner mirror. The grid origin also carries an extra `-0x200` bias on `z`, and pass 1's cull is a view-`z` bracket with **no** screen-space term (that is a separate pass-2 test). See [battle.md](../../../subsystems/battle.md#the-grids-own-constants-read-off-the-emitter). |
| Endless camera orbit (Gaza 2 softlock) - the `0x19` attack-approach park | resolved (caught live; root-caused; disc fix shipped) | `capture` + `disassembly` | [details ↓](#endless-camera-orbit---the-0x19-attack-approach-park) |
| Which framing the Done band (`0x50` / `0x51`) takes, and the idle-orbit rate at the Begin/Run prompt | resolved | `capture` + `disassembly` | [details ↓](#the-done-band-framing-and-the-two-orbit-writers) |
| Battle stage backdrop: which `scene_tmd_stream` a scene fights in | resolved | `capture` | A scene bundle carries one stage stream per sub-area, and the battle's is not uniformly the block's first - `map01` uses bundle slot 5 (entry 88), Rim Elm `town01` slot 6 (entry **7**). Engine `ProtIndex::battle_stage_entry_for_scene`. [details ↓](../../../subsystems/battle.md#which-stage-stream-a-scene-fights-in) |
| Battle stage backdrop: is the authored half completed, and how | resolved (two actors; per-stage transform; object 1 dropped) | `capture` + `disassembly` | `FUN_800513F0` allocates **two** actors from one shell TMD (`0x80051A7C..0x80051AC0`, `ctx+0x106C` / `+0x1070`), both drawn. Copy B takes a half turn (`0x80051BC0`) unless the stage is on the `DAT_80078B50` table (`0x80051BCC..0x80051C18`), which mirrors it in X instead (`0x80051CC4..0x80051CE4`). Live in 15 battle saves: both pointers distinct, the split matching the table every time. Not "drawn once, so nothing completes it" ([re-do-not-re-walk.md](../../re-do-not-re-walk/containers.md#the-backdrop-shell-is-drawn-once-so-no-completion-exists)). [details ↓](../../../subsystems/battle.md#backdrop-shell---two-copies-of-one-mesh). |
| Battle-stage overlay band (`+0x47`) | resolved | `disassembly` | `FUN_800520F0` pages a per-stage slot-B overlay via `FUN_8003EC70(_DAT_8007B64A + 0x47)` (`0x8005267C..0x800526A0`), skipped when the id is `0` (which every catalogued battle but the Tetsu tutorial reads). Engine `engine-scene::overlay_loader::battle_stage_overlay_entry`. [details ↓](../../../subsystems/battle.md#stage-overlay-dispatch-the-0x47-loader-band) |
| Battle-intro tutorial boxes (Tetsu sparring fight) | resolved (machine pinned, ported and wired) | `disassembly` (machine exclusivity byte-anchored; prompt pool shared with 0968) | [details ↓](#tutorial-prompt-machine-exclusivity) |
| What arms the battle-stage id `1` (sparring tutorial) | resolved | `disassembly` + disc bytes | Not the formation, scene or monster: a one-shot system-flag arm. `FUN_801DA51C`'s battle-entry tail defaults the stage-id byte to `0` in a delay slot, tests flag `0x19`, and on a set flag writes `1` and clears the flag (`0x801DA67C..0x801DA6B0`). The disc's only setter is town01's Tetsu record (`50 19`, two ops before its `3E FF` battle-entry op). Port `battle_tutorial::TUTORIAL_ARM_FLAG`. [details ↓](../../../subsystems/battle.md#who-writes-stage-id-1---the-one-shot-arm-flag-0x19) |
| Mid-battle second `_DAT_8007B64A` stage-id writer (the `0x801fd514` phantom) | resolved (coordinate re-keyed) | `disassembly` | `FUN_801E6968`'s tail arm (the Lost Grail Final Heal sweep's epilogue; `sb` at `0x801E6D2C`, battle-SM cleanup state `0x50`): formation head still `0xB5` (Cort) + first monster seat dead → stage id `3` (entry 969, the form-transition module), slot-B page-in issued same-frame. Port `engine-battle::battle_stage_module::boss_transition_stage_id` via `World::battle_stage_id`. `0x801fd514` is a phantom print off a base-tag-less dump; see [re-do-not-re-walk.md](../../re-do-not-re-walk/field.md#a-second-stage-id-writer-at-0x801fd514-in-the-0897-band). [details ↓](../../../subsystems/battle.md#stage-overlay-dispatch-the-0x47-loader-band) |
| The arena backdrop's object-1 dust decal | resolved (trimmed by the SCUS battle loader unless `_DAT_8007B64B` is set) | `disassembly` + `capture` | `FUN_800513F0` spawns two backdrop actors and, when `_DAT_8007B64B` is zero (`0x80051ABC`), decrements both part counts and shifts each list down from index 1 (`0x80051AD4..0x80051BAC`). One writer on the disc, `FUN_801D9E1C` at `0x801DA0AC`. The arena leaves it clear: `autorun_w4d_dome_decal_flag.lua` reads `0x00` at the test `0x80051ACC` on the contest's one loader entry and logs no write to the byte ([`minigame-muscle-dome.md`](../../../subsystems/minigame-muscle-dome.md#object-1-is-trimmed-by-the-loader-_dat_8007b64b)). |
| What is the byte at `actor[+0x22C] + 0x80` the SFX-cue router folds into the category? | resolved (the actor's display object's sound-bank category, values `{0, 7, 8}` - not an element byte) | `disassembly` | [details ↓](#the-display-objects-sound-bank-category) |
| Do the renderer's light-capable prim kinds 8..11 ever execute? | resolved-negative (no live light path) | `capture` | Zero hits on `0x8004409C` / `0x8004423C` / `0x80044434` / `0x800445B0` over 1111 `map03` overworld frames, 347 + 470 field frames (`map02`, `ropeway`) and ~1160 battle frames. The control had to change with the scene: a kingdom overworld never enters the SCUS prim-dispatch family at all (13 handlers armed, zero hits) - it renders through PROT 0901's eight replacements, all of which fired in the same run. Probe `autorun_w4d_light_kind_hits.lua`; [`renderer.md`](../../../subsystems/renderer.md). |
| Does the battle tutorial's wait state draw anything? | resolved-negative (kind `0xD` draws nothing) | `disassembly` | The tutorial's wait record is widget kind `0xD` at `0x801F75F0`, and `FUN_80031D00` dispatches on the kind alone - kind `0xD` has no draw arm. The pause between tutorial beats is a timer with no picture. |

### A Spirit's framing style is a coin no word keeps

Grade: `capture` + `disassembly`. A write watch on `ctx[+0xD]` (`autorun_battle_end_film.lua` with `LEGAIA_WATCH_CTX=0xD`, from `battle_jou_party_gala_chain_mid`, two Spirits and an Attack a round) names every store over `2600` vsyncs. In a running fight there are two: the action seed's roll (`sb v0,0xd(a0)` at `0x801E2D30`, `rand() % 4`) and, on the same pass, the Spirit arm's `(rand() % 2) * 2` (`0x801E3024`). The results sequencer's three sites (`0x8004E628`, `0x8004EE24` / `0x8004EF40` storing `1`, `0x8004FC8C` storing `0`) are the only others.

One Spirit of the recording drew `0` and framed at pitch `0`, TR y `1280`; the next drew `2` and framed at pitch `128`, TR y `1024`, the style-`2` body of [the style fork](../../../subsystems/battle-action.md#ctx0xd---the-per-action-camera-angle-variant). Each held its byte through `0x48`, `0x50`, `0x51`, `0x5A`, `0x0A` and `0x0C`, and the next actor's seed rolled over it on the `0x0C` pass. So once a later action has seeded, the style of the Spirit before it stands in no word of RAM: what carries it is the camera's live pose, which the later action's walk eases away from.

A capture taken inside that walk shows a frame two passes older than its RAM. The walker tasks the actor pool still holds name that frame's pose, the style's pitch and TR y included ([the walker tasks](../../../tooling/retail-compare/displayed-frame.md#the-walker-tasks-name-the-root)), so the style needs no word of its own.

### The battle hit tint - what a landing hit writes and how it reaches the pixel

*Status:* resolved. Evidence: `capture` (the triple, its ease rate and the pixel law read off two
consecutive save states; every write and gate also in disassembly).

A landing hit stamps a three-word tint triple on the struck actor, selected by the acting record's
`+0x7A` (party melee / arts) or the move-power `+0x0A` (monster specials). The presentation SM eases
it back, and the draw stages the words as GTE far colour + `IR0`, so the texel is modulated, not
replaced.

- **Stamp.** `FUN_801EC3E4` `0x801EE3D4..0x801EE43C`: `+0x04 = 0x801F53D4[sel - 1]`, `+0x21F = sel`,
  `+0x0C = 0x1000`, with `sel = record[+0x7A]`, a `beq zero` past the arm and `sltiu v0,v0,0x6`
  bounding it. No exit precedes the arm, so every connecting swing (a Stone-absorbed one included)
  reaches it.
- **The bound is a route, not a table guard.** Six archive entries carry `6`, and `6` is the tint-less
  Curse arm (`0x801EE690`, a 1-in-4 `+0x16E |= 0x1000` roll). Pin: `battle_afterimage_gate_real.rs`.
- **Other stampers.** `FUN_801E09F8` `0x801E15AC..0x801E15EC` is the monster-special twin off
  `move_power[+0x0A]`, at each arm's impact phase (`ctx[+0x24E + i] == 3`). The clip-`0x18` arms of
  `FUN_8004CE2C` stamp the same three words (`0x8004D1D4..0x8004D1E4`, `0x8004D28C..0x8004D29C`).
- **Ease.** `FUN_80050120` arm 0 (`0x800501A4..0x80050210`): the word eases to `0x20080200` at
  `1 * dt * 8` lane units per frame, then `+0x0C` drains by `dt << 5`, then `+0x21F` clears. The jump
  table at `0x8001532C` routes states `1` / `3` / `4` / `6..=10` to fixed colours with `+0x0C = 0x1000`,
  `2` to the capture fade, `5` to a hold.
- **Capture.** `battle_gimard_tail_fire_b` -> `_a` hold Vahn at `+0x21F = 1`, `+0x0C = 0x1000` with the
  red lane at `0x35F` then `0x31F` - eight frames of the ease. `battle_melee_hit_spark` (Vahn's
  Somersault landing on Gimard) holds Gimard at the neutral word, `+0x0C = 0`, `+0x21F = 0`: a
  selector-0 record tints nothing.
- **Disc census.** Every player-file basic entry and every Somersault-class art is selector `0`; only
  five Vahn art records (selector `1`) and two Gala records (selector `2`) tint their target.
- **Pixel.** `FUN_8004A908` packs the lanes into the render node's `+0x74` and copies `+0x0C` into
  `+0x78`; `FUN_80048A08` stages them as far colour + `IR0` (`gp[0x9D8]` / `gp[0x9DC]`). The struck
  Vahn reads red `160..248` over green / blue `8..80` across his texture - modulation, not a flat fill.

Port: `engine-battle-vm::battle_formulas::tint_sm_step` (the SM), `World::arm_impact_tint` at the three hit
seats, `MonsterAnimation::impact_class` carrying `+0x7A`; both hosts stage `IR0 = blend / 0x1000`
toward the unpacked lanes (`battle_impact_fx::tint_ir0`).

Owning page: [battle.md](../../../subsystems/battle.md#how-the-tint-words-reach-the-pixel).

### What a normal party attack sounds like

*Status:* resolved. Evidence: `disassembly` throughout; the live gate by `capture` (N = 4, probe
`autorun_w4d_melee_grunt_gate.lua`).

An ordinary swing emits **neither** cue. The `XA30` grunt belongs to a strike that commits the
defender's `+0x1F3` reaction; the `0x10C` sting plays only when the effect handle `_DAT_8007BD84` is
non-null.

- **The fork** (`FUN_801EC3E4`, on `_DAT_8007BD84`). Zero takes `FUN_8003D53C(0x1D, chan, dur)` at
  `0x801EEB44` (per-character `(0,0x26)` / `(4,0x2E)` / `(6,0x1A)` off `DAT_8007BD10[seat]`) and the
  re-read at `0x801EEB60` skips the cue. Non-zero branches over the grunt (`0x801EEAC8`) into
  `FUN_8004FE5C(0x10C, seat)` at `0x801EEBE8`, whose voice leg is further gated on
  `FUN_8003DE7C(1) == 0` (`0x8004FE9C`). The grunt's seat is `s6` (`0x801EEA70`), the sting's `s4`.
- **The gate ahead of both.** `0x801EEA88` / `0x801EEAA0` require `s7 != 0` and
  `s7 == actor[s4][+0x1F3]`, `s7` being the staged pose byte committed to `+0x1DA` at `0x801EEC6C`;
  only one of the fourteen definitions reaching the compare loads `+0x1F3`. The `+0x1F3` reaction sits
  behind `sltu s0,s1` at `0x801EC878`, whose threshold is not pinned.
- **Third gate.** `0x801EEAB8 slti v0,v0,0x2` reads `_DAT_8007BC20`, the executable's own `xa_flag`
  debug counter (XA-drive state: `FUN_80016B6C` prints it at `0x80016EB8..0x80016EC0`, `FUN_8004DA00`
  zeroes it on five arms) - not a character level.
- **`_DAT_8007BD84` is an effect-instance handle**, not a mode word, and the same cell the damage
  finisher reads as the enemy-defender halve. An all-forms sweep (the `gp` form `0xA6C(gp)` yields
  zero) over SCUS, all 1233 PROT entries and the overlay images finds exactly three stores:
  `0x8004D658` and `0x80056080`, both `sw zero` (battle start, round reset), and one non-zero at PROT
  0940 file `+0xCA0` = `0x801F7678`, the Cort "Mystic Shield" stager saving the `FUN_80021B04` handle
  it spawned. `FUN_8004CE2C` dereferences it (`0x8004D548`; `+0x56` / `+0x72` written, `+0x10` read)
  and consume-releases it at `0x8004D658` alongside cue `0x10D`. An ordinary swing pages in no capture
  module, so the cell reads null.
- **Banks** (disc demux). `XA27` is an eight-channel stereo sting bank, `XA30` a ten-channel mono
  grunt bank.
- **Live.** All four captured party swings skip the gate: `s7` comes from the `+0x1EF` / `+0x1F0` /
  `+0x1F1` reaction-pose loads, never `+0x1F3`, and neither `FUN_8003D53C` nor `FUN_8004FE5C` is
  called.

Port: `World::fire_melee_impact_cue` + `read_battle_xa_clip_bank`.

### Battle-intro tile shatter - the side-face shade page

*Status:* resolved. Evidence: `capture`.

The shade page is a resident field asset, not a transition upload.

- **The page.** The 4bpp page at VRAM `(448, 0)` under the shatter's four semi-transparent side faces
  is the top-left `64 x 64` texel corner of `legaia_actor_formats::field_char_textures` **entry 0** (PROT 0874
  §2), a `256 x 256` 4bpp TIM declared at `(448, 0)`, uploaded at field init and resident for the
  whole field session.
- **CLUT and blend.** `clut 0x7641` = `(16, 473)`, CLUT index 1 of the same entry's 16-CLUT block (a
  `256 x 1` black-to-bright, STP-set ramp on row 473). `tpage 0x0027` carries ABR mode 1, so the side
  faces **add** the ramped texels over their opaque siblings.
- **Capture.** `scripts/pcsx-redux/autorun_tile_shatter_page.lua` walks `karisto_sol_pre_encounter`
  into a random encounter, exec-breaks on the style-2 tick `FUN_801D0D24`, saves states on shatter
  frames 1 / 8 / 24 and logs every `LoadImage` / `MoveImage` rect. The `(448, 0)` rect and the row-473
  CLUT are byte-identical to the pack entry before the encounter, mid-shatter and across two field
  scenes; **no upload touches them in the transition window**.
- **Emitter runtime inputs (same capture).** The per-tile view matrix at scratch `0x1F8003C8` is
  identity rotation with zero translation from the second shatter frame on; frame one still holds the
  field camera's value, so retail's first frame draws no tiles (`_DAT_8007B6CC`, the "not the first
  frame" flag, is that signal). The FT4 near cutoff `0x1F80037E` reads `0x10`; `ZSF4` is `0x400`, so OT
  depth is the plain four-corner SZ average.

Owning page (full spec + engine wiring):
[`cutscene.md`](../../../subsystems/cutscene.md#what-style-2s-emitter-builds).

### Battle-intro transition length - `DAT_801D2458`

*Status:* resolved. Evidence: `disassembly`.

132 display frames for every style, 252 for the swirl.

- The intro overlay's init stores `0x84` unconditionally (`addiu v0,zero,0x84` at `0x801CED14`,
  `sw v0,0x2458(v1)` at `0x801CED2C`), two instructions before the `sltiu v0,a0,0x5` style switch on
  `DAT_801D2460`.
- One arm overrides it: jump-table slot `4` (the swirl; table `0x801CE840`, body `0x801CEFEC`)
  re-stores `0xFC` at `0x801CEFF4` / `0x801CEFFC`.
- Read off PROT 0979's instruction words at load base `0x801CE818`; the decompiled `FUN_801ce8cc`
  reaches past that dump's window, so the C alone does not settle it.
- It is the denominator of the whole transition (fade leads, ready bits at `- 0x1E` / `- 6`, shatter
  records held until `delay < elapsed * 0x3C` with `delay = rand() % 5000`): the grid needs ~84 frames
  merely to finish starting, and a shorter window leaves part of it at its seeded pose throughout.

Port: `render-kernels::battle_intro_styles::intro_duration_frames`. Owning page:
[`cutscene.md`](../../../subsystems/cutscene.md#how-long-a-transition-runs-dat_801d2458).

### Battle ground grid depth cue - the far colour

*Status:* resolved. Evidence: `capture` (control registers read at the grid draw).

The grid's far colour is the backdrop's staged far colour; there is no separate grid base.

- **The emitter.** `func_0x801d02c0` runs `DPCS` per projected lattice vertex with `IR0 = SZ >> 2`
  loaded bare (`srl` + `mtc2`, so no saturation - past `SZ = 0x4000` the blend extrapolates until the
  DPCS output clamp bounds it) and contains **zero `ctc2`**: the far colour it consumes is whatever
  the control file holds on entry. A save-state read therefore cannot attribute the value to the grid
  pass (snapshots read `(0, 0, 0)` or `(4096, 4096, 4096)` depending on what ran last).
- **The probe.** `scripts/pcsx-redux/autorun_grid_far_colour.lua` sets exec breakpoints on the emitter
  entry and its first `DPCS` site (`0x801d061c`) and dumps control regs 21-23 at the draw.
- **The law.** Every battle hit shows `FC` = the backdrop far-colour staging word at `0x8007BB48`,
  times 16 into the 28.4 control registers.
- **Settled values.** `(0x40, 0x40, 0x40)` on ordinary stages (two town01 battles, stage ids `0x15` /
  `0x0C`) and `(0xFE, 0xFE, 0xFE)` on an overworld battle (stage id `0x55`, on the 13-id
  `DAT_80078C1C` outdoor table at SCUS file `0x6941C`). Both are the neutral base `0x808080` through
  `FUN_80050120`'s two derivation arms: `>> 1` indoor, `(c - 0x010101) * 2` outdoor.
- **Intro ramp.** The battle-intro fade ramps the staged word up from near-black at `+0x020202` per
  frame for ~28 frames before it settles; a Queen Bee sample reading `(6, 6, 6)` is frame 1 of that
  ramp, not a per-stage ambience.
- **Other constants.** `DQA = -64` / `DQB = 320 << 16` at every hit. A field state never enters the
  emitter: the aliased field-overlay code at the same VA idles at the white `(4096)^3` field FC.

Port: `legaia_engine_battle_vm::battle_ground_grid` carries the laws (`grid_ir0`, `grid_far_colour`,
`OutdoorCueTable`, the ramp constants), with the SCUS table pinned by
`crates/engine-battle-vm/tests/battle_grid_cue_scus_real.rs`. `engine-render` stages a per-draw `DrawCue`
(retail sets the DPCS inputs per drawn object) and the play-window grid draws under the `SZ >> 2` ramp
toward the per-stage far colour. The browser play page draws the same grid from the same table:
`play_battle_ground_cue_json` hands the page the engine-resolved far colour and the page renderer
attaches it as a per-draw cue.

### Endless camera orbit - the `0x19` attack-approach park

*Status:* resolved; a one-word disc fix ships as `legaia-patcher --approach-softlock-fix`. Evidence:
`capture` (the fingerprinted scenario `battle_gaza2_park_0x19`, caught from ordinary play under the
poll-only hunter `autorun_gaza2_park_hunter.lua`; interpreter replay
`autorun_gaza2_range_wedge.lua`; RAM-table read of the parked save) + `disassembly`
(`overlay_battle_action_801e295c.txt`, `0x801E31F4..0x801E32DC`).

The community-reported "endless camera orbit" (Gaza rematch; JP exhibit too) is the battle-action SM
parked in state `0x19` while the idle camera azimuth sweep (`FUN_801D0748`) keeps orbiting. The orbit
is a symptom.

- **The park.** State `0x14` (attack approach setup), finding the target out of range, looks up the
  walk animation (action tag `0x20`) in the acting monster's table via `FUN_80050E2C`. A table without
  one - bosses generally; Gaza's 12 tags read `[00 01 02 03 04 05 0B 0E 13 0C 23 23]` - takes the
  fallback: stage the tag-`1` "Move" float loop and drop into `0x19`, the range re-poll, **whose arm
  has no movement code and no timeout** (its not-in-range edge only bumps `ctx[+0x6D4]`, read solely
  by the arms-resolver roll).
- **Why it usually works.** The fallback normally still approaches during `0x19` (~19 units/vsync,
  driven by the staged Move clip's playback, not the SM). In the caught parks the drive dies ~12
  vsyncs in (anim pair back to `0/0`), frozen beyond reach.
- **Trigger.** A summon immediately followed by the boss's melee (scenario
  `battle_gaza2_park_0x19_summon_melee`); the stale field is actor `+0x1DC` bit 2
  ([details ↓](casts.md#the-summon-then-melee-park-trigger---the-stale-field-is-0x1dc-bit-2)). The disc fix is
  indifferent to it.
- **Stale sentinels.** The `+0x1DD == 8` targets on the idle party actors are stale all-target
  sentinels; the round is stuck on the boss's action alone.
- **The sibling `0x51` HP-settle park** is a fully decoded mechanism that remains
  **injection-only**: a three-capture retail campaign (twelve Lost-Grail revives, no harness HP
  writes) measured out both of its candidate generators
  ([re-do-not-re-walk.md](../../re-do-not-re-walk.md#battle--arts--level-up)), and the `0x19` class
  explains the community exhibits without any HP desync. Whether any retail sequence can produce a
  `0x51` park is unproven either way; nothing observed requires it.

Owning page (anatomy, fix, engine-port note):
[battle-action.md](../../../subsystems/battle-action.md#the-0x19-attack-approach-park---a-second-distinct-softlock-class).

### The Done band framing and the two orbit writers

*Status:* resolved. Evidence: `capture` + `disassembly`.

After an action resolves, `FUN_801E295C` sits in `0x50` / `0x51` for the `ctx[+0x6D8]` tail (`0x3C`
display frames by default). The camera there is on a **per-action framing chosen by category**, not
the far framing; the Begin/Run prompt orbits at `−2` yaw units per display frame (`−4` per two-frame
camera step).

- **The selection.** Both Done arms read `actor[+0x1DE]` before the framing call
  (`0x801E5E90..0x801E5EF4` in `0x50`, `0x801E5FC0..0x801E6018` in `0x51`), re-armed every pass:

| Condition | Framing |
|---|---|
| category `5` (Run) | none; runs the yaw orbit |
| category `3` (Attack) | `li a1,0x8` |
| a party slot whose target's live HP `+0x14C` is zero | `li a1,0x8` |
| anything else | `li a1,0x6` |

- **The far framing** returns with the next round's prompt. Between two actors the
  last shot stands: `0x5A` re-arms the category's framing
  (`0x801E6428..0x801E6470`) and the setup states arm nothing.
- **Done-band capture.** `zora_glare_petrify_post` (mednafen, `ctx[7] == 0x51`, slot 3 acting after a
  spell, `ctx[+0x6D0] = 0xC00`, `ctx[+0x6DA] = 1966`, Zora at `(649, −47)` facing `3297`) reads pitch
  `0`, yaw `2735`, `TR (0, 1275, 4820)`, focus the negated `(624, 0, −40)`: case 6's in-fight pose
  `(0, 0x500, 4915)` on the caster's seat with the tween one step short, and yaw
  `(1966 − 3297) & 0xFFF = 2765` being chased.
- **A round's first actor.** `evil_medallion_rage_battle` (`ctx[7] == 0x0A`, flow byte `0xFF`) reads
  pitch `32`, `TR (0, 1280, 7920)`, focus at the origin - case 9 over `±825` seats, the prompt's
  framing, with no earlier actor in the round.
- **A later actor.** `kor_ghost_knight_pre_v_windhash` (`ctx[7] == 0x0A`, `ctx[+0x13] = 1` with a spent
  key) reads pitch `128`, `TR (0, 1024, 3276)`, focus Noa's seat: her Spirit's case 6, landed.
- **Orbit writers.** `scripts/pcsx-redux/autorun_battle_cam_orbit.lua` on `battle_gaza2_prompt` (240
  vsyncs, `ctx[+6] == 0x1E`, `ctx[7] == 0x00`) with Exec breakpoints on both `sh v0,0x2(a0)` stores:
  the SM's at `0x801E2A6C` never fires; the battle tick's at `0x801D07CC` fires once per tick and the
  yaw drops `2 × DAT_1F800393` each time (`−6` per 3 vsyncs under the interpreter's `step = 3`, i.e.
  `−2` per vsync).

Port: `legaia_engine_battle_vm::battle_cam_script::done_band_phase` over `DoneBandInputs` (category / party
seat / dead target), filled by both hosts; `DONE_STATES` is split from `ACTION_END_STATES`; the orbit
rate is `ORBIT_STEP = 4` per camera step.

### Tutorial prompt machine exclusivity

*Status:* resolved - the machine is byte-exclusive to 0967; the prompt pool is shared with 0968. Evidence: `disassembly`

The sparring-tutorial prompts are resident in stage overlay 967, so the battle SM alone never emits
them.

- Machine: `FUN_801F6B70` is entry 967 file `+0x198` (`0x801F69D8 + 0x198` reproduces the VA), a
  91-entry jump-table hook on `ctx[+0x06]` with nine live slots, each switching on `ctx[+0x28A]`.
- Exclusivity: five needles from 48 to 2316 bytes - one a 116-byte window free of `lui` / `j` /
  `jal`, which a relinked copy could not evade - return one physical copy across every PROT entry,
  SCUS and DMY.DAT (967 is stored raw).
- Pool: entry 0968 carries a byte-identical 852-byte prefix of the prompt pool at the same offset
  `0xCAC`, inside a `0x5D8`-byte run the two entries share; 0968 has its own 7-entry dispatcher and
  no copy of the machine.
- Port: `engine-battle::battle_tutorial`.

[details ↓](../../../subsystems/battle.md#the-sparring-tutorial-prompt-machine-overlay-967)

### The display object's sound-bank category

*Status:* resolved. Evidence: `disassembly`

`actor[+0x22C]` points at the actor's spawned display object, whose `+0x80` is the sound-bank
category.

- The pointer comes from `FUN_80024C88` → `FUN_80020DE0` and is installed at `0x800515E8` /
  `0x8005196C` in `FUN_800513F0`.
- `+0x80` is zeroed at spawn (`0x80020F50`) and set at battle setup to `7` (party arm,
  `0x80051548`) or `7` / `8` (the four enemy seats, loops at `0x80052238..` and `0x800522D0..`), each
  loop paired with `jal 0x8003E104` carrying the same literal in `a1` - the bank-load slot.
- The router copies it into the descriptor's category column (`0x8004FFD8..0x8004FFE4`,
  `0x80050070..0x8005007C`).
- The monster element byte is record `+0x1D`, a different field.

### The case `0xA` yaw clock

Grade: disassembly and capture. The word `0x801DC8B8` reads is the anim node's `+0x68` cursor, signed, in sixteenths of a keyframe, and each state in the magic band that runs the case holds an endpoint of `ring[1] * 2 + 0x700 - facing`, slot `1` of the cursor ring being the pass's value ahead of its anim tick. The engine handed the case, and `FUN_801D71B8`'s arms, the cursor rounded down to a whole keyframe, which aimed Rugi's Poisonous Breath `17` units short and Devil Pump's Multi Cutter `24`. A moving endpoint also takes the displayed frame's walk back: the capture channel's `clip_clock_end_shift` gives the walk its `24` a pass, and Poisonous Breath's `3350` under `3368` walks to the `3320` an image scan of the frame finds independently.

Owning page: [`battle-stage-camera.md`](../../../subsystems/battle-stage-camera/camera-action-shots.md#the-cast-drivers-clip-clock).

### What a hidden seat draws

Grade `disassembly`. The draw tick `FUN_800480D8` reaches the after-image walk only past its word-zero test (`0x800481CC`), so a hide takes the ghosts too. A body hidden with its ghosts left walking reads as a pink double of the caster on V-Windhash's far shot and, as the camera passes it, an olive wash over the frame.

Owning pages: [`cast-sequence-oracle.md`](../../../tooling/cast-sequence-oracle.md#the-capture-bands-reads), [`battle-actor-rendering.md`](../../../subsystems/battle-actor-rendering.md#the-after-image-ghost-walk-fun_80049348).

### A walked-back pose about twenty units of yaw off

Grade `capture`. `battle_map01_gomboo_steal_mid_cast` (action state `0x6F`) holds yaw `3757` on increment `21` toward `3940`, and its frame peaks two passes back at `3610`, where a walk back on a fixed endpoint lands at `3631`. A PCSX-Redux film from the state (`autorun_cast_sequence.lua`, `LEGAIA_PHYSICAL=1`, recompiler) shows the next pass re-arm case 6 before it steps, on an endpoint four units on (`3944`, increment `ceil(187 / 12) = 16`, the yaw `3805`), and the endpoint stays the yaw counter `ctx[+0x6DA]` plus `1864` on every pass, the counter climbing `4` a pass at step `3`.
So the pass before the RAM's chased `3936` and stood at `3694`, and the pass before that at `3610` (increment `ceil(326 / 12) = 28`). The capture channel's walk back already lands there (`image` `1.000` in the baseline), so the gap was the older fixed-endpoint walk.

The focus follows the same law with an endpoint the bodies move. A film of `battle_ropeway_party_gala_flying_knee_mid` from the strike loop to the fade-down holds `focus = previous + step * ceil((endpoint - previous) / 12)` on `42` of `48` pass edges through `0x1E`, `0x1F` and the return `0x20` (the rest land within a unit of the endpoint, or split a pass across two rows). Walked back two passes on each pass's own endpoint, the focus lands within `8` units of the frame's; on the RAM's endpoint alone, up to `36` units off during the return.

**Captures the law seats.** On `battle_ropeway_party_gala_flying_knee_late` the ghost's placement is the displayed camera, not the body or a near-lens draw rule ([battle-actor-rendering](../../../subsystems/battle-actor-rendering.md#the-near-camera-ghost-pass-fun_8004dc68)): it reads `.985` on the walk back with the arm before's heading a retail film shows (yaw `2152`).

No RAM image of the capture holds that heading, since a hit's re-face overwrites the target's and the rings keep no older one, but the same run's `_mid` state does: decoded on it, the target's older slot stands on the film's `(28, -21)` and the walk back lands on `2149` (`.877` to `.985`, [retail-compare](../../../tooling/retail-compare.md#battle-states)), the attacker's slot taken by the ring pairing that rebuilds the arm's heading exactly: yaw `2152`, the film's. Grade `capture`. `battle_rikuroa_party_vahn_chain_open` is the body instead: the make-way step is still moving its ghosted monster inside the display lag ([retail-compare](../../../tooling/retail-compare/divergence-field.md#bystanders-the-make-way-step-is-still-moving)).

`battle_geremi_ogre_strike` (`190` against `168`) is a locked walker nearest on ring slot `3`, whose displayed pass is the walk's last and whose table chased the walk's bearing ([retail-compare](../../../tooling/retail-compare.md#battle-states)); its walk back lands on `189`. `battle_jou_cort_181_strike`'s peak about `10` units past its walk back is Cort's body, drawn on the displayed frame's ring pair once seated there ([retail-compare](../../../tooling/retail-compare.md#battle-states), `.957` on that seat); on that seat its yaw sweep reads `.963` at `826`.

The frame step is not what holds these strikes low: lowering it (`LEGAIA_BATTLE_PARTY_STEP=0`) leaves Aluru, Cort 181, Poisonous Worm, Gilium Lv2, `battle_melee_hit_spark` and Moldy Worm unchanged (Moldy Worm's residue is the walk back's endpoint, [retail-compare](../../../tooling/retail-compare.md#battle-states)).

Recordings confirm both halves of the law (`inc = ceil(gap_before / 0xC)`, re-armed every pass, the yaw endpoint drifting with the counter and the focus endpoint with the bodies). A walk back that knows each earlier pass's endpoint lands on the displayed focus; one that holds the RAM's endpoint does not, by up to `36` units on a party's return walk `0x20`.

The same film shows the return's held passes arming case 8 on the knocked-back target: each pass's focus endpoint is the target's body pair as that pass read it, so the endpoint moves the whole of the target's slide.

`walker_end_shift` reads the return state too, taking case 8's whole target step there and case 7's half step as on the strike loop ([retail-compare](../../../tooling/retail-compare.md#battle-states)); of the corpus's four `0x20` captures `battle_melee_hit_spark` reads `image` `.919` to `.954` and `rim_elm_gimard_seru_capture_before` `.994` to `.984`, the other two do not move. Grade `capture`.

A case-6 framing re-armed every pass chases a yaw endpoint that walks with the counter's prologue drift too, a pass's own drift short on each pass back; walked back against it, `battle_taiku_topaz_hyper_heal_mid_cast`'s ghost pose lands on retail's ghost bits, a one-unit edge on Vahn ([retail-compare](../../../tooling/retail-compare/displayed-frame-shots.md#a-case-6-framings-yaw-walks-with-the-counter), `.974` to `1.000`). Grade `disassembly`.

**The near-camera ghosts of two overworld strikes.** On `battle_map02_lip_kid_strike` and `battle_map02_death_wings_strike` the near body sits about `500` world units from the eye, so the eye's position, not its yaw, placed the ghost wrong. The term that was off is the focus endpoint of the two passes the walk back undoes. Both captures sit on the arrival pass, where the poll's case 6 arms ahead of the pass's anim tick and re-face, so each earlier pass framed the walker's live pair one position-ring slot further back (`arrival_end_shift`). A walk back that holds the RAM's endpoint stands short of a camera that was chasing the walk: Lip Kid draws focus `(255, 687)` on it, `(243, 657)` on the walker's slots.
On the walker's slots the near ghost sits on retail's: `image` `.890` to `.999` on Lip Kid and `.888` to `.994` on Death Wings, `camera` `1.000` on both ([retail-compare](../../../tooling/retail-compare/battle-walks.md#the-walk-phase)). No pre-strike film was needed. Grade `disassembly` for the arm order, `capture` for the stills.

**The sky and the dimmed floor.** The overworld stills' other residues, as they were measured on the way:

Three strike children peak on their walk back already: `battle_map02_poisonous_worm_strike` (`3328`; focus `+-20` reads no better), `battle_noaru_gilium_lv2_strike` (`652`, on the idle's cursor `0`, which a sweep of `0..40` confirms) and `battle_korb2_medusa_strike`.
Poisonous Worm's residue is a translucent body where retail has none: monster seat `4`, ghosted (`+0x08 = 0x83000000`), which the `3328` camera seats at the frame's centre (root `SX` about `182`, `SZ` about `1939`, far from every GTE limit) and the older of retail's two ordering tables (OT `0x800F4B08`, CLUT row `485`) holds at the right edge, `x = 262..339`.
That table is not the displayed frame's: its ground-grid packets (`POLY_GT4`, CLUT `0x77C0`) fit a camera between yaw `2880` and `3050` (the lattice fit has more than one minimum), the newer table's (`0x800F099C`) the RAM's own `2551` to under a pixel, and the VRAM buffer at `y = 4` shows that framing while the displayed one at `y = 244` shows the `3328` the walk back gives. So it is the frame between the displayed one and the RAM's, and the displayed frame's packets are no longer in RAM; the ghost's position on screen has to be read off the image.
Read off the image, the walk back holds: a focus sweep of `+-120` round `(-298, 331)` at yaw `3328` peaks on it (`.867`, the next best `.863`), and the yaw is the chase law's (`2551` back two passes of `ceil(gap / 12)` a vsync at step `3`, `2882` then `3323`; the older table's grid fits `2883`).
What the three map02 strikes share instead is the sky. On every `map01` / `map02` / `map03` battle state the engine's top rows read about `+7` per channel over retail's (an offset, not a gain: `e = 0.99 r + 7.3` on red), where every other stage reads within `2`, bright ones included (`town01`, `noaru`, `stone`).
Under the block tolerance that is harmless on its own, and it puts the near-camera ghosts over the sky past it: taking the offset off the upper frame lifts `battle_map02_poisonous_worm_strike` `.867` to `.912`, `lip_kid` to `.876`, `death_wings` to `.887`. The offset was the backdrop's depth cue: the dispatcher cues a backdrop at `IR0 = weight | 1` and the `DPCS` floors, so its `0x80` words reach the GPU as `0x7F`, a 5-bit step under the texel ([cue depth](../../../subsystems/battle-stage-camera/background.md#the-grids-near-colour-and-cue-depth)). Cued that way the sky offset is gone and the three states read `.949`, `.890` and `.888`; Lip Kid's and Death Wings' near ghosts then stood on the walk back's focus, which the settled arrival shift moves. Grade `disassembly` + `capture`.
The same cue costs 27 non-overworld captures one block each (`battle_jou_vera_v3_heal_mid_cast` `.954` to `.949` the most): every such block already read `10` to `20` darker in the engine before the cue moved it a unit, and the darkness is not one draw. On `jou_vera_v3_heal` it is the floor grid: retail's newer table's `POLY_GT4` packets predict the buffer at `y = 4` to under half a 5-bit step, and the displayed buffer at `y = 244` reads `1.6` steps brighter, so the frame on screen was drawn on a higher ambient base than the RAM's floor `0x20`.
`displayed_ambient_base` keeps a floored base as read, and the backdrop weight (`576`, three step-`3` passes of the latch) bounds the base's start from above only. On the `bylon` / `kor` / `taiku` captures the blocks sit on the slot-1 horizon mist band's edges. Grade `capture`.

The dimmed floor no longer parts: on the current image child `battle_jou_vera_v3_heal_mid_cast` draws on the Spirit / Item band's displayed base (`56`, the RAM's word `96`; the [seat](../../../tooling/retail-compare/battle-drive-capture.md#placing-a-capture-inside-a-state) runs the dim from the latch on the replay's own band), every 16-row band of the frame reads within `1` luma of retail's, the floor's within `.5`, and the still reads `.997`. No film from ahead of the dim was needed. Grade `capture`.

A walk-in body's capture one pass past arm 0 walks back across arm 0 on the same law, once per style arm 0 may have rolled, and the replay names the style: both Bloody Horns stills read `1.000` there ([retail-compare](../../../tooling/retail-compare/displayed-frame.md)). Grade `capture`.

`battle_map02_poisonous_worm_strike` and `battle_nilboa_aluru_v2_strike` peak on the law's yaw, so their residue is not the camera; Aluru's is the readout bar and actor plaque one pass short of landing on screen ([retail-compare](../../../tooling/retail-compare/battle-standing.md#hud-glides-the-capture-had-landed), `0.865` to `0.988`). Grade `capture`.

Owning page: [`retail-compare.md`](../../../tooling/retail-compare.md#battle-states).
