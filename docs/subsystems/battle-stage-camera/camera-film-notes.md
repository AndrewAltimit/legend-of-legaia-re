# Battle camera: films against retail

Part of [battle stage and camera](../battle-stage-camera.md). Case notes: how far the port's battle camera is from retail's in each film set, and the casts that had a cause of their own.

On retail's own frame steps and `rand()` words the camera matches to well under a pixel. On a plain run, which uses the port's own pricing, it differs because the fight runs at a different pace, so what is left belongs to the [frame step](frame-cost-fight-offset.md).

## Error by film set

Every battle film is scored on its pixels, and a camera that is a few pixels off moves all of them. The table gives the mean sustained error in pixels for each film set (`cast-sequence.py --camera-only`, which compares cameras without scoring frames once the drive seat is settled, and `cast-camera-rank.py`). Grade `capture`.

| Film set | Films | Plain run | Retail's steps and words |
|---|---|---|---|
| Strikes | `170` | `0.29` | `0.000` |
| Arts | `71` | `1.7` | `0.011` |
| Enemy casts | `163` | `2.6` | `0.001` |
| Seru | `29` | `18` | `0.000` |

Where the worst films part, the engine holds retail's pose of the pass before or after, to the unit (the `0x6E` chase of `kor_shade_pre_fatal_decision`). What decides the pass is the frame step ([hit frames of heavy fights](frame-cost-gpu.md#a-heavy-fights-hit-frames)) and, in the harness, where a film opens. The player summons, filmed per arm on retail's steps, hold no sustained error over `5` px, and what is left there is the exit band's pass a vsync apart ([the image table](../../tooling/cast-sequence-oracle/image-table.md#a-plain-films-low-arm-can-be-the-recordings)).

## Plain runs

The largest errors on smaller sets of plain films: over `65` strikes the mean is `0.24` px, with every film under `1.5` but `retona_king_frog_strike` (`2.9`) and `jou_nova_v3_strike` (`2.4`). Over `22` arts films it is `0.74`, with two over `1`: Dragon Fangs' super open (`7.3`) and Heaven's Drop at `h6` (`4.9`). Both part late in a string, where the step sets the pace.

A film at the top of a plain list has one of three causes. Grade `capture`.

| Cause | Example |
|---|---|
| A fast orbit turns one pass into a large angle. | `s8B`'s arm 16 turns about `1250` units a pass. The port leaves step `3` a pass before retail at its `216`th vsync, and the rest of the cast stands `1254` units round (`330` px). |
| A `rand()` word deals another cast. | `retockin`'s Evil Shadow kills its victim on the port's stream (arm 11), where retail's survives (arm 12). `s8D`'s arm 12 parts on equal steps; its run on retail's words holds `0.25` px. |
| The port's price and retail's are on opposite sides of a step threshold. | Of ten such first partings, the grounded table is on retail's side on eight: Biron Rage (`539` against the line's `509`), Power Slash, Fire Tackle, Neo Static Raising, Swordie's, Neo Grude's and Mush Mush's strikes, and Theeder's Thunderbolt. It misses King Frog's strike (`721` for `719`) and Zenoir's Fire Claw. |

A heal's clip is a separate case. Retail's frames under the funnel's clip take `8` and `9` vsyncs on a full party and `5` and `6` on the lightest; the port's polled price gives `6` and `7`. The clamp ends within four vsyncs of retail's on both, but the port's cast is `11` to `43` vsyncs further on, so its `0x40` runs step `4` where retail's has fallen to `3`. Grade `capture`.

## Framing order inside the cast modules

On films run with retail's steps and words, the strikes (`108` films) read `0.000` px and the arts (`53`) `0.007`. The errors that remained were in the casts, and each came from the order in which a cast module frames and moves. The order retail uses, read from the modules' disassembly:

- PROT 0941's Steal calls case 6 before each arm turns the thief, so a pass frames the heading the pass before left. Its `0xFF` arm frames nothing ([its notes](../cast-module/routine-catalogue-bodies.md#fourteen-trampoline-arm-bodies)).
- A pass whose last gate returns `0` spends its drift for the whole pass, in the capture band's `0x70` and the summon band's `0x36` (Glare, Dark Typhoon, Big Wave, Lapis Wave, Iota).
- PROT 0917's climb gates on the TR y global, which the walker that lands arm 0's cut has already reset.
- PROT 0903's `0xFF` arm frames case 8 once more.
- Spoon's arm 6 and Nighto's arm 5 build their passing tween over the whole pass's drift.

Framing in that order alone took the enemy casts (`163`) from `0.019` px to `0.011` and the Seru (`29`) from `0.129` to `0.027`. The causes in the next table bring the enemy casts to the `0.001` of the first table. The score on retail's steps and words rises by up to `.052` (`retona_hells_rat_steal` `.999`) and falls on no film. Grade `disassembly` + `capture`.

Three more casts had a cause of their own:

| Cast | Cause | Result |
|---|---|---|
| `s9F`, PROT 0933 arm `0xC` | The row height is read on the pass that cuts to the row, and the port read it a tick late. Details below. | Camera equal on every vsync (`291` rows off before) |
| Fatal Decision, PROT 0954 arm 11 | The arm stages the victim's reaction and frames it before the victim's anim tick commits the clip, so case 8 reads an idle victim ([its notes](../cast-module/notes-enemy-casts-late.md#prot-0954-fatal-decision)). A `--watch` recording holds the victim's `+0x1D9` at `0` through the arm's pass. The port committed the clip at once and framed over the flinch (TR y target `745` for retail's `640`). | `jou_nightmare_forced_fatal_decision` `0.00` px from `1.73` (strict `.9999`) |
| `s84`, Gizam's release ([its notes](../cast-module/notes-seru.md#prot-0906-gizam)) | The first arm-6 pass was priced under arm 5's key and ran step `4` for retail's `3`. The counter drifted one unit over, and the Done band's case-6 tween stepped `136` a frame for `135`. | Every camera row equal |

Grade `disassembly` + `capture`.

PROT 0933's arm `0xC` reads the row between the gate and the cut. The loop sums `-(+0x3E)` over the living monsters (`lh v0,0x3e(v0)` at `0x801F7CC4`, `subu s3,s3,v0` at `0x801F7CD0`), shifts the sum by two and divides it by their count (`0x801F7D50..0x801F7D7C`). It stores the quotient straight into the cut's TR y (`sh v1,0x2a(sp)` in the delay slot of `jal 0x801D829C` at `0x801F7DA0`). PROT 0931's arm 26 has the same shape (`0x801F80C8..0x801F812C`).

The port kept the mean in the arm's writes, behind the director, so the cut framed the row a tick behind: `-1043` where the arm's pass holds `-1044`, TR y `4172` for retail's `4176`. Writing it ahead of the director on those two arms makes `s9F` and `s9D` equal retail's. The recording ends at vsync `3297`, before the cut, so neither film's pixels move (`.9984`, `.9976`). Grade `disassembly` + `capture`.

## Drive seek seat

`s86`'s camera now equals retail's on every one of its `1374` rows. The Seru set, run on retail's steps and words (`cast-sequence.py --retail-steps --rand-track --camera-only` over `scripts/ci/film-sets/seru.txt`), reads `0.000` px over `29` films, and no row of any film holds a sustained error. Grade `capture`.

A film's drive seek seat is part of its seat. The seat is read off the frame report ([the drive seek time](../../tooling/cast-sequence-oracle/seru-set.md#drive-seek-time)), and a camera-only run on a fresh directory once skipped that and ran every film on the default `2`. Three recordings settle on `4`, and on `2` they lost a pass to the drive: `s9C`'s arm 3 ran one step-`3` pass where retail runs two, and TR y stood a pass behind (`1551` against `1602`) through arm 4 (`16.7` px); `s8C`'s arm 4 read `1.8` px and `s9A`'s arm 7 `0.9`. The port's arm is not the cause: on seat `4` each of the three is equal on every row, as are the earlier waves' strict films of `s9C`, which settle the seat. The camera-only driver now scores frames until the seat is settled. Grade `capture`.

## Explanations ruled out

A single ratio for the heal clip's polled frames. At `3.4` (`LEGAIA_BATTLE_MODULE_LINE_RATIO=3400`) Orb's heal on the ropeway gains `.021` and Spoon's in `bubu2` loses `.012`. Grade `capture`.


