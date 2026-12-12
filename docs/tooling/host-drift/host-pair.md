# Host drift: the field image and the host pair run

Part of [host drift](../host-drift.md): the field image check and the host pair run on the built page.

## Output level: the field image

The frame-body trace samples what the two worlds hold. The field's texture
image is outside it, and it is where the hosts are built differently: the
window keeps its own copy of the scene VRAM (`cpu_vram_base`) beside its own
CLUT-walk animator, and the page animates the scene host's image in place and
keeps its animator beside the host. An animator, a stamp or a layer one host
applies to the other scene's image, or a tick late, changes texels and no
world state. The disc-gated
[`engine-shell/tests/host_vram_parity.rs`](../../../crates/engine-shell/tests/host_vram_parity.rs)
runs both hosts on one pad, the native run's words replayed to the page, and
compares the two images row by row after every display frame outside a fight
(each host stages a fight's image its own way).

| Scenario | What it holds the hosts to |
|---|---|
| `map01` stood under, `jou` stood under | the world map's CLUT walkers and a scene's ambient palette cyclers step on the same ticks at 60, 30 and 120 Hz |
| `map01` into `town0c`, `map01` into `izumi` | a door, at every idle offset of one cycle of the overworld walker that writes the entered scene's ground palette cell: no walker outlives the door |
| `map03` into `bubu2` and back | a scene that ships its own cells where the field's resident texture pool lies, and an entry into a scene with a walker of its own |
| `map01` through a fight | the field image each host puts back on the way out |

The headless window installs its CLUT-walk animator with the image it steps
against, as a windowed run does; without one it held an image no window
holds and nothing compared the two hosts across a door.

| What it found | What it looked like |
|---|---|
| A layer written over on one host, under on the other | The window wrote the field-character atlas over its scene build after underlaying the texture pool that already carries it; the scene host only underlays. Frozen Buma (`bubu2`) ships its own party palettes on CLUT row 478 (45 cells) and `other4` its own texels on the atlas pages at `(832, 256)`, and the window replaced both. A PCSX-Redux field state of `bubu2` holds the scene's words there. Both hosts and a pack map's occupancy image now call `scene::underlay_field_texture_pool` |
| A rebuild after the steps that read it | The page rebuilt its render state at the end of the entry tick, so the tail between ran the old scene's CLUT-walk animator against the new scene's image: its 16x1 copies came out of an image its source strips were never parked in and blanked the palettes the new scene keeps on those cells (the walk ground of `izumi` and `town0c` drew black until the scene was left). With the animator retired on the entry tick the entered scene's own animator still started a tick behind the window's, so every walker cell changed a tick late for the whole stay. The page now rebuilds right after the session tick, where the window does |

Two narrower pairs ride beside it.
[`movie_play_clock_host_parity.rs`](../../../crates/engine-shell/tests/movie_play_clock_host_parity.rs)
holds both hosts under one movie and reads the play clock: the window claims
no tick while a movie holds the world yet counts each on the play clock, as the
page does through `claim_tick`.
[`host_screen_sfx_host_parity.rs`](../../../crates/engine-shell/tests/host_screen_sfx_host_parity.rs)
queues one cue under the party-wipe hold on both directors and compares their
command records frame by frame: both holds step the scheduler, so the cue does
not stay queued for the length of the hold.

## The host pair run

[`scripts/ci/host-pair.mjs`](../../../scripts/ci/host-pair.mjs) runs the same scene
on the same pad script in `play-window` and in the built play page, pairs the two
by world frame, and compares both what they hold and what they drew. It is the one
check that sees the page's JavaScript and its GL state against the window.

```bash
scripts/ci/host-pair.mjs --site <site> --engine target/release-test/legaia-engine --out <scratch> \
    [--scene town_walk,menu,...] [--mode retail,enhanced] [--every n] [--ticks n] [--from n] [--gl egl] [--msaa]
```

`--mode` takes `retail`, `enhanced`, or `enhanced` with one pass off on both
hosts (`no_ssao`, `no_lighting`, `no_fog`, `no_fade`, `no_shadows`), which splits a pixel
difference by the pass behind it, `psx_only` or `retail_only` (one of retail mode's two
switches), which splits it by rasterisation and gameplay rules, or `fog_bloom`, the two passes that default
off turned on for both hosts. The window has no switch that turns either on, so
that run writes them into the options file of its own working directory; the
`fog_walk` scene (the Ravine) carries a fog bank for it. `dusk` and `night` force
enhanced lighting's time of day the same way (the page's selector on the other
side), which lights the lamps, windows and halos a daylight scene's `auto` leaves
off. `LEGAIA_SSAO_VIEW=1` draws the AO term alone on both sides. `wide169` and
`wide219` draw the enhanced defaults widened: a scripted window and an automated
page both hold 4:3 unless told, so the window takes `--aspect` and the page
`?aspect=`, both at the `3x` render scale, which gives the two a 720-line target
of the view's shape whatever the window's own size; both draw the Original UI
layout, which a scripted window and an automated page hold unless told.
`wide169_large` and `wide219_large` tell them (`--ui-layout wide-large`,
`?ui-layout=wide-large`), so the battle HUD, the dialogue windows, the pause menu
and the shops pair under the preset's rules. `wide169_pillar` adds
*Pillarbox cutscenes* on both sides, for a scene a script frames (`door_beat`, the
endings).

| Side | How it runs |
|---|---|
| native | `play-window`'s capture sweep (`--screenshot-every`, `--pad-script`), with `LEGAIA_SWEEP_TRACE` writing the world's `host_trace` sample beside each PNG and `LEGAIA_AUDIO_DETACHED` a director over no device |
| page | the page's own step (`view.step()`, `_frame()`, as [`frame-hash-web.mjs`](../frame-hash.md) does), keys through its listeners; at each tick the native run captured, the GL canvas with every canvas stacked on it, and `debug_host_trace_text` |

The pad script names the world frame a tick ends on, and the page's step `n` ends on
frame `n + 1`, so the page presses a tick ahead of the number and pairs its step `n`
with the native `tick_{n+1}`. The trace digests are target-free
(`TargetFreeHasher`): a `usize` or an enum's discriminant would otherwise hash
differently on `wasm32` and tell two equal worlds apart.

`--from n` pairs only the native frames from tick `n` on, so `--every 1` over a short span
finds the frame two hosts part on without pairing the whole run.

A party wipe (`wipe`) hands the page's screen to its own title loop, which paints
the front end from `requestAnimationFrame` outside the world's `claim_tick`: from
there a page step moves the clock a tick and lets one animation frame through, and
the trace's `pad_pump` line is not compared, since the page pumps no world pad
under its title and nothing reads the record there. The summary counts those frames.

A pair scores the share of pixels off by more than the threshold in any channel, both
reduced to 320x240, and diffs the two trace texts. The trace carries
`bindings_parts` and `audio_recent` in the clear beside their digests, so a difference
names the actor slot or the command, and `fog_parts` and `cost_parts` beside the `fog`
and `cost` digests: the pool's counts, gates and the cameras a host feeds it, and the
frame-price terms. Pairs over `--report` land in the output as
`<tick>-page.png` and `<tick>-diff.png` beside the native PNG. All of it is Sony-derived:
a scratch directory only.

| Scenes | Reach |
|---|---|
| `town_walk`, `map_walk`, `menu`, `dialog`, `shop`, `inn`, `battle`, `results`, `cast` | a door entry: field, each pause row, a talk, a shop, the `retock` innkeeper's stay, a fight to its results and back, a seeded summon |
| `town_slope`, `town_seat` | town01 with the player seated at tile (30, 22) (`LEGAIA_SEAT` / `play_debug_seat`): the first with the follow knobs held at orbit 2.7, tilt -0.5 (`LEGAIA_DIAG_FOLLOW_KNOBS` / the page's knob setters), the view past the plateau ramp to the sea off retail's vantage; the second at retail's |
| `cast_big_wave`, `cast_thunder` | a seeded Seru cast in a map01 fight: Big Wave's opaque Gouraud band wash, Thunder Storm's persisting arms. Under `--mode retail` with `--every 1` they pair the PSX target's ring frame for frame |
| `cast_cannon` | Genocidal Cannon in its own fight: `noaru`'s formation row `4` (Songi's third form, monster `179`, `LEGAIA_CAPTURE_BATTLE=30@4` natively, `debug_force_battle(4)` on the page), cast by seat `3` from the first command prompt (`LEGAIA_BATTLE_MONSTER_CAST=3,0xB3,p`, `debug_seed_monster_cast(3, 0xB3, true)`) after a Begin press. Songi's latch streams the cannon's starfield page; a party seat's seeded cast streamed a dev placeholder |
| `cast_doomsday` | Doomsday from a map01 monster's seat (`0xB6`): arm `0x0A`'s planet, an opaque disc and an additive one on one ordering-table entry |
| `battle_menus` | a fight's round prompt, the command ring's Item window and its cursor, the empty Magic window, an item used |
| `menu_hold`, `shop_hold` | Down held on the pause menu's root list and on a shop's stock list: the cursor auto-repeat under a screen that owns its ticks |
| `equip` | the pause menu's Equip row down a level at a time: the character picker, the slot browse with the worn item's panel beside each row, a slot's candidate list, and back out |
| `cave_walk`, `dolk_walk` | dungeon walks: Snowdrift Cave, Drake Castle's mist entrance |
| `lamp_walk` | `rugi`'s torches on their posts: MAN props whose enhanced-lighting set is read from their clip's first-frame pose |
| `dolk2_audience`, `dream_light` | a cutscene beat armed by its scene record on both hosts (`--play-record P:R` natively, `debug_play_record` on the page): King Drake seated on his throne in the near buckets (`dolk2` `P2[7]`, flag `0x142` raised), the light Noa follows in her first dream (`dream` `P2[1]`) |
| `door_beat` | `town01` with flag `0x226` raised and the player seated at Vahn's front door: the door spawns the measuring beat, whose own shot walks Vahn in behind the wall while the see-through-walls fade stands down (`field_occlusion::host_fade_arming`) |
| `ed_bylon`, `ed_korout` | ending vignettes under their scripted shots; the picker lists no cutscene scene, so the page enters them from town01's |
| `arts`, `save` | a fight on a cycle of command-ring and direction presses (Arts entry, a kill and its defeat fade); the pause menu's Save on the world map, through its confirm |
| `slots`, `baka`, `dance`, `muscle`, `fishing` | each minigame from its picker entry (native: its key), and out on Start |
| `late_*`, `late4_*`, `ladder_*` | a retail card save: the page lands it and writes an LGSF, the window resumes that file, so each also carries a save from one host to the other |
| `slot_save` | a save the window wrote, resumed on both |
| `pack_village`, `pack_tower`, `pack_menu` | a map of the sample expansion pack (`packs/sample`): the window's `--expansion --map` against the page's library load of the `.lxpack` the `asset` binary bundles (beside the engine, else the first `target/` profile that built one; a scene with none prints `NOT RUN`), and its map entry. The page enters over town01, as its pack library always does, and both seed one `rand()` stream around the entry |
| `rules` | the front end from a cold boot (`--boot-ui`, the page's own title loop): the logos skipped, the title, every tab of the New Game rules, a held value, the seed editor, the confirm. `--mode enhanced`; No enhancements has no rules screen |
| `slots5_equip`, `slots5_status`, `steal5`, `steal5_after` | a run with five accessory slots through Equip and Status, and Void Accessories on a member who wears five |
| `door_of_wind`, `badge`, `flute`, `prizes` | a Door of Wind's flight, the passive badge over the lead, a summon flute, the casino's prize counter (`LEGAIA_SEAT_PRIZE`, `debug_arm_prize_exchange`) |
| `catch`, `level_up`, `magic_growth` | a Seru absorbed on the killing blow, a level gained, a spell's level under the growth rule |
| `battle_vozz` | a fight among Voz Forest's trunks, whose entries hold a backdrop and a ground shadow both |
| `cast_double`, `cast_skip` | a summon doubled by Cross and skipped by Triangle |
| `monkey_*` | a seeded rhythm of presses over the whole pad. Where it goes does not matter, only that both go there |

A scene with `make` writes its own save: the page stands a New Game on its rules
screen (or lands a card's block), takes it to a scene, cheats a bag in, presses a pad
script and exports the LGSF both hosts resume. The run's rules cross to the window in
it. Both hosts take the cast speed controls, as a player has them
(`LEGAIA_DIAG_CAST_PACE`); a doubled or skipped frame runs several ticks and pairs on
the tick it ends on, and the summary counts native frames that fell inside one. The
`rules` scene's key hint differs by the two default key layouts, about `1%` of a
frame, and its trace by the window's scene loaded behind the title.

A card landing enters from the page's running scene first, so its audio record starts a
command apart and the actor table is longer; `monkey_fight`, `late_*` and the rest filter
that one record, as do the `ed_*` scenes, which the page enters from town01's, and a `bindings` line on such a run says so rather than a difference.
A save carries no `rand()` state, so the page's world reaches the landing with however many
draws its first scene took and the window's with a cold boot's. Every card scene and every
scene the page enters from town01's seeds one stream on both, ahead of the entry (whose draws
set the props' start phases) and again after it (`LEGAIA_RNG_SEED` natively, `debug_seed_rng`
on the page). Unseeded, `late_fight` parted on its first frame's `rng` line and drew a
different fight (`44%` of every frame off), and `ed_korout`'s props started out of phase and
its shots parted (`34%`); seeded, they read `0.70%` and `0.13%` with the trace agreeing.

A scene can agree perfectly and test nothing: a pause press in the first second
of a door entry reaches no accept, so a menu scene keyed there pairs two hosts
standing in a field. A scene that is for a screen names it (`reach`: a line of the
trace some paired frame must show on both hosts), and its summary line says
`VACUOUS` when neither or only one host got there. The menu scenes press Start at
tick 90 for that reason, and hold it to tick 99 (`PAUSE_PRESS`): under `--retail`
the field reads the pad once a game frame (`world::pad_latency`), and a one-tick
tap that lands between two samples is never seen. On the overworld, after every
card landing and on the pack map a tap at tick 90 fell between two, and `save`,
`late_menu`, `late4_menu`, `ladder_menu` and `pack_menu` paired two hosts that never
opened the menu.

What a healthy pair reads: the trace agrees on every sampled frame, and the pixels differ
by a few hundredths of a percent under `--mode retail`. The rows that read more are
SwiftShader's texel ties in the minigame venues (`slots`, `dance`, `baka`, about a
tenth to a fifth of a percent).

A row that stands out is read on both rasterisers (`--gl egl` is the real GPU); the
screen primitives read level on both:

| Scene (retail mode) | SwiftShader mean, worst frame | Real GPU mean, worst frame | What the residual is |
|---|---|---|---|
| `slots` | `0.18%`, `0.29%` | `0.02%`, `0.26%` | textured tie rows: the dot matrix and the panel edges a row apart |
| `cast_cannon` | `0.18%`, `0.64%` | `0.19%`, `0.64%` | tick `921` the wash's starfield page, one-texel stars a texel apart on SwiftShader; tick `81` the battle intro's rotated shards on the GPU |
| `baka`, `dance`, `muscle` | `0.22%`, `0.31%`, `0.01%` | `0.21%`, `0.31%`, `0.01%` | the same tie rows |
| `battle`, `arts`, `results`, `battle_menus` | `0.25%`, `0.28%`, `0.21%`, `0.18%` | `0.25%`, `0.28%`, `0.20%`, `0.18%` | the intro's shards again, in every fight |
| `lamp_walk`, `town_walk`, `cast_thunder` | `0.34%`, `0.20%`, `0.24%` | `0.34%`, `0.20%`, `0.23%` | level: sloped 3D edges |

Both hosts draw the field and the overworld through the GTE's whole registers
([an object's registers are floored on the
CPU](../../subsystems/renderer-port.md#an-objects-registers-are-floored-on-the-cpu)),
the page through the same kernel call per draw. On the real GPU under `--mode retail`,
with the page's registers against its `f32` matrix (`--page-init
"window.__psxGteCamera=false"`): `prizes` `0.00%` mean against `0.80%`,
`ed_korout` `0.00%` against `0.15%`, `grass629` `0.01%` against `0.13%`,
`summit582` `0.02%` against `0.12%`, `door_beat` `0.00%` against `0.08%`, the town
walk, menu and dialog scenes `0.00%` against `0.03%` to `0.04%`. `ed_korout`'s
window frame and the wall beside it read a pixel apart until an NPC's rotation
became retail's table pair on the window too: its float yaw sat between the
table's entries, so the window kept that draw's `f32` matrix while the page took
registers. `lamp_walk` reads `0.00%`: the landing tunnel's rings are field-FX
parts, which the page now draws in their own frame under the camera instead of
baked into its world-space effect stream. The dance hall and the Baka duel, which
the page draws through `TmdRenderer.render` under the engine's view-projection,
take the frame's register limits (`u_gte_sat`) and its whole registers there as
the window does, the hall in raw world coordinates: `dance` `0.16%` mean (`0.74%`
with neither, `0.58%` with the limits alone), `baka` `0.09%`, whose duel camera's
registers equal the `f32` matrix's floors.

PSX mode's row rule (`ui_tint::set_fill_rows`: the font CLUT's inks, the class-0
window fill a row at a time, the save screen's panel and darkening quad) is on for
the native window's whole PSX session; the page raises it around each composition
the window draws under it (`PsxRows`: the pause menu and its save screens, the
Continue screen, the overlay with the shop family, the prize list and the battle
chrome; the dialogue, the fishing HUD and the dome hub). Its differences sit under
the pair's `32` threshold; at `--threshold 4`, `shop` reads `0.00%` against
`0.20%` and `battle_menus` `0.10%` against `0.17%`.

The page's picture is copied at its GL canvas's own size. The slot machine's PSX
frame is `640 x 240` on both hosts, while its scene's first frame is `320 x 240`; a
copy at the first frame's size dropped every other column the native frame then
averaged down, and `slots` read `7.80%` mean (`0.07%` with the copy at the canvas's
size).

The tie rows have one cause: the fill rule, read upside down. A corner snapped to the
GPU's sample point puts an edge exactly through pixel centres. The window's target
runs top-down and the page's framebuffer bottom-up, so the rasteriser's tie rule
handed those pixels the other way. On a flat edge that is a row, which a nudge of
a fraction of a row gave back, on a real GPU at least. On a slanted edge, and on
the seam between a rotated quad's two triangles, no nudge serves both slants: the
battle intro's shards would draw in hairlines (`cast_cannon`, every tick of the intro).
The page therefore draws its screen primitives upside
down into a copy of the frame and flips the copy back
(`ScreenPrimPass.drawRuns`), so every edge has the window's rule and the nudge is
only the fallback for a framebuffer that cannot be copied. `--page-init
"window.__psxFlipPrims=false"` draws them unflipped for a comparison.

The 3D pass on the native target read the same rule upside down, which a nudge of
its own (`PSX_NATIVE_TIE_ROWS`) settled on flat edges only: a cast's rotated shards
drew in hairlines (`cast`, ticks `890..915`, up to `1.22%` of a frame on SwiftShader,
`1.06%` at tick `901` on the GPU), and every sloped 3D edge left a few tenths of a
percent. The scene pass (`renderAssembled`) and the minigame venues' single-mesh draw
(`render`) now draw upside down into a copy too (`TmdRenderer.sceneFlip`, the
`FrameFlip` the screen primitives use), mirroring y last in the vertex stage and
reading the window position, the facing and the dither row the right way up
(`u_flip_y`, `fragCoord`, `frontFacing`); the nudge is the fallback for a frame
drawn the right way up. `--page-init "window.__psxFlipScene=false"` draws the old
way for a comparison:

| Scene (retail mode, SwiftShader) | Mean, worst frame, right way up | Mean, worst frame, flipped |
|---|---|---|
| `cast` ticks `880..915`, every frame | `0.74%`, `1.22%` | `0.00%`, `0.01%` |
| `cast` (GPU, `--gl egl`) | `0.19%`, `1.06%` | `0.01%`, `0.10%` |
| `town_walk`, `lamp_walk`, `battle` | `0.20%`, `0.25%`, `0.26%` | `0.00%`, `0.00%`, `0.01%` |
| `arts`, `dolk2_audience`, `pack_tower` | `0.29%`, `0.29%`, `0.37%` | `0.01%`, `0.01%`, `0.04%` |
| `baka`, `dance`, `fishing` | `0.21%`, `0.33%`, `0.13%` | `0.09%`, `0.11%`, `0.01%` |

The run prints; it asserts nothing and is not a CI gate, since it needs a disc, a
built bundle and a display.

### Black copies of a multisampled canvas

On a real GPU (ANGLE over an NVIDIA driver) a multisampled canvas copied
straight after its draws - `drawImage`, which is how the pair and a frame
recorder take a frame - comes back all black on a share of frames: 112 of 330
in a fight, on a regular beat of the fight's own frames, and one in eleven on
a walk. It is the copy, not the picture:

| Check | Black frames |
|---|---|
| copy straight after the draw, multisampled | 112 of 330 fight frames |
| `finish`, or a one-pixel `readPixels`, ahead of the copy | 0 of 620 |
| multisampling off | 0 of 700 |
| compositor screenshots of the fight in real time (what a display shows) | 0 of 120 |
| SwiftShader, multisampled | 0 |

The GL state at the end of a black frame is the default one: no write mask,
scissor, bound framebuffer or rasteriser discard left behind. The pair
finishes and reads ahead of its copy, which brings `--gl egl` with
multisampling back to the SwiftShader figures, short of one black copy in a
few hundred frames that still gets through (`results`, one frame of 61 on each
of two runs). Without multisampling there is none, so the pair asks for its
context without it by default; `--msaa` keeps the page's own. On an enhanced run
on the GPU the multisampled copies came back black or stale on five frames in
about a thousand (`cave_walk` tick `301`, `ed_korout` `481`, `level_up` `601`,
`901`, `1201`), each `0.00%` to `0.23%` with multisampling off.

The player's `Print Screen` on the page copies the canvas the same way, straight
after the frame's draws, so it reads one pixel ahead of the copy too. Over
about 1,600 shots taken every frame of a fight's entry and first seconds at
4:3, 16:9 and 21:9 (multisampled, `--gl egl`), no copy came back black where
the drawing buffer was not, with or without the read: the black shots were the
transition's own black frames. A browser automation's element screenshot is a
third copy path, and the black frames a gate sees there are that path's.
