# Host drift: shapes no tier fails on

Part of [host drift](../host-drift.md): kinds of difference that every tier passes, with a worked
case and the fix for each.

Reading the hosts side by side finds the differences below even when every tier passes. Each kind
has caused a defect that was shipped. Four of them became tiers (8, 9, 10 and the fifth render
rule). The rest can only be judged case by case, so use this page as a list of things to look for
in a review.

<a id="different-inputs-to-one-kernel"></a>

## Different inputs to a shared function

| Kind of difference | Example | Fix |
|---|---|---|
| <a id="one-decision-two-inputs"></a>The two hosts pass different state to one predicate. | The occlusion-fade arming gate: native excluded boot UI, world map, cutscene camera and debug orbit; the page only battle and minigames. | Split into the half the world can answer (`field_occlusion::fade_armed`, with `player_body_centre` as both ray target and shader focus) and the half only the host can (master toggle, a UI owning the screen, debug vantage, VR eye). |
| A host calls the shared predicate and adds a condition of its own. | Native asked `field_menu_open_allowed` *and* `!menu_runtime.is_open()` *and* its narration local; the page asked only the predicate, so Start opened the pause menu over a shop. | Move the condition into the shared function. |
| A caller passes a shared builder too small a slice, and the output is incomplete without an error. | Battle HUD status badges: `Stone` / `Rage` / `Faint` decode with the CLUT-only TIM one file *before* the system-UI sheet (`save_menu_atlas::SYSTEM_UI_CLUT_EXT_TIM_OFFSET`). Rooted at the sheet, 6 of 9 resolve; rooted at the extension, 9 of 9. | Run the builder both ways and assert they differ (`crates/web-play/tests/battle_hud_badges.rs`). |
| The session runs a step itself unless the host takes it over, and one host does not. | `BootSession::tick` opens the pause menu off the world's pad edge unless `set_host_owns_pause_menu` is raised. The page raised it; the window did not, so the menu had two openers natively, and the session's one read an edge the menu's ticks never advance: a Start held across the tick that closed the menu reopened it on the next field tick. | Both hosts raise the flag; `pause_menu_start_close_frames_match_across_hosts` holds the press across the close. |
| A pad step runs only on a field tick, on both hosts alike. | The cursor auto-repeat is raised by retail's pad pump, which the port ran inside `World::set_pad`, and a host calls that on a field tick alone. Under the naming prompt, a shop and the pause menu neither host pumped, so a held direction stepped once on both while every headless driver (`set_pad` each tick) saw it repeat; the window's shop tick also pumped a neutral word and published it, where the page left the pad alone. | `TickClaims::held`: `claim_tick` pumps every tick the field does not run (`InputState::pump_held`), and both hosts' pause menus take their edge through `BootSession::pause_menu_edge`. The trace's `pad` channel holds the published words and the pump's. |
| One host passes a function the wrong kind of input. | `MenuRuntime::tick` filters no repeats; the native window handed it the *held* word, so one press stepped several rows. | `menu_runtime::menu_input_from_pad_edges` on both. |
| A raw pad word is tested against packed masks. | `World::input` holds the raw PSX word (Cross `0x4000`); the op-`0x49` submode family tests the packed masks `FUN_8001822C` builds (Cross `0x0040`). Cross did nothing on a coin cabinet on both hosts, and the tests fed the packed constant so they asserted the defect. | `World::submode_pad_words` through `dev_menu::retail_packed`. |
| One host carries a value in a narrower type. | The web strike-SFX scheduler was `u8` end to end and dropped every cue above `0xFF` through a `try_from`. | Widen to the event's `u16`. |
| One setting has a different default on each host. | Three-probe wall footprint, solid NPC bodies and live NPC motion: on in the browser, opt-in natively. | Native defaults on with `--no-*`. |
| The hosts move one camera at different rates. | Drag yaw ran `0.006` rad/px on the page, `0.008` natively, both writing `Camera::manual_orbit`, which the movement compass reads. | The gestures are engine setters (`Camera::orbit_by`, `tilt_by`, `zoom_by`, `reset_follow_knobs`) that carry the cutscene lock and the clamps. |
| One mask is applied to two kinds of index. | The page tagged placed draws with a terrain index, so the visible-tile crop hid placements by a terrain tile's mask entry (`town01` lost 30 of 35). | Tag by the property the mask is indexed by. |
| A filter runs once at load, on state that changes later. | The page skipped *uploading* a header-parked placement; a cutscene seats exactly those (`CC <ch> 37`, `bylon`'s `A3 3F 53 32`). | Upload every placement; test the hide box per frame. |

## Different clocks and cadences

| Kind of difference | Example | Fix |
|---|---|---|
| An animation runs on the simulation tick on one host and on the display frame on the other. They agree only at 60 fps. | Name-entry caret, shop open fade, pause menu, game-over panel and boot chain ran at the monitor's rate on the page. | Drain `frame_step::SimStepper` once per display frame above the overlay arms and spend the count on the frozen clock. |
| A function that advances on each call is called once per draw. | Muscle Dome surface stepped its camera per draw; the battle-intro emitter stepped per redraw natively. | `MuscleDomeSurface::frame_at` gated on the sim tick; `BattleIntro::advance_to(elapsed)`. |
| State is read before the tick that changes it. | The page read `play_cutscene_state_json` before its ticks and staged the grade from it, one frame late. | Re-read after each tick. |
| A sound plays on a press that is then filtered out. | The page blipped off the raw press before `play_menu_input` ran the save screen's refusal filters. | Fire on the filtered edge. |
| The next entry overrides a choice made for the session. | Native `F7` cleared the encounter toggle; the live-loop arming raised it again. | Write the session flag every entry reads. |
| A simulation step runs per redraw on one host and per tick on the other. | The fog pool's render step ages the pool the next tick's spawner reads, and a spawn draws the world `rand()` stream. The window ran it per redraw, the page per tick, so at 30 Hz or 120 Hz the window's stream parted. | `BootSession::step_field_fog`, per tick on both; the draw only wraps the quads. |
| A captured value is installed between a step and the draw that uses it, and the step then moves. | Moving the fog step into the tick left the capture harness's `LEGAIA_SEAT_FOG` install in the draw prep, after the frame's step: the frame drew the engine's sheets, and the field image states fell (`field_walled_collision_pin` to 0.578). | `BootSession::seat_field_fog` installs and re-runs the frame's step over the seat. |
| A screen is stepped per display frame on one host and per tick on the other. | The page opened the pause menu, routed the naming prompt's edge and stepped a shop at display-frame level. At 120 Hz a press landed on a frame with no tick; on the closing frame the menu stepped `n` times and the field ticked `n` more. | One tick order both hosts hand each tick through: `BootSession::claim_tick`. |
| Host state is rebuilt after the steps that read it. | The page rebuilt its scene render state at the end of an entry tick; the tail between stepped the old scene's CLUT-walk animator against the new scene's image. | Rebuild where the window does, right after the session tick ([the field image pair](host-pair.md#output-level-the-field-image)). |
| A hold stops the ticks that the play clock counts. | The window runs no tick under a movie, so the play clock the tick claim advances stood still for the length of every movie. | Count the held ticks (`BootSession::count_play_tick`). |
| One branch does not step a scheduler. | The page's party-wipe hold and Boss Rush screens skipped the frame tail and stepped nothing in its place; a cue queued when the party fell waited out the hold. | Step `step_overlay_sfx` under every host-held screen, as the window's `tick_menu_sfx` does. |
| The tick loop ends early when another screen takes over. | After the prologue skip and on the tick a merchant opened a shop, the page broke out of its tick loop and dropped the frame's remaining ticks. The native arms return from one tick, not from the frame. | Continue the loop; the next tick goes to whoever owns it now. |

<a id="a-draw-queue-or-resource-one-side-lacks"></a>

## Missing draws, queues and resources

| Kind of difference | Example | Fix |
|---|---|---|
| A layer is simulated and never drawn. | The page ticked field move-VM effects and drew none; its only FX draw sat in the battle branch. | - |
| Neither host reads a value that the engine produces, so the gates report no difference. | The op-`0x34` sub-0 colour tween (`FUN_80024EE4`), the scene-entry fade. | The reach export's producer / consumer join ([`reach-triage.md`](../reach-triage.md)), not a parity gate. |
| A queue is emptied only by its consumer. | `World::pending_field_events` grew on the page: only the BGM router drained it and handed the rest back. | Drain every frame. |
| A retained pass is not in any draw list. | The WebGL ground pass (`uploadGround`) drew the field heightfield through the battle camera. | Tier-7 rule `setGroundEnable(false)`. |
| One host does not upload a texture, so the quads are drawn without texels. | Native field VRAM lacked the PROT 0874 section-2 effect pool, so fog quads (page `0x0027` = `(448, 0)`, CLUT `(0, 473)`) sampled zero. | Layer the pool under the scene build. |
| One host writes a layer over the scene's texels and the other under them. | The window wrote the field-character atlas over its scene build; `bubu2`'s own row-478 party palettes and `other4`'s texels on the atlas pages were replaced. | One step for every host, `scene::underlay_field_texture_pool`. |
| One host receives a draw through a separate payload. | Fishing gauge fills came from a page-only `bars` payload. | The shared sprite pass emits the fill (`BarFrame::fill_rect`); `bars` is the no-table fallback. |
| <a id="a-gl-state-word-the-engine-does-not-own"></a>The page decides a GL state that the engine should set. | NCLIP cull, clear colour and the palette-collapse half of the prologue grade were JS decisions or had no uniform to land on. | `camera_frame::nclip_cull_mode`, `battle_stage_clear::scene_clear`, `World::frame_grade`; the GL call only applies the answer. |
| A host keeps a handle that the world does not know of. | The browser's summon actor seat survived `World::finish_battle` and was handed out twice. | - |
| A write is stored permanently on one host only. | A native Save persists in the commit (`card.persist()`); the page stored the card only on Export. | The runtime raises `card_take_written` and the page stores on it. |
| A refused action shows the player nothing. | A save commit a host could not honour only logged. | `SaveScreenFlow::refuse` raises a shared notice. |
| A wasm export is outside the `#[wasm_bindgen]` block. | See [methods exported to JavaScript](gates.md#a-wasm-export-is-a-property-of-its-impl-block-and-no-compiler-reads-that). | A headless run of the built bundle. |

<a id="shared-on-paper-only"></a>

## Shared functions that one host does not call

| Kind of difference | Example | Fix |
|---|---|---|
| The layout is shared but the glyphs come from different fonts. | Battle numerals: VRAM cells natively, dialog font on the page. | `engine-ui::battle_numerals` + the fifth tier-7 rule. |
| Both hosts override the same hooks with different code. | Two `BgmDirector`s disagreed on the duplicate-start guard, master volume and the pause gate. | One body: `engine-session`'s `AudioDirector`. |
| A shading rule is written twice, in WGSL and GLSL. | See [shading](decisions-field-render.md#the-two-hosts-do-not-share-a-shading-law). | The field mesh, its vertex stage, the enhancement layer and the fog sheets are evaluated on both texts by `engine-render`'s parity tests; the shadow maps only by a rendered frame from each host. |
| A draw list holds only part of a mesh. | A surface running `tmd_to_vram_mesh` alone drops every untextured prim. | Assert the untextured corner count, never the total. |
| A stream has the right length and the wrong content. | A white `a_flat_rgba` stream has the right length. | Assert content. |
| Both hosts follow the same wrong rule. | Both laid the crawl out in surface pixels with 1x glyphs. | Only a retail frame flags it. |
| A key hint is written separately on each host. | Slot and Baka prompts named retired buttons on both hosts. | One engine text taking each host's key names (`minigame_status::caption` over a `StatusHost`). |
| One host replays a stateful screen from its tick count. | The minigames page replayed `FirstVisitHub` by tick: no press, no XA line. | Step a live hub (`muscle_first_visit_reset` / `_step`). |
| The hosts model one feature separately. | Fishing was modelled twice; `catch_hud_draws` got a literal `0` depth because one model had no `DAT_801d9298`. | Delete the second model. |

<a id="what-a-one-host-feature-can-also-mean"></a>

<a id="a-the-page-is-missing-it-reading-can-be-backwards"></a>

## Misreading which host is missing a feature

| Reading | What it was |
|---|---|
| "native has the `apply == 0` Camera Configure arm, the page has none" | Dead on both: `Camera::route_camera_events` consumes the event before the window's later drain. Follow an event to the drain that consumes it. |
| "only the page hands the camera something on leaving `F3`" | The page's hand-off was the defect: it wrote the *negation* of a private yaw into `manual_orbit`. `Camera::debug_orbit_by` is the shared setter. |
| "native projects the move-FX streak through the orbit camera" | Native was wrong: its FX passes ignored the dome / orbit choice its scene pass made. `battle_scene_mvp` is the one selector. |
| "the dance HUD quads are native-only" | The native materialiser returned an empty list; no host staged the 4bpp page. |
| "`HUB_TITLE_ART` is minigames-page-only" | A one-host *export* is not a one-host *screen*: the draw loop never passes that screen index. |
| "one host has the dance count-in" | Only its debug launcher had it (tier 10). |
| "neither host does X" | Check what each needs separately: for the dance count-in banner one host lacked the texels and the emit, the other only the emit. |
| "a one-host surface is a project" | Check whether the other host lacks the *paint* or only the *decision*: the dance HUD frame was text resolved inside one host's draw block (`DanceGame::hud_frame_rows`). |
| a tier-1 `web-ahead (informational)` line | It answers "which host calls this function", not "which host draws this screen". `battle_combo_cluster_draws_for` / `battle_value_readout_draws_for` are the readout's font fallback; both hosts draw the real cells whenever the battle VRAM is resident (`redraw::battle_value_readout_prims`, `play_battle::battle_value_readout_prims`). |
| "the panel is unframed on one host by choice" | The frame belonged to a pass that could not size it; see [shops](decisions-input-menus.md#menus-shops-and-saves). |
