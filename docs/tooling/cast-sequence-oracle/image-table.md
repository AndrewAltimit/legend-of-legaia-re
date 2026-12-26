# Cast-sequence oracle: the image table

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the per-film image table and how a low part is read.

The image score of a film is reported and does not fail a commit. [`film-image-table.tsv`](../../../scripts/ci/film-image-table.tsv) contains the last approved per-film table of the four sets, and
[`film-images.py`](../../../scripts/ci/film-images.py) compares a new run with
it:

```bash
scripts/ci/cast-sequence-batch.py scripts/ci/film-sets/strike.txt --out captures/films/strike
scripts/ci/film-images.py --report captures/films/strike
scripts/ci/film-images.py --report --tsv lane-table.tsv        # a summary table instead of film directories
scripts/ci/film-images.py --write captures/films/strike        # take the measurement as the table
```

| Column | Holds |
|---|---|
| `set`, `film` | The batch file under `film-sets/` that names the film, and its name there. |
| `image` | The film's mean block score over its valid pairs (`mean_within`). |
| `min`, `pairs` | The lowest pair and the pair count. |
| `low_part`, `low_image`, `low_pairs` | The lowest-scoring part of four pairs or more: one action state or module arm. |

`--report` prints each set's mean over the films both sides hold, every film that
moved by `--min-move` or more (falls first), and the films only one side holds. It
always exits 0. `--write` replaces the measured films' rows and keeps the
rest, so one set is re-blessed without filming the other three; a film no set names
any more is dropped. `--tsv` reads a table with `film` and `image` columns in place of
film directories (a missing column reads `-`). Use it for a set
that was filmed elsewhere.

The table is blessed with the cue baseline, from one run of each set on one build. A
row is a measurement on that build with that film's recording and seats: a film that was
recorded or seeded again since then can change without an engine change. The cue channel's
recording digest shows such cases.

<a id="a-plain-films-low-arm-can-be-the-recordings"></a>

## Low arms caused by the recording

A plain Seru film runs its arms on the arm cost rows
([the arm step table](../../subsystems/battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is)), which
are read off one recording, and two recordings of one cast do not give the same rows. Read
with `cast-arm-cost-rows.py`, two recordings of the Gobu Gobu set made minutes apart differ on
every arm whose frames are at the edge between two steps:

| Cast | Arm | One recording | The other |
|---|---|---|---|
| `0xA0` Ozma | 21 | `4x24 3x54` | `4x23 3x55` |
| `0x8F` Barra | 7 | `3x7 4x5 3x1 4x1 3x1 4x1 3x3 4x1 ..` | `3x7 4x5 3x3 4x1 3x3 4x1 3x1 4x1 ..` |
| `0x8F` Barra | 6 | `4x2 3x2 4x3 3x45 2x40` | `4x2 3x1 4x4 3x2 4x1 3x42 2x39` |
| `0x8C` Gola Gola | 11 | `3x65 4x4 3x1 4x1 3x1 4x6` | `3x61 4x3 3x2 4x10 3x1` |
| `0x9B` Mule | 12 | `4x38 3x1 4x3 3x1 4x9` | `4x37 3x1 4x1 3x1 4x12` |

One frame's step changes the count by one pass, and a pass is a `rand()` word and a step of every per-pass phase,
so an arm that scores low on a plain run and fully on `--retail-steps` shows the recording's pacing
and not a fault of the port (Ozma's arm 21, Barra's arm 7, Gola Gola's arms 12 and 13, Palma's arms 3, 14 and
15, Nighto's arm 7). The rows are not fitted again to a new recording, because the next one would differ somewhere
else. Use `--retail-steps` to judge the port. Its keying has one exception, a pass
whose frame tail moves the module's phase (Viguro's rendezvous), which the track re-keys under the
arm it left (`RetailStepTrack::rekey_last`). Grade `capture`.

The arms that score low in both runs are described with their modules
([Mule](../../subsystems/move-vm.md#a-part-seated-during-the-walk),
[Kemaro](../../subsystems/cast-module/notes-summon-holds.md#the-tr-y-shakes-are-a-frames),
[Slippery](../../subsystems/cast-module/notes-summon-holds.md#prot-0920-slippery),
[Theeder](../../subsystems/cast-module/notes-seru.md#prot-0904-theeder),
[Barra](../../subsystems/cast-module/notes-summon-creatures.md#barras-sky)).

<a id="a-low-part-shared-by-many-films-is-the-steps"></a>

## Low parts shared by many films

Several of the lowest enemy films share their low part: `State=0x2B` (the sustained cast clip),
`State=0x51` (the Done band's fade-down) and, on the arts, `State=0x20` (the return). The cause
is the frame step, because these states draw nothing of their own. `0x2B`'s arm (`0x801E4800..0x801E4868`) calls the cast-effect driver
`FUN_801DC0A0` on the shot byte every pass and leaves when the clip latch `+0x1FA` reads
clear; `0x51` frames from the yaw counter `ctx[+0x6DA]`, which drifts `max(1, 4 * step / 3)`
a pass, so its whole-band offset is the steps' rounding. The camera rows show the difference:
Zeto's Poisonous Bubbles runs retail's step `2` for eight vsyncs where the engine stays on
`3`, after which every shot cut and the orbit land one pass off. Filmed on the recording's
own steps (`--retail-steps`), these parts match (Poisonous Bubbles', Fire Claw's and Eye
Beam's `0x2B`, Thunder Burst's `0x2D`, the `0x51` of King Frog's strike, Fire Breath, Cross Beam and
Water Column, Dragon Fangs' `0x20`).

### Dragon Fangs and the parts that stay low

Dragon Fangs' low part comes from a frame cost at the step-`4` edge: retail runs one more
pass of the dash clip `14` before clip `17` commits, so Noa faces `3851` where the engine's
`3836`, and the dragon's knockback carries the Theeder `120` units further on the engine's
side. On the recording's steps the return's effect parts are retail's part for part: a
`--retail-parts` recording lists the same hit flashes (`0x801F54B4`) and the column pair
(`0x801F59C8`, `0x801F5B28`) on the same passes, at the same points, levels and program
timers, and a `--prim-calls` recording of the film shows the flash dispatched at
`3072` and `3840` and never at the `4608` it halts on. The port drops it at the same point. A
flash `--retail-parts` still lists for two walks past its halt (flag `0x8`, then
`0x2000000`) is not drawn on either. On `0x20` the spark rays of the hits stay low. Their draws come from
the `rand()` stream, which `--rand-track` does not set outside a module band.

The parts that stay low on the recording's steps are differences in what is drawn: Orb's Heal and Jewel Beam (the Done band's turn
and the opening frames' step), Devil Pump's `0x2E` (the far shot at `TR.z 13715`, where retail's dark
green shell panel covers the top of the frame and the engine's stops at a diagonal), Doomsday's
`0x51` (Cort walks `+5` / `+5` a pass back to `(-117, 698)` after the capture band, the engine's
stands) and the rand stream's sparks (Thunder Punch, Tornado Flame). Two causes shared by several
films are the Spirit / Item band's exit framing
([battle-stage-camera](../../subsystems/battle-stage-camera/camera-action-shots.md#the-done-band-0x500x52))
and the `DAMAGE` cluster's open two battle frames after a cast's hit
([battle-hud](../../subsystems/battle-hud.md)).

### Doomsday's backdrop

Doomsday's arena backdrop is set to retail's clock. The evolved Cort's stage hue-walks
its flame streaks through a mode-3 cycler on CLUT row `479` (`x = 32`, a `16 x 1` rect
whose op-`0x2C` capture sits inline at `+0xAC`), whose program flips the H and V rates
between `4` and `260` on a loop. `LEGAIA_SEAT_STAGE_CYCLERS` carries, per cycler, the adds,
rates and gate the state holds (`20`, `-32`, gate `762`), the program's place in its loop
(PC `25`, wait `24`, the `0x18` loop saved at `11` with its counter), the inline capture,
and the recording's vsyncs from the state to the cast begin (`93`). The seat lands on the
replay's first armed pass, at the fresh fight's start, and that pass does not integrate the
seated adds again; the part's own program runs on from there, its state is kept once it has
run the `93` vsyncs (the nearer end of the pass that spans them), and the cast begin puts
it back (`StageCyclerTrack`). Without the program's place the replay's program flips the rates on
its own clock, the adds run off the triangle and the row stays `0x8000`: the arena draws black.

With this, the hue walk follows retail's through the film to about a pass, and the state's row
recoloured at its own adds reproduces the state's VRAM halfword for halfword, so the capture and the
kernel match retail's.

The remaining difference is at the cast begin. The seeded cycler runs its `93`
vsyncs on the fresh fight's opening passes, `4` vsyncs each where retail's were `3`, and the
program's rate flips land on pass boundaries: at the cast begin retail's part reads H `176`
(gate `793`) and the engine's `152` (gate `786`). A recording that keeps its RAM at the cast
begin (`LEGAIA_RAM_AT=0`, `ram_<cast>.bin`) carries the cycler as retail's own passes left
it, and the driver seats from that image with no lead (`state_stage_cyclers`); the pass that
puts a lead-free seed back does not integrate it again, since retail's cast-begin rows hold
`176` at vsyncs `93` and `95` and `164` from the next state's first pass. The seed is kept as
seated and goes back after the cast begin's part tick (kept a pass later, the seat pass's own tick
has already drained the program's wait by `56`, and every rate flip after it falls two passes
early); with this, the row's adds, gate, PC and wait match retail's states pass for pass. The cast begin's pass itself
uploads the row at the seed's adds, as retail's did, so its frame draws on the same palette. A recording
without the image runs its lead at the seat instead, the part alone on passes of the recording's own
step (`LEGAIA_SEAT_CYCLER_STEP`, its first row's `3`), and the cast begin takes what that leaves.
Final Crisis (`cort_evolved_card_pre_doomsday__B4`), from the same state, has no image and scores `.9999`
this way.

The shape of the streaks comes from the arena's scroller. A mode-4 stage part rolls the streak texture
`(832, 0, 63, 191)` up a row a vsync (`+0xCE = 1` on a period `+0xC4` of `1`, which the
countdown underflows on every pass), and the seeded VRAM rects are the state's instant
while they land on the recording's first row. The probe injects the cast `87` vsyncs into the state, so retail's texture stands `87` rows on from
the state's rects. The landing rolls each seeded rect a live every-pass scroller animates by the
vsyncs from the state to the first row (`LEGAIA_SEAT_VRAM_RECTS_LEAD`, `vram_scroll::rolled_over`).

<a id="a-capture-modules-arm-frames-on-the-states-body-pair"></a>

### Body pairs at a module's shot

A capture module's arm frames its shot on the caster's body pair as the state holds it.
`battle_map02_ogre_power_charge_mid_cast` stands in Power Charge's arm 0, and the arm that
opens phase 1 builds its shot's focus on the Ogre's pair `+0x3C` / `+0x40`: `(-801, -681)`
in the state's RAM, stored by the draw callback's pose decode a pass behind the pose. A
replay's decode of its own pose puts the pair elsewhere (`(-821, -703)`), so a `--physical` film seats
every body's pair off the state's RAM on the gate (`LEGAIA_SEAT_BODY_PAIRS`, `state_body_pairs`); the
focus then walks `(-783, -567)`, `(-795, -619)`, `(-801, -671)`, `(-801, -681)` on both sides.

The seat carries the display height `+0x3E` too, which the same decode stores
(`0x8004A430..0x8004A458`). A body a module hid before the state was taken is not drawn, so
it holds the whole trio it last drew with: `battle_vozz_gizam_water_column_mid_cast` stands
after arm 0 hid Noa, her trio frozen on `(988, -200, 443)` while her idle runs on, and arm 2's
cut frames TR y `1200` (`-6 * -200`). The engine holds a skipped body's height with its pair
(`BattleActor::seat_height`); seated, arms 2 to 4 hold retail's TR y to the unit.

The three kind-`5` parts retail spawns on the party at phase `12` (`0x801F5484`, at
`(6, -359, 177)`, `(-291, -324, 50)`, `(296, -402, 195)`) are also in the engine, which spawns
them in its action-FX scenes on the same pass with the same level ramp. The cast-scene part
dump (`parts.csv`) does not list those scenes; `fxparts.csv` does.
