# Kernel differential: the drive poll and host-owned summon arms

Part of [the retail kernel differential](../retail-kernel-differential.md): the drive poll, the summon arms the host owns and the images the walk does not run.

<a id="the-drive-poll"></a>
**The drive poll.** Each image's poll arm (`FUN_8003F2B8(1)` behind its seek
`FUN_8003EAE4(0, slot)`, read off the bytes by `battle_cast_cue::module_drive_arms`)
answers busy for its first three passes, and the shadow world stands its drive in
flight for them, so the host's hold (`World::module_drive_holds`) runs against
retail's busy return. Every module holds as retail does. Arm 2 of PROT 0920
to 0924 drains its own countdown ahead of the poll (PROT 0923's `bgtz a1` at
`0x801F6CAC`), so the poll's first call comes once that countdown is out, and
its busy return needs a seek that outlasts the countdown. The walk answers the
poll busy on its first calls, not its first passes, so those arms are held past
their countdown too. Held there, the host had kept the drain the director's
would-pass reports, which includes the exit's re-arm, and held the arm for a
second countdown once the poll let go; it now keeps the gate's drain alone
(`cast_module_camera::polled_countdown`). Arms 1 and 2 of PROT 0919 to 0924 make
their TR z push behind a `blez` on the module word that branches straight to the poll,
so a held pass whose word is spent pushes nothing (`polled_hold`'s table). A scan of
every summon image's poll sites, each `jal 0x8003F2B8` and each `lbu 0x276`, for a
branch that lands on the poll finds no other camera store a gate skips. The walk raises
the side-band stage again for the first passes the wait arm opens on its word spent, so
the held spent pass runs on every wait arm. The same scan found PROT 0924's arm 1
waiting on the side-band stage (`0x801F6C6C..0x801F6C74`), which the port had left
out.
PROT 0927's arm 2
branches busy to the arm's tail (`0x801F6D8C` to `0x801F6F74`), where the
passing pass falls too, so every pass of the arm hides the party and shows the
live row; the port had stored both on the passing pass only, which left the
monsters hidden for as long as the drive sought.

<a id="host-owned-summon-arms"></a>
**What the host owns, and what the shadow checks of it.** A summon image's arms
split between its director (`cast_module_camera`, compared pass by pass in the
[cast walks](cast-walks.md)) and the host: the band's stores the director hands over. Branch
coverage of an image credits only the arms the walk drives retail down, so an
arm whose effect is the host's shows as covered on retail's side whether or not
the port's half agrees. The shadow is where the host's half is checked.

| The host's half | Where it runs | What the shadow compares |
|---|---|---|
| The seat-write tables of the walked images | `World::apply_<module>_writes`, `apply_aluru_seat_writes` | `+0x04`, `+0x21C`, `+0x16E`, `+0x14C` on every seated seat; facing on the hit arm's pass |
| PROT 0922's seat writes | `World::apply_puera_writes` | trio, facing, `+0x21C`, `+0x04` of the row and the creature, every arm it carries |
| The pre-hits, Mule's wave, Ozma's ladder | `World::apply_summon_pre_hits`, `mule_wave_hit`, `ozma_hit_ladder` | HP and the staged reaction `+0x1DA` |
| The fold | `World::summon_strike` | HP, `+0x1DA`, `+0x10`, `+0x0C`, `+0x21F`, facing |
| The row's ground trio and animation rate | the seat-write tables | compared, dead seats included |
| The hit tints | `cast_module_impact::MODULE_IMPACTS` | `+0x04` on each seat |
| The side-band and drive polls | `module_code`'s polling hold, `World::module_drive_holds` | the hold, against retail's phase walk |
| Mushura's chase | `World::mushura_chase` | everything above, its reach poll live |
| The creature's placement, walk and clips | `World::apply_module_creature_writes`, `summon_walk_to_victim`, `module_seat_arm` | seat 7's seat pass, word, tint state, staged clip, ground trio, rate and scale on every module; ground and facing synced ahead of each pass |
| Scales of the row | the seat-write tables | the node scale `+0x72` of every seat, the creature's included |
| The part-driven stager calls | PROT 0927's sweeps, `run_juggernaut_stager_calls` | not compared: the walk runs no part |
| The spell XP and spirit gauge | `World::summon_module_roll`, the fold's tail | on the live-wrapper runs (below): every seat's `+0x170` each pass, the caster record's first spell XP slot at the cast's end |

**The band word.** The fallen runs stand in for the action SM's band word `ctx[+0x6D8]` on both sides, as a cast
meets it: `0x34` arms it to `0x78` ahead of the module's first pass, `0x35` drains it by the frame step ahead of
each pass (clamping a spent word to `1` while the side-band stage `ctx[+0x276]` stands) and leaves for `0x36`, zeroing
it, once a pass leaves it negative. PROT 0904, 0907, 0908 and 0916 keep their arm countdown in that word, and the
shadow takes it through the World's own seam (`World::summon_band_word_in` / `_out`), so the side-band arms run as
in a cast (PROT 0916's arm 1 steps to its wait arm 2 on a standing word, `0x801F6EF8`). Draining retail's word
without the shadow's had put 36 casts off retail's phase walk; with both drained it found Mule's arm 1 anchor push
short above step 1 (retail pushes `scalar * delta / 2` once a pass ahead of its stage test, `0x801F6D60..0x801F6D90`).
PROT 0931's fallen runs are also a scripted fight (`ctx[+0x287]`), which takes arm 29's hit loop
(`0x801F833C..0x801F8548`). It found the loop's stores on each struck monster (shown, rate `2`, word `0x00401004`)
missing, and arm 30's rate loop (`0x801F8774`, the colour word alone) slowing a dead seat whose cleared word the
engine reads as its resting shown `0`.

**The live-wrapper runs.** Everywhere else the walk stubs the damage wrapper `FUN_801DD0AC` with scripted rolls,
so its finisher never runs on retail's side. A third run of every body, layout and step on the full row takes the
wrapper live on both sides: retail's kernel and finisher off PROT 0898, and the shadow's `World::summon_module_roll`
and fold, on one spread of seat stats, the caster's record carrying the spell at level 2 (under the level-3 side
effect, whose stager the walk stubs) and one `rand()` stream, re-seated on retail's as the fold opens (the band's
module half draws for the spawns it stages, where this walk's retail runs no part). Each pass compares every seat's
spirit gauge beside its HP, and the cast's end the spell XP the finisher banked. The runs found two defects. The
XP tail's group unit reads the summon seat's target byte `+0x1DD` (`0x801DE51C..0x801DE524`), not the spell's table
shape: Mushura's chase raises it to `9` mid-cast, and the port's single-target unit of `12` tripled its XP. And the
tick bodies that roll inside their tick (Theeder, Zenoir, Swordie, Juggernaut's last hits) wrote their seat row
back whole over the live seats, undoing each roll's spirit fill and status strip; the row now folds back only what
the tick changed (`World::fold_cast_seat_row`).

**Empty seats and the wider seeds.** A monster seat the formation leaves empty holds a null record pointer
`0x801C9348[seat - 3]` and a body pair of `(0, 0)`, so a read off its record lands in the kernel's low RAM
(byte `0x1F` reads `0x81` in a cast's RAM image). The walk once seeded a record and a ground pair on every seat,
and copied the scatter PROT 0915's arm 0 puts on an empty seat's ground pair into its body pair. Mushura's chase
then traded its target onto such a seat and aimed by a reach and a bearing retail never sees; with the seats as
retail leaves them its creature's bank `+0x48` is compared on every pass. The scripted rolls add `2`, which
PROT 0915 quarters to its floor of `1`, and `0x500`, past the walk's HP when quartered or taken by two thirds.
The cycle turns with the frame step. The fallen runs hold the side band until PROT 0921's and 0923's arm 1 has
spent its word. They start PROT 0908's and 0928's creature clips two passes late and reach a park a pass late.
PROT 0930's fallen runs seed an unhurt Venomed member and a Stoned one. These found two defects: Mushura's arm
`0xD` levelled the bank one tick's share on the tick that hands over, and Horn's heal arm cleared no status
(`sh zero,0x16e` at `0x801F7ACC`), so a Venomed or Stoned member kept the ailment through the summon.

The capture-camera walk takes the phase-chain bodies that carry a director
too (PROT 0935..0937, 0947, 0948 among them). It found V-Windhash's and Cross
Beam's directors stopping short of seat 7 where both images hide and show the
monster row by its count, so a fifth monster stayed drawn through their
close-ups, and Hyper Lightning's arm 6 not re-arming its countdown and arm 7
cutting to the victim a pass early at frame steps above 1. The object sweep
`FUN_8003A55C`, its spawn template now compared, showed the port drawing placed
records retail spawns on draw kind `0` (`jiji`'s five counter records).

PROT 0925's arm 8 flee, run over random party rows, found the port staging it
with the run band's floor shifts where the flute divides toward zero, so a
member at a negative odd `x`, or a negative `z` off a multiple of four, ran
from a spot one unit off. Two of the image's arms run on their own: arm 7's
ring halt, bounded by the stager's count, and arm 1's kill of the band's
flash-out, against the presentation decoder's every-pass site. Two of its
unchecked directions are equivalent mutants: arm 1's party hide repeats arm
0's on the same seats (`0x801F6CC4`), and the spacing push's self-pair skip
(`0x801F77C4`) would push a seat against itself and store it back unmoved.

The TMD renderer `FUN_8002735C` runs a second time with its clip live and its
packet call hooked, each ring it hands on held against `far_arm_mesh`. Its
shape arms looked unchecked because a flat object is one colour throughout
and the triangles drawn before its quads leave that colour in the corner
records; the test poisons the records ahead of the arms. The Auto
assembler's Noa tier floor (`0x801F1184`) bars a pick only on gauges past
`140`: Noa's low arts take too many arrows for a second one to fit before.
Those rounds run on one command cost, since mixed costs hang the spend loop
on some rounds and a mutant's run counts each hang as an abnormal stop.

The images the walk does not run (PROT 0903, 0904, 0906, 0909..0913, 0918,
0919) have ported tick bodies, which their own tick differentials compare; of
their host's half only Theeder's and Gizam's side-band arm runs beside retail
(above), and the [tick-body walk](frame-steps.md) walks both bodies whole.

The fog spawner `FUN_801D629C`'s overworld arm (`0x1F800394 & 1`), run with the GTE holding the
frame's camera matrix, found the depth limit measured in f32 through the host view where retail
compares the GTE's integer `MAC3` with `0x4000`: a sheet at `0x3FFD` was refused, and a refusal
spends two `rand()` draws where a spawn spends five. The port takes the depth from
`FieldGteView`'s integer matrix. The arm's `0x28` lift and the empty free stack's refusal match.

Four more routines gained the arms play takes and no test took, with no disagreement. The line
renderer `FUN_80036888`'s unit cap (its third argument, the pager's reveal counter) draws the
units `OwnedDialogPanel` shows for a typing row with colour pairs and sprite escapes in it. The
camera-relative rotation `FUN_8001CF50`'s `0x400` arm leaves the node at the base block times its
`+0x14`, which is where `camera_relative_part` puts it under any host camera. The interact probe
`FUN_801CF9F4` boxes a placed object `0x50` either side of the footprint offset its record names
(`collision_footprint_offset`), passes over an actor with a bit of `+0x10 & 3`, and reads the
wall bit `World::field_tile_is_wall` reads; its word keeps bit `1` for any touch-class hit while
the link it leaves is the last hit of any class, which is who the caller's touch goes to. The
scene-entry install `FUN_8003AB2C`, its dispatcher live over marker scripts, leaves the PC where
`World::run_entry_script_install_slice` leaves it, retires the first actor whose handler is the
system tick, and takes the executable's fallback script for a MAN with no record past partition 0.
