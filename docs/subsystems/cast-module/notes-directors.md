# Module notes: body-paced directors, the shatter and instant kills

Part of [cast modules](../cast-module.md): directors paced on a body's clip (PROT 0910..0913), the shatter effect on monsters, and instant-kill records.

A module runs as a chain of numbered **arms**, each a gate on a countdown word plus the writes it makes. A **pass** is one call of the module, covering a frame step of one to four vsyncs. The port splits a pass into one-vsync **ticks**. A **director** is the port's version of an arm chain, here the camera half of one. Film scores such as `.988` compare the port with a retail recording of the cast.

## Body-paced directors

<a id="body-paced-directors"></a>

PROT 0910..0913's tick bodies are ported and hold their own arms. Their directors (`cast_module_camera::{swordie,orb,freed,nova}_direct`) run before the body, never hold, and see only the phase the body is about to run. A drift `P` below is the frame product `scalar * delta`, per engine tick the scalar alone.

### When a shot is made

A retail arm makes two kinds of camera write:

- **On every pass**: drifts into the camera globals ahead of the gate, or a shot re-armed before the gate. The port makes these on every tick the body spends in the arm.
- **On its leaving pass**: the `FUN_801D829C` call after the gate, a caption, its spawn calls. The walker steps the new shot on that same pass.

For the second kind the host calls the director again behind a body that has just left its arm (`ModuleCamState::body_pass_now`, `World::body_paced_pass_now`), for the passed arm's pass alone. The clock is in the director's countdown word: `(phase + 1) << 16 | ticks in the arm`, its low half `0xFFFF` while the new arm's first own tick is still to come.

Made on the next arm's first tick instead, every such shot of the four casts would step a pass behind retail's for its whole length. On the camera channels of `0x88` (Swordie's arm-6 and arm-8 pulls) and `0x8B` (Nova's arm-4 and arm-5 pulls) it would read retail's previous row on every pass. On `party_basic_attack_vs_gobu_gobu` (plain seat):

| Film | On the next arm's first tick | On the pass |
|---|---|---|
| `0x88` Swordie | `.925` | `.965` |
| `0x89` Orb | `.953` | `.964` |
| `0x8A` Freed | `.946` | `.988` |
| `0x8B` Nova | `.925` | `.962` |

**Drift first.** The arm's drift ahead of its gate is in the globals before the pass builds its shot, so the host drifts first on that tick. A yaw the pass stores straight (Nova's arms 3 and 4) replaces the drift's yaw.

**A seat made on the same pass.** A pass that seats the creature frames it where the installer and the seat arm place it, before the host has seated it (`World::predicted_summon_seat`, the seat `World::seat_summon_actor` then makes). Retail's installer runs inside the module call, ahead of the pass's shot. In Orb's arm 3 (installer `FUN_801F19EC` at `0x801F70B0`) the `0x89` recording's camera leaves pitch `3776` on arm 4's first row, and arm 4 reads `.986` against `.943` with the shot a pass late. Orb's arm-5 pass steps and lifts the creature in the pass that cuts to it (`0x801F75E4..0x801F7634`); the seat lands before the second call, so the cut frames the lifted creature (arm 9 `.943` against `.893`).

**A pass the second call does not make** (no victim latched yet, or a seat owed to a later arm) falls to the next arm's first tick. That tick carries both the passed arm's shot and the new arm's first drift, armed shot first (`ArmDirection::drift_after_shot`). If the drift came first, Freed's arm-16 yaw drift (`+2P` a pass) would enter the arm-15 shot's start (yaw `0x810` onto `0x800`), and the shot would walk the yaw back and hold it on its endpoint until it landed. Grade `disassembly` + `capture`.

**Host inputs.** Three come from the host beside the seats (`World::feed_seru_cam`): the live yaw `0x8007B792`, for an arm that re-arms a shot on the yaw it drifts or stores a yaw straight into the global; `FUN_801DCEAC(caster[+0x1DD])` over the cast's own target code; and PROT 0910's module words (hit counter `0x801F8DAC`, fourth-slash progress `0x801F8DA8`).

### Camera tables

**PROT 0911 (Orb)**, with `f` the creature's heading:

| Arm | When | Camera |
|---|---|---|
| 0 | pass | cut: pitch `-0x140`, yaw `0x800 - caster[+0x46]`, TR `(0, 0xC00, 0xC00)` on the caster (`0x801F6B74`) |
| 3 | pass | pitch `0x40`, yaw `0x800 - f`, TR `(0, 0x300, 0x800)` on the creature, `0x80` frames (`0x801F7130`) |
| 4, 5 | pass | the spell name, then the attack name and a cut: yaw `0x800 - f`, TR `(0, 0x1400, 0x400)` (`0x801F7634`) |
| 9 | every pass / pass | TR z `+= 2P`; cut: pitch `0x80`, yaw `0x600 - f`, TR z the group's extent, focus its centroid (`0x801F7890`) |
| 10 | every pass | yaw `+= 4 * delta`, then pitch `0x80` on the live yaw, TR z six extents, `0x80` frames (`0x801F7EF4..0x801F7F6C`) |

**PROT 0912 (Freed)**: arm 2 stores the creature's heading `0`
(`0x801F6C54`) and nothing turns it after.

| Arm | When | Camera |
|---|---|---|
| 0 | pass | cut: pitch `0x40`, TR `(0, 0x800, 0x1000)` on the caster |
| 2, 3, 4 | pass | on the creature: TR `(0, 0x600, 0x1200)` over `0x80`, TR `(0, 0x800, 0x800)` over `0x40`, cut pitch `-0x40` |
| 5..8 | every pass | yaw `+= P`; TR z `+= 2P` (5, 6), `+= 8P` with TR y `-= P` (7), `-= 4P` (8) |
| 8, 10 | pass | spell name; pitch `0x40`, yaw `0x840`, TR `(0x100, 0x300, 0xA00)` over `0x30` - attack name; cut pitch `0x100`, yaw `0x980`, TR `(0, 0x300, 0x800)` |
| 11 | pass | cut: yaw `0x800`, TR `(0x140, 0x600, 0x600)` |
| 13 | every pass / pass | TR y `+= 4P` up to `0xC00`; cut pitch `-0x200`, yaw `0xA00`, TR `(0x200, 0x800, 0x100)` |
| 14, 15 | every pass / pass | TR y `+= 2P`, cut yaw `0x800`, TR `(0, 0x2000, 0x600)` on the origin - TR z `-= P / 2`, pitch `0x180`, TR `(0, 0, 0x1000)` over `0x40` |
| 16..19 | every pass | yaw `+= 2P` (16, 17), TR z `+= 4P` and pitch `-= P / 2` (17), TR z `+= 4P` and pitch `+= P / 4` (18), TR z `-= P` (19) |

Arm `0x0B` (the creature's clip cursor) and arm `0x13` (the enemy row idle)
are the body's waits, not camera waits: their length follows the creature's
and the monsters' animation rates.

**PROT 0913 (Nova)**, with `f` the creature's heading, `v` the victim and `d` the
depth `ctx[+0x6D0]`:

| Arm | When | Camera |
|---|---|---|
| 0 | pass | cut: pitch `0x400`, yaw `0x900 - caster[+0x46]`, TR `(0, 0, 0x400)` on the caster |
| 1, 2 | every pass | TR z `+= P / 4` |
| 2 | pass | pitch `0x80`, yaw `0x900 - f`, TR `(0, 0x300, 0x800)` on the creature over `0x40` |
| 3 | every pass / pass | yaw `+= 8P`, one whole turn over the arm; yaw global `= 0x900 - f` |
| 4 | every pass / pass | TR z and yaw `+= P / 4`; yaw global `= 0xA40 - f`, then pitch `-0x100`, yaw `0x940 - f`, TR `(0, 0x600, 0x400)` over `0x40` |
| 5..9 | pass | on the creature: `(0, 0x900, (0, 0x800, 0x800), 0x20)`, spell name and `(-0x80, 0x900, (0, 0x400, 0x800), 0x20)`, attack name and `(-0x80, 0x700, (0, 0x400, 0x600), 1)`, `(-0x40, 0x780, (0, 0x600, 0x400), 0x80)`, `(0x40, 0x800, (0, 0x600, 0x800), 0x80)` as (pitch, yaw `- f`, TR, frames) |
| 11 | every pass | TR y `+= 4P`, TR z `+= 2P`, pitch `-= P / 4` |
| 12, 13 | pass / every pass | pitch `-0x200`, yaw `0x800 - f`, TR `(0, 0x1000, 0x200)` on the creature over `0x10` |
| 13 | pass | the globals stored straight (`0x801F7B10..0x801F7B5C`): pitch `-0x200`, yaw `0x800 - v[+0x46]`, TR y `0x1000`, scaled TR z `0x200`, focus the victim; the creature hidden (`+0x04 = 0`, `+0x21C = 0xFF`); `d` re-run through the target-size framing `FUN_801F0348` (`jal` at `0x801F7B6C`) |
| 14, 15 | pass | on the victim: pitch `0x40`, TR `(0, 0x600, d)` over `0x40`; pitch `-0x300`, TR `(0, d / 2, -d / 2)` over `0x100`; yaw `0x800 - v[+0x46]` |
| 16 | every pass | yaw `+= sin(W / 2) / 2`, `W` the climbing countdown - a fixed step a pass, so two engine ticks take half each |
| 17, 18 | pass | on the victim: cut pitch `-0x300`, yaw `-v[+0x46]`, TR `(0, 4d, 0)`; pitch `0x40`, yaw `0x800 - v[+0x46]`, TR `(0, 0x600, d)` over `0x80` |
| 20 | every pass | `FUN_801D5854(caster, 8)` |

### Nova's victim

Arm 16 turns the victim by `sin(W) / 2` a pass and lifts it `-sin(W) * d >> 14` (`nova_motion`). The shots of arms 14..18 and the lift all scale with the `d` arm 13 framed; Gobu Gobu frames at the `0x0C00` floor. On the summon route's `0x600` the victim would climb half as high under a camera at half the distance and fill the shot. Arm 13's hide is the colour word as well as the byte ([renderer](../battle-actor-rendering.md)); with the byte alone the creature would be in front of arm 15's pulled-back camera.

**Steps per pass.** Three moves are a fixed step a pass and do not scale with the frame step:

- arm 16's turn and its camera yaw `+= sin(W / 2) / 2` (`0x801F8000..0x801F8038`, `0x801F8068..0x801F80A4`), taken at the countdown the pass climbs to;
- arm `0x13`'s `0x600` landing spin.

Retail's arm 16 runs 85 passes over its 260 game ticks on Gobu Gobu (steps `4`, `3`, then `2`). The port therefore makes each step on the tick that opens a battle frame (`ModuleCamState::opens_pass`, the body's countdown fed through `module_words`). On retail's frame steps the camera's 83 yaw adds match the recording's one for one and end on its `2587` (`1506` if spread per tick).

**Leaving pass of arm 16.** The turn and the yaw add sit ahead of the arm's gate (`slti 0x401` at `0x801F80A8`), so the pass that leaves the arm turns the victim too, by close to half a turn at the top of the climb. Without it the victim would be a half turn off from arm 17 on, and the framings of arms 18..20 that read its heading would look at its back (arm `0x14` `.966` against `.899`). The rest of that pass repeats none of the yaw add (`ArmDirection::rest_drift`). Repeated on the pass's second tick, it would open arm 17 `1457` yaw units past the recording's.

**Red tint.** Arm `0x13`'s landing pass clears arm `0x0F`'s red: `sb zero,0x21c(s2)` at `0x801F83B8`, ahead of the `+0x16E & 4` guard and the roll. The tint then eases back through the knockdown, and the body lies in its own colours when the defeat fade takes it. If the arm stayed raised, the dead-idle fallback (which wants arm `0`) would never put the victim into the fade, and arm `0x14`'s poll of a dead victim's colour would hold `56` ticks past retail's (`194` on `0x8B` against `138`). Grade `disassembly` + `capture`.

### Nova's arm 13 stores

Arm 13 stores the camera globals straight (`0x801F7B10..0x801F7B5C`, TR z `0x200` into `0x800840C0`) while its every-pass pull (pitch `-0x200`, TR `(0, 0x1000, 0x200)` over `0x10` frames) is still walking, and the walker `FUN_8002149C` steps the stored globals on the same frame.

- **Translation.** A lane lands on its endpoint once at or past it, so TR z goes back to the pull's `819`, which the recording reads from arm 14's first row. A stored `0x200` would read `512` and open arm 15's pull `287` short.
- **Pitch.** An angle lane counts down its own arc (`0x800214C0..0x80021534`). Re-armed `8` short of `-0x200`, the pitch steps one more increment past the store, and arm 14's shot opens from `3580`. Its ceiling increment over `0x40` frames is `10` a vsync from there; cut onto `3584` it would be `9`, and arm 15 would trail the recording's pitch by up to `44` units.

The port stores under the running pull (`ArmDirection::globals_store`), and arm 15 reads `1.000` against `.960` on retail's steps. With the step-per-pass rule above, the `0x8B` film's camera matches the recording's from arm 13 through arm 20. Grade `disassembly` + `capture`.

### Nova's whirlwind rings

**Random words.** The sixteen rings draw on the game's one `rand()` stream. Arm 13's pass gives each its yaw `rand() % 0xFFF` as it seats it (`0x801F7BBC..0x801F7C5C`). Arms 14, 15 and 16 each run the same loop over the sixteen handles at `0x801F9134` on every pass, ahead of the arm's countdown: `x = v.x + rand() % 63 - 0x20`, then `z` the same, ring by ring (`0x801F7C80`, `0x801F7D8C`, `0x801F7F48`). That is `32` words a pass, which the recording's per-frame seed words hold.

The port draws them on the world stream (`World::nova_victim_motion`, the stores held until the director seats the rings), and every pass of arms 13..17 draws retail's count on the rand track. Arm 16 reads `.785` against `.729` on a private seed. Grade `disassembly` + `capture`.

**First turn.** Each yaw lands before the ring's program has turned it, and the program's spin (`+0x26` by `128` a vsync) adds to it from the ring's first tick. The port seats the ring after the pass, so its program has turned it once from `0` when the held store lands, and the store has to add. A plain store would drop that first pass's turn and leave every ring `512` behind retail's through arms 14..16 (a `--retail-parts` recording of `s8B` against `LEGAIA_DIAG_CAST_PARTS`, every `0x801F8DC0` ring). `s8B` reads `.992` against `.969`, arm 16 `.995` against `.836`. Grade `capture`.

## The shatter effect on monsters

A monster killed by Zenoir or Jedo breaks into flying triangles, and several summons assemble or dissolve the same way.

The actor word `+0x1BA` reaches the draw as the node's `+0x7A`, where a
non-zero value sends the body to the shatter renderer (`FUN_80029888` / `FUN_80029DD8`,
[renderer](../renderer.md#the-shatter-renderer-fun_80029888--fun_80029dd8)).
Eight cast modules write it. Six (Gimard `0x801F76C4`, Aluru `0x801F7138`,
Gola Gola `0x801F792C`, Spikefish `0x801F7358`, Swordie `0x801F6E28`, Freed
`0x801F74EC`) write their own creature in seat 7 (`0x801C9370 + 0x1C`). Two
write monsters:

| Module | Loop | Which monsters | Gate |
|---|---|---|---|
| 0908 Zenoir | phase `0xC`, `0x801F81C8..0x801F8264`, after the damage of phase 8 (`FUN_801DD0AC` at `0x801F76CC`) | seats 3..6 with `+0x14C == 0` and `+0x04 != 0`: the ones the blast killed | skipped when `ctx[+0x287]` and record `+0x20` are both set, or when the formation's first id is `0x4D`, `0xAD` or `0xAE` (the Berserkers) |
| 0931 Jedo | phase `0x1E` (jump-table word 30), `0x801F86E0..0x801F874C`, ahead of the kill store at `0x801F8814` | seats 3..6 with `+0x14C != 0`: every living monster, which the module then kills | the whole loop is skipped when `ctx[+0x287]` is set |

Each pass adds a step: `[0x1F800393] * [0x1F80037D]` for Zenoir, 32 per tick
in the capture; `[0x1F800393] << 2` for Jedo (`lbu v0,0x7f(a2)` off
`0x1F800314` is the frame byte, not the rate scalar). Zenoir's record test
reads the **latched victim's** record for every seat: the pointer `t5` is set
from the victim seat `s3` before the loop (`0x801F813C`) and never stepped.
The arm runs until the countdown its finisher arm seeds,
`ctx[+0x6D8] = scalar * 192` (`0x801F7BBC..0x801F7BD0`), drains negative, and
a seat stops growing once its `+0x04` colour word, which the defeat fade
drains, reaches zero - near `+0x1BA = 1000` in the capture. Nothing in either
module clears the word. A battle node's `+0x6D` reads `0xFF` in the capture,
whose row reads zero, so the default shatter (spin and outward push) is what
shows.

The summon writers, on seat 7:

| Module | Sites | What |
|---|---|---|
| 0903 Gimard | settle arm 12, `0x801F76A4..0x801F76C4` | `+= 2 * frame * scalar` on every pass, past the countdown's jump-in: the creature dissolves |
| 0910 Swordie | arms 2 and 3, `0x801F6E28` / `0x801F6E8C` | `= 0`: the creature appears whole |
| 0912 Freed | arm 7 `0x801F74EC`; arms 8 and 9 `0x801F75B8..0x801F75D4`, `0x801F7720..0x801F7744` | `= scalar << 7` as it hides the creature, then `-= 2 * frame * scalar` a pass until it reads non-positive, then `= 0`: the creature re-forms |
| 0914 Gola Gola | `0x801F790C..0x801F792C` | a ramp clamped at `0x7530` |
| 0916 Aluru | arm 4 `0x801F7138` `= 0x800`; drains `0x801F727C` (to `0x400`) and `0x801F7338` (to `0`) | assembles the creature white on deformation row 1 ([PROT 0916 (Aluru)](notes-summon-holds.md#prot-0916-aluru)); the kill path's `0x801F81AC` writes the **victim** (`s3`), not seat 7 |
| 0925 Spikefish | arm 8, `0x801F7348..0x801F7358` | `+= frame << 3` a pass |

### Jette's dodge

One writer is outside the cast band, at the tail of `FUN_8004CE2C`'s pass 2
(`0x8004D330..0x8004D438`). When the
first formation cell is Jette (`0xAA`), the acting actor targets a monster
seat and the action SM sits in `0x1E..0x20`, a target playing clip `2` takes
row `2` of `0x8007BE60` (offset zero, flags `6`: shrink, no push) and
`+0x1BA = cursor * 18` up to its node cursor `0xE0`, `0x1F80 - cursor * 18`
after; any other clip clears `+0x6D` and `+0x1BA`. Outside those states the
pair is cleared once the target's clip is back to `0`, unless the SM sits in
`0x32..0x3B`. Jette's dodge shrinks to nothing and grows back.

### Scripted bosses

Zenoir and Jedo do not shatter scripted bosses, because the pieces would stay on stage. A monster killed in a random fight fades
to black and stops being drawn (the tint SM's arm 2, `+0x21C = 2`), so its
shatter plays out during the fade. A lone monster in a scripted fight does not
fade away: the draw tick `FUN_800480D8` stamps its colour word to `0x808080`
and keeps drawing it when `ctx[+0x287] != 0`, `0x8007BD0D == 0` and
`+0x21C == 2` (`0x800481D4..0x8004823C`, `0x80048278..0x800482DC`). A
shattered boss would stay on stage in pieces until the battle ends. Jedo
avoids that by skipping every scripted fight; Zenoir uses record `+0x20` as a
stand-in for "boss" and adds the three Berserker ids, which are lone scripted
monsters whose byte is `0`.

The stand-in leaves two lone scripted fights uncovered: the Golem (id 128,
`rikuroa` / `rikuroa2`) and the lone Puera (id 156, `taiku` row 8). Both have
record `+0x20 = 0` and are not on the list. (The tutorial Piuras, ids 19 and
20, also qualify but Zenoir cannot be cast there.)

`capture`: on forced formations with an injected cast, a scripted lone Golem
shatters and its node colour reads `0x00808080` from the first shattered frame
until the victory camera, while an unscripted one fades to black with its
shards; a scripted Berserker reaches the list test every tick and is never
written. The write-up is
[`glitches/status-and-damage.md`](../../reference/glitches/status-and-damage.md#zenoir-leaves-a-lone-golem-in-pieces).

## Instant kills: records and result lines

<a id="instant-kills-records-and-result-lines"></a>

Five modules can kill without a damage roll, and each adds one to the
caster's Monsters Defeated word (record `+0x9C`, the record picked by
`0x8007BD10[ctx[+0x13]]`; [save-record.md](../../formats/save-record.md#the-battle-records-words))
itself. A sweep of the 64 images for `sw` with offset `0x664` finds these
five and no others.

| Module | Store | When |
|---|---|---|
| 0907 Nighto | `0x801F6F18` | arm 0, the kill leg ([PROT 0907 (Nighto)](notes-seru-late.md#prot-0907-nighto)) |
| 0916 Aluru | `0x801F7E58` | arm `0x11`'s kill pass |
| 0918 Kemaro | `0x801F881C` | arm `0x12`, when the roll reaches the victim's HP (`sltu` at `0x801F87C8`), before the clamp |
| 0924 Ultimate Rave | `0x801F758C` | arm 9's pass on the kill path (head-table word 9, `0x801F7480`) |
| 0931 Jedo | `0x801F8658` | arm 29's pass off a scripted fight, once per monster seat with HP (`0x801F8558..0x801F8658`) |

The other credit site is the monster death arm of `FUN_8004AD80`
(`0x8004B184..0x8004B1F4`), which needs the victim to finish a tag-4 entry on
zero HP. Four of the five never stage one: Nighto and Aluru put the victim
into the defeat fade or hide it, Kemaro puts it back on idle, Jedo fades the
row. So each of their kills counts once. Ultimate Rave's arm 10 does stage the
knockdown (`+0x1DA = +0x1F1`, `+0x1DC += 1` at `0x801F76A4..0x801F76B0`) on
zero HP, so its kill also reaches the death arm and counts twice (`inference`
from the disassembly; no capture of the one-in-128 kill).

Two of them compose a result line at run time and raise it on the message
bar (element `0x5B`, [battle-hud.md](../battle-hud/banners.md#the-bottom-message-bar-record-0x5b)):
the victim's name copied into a module buffer (`FUN_8003CA78`) with the
module's tail appended (`FUN_8003CAC4`). The same sweep for `FUN_8003CAC4`
calls finds these two besides PROT 0941's and 0954's.

| Module | Composed | Raised |
|---|---|---|
| 0907 Nighto | arm 0, by outcome ([PROT 0907 (Nighto)](notes-seru-late.md#prot-0907-nighto)) | arm 13's pass, every outcome (`0x801F7DDC`) |
| 0916 Aluru | arm `0x11`'s kill pass, tail `0x801F8FEC` | arm `0x13`'s last pass on the kill path (`0x801F87BC`) |

Port: `World::apply_cast_kill_results` on each module pass (Kemaro's credit
rides its fold, `World::fold_cast`); the line goes up through
`World::raise_composed_message_bar`, which reads the tail off the resident
image and leaves the name to the HUD, so it carries the twin letter the
plaques print. Test: `world::tests::cast_band::kill_records`.
