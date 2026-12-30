# World map: panel actors and the party HUD

Part of [the world map subsystem](../world-map.md): the actors that run the pause-menu entry,
dialogs and fades on the overworld and in the field, and the HP / MP readout that appears when the
player stands still.

Six actors, each a state machine on `ctx[+0x54]`, and one HUD builder share this part of the field
overlay. All seven are function entries in the PROT 0897 image at base `0x801CE818` and in no
other ([`locate-entry-image.py`](../../../scripts/ghidra-analysis/locate-entry-image.py)). The
`overlay_0897_*`-prefixed dumps at these addresses are mis-based
([`dump-corpus-integrity.md`](../../tooling/dump-corpus-integrity.md)).

## Panel actors

| Actor | Phases | Shape |
|---|---|---|
| `FUN_801ED308` | 8, JT `0x801CF4FC` | Pause-menu session (handler `0x30`): ramp, menu spawn, park, Door hand-off. |
| `FUN_801ED590` | 4, if/else ladder | Two-option sub-list. |
| `FUN_801EDF00` | 4, if/else ladder | Return to title. |
| `FUN_801EE5D4` | 5, JT `0x801CF5E4` | Screen-fill fade. |
| `FUN_801EE90C` | 15, JT `0x801CF5FC` | Text box + a near-copy of the fill fade. |
| `FUN_801EF014` | 4, if/else ladder | Flag-window picker. |
| `FUN_801D0D38` | none - an idle timer | Field party HUD. |

### Exits

Every terminal arm makes the same four stores through the scene struct at `0x801C6EA4`:
`scene[+0x2E] = -1`, `scene[+0x40] = ctx[+0x50]`, `ctx[+0x50] = <next handler id>`,
`ctx[+0x54] = 0`. The handler id is what `FUN_801F159C` dispatches on next frame. `scene[+0x2E]`
(the hand-back sentinel) and `scene[+0x3E]` (the completion gate the scene manager polls) are
different halfwords, and the exit writes only the first: in `FUN_801ED308`, `case 5` is
`sh zero,0x3e(v0)` at `0x801ED52C` and the exit arms are `li v0,-0x1; sh v0,0x2e(v1)` at
`0x801ED538`.

### Behaviour of single actors

**`FUN_801ED308`, pause-menu session.**

- The menu button's subsystem actor reaches it from its default handler `7` (`FUN_801F1F4C`). Its
  two terminal arms are the Door of Light / Door of Wind hand-offs ([the save-screen hand-off](panel-subpanels.md#the-save-screen-hand-off)).
- Its tint capture also spawns an actor. The arm at `0x801ED398..0x801ED3E0` saves the live tint
  triple `0x8007BF5D..5F` into `0x8007B634..636`, zeroes the triple and its `+0xA1..A3` mirror,
  clears the flash counter, and calls `FUN_801D841C`, a thirteen-instruction spawn of descriptor
  `0x800706BC` into pool `_DAT_8007C34C` with `+0x5C = 1`. The `jal` at `0x801ED3DC` is the only
  reference to `0x801D841C` on the disc. Ported as `FadeFlashEffect::CaptureAndClearTint` then
  `FadeFlashEffect::SpawnSaveScreen`, both applied by `PanelActorHost`.
- Case 0 ends on the phase store and continues into the next case, so arming and the first ramp
  step share a frame. Case 2 does the same into case 3 on its saturating path, so the hold phase
  can reach phase 4 with a tint restore in one tick.

**`FUN_801EE5D4`, screen-fill fade.** Case 0 also continues into the next case.

**`FUN_801EE90C`, text box** (1100 bytes, 275 instructions).

- It dispatches `ctx[+0x54]` through the 15-entry table at `0x801CF5FC`; `FUN_80031D00` is the
  text-actor tick that advances the MES bytecode one frame. Listings that show only a
  32-instruction (`128`-byte) head are cut at the `jr v0`; the bytes are identical across every
  dump.
- Phases 10..13 are a separate copy of `FUN_801EE5D4`'s cases 0..3 with two omissions: no opening
  panel script, and the first hold arm consults neither the input lock `_DAT_8007BB80` nor the
  text-actor tick. The dispatcher's epilogue runs `FUN_80031D00` only while `ctx[+0x54] < 10`.

**`FUN_801ED590`, two-option list.** Confirm sets `ctx[+0x54] = _DAT_8007BB88 + 2`, so the cursor
picks the next phase: option 0 closes the window (state 2), option 1 takes the `FUN_800266E0` /
`FUN_801D84B4` hand-off (state 3). Cancel goes straight to state 2.

**`FUN_801EF014`, flag-window picker.** The list draws bottom-up, so Down decreases the flag
index. The picker converts the selection to a screen row with
`row = rows - (sel - first_visible) - 1`, passes that to `FUN_801E9DC8` with `wrap = 0`, then
applies the same expression to recover the selection. Its panel is descriptor 14 of the
`0x801F2B98` array: `height = rows * 16`, `y = (8 - rows) * 16 + 0x48`, a window growing upward
from a fixed bottom edge at `0xC8`.

### Pad words

Every kernel reads the **packed** pad words `FUN_8001822C` builds and not the raw BIOS layout: the
confirm mask is packed `0x40` where the raw Cross bit is `0x4000`, and the party HUD's suppress
mask is the packed d-pad. The port's host converts once, in `packed_pad`.

The scripted panels (the coin counter, the lift's floor list, the prize counter) move
their cursor on a second word, `_DAT_8007BB84`, which the window walk `FUN_80031D00`
builds after the panel's handler has run. It contains the edges, and repeats a held
direction after `0x14` frames and every third frame from then on. The handler therefore
reads the word built on the previous frame, while confirm and cancel read the edge word
at once. `PanelRepeat` is the port's copy: a held direction repeats on both hosts, and
the one-frame delay is kept only where the pad is retail's
(`WorldToggles::immediate_pad` off). `_DAT_8007BB80` counts the windows still sliding,
and blocks the floor list's input until they stop (`0x801EF18C..0x801EF198`).

### Writes to game state

One panel actor and one phase of the travel-art actors write game state. `FUN_801EE90C`'s confirm case is a
**full party HP/MP restore**: save-block stores `+0x6CC -> +0x6CE` and
`+0x6D0 -> +0x6D2`, which rebase (less the `0x5C8` block-to-record distance) onto record
`+0x104 -> +0x106` and `+0x108 -> +0x10A`, i.e. `hp_max -> hp_cur` and
`mp_max -> mp_cur` in `legaia_save`. The resolve phase of the travel-art
actors (Riremito `FUN_801EE094` and Rula `FUN_801EE328`, on the [sub-panels
page](panel-subpanels.md)) warps the party to the tile stored for the current map. The engine records that tile on every frame with no
panel actor active, so opening the screen freezes the return point.

<a id="fun_801d0d38---the-field-party-hud"></a>

## Field party HUD `FUN_801D0D38`

The party's HP and MP appear after the player has stood still for a while and hide again on
movement. `FUN_801D0D38` builds the panel every frame behind an idle timer. It runs in the
player's tick (`jal 0x801D0D38` at `0x801D1660`).

### Suppression

The routine returns early when `_DAT_8007B868` is set, when `_DAT_800845C4 == 2`, when any D-pad
bit (`_DAT_8007B850 & 0xF000`) is held, or when `_DAT_1F800394 & 0x0800_0000` is set.
`_DAT_800845C4` is the pause menu's **Field HP Display** option
([`field-menu.md`](../field-menu.md#options-screen)): `0` Immediate, `1` Gradual, `2` Display Off.

The routine is in slot A, so it draws nothing while another image is loaded there. The
field-to-battle transition overlay (PROT 0979 `field_battle_intro`) loads there, and no readout
appears over the intro. Port: `field_hud_suppressed` carries the term
`field_battle_transition_active` (the encounter session's `Transition` phase).

### Idle countdown

It compares the player's `+0x14` / `+0x18` against the pair cached at `_DAT_801F3488` /
`_DAT_801F348A`. A mismatch restarts `_DAT_801F348C` (`0x28` frames under Immediate, `0xA0`
otherwise) and caches the position. A match decrements it by `_DAT_1F800393` (`lbu v1,0x7f(t1)` at
`0x801D0EF8`, `t1 = 0x1F800314`; the soft-reset actor reads the same cell at `0x801EE02C`). The
panel is built once it reaches zero.

The call stands ahead of the pad controller and of every script record, so the routine
compares where the frame found the player. A step the pad or a record makes in a frame
restarts the countdown in the next one. The port keeps that position in
`FieldLocomotion::player_pos_at_readout`.

### Scripts and scene entry

While a script controls the player, or just after a scene load, the countdown keeps
restarting, so the HUD does not appear during scenes. The restart happens when any of
four conditions is true (`0x801D0DC0..0x801D0E0C`):

- the player's engaged bit `+0x10 & 0x80000` (`lw a1,0x1c(s0)` off `0x8007C348` is
  `_DAT_8007C364`);
- `_DAT_1F800394 & 0x400`;
- `_DAT_8007B6B4 != 0`;
- `_DAT_8007B6B0 != 0`.

It starts the same countdown but reads the marker `_DAT_8007B5F4`, which shortens it to
`0` under Immediate and `0x50` under Gradual.

**Engaged bit.** The script runner `FUN_80039B7C` sets it on every frame it steps a
spawned context, so no ending scene shows a party readout. The HUD sees the bit a frame
late. The player node is on `_DAT_8007C34C`, the first list `FUN_80016444` walks, and
the runner steps from `FUN_8003BC08` on the later `_DAT_8007C354` list, so the frame a
record first engages the player still draws the readout. In the port,
`world_map_panel_host::field_hud_rearm_held` evaluates this condition for both hosts and
`FieldPartyHud::rearm_term` delays it by the same frame.

**Load hold.** The last two conditions read the current frame: the player tick
`FUN_801D1344` counts `_DAT_8007B6B4` down at `0x801D1618` before it calls the HUD at
`0x801D1660`. Every map install leaves that word at `0x28` (`FUN_8003ADAC`, the tail
call of the MAN installer `FUN_8003AEB0` at `0x8003BAE0`), so the countdown starts only
once the post-load hold has reached zero. On an ordinary scene entry the readout appears
`0x28` frames after the pad starts working again. The hold loses the whole frame step
once a game frame. `World::drain_player_holds` therefore subtracts it on the vsync that
opens the frame, because subtracting it a vsync at a time ended a hold a frame early
when it was set inside a frame.

**A cutscene** holds this branch too: its record keeps the engaged bit up, and
`_DAT_8007B868` stays `0`. The marker `_DAT_8007B5F4` therefore lives through a scene that
follows a fight, and the readout comes up at once behind it (`kor5` `P2[5]`, capture).

**After a fight** the readout appears on the first frame the pad works. The marker
`_DAT_8007B5F4` has one non-zero writer, the encounter hand-off in `FUN_801DA51C`
(`0x801DA704`, beside the game-mode `8` store and the rumble), which every field fight
passes, a boss included. The HUD clears it on every frame that does not take the restart
branch (the suppress exit's delay slot at `0x801D0DBC`, the position compare's at
`0x801D0EAC`). A battle and the intro replace slot A, so the marker survives to the load
after the fight, whose hold keeps the HUD in the restart branch at a countdown of `0`. A
retail capture of a `vell` random encounter left by Run shows this: the hold starts at
`0x28` from the load, the marker is `1` and the countdown `0` while the hold runs, and
the marker is cleared on the frame the hold reaches `0`.

Port: `world_map_panel_host::field_hud_warp_rearm` (the two words) and
`FieldPartyHud::tick_marked` (the marker, raised from
`EncounterState::hud_short_idle_raises`). The scratchpad word's two bits are in the
engine's `story_flags`. The menu lock `0x0800_0000` suppresses the readout
(`0x801D0D98..0x801D0DAC`), so the scenes whose script raises it (`2E 1B`, `town0e` and
`urudre1`) show none. The system lock `0x400` keeps the HUD in the restart branch
(`0x801D0DE0`).

### Layout

The panel's top edge is `12`, and drops to `0xAA` when the player's position, projected through
`FUN_800195A8`, has a screen `y` under `0x30`. Each party member gets a column `0x64` pixels
further right, drawn from the `0x80084140 + n*0x414` record: name `+0x86F`, level `+0x6F8`, HP
`+0x6CC`/`+0x6CE`, MP `+0x6D0`/`+0x6D2` (relative to the `0x80084140` base). A second pass emits
the bar frames as `0x05`-tagged line primitives.

<a id="engine-port"></a>

## Port

`legaia_engine_field::world_map_panel_actors` carries all seven as pure
phase-transition kernels: `fade_flash_tick`, `sub_list_tick`,
`soft_reset_tick`, `fill_fade_tick`, `text_box_tick`, `flag_window_tick` and
`field_hud_tick`. Each returns its next phase plus an effect list naming the
retail calls (post the fill primitive, capture or restore the tint triple, run
a panel script, set a story flag); the host applies them.

The host is `legaia_engine_field::world_map_panel_host::PanelActorHost`, on
`WorldMapController::panels`, stepped once a frame by `World::tick_world_map`. It holds the state
the phases read (the brightness accumulator and flash counter, the shared cursor, the records
slide, the tint triple and its saved copy, the scene-struct fields) and routes the picker's flag
traffic into the world's system flag bank. `ActorExit::apply` performs the four exit stores
against the host's mirrors.

### Actors that wait for the host

Three machines stop in a phase and do not exit on their own, so a host has to release them:

- `FUN_801EE90C` entered at phase 0 jumps to the fill-fade block at phase 10,
  walks 11..13, and settles on phase **14**, whose body is
  `scene[+0x3E] = 0`.
- `FUN_801ED308` parks at phase 3 until the save-screen hand-off writes the flash
  counter.
- `FUN_801EDF00`'s phase 3 only redraws.

Retail releases them from outside: the scene manager watching `scene[+0x3E]`, the menu overlay's
save UI, the executable reload. The port supplies an entry phase per actor
(`PanelActorKind::entry_phase`, which starts the text box at its prompt) and a dismiss
(`PanelActorHost::dismiss`).

### Inputs the port supplies

Three inputs do not come from retail:

- **The panel scripts.** Retail's live at overlay VAs (`0x801F3274`,
  `0x801F3284`, `0x801F32B4`, `0x801F32DC`, `0x801F2A88`, `0x801F3304`) the
  engine does not load. `PanelScripts::stand_in` ships a minimal table keyed
  by the same VAs.
- **The handler-id table.** `FUN_801F159C` turns a retiring actor's new `ctx[+0x50]` into a
  function pointer through the 52-entry `PTR_FUN_801F33B4`. The dispatcher is ported
  (`legaia_engine_field::submode_hub_actors::hub_dispatch`) but takes the resolved handler as a
  closure.

  The fade/flash exits pick `0x29` and `0x2B`, whose table words in the PROT 0897 image are
  `FUN_801EE094` (Riremito) and `FUN_801EE328` (Rula). `PanelActorHost::retire` follows them as
  the travel arts (`TravelArt::for_handler_id`), as the pause-menu path
  (`World::tick_pause_session`) does, and follows `0` to the close tick. The sub-list, text-box
  and flag-window exits return to `0x1A`, the draw tick `FUN_801F20B0`, which it runs next
  (`PanelActorKind::DrawTick`): state `0` installs the panel script at `0x801F2A88` (one
  `CloseAll` record in the PROT 0897 image), then it pumps and clears the completion gate while
  the input lock is down, and the actor retires.
- <a id="the-chords-that-install-an-actor"></a>**The button chords that open an actor.** Retail
  reaches these actors from debug branches in the controller. The engine binds Square (sub-list),
  L1 (fade/flash, pressed again to release), L2 (fill fade), R1 (flag window), R2 (text box) and
  Start (soft reset), in walk mode only, behind `WorldMapState::dev_panel_chords`. That flag is
  the hosts' developer opt-in (the native `LEGAIA_DEV_MENU`, the play page's dev-menu switch) and
  is separate from the top-view camera's `debug_enabled`, which a scene picker arms. The chords
  are the port's own bindings, and L1 among them is retail's map-display button. The sub-list's
  state-3 hand-off installs the Riremito travel art, and Square while an actor is up dismisses it.
