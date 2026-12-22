# Host drift: open differences

Part of [host drift](../host-drift.md): the differences between the hosts still open.

These are engineering work and not open questions about the retail game, which are on
[`open-rev-eng-threads.md`](../../reference/open-rev-eng-threads.md).

## Open

| Difference | State |
|---|---|
| battle body blend | Both hosts key a body's posed mesh by actor slot and apply one `apply_body_blend`. The page orders every pair of overlapping prims whose blends do not commute as the window's one list does, two average prims included. The one pair it leaves in placement order is two placements of one mesh, average against average ([the merge](host-pair-findings.md#the-cross-mesh-blend-merge)). |
| the clean frame's near plane | The two hosts test a vertex within ten buckets of the eye at the near plane ([renderer-port](../../subsystems/renderer-port/link-order.md#the-field-sorts-by-each-primitives-link)), but the planes still differ (view depth `PSX_NEAR` against about half of it), a band no measured frame reaches. |
| a light sheet under its lamp | `koin6`'s sunbeam mesh (pack `25`) draws under a coplanar lift. The window casts it into the lamp shadow maps from its lifted place, so the floor tile under it falls in shade on some frames; the page casts from the unlifted place and the tile stays lit (`koin6_walk`, 16:9: `0.2%` mean, `1.7%` at worst; nothing with lamp shadows off). |
| a minigame's one-colour Gouraud fill | The window reduces a venue's fills to their blend mode (`psx_blend::blend_words_of_tsb`), which drops the packet tag the mesh carries, so PSX mode leaves them undithered. The page reads the tag and dithers them, as the GPU does: one 5-bit step on parts of the pond's party and the dancers. |
| a scaled panel's texels | *Wide Large* scales the HUD by a fraction, and some texel boundaries then fall on pixel centres. There the window reads a column (or, while a panel slides, a row) from either side across a quad's two triangles; the page reads one side. |
| the slot machine's marquee blink | The dots alternate between two palettes one step apart each frame, and the window's clock starts a frame after the page's, when its cabinet art is up. |
| op `0x35` sub-op `8` | Open on purpose: `FUN_80019898` replays the record at `0x8007057C` through `FUN_80026478`, which in every captured state is silent, so the default no-op is faithful ([`audio/bgm-control.md`](../../subsystems/audio/bgm-control.md#sub-op-8-replays-an-empty-record)). |

## By choice or by platform

| Difference | State |
|---|---|
| default key layout | Two named layouts in the engine: `Mapping::default` natively (`X` Square, `A` Triangle, `S` Circle, `W` R1) and `Mapping::web_default` on the page (`WASD` walks, `X` Circle, `C` Triangle, `V` Square, `E` R1). A map holds one button per key, so the desktop layout and `WASD` walking cannot share a table; Key Config edits either. |
| settings panel | Native only: `F12` or `Select` + `Start` is a settings page inside the frame because a window has nowhere else; the page's panel sits beside the canvas. |
| debug spawn and entry keys | Native only: `F5`, `Ctrl+F`, `Ctrl+G`, `Ctrl+H`, `Ctrl+J` hand-spawn effects, `Ctrl+N` opens the naming prompt, and `Ctrl+K`, `Ctrl+U`, `Ctrl+L`, `Ctrl+O`, `Ctrl+M`, `Ctrl+B` enter a minigame. The page's minigame picker (`play_mg_debug_warp`, and `play_mg_dance_how_to` for `Ctrl+U`'s tutorial floor) and its debug exports are its entries; no retail flow needs a key. |
| fishing wander readout | Native dev-menu aid for `FUN_801d2050`'s tracked points; no page twin. |
| offline Multiplayer screen | Native only: `Tab` out of a room opens a host-or-join screen in the frame. The page's Online panel is the same step, and out of a room `Tab` stays the browser's focus key. |
| automatic quality step-down | Page only: on a machine that cannot hold the frame rate, `play-quality-ladder.js` turns ambient occlusion and lamp shadows off and lowers the 3D scale for the session, and says so; the saved options keep their values. Neither retail nor PSX rasterisation steps down. |
| menu screens on a light chrome | Native only: the window's chrome follows the desktop's theme, and on a light one its Multiplayer screen and game-mode picker draw in the light palette (`expansion_modes::light`). The page keeps the dark palette; a mode in play is dark on both. |
| touch controls | Both draw an on-screen pad on a touch screen: the page's [`touch-pad.js`](../../subsystems/browser-host.md#the-touch-pad-touch-padjs), the Android build's `legaia-engine-touch`, with opacity, size and press vibration rows on both. When the pad shows is one rule, `legaia_engine_touch::visibility` natively and its twin `LegaiaTouchPad.Visibility` on the page (*Auto*, *Show them on touch*, *Hide them for a controller*). The page adds one input, the pointer kind: a desktop has no touch screen, so *Auto* starts the pad up only where the only pointer is a finger. The *UI layout* row's *Auto* (the original layout while the pad is up) is one rule too, `OptionsState::effective_ui_layout`, offered on a touch build and on a page whose only pointer is a finger. |
| VR | Page only: WebXR `immersive-vr` on the site's 3D pages ([`vr-mode.md`](../../subsystems/vr-mode.md)); the window has no OpenXR path. |
| netplay hosting | Native only: a page cannot listen on a socket, so it joins a room a window (`--host`) or `legaia-relay` hosts ([`netplay.md`](../../subsystems/netplay.md)). |
| pack folder watch | Native only (`--expansion-watch`); the page reloads from its pack library on `End`, as the window does by hand. |
| `Alt+Enter` | Native only: `Enter` is a bindable pad key on the page, so its fullscreen key is `F11` alone. |
| card port 1 eject | Page only ([`cards`](../../subsystems/browser-host.md#memory-card-rack-cards)): the window's port 1 always holds a card. |
| browser limits | Said to the player in the [guide](../../guides/playing-and-viewing.md#what-a-browser-cannot-do): the disc is a `.bin` held in the tab, XA spans are read on request so a voice's first playing can start a few frames late, sound waits for a gesture, everything runs on the page's one thread. |

## Not drift

| Reading | Why |
|---|---|
| lit rows under the palette collapse | Both hosts run a lit row's shaded colour through the prologue's packet sepia, which the light kernel's output never meets in retail ([light-source rows](decisions-field-render.md#light-source-rows-in-a-graded-scene)). |
| near-black frames on a slow rasteriser | A door's fade is about 80 ticks of dark frames on both hosts; the page drains at most four ticks a display frame and drops the rest, so on SwiftShader the fade lasts seconds of wall time. |
| black frames in a recording | On NVIDIA's GLES driver a multisampled canvas is shown and copied black on a few frames in a hundred, so the page asks for no multisampling there ([black copies](host-pair.md#black-copies-of-a-multisampled-canvas)). |
| a dialogue blip, a door cue, a footstep | Not retail: the pager cues only its picker, a scene change cues nothing, and walking is silent ([`sfx-table.md`](../../formats/sfx-table.md#the-dialog-box-cues-its-picker-not-its-text)). |

## Differences that have been resolved

In each row, both hosts now call the same function, and the host pair run reads near `0%` there.

| Behaviour | The shared rule |
|---|---|
| shading law | One law in WGSL and GLSL, paired by evaluation ([shading](decisions-field-render.md#the-two-hosts-do-not-share-a-shading-law)) |
| cheats | `WorldCheats::apply_cheat` from `PlayerCheat::from_key`; GameShark text through `apply_text` (`cheat_apply_codes` on the page, a file or the `F12` Tools row natively) |
| launch switches and presets | [launch switches](frame-body-trace.md#launch-switches-against-page-settings), [Look and feel](frame-body-trace.md#the-look-and-feel-preset), [Picture](frame-body-trace.md#the-picture-preset) |
| output level | `OptionsState::master_volume` (`0..=100`, default `25`), the mix at `pct / 100`; the page folds its site trim into `play_page_gain` |
| pack load mid-session | `switch_expansion_pack` then `activate_expansion_pack`, under the dropped-save rule |
| pixel-exact presentation | the picture fits the window; `OptionsState::integer_scale` holds it to the largest whole multiple of `320 x 240` ([renderer-port](../../subsystems/renderer-port/native-target.md#fitting-the-window)) |
| card ports mid-session | `insert_dropped_card`, `mount_port_two`, `mount_port_one_card` on the window, the page's inserts |
| dome hub shade and canvas | `F >> 3` subtractive steps ([ringside-still](../../formats/ringside-still.md#in-the-port)); one decomposition, `minigame_hud::muscle_hub_sprites`, over `ringside_backdrop::hub_vram`; a wall tile is `128` pixels over texels `0..=127` (the GPU fills `[x0, x1)`) |
| pause wipe and press frame | the menu state raised at the end of the spawning frame (`pause_menu_handover`); the field's layers painted until the wipe spawns the menu, the party readout built on the accept tick only ([field-menu.md](../../subsystems/field-menu/pause-and-status.md#the-party-readout-under-the-pause-wipe)) |
| a reopened pause menu | the carries emptied as the wipe spawns the menu (`enter_spawned_pause_menu`); the Save arm composes an empty list through the carry |
| save grid after a write | `SaveScreenFlow::save_written_pending_store` re-reads the written card at once; the page's store answer follows (`card_store_handshake`) |
| lit summon parts | the baked FX stream carries the normal the window lights each vertex with (`play_battle_fx_normals`) |
| Baka floor glow colour | one semi-prim order inside a mesh (`orderSemiPrims`) ([retail's side](#the-baka-floor-fan-against-retail)) |
| session export | `write_with_resume` over `current_resume`, refused by `host_save_allowed`; pinned by `native_tools_page_parity` |
| build name, room address, player name | `room::build_label` (`ConnectMenu::release`, `play_net_build_label`); `NetRemembered` in `legaia-netplay.toml` |
| bug report | `game_exit::report_text`; `legaia-report.txt` when there is no clipboard |
| save import while playing | `quick_save::dropped_save_refusal` |
| back to title | `reopen_title`, under the dropped-save rule |
| how-to dance | `SceneHost::start_dance_mode` |
| diagnostic rows | `diag_rows::diag_rows` |
| focus pause and music | `AudioSink::set_held` stops the sequencer, the SPU voices, an XA cursor and the fades |
| leaving mid-game | `close_needs_confirm`, `close_press` on the window; `beforeunload` on the page |
| key reset | `Mapping::default` over the live table and into `legaia-input.toml` |
| pack-map ground | 64-bit words for a layout pick (`terrain::pick_index`, `TileRng::new_keyed`), so `wasm32` paints as the window does |
| field draw link words | the page stages each draw's link word after the frame's last draw (`meanDepth`, `_stageFieldPrimOrder`), pinned by a `PAGE_STATE_RULES` row |
| actor bindings over a scene | `init_scene_animations` clears the slots past the scene's own pack |
| a resumed save's NPC clips | `land_save` re-enters the running scene, as retail's card load runs the landing scene's loader (`FUN_8003AEB0`) |
| clean-frame texel tie | `PSX_TEXEL_TIE_BIAS` ([below](#a-texel-tie-in-the-clean-frame)) |
| PSX snap tie | `PSX_SNAP_TIE_BIAS` (a 1024th of a pixel) in `psx_snap_clip` / `psxSnapClip`, for corners the engine places on whole stage pixels |
| a sweep's persist question | `arm_frame_persist` asks `Renderer::set_frame_persist` ahead of every draw (harness only) |
| a sweep's capture-band seat | a sweep seats nothing; films and single shots keep `CastFxState::capture_seek_recorded` (harness only) |
| a table-rendered body under PSX placement | the fan companion draws under the identity model whenever its body's corners are placed (Gimard after Burning Attack; `cast_gimard` in the host pair) |
| world-map coplanar lifts | out of the model on both hosts (`FieldDrawLifts::depth_draw` over `world_map_terrain_lifts`, the page's `_liftedModel`), so a lifted decoration takes whole registers in PSX mode ([the crowns](#the-map01-tree-crowns)) |
| fishing pond rings over the water | in PSX mode both hosts upload the pond with its ground cells' refs (`FishingSurface::ground_refs`; the page's `play_mg_fishing_scene_ground_refs` into `uploadMesh`), so a cell stands at its bucket and a ring on the water draws over it, as a retail film of a lure landing shows ([below](#the-fishing-pond-rings)) |
| a battle under a field cutscene | `resolve_cutscene_camera` answers `None` and `camera_view::cutscene_owns_camera` answers no in battle mode, so no field cull reaches the fight |

## Case notes

### The map01 tree crowns

A world-map draw on the window carried its coplanar lift (`legaia_engine_scene::coplanar_draws`)
in its translation, a fraction of a unit (`-0.75` in `y` on the crowns of `map01`'s walk). No
whole register holds that, so PSX mode's whole-register path refused the draw and placed it from
the `f32` matrix. The page takes each placement's lift out of its model (`_liftedModel`) and drew
from the registers. A per-draw dump of both hosts' clip matrices (`LEGAIA_DIAG_GTE_DRAWS` on the
window, the page's `play_gte_draw_matrix` answers) identified the draws.

The window now takes the lift out as the field's draws do (`FieldDrawLifts::depth_draw`): none on
a frame drawn by entry, a depth pull on a clean frame. The walk's tick `31` reads `1` pixel past a
threshold of `32`, from `78`.

### The fishing pond rings

The pond's rings are default-arm parts on the water plane (`y = 0`), coplanar with the ground cell
under them. Retail links a ground cell at `(max SZ >> 5) + 2` and the lure's ring ten buckets nearer
than its own depth (the seat's `+0x10 | 0x800000`), so the ring paints over the water. The page
takes each ring's link from `play_mg_fishing_ripple_link_runs`. A clean frame tests depth per pixel,
where the heaving water would cover a ring lying on its plane, so both hosts draw every ring under
the clean near shift (`DRAW_ORDER_NEAR_CLEAN`, the page's `cleanWord`). A PCSX-Redux film of `minigame_fishing_retail_lure_cast` shows the lure's
rings bright (TSB `0xC83F`, ABR `1`, packet colour `103`). The page's single-mesh pond had no
ground refs, so each cell was depth-tested per pixel and the ring failed the test; on the
`fishing` pair's tick `211` the ring was missing on the page only.

The lead's ambient ring (TSB `0xC85F`, ABR `2`, colour `31`) subtracts. A film of
`minigame_fishing_retail_ready` holds seven ambient re-rolls of the dwell timer `0x801D9060` in
`1500` vsyncs and no bright ring after any.

### The Baka floor fan against retail

On the intro sweep, retail's glow fan never passes through the eye. RAM dumps of a PCSX-Redux film
played on from `minigame_baka_fighter_retail_attract` (`START`, then `Cross` every 20 vsyncs) at
vsyncs `198`, `204`, `210` and `216` hold the glow as its `24` `POLY_GT4`s (CLUT `0x7F84`, page
`0x3F`), with the centre near `(170, 220)`, the near rim below the screen at `y` up to `442`, and
no saturated coordinate. The camera globals are the spin's: yaw `2808`, `3192`, `3576` (`64` a
vsync) and the eye trio `(200, 1928, 9184)` climbing `4` and `32` a vsync, so the rim's nearest
corner stays hundreds of units in front of the eye. Retail draws the unclipped quad with
screen-linear Gouraud, which both hosts' formulas give while every corner is in front.

The frame that retail shows is `320 x 224` inside a `228`-line display whose last four lines are
black, so a shot must not be scaled to the port's `240` rows; scaled that way, its floor reads
brighter than it is. At the same camera globals the window's glow disc matches retail's packets to
the pixel: centre `(170, 220)`, the near rim at `(605, 286)`, `(592, 327)` and `(575, 253)`,
centre colour red `191`, green `159`, blue `127` and rim `6` on both sides. Rows `224..239` are
never shown by the hardware
([renderer](../../subsystems/renderer/frame-setup.md#the-screen-the-gte-projects-onto-is-320x224-not-320x240)).

The round HUD appears after the spin on both. The spin is cabinet state `0x35`'s body, which holds
until the yaw passes a full turn, and the HUD is drawn from `0x36` on ([Baka
Fighter](../../subsystems/minigame-baka-fighter.md#duel-hud-fun_801d2afc)). Retail's bars are
absent at vsync `231` and up at `234` of the same film.

### A texel tie in the clean frame

Beams that sample a two-texel strip of their page (Big Wave's fan, Genocidal Cannon's beam:
corners `UV (0..1, 241)`, every corner on one `V`) put `V` exactly on a texel boundary at every
fragment. The window's `@interpolate(linear)` varying keeps a value that all corners share. The
page carries `uv * w` and `w` and divides, which gives slightly less than `241` on part of the
primitive and reads texel row `240` there. Both PSX mode and the clean frame therefore add a small
bias past the half texel (`psx_sample_uv`, `psxSampleUv`), checked by
`the_clean_texel_is_past_the_tie_bias_on_both_hosts`. A 256th of a texel does not move any texel
that a real UV is not already on.

<a id="the-minigames-page-has-no-world"></a>

## Minigames page without a `World`

The minigames page runs the `World`-free rules engines against JavaScript state, so a function
that needs a `World` reaches two hosts and not three. A `host_only` row for that page means this.
Moving the standalone games into the play page would remove the difference.

| Lacks | Because |
|---|---|
| a frame path (tier 11) | It exports one tick per game (`dance_tick_pressing`, `baka_tick`, `slot_step`, `fishing_pond_tick`, `muscle_tick_arts_list`). It does share the clock: `LegaiaMinigames::drain_sim_steps`. The dance tick takes the frame's press and judges it through the play hosts' `DanceGame::advance_vsync`, on the next game frame; `dance_press` judges at the call and is kept for the API tests. |
| the Muscle Dome ringside still | Armed by `World::exit_muscle_dome` writing `MinigameState::muscle_ringside_still` ([`ringside-still.md`](../../formats/ringside-still.md#in-the-port)). |
| fishing venue actors and exchange session | No venue scene; it lays the exchange out from `fishing_exchange_json` and treats every tackle item as held. |
| the residency-driven slot-2 bank | `stage_sfx_slot` holds PROT 0869 in slot 2 for every game; no cue it plays differs. |
| runtime-bank cues (`>= 0x200`) | It stages no `bse.dat`; the export reports the miss instead of truncating to static row 0. |
| a `World`-side SFX path | It owns its own `Spu`: `LegaiaMinigames::minigame_audio_open_on` builds a `WebAudioOut` on the page's one context once it has had a gesture (`MgSpu` in `site/js/minigame-bgm.js`), reached by `minigame_sfx_cue` and `muscle_tally_voice`. |
| mixer-side BGM | Its music is a rendered track on an `AudioBufferSourceNode`, by design. |

Each game can already run in the play page's engine. The Muscle Dome's contest runs in an embedded
`play.html` by default (`?minigame=5&embed=1`), and the page's *Run this game in* picker
(`#mg-host`) opens the slot machine, Baka Fighter, the dance and fishing the same way
(`ENGINE_SUB`: sub-ids `3`, `4`, `6`, `0`, the field VM's op `0x3E` arm through
`play_mg_debug_warp`), with this page's own session as the default. What remains to move differs
per game:

| Game | The page's own controls the play page's launch has no parameter for |
|---|---|
| slot machine | none: its panel adds the paytable and the net-take readout beside the machine |
| Baka Fighter | none: `baka-char` mirrors the cabinet's own fighter select, which the engine's cabinet shows too |
| dance | the track (`dance-track`); the floor (`dance-mode`) goes with the launch as `floor=N` (`play_mg_dance_floor`) |
| fishing | the venue (`fishing-venue`: Buma, Vidna), the lure and the rod, every tackle item held |
| Muscle Dome | the one-foe free-play panel (`muscle-foe`) |

Each row is a launch parameter that the play page's query would need (as `course`, `level` and
`lead` already are for the dome). The embedded frame would also need the page's save state, since
it runs a new session apart from the page's save bar (`minigame-saves.js`). After that, the
standalone sessions and their `host_only` rows can be removed.

Only this page draws the dome's command ring as chips (the cross-out X is `FUN_801DBC30`, placed
as `battle_party_panel::cross_out_mark`); the play hosts show the dome's selection as text rows.
