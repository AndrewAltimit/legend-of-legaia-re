# Cast-sequence oracle: the image table

Part of [the cast-sequence oracle](../cast-sequence-oracle.md): the per-film image table and how a low part is read.

The image channel is not a ratchet, and it is still the number film work is measured
in. [`film-image-table.tsv`](../../../scripts/ci/film-image-table.tsv) holds the last
blessed per-film table of the four sets, and
[`film-images.py`](../../../scripts/ci/film-images.py) says what a fresh run moved against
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
exits 0 whatever it finds. `--write` replaces the measured films' rows and keeps the
rest, so one set is re-blessed without filming the other three; a film no set names
any more is dropped. `--tsv` reads a table with `film` and `image` columns in place of
film directories (a column the source does not carry reads `-`), which is how a set
filmed elsewhere is fed in.

The table is blessed with the cue baseline, from one run of each set on one build. A
row is a measurement on that build with that film's recording and seats: a film
re-recorded or re-seated since reads as a move with no engine change behind it, which
is what the cue channel's recording digest is for.

## A plain film's low arm can be the recording's

A plain Seru film runs its arms on the arm cost rows
([the arm step table](../../subsystems/battle-stage-camera/arm-step-table.md#what-the-arm-step-table-is)), which
are read off one recording, and two recordings of one cast do not hold the same rows. Read
with `cast-arm-cost-rows.py`, two recordings of the Gobu Gobu set made minutes apart part on
every arm whose frames sit on a rung's edge:

| Cast | Arm | One recording | The other |
|---|---|---|---|
| `0xA0` Ozma | 21 | `4x24 3x54` | `4x23 3x55` |
| `0x8F` Barra | 7 | `3x7 4x5 3x1 4x1 3x1 4x1 3x3 4x1 ..` | `3x7 4x5 3x3 4x1 3x3 4x1 3x1 4x1 ..` |
| `0x8F` Barra | 6 | `4x2 3x2 4x3 3x45 2x40` | `4x2 3x1 4x4 3x2 4x1 3x42 2x39` |
| `0x8C` Gola Gola | 11 | `3x65 4x4 3x1 4x1 3x1 4x6` | `3x61 4x3 3x2 4x10 3x1` |
| `0x9B` Mule | 12 | `4x38 3x1 4x3 3x1 4x9` | `4x37 3x1 4x1 3x1 4x12` |

One frame's rung is one pass, and a pass is a `rand()` word and a step of every per-pass
phase, so an arm that reads low on the plain seat and whole on `--retail-steps` is the
recording's pacing and not the port's: Ozma's arm 21 (`.690` plain, `.995` on retail's
steps), Barra's arm 7 (`.517`, `.997`), Gola Gola's arms 12 and 13 (`.740` / `.827`, `1.000`),
Palma's arms 3, 14 and 15 (`.885` / `.818` / `.739`, `.999` or better) and Nighto's arm 7
(`.847`, `1.000`). The rows are not refitted to a new recording: the next one parts somewhere else.
The seat that reads the port is `--retail-steps`, and its own keying has one exception, a
pass whose frame tail moves the module's phase (Viguro's rendezvous), which the track
re-keys under the arm it left (`RetailStepTrack::rekey_last`; the `0x87` film read `.9355`
on retail's steps without it and `.9897` with). Grade `capture`.

On one recording of each of the 29 films, with the arms that held on both seats read in
their modules ([Mule](../../subsystems/move-vm.md#a-part-seated-during-the-walk),
[Kemaro](../../subsystems/cast-module/notes-summon-holds.md#the-tr-y-shakes-are-a-frames),
[Slippery](../../subsystems/cast-module/notes-summon-holds.md#prot-0920-slippery),
[Theeder](../../subsystems/cast-module/notes-seru.md#prot-0904-theeder),
[Barra](../../subsystems/cast-module/notes-summon-creatures.md#barras-sky)), no film falling on either seat and the
cue score `1.000` throughout:

| Seat | Without | With | Moved |
|---|---|---|---|
| plain | `.9874` | `.9883` | `0x92` `.986` to `.996`, `0x90` `.989` to `.995`, `0x9B` `.991` to `.996`, `0x8F` `.929` to `.930`, `0x82` `.982` to `.983` |
| `--retail-steps` | `.9922` | `.9950` | the same five, `0x8F` `.983` to `.987`, and `0x87` on the track's re-key |

## A low part shared by many films is the step's

The table's worst enemy films share their low part more often than their casts would
suggest: `State=0x2B` (the sustained cast clip), `State=0x51` (the Done band's fade-down)
and, on the arts, `State=0x20` (the return). The states draw nothing of their own that
would explain it. `0x2B`'s arm (`0x801E4800..0x801E4868`) calls the cast-effect driver
`FUN_801DC0A0` on the shot byte every pass and leaves when the clip latch `+0x1FA` reads
clear; `0x51` frames from the yaw counter `ctx[+0x6DA]`, which drifts `max(1, 4 * step / 3)`
a pass, so its whole-band offset is the steps' rounding. The camera rows show the parting:
Zeto's Poisonous Bubbles runs retail's step `2` for eight vsyncs where the engine stays on
`3`, after which every shot cut and the orbit land one pass off. Filmed on the recording's
own steps (`--retail-steps`) the shared parts close:

| Film | Part | Plain | `--retail-steps` |
|---|---|---|---|
| `garmel_zeto_pre_poisonous_bubbles__28` | `0x2B` | `.844` | `.994` |
| `garmel_zenoir_fire_claw` | `0x2B` | `.862` | `.990` |
| `jou_nighto_v3_eye_beam` | `0x2B` | `.870` | `.972` |
| `jou_viguro_v3_thunder_burst` | `0x2D` | `.790` | `.964` |
| `retona_king_frog_strike` | `0x51` | `.893` | `.984` |
| `rikuroa_caruban_pre_fire_breath__25` | `0x51` | `.848` | `.972` |
| `ropeway_curry_devil_pre_cross_beam__58` | `0x51` | `.787` | `.998` |
| `vozz_gizam_water_column` | `0x51` | `.773` | `.949` |
| `jou_noa_dragon_fangs_super_open` | `0x20` | `.788` | `.928` |

Dragon Fangs' part is the step-`4` edge the frame cost meets there: retail runs one more
pass of the dash clip `14` before clip `17` commits, so Noa faces `3851` where the engine's
`3836`, and the dragon's knockback carries the Theeder `120` units further on the engine's
side. On the recording's steps the return's effect parts are retail's part for part: a
`--retail-parts` recording lists the same hit flashes (`0x801F54B4`) and the column pair
(`0x801F59C8`, `0x801F5B28`) on the same passes, at the same points, levels and program
timers, and a `--prim-calls` recording of the film shows the flash dispatched at
`3072` and `3840` and never at the `4608` it halts on, which is where the port drops it. A
flash `--retail-parts` still lists for two walks past its halt (flag `0x8`, then
`0x2000000`) is not drawn on either. What stays low on `0x20` (`.57` to `.75` over its
pairs `65..113`) is the spark rays the hits throw off the `rand()` stream, whose draws
`--rand-track` does not seat outside a module band. What stays low on the recording's steps is the film's own content: Orb's Heal and
Jewel Beam (the Done band's turn and the opening frames' step), Devil Pump's `0x2E`
(`.892` to `.895`: the far shot at `TR.z 13715`, where retail's dark green shell panel covers
the top of the frame and the engine's stops at a diagonal), Doomsday's `0x51` (`.608` to
`.638`: Cort walks `+5` / `+5` a pass back to `(-117, 698)` after the capture band, the engine's
stands) and the rand stream's sparks (Thunder Punch, Tornado Flame). Two shared content
causes were found this way: the Spirit / Item band's exit framing
([battle-stage-camera](../../subsystems/battle-stage-camera/camera-action-shots.md#the-done-band-0x500x52)) and the
`DAMAGE` cluster's open two battle frames after a cast's hit
([battle-hud](../../subsystems/battle-hud.md)).

Doomsday's arena backdrop is seated on retail's clock. The evolved Cort's stage hue-walks
its flame streaks through a mode-3 cycler on CLUT row `479` (`x = 32`, a `16 x 1` rect
whose op-`0x2C` capture sits inline at `+0xAC`), whose program flips the H and V rates
between `4` and `260` on a loop. `LEGAIA_SEAT_STAGE_CYCLERS` carries, per cycler, the adds,
rates and gate the state holds (`20`, `-32`, gate `762`), the program's place in its loop
(PC `25`, wait `24`, the `0x18` loop saved at `11` with its counter), the inline capture,
and the recording's vsyncs from the state to the cast begin (`93`). The seat lands on the
replay's first armed pass, at the fresh fight's start, and that pass does not integrate the
seated adds again; the part's own program runs on from there, its state is kept once it has
run the `93` vsyncs (the nearer end of the pass that spans them), and the cast begin puts
it back (`StageCyclerTrack`). Without the program's place the replay's program flipped the
rates on its own clock, the adds ran off the triangle and the row stayed `0x8000`: every
Doomsday frame drew the arena black.

Seated so, the walk stands on retail's through the film: the hue the parts probe reads off
retail's part on entering each capture phase (`68`, `68`, `196`, `64`, `224`, `224`, `40`,
`52`, `52`, `36`, `36`, `252` for phases `1` to `12`) and the engine's (`56`, `92`, `188`,
`88`, `192`, `192`, `40`, `36`, `36`, `44`, `44`, `232`) part by about a pass, both holding
still through phase `5` and from phase `8`. The state's row recoloured at its own adds
reproduces the state's VRAM halfword for halfword, so the capture and the kernel are
retail's.

The lead does not land on retail's cast begin, though. The seated cycler runs its `93`
vsyncs on the fresh fight's opening passes, `4` vsyncs each where retail's were `3`, and the
program's rate flips land on pass boundaries: at the cast begin retail's part reads H `176`
(gate `793`) and the engine's `152` (gate `786`). A recording that keeps its RAM at the cast
begin (`LEGAIA_RAM_AT=0`, `ram_<cast>.bin`) carries the cycler as retail's own passes left
it, and the driver seats from that image with no lead (`state_stage_cyclers`); the pass that
puts a lead-free seed back does not integrate it again, since retail's cast-begin rows hold
`176` at vsyncs `93` and `95` and `164` from the next state's first pass. On such a
recording the engine's row stands on retail's from the cast begin (`176`, `164`, `152`).
The seed is kept as seated and goes back after the cast begin's part tick: kept a pass
later, the seat pass's own tick had already drained the program's wait by `56`, and every
rate flip after it fell two passes early, so from about vsync `1400` the walk stood a pass
or two off retail's. Kept so, the row's adds, gate, PC and wait match retail's states at
vsyncs `200` to `1552` pass for pass, and Doomsday reads `.9522` (the lead seat) to `.9845`
on that recording, with `82` to `113` frames identical, none lost. A recording without the
image keeps the lead seat, frame for frame.

The streaks' shape is the arena's scroller's. A mode-4 stage part rolls the streak texture
`(832, 0, 63, 191)` up a row a vsync (`+0xCE = 1` on a period `+0xC4` of `1`, which the
countdown underflows on every pass), and the seeded VRAM rects are the state's instant
while they land on the recording's first row. The probe injects the cast `87` vsyncs into
the state, so retail's texture stood `87` rows on from the rects the engine landed, and its
streaks crossed the frame elsewhere: wider and brighter where the engine's texture rows fell
on the streak bodies. The landing now rolls each seeded rect a live every-pass scroller
animates by the vsyncs from the state to the first row (`LEGAIA_SEAT_VRAM_RECTS_LEAD`,
`vram_scroll::rolled_over`). With both seats Doomsday B6 reads `.990` on retail's steps
(`.961` with the cycler alone, `.965` on the old black arena), `.966` plain (baseline
`.9485`), and B4 `.973` plain (baseline `.9719`).

<a id="a-capture-modules-arm-frames-on-the-states-body-pair"></a>

A capture module's arm frames its shot on the caster's body pair as the state holds it.
`battle_map02_ogre_power_charge_mid_cast` stands in Power Charge's arm 0, and the arm that
opens phase 1 builds its shot's focus on the Ogre's pair `+0x3C` / `+0x40`: `(-801, -681)`
in the state's RAM, stored by the draw callback's pose decode a pass behind the pose. The
replay's decode of its own pose had put the pair on `(-821, -703)`, so the film's focus
walked there where retail's walks to `(-801, -681)`, and the Ogre stood higher and smaller
in the frame through the arm. A `--physical` film now seats every body's pair off the
state's RAM on the gate (`LEGAIA_SEAT_BODY_PAIRS`, `state_body_pairs`); the focus walks
`(-783, -567)`, `(-795, -619)`, `(-801, -671)`, `(-801, -681)` on both sides and the film
reads `.989` on retail's steps where it read `.953`. The two pairs left low are the film's
first, the state's displayed frame against the gate's.

The seat carries the display height `+0x3E` too, which the same decode stores
(`0x8004A430..0x8004A458`). A body a module hid before the state was taken is not drawn, so
it holds the whole trio it last drew with: `battle_vozz_gizam_water_column_mid_cast` stands
after arm 0 hid Noa, her trio frozen on `(988, -200, 443)` while her idle runs on, and arm 2's
cut frames TR y `1200` (`-6 * -200`). The engine holds a skipped body's height with its pair
(`BattleActor::seat_height`); off the live pose the cut read `1224`, and held on the replay's own
hide it read `1170`. Seated, arms 2 to 4 hold retail's TR y to the unit.

The three kind-`5` parts retail spawns on the party at phase `12` (`0x801F5484`, at
`(6, -359, 177)`, `(-291, -324, 50)`, `(296, -402, 195)`) are not missing: the engine spawns
them in its action-FX scenes on the same pass with the same level ramp. The cast-scene part
dump (`parts.csv`) does not list those scenes; `fxparts.csv` does.
