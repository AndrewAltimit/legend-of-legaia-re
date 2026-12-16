# Host drift: tiers 8 to 17

Part of [host drift](../host-drift.md): ownership, variant coverage, entry symmetry, the frame path, content, boot installs, save routing, environment reads, minigame cues and page state.

<a id="tier-8---ownership-does-the-host-hold-the-engine-type-or-only-read-it"></a>

## Tier 8 - ownership

`OWNED_TYPES` in
[`rows/owned_types.py`](../../../scripts/ci/ui_host_drift/rows/owned_types.py).

This tier finds a host that uses an engine type's output without holding the type. Such a host has
no builder to miss, no constant to pair and no call site to compare, so the earlier tiers pass.

The case behind it is the camera
([details](pairing-frames.md#gaps-the-tiers-were-blind-to-closed-by-reading-the-two-hosts-side-by-side)):
the page did not hold one, which caused a projection difference, a simulation difference and two
missing screens.

A host owns a type if its shipped source declares a field of it or constructs it. Holding the
session (`BootSession`, as a field, a construction or a type alias) owns every type that the
session's fields hold, which is how both hosts own the scene host and the camera. A `use` line, a
match arm and a borrowed parameter do not count. Neither do `-> Camera {`, which is a return type,
and `impl Trait for Camera {`. The control tests cover each of these.

The types are listed by hand, because which types a host must own is a decision about the
architecture. A derived list (every `engine-core` type that one host constructs and the other only
names) has 26 rows, all of them types that both hosts use, where one happens to name a constructor
(`PadButton::from_name`) or holds a session that the other reaches through its runtime.

The tier shows that each listed type still exists and is held by both hosts. It does not show how
either host uses it.

<a id="tier-9---variant-coverage-does-each-host-answer-every-variant"></a>

## Tier 9 - variant coverage

`ENUM_COVERAGE` in [`rows/enum_coverage.py`](../../../scripts/ci/ui_host_drift/rows/enum_coverage.py).

A variant of a shared enum can be entered on both hosts and handled on one. The shared scene host,
for example, turns the mode-24 door warp into a minigame `SceneMode` for either host, and a host
without a branch for it stays on a frozen field. A minigame's presentation is not an `engine-ui`
builder, so tier 1 does not see this.

The variant list is derived from the enum's source. The enum and the waivers per variant and host
are declared. A waiver fails when the host now names the variant, and when the variant or host
does not exist.

A host handles a variant if it names it in qualified form (`SceneMode::Fishing`). An unqualified
`Fishing` also matches a session type, a module name and much of the fishing HUD.

The tier shows that each host's shipped code mentions the variant. It does not show that the
branch draws anything, that two branches agree, or that the variant is reachable at runtime.

<a id="tier-10---entry-symmetry-is-the-phase-armed-only-from-a-debug-key"></a>

## Tier 10 - entry symmetry

`HOTKEY_SOURCES` / `HOTKEY_ONLY_WAIVERS` in
[`rows/entry_symmetry.py`](../../../scripts/ci/ui_host_drift/rows/entry_symmetry.py).

This tier finds a feature that one host can only reach from a debug key. The dance count-in was
one: the native window had it, but only behind the `K` / `U` hotkeys, so neither host counted in
when a player walked into the hall.

For every `world.<method>()` that the native key handlers call, the tier asks whether another call
site exists outside `crates/engine-shell/src/bin/`, in the shared engine crates or the browser
hosts. It is derived from the hotkey sources, so a new hotkey is included automatically.

The test matches `.method(` / `::method(`, because a bare name would match the method's own
`pub fn`. `#[cfg(test)]` bodies and `tests/` files are left out, as in tier 1.

<a id="what-a-hotkey-waiver-may-say-and-the-distinction-it-has-to-keep"></a>

### Hotkey waivers

A hotkey-only method may be waived for one of two reasons, and the waiver names the branch or
mechanism concerned:

- **A debug probe** that has no retail counterpart, such as the effect-pool marker spawners, which
  exist so that the pool's ageing can be watched.
- **A replaced mechanism**, where the normal route now works differently.
  `World::spawn_field_stager` stages an ambient record into the older `SummonScene` pool, while
  the op-`0x34` sub-3 route runs `World::spawn_ambient_record_at` (the full `FUN_80021B04` port)
  on both hosts. `World::spawn_summon` parses a stager overlay, while the battle cast band
  produces `casting.active_summon` through `SummonScene::spawn_parts`.

"Not wired yet" is neither of these. A phase whose shared caller is missing goes in
`HOTKEY_ONLY_BLOCKED`, where an entry fails once it is resolved. The list is empty, because every
candidate turned out to have a live replacement.

<a id="tier-11---frame-path-does-an-early-exit-skip-a-kernel-the-frame-still-draws"></a>

## Tier 11 - frame path

`FRAME_PATHS` / `WEB_PAGE_FRAME` in
[`rows/frame_paths.py`](../../../scripts/ci/ui_host_drift/rows/frame_paths.py), `[[frame_arm]]` and
`[[frame_kernel]]` rows in `scripts/ci/ui-host-drift-waivers.toml`.

The earlier tiers measure what a host contains. This one measures what a host runs in a frame.

Both hosts drive the engine through one frame path: the native window's per-tick body (`sim_tick`,
run once per tick, with its step helpers included) and the browser runtime's `tick_frame`. Both
can end early. The native body returns from the branches that use a whole tick (the boot UI, the
naming prompt, the prologue hand-off, the two pause-menu open branches, a shop). The browser
runtime returns from its own (no session, the naming prompt, a movie), and the page's `_frame`
makes the call to `tick_frame` conditional in JavaScript.

The draw does not end early with them, on either host. A branch that skips a per-frame step
therefore does not skip the draw that reads its result, and the host draws the result of an
earlier frame for as long as the branch is taken.

The tier was written for the field party readout. `FUN_801D0D38` tests its suppress global at its
first instruction. The port splits this into a decision that is made once per tick and a draw pass
that reads it. The native window's boot-UI branch continued before the decision, so the readout
stayed visible under the pause menu while tiers 1 to 10 passed.

<a id="the-two-questions-and-the-third-source-the-first-one-needs"></a>

### Questions and sources

1. **Completeness.** For each early exit, the steps that come after it are the ones that the
   branch skips. Each must be called inside the branch, or be listed in that branch's
   `[[frame_arm]]` waiver with a reason.
2. **Pairing.** Each host's frame path is a list of steps, and a step that only one host takes is
   a simulation that the two do not share. Names differ between the crates, so a
   `[[frame_kernel]]` alias row pairs `tick_minigame_extras` with `tick_minigame_ui`, and a
   `host_only` row declares a step that belongs to one host, with a reason that says where the
   other host does the same work.

The browser's frame path is in two files. `site/js/play-view-frame.js::_frame` calls the frame's
ticks inside `if (advance)` (the page's pause control) and `this._drawOverlay()` outside it, so a
paused frame runs no steps and still draws. The tier therefore reads the JavaScript function too,
and treats each condition around `tick_frame` that is not around the draw as a branch that skips
the whole Rust path.

<a id="what-the-tier-does-not-prove"></a>

### Limits of tier 11

The tier shows that no branch silently drops a step, and that neither host's list has a step that
the other's lacks. It does not show that a step runs correctly inside a branch, that the draw pass
reads what the step wrote, or that two paired steps do the same thing.

The minigames page is not covered, because it has no shared frame path. It exports one tick per
minigame (`dance_tick`, `baka_tick`, `slot_step`, `fishing_pond_tick`, `muscle_tick_arts_list`),
each called by its own page module.

It does share the clock. The page's one animation loop asks the engine's `frame_step::SimStepper`
(`LegaiaMinigames::drain_sim_steps`, like the play page's `play_drain_sim_steps` and the native
redraw's drain) how many 60 Hz game frames each display frame runs. Fishing steps its pond that
many times and draws once. The other four run their frame function at most once, and not at all
when the answer is `0`, because each draws inside it; on a slow machine they run in slow motion.
If they were stepped once per `requestAnimationFrame`, every minigame would run at twice retail
speed on a 120 Hz display.

Branches and steps are both derived from the sources. Each waiver row lists the steps its branch
skips. A list that no longer matches fails, and a step added to the path fails on every branch at
once, so that someone decides for each whether it belongs there.

<a id="the-fix-a-disclosure-does-not-replace"></a>

### Disclosures and fixes

A `[[frame_arm]]` waiver allows the frame to draw without those steps. It does not allow it to
draw their old results. Both hosts therefore test the suppress condition for the field party
readout and the passive badges on the draw path as well as on the tick.

The condition is one function,
`legaia_engine_world_views::world_map_panel_host::field_hud_suppressed`, because separate copies
diverge and then draw the badges over dialogue, cutscenes or fights. Retail reaches the badge
routine `FUN_801d095c` only from `FUN_801D0D38`'s `jal` at `0x801D130C`, eight bytes above the
epilogue that the suppress branch jumps to, so the badges are hidden whenever the readout is (see
`ghidra/scripts/funcs/overlay_0897_801d0d38.txt`). Each host adds only what the world cannot know:
whether a panel of its own, with no `World` state, covers the frame.

<a id="tier-12---content-do-two-paired-kernels-call-the-same-engine"></a>

## Tier 12 - content

`check_frame_content` / `frame_kernel_pairs` in
[`tiers/frame_content.py`](../../../scripts/ci/ui_host_drift/tiers/frame_content.py),
`[[frame_content]]` rows in `scripts/ci/ui-host-drift-waivers.toml`.

Tier 11 pairs the steps of a frame path by name. It does not look at what each step does, so an
empty body on one host pairs with real work on the other. This tier compares the content. In the
field cue step, for example, the native `drain_anim_cues` and the page's `drive_npc_clips` (which
drains the op-`0x4B` ANIMATE cues, advances every NPC clip player and drains the player move cues)
both call `World::drain_field_anim_cues`, and the `[[frame_content]]` row records the remaining
difference, that the page advances its clip players inside the step.

For each paired step, the tier compares the set of engine functions that each host's body reaches.
Engine means the wgpu-free crates that both hosts link (`ENGINE_API_CRATES`: `engine-core`,
`engine-battle`, `engine-effects`, `engine-field`, `engine-menus`, `engine-mode`, `engine-dialog`,
`engine-system`, `engine-minigames`, `engine-fishing`, `engine-minigame-scenes`, `engine-vm`,
`engine-battle-vm`, `engine-motion-vm`, `engine-ui`, `render-kernels`, `engine-audio`,
`engine-session`, `engine-screens`). A host's own helpers are followed, so a step split over five
private methods can be compared with one that has them inline.

<a id="what-it-proves-and-the-blind-spot-it-is-built-on"></a>

### Limits of tier 12

The tier shows that two paired bodies reach the same engine functions, or that the difference is
recorded with a reason. It does not show that they use the same arguments, order or conditions.

Functions are matched by name, so the tier cannot tell `world.clear()` from `Vec::clear()`. Names
that are also ordinary std, collection or iterator methods are left out (`STD_METHOD_NAMES`),
because they would otherwise make up two thirds of every row. A divergent engine call named
`insert` is therefore not seen.

<a id="the-ratchet-is-the-difference-not-the-pair"></a>

### The ratchet

A `[[frame_content]]` row holds the `native_only` / `web_only` lists that it was written for. When
the difference changes, the row fails and has to be reviewed. Its reason says where the other host
does the same work.

<a id="a-boot-install-only-one-host-ran"></a>

<a id="tier-13---boot-installs-does-the-pages-boot-install-what-the-native-boot-installs"></a>

## Tier 13 - boot installs

`[[boot_install]]` rows in `ui-host-drift-waivers.toml`.

The tier takes every `world.install_*` / `world.set_*` call in
`crates/engine-session/src/session.rs` and requires a shipped `crates/web-play`
source to call the same method, or a waiver.

A boot that skips one of these tables shows no error. Every consumer of a static-SCUS progression
table (the XP curve and the Noa / Gala threshold divisors, the stat-growth curves, the
victory-pose table, the XA cue durations, the magic-XP thresholds, the accessory passives) has a
fallback for running without a disc. The game then plays with placeholder growth and without
summon levels, accessory passives, melee grunts, cast voices or the victory pose's `rand()`, so
its random stream differs from the other host's after every battle. Both boots install them
through `World::install_retail_progression_tables`
(`crates/web-play/tests/play_boot_tables_parity.rs`).

The tier cannot see a table that the boot writes as a field assignment, so new tables should be
installed through a method that both boots call.

<a id="tier-14---save-routing-does-every-save-go-through-the-retail-screen"></a>

## Tier 14 - save routing

`check_save_io_routes` in [`tiers/save_io.py`](../../../scripts/ci/ui_host_drift/tiers/save_io.py), `SAVE_IO_ROUTES` /
`PAGE_CARD_RACK_RULES` in [`rows/save_io.py`](../../../scripts/ci/ui_host_drift/rows/save_io.py).

Retail moves save bytes in one place, the card driver behind the save screen
([`save-screen.md`](../../subsystems/save-screen.md)). Each host keeps the bytes behind that
screen (the native save directory and `--card` image, the page's card rack) and has one function
that turns the screen's `SaveCommit` into I/O (`apply_save_commit` / `apply_card_save_commit`
natively, `apply_card_outcome` on the page), plus the write that a Save's commit asks for
(`write_save_commit` / `service_card_save`).

The tier requires every shipped call of a card function to be in one of these: `read_slot_save`,
`write_save_into_card`, `write_save_into_cell` / `MountedCard::save_numbered` (addressed by save
number), `MountedCard::save_at`, and the page's `write_session_into_cell` /
`load_session_from_card`. A hotkey or page button that saves or loads by another route fails as
`SAVE BYPASS`. A card function with no shipped call fails too, so a rename cannot leave the tier
with nothing to check.

The page half is a text check on `site/_content/play.html`: port 1 starts
with the browser card, the card is formatted by the engine
(`formatted_memory_card`), and both the disc load and a trap recovery
remount the rack.

The page's save bar is not covered. It imports a `.lgsf` or a card block and resumes it directly,
as `legaia-engine load` does natively, and writes nothing to a card.

## Tier 15 - engine environment reads

`check_env_reads` in [`tiers/env_reads.py`](../../../scripts/ci/ui_host_drift/tiers/env_reads.py), rows in
[`rows/env_reads.py`](../../../scripts/ci/ui_host_drift/rows/env_reads.py).

A `wasm32` build has no process environment: `std::env::var` returns `Err` and `var_os` returns
`None`. A gameplay switch that an engine crate reads from the environment could therefore be set
on the native window and never in the browser.

Such a switch is an engine field instead (`WorldToggles`), written by each host: the native
session from its environment in `legaia_engine_session::native::apply_env_world_toggles`, run on
every native session open so that a corpus run's child processes inherit it, and the play page
from a `LegaiaRuntime` setter ([`play_toggles.rs`](../../../crates/web-play/src/play_toggles.rs)).
Both then pass one set, `legaia_engine_session::session_switches::SessionSwitches`, to its
`apply`: the native window from `apply_launch_toggles` (the environment, its `--smart-monsters` /
`--no-entry-pulse` flags and `--retail`) and the page from `apply_page_toggles`. `apply` also
turns retail-faithful mode into the whole `WorldToggles::pin_retail` (the port-only switches, the
hop landing guard and the retail battle kernels). A tier-3 row requires both sites to set every
field.

The tier scans every `crates/engine-*` crate a browser host links, plus
`render-kernels`, for `env::var` / `var_os` / `vars` / `vars_os` (comments
stripped, test files skipped by path) and fails as `ENGINE ENV READ` on any
read whose name is not allowed. Allowed: the `LEGAIA_DIAG_*` gates, which tier
6 declares and classifies, and `LEGAIA_DISC_BIN` in an inline test module. A
non-literal name is never allowed. Out of scope, because no browser host links
them: `engine-shell`, `engine-render`, `engine-export`, `engine-capture`, and
`engine-session`'s `native` module.

<a id="tier-16---minigame-cues-key-the-live-spu"></a>

## Tier 16 - minigame cues

`check_page_cues` in [`tiers/page_cues.py`](../../../scripts/ci/ui_host_drift/tiers/page_cues.py), rows in
[`rows/page_cues.py`](../../../scripts/ci/ui_host_drift/rows/page_cues.py).

A cue decoded out of a VAB and handed to an `AudioBufferSourceNode` plays, but without its ADSR,
retail volume and pan or reverb send, and from whatever bank the page has decoded. The tier
rejects a call to a `*_sfx_*`, `*_spin_*` or `*_sting_*` PCM export anywhere in the minigames
page's sources, and a hand-built Web Audio buffer anywhere except the BGM render in
`site/js/minigame-bgm.js`. The Rust half, `crates/web-minigames/tests/live_spu_cues_disc.rs`,
compares each cue's mix with the director's sample for sample.

<a id="tier-17---page-state-the-gl-state-and-frame-order-the-page-owes"></a>

## Tier 17 - page state

The Rust tiers cannot read the page's GL state. The page's frame is one function over one context,
so state that one branch leaves set, or a step that runs a line too late, shows only in a picture.
Each row of `PAGE_STATE_RULES` names one such defect that a [host
pair](host-pair.md#the-host-pair-run) run found, the file that has to hold the fix, and what the
defect looks like. A row checks that a line is present (`contains`) or that it comes before
another (`before`). It covers that known defect only. The rows are:

- the winding restored with the cull, zeros staged for a mesh without ground refs, and the game's
  dither word staged on the renderer every frame and read into the PSX uniform;
- the screen primitives' tie offset;
- the intro readback declared ahead of the ticks, and the screen layers composed on a pause-menu
  tick;
- the hall's ambient tree removed from the world on leaving a dance;
- the overlay canvas returned to the DOM stack when the view stops;
- after a party wipe, the title started without the logo stage, and the last frame drawing nothing
  after the hand-over.
