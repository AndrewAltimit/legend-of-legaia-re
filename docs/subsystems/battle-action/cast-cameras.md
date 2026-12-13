# Battle action: the cast cameras

Part of [the battle action state machine](../battle-action.md): the cast-effect driver's camera script and the summon close-up camera.

## The cast-effect driver's camera script

`0x2A..0x2D` call no `FUN_801D5854` case: the camera of a non-Seru cast (every
monster spell) is `FUN_801DC0A0`'s, a 20-way jump table (`0x801CECAC`) keyed on
the queue byte the arm passes. The monster pick `FUN_801E9FD4` stages that byte
behind the clip: `+0x1DF` spell id, `+0x1E0` clip, `+0x1E1` opening shot, then
`0xFF` (`0x801EA53C..0x801EA588`) - case `7` below id `0x25`, else the byte at
`0x801F66D8 + id - 0x25` in PROT 0898 (`legaia_game_tables::spell_anim_pairs`).

Each case may rewrite the queue byte it was called with
(`s3 = actor + 0x1DF + ctx[+0x15]`), so the selector is a state machine the
effect drives: the caster close-ups `7` / `0xA` / `0xC` / `0xE` hand on to the
projectile shot `8` (`9` / `0xB` for a group target, `0xF` for a monster whose
first magic slot is `0x3A`) on the first frame an effect child is live
(`ctx[+0x24D] != 0`); the spins `3` / `5` hand on to `4` once the move-FX
counter `ctx[+0x6C6]` drops below `0x21`. `battle_gimard_tail_fire_a` holds
`[0x27, 8, 8, 0xFF]` - Tail Fire's table byte `7`, already rewritten to `8` by
the live flame - and its camera reads case 8 exactly: pitch `0x40`,
`TR (0, 0x400, 0x800)`, yaw `0x200 - actor[+0x46]`, focus the flame's position
`ctx[+0x1144]`. Port: `legaia_engine_battle_vm::battle_cam_script::spell_cam_case`
(the nineteen non-summon cases), fed by `engine-core`'s
`battle_cam_inputs::spell_cam_inputs` from the host's `spell_anim_sustain`.
The engine flies the effect slots (`action_effect_script::HomingSlots`, below),
and the camera reads them: the seeded slot's child is what case 7 hands on at,
and slot 0's position is the point case 8 frames. The engine's own census
leaves `ctx[+0x24D]` at zero, so the camera takes the larger of the two counts;
the magic band's exit gates still read the census alone.

**The pass the shot arms on.** `0x29`'s exit pass calls the driver
(`jal 0x801DC0A0` at `0x801E46B8`) and then falls to the state's shared tail,
`FUN_801D5854(actor, 6)` at `0x801E474C`, which re-arms case 6 over it. The
`0x2A` pass that meets the queue's terminator stores `0x2B` and calls neither
(`0x801E4774..0x801E479C`). So the cast's shot first frames the camera on the
first `0x2B` pass (`jal 0x801DC0A0` at `0x801E4834`), and the frame before it
is still case 6's. A capture two passes into `0x2B` holds the shot in RAM
while its displayed frame shows the case-6 framing it replaced:
`battle_rugi_barra_windcutter_mid_cast` holds case 7 on Barra (pitch `64`,
TR z `3353`), and its screen shows the wider case-6 view of the whole party
(the floor grid on the older of its two ordering tables already sits at
case 7's pose, one accumulator step closer). The port arms the shot on the same pass
(`BattleCamera::spell_shot_armed_at` records it).

**The depth the driver reads.** Arms `7`, `0xA`, `0xC`, `0xE`, `0x11` and `0x13`,
and arm `4` on a slot target, open on the target-size framing
(`jal 0x801F0348` at `0x801DC6F0`, `0x801DC898`, `0x801DC99C`, `0x801DCB18`,
`0x801DCC90`, `0x801DCDA0`, `0x801DC478`), and what they store is still in
`ctx[+0x6D0]` when the Done band frames. The seed's run read the picker's byte, so a
group code `8` framed at the `0xC00` floor; `0x28` has since rewritten that code
to a lone survivor's slot (`ctx[+0x24A] - 1`), so this run takes the caster's size.
Caruban's Fire Breath on a solo Vahn holds the seed's `0xC00` through `0x29` and
`0x1400` from the first `0x2B` pass: the retail recording's TR z reads `10240`
there and `8192` in the Done band. Port: `battle_action::magic::cast_effect_driver`.

Arm `0x13` also carries the caster's own look. Once the clip passes cursor `0xC0` it
stores `+0x21C = 4` and `+0x21F = 2` on every pass (`0x801DCE54..0x801DCE60`), the blue
arm of the [presentation tick](../battle.md) and the impact selector whose sparks crawl
over the body, and it clears both when `ctx[+0x24D]` hands on to `0xF`
(`0x801DCE80..0x801DCE88`). Astral Wave's charge is this.

The turning cases `3`, `5`, `0xE` and `0x10` aim the live yaw a fixed step
on every pass, so their yaw has no endpoint of its own: where it stands is
how long the shot has turned from the yaw case 6 left
(`SPELL_CAM_TURNING_CASES`).

## The summon cast close-up camera

`FUN_801DC0A0` is the cast-effect driver *and* a camera script: its prologue
advances the same `ctx[+0x26E]` ramp (capped at `0xC8`) and `ctx[+0x87C]`
accumulator `FUN_801D5854`'s does, then a 20-way jump table (`0x801CECAC`)
picks a framing it hands to the tween builder `FUN_801D829C`. The summon band
calls it with `0x12` on every pass of `0x33` and `0x34`, and neither state
calls `FUN_801D5854`, so case `0x12` (`0x801DCCF0..0x801DCD94`, duration
`a3 = 3`) owns the camera while the caster plays its cast clip:

```text
pitch = -(ctx[+0x26E] * 2)
yaw   = -actor[+0x46] + ctx[+0x87C] * 2 + 0x500
TR    = (0, ctx[+0x87C] * 2 + 0x300, 0x680 - ctx[+0x87C] * 3)
focus = -(actor[+0x3C], 0, actor[+0x40])
```

A low camera beside the caster, pitched up by as much as `400` units, rising
and swinging round as the accumulator runs; it also sets `ctx[+0x243] = 1`.

The camera trails that target rather than sitting on it. The builder turns
`a3 = 3` into a per-frame increment `ceil(rem / 3)` per component, and the
walker task `FUN_8002149C` adds `increment * frame_step` (`0x1F800393`) a
pass and clamps on the endpoint. At retail's 30 Hz tick (`frame_step = 2`) a
pass covers two thirds of the gap while the target moves `16 * 2` TR y a
pass, so the walk settles `14` units short: `freed_summon_mid_cast`'s step
table at `ctx[+0x118C]` reads increments `16` / `16` / `39` (yaw, TR y, TR z)
with the live globals `14` / `14` / `37` short of the endpoints. A capture on a
dropped frame (`frame_step = 3`: `nighto_summon_mid_cast`,
`theeder_summon_mid_cast`, `gizam_summon_mid_cast`) walks `3 * 16` and lands.
The port steps it as `battle_cam_script::Glide::chase`: the builder's increment times the camera step's two frames.
Port: `legaia_engine_battle_vm::battle_cam_script::summon_cast_framing`, stepped by
the shared battle camera both hosts drive. The focus is the **body pair**
(`lhu v0,0x3c(s2)` / `lhu v0,0x40(s2)` at `0x801DCD74..0x801DCD84`), not the
live `+0x34` / `+0x38`: the camera input carries it as
`BattleCamInputs::acting_body`, the engine's `BattleActor::seat`.

The swing starts at the **invoke clip**, not at the action. The staged-anim
commit `FUN_8004AD80` zeroes `ctx[+0x26E]`, `ctx[+0x87C]` and the latch
`ctx[+0x26F]` whenever the committing actor is `ctx[+0x13]`
(`0x8004BF50..0x8004BF78`; the death ramp `+0x270` is left alone), so when
clip `9` commits the close-up restarts from a level, unrotated camera - a
capture three frames in reads `ctx[+0x87C] = 72` and pitch `-144`. Port:
`BattleCamera::observe_active_commits` on the active actor's commit count.

`0x33`'s cue `actor[+0x1F5]` is that clip's **effect-script cursor**: the
battle effect-script walker `FUN_801DEA50` bumps it as each record fires on
its frame, and the commit zeroes it (`0x8004B060`). So the flash-in waits
for the invoke clip's first record, well after the clip commits - on the
captures, about `28` vsyncs in (`ctx[+0x87C] = 632` when the flash is `51` vsyncs
old). Port: `summon_windup_cue` reads `Actor::battle_effect_cursor`; a
caster with no effect script is cued at once.
