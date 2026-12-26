# Kernel differential: the drive poll and host-owned summon arms

Part of [the retail kernel differential](../retail-kernel-differential.md), after [the cast
walks](cast-walks.md): how the summon walk stands in for the CD drive, what it checks of the
host's half of a summon, how its runs are seeded, and the bodies that run outside it.

<a id="the-drive-poll"></a>

## The drive poll

A module that streams from the disc has an arm that polls the drive. This is a call to
`FUN_8003F2B8(1)` after the seek `FUN_8003EAE4(0, slot)`, and `battle_cast_cue::module_drive_arms`
finds it in the bytes of each image. In the walk the poll returns "busy" for its first three
calls, and the shadow's drive is busy for the same time. This compares the host's wait
(`World::module_drive_holds`) with retail's wait on a busy drive. Every module waits as retail
does.

### Arms with a countdown before the poll

Arm 2 of PROT 0920 to 0924 runs down its own countdown before the poll (PROT 0923's `bgtz a1` at
`0x801F6CAC`). The poll is first called when that countdown ends, so in the game it only returns
"busy" if the seek takes longer than the countdown. The walk counts calls and not passes, so it
also makes these arms wait after their countdown.

- While an arm waits there, the host applies only the decrease of the gate's word
  (`cast_module_camera::polled_countdown`). It used to apply the countdown that the director
  returns when the arm ends, which already includes the start of the next countdown. The arm then
  waited for a second countdown after the poll had finished.
- Arms 1 and 2 of PROT 0919 to 0924 move TR z only while the module word is above zero; a `blez`
  on that word branches straight to the poll. On a waiting pass whose word has run out, nothing
  moves (`polled_hold`'s table).

### Scan of the poll sites

A scan of the poll sites in every summon image (each `jal 0x8003F2B8` and each `lbu 0x276`) looks
for a branch to the poll. No other camera store is skipped by a gate. The scan found two other
rules that the port lacked:

- PROT 0924's arm 1 waits on the side-band stage (`0x801F6C6C..0x801F6C74`).
- PROT 0927's arm 2 branches, when busy, to the arm's tail (`0x801F6D8C` to `0x801F6F74`), which
  also runs on the last pass. Every pass of the arm therefore hides the party and shows the live
  row. The port did both on the last pass only, so the monsters stayed hidden during the seek.

The walk sets the side-band stage again for the first passes on which a wait arm starts with its
word already run out. Every wait arm is therefore tested in that case too.

<a id="host-owned-summon-arms"></a>

## The host's half of a summon

In the port, the work of a summon image's arms is split. The camera director
(`cast_module_camera`) is compared pass by pass in the [cast walks](cast-walks.md). The host makes
the seat writes that the director returns. Branch coverage only shows which arms the retail side
ran. It counts an arm as covered even if the host's part of it is wrong. The shadow checks the
host's part.

| The host's half | Where it runs | What the shadow compares |
|---|---|---|
| The seat-write tables of the walked images | `World::apply_<module>_writes`, `apply_aluru_seat_writes` | `+0x04`, `+0x21C`, `+0x16E`, `+0x14C` on every seated seat; facing on the hit arm's pass |
| PROT 0922's seat writes | `World::apply_puera_writes` | trio, facing, `+0x21C`, `+0x04` of the row and the creature, in every arm it has |
| The pre-hits, Mule's wave, Ozma's ladder | `World::apply_summon_pre_hits`, `mule_wave_hit`, `ozma_hit_ladder` | HP and the staged reaction `+0x1DA` |
| The fold | `World::summon_strike` | HP, `+0x1DA`, `+0x10`, `+0x0C`, `+0x21F`, facing |
| The row's ground trio and animation rate | the seat-write tables | compared, dead seats included |
| The hit tints | `cast_module_impact::MODULE_IMPACTS` | `+0x04` on each seat |
| The side-band and drive polls | `module_code`'s polling hold, `World::module_drive_holds` | the wait, against retail's phase |
| Mushura's chase | `World::mushura_chase` | everything above, with its reach poll running |
| The creature's placement, walk and clips | `World::apply_module_creature_writes`, `summon_walk_to_victim`, `module_seat_arm` | the pass on which seat 7 is seated, and its word, tint state, staged clip, ground trio, rate and scale on every module; ground and facing are synchronised before each pass |
| Scales of the row | the seat-write tables | the node scale `+0x72` of every seat, the creature's included |
| The part-driven stager calls | PROT 0927's sweeps, `run_juggernaut_stager_calls` | not compared, because the walk runs no effect parts |
| The spell XP and spirit gauge | `World::summon_module_roll`, the fold's tail | on the [runs with the real damage wrapper](#runs-with-the-real-damage-wrapper): every seat's `+0x170` each pass, the caster record's first spell XP slot at the cast's end |

## Seeds and variants

<a id="the-band-word"></a>

### The band word

In the fallen runs, the test updates the action state machine's band word `ctx[+0x6D8]` on both
sides, as the battle does during a cast. State `0x34` sets it to `0x78` before the module's first
pass. State `0x35` decreases it by the frame step before each pass. While the side-band stage
`ctx[+0x276]` is set, a word that has run out is kept at `1`. When a pass leaves it negative, the
state sets it to zero and moves to `0x36`. PROT 0904, 0907, 0908 and 0916 keep their arm countdown
in that word, and the shadow gets it through `World::summon_band_word_in` / `_out`, so the
side-band arms run as in a cast. PROT 0916's arm 1 goes to its wait arm 2 while the word is still
counting (`0x801F6EF8`). Both sides have to decrease the word. When only retail's was decreased,
36 casts no longer followed retail's phase.

Two modules differed on these runs:

- Mule's arm 1 moves its anchor by `scalar * delta / 2` once a pass, before its stage test
  (`0x801F6D60..0x801F6D90`). The port moved it too little above step 1.
- PROT 0931's fallen runs are also a scripted fight (`ctx[+0x287]`), which takes arm 29's hit loop
  (`0x801F833C..0x801F8548`). The loop's stores on each struck monster (shown, rate `2`, word
  `0x00401004`) were missing. Arm 30's rate loop (`0x801F8774`) tests only the colour word and
  skips a dead seat. The port slowed that seat, because in the engine `0` is also the normal word
  of a visible seat.

<a id="the-live-wrapper-runs"></a>

### Runs with the real damage wrapper

In the other runs the damage wrapper `FUN_801DD0AC` is a stub with scripted rolls, so retail's
finisher never runs. A third run of every body, layout and step on the full row uses the real
wrapper on both sides, with the same range of seat stats. Retail runs its kernel and finisher from
PROT 0898, and the shadow runs `World::summon_module_roll` and the fold. The caster's record has
the spell at level 2, because level 3 adds a side effect whose stager the walk stubs. Both sides
draw from one `rand()` stream. The shadow's is set to retail's again when the fold starts, because
the band's module code draws numbers for the spawns that it stages, and this walk runs no effect
parts on the retail side.

Each pass compares every seat's spirit gauge as well as its HP, and the end of the cast compares
the spell XP that the finisher added. These runs found two defects:

- The XP calculation decides between single target and group from the summon seat's target byte
  `+0x1DD` (`0x801DE51C..0x801DE524`), not from the spell's table shape. Mushura's chase sets the
  byte to `9` in the middle of the cast. The port used the single-target unit of `12`, which
  tripled its XP.
- Some tick bodies roll damage inside their tick (Theeder, Zenoir, Swordie, Juggernaut's last
  hits). They wrote their whole seat row back over the live seats, which undid the spirit gain and
  the status removal of each roll. They now write back only what the tick changed
  (`World::fold_cast_seat_row`).

<a id="empty-seats-and-the-wider-seeds"></a>

### Empty seats

A monster seat that the formation leaves empty has a null record pointer `0x801C9348[seat - 3]`
and a body pair of `(0, 0)`. A read from its record therefore reads the kernel's low RAM (byte
`0x1F` is `0x81` in a cast's RAM image). The walk has to leave such seats as retail does. In an
earlier form it set up a record and a ground pair on every seat, and copied the scatter that PROT
0915's arm 0 puts on an empty seat's ground pair into the body pair. Mushura's chase then switched
its target to such a seat and aimed with a reach and a bearing that do not occur in retail. With
the seats empty, its creature's bank angle `+0x48` is compared on every pass.

### Additional inputs

- The scripted rolls include `2`, which PROT 0915 divides by four and raises to its minimum of
  `1`, and `0x500`, which is above the walk's HP even after dividing by four or taking two thirds.
  The order of the rolls depends on the frame step.
- The fallen runs keep the side band busy until the word of arm 1 has run out in PROT 0921 and
  0923. They start the creature clips of PROT 0908 and 0928 two passes late, and the clip ends a
  pass late.
- PROT 0930's fallen runs have a member at full HP with Venom and a member in Stone.

These inputs found two defects. Mushura's arm `0xD` levelled the bank by only one tick's share on
the tick that moves to the next arm. Horn's heal arm cleared no status (`sh zero,0x16e` at
`0x801F7ACC`), so a Venomed or Stoned member kept the ailment through the summon.

## Bodies outside the summon walk

### Phase-chain bodies with a director

The capture-camera walk also runs the phase-chain bodies that have a director (PROT 0935..0937,
0947 and 0948 among them). V-Windhash and Cross Beam hide and show as many monster seats as the
row has. The port's directors did not include seat 7, so a fifth monster stayed visible in their
close-ups.

### PROT 0925, the Spikefish flute

The flee in arm 8 is tested over random party rows. The flute's division rounds toward zero, but
the port used the shifts of the run band, which round down. A member at a negative odd `x`, or at
a negative `z` that is not a multiple of four, therefore started one unit off. Two of the image's
arms have separate tests: arm 7, which stops the ring at the stager's count, and arm 1, which ends
the band's flash-out. The second is compared with the code in the presentation decoder that runs
on every pass.

### Images the walk does not run

PROT 0903, 0904, 0906, 0909..0913, 0918 and 0919 have ported tick bodies, which are compared in
separate tests. Of the host's part of these casts, only the side-band arms of Theeder and Gizam
run beside retail ([above](cast-walks.md#row-and-victim-differences)). The [tick-body
walk](frame-steps.md) runs both of these bodies from start to end.
