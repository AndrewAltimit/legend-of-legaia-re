# Host drift: tiers 1 to 6

Part of [host drift](../host-drift.md): reachability, paired constants, simulation pairs, trait overrides, input tables and diagnostics.

<a id="tier-1---reachability-does-a-screen-reach-both-hosts"></a>

## Tier 1 - reachability

[`scripts/ci/check-ui-host-drift.py`](../../../scripts/ci/check-ui-host-drift.py).

The list of screens is derived from the code. Every `pub fn` in
[`crates/engine-ui`](../../../crates/engine-ui/README.md) whose return type mentions one of the
crate's draw-record types builds one screen's geometry, and a host has that screen when its
shipped source reaches the builder.

### Record types on the surface

`TextDraw` / `SpriteDraw` are the final records that a renderer consumes. `HudDraw`, `HudQuad`,
`DigitCell`, `BarFrame` and `ComparePanelField` are intermediate: a resolved screen that still
needs an atlas or font from the host. Both kinds count. A builder that takes draw records and
returns them only transforms a draw list, and is excluded.

<a id="reachability-is-transitive-over-every-fn"></a>

### How reachability is computed

Builders often call each other through methods or function pointers:
`FishingBanners::service_frame` takes the four banner builders as function pointers, and
`HudDraw::resolve_bar` reaches `bar_frame` / `power_bar_frame`. The graph therefore covers every
`fn` that the crate defines, since a graph of builders alone would report six connected builders
as unused. Functions that are not builders are graph nodes only.

| Reached from | Result |
|---|---|
| both hosts | ok |
| native only | `DRIFT` (fails) |
| web only | informational |
| neither | `ORPHAN` (fails) |

<a id="a-shared-composer-counts-for-the-hosts-that-call-it"></a>

### Shared composers

Some builders have no call site in a host. The shop screens' only caller, for example, is
[`crates/engine-screens`](../../../crates/engine-screens/README.md), which both hosts share. The
gate's `SHARED_COMPOSERS` table names each such crate with its entry points: `shop_overlay_frame`,
the battle screens' `battle_hud_frame_draws` / `battle_sprite_layer`, the pause menu's
`field_menu_root_draws` / `field_menu_sub_draws`, and those of the battle text list, the dialog
box, the field party HUD and the save-select screen. A builder named in the crate's source counts
for each host that calls an entry point, so a host that stops calling one is reported as `DRIFT`
for every builder behind it.

Every orphan is printed by name, waived or not, because a count alone does not show that a builder
has just lost its last caller.

Waivers are in
[`scripts/ci/ui-host-drift-waivers.toml`](../../../scripts/ci/ui-host-drift-waivers.toml). A
waiver fails if its builder was deleted, is now connected on both hosts, or is in the wrong
bucket. See ["What a waiver may say"](js-gates.md#what-a-waiver-may-say).

<a id="what-tier-1-does-not-prove"></a>

### Limits of tier 1

The tier asks whether a host's source names a builder. It does not check what the host passes,
whether the call is reached at runtime, or whether the two hosts render the result in the same
way. Both browser pages count as one web host, because they ship in one cdylib and the minigames
page has a different set of screens; separating them would report about eighty differences that
are intended.

<a id="the-tiers-denominator-is-engine-ui-and-a-screen-can-live-outside-it"></a>

### Screens outside `engine-ui`

Tier 1 lists only `engine-ui` draw builders. A screen whose content comes from an `engine-core` or
`engine-vm` function is not in the list, so a panel that only one host draws is not reported. Two
shop windows were missed in this way, because their functions return text positions and not a draw
list:

| Window | Function | Was missing natively |
|---|---|---|
| 35, buy quantity | `FUN_801D5510`; port `buy_quantity_draws_for`, called from `engine-screens::shop`, so tier 1 now sees it | the held count, unit price and running total |
| 39, sell-list item detail | `FUN_801D5AE8`; port `engine-menus::shop::shop_sell_detail_panel` | the name, description, price and accessory-passive lines of the selected row |

Both hosts draw both windows. Window 39 also needed more data: its passive lines go through
`shop::item_passive_index`, which for equipment needs the equip record's `+5` byte.
`DiscEquipEntry::passive_index` and `DiscEquipInfo::row_passive_index` keep that byte beside `+6`
/ `+7`.

To look for others, list the public functions in `engine-core` / `engine-vm` that return screen
content and that only one host's sources name; window 39 appears in that list. Most of the results
are correct, because the minigame pages and the native minigame screens are different sets of
screens, so each one has to be read.

<a id="tier-2---paired-constants-do-paired-values-agree"></a>

## Tier 2 - paired constants

`CONSTANT_PAIRS` in
[`rows/constant_pairs.py`](../../../scripts/ci/ui_host_drift/rows/constant_pairs.py). Each row
names a constant on each host that both pass to the same shared function: an `engine-ui` builder
for the screen rows, `swap_bgm` for the BGM transition row. The two initialisers must normalise to
one token stream. Formatting, comments and import aliases are ignored; a changed digit, a dropped
row and a reordered table all count as differences. Control tests check both directions.

The tier shows that the two constants have equal values and that neither was renamed. It does not
check how either host uses them, or any literal without a row. For example, the shop pen pair
stayed equal while one host put the builders' stage-placed rows into a surface-pixel list and the
other scaled them. That is a question for tier 3 (the `build_hud` / `play_overlay_draws_json`
row).

<a id="a-deleted-pair-is-not-always-lost-coverage"></a>

### Deleted pairs

It is better for a value to exist once, in a crate that both hosts use, than to have a pair. When
that happens, the row is removed from `CONSTANT_PAIRS`. The pinned menu window-descriptor rect
table and the near-fullscreen sub-screen rect are now single constants in `engine-ui::pause_menu`.

The checker only reports that a named constant is gone. Before restoring a pair, look at where the
constant went: a shared constant needs no pair, and a duplicated one needs its row back. Leave a
comment where the row was.

<a id="tier-3---simulation-do-both-hosts-feed-the-same-kernel"></a>

## Tier 3 - simulation

`SIM_PAIRS` in [`rows/sim_pairs.py`](../../../scripts/ci/ui_host_drift/rows/sim_pairs.py). Each
row names a feature and, per host, the place where that host passes a model to a shared function.
There are three kinds of check:

| mode | assertion |
|---|---|
| `symbols_all` | each named symbol appears in both bodies |
| `symbols_same` | each named symbol appears in both, or in neither |
| `pattern_same` | the *set* of regex captures is equal across the two |

`pattern_same` only requires that the two sites agree, so it keeps working when the correct set
changes.

A row may have `blocked_on`, for a known divergence that is being fixed elsewhere. Such
a row reports without failing while the sites differ, and fails once they agree, so that
the marker is removed.

The tier shows that the two sites mention, or omit, the same functions. It does not show that the
arguments are equal, that the calls run in the same order, or that either site is reached at
runtime.

### Rows on the surface today

| feature | assertion |
|---|---|
| Muscle Dome damage | `pattern_same` over the `resolve_turn*` family each host names. |
| save-select model | `symbols_all` on the session's `card_port_rack` at both pause menus' Load / Save sub-session build. |
| live-loop arming | `symbols_all` on the shared `World::arm_live_loop`. |
| pause-menu press | `symbols_all` on `press_field_menu` at every host's press site. |
| pause-menu open with no press | `symbols_all` on `open_field_menu` (the title's Continue / Options rows). |
| pause-menu edge | `symbols_all` on `BootSession::pause_menu_edge` across the window's `tick_boot_ui` and the page's `play_menu_input`: the menu's edge word, including the cursor auto-repeat. |
| party wipe | `symbols_all` on `GameOverOutcome::ReturnToTitle` across the two routing sites. |
| title card | `symbols_all` on `FrontEndStep` + `AttractStart` + `AttractEnded` + `Picked` across the native boot UI and the page's `boot_title_step`: the session's front end steps the title, and the host acts on the step. |
| logos to title | `symbols_all` on `FrontEndStep` + `TitleOpened` across the native boot UI and the page's `boot_logos_step`: both take the seat's `boot_handoff` through the front end. |
| title Continue | `symbols_all` on `ContinueScreen` (the open) and on `ContinueStep` + `blip` + `Loaded` + `BackedOut` (the frame) across the native boot UI and the page's `open_boot_continue` / `boot_continue_step`. |
| dev-menu tick | `symbols_all` on `retail_packed` + `commit_equip_row` + the records-page toggle. |
| dev-records model | `symbols_all` on `record_counters` + `records_screen` across the two model builders. |
| play clock | `symbols_same` on `advance_play_time` across the two menu draw sites. |
| walk-ground render surface | `symbols_all` on `field_ground::render_positions` (the sink) and `render_indices` (the winding) across the native mesh builder and the play page's ground exports. |
| CD-XA staging | `symbols_all` on `xa_banks::install_shout_file` / `install_clip_file` across the native boot's two bank readers and the play page's `play_xa_install`. |
| placed-object live model | `symbols_all` on `field_env::live_placed_model` + `object_draw_turn_matrices` + `object_draw_displacements` across the native redraw and the play page's `field_placement_live_models`. |
| light-source rows | `symbols_all` on `field_lit_mesh` + `field_light` across the native `rebuild_field_lit_meshes` and the play page's `field_mesh_posed_lit`; `symbols_same` on `scene_color_grade` / `frame_grade` across the two mesh builds, so neither makes its lit rows depend on the grade. |
| visible-tile crop | `symbols_all` on `field_view_window::field_view_cells` + `framing_is_retail` (whether a frame crops), `terrain_draw_visible` (the terrain list) and `field_ground::crop_indices` (the ground) across the native redraw / ground re-upload and the play page's crop exports. |
| dance-hall placement composition | `symbols_all` on `EnvDraw::place_point` across the native venue upload (`build_dance_venue_gpu`) and the browser bake (`DanceEnv::append_draw`). |
| Muscle Dome surface cadence | `symbols_all` on `MuscleDomeSurface::frame_at` + `sim_ticks` across the native `refresh_muscle_dome_gpu` and the play page's `play_mg_muscle_scene_frame`. |

Four of these rows cover a difference in the model that tier 1 could not see:

#### Pause-menu open

Retail enables the root list's last two rows from two values of the scene (the op-`0x49` entry
context and the MAN header's save-allow bit) and suspends field dispatch while the menu is open. A
host that opens the menu without reading them into a `FieldMenuGate` draws every row as available,
and the player can save in a scene whose header forbids it (see
[`save-screen.md`](../../subsystems/save-screen.md)). Both hosts called the same builder, so tier
1 passed.

#### Menu-open precondition

Every host that opens the menu on Start must ask `World::field_menu_open_allowed`. It tests the
scene mode and the locomotion controller's engaged bit, so Start does nothing while the player is talking (see
[`field-menu/pause-and-status.md`](../../subsystems/field-menu/pause-and-status.md#the-menu-does-not-open-at-all-while-a-dialogue-is-up)).
A test written in the host is easily wrong: the port splits retail's one locomotion mode into
`Field` and `WorldMap`, so a host that tests `mode == Field` has no pause menu on the overworld.

#### Party wipe

The row pairs the routing sites and not the draw sites, because retail's wipe has a
single exit. A host that offered the player a choice here would add a destination that
retail does not have.

#### Play clock

The H:MM:SS box reads `World::clock.play_time_seconds`, which moves only in
`BootSession::claim_tick`, one count per claimed tick. A frame count used at the draw site would
look the same on screen, but the save writes the world's counter, so the saved play time would
stay at the value that was loaded.

## Tier 4 - trait-override symmetry

[`scripts/ci/check-trait-override-symmetry.py`](../../../scripts/ci/check-trait-override-symmetry.py),
with waivers in
[`scripts/ci/trait-override-waivers.toml`](../../../scripts/ci/trait-override-waivers.toml).

`engine-core` defines host behaviour through traits, and several give every method a default body,
such as `BgmDirector` in `crates/engine-scene-host/src/scene_host.rs`. This lets a test stub
implement the trait with an empty block. It also means that a host that does not implement
`start_owned_vab` loses every global-pool track, which is all the real music, without a compile
error.

The rule is that for every `engine-core` trait with default bodies that more than one host
implements, the set of overridden methods must match. It reads syntax only. Every pair of
implementers is compared, including two in the same host. This comparison found the
missing owned-VAB hooks of the `audio-trace` parity oracle.

The tier shows that a hook overridden by one implementer is overridden by all. It does not show
that the overrides do the same thing. A hook that every host leaves at its default is a question
for the [port catalog](../port-catalog.md).

<a id="tier-5---input-does-any-page-carry-its-own-keyboard-table"></a>

## Tier 5 - input

`check_page_key_tables` in [`tiers/page_keys.py`](../../../scripts/ci/ui_host_drift/tiers/page_keys.py).

The three hosts share one keyboard layout, which the engine serves through `pad_bindings_json`
([`legaia_engine_system::input::Mapping::web_default`](../../../crates/engine-system/src/input.rs)),
so no page should contain its own. A page's own table usually looks like a `switch` on `e.key`, or
an object literal indexed by `e.key.toLowerCase()`. The minigames page had one that bound `A` /
`S` / `D` to three face buttons, while the engine binds them to Left / Down / Right, and its
labels said so. A rebind reached neither.

The rules apply to pages that drive the pad, which are `site/` files that reach an engine input
entry point (`main.js` closing a dialog on Escape is not one):

- `KeyboardEvent.key` may not be read. It gives the character, which depends on the layout, while
  the engine's table is keyed by `code`.
- `KeyboardEvent.code` may be compared to a literal only for a key that the PSX pad has no button
  for (`NON_PAD_CODES` in the gate), such as Escape.
- A set may not be tested for a code that can be bound, as in `held.has('Enter')` or
  `pulse.includes('Space')`. The gate parses these codes from `KEY_NAME_DOM_CODES` in the engine.

As an example of the third rule, the play page tested `p.has('Enter')` to open the pause menu, so
a rebind of Start to Space worked everywhere except there.

The fix is to resolve the code through `legaiaPadButtonOf` and dispatch on the pad button, and to
print key labels through `legaiaPadKeysFor`, so a rebind changes the labels too. Both are in
[`site/js/pad-bindings.js`](../../../site/js/pad-bindings.js), the only place where a page takes
the engine's table.

Two more rules cover controllers, whose layout looks like an array of PSX button names indexed by
`Gamepad.buttons[i]`. (The play page had one while the native window read no controller at all.)

- An array literal of four or more quoted PSX button names is a controller table. The table
  belongs to the engine
  ([`legaia_engine_system::gamepad::GamepadMapping`](../../../crates/engine-system/src/gamepad.rs),
  the rebindable `[gamepad]` half of the binding table). A page passes each pad's button values
  and axes to `gamepad_read` and the names it answers to `gamepad_fold`. A bundle without them uses
  the fixed default `gamepad_layout_json`.
- `navigator.getGamepads` is read only by `site/js/pad-bindings.js`
  (`GAMEPAD_ADOPTER`); every page reads controllers through its
  `legaiaPollGamepad` (a key-set host) or `legaiaGamepadEdges` (a page whose
  controls are named buttons), which share the focus-loss reset.

This tier has no waiver file. A waiver has to name something that is missing, and here the table,
its export and the helper all exist.

<a id="tier-6---diagnostics-is-a-debug-draw-off-on-both-hosts"></a>

## Tier 6 - diagnostics

This tier finds a debug draw that both hosts contain and only one of them turns off.

It was added after the browser play page drew a red box around every effect sprite in every fight,
up to 25 at once. The effect billboards have a tinted wireframe outline that keeps a spawn visible
when its texels are not loaded. The native window shows it only with `LEGAIA_DIAG_FX=1`, and the
page had no such test. Both hosts called the builder and all values matched, so tiers 1 to 5
passed.

`DIAG_GATES` in [`rows/diag_gates.py`](../../../scripts/ci/ui_host_drift/rows/diag_gates.py)
declares every `LEGAIA_DIAG_*` switch in the engine crates and whether it is `additive`, meaning
that it draws something retail does not:

| Kind | Example | Effect on a host without the switch |
|---|---|---|
| subtractive | `NOFX` (suppress the layer), `NOSEMI` (blend off), `LAYERS` / `PLACE_RANGE` (draw a subset) | draws correctly; the layer cannot be isolated |
| additive | `FX` (outline strips), `HUD` (diagnostic text over the frame) | draws the debug output in normal play |

Only additive switches need a counterpart on the page. A WASM module has no process environment,
so the counterpart is a module static that the page or the devtools console sets, and the gate
checks that its initialiser is false.

A `LEGAIA_DIAG_*` name that is not declared fails, and so does a declared one that no longer
appears. The tier does not show that the two switches suppress the same draw, that the counterpart
is connected to anything, or that no debug draw exists under another name.

`LEGAIA_DIAG_HUD` declares `web_toggle = None` with a reason. It is read inside the shared
`engine-ui` crate, so both hosts run the same code, and `std::env::var` returns `Err` under
`wasm32`, which leaves it off.
