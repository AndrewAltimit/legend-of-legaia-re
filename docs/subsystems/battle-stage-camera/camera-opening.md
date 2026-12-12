# Battle camera: the opening and the menu framings

Part of [battle stage and camera](../battle-stage-camera.md): the opening's `rand()` order, the battle-entry fade and the menu framings (cases 9, 0, 1, 3).

## The opening's `rand()` order

Three parts of the order come from the disassembly, and the engine runs them (`WorldToggles::battle_opening_rand_order`, on):

- the stage loader `FUN_800513F0` runs on the frame driver's first pass at entry counter `0x84` or more (`sltiu v0,a0,0x84` at `0x80046F04`, `jal 0x800513f0` at `0x80046F74`), behind that pass's discarded draw (`0x80046D2C`), so the idle phases and the formation roll take the words after every opening pass's discard;
- the initiative seeder `FUN_801DA780` runs from the flow's round start (state `0x14`, `jal 0x801da780` at `0x801D0ED8`), behind the sweep and the name hold, not at battle entry;
- a back attack's round starts on the pass its intro timer expires (state `0x0B`'s `ctx[+0x290] == 1` arm, `0x801D0E78..0x801D0E8C`), where a plain open stores `0x14` and seeds a pass later.

How many discards precede the loader is the step of the sweep's first pass: `5` on a step of `1`, `4` on `2`, `2` on `4` (`entry_stage_load_pass`). That step is the one the intro's completion frame leaves in `0x1F800393`. The intro tick stores mode `0x14` on that frame and, for a sound set of `0` or more, attaches the bundle its phase 2 read (`FUN_8001E54C(5, ..)` and `FUN_80026478`, `0x801CF8FC..0x801CF930`); the game-mode transition `FUN_80016230` then zeroes the cost ring and leaves the step byte alone. The attach walks the bundle's chunk chain and copies its header and score chunks a byte at a time (`FUN_8001A8B0`, six instructions and two accesses a byte, `14` PCSX-Redux cycles), and the bodies go to the SPU by DMA.
On the retail interpreter (`crates/retail-exec`, resumed from `noaru_field_card_walk` on its walked pad), the completion frame of the `noaru` random fight reads `224` hblanks: `126.9` in the completion arm, `117.2` of them the copies of bundle `0x36F`'s `17964` header and score bytes, and the rest the intro's own work, as its last whole frame reads `108`. PCSX-Redux reads `233` and `110`. Grade `disassembly` + `capture`.

The tile shatter's own work on that frame is its records. Every frame the tile tick `FUN_801D0D24` walks all `256` records through `FUN_801D0E54`, which returns at once for a record whose progress `+0x00` has reached `0x1000` (`slti v0,v0,0x1000` at `0x801D0E84`) and otherwise builds a ten-primitive object and hands it to the dispatcher `FUN_80043390`.
On the retail interpreter (the walked `noaru` fight) a drawn record costs `2343..2350` PCSX-Redux cycles on every step-`1` frame (`1013` the build, `1336` the dispatch) and a retired one `48`; every step-`1` intro frame less its records reads `53.7..54.9` hblanks.
Which records still draw is the seeder's delays: a record starts on the first clock past `delay / 60` and retires `64` clock units later, and the completion arm runs on the first frame whose clock is past `DAT_801D2458` (`slt` at `0x801CF8C8`), clock `133` on the shatter's step-`1` tail.
Replayed off the seeder's stream word (`0xF811322C`), the kernel's walk draws `35` records at clock `133`, the interpreter's count, and on retail's own clock sequence its last dozen frames' counts match as well. Grade `disassembly` + `capture`.

The engine prices the frame as the attach (`frame_clock::battle_bundle_attach_cost`, the copied bytes of each battle bundle pinned against the disc) plus the intro's own work: for the shatter its base, its records at the emitter's cost and the vblank interrupt the frame spans (`frame_clock::shatter_completion_work`, the drawn count from `battle_intro_tiles::shatter_live_at_completion` off `BattleState::intro_rand_state`), for the spin-up a capture constant (`frame_clock::intro_completion_work`). It opens the sweep on the step the frame reads (`World::seat_opening_first_step`):

| Entry | Intro style | Bundle | Retail frame | Engine price | First step |
|---|---|---|---|---|---|
| `rim_elm_queen_bee_battle` | tile shatter, sub-style `2` (`96` records) | `0x36F + 4` | `437` | `394` | `2` |
| `vozz_genesis_tree_songi` | spin-up | `0x370` | the clamp | `753` | `4` |
| `noaru_field_card_walk` (random fight) | tile shatter, sub-style `0` (`35` records) | `0x36F` | `233` | `236` | `1` |
| `karisto_fight` (random fight) | tile shatter | `0x36F` | `237`, `238` | by its records | `1` |
| a `map01` random fight | tile shatter | `0x36F` | `239` | by its records | `1` |

With the step and the three parts in, the Queen Bee's `--rand-callers` recording draws site for site from the species order (vsync `233`) through the round start (`545`) and its first round's picks to vsync `615` (`167` draws, `9` with the parts lowered), where a later, unrelated draw parts; the walk film's rand ratchet reads `8` of `10` (`4`). The `noaru` fight deals its five discards, the loader's five words and the round start's three initiative rolls to retail's sites, in retail's order. The opening's passes are priced by `World::stage_pass_frame_cost`, and the passes from the loader to the round start match retail's count on all three. Grade `disassembly` + `capture`.

What is left moves no step:

- The Queen Bee's completion frame reads `43` hblanks over its price (`437` against `394`), and most of it is one interrupt. A PCSX-Redux profile (`autorun_field_frame_profile.lua` on `FUN_801CF5BC`, `FUN_801D0D24`, `FUN_8001E54C` and `FUN_80026478`) puts `39.8` hblanks of that frame in the exception handler, `37.3` of them in one vblank: the first after the attach, whose sequencer tick plays the new score's opening events, where an ordinary vblank takes `12` and a shatter frame under `263` takes none. The attach itself is `223.7` of its own work against `220` priced, and the shatter `163` beside `9` for the frame around it. The step holds either way: `394` and `437` both read `2`. Grade `capture`.
- The spin-up's work is measured, not priced: `575` (Songi alone, whose frame clamps). So are the scatter's (`464`, `512` and `589` by sub-style), the curtain's (`202`) and the swirl's (the ring's clamp), on one walked `map03` fight whose init was handed another first monster: they open the fight on steps `3`, `2` and `4`. Grade `capture` (poked input).
- A shatter fight whose records keep the frame past the `0xF0` rung opens on step `2`, as retail's would: sub-style `0`'s delays run to `rand() % 5000`, so a fight with many late-starting records draws more than the walked fights' `35`. Sub-style `1` (`rand() % 4000`) retires every record by clock `131` and prices `71` with the attach beside it.
- The Queen Bee's sound set is `4`: its ambush record, `town0c` `P1[21]`, runs `35 04 00 07` (op `0x35` sub-op `7`, the set's only script writer, `0x801E01DC..0x801E0208`) and then `50 00` and `3E FF 03`, and the intro's phase 2 reads the set after it. The library's in-battle `battle_town01_queen_bee_strike` holds `0` because it is another path to the same monsters: a `town01` region row the battle harvest forced (`autorun_battle_harvest.lua` `LEGAIA_WANT`), on which no record ran after the scene entry zeroed the set (`0x8003B4F8`). Grade `disassembly`.
- `vozz_genesis_tree_songi` draws site for site from the trigger through its round start: an op-`3E` entry stores mode `8` on the frame after its arm, as a walked roll does, since the arm only points the SYSTEM entity at the row and the entity SM's state-`1` arm stores the mode (`0x801DA724`), and the field walks its lists on that frame (the Genesis tree's ambient emitter draws its `84` words at vsync `1852..1854`). The engine takes that lead for an op-`3E` entry and runs the field's lists through it (`EncounterState::scripted_store_lead`, `World::battle_intro_owns_frame`). Grade `disassembly` + `capture`.
- With the load pauses kept the fight stands on the battle load as retail's does, `37` vsyncs ahead of the first pass and `95` to `125` inside the stage loader's ([the battle load](../battle-stage-camera.md#the-battle-load)), within `5` vsyncs of six filmed entries. The party's assembly is a count of its members, not a decode of their own files. Grade `capture`.

The spin-up's completion frame is its emitter's walk. `FUN_801D0370` builds a packet and its rotation for every one of its `0x488` records each frame (`slti v0,s8,0x488` at `0x801D077C`) and tests the colour word's top byte only after (`0x801D052C..0x801D0534`); an expired record skips the projection, a live one runs `FUN_8005BAC8` and links. A moving record's colour falls `0x50505` a frame (`0x801D0564..0x801D0570`) and expires on its twenty-sixth, so at the step-`3` pace its own frames keep most of the grid still draws when the clock passes `DAT_801D2458`.
On PCSX-Redux (`autorun_field_frame_profile.lua` through `vozz_genesis_tree_songi`'s trigger, recordings in `captures/film-retail/_w76-s4c/`) the walk costs `394..482` hblanks a frame and `413.5` on the completion frame, beside the attach's `179.7` and about `157` for the rest of the frame driver's work, which is the `575` the engine prices the spin-up's work at. The retail interpreter run on the seeder's own grid at that pace (`intro_particles::the_spin_up_walk_prices_its_completion_frame`) reads the same rise and fall and `431..433` on the completion frame over four seeds, about a third of the records expired: the walk does not move with the fight's draws, so one constant prices it. Grade `disassembly` + `capture`.

## The battle-entry fade

Every fight comes up through a full-screen fade, and it is not the
transition's. Battle init `FUN_80055B6C` spawns a fade actor holding the
screen (`0x80055F2C..0x80055F8C`: duration `1`, `0xFF` held, hold `-1`,
id `1`) and keeps its pointer at `gp+0xA28` (`0x8007BD40`). On the frame
driver's stage-load pass (counter `>= 0x84`, above) the driver kills it
(`lw v0,0xa28(gp)` / `ori v1,v1,0x8` at `0x80046F50..0x80046F64`) and the
stage loader spawns its replacement (`0x80051C98..0x80051D2C`): a `0x14`-frame
ramp from `0xFF` to `0`, hold `1`, id `1`.

Both templates take their kind from `_DAT_8007B8FC`: `1` when it is set,
else `2`. The intro overlay's init stores it beside each style's seeder
(jump table `0x801CE840`): set on the spin-up and swirl arms and on the
scatter arm when `DAT_801D2464 >= 2` (`0x801CF114`), cleared on the others
(`0x801CED70`, `0x801CEFE8`) - exactly the styles whose
[tail ramp](../cutscene.md#the-fades-second-argument-is-a-blend-mode-not-a-depth)
is additive. Kind `1` is `B + F` and kind `2` `B - F`, so a fight after a
white-out holds white and fades in from white, and every other fight does
the same from black. The loader clears the word after its spawn
(`0x80051D44`).

The new fade first ticks on the pass after its spawn. Both PCSX-Redux openings
(`gaza2_card_battle_init` at frame step `3`, `cort_evolved_card_battle_init`
at `2`) hold the block 18 units into its ramp at counter `0x97` - level `25`
in RAM, `102` and `76` on the displayed frame two passes older - which is the
passes from `0x85` alone, six on a step of `3` and nine on a step of `2`: the
loader's own pass leaves the counter at `0x85` and the fade unstepped.

Port: `World::battle_entry_fade_draw`, which `World::screen_fade_draws` leads
with, so both hosts draw it. The held fade is the stage load still pending;
the loader's ramp is `BattleState::entry_fade`, spawned in
`World::run_battle_stage_load` and stepped with the other fade actors from the next pass.
`legaia_render_kernels::battle_intro_styles::intro_leaves_white` is the
`_DAT_8007B8FC` store, latched when the transition resolves its style.

The same loader pass hides the evolved Cort: for formation `0xB5` it blanks
actor-table slot 3 (`0x801C937C`), colour word `+0x04 = 0` and
`+0x21C = 0xFF` (`0x80051990..0x800519BC`), the hide
[PROT 0968](../battle-command-flow.md#what-the-two-boss-stage-modules-do-overlays-968--969)'s phase 1 lifts.

## Menu framings (cases 9, 0, 1, 3)

"A battle menu is open" does not select the close-up. The menu driver
`FUN_801D388C` arms both cases: `0x801D475C` / `0x801D53B8` pass `a1 = 0`,
`0x801D4908` / `0x801D5688` pass `a1 = 9`, and the battle tick arms case `9`
itself at `0x801D0E98`. The library's battle captures, keyed on the
command-flow byte `ctx[+0x06]`, show which surface takes which:

| `ctx[+0x06]` | Surface | Framing |
|---|---|---|
| `0x1E` | the round's Begin / Run prompt | case 9, both rows in frame |
| `0x28` | the member's command ring | case 0 on the member |
| `0x50` | the member's arts input | case 0, the same pose |
| `0x6E` | the commit confirm | case 9 again, after the submenu-exit swing |

**Case 9 follows the formation.** `FUN_801D0748` re-arms it per tick, so
`max(span * 3, 0x800)` and the bounding-box centre are rebuilt from the live
actor table. An attacker walks most of the way to its target during the
approach, collapsing the span onto the `0x800` floor; the depth has to recover
when it walks back.

**Case 0 is the member's.** The captures span Vahn, Noa, Gala and two Delilas
fighters on seats 0, 1 and 2, each on its own per-character height (`1152`,
`960`, `1408`) and its own seat as focus. The close-up holds from the ring
through the pickers it opens (the item and magic windows `0x3C` / `0x46`). A
commit lands on the next member's ring (`0x28`) or on the confirm (`0x6E`),
never on the round prompt, so between two members the camera stays in case 0.
The menu driver re-arms it with `a0 = ctx[+0x13]`, the member now commanding
(`lbu a0,0x2(s4)` with `s4 = ctx + 0x11`, at `0x801D4758` and `0x801D53B4`).
Port: `battle_cam_inputs`'s `member_surface_open` keys the phase on the ring
session as well as the submenu sessions, and `BattleCamera::set_actor` re-arms
the close-up when the actor changes under it. The item window carries no member
of its own and frames the member whose ring opened it.

**The target cursor is cases 1 and 3.** The menu driver re-arms `FUN_801D5854`
on every cursor step against the cursor's scope. The Attack command's
cursor steps `0x0C` / `0x2D` / `0x30` (the arts entry's confirm, the prompt's
`Auto`, and the ring's Attack arm under the `Automatic` option) jump to `0x801D43C0`, case `1` on
the commanding member. The `Auto | Command` prompt `0x78` itself is case 0:
its opening step `0x2A` (`0x801D3980`) and the arts entry's cancel `0x2F`
take the shared tail without a framing call, leaving the ring's close-up, and
the cursor's cancel `0x2E` (`0x801D4758`) re-arms case 0 on the member
(step table `0x801CE880`; `arts_input_start_gala_nail`). The item /
magic cursor steps switch on their scope argument: one enemy takes case `1`,
one party member case `3` on that member (`lbu a0,0x1dd` at `0x801D43F0`), and
a whole side cases `4` / `5`, which leave the framing as it stands.

Run step by step off the disc in the retail-exec interpreter, with every call but
`FUN_801D5854` stubbed, the driver's fifty steps arm these framings (`m` = the
commanding member `ctx[+0x13]`, `t` = its cursor target `actor[m][+0x1DD]`):

| Steps | Framing |
|---|---|
| `0x00`, `0x02`, `0x20`, `0x22`, `0x23` | case 9 (selector `0`) |
| `0x01`, `0x0E..=0x11`, `0x13`, `0x15`, `0x17`, `0x1A`, `0x1C`, `0x1E`, `0x21`, `0x26`, `0x2E`, `0x31` | case 0 on `m` |
| `0x0C`, `0x0D`, `0x14`, `0x2D`, `0x30` | case 1 on `m` |
| `0x18` | case 3 on `t` |
| `0x12`, `0x16`, `0x1D` | by scope: `0` case 1 on `m`, `1` case 4, `2` case 3 on `t`, `3` case 5, past it none |
| `0x19`, `0x1B`, `0x1F` | by scope: `0` case 1 on `m`, `1` case 3 on `t`, `2` case 4, `3` case 5, past it none |
| `0x03..=0x0B`, `0x24`, `0x25`, `0x27..=0x2C`, `0x2F` | none |

The two scope-switched groups read the scope's `1` and `2` the other way round.

- Case 1 (`0x801D5A6C..0x801D5B04`) takes its bearing from the cursor's target
  to the camera's current focus word `-_DAT_80089118/20`. With the target dead
  ahead on the seat axis that is yaw `0` - the "submenu exit" swing in the
  trace table.
- Case 3 (`0x801D5BD4..0x801D5C54`) is case 0 turned onto the ally: `TR.x = 0`,
  yaw base `0x900`.

Port: `BattleCamPhase::TargetEnemy` / `TargetAlly` over
`battle_cam_script::CursorFraming`, filled by `engine-core::battle_cam_inputs`
from the live picker for both hosts. No library save state is parked on the
cursor, so this framing rests on the disassembly and the trace's swing pose.
