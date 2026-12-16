# Battle HUD: records per phase and the round's glides

Part of [the battle HUD and screen chrome](../battle-hud.md): what the sub-draw script builds each phase, and the glides that open and close a round.

Both rebuilds of the handle list are disc data:

- The menu SM `FUN_801D0748` runs `FUN_801D388C(step)` on every `ctx[+0x06]`
  edge, and `step` indexes the sub-draw script table `PTR_DAT_801F4D34`
  (overlay 0898 rodata, fifty steps). A step is `[count][anim][panel]` plus
  `count` x `(placement record, mode)`. `anim = 1` first hard-resets the handle
  list (`FUN_801D99BC`), so after the step the live elements are exactly the
  pairs listed.
- The action SM `FUN_801E295C` opens the per-action elements in its seed arms
  and closes every one of them in the `0x51` band (`0x801E6170..0x801E6364`).

`FUN_801D8DE8(record, mode)` is one body for both. The record indexes the
placement table directly (`0x80076C10 + id * 0x18`) and its text actor is
`FUN_8003541C(id byte, node kind, string, x, y - 2, w, h, frame style)`.

| Mode bit | Effect |
|---|---|
| bit 0 | which seat the actor spawns at: `+0x02/+0x04` for `0`, `+0x0A/+0x0C` for `1`; `FUN_801DB7B0` then glides it to the other |
| bit 1 | suppresses the glide (`0x801D92E0..0x801D93DC`) |

HUD elements move once a battle **pass**, not once a vsync. The glide stepper `FUN_801D9BBC` walks `ctx[+0x11B4 + slot * 0xC]` (`[total][elapsed] .. [target x][target y][start x][start y]`), linear, snapping on arrival. `elapsed` grows by the frame step `*(0x1F800393)` per pass and a pass spans that many vsyncs, so `total` counts vsyncs and the sixteen-frame raise lasts sixteen vsyncs at any cadence.

**Port.** Both groups of records step by the frame step on the vsync that opens a battle frame, and do not move between:

- Records a host draws without a gate on them (the combo cluster, the multi-row value window and the target-select plaque pair): `BattleHud::step_slides`, ahead of the tick's opens, so a record draws its spawn pass at `elapsed = 0`. Stepped by one a vsync, a slide would draw between retail's pass positions on two vsyncs of every three at step `3`. Grade `disassembly` + `capture`.
- Menu-side records (the plates, the round prompt, the ring, the surface hold, the Done band's closing glides and the result windows): `BattleState::pass_step`. The menu SM's gate is decided on that pass and holds for the frame (`BattleState::menu_gate_held`, `World::battle_command_glide_gate`). A record that lands on a pass still gates that pass's frame, and the first press a surface reads is on the pass after, as in retail. A glide a surface raises between passes holds the gate at once, as the next pass's stepper would. Grade `disassembly`.

**Spawn pass.** A state arm spawns its records behind that pass's stepper, so they draw the spawn pass at `elapsed = 0`. The fight's first round prompt is an example. `0x0B` stores `0x14` on the pass its intro timer expires, and the next pass runs `0x14`, whose sub-draw step `0` (`FUN_801D388C(0, 0)` at `0x801D0EE4`) spawns the prompt after `jal 0x801D9BBC` at `0x801D0B2C`. That pass dispatched `0x14`, not `0x1E`, so it reads no press (`World::open_first_round_on_pass`). The sparring fight's round start after its caption drains takes the same pass. Grade `disassembly`.

Which seat is on screen is per record, so "mode 0" means *appear* for the bar
and *unfold* for a chip. The port's `SubdrawStep::shows` reads it as "seat B is
the on-screen one", which holds for every record the battle HUD draws.

The steps the menu SM runs (`engine-battle::battle_hud_state::subdraw_steps` /
`placement_record`):

| Transition | Step | Panels 6/78/79 | Bar 7 | Tab 1 + plaque 26 | AP plate 82 |
|---|---|---|---|---|---|
| `0x14` -> `0x1E` round prompt | 0 | up | - | - | - |
| `0x1E` -> `0x28` ring | 1 | park | up | both slide in | slides in |
| `0x28` -> `0x3C` item / `0x46` magic window | 5 / 7 | back up | park | snap | leaves |
| item / magic target step | `0x18` / `0x1B` | park | up, pointed member | snap | - |
| `0x28` -> `0x78` attack-mode prompt | `0x2A` | - | snap | snap | snap |
| `0x5A` cursor cancelled -> `0x78` prompt | `0x2E` | - | up | snap | slides in |
| `0x78` -> `0x5A` cursor, or `0x28` -> `0x5A` under `Automatic` | `0x2D` / `0x30` | - | park | snap | leaves |
| `0x28` / `0x78` -> `0x50` arts entry | 9 / `0x2C` | - | park (AP bar 15 takes the seat) | snap | snap |
| `0x28` -> `0x6E` all committed | `0x23` | - | - | tab only | leaves |
| `0x6E` / `0x32` -> `0xFE` round armed | `0x24` / `0x29` / `0x25` | - | - | tab leaves | - |

The roster panels therefore appear with the round prompt and the browsed windows, the full-width bar with the ring, the attack-mode prompt and the target steps, and the AP plate with the ring, the attack-mode prompt and the arts entry. The attack-mode prompt is the ring with its arms changed: step `0x2A` (`55/0 54/0 01/3 07/3 08/1 0A/1 0B/1 0D/0 1A/3 52/3`) opens the `Auto` / `Command` chips (records `0x54` / `0x55`) on the left and right arm seats, sends the other three arms off and keeps everything else in place (`arts_input_start_gala_nail`'s displayed frame).

The handle lists of the catalogued states agree with the table element for
element:

| State | Holds |
|---|---|
| `v0_1_battle_command_menu` (`0x1E`) | `Begin`, `Run`, one panel at `(114, 168)` |
| `v0_1_battle_command_submenu` (`0x28`) | four ring chips, `Begin` at `(16, 12)`, plaque at `(68, 12)`, bar at `(16, 192)`, parked panel at `y = 234`, parked `Run` at `x = 328`, AP plate at `(208, 172)` |
| `party_battle_gobu_gobu` / `terra_party_battle` | three / two panels |
| `evil_medallion_rage_battle` (action `0x0A`, a round's first actor) | nothing |
| `chitei2_kemaro_v2_pre_lava_breath` (action `0x0A`, after a monster's strike on Noa) | bar, actor plaque and combo cluster, each on its closing glide at elapsed `15` of `16` |

<a id="the-round-prompt-opens-on-a-glide"></a>

## Round prompt opening

The round prompt slides in over sixteen vsyncs. Step 0 is `[5][1][2]` with pairs `00/0 03/0 06/0 4E/0 4F/0`: every record on
mode `0`, so each spawns at seat A and glides to seat B over sixteen vsyncs.

| Record | Element | Seat A -> seat B |
|---|---|---|
| 0 | `Begin` | `x = 142 -> 104` |
| 3 | `Run` | `x = 142 -> 180` |
| 6 / `0x4E` / `0x4F` | roster panels | `y = 236 -> 170` |

The two chips unfold from the cluster centre and the panels rise from under
the screen.

**Chip order.** `Begin` is drawn over `Run` while the two overlap. Each chip is a text actor that queues its plate and then its label, and the later chip walks first in the ordering table. `gaza2_card_first_menu`'s table, taken with the pair still folded together, holds `Run`'s plate pieces and glyphs ahead of `Begin`'s, so `Begin`'s plate covers the left of `Run`'s, label and all. The port draws the plates last chip first and cuts each label where an earlier chip's plate is over it (`engine-ui::battle_command_ui::chip_plate_rect`).

**D-pad glyph.** The D-pad glyph is not drawn while the chips are moving. The menu SM runs the glide stepper ahead of its state switch and leaves without dispatching while the stepper reports a glide in flight (`jal 0x801D9BBC` at `0x801D0B2C`, `bne s0,zero` at `0x801D0B38`, the exit at `0x801D0BA0`), and the glyph is drawn by the state's own arm (`FUN_801DB8F4(0x98, 0x58)` at `0x801D1030` for `0x1E`). The older of `koru_strip_forced`'s two ordering tables holds `Begin` and `Run` five pixels short of their seats, the panel nine rows short of its own, and no glyph packet.

The same holds at every change between the states that draw the glyph. Each of `0x28`, `0x78` and `0x50` calls the leaf first thing (`0x801D118C`, `0x801D16EC`, `0x801D1D84`), and each change between them runs a sub-draw step whose records glide: step `0x2A` slides `Auto` / `Command` in from `168` right of their seats while the ring's other arms leave, and step `9` or `0x2C` slides the arts entry's four chips in the same way. A PCSX-Redux film of `battle_menu_rugi_barra_retail` (`CROSS`, `LEFT`, `RIGHT`) drops the glyph for eighteen vsyncs at each change while the chips move and puts it back at the same position and size once they land.

Port: `battle_hud::battle_chip_dpad_visible` reads the surface hold beside the prompt and ring glides. `ArtsCommandInputSession::step_glides` runs on a held battle pass, so the arts chips land as the hold opens, as in retail. `battle_chip_offsets` slides the attack-mode prompt's chips in over the hold.

<a id="the-ring-opens-on-a-glide"></a>

## Command ring opening

The command ring slides in as the round prompt leaves. Step 1 is `[12][1][4]` with pairs
`09/0 0A/0 08/0 0B/0 01/0 05/0 06/1 4E/1 4F/1 07/0 1A/0 52/0`, run by the
round prompt's confirm arm (`jal 0x801D388C` at `0x801D109C`):

| Record | Element | Seat the step starts from -> seat it lands on |
|---|---|---|
| 9 / `0x0A` / 8 / `0x0B` | the four ring arms | `x = seat + 168 -> seat` (`328 -> 160` for record 9) |
| 1 | `Begin`, now the tab | `(104, 88) -> (16, 14)`, from the prompt's own `Begin` seat |
| 5 | `Run` | `x = 180 -> 328`, off the right edge |
| 6 / `0x4E` / `0x4F` | roster panels (mode `1`) | `y = 170 -> 236`, sinking |
| 7 | the bar | `y = 236 -> 194` |
| `0x1A` | the plaque behind the tab | `y = -24 -> 14` |
| `0x52` | the AP plate | `x = 328 -> 208` |

<a id="the-rounds-confirm-leaves-on-a-glide"></a>

## Round confirm closing

When the round's commands are confirmed, the confirm screen slides off rather than vanishing. `Begin` on the commit confirm `0x6E` stores `ctx[+0x06] = 0xFE` and runs step `0x24`, or `0x29` when no member is left to log (`0x801D31AC..0x801D31DC`). The flee confirm `0x32` runs step `0x25` (`0x801D1144..0x801D1150`). Every pair is the exit's own twin record:

| Record | Element | Seat the step starts from -> seat it lands on |
|---|---|---|
| `0x12` | the left chip, gold plate, record `0x10`'s `Begin` / `Escape` | `x = 92 -> -56`, off the left edge |
| `0x14` | `Reselect`, blue plate | `x = 180 -> 328`, off the right edge |
| `0x3F` / `0x40` | the `Begin` / `Run` tab | `y = 14 -> -24`, off the top edge |
| `0x2B..` (mode `1`, step `0x24` only) | every commit-log row | one display width left of its rest seat; the first row ends on `y = 0xAA` behind a Spirit second commit ([the rows' seat A](../battle-command-flow.md)) |

The gate holds the `0xFE` arm until the records land. On the pass after, its handle reset (`FUN_801D99BC` at `0x801D31E8`) removes them with every text actor and the action SM starts. A capture on that pass reads an empty glide table and a running action, while the displayed frame, two passes older, still shows the chips leaving: `nilboa_koru_pre_dead_end_crisis` (step `2`) draws them fourteen vsyncs in, and `taiku_topaz_pre_hyper_heal` (step `3`) fifteen. The older ordering table of each holds them landed at `(-56, 88)` and `(328, 88)` and the log `320` left of its seats.

Port: `World::arm_round_execution` raises `BattleState::commit_exit` beside the hold, `begin_round_execution` clears it, and `engine-battle-hud`'s chip, tab and log projections draw the exit off it (`battle_commit_exit`), so both hosts slide the confirm off. The hold itself is the surface hold's, and the exit changes no input window. The retail-compare image child takes it from the older ordering table (`hud_glide::commit_exit_pool_seat`).

<a id="a-spirit-turn-raises-its-gauge-on-a-glide"></a>

## Spirit gauge opening

A Spirit turn raises the AP bar and the AP plate with the actor plaque, over the same sixteen vsyncs. The Spirit arm of the action seed sizes the bar (record `0x0F`) off the acting member's AGL less 6 and raises it with the plate (record `0x52`), both with mode `0` on the seed pass (`jal 0x801D8DE8` at `0x801E2FD4` and `0x801E2FE0`). The bar rises `y = 234 -> 192` and the plate slides `x = 328 -> 208`. The port runs both on one glide (`BattleState::spirit_gauge_glide`, `BattleState::spirit_gauge_glide_offsets`), which the arts-entry chrome builder offsets the Spirit view by.

<a id="a-retired-record-keeps-its-last-elapsed"></a>

## Finished glide records

A finished glide record keeps its target, its start and the `elapsed` of its last in-flight pass; only `total` reads zero. The stepper snaps a record whose remaining `total - elapsed` is within the frame step without writing `elapsed` (`0x801D9C20` branches to the snap, which jumps to the retire at `0x801D9D1C` past the `sb v0,0x1(a1)` at `0x801D9C44`).

<a id="the-steppers-return-holds-the-pad"></a>

## Input hold during glides

The command menu reads no button while a HUD element is still moving. `FUN_801D9BBC` returns a value that the menu SM reads as "a glide is still up":

- it is seeded from the first live record's flag byte `+3`
  (`0x801D9C00..0x801D9C08`), which is `ctx[+0x1B]` at spawn
  (`lbu a2,0xa(s1)` at `0x801D93C0`) - `1` from the round reset
  (`0x801D88FC..0x801D8900`), cleared only around the arts entry's own spawns
  (`0x801D3D40`);
- every record still in flight after its step rewrites it to
  `total - elapsed + 1` (`0x801D9D04..0x801D9D18`);
- a record that lands leaves it alone and retires (`sb zero,0(a1)` at
  `0x801D9D1C`).

So the pass a glide lands on still returns the flag, and the first zero return
is the pass after. The menu SM's pre-dispatch block acts on it:

```text
s0 = FUN_801D9BBC()                              ; 0x801D0B2C
if s0 != 0 || ctx[+0x26A] != 0 {
    if s0 < 6 && s2 != 0 && ctx[+0x884] == 0 && _DAT_800846C8 == 0 {
        ctx[+0x884] = s2                         ; 0x801D0B5C..0x801D0B98
    }
    ctx[+0x6B2] = s0; return                     ; 0x801D0B9C..0x801D0BA4
}
if ctx[+0x6B2] != 0 && stage_id != 0 {           ; 0x801D0BA8..0x801D0BCC
    ctx[+0x6B2] = 0; return
}
...
if s2 == 0 && ctx[+0x884] != 0 { s2 = ctx[+0x884] }   ; 0x801D0C1C..0x801D0C3C
ctx[+0x884] = 0                                  ; 0x801D0C58
```

No state arm runs under a glide, so nothing reads the pad and the state's own draws are not issued. One press can be remembered. A press made while the return is under `6`, that is, in the last passes of the glide and the pass it lands on, is kept in `ctx[+0x884]`, one press only, and only under the Battle Command option's directional-buttons value (`_DAT_800846C8 == 0`). The first dispatched pass reads the kept word when it has no press of its own, and the word is cleared either way. A battle with a stage module paged in (`_DAT_8007B64A != 0`) uses one more pass clearing `ctx[+0x6B2]` before it dispatches.

Port: `BattleState::round_prompt_glide` and `ring_open_glide` start where the round prompt opens (`World::open_battle_command`, `arm_round_open_prompt`) and where `Begin` opens the ring (`World::tick_battle_command`). `BattleState::step_action_plate_glides` steps them with the action plates and keeps the stepper's return. `World::battle_command_glide_gate` is the pre-dispatch block, ahead of every command surface in the battle tick, and `World::take_command_pad_buffer` gives the round prompt and the ring the kept press. Both hosts get the positions from `battle_hud::battle_round_prompt_panels_dy`, `battle_chip_offsets`, `battle_chip_dpad_visible`, `battle_begin_tab_offset`, `battle_ring_ap_plate_dx` and the two plate offsets (`battle_action_plaque_dy`, `battle_readout_bar_dy`).

Differences from retail:

- the port reads a press on any vsync of an ungated frame, where retail's menu
  SM reads one a pass;
- the `ctx[+0x26A]` term of the exit is not modelled;
- `Run` sliding off the right edge as the ring opens is not drawn;
- the steps past the ring glide off the step table
  ([every step's glide](step-glides.md#every-steps-glide)), on the hold they cost: every
  `ctx[+0x06]` edge runs a sub-draw step whose records glide sixteen vsyncs
  (every step the menu SM runs has at least one pair with mode bit 1 clear;
  the `0x50` screen's own presses use the empty step `0x0B` and hold
  nothing). The hold is `BattleState::surface_hold_glide`, raised by
  `BattleState::set_battle_flow` on every edge into a surface, and by the
  commit that walks to the next member's ring without moving the byte.
  `0xFE`'s step counts too: `Begin` and the `0x32` Run confirm store it and
  the action SM starts on the pass after the records land
  (`BattleState::round_armed`, `World::arm_round_execution`);
- a press the item, magic or arts window would read on the first dispatched
  pass after its hold is not parked for it. Only the ring's surfaces read
  `World::take_command_pad_buffer`.
