# Battle HUD: message and intro banners

Part of [the battle HUD and screen chrome](../battle-hud.md): the full-width message banner, the bottom message bar and the intro enemy-name banner.

## The full-width message banner

Every battle message at the top of the screen is drawn in one framed banner, a class-0 window, packet-pinned mid-fight (`rim_elm_gimard_seru_capture_after`, `noa_levelup_banner`).

| Property | Value |
|---|---|
| content pen | `(16, 12)` |
| frame | origin `(8, 4)`, 28 tall (interior 20), spanning `(8, 4)..(304, 32)` |
| border | left / right columns 4 wide; top / bottom edges tile 24 wide from `x = 12`, last tile clipped |
| content box | fixed `280 x 12` - **not** measured from the message |
| raising records | `0x45..=0x4B`, `0x59`, `0x65`, `0x66`, frame style `3`, seat `(16, 14)` |

The class-0 law is the content box grown by 4 on each side for the interior
(`w + 8`) and by 4 more for the border, so the right column starts at
`pen.x + w + 4`.

**Fill.** The frame has a blue marbled fill. Ahead of the border sprites the display list carries a run of opaque gouraud textured quads (`POLY_GT4`, code `0x3C`) covering the whole frame rect. The texture is the 32x32 patch widget record `3` carries as its own rect, texels `(128, 0)` on CLUT `(32, 511)`, tiled in 32-pixel columns from the frame origin with the last one clipped (eight full columns and an 8-wide one for the 296-wide frame). Texels are 1:1 with pixels, and the vertex grey is `0x40` along the top edge and `0x88` along the bottom.

The emitter is `FUN_8002BDC4`, which the layout dispatcher calls for every class-0 node (`jal` at `0x8002D7E8`). It steps columns by the record's `w` and bands by its `h`, restarts the texture at each band, and ramps the grey `0x900 / height` per band. A taller frame, such as the 58-tall window under the same `noa_levelup_banner` frame, is therefore two bands, `0x40 -> 0x67` and `0x67 -> 0x88`.

**Plaque under the banner.** The same frames hold the actor-name plaque off screen: a gold plate run at `(8, -30)` with a 27-pixel interior (cap, one 16-wide body tile, one clipped to 11) and `Vahn` on the pen at `(16, -26)`, which is record 68's off-screen seat `(16, -24)` through the pen and bias law.

**Port.** [`engine-ui::battle_hud_chrome`](../../../crates/engine-ui/src/battle_hud_chrome.rs) carries the geometry: `banner_frame` / `banner_interior`, the fixed `BANNER_BOX_W`, the tiled-edge emit, and the fill `class0_fill_draws_at`, which draws a one-band frame from the gradient-baked interior tile and a taller one as tinted rows of the raw tile. The HUD builder draws it in place of the plaque. A multi-line message grows the interior by the 14-px text pitch per extra row, and nothing else moves.

It carries the port's two battle messages, level-up and Seru-capture. The port raises both a mode-tick after the fight has returned to the field, where retail raises them on the battle result screen, so the widget is not gated on battle mode.

**Glide.** Records `0x59`, `0x65` and `0x66` are raised and unloaded through the spawner `FUN_801D8DE8` like every other element, so each raise and unload is a tracked glide (`FUN_801DB7B0`, stepped by `FUN_801D9BBC`). The raise spawns the line at seat A `(16, -24)` and moves it down to seat B `(16, 14)` over sixteen frames. The unload moves it back up, and the line is removed when it arrives. The plaque stays drawn under the frame until the frame reaches its row; a recording of Viguro's magic-level line holds `Vahn` below the half-lowered frame. The port keeps the glide on `BattleMessageBanner::glide` and steps it with the other plates, so it holds the menu SM's pass gate as they do.

## The bottom message bar (record `0x5B`)

The steal captions ("Stole the ...", a thief's loot handed back) appear at the bottom of the screen, in the active-actor bar's place. They are a framed window like the banner above, not a plate run like the bar. Placement record 91 ships seats `(16, 236)` / `(16, 194)` and content box `288 x 12`, as the bar's record 7 does, but node kind `13` against the bar's `0`, and frame style `0x44` against the bar's `0x2B`. Style `0x44` is widget record `0x44`, byte-identical to the banner's record `3`.

`player_steal_skeleton_banner` shows the result: the blue marble fill inside
the gold border over `(8, 184)..(312, 212)`, the pen `(16, 192)` inflated by
the class-0 frame's 8 pixels, with the caption on the pen. Port:
`BattleHudFrame::message_bar` draws `class0_frame_draws_at` on the bar's name
pen; while it is up the readout bar does not draw.

**Raise.** `FUN_801D8DE8(0x5B, 0)` spawns the bar at seat A and registers a glide record to seat B like any mode-`0` raise. The record `zeto_call_wave_mid_cast` holds reads start `(16, 234)`, target `(16, 192)`, total `16`, elapsed `11`. Its older ordering table draws the frame's top edge at `y = 208` (elapsed `7`, a step-`4` pass) and the displayed frame at `y = 219` (elapsed `3`). Glare's raise is a mode-`0` call like the rest (`clear a1` at `0x801F7160` / `0x801F7178`, `jal 0x801D8DE8` at `0x801F7188`), and so are the melee steal's two raises (`jal 0x801D8DE8` / `move a1,zero` at `0x8004B37C` and `0x8004B628`) and Fatal Decision's prompt and outcome lines.

Port: `BattleState::message_bar_glide`, stepped with the action plates' glides, read by `battle_hud::battle_message_bar_dy` into `BattleHudFrame::message_bar_dy`, and started by a cast module's raise (`World::raise_module_message_bar`).

**Removal.** A mode-`1` call sends the bar back down. Fatal Decision's arm 6 calls the spawner with `a1 = 1` as the wheel is stopped (`0x801F7708`): mode bit 0 set spawns the element at seat B and glides it to seat A (`0x801D935C..0x801D93D8`), so the bar sinks with its line still on it and the readout shows again as the frame clears the plate. Seat A's row `234` puts the frame's top edge at `226`, under the battle display's last row (`224`), so a landed bar is out of view and the port retires it there. A recording of Shade's cast holds the bar eight rows down two vsyncs after the stop and gone by the twelfth. Port: `LogLaunch::inbound` on `BattleState::message_bar_glide`, read by `battle_message_bar_dy`. Grade `disassembly` + `capture`.

A module's bar leaves the same way at the end of the action. Glare stores the element into `ctx[+0x18]` behind its raise (`sb v0,0x18(v1)` at `0x801F719C`), and that byte is the one the Done band's teardown unloads first (`lbu v0,0x7(s5)` / `jal 0x801D8DE8` / `li a1,0x1` at `0x801E6178..0x801E618C`), on the pass the band's countdown first reads under `0xC`. A film of Nurga's Glare holds the frame's top edge at row `194` through that pass and at `199` on the next. The readout bar the store displaced gets no closing glide; the list wipe ahead of the unload takes it.

Every raise of the bar that leaves it up makes the same store behind its spawner call. In the cast modules they are `0x801F7DF4` (PROT 0907), `0x801F87D0` (0916), `0x801F7B08` (0941's Steal, through its saved `ctx + 0x11`), `0x801F7E98` (0942 and 0943), `0x801F6D20` (0945), `0x801F6CEC` (0946), `0x801F6DF8` (0953), `0x801F8300` and `0x801F838C` (0954's two outcome lines), each of 0955's seven raises and `0x801F7050` (0956).
The melee steal's two raises store it at `0x8004B38C` and `0x8004B638`. The one raise with no store is Fatal Decision's stop prompt (`0x801F7598`), which its own arm 6 sends back down.

Port: `World::store_message_bar_element` makes the store for every raiser. It is made from inside the action step, so `World::step_battle` carries it over the context's write-back, and `World::note_action_plate_raise` starts the bar's mode-`1` glide when the teardown names element `0x5B`.

**Overlap with the plates.** The frame covers the readout bar and the target plaque row by row as it rises: each keeps the rows above the frame's top edge until the frame has passed them. The bar is queued behind the readout on the same seat, and films of Glare and Melt Spray hold the victim's readout through the first half of the glide, the frame's top edge rising under it. The hosts draw every glyph over every sprite, so the builder cuts the hidden rows out of both (`cut_draws_under`). The readout's numbers are on the text layer, so the builder drops the readout once the frame's top reaches the plate's bottom row (`battle_hud_draws_for`). Grade `capture`.

The target plaque's sprites are linked ahead of the bar's in the same capture's ordering table, so a bar risen over the plaque hides it and a bar still rising from below leaves it in view. The port's plaque name is on the text layer, which draws over every sprite, so the builder drops the plaque once the bar's frame top reaches the plaque's top.

**Cast modules' lines.** Cast modules raise the bar with text of their own. Sites across the band store a pointer into the module image at `0x800774AC` and call `FUN_801D8DE8(0x5B, 0)`. Among them are Call Wave's "Expect a powerful attack on the next turn!" (`0x801F7EF4`, PROT 0946 arm 0, `0x801F6CAC..0x801F6CE0`), Power Up's "Agility increased!", 0945's "All status increased.", Xain's "Xain is saving up his strength." and the PROT 0955 cell's outcome lines.

The [presentation decode](../cast-module/port-presentation.md) reads each as a `HudElement` site with the line's VA and the phase the code after the call stores, and the engine raises the bar on the pass that leaves the arm that way (Big Wave leaves Call Wave's arm 0 for arm 4 without the raise). The decode does not raise a site whose exit does not fold (PROT 0953's charge branch, the 0955 cell's conditional outcomes), or a line empty in the image (a buffer the module composes at run time).

Two of those buffers are composed by hand in the port, Nighto's and Aluru's result lines: the victim's name followed by the module's tail ("... has been annihilated.", "... is confused.", or Nighto's "No effect." alone). Aluru's appears only on a kill, on its last arm, and is the window a retail Done band shows under the magic-level banner. Nighto's appears on its arm 13 for every outcome. Where each is composed and raised: [cast-module.md](../cast-module/notes-directors.md#instant-kills-records-and-result-lines). The caption carries its subject's slot rather than the name (`StealCaption::subject`), and `battle_message_bar` prints the name the plaques print, twin letter included, ahead of the tail. Both hosts draw it through `engine-screens`, like every other bar line.

Glare (PROT 0940, body `0x801F69F8`) raises the same element with its own
line: the module image's `0xC1 k` " has turned to stone." for the petrified
party seat's character (`0x801F85E8` / `0x801F8600` / `0x801F8618`, picked
on `0x8007BD10[seat]` at `0x801F70F0..0x801F7170`), or "Nothing happened."
(`0x801F8630`) for a failed roll, a guarded seat or a monster seat, pointed
into record `0x5B`'s content word `0x800774AC` before
`FUN_801D8DE8(0x5B, 0)`. Port: `World::raise_glare_caption`, on the steal
caption's seat (`zora_glare_petrify_post`).

## The battle-intro enemy-name banner

The banner that names the enemies while a battle opens is drawn by its own routine and is not a placement record. `FUN_801D9D3C`, the flow-`0x0A` composer, is referenced by a single `jal` at `0x801D0DFC` (sweep `scripts/ghidra-analysis/find-address-word-refs.py`). It lays its labels out itself and passes each to `FUN_8003541C` with **immediate** geometry. It reads no field of the placement table, and writes only record 67's `+0x14` string pointer.

| `FUN_8003541C` argument | Intro name label | Formation line |
|---|---|---|
| id | group index `0..=3` | `4` |
| node kind (`a1`) | `0` | `0` |
| pen | `(laid-out x, 48)` | `(16, 12)` |
| box | measured width x `12` | `288` x `12` |
| frame style (eighth argument) | `3` | `3` |

Frame style `3` is widget record `3` - class 0, tile-set 0, sub-palette 2 - so
the intro wears [the message banner](#the-full-width-message-banner)'s frame. An
ordering-table walk of a live intro frame
([`widget-draw-sweep.py`](../../../scripts/mednafen/widget-draw-sweep.py)) shows,
per label: a 4x4 corner pair from texels `(160, 0)` and `(188, 0)`, 24-wide top
and bottom edges from `origin + 4` with the last tile clipped, 4x20 side
columns, every piece on CLUT `(32, 511)`, over the same marbled fill (three
`POLY_GT4` columns for `Moldy Worm`, `(78, 40)` 32 / 32 / 18 wide). Frame
origin is the pen less `(8, 8)` and the right column lands at
`pen.x + width + 4`: `Moldy Worm` on pen `(86, 48)` 66 wide frames `(78, 40)` to
`(159, 67)` with its top edge tiled at x `82` / `106` / `130` and clipped to 2
pixels at `154`. The labels are white glyphs on that fill. None of the border
tiles matches a widget record's own rect, because a class-0 frame's eight quads
come from the tile-set pool at `0x80073A00`.

**Labels.** There is one label per monster group. The composer walks the four monster-slot ids at `0x8007BD0C` and runs consecutive equal ids together. The first member of a run copies the actor's display name (`actor+0x1BC`). The second drops that name's trailing per-instance letter and appends the rodata string `* 2` (`strlen` / `sb zero` / `strcat` at `0x801D9E34..0x801D9E60`), and each further member increments the appended digit. Three `Killer Bee` actors therefore read `Killer Bee * 3`, where the plaque in the same capture reads `Killer Bee B`.

**Position.** A group's label is centred on its members' average battle world X, `actor+0x34` (`lhu a0,0x34(v0)` at `0x801D9E00` / `0x801D9ED4`): `x = 0xA0 + (avg >> 3) - width / 2`. A relaxation pass then walks every pair, splits an overlap evenly once the gap between two labels falls under 20 pixels, clamps each label to `6 <= x <= 0x13A - width`, and repeats until a whole pass moves nothing.

**A badged name wears its badge.** The label is the group's display name
`+0x1BC` copied into the composer's buffer at `ctx + 0x29 + group * 0x20`
(`jal 0x8003CA78` at `0x801D9DF0`), caret escape and all, and the width
`FUN_80035F04` measures (`0x801D9F7C`) covers the escape and its trailing
space. So an escaped name prints its
[element badge](widget-table.md#the-element-badges-and-their-per-badge-palette) at the pen
and the name `20 + 5` right of it, and the seat law centres the wider label:
retail footage of a Gimard opening shows the fire badge in front of the name,
and a Karisto opening on `Moldy Worm` and `Grude`, neither escaped, shows
none. The commit log's target column is the same string: the commit arm copies
record `0x29`'s string pointer and width into it (`FUN_801D5718`, `+0x14` and
`+0x06`), so a badged target wears its badge there too. So does a composed
message-bar line whose subject is an escaped monster (Nighto's "... has been
annihilated."), since the module copies the name with `FUN_8003CA78`.

**No slide.** The intro labels are spawned at their final seat; this path calls
neither `FUN_801D8DE8` nor the glide `FUN_801DB7B0`. The round HUD that
replaces the banner is spawned from records 68 and 7 at their disc seats and
glides over sixteen frames.

**Lifetime is the intro timer.** The labels live from the `0x0A` edge to the
`0x0B` expiry, where `FUN_800355F0` destroys every text actor in one sweep, so
the banner's span is `ctx[+0x6D6]` - `0x5A` frames, or `0x78` when
`ctx[+0x290]` is set.

**The ids collide with the command chips.** Placement records `0..=5` carry
element ids `0x03` / `0x04`, the same values the intro hands out, and
`FUN_8003541C` *reuses* a node whose id already exists. Nothing overlaps only
because the expiry sweep empties the list before the round prompt builds
`Begin` / `Run` at the `0x14` edge.

**The formation line is record 67's content without record 67.** The
`ctx[+0x290]` arm at `0x801DA234` stores the chosen line into record 67's
`+0x14` and then draws it with immediates that reproduce that record - pen
`(16, 12)`, `288` wide, style `3` - under id `4`. Record 67 itself is opened
afterwards by the post-intro sub-draw, which re-raises the same string under
id `0x2B`, the record's `+0x01`. See
[the formation banner](../battle-command-flow.md#the-formation-banner).

**Evolved Cort opens with no banner.** The `0x0A` arm compares monster-slot 0's
id (`0x8007BD0C`) against `0xB5` and on a match skips the composer
(`li v0,0xb5` / `beq` at `0x801D0DF0`), arming the same `0x5A` timer but
setting `ctx[+0x06] = 0x0C` instead of `0x0B`. `0x0C` is a value the
[state chain](../battle-command-flow.md#the-state-chain)'s `beq` ladder has no arm
for, so the menu SM idles on it. Driving `cort_evolved_pre_battle` forward
shows flow `0x0A` at the intro edge, then flow `0x0C` with the timer at 90 and
the text-actor list empty. What carries the fight from there is
[the boss stage module's baton](../battle-command-flow.md#flow-0x0c-is-the-boss-stage-modules-baton).

**Capture.** `scripts/pcsx-redux/autorun_battle_intro_banner.lua` breakpoints
`FUN_8003541C` and `FUN_800355F0` and walks the live text-actor list
(`gp[+0x148] = 0x8007B460`) every vsync. No catalogued save state sits at flow
`0x0A` or `0x0B`, so both pins are live runs:

| Run | Spawns | Hold | Teardown |
|---|---|---|---|
| `rim_elm_queen_bee_battle` (ambush, `ctx[+0x290] = 1`) | `Queen Bee` `(176, 48)` 55 wide and `Killer Bee * 3` `(78, 48)` 79 wide from `$ra = 0x801DA220`; `Ambushed!` `(16, 12)` 288 wide from `0x801DA31C` | 120 frames | `$ra = 0x801D0E84` |
| `karisto_sol_pre_encounter` into a random encounter (`ctx[+0x290] = 0`) | `Moldy Worm` `(86, 48)` 66 wide, `Acid Slime` `(171, 48)` 59 wide, both from `0x801DA220`; no id-`4` line | 90 frames | `$ra = 0x801D0EBC` |

Every spawn is node kind 0, style 3. After the second run's teardown the round
prompt builds `Begin` / `Run` on ids `3` and `4`.

**Port.** `engine-battle-hud::battle_intro_names` builds the labels (the
grouping and run suffix of `target_picker::enemy_menu_rows`, the layout of
`target_picker::layout_enemy_menu_rows`), measured with the host's
`legaia-font` and reading `+0x34` off the live actor position, with the
group's badge (`MonsterDef::plaque_badge`) in front of the name and in the
measured width (`battle_hud::INTRO_BADGE_LEAD`). The commit log carries the
target's badge as `CommitLogRow::target_badge`, the message bar its subject's
as `battle_hud::battle_message_bar_badge`.
`engine-core::world::battle::intro_names` owns the `ctx[+0x6D6]` timer, armed
beside the formation banner and drained by the frame step. `engine-ui`'s HUD
builder draws each label on the class-0 frame
(`battle_hud_chrome::class0_frame_draws_at`, fill included) at `(x, 48)`. Both
hosts pass the labels through `BattleHudFrame::intro_names`, and the builder
drops them once any command surface past the round prompt is open.

Two port differences: the engine does not hold the round prompt back for the
span, so the prompt opens with the labels still up; and the engine's monster
names carry no instance letter, so the port gives each member of a seated
duplicate group one (`A`, `B`, ...) before the composer runs.

The first difference stops at the round's hand-off. Retail's `0x0B` leaves
only on the pass its timer expires (`bgtz` at `0x801D0E58`), to `0x14` or -
when `ctx[+0x290]` reads `1` - straight to the execute arm `0xFE`, and sweeps
the text actors on that pass (`jal 0x800355F0` at `0x801D0E7C` /
`0x801D0EB4`), so no prompt or action ever runs under the names. The port holds
the first round start on the same span (`BattleState::battle_open_held`,
[the open's timeline](../battle-command-flow.md#the-opens-timeline)).

<a id="the-battle-item-window-0x3c---packet-pinned"></a>
