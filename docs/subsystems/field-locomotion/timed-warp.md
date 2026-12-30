# Field locomotion: the timed kind-0 warp

Part of [field locomotion](../field-locomotion.md): the kind-0 trigger's timed warp.

Crossing onto a kind-0 tile does not move the player at once. The kind-0 arm **arms** a timer; the landing is `0x26` vsyncs later behind a fade to black, and the pad stays off for `0x28` more.

- **Arming.** The arm stores the tile, the destination `(_DAT_8007BDD0, _DAT_8007BDD4) = (rec[2], rec[3])` in half-tiles, `_DAT_8007B6B0 = 0x26`, spawns two fades through `FUN_801D58F0` - kind `2` black-to-white over `0x1C` frames holding `0xE` (a fade to black under the subtractive blend), then the reverse ramp delayed `0x29` frames - and clears the player's movement lock.
- **Timer running** (`> 0`, `0x801D1EF4..0x801D2064`). It tags for tear-down the first live actor whose handler `+0x0C` is `0x801DA7F0` (the `4C E1` text balloon, `FUN_8003C764`'s handler), subtracts `DAT_1F800393`, and returns while positive.
- **The landing** is the frame it reaches zero: `_DAT_8007B6B4 = 0x28`, the lock cleared, the encounter step counter re-rolled through `FUN_801DDF48` **only when it is `<= 0`** (`bgtz` at `0x801D1F64`, `jal` at `0x801D1F6C`), `_DAT_8007B6B0 = -1000`, the player seated at `(dest_x * 64 + 64, (dest_z + 1) * 64)`, the last-tile pair re-stamped, the camera re-pinned (`FUN_80017EC8`, `FUN_801DE3E0`, `FUN_801DB8EC`, `FUN_801DAA50`), the floor re-sampled into `+0x16`, and the kind-1 record at `(dest_x >> 1, dest_z >> 1)` run through `FUN_8003BDE0`, so the arrival's own record spawns.

The re-pin is the whole `[4C 39]` sequence in code, so the camera does not ease across a warp. `FUN_801DE3E0` loads the camera block of the record covering the destination and `FUN_801DB8EC` copies its composed shot into the globals on the landing frame, under the fade. A film of `kor3`'s stair warp (`kor3_field_route_walk`, Up held) has retail on pitch `240`, yaw `827`, `H` `256` at the crossing and on the destination's `540` / `0` / `768` from the landing vsync on. `World::tick_field_warp` queues both the query and the snap for the camera's drain; running the mask half alone keeps the old block and eases the yaw across the door.

The `-1000` the landing parks outlives the landing by one system-channel pass, and that pass is what faces the player. The entity tick `FUN_801DA51C` runs the scene's system script before its tail clears the word (`0x801DA7C4..0x801DA7D8`), and a room selector's [`4C 2x`](per-frame-flow.md#gp0x2d8-is-authored-not-computed) turns the player by the octants it moves while the word reads `-1000`. On the same film retail's heading goes `1024` to `2048` on the landing vsync, under the fade. The port cleared the sentinel inside the landing, so the script's pass never saw it and the player stood facing the way he had walked in until the pad turned him; `World::step_field_frame_slice` now clears it after the system slice.
- **The pause.** The player's tick `FUN_801D1344` drains `_DAT_8007B6B4` by the frame delta, clamped at zero (`0x801D161C..0x801D1630`), and skips the pad controller while `_DAT_8007B6B0 > 0` or `_DAT_8007B6B4 != 0` (`0x801D16C8..0x801D16E4`). The player stands **idle** through both spans: with the controller skipped nothing rewrites the clip base, so the settle reads the `2` the [system channel stores every tick](clip-base-settle.md#when-the-system-channels-store-reaches-the-settle).

`_DAT_8007B6B4` is often called a dialogue-pacing countdown; it is one pad hold with several writers, this landing among them, and the player tick is its drain. The timer half does not walk the actor anywhere, and the crossing tile is `(_DAT_8007BDC8, _DAT_8007BDCC)` - a dump printed at the phantom VA `0x801C36AC` reads otherwise ([`overlay-va-aliases.md`](../../reference/overlay-va-aliases.md)).

<a id="the-post-load-hold"></a>

## The post-load hold

The word has three more writers: the script runner `FUN_80039B7C` (`0x10`, at `0x80039D60` / `0x80039F34`, when the byte `0x80073F02` is set), the travel-art fade actor (zero, `0x801EE168` / `0x801EE478`), and `FUN_8003ADAC`, the tail call of the MAN installer `FUN_8003AEB0` (`0x8003BAE0`). The last stores `0x28` on **every map install** - a door, a save load and a return from battle alike - and clears the player's movement lock.

So every scene opens with the pad off for `0x28` vsyncs, no encounter roll (`FUN_801D9E1C` tests the word at `0x801DA14C`), and the party HUD held in its entry arm. A retail capture of a `vell` random encounter left by Run reads the word at `0x28` from the field-back load (game mode `2`) and draining by `2` a tick from the first field frame. Port: `World::seat_map_install_tail`, called from `SceneHost::enter_field_scene` and from the battle exit `World::finish_battle`; the overworld's pad step drains and tests it as the field's does.

After a fight the pad comes back on the fortieth field vsync, regardless of the fight and of how many came before it. A walk that holds a direction through the return stands for `39` ticks and moves on the tick that drains the word to `0`; a player who opens the field menu first spends part of the hold there, so the stand that follows is shorter (`25..30` frames after a heal cast). The full-game ladder reads exactly this after every fight on both hands it was measured on, with no other gate up in those frames (grade: disassembly for the store and the gate, capture for the `vell` drain, engine trace for the stand). Test: `a_fights_return_holds_the_pad_for_the_map_installs_forty_vsyncs`.

The same routine spawns the scene's entry fade: two fade actors through `FUN_80024E80`, id `1`, kind `2` (`B - F`) - a `0x1E`-frame ramp from white to black and an `8`-frame held white, each holding one frame (`0x8003AE20..0x8003AE94`). Bit `0x10` of `0x8008575B` (system flag `0x1B`) turns both to kind `1` (`B + F`, out of white) for one install and is cleared. The `vell` capture reads the screen black for the first `12` field vsyncs and back at the scene's own level by vsync `33`, the subtractive ramp over a scene whose brightest texels sit below its early values. The port runs both actors in `ScreenFxState::module_fades`, which both hosts composite.

<a id="the-conversation-release-hold"></a>

## The conversation release hold

The script runner raises the yielded latch `0x80073F02` when a context parks on a text segment (`0x80039FE4`). When the last context ends and the modal depth `_DAT_801C6EA4+0xA` reaches `0`, it clears the player's engaged bit and, with the latch up, clears it and stores `_DAT_8007B6B4 = 0x10` (`0x80039D44..0x80039D60`, `0x80039F1C..0x80039F34`).

A capture of `town01_npc16_dialogue_first_page` paged with Cross reads `16` on the release frame with the latch cleared, draining by `2` a tick, and the next talk opening only after it reaches `0`. Because the player tick drains before it tests, the pad comes back on the tick the word reaches `0`. The depth counts every context the runner steps, so the release follows the whole record rather than its last box: in `town01`'s Tetsu scene (`s3_rimelm_freeroam` on a Cross timeline) the last box closes at vsync 1442, the record then runs a 400-vsync camera stretch ending in `45 C0 34` / `4C CD` / `21`, and the word reads `16` on the vsync after that `0x21`, draining to `0` as the player first moves at 1859 (grade: capture).

The system channel ends at the same arm every unlocked free-roam tick (`FUN_801DA51C`, `0x801DA78C..0x801DA7BC`), so the latch, whose only stores are the two arms and `0x80039FE4`, fires at the next depth-`0` end whatever scene that falls in; after a record torn down by a scene change that is the first unlocked tick of the new scene, over the post-load `0x28` (grade: disassembly and capture).

On a film of the flying train from `ropeway` to `station3`, whose record shows boxes and then changes the scene, the party readout is up 57 vsyncs after the first frame at frame step 3: the `0x10` of this hold and the readout's `0x28`. The load's own hold would put it at 84. Port: `World::tick_script_release_hold`, a depth-`0` level test over conversations, the modal timeline and stepped helper records.

<a id="the-touch-hold"></a>

## The touch hold

The release hold is the shorter of two. The dialog SM `FUN_80039B7C` stores `0x20` into the scene control block's `+0x62` each time it walks a talker's cursor past text a box has shown (`0x80039C78..0x80039C88`), on every page, on the last and on a picker's answer, but not on the press that opens a picker; the player tick takes the frame step off it, floored at `0`, before its walk gate (`0x801D1668..0x801D1690`, engaged or not); and the pad controller skips both its walk-touch post and its interact probe while it is up (`0x801D07EC..0x801D07FC`, the overworld's twin at `0x801CAFD4`). The scene reset `FUN_8003A024` zeroes it (`0x8003A0B4`). So the touch probes stay off for `32` vsyncs after a talk's last page, against the pad's `16`.

`town01_npc16_dialogue_first_page` with Cross every `8` vsyncs shows it: the byte reads `32` on the page walks at `23`, `55`, `87` and on the close at `111`, draining by `2` a pass, and the talk reopens on `143`, the pass it reaches `0`, though Crosses land at `124` and `132` past the release hold. The placement has turned back off the player meanwhile and starts its next leg first (grade: disassembly + capture). Port: `DialogState::touch_hold`, set where each text runner walks past shown text, drained beside the release hold in the player tick, tested by `World::tick_field_interaction_probe` and the walk-touch dispatch; the walk film seats a state's own value (`retail_touch_hold`).

An open box holds none of this word: the same state with Square pressed under the waiting pager reads `_DAT_8007B6B4 = 0` and the Square edge in `_DAT_8007B874`, so the leader swap's suppressor gate (`FUN_801D27E0`, `0x801D28A4..0x801D28C0`) holds only through the release hold, not under the box. The escape-timer scheduler `FUN_801D2EBC` also skips every frame of the hold (`0x801D2EF4`).

<a id="retail-capture-of-the-warp"></a>

## Retail capture of the warp

From `s3_rimelm_freeroam` with Down held, a position poke onto `town01`'s kind-0 tile `(30,40)` (record `(30,40 : 146,132)`) on vsync 60 ([`autorun_w5b_field_watch.lua`](../../../scripts/pcsx-redux/autorun_w5b_field_watch.lua), write watches on the four globals, exec-BPs on the fade spawner and the re-roll):

| vsync | writer | event |
|---|---|---|
| 60 | `0x801D2218` | crossing: `_DAT_8007B6B0 = 38`, destination `(146, 132)`; `FUN_801D58F0` called twice from `0x801D2234` / `0x801D2254` with `a0 = 2` and `a3 = 0` / `0x29`, colours `0 -> 0xFFFFFF` then `0xFFFFFF -> 0` |
| 62..98 | `0x801D1F3C` | the timer drains by `2` a tick, 19 ticks |
| 98 | `0x801D1F54`, `0x801D1F80` | landing: `_DAT_8007B6B4 = 40`, `_DAT_8007B6B0 = -1000`, player seated at `(9408, 8512)` = `(146 * 64 + 64, 133 * 64)`; no re-roll (the step counter was positive) |
| 98 | `0x801DA7D8` | the **same** tick, `FUN_801DA51C` writes `_DAT_8007B6B0 = 0`: its tail compares the timer with `-1000` and clears it |
| 100..138 | `0x801D162C` | the hold drains by `2` a tick; the pad controller runs again at vsync 138 |

So the landing is `38` vsyncs after the crossing and the pad returns `40` vsyncs after that. The `-1000` sentinel lives for the rest of the landing tick only - it is gone before the next tick's readers (op `0x4C 2x`'s facing turn, the settle's hop gate) look, in any scene whose system channel runs `FUN_801DA51C`. The clip id `+0x5C` reads `2` (idle) from vsync 64 to 136 while Down stays held, and `1` again from 140. Each drain tick also stores the clamped `0` at `0x801D1630` after the `-2` at `0x801D162C` when the hold is already empty.

### Port

`legaia_engine_field::field_warp_tile` carries the timer, the landing, the hold drain, the pad gate and the sentinel clear (`clear_landed_sentinel`); `World::arm_field_warp` / `World::tick_field_warp` apply them. `SceneHost::dispatch_walk_on_trigger` ticks the warp before its tile compare and runs the landing tile's kind-1 record on the landing frame; the kind-0 arm itself is `SceneHost::dispatch_intra_scene_teleport`. `tick_field_warp` ends every frame with the clear.

The pad-off ticks bind the idle clip through `World::field_system_channel_clip_reset`; `engine-scene-host/tests/field_player_clip_disc.rs` pins the captured sequence (walk on the crossing frame, idle through the `0x26` timer and the hold, walk again `0x28` frames after the landing with Down still held).

Each running frame and the landing frame drop `World::cutscene.text_balloon`. Differences: the port has one fade slot, so the fade-in replaces the held fade-out when its delay runs out; the system channel's own gates (its `+0x8A`, the scratchpad dialogue bit, its movement lock) are not modelled; and the camera re-pin is limited to the player `MoveTo` event the hosts follow.
