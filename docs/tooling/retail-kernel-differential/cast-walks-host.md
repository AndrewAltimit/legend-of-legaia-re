# Kernel differential: the drive poll and host-owned summon arms

Part of [the retail kernel differential](../retail-kernel-differential.md), after [the cast
walks](cast-walks.md): how the summon walk stands in for the CD drive, what it checks of the
host's half of a summon, how its runs are seeded, and the bodies that run outside it.

<a id="the-drive-poll"></a>

## The drive poll

A module that streams from the disc has an arm that polls the drive. Each image's poll arm
(`FUN_8003F2B8(1)` behind its seek `FUN_8003EAE4(0, slot)`, found in the bytes by
`battle_cast_cue::module_drive_arms`) answers busy for its first three calls, and the shadow world
holds its drive in flight for them. The host's hold (`World::module_drive_holds`) therefore runs
against retail's busy return. Every module holds as retail does.

### Arms that drain a countdown before the poll

Arm 2 of PROT 0920 to 0924 drains its own countdown ahead of the poll (PROT 0923's `bgtz a1` at
`0x801F6CAC`). The poll's first call comes once that countdown is out, and its busy return needs a
seek that outlasts the countdown. The walk counts calls and not passes, so these arms are held
past their countdown too.

- While an arm is held there, the host keeps the gate's drain alone
  (`cast_module_camera::polled_countdown`). It had kept the drain that the director's would-be
  pass reports, which includes the exit's re-arm, and so held the arm for a second countdown after
  the poll let go.
- Arms 1 and 2 of PROT 0919 to 0924 push TR z behind a `blez` on the module word that branches
  straight to the poll. A held pass whose word is spent pushes nothing (`polled_hold`'s table).

### Scan of the poll sites

A scan of every summon image's poll sites, each `jal 0x8003F2B8` and each `lbu 0x276`, looks for a
branch that lands on the poll. It finds no other camera store that a gate skips. It found two
other rules that the port lacked:

- PROT 0924's arm 1 waits on the side-band stage (`0x801F6C6C..0x801F6C74`).
- PROT 0927's arm 2 branches, when busy, to the arm's tail (`0x801F6D8C` to `0x801F6F74`), where
  the passing pass also ends. Every pass of the arm hides the party and shows the live row. The
  port stored both on the passing pass only, which left the monsters hidden while the drive
  sought.

The walk raises the side-band stage again for the first passes that the wait arm opens on with its
word spent, so the held spent pass runs on every wait arm.

<a id="host-owned-summon-arms"></a>

## The host's half of a summon

A summon image's arms are split in the port between its camera director (`cast_module_camera`,
compared pass by pass in the [cast walks](cast-walks.md)) and the host, which makes the band's
stores that the director hands over. Branch coverage of an image credits only the arms that the
walk drives retail down, so an arm whose effect is the host's shows as covered on retail's side
whether or not the port's half is right. The shadow is where the host's half is checked.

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
| The spell XP and spirit gauge | `World::summon_module_roll`, the fold's tail | on the [live-wrapper runs](#live-wrapper-runs): every seat's `+0x170` each pass, the caster record's first spell XP slot at the cast's end |

## Seeds and variants

<a id="the-band-word"></a>

### The band word

The fallen runs stand in for the action state machine's band word `ctx[+0x6D8]` on both sides, as
a cast meets it. State `0x34` arms it to `0x78` ahead of the module's first pass. State `0x35`
drains it by the frame step ahead of each pass, clamping a spent word to `1` while the side-band
stage `ctx[+0x276]` stands, and leaves for `0x36`, zeroing it, once a pass leaves it negative.
PROT 0904, 0907, 0908 and 0916 keep their arm countdown in that word, and the shadow takes it
through `World::summon_band_word_in` / `_out`, so the side-band arms run as in a cast. PROT 0916's
arm 1 steps to its wait arm 2 on a standing word (`0x801F6EF8`). Both sides have to drain it: with
only retail's drained, 36 casts leave retail's phase.

Two modules differed on these runs:

- Mule's arm 1 pushes its anchor by `scalar * delta / 2` once a pass ahead of its stage test
  (`0x801F6D60..0x801F6D90`). The port's push was short above step 1.
- PROT 0931's fallen runs are also a scripted fight (`ctx[+0x287]`), which takes arm 29's hit loop
  (`0x801F833C..0x801F8548`). The loop's stores on each struck monster (shown, rate `2`, word
  `0x00401004`) were missing. Arm 30's rate loop (`0x801F8774`) tests the colour word alone and
  skips a dead seat; the port slowed it, because the engine reads a cleared word as its resting
  shown `0`.

<a id="the-live-wrapper-runs"></a>

### Live-wrapper runs

Elsewhere the walk stubs the damage wrapper `FUN_801DD0AC` with scripted rolls, so retail's
finisher never runs. A third run of every body, layout and step on the full row takes the wrapper
live on both sides: retail's kernel and finisher off PROT 0898, and the shadow's
`World::summon_module_roll` and fold, on one spread of seat stats. The caster's record carries the
spell at level 2, under the level-3 side effect whose stager the walk stubs. Both sides draw from
one `rand()` stream, re-seated on retail's as the fold opens, because the band's module half draws
for the spawns that it stages and this walk's retail runs no part.

Each pass compares every seat's spirit gauge beside its HP, and the end of the cast compares the
spell XP that the finisher banked. Two defects:

- The XP tail's group unit reads the summon seat's target byte `+0x1DD`
  (`0x801DE51C..0x801DE524`), not the spell's table shape. Mushura's chase raises the byte to `9`
  in the middle of the cast, and the port's single-target unit of `12` tripled its XP.
- The tick bodies that roll inside their tick (Theeder, Zenoir, Swordie, Juggernaut's last hits)
  wrote their seat row back whole over the live seats, which undid each roll's spirit fill and
  status strip. The row folds back only what the tick changed (`World::fold_cast_seat_row`).

<a id="empty-seats-and-the-wider-seeds"></a>

### Empty seats

A monster seat that the formation leaves empty holds a null record pointer `0x801C9348[seat - 3]`
and a body pair of `(0, 0)`, so a read off its record lands in the kernel's low RAM (byte `0x1F`
reads `0x81` in a cast's RAM image). The walk has to leave such seats as retail does. When it
seeded a record and a ground pair on every seat, and copied into the body pair the scatter that
PROT 0915's arm 0 puts on an empty seat's ground pair, Mushura's chase traded its target onto such
a seat and aimed by a reach and a bearing that retail never sees. With the seats empty, its
creature's bank `+0x48` is compared on every pass.

### Wider seeds

- The scripted rolls add `2`, which PROT 0915 quarters to its floor of `1`, and `0x500`, past the
  walk's HP when quartered or taken by two thirds. The cycle turns with the frame step.
- The fallen runs hold the side band until PROT 0921's and 0923's arm 1 has spent its word, start
  PROT 0908's and 0928's creature clips two passes late, and reach a park a pass late.
- PROT 0930's fallen runs seed an unhurt Venomed member and a Stoned one.

Two defects came from these seeds. Mushura's arm `0xD` levelled the bank by one tick's share on
the tick that hands over. Horn's heal arm cleared no status (`sh zero,0x16e` at `0x801F7ACC`), so
a Venomed or Stoned member kept the ailment through the summon.

## Bodies outside the summon walk

### Phase-chain bodies with a director

The capture-camera walk also takes the phase-chain bodies that carry a director (PROT 0935..0937,
0947 and 0948 among them). V-Windhash and Cross Beam hide and show the monster row by its count.
The port's directors stopped short of seat 7, so a fifth monster stayed drawn through their
close-ups.

### PROT 0925, the Spikefish flute

Arm 8's flee runs over random party rows. The flute divides toward zero, where the port used the
run band's floor shifts, so a member at a negative odd `x`, or a negative `z` off a multiple of
four, ran from a spot one unit off. Two of the image's arms run on their own: arm 7's ring halt,
bounded by the stager's count, and arm 1's kill of the band's flash-out, against the presentation
decoder's every-pass site.

### Images the walk does not run

PROT 0903, 0904, 0906, 0909..0913, 0918 and 0919 have ported tick bodies, which their own tick
differentials compare. Of their host's half only Theeder's and Gizam's side-band arm runs beside
retail ([above](cast-walks.md#row-and-victim-differences)), and the [tick-body
walk](frame-steps.md) walks both bodies whole.
