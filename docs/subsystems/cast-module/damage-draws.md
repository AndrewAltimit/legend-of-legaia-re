# Cast modules: hit draws, owners and stat writers

Part of [cast modules](../cast-module.md): the `rand()` draws a cast makes, when staged clips commit, where each hit is applied, and the modules that write stats or cure ailments.

A module runs as a chain of numbered **arms**, and a **pass** is one call of the module, covering a frame step of one to four vsyncs. The **fold** is where the port's battle band applies a cast's damage. Film scores such as `.964` compare the port with a retail recording of the cast; `--retail-steps` runs the port on the recording's frame steps.

<a id="the-draws-a-recording-names"></a>

## Random draws during a cast

A cast shares one `rand()` stream with everything else in the battle. Every frame draws the frame driver's word, and every other draw of a cast comes off the same stream, so a summon's rolls match retail's only while each frame makes retail's draws.

A `--watch 0x80009010` recording logs every store into the seed word with its `ra`: the module's own sites (slot-B addresses), the burning-body emitter (`0x8004A634..0x8004A884`), the effect walker (`0x801DFF6C` / `0x801DFFD4` / `0x801E01D4`) and the frame driver (`0x80046D34`). It is held against the engine's per-tick `rand` column by the LCG distance of each side's next word from the last shared one. The rules below come from those comparisons. Grade `disassembly` + `capture`. The sites that stay open are listed in the [open threads](../../reference/open-rev-eng-threads.md#battle--rendering).

### Pool effects spawned by a tick

Some arms call the `efect.dat` pool spawner `FUN_801DFDF0(id, point, angle)` after their part spawns, and the effect's children draw on the stream from that pass on. The port carries them as `ArmDirection::effects`, staged behind the arm's seats on the same anchor:

| Module | Arm | Effect | Point | Angle |
|---|---|---|---|---|
| 0905 Vera | 9, pass (`0x801F7B9C..0x801F7BA8`) | `0x14` | the restored target's `+0x34` | its heading |
| 0908 Zenoir | 4, pass (`0x801F6FA0..0x801F6FBC`) | `3`, then `0x20` | the seat's grid point | `0` |
| 0911 Orb | 9, pass, behind each live member's ring (`0x801F7A4C..0x801F7A60`) | `0x14` | the member's `+0x34` | its heading less `0x800` |
| 0918 Kemaro | 8, pass (`0x801F773C..0x801F774C`) | `1` | the creature, grounded (`+0x36 = 0`) | `0` |

Zenoir's arm 4 draws `97` words on its pass and `8` a frame after it. With the two spawns the plain `0x86` film holds retail's stream to arm 11 and reads `.964`; without them it leaves the stream at arm 5 and reads `.924` (arm 7, the rays stager arm 1 places at random, `.962` against `.807`). Vera's and Kemaro's films hold retail's words to the end of the cast. Orb's effects are made from `World::orb_arm_writes` on arm 9's own pass.

### Draws by module

- **Theeder** sheds sparks from its creature through arm 5 ([hit tint](damage.md#the-hit-tint-colour-blend-and-impact-selector)): twelve emitter words a frame.
- **Mushura's arm 0** scatters the empty monster seats. For each retail seat `3 + i`, `i` from `ctx[+1]` to `3`, the ground pair takes `rand() % 1025 - 0x200`, `x` first (`0x801F6BC8..0x801F6C58`): six words on a lone-monster fight, ahead of every later deal of the cast.
- **Orb's arm 2** seats its sixteen stars on its own pass (forty words, `0x801F6CDC..0x801F6D70`), not on arm 3's first tick with the flash discs.
- **Iota's arm 3** seats record `0x801F8420`, which calls the stager every frame (three words a call, `0x801F8050..0x801F8100`), and parks it in handle `0x801F8C3C`. Arm 9 halts it only on a held pass that finds the drained countdown at or under `scalar << 6`, and clears the handle (`0x801F790C..0x801F794C`). The presentation decoder would place that kill on the arm's first pass, since a `beq` on the handle stands between the guard and the store, so the port makes it by hand (`World::apply_iota_writes`). The `0x93` film reads `.995` against `.986` (arm 9 `.996` against `.913`) and holds retail's words to the Done band.
- **Juggernaut's row sweeps** fall on the caller's frame. Stager arms 3 and 4 roll the summon damage inside the calling part's step (`0x801F8698` falls into arm 4), so their rolls run with the frame's other stager calls (`World::run_juggernaut_sweeps_now`). The fades and shakes the same calls make stay on the module's tick.
- **Swordie's strike clip** draws at its wrap. PROT 0910's arm 7 stores the solo byte on the clip while it plays (`0x801F7708`), so its first commit draws no track coin and the re-commit at the clip's end does (`0x8004BE18`, `0x8004E2BC`).
- **Meta's puff tail** reads the phase the arm left. It reloads the byte behind the arm's store (`0x801F83C8`), so the pass that leaves arm `0x15` emits nothing.
- **Chaos Flare** sets nobody on fire. Its arm 8 stores the colour word alone (`0x801F7478..0x801F749C`). No capture-class module reads the move-power record's status, so `apply_enemy_move_status` skips them all.
- **Jedo's sparks** are placed at random. Arms 5..7 seat record `0x801F8E20` every pass at `x = rand() % 0x301 - 0x180`, `y = rand() % 0x301 - 0x600`, on the creature's `z + 0x180` (`0x801F6FA0..0x801F7028` and its two copies).

  The arms read that `z` at their head (`0x801F6F94`, `0x801F712C`) and step the creature behind the seat (`0x801F70AC`, `0x801F7220`), so a spark stands on the place the creature is leaving (`ModuleCamState::jedo_spark_z`).

  Arm 7 seats it only while its drained word is `0xA1` or more (`slti v0,v0,0xa1` at `0x801F72A0`, which branches past the spark to the ring shrink). Arm 6's pass leaves the word `0xC0` up, so a `--watch` of the seed reads seven sparks over the arm's 48 passes. Seated on every pass, the spark would draw `81` words more in the arm. The `0x9D` film reads `.981` against `.973` (arm 7 `.979` against `.867`).

### Order within a frame

- A node tick that commits a clip on its seat pass then runs the new clip's script and cues on the same pass (`0x80047BC4..0x80047C38`). Mushura's arm 5 is an example.
- A stager call that opens a record's program runs on the seating frame. Megaton Press's arm 9 emitter calls stager arm 2 as its first op: 72 words on that pass.
- A part a call seats is followed in the walk by the call's later seats. Arm 10's emitter `0x801F8E18` has `0x801F8E60` behind it, so the ring its first walk step calls for takes its own first step on that frame.
- The parts tick ahead of the effect walker. A stager's words come off the stream before the mirror word of each child the draw seeds (`jal 0x801E0080` at `0x80048128`). The port walks the pool first, so `World::tick_summon` deals the walker's words again when a stager drew.
- A monster that Zenoir kills does not sink. The hit stores `+0x225 = 2` on a seat it kills (`0x801F7D98`, `0x801F7FB0`), and the defeat fade tests it ahead of its sink (`0x8005042C..0x80050438`), so the body shatters where it is. A sunk one would drop its puffs below the floor, where they draw nothing.

<a id="a-bare-stage-byte-waits-for-the-clips-end"></a>

## Staged clips and the cut bit

A module changes a creature's clip by storing the clip id in `+0x1DA`. Without the `+0x1DC` bump the store commits at the playing clip's natural end (`FUN_80047430` -> `FUN_8004AD80` at `0x80047B54`), a looping clip's included. With the bump it cuts at once.

The arms that wait on a cursor or on a clip depend on the difference. PROT 0914 stages clip `1` without the bump beside the installer on arm 3, so Gola Gola's fall from the sky (appear clip `0`, 75 keyframes at the installer's rate `2`) carries arms 4 to 7. Committed at once, the fall would never play, and arm 8 would spend its wait on the wrong clip.

`CLIP_GATED_MODULES` lists the modules whose directors carry their bumps (`creature_restage`). PROT 0932 is one: its arms `0xA`, `0xC` and `0xE` bump, `0xD` and `0xF` do not, and it also seats its creature at scale `0x1800` (`0x801F6EF4`). Modules outside the list keep the at-once commit until their stage stores are read the same way, because adding one without its bumps would block the arms that wait on a cut.

<a id="a-cut-bit-over-the-playing-clip-re-commits-it"></a>

### Cutting to the clip already playing

A byte equal to the playing clip, stored with a cut bit, restarts the clip. The anim tick's two cut paths call the commit `FUN_8004AD80` with no compare of the staged byte `+0x1DA` against the playing clip `+0x1D9`: bit 0 of `+0x1DC` at once, bit 1 once the cursor is two frames past the entry's gate frame, both refused only by the entry's `+0x76` lock (`0x800478EC..0x80047A40`).

The commit itself compares the two bytes only to key off a held sustained cue (`0x8004AE54..0x8004AE68`). It re-installs the entry whatever they hold: cursor `0` (`0x8004B064..0x8004B068`), the effect and cue cursors zeroed, the rate decay. Only a byte with neither bit waits for the natural end, which re-commits it too. The port's one commit path for the party, the monsters and the creature seat does the same (`World::commit_staged_battle_anim`); the field's actors run another.

**Bumps left on the seat.** A bump an earlier cast left on a bare seat, and PROT 0915's own bump behind its installer (`0x801F6E64..0x801F6E70`), reach the creature's first tick as that bit over the installer's zeroed byte. The seat pass then ends on cursor `0` with the rate lifted to `4`, as the recordings read. PROT 0928's seat arm bumps the same way behind its rate store (`0x801F7510..0x801F7520`): the commit parks clip `0` on its window, and the `0x9A` recording's creature holds cursor `0` until arm 5's exit clears the park (`0x801F75E0..0x801F75E8`). Without the bump the clip would run through once under the planet and show mid-stride as the creature rose. With it the film reads `.9903` and holds `143` frames identical to retail's.

Over the film sets the rule affects Mushura's seat, three enemy casts (Blazing Slash and the Rogue golem's two) and fifty of the sixty-five strike films, where the strike loop's bit-1 stages over the idle re-commit it. The strike and arts means hold (`.9839`, `.9428`), the Seru set holds `.9717`, the enemy casts move by at most `.001`, and no `battle_` still moves. Grade `disassembly`; the measurements `capture`.

<a id="the-creatures-hp-word-opens-its-last-frames-blend"></a>

## The creature's HP word

A summoned creature carries a non-zero HP word from the pass that seats it, and two parts of the animation code depend on it. The seat installer `FUN_801F19EC` runs the monster seat loader on the creature's record (`jal 0x80054CB0` with `a1 = 4` at `0x801F1D1C`). Index `4` skips the loader's name and boost half (`beq s5,v0,0x80055148`) and falls into its tail, which copies the record's `+0x0C` into the seat's `+0x14C`, `+0x14E` and `+0x172` (`0x8005516C..0x8005517C`). The Seru recordings read `0xC0` on Gimard's, `0x140` on Gizam's, `0x180` on Zenoir's, `0x240` on Freed's and `0x300` on Nighto's from the creature's first row to the end of the cast.

No damage site reads the word. Two tests of the node tick and its draw do:

- **The pose decoder's queued-clip gate** (`FUN_8004998C`, `lhu v0,0x14c(s3)` / `beq v0,zero` at `0x80049AAC..0x80049AB4`). On the playing clip's last keyframe the decode blends toward frame 0 of the clip the queue byte `+0x1DA` names, read off the seat's record through `0x801C9348[slot - 3]` (`+0x4C + id * 4`, the stream at `+0x88`), with the committed entry's `+0x0E` on the Z delta. A stream of another part count blends toward the last frame itself and keeps the Z term (`0x80049B9C`).
- **The natural end's step** (`FUN_80047430`, `lhu v0,0x14c(s2)` at `0x80047A8C`): the body steps along its facing by the entry's `+0x0E` before the commit.

A module's `+0x1DA` store without the bump is therefore visible a pass before it commits: the creature's last frame already blends into the clip queued behind it. Zenoir shows the effect on the camera. Arm 7 cuts to the creature's body pair every pass, and arm 8 walks its shot from the last cut. On clip 1's last pass (cursor `876`) the pair is three quarters of the way to clip 2's first frame, `(254, -2266)`, where the self-blend gives `(253, -2262)`, and the floor differs over the whole frame for the six pairs of arm 8.

The engine keeps no HP on the creature's actor, because a damage site must not find it. The word is separate: `CastFxState::summon_hp_word`, seated beside the node radius from the same record, read through `World::battle_hp_word` by `World::battle_tween_target` and the natural end. The creature's queue byte is whole in `queued_anim`, with or without the bump.

On retail's steps and words the `0x86` film reads `.9984` (arm 8 `.99` and up, the camera equal on every channel), and thirteen more Seru films rise by `.0001` to `.0016` with eleven more frames identical to retail's; none falls. PROT 0964's golem is seated by the same installer, and Rogue Thunder's film reads `.9996`. Grade `disassembly` (the loader call, the two tests) + `capture` (the HP words, the focus, the films).

<a id="a-staged-caster-clip-between-its-stage-and-its-idle"></a>

## The caster's clip in a capture cast

A capture-class body stages its caster's clip once and stores nothing more until its closing store. Three rules of the anim tick decide what the caster does in between:

- **The natural end commits whatever is staged.** `FUN_80047430` zeroes `+0x1DA` only when `+0x1DC` bit 2 is up (`0x80047B30..0x80047B44`), then calls the commit unconditionally (`0x80047B54`). The action SM routes a capture cast past the state that raises bit 2 (`0x2A`'s terminator), so a clip the module staged and left staged restarts from its first keyframe at every end. Ultra Charge stages `7` with the bump in arm 0 and stores nothing until arm 1's pass: `nilboa_koru_pre_ultra_charge`'s recording wraps the clip at cursor `464` three times. Port: `cast_module_ticks::capture_caster_clip_loops`, read by `World::finish_staged_clip`.
- **A park holds until the module clears its budget.** The closing store is a trio, `sb zero,0x21b` / `sh zero,0x176` / `sb zero,0x1da`, on one arm's pass. The park is released, the clip runs on from its window to its natural end, and the idle commits there. The idle byte alone would leave the clip on its park until the band ends.
- **A monster under a zero colour word does not tick** (`0x800474D4..0x800474E0`), so a cut that hides the caster by colour holds it on that keyframe until something shows it again.

| Body | Closing store | What the recording holds |
|---|---|---|
| 0962 `0xA5` Ultra Charge | arm 1's pass, `sb zero,0x1da` with the bump (`0x801F6D14..0x801F6D20`) | clip `7` wrapping through arm 1, cut to idle on the pass |
| 0935 Earthquake | arm 5's pass, the trio (`0x801F7A80..0x801F7A8C`) | clip `9` off its window at `512`, idle from cursor `712` in arm 6 |
| 0936 Hyper Crush | arm 6's pass, the trio (`0x801F78B0..0x801F78B8`) | clip `0x0B` parked on `128` through arms 4 to 6, idle after `272` in arm 7 |
| 0937 Hyper Lightning | the `0xFF` arm, the trio (`0x801F780C..0x801F7814`) | the park to the band's end |
| 0950 `0x5A` Rolling Flare | arm 3's pass, the trio (`0x801F8000..0x801F8008`) | clip `8` parked on `304`, running out through arm 4 |
| 0940 `0x3C` Glare | arm 1 stages the idle without the bump on every pass (`0x801F6D94`); its cut hides the caster (`sw zero,0x4` / `sb 0xFF,0x21c` at `0x801F6EC4..0x801F6EC8`) | Medusa's clip `8` on cursor `1024` through arms 2 and 3, running out in `0x51` |
| 0960 `0x7B` Plasma Strike | arm 16's pass, the trio with the bump (`0x801F8568..0x801F857C`) | the close clip `0x0F` cut to idle on the pass, at cursor `382` |

Glare's arm 1 also hides every party seat but the victim and every monster seat but the caster on each pass, ahead of its gate (`+0x21C = 0xFF`, `+0x04 = 0`, `0x801F6CB8..0x801F6D80`), and its cut shows the victim (`0x20080200`, flag `0`). Zora's rate drops to `4` on the same passes (`0x801F6C90..0x801F6C9C`). Ultra Charge's `0xB5` formation stores rate `4` on both arms (`0x801F6AF4`, `0x801F6C30`). Ports: the bodies' directors (`CaptureSeatWrite::loop_release`, `CaptureCamArm::others_every_pass`).

On the plain seat the enemy films read, with the closing stores against without them, `.987` against `.952` (Glare), `.864` against `.839` (Ultra Charge), `.913` against `.900` (Rolling Flare), `.904` against `.899` (Hyper Crush) and `.990` against `.988` (Van Saryu's Earthquake), with no cue moved. A body whose closing store is not ported keeps the one play and returns to idle. Grade `disassembly` + `capture`.

<a id="the-close-decides-the-done-bands-rates"></a>

### Rates in the Done band

The closing store also decides when the seats return to full speed. Plasma Strike's trio comes with the `+0x1DC` bump, so Lu Delilas is on idle when the band leaves. The action SM's rate restore `FUN_801E93C8` runs only while the acting monster's committed clip carries a zero `+0x87`, and the close clip `0x0F` is a solo clip. Left to play out, it would hold the caster on rate `2` and the victim on `4` through `0x51`, where the recording reads `8` on both from the band's first pass. With the store the film's `0x71` reads `.987` against `.782` and `0x51` `.985` against `.955`.

<a id="what-the-films-still-list"></a>

### Cross Beam's caster

A pass over every enemy film on the recording's own steps compares each seat's clip, cursor (off the idle) and rate with retail's at each pair. It lists no other capture caster on another clip for more than a handful of pairs. The rows of `CAPTURE_CASTER_STAGES` whose clips park on a window never reach a natural end while staged, and Ultra Charge is the one whose clip wraps there.

Cross Beam's caster is on clip `8`, cursor `416`, through `0x71` and `0x50`, although its arm 5 has already shown it and staged idle. Arm 5 shows the Curry Devil (`+0x04 = 0x20080200`) and stages idle with the bump on one pass (`0x801F7238..0x801F7240`), and the bump's commit is the anim tick's (`0x800478EC..0x80047948`); the clip carries no `+0x76` lock. But the tick skips a seat whose render node's colour word is zero (`0x800474D4..0x800474E0`). Arm 2's hide left it zero, and only the body's next deep draw refreshes it.

A `--ghost-trace` recording of `ropeway_curry_devil_pre_cross_beam` holds the staged byte at `0` from vsync `559` and the clip on `416` until `569`, four passes into `0x51`, as the Done band's pan brings the body back into the frame. Its first after-image ghosts are drawn from `565`, and the frames cost `327` to `505` until then and the clamp after.

The port holds a module's caster bump where the skip would: a monster caster whose node word last latched zero keeps the bit (`CastFxState::module_bump_deferred`) until the tick runs, and the tick commits it then. The film's Curry Devil takes idle four ticks into `0x51`, where the recording's takes it six vsyncs in. The body is out of the frame through those passes, so the film's image does not move. Grade `disassembly` + `capture`.

<a id="one-owner-per-hit"></a>

## Where each hit is applied

Each hit of a cast is applied in one place, either by the module's own tick or by the band's fold, and never by both.

**Plasma Strike's flurry.** It lands in the module, not in the hit kernel. A cast clip's hit events run the damage kernel `FUN_801EC3E4` like any swing, but the kernel applies the combo total only once the strike cursor `ctx[+0x15]` is parked at `0xFF`, and during a cast it is not (it reads `0` mid-cast in a captured Plasma Strike). Each hit adds to the victim's combo accumulator `+0x00` and the bar's `+0x10`, and live HP keeps the damage.

A Plasma Strike is two HP writes:

1. 960's arm `0x0C` (`0x801F8098..0x801F80C8`) lands the flurry: `total = victim[+0x00]` clamped to `+0x14C`, `+0x14C -= total`, `+0x00 = 0`.
2. Arm `0x0D` fires the burst: `li a0,0x1C0` / `lbu a1,0x13(ctx)` / `clear a2` / `jal 0x801DD6B4` at `0x801F8160..0x801F816C`, aimed at seat `0`, followed by the shape-A clamp, the `+0x10` accumulate and the HP write (`0x801F818C..0x801F81CC`).

A port that stops 960 short of arm `0x0C` leaves the bar below live HP, and the action SM's `0x51` settle gate (`FUN_801E7250`, a plain `+0x14C` vs `+0x172` compare) never opens.

### Which side applies the hit

Every `jal` to a wrapper in `0903..0966` is one hit. The port
applies each in one place:

- **The fold** is the default. A body the port runs with a neutral wrapper
  return (`None`, `|_| 0`, a zero heal) writes no HP, and the band's generic
  fold rolls the cast with the baked power. That covers the player-Seru and
  summon ticks with one whole-roll hit and every single-target capture body
  except Plasma Strike's burst.
- **The tick** applies the outcome where a body rolls in-tick, and the fold is
  waived:
  - PROT 0927 for a party caster: both stager sweeps (arms 3 and 4,
    `0x801F8758`, leaving 1 HP) and arm 26's hit (`0x801F7E0C`, which can kill)
    take the whole summon roll, so three hits are the cast's damage and the fold
    only banks their XP.
  - The player summons whose hits are scaled rolls, through
    `World::summon_module_roll`: PROT 0908's three sites (`/ 4`, `* 3 / 4`,
    `* 2 / 3`), PROT 0910's four slashes (`/ 4` each) and PROT 0915's two sites
    (`/ 4` each). A fold here would land the whole roll on top. The roll still
    does what the finisher does on any roll (spell XP, spirit gauge, rumble)
    and the XP banks when the fold is waived. A monster's cast of these ids has
    no such roll and keeps the fold.
  - PROT 0927 / 0966's stager sweeps: the fold runs the stager itself,
    `run_cast_module_aoe_for`.
  - The three whole-row tick sweeps (PROT 0938's two and 0965's), waived by
    `tick_body_owns_the_fold` once the phase is past the sweep arm. The waiver
    is keyed on `(entry, body)`, because six images put a body at
    `0x801F69D8` and only 0965's is Doomsday.
  - The three trampoline-arm sweeps (PROT 0941 `0xB9`, 0950 `0xAB`, 0956
    `0x71`), waived by `arm_sweep_arm` past the arm.
  - PROT 0966's arm-11 stager hit and PROT 0960's burst, which raise
    `module_skips_fold`.
  - PROT 0959's eleven wrapper hits, which its director names one by one
    ([above](camera-capture-band-arms.md#prot-0959-megaton-press)) and which waive the fold for the
    whole cast. The waiver holds through the chain arm that opens the fold
    (arm 7, the first with a wrapper site): that arm's own skip computation
    ORs into it rather than replacing it. Replacing it would open the fold on a
    cleared skip and land a generic roll beside the site-0 hit, `141` where a
    retail recording of `nivora_duel_pre_megaton_press` lands `67`
    (`megaton_press_folds_no_generic_roll_beside_its_sites`). Grade
    `capture`.

Whatever rolls the wrapper in-tick must waive the fold on the same branch.
Two module HP writes are not wrapper rolls and need no fold: PROT
0907's kill / confuse branch and PROT 0924's finale `sh zero, 0x14c` at
`0x801F76A0`. The tests
`no_capture_module_lands_its_hit_through_both_the_tick_and_the_fold` and
`no_seru_or_summon_tick_writes_hp_beside_its_fold`
(`crates/engine-core/src/world/tests/cast_band.rs`) drive every choreography
and check the rule.

## Stat-block writers

<a id="the-band-has-eight-stat-block-writers-not-one"></a>

A sweep of all 64 images for `sh` with an immediate in `+0x150..+0x16D` (the
HP / MP / AGL triplet, the five `(working, base)` stat pairs and the
initiative key) finds stores in eight images:

| Image | Routine | What it does to the block |
|---|---|---|
| 0940 `cast_glare_divide` | `0x801F78B8` | the `0xAE` coin flip: `+0x14C` / `+0x150` / `+0x154` / `+0x156` / `+0x158` on one of two exclusive branches of five stores, plus `+0x16C` at `0x801F8064` |
| 0942 `cast_power_up` | `0x801F7D34` | one store: `+0x156` (AGL base) `= record[+0x0E] * 3 / 2` |
| 0943 `cast_curse` | `0x801F6A04` (`0xB5`) | the MP pair `+0x150` / `+0x152` at `0x801F6D08` / `0x801F6D1C`, over `0 .. ctx[+0]` with no liveness guard |
| 0945 `cast_water_column` | `0x801F69F8` (`0xBA`) | arm 2 (`0x801F6DA8..0x801F6E44`): all ten stat halfwords `x + (x >> 2)`, then the same `+0x156` write as 0942 |
| 0954 `cast_fatal_decision` | `0x801F6A58` | halves stat halfwords (`srl 1`, then `bnez` / `addiu +1`: floor of `1`), ORs status bits into `+0x16E` |
| 0955 `cast_white_shield` | six bodies | [below](#the-four-prot-0955-bodies-that-write-no-damage), plus two turn-steal `+0x16C` clears |
| 0925 `summon_spikefish` | `0x801F6A00` | `+0x16C` only, at `0x801F7A70..0x801F7A88` |
| 0956 `cast_water_hazard` | `0x801F69D8` | `+0x16C` only, at `0x801F7098` |

0945's operands are all `lhu` and the shift is `srl`, so a stat near `0xFFFF`
wraps. Both modules raise AGL the same way: `+0x156` takes
`record[+0x0E] * 3 / 2` through `0x801C9348[ctx[+0x13] - 3]`, in PROT 0942 at
`0x801F8060..0x801F8074` and in 0945 at `0x801F6E38..0x801F6E44`. Neither
writes `+0x154`, so the working gauge picks the buff up at the next round
reset. Ports: `cast_module_ticks::power_up_tick`, `all_stats_surge_tick`.

### The four PROT 0955 bodies that write no damage

<a id="the-four-prot-0955-bodies-that-write-no-damage"></a>

| Body | What its working arm writes |
|---|---|
| `0x801F8F0C` White Shield | both halves of both defence pairs (`+0x15C` / `+0x15E`, `+0x160` / `+0x162`) = the caster's **record** base `x 3/2`, read through `0x801C9348[seat - 3]`; idempotent, since the source is the record |
| `0x801F7158` Power Charge | both halves of the ATK pair (`+0x158` / `+0x15A`) `+= x >> 2`, each capped at `999` (`sltiu 0x3E8` at `0x801F74D4`) |
| `0x801F7FA4` Melt Spray | ten halfwords (ATK, UDF, LDF, SPD, INT, working and base), each `x - (x + 9) / 10` |
| `0x801F6A28` Void Accessories | `rand() % 3` picks one of the victim's accessory slots (`record[+0x19B + slot]`); on a second `rand() & 1 == 0` and a non-empty slot it refunds the id to the bag (`FUN_800421D4`), clears the record byte and rebuilds the ability bitfield (`FUN_80042558`) |

Melt Spray's cut is the `0x66666667` reciprocal with `sra 2`: a tenth of
`x + 9` (`0x801F8324..0x801F83E4`, and the base halves from `0x801F8448`), never
more than the stat, so the difference is never negative. Each store is followed
by `bnez ...; addiu v0,v0,1`, which lifts the zero a stat of `0` or `1` lands
on to `1`. This differs from the item buffs' `x * 6/5` clamped to `0xFFFF`
([battle-formulas.md](../battle-formulas.md)). Read as a fifth, the reciprocal would take twice as much and turn a stat of `0` or `1` into `65535`. The capture-camera differential runs the debuff on
the pass arm 3's countdown runs out over random stats and the floor's edge
values, and the two agree. The `battle_map03_acid_slime_melt_spray_mid_cast` state
played forward in PCSX-Redux confirms it: the victim's ten halfwords read ATK `122`,
UDF `190`, LDF `183`, SPD `110` and INT `126` (both halves) through arms 1..3 and
`109`, `171`, `164`, `99` and `113` from the pass arm 3 leaves, a tenth each, where a
fifth would have left ATK at `96`. Grade `disassembly` + `capture`.

### Turn loss

The other two 0955 bodies take the victim's turn.

Kiss of Death's miss arm (`0x801F8CF4..0x801F8D54`) refunds the victim's
queued item when `+0x1DE == 1` and `+0x16C != 0`, clears `+0x1DE`, and only
while `+0x16C` is non-zero clears it and bumps the turn cursor `ctx[+0x1A]`.
Terror Scream's arm 3 (`0x801F7E18..0x801F7E4C`) tests the Item category
alone: it refunds on `+0x1DE == 1`, then clears `+0x1DE` and `+0x16C` and bumps
the cursor whatever the key held, so a victim that has already acted still
advances the cursor. It cannot get a used item back twice: the item band's
exit, state `0x40`, clears the acting member's `+0x1DE` as it stores `0x50`
(`sb zero,0x1de(s3)` at `0x801E4274`), so only an item committed and not yet
used (the item window took the copy out of the bag at commit) is refunded. The
capture-camera differential runs arm 3 on every
category and key, with the refund call `FUN_800421D4` logged. Grade
`disassembly`. Kiss of Death
reaches it only on the odd half of a `FUN_80056798() & 1` coin flip and sets
`+0x16E` bit `0x400` beside it; its even half clears `+0x16E & 0x0F80`,
applies exactly one point of damage and stages the victim's reaction.

## Cure tiers

<a id="where-a-cure-tier-comes-from"></a>

Three ticks switch on a cure tier `1..=4` and `and` a keep-mask into the
target's `+0x16E`: PROT 0905 (Vera) at `0x801F7D68`, 0911 (Orb) at
`0x801F7BE4` and 0919 (Spoon) at `0x801F8168`. The masks are `0xFFFC` /
`0xFF84` / `0xFB84` / `0xFB84`. Tier `4` also doubles the battle AP gauge
`+0x170` under a `0x64` clamp (Vera `0x801F7F24..0x801F7F48`, Orb
`0x801F7E10..0x801F7E3C`, Spoon `0x801F8394..0x801F83C0`), the level-9 heal
doubling first reported by the_rabidsquirel from retail save-state testing
([battle-formulas.md](../battle-formulas.md#the-battle-ap-gauge---every-writer)).
Orb and Spoon skip a dead seat whole, but `+0x16E & 4` skips only their HP
store; the cure ladder still runs on that seat.

The tier comes from the spell's side-effect stager and not from the module. All three read the battle-overlay word
`0x801F6960`, below the slot-B base: the Seru side-effect stager's output
latch. `FUN_801F3D3C` selects an 8-byte record from the
`[element][level band]` table at `0x801F6870`
(`0x801F6870 + ((level - 3) >> 1) * 8 + element * 0x20`, built at
`0x801F4420..0x801F4440`) and stores its first byte there
(`sw v1,0x6960(v0)` at `0x801F4480`). On the light row that byte is the cure
class `1, 2, 3, 4` by magic-level band. On the six damaging rows it is a
percent `5 / 10 / 15 / 20`, which matches none of the four arms, so a
non-light summon cures nothing with no second test. Below magic level `3` the
stager returns before staging, the latch holds `0`, and each module's own
`sltiu v0,v0,0x3` skips the ladder too. The table is on
[`battle-formulas.md`](../battle-formulas.md#seru-magic-side-effects---the-element-debuffs-fun_801f3d3c--the-finisher-switch).

Parser: [`legaia_game_tables::seru_side_effect`](../../../crates/game-tables/src/seru_side_effect.rs).
Masks and constants are in `seru_magic_ticks`; the latch is
`BattleActionCtx::follow_up_pending`, and `World::cure_selector` feeds the
ported ticks.
