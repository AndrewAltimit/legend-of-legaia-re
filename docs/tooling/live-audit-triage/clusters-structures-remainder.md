# Live-audit cluster notes: blocking structures, panels and the remainder

Part of [live-audit triage](../live-audit-triage.md): the structures the drain was blocked on, the ringside still, the battle panels, singles and the permissive-only rows.

## The three structures the drain was blocked on

W-shaped wiring rows come in two kinds, and the ones that survive several
passes are almost always the second: a call is missing because a *structure*
is. Three of them, and what each turned out to cost.

### The morph seat: two buffers, not a caller

`8002174c` x2 (`morph_weight_apply`) read as "no spawn site allocates from
descriptor `0x8007068C`", which was the wrong half of the sentence: the site
is shipped content, the host hook for it is live, and what it did not do is
build the two buffers the handler walks (`actor+0x4C` block, `actor+0x90`
rest pose). Both are now built by `World::spawn_morph_weight_actor`, the rest
of `FUN_801D77F4` ported - so the row cost one routine's tail and a pool-tick
arm, not a producer hunt.

The census that came with it is the reusable part. Retail walks the morph
block with **three different record strides** across two routines, and a
block of one record is the only shape on which they agree. Every block the
disc ships is that shape, so the disagreement is unobservable - which is a
different claim from "the strides are the same", and only a census separates
them.

### The banner: the raiser was in `SCUS_942.54`

`801e2524` / `801e2650` (`flash_ramp`) named their blocker as the *raiser* of
`ctx[+0x28B]` and looked for it in the battle overlay. Every *raise* of that
byte on the disc is in `FUN_8004AD80`, which is SCUS-resident, so an overlay
sweep for the raiser returns nothing and reads as a negative result; the only
overlay write is the tick's own clear, `sb zero,0x28b(v0)` at `0x801E263C`
inside `FUN_801E2524` itself. The routine's commit body is ported and live; the raise is one arm (`0x8004B754..0x8004BB44`) beside the port's slow-motion arm.

The lesson for a blocker sentence: "unfound in *X*" is a claim about where
the search ran, and it ages into "does not exist" unless the scope is written
down next to it.

### The fade: two models of one block

`80020c14` x2 / `80025000` (`fade_ramp`) were the byte-exact transcription of
a block the engine *also* modelled, live, with different arithmetic
(`fade::FadeState`). That is the shape a `REPLACED-BY:` marker is for, and it
would have been wrong here: the two disagreed on the last frames of a ramp -
the engine latched on the target, retail keeps accumulating and clamps on the
delta's sign. A marker saying "a Rust mechanism already does this" would have
hidden a measurable difference. The wire was to delegate the live model's
step to the transcription, which removes both the difference and the row.

### And two that stayed, then wired

`801db318` / `801db9c4` (`pool_ops`) were the counter-examples - blockers that
survived a re-read - and both are wired now, for reasons the old blockers did
not foresee. The formation squash turned out to be the per-round recentre that
puts a three-on-one formation `+13` in Z, so `World::normalize_battle_formation`
runs it from `begin_battle_round` and the ring's first cancel, focus shift
included ([battle.md](../../subsystems/battle.md#stage-seats-fun_800513f0-placement-tables)).
The pool flag-word scrub waited on the one other writer of `actor+0x8`, the
near-camera ghost pass `FUN_8004DC68`; with that ported
(`engine-battle-vm::battle_action::camera_ghost_pass`, run every battle frame) the
scrub runs from the pose hook's out-of-range guard in `vm_hosts.rs`, and both
hosts draw the bits through `engine-battle::battle_body_blend`.

## The ringside still: one loader, three verdicts

`801f6b24` x5 (`panel_backread_loader`) was one disclosure over three jobs,
and each job has its own answer.

| anchor | job | verdict |
|---|---|---|
| `backread_texture_variant` | which still (`sltu` over the lead's HP pair) | live - `World::exit_muscle_dome` runs it at the dome leg's end through `muscle_ringside::still_prot_index` |
| `backread_slice_rect` | the four upload rects | live - `ringside_backdrop::still_sheet_rgba` lays the bands down at them, and both play hosts build the still's sheet through it |
| `BackreadStep` / `for_phase` / `backread_tick` | the frame-sliced read schedule | `REPLACE` - the scene host's synchronous whole-entry read; no sector read is in flight to poll |

The disclosure had named two blockers: the sequencer above the loader
(`FUN_80025358`, unported) and a hub pass that samples the rect. The first was
only a blocker for the *schedule*: the pick and the rects do not need the
sequencer, because the port's battle end for a dome leg is a single call and
the port reads the entry whole. The second was real and is now built - the
contest hub's backdrop level (`muscle_ringside::ReentryHub`) and its still
arm (`ringside_backdrop::ringside_still_quads`, `FUN_801D00F8`), drawn on both
play hosts.

The capture that settled *when* the arm runs was already on disk: the
checkpoint RAM of a three-visit dome run holds the still's two packets on the
second and third visits, at the level arm `0x0A` had reached
([`ringside-still.md`](../../formats/ringside-still.md#on-a-natural-re-entry)).

## The battle panel cluster: three wired, one re-framed, one held

| anchor | verdict | what it rests on |
|---|---|---|
| `801d84c0` `result_subject` (was `panel_labels`) | live | the four buffers are the battle-result messages, not panel labels; the solo / team build arm now words the post-battle report's victory line on both play hosts |
| `801dbc30` `cross_out_mark` | live | both play hosts draw it through `engine-ui`'s `battle_command_ui::cross_out_mark_sprite` (ring marks switched by `battle_hud::battle_ring_marks`); the standalone minigames page places the dome ring's X from it too (`mark_quad`) |
| `801d32bc` `step_actor_cursor` | live | the ring's cancel arm (`0x801D11B4`) runs it backward through `World::step_back_battle_command`, on both play hosts' pads |
| `801d57e8` / `801d5778` | held | the mutable placement-table seat array below `engine-vm`, and its other two writers |

### `panel_labels` read the wrong thing out of the right bytes

The row's old blocker - "a four-label buffer on `engine-ui` plus three
un-lifted caption strings" - described buffers that do not exist. Resolving
the six pool addresses the two arms copy and append (`0x801F4C2C..0x801F4CC4`
in the `0898` image) gives a victory line with its spoils sentence, a defeat
line, and the two escape outcomes; `FUN_8003CBF8(buf, 0xC1, 1)` is not a
width measurement but the locator for the `0xC1` name escape, whose operand
the roster arm then patches. And every one of the four patches reads the
**first** seat, so the old model's per-seat participant ids were wrong too.
The port's victory line had been naming a team of one for a lone lead.

### `step_actor_cursor` is not a turn-order choice

The row read as "adopt retail's cursor order over initiative". Initiative is
the execution order, and the port's command order is already retail's slot
scan. The six call sites (the round reset and `FUN_801D388C`'s cases `0x10`,
`0x11`, `0x21` and its shared tail) make it the command window's member
cursor, and its backward arms were the one thing the port's command session
had no counterpart for. The ring's cancel now is that counterpart: counter
zero reopens the round prompt, anything else steps back to the previous
selectable member's ring and refunds an item commit - see
[battle.md](../../subsystems/battle.md#the-rings-cancel-steps-back-a-member). The
commit-confirm screen's `Reselect` (case `0x21`) stays seatless, because the
port stages no `0x6E` screen.

## Singles re-read against their retail call sites

Each row was re-read to the end of its tag and against the `jal` sites that
reach the address; the verdict is what the call site supports.

| anchor | verdict | the call site, and why |
|---|---|---|
| `8001fa00` `init_identity_index_list` | live | MAIN_INIT's `jal` at `0x801D7384` seeds the fog-particle pool's free stack (`pool, pool + 4, 0x50`); `FogPool::reset` now seeds through it |
| `800265e8` `seed_boot_offset_table` | `REPLACE` | boot `jal` at `0x8001601C`; the audio host keeps one flat `SpuRam`, no slot-indexed base map |
| `8001d7f8` / `8001d424` scene-name sync | `REPLACE` | `0x8001FDC0` (the op-`0x3F` packet) and the dev-arm boot read at `0x80016024`; the port carries the destination as a label |
| `8003cb54` `mes_append_escape` / `mes_string_end_offset` | live | its three sites compose the death-spoils captions; the knockdown-end commit runs `FUN_8004AD80`'s arm (`engine-battle::battle_steal`) and composes them the same way - see [steal-table.md](../../formats/steal-table.md#the-steal-attack) |
| `80050e74` `halt_part_actor` / `flush_part_actor_pool` | `REPLACE` | 89 `jal`s, all in the stager overlays PROT 0911..0969; `World::tick_summon` drops the whole `SummonScene` once it finishes, so no seat outlives the cast |
| `801d0748` `timed_fight_turns_left` | held | the gate and the draw are one `FUN_8003541C` registration (key `1`, `288 x 12` at `(16, 14)`) plus two digit records; the actor's teardown and its precedence over the plaque on the same seat are not pinned, and no capture holds the Koru fight |
| `8003bc08` `rotate_toward_clamped` | wired | every placement carries `0x20000`, so `FUN_8003BC08`'s height arm rewrites each visible placement's Y every tick; `World::tick_field_npc_heights` runs the glide arm through it, behind the visibility cull `world::field_npc_cull` (`FUN_801D79E8`) |
| `8001cf50` / `800461a4` / `8004638c` | `REPLACE` | the hosts compose the same `Rx·Ry·Rz` in `glam` f32 (`camera_frame::frame_vp`, the native `psx_camera_mvp`); the q3.12 product differs only by retail's `1/4096` quantisation and no parity oracle shows it on a frame, so the finer product stays the default and these owe no host |

## The minigame and field-actor remainder, re-read

The rows the previous pass left unaudited, each read to the end of its tag and
against the retail site that reaches it. Three tags were wrong about the
structure they blamed and are rewritten; every row stays held.

| anchor | verdict | the call site, and the structure |
|---|---|---|
| `801cf00c` `duel_overlay_init` | held | the mode-24 door warp's `enter_baka_from_overlay` is the overlay-entry host the tag said did not exist; of the seeds only the win target and fighter slots have a consumer (both already the rules engine's constants), and the stage seed, arena camera, `6 x 6` window and the two stream ids have no duel-side counterpart |
| `801d6704` `field_bgm_plan` | live | the two-part arm is the credits theme, staged at scene entry through `mode_entry_init::two_part_bgm_stream`; the one-shot latch's stand-in is the directors' same-track suppression |
| `801d4a60` `step_scene_program` / `lift_step` / `entry_successor` | wired | the pair it parks on is the side-band **bank** request / acknowledge, live as `World::audio.sound_stream`, not a BGM latch; `World::tick_scene_programs` steps each resumed program from the handler pass |
| `801d72a0` `help_panel_layout` | wired | its callers are states `0x65` / `0x66`, reached from the venue menu's row 1; the menu opens from the idle shore on Triangle / Select (state `0x0C`, `& 0x110` at `0x801CF9EC`), which no host had bound. `engine-core::world::fishing_hub_exits` runs the menu, help pages and tackle list on the shared `PondSession`, with the text read off the disc, on all three hosts |
| `801d26cc` `bite_pad_nudge` | wired | the play hosts' `PondSession::tick` did run the band; what was off was the count - retail adds one per mask hit on `_DAT_8007B874` (`0x8000`, `0x2000`, and `0xC0` as one mask; the cast press none, `0x801D343C..0x801D3468`), and all three hosts now count through `PondInput::from_engine_pad` |
| `801d56e4` `clip_segment_2d` | wired | its one caller clips the fishing line's packet (`0x801D3D00`). The blamed endpoint was never the angler: `*s4 + 0x128` is vertex 37 of the **rod actor's** own model (scene models `0x19..0x1B`, spawned by the cast lock), posed in view space and bent by VDF sub-entry 0. `RodActor` ports `FUN_801D1C5C`, and `PondSession::line_frame` builds and clips the line on all three hosts - see [minigame-fishing.md](../../subsystems/minigame-fishing.md#the-fishing-line) |
| `801dc6b4` `CONTEXT_LOCKED_ENTRY_SUBSCREEN` / `801dcd58` `notify_window_operands` | wired | the entry decode (`0x801DC85C..0x801DC8E4`) is ported as `pause_screens::menu_entry_subscreen`, and window 8 is the art-learned notice: its template `0x801E4700` is resident menu data and a Hyper-Art book stages its operands through `FUN_80035C00`, painted on both hosts |
| `801dd330` `OPTIONS_SUBSCREEN_ROW_SPAN` | wired | its `0x30` is the settings window's id and its `1` the exit sub-screen; the retail display set is sliced from the sub-screen `0x17` row span |
| `8003053c` `spell_party_broadcast::broadcast` | wired | its three `jal` sites are menu code; the out-of-battle validator host `menu_validator` greys and refuses a Magic row that would affect nobody, on both hosts |
| `80046870` `top_up_cooldown` | wired | the Incense window: an Incense confirm tops it up, the field region roll skips while it is open, and the Use list greys the row from `0xE0`. The world map runs no walk-regen tick, so its encounters are not gated |
| `80030628` `build_shop_buy_rows` | wired | `ShopInventory::from_stock_record` keeps the record's order, and `World::try_arm_field_shop` - the merchant path both play hosts open through - runs the builder with the live Platinum Card probe (`shop_tail_rows_allowed`); a retail capture pins both row lists |
| `80017bec` `refresh_object_grid_marks` | wired | retail runs it once at field init (`0x801D6BF8`) over the fresh `.MAP`, which is where the engine's field entry runs it; the `retona` capture holds a refreshed cell the disc lacks |
| `801d7b50` `window_rebuild_spawns_resident` | wired | retail's callers are the camera re-centre pair `FUN_80017DD4` / `FUN_80017EC8` (`0x80017E14` / `0x80017F08`), each after `FUN_800180EC` latches the box at the re-centre tile. `World::recentre_field_window` is that pair, called from the field entry's window install and the warp landing, `0x23` / `4C 51` player and leader-swap re-centres; the descriptor region stays resident on `FieldTerrain::static_window`, and both play hosts gate the sweep's placements on the list through `field_env::placed_draw_live`. The descriptor bits were checked in `FUN_8001ADA4` / `FUN_80043390`: draw kind `0` never draws, the `+0x74` bits stage an `IR0 = 0` depth cue (the identity) and `+0x10 \| 4` only culls off-screen |
| `801d0748` `battle_magic_chip_mark` | live | the ring greys the Ra-Seru chip and refuses its arm on both hosts, and both draw the red cross-out `FUN_801DBC30(0xF8, 0x42)` (`0x801D12DC..0x801D12F4`) over it from the chrome atlas, alongside the Rot / Curse marks (`battle_hud::battle_ring_marks`) |
| `801cef54` `dance_scene_entry` | wired | the mode half is `World::enter_dance` (the spawned actor is the beat clock); the venue half is `dance_venue`: `sync_dance_venue` stages the block base, view window and venue camera over the walked-in scene and restores them after, on the native window and the browser play page, and `DanceVenue::build` loads the `other7` block the stream id names with the five face stamps applied - drawn by the native window in place of the walked-in scene and baked by both browser pages, which frame it through the same camera |
| `801d6e5c` `keyframe_in_range` | wired | the `+0x26` column is parsed, and the combat tick's call at `0x801D4334` is ported as `baka_fighter::StrikeClock`, which books each exchange on the winner's strike keyframe on all three hosts |
| `8003c9ac` `motion_pause_kick` | wired | the requested-move target is the ambient channel's clip request, which the ambient tick now consumes per tick with a `+0x5E` latch; the kick copies the standing move, so it holds nothing |
| `801d25ec` `spawn_arc_with_emitter` | held | op `0x43` sub-`0`/`1`/`0xA`/`0xB` reaches it at `0x801DF5AC`; the engine's arc channel is the player's alone |
| `801e4470` `sprite_rect` / `attached_sprite_tick` | held | no engine actor kind carries the `+0x90` back-link its one filler (`FUN_801D25EC`'s emitter) sets |
| `80021248` `normalize_camera_relative_params` | held | the producer is ported; the actor family (`DAT_8007071C`, list `_DAT_8007C34C`) has no engine counterpart |
| `801ead98` `decode_camera_readout` | wired | the "camera word" is the scratchpad region box `0x1F800384..87`, and the world map reads the same box the field publishes - PROT 0901's `0x801F8EE0..0x801F8EF4` is only a save / restore of it and the view-window bytes. Now wired: the dev menu carries the CAMERA row (`DevMenuRow::Camera`, retail row 3), and `DevMenuWorldExt::tick_host` hands it the box word and the follow switch `0x8007B606` each tick on both hosts |

## The permissive-only rows, read against the bytes

The audit's *live only on the permissive graph* rows carry `REPLACED-BY:` or
`NOT WIRED:`, so neither graph disputes the disclosure. What the section does
not ask is whether the tagged item ports the routine at all. Each row was read
beside its routine's disassembly, against the image's own bytes where a dump's
base was in doubt.

| anchor | verdict | evidence |
|---|---|---|
| `800559EC` `read`, `80055AC8` `close` | full | the shared prologue (park `_DAT_8007BD08`, timer `0xB4`); `read`'s `FUN_8003E800(dst, len >> 11, 1)` is the synchronous copy; on retail `close` does nothing else (the dev `FUN_80060910` call is skipped) |
| `8003DDA0` `StreamLoadQueue` | full | every store: `gp+0x90C`, `gp+0x8F0`, `gp+0x91C = 0x78`, the `[idx, cursor]` descriptor, `gp+0x984`, `gp+0x8BC` |
| `80055B4C` `arm` | full | three instructions: `addiu a0,a0,1; sb a0,0x26b(ctx); sb zero,0x26c(ctx)` |
| `801F17F8` `step` | partial | the stage machine matches; the `ctx[+0x276]`-gated call to `0x801F12D0` (`0x801F180C..0x801F181C`) and the `0x314` handle store (`0x801F1908`) are not carried, and the tag says so |
| `801F17F8` `decode_request` | `REF` | a slice (`0x801F18CC..0x801F1914`) of the routine `step` already ports |
| `8001D7F8` scene-name sync | full | the `+0x20` lowercase at `0x8001D82C..0x8001D850`, the 150-record scan with last match winning, the `strcpy` to `0x80084548` |
| `800203EC`, `80020424`, `80020454`, `800204A4` actor node pool | full | the 143-slot top-down fill at stride `0xD8`, the pop / link / push-then-unlink store orders; the empty-stack and overflow guards are disclosed |
| `801E0598` `reset` | partial | the two failure-latch clears (`0x801E05CC` / `0x801E05D4`) and the cold name-cache loop; about twenty further card globals are not modelled, and the phase and handle resets are the port's own |
| `801E380C` `step`, `801E3C90` `read_file`, `801E3D68` `write_file`, `801E435C` `poll_events_a` | full | read from the menu image (PROT 0899, base `0x801CE818`); the phase stores `read_file` / `write_file` fold in are their caller's (`0x801E1618`, `0x801E15B4`) |
| `801E13B8` `CardWriteMachine` | partial | the dispatch, delays and format retry match; the format arm's closing stores `0x801E164C..0x801E1660` are not modelled |
| `80024190` field save actor `tick` | full | the jump table at `0x80010898` matches the state arms |
| `801DBB8C` `LabelState::opened` | partial | read from the battle-action image (the 4-instruction PROT 0897 dump is another overlay's bytes at the same VA): the block stores `+0x00..+0x0A`, the handle at `0x801F4E0C` and the selector at `0x8007BB8C` match (`open_selector`); the clear of `_DAT_8007B458` (`0x801DBBA8`) is held in no port field, and the differential checks it |
| `801F1278` `MaskedBytes` | `REF` | the `+0x8E` / `+0x8F` save-force-restore (`0x801F12D8..0x801F1314`) writes nothing the engine models; the routine stays ported through its other slices |

**Every permissive edge in the set is a name collision, so every tag stands.**
The check is two-sided. Walking the permissive graph's BFS parents back from
each anchor ends, in one hop, on a host function that calls a same-named method
of some other type. And no non-test source outside the anchor's own file names
its type (`SceneNameEntry`, `ActorNodePool`, `FieldSaveScreenActor`,
`StreamLoadQueue`, `StreamFileHost`, `StreamSlotSm`, `CardIoState`,
`CardWriteMachine`, `LabelState`) or its free function (`poll_events_a`,
`sync_scene_name`), so no host could hold a receiver for the call. Which
parent the BFS reports moves as the tree grows (any caller of a same-named
method will do); the collision does not. The colliding edges:

| anchor | permissive parent | the call it actually makes |
|---|---|---|
| scene-name sync module (`SceneNameEntry::new`) | `LegaiaMinigames::baka_duel_vram` | some other type's `new` |
| actor node pool module, `new`, `free` | `asset-viewer` `main` (`default`), `baka_duel_vram` (`new`), the translate space report (`free`) | other types' `default` / `new` / `free` |
| field save actor `tick` | `asset-viewer` `WorldApp::window_event` | the viewer's own `tick` calls |
| `StreamLoadQueue` | `AudioDirector::enqueue_sfx` (`enqueue`), `Library::open_disc` (`entries`) | the SFX queue, the disc library's directory entries |
| `read`, `close` | `font-extract` `main`, `WebAudioOut::drop` | file and audio-context `read` / `close` |
| `arm`, `801F17F8` `step` | the Muscle Dome first-visit rows, the asset browser's `window_event` | other `arm` / `step` methods |
| `reset`, `step`, `read_file`, `write_file`, `poll_events_a` | the play window's `window_event`, `RecordLog::flush`, `asset` `disc_map_cmd`, the asset browser | other types' methods of those names; `poll_events_a` hangs off `CardIoState::step` |
| `CardWriteMachine` `tick` | `asset-viewer` `WorldApp::window_event` | the viewer's own `tick` calls |
| `801DBB8C` `opened` | `CastPace::ticked` | `Picture::opened`, the cast pacer's own picture latch |
