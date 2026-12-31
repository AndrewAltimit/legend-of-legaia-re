# Engine knobs: picture, camera and windowing

Part of [the engine reimplementation](../engine.md): the rendering, picture and camera knobs with their defaults

The picture knobs. The two directions they default in, retail shading and clean rasterisation, are on [the knobs page](knobs.md).

| Knob | Default | Effect |
|---|---|---|
| `Renderer::set_dynamic_lighting` - enhanced lighting (`I` on both hosts, `--dynamic-lighting` / `--no-dynamic-lighting` force it; "Enhanced lighting" checkbox on the browser play page; persisted `OptionsState::enhanced_lighting`) | **on** in `play-window` + browser play page | A time-of-day mood over the baked shading, point lights at the scene's glowing props, emissive surfaces (the Genesis Tree), lit town windows at dusk and night and additive halos, from the one `legaia_render_kernels::scene_lighting` kernel on both hosts ([renderer](../renderer/enhanced-lighting.md)). Off is pixel-identical to the faithful render; replays and `retail-compare` force it off. |
| `Renderer::set_dyn_shadows` (`--no-dyn-shadows` disables for the session, `Y` on both hosts; persisted `OptionsState::light_shadows`) | on | PCF shadow maps for the enhanced-lighting point lights, on both hosts (the page's "Lamp shadows" box). Shadows only: off, the lamps still light the scene. Inert while enhanced lighting is off. |
| `OptionsState::lighting_time_of_day` (`F8` on both hosts; the launcher's Time of day row, the page's time-of-day selector) | `auto` | The mood enhanced lighting lights under: `auto` follows the scene (daylight outdoors, a dim mood for caves and dungeons), `day` / `dusk` / `night` force one. |
| `Renderer::set_occlusion_fade` (`--no-occlusion-fade` disables for the session, `F4` on both hosts; "See-through walls" checkbox on the browser play page; persisted `OptionsState::occlusion_fade`) | **on** in `play-window` + browser play page | Camera-occlusion fade: when a ray-cast visibility gate finds the character **completely** hidden, the draws standing between the lens and the character dissolve to a screen-door dither in a circle around them, above the line of their feet so the ground in front of them never fades - a partially visible character never fades. It stands down while a script record holds the player and its shot ([renderer](../renderer/occlusion-fade.md)). Presentation-only; replays force it off. |
| `OptionsState::volumetric_fog` -> `World::toggles.volumetric_fog` (`--no-volumetric-fog` disables, `F9` on both hosts; "Ground fog" checkbox on the browser play page) | **off** on every host while the look matures (the toggle persists) | Volumetric ground fog: a low drifting mist bank over the outdoor areas of the scenes that read as misty or night (never inside a door-reached room), parted by every character walking through it, with wakes that refill; it lies on the drawn ground and spills off its rims, and a battle inherits its field scene's bank as a thin, ankle-high haze ([renderer](../renderer/ground-fog.md)). The engine simulates it once per tick; off draws the frame without it. Presentation-only; replays and the retail comparison corpus force it off. |
| `Renderer::set_temporal_aa` (`Insert` on both hosts; "Temporal AA" selector on the browser play page; persisted `OptionsState::temporal_aa`, `--temporal-aa`) | off | Temporal anti-aliasing: the 3D half drawn with a per-frame sub-pixel jitter, optionally at a lower internal size (`temporal_aa_quality`, the *Upscale quality* row on both hosts), resolved against a reprojected history; `Dlss` hands the resolve to NVIDIA DLSS on a `dlss` build ([renderer-port](../renderer-port.md#temporal-anti-aliasing-and-upscaling-enhancement-not-retail)). Off draws the frame without it, pixel for pixel; `--retail` and `pin_retail` force it off, and PSX mode never runs it. Presentation-only. |
| `Renderer::set_bloom` (`F10` on both hosts; "Bloom" checkbox on the browser play page; persisted `OptionsState::bloom`) | off | The 3D frame's bright pixels - lamp halos, emissive props, lit windows, sunlit sky - bleed a soft glow, stronger under a darker enhanced-lighting mood; the HUD never blooms ([renderer-port](../renderer-port.md#bloom-enhancement-not-retail)). Off draws the frame without it, pixel for pixel; `--retail` and `pin_retail` force it off. Presentation-only. |
| `Renderer::set_post_fx` (`--spatial-aa`, `--sharpen`, `--color-grade`; the *Anti-aliasing*, *Sharpening* and *Colour grade* rows of the launcher, `F12` panel and play page; persisted `OptionsState::spatial_aa` / `sharpen` / `color_grade`) | off | Spatial post-processing of the resolved 3D frame: FXAA or SMAA 1x, AMD RCAS sharpening, a colour-grade preset; the HUD is never filtered ([renderer-port](../renderer-port.md#spatial-post-processing-enhancement-not-retail)). Off runs no pass; PSX mode and scripted captures draw without anti-aliasing; `--retail` and `pin_retail` force all three off. Presentation-only. |
| `Renderer::set_ssao` - screen-space ambient occlusion and contact shadows (`Home` on both hosts, `--no-ssao` disables for the session; the launcher's Ambient occlusion row, the play page's box; persisted `OptionsState::ssao`) | **on** on both hosts; off on Android; off in the renderer default | Contact shadows over opaque scene geometry from a depth + normal pre-pass, plus a short ray-marched shadow toward enhanced lighting's key light, with shading kept forward ([renderer-port](../renderer-port.md#screen-space-ambient-occlusion-enhancement-not-retail)). Character meshes (the player, NPCs, battle bodies) receive none but still occlude the ground. Semi-transparent prims, sprites, effects and the HUD never darken. Replays, `retail-compare` and *No enhancements* force it off. |
| `Renderer::set_display_filter` - display filter (`--display-filter off\|sharp-bilinear\|scanlines\|crt\|lcd`; the launcher's, the `F12` panel's and the play page's Display filter row; persisted `OptionsState::display_filter`) | off | The last pass over the whole presented picture, HUD and text included: sharp-bilinear blocks, scanlines, a CRT (beam, aperture grille, curvature, glow) or an LCD grid, keyed to the display's 240 lines ([renderer-port](../renderer-port.md#display-filter-enhancement-not-retail)). Captures, screenshots and the retail-compare readback stay unfiltered; `--retail` and `pin_retail` force it off. |
| `Renderer::set_texture_filter` - texture filtering (`--texture-filter nearest\|bilinear\|xbr`; the launcher's, the `F12` panel's and the play page's Texture filter row; persisted `OptionsState::texture_filter`) | nearest | How the 3D scene's VRAM-textured draws sample their CLUT-indexed pages: retail's nearest texel, a CLUT-resolved bilinear, or a per-fragment xBR that smooths staircase edges ([renderer-port](../renderer-port.md#texture-filtering-enhancement-not-retail)). Text, menus and the HUD are never filtered. Nearest is the frame without the feature, pixel for pixel; PSX mode always samples nearest; `--retail`, `pin_retail` and scripted runs pin nearest. |
| Picture preset (`legaia_engine_session::picture_preset`; the launcher's and `F12` panel's Picture row, the play page's selector) | Crisp | One switch over the six picture filters above: Crisp (all off), Smooth (temporal AA, xBR textures, 20% sharpening), Scanlines, CRT (CRT filter and CRT gamma), LCD; any other mix reads Custom. Not a stored option: it reads the filter rows back. |
| `OptionsState::view_aspect` - widescreen (`--aspect 4:3\|16:9\|16:10\|21:9\|window`, `--no-widescreen`; the launcher's, the `F12` panel's and the play page's Aspect row) | **Match window** on both hosts | Horizontal-plus: the 3D view widens about the 4:3 stage and shows more at the sides; the HUD, message windows, menus and shops follow the UI layout below ([renderer-port](../renderer-port.md#widescreen-enhancement-not-retail)). The logos, the title and the movies stand in the frame with black beside them. `pin_retail` pins 4:3, and every scripted run (retail-compare, films, captures) draws 4:3 unless `--aspect` names one. Presentation-only: world traces are identical at every aspect. |
| `OptionsState::render_scale` (`--render-scale window\|native\|2x\|3x\|4x`; the Resolution row) | Window | The internal resolution: the window's size, or `240 n` lines at the view's aspect magnified to the window. The player's machine, like the window size: `pin_retail` leaves it; PSX mode always draws its native 240 lines. |
| `OptionsState::auto_quality` (the Automatic quality row on both hosts; the play page's note also has a *Put it back* button) | **on** | Turns the heaviest effects off, for the session, where the graphics card misses the display's rate ([below](#automatic-quality)). |
| `OptionsState::low_latency` (`--low-latency auto\|on\|off`; the Low latency row) | **Auto**; Off on Android | How many finished pictures wait for the display: one shows a press a refresh sooner, two hold the frame rate under load ([below](#low-latency)). The picture is the same, so `pin_retail` leaves it. |
| `OptionsState::frame_limit` (`--frame-limit display\|120\|60`; the Frame rate limit row) | Display | The most frames a second the desktop window draws ([below](#frame-rate-limit)). The simulation keeps its ticks; `pin_retail` leaves it. |
| `OptionsState::pillarbox_cutscenes` (`--pillarbox-cutscenes`; the Pillarbox cutscenes row) | off | While a script owns the field shot, the widened view eases back to 4:3 with black bars and widens again after. |
| `OptionsState::ui_layout` - widescreen UI layout (`--ui-layout original\|wide\|wide-large`; the launcher's, the `F12` panel's and the play page's UI layout row, each with a picture of every preset) | **Wide Large**; **Auto** (touch-aware) on Android and a touch page | Places the battle HUD, the field party readout, the message windows, the pause menu and the shops in the widened frame by a data-driven preset: anchored to its edges and parted into columns (Wide) and an eighth larger where the surface has room, a safe margin in from its edges (Wide Large); `--ui-layout-file` or a pack's `assets/ui_layout.toml` replaces the rules ([renderer-port](../renderer-port/ui-layout-presets.md)). Every preset is the original at 4:3; `pin_retail` and scripted runs pin Original. |
| `OptionsState::retail_static_window` -> `StaticObjectWindow::retail_windowing` | **on** | Retail's windowed static-object list (`FUN_801D7B50`): a `.MAP` placement the sub-area window sweep owns draws only while the camera's latched region box holds it. On because it is retail, and because the props it leaves out are other rooms' scenery. Off draws every placement for the whole map ([field-locomotion](../field-locomotion.md)). |
| `OptionsState::retail_view_window` -> `World::toggles.view_window_crop` | **on**; retail window at retail framing, widened under a distance preset alone, the walk region alone under a re-aimed view | Retail's visible-tile crop: the field ground and decoration cells are drawn only inside the camera's tile window clipped to the walk region ([`field_view_window`](../../../crates/engine-scene/src/field_view_window.rs), [encounter.md](../../formats/encounter.md#the-scratchpad-window-0x1f8003e8eb)). Retail's window at retail framing (so the corpus's frames are cropped), a widened one under a distance preset alone, the walk region alone under a re-aimed view or `F3` - see [the visible-tile crop and framing](fidelity.md#the-visible-tile-crop-follows-the-framing). |
| `Renderer::set_field_ground_drop` (`field_view_window::field_ground_drop`; the play page's `u_ground_drop`) | retail's buckets at retail's vantage under PSX rasterisation, the dropped floor otherwise | Off retail's vantage (the default `Far` preset, the drag / tilt / zoom knobs, `F3`), and under the clean rasteriser at any vantage, a flat field ground cell is depth-tested as the floor eight units lower instead of in retail's ordering-table bucket, so faces buried under it stay hidden ([renderer](../renderer/field-ground.md#off-retails-vantage-the-floor-is-depth-tested-a-few-units-lower)). Not a knob; follows the framing and `set_psx_mode`. |
| `Renderer::set_psx_mode` + `set_native_resolution` (`--psx-render` / `LEGAIA_PSX_RENDER=1`; the window's `F12` *PlayStation pixel look* row; "PlayStation pixel look" checkbox on the browser play page) | off | Strict-PS1 rasterisation at the display's own 320x240, magnified nearest-neighbour - see below. |
| `Renderer::set_semi_blend` | **on** | Retail ABE semi-transparency blending. On because it *is* retail. |
| `World::toggles.battle_entry_off_axis` | **on** (off under `pin_retail` / `--retail`) | A fight's far framing orbits from the field camera's azimuth, moved out of the window where the two seat rows overlap on screen; the entry sweep and the name hold keep retail's yaw `0`, which frames the enemy party, and the prompt swings out ([battle-stage-camera](../battle-stage-camera/camera-framing.md#idle-orbit-and-resting-yaw)). Framing only. |
| `World::toggles.centre_finisher_label` | **on** (off under `pin_retail` / `--retail`) | A Super or Miracle finisher's name label is centred on its own width; retail starts it where a fixed string's width puts it ([placement](../battle-hud/placement-arts-banner.md)). |
| `CameraDistance` (`T`) / debug orbit camera (`F3`) | `Far` / off | Framing only; never feeds the simulation. Both hosts carry both knobs: the default camera on each is the engine's ([`camera_view`](../../../crates/engine-world-views/src/camera_view.rs)) - the retail zone-driven follow camera, whose pitch / yaw / `H` come from the scene's MAN section-3 camera-region record through the retail composer and ease ([`camera_zone`](../../../crates/engine-field/src/camera_zone.rs), [encounter.md](../../formats/encounter.md#man-section-3-the-camera-region-table)) - and `F3` swaps in that host's own wide vantage. |
| Follow-camera user knobs: drag orbit / drag tilt / wheel zoom (`Camera::manual_orbit` / `manual_tilt` / `manual_zoom`) | identity (retail shot) | The player steers the retail follow camera on both hosts ([`camera::follow_knobs`](../../../crates/engine-field/src/camera.rs)). **Locked while a scripted shot owns the camera** (a live timeline, or an op-`0x45` shot a helper record or a talk staged: the ending vignettes, `town0c`'s Mei meeting Noa; `World::scripted_shot_holds_camera`): gestures drop and all four knobs [ease to identity](fidelity.md#follow-settings-during-a-scripted-shot). Field-only: the overworld walk camera ignores them. Orbit feeds the movement compass. Double-click resets all three. A direct scene entry runs `Camera::reset_for_scene_entry` on both hosts. |

## Automatic quality

The desktop window steps its own picture down where the graphics card cannot keep up. The
rules are [`render-kernels::quality_ladder`](../../../crates/render-kernels/src/quality_ladder.rs),
which the browser play page runs too, in JavaScript
([browser-host](../browser-host.md#the-quality-step-down-play-quality-ladderjs)); a unit test
holds the constants of the two together. `window/auto_quality.rs` is the window's half.

- **When.** Two 4-second windows in a row whose median frame gap is a quarter over the
  display's own. A display faster than 60 Hz counts as 60, so the limit is 48 fps on either.
  A display that does not tell its rate gets the page's limit, 25 fps; a phone's never does,
  and counts as the 60 Hz the app asks for.
- **Whose time.** The renderer counts how long a frame waited in the swapchain's acquire and
  present. What is left is the window's own work; where that is half the gap, the processor is
  short and nothing steps.
- **What, in order.** Ambient occlusion off, the picture drawn with 720 lines, with 480, lamp
  shadows off. A rung that would change nothing is skipped.
- **When not.** Under `--retail` or *No enhancements*, PSX mode, a scripted run or a profiled
  one, no rung steps. A load, a movie, the open settings page, a window that is not in front
  and pipelines still being built restart the count.
- **The player's options.** A rung is window state over the option, which is never written.
  Changing a held option makes it the player's for the session. Turning the row off puts
  everything back.

`LEGAIA_DIAG_SLOW_CARD=<ms>` makes every present wait that much longer and lets the ladder act
on a scripted run, so its steps can be captured on a fast card.

## Low latency

With one finished picture queued ahead of the display, a press is shown one refresh sooner
than with two. The processor and the graphics card then no longer work on two frames at the
same time, so a frame misses its refresh when their times together are longer than one.
*On* queues one and *Off* two. *Auto* decides by `FrameQueue`
([`window/low_latency.rs`](../../../crates/engine-shell/src/window/low_latency.rs)):

- **What it reads.** The time from a frame's start until the graphics card is done with it,
  and the gap to the frame before. The first is read by waiting for the graphics card ahead
  of the wait for the display's next picture. With one picture queued that costs nothing,
  because the display's wait ends later.
- **To one.** It starts with two and measures twelve single frames, one every 125 ms. If all
  but two take at most 60% of a refresh, it queues one.
- **Back to two.** When a quarter of the frames in half a second or more take over 70% of a
  refresh, or when four frames of the last second (4% on a fast display) come late.
- **The next try.** A minute later, and after every return twice as long, up to 32 minutes.
  It measures twelve frames again first. A changed setting or a step of *Automatic quality*
  ends the wait. One picture that held for ten minutes resets the wait.
- **What does not count.** Loads, movies, the open settings page, a paused or minimised
  window, pipelines still being built, a gap over 250 ms, and the first 250 ms after any of
  these, a resize or a change.
- **Beside Automatic quality.** *Auto* reacts within about a second and *Automatic quality*
  after eight, and a change restarts the count of *Automatic quality*. A frame rate that two
  pictures hold therefore never lowers the picture.

A display that does not tell its rate, a scripted run and a profiled one keep two pictures. The
change configures the surface anew when the next picture is asked for, and waits until no
pipeline is being built. Drivers that insist on more pictures give more, whichever is chosen.
Android defaults to *Off*: its display system holds a picture of its own, and one queued picture
has not been measured there.
[Input delay](../../tooling/frame-bench.md#input-delay) has the measuring script.

## Frame rate limit

The window's frame pacing
([`window/frame_pace.rs`](../../../crates/engine-shell/src/window/frame_pace.rs)) holds the
loop to the display's rate where presenting does not wait, and to the limit where that is
lower. It waits after a frame is presented and before the next frame reads the controllers, so
the wait is not part of the time between a press and its picture. A limit at or above the
display's rate is the display's rate. On a phone only a chosen limit acts, because the system paces its windows.
