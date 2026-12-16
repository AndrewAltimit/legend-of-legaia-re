# Cast modules: the port's spawn reports and stagers

Part of [cast modules](../cast-module.md): how the port creates each module's effect parts at the right moment, and the module stagers it runs. A module runs as a chain of numbered **arms**; a **pass** is one call of the module, covering a frame step of one to four vsyncs; and a **stager** is the routine that a part calls through op `0x20` to create more parts.

## Spawn reports

<a id="a-module-that-reports-its-spawns"></a>

The port creates each effect record on the pass where retail's arm makes the call, because a record seated early runs out early. A director whose profile sets `stages_spawns` reports its
`FUN_80021B04` calls per arm (`ArmDirection::spawns`: the record, as a module
VA or a pointer word into PROT 0898's effect-prototype table, and the anchor),
and `World::summon_stager_tick` seats each on the pass its arm makes the call.
The parts drain their wait timers at retail's per-frame product
(`SummonScene::retail_wait_drain`).

### PROT 0903 (Gimard)

| Arm | Calls | What |
|---:|---|---|
| 3 | `0x801F7820`, `0x801F7870`, `0x801F78C4` on the creature's plane pair at the floor | the arrival's fire rings |
| 6 | `0x801F7724`, `0x801F7794`, `0x801F7804` on the shot | the camera-relative fire tunnel |
| 8 | `*(0x801F63A8)` (PROT 0898 record `0x801F5B28`, library mesh `0x18`) on the creature, after a 16x1 `MoveImage` of the CLUT at `(0xD0, 0x1DC)` onto `(0xE0, 0x1DC)` | the breath |

Arm 3's `0x801F7820` is not recovered by the static spawn scan (its `lui` /
`addiu` pair is split across the arm), which is why the director names the records.

#### Fire rings and tunnel

- Arm 3 makes its three calls after storing the creature's plane pair and facing and before `sh 0x200,0x36(s3)` (`0x801F6E48`), so the rings sit
  at the height the installer gave the seat, the caster's: the floor
  (`SpawnAnchor::CreatureBeforeHeight`). Seated under the floor with the creature they would be hidden. They open flat (`0x801F7820`), rise into a wall
  (`0x801F7870`, height rate `-0x20`) and flare (`0x801F78C4`); the walls,
  seen from inside by the low arm-4 and arm-6 shots, are the orange tunnel
  of phases 5 and 6. The tunnel records of arm 6 are not yet alive then: a
  retail capture of the cast at 18 and 58 vsyncs into arm 6 holds only the
  rings.

- Nothing kills the tunnel; its three programs halt on their own (`0x09`
  waits, a `0x0D` depth-cue fade-out, then `0x08`).

#### Arms 10 to 12

- Arm 12 holds the cast before the Done band. It drains the `scalar * 192` arm 11 added
  (`0x801F7628..0x801F7654`), then waits for a dead victim's render word
  `+0x04` to fade to zero or a living one to return to idle
  (`0x801F765C..0x801F768C`).
- Every pass of arm 12 frames the caster through the action SM's case 8
  (`jal 0x801D5854` with `a1 = 8` at `0x801F761C`), whose dead-target arm
  zeroes the yaw ladder `ctx[+0x6DA]`, and halves the victim's animation rate
  (`+0x21D = scalar >> 1` at `0x801F76D8`), slowing the knock-back clip and
  the fade the arm waits on. The dead-target yaw is
  `-target[+0x46] - ((ctx[+0x26D] << 9) - 0x100)`, the track coin's turn, so the arm's whole close-up is turned `0x200` when the coin falls the other way. The coin's only writer is `FUN_8004E13C` (`sb v0,0x26d(a0)`
  at `0x8004E2DC`, `rand() % 2`), which the clip commit `FUN_8004AD80` calls
  for an entry whose `+0x87` byte is set; the port draws it there, on the
  world stream (`BattleActionCtx::track_coin`).
- Arm 10 shows the victim again: `sw a0,0x4(s2)` at `0x801F7388` stores the
  neutral word `0x20080200` over the band's hide, and a non-zero word draws
  the body whatever its `+0x21C` (`0xFF` still). The victim is therefore visible for the creature's walk-in while the caster stays hidden
  (`gimard_burning_attack`, arm 11: the victim's `+0x04 = 0x20080200`, the
  caster's `0`).
- The walk's puffs follow the same rule on both sides. Each new effect-pool child sits on an object of the pose the creature held one pass earlier, plus
  its jitter (`--pose-objects` beside `fxpool.csv`: mean residual within `5`
  units on every axis on both sides), and the decoded object table matches the
  port's `stream_pose` to the unit at every walk cursor. The two clouds differ only in which objects the `rand()` picks.
- Late in arm 12 retail's creature holds its walk cursor (`180` in the
  recording) while the engine's loops on. The creature fades under
  `+0x21C = 2`, and the anim tick skips a body whose node colour word reads zero
  (`0x800474D4..0x800474E0`); the port's skip tests only the hide. The body is
  gone from the frame by then, so nothing on screen differs.
- Arm 11's last pass points the creature at seat `0` (`sb zero,0x1dd(s3)` at
  `0x801F75F0`), and from then on it stays in place. The anim tick steps a
  positive root speed only while `FUN_8004E2F0(slot, +0x1DD)` reads out of
  range (`0x80047D4C..0x80047D5C`), and the arm-11 poll stopped the creature
  inside the caster's reach as well as the victim's, so through arm 12 its
  walk clip loops in place (`z = -531` from arm 12's first pass to the band's
  end in the `party_basic_attack_vs_gobu_gobu` recording). The engine seats the
  creature past its eight-slot table, so that poll goes through the creature metric (`World::root_motion_range`). Through the table's own metric it would read out of range, and the creature would walk on out of the frame. Its walk starts on
  the pass the walk clip commits, on the clip's root motion alone: the arm-11
  creature stands at `z = -2196` after that pass on both sides.
- Arm 11 stamps the victim's burn presentation (`+0x04 = 0x3FF`,
  `+0x0C = 0x1000`, `+0x21C = 0`, `+0x21F = 1`) inside its targetable branch.
#### What the captures hold

- `gimard_burning_attack` (arm 11) holds the two tunnel parts mid-program and
  `0x801F7804` (render mode `4`, wait `1360`) still allocated, and no breath
  node: the breath's program has halted and the list walk has killed it, so a
  port must stop drawing a halted part. `shiny_refactor_gimard_plus35` (arm 9,
  a patched-disc capture; the `shiny-seru` build rewrites the executable and
  PROT 0867 / 0898 / 0899, not PROT 0903) holds the breath at lane 25 weight `2048`, depth cue `0x340`, wait `584`,
  the values the engine's part reaches on the matching tick: a column of flame
  that fades in, grows through `vdf.dat` entries 25..27 and halts during arm
  10.
- The capture's puff cloud is the burning-body emitter's effect-`0x0B`
  sprites ([`battle-action.md`](../battle-action.md)), each quad twice its pass-2
  size across ([`effect-vm.md`](../effect-vm.md#pass-2---render)). Effect
  `0x0B`'s one `efect.dat` record is all zeros, so each puff sits where the
  emitter put it: the creature's live `+0x34..+0x38`, plus a decoded pose
  object turned by `+0x46`, plus `±(+0x58 >> 4)` of jitter. The decoded object
  table `ctx+0x6F4` matches the port's pose to a few units in both
  `gimard_burning_attack` and `gimard_summon_visible`.
- At frame step `3` retail's creature takes its first walk step one whole
  frame (3 vsyncs) before the yaw base starts to swing, so at a given yaw base
  it stands about 56 units further on than a port ticking once a vsync. Puffs
  live about 23 vsyncs, so the cloud trails the creature by that much.
- The same capture holds the creature (pool slot 7) red: `+0x21C = 3`,
  `+0x04 = 0x3FC`, `+0x0C = 0x1000`. The Gimard record's disc palette is grey;
  the red is the tint pass.

### PROT 0907 (Nighto)

PROT 0907 reports its arms' calls too (`nighto_direct`, the table under
[PROT 0907](notes-seru-late.md#prot-0907-nighto)): arms 4, 5, 10 and 11 build their points
from several seats and the band depth, so each pass hands the host the point
it built (`ArmDirection::arm_point`, `SpawnAnchor::ArmPoint`).

<a id="part-called-stager-arms"></a>

### Part-called stager arms

A record's op `0x20` calls its module's stager row, and the stager seats more records off the calling part (`a0 = part + 0x14`, `a1 = part + 0x24`). The new records appear on their caller's frame. The band queues each call with what
the stager reads off the part - position, rotation, `+0xB4` and op `0x20`'s
second operand (`cast_module_ticks::StagerCaller`) - and runs it as soon as the
frame's part tick ends (`World::tick_summon`), as retail does: the call runs inside the caller's
move-VM step and seats through `FUN_80050ED4` -> `FUN_80021B04`, whose own VM
run (`jal 0x80023070` at `0x80021DC0`) is the only step a new part takes that
frame. PROT 0964's opening shows it: the emitter `0x801F8FF0` opens on
`WAIT_SET 0`, so its seat run breaks and the same frame's part tick makes the
first call, and a capture logs the emitter, the two glows and the first four
rays on one vsync, the rays at level `0x1000` with their first fade step a
frame later. Queued for the module's next tick, every fan would appear a battle frame late.

PROT 0907's and 0908's stagers only seat records
(`nighto_stager_spawns`, `zenoir_stager_spawns`, returning
`StagerSpawn`s); PROT 0909's also steps the phase
(`run_viguro_stager_calls`). An arm that writes into the part it seated
(`FUN_80021B04` returns it) writes after that part's seat run, so the record's
own first step cannot overwrite it (`SummonPartRuntime::seat_pokes`); one
that writes into a record's bytes before seating it writes into the seated
copy.

<a id="a-placed-part-steps-in-the-placing-pass"></a>

### A placed part steps in the placing pass

A part takes its first program step on the pass that places it. `FUN_80021B04` ends on the
placed node's first move-VM step (`jal 0x80023070` at `0x80021DC0`) for every
record, before it returns to whatever placed it. A module's arms place from
the action SM `FUN_80046A20`, the first node of list `0`, and the battle actors'
`FUN_80047430` nodes follow it on that list, so a first step's stores, including those of a stager its op `0x20` calls, are in place before any actor's node tick. The
band gives every part the module pass placed its seat run at the end of the
body's code and again at the end of the pass, after the arm-table seats
(`World::seat_run_module_placements`, `SummonScene::seat_run_at_placement`);
an op-`0x20` call it makes marks the part as followed for that frame's walk
step (`SummonScene::seat_hooked`). PROT 0949's arm 2 places a record whose
program opens on stager arm `0`, the freeze ramp's first rung, and the
`--retail-parts` recording of `battle_doman_freed_water_crystals_mid_cast`
advances Gala's clip on that rung's rate (cursor `32 -> 46`, rate `7`). Run in the part tick behind the node ticks, the cursor would be two ahead. Gilium's Thunder
Storm films (PROT 0923) gain the same way. Grade `disassembly` + `capture`.

### Settle arms

PROT 0909, 0911, 0912 and 0913 close like 0903: each hit arm re-arms its
countdown (`scalar << 7`, `scalar << 8` for Orb, plus a `scalar << 5` second
hold in Freed's arm `0x12`) and the settle arm drains it before its row or
victim poll, so the Done band opens 128 to 256 vsyncs after the hit. PROT 0910
paces its slashes and settle on its own two timers.

### PROT 0905 (Vera)

PROT 0905 anchors on points the arm builds on its stack
(`cast_module_camera::spawn_anchor_point`):

| Arm | Calls | Anchor |
|---:|---|---|
| 0 | `0x801F81E4`, `0x801F823C`, `0x801F8294`, `0x801F82FC` | the framed point (the shot focus negated back) at `y = -0x280`, yaw zeroed (`0x801F6BF4..0x801F6C7C`); the fourth rolled `0x200` |
| 4 | `0x801F8364`, `0x801F83CC`, `0x801F8434` | the target plus `trunc(sin / 32)` / `trunc(cos / 32)` of its heading, `y = -0x1C2` (`0x801F707C..0x801F7144`) |
| 5 | `0x801F8494`, `0x801F8500` | the creature it has just seated plus `trunc(sin / 24)` / `trunc(cos / 24)` of the target's heading, `y = -0x1C2` (`0x801F7340..0x801F7420`) |
| 8 | `0x801F85D4`, `0x801F862C` | the creature (`0x801F7A48` / `7A60`) |
| 9 | `0x801F868C`, `0x801F86EC`, `0x801F8730`, `0x801F8774`, `0x801F87D4` | the target (`0x801F7B34..0x801F7B94`) |

`vera_summon_mid_cast` holds arm 0's four records and nothing else, at
`(-365, -418, -810)`: dropped `+0x3E = 3 << 3` a step by the part tick's
motion block from `y = -0x280` over the target's raised hand. The first two
are the glow discs (shape `0`, 28 columns), the last two one four-point star
(shape `2`, four columns, op `0x13` mode `0x10`) at two brightnesses. The
four calls share one angle trio on the stack, and the fourth call's delay
slot stores `0x200` over its `z` (`li v0,0x200` / `sh v0,0x24(sp)` at
`0x801F6C78..0x801F6C80`): the dim star is rolled an eighth of a turn, its
rays fall between the bright one's, and the flash reads as an eight-point
star (`SpawnAnchor::ShotPoint`'s `roll`). A part seated
this way holds a real `+0x14..+0x18`, so it moves by the motion block's
velocity integration. One record is outside the per-arm form: `0x801F8568`,
the spark the module's stager seats eight at a time
([below](#module-stagers-and-spawn-reports)).

Arm 5's two glows (`0x801F8494`, `0x801F8500`) arm op `0x11` with `0x10`,
so their `+0x7A` grows from the seat and they draw through the shatter
renderer: the yellow shards of arm 8, not a growing disc
([`renderer.md`](../renderer.md#the-shatter-renderer-fun_80029888--fun_80029dd8)).

## Module stagers and spawn reports

<a id="module-stagers-and-spawn-reports"></a>

PROT 0905, 0910, 0911 and 0913 report their spawn calls per arm
(`ModuleProfile::stages_spawns`; the body-paced directors make a pass's calls
on the pass, [body-paced directors](notes-directors.md#body-paced-directors)), and the op-`0x20` calls their parts make
reach each module's stager through `gp[+0x714]`: the kernels are
`cast_module_ticks::{vera,swordie,orb,nova}_stager_spawns`, run with the
other part-called stagers by `World::run_part_stager_calls`. Anchors are `SpawnAnchor` variants; a call's own scale
(`a3`) lands at `+0x72` through `SummonScene::push_parts_scaled`, and a
stager's stores into a part it has just seated wait for the seater's first
move-VM run (`SummonPartRuntime::seat_pokes`).

| Module | Arm | Calls | Anchor |
|---|---:|---|---|
| 0910 | 5 | `0x801F8A80`; `0x801F8B44` + `0x801F8B8C` per hand | the creature's frame: `/ 64` back; hands `/ 12` back, `/ 40` across, at `y = -0xE0`, the ray emitter `/ 32` further at `-0x118`, turned `0x400` (`0x801F71FC..0x801F7628`) |
| 0910 | 8 | `0x801F8CB8` | the creature (`0x801F7898`) |
| 0911 | 2 | `0x801F804C`, `0x801F8098`, `0x801F80E4`, `0x801F8130` | the caster at `y = -0x3E8` (`0x801F6C14..0x801F6CB8`) |
| 0911 | 5 | `0x801F81DC`, `0x801F823C`, `0x801F8288`, `0x801F82D4` | the creature lifted `0x140` (`0x801F76B4..0x801F774C`) |
| 0911 | 9 | `0x801F8380`, `0x801F83E4`, `0x801F8430`, `0x801F847C`; `0x801F84E4` per live member | the healed group's centre at the extent's scale, turned to the creature plus `0x800`; each party seat (`0x801F795C..0x801F7A40`) |
| 0913 | 2 | `0x801F889C`, `0x801F89AC` | the caster, unturned (`0x801F6D2C..0x801F6D54`) |
| 0913 | 8 | `0x801F89FC`; per side `0x801F8A44` and two of `0x801F8A8C` / `0x801F8B04`; `0x801F8B7C`, `0x801F8BDC`, `0x801F8C60`, `0x801F8CE4`, `0x801F8D68` | the creature's frame: `/ 26` back at `y = -0x258`; each side `/ 12` back and `/ 11` across at `y = -0x280`, the pair's roll stepped `-+0x80` then `-+0x100` further; the last five on the creature itself (`0x801F7310..0x801F773C`) |
| 0913 | 10 | `0x801F87F0`, `0x801F8790` | the creature, turned `0x400` / not (`0x801F7824..0x801F787C`) |
| 0913 | 13 | `0x801F8E28`; sixteen `0x801F8DC0` | the victim at the depth `ctx[+0x6D0]`; ring `i` at `y = -0x40 i`, a random yaw, scale `(\|cos(0x380 + 16 i)\| + 0x800) * d >> 12` (`0x801F7B74..0x801F7C5C`) |
| 0913 | 18 | `0x801F8EDC`, `0x801F8F34`, `0x801F8F80` | the victim at depth scale (`0x801F81FC..0x801F8264`) |
| 0913 | `0x13` | `0x801F9020`, `0x801F90DC` | the landed victim at depth scale (`0x801F8390..0x801F83D4`) |

### The stagers

| Stager | Arm: what it seats on the calling part |
|---|---|
| 0905 `FUN_801F8078` | 0: lifts the caller (arm 5's first glow) to `y = -0x1F4`, then eight sparks `0x801F8568`, each given a roll rate, radii and roll off four `rand()` draws; 1: `0x801F862C` |
| 0910 `FUN_801F89D4` | 0..4: `0x801F8A9C`, `0x801F8AF0` (the ground ring), `0x801F8BEC`, `0x801F8C34` (the hand rays), `0x801F8D0C` |
| 0911 `FUN_801F7FE8` | 0: `0x801F832C`; 1: `0x801F8498` at the caller's `+0x72` |
| 0913 `FUN_801F864C` | 0: six `0x801F8850` rays fanned `0x2AA` apart with radii, heights and wait stored after the seat; 1: `0x801F8914` + `0x801F8960` (the vortex); 3 / 4 / 5: `0x801F8E88` / `0x801F8FCC` / `0x801F9088` at the caller's scale |

### PROT 0911 (Orb): parts and seats

- Arm 2's pass seats the opening's star swarm: sixteen `0x801F8190` billboards through `FUN_80050ED4`, two a loop pass (`0x801F6CDC..0x801F7070`). Five `rand()` draws give a star's offset (`y = -(r % 511)`, `x = r % 511 + 0x100` negated on an odd draw, `z = r % 255 + 0x300`) and its mirror's (`-x`, `y = -0x200 - r % 511`), each turned round the caster by its facing. While arm 3 holds, each star sits `k / 128` of the way from its offset height to `y = -0x3E8` and its plane offset shrinks by `(0x80 - k) / 128`, with `k = 0x80 - countdown / scalar` (`0x801F7140..0x801F73D0`): the swarm converges on the flash point as the countdown runs out. Port: `orb_stager::{orb_star_pair, orb_star_place}`, seated with the arm's other calls on arm 3's first tick.
- Arms 3 and 9 flush the part pool on their pass (`jal 0x80050E74` at `0x801F70A8` and `0x801F77D0`): every part seated through `FUN_80050ED4` gets its halt bit. Arm 3's reaches only the stars; arm 9's takes arm 5's four and the stager's arm-`0` records before arm 9's own calls, and a retail capture of the cast holds them halted at the start of arm 10. Port: `World::orb_arm_writes`, by record tag.
- Arm 9's pass also raises the roster panels (`FUN_801D8DE8(6, 0)` and `(0x4E + i, 0)`, then `ctx[+0x18] = 6`, `0x801F7E64..0x801F7ED4`): the party's status window the heal counts up in, which takes the readout bar's seat ([battle-hud.md](../battle-hud/chrome.md#the-party-status-readout)). It stores `+0x78 = 0x800` into both backdrop records (`0x801F7848..0x801F7860`), lights each occupied party seat with `+0x04 = 0x20080200` as it un-hides it, and hides the creature by flag and colour word together (`sb 0xff,0x21c` / `sw zero,0x4` at `0x801F78BC..0x801F78CC`).
- Arm 5's pass steps and lifts the creature in the pass that cuts to it (`0x801F75E4..0x801F7634`). The port holds the seat (`CastFxState::orb_defer_seat`) until the body-paced director's call behind the body lands it ahead of the cut, or the next tick's camera feed where that call makes none; otherwise one frame would show the old shot with the creature lifted out of it.

### PROT 0910 (Swordie): blades and hit spark

- The slash routine `FUN_801F81DC` seats the blade `0x801F8C7C` on every call that leaves its slash travelling (`0x801F883C`), so each slash draws a trail of blades. Arm 8's pass stores the origin `0x801F8D90`: the creature's plane pair `trunc(sin f / 12)` / `trunc(cos f / 12)` along its heading.
- A blade sits at `origin + (sin h, cos h) * W / speed >> 7` with `h` the heading from the victim to the origin turned half round and `W` the slash's progress; it bows `sin u >> 15` (slashes 0 / 1, either side) or `>> 16` (2 / 3, which also rise `sin u / 16`) across the line, `u = (W << 5) / speed`, yawed `h - 0x400 -+ cos u / 8` (`/ 16` for the inner pair) (`0x801F829C..0x801F8840`).
- Retail calls the slash routine once a pass at frame step 4 (the oracle's capture), fifteen blades a slash; the engine seats one on each call that brings the progress to a multiple of `4 * speed`. Port: `seru_magic_ticks::{swordie_blade_origin, swordie_blade_pose}`, `World::swordie_blades`.
- The hit spark comes from the victim and not from the module. It is the effect script of the reaction clip the slash stages (`+0x1EF` / `+0x1F0`, `+0x1F1` on the fourth, [`battle.md`](../battle.md#monster-init-fun_80054cb0)) with the `+0x1DC` commit bit. The engine's view of a combatant reads those slots off `World::battle_reaction_map`, and a staged entry among them commits on the reaction channel (`World::commit_battle_reaction_entry`, from `write_cast_actor_state`), where its tag ladder, effect script and death arm run as on a melee hit; any other staged byte (a caster's own clip) stays on the action channel.

### PROT 0913 (Nova): clouds, victim and emergence

- Arm `0x0D`'s pass carries the two cloud banks onto the victim's plane pair and turns them by the victim's heading less the creature's. Arm `0x10` lifts the victim to `-sin(W) * d >> 14`, turns it by `sin(W) / 2` a frame, moves each whirlwind ring at random by `rand() % 63 - 0x20` round it, and on its pass halts the rings. Arm `0x13` brings it down along `-sin(W) * d >> 12`, turning `0x600` a frame with arm 18's parts moving with it, and puts it on the floor facing the creature. Port: `World::nova_victim_motion`; the director reads the victim's live heading.
- Arm 3 stages the creature's clip `1` with no stage bit (`sb v0,0x1da(s8)` at `0x801F6EC8`), so the 113-frame emergence clip `0` the seat installer hung on the node plays out first: retail RAM through arms 3..7 holds `+0x1D9 = 0`, `+0x1DA = 1` and the installer's rate `2`. The creature climbs out of the vortex on clip `0` (its green column is part of the climb) and lands at frame `0x62`, where the clip's effect script fires code `0x81`: the dust and the floor ring ([`battle-action.md`](../battle-action.md#the-per-action-effect-script-fun_801dea50)). Arm 9's stage-bit store of clip `2` is the next commit. Port: PROT 0913 in `module_creature::CLIP_GATED_MODULES`; the seat installs clip `0`'s effect script (`World::seat_summon_actor`).

### Captions

Each module clears its caption with `FUN_800319A8(0)` (`ModuleCaption::Cleared`):
0903 as arm 11's hit lands (`0x801F74C8`), 0905 on arm 10's pass
(`0x801F802C`), 0907 on arm 13's, where the branch opens the result line (`0x801F7DF0`), 0910 on its settle arm's (`0x801F7BC4`), 0911 on arm 9's
(`0x801F7ED0`), 0913 as arm `0x13`'s hit lands (`0x801F8460`). PROT 0905 also
puts up the spell name in arm 5 (`0x801F727C`) and the attack name in arm 8
(`0x801F79EC`).

### PROT 0906 (Gizam)

PROT 0906 reports its calls from its director (`gizam_direct`), on
the pass of the arm that makes them:

| Arm | Calls | What |
|---:|---|---|
| 4 | `0x801F79E4`, `0x801F7AB8`, `0x801F7B80` on the creature's plane pair at `y = 0` | the ground disc, the water pillar, the phase-5 timing record |
| 7 | `0x801F7EBC` on the creature | the splash timer |
| 12 | `0x801F7C44` on the arm's shot trios, `0x801F7DB4` on the creature | the bubble timer, the light at its centre |

The arm-4 seat reads the creature where the installer leaves it, on the
caster, before the host has bound its mesh. Three of the records drive the
module's stager `0x801F7740` through op `0x20` (`World::run_part_stager_calls`, `gizam_stager_spawns`):
`0x801F7C44` calls stager arm 3 with each of the six eye-space points of
`0x801F7FA4` in turn, eight passes over, and the arm seats a camera-locked
bubble sprite `0x801F7C8C` on the point with `x += rand() % 129 - 0x40`,
`y += rand() % 65 - 0x20`; `0x801F7EBC` calls arm 5 twelve times
(`0x801F7E68` on the creature's `+0x3C`) and arm 6 once (`0x801F7F44` on
the calling part). Record `0x801F7B80`'s calls with arms 0..2 run on the
module's tick behind the part that made them ([PROT 0906](notes-seru.md#prot-0906-gizam));
the director's phase-5 clock is used where no record runs. In the capture retail's pillar program runs about a third slower than its wait words (the flash comes 259 vsyncs into phase 5 against the program's 191 frames), because the frame step is held while heavy frames run long.

### PROT 0912 (Freed)

PROT 0912 seats its records on its tick body's own passes
(`World::freed_body_effects`, `cast_module_camera::freed_arm_spawns`):

| Arm | Calls | What |
|---:|---|---|
| 2 | three glows at `y = -0x200` and a ring at `y = 0x200` on the creature, then the crystal triple `0x801F852C` / `85A4` / `861C` at each corner `(±0x200, 0x200, ±0x200)` off it | the four ice crystals |
| 4 | `0x801F8960`, six `0x801F883C` and eight `0x801F889C` at `y = -0x200` on the creature, each on its own pitch / roll | the star the crystals burst into |
| 12 | eight records at `(x + 0x50, -0x200, z - 0x20)` off the creature | the strike's frost |
| 14 | ten records on the stage origin, yaw `0x800`, three at the origin and seven `0x800` above it | the ice field and its shatter |

**Crystals.** Arm 2's twelve crystal handles go to `0x801F92B0`. On each held pass arm 4
steps the turn word `0x801F92AC` by `-(rate * speed << 3)` and moves corner
`k` to angle `turn + 0x200 + 0x400 k` at radius `((181 * countdown) >> 4) /
scalar` off the creature (`0x801F7184..0x801F730C`), the first handle's
`+0x14` / `+0x18` written and its trio copied over the other two; on its pass
it kills all twelve (`ori 0x8`, `0x801F7158..0x801F7174`).

**Creature.** Arm 7 gives the creature deformation row 1 (`+0x6D = 1`, row `(0, 0, 0, -0x400)`, flags
`0xC`, `0x801F7500..0x801F7528`) beside its `+0x1BA`, and lights it
`+0x04 = 0x3FFFFFFF`; arm `0x0F` restores the living row's `0x20080200`
and arm `0x10` freezes it at `0x3FF00000`. Both arms also raise `+0x21C` to
`0xFF` and store `+0x0C = 0x1000`, the tint blend that pushes the body fully
onto those lanes: the creature re-forms white and the monsters stand dark
blue inside the ice. The `0xFF` hides nothing on its own (the band's hide is
the zero `+0x04` beside it), so the hosts gate on the pair
(`World::battle_body_hidden`) and the band writes the module's `+0x0C` to the
actor's tint blend. Row 1's sweep front climbs from the floor as arms 8 and 9
drain `+0x1BA`, each centroid measured along view Y at the battle world scale
([renderer.md](../renderer.md#the-shatter-renderer-fun_80029888--fun_80029dd8)), so the body assembles from its feet up over the two arms.

**Stager.** The stager `0x801F835C`
(`World::run_part_stager_calls`, `freed_stager_spawns`) seats eight `0x801F88FC` shards on its arm
3, shard `k` then stored `+0x54 = k`, `+0x84 = trunc(((rand & 0xFF) -
0x80) / 4)`, `+0xBA = -0x80`, `+0xB4 = rand % 31 + 0x20`, `+0xB6 = rand %
255 + 0x300`, `+0x28 = 0x200 k + (rand & 0x7F)` after the seater's own VM
run (`SummonPartRuntime::seat_pokes`); arms 4 and 5 seat `0x801F8CF4` /
`0x801F8DC8` on the calling part and arm 6 spawns the `(0x80, 0x80, 0xFF)`
fade over `0x40` frames.

## Staged records end with their action

<a id="staged-records-end-with-their-action"></a>

The port removes a cast's remaining effect parts when the next action opens. In retail the tick body spawns records phase by phase and also halts the long-lived ones. Nothing in the engine's scene does that, and roughly half of the
band's modules carry at least one record that never halts on its own (an
emitter loop or a held glow: PROT 0905, 0917, 0918, the run 0927..0934, and
most of 0938..0966). Two retail facts bound a record's life: the band leaves
`0x70` only on the tick's zero return (`0x801E50C8`), and a record's bytecode
lives in the slot-B image, which the next cast re-pages. `World::step_battle`
therefore retires the staged scene when the action SM opens the next action
(state `0x00`), which keeps every finite record's tail and cuts only the
loops. The bound is an `inference`; the module's own halt sites are not captured. Everything else in the battle's effect state is cleared by the
actor-pool reset at the mode switch
([`effect-vm.md`](../effect-vm.md#battle-effects-die-with-the-battle)).
