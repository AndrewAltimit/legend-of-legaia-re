# Battle command flow and stage overlays

This page covers how the player enters commands in a battle. The command-flow state machine in `FUN_801D0748` runs the intro, the round prompt (`Begin` / `Run`), the command ring and its sub-screens, and passes a fully committed round to the [action state machine](battle-action.md) (the "action SM" below). The page also covers the three stage overlays that hook into that flow: the sparring-tutorial prompt machine (extraction PROT 967) and the two Cort boss-stage modules (968 / 969).

Recordings behind the rules are in the [case notes](battle-command-flow/case-notes.md). The port runs the same flow on both play hosts: round prompt, direct-commit D-pad ring, commit log, commit-confirm screen, the tutorial boxes read off the user's disc, and both boss-stage phase machines.

Sections of this page:
[At a glance](#at-a-glance),
[Flow states](#flow-states),
[Command surfaces](#command-surfaces),
[Battle target picker](#battle-target-picker),
[Port](#port),
[The sparring-tutorial prompt machine (overlay 967)](#the-sparring-tutorial-prompt-machine-overlay-967),
[Boss stage modules (overlays 968 / 969)](#boss-stage-modules-overlays-968--969).

## At a glance

| Item | Value |
|---|---|
| Driver | `FUN_801D0748`, battle overlay (PROT 0898, base `0x801CE818`); 2781 instructions |
| State byte | `ctx[+0x06]` (context pointer `_DAT_8007BD24`). Dispatch is a comparison tree at `0x801D0C84..0x801D0DC8`, not a jump table |
| Hand-off to the action SM | `0xFE` stores `ctx[+0x06] = 0xFF`, `ctx[+0x07] = 0` |
| Hand-back from the action SM | its `0xFF` arm stores `ctx[+0x06] = 0x14` and increments the round index `ctx[+0x28A]` |
| Input word | `s2`, the **packed** pad: Left `0x8000`, Right `0x2000`, Down `0x4000`, Up `0x1000`; confirm mask `_DAT_800846D0`, cancel mask `_DAT_800846D4` |
| Command-step helper | `FUN_801D388C(step)` (window choreography per step), cursor step `FUN_801D32BC` |
| Next-member scans | `FUN_801DB81C` (from the current member), `FUN_801DBA04` (from zero) |
| Stage overlays | 967 tutorial hook `FUN_801F6B70`; 968 arrival `FUN_801F69F4`; 969 form transition `FUN_801F69D8`; all ticked by the SCUS side-band `FUN_80056208` |
| Port | `engine-battle-menus::battle_input`, `engine-battle-menus::battle_flow` / `battle_tutorial` / `battle_stage_module` / `battle_sideband`, `engine-ui::battle_command_ui` |

```mermaid
stateDiagram-v2
    state "0x00 init" as S00
    state "0x0A / 0x0B intro timer" as S0A
    state "0x0C stage module owns the frame" as S0C
    state "0x14 round start" as S14
    state "0x1E Begin / Run prompt" as S1E
    state "0x28 command ring" as S28
    state "0x32 run confirm" as S32
    state "0x3C item window" as S3C
    state "0x46 magic window" as S46
    state "0x78 Auto / Command prompt" as S78
    state "0x50 arts entry" as S50
    state "0x5A target cursor" as S5A
    state "0x6E commit confirm" as S6E
    state "0xFE round armed" as SFE
    state "action SM runs the round" as ACT
    [*] --> S00
    S00 --> S0A
    S0A --> S14: timer expired
    S0A --> SFE: back attack
    S0A --> S0C: Cort arrival
    S0C --> S0A: module hands back 0x0B
    S14 --> S1E
    S1E --> S28: Begin
    S1E --> S32: Run
    S32 --> S1E: cancel
    S32 --> SFE: confirmed
    S28 --> S3C: Up, Item
    S28 --> S46: Right, magic
    S28 --> S78: Left, Attack
    S28 --> S6E: Down, Spirit on the last member
    S28 --> S1E: cancel on the first member
    S78 --> S5A: Auto
    S78 --> S50: Command
    S50 --> S5A
    S5A --> S28: next member
    S5A --> S6E: last member
    S3C --> S28
    S46 --> S28
    S6E --> S28: Reselect
    S6E --> SFE: Begin
    SFE --> ACT
    ACT --> S14: round over
    ACT --> [*]: battle-end signal
```

The item and magic windows commit through their own target sub-cursors (`0x5B..0x5E`, `0x64..0x67`), which return to the ring for the next member or raise `0x6E` after the last; the diagram folds those into the window states.

<a id="the-battle-open-flow---ctx0x06-from-the-intro-timer-to-the-first-swing"></a>

## Flow states

### Command-flow byte `ctx[+0x06]`

<a id="the-command-flow-byte-ctx0x06---what-the-hook-table-indexes"></a>

`ctx[+0x06]` holds the current state of the command flow, `FUN_801D0748`; `ctx[+0x07]` holds the action SM's. Both are bytes in the same context struct and some values occur in both with different meanings: `ctx[7] == 0x64` is `RunBegin`, `ctx[6] == 0x64` is target confirm. The tutorial hook table ([below](#the-sparring-tutorial-prompt-machine-overlay-967)) is indexed by `ctx[+0x06]`.

`FUN_801D0748` has no jump table. It dispatches through a binary-search `beq` / `slti` comparison tree at `0x801D0C84..0x801D0DC8`, and the only `jr` in its 2781 instructions is the `jr ra` at `0x801D32B4`. Its live cases are the 22 constants on this page; everything else falls to the default at `0x801D3290`.

States below `0x1E` handle battle entry and turn setup: `0x00` init, `0x0A` / `0x0B` the intro timer at `ctx[+0x6D6]`, `0x14` turn start (which opens the top menu and falls into `0x1E`). From `0x1E` up the states are the player's command selection, in decimal multiples of ten:

| `ctx[+0x06]` | Handler | On screen | Leaves to |
|---|---|---|---|
| `0x1E` = 30 | `0x801D102C` | `[Begin]` / `[Escape]` turn prompt | `0x28`, `0x32`, `0x6E` |
| `0x28` = 40 | `0x801D1188` | Action-category menu | `0x1E`, `0x3C`, `0x46`, `0x50`, `0x5A`, `0x6E`, `0x78` |
| `0x32` = 50 | `0x801D10F8` | Flee confirm | `0x1E`, `0xFE` |
| `0x3C` = 60 | `0x801D17DC` | Item window | `0x28`, `0x5B`, `0x5D`, `0x64` |
| `0x46` = 70 | `0x801D19F8` | Magic window | `0x28`, `0x5C`, `0x5E`, `0x65`, `0x67` |
| `0x50` = 80 | `0x801D1D84` | Arts command-entry screen | `0x28`, `0x5A`, `0x78` |
| `0x5A` = 90 | `0x801D21CC` | Target cursor | `0x28`, `0x50`, `0x6E`, `0x78` |
| `0x64` = 100 | `0x801D2A00` | Target confirm (item window's own) | `0x28`, `0x3C`, `0x6E` |
| `0x6E` = 110 | `0x801D3024` | All members committed - begin | `0x1E`, `0x28`, `0xFE` |
| `0x78` = 120 | `0x801D16E8` | Auto / Command attack-mode prompt | `0x28`, `0x50`, `0x5A` |

The "Leaves to" column is the exhaustive set of `sb <reg>,0x0(s3)` stores inside each handler's address range (`s3 = ctx+6`, loaded at `0x801D0780`), resolved by constant propagation. Every handler can also fall through without storing (stay put). State `0x46` never stores `0x6E`.

Two of these edges are easy to miss because the state value is loaded in a branch delay slot. State `0x28`'s Left / Attack arm reaches `0x50` directly when option `_DAT_800846C4 == 2`, without the `0x78` prompt: `0x801D15F4 beq s0,v0,0x801D1650` has `0x801D15F8 _li v0,0x50` in its slot, and `0x801D1650 sb v0,0x0(s3)` has that branch as its only predecessor. State `0x46` reaches `0x5E` the same way (`0x801D1C5C bne` / `_li v0,0x5e` in the slot / `0x801D1CDC sb`).

Above the selection states are the target sub-cursors of each window, in two separate runs, `0x5B..0x5E` and `0x64..0x67`. There is no case for `0x5F..0x63`. `0xFE` is a dispatched case ("round armed - run the action SM"). `0xFF` (idle) has no comparison of its own and reaches the default at `0x801D3290` like every other unlisted value.

<a id="the-window-target-sub-cursors"></a>

### Target sub-cursors of the windows

After the player picks a row in the item window `0x3C` or the magic window `0x46`, the flow opens one of four target states per window. The choice depends on the target flags, byte `+2` of the item effect record or the spell record (`0x40` the enemy side, `0x20` every target on it; [item-effect-table](../formats/item-effect-table.md)). The item ladder is `0x801D18E0..0x801D19F4`, the magic one `0x801D1C50..0x801D1D7C`.

| Side, scope | Item | Magic | Target byte `+0x1DD` | HUD step, `a1` | Plate record `0x29` |
|---|---|---|---|---|---|
| one enemy | `0x5B` (`0x801D23F0`) | `0x5C` (`0x801D2590`) | a monster seat, kept if `3..=7`, else `FUN_801DB8B4` | `0x12` / `0x19`, `0` | the monster's name |
| all enemies | `0x5D` (`0x801D278C`) | `0x5E` (`0x801D28C0`) | `9` | `0x12` `1` / `0x19` `2` | adopts record `0x3D`, `"  All"` |
| one ally | `0x64` (`0x801D2A00`) | `0x65` (`0x801D2B3C`) | the caster's seat | `0x16` / `0x1B`, then `0x18` per step | the member's name |
| all allies | `0x66` (`0x801D2DB4`) | `0x67` (`0x801D2EF4`) | `8` | `0x1D` / `0x1F`, `3` | adopts record `0x3E`, `"All Allies"` |

All eight states read the pad the same way:

- The cancel mask `0x800846D4` returns to the window the state came from (`0x3C` or `0x46`) with cue `0x23`.
- The confirm mask commits with cue `0x21`. The flow then goes to the ring `0x28` when `FUN_801DB81C` finds another member to enter, or to `0x6E` when it returns the party count `ctx[+0x00]`.
- The one-enemy states `0x5B` / `0x5C` walk the monster seats through `FUN_801D8D00` on the `0x2000` / `0x8000` masks.
- The one-ally states `0x64` / `0x65` open on the caster's seat, step `+0x1DD` by one and wrap on the party count; a party of one cannot move. Left (`0x8000`) adds one (`0x801D2C34`, past the last seat to `0`) and Right (`0x2000`) subtracts one (`0x801D2CC4`, below `0` to the last seat).
- The all-target states have no cursor to move, but still wait for a second press to confirm.

Retail battle does not check whether an item can help its target. The one-ally walk applies no liveness test, and `0x64` commits the seat it is on (`0x801D2A64..0x801D2AA4`). The copy is removed at the commit through `FUN_80042310` and the applier decides the outcome at the dispatch, so a revive on a standing member or a leaf on a full one uses up the item and the turn for nothing. The field Items screen does check: its confirm asks the validator `FUN_8003FB10` first and buzzes on a seat it cannot help (`0x801D8448..0x801D8484` in `FUN_801D8308`). In the port, `InventoryUseSession` refuses only the wrong side in the battle context.

The all-target steps put a fixed label on the target plaque. `FUN_801D57E8(dst, src)` copies a placement record's seat A, `y`, width, seat B and string onto another, so the label sits at its preset record's disc seats, `(230, 162)` for `0x3D` and `(224, 122)` for `0x3E`, both sliding in from `x = 328`, rather than centred on `0xE8` like a name. The spell steps also relabel the breadcrumb's third tab (record `0x3B`): the spell record's name below id `0x65`, and spell `0`'s, `Magic`, for every Seru spell from `0x65` up (`slti v0,a1,0x65` at `0x801D42FC`).

The port carries all eight states on `BattleFlowState`, and the World sets the flow byte to the one its window's session is in. The all-target states each have a confirm step: the magic window's spells wait on `SpellPhase::SweepConfirm`, the item window's all-allies item on `AllPartyConfirm` and its all-enemies item on `AllEnemiesConfirm`.

Two consumables target enemies. The item catalog carries both descriptor flags, so the Spikefish Flute (`0x99`, `0xE4`), the one consumable that raises `0x5D`, waits on the all-enemies confirm, and the Lippian Flute (`0x98`, `0xC4`) opens the enemy ring `0x5B`. The flutes reach the catalog off the disc's descriptor table on the two ids the item seed reroutes to the summon band (`(id + 0x68) & 0xFF < 2`).

Raising an all-target state writes the side's group code into `+0x1DD`: `9`
for `0x5D` / `0x5E` (`li v0,0x9` at `0x801D1CF8`, stored in the delay slot at
`0x801D1D00`; the item arm joins at `0x801D1CF0`), `8` for `0x66` / `0x67`
(`0x801D1D68..0x801D1D6C`; the item arm stores the caster's seat first, then
joins at `0x801D1D50`). A cancel off any of the four re-picks the first
living monster through `FUN_801DB8B4` (`0x801D27A8`, `0x801D28DC`,
`0x801D2DDC`, `0x801D2F1C`); a confirm leaves the code for the commit, and an
all-target item dispatches on it whatever the number of living seats on its
side. The World does the same (`World::seat_sweep_target`).

The tutorial's hook table covers nine of these ten selection states. The missing one is the magic window: the sparring fight teaches attacks, items, spirit and hyper arts, and never magic. Engine mirror [`engine-battle-menus::battle_flow`](../../crates/engine-battle-menus/src/battle_flow.rs), which carries that cross-check as a test.

<a id="the-state-chain"></a>

### Entry and prompt states

Addresses are in PROT entry 0898 at base `0x801CE818`.

| `ctx[+0x06]` | Arm | Behaviour |
|---|---|---|
| `0x00` | `0x801D0DD0` | init (`FUN_801D84C0`), then `0x0A` |
| `0x0A` | `0x801D0DE0` | party plates + formation banner (`FUN_801D9D3C`); intro timer `ctx[+0x6D6] = 0x5A`, or `0x78` when `ctx[+0x290] != 0`; then `0x0B` |
| `0x0B` | `0x801D0E3C` | count the timer down; on expiry `0xFE` if `ctx[+0x290] == 1`, else `0x14` |
| `0x14` | `0x801D0EC4` | one-frame turn setup; sets `ctx[+0x06] = 0x1E` unconditionally |
| `0x1E` | `0x801D102C` | the round-open `Begin` \| `Run` prompt |
| `0x28` | `0x801D1188` | the four-arm command ring |
| `0x32` | `0x801D10F8` | escape |
| `0x78` | `0x801D16E8` | the `Auto` \| `Command` attack-mode prompt |
| `0xFE` | `0x801D31E8` | round armed; hands the frame to the action SM (`ctx[+0x06] = 0xFF`, `ctx[+0x07] = 0`) |

The prompt at `0x1E` appears once per round, not once per turn. `0x14` is the only way into it, and the action SM's round end (`0x801E67E8`) writes `ctx[+0x06] = 0x14` and increments the round counter `ctx[+0x28A]`. Every round therefore opens with `Begin` / `Run`, and each party member then picks from the ring in turn.

### Opening timeline

<a id="the-opens-timeline"></a>

The command flow starts only after the camera's entry sweep has finished. The frame driver `FUN_80046A20` calls `FUN_801D0748` once its entry counter `gp+0x330` reaches `0xFF` (`0x80046EF8`), called the **park** below. The timeline was measured per vsync on `gaza2_card_battle_init` and on a `karisto_sol_pre_encounter` walk into a random encounter:

| Vsyncs past the park | `ctx[+0x06]` | What happened |
|---|---|---|
| `+0` | `0x00` | the park; the flow still holds `0x00` |
| `+3` | `0x0A` | one pass: `FUN_801D84C0`, stored `0x0A` |
| `+6` | `0x0B` | the composer `FUN_801D9D3C` ran; timer `90` |
| `+97` | `0x14` | the timer expired; the labels are swept |
| `+99` | `0x1E` | `Begin` \| `Run` |

The frame step reads `3` through the first two passes and drops to `2` about
thirty vsyncs past the park, as the loader's frames leave the cost ring
([the battle frame](../../crates/engine-battle-loop/src/frame_clock.rs)); the
timer drains by the step, so it holds its `90` vsyncs either way.

The port runs the same order. `World::begin_battle_round` parks on
`BattleState::battle_open_held` (sweep, `intro_lead_passes`, `intro_names_frames`)
and raises `round_open_pending`, under which the battle loop runs nothing past
the timers; the side-band tick starts the round on the pass the hold has ended.
The formation banner comes up with the names, at the lead's end, and the camera
stays on the sweep's close-in until the round starts. The boss stage
modules' `0x0C` baton keeps its own path.

### Round loop

<a id="the-round-loop---what-re-arms-0x1e"></a>

`0x14` starts a round and is the only writer of `0x1E`:

```text
801d0ec4  lw    v1,-0x42dc(s0)      ; ctx
801d0ecc  sw    v0,0x880(v1)        ; highlight cursor = 0x8000 (the Left arm)
801d0ed0  jal   0x801d88cc          ; per-round actor sweep
801d0ed4  _sb   s5,0x0(s3)          ; ctx[+0x06] = 0x1E   (s5 = 0x1E at 0x801D0C98)
801d0ee4  jal   0x801d388c          ; open the prompt window (a0 = a1 = 0)
801d0ef4  lbu   v0,0x28a(v0)        ; round index
801d0efc  beq   v0,zero,0x801d0f0c  ; round 0 only: the tutorial arm below
```

Every path through `0x14` makes this store, so every round with player input starts on `Begin` / `Run`, and the ring `0x28` is only ever entered from `0x1E`'s confirm at `0x801D108C`.

`0x14` is reached from two different state machines:

- **Battle open.** The intro timer `0x0B` runs down and branches on the
  back-attack byte: `ctx[+0x290] == 1` stores `0xFE` (the party loses its
  first round outright), anything else stores `0x14`
  (`0x801D0E68..0x801D0EB8`).
- **Every later round.** The *action* SM's `ctx[+0x07] == 0xFF` arm, jump-table
  slot `0xFF` of `0x801CED44`. Its whole body is two writes:

```text
801e67e8  lui   a0,0x8008
801e67ec  lw    v1,-0x42dc(a0)
801e67f0  li    v0,0x14
801e67f4  sb    v0,0x6(v1)          ; ctx[+0x06] = 0x14  -> next round's prompt
801e6800  lbu   v0,0x28a(v1)
801e6808  addiu v0,v0,0x1
801e680c  jal   0x801f45a4
801e6810  _sb   v0,0x28a(v1)        ; ctx[+0x28A] += 1   (the round index)
```

`ctx[+0x07] = 0xFF` is stored at `0x801E67E4`, on the arm where the per-round action cursor has passed every living actor. The flow SM ends its half of a round by storing `0xFE` -> `0xFF`, and the action SM ends its half by storing `0x14`.

`0x801E67E8` is reached only through the `jr v0` at `0x801E2AAC`, so decompiled C that does not resolve the table omits the round increment ([`battle-action/state-table.md`](battle-action/state-table.md#0xff-is-the-round-boundary-not-the-battles-end)). A second reader of `+0x28A` confirms that it is the round index: under `_DAT_8007BD0C == 0xB6` (the Muscle Dome match) `0x801D0F94..0x801D0FA4` draws `4 - ctx[+0x28A]`, the rounds remaining.

## Command surfaces

The player chooses from three separate screens, the round prompt, the command ring and the attack-mode prompt. Each is a small cluster of plate chips around a D-pad glyph, and none of them is a scrolling list. Every chip's seat and label comes from the [screen-element placement table](battle-hud/chrome.md#the-widget-class-table---where-every-chrome-sprite-comes-from) plus the two string pools below.

### D-pad menus

<a id="each-surface-is-a-d-pad-map"></a>

Each chip is selected by pressing the D-pad direction it sits on; the face buttons do nothing here. The `s2` test for a chip is the packed direction mask of its arm (packed means byte-swapped against the raw BIOS word; read raw, the masks look like face buttons, see [below](#s2-is-not-the-pad-and-how-a-command-commits)). The D-pad glyph at the centre of each cluster is drawn by `FUN_801DB8F4(x, y)`, the textured-quad emitter, every frame of all three states. As a check, in the `cort_evolved_battle_first_menu` state (`scripts/pcsx-redux/autorun_battle_item_window_capture.lua`) a single Up press opened the item window within three vsyncs while nineteen Triangle presses changed nothing.

| State | Packed mask | Chip | Next |
|---|---|---|---|
| `0x1E` | Left `0x8000` / confirm mask `0x800846D0` | `Begin` | `0x28` (or `0x6E`) |
| `0x1E` | Right `0x2000` | `Run` | `0x32` |
| `0x28` | Up `0x1000` (`0x801D1364`) | `Item` (up arm) | `0x3C` |
| `0x28` | Left `0x8000` (`0x801D1404`) | `Attack` (left arm) | `0x78` / `0x5A` / `0x50` by option `0x800846C4` |
| `0x28` | Right `0x2000` (`0x801D136C`) | Ra-Seru magic (right arm) | `0x46` |
| `0x28` | Down `0x4000` (`0x801D1544`) | `Spirit` (down arm) | commit; `0x6E` on the last member |
| `0x28` | cancel mask `0x800846D4` | - | back to `0x1E` on the round's first member, else the previous member's `0x28` ([the ring's cancel](#the-rings-cancel-steps-back-a-member)) |
| `0x78` | Left / confirm mask | `Auto` | `0x5A` (target cursor) |
| `0x78` | Right | `Command` | `0x50` (directional arts entry) |
| `0x78` | cancel mask | - | back to `0x28` |

With the selection widget up (`_DAT_800846C8` / `ctx[+0x275]`), a direction press only moves the highlight and the confirm press selects it. The pre-dispatch block rewrites `s2` to the highlighted arm's mask on the confirm press, so each handler's direction test also means "take the highlighted chip".

Each handler tests its arms in a fixed order and the first match decides. A diagonal (two directions on one pass), or a direction with the confirm mask, resolves by that order:

| Screen | Test order |
|---|---|
| ring `0x28` | cancel mask, Up, Right, Left or the confirm mask, Down |
| round prompt `0x1E` | Left or the confirm mask, Right |
| flee confirm `0x32` | cancel mask or Right, Left |
| commit confirm `0x6E` | cancel mask or Right, Left or the confirm mask |
| attack-mode prompt `0x78` | cancel mask, Right, Left or the confirm mask |

A ring arm that the member is refused ends the pass on its refusal: a cursed member's Right-and-Down buzzes rather than committing Spirit. The highlight walk orders its own tests Left, Right, Down, Up, and a direction on the arm already lit passes on to the next one (`0x801D0824` / `0x801D08C8` / `0x801D0980` / `0x801D0A38`), so a diagonal whose first arm is lit lights its second. The port follows both orders (`battle_input::walk_highlight`, `battle_input::ring_press_refused`); the differential `crates/retail-exec/tests/command_prompts.rs` runs every prompt over generated pad words against them.

Pressing `Attack` opens the attack-mode prompt. Option `0x800846C4` decides whether that prompt is shown (`0`), skipped straight to auto-target (`1`), or skipped straight to the directional entry (`2`).

### Command commit

<a id="committing-a-command"></a>

<a id="s2-is-not-the-pad-and-how-a-command-commits"></a>

The flow builds one input word, `s2`, before the state switch runs, and every handler tests it. The word is built in one of two ways, depending on whether a selection widget is shown.

The masks are packed throughout, byte-swapped against the raw BIOS word (`engine-field::world_map_panel_host::packed_pad`), so the four directions are Left `0x8000`, Right `0x2000`, Down `0x4000`, Up `0x1000`. Read raw they look like face buttons ([`arts-command-gauge.md`](arts-command-gauge.md) notes the same).

**With a selection widget** (`_DAT_800846C8 != 0` and `ctx[+0x275] != 0`), the pre-dispatch block at `0x801D07FC..0x801D0AC0` moves a highlight and does not pass the press on. A pressed direction stores its mask in `ctx[+0x880]` and stamps `+0x1D = 2` on the matching widget actor (`ctx[+0x1114]` Left, `+0x1118` Right, `+0x111C` Up, `+0x1120` Down), with every other actor set to `1`. `ctx[+0x275]` is how many arms exist, and the Up and Down arms are skipped below `3` and `4` (`sltiu` guards at `0x801D0A24` and `0x801D096C`).

`0x801D0AC4..0x801D0B08` then rewrites `s2`: the confirm mask `_DAT_800846D0` replaces it with the stored `ctx[+0x880]`, the cancel mask `_DAT_800846D4` replaces it with itself, and anything else leaves zero. A handler therefore sees a direction bit only on the frame confirm is pressed.

**Without a widget**, `0x801D0B0C` builds `s2 = _DAT_8007B874 | _DAT_8007B938`, the plain packed pad, and the direction tests are direct presses. The second word is the pad pump's 32-vsync held window, so a button held that long reads as a press on every pass. A held Left therefore walks a whole prompt chain. From `gaza2_card_first_menu` (flow `0x1E`) a PCSX-Redux run holding Left took Begin on the press (`0x28`), then the ring's Attack (`0x78`) and the prompt's `Auto` (`0x5A`) once the window filled, 34 vsyncs in. The port's command word is the same pair (`World::battle_command_s2`): the edge, plus the window on the tick that opens a battle frame, since the flow runs once a pass and the engine once a vsync.

The highlight starts on the Left arm for a new prompt: `0x14` sets `ctx[+0x880] = 0x8000` (`0x801D0ECC`). After that the window opener resets the word to Left only when the flow reads `0x6E` or its step's panel count swaps between `2` and `4` (`FUN_801D388C`, `0x801D4C38..0x801D4C74`; the step scripts at `0x801F4D34` carry the count in their third byte). The item and magic windows, the target cursor and the next member after a commit all have a panel count of `0`, so a ring reopened from one of them keeps the arm that was last highlighted. The port carries the ring's highlighted arm between sessions as `BattleState::ring_highlight`.

Which `s2` bit routes where, in the three prompt states:

| State | Left `0x8000` | Right `0x2000` | confirm `_DAT_800846D0` | cancel `_DAT_800846D4` |
|---|---|---|---|---|
| `0x1E` | Begin | Run -> `0x32` | Begin | - |
| `0x32` | run confirmed -> `0xFE` | back to `0x1E` | - | back to `0x1E` |
| `0x6E` | begin the round -> `0xFE` | step back | begin the round | step back |

`0x32`'s confirm arm stamps `+0x1DE = 5` (the Run action category) on all three
party actors at `0x801D1174..0x801D1184` before storing `0xFE`.

The `0x32` screen is `Escape` / `Reselect` around the D-pad glyph, on the commit
confirm's seats (records `0x10` and `0x13`, the former's word the pool's
`Escape`, stamped at `0x801D10D8`), with `Run` walked to the tab seat (record 4)
and the panels sunk (step 3: `10/0 13/0 02/0 04/0 06/1 4E/1 4F/1`). Step 4 is the
way back. The state tests no confirm mask, so under the direct entry a Cross does
nothing there, and `0x1E` has no cancel arm, so a Circle on the round prompt does
nothing either: `battle_run_confirm_gaza2_retail` and pad walks from
`gaza2_card_first_menu` show each. Port: `battle_input::CommandPhase::RunConfirm`,
`World::tick_battle_command` for the glide, `battle_hud::battle_run_tab_alone`.

The attack target cursor `0x5A` (`0x801D21CC..0x801D23EC`) tests Right, then Left. Each steps the ring through `FUN_801D8D00` and ends the pass only when the target moved, so a side press at the ring's end goes on to the next test. Under the directional entry an Up or Down with no side direction then commits the target as the confirm mask does (`0x801D226C..0x801D228C`); under the cross-button entry only the confirm mask commits.

The cancel mask goes back to where the Attack arm came from (`0x801D2364..0x801D23D4`): the ring (`0x28`) under the `Automatic` option word, the `Auto | Command` prompt (`0x78`) once its `Auto` set `ctx[+0x266 + seat]`, and the arts entry (`0x50`) for a string the entry's review sent here. Port: the `Targeting` arm of `battle_input::BattleCommandSession::input`, the review's cancel in the arts entry's own session.

For sixteen passes after the target moves, the cancel button does not work. This holds for the three enemy cursors: attack `0x5A`, item `0x5B` and spell `0x5C`. A step that moved runs the window opener's case `0xD` (`0x14` for the item and spell cursors, the same body), which clears the glide flag `ctx[+0x1B]` (`0x801D3DE8`) before its tail re-spawns records `0x29` / `0x2A` over `ctx[+0x1C] = 0x10` frames.

The scan ahead of the dispatch finds those glides live, and the cancel is behind `beq s4,zero` at `0x801D2304`, `0x801D2544` and `0x801D26D8`; further steps and the commit are not affected. The ally cursors `0x64` / `0x65` step through case `0x18`, whose glides keep the flag up and hold the whole pass: with Right tapped every six vsyncs, the item cursor of a PCSX-Redux run steps 18 to 21 vsyncs apart. Port: `TargetPickerSession::cancel_hold` and `BattleState::item_cancel_hold` (`STEP_CANCEL_HOLD_FRAMES`), against a differential that runs the step's case `0xD` and the glide stepper for real.

The ring's four arms use the same four masks, and all of them commit the same way. They advance to the next member that still owes a command, or raise the [commit confirm](#the-commit-confirm-screen-0x6e) when there is none:

```text
801d16ac  jal   0x801db81c          ; next member after ctx[+0x13] awaiting a command
801d16b4  lw    v1,-0x42dc(s6)
801d16bc  lbu   v1,0x0(v1)          ; ctx[+0x00] = seated party count
801d16c4  bne   v0,v1,0x801d16d8    ; someone still owes one -> stay in 0x28
801d16cc  li    v0,0x6e
801d16d0  sb    v0,0x0(s3)          ; nobody does -> 0x6E
```

Ten sites in the handler share it, one per commit path: Spirit at `0x801D16AC`,
the target-cursor confirm at `0x801D22C4`, and the per-window target
sub-cursors at `0x801D24B4`, `0x801D2698`, `0x801D2830`, `0x801D29C0`,
`0x801D2AAC`, `0x801D2D74`, `0x801D2E64` and `0x801D2FE4`. `FUN_801DB81C` scans
forward from `ctx[+0x13] + 1`; its sibling `FUN_801DBA04` scans from zero and is
what `0x1E`'s confirm and `0x6E`'s cancel call. Both skip a member whose
per-member state byte `_DAT_8007BD10[i]` is already `4` (committed), whose live
HP `+0x14C` is zero, or whose status word `+0x16E & 0xF84` is set, and both
return `ctx[+0x00]` when none is left.

Every command path has to end in `0x28` or `0x6E`. In a port, a command that resolves without opening the next screen leaves the battle stuck, and the cause can be outside the command itself; see the readout desync in [`battle-action.md`](battle-action-exit-gates.md#the-0x51-exit-gate-and-the-hp-bar-settle-invariant).

### Menu sounds

<a id="every-press-sounds-a-blip"></a>

Each handler raises a cue through the dispatcher `FUN_8004FCC8` as it acts on a
press: `0x21` for a commit, `0x22` for a target-cursor step, `0x23` for a
cancel or a refused arm. Most go through two shared tails - `0x801D20D4` keys
`0x21` and `0x801D2968` keys `0x23` - so every ring arm and both round-prompt chips use one sound for a commit and another for a refusal. The
item and magic windows sound the list kernel's own cues instead. An arrow the
arts entry takes sounds the commit too (`0x801D1F80..0x801D1F98` into the
tail), and the ring answers a refused arm with the cancel cue: `Item` under
the special word's `0x100`, the magic arm for a member with no Ra-Seru marker
(`ctx[+0x25F + member]`, `0x801D1420`), under Curse or under the word's
`0x200`, and `Attack` with all three limbs rotted. The press-by-press table
and the port: [`audio/sfx-battle-blips.md`](audio/sfx-battle-blips.md#every-press-surface-by-surface).

### Pad polling rate

<a id="the-flow-reads-the-pad-once-a-battle-frame"></a>

A press in a battle menu takes effect on the battle frame after it, the same delay as a press in the field ([field-locomotion.md](field-locomotion/frame-law.md#when-the-game-sees-a-press)). The flow builds its pad word from the edge word the pad builder latched at the previous frame's end (`_DAT_8007B874 | _DAT_8007B938`, `0x801D07FC..0x801D080C` and `0x801D0B0C..0x801D0B20`).

Every other battle reader takes the same latched words from inside the battle frame: the flow's third read at `0x801D21B8`, the action SM `FUN_801E295C` (`0x801E5988`, `0x801E608C`, `0x801E63A8`), the side-band pass `FUN_80056208` (`0x80056384`), the frame driver `FUN_80046A20` (`0x80046D80`, `0x800472A4`), the window and list kernels the item and magic windows run (`FUN_80031D00`, `FUN_80032A44`, `FUN_80035C24`) and the tutorial module (`0x801F720C`). A scan of the battle overlay finds no other access to the pad words. The flow's commit arms clear the edge word (`sw zero` at `0x801D13F4`, `0x801D14CC` and six more) so the action SM's pass does not read the same press again.

A frame that opens on tick `T` therefore acts on the host pad of `T_prev - 1 + k`, where `k` is the previous frame's cost in whole vsyncs, one short of its span at most. The films that measure this are in the [case notes](battle-command-flow/case-notes.md#press-timing-films). The port's retail-faithful mode runs the same delay in a fight (`World::retail_frame_pad`, on the battle frame clock and the frame-cost ring's newest push); the default passes a press to the flow on its own vsync.

While a menu is open, retail still runs a whole battle frame: the frame driver runs the menu SM and the action SM, the stage, the bodies and the HUD draw, and the pacer stores its cost (`retail-exec battle-cost` prices the Gaza fight's item window at `548` hblanks, interrupts out; the films store `527..650` on every frame). The port's live loop does not run the action SM while a menu is open, so it prices those frames separately (`World::price_command_surface_frame`, `WorldToggles::battle_surface_frame_cost`, on by default).

The price is taken once a frame, on the census line plus the surface's own packets in the battle template's tick `FUN_8004DA00` over the bare HUD's (`frame_clock::surface_frame_work`, read per surface in [retail-frame-cost](../tooling/retail-frame-cost.md#command-surface-frames)). A full party's prompt then runs at step `3` as retail's does. Without the price it would keep the step of the last action-SM pass (`2` on a fight that opens on it).

### Cancel in the ring

<a id="the-rings-cancel-steps-back-a-member"></a>

Cancelling in the ring steps back to the previous party member, or to the round prompt from the first one. The cancel mask is the ring handler's first test (`0x801D11B4`, ahead of the four arms from `0x801D12C0`). It branches on the step counter `ctx[+0x1F]`, which counts the members the cursor has walked past this round and is reset to `0xFF` and stepped once by the round reset `FUN_801D88CC`:

- counter `0`: `FUN_801D388C(2)` and `ctx[+0x06] = 0x1E` - the round's first
  member goes back to `Begin | Run` (`0x801D11D8..0x801D11E4`);
- otherwise `FUN_801D388C(0x10)` (`0x801D1278`), whose case body ends in
  `FUN_801D32BC(1)` (`0x801D4010`): the cursor scans down to the previous
  member with `+0x14C != 0` and no `+0x16E & 0xF84` bit, and the flow stays
  on `0x28` - now that member's ring. If the member it lands on had
  committed an item (`+0x1DE == 1`), the copy its commit consumed goes back
  through `FUN_800421D4(+0x1DF, 1)` (`0x801D12AC`).

Nothing clears the previous member's commit; the ring takes the next choice over the old one. The commit-confirm screen `0x6E` is the other way back. Its cancel or `Reselect` (the Right arm) keys cue `0x23`,
backward entry - its cancel or `Reselect` (the Right arm) keys cue `0x23`,
re-scans with `FUN_801DBA04` and re-enters `0x28` through
`FUN_801D388C(0x21)`, whose body steps back with the same `FUN_801D32BC(1)`
(`0x801D3040..0x801D30C8`, `0x801D4750`).

The port runs the ring's cancel as `World::step_back_battle_command` over the
ported cursor step (`legaia_engine_battle_vm::battle_cursor_pose::step_actor_cursor`),
dropping the landed member's typed commit and its Spirit stance and refunding
an item. It stages no `0x6E` screen - the last commit begins the round - so there is no `Reselect` entry.

### Item reservation

<a id="an-item-leaves-the-bag-at-the-commit"></a>

The item window's commit takes the copy out of the bag, but the effect is applied only when the member's turn dispatches (`0x3C..0x40`, `FUN_800402F4`). Between the two the copy is reserved on the actor (category `+0x1DE == 1`, id `+0x1DF`). Four routines return it through `FUN_800421D4(+0x1DF, 1)` when the turn cannot run:

| Site | When |
|---|---|
| ring cancel, `0x801D12AC` | the cursor steps back onto the member (above) |
| turn picker's dead-slot sweep, `0x801DAC58` (`FUN_801DABA4`) | the member fell holding an unspent key `+0x16C` |
| Stone applier, `0x80041CFC..0x80041D4C` (`FUN_800402F4`) | the member is petrified with its key unspent |
| win arm, `0x8004F380` (`FUN_8004E568`) | the battle is won with the member standing, not Stoned, key unspent |

The last covers a fight that ends before the member's turn: the last monster
killed by an earlier actor, or fleeing on its own turn. Port:
`World::refund_unacted_items` (the results frame and the direct teardown),
`World::next_combatant_by_initiative`, `World::stone_cancels_queued_action`,
`World::step_back_battle_command`.

### Commit-confirm screen (`0x6E`)

<a id="the-commit-confirm-screen-0x6e"></a>

After the last member that can act has committed, a screen asks the player to begin the round or reselect. Every commit site above stores `0x6E` instead of `0x28` once `FUN_801DB81C` comes back equal to the party count, so the screen appears for every party size, including a solo party after its only member's command. No option disables it: the only option the review arm reads is `_DAT_800846C8` (the Battle Command setting), and only to decide whether Up / Down count as a confirm.

When no member can act at all, the round prompt's `Begin` stores `0x6E` directly (`0x801D10A0`, step `0x27`). The port takes the same arm (`World::tick_battle_command`, after `World::begin_battle_round` opened the prompt on member 0).

The arm at `0x801D3024` draws the D-pad glyph at `(152, 84)`
(`FUN_801DB8F4(0x98, 0x58)`) between two chips - placement record `0x10`
(content `(92, 88)`, width `48`, its word stamped from the overlay pool by the
round prompt's `Begin` arm at `0x801D1060`) and record `0x13` (`(180, 88)`,
payload `Reselect` at SCUS `0x800152D4`). The `party_basic_attack_vs_gobu_gobu`
capture's display list holds exactly those plates, `(84, 82)` and
`(172, 82)`, `64 x 20` each. The round prompt's `Begin` tab stays at `(16, 14)`
above them and the actor plaque is gone back up (record `0x1A` at
`(68, -24)`, the frame's `Begin` plate a `36`-wide interior on that seat); both
hosts draw the tab alone there (`engine-battle-hud::battle_begin_tab_alone`).

Left or the confirm mask stores `0xFE` and starts the round; Right or the cancel mask is `Reselect` (see the [`s2` table](#s2-is-not-the-pad-and-how-a-command-commits)). `Reselect` calls `FUN_801D388C(0x21)`, whose tail is `FUN_801D32BC(1)` (`0x801D4750`), a step back of one member, and stores `0x28`. The dispatcher then refunds that member's item if it had committed one (`FUN_800421D4(+0x1DF, 1)`, `0x801D30BC`).

The step goes to the last member that can act, not the first, because by `0x6E` the forward walk has already moved the cursor past the party: the capture holds `ctx[+0x13] = 1`, `ctx[+0x1F] = 1` on a one-member party. With nobody able to act, `FUN_801DBA04` equals the count and the press returns to `0x1E` (`0x801D30D0`).

Retail also shows a list of the commands entered so far through the whole command phase; see [the commit log](#the-commit-log) below.

**Port.** `battle_input::CommandPhase::CommitConfirm` (step
`step_commit_confirm`); `World::open_commit_confirm` raises it where
`commit_party_command` would otherwise begin the round, and
`World::reselect_battle_commands` is the `Reselect` step (the same
`FUN_801D32BC(1)` kernel the ring's cancel uses, started from the party
count). Both hosts draw it through `battle_hud::battle_command_chips`
(`CommandChipPhase::CommitConfirm`) and the shared chip cluster
`legaia_engine_ui::battle_command_ui::CLUSTER_COMMIT_CONFIRM`, with the chip
words read off the disc. 

### Commit log

<a id="the-commit-log"></a>

The commit log lists each committed member's name, command and target. Each row is three placement records at `0x2B + 3n` (name, command, target), where `n = ctx[+0x1F]` is the command cursor's step depth. The commit arms of `FUN_801D388C` place them: cases `0xE` / `0x20`
(Attack, a member other than the last / the last) at `0x801D3E38` /
`0x801D4444`, cases `0x11` / `0x23` (Spirit) at `0x801D4020` / `0x801D4918`,
and cases `0x15` / `0x22` (Magic and Item) at `0x801D41F4` / `0x801D476C`.
Each arm:

1. lands the three elements with `FUN_801D5718(dst, src)` - name from the
   acting plaque (record `0x1A`), command from the chosen ring chip (record
   `0x0D` `Attack` on case `0x20`, record `0x0B` `Spirit` on the other two),
   target from the target plaque (record `0x29`); the Spirit arms name the
   row off the actor's own `+0x1BC` and point the target element at an empty
   string of width `0`; the Magic / Item arms take the command from record
   `0x3B`, the spell or item name the target sub-cursor's raise staged
   (`0x801D4138..0x801D41A8` from the item table `0x80074368`,
   `0x801D42F0..0x801D4388` from the spell table `0x800754C8`, where an id
   of `0x65` or more reads the first spell's name), measured;
2. seats the columns off the name's measured width: name at `x = 16`,
   command at `name_w + 0x20`, target at `name_w + 0x60`, or past the
   measured spell or item name on the Magic / Item arms,
   `name_w + command_w + 0x30`;
3. scrolls the log so the newest row sits lowest - one row rests at
   `y = 170`, a second moves the first to `146` and takes `170`, a third
   takes `194`.

`FUN_801D5718` copies `+0x02 <- src+0x0A`, `+0x04 <- src+0x0C`, `+0x06`,
`+0x0A` and `+0x14`, and never `+0x0C`: the element starts where its source
rests and the arm writes the landing row itself. When the target cursor
covers a whole side, `FUN_801D57E8` has already swapped record `0x29`'s
content for record `0x3D` (`"  All"`, width 36) or `0x3E` (`"All Allies"`,
width 48), so an all-target commit logs that label. The `0x6E` screen's
`Reselect` (case `0x21`, `0x801D45A8`) parks the landing member's row at
`x = 328`.

The log slides off the left edge of the screen when the member leaves the ring for a sub-screen, and slides back when they return. `FUN_801D388C`'s shared tail dispatches through a second jump table at `0x801CE948` (indexed by `step - 5`), and these steps reach its two slide loops (`0x801D50A0` / `0x801D50F8`):

| Step | Transition | Direction |
|---|---|---|
| `0x05` | item window | out |
| `0x07` | magic window | out |
| `0x09` | arts entry under the `Command` option | out |
| `0x2A` | the `Auto / Command` prompt | out |
| `0x30` | target cursor under the `Automatic` option | out |
| `0x2B` | prompt cancelled | back |
| `0x31` | target cursor cancelled | back |
| `0x08` | magic window cancelled | back |

Each loop runs `FUN_801D5778` over `i` in `0..3*ctx[+0x1F]`, copying record `0x2B + i` into `0x35 + i` with seat A the element's resting seat and seat B one display width left. It opens every copy with `FUN_801D8DE8(0x35 + i, a1)`, where `a1` is the step's own mode argument: `0` on the five outbound steps (spawn at A, glide to B), `1` on the three returns (spawn at B, glide home). The step's script has already reset the handle list (`FUN_801D99BC`), so the copies are the only log on screen. The glide is `FUN_801D9BBC`'s linear step over `ctx[+0x1C]` frames, which the round reset `FUN_801D88CC` seeds to `0x10`.

When the round begins, the log leaves with the confirm screen. The Begin confirm's steps `0x24` / `0x29` take the tail table's plain exit and make no copies; step `0x24`'s own pairs (`2B/1 2C/1 2D/1`) and its tail (records `0x2E + k` for `k < 3 * ctx[+0x1F]` in mode `1`, `0x801D56A0..0x801D56E4`) slide every row one display width left beside the confirm's chips ([the confirm's exit](battle-hud/round-glides.md#the-rounds-confirm-leaves-on-a-glide)).

In some cases the first row also moves down `24` pixels as it leaves. The step moves only seat A's `x` for every row (`0x801D4AE0..0x801D4B08`) and rewrites the latest row's `y` onto its rest row (the block `ctx[+0x1F]` names, `0x801D4B34..0x801D4B98`); the older rows keep the seat A their landings left. Every landing rewrites the rows above it onto their rest rows, with two exceptions: a Spirit landing on the second row, whose glide starts the first row from the lower row `0xAA`, and the third row's Attack and Magic / Item arms, which leave the first row alone. The first row therefore moves down behind a Spirit second commit, with two rows or with a non-Spirit third; every other row slides straight left. Port: `battle_commit_log::commit_exit_seats`, carried as `CommitLogRow::slide_y`.

The capture `party_basic_attack_vs_gobu_gobu` (solo Vahn at `0x6E`,
`ctx[+0x1F] = 1`) holds records `0x2B` / `0x2C` / `0x2D` at seat B
`(16, 170)` / `(59, 170)` / `(123, 170)` - `Vahn` (width 27), `Attack`,
`Gobu Gobu` - which is the one-row case of the layout above. The command
element's width is not measured: `FUN_801D5718` copies the chip record's
`+0x06`, and every ring chip (`0x0B..=0x0E`) ships `0x30` in `SCUS_942.54`,
so `Attack` logs on a 48-wide plate whose right cap meets the target
element's left cap (record `0x2C` holds width `0x30` in the capture).
Port: `battle_commit_log::CHIP_WIDTH`.

In the port, `legaia_engine_battle_vm::battle_commit_log` stages the rows over a scratch placement array (`stage_commit_row`, with `FUN_801D5718` as `battle_cursor_pose::element_placement_land` and `FUN_801D57E8` for the all-target labels). `engine-battle-hud::battle_commit_log` lists the members the cursor has walked past (all of them once `0x6E` is up) from `RoundFlow::pending`, and `engine-ui`'s battle HUD builder draws each element as a gold plate (kind `2`) with its text at the pen `(x, y - 2)`. Both hosts pass the rows through `BattleHudFrame::commit_log`.

A commit draws each element at its resting seat; the landing glide is not modelled. The slide out and back is: `battle_commit_log::LogLaunch` builds the copy with `FUN_801D5778` and steps `FUN_801D9BBC`'s glide, and `engine-core::world::battle::commit_log_launch` starts it on the port's ring transitions (the prompt, the `Automatic` target cursor, the arts entry, the item and magic windows out; a cancel or a sub-screen backed out of in). Every row carries the offset as `CommitLogRow::slide_x`. A Magic or Item row logs the spell or item name (`battle_commit_log::RECORD_COMMIT_NAME`) and the target the sub-cursor was on, `All` for a party-wide or every-enemy item. The differential `crates/retail-exec/tests/commit_log.rs` lands every commit arm against the layout.

### Text sources

<a id="where-the-words-come-from"></a>

The menu words come from two string pools, one in `SCUS_942.54` and one in the battle overlay. The code that writes a label into the placement record's `+0x14` payload pointer determines its pool. Parser: `legaia_ui_formats::battle_ui_strings`; the coordinates are pinned, never the text.

| Chip | Record | Source |
|---|---|---|
| `Begin` | 0/1/2 | `SCUS_942.54` `0x8007B688`, static on the disc |
| `Run` | 3/4/5 | `SCUS_942.54` `0x8007B684`, static |
| `Item` | 8 | `SCUS_942.54` `0x8007B67C`, static |
| `Attack` | 9 | `SCUS_942.54` `0x8007B674`, static |
| magic | 10 | overlay, written at runtime - see below |
| `Spirit` | 11 | overlay `0x801F4B98`, written by `0x801D8F98` |
| `Auto` | 85 | `SCUS_942.54` `0x8007B658`, static |
| `Command` | 84 | `SCUS_942.54` `0x8007B660`, static |
| `Reselect` | 19/20/21 | `SCUS_942.54` `0x800152D4`, static |

The seats in each disc-static record match the rects measured from the drawn packets: record 1 is at `(104, 88)` and record 4 at `(180, 88)` with content width `36`, which is `CLUSTER_TOP_LEVEL`; records 8..=11 are at `(204, 34)` / `(160, 66)` / `(248, 66)` / `(204, 98)` with width `48`, the four arms of `CLUSTER_COMMAND`.

The label of the magic arm is the name of the character's **Ra-Seru**: `Meta` (Vahn), `Terra` (Noa), `Ozma` (Gala). `0x801D8F30` reads the acting slot's character id out of `DAT_8007BD10 + ctx[+0x13]` and indexes a 10-byte-stride run at `0x801F4B9E`. Index `4` of the same run is a single `-`, which the `ctx[+0x25F + slot]` gate above it selects for a character with no Ra-Seru magic.

### Formation banner

<a id="the-formation-banner"></a>

When one side gets the advantage, the opening shows a line saying so. `FUN_801D9D3C`'s arm at `0x801DA234` reads `ctx[+0x290]` and picks the line it stores into placement record 67 before the intro timer runs:

| `ctx[+0x290]` | Line | Consequence |
|---|---|---|
| `0` | none - the draw at `0x801DA2E4` is skipped | ordinary round |
| `1` back attack | `0x801F4D10` | `0x0B` jumps to `0xFE`: the party enters **no** command that round |
| `2` pre-emptive | `0x801F4CD8` / `0x801F4CF8` | ordinary round; the monsters sit it out |

The singular / plural pick at `0x801DA274` tests the byte at `DAT_8007BD10 + 1`
(present-party slot 1), so a party with nobody there gets the shorter line. The
name is substituted into the `0xC1` token by `FUN_8003CBF8`, whose operand is
`DAT_8007BD10[0] - 1` - the party **leader**, not the acting member.

Record 67 only holds the pointer at this stage. The draw at `0x801DA2E4` passes the line to `FUN_8003541C` with immediates, not through the record, and the same string is raised again from record 67 once the intro is over. The enemy-name labels below the line, their seats and how long they last are under [the battle-intro enemy-name banner](battle-hud/banners.md#the-battle-intro-enemy-name-banner).

The line has no timer of its own. `0x0B`'s expiry pass removes it with the names (`jal 0x800355F0` at `0x801D0E7C` / `0x801D0EB4`), on the pass the intro timer reaches zero. The port's box is removed by the same sweep (`BattleState::open_banner_group`).

## Battle target picker

The target picker is the port's cursor for choosing an action's target. The `TargetKind` enum sets which targets are valid:

| TargetKind | Allowed targets |
|---|---|
| `SingleEnemy` | One alive monster slot. |
| `SingleAlly` | One alive party slot, **excluding** the actor. |
| `SingleAllyOrSelf` | Any alive party slot, including the actor. |
| `DeadAlly` | One fallen party slot (Revive / Resurrection). |
| `AnyAlly` | Any party slot, alive or dead. |
| `AllEnemies` / `AllAllies` | Sweep target - auto-confirm. |
| `Self_` | The actor itself - auto-confirm. |

Sweep kinds resolve in `init_cursor`; single-target picks walk valid candidates with cursor-wrap and auto-skip-dead.

The **party** row follows the one-ally states [above](#the-window-target-sub-cursors): it opens on the caster's seat, and Left steps the seat up, Right down. Like retail's `0x65`, the magic window's party cursor stops on a downed member and the caster as on any other seat, and commits the seat it stands on (`TargetPickerSession::step_party_seat` / `commit_party_seat`); its enemy cursor and both sweep confirms take an Up or Down as the confirm under the directional entry, as `0x5A` does. The item window's party band (`World::tick_battle_item_menu`) walks every seated member, as retail's `0x64` does.

The item window's four surfaces read the pad in retail's order too (`World::item_target_input`): its one-enemy cursor `0x5B` steps the same angular ring as `0x5A` (`target_picker::enemy_ring_step`) rather than the rows in slot order, and every one of the four commits on an Up or Down under the directional entry; the differential `command_prompts.rs` holds all four. Implementation: [`engine-battle::target_picker`](../../crates/engine-battle/src/target_picker.rs).

The **enemy** row is not a slot-order walk. Each picker row carries the slot's battle-world seat (`actor[+0x34]` / `+0x38`, filled by `World::battle_target_rows` from the actor's `move_state`), and a `SingleEnemy` cursor steps through retail's attack-target ring - `FUN_801D8A88` builds the ring and `FUN_801D8D00` steps it, so Left/Right move to the *angularly* nearest live monster.

The cursor opens on the member's current target `+0x1DD` (`World::seat_attack_cursor`), not on the first live slot; [below](#the-cursors-opening-and-the-fifth-seat) is why, and how far the ring reaches. An un-seated host (all seats at the origin) and a ring entry that is not a live monster fall the cursor back to the plain scan. See [`battle-action.md`](battle-action-helpers.md#actor-pool-leaf-helpers) for the two kernels.

### Opening target and the fifth seat

<a id="the-cursors-opening-and-the-fifth-seat"></a>

The cursor opens on the monster the member attacked last, as long as it is still standing, so a bare confirm strikes it again. The ring's Attack confirm (`0x801D1574..0x801D15AC`) keeps `+0x1DD` when it names a monster slot (`+0x1DD - 3 < 5`, pool slots `3..=7`) and re-picks anything else through `FUN_801DB8B4`. The round boundary `FUN_801D88CC` re-picks only a target that is dead or past slot 6. Nothing else writes the byte before the `0x5A` cursor opens, and the ring builder takes it as the cursor's start.

The magic window's one-enemy cursor `0x5C` opens the same way: raising it keeps a monster-slot `+0x1DD` (`0x801D1C84..0x801D1C94`) and re-picks anything else through `FUN_801DB8B4` (`0x801D1C9C..0x801D1CBC`) before the ring builder runs, so the spell cursor starts on the member's own target too (`tick_battle_spell_menu` seats its picker through `seat_attack_cursor`). The window's cancel (`0x801D1B78..0x801D1BE8`) puts `ctx[+0xC]` back into a `+0x1DD` that is not a monster seat; the port keeps the byte as it stood.

The ring covers pool slots `3..=6` only. `FUN_801D8A88` counts live monsters over `3..7` (`sltiu s0,0x7`) into `ctx[+0x244]`, and its angle and pick loops run four entries from the slot-3 pointer. A fifth monster - the seat a Divide clone takes, pool slot `7`, `ctx[+1] < 5` - has no ring entry. It can still be the target in two cases:

- As the default target: `FUN_801DB8B4` scans `3..=6` and falls through to `7` once all four are down.
- As the stored target: the round boundary re-picks a `+0x1DD` of `7` (`> 6`) while a lower seat stands, so this holds only while slots `3..=6` are empty too.

While any of the first four seats stands, the fifth cannot be targeted by the cursor at all. The engine's four-seat ring matches that. Its fallback scan from a cursor sitting on the fifth seat reaches only that seat, since by then nothing else stands; retail's step there returns a stale ring byte and leaves the redirect to the dispatch. The boundary's `> 6` test is in retail's fixed seating, so the engine converts its compacted slot (`party_count + k`) to `3 + k` before testing it: a lone member's fifth seat is engine slot 5.

An all-target choice reaches the action SM as retail's group code. The live command flow writes `+0x1DD = 8` for the party and `9` for the enemy row (absolute numbering, mirrored for a monster caster), and a self-target writes the caster's own slot. These are the values `FUN_801E295C`'s cast-begin split (`sltiu v0,t2,0x8` at `0x801E433C`) and self-skip (`beq v0,t2` at `0x801E4350`) decode.

## Port

### Phases and input map

`engine-battle-menus::battle_input` carries the three phases (`CommandPhase::RoundPrompt`
/ `Menu` / `AttackMode`) and `engine-ui::battle_command_ui::ChipPhase` the
seating for each; `engine-battle-menus::battle_open` composes the banner and
`World::raise_battle_open_banner` queues it onto the shared battle message box
(retail's `ctx[+0x6B2]` surface). The round-scoped prompt is armed from
`BattleState::arm_round_open_prompt`, keyed on the flow byte parking at
`BattleFlowState::TurnPrompt` - which the round boundary and battle entry both
set, and which a mid-round reopen does not. The ambush's lost round is already
the `ctx[+0x290]` side lockout in `World::reseed_initiative`.

A direction press takes the chip drawn on that side of the screen in the same frame, with no confirm, as in retail. On the ring Up commits `Item`, Left `Attack`, Right the magic arm, Down `Spirit` (`battle_input::ring_pick`), and on both two-chip prompts Left is always the left chip and Right the right chip (`battle_input::pair_press`). Cross also commits the option under the cursor (a scripted harness that cannot aim a direction uses this), and Circle backs out, or selects `Run` on the round prompt.

Every screen's cursor opens on its Left chip, because that is the arm retail's confirm mask takes. Under the default directional entry the confirm is handled by the Left arm's test: on the ring at `0x801D152C..0x801D1540` (after Up and Right, before Down), so Cross on the ring is `Attack`; on the attack-mode prompt at `0x801D1774..0x801D1794`, so Cross there is `Auto`. Under the cross-button entry the highlight word `ctx[+0x880]` starts on the same arm (`0x8000`, from `0x801D0ECC` and `FUN_801D388C`'s `0x801D4C74`).

A player who presses Cross straight through a fight, or presses Left twice, therefore commits a plain attack and never opens the arts entry. Only the prompt's Right arm (`andi v0,s2,0x2000` at `0x801D1728`) stores `0x50`. The same holds in the sparring fight, since 967's `0x78` hook (`0x801F6D30`) only queues boxes. Disc oracle: `crates/engine-session/tests/attack_arm_arts_entry.rs`, which runs the town01 fight with and without the tutorial. `engine-shell`'s `direction_presses_land_on_the_chip_drawn_on_that_side` holds the map equal to the drawn seating.

### Flow state in the port

<a id="how-the-engine-raises-the-flow-state"></a>

The port splits `FUN_801D0748` into a [`battle_input::BattleCommandSession`](../../crates/engine-battle-menus/src/battle_input.rs) plus Item / Magic / Arts submenus that the host draws. The flow byte is therefore recomputed each frame by `battle_flow::flow_state_for`, where an open submenu takes priority over the command phase. The round around them has retail's two bands: every member commits before anyone acts, and the commits execute in initiative order (see [the two bands](battle-round-loop.md#auto-resolve-vs-player-driven)). The differences from retail, all deliberate, are:

- **Round prompt.** `World::open_battle_command` builds the session **already
  on** `CommandPhase::RoundPrompt` whenever the flow byte says the round is
  opening (battle entry leaves it `Idle`; the round boundary parks it on
  `TurnPrompt`), matching retail's unconditional `0x14 -> 0x1E` store. The session is constructed in that phase (not switched on a later tick) because `battle_command.is_some()` is the only edge a host has, and `Run` lives on that prompt alone. A session reopened
  mid-round (a submenu backed out of) finds the flow on a window state and opens on the ring, as retail's own cancel arms do.
- **Target confirm.** `CommandPhase::Confirmed` is the Attack path, which retail
  routes `0x5A → 0x28` for the next member or `0x5A → 0x6E` after the last; state `100` is the item window's own target step and has
  no engine hook point yet.
- **Validator `110`.** It runs on every commit. The handler reads the category
  off the active actor (`lbu v1,0x1de(v0)` at `0x801F70E0`), so each of the
  four committing surfaces reaches it with its own byte: the Attack target
  confirm with `3`, the arts entry's target confirm with `3`, Spirit with
  `4`, and the item window's use with `1` (`World::tick_battle_item_menu`,
  checked before the copy is consumed). A surface that skipped the validator would leave its lesson unaccepted and the spar would never end.
- **Arts entry.** It sets two states of its own. The entry opens on `80`;
  leaving it (the confirm, or the press that exhausts the gauge) is retail's
  `0x50 -> 0x5A`, which `World::tick_battle_arts_input` raises as `90` with
  the entered arrows written into the hook's command buffer as the gauge's
  swing bytes; the review's cancel is `0x5A -> 0x50` and re-raises `80`.
- **Refusals.** The target cursor (`90`), the attack-mode prompt (`120`), the
  item window (`60`), the flee confirm (`50`) and the commit screen (`110`) can
  each refuse the choice that led to them. The refused screen opens and stays
  up under the refusal's prompt; see [the hold](#what-a-prompt-holds).
- **Lesson counter.** Retail shares `ctx[+0x28A]` with the action SM, where the
  sparring fight's scripted `case 0xFF` bumps it. The engine has no script driver
  for that fight, so `BattleTutorial::pending_advance` bumps the lesson when the
  commit hook *accepts* the taught category - one lesson per successful player
  turn, which is the same observable cadence.

The flow byte also has to be recomputed on the frame a window opens, because the resolution that hands off to a submenu ends the command session. Retail stores the window's own state as it opens (`0x50` at `0x801D1738`, in the delay slot of the arts preseed `jal FUN_801DA34C`), and the port syncs it at the same point (`World::tick_battle_command`).

The menu ignores the pad while a tracked widget glide is in flight, such as the round prompt unfolding or the ring's arms sliding in, and keeps one late press for the first dispatched pass; see [the stepper's return](battle-hud/round-glides.md#the-steppers-return-holds-the-pad). The glide stepper itself always runs: `FUN_801D0748` calls `FUN_801D9BBC` at `0x801D0B2C`, ahead of the stepper-return exit and the hook's `ctx[+0x6B0]` exit at `0x801D0BDC`, so the arts entry's chips, pennants and AP plate keep gliding under any hold. `crates/engine-session/tests/spar_hyper_arts_chip_slide_disc.rs` holds them landing within `CHIP_SLIDE_FRAMES` with no input while the Hyper Arts lesson's instruction comes up over them.

Tutorial prompts from overlay 967 do not stop the battle; see [input during a prompt](#what-a-prompt-holds). A hook that takes the rewind exit holds the screen it refused for the rewind's countdown, then backs out of it.

The tutorial starts by itself in the one fight that has it. `World::enter_battle` consumes the disc's one-shot system flag ([`battle.md`](battle.md#stage-overlay-dispatch-the-0x47-loader-band)), so the native window and the browser play page both show the boxes in the same fight as retail, with no scene name, flag or environment variable in the condition. For testing, `BattleState::prime_battle_tutorial` forces it, and `play-window` reads `LEGAIA_BATTLE_TUTORIAL` (`0` suppress / `1` force / `now` force and enter a fight). Browser oracle: `crates/web-play/tests/battle_tutorial_page.rs`.
The `asset-viewer battle-scene` subcommand drives the engine-side composite end-to-end: loads the same battle bundle TMDs, builds an `engine-core::World` in `SceneMode::Battle`, spawns 3 party + 4 monster actor slots, and ticks the [battle-action state machine](battle-action.md) per frame. HUD shows the current `ActionState` (decoded into the named variant), queued action, per-slot liveness, transition counts, and any `BattleEndCause` the SM emits. Triangle cycles `queued_action`; Cross re-seeds at `ActionState::Begin`.

## The sparring-tutorial prompt machine (overlay 967)

Overlay 967 shows the instruction boxes of the Tetsu sparring fight, which teach the player how to enter commands. The hook table and every prompt string are in 967; the battle-scene script, the MES text and the battle overlay 0898 carry none of them.

### Fighter in the sparring match

Vahn fights Tetsu alone only because the party is Vahn alone at that point in the story. Battle init seats one actor per non-zero id in the present-party list `DAT_8007BD10` (`FUN_80052FA0` counts them into `ctx[+0]`, `FUN_800513F0` loads each), and neither routine reads the stage id while doing so.

The port makes it a rule, because the lessons follow one member's commands and a fuller party would wait through prompts that never address it. `World::enter_battle_from_formation` seats Vahn's record alone whenever the fight is the spar (`World::sparring_fight_pending`: the disc's arm flag or a forced tutorial). This applies even when the field party has more members, as with a `--party` debug party or a later save. `World::finish_battle` restores the field composition. No disc patch is needed for the randomizer: no `legaia-patcher` feature edits the party composition, so a patched disc reaches the spar with the retail party.

### Location on the disc

The state machine `FUN_801F6B70` (entry 967 file `+0x198`, `0x801F69D8 + 0x198`) exists once on the disc. A search across all 1233 PROT entries, `SCUS_942.54`, `DMY.DAT` and the extracted overlay images finds one copy, at five needle lengths from 48 bytes to the whole 2316-byte body, including a 116-byte interior window with no `lui`, `j` or `jal` that would match a copy relinked at another base. PROT 0967 is stored raw, as is every row of `static-overlays.toml` (`form = "raw"`), so no code image on the disc is hidden inside LZS.

Part of the prompt text also appears in entry 0968. All 28 string pointers the machine forms land inside 967's own `0x1800`-byte image, in a 30-string pool at file `0xCAC..0x1389`. Entry 0968 carries a byte-identical 852-byte prefix of that pool at the same offset, inside a `0x5D8`-byte run (`0xA28..0x1000`) it shares with 967, which also covers the machine's own 124-byte epilogue. 0968 is a sibling slot-B image at the same base with its own 7-entry dispatcher and no copy of the machine (`sltiu v0,v1,0x5b` appears in 967 at file `0x200` and nowhere in 0968).

### Dispatch and lessons

The tick `FUN_801F6B70` is a jump-table hook on the battle flow-state byte `ctx[+0x06]` (`ctx = _DAT_8007BD24`), rather than a linear script:

```
ctx[0x6B0] = 0                           // sh zero,0x6b0(v1) @ 0x801F6BB8
if ctx[0x6B2] != 0  -> suppressed        // bnez @ 0x801F6BB4 - a box is up
if ctx[0x6AE] != 0  -> already emitted   // bnez @ 0x801F6BC4 - one-shot latch
idx = ctx[0x06] - 0x1E                   // 91-entry table at 0x801F69D8
if idx >= 0x5B      -> no-op             // sltiu 0x5b @ 0x801F6BD8
goto table[idx]                          // jr v0 @ 0x801F6BF8
```

The `ctx[0x6B0]` clear sits in the branch delay slot of the suppression test, so it executes on both paths (decompiled C prints it after the guard).

Nine of the 91 slots are live: flow states `30, 40, 50, 60, 80, 90, 100, 110, 120`. The other 82 point at the shared no-op tail `0x801F718C`. The table decodes straight out of the disc image at overlay file offset `0`, since its base `0x801F69D8` is the overlay load base.

Each live handler then switches on `ctx[+0x28A]`, the round index that the battle-action SM's `case 0xFF` increments (ported as `World::advance_battle_mode`). The tutorial reads it as the **lesson index**: `0` attacks, `1` items, `2` spirit, `3` hyper arts, `4` done. What is shown therefore depends on both the flow state and the lesson. If the player picks an action the current lesson is not teaching, the hook shows "you're learning about X now! Try again!" and steps back (`FUN_801F7628`), called a **rewind** below.

| Flow state | Handler | What it prompts |
|---|---|---|
| `30` | `0x801F6C00` | Turn start - the per-lesson intro, plus the input explainer for the Battle Command option `_DAT_800846C8` (directional or cross-button). |
| `40` | `0x801F6CB8` | `[Begin]` chosen - name the category to pick. Lesson 3 names `[Attack]`, as lesson 0 does: hyper arts are reached through it (`0x801F6CF4` falls into `0x801F6CFC`). |
| `50` | `0x801F6CAC` | Run selected - always rejected, always rewinds. |
| `60` | `0x801F6DCC` | Item window opened - the item lesson explains the two windows; every other lesson rewinds. |
| `80` | `0x801F6E4C` | Arts command-entry screen - combo hint (lesson 0) or the drill instruction (lesson 3). |
| `90` | `0x801F6EE4` | Target select; for lesson 3 it first validates the entered command buffer. Reads seat 0's Auto flag `ctx[+0x266]`. |
| `100` | `0x801F7060` | Target confirm - unconditional, lesson-independent. |
| `110` | `0x801F7088` | Validates the committed `actor[+0x1DE]` category against the lesson (`3` attack, `1` item, `4` spirit; hyper arts expects `3`, since it is reached through Attack). |
| `120` | `0x801F6D30` | The Auto / Command attack-mode prompt - free choice for lesson 0, forced `[Command]` for lesson 3, each with its own follow-up (`0x801F79C0` / `0x801F7CA8`). |

The hyper-arts drill at flow state `90` asks for `[High] [Low] [High]`
(`0x0F, 0x0E, 0x0F`) and accepts it at three alignments of the command buffer
`actor[+0x1DF..=+0x1E3]`, each a differently-masked load at `0x801F6FD8`. When
`_DAT_800846C4 == 1` (Battle Select Attack on Automatic) the buffer is auto-filled for the player at `0x801F6FB0`, ahead of the Auto rewind, so that option cannot strand the drill.
`[High] [Low] [High]` is the swing bytes `0F 0E 0F` - Vahn's Somersault,
`Up Down Up` - so a Somersault preceded by up to two other arrows passes too.

In the hyper-arts lesson the drill is only checked on a `Command` entry, which the player reaches through the forced `[Command]` prompt of state `120`. The handler first reads `ctx[+0x266]` (`0x801F6F48` / `0x801F6F78`), seat 0's per-fighter **Auto** flag, written on the attack-mode prompt (see [`battle-action.md`](battle-action.md)). In lesson 0 the flag moves the follow-up box from the `0xB0` anchor (style `5`) to the `0xCC` one (style `3`). In lesson 3 an Auto attack with no auto-fill is the wrong-lesson rewind (`0x801F6F98`).

The completion tail `0x801F7380` runs once `ctx[0x28A]` reaches `4`. It sets the lesson to `5`, writes `ctx[0x06] = 0xC8` (`0x801F73DC`) and `ctx[0x07] = 0xFF` (`0x801F73E8`) to close the command flow, emits the sign-off box and calls `FUN_801F7628` (`0x801F7460`). Those stores only stop the command flow; the fight ends when the countdown that `FUN_801F7628` starts runs out.

The tail can safely run again. At `0x801F7390..0x801F73B4` an `sltiu ctx[0x28A], 5` skips ahead when the lesson is still below `5`; a lesson already at or past `5` is set to `5` again and the same `0xC8` / `0xFF` writes are repeated before the `== 4` arm. The decompiled C does not show this guard.

### Prompt boxes

Each prompt is drawn in a window sized to its text. The emitter `FUN_801F747C(text, style)` measures the prompt first (`FUN_8003CBA8(str)` returns the rendered line count, `FUN_80035F04(str)` the pixel width), and the shared tail at `0x801F75B8` passes both on to the SCUS text-actor registrar as a full rect:

```
FUN_8003541C(1 + waits, 0xD, str, x, y, width, lines*14 - 4, 0x44 - waits)
             a0         a1   a2   a3 +0x10 +0x14  +0x18       +0x1C
```

`FUN_8003541C` links the node into a list sorted on its `+0x08` key and stores the rect at `+0x0A..+0x10`, the kind byte at `+0x1C` and the frame style at `+0x1D`. It then calls `FUN_80030628`, a per-kind content builder, which does nothing here: its table at `0x80010D38` sends kind `0x0D` straight to the epilogue `0x80031978`. The box is drawn by the per-frame list walk `FUN_80031D00`, so it first appears on the walk after its registration. Only its corner comes from the style table.

**Placement.** The style index `0..=9` selects a jump table at `0x801F6B48`. `x` is either the fixed left margin `0x10` or centred at `0xA0 - width/2`; `y` is either the fixed top `0x0E` or bottom-anchored at `base - (lines * 14 - 4)` for `base` in `{0x9A, 0xB0, 0xCC}`, the same height expression the rect carries.

**Two kinds of box.** Styles `2..=7` are called "waiting" here and `0, 1, 8, 9` "self-dismissing". The names come from the code's arms; neither kind waits for input ([input during a prompt](#what-a-prompt-holds)). The two kinds are separate text actors, so one of each can be on screen. The emitter initialises `s4 = 1`, and only the `0 / 1 / 8 / 9` arms clear it, because table slots `8` and `9` are the `2` and `3` arms entered one instruction later (`0x801F7528` / `0x801F7538`, past the `move s4, zero`). `s4` then sets the registered actor's sort key (`1 + s4`) and style byte (`0x44 - s4`).

**Frame.** The box wears the class-0 frame of the battle message banner, not the dialog reading box's. The footprint is the text rect inflated 8 px on each side, the fill is the opaque blue marble patch (`FUN_8002BDC4`) rather than the reading box's translucent gradient, and the text rows start at the rect origin on a 14-px pitch.

In the display list of `v0_1_battle_command_menu` (the lesson intro over `Begin | Run`, centre rect `(16, 14, 279, 10)`) the frame is ten opaque `POLY_GT4` fill tiles sampling texel `(128, 0)` under CLUT `(32, 511)`, grey `0x40` at the top edge and `0x88` at the bottom, over `(8, 6)..(303, 32)`. Tile-set 0's gold edge sprites are inside that rect: the left column at `(8, 10)`, `18` tall, the bottom run on row `28`. Both hosts draw it through `engine-ui::battle_hud_chrome::text_actor_frame_draws_for` at `BoxStyle::box_rect` (see [`engine-ui::battle_tutorial_box`](../../crates/engine-ui/src/battle_tutorial_box.rs)) on the 320x240 stage transform, since the rect is in retail framebuffer pixels. The timed-fight strip is the same kind of text actor and has the same frame.

**Dark frame.** A waiting box uses a near-black version of the frame; there is no marker sprite. The style byte at node `+0x1D` is the widget record: the draw tail hands it to `gp+0x14C`, and the frame emitter `FUN_8002C69C` indexes the widget table `0x800732A4` with it (`0x8002C798..0x8002C7AC`). Record `0x44` is byte-identical to the message banner's record `3` (class 0, tile-set 0, sub-palette 2, fill rect `(128, 0, 32, 32)`). Record `0x43` is class 0 on tile-set 1 and sub-palette 3 with fill rect `(128, 32, 32, 32)`, the same class and the same `(-8, -8)` bias, so only the colours differ.

The same display list shows it: the waiting explainer under the intro (centre rect `(23, 194, 275, 10)`, style byte `0x43`) draws its fill tiles from texel `(128, 32)` and every one of its sprites under CLUT `(48, 511)`, where the intro's `0x44` samples `(128, 0)` under `(32, 511)`. The port bakes both skins into its system-UI atlas (`save_menu_atlas::ATLAS_RECTS_CLASS0_DARK`), and `engine-ui::battle_tutorial_box` picks by the box's wait flag (`battle_hud_chrome::text_actor_dark_frame_draws_for`).

`s4` affects nothing else. The emitter's tail passes `a1 = 0xD` unconditionally (`li a1,0xd` at `0x801F75F0`), so both boxes register under the same widget kind, and `FUN_80031D00` dispatches on that kind byte alone (`lbu v0,0x1c(s4)` at `0x80032170`, jump table `0x80010DC0`). `FUN_8003541C` compares the sort key at `0x80035520` to decide whether to reuse an existing node, and `FUN_800319A8` unregisters by it.

A waiting box is drawn over the roster panels, which stay on the list. In the same frame the panel's name row shows above the explainer's top edge. The hosts composite glyphs over sprites, so the HUD builder cuts the panels to what the box leaves visible (`cut_draws_under`) instead of layering them.

**How long a box stays.** A prompt of either kind stays until the next registration under its key reuses its node, or until one of these frees it:

- **a sub-draw step that drains the list.** `FUN_801D388C` reads its step's
  anim byte (`lbu v1,0x1(s0)` at `0x801D4BB8`); for `1` or `3` it calls
  `FUN_801D99BC`, whose `FUN_800355F0` (`0x801D9A24`) frees every node on the
  list, and for `2` `FUN_801D9AE8`, which frees only the widget handles. All
  but four of the fifty steps carry `1` or `3`, so nearly every flow edge
  clears the lesson's prompts before the next state's go up. The arts entry's
  confirm (`0x50 -> 0x5A`, step `0xC`, anim `2`) is one that keeps them.
- **the hook's unregister pair** `FUN_800319A8(0)` / `FUN_800319A8(1)` on the
  suppressed path at flow state `0x5A` (`0x801F71BC..0x801F71D8`), which
  frees key `1` only - the cursor's entry glide after the arts entry's
  prompt;
- **the round's hand-off**: the `0xFE` arm opens on `FUN_801D99BC`
  (`0x801D31E8`). So the prompt the round was committed under is gone while
  the round plays out: `battle_town01_tetsu_strike` holds only the name plate
  (key `0x23`) and the bottom strip (`0x27`) on the list over Tetsu's swing;
- **the countdown's expiry** and the teardown (`FUN_800355F0` at `0x801F7374`).

A breakpoint probe on `s5_tetsu_battle` (`FUN_800355F0` and `FUN_800319A8`) sees the drain from `0x801D9A2C` on each of the edges `0x1E -> 0x28` and `0x28 -> 0x78`. The port keeps the two keys as `BattleState::tutorial_standing` and `tutorial_standing_wait`, drains them on the edge's step (`BattleState::set_battle_flow`), frees key `1` on entry to the target cursor, and clears them at the round's hand-off (`World::begin_round_execution`). Both hosts draw them, key `1` first, through `BattleState::battle_tutorial_boxes_on_screen`.

Boxes from one dispatch are shown together, because each is its own registered text actor. At `Begin | Run` the lesson intro at the top and the directional explainer at the bottom are on screen at once.

Kind `0x0D` is also one of the three kinds for which `FUN_800319A8` does not free `+0x18` (`0x80031A30..0x80031A44`, alongside kinds `< 2` and `0x11`), because the string belongs to the overlay and not to the heap.

**Port.** [`engine-battle::battle_tutorial`](../../crates/engine-battle/src/battle_tutorial.rs). The prompt text is Sony data in the overlay, so the repository holds only the string addresses and the port reads the text off the user's own disc at runtime (`BattleTutorialScript::from_overlay`, fed by `engine-scene-host::disc_readers::battle_tutorial::script_from_prot`). The item, spell and dialog parsers follow the same rule. Disc-gated oracle `crates/engine-scene-host/tests/battle_tutorial_disc.rs`.

### Input during a prompt

<a id="what-a-prompt-holds"></a>

A prompt does not block input: the player can act while it is on screen, and no press dismisses it. Both kinds register as widget kind `0x0D` (`li a1,0xd` at `0x801F75F0`), and the list walker `FUN_80031D00` sends kind `0x0D` through its jump table at `0x80010DC0` to `0x800322E0`, which draws the text and returns. The walker's one waiting kind is `0x11`, which only the typewriter kind `1` turns into, and which a confirm press turns back into `0x0D` (`0x80032314..0x8003234C`); no 967 prompt is ever of either. The hook does not raise the `ctx[+0x6B0]` hold for a prompt either: it stores `1` there only on its suppressed path and in its countdown section. A recording is in the [case notes](battle-command-flow/case-notes.md#tutorial-prompts-and-input).

**Start of a prompt.** A state's prompts appear once the state's own menu animation has finished. The hook is suppressed while the glide stepper's return `ctx[+0x6B2]` is non-zero (`bnez` at `0x801F6BB4`), so the prompts register on the first pass after the sub-draw step's glide has landed. The port stages each edge's emission (`BattleState::tutorial_boxes_due`) and registers it once the menu reads its pad again (`BattleState::battle_command_pad_held` clear); a later edge replaces an emission still waiting.

**Hold after a wrong lesson.** A rewind does block the menu for up to 360 vsyncs. `FUN_801F7628` (called at `0x801F7184` and its siblings) starts the `ctx[+0x6B4]` countdown, and the hook's countdown section then raises `ctx[+0x6B0]` every pass until the count runs out or a press lands with no glide up. The expiry re-injects the cancel mask. The port does the same. The refused screen opens and lands, the refusal's prompt and the countdown start on the first pass that would have read the pad (`BattleState::arm_due_tutorial_rewind`), and the count or a press ends in a Cancel press for that screen (`InputState::inject_press`). Each screen's own cancel arm then decides where the player lands:

| Refused screen | Cancel leads to |
|---|---|
| `0x32` flee confirm | `0x1E` round prompt |
| `0x3C` item window | `0x28` command ring |
| `0x78` attack-mode prompt | `0x28` command ring |
| `0x5A` target cursor after `Auto` | `0x78` attack-mode prompt |
| `0x5A` target cursor after a wrong drill string | `0x50` arts entry |
| `0x6E` commit screen | `0x28` command ring |

One port difference. The target cursor drops a cancel while any glide is live
(`0x801D2304`), and the last arrow's pennant glides for 24 frames against the
cursor's 20. Read from the disassembly, a press inside those last frames loses
the injected cancel in retail, and the next confirm commits the refused
string. The port keeps the press until the cursor can take the cancel, so a
wrong drill is always refused.

One difference remains. The hook's re-dispatch after a later glide in the same state (the suppressed path clears the latch) is not modelled. The opening caption also holds the battle, through the side-band tick ([below](#the-opening-caption---the-scus-side-band-not-overlay-967)).

### Opening caption

<a id="the-opening-caption---the-scus-side-band-not-overlay-967"></a>

The sparring fight opens with a caption that does not come from overlay 967. The text is at SCUS `0x80078CB4` (label `BattleUiLabel::SparringIntro`, read off the executable at boot). It is raised by the battle **side-band tick** `FUN_80056208`, a SCUS routine that runs once per frame and dispatches on the stage id `_DAT_8007B64A`. Its stage-`1` arm is a four-phase machine on `ctx[+0x289]`:

```text
800562c8  lbu  v1,0x6(a2)         ; phase 0 waits for ctx[+0x06] == 0x14
800562e8  sb   v0,0x289(a2)       ; phase = 1
800562f8  sh   v0,0x6ae(a2)       ; hold timer 0xB40, drained 8 per frame
80056320  _sw  v0,0x7494(v1)      ; caption pointer _DAT_80077494 = 0x80078CB4
8005631c  jal  0x801d8de8         ; HUD element 0x5A
80056360  jal  0x801d829c         ; camera aimed at the first monster seat
80056370  ...                     ; phase 1: B874 | B938 non-zero zeroes the timer
80056400  sh   s0,0x6ae(v1)       ; expired -> phase 2
80056418  jal  0x801f6b70         ; phase 2: the overlay-967 hook, every frame
800565c4  sh   s0,0x6b0(v0)       ; ctx[+0x6B0] = 1 through phases 0 and 1
```

While the caption is up the round does not start. `FUN_801D0748` tests the hold `ctx[+0x6B0]` at `0x801D0BDC` and returns before its state switch, so `0x14` (the sweep, the seed, `Begin | Run`) does not run until the caption has gone, and the prompt machine only ticks in phase `2`. In the retail frame (`v0_1_battle_start_tetsu`) the caption is centred on the bottom anchor `0xCC`, the same corner as emitter style `9`.

Engine port: the side-band kernel is `engine-battle::battle_sideband`, and
`World::tick_battle_sideband` (`world/battle/sideband.rs`) runs it at the top
of every live battle frame, for both play hosts. The round start asks it first
(`World::battle_sideband_holds_round`): on stage 1 it runs the kernel with the
flow byte at `0x14`, whose caption arm queues the caption on the tutorial box
queue and publishes the hold; the per-frame tick then decays the timer, and
its drain removes the caption and opens the round. The hold also selects the
battle camera's Dialogue close-up, which is the `FUN_801D829C` aim above. A
world with no caption text skips the hold. The phase-1 skip's pad term is the
press or the pump's 32-vsync held window (`0x80056384..0x80056398`), so a
button held through the caption cuts it as a press does.

### End of the sparring fight (`ctx[+0x6B4]` countdown)

<a id="how-the-sparring-fight-ends---the-ctx0x6b4-countdown"></a>

The fight ends on a countdown that starts with the sign-off box. `FUN_801F7628` stores `ctx[+0x6B4] = rate * 360` (`x3`, `x15`, `x8` of the game-speed byte `DAT_1F80037D`, `0x801F7648..0x801F7660`), raises the hold `ctx[+0x6B0] = 1`, clears the pad masks and captures the cancel mask `_DAT_800846D4` into `ctx[+0x88C]`. Every hook call, whether dispatching, latched or suppressed by a box, then reaches the countdown section at `0x801F71F0`:

```text
801f71fc  lh   v0,0x6b4(a0)       ; zero -> skip the section
801f7218  _sh  v0,0x6b0(a0)       ; hold = 1
801f721c  lh   v0,0x6b2(a0)       ; a new press with no box up ...
801f722c  sh   zero,0x6b4(a0)     ; ... zeroes the countdown
801f7258  sw   zero,-0x478c(a0)   ; pad masks cleared (B874 / B938 / B850)
801f7274  subu v0,v0,t2           ; countdown -= frame_step * rate
801f7280  bgtz v0,0x801f7380      ; still positive -> keep holding
801f7290  sltiu v0,v0,0x4         ; lesson < 4:
801f72a4  _sw  v0,-0x478c(a0)     ;   re-inject the cancel mask as a press
801f72c0  sb   v0,0x289(a2)       ; else: side-band phase + 1 (= 3)
801f72f4  jal  0x80024e80         ;   fade (kind 2, 0x40 frames, to black)
801f7318  sb   v1,-0x428f(t0)     ;   DAT_8007BD71 = 0xFE, the battle-end signal
801f735c  sb   v0,-0x42a0(t0)     ;   DAT_8007BD60 |= 0x80, the survived bit
801f7374  jal  0x800355f0         ;   drain the floating-element list
```

The rate cancels, so the hold is 360 vsyncs; a press skips it once the sign-off box has gone. The side-band calls the hook once a battle pass (`jal 0x801F6B70` at `0x80056418`), so the countdown drains a frame step at a time and the pad word it tests is the pass's. The port drains it on the tick that opens a battle frame and holds a press made between passes for the next one (`World::run_sparring_hook_frame`).

The tail stores `0xC8` over the flow byte, a value no `FUN_801D0748` case tests, so `0x14` never reaches `0x1E` and no prompt opens. `World::begin_battle_round` runs the tail instead of the round's setup and leaves the flow at `Idle`. The same routine serves the wrong-lesson rewinds, where the expiry's re-injected Cancel backs the player out of the rejected menu.

On the completion path the expiry raises side-band phase `3`, whose arm ticks the teardown staging `FUN_80025358` and counts `ctx[+0x6CE]` up by the frame step. The frame driver `FUN_80046A20` leaves the battle once that halfword reaches `0x43` (`0x80046DAC`) with the staging's still-loading byte `ctx[+0xB]` clear, storing mode word `2` and clearing the stage id (`0x80046E74`). The results sequencer returns at once while the stage id is non-zero (`0x8004E5B8`), so no spoils are shown or credited, and MAIN INIT turns the survived bit into story flag 1.

**Port.** Phase `2`'s hook is split in two. The dispatch runs on each flow edge (`BattleState::set_battle_flow`; its one-shot latch makes an edge call and a per-frame call equivalent). The per-frame half, the completion tail and the countdown section (`BattleTutorial::completion_tail` / `BattleTutorial::tick_countdown`), runs off the side-band's `SparringHook` effect every battle frame. From the completion tail on, the side-band runs the frame (the flow byte `0xC8` is no `FUN_801D0748` case), the sign-off box is aged there, and the expiry raises phase `3`. `World::tick_battle_sideband` applies the `0x43` exit gate after the side-band pass, as the frame driver does, and exits through `World::finish_battle`.

The port uses the same countdown on both paths. The completion tail ends the fight on its expiry, and a wrong-lesson rewind holds the command flow for the same 360 vsyncs or until a press (`World::sparring_rewind_holds`). The `FUN_801D829C` camera aim at party seat 0 (`0x801F7368`) is not staged.

## Boss stage modules (overlays 968 / 969)

<a id="what-the-two-boss-stage-modules-do-overlays-968--969"></a>

Cort's two battle forms each have a stage overlay that runs a scripted sequence: 968 stages his arrival at the start of the fight, and 969 his defeat when the evolved form's HP runs out. (The code and older notes call 969 the *form transition*; the fight it ends is the last one, and the field it returns to plays the epilogue.) Each module is one function, a phase machine on the battle context's `ctx[+0x289]` byte that controls the first monster seat (the actor the eight-slot table holds at `0x801C937C`, `DAT_801C9370[3]`). Neither is a cast module: none of the three PROT 0898 entry tables that reach the `0903..0966` band names them ([`cast-module.md`](cast-module.md)), and only the stage pager loads them.

`see ghidra/scripts/funcs/overlay_battle_slot_b_0968_0968_801f69f4.txt` and
`see ghidra/scripts/funcs/overlay_battle_slot_b_0969_0969_801f69d8.txt`.

**Entry 968 - `FUN_801F69F4`, seven phases.** Its head is a seven-word jump
table at the image base `0x801F69D8`, bounded by its own `sltiu a0, 7`, and the
body begins in the eighth word. Every tick re-seeds `ctx[+0x6D6] = 0x100`
before dispatching. The phases run on one countdown word in the image's own
data band (`0x801F73F8`, stepped by the scratchpad frame-delta byte
`0x1F800393`) and a frame counter beside it (`0x801F73FC`):

| Phase | What it does |
|---|---|
| `0` | Holds until the eye-space camera word `0x800840BC` passes `0xC00`, walking it and `0x800840C0` there by the frame delta; then raises cue `0x20A` through `FUN_8004FCC8`, spawns three in-image effect records (`0x801F71F0` / `0x7240` / `0x7290`) through `FUN_80050ED4`, stages a fade block at `0x801C9070` and arms the countdown at `0x80`. |
| `1` | Spawns three more records (`0x72D0` / `0x7320` / `0x7388`), then a `FUN_801D829C` camera move framed on the seat's live `+0x34` / `+0x38` / `+0x46`, and sets the seat's tint blend `+0x0C = 0x1000`, its anim rate `+0x21D = 1` and `+0x36 = 0x600`. |
| `2`..`4` | Each walks a different camera axis by the frame delta (`0x800840C0`, `0x800840BC`, the scroll trio `0x8007B790` / `0x92`) and spawns record `0x73A4` on every eighth frame, ending in its own `FUN_801D829C` framing. Phase `4` also sets `ctx[+0x243] = 1` and `ctx[+0x278] = 2`. |
| `5` | Measures a string with `FUN_80035F04` and draws it centred through `FUN_8003541C` at `(0xA0 - width/2, 0x96)` - the boss-name banner - then sets `ctx[+0x278] = 3`. |
| `6` | The hand-back: clears `ctx[+0x243]`, `ctx[+0x278]`, `ctx[+0x6D6]`, `ctx[+0x289]` **and the stage id `0x8007B64A`** that paged the module in, sets the seat's anim rate `+0x21D = 8`, writes flow state `ctx[+0x06] = 0x0B`, rebinds the two backdrop records at `ctx[+0x106C]` / `ctx[+0x1070]`, runs two move-VM effect trees through `FUN_80021B04`, and pushes one rect through `FUN_80058490` ([below](#the-arrival-re-dresses-the-arena)). |

**Entry 969 - `FUN_801F69D8`, four phases.** It has no head table: the image opens on its prologue and branches four ways on the same `ctx[+0x289]`.

| Phase | What it does |
|---|---|
| `0` | Raises cue `0x20B`, forces the action-state byte `ctx[+0x07] = 0xFC`, and writes the first monster seat's HP field `+0x14C = 1`, so the boss survives the killing blow. Parks the acting actor and the two non-acting party seats at fixed `+0x34` / `+0x38` offsets and stages the seat's `+0x21C` / `+0x38` / `+0x46` / `+0x1DC`. |
| `1`, `2` | Shake the camera by alternating the camera word `0x800840BC` between `0x780` and `0x800` every other frame, spawn an in-image record every eighth frame at an offset drawn from the battle RNG `FUN_80056798`, and run their own countdown (`0x801F70DC`) with the fade block at `0x801C9070`. |
| end of `2` | Blanks all four leading actor slots (`+0x04 = 0`, `+0x21C = 0xFF`) and sets both model records' `+0x78 = 0x1000`. |
| `3` | Waits out the countdown and calls `FUN_8003ED04(0)`. |

The module's first pass meets a boss the defeat fade has drained to black, and the frame it draws is a mix of the old and the new:

- The module writes the live place `+0x34` / `+0x38` and leaves the display pair `+0x3C` / `+0x40`, which is the last draw's. The light rays spawn on the display pair (`addiu a0,s1,0x3c` at `0x801F6CFC`).
- The boss's node tick is [skipped](battle-actor-rendering.md#hidden-seats), so his heading and his clip change one pass after his place.
- The camera request goes through `FUN_801D829C`, which the camera walker lands later in the pass. The camera-ghost pass `FUN_8004DC68` runs before that and still tests the boss against the old camera.
- At the end of phase `2` the word `+0x78 = 0x1000` (`0x801F6EE4..0x801F6EF8`) makes both backdrop copies draw black.

### Arena change at the arrival

<a id="the-arrival-re-dresses-the-arena"></a>

At the end of the arrival the arena changes from pink-brown walls to dark-red flesh. The evolved-Cort stage (`jouine`, variant 2, PROT 693) is a two-object shell, and battle init's object edit leaves the two backdrop actors drawing object 0 only, a wall on texture page 12 through CLUT row 473. Phase `6` replaces it in three steps:

- **The rebind** (`0x801F7148..0x801F7180`): for both records, `t = rec[+0x44]`
  (the object table `[count, slot 0, slot 1, ...]`) and `t[+4] = t[+8]` -
  slot 1 over slot 0, count untouched. Battle init's shift left slot 1
  holding object 1, so from here on the shell draws **object 1 alone**: the
  flesh shell on page 13 through CLUT `(32, 479)`, the dark-red veins.
- **The effect trees**: `FUN_80021B04` over `0x80078740` and `0x80078760`.
  The first seats a mode-4 [VRAM-rect scroller](field-ambient-fx.md#the-vram-rect-scroller-render-mode-4)
  on `(0x340, 0, 0x3F, 0xBF)`, the flesh texels, stepping up one row per
  period; the second animates the CLUT `(32, 479)` the flesh samples.
- **The rect push**: `MoveImage` of the empty `16 x 64` strip at
  `(0x340, 0xC0)` onto `(0x370, 0xC0)` - the ground grid's tile window, so the
  procedural floor samples only transparent texels and the flesh shell is the
  only ground.

The engine ports the rebind and the rect push
(`StageEffect::RebindBackdrop` / `StageEffect::MoveImage`); both hosts build
the shell from `SceneHost::battle_stage_object_indices` and apply the move
through `World::apply_battle_vram_moves`. The two effect trees are reported as
`StageEffect::EffectTree` and seated on the boss seat into their own scene
(`World::seat_stage_effect_tree`, `CastFxState::stage_fx`), which the battle
part pass ticks every frame for the rest of the fight: the scroller rolls the
flesh texels and the cycler recolours CLUT `(32, 479)`, both landing on the
battle VRAM through the same queue as the stage module's `MoveImage`.

A PCSX-Redux run shows both trees live in retail ([case notes](battle-command-flow/case-notes.md#flesh-arena-effects)).

Two details of the side-band's own stage arms matter to both modules. The stage-2 arm tests the battle scene loader's step byte `DAT_8007BD71` (`FUN_800520F0`, `gp[+0xA59]`), which the loader holds at `0x11` while it pages the stage overlay in. Below `0x12` the arm clears the pads and pulls the camera back instead of ticking a module that is not in memory yet. The stage-3 arm waits out `ctx[+0x6D8]` and then for the CD to go idle (`FUN_8003DE7C(1)`). The side-band never writes `ctx[+0x289]` for these stages; each module walks its own phases.
stages - each module walks its own phases.

The transition replaces the normal end of the battle. Stage `3` is reached at the head of cleanup state `0x50`: the state opens with the Final Heal sweep (`jal 0x801E6968` at `0x801E5C6C`), and the sweep's tail sets the action SM to `0xFD`. The state's own advance to `0x51` is guarded on `ctx[+0x07]` still reading `0x50` (`0x801E5F4C..0x801E5F5C`), so the value stays and the end-of-action gate `0x5A`, whose survivor count would raise the battle-end signal, never runs.

The results sequencer `FUN_8004E568` would return at once anyway while the stage id is non-zero (`lbu v1,0x332(gp)`, `gp + 0x332 = 0x8007B64A`; `bne` at `0x8004E5B8`), so no spoils are shown or credited. The form transition's phase 3 ends the battle itself: mode word `2` (back to the field) and `DAT_8007BD60 = 0x80`, the won bit MAIN INIT turns into story flag 1 (`0x8003B570..0x8003B590`).

**Engine port.** `engine-battle::battle_stage_module` ports both phase
machines as pure kernels over the state they touch (`arrival_tick`,
`form_transition_tick`), and `World::tick_battle_sideband` hosts them: the
battle-init override writes stage `2` at entry, the round start holds until
the arrival's hand-back, `World::run_boss_transition_arm` writes stage `3`
at the head of cleanup state `0x50`, and the form transition's exit runs the engine's battle
teardown. While a module runs it controls the frame and the camera globals
(`World::battle_cam_pose` returns its camera to both hosts), and the arrival's
boss-name banner is drawn by both hosts through
`battle_hud::battle_stage_banner`. Not staged: the render-node words and the
CD-XA stop.

<a id="light-bursts-in-the-form-transition"></a>

**Spawns of entry 969.** The records are the light that breaks out of Cort's chest, and draw as draw-kind-4 parts like the arrival's:

| Record | When | Where |
|---|---|---|
| `0x801F705C`, `0x801F709C` | phase `0`, once | the fixed point `(0, -0x200, -0x100)` (`0x801F6C3C..0x801F6C4C`), unrotated |
| `0x801F7024` | phase `1`, every eighth pass | the seat's body trio `+0x3C`, rolled by `n * 0xC0 + rand % 512` with `n` the pass count |

After each burst the module writes the fresh node's roll rate `+0x84`: `(rand % 4 + 1) * 4`, negated when a third draw is odd (`0x801F6D14..0x801F6D60`). The end of phase `2` flushes the spawn table (`jal 0x80050E74` at `0x801F6EF4`), so the rays go under the white flash. The world seats them from PROT 0969's image (`StageEffect::SpawnAt`, `World::push_stage_records`).

**The wait ahead of entry 969.** `ctx[+0x6D8]` is the action SM's own countdown. The sweep's tail also increments `ctx[+0x26]`, and the cleanup state it runs in seeds the countdown with `0x96` and not `0x3C` when that byte is non-zero ([exit gates](battle-action-exit-gates.md)). The side-band alone counts it down from there, so the last blow's pose, its damage total, the target's plaque and a magic-level caption stay up for `150` vsyncs. Phase `0` then resets the element list (`FUN_801D99BC`), which removes them. A PCSX-Redux film of the killing blow reads the word at `150` on the pass that enters `0xFD` and at `0` on the pass that leaves it.

The arrival's spawn records draw the crystal columns around the boss. Each opens `model_sel = -1`, but its program makes it a draw-kind-4 part. The spawn wrapper `FUN_80050ED4` places a record through `FUN_80021B04` on the boss seat's `+0x34` / `+0x44` and keeps the handle in a `0x60`-slot table at `0x801C90F0`, which `FUN_80050E74` flushes (`+0x10 |= 8` on each). Phase 1 flushes it (`0x801F6BB8`) before the drop's records go in, retiring phase 0's three. The arm calls the wrapper before its own seat stores, so the drop's records are on the floor the boss is then lifted off.

| Record | Program | Life |
|---|---|---|
| `0x801F72D0`, `0x801F7320` (drop) | op `0x13` default-arm node, op `0x0C` colour word `0xDA000000` / `0xC9000000`, op `0x1F`, `WAIT_SET 0x593`, op `0x0D` (`+0x90 = 0x128`), `WAIT_SET 0x6B`, `HALT` | the crystal columns round the boss, fading toward black (`+0x78` by `+0x90 >> 3` a frame) just past the hand-back |
| `0x801F7388` (drop) | op `0x1E` scroller over `(0x1F8, 0x70, 8, 0x80)`, up 1 a frame, `WAIT_SET 0x5FF`, `HALT` | rolls the columns' texels |
| `0x801F73A4` (trail, phases 2 / 3) | op `0x13`, op `0x0C`, op `0x1F`, op `0x14`, op `0x0D`, `WAIT_SET 0xFF`, `HALT` | gone before the hand-back |

`cort_evolved_card_first_menu`, ten vsyncs into the round prompt, holds the
two columns at `y = 0` with `+0x78 = 0x1E1` - the fade just begun - and the
scroller; the later `cort_evolved_battle_first_menu` holds none of them. The
scene host installs the PROT 0968 image (`World::install_stage_module_image`),
and `World::seat_stage_module_spawn` seats the arrival's records from it into
the stage scene the hand-back's trees join (`CastFxState::stage_fx`), whose
draw-kind-4 parts both hosts draw (`World::active_effect_kind4_draws`). Each
retires itself by its own program; the engine's last column halts about a
hundred ticks past the hand-back.

### Flow state `0x0C`

<a id="flow-0x0c-is-the-boss-stage-modules-baton"></a>

State `0x0C` means that a stage module controls the battle's opening. It occurs only in the evolved-Cort fight. `FUN_801D0748` has no case for the value, so the command flow waits until the module stores `0x0B`.

The state is entered from the `0x0A` arm, which writes `0x0B` unconditionally and then overwrites it with `0x0C` on its `0xB5` branch (`0x801D0DE4`, `0x801D0E0C`). The module is PROT 0968 (loader-B id `0x49`; extraction index = id + `0x37F`), which pages into slot B after the flow byte is already `0x0C`.

The module's entry `0x801F69F4` sets `ctx[+0x6D6] = 0x100` again every tick, so the intro timer reads `256` while the flow waits. Its head is a 7-word jump table at `0x801F69D8` indexed by `ctx[+0x289]` (`lbu a0,0x289(v1)`, `sltiu v1,a0,7`, `jr`), and the module walks that phase byte from `0` to `6` itself. The side-band's stage-2 arm (`0x80056480..0x800564A0`) only ticks it; the side-band's `0x289` writes (`0x800562E8`, `0x8005640C`) belong to the stage-1 arm. A later arm of the module draws its own centred banner through the SCUS text-actor spawner `FUN_8003541C` at `0x801F7098`, and the `0x0A` arm skips the standard composer for this formation.

Control returns with a single store. A scan of the whole 0968 image for `sb ?,0x6(?)` finds one, at `0x801F713C`, in the last phase arm (`0x801F70D8`):

```
801F70E4  lbu  v1,0x7f(s3)        ; s3 = 0x1F800314 -> the scratchpad frame-step byte
801F70E8  lw   v0,0x73f8(a0)      ; a0 = 0x801F0000 -> module-local countdown 0x801F73F8
801F70F0  subu v0,v0,v1           ; countdown -= dt
801F70F4  bgtz v0,0x801F71D4      ; still positive -> keep waiting
801F7120  sb   zero,-0x49b6(v0)   ; stage id 0x8007B64A = 0
801F7128  sh   zero,0x6d6(v1)     ; intro timer = 0
801F712C  sb   zero,0x289(v1)     ; phase = 0
801F7138  addiu v0,zero,0xb
801F713C  sb   v0,0x6(v1)         ; ctx[+0x06] = 0x0B
```

The same block clears the stage id `0x8007B64A` (the `2` that paged this module in, `966 + id` in extraction space). It returns the flow to `0x0B` with the intro timer already zeroed, so `0x0B` expires on its next tick into `0x14`, which sets `0x1E`.

Player input does not shorten the sequence. Its length comes from countdowns measured in battle frame steps. Every phase arm drains the module word `0x801F73F8` by the frame step `*(0x1F800393)` and re-arms it with an immediate: `0x80` (phase 0's exit, `0x801F6B84`), then `+0x100` three times (`0x801F6CC8`, `0x801F6E00`, `0x801F6F30`), `+0x1E0` (`0x801F6FDC`) and `+0xB4`. Phase 0 itself waits on the camera word `0x800840BC` climbing `4 * step` a pass to `0xC00`, then fires cue `0x20A` through `FUN_8004FCC8`. That is about 2000 units from residency to hand-back. The write trace and the length of each phase in vsyncs are in the [case notes](battle-command-flow/case-notes.md#flow-state-0x0c-in-the-evolved-cort-fight).

The port runs both modules once a battle pass by the frame step (`World::run_arrival_module`, `World::run_form_transition_module`, on `BattleState::pass_step`). The countdowns then span the same vsyncs as retail's, and the eighth-frame spawns, with the form transition's three `rand()` draws each, fall every eighth pass, as retail's frame counter takes them. Run once a vsync, the spawns would happen too often by the frame step.

The arrival starts after the camera's entry sweep. The flow byte reaches `0x0C` only in state `0x0A`'s `0xB5` arm, and the frame driver calls the battle tick only once its entry counter has reached `0xFF` ([the entry sweep](battle-stage-camera/camera-framing.md#the-battle-entry-sweep)); until then the stage-2 arm has neither its ramp mode nor the module. During the sweep the boss seat stays blank, as the stage loader left it ([the entry fade](battle-stage-camera/camera-opening.md#the-battle-entry-fade)). `cort_evolved_card_battle_init` (flow `0x00`, counter `0x97`) shows the sweep's own camera, the bare flesh wall, the party's backs and no Cort.

The port loads synchronously, so its side-band pass holds the arrival while `BattleState::battle_entry_sweeping` reads true. Without that hold the module would move the camera and show the boss during the sweep.
