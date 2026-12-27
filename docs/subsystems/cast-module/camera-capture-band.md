# Cast modules: the capture-band camera

Part of [cast modules](../cast-module.md): how state `0x70` hands the camera to a capture-class module, the framings of each body, and notes on row sweeps, pool flushes and single casts.

A body runs as a chain of numbered **arms**, each a gate on a countdown word plus the writes it makes. A **pass** is one call of the body, covering a frame step of one to four vsyncs, and `s = scalar * delta` is the pass's product of the module's scalar and the frame step. Film scores such as `.944` compare the port with a retail recording of the cast; `--retail-steps` runs the port on the recording's frame steps.

## Camera in state `0x70`

<a id="a-capture-class-module-owns-the-camera-in-0x70"></a>

State `0x70` runs the module through `FUN_801F2160` and leaves for `0x71` when that returns zero (`0x801E50C8..0x801E50E8`). The camera holds the pose `0x6F`'s last case-6 pass left and moves only where the module moves it. Port: `cast_module_camera::capture_camera_director`, keyed on `(entry, body)`.

**Yaw on exit.** The finishing arm stores the yaw base `ctx[+0x6DA] = 0x780`, and the port applies it as the module finishes (`capture_exit_yaw_base`, which lists the bodies and their store sites). The action SM advances the counter once a pass ahead of its state switch (`0x801E29E4..0x801E2A24`), so a store made inside `0x70`'s arm is not drifted on that pass: `0x71` reads `0x780` and the first Done pass `0x784` (`cort_evolved_card_pre_doomsday`). Stored ahead of the pass's drift, the yaw would be one step on, and Doomsday's `0x50` / `0x51` camera would run three to six units of yaw off retail's (`0x51` `.943` against `.809`; `BattleCamera::set_action_yaw_base_after_drift`).

**Style on exit.** `0x70` stores style `1` each pass, and the finishing arm's `sb zero,0xd` clears it. The Done band's case 6 then frames from the default side and not from the opposite one (`rugi_rogue__rogue_flame`'s `0x71` and `0x51` track retail's yaw to three units). The bodies without that store keep the half turn (`capture_exit_clears_style`).

## Framings by body

The table lists each body's shots and drifts, and the countdown word that times its arms. Bodies with longer notes link to them.

| Body | Shots and drifts | Countdown |
|---|---|---|
| 0940 `0xAC` Mystic Shield, `0x801F7240` | arm 0's shot behind the caster (pitch `0x200`, TR `(0, -0x100, 0x400)`, `0x40` frames); drifts on arms 2, 4, 5, 6 | `0x801F864C` gates arms 1..7: seeded `scalar * 0x60`, re-armed `scalar << 8` / `<< 6` / `* 0xC0`. `cort_mystic_shield_mid_cast` sits in arm 1 with `496` left, 34 vsyncs into the shot |
| 0944 `0x37` Guilty Cross, `0x801F6A04` | arm 0's `0x20`-frame shot behind the caster (TR `(0, 0x600, 0x800)`), arm 2's cut to the victim (pitch `0x100`, TR `(0, 0x400, 0xA00)`), arm 4's cut back; TR z drift on arms 1 / 2 / 5 (`+4`) and 3 (`+32`); arm 3 drops the cross arm 2 parked at `0x801F836C` (`+0x16 += step << 8` once the word is at or under `scalar << 4`, `-0x200` as it passes) | `0x801F8360` gates arms 1..5 |
| 0962 `0xA5` Ultra Charge, `0x801F69D8` | arm 0's `0xC`-frame shot behind the caster (TR y `0xC00` when the formation's first monster is `0xB5`, `0x240` otherwise; TR z `0xC00`); arm 1's TR z drift of `scalar * delta` | `0x801F89AC`, seeded `scalar * 0x180`. The body has no other port, so the director steps the phase (`0 -> 1 -> 0xFF`) |
| 0961 `0xA1` / `0xB4` Dead End Crisis / Final Crisis, `0x801F69D8` | four `a3 = 1` cuts on the caster at depth `ctx[+0x6D0]`: arm 0 behind it (TR y `0x800` in formation `0xB5`, `0x200` otherwise), arm 1's low cut, arm 2's pull-out (`depth + 0x400` in `0xB5`), arm 5's return (TR y `0x800`); drifts below; in `0xB5` the caster's rate `+0x21D = 3` beside the clip `6` arm 1 stages (`0x801F6D5C`) and on every arm-2 pass (`0x801F6ED4`) | `0x801F82E4`; the phase chain is ported (`DEAD_END_CRISIS_CHAIN`), so the director runs the countdown table and leaves the phase alone |
| 0938 `0xB7` Mystic Circle, `0x801F69EC` | arm 0's cut behind the caster (pitch `-0x40`, TR `(0, 0x600, 0x600)`), arm 2's cut to the front (pitch `0x180`, TR `(0, 0x600, 0xC00)`); drifts on arms 1 / 2 (TR z `+4`, TR y `-1` a vsync) and 3 (`+96`, `-29`); the caster's rate `+0x21D = 4` beside the clip `7` arm 1 stages (`0x801F6CD8`) and on every arm-2 pass (`0x801F6D9C`) | `0x801F8040`, **absolute**, not scalar-scaled: `0x800`, drained `8 * delta` |
| 0938 `0x4E` Chaos Breath, `0x801F726C` | arm 0's `0x100`-frame shot on the caster (pitch `-0x40`, TR `(0, depth / 3, depth / 2)`, the caster turned on the row's centroid), arm 1's `0x100`-frame pull-out (pitch `0x40`, TR `(0, depth / 2, 3 * depth)`); records `0x801F7BC8` at the model scale and `0x801F7C40` ahead; every arm-1 pass pulls the party row in `2 * step` | `0x801F8040`, the `CHAOS_BREATH` table |
| 0950 `0xAB` Shadow Break, `0x801F6A24` | arm 0's `0xC`-frame shot, the party hidden through arms 1 and 2 and shown on 2's pass, `0x20`-frame cut (pitch `0x180`, TR `(0, -0x200, 0x600)`) and three one-frame cuts on the caster (arms 4, 6, 7); each arm's TR z, TR y, pitch and yaw drift ahead of its gate; arm 2's blades, arm 8's rise, arm 9's fall with its blade halt, arm 10's burst and a thirteen-point ring of three records; arm 11 sets the fade of the whole part pool | `ROLLING_FLARE_SWEEP` table |
| 0946 Call Wave `0x55` / Big Wave `0x56`, `0x801F69FC` (`SINGLE_BODY`) | below | `0x801F7F20`; the director steps the phase and finishes the module at arm 8 |
| 0953 Terio Punch, `0x801F69FC` (`SINGLE_BODY`) | below | - |
| 0957 `0x77` Thunder Storm, `0x801F6A14` | [below](#prot-0957-thunder-storm) | `0x801FA278`, seeded `0x600`, drained `8 * delta`; the director steps the phase |
| 0944 `0x53` Curse All, `0x801F7470` | arm 0's `0x20`-frame shot on the caster (TR `(0, 0x400, ctx[+0x6D0] / 3)`), arm 1's `0x80`-frame pull to TR z `ctx[+0x6D0]`, arm 2's cut on the row's `FUN_801DCEAC` centroid (TR `(0, 0x500, 2 * extent)`), arm 3's `0x60`-frame pull to `3 * extent` | `0x801F8360`, seeded `scalar << 5`; PROT 0944's per-arm record tables and pool flushes are Guilty Cross's ([below](#curse-all-keeps-its-rings)), and this body seats `0x801F7FD0` and `0x801F8038` itself |
| 0941 `0x51` Steal, `0x801F730C` | case 6 on the caster through every arm; no `FUN_801D829C` | `0x801F83EC`, seeded `scalar << 5`; arm 1 holds on `FUN_8004E2F0` instead |
| 0955 `0x73` Void Accessories, `0x801F6A28` | arm 0's `0xC`-frame shot on the caster, arm 1's `0xA0`-frame pull (pitch `-0xA0`, TR `(0, 0x740, ctx[+0x6D0] / 3)`), arm 2's cut on the victim (TR `(0, 0x300, 0x600)`), TR z `+scalar` through arms 3 and 4 | `0x801F9D28`, seeded `scalar * 12` |
| 0960 `0x7B` Plasma Strike, `0x801F74E4` | [below](camera-capture-band-arms.md#prot-0960-plasma-strike) | `0x801F8E50`, seeded `scalar * 12`; arms 5, 6 and `0xD` gate on the caster's clip instead, arms 7..`0xF` re-arm by storing |
| 0958 `0x79` Blazing Slash, `0x801F6DD8` | [below](camera-capture-band-arms.md#prot-0958-blazing-slash) | `0x801F93B8`, seeded `scalar * 12` and re-armed by adding; arm 24 holds on the victim's knockdown clip instead. The phase port (`blazing_slash_tick`) keeps the phase, so the director carries the countdown |
| 0959 `0x7A` Megaton Press, `0x801F69F0` | [below](camera-capture-band-arms.md#prot-0959-megaton-press) | `0x801F9624`, seeded `scalar * 12`; the phase chain is ported (`MEGATON_PRESS_CHAIN`), so the director runs the countdown table and leaves the phase alone |
| 0962 `0xA2` / `0xA3` / `0xA4` Blade Breath / Thunder Needle / Gigaton Press | [below](camera-capture-band-arms.md#prot-0962-koru-charge-bodies) | none: each strike waits on the caster's node cursor, each tail on the cursor or the victim's settle |
| 0965 `0xB6` Doomsday, `0x801F69D8` | [below](camera-capture-band-arms.md#prot-0965-doomsday) | `0x801F8370`, counted in **vsyncs** (drained by the bare frame step), seeded `0x20`; arm `0x0C` then waits on the target row's settle |
| 0960 `0xA6` Neo Star Slash, `0x801F69D8` | [below](camera-capture-band-arms.md#prot-0960-neo-star-slash) | `0x801F8E50`, seeded `scalar << 5`; the chain (`NEO_STAR_SLASH_CHAIN`) carries the phase, so the director carries the countdown |
| 0955 `0x6E` Kiss of Death, `0x801F86A4` | arm 0's `0xC`-frame shot on the caster (pitch `-0x20`, TR `(0, 0x400, ctx[+0x6D0] / 3)`), arm 1's `0xA0`-frame pull-in (pitch `0x80`, TR z `ctx[+0x6D0] / 2`), arm 3's cut on the victim after turning it to the caster (TR `(0, 0x500, 0x600)`); TR z drift `scalar * delta` on arms 4 and 5 | `0x801F9D28`, seeded `scalar * 12`, re-armed `<< 7` / `<< 5` / `<< 7` / `<< 7`; the body's chain is ported (`kiss_of_death_tick`), so the director carries the countdown, the records and the tints ([PROT 0955 (Kiss of Death)](notes-enemy-casts.md#prot-0955-kiss-of-death)) |
| 0942 `0xAA` Dark Typhoon, `0x801F69F4` | arm 0's `0xC`-frame shot on the caster (TR `(0, 0x500, 0x600)`), arm 1's cut (pitch `0x40`, yaw `0x900 - facing`, TR `(-0xC0, 0x900, 0x200)`), arm 2's cut (pitch `0xC0`, TR `(0, 0x600, 0x400)`); drifts on every arm past 0 and the vortex records ([below](#prot-0942-dark-typhoon)) | `0x801F88B4`, seeded `scalar * 0x180`; the chain is ported (`POWER_UP_AA_CHAIN`), so the director carries the countdown |
| 0936 `0x4B` Hyper Crush, `0x801F69D8` (`SINGLE_BODY`) | arm 0's `0x40`-frame shot (pitch `-0x40`, TR `(-0x100, 0x500, 0x400)`); arm 1 re-issues a `0x40`-frame shot every pass off the module word; arm 2's cut (pitch `0xC0`, yaw `0xF00 - facing`, TR `(0x800, 0x500, 0x800)`); arm 4's TR y shake (`0x580` odd passes, `0x500` even); arm 5's cut on the point ahead of the caster; TR z drifts `4s` / `2s` / `s` on arms 6..8; arms 5 and 6 draw sixteen streak ribbons (trail `4`) round the arm-3 point off the ring word `0x801F8178` | `0x801F8174`; the chain carries the phase. Arm 4 leaves on its sixth pass (`0x801F817C`), which the director holds; arms 1 and 3 seat three and eight records on points `(104, 88)` and `(449, 134)` off the caster's facing |
| 0937 `0x4C` Hyper Lightning, `0x801F69D8` (`SINGLE_BODY`) | arms 0 and 1 are Hyper Crush's on their own three records; arm 2's cut (pitch `-0x20`, yaw `0x900 - facing`, TR `(0x1C0, 0x480, 0x800)`, `0x20` frames) with the party hidden and six records `600` ahead of the caster at height `-0x166`; arm 4's five more; arm 5 turns the victim to the caster and cuts on it (yaw `0xA80 - facing`, TR `(0, 0x480, 0x500)`), shows it, hides the caster and seats two records on it; TR z `+4s` on arms 4 / 5, `+s` on arm 6; arm 7 pushes TR z `+s` until its first hit, then re-cuts every pass to the victim (TR `(0, 0x480, 0x800)`), each hit flashing it; `0xFF` shows the caster again | `0x801F8090`; the chain (`HYPER_LIGHTNING_CHAIN`) carries the phase |
| 0956 `0x75` Paralyzing Wave, `0x801F69D8` | arm 0's cut on the caster's display pair (TR `(0, 0x280, ctx[+0x6D0] / 2)`), every seat hidden but the caster, four records on the shot; arm 1's cut on the victim (TR `(0, 0x380, 0x600)`), the victim shown and the caster hidden, three records after the pool flush; TR z `+s / 2` on arms 1..3; arm 3 raises the pooled parts' level to `0x1000`, which ends the cast, and its leaving pass still drains the countdown by its whole step (`0x801F7148..0x801F71B0`) | `0x801F86A0`, seeded `scalar << 8`; the chain (`WATER_HAZARD_75_CHAIN`) carries the phase |
| 0955 `0x60` White Shield, `0x801F8F0C` | three shots behind the caster on its live pair, TR y `0x400`: arm 0's `0xC`-frame shot (pitch `-0x20`, TR z `ctx[+0x6D0] / 2`), arm 1's `0x100`-frame pull (pitch `0x80`, TR z `ctx[+0x6D0]`), arm 2's `0x40`-frame level-off (pitch `0`); arm 3 is the buff | `0x801F9D28`, seeded `scalar * 12`, re-armed `<< 8` / `* 0x60`; the chain is ported (`white_shield_tick`), so the director carries the countdown and its hold. `battle_bubu2_spoon_white_shield_mid_cast` holds arm 0's table with `96` left |
| 0945 `0xBA` Jugger Power, `0x801F69F8` | arm 0's cut far down the stage (pitch `0x80`, yaw `-0x80`, TR `(0, 0x1800, 0x4000)`, focus `(0, 0, -0x1D00)`), three records at `(0, 0, 0x1D00)`, every party seat and the caster hidden; yaw `+2` and TR z `+16` a vsync through arm 1, `+8` through arm 2; arm 1's cut on the caster (TR `(0, 0x400, 0x800)`), which it shows with three records and the message bar. [Below](#prot-0945-jugger-power) | `0x801F7E5C` (Water Column's word), stored `scalar << 7`, `<< 7`, `<< 6`, not added |

<a id="curse-all-keeps-its-rings"></a>

## Pool flushes by body

A pool flush (`jal 0x80050E74`) ends every pooled effect part, and it belongs to one body of a cell, not to the whole cell. The port keys each on the action (`capture_arm_flushes_pool_for`).

| Cell | Bodies that flush | Bodies that do not |
|---|---|---|
| PROT 0944 | Guilty Cross `0x801F6A04`, arms 2 and 4 (`0x801F6E50`, `0x801F7268`) | Curse All `0x801F7470` |
| PROT 0938 | Mystic Circle `0x801F69EC`, arms 2 to 4 (`0x801F6DE4`, `0x801F6FA4`, `0x801F7220`); arm 4's ends the circle's rings with the cast | Chaos Breath `0x801F726C` |
| PROT 0943 | the `0xB5` body, arm 2 | Curse `0x801F6EF4` |
| PROT 0940 | | the `0x50` / `0xAE` body `0x801F78B8` |
| PROT 0962 | Blade Breath and Thunder Needle on arm 3; Gigaton Press on arm 3 and on arm 4's leaving pass (`0x801F70F8`, `0x801F745C`); Ultra Charge on arm 1's leaving pass (`0x801F6CB8`) | |

Curse All shows the effect. The purple rings that arm 1's record `0x801F7FD0` keeps emitting run on through arm 3 and into arm 4 beside arm 3's record: a `--retail-parts` recording of `battle_kor_dead_bone_curse_all_mid_cast` holds the ring children cycling level `0x1000` to `0x400` through both arms. The film reads arm 3 `1.000` and arm 4 `.994`, against `.843` and `.868` with the rings flushed. For Chaos Breath, `dohaty_dohati_chaos_breath` arm 3 reads `.920` against `.898`. Grade `disassembly` + `capture`.

<a id="what-a-row-sweep-turns"></a>

<a id="a-row-sweep-turns-the-seats-it-strikes"></a>

## Struck seats' facing

Nine capture modules turn each party seat their hit loop damages away from the source of the blast. The store sits behind the same HP and Stone tests: `FUN_80019B28` from
the source to the seat, `+ 0x800`, into `+0x46`. The source is the caster's live pair,
except in Stone Circle (PROT 0941, `0x801F7034`) and Genocidal Cannon (PROT 0963,
`0x801F7CDC`), which blast outward from the battle's origin. The knockdown's root motion runs along the heading, so the store decides where the seat lands and which way it faces when it gets up. The store sites are the table on `capture_sweep_turn`; the port is
`World::turn_swept_seats`. Grade `disassembly`, with `capture` on the Stone Circle, Shadow
Break and Neo Star Slash films.

<a id="capture-drift-ahead-of-the-gate"></a>

<a id="the-drift-is-ahead-of-the-gate-the-shot-behind-it"></a>

## Order of drift and shot

Every capture body whose arm does both drifts the camera ahead of the gate and builds its shot behind it. The band runs that order for all of them, so no director states it. A cut therefore lands on its own endpoint. Drifted after the cut, each of Final Crisis's shots would be one vsync of drift past retail's (pitch `+1`, TR z `+8`), about fifty pixels on a party body close to the camera: `cort_evolved_card_pre_doomsday` `0xB4` (`--retail-steps`)
reads arm 3 `1.000` against `.975`. Grade `disassembly` + `capture`.

<a id="final-crisis-first-ring-pair"></a>

<a id="final-crisiss-first-ring-pair-moves-on-the-pass-it-is-seated"></a>

## Final Crisis's first ring pair

The first ring pair of PROT 0961 moves on the pass it is seated. Arm 3 seats eleven records (to `0x801F728C`) and then spawns two screen fades (`jal 0x80024E80` at
`0x801F72D8` and `0x801F7320`). The fades link behind the last record, so the ring pair
that record seats from its first step is reached on the same walk
(`capture_arm_fades_behind`, `SummonScene::tail_followed`). Grade `disassembly` + `capture`.

<a id="split-names-and-records"></a>

<a id="the-splits-names"></a>

## Names after a split

PROT 0940's `0x50` / `0xAE` body (Divide and Clone) splits a monster in two. It seats no effect records. Divide
runs the seat installer `FUN_80054CB0` with `ctx[+7]` raised, which leaves the earlier
seat's name alone (`bne v0,zero` at `0x800550BC`): a lone slime keeps its plain name and
the newcomer takes ` B`. Clone then cuts the newcomer's name at the caster's length
(`0x801F80FC..0x801F8120`), so both halves read the same. Nothing writes the new seat's
tint weight `+0x0C`, so its white colour word tints nothing. Port: `SplitName`,
`actor_names::seat_letters`. Grade `disassembly` + `capture`.

## Notes by cast

<a id="prot-0945-jugger-power"></a>

### 0945 Jugger Power (`0xBA`)

Van Saryu's self-buff (`cast_module_camera::jugger_power_camera`) shares Water Column's image and its countdown word. It deals no damage. The body's `jal` set is the head cue, the framing builder, the two spawn wrappers, the pool flush and the message bar (`0x800774AC = 0x801F7E44`, `FUN_801D8DE8(0x5B, 0)`), so the band folds nothing for it. Nothing in the body shows the party again.

A `--monster-pick` film from `battle_jagaroom_van_saryu_strike` reads arms 1, 2 and 3 at `128`, `128` and `64` game frames, the gates' own dwells, and the whole film `.976`, cues `1.000` (`.331` with one pass an arm). Grade `disassembly` + `capture`.

<a id="prot-0942-dark-typhoon"></a>

### 0942 Dark Typhoon (`0xAA`)

Zora turns yellow, opens a vortex and swings the party round.

**Drifts.**

| Arm | Drift |
|---:|---|
| 1 | TR z `+s` |
| 2 | TR z `+s`, TR x `+s/4`, TR y `-s`, yaw `-s/2`, pitch `-s/8` |
| 3 | TR z `+12s`, TR y `-2s` |
| 4 | TR z `-s/2`, TR y `+s/8` |
| 5 | TR z `-s/2`, TR y `-s/4` |
| 6 | TR z `-6s`, TR y `+s` |

**Vortex.** Arm 0 seats it on the shot's trios: three records straight through `FUN_80021B04` at `0xA00` / `0x400` / `0x1000` and four through the pool. Arms 1..3 walk the vortex's `+0x14` / `+0x16`. Arm 3's leaving pass recolours it to `0x8060C0` in both packed colours and shifts its spin `+0x84` left by two (`0x801F7300..0x801F7338`), and arm 4's sets its depth-cue rate `+0x90 = 0x200`. Arm 6 halts it. Arm 6's pool flush sits past the countdown's `bgtz` (`0x801F7C20`), so the arm-4 ring's columns stay through the closing pull-out.

**Caster** (`dark_typhoon_camera`). Arm 0 puts the caster on tint state `9`, the yellow (`+0x21C`, `0x801F6B54`), at rate `4`, and writes a loop window into its clip-9 action entry, `*(record + 0x70)` `+0x84..+0x86` = `FF 0D 0E` (`0x801F6C08..0x801F6C98`), so the clip parks on frames 13..14 through arm 1. Arm 1's leaving pass releases the park (`+0x21B` / `+0x176` zeroed) at rate `2`, arm 4's clears the tint after its ring, and arm 6 writes the window back to zeros.

Arm 3's leaving pass zeroes the caster's committed-clip ring `+0x1FB..+0x21A` (`0x801F734C..0x801F7360`), so his after-images end there: the later clip restamps the ring with ids that fail the ghost gate.

With these stores Zora reads yellow and the vortex pink-white on `battle_taiku_zora_dark_typhoon_mid_cast`, as on retail's film; without them they would be dark and blue.
**Party swirl** (`World::dark_typhoon_party_swirl`).

1. Arm 2's leaving pass copies each party seat's plane pair into `0x801F88C4 + 8 * seat`. Arm 3's clears the pull `0x801F88B8` and the spin `0x801F88BC`.
2. Every arm-4 pass grows the pull by `2 * delta` and the spin by the pull (`0x801F7488..0x801F76AC`). Each seat with HP is placed at the bearing from its mark to the caster (`FUN_80019B28`) turned by the spin, at the mark's sin / cos weighted reach less half the pull, with its facing turned by twice the pull and its height lowered by half of it. The reach goes no nearer than `0x200`; a mark already inside `0x200` keeps its reach (`0x801F7578`).
3. Arm 5 lets each seat back down by `scalar * delta` a pass, and its leaving pass puts them on the floor.

The loop runs ahead of the arm's countdown and its hit sweep (`0x801F7710..0x801F7830`), so the engine runs the swirl before the fold. On the pass that lands the hit, a seat it downs is still pulled once more, and each seat the sweep strikes (HP, no Stone) turns its back to the caster from where the pull left it (`FUN_80019B28(caster, seat) + 0x800` at `0x801F77D8`). After the fold, the swirl would leave a downed member one spin step short and every struck member on the swirl's heading.

The pull grows once a pass by the whole `2 * delta` (the frame step `0x1F800393`, `sll 1` at `0x801F7458`) and the spin by the grown pull once. The engine therefore runs the loop on the tick that opens a pass, at the pass's step, and holds the pose through the pass's other ticks. On each one-vsync tick the spin would take the pull `delta` times over. The kernel differential would differ from retail on every pass at step `2` to `4`, and on `battle_taiku_zora_dark_typhoon_mid_cast` the party would swing well past retail's bearings and fall elsewhere (once a pass against once a tick: film `.944` against `.924`, arm 4 `.983` against `.938`, the Done band `.974` against `.864`).

### 0936 Hyper Crush and 0937 Hyper Lightning

**Caster clips.** Each body (`0x4B`, `0x4C`) stages clip `0x0D` on its arm 0 and its second clip (`0x0B` / `0x0C`) past arm 2's countdown gate (`0x801F6EB0` / `0x801F6E80`); `0x0D` parks on its own entry window (`255, 15, 15`) between them. Both have to be staged on their arms, because played at the band's head they would run out before arm 1 and Songi's wind-up would be missing.

**Hyper Crush's arm 4.** Its counter `0x801F817C` steps once a pass, a battle frame (`ModuleCamState::opens_pass`): retail's six passes run about 25 vsyncs of game clock, where a count per vsync would leave in 8. The arm drains the module word `0x801F8174` by `scalar * step` on every pass, its sixth included (the `subu` at `0x801F7260` sits ahead of the pass test at `0x801F72D4`), and arm 5's countdown runs on from what it leaves.

The sixth pass leaves on its opening tick, so the port drains the pass's rest there (`ModuleCountdown::drain_rest`). Otherwise arm 5 would hold a pass longer and every ribbon ring of arms 5 and 6 would be a pass behind: `battle_retona_songi_hyper_crush_mid_cast` reads `.991` (arm 6 `.986`) against `.913` (`.765`).
### 0944 Guilty Cross (`0x37`)

The module frames on the caster's facing, which the cast begin points at its target, so a replay is steered onto the capture's target too ([retail-compare](../../tooling/retail-compare/battle-drive.md)).

**Seats.** Arm 2's leaving pass, the cut to the victim, hides the caster by its colour word as well as its flag (`sw zero,0x4(s5)`), shows the victim on the neutral word and clears the caster's loop counter `+0x21B` and budget `+0x176` (`0x801F6F08..0x801F6F1C`). Cort's clip 8 then leaves the loop window it held since arm 0 and runs to its end, where it parks until arm 5 plays it out into the idle. Arm 4's pass shows the caster again (`0x801F7320`), and arm 5's puts every seat with HP back on the neutral word, flag `0` and rate `8` (`0x801F73C4..0x801F7418`). PROT 0940's shield sphere also keys on the colour word, so the sphere is off while Cort is hidden.

**Hit.** It is rolled on arm 0 and lands on arm 3's leaving pass: the popup `FUN_801F44A0` on the latched roll (`jal` at `0x801F7198`), the clamp, the `+0x10` accumulate (`0x801F71E0`) and the HP write (`0x801F71FC`). The accumulate is the bar's travel, so the readout counts down from the HP the hit found while the `DAMAGE` line is up. The port pushes the popup from the arm (`World::run_cast_module_code`), and a kernel's `+0x10` write arms the port's display word on the view's write-back (`write_cast_actor_state`).

### 0961 Dead End Crisis and Final Crisis

The drifts are stored before each gate tests the countdown: arm 1 TR z `+s`, TR y `-s/4`, pitch `+s/8`; arm 2 in `0xB5` TR y and pitch `+delta`, TR z `+s`; arm 3 TR z `+3s`, TR y `-s`, pitch `+s/8`; arm 6 TR z `+s`. The terminal arm stores `ctx[+0x6DA] = 0x780`.

### 0946 Call Wave and Big Wave

Zeto's two casts share one body. Call Wave is the warning, and Big Wave is the strike. Arm 0 branches on a per-seat word retail toggles on every cast; the port keys on the action id. With `z = ctx[+0x6D0]`:

| Cast | Shots |
|---|---|
| Call Wave | Cut to `(0, 0x600, 2z)`, pans to `z/2` then `z` (arms 1..3) |
| Big Wave | Cut to `z/2`, pan to `2z` over `0x100` frames (arms 4, 5), cut to pitch `0x180`, yaw `0xF00 - facing`, TR `(0, 0x600, 3z/2)` (arm 6), then a yaw spin of `delta * scalar / 4` a frame through arms 7 and 8 |

**Call Wave.** Arm 1 tints the caster soft red, storing arm `7` of the tint SM into `caster[+0x21C]` (`0x801F6D8C..0x801F6D98`). Arms 2 and 3 store `0` on their passes (`0x801F6E44`, `0x801F6E7C`), after which arm 0 of the SM eases the body back. Big Wave's branch makes no such store.

Call Wave deals no damage. It never reaches arm 7, the module's one damage site (`jal 0x801DD4B0` at `0x801F73DC`): arms 1 and 2 step on, and arm 3 ends the module once its countdown drains (`s6` cleared at `0x801F6E84`). The band folds nothing for it (`cast_module_ticks::call_wave_folds`), and the baked power `0x120` in `CAPTURE_SITE_POWERS` is Big Wave's alone. A folded hit would land on the cast's own target, Zeto himself, and sound knockback cues where retail is silent ([real retail PCM](../audio/pcm-cast.md#the-cast-channel)).

**Big Wave's caster.** Its arm-0 branch halves the caster's animation rate `+0x21D` beside its stage store (`0x801F6BFC..0x801F6C08`; `zeto_big_wave_mid_cast` holds Zeto at `4`), so Zeto sways at half speed until the Done arm's restore.

**Water sheet.** Arm 6's halt walk (`0x801F7174..0x801F71A8`) sets the halt bit on the 32 words of the handle table `0x801F7F30` only, and arm 5 keeps the handles of seven of its nine calls (`+0x44..+0x5C`, each stored in the next call's delay slot). The eighth's `0x801F7AA8` is overwritten by the ninth's call, and the ninth's `0x801F7B0C` is never stored. Both therefore run on into arm 7. `0x801F7B0C` is the floor-wide water sheet (radius `4096` on the caster) the party stands in through the hit (`capture_arm_flush_spares`).

**Hit and settle.** Arm 7's way out is the party's hit (`0x801F7398..0x801F74A8`). The fold lands there, each struck seat's rate halved and its heading `caster[+0x46] + 0x800`. Arm 8's exit waits on every party seat's `+0x1D9` (`0`, a downed one `8`), and that wait sets the arm's length: a retail recording holds it `238` vsyncs on a `160`-vsync word. The restore of the stage byte `ctx[+0x278]` (`0x801F7638`) sits behind the same settle test, so the backdrop stays off to the arm's last pass.

**Colour wash.** Arm 8 keeps the wash arm 6 ramped to `0x80` until its countdown is nearly spent. A pass that opens on a positive word and drains it to `scalar << 6` or under takes the frame step off the alpha `ctx[+0x27A]` (`0x801F75B0..0x801F7610`), a pass on a spent word holds it while the body waits on the party's clips, and the finishing pass clears it (`0x801F7650`). The port runs that drain by hand (`cast_module_camera::wave_arm8_wash_alpha`). Applied as the arm's entry stores, the clear would blank the wash on arm 8's first tick and leave a black band over the top of every frame through the spin.
### 0953 Terio Punch and its charge

Xain charges on one cast and punches on the next. Arm 0 tests the caster's battle-scoped latch word `0x801C8FE0 + (ctx[+0x13] + 1) * 4` (the monster AI's cooldown `dat[m + 4]`):

| Latch | Branch | Damage |
|---|---|---|
| Zero | The **charge** (caster stage `0x5E`): sets the latch and leaves without reaching its `FUN_801DD6B4` | None (the director reports `skips_fold`) |
| Non-zero | The **punch** (arms 4..8, caster stage `0x5D`): clears the latch | Arm 7's way out of its gate is the party sweep at power `0x274` (`0x801F73CC..0x801F74DC`), each struck seat's rate halved and its heading `caster[+0x46] + 0x800` |

Arm 8 returns once the word is spent and every party seat has settled.

**Punch rate.** The wind-up plays at rate `4`. The punch's arm 0 stores the caster's rate `1` (`0x801F6CA0`) beside its stage of clip `0xA` with the `+0x1DC` bump, and the caster's own anim tick commits that clip on the same pass. The commit raises any rate but `8` to `4` (`0x8004B080..0x8004B090`), so the `1` never reaches an advance. A write watch on the caster's `+0x21D` reads both stores on the arm-0 vsync, `1` from `0x801F6CA0` and then `4` from `0x8004B090` with the old `1` in `v1`, and the cursor's `8` a step-`4` pass through arms 4 to 6 is rate `4`'s ([battle-actor-rendering](../battle-actor-rendering.md#the-animation-rate-byte-actor0x21d)).

**Records.** Each branch seats its own at the world origin on zero angles: the punch's arm 0 seven (`0x801F7BD0` .. `0x801F7A0C`, `0x801F6B0C..0x801F6BB0`), the charge's four (`0x801F7854`, `0x801F77C8`, `0x801F7838`, `0x801F78CC`). The charge hides every party seat, its arm 1 tints the caster `7` and its arm 2 shows the party again.

**Charge rays after the band.** The emitter `0x801F78CC` outlives the body. It keeps calling the stager (arms 0 and 1, the rays `0x801F78FC` / `0x801F794C`) after the band leaves `0x70`, through the "Xain is saving up his strength." line in `0x51`, since the stager pointer `gp[+0x714]` stays the module's until the next cast pages another image. The port keeps the body the band last ran (`CastFxState::module_per_arm_entry`) for those calls (`tunnelc_xain_bull_charge` strict film `.9970`).

**Punch arm 6.** It spawns two trail records `0x801F7AF8` on every battle frame, including held ones, each with three `rand()` draws stored over it (`+0x84 = r % 3 - 1`, `+0xB4 = r % 0x400 + 0x80`, `+0x28 = n * 0x600 + r % 0x200` for its running index `n`). On its leaving pass it halts every one and seats the fist `0x801F7D20` `620` units ahead of the caster at height `-0x154`. The records' op `0x20` calls run the stager `FUN_801F7624` (arm 2: three triples turned off the caller's yaw).

**Punch arm 8.** The starfield is record `0x801F799C`, a camera-space sprite on the side-band page `(512, 0)`, over a stage the byte `3` keeps dark. The arm's clear (`sb zero,0x278` at `0x801F75E4`) sits behind its countdown and settle gates, so the director stores it and not the presentation decoder at the arm's entry (arm 8 `.898` against `.264`, the punch `.747`).

**Films.** Frame by frame, the punch (`battle_tunnelc_xain_terio_punch_mid_cast`) reads `.554` against `.346` with the whole image paged at once (arm 7 `.695` against `.190`), and the charge (`..._bull_charge_mid_cast`) `.887` against `.602`. Paged whole, arm 7 would draw a black stage where retail's frame is the burst over a bright wash.

### Capture casts and strike cues

A capture-class cast does not run the strike setup. Its arm calls its damage wrapper itself, so `FUN_801E09F8`'s effect lists and the move-power
  record's cue `+0x0D` (`0x801E184C`) never run for it. Chaos Flare (`0x36`)'s record
  carries cue `0x48`, and a retail recording of the cast plays none. The strike
  also stores the victim's rate `2` (`0x801F7494`), and the reaction's cues run on it.

<a id="prot-0957-thunder-storm"></a>

### 0957 Thunder Storm (`0x77`)

Gilium's storm (`cast_module_camera::thunder_storm_camera`) scatters lightning over the party and lands one hit. The scatter and the ribbons are covered in more detail under [Thunder Storm (Gilium)](camera-capture-band-arms.md#thunder-storm-gilium).

| Arm | What it does |
|---:|---|
| 0 | Hides every live seat but the caster, cuts behind it (TR `(0, 0x500, z/2)`) and seats `0x801FA06C` |
| 1 | Pulls TR z `+16` a vsync. Its exit plays clip `0x0A`, cuts to pitch `0x400`, yaw `-facing`, TR `(0, 0, z/2)`, and shows the party |
| 2 | Runs TR z `+0xC0`, TR y `-8` |
| 3 | Its exit hides the party, flushes the pool and seats `0x801FA0D4`, `0x801FA174` and a ring of six `0x801FA194` on `i * 0x1000 / 6`, each with the `+0xB8` seed Ozma's rays take |
| 4 to 6 | The scatter; arms 5 and 6 also draw ribbons |
| 5 | Its exit is the party's hit (`FUN_801DD4B0(0x100, ..)` at `0x801F7514`, a seat with HP and no Stone, turned on the caster), after that pass's scatter and ribbons |
| 6 | Fades the parts out, flushes and leaves for `0xFF` |

**Scatter.** Arms 4 to 6 seat four pairs of `0x801FA1D8` / `0x801FA228` a battle frame on `x, y = 0x80 - rand() % 257`, `z = 0x100`: eight `rand()`s a frame (the reciprocal `0x7F807F81` with `sra 7` divides by `257`, and
`(q << 8) + q` is its product, `0x801F70B4..0x801F70D4`).

**Ribbons.** Arms 5 and 6 draw six streak
ribbons (`FUN_801E1D98`, trail `0xB`) on a ring whose word gains the frame step once
a battle frame (`0x801F73D0..0x801F73E4`, `0x801F76E4..0x801F76F0`; arm 6 only while
the word is at most `0xC0`), `32` units of radius a word; arm 5's height is the stack
word its scatter loop left, arm 6 draws ahead of its scatter and reads zero.

**Fade.** Arm 6 climbs a fade word `16 * step` a frame into every part's level `+0x78`. The store walks all `0x80` pool words (`0x801F78B8..0x801F78E4`),
so it also covers each struck member's hit burst, which the flight seats through the same wrapper. The bursts stay lit on the module's word, where their own rate would fade them (`CastFxState::pool_parts_mut`, shared with Paralyzing Wave's arm 3 and Ozma's arm
`0x19`). One lightning fork at the frame's upper right still differs from retail's on
some passes of arm 6.
