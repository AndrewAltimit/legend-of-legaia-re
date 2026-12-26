# Host drift: the field image and the host pair run

Part of [host drift](../host-drift.md): the field image check and the host pair run on the built page.

<a id="output-level-the-field-image"></a>

## Field image

The frame-body trace compares the state of the two worlds. It does not cover the field's texture
image, and the hosts build that image differently: the window keeps its own copy of the scene VRAM
(`cpu_vram_base`) and its own CLUT-walk animator, while the page animates the scene host's image
in place. An animator, a stamp or a layer applied to the wrong image, or one tick late, changes
texels without changing any world state.

The disc-gated
[`engine-shell/tests/host_vram_parity.rs`](../../../crates/engine-shell/tests/host_vram_parity.rs)
runs both hosts on one pad, with the native run's words replayed to the page, and compares the two
images row by row after every display frame outside a fight. (Inside a fight each host builds its
image in its own way.)

| Scenario | What it checks |
|---|---|
| `map01` standing still, `jou` standing still | the world map's CLUT walkers and a scene's ambient palette cyclers step on the same ticks at 60, 30 and 120 Hz |
| `map01` into `town0c`, `map01` into `izumi` | a door, at every idle offset of one cycle of the overworld walker that writes the entered scene's ground palette cell: no walker keeps running after the door |
| `map03` into `bubu2` and back | a scene that ships its own cells where the field's resident texture pool is, and an entry into a scene with a walker of its own |
| `map01` through a fight | the field image each host puts back on the way out |

The headless window installs its CLUT-walk animator with the image it steps against, as a windowed
run does. The check relies on two rules that both hosts follow:

- **The field-character atlas goes under the scene's own texels.** Both hosts, and a pack map's
  occupancy image, call `scene::underlay_field_texture_pool`. Frozen Buma (`bubu2`) has its own
  party palettes on CLUT row 478 (45 cells), and `other4` has its own texels on the atlas pages at
  `(832, 256)`; a PCSX-Redux field state of `bubu2` holds the scene's words there.
- **Render state is rebuilt right after the session tick.** If it were rebuilt at the end of the
  entry tick, the old scene's CLUT-walk animator would run once against the new scene's image,
  where its 16x1 copies blank palettes that the new scene uses, and the new scene's animator would
  start a tick late.

Two narrower tests compare one behaviour each:

-
  [`movie_play_clock_host_parity.rs`](../../../crates/engine-shell/tests/movie_play_clock_host_parity.rs)
  reads the play clock under a movie. The window claims no tick while a movie holds the world but
  counts each one on the play clock, as the page does through `claim_tick`.

-
  [`host_screen_sfx_host_parity.rs`](../../../crates/engine-shell/tests/host_screen_sfx_host_parity.rs)
  queues one cue under the party-wipe hold on both directors and compares their command records
  frame by frame. Both holds step the scheduler, so the cue does not wait for the end of the hold.

## The host pair run

[`scripts/ci/host-pair.mjs`](../../../scripts/ci/host-pair.mjs) runs the same scene on the same
pad script in `play-window` and in the built play page, pairs the two by world frame, and compares
both their state and their pictures. It is the only check that compares the page's JavaScript and
GL state with the window. It needs a disc, a built bundle and a display, prints its results
without asserting anything, and is not a CI gate.

```bash
scripts/ci/host-pair.mjs --site <site> --engine target/release-test/legaia-engine --out <scratch> \
    [--scene town_walk,menu,...] [--mode retail,enhanced] [--every n] [--ticks n] [--from n] [--gl egl] [--msaa]
```

`--from n` pairs only the native frames from tick `n` on, so `--every 1` over a short
span finds the frame where the two hosts first differ without pairing the whole run.

### Modes

`--mode` selects what both hosts draw. Running a scene under several modes shows which pass or
rule a pixel difference comes from.

| Mode | Draws |
|---|---|
| `retail`, `enhanced` | the retail rules, or the default enhancements |
| `no_ssao`, `no_lighting`, `no_fog`, `no_fade`, `no_shadows` | `enhanced` with one pass off |
| `psx_only`, `retail_only` | one of retail mode's two switches: rasterisation, or gameplay rules |
| `psx_no_lighting`, `psx_no_ssao` | `psx_only` with one enhanced pass off |
| `fog_bloom` | the two passes that are off by default, turned on |
| `dusk`, `night` | enhanced lighting at a fixed time of day, which lights the lamps, windows and halos that `auto` leaves off in daylight |
| `smaa`, `fxaa`, `taa`, `sharpen_vivid`, `bilinear`, `xbr` | one post pass or texture filter that is off by default |
| `taa_quality`, `taa_performance` | temporal AA upscaling the 3D half from `1 / 1.5` and `1 / 2` of the shown size |
| `bloom`, `fog`, `sharpen`, `grade_vivid`, `no_precise` | one enhancement on its own (`no_precise` is retail's 8-way movement decode, `free_angle_movement = false`) |
| `sharp_bilinear`, `scanlines`, `crt`, `lcd` | a display filter. Neither capture includes it: the window's sweep reads its frame before the filter's present pass, and the page's filter canvas is not among the layers that the pair stacks. These modes therefore pair the frame under the filter. A PSX frame shown between two whole scales is presented the same way, and the menu overlay that it already contains is not stacked again |
| `wide169`, `wide219` | the enhanced defaults in a wide view, with the Original UI layout |
| `wide169_large`, `wide219_large` | the same with the Wide Large UI layout, so the battle HUD, dialogue windows, pause menu and shops pair under its rules |
| `wide169_pillar` | adds *Pillarbox cutscenes*, for a scene that a script frames (`door_beat`, the endings) |

The window has no switch for `fog_bloom`, so that run writes the two settings into the options
file of its own working directory; the `fog_walk` scene (the Ravine) has a fog bank for it. `dusk`
and `night` are set the same way, with the page's selector on the other side. A scripted window
and an automated page both hold 4:3 and the Original layout unless told, so the wide modes pass
`--aspect` / `?aspect=` and `--ui-layout wide-large` / `?ui-layout=wide-large`. They use the `3x`
render scale, which gives both hosts a 720-line target whatever the window's size.
`LEGAIA_SSAO_VIEW=1` draws only the ambient-occlusion term on both sides.

### How the frames are paired

| Side | How it runs |
|---|---|
| native | `play-window`'s capture sweep (`--screenshot-every`, `--pad-script`). `LEGAIA_SWEEP_TRACE` writes the world's `host_trace` sample beside each PNG, and `LEGAIA_AUDIO_DETACHED` runs a director over no device |
| page | the page's own step (`view.step()`, `_frame()`, as [`frame-hash-web.mjs`](../frame-hash.md) does), with keys sent through its listeners. At each tick that the native run captured, it saves the GL canvas with every canvas stacked on it, and `debug_host_trace_text` |

The pad script names the world frame that a tick ends on, and the page's step `n` ends on frame
`n + 1`. The page therefore presses one tick ahead of the number and pairs its step `n` with the
native `tick_{n+1}`. The trace digests use `TargetFreeHasher`, because a `usize` or an enum's
discriminant hashes differently on `wasm32` and would make two equal worlds look different.

After a party wipe (`wipe`) the page hands its screen to its own title loop, which
paints from `requestAnimationFrame` outside the world's `claim_tick`. From that point a
page step moves the clock by one tick and lets one animation frame through. The trace's
`pad_pump` line is not compared, because the page pumps no world pad under its title.
The summary counts those frames.

A scene that loads a save starts both hosts on the same first tick. The shared load step
(`engine-scene-host::resume::resume_card_load`) applies the party's mesh swap from the
saved records and opens a game frame, and each host binds the lead for the saved party.
VRAM is the exception. The page enters from town01 and the window from a cold start, so
a rect that the loaded scene never uploads contains different pixels. Where a palette
cycler captures such a rect (`teien`, the `ladder_*` scenes), `cost_parts` differs in
its `cycler_*` terms from tick 2, the first frames are priced differently, and a menu
can open a frame earlier on one host.

A New Game begun off the title after a wipe starts its opening about ninety ticks sooner
on the page, because its loading window skips the launch's wait. A scripted window opens
no loading window.

The score of a pair is the share of pixels that differ by more than the threshold in any channel,
with both reduced to 320x240. The two trace texts are compared as well. The trace writes
`bindings_parts` and `audio_recent` in full beside their digests, so a difference names the actor
slot or the command. `fog_parts` and `cost_parts` do the same for the `fog` and `cost` digests:
the pool's counts, its gates and cameras, and the frame-price terms. Pairs over `--report` are
written as `<tick>-page.png` and `<tick>-diff.png` beside the native PNG. All of this output is
Sony-derived and belongs in a scratch directory only.

### Scenes

| Scenes | What they cover |
|---|---|
| `town_walk`, `map_walk`, `menu`, `dialog`, `shop`, `inn`, `battle`, `results`, `cast` | a door entry: field, each pause row, a talk, a shop, the `retock` innkeeper's stay, a fight to its results and back, a seeded summon |
| `banner_fight`, `save_point` | a fight forced in Snowdrift Cave under its place-name banner, which shatters with the field; Rim Elm's save point (placement `52`), whose `49 01` opens the save screen with no tick of the root menu |
| `town_slope`, `town_seat` | town01 with the player placed at tile (30, 22) (`LEGAIA_SEAT` / `play_debug_seat`). The first holds the follow knobs at orbit 2.7, tilt -0.5 (`LEGAIA_DIAG_FOLLOW_KNOBS` / the page's knob setters), a view past the plateau ramp to the sea that retail's camera does not give; the second uses retail's camera |
| `cast_big_wave`, `cast_thunder` | a seeded Seru cast in a map01 fight: Big Wave's opaque Gouraud band wash, Thunder Storm's persisting arms. Under `--mode retail` with `--every 1` they pair the PSX target's ring frame for frame |
| `cast_cannon` | Genocidal Cannon in its own fight: `noaru`'s formation row `4` (Songi's third form, monster `179`, `LEGAIA_CAPTURE_BATTLE=30@4` natively, `debug_force_battle(4)` on the page), cast by battle slot `3` from the first command prompt (`LEGAIA_BATTLE_MONSTER_CAST=3,0xB3,p`, `debug_seed_monster_cast(3, 0xB3, true)`) after a Begin press. Songi's cast streams the cannon's starfield page; when a party slot was seeded with the cast, it streamed a dev placeholder |
| `cast_kemaro`, `cast_kemaro_yard` | Kemaro's ground ring and light column on `map01`'s flat and in Sol Tower's yard: [effects a clean frame draws over the stage by link](../../subsystems/renderer-port/link-order.md#a-clean-battle-draws-its-effects-over-the-stage-by-link) |
| `cast_doomsday` | Doomsday cast by a map01 monster (`0xB6`): the planet of state `0x0A`, an opaque disc and an additive one on one ordering-table entry |
| `art_hyper`, `art_super`, `art_miracle`, `art_noa`, `art_gala` | one seeded Tactical Art from the first command prompt through the strike loop (`LEGAIA_DIAG_INFLIGHT_ART` / `debug_seed_inflight_art`): three of Vahn's, then Noa's and Gala's Miracle Arts from a late save |
| `mei_house` | `town01` `P2[20]`, the shot of Mei's house whose tile window is held past its focus, for the widened modes |
| `seru_XX`, `enemy_XX`, `walk_SCENE`, `cut_SCENE_N` | scenes built from the name, without a table row: a party cast of spell id `XX`, a `map01` monster's cast of it, a door entry and the walk, and partition-2 record `N` played with its text boxes advanced |
| `battle_menus` | a fight's round prompt, the command ring's Item window and its cursor, the empty Magic window, an item used |
| `load_blank` | the pause menu's Load from a card with no save from the game: the notice and how it is dismissed |
| `menu_hold`, `shop_hold` | Down held on the pause menu's root list and on a shop's stock list: the cursor auto-repeat under a screen that takes the ticks |
| `equip` | the pause menu's Equip row one level at a time: the character picker, the slot browse with the worn item's panel beside each row, a slot's candidate list, and back out |
| `fold_retock`, `fold_ropeway` | walk ground whose cells fold over themselves on screen, where each half interpolates its own corners. Run with `--mode retail --threshold 4`, since a wrong half is only one 5-bit step off |
| `far_ground` | `rikuroa`'s slopes: folded far-bucket cells, whose halves and order come from the emitter and not from depth |
| `psx_switch`, `psx_switch_fight` | the PlayStation pixel look switched on the field and inside a fight (`LEGAIA_DIAG_PSX_LOOK` / the page's box), `--mode retail_only`: the scene's meshes are built for one of the two looks |
| `cave_walk`, `dolk_walk` | dungeon walks: Snowdrift Cave, Drake Castle's mist entrance |
| `lamp_walk` | `rugi`'s torches on their posts: MAN props whose enhanced-lighting set is read from their clip's first-frame pose |
| `dolk2_audience`, `dream_light` | a cutscene moment started from its scene record on both hosts (`--play-record P:R` natively, `debug_play_record` on the page): King Drake seated on his throne in the near buckets (`dolk2` `P2[7]`, flag `0x142` raised), and the light that Noa follows in her first dream (`dream` `P2[1]`) |
| `door_beat` | `town01` with flag `0x226` raised and the player placed at Vahn's front door. The door starts the measuring scene, whose own shot walks Vahn in behind the wall while the see-through-walls fade is off (`field_occlusion::host_fade_arming`) |
| `ed_bylon`, `ed_korout` | ending vignettes under their scripted shots; the picker lists no cutscene scene, so the page enters them from town01's |
| `ed_walkaway`, `ed_doman` | the credits' walk out of Rim Elm (`map01` `P2[40]`: the Gate Bridge and its golden second deck) and the Usha laboratory, whose tube turns to the camera |
| `koin6_walk`, `vozz_tree`, `vozz_tree_grown` | Sol Tower's rooms E, and East Voz Forest's Genesis Tree before and after its revival (flags `0x2AC`, `0x193`): placed objects that turn to the camera |
| `koin6_stairs`, `juui1_tunnel` | Sol Tower's stairwell, where the Far distance preset keeps its eye out of the staircase behind the camera, and `juui1`'s long wall panels, also for the widened modes |
| `conc3_ceremony` | Conkram's ceremony (`conc3` `P2[10]`), whose placed objects a script re-stages on other models |
| `arts`, `save` | a fight on a cycle of command-ring and direction presses (Arts entry, a kill and its defeat fade); the pause menu's Save on the world map, through its confirm |
| `overworld_sign`, `overworld_castle` | Karisto's placed actors: the fishing sign, and Zora's Floating Castle drifting over the player |
| `slots`, `baka`, `dance`, `muscle`, `fishing` | each minigame from its picker entry (native: its key), and out on Start |
| `baka_lost`, `baka_noa`, `baka_gala`, `baka_secret` | Baka Fighter past a match's end: a loss through GAME OVER, a win with Noa and with Gala through the tally to the next stage, the first secret challenger's announcement (`LEGAIA_SEAT_BAKA_SECRET` / `debug_seat_baka_secret`) |
| `noa_sorrow`, `jou_heart` | Noa's lowered eyes in the held-button win pose; the heart's lightning in `jou` |
| `late_*`, `late4_*`, `ladder_*` | a retail card save. The page loads it and writes an LGSF, and the window resumes that file, so each scene also tests a save passing from one host to the other |
| `slot_save` | a save the window wrote, resumed on both |
| `pack_village`, `pack_tower`, `pack_menu` | a map of the sample expansion pack (`packs/sample`): the window's `--expansion --map` against the page's library load of the `.lxpack` that the `asset` binary bundles (beside the engine, else the first `target/` profile that built one; a scene with none prints `NOT RUN`), and its map entry. The page enters from town01, as its pack library always does, and both seed one `rand()` stream around the entry |
| `new_game` | a New Game from a cold boot through the opening's movie, its hand-off to `opdeene` and the scene, pressing Cross once a second |
| `rules` | the front end from a cold boot (`--boot-ui`, the page's own title loop): the logos skipped, the title, every tab of the New Game rules, a held value, the seed editor, the confirm. `--mode enhanced`; No enhancements has no rules screen |
| `slots5_equip`, `slots5_status`, `steal5`, `steal5_after` | a run with five accessory slots through Equip and Status, and Void Accessories on a member who wears five |
| `door_of_wind`, `badge`, `flute`, `prizes` | a Door of Wind's flight, the passive badge over the lead, a summon flute, the casino's prize counter (`LEGAIA_SEAT_PRIZE`, `debug_arm_prize_exchange`) |
| `catch`, `level_up`, `magic_growth` | a Seru absorbed on the killing blow, a level gained, a spell's level under the growth rule |
| `save_load` | a save written and then loaded from the pause menu, down to the music's restart |
| `art_item` | a fight where Vahn enters Hyper Elbow by hand and a party member uses a Healing Leaf from the ring's Item window |
| `door_house`, `door_gate` | a house door in and out within `town01`; a town gate, `map01` into `town0c` and back |
| `battle_rikuroa` | a fight on Mt. Rikuroa, for the mist ribbon past the 4:3 frame in the widened modes |
| `rim_elm_crowd` | `town0d` `P2[31]`: the village gathered round Songi, 41 clips assigned at random (flag `0x3AE` holds back the arrival's narration) |
| `battle_vozz` | a fight among Voz Forest's trunks, whose entries hold a backdrop and a ground shadow both |
| `cast_double`, `cast_skip` | a summon doubled by Cross and skipped by Triangle |
| `monkey_*` | a seeded sequence of presses over the whole pad. Where the player ends up does not matter, only that it is the same on both |

### Seating a scene

A scene with `make` writes its own save. The page starts a New Game on its rules screen
(or loads a card's block), takes it to a scene, adds items, presses a pad script and
exports the LGSF that both hosts resume. The run's rules therefore reach the window
through the save. Both hosts use the page's key layout (the run writes it as the
window's `legaia-input.toml`), so key hints name the same key. Both also use the cast
speed controls, as a player has them (`LEGAIA_DIAG_CAST_PACE`). A doubled or skipped
frame runs several ticks and is paired on the tick it ends on, and the summary counts
native frames that fell inside one. In the `rules` scene the traces differ by the scene
that the window has loaded behind the title.

A scene's story flags (`flags`) are raised before the entry and again after it on both hosts, as
the window's `--set-flag` is. A flag that the scene's loader consumes, such as system flag `2`
(the place-name banner's gate), stays raised on both.

When the page loads a card, it enters from its running scene, so its audio record starts one
command apart and the actor table is longer. Scenes of that kind (`monkey_fight`, `late_*` and the
rest), and the `ed_*` scenes that the page enters from town01's, filter that record, and their
summary says `bindings` instead of reporting a difference.

A save carries no `rand()` state, so the two worlds would reach the scene with different numbers
of draws, and would draw different fights or start props out of phase. Every such scene therefore
seeds the same stream on both hosts before the entry, whose draws set the props' start phases, and
again after it (`LEGAIA_RNG_SEED` natively, `debug_seed_rng` on the page).

### Scenes that never reach their screen

Two hosts can agree because both are still in the field, since a press in the first
second of a door entry is not accepted and the menu never opens. A scene that exists to
test a screen therefore names it (`reach`, a trace line that some paired frame must show
on both hosts), and the summary says `VACUOUS` when one or neither got there.

The menu scenes press Start at tick 90 and hold it to tick 99 (`PAUSE_PRESS`). Under `--retail`
the field reads the pad once per game frame (`world::pad_latency`), so a one-tick tap between two
samples is missed. On the overworld, after a card load and on the pack map, such a tap fell
between two samples, and `save`, `late_menu`, `late4_menu`, `ladder_menu` and `pack_menu` compared
two hosts that never opened the menu.

## Reading the result

When the hosts match, the trace agrees on every sampled frame and the pixels differ by a few
hundredths of a percent under `--mode retail`. The minigame venues read higher, about a tenth to a
fifth of a percent in `slots`, `dance` and `baka`, because of how SwiftShader resolves texels on a
boundary.

A scene that differs more than the others should be run on both rasterisers (`--gl egl`
uses the real GPU). The screen primitives give the same result on both:

| Scene (retail mode) | SwiftShader mean, worst frame | Real GPU mean, worst frame | What the residual is |
|---|---|---|---|
| `slots` | `0.18%`, `0.29%` | `0.02%`, `0.26%` | textured tie rows: the dot matrix and the panel edges a row apart |
| `cast_cannon` | `0.18%`, `0.64%` | `0.19%`, `0.64%` | on SwiftShader, tick `921`: the wash's starfield page, with one-texel stars a texel apart. On the GPU, tick `81`: the battle intro's rotated shards |
| `baka`, `muscle` | `0.22%`, `0.01%` | `0.21%`, `0.01%` | the same tie rows |
| `battle`, `arts`, `results`, `battle_menus` | `0.25%`, `0.28%`, `0.21%`, `0.18%` | `0.25%`, `0.28%`, `0.20%`, `0.18%` | the intro's shards again, in every fight |
| `lamp_walk`, `town_walk`, `cast_thunder` | `0.34%`, `0.20%`, `0.24%` | `0.34%`, `0.20%`, `0.23%` | the same on both: sloped 3D edges |

### Comparing the sound

`--audio` compares the two mixes sample by sample. After every tick each host gives one
tick of output, `735` stereo frames at 44.1 kHz: the window through
`LEGAIA_CAPTURE_AUDIO_WAV`, and the page through its script-processor callback, which
the run calls by hand. The page's volume is on a gain node after its mix, while the
window's is inside its mix, so the page's samples are scaled by that gain first. A tick
counts as different when it is more than one unit of rounding apart. The summary line
gives the ticks compared, the ticks with sound, and the first tick that differs.

A hand-stepped page takes no wall time, so when a tick asks for a voice clip, the clip's
sectors are read before the tick's sound is taken.

The `away_town` and `away_fight` scenes hide the tab and unfocus the window part way. The run fails
if the page makes a sound meanwhile.

### What both hosts share

- **Register limits.** Both draw the field and the overworld through the GTE's whole registers
  ([register
  rounding](../../subsystems/renderer-port/gpu-rules.md#an-objects-registers-are-floored-on-the-cpu)),
  the page through the same function call per draw. `--page-init "window.__psxGteCamera=false"`
  draws the page's `f32` matrix instead, for a comparison. The dance hall and the Baka duel, which
  the page draws through `TmdRenderer.render` under the engine's view-projection, use the frame's
  register limits (`u_gte_sat`) and whole registers too, the hall in raw world coordinates.
- **NPC rotation.** Both use retail's table pair, so no draw keeps a yaw between the table's
  entries.
- **Field-effect parts.** The landing tunnel's rings in `lamp_walk` are field-effect parts. The
  page draws them in their own frame under the camera and not in its world-space effect stream.

- **Row rule.** PSX mode's row rule (`ui_tint::set_fill_rows`) covers the font CLUT's
  inks, the class-0 window fill one row at a time, and the save screen's panel and
  darkening quad. The native window keeps it on for the whole PSX session. The page
  turns it on around each composition that the window draws under it (`PsxRows`): the
  pause menu and its save screens, the Continue screen, the overlay with the shop
  family, the prize list and the battle chrome, the dialogue, the fishing HUD and the
  dome hub. The remaining differences are under the pair's threshold of `32`.

- **Copy size.** The page's picture is copied at its GL canvas's own size. The slot machine's PSX
  frame is `640 x 240` on both hosts while its scene's first frame is `320 x 240`, and a copy at
  the first frame's size would drop every other column.

### Upside-down drawing on the page

A corner snapped to the GPU's sample point puts an edge exactly through pixel centres, and the
rasteriser's fill rule then decides which row gets the pixels. The window's target runs top-down
and the page's framebuffer bottom-up, so the two rules give opposite results. Moving flat edges by
a fraction of a row corrects them (on a real GPU; the offset is finer than SwiftShader's sub-pixel
grid), but no offset is right for both directions of a slanted edge or for the seam between a
rotated quad's two triangles.

The page therefore draws upside down into a copy of the frame and flips the copy back, so every
edge follows the window's rule:

| Draw | Where |
|---|---|
| screen primitives | `ScreenPrimPass.drawRuns` |
| scene pass (`renderAssembled`) and the minigame venues' single-mesh draw (`render`) | `TmdRenderer.sceneFlip`, the same `FrameFlip` |

The 3D passes mirror y last in the vertex stage and read the window position, the facing and the
dither row the right way up (`u_flip_y`, `fragCoord`, `frontFacing`). The small offsets remain as
the fallback for a framebuffer that cannot be copied (`PSX_NATIVE_TIE_ROWS` for 3D).
`--page-init "window.__psxFlipPrims=false"` and `"window.__psxFlipScene=false"` turn the flip off
for a comparison.

### Black copies of a multisampled canvas

On one driver path a multisampled canvas is sometimes shown, and copied, all black: a battle frame
comes up with its HUD, which is a canvas of its own, and no scene. The path is Chromium's GLES
backend (`--use-angle=gl-egl`, which `--gl egl` asks for) over NVIDIA's GLES driver. There the
browser resolves the canvas through `GL_EXT_multisampled_render_to_texture`, and the driver loses
the picture. Screencast frames of a `map01` fight, which are what the compositor shows:

| Context and backend | Black frames |
|---|---|
| multisampled, GLES | 12 of 500, 25 of 502, 15 of 400, 14 of 402 |
| the same with a `finish`, a `flush` or a one-pixel read after each frame | 9 of 502, 11 of 500, 23 of 501 |
| multisampled, GLES, the extension disabled in the browser | 0 of 401 |
| multisampled, desktop GL (`--use-angle=gl`) and Vulkan | 0 of 402, 0 of 400 |
| not multisampled, GLES | 0 of 503, 0 of 501 |

The drawing buffer does contain the frame on those ticks. In the same fight, 160 copies
taken inside the frame, half of them after a read, are all whole, although a `drawImage`
straight after the draws has also come back black (112 of 330 in one fight). Neither
call affects the compositor's own resolve.

`sceneContextAttributes` ([`webgl-tmd.js`](../../../site/js/webgl-tmd.js)) therefore
asks for a canvas without multisampling where the renderer string names NVIDIA and
OpenGL ES, and for a multisampled one everywhere else. Edges on the canvas without
multisampling look like the native window's, which is single-sample. The pair asks for a
context without multisampling on every backend by default; `--msaa` keeps the page's own
choice. It also calls `finish` and reads one pixel before its copy, and the player's
`Print Screen` reads one pixel first.
