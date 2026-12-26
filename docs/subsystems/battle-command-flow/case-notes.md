# Battle command flow: case notes

Recordings behind the rules in [`battle-command-flow.md`](../battle-command-flow.md).

## Press timing films

PCSX-Redux films at step `3` (frames of `530..650` hblanks, `k = 2`) give the delay from a press to each surface's cue. It is three vsyncs for a press three before a frame opens, two for one two before, and four for one a vsync before:

| State | Presses | Cue | Retail dt | Retail-faithful port |
|---|---|---|---|---|
| `battle_menu_rugi_barra_retail` (round prompt `0x1E`) | Right, Left | `0x20` | `3`, `3`; `2`, `4` | same |
| `battle_auto_prompt_gaza2_retail` (`0x78`, then the arts entry) | Right, Left, Right, Down, Up, Cross | `0x20` | `4` each | same |
| `battle_target_cursor_rugi_barra_retail` (target cursor) | Right, Left, Right, Left | `0x21` | `4`, `4`, `4`, `3` | same |
| `battle_item_window_gaza2_retail` (item window `0x3C`) | Down, Up, Down, Up | `0x21` | `4`, `4`, `3`, `2` | same |

The port column is a `play-window --retail` child on the state's own cost ring and frame phase. The three states a menu drive reaches take the seats every gate film takes (`LEGAIA_BATTLE_COST_RING`, `LEGAIA_DIAG_CAST_SEQ_PASS_LEFT`, the phase read off the recording's first ring push less its whole vsyncs of cost), and the frames after the gate run on the step the port prices. `battle_menu_rugi_barra_retail`'s child has no drive and so no gate to seat on, and is placed on the recording's grid with `LEGAIA_DIAG_BATTLE_STEP_AT`. A film off the phase shows its cues a vsync either side.

## Tutorial prompts and input

A retail capture shows that a [tutorial prompt](../battle-command-flow.md#what-a-prompt-holds) does not take input. On `s5_tetsu_battle` with no input, the lesson-0 intro (key `1`, style byte `0x44`) and its dark explainer (key `2`, `0x43`) register at flow `0x1E` and stay for 400 vsyncs with `ctx[+0x6B0] = 0`. A single Left press then takes `Begin` (`0x1E -> 0x28`) with both still up, and the ring's step drains them. Left on the ring takes `Attack` and Left on the attack-mode prompt takes `Auto` the same way, under the prompts of `0x28` and `0x78`, and Cross on the target cursor commits.

The same capture shows when a prompt appears: the round prompt's glide returns `0` at vsync 493 and the pair registers at 495.

## Flesh arena effects

A PCSX-Redux run from `cort_evolved_card_first_menu` shows the two [effect trees](../battle-command-flow.md#the-arrival-re-dresses-the-arena) of the changed arena running in retail. Per frame there is one `MoveImage` of `(0x340, 3, 0x3F, 0xBC)` onto `(0x340, 0)` plus a three-row `LoadImage` at `(0x340, 0xBC)` (the scroller, `ra = 0x80022EAC` / `0x80022EE4`), and one `LoadImage` of `(32, 479, 16, 1)` from `FUN_80019D50` (`ra = 0x8001A038`).

The palette part is the record `0x80078760` (`+0x48`), render mode `3`. Its hue add `+0x90` climbs `0x0C` per three-vsync frame to `0x100` and falls back below zero, so the flesh palette moves through a hue range of about 256 degrees roughly every 130 vsyncs. Battle init leaves the row at its disc values.

## Flow state `0x0C` in the evolved-Cort fight

`scripts/pcsx-redux/autorun_w4d_cort_flow_writer.lua` watches the [flow byte](../battle-command-flow.md#flow-0x0c-is-the-boss-stage-modules-baton) from the pre-battle field state:

| vsync | Event |
|---|---|
| 291 | game mode reaches `0x15`; `_DAT_8007BD24` = `0x800EB654` |
| 444 | `0x80051C94` (battle init) writes `0x00` |
| 507 | `0x801D0DDC` writes `0x0A` |
| 510 | `0x801D0DE4` writes `0x0B`, then `0x801D0E0C` writes `0x0C` in the same frame |
| 631 | loader-B tracker `0x8007BC4C` goes `0x05` -> `0x49`; slot B's head matches the in-fight state |
| 3717 | `0x801F713C` (`ra = 0x800564A0`, tracker `0x49`) writes `0x0B`; `0x801D0EB8` writes `0x14` the same frame |
| 3719 | `0x801D0ED4` writes `0x1E` - the state the in-fight capture is parked on |

The final store lands 3207 vsyncs (about 53 s) after the flow byte reached `0x0C`, with no input. `ra` names SCUS `0x800564A0`, the side-band pass `FUN_80056208` that ticks the module. Holding each of the ten pad buttons for 60 vsyncs, twice around, produces no write to the byte.

The same probe extended with a phase-change log (pad-free, from `cort_evolved_pre_battle`) times each phase in vsyncs:

| Phase | Starts at vsync | Lasts | Countdown units | Step read |
|---|---|---|---|---|
| 0 | 291 (mode `0x15`; the module pages in near 631) | 624 | camera `1280 -> 0xC00` | 4 |
| 1 | 915 | 283 | `0x80` | 3-4 |
| 2 | 1198 | 944 | `0x100` | 4 |
| 3 | 2142 | 660 | `0x100` | 4 |
| 4 | 2802 | 256 | `0x100` | 4 |
| 5 | 3058 | 479 | `0x1E0` | 4 |
| 6 | 3537 | 181 | `0xB4` | 2 |

Phases 4 to 6 run at one unit a vsync. Phases 1 to 3 (the drop, the descent trail and the landing, which spawn records every eighth frame) run at a quarter to a half of that. The step the module reads stays at `4` while a pass takes up to fifteen vsyncs, so the countdown spans more vsyncs than it has units. The capture's long frames are not priced in the port, so its arrival ends sooner than this capture's about 3400 vsyncs from mode `0x15`.

Two points matter when re-running the probe. Exec breakpoints on slot-B addresses are not attributable on their own, because the same addresses are live code in whichever module is resident (the breakpoint at `0x801F713C` fires five times in the first thirteen vsyncs while the 0900 co-resident holds the slot), so read hits beside the loader-B tracker. The wait is longer than a 3400-vsync capture window, so a shorter run stops before the wait ends.
