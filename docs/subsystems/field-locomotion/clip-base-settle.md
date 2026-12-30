# Field locomotion: the clip base and the settle tail

Part of [field locomotion](../field-locomotion.md): how the walk clip's base and its settle tail are chosen.

Retail picks the player's clip in three steps, and the controller is only the first.

1. **`FUN_801d01b0` writes the clip base `_DAT_8007BDD8`** (`0x801D0424..0x801D04A4`) on every frame it runs with the clip id `+0x5c` positive. No direction held stores `2`. A direction under the plain walk step `8` stores `1`; any other base step (run, turbo, forced slow) stores `3`; and under `_DAT_8007B6A8` the store is overwritten with the sentinel `99`. The same frames stamp `+0x6a = 8` and raise the party-bank bit `+0x10 |= 0x1000000`.
2. **The settle `FUN_801d1ba0` strides the base into a clip id** (`0x801D1D88..0x801D1EAC`): `base + leader * 7` into `+0x5c`, the leader being `_DAT_8007B8F8`. The sentinel instead stores `leader + 1` and drops the party-bank bit.
3. **`FUN_800204F8` binds it**: record `id - 1` of the party bundle (PROT 0874 section 1) when the bit is set, of the scene's own bundle otherwise, rewinding when the id changed.

| base | bank slot | clip | writer |
|---|---|---|---|
| `1` | `0` | walk | pad walk, hop tear-down |
| `2` | `1` | idle | pad idle, scene entry (SCUS `0x8003B364`), system channel |
| `3` | `2` | run | pad run |
| `6` | `5` | hop | hop take-off (`FUN_801d2298`) |
| `7` | `6` | land | hop landing crossing (`FUN_801d2298`) |
| `99` | - | overworld walk | pad, under `_DAT_8007B6A8` |

Other writers: the walk-on dispatcher `FUN_801D1EC4` and the touch post `FUN_801d5b5c` (each `2`, under `_DAT_8007B6A8` only), and field-VM op `0x22` aimed at the player (its operand).

<a id="the-sentinel-99-is-the-overworld-walk"></a>

## Sentinel `99`

On the three kingdom maps a held direction stores `99` and the settle binds clip `leader + 1` with the party-bank bit down: record `leader` of the kingdom's own ANM bundle (`*(0x8007B888)`, slot 4 of the kingdom bundle - [`world-map-overlay.md`](../../formats/world-map-overlay.md)). Standing stores `2` and binds the party idle as in a town. Every retail overworld state holds `_DAT_8007B6A8 = 1` and the idle `+0x5C = 2`.

Slots `0` and `1` are capture-pinned ([`anm.md`](../../formats/anm.md)); `2`, `5` and `6` rest on the writers' arithmetic plus the capture below. The run clip is reached by a held **Cross or R1**; Square and Circle are not in the run mask and never change the record.

<a id="retail-capture-of-the-base-writers"></a>

## Retail capture of the base writers

A width-4 write watch on `_DAT_8007BDD8` from `s3_rimelm_freeroam` (`town01`; [`autorun_w5b_field_watch.lua`](../../../scripts/pcsx-redux/autorun_w5b_field_watch.lua), which decodes the store at the watch's `pc`) sees every table row written by the named site, one write per field tick:

- idle `2` at `0x801D04A4`, walk `1` at `0x801D0498`, run `3` at `0x801D0498` under R1 + direction and under Cross + direction alike; the clip id `+0x5C` reads `1` / `2` / `3` on the same ticks (Vahn leads, so `base + 0 * 7`);
- a ledge hop at `(5152, 96)` with Up held: `6` at `0x801D22FC`, `7` at `0x801D237C` seven ticks later, `1` at `0x801D23E0` three ticks after that, all with `ra = 0x801D22C8` inside `FUN_801d2298`; the floor goes `48 -> -128`.

It also finds the **system channel's store**: `sw v0,-0x4228(v1)` at `0x80039D94` stores `2`. That is `FUN_80039B7C`, the per-actor interaction stepper, in the arm that **starts** an interaction - taken when the actor's `+0x9C` is `0`, storing only when the scene control block's `+0xA` interaction count is below `2`.

The same arm raises the player's movement lock and bumps the count; the arm that ends the script drops the count and, at zero, clears the lock. In free roam its `a0` is the system channel `0x8007E694`, ticked by `FUN_801DA51C` (`jal 0x80039B7C` at `0x801DA7BC`) after the player's tick. The base's two readers are `0x801D1D8C` and `0x801D1E08`, both in the settle, so each tick runs pad write -> settle reads -> system-channel store of `2`.

<a id="when-the-system-channels-store-reaches-the-settle"></a>

<a id="when-the-system-channels-store-reaches-the-settle"></a>

## Timing of the system channel's store

`FUN_801DA51C` calls `FUN_80039B7C` for the system channel only when the channel's own `+0x10 & 0x100` (script running) is up or the **player's** `+0x10 & 0x80000` is clear (`0x801DA78C..0x801DA7AC`), and not at all under the channel's `+0x8A`, its own `0x80000`, or scratchpad `0x1F800394 & 0x8000`. So the store runs on every tick the player is not movement-locked, after the settle has read the base.

While the pad controller runs it rewrites the base before the next settle and the store is invisible. The store decides the clip only on a tick the controller skips **without** a lock, and on the tick a lock begins. Captures (same script, per-vsync samples of `+0x5C` and of the count `*0x801C6EA4 + 0xA`):

- **A talk opened running** (`s4_rimelm_door_transition`, player at `(3456, 3072)`, Down held, Cross pressed): on the talk's first tick the pad stores run `3` and the system channel `2`; the clip id reads `3` for that tick and `2` for every tick after, with no further store for the 150-vsync capture. The player stands idle through the conversation.
- **A base changed under the lock** (`town01_npc16_dialogue_first_page`, base poked to walk `1`): the next settle binds clip `1` and it stays `1` for the 160-vsync capture; no store arrives to undo it, with the count at `2..4`.
- **A ledge hop** holds the lock through its phases: no store at `0x80039D94` between the take-off `6` and the tear-down `1`.
- **A kind-0 warp** is the case the store decides: the warp clears the lock when it arms, the pad controller is skipped through the timer and the hold, and every settle reads the `2` the previous tick's store left. See [the timed warp](timed-warp.md).

## The player's clip control word

The pick only names the clip. How it plays is the player's `+0x62`, read by the same clip tick every actor runs ([`anm.md`](../../formats/anm.md#playback-the-frame-cursor)): with the clamp bit `0x08` up the cursor stops on the clip's last position and the end latch `0x100` stays raised (`0x80020700..0x8002072C`); clear, the cursor wraps to frame 0. Nothing in the pad controller writes the word (`FUN_801d01b0` has no `+0x62` store), so a bit stays until a writer changes it. Two writers raise the clamp on the player:

- **The ledge hop.** `FUN_801d2298` ORs `8` into the player's `+0x62` at take-off (`0x801D22E0..0x801D22EC`) and again at the landing crossing (`0x801D2374..0x801D2384`), and clears it at tear-down (`andi 0xfff7`, `0x801D23AC..0x801D23B8`). The take-off clip (base `6`) and the landing clip (base `7`) each play one pass and hold their last frame; the walk the tear-down binds loops again.
- **A script's one-shot gesture.** `AB F8 03` raises the clamp, `A2 F8 <id>` binds the clip, `AC F8 08` / `AD F8 08` clear the latch and wait for it, and `AC F8 03` drops the clamp with the next pick. `cave01` `P2[2]`, Noa's introduction beside Terra, plays her getting-up (scene clip `29`, 120 frames) this way with dialogue between the bind and the wait: she rests on the last frame until the text closes. A retail capture ([`autorun_player_clip_beat.lua`](../../../scripts/pcsx-redux/autorun_player_clip_beat.lua) with `LEGAIA_CAVE01_REENTRY=1`, which re-enters `cave01` on flag `0x156`) reads the cursor from 16 to 1919 in 238 vsyncs, then `+0x62 = 0x11D` (clamp, end latch) with the cursor parked on 1919 until the run clip `10` replaces it.
- The clear costs the spin a frame. `AD F8 08` reads the bit `AC F8 08` wrote in the same slice, so the pair never passes on the visit that runs the clear, however long ago the clip ended; the player's clip tick raises the latch again on the next frame (a clamped clip resting on its end re-latches every tick) and the spin passes there. `nilboa` `P2[7]` lands its scripted hop on clip `7`, waits `4A 21` and then runs the pair: on a walk film the hop's landing clip binds at vsync `631`, the wait passes on its seventeenth visit at `663`, and retail binds the next clip at `665` (grade: capture for the vsyncs, disassembly for the two ops). Port: `CutsceneTimeline::player_latch_lowered`.

The clamp comes off when the player is free again. The player's tick stores `+0x62 &= 0xFFF7` on every game frame on which he is neither engaged (`+0x10 & 0x80000`) nor under the system lock (`0x1F800394 & 0x400`), ahead of the warp and hold tests, so through the post-load hold too (`FUN_801D1344`, `0x801D1694..0x801D16D4`). The overworlds run the same tick.

A door's entry also starts from a fresh word: MAIN INIT spawns the player from the template `0x800705FC` (`0x801D6D6C..0x801D6D7C`), whose `+2` halfword `0x0015` is the clip word (`FUN_80020DE0`, `0x80020EB8`), with no hold and no clamp. A return from a battle or a minigame does not. The warp arm jumps over that spawn (`0x801D6D00`) and copies the old player object back with the rest of the actor block (`0x801D69FC..0x801D6A48`), clip word included. Both arms then seat the idle base, the party-bank bit and the rate `8` in the MAN loader (`0x8003B304..0x8003B364`).

Records rely on it. `town0b` `P2[26]`, the first fight of the Seru attack, raises the clamp for a gesture, ends on `3E 00 02` and never lowers it; `garmel` `P2[11]` and `vozz` `P2[13]` end the same way. A PCSX-Redux run from inside that fight reads `+0x62 = 0x0015` once the field is back, and the walk clip looping under the pad; a breakpoint on the spawn at `0x801D6D74` is not reached on that return. Port: `World::release_free_player_clamp` in both walk steps, `World::spawn_player_clip` on a door's entry, `World::rest_player_clip` on the return.

The speed is the player's `+0x6A`. The pad controller stamps `8` on every frame it runs; a cutscene sets it with `CC F8 41 <rate>` (op `0x4C` nibble-4 sub-1, the operand halved with a floor of `1`). `cave01` slows Noa to `4` for scene clip `20` (`CC F8 41 08`, `A2 F8 14`, `AD F8 08`, then `CC F8 41 10`): the same capture reads that clip's cursor from 16 to 319 in 78 vsyncs, four units a vsync, against eight for the rate-8 clips around it.

`0xF8` reaches the player because the id resolver `FUN_8003C83C` returns `_DAT_8007C364` for it, so `0x2B` / `0x2C` with that target write the player's word, not the calling record's.

## Engine port of the clip pick

The pad step writes `World::locomotion.clip_base` through `legaia_engine_field::field_player_clip::locomotion_clip_base`; the hop tick applies the phase machine's stamps; `World::field_settle_clip_tail` runs `settle_clip_pick` and hands the bank slot to `FieldPlayerAnim::select_retail_slot`. Both play hosts build the player's clips with `FieldPlayerAnim::from_locomotion_bank`, which loads the leader's whole seven-record bank.

The player's `+0x62` is the player actor's `move_state.local_flags`. The hop tick writes its clamp there, a cutscene timeline's `AB F8` / `AC F8` land there (`World::player_clip_flag_op`), and a conversation's or a prop ride's own cursor for the player copies its control bits there (`World::mirror_player_clip_control`).

The rate is `World::locomotion.player_clip_rate`, reset to `8` by the pad step and set by a cutscene timeline's `CC F8 41` (the immediate form; a ramp is not carried); the timeline's end-latch countdown for `AD F8 08` is measured at it (`World::player_scene_clip_end_ticks`). `World::tick_field_player_anim` hands the word to `FieldPlayerAnim::tick_with_flags`, which advances the picked clip - the scene record, else the bank slot - through `legaia_engine_vm::actor_tick::clip_cursor_tick` and writes the latch back. A scripted scene clip (`A2 F8 <id>` with the party-bank bit down) is that record's pick restarted at frame 0 (`FieldPlayerAnim::bind_scripted`), not a queued playthrough.

The hosts load a scene clip from their scene bundle in the frame tail after the tick that picked it, so on that one tick the body holds its last pose (`SCENE_RESOLVE_HOLD`) rather than falling back to the motion pair.

When a script moves the player while the pick is the standing clip (op `0x41` and its siblings), retail slides the body in the standing pose. The port adds the motion-derived walk: the body walks instead, held over the vsyncs between the script's steps (`SCRIPT_WALK_HOLD`). `World::locomotion.script_walk` turns it on: the play hosts do by default (*Walk in scenes*, `--no-script-walk`), and retail mode, a bare `World` and the retail comparisons leave it off.

A moving pick - the run a cutscene names, the hop's two clips - always plays as retail's. Disc-gated coverage: `engine-session/tests/player_one_shot_clip_disc.rs` (the `cave01` getting-up and a `town01` hop, each holding its last frame) and `player_clip_follows_walk_disc.rs` (the walk clip along the re-poll tiles, after a fight entered under the clamp, and across a grid of tiles in every field scene).

A player whose height a script holds (`+0x10 & 0x20000000`, set by `B1 F8 1D`) is carried, not walked - flown in, lifted, ridden on a platform - and its moves never start the walk (`World::detect_field_actor_motion`): `rugi` `P2[72]` drifts the landing party forward on a `C1 F8` leg with all three on idle, and `dohaty`'s lift picks idle with `A2 F8 02` before its ramp.

The system channel's store is `World::tick_field_system_channel_clip_reset`, run once per field tick after the settle and skipped while `World::field_player_movement_locked` holds (the `0x80000` bit, an open dialogue, a cutscene timeline, the tile board, a ledge hop or a scripted arc). A kind-0 warp is not a lock, so its ticks idle.

### Script writers

Op `0x22` `EXEC_MOVE` (`0x801DE998..0x801DEAB8`) and the player arm of op `4C 51` (`0x801E1954..0x801E1A3C`) each test the context against `_DAT_8007C364`, store their clip operand into `_DAT_8007BDD8`, and run the pick and bind at once. The port routes both through `World::field_player_script_clip`.

Both ops also store `-2` over the bound clip id `+0x5E` before the bind (`0x801DE9A8..0x801DE9B4`, `0x801E1964`), so an op that names the clip already playing starts it from its first frame (`World::seat_player_poked_party_clip`).

`4C 51` first writes the party-bank bit from its depth byte's bit 7 on the resolved actor, the player included (`0x801E1828..0x801E1858`), so a player seat with a depth below `0x80` picks scene record `move_id - 1` ([sub-1](../script-vm-menuctrl.md#sub-1-the-seat-binds-its-move-clip)). Disc-gated coverage: `engine-session/tests/rugi_arrival_player_clip_disc.rs` (Vahn's flight into Rogue's Tower, and every shipped player seat of that shape binding its scene record).

A script ExecMove on the player (`A2 F8 <id>`) with the party-bank bit up strides into the leader's bank; only a pick that binds the **scene** bank also queues the scene-record one-shot the hosts draw over idle / walk (`World::player_move_cue`), and the drain refuses a one-shot whose bone count differs from the player's clips.

### The party-bank bit from scripts

`B1 F8 18` / `B2 F8 18` are op `0x31` / `0x32` (`CFLAG_SET` / `CFLAG_CLR`) with the extended target `0xF8`, which `FUN_8003C83C` resolves to the player object. The field VM hands every `0xF8`-targeted `0x31` / `0x32` to the host (`FieldPlayerHost::player_cflag`), and the port routes bit `24` to `World::locomotion.player_party_bank` (`World::field_player_cflag`). The player's other script-written bits (`0x01`, `0x0A`, `0x0D`, `0x13`, `0x15`, `0x1D`, `0x1F`) stay on the caller's context, because the port has no single player `+0x10` word their readers consult.

### The clip override `_DAT_8007B6AC`

Op `4C CE <value>` stores its byte there (`0x801E2A20..0x801E2A30`); scene entry zeroes it (SCUS `0x8003B6F0`, inside `FUN_8003AEB0`). While non-zero, a party-flagged pick binds `base + override - 1` from the **scene** bank, the party-bank bit cleared around the bind. Its two disc users are `jagaroom` (`4C CE 24`, after `CC F8 50 26 00` swaps the player's mesh to scene model `0x26`) and `urudre1` (`4C CE 12`, cleared by `4C CE 00`).

The port keeps it on `World::locomotion.clip_override`; a pick that lands in the scene bank goes to `FieldPlayerAnim::select_scene_record`, loaded from the scene's ANM bundle (`FieldPlayerAnim::resolve_scene_clip`). A scene record whose bone count differs from the player's clips is refused and the motion-derived pair plays instead.

### The model swap

A player-targeted `4C 50` (`CC F8 50 lo hi`) reaches the port as `World::field_player_set_model`: it writes the party-bank bit (raised for `>= 0xF0`, dropped below) and the model id on `World::locomotion.player_live_model`.

A change raises a rig-change signal (`World::take_player_rig_change`) both hosts drain each frame, rebuilding the rig from `SceneHost::player_rig_mesh`: the lead's field form with no re-stage, player-bank slot `value - 0xF0` at or above `0xF0`, scene-bank model `value` below it. A party-slot mesh takes that slot's locomotion rest pose and bone cap; a scene-bank mesh takes neither. Whether the bone-count guard fires on `jagaroom`'s swapped mesh has not been measured.
