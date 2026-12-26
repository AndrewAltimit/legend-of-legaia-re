# Kernel differential findings: casts, effects and battle drawing

Part of [the retail kernel differential](../retail-kernel-differential.md): the kernels that casts
share, the arms of single cast modules, projectiles and effects, and the routines that draw the
battle. The runs that step whole cast modules are in [the cast walks](cast-walks.md). Each entry
states what retail's routine does and, where a run exposed one, the defect in the port. The
defects are fixed unless the entry says that the port differs on purpose. A name in parentheses is
the test under `crates/retail-exec/tests/`.

## Casts and enemy specials

### Shared cast kernel

`FUN_801DD0AC` rolls a cast's damage and runs the finisher. It is compared on both branches with
its scale, the finisher and the two wrappers `FUN_801DD4B0` / `FUN_801DD6B4`:

- The finisher strips `0x0F80`, as the melee resolver does, so a cast wakes a sleeper and frees a
  Numbed seat. The port did neither.
- When a monster hits a monster, the defender's element does not come from the party table, as it
  did in the port.
- In a special battle the tail returns before spell XP and the Seru debuff.
- There is no spell XP for a Stoned victim whose hit the finisher has set to zero.
- A cast module's own roll includes both seats' Venom and Toxic, draws two `rand()` values on the
  bypass wrapper (the port drew three), and gives a Stoned victim no damage.

A third test calls each capture-class special the way its module's damage site does. It reads the
site's `jal`, which names the wrapper, and its `addiu a0, zero, imm`, which is the power, from the
module image, and compares the result with `World::enemy_move_predamage` for the move id, with
half the victims in the Spirit stance. This checks the routing from a move id to its module, power
and wrapper, which the wrapper tests take as given.

### Every damage roll in the module images

A sweep of the slot-B images (`summon_roll_sites`) finds every `jal FUN_801DD0AC` in `0903..0966`:
thirty-two in the images' own code and two in inherited tails. Each is compared, through the
finisher, with the port routine for the same roll.

### Order of the random draws

Each cast arm below draws `rand()` in its host rather than in its module body. The arm is run from
the module image.

| Cast | Retail |
|---|---|
| Steal, PROT 0941 (`FUN_801F730C`) | Opens a party victim's draw with a `rand()` gate (`0x801F779C`). The port skipped it. A monster that robs a monster raises a line (`"`" + name + the module's `0x801F83E0` text), which the port left blank. |
| Split, PROT 0940 (`FUN_801F78B8`) | Draws its coin only for `0xAE`; the port also drew for `0x50`. It copies the clone's HP from the caster before the coin (`0x801F8090`), where the port left both halves of a weakened caster on 1 HP. It zeroes the weakened caster's MP. |
| Element Change, PROT 0964 (`FUN_801F88EC`) | Re-draws only while the draw repeats the last one. The port drew 33 values in advance. |
| Water Hazard, PROT 0956 (`FUN_801F7298`) | Draws each seat's damage and then its Venom before the next seat. The port rolled the whole row's damage first. |
| Mushura's chase, PROT 0915 | Changes its target with `rand() % 4 + 3`, drawn again on a repeat, over all four monster seats. The port drew once from the other living seats. |
| Nighto, PROT 0907 | Skips the resist roll for an immune target (`0x801F6C20`). |

The attack ring's builder `FUN_801D8A88` and step `FUN_801D8D00` match, and so do PROT 0922's
crystal deal (by test) and the deals of PROT 0955's Void Accessories and PROT 0957's Death Game
(by their disassembly).

### Water Hazard

The monster leg sweeps the whole monster row, whatever single seat the code names. The port struck
only that seat and rolled neither damage nor Venom on that leg.

After its countdown, arm 3 (`FUN_801F7298` in PROT 0956) waits for every seat that its target code
names: a live seat must be idle, and a dead one on its down clip or faded out. The port's director
only waited for the countdown, so the band could end while a hit seat still played its reaction.

### Ozma's ladder hits

Arm `0x18` of PROT 0934 runs pass by pass against `World::summon_stager_tick`, with `FUN_801DD0AC`
live beneath both sides (`ozma_ladder`). The arm draws its spray's six `rand()` values at its
start. The port created the spray after the module's tick, so every ladder hit used different
draws.

Every `FUN_801DD0AC` call runs the finisher `FUN_801DDB30`, with its spell XP and Spirit. The
port's ladder rolls skipped it, and so did Mule's wave. The fold also overwrote `module_hit_xp`
with the inline grant, so the XP of the earlier hits was lost. Kiss of Death's arm 4
(`kiss_of_death`) matches `kiss_of_death_tick` on both legs, the refund and a Stoned victim's
skip.

### Mule's wave

Arm 16 of PROT 0929 (`mule_wave`) walks every monster seat to `ctx[+1]` and tests HP inside the
loop (`0x801F7DEC`). A fallen seat therefore takes the skip path, loses its staged clip
(`0x801F80A0`) and is lifted with the others. The port walked only the living seats. The draws and
rolls match.

### Seru side effect

The stager `FUN_801F3D3C` reads the scripted bypass from the formation's first record, whoever is
targeted and whether or not that seat is alive. The port rolled it on the first enemy that the
cast targeted. For a group cast it walks to the first seat with HP left, and stages with no
compare when there is none; the port compared the first target.

### Learned-spell list

Two routines scan a caster's learned spells (`spell_list_scans`): the killing blow's test for an
already-known Seru, `FUN_801E91E8`, and the summon return's "No effect." pass `FUN_801F3C34`. Both
compare `id - 0x80` as a word (`0x801E92B0`), so an id below `0x80` becomes negative and matches
nothing. The port's byte subtraction wrapped it to a value of `0x80` or more. This does not happen
in a game, because a Seru id is small and a list contains spell ids. The scans match over lists of
every length and every gate.

### Genocidal Cannon's hit rate

In PROT 0963 the sweep's rate store comes after the skip label, so every party seat takes rate
`2`, not only the struck ones. The test shows this with a party in which one seat has fallen and
one is Stoned.

### Cast routines that match

| Routine | Test | Compared over |
|---|---|---|
| Seru learn `FUN_801E92DC`, magic-level line `FUN_801F452C` | `seru_learn` | whole records |
| Cast-start cue `FUN_801F3990`, Seru reward line `FUN_801DBA90` | `cast_cue` | |
| Applier's cue-group expander `FUN_801E22C8` | `cue_group` | |
| Hyper Crush and Hyper Lightning stagers | | |
| Colour wash `FUN_801F2410` | `colour_wash` | |
| Swordie's split panels and slash streak | `swordie` | |
| Deadly Rain `FUN_801F7B88` | `deadly_rain` | frame after frame on the interpreter's GTE: records, splashes, streaks and their ordering-table entries |

## Projectiles and effects

### Move projectile

The projectile slots of `FUN_801E09F8` (`homing_flight`) run whole, pass after pass, over every
shipped move-power record and mutations of it, at every frame step. `HomingSlots::step_pass` and
the streak word's `MoveFxStreak::tick_counter_by` match on every slot's phase, child, position,
heading and counter, the census, the spawns, the drags, the tints, the shivers and the hits. Two
arms had no port:

- A flying slot calls the streak ribbon once for each `0xFF` byte of the `+0x12` list on every
  pass (`0x801E1284..0x801E12D8`). Four shipped records have a flight list of four `0xFF`, and
  drew no bolts between the caster and the target.
- The landing list reads `0x64` as a screen flash (`FUN_80024E80(0x801C9070, 2)`,
  `0x801E14E0..0x801E1534`) and spawns nothing for `0x65..=0x7F`. The flight list has no such
  test. The port passed both lists to the prototype table.

The streak loop and the list spawns' CLUT copies match, compared with the afterimage and
`MoveImage` calls logged.

### Effect pool

`effect_vm` runs the battle effect pool whole: the init and pack fixup `FUN_801DE914` over the
real `efect.dat`, the spawn call `FUN_801DFDF0` over every effect id (with the side call of ids
`4` / `0x13`), and the walker `FUN_801E0080` frame by frame at frame steps `0..=3`. It compares
every master and child slot, and every pass-2 packet with `child_billboards`.

- A spawn writes its randomized offsets into the shared script buffer, so a second spawn of an
  effect changes the offsets of an earlier master that is still releasing children. The port kept
  them per master.
- Both entries do nothing once the battle-end byte leaves `0xFF`. The engine's spawn, walk and
  draw did not test it.

The placement clamp `FUN_801DF570` (`approach_clamp`) matches.

### Effect scripts

The stepper `FUN_801DEA50` runs from a prepared `World` to its terminator, with party and monster
seats alive and fallen, every scope band, and the caster and the context's active actor kept
apart.

- The table form's terminator `0x7F` runs the move record's `+0x0E` launch list. The direct form's
  terminator `0xFF` does not. The port ran it for both; nine shipped monster clips end on `0xFF`,
  so their moves drew a burst of effects that retail never spawns.
- The homing seed leaves out the active actor `ctx[+0x13]`. The port left out the caster.

The stepper's other arms match (`effect_script`).

### Weapon trail

`weapon_trail` runs the band emitter `FUN_800485BC` with the billboard projector `FUN_800195A8`
live beneath it, its sweep driver `FUN_80048310` and the trigger `FUN_8005112C`. The emitter
passes the projector a box of half-size `1` and points all four of its out-pointers at one slot.
The point that remains is the last corner, a view unit right and down of the control point.

The port projects through the same matrix: `FieldGteView::from_battle_pose` builds the integer
matrix that the battle frame loads, and `project_trail_point` stands for the projector call. The
hosts' `f32` battle view is a pixel off on about one point in twenty. The packets and their
ordering-table links match.

### After-images

The walk `FUN_80049348` (`afterimage_walk`) divides `8` by the anim rate without a test for zero.
For a frozen actor, the quotient has all bits set, so the walk draws nothing, where the port drew
a pair at a large depth. A monster at rate `1` samples depths `16` and `32`, where the port
clamped to `15`.

### Streak ribbon

In `FUN_801E1D98` (PROT 0898, `streak_ribbon`), run with generated bottom quads from its corner
builder, the chain loop is a `do`-`while`: the first segment above the bottom quad is always
drawn. The port tested first, so a bottom billboard at or above the top of the screen got no
segment and drew four `rand()` values too few. The single-quad sibling `FUN_801E1AB0`
(`afterimage_quad`) matches.

### Effect routines that match

| Routine | Test |
|---|---|
| Arts flash ramp `FUN_801E2524` and emitter `FUN_801E2650`, packet by packet | `flash_ramp` |
| Bolt ribbon `FUN_801CFA48` with the overlay generator `FUN_801D0290` | `ribbon` |
| Near-camera ghost pass `FUN_8004DC68`, bearing live beneath it | `camera_ghost` |
| Clip crossing-vertex interpolator `FUN_80029724` | `clip_vertex` |
| MES escape append `FUN_8003CB54`, event-list probe `FUN_80050E00`, side-band arm `FUN_80055B4C` | `battle_small_leaves` |

## Drawing the battle

### Floor and actors

Two drawing routines match on their first run: both passes of the battle floor's grid
`FUN_801D02C0`, every packet, on the interpreter's GTE (`ground_grid`), and the per-actor draw
`FUN_80048A08`, per object and with the shadow (`actor_draw`). The per-actor draw tick
`FUN_800480D8` matches too (`actor_draw_tick`).

### Battle transition

The field-to-battle transition (PROT 0979) runs from the disc and is compared packet by packet.

#### Seeders

`intro_seeders` runs the four seeders with the production `IntroEnv`. `_DAT_8007B7F8` is the
cosine table and `_DAT_8007B81C` the sine. The port had them swapped, so every particle of
`FUN_801CFBB4` / `FUN_801D0164` and every tile of `FUN_801D081C` turned around the wrong axis, and
the swirl `FUN_801D1564` built its rings transposed. The port's heading was a floating-point
`atan2`, where retail reads the bearing `FUN_80019B28`, and the radial seeder's root a float
`sqrt`, where retail runs `FUN_8005AF0C`. The seeders match when given the same draws. The draws
are retail's own: BIOS `rand()` on the world stream, from its position at the transition's init.

#### Particles

In `FUN_801CFDA0` / `FUN_801D0370` every per-frame integration term is multiplied by the frame
step and shifted with `sra`, which rounds down. The port rounded toward zero. Only the spin-up's z
adds `7` to a negative product first (`0x801D0628..0x801D0638`).

#### Tile shatter

`FUN_801D0D24` / `FUN_801D0E54` run with the SCUS dispatcher `FUN_80043390` and its leaves live.
The emitter passes the record's progress to the dispatcher, and a non-zero value selects the
depth-cue bank. Slot 17 is then `FUN_80044DC8`, which drops a quad that is wholly off the screen
(`FUN_80044798`) and fades the colour toward black by `IR0 = progress`. The port drew every flying
tile at the full brightness of its face.

#### Swirl

The early submit `FUN_801D1A20` uses the same bank through its flag word's top byte, which also
links each quad at its largest corner `SZ`. Under the double-sided `NCLIP` mask an edge-on quad is
still dropped, which the port's double-sided arm skipped. The tick `FUN_801D1888` matches. The
late swirl passes the band to the shatter renderer `FUN_80029888`, and in the port it runs through
the shatter kernel. The test does not cover it.

The intro's style pick and `POLY_GT4` builder match (`intro_style`).

### Intro name banner

The banner `FUN_801D9D3C` matches `enemy_menu_rows` and `layout_enemy_menu_rows` over the text
measure. When four labels do not fit side by side inside `6..0x13A`, retail's loop, which moves
them apart and clamps them, never ends. The port stops after a fixed number of steps.
