# Host drift: tiers 8 to 17

Part of [host drift](../host-drift.md): ownership, variant coverage, entry symmetry, the frame path, content, boot installs, save routing, environment reads, minigame cues and page state.

## Tier 8 - ownership: does the host hold the engine type, or only read it?

`OWNED_TYPES` in
[`rows/owned_types.py`](../../../scripts/ci/ui_host_drift/rows/owned_types.py).

Every tier above asks whether a host **reaches** something: a builder, a
constant, a kernel, a gate, a hook. None can see a host that reaches an engine
type's *outputs* while holding none of the type - there is no builder to miss,
no constant to pair, and an injection site that does not exist cannot diverge
from one that does.

The camera is the worked case and it is
[below](pairing-frames.md#gaps-the-tiers-were-blind-to-closed-by-reading-the-two-hosts-side-by-side):
one absence produced a projection difference, a simulation difference and two
missing screens at once, with all seven tiers green.

Ownership is a **field declaration or a construction** in that host's own
shipped source. Holding the session (`BootSession`, a field, a construction or
a type alias of it) owns every type the session's own fields hold: both hosts
reach the scene host and the camera through their session, so they own them
through it. The three things that are not ownership are the three the page
had: a `use` line, a match arm, and a borrowed parameter. Two shapes look like
constructions and are not - `-> Camera {` is a return type and
`impl Trait for Camera {` is an impl block - and the control suite pins every
one of these directions, because a detector that accepts a `use` line reports
every type as owned by everybody.

Declared rather than derived, for the same reason tiers 2 and 3 are: "which
engine types must a host own" is a judgement about the architecture. The
derived version of the question - every `engine-core` type one host constructs
and the other only names - reports 26 rows over this tree, and reading them is
what settles it: they are types **both** hosts use, where one happens to name a
constructor (`PadButton::from_name`) or to hold a session the other reaches
through its runtime. None is a Camera-shaped absence, and a tier that failed on
all 26 would be asserting 26 architectural claims nobody made. A row here is a
pinned juncture and does not claim to be a census.

Scope: it proves each named type is constructed or held by both hosts, and that
the type still exists. It proves nothing about how either host drives it.

## Tier 9 - variant coverage: does each host answer every variant?

`ENUM_COVERAGE` in [`rows/enum_coverage.py`](../../../scripts/ci/ui_host_drift/rows/enum_coverage.py).

A shared enum's variant can be **entered on both hosts and answered on one**.
Four minigame `SceneMode`s shipped that way: the shared scene host drains the
mode-24 door warp for either host, and the browser landed in each with a frozen
field and no screen, because their native presentation is text lines and a
hand-rolled 3D scene rather than an `engine-ui` builder tier 1 enumerates.

The variant list is **derived from the enum's own source**, so a variant added
tomorrow is measured; what is declared is the enum and the per-(variant, host)
waivers. Both waiver directions are validated: a waiver for a variant the host
now names fails, and so does one naming a variant or host that does not exist.

A host "answers" a variant by naming it **qualified** (`SceneMode::Fishing`).
The qualification is the whole rule - an unqualified `Fishing` matches a
session type, a module name and half the fishing HUD, and a detector that
accepted it would report every host as covering everything.

Scope: it proves each host's shipped code mentions the variant. It does not
prove the arm draws anything, that two arms agree, or that the variant is
reachable at runtime.

## Tier 10 - entry symmetry: is the phase armed only from a debug key?

`HOTKEY_SOURCES` / `HOTKEY_ONLY_WAIVERS` in
[`rows/entry_symmetry.py`](../../../scripts/ci/ui_host_drift/rows/entry_symmetry.py).

A gap that reads as "one host has it" can turn out to be "one host's *debug
path* has it", and no tier above can tell those apart because both end at a
live call site. The dance count-in is the case: a complete shared kernel the
native window drove from a count-in driver of its own, reached only by the `K`
/ `U` hotkeys, so **neither** host counted in when a player walked into the
hall.

For every `world.<method>()` the native key arms call, this asks whether any
call site exists outside `crates/engine-shell/src/bin/` - in the shared engine
crates, or on the browser hosts. Derived over the hotkey sources, so a new
hotkey arm joins the measurement by existing.

The call test matches `.method(` / `::method(` rather than a bare name, because
a bare match counts the method's own `pub fn` as its caller and makes the tier
vacuous. `#[cfg(test)]` bodies and `tests/` files are out of the scan for the
same reason they are out of tier 1: a unit test is not a host.

### What a hotkey waiver may say, and the distinction it has to keep

Two different answers put a row here, and only one of them is work:

- **a debug probe**, with no retail counterpart and no business on a
  player-reachable entry. The effect-pool marker spawners are this: they exist
  so the pool's ageing can be watched.
- **a superseded stand-in**, where the production route moved to another
  mechanism. `World::spawn_field_stager` stages an ambient record into the
  older `SummonScene` pool while the op-`0x34` sub-3 route runs
  `World::spawn_ambient_record_at` (the full `FUN_80021B04` port) on both
  hosts; `World::spawn_summon` parses a stager overlay while the battle cast
  band produces `casting.active_summon` through `SummonScene::spawn_parts`.

Both take a waiver naming the ARM or the mechanism. What neither may say is
"not wired yet" - that is the third answer, a phase whose shared caller is
genuinely **missing**, and it belongs in `HOTKEY_ONLY_BLOCKED`, which is
validated like every other pending marker here: an entry that goes clean fails.
The dict ships empty, because both rows drafted for it turned out to have a
live replacement. "The shared caller is elsewhere" is not "the shared caller is
missing", and collapsing the two is how a superseded probe acquires a wiring
task nobody owes.

## Tier 11 - frame path: does an early exit skip a kernel the frame still draws?

`FRAME_PATHS` / `WEB_PAGE_FRAME` in
[`rows/frame_paths.py`](../../../scripts/ci/ui_host_drift/rows/frame_paths.py), `[[frame_arm]]` and
`[[frame_kernel]]` rows in `scripts/ci/ui-host-drift-waivers.toml`.

Every tier above measures what a host **has**: a builder it reaches, a
constant it declares, a kernel it names, a type it owns, a variant it answers,
an entry it arms. This one measures what a host **runs this frame**, and the
difference is a failure class none of them can see.

Both hosts drive the engine through one frame path - the native window's
per-tick body (`sim_tick`, run once per tick the redraw drains, with its
step helpers spliced back in), the browser runtime's `tick_frame` - and both
paths short-circuit. The native body `return`s out of the arms that own
a whole tick (the boot UI, the naming prompt, the prologue hand-off, the two
pause-menu open arms, a shop); the browser runtime `return`s out of its own
(no session, the naming prompt, a movie); the page's own `_frame` gates the
whole call to `tick_frame` behind one more kind of arm in JavaScript. The **draw** does
not short-circuit with them: the native draw passes run after the loop
whatever an iteration did, and `tick_frame` returns to a page that draws
either way. So an arm that skips a per-frame kernel does not skip the draw
that reads that kernel's answer, and the host paints last frame's decision for
as long as the arm is taken.

The case it was written for is the field party readout. `FUN_801D0D38` reads
its suppress global at its first instruction and jumps to its epilogue when it
is set; the port splits that into a decision kernel stepped once per tick and
a draw pass that reads the decision back. The native window's boot-UI arm
`continue`d **before** the step, so on every pause-menu frame the kernel never
saw the state its predicate was written to suppress on, and the readout stayed
painted under the menu. Tiers 1-10 were green throughout: no builder was
missing (both hosts call the same one), no constant was paired, no injection
site diverged (both hosts *have* the call), no render kernel was absent, no
type unowned, no variant unanswered, no entry hotkey-only.

### The two questions, and the third source the first one needs

1. **Completeness.** For each early exit, the fall-through kernels that come
   after it are the ones that arm skips. Each must either be called inside the
   arm's own block, or be listed in that arm's `[[frame_arm]]` waiver with a
   reason - which is how "this arm deliberately freezes the world" gets
   written down once instead of re-derived per reader.
2. **Pairing.** Each host's frame path is a list of per-frame kernels, and a
   step one host takes every frame while the other never does is a simulation
   the two hosts do not share. Names differ across the two crates, so a
   `[[frame_kernel]]` alias row pairs `tick_minigame_extras` with
   `tick_minigame_ui`, and a `host_only` row declares the ones that really are
   one host's - with a reason that says *where the other host does the same
   work*. The claim a `host_only` row makes is about the frame path, which is
   what the checker measures, not about a capability.

The browser's frame path is **two** files, and the Rust half is the one
without the interesting arm. `site/js/play-view-frame.js::_frame` calls
the frame's ticks inside `if (advance)` (the page's own pause control) and
calls `this._drawOverlay()` outside it, so a guarded frame
runs no kernel at all and still draws - every one of them at once. A Rust-only scan
sees none of that, which is how "the browser page has no early-out" came to be
written down while the page carried the same defect the native window did. The
tier therefore walks the JS function too, takes the guards `tick_frame` sits
inside and the draw does not, and treats each as an arm of the browser host
whose skip list is the whole Rust path.

### What the tier does not prove

That a kernel an arm runs runs *correctly* there, that the draw pass reads
what the kernel wrote, or that two paired kernels do the same thing - that
last one is tier 3's question, asked of hand-named pairs. It proves only that
no arm silently drops a step the fall-through path takes, and that neither
host's per-frame list has grown a member the other's has not.

It also covers two of the three hosts, and for a structural reason rather than
an oversight: the minigames page has no frame path to walk. It exports one
tick per minigame (`dance_tick`, `baka_tick`, `slot_step`, `fishing_pond_tick`,
`muscle_tick_arts_list`), each called by its own page module, so there is no
fall-through list for an arm to skip part of. A shared frame path is the thing
this tier measures; that host does not have one.

What it does share is the clock. The page's one animation loop asks the
engine's `frame_step::SimStepper` (`LegaiaMinigames::drain_sim_steps`, the
play page's `play_drain_sim_steps` and the native redraw's drain) how many
60 Hz game frames each display frame runs. Fishing takes the count as its
step budget (its frame function steps the pond in a loop and draws once); the
other four run their frame function at most once, and not at all on a frame
the stepper answers `0` - each of them draws inside it, so a catch-up frame
would be an extra 3D or raster pass, and a slow machine plays them in slow
motion rather than spiralling. Stepped once per `requestAnimationFrame`, with
fishing rounding its own wall-clock gap up to at least one frame, every
minigame on a 120 Hz display would run at twice retail speed.

Both halves are derived from the sources rather than declared, so a new arm or
a new kernel joins the measurement by existing. The ratchet is the `skips`
list on each waiver row: one that no longer matches is stale and fails, and a
kernel added to the fall-through path lands in no arm's list and fails on
every arm at once - which is exactly the moment to decide, per arm, whether
the new step belongs there.

### The fix a disclosure does not replace

An arm's waiver says the frame may draw without those kernels. It does not
say the frame may draw their *stale answers*, and for a decision kernel the
two are different claims. The page's guard is the page's field freeze and
cannot move; what moved instead is the reader. Both hosts' field-party-readout
and passive-badge draw builders now ask the suppress gate on the **draw** path
as well as on the tick, so a decision that went stale on a guarded frame
cannot reach the screen whichever host skipped the step.

The predicate they ask is one kernel,
`legaia_engine_world_views::world_map_panel_host::field_hud_suppressed`, not an
enumeration spelled out in each host: copies drift (a page copy missing the
window-side terms, or a badge column gated on a different test, puts the badges
over every dialog box, every cutscene beat and every fight). Retail reaches the badge routine
`FUN_801d095c` from exactly one place, `FUN_801D0D38`'s `jal` at `0x801D130C`,
eight bytes above the epilogue the suppress arm jumps to, so the badges carry
the readout's suppression exactly (see `ghidra/scripts/funcs/overlay_0897_801d0d38.txt`).
Each host now answers only the term the world cannot: whether a host-side panel
with no `World` state behind it owns the frame.

## Tier 12 - content: do two paired kernels call the same engine?

`check_frame_content` / `frame_kernel_pairs` in
[`tiers/frame_content.py`](../../../scripts/ci/ui_host_drift/tiers/frame_content.py),
`[[frame_content]]` rows in `scripts/ci/ui-host-drift-waivers.toml`.

Tier 11 pairs a frame path's kernels by **name** (or by an alias row). That
answers "does each host take this step", and it is silent on what the step
does on each side - which is exactly the question the pairing invites a reader
to assume it answered. The case that proves the point was on the surface the
whole time: the native window's `tick_field_prop_anims` was an **empty body**,
`pub(super) fn tick_field_prop_anims(&mut self) {}`, aliased to the browser's
`drive_npc_clips`, which drains the op-`0x4B` ANIMATE cues, advances every NPC
clip player and drains the player move cues. A `{}` body pairs perfectly with
anything, and the alias row's reason asserted that both sides "advance the
scene's posed actors" - a sentence no line of native code supported. The
window does that work; it does it inline in its own tick loop, which is a
different claim, and the one the row made next. Both hosts now name the
step (`drain_anim_cues` natively) and both bodies call the one engine kernel
`World::drain_field_anim_cues`; the `[[frame_content]]` row carries the one
remaining difference, the page advancing its clip players inside the step.

This tier asks the next question with the only evidence a source scan carries:
for each paired kernel, the set of **engine functions** each host's body
reaches. Engine means the wgpu-free crates both hosts link
(`ENGINE_API_CRATES`: `engine-core`, `engine-battle`, `engine-effects`,
`engine-field`, `engine-menus`, `engine-mode`, `engine-dialog`,
`engine-system`, `engine-minigames`, `engine-fishing`,
`engine-minigame-scenes`, `engine-vm`, `engine-battle-vm`,
`engine-motion-vm`, `engine-ui`, `render-kernels`, `engine-audio`,
`engine-session`, `engine-screens`). A host's own
helpers are followed transitively, so a step spelled as five private methods
is compared against a twin that inlines them.

### What it proves, and the blind spot it is built on

It proves that two paired bodies reach the same engine surface, or that the
difference is written down with a reason and both lists. It does **not** prove
they call it with the same arguments, in the same order, or under the same
guard - those are tier 3's question and the side-by-side audit's, and a
difference this tier cannot see is not evidence of agreement.

The join is by name, and that carries one deliberate hole: nothing here can
tell `world.clear()` from `Vec::clear()`. Names that are also ordinary std /
collection / iterator methods are therefore excluded wholesale
(`STD_METHOD_NAMES`), so a genuinely divergent engine call spelled `insert`
is invisible. Stating the hole is the point - the alternative is a report
where two thirds of every row is `len`, which is a report nobody reads.

### The ratchet is the difference, not the pair

A `[[frame_content]]` row carries the exact `native_only` / `web_only` lists
it was written against. When the difference moves - a call added to either
side, or one half closed - the row goes stale and fails, which is what stops a
content waiver from outliving the thing it described. A row is not a licence
for the difference; it is a statement of **where the other host does the same
work**, in the form the waiver rules above require.

<a id="a-boot-install-only-one-host-ran"></a>

## Tier 13 - boot installs: does the page's boot install what the native boot installs?

`[[boot_install]]` rows in `ui-host-drift-waivers.toml`.

The tier takes every `world.install_*` / `world.set_*` call in
`crates/engine-session/src/session.rs` and requires a shipped `crates/web-play`
source to call the same method, or a waiver.

The case it exists for: the native boot installed six static-SCUS progression
tables one read at a time (the XP curve and the Noa / Gala threshold divisors,
the stat-growth curves, the victory-pose table, the XA cue durations, the
magic-XP thresholds, the accessory passives) and the page's `load_disc`
installed none. Every consumer has a disc-free fallback, so nothing failed: the
page levelled on the placeholder growth, never levelled a summon, granted no
accessory passive, played no melee grunt or cast voice (a zero cue duration),
and skipped the victory pose's `rand()` - so its RNG stream left the native
one's after every battle. Both boots now call one entry,
`World::install_retail_progression_tables`
(`crates/web-play/tests/play_boot_tables_parity.rs`).

Blind spot: a table the boot writes as a **field assignment**. Four of the six
were, which is the argument for the single entry - a table installed through a
method both boots must call is one the tier can pair.

## Tier 14 - save routing: does every save go through the retail screen?

`check_save_io_routes` in [`tiers/save_io.py`](../../../scripts/ci/ui_host_drift/tiers/save_io.py), `SAVE_IO_ROUTES` /
`PAGE_CARD_RACK_RULES` in [`rows/save_io.py`](../../../scripts/ci/ui_host_drift/rows/save_io.py).

Retail moves save bytes in one place, the card driver behind the save screen
([`save-screen.md`](../../subsystems/save-screen.md)). Each host owns the bytes
behind that screen - the native save directory and `--card` image, the
page's card rack - and one **commit applier** that turns the screen's
`SaveCommit` into I/O (`apply_save_commit` / `apply_card_save_commit`
natively, `apply_card_outcome` on the page), plus the write a Save's commit
beat asks for (`write_save_commit` / `service_card_save`). The tier pins every
shipped call of each rack primitive (`read_slot_save`, `write_save_into_card`,
the save-number-addressed `write_save_into_cell` / `MountedCard::save_numbered`,
`MountedCard::save_at`, the page's `write_session_into_cell` /
`load_session_from_card`) to its applier, so a
hotkey or page button that saves or loads around the screen fails as `SAVE
BYPASS`. A primitive with no shipped call at all fails too: a renamed applier
must not leave the tier checking nothing.

The page half is a text check on `site/_content/play.html`: port 1 starts
with the browser card, the card is formatted by the engine
(`formatted_memory_card`), and both the disc load and a trap recovery
remount the rack.

Not covered: the page's save bar imports a `.lgsf` or a card block and
resumes it directly. That is page chrome for getting a save into the browser
at all - the native twin is `legaia-engine load` - and it moves no bytes
into a card.

## Tier 15 - engine environment reads

`check_env_reads` in [`tiers/env_reads.py`](../../../scripts/ci/ui_host_drift/tiers/env_reads.py), rows in
[`rows/env_reads.py`](../../../scripts/ci/ui_host_drift/rows/env_reads.py).

A `wasm32` build has no process environment: `std::env::var` answers `Err`
and `var_os` answers `None`. A gameplay switch an engine crate reads from the
environment is therefore one the native window can throw and the browser
never can, and the difference shows nowhere in a diff. A switch is an engine
field instead (`WorldToggles`), written by each host: the native session from
its environment in one function
(`legaia_engine_session::native::apply_env_world_toggles`, run on every native
session open, so a corpus run's child processes inherit it) and the play page
from a `LegaiaRuntime` setter ([`play_toggles.rs`](../../../crates/web-play/src/play_toggles.rs)).
Both hosts then hand one switch set,
`legaia_engine_session::session_switches::SessionSwitches`, to its `apply`:
the native window from `apply_launch_toggles` (the environment's raises, its
`--smart-monsters` / `--no-entry-pulse` flags and `--retail`), the page from
`apply_page_toggles`. `apply` is where retail-faithful mode becomes the whole
`WorldToggles::pin_retail` - the port-only switches, the hop landing guard and
the retail battle kernels - so the two hosts' retail modes cannot disagree. A tier-3 row pins both sites to the
full set, so a switch the native window reads inline in its launch code -
where `LEGAIA_SMART_MONSTERS` and `LEGAIA_WORLD_MAP_MARKERS` once sat - shows
as a field one site lacks.

The tier scans every `crates/engine-*` crate a browser host links, plus
`render-kernels`, for `env::var` / `var_os` / `vars` / `vars_os` (comments
stripped, test files skipped by path) and fails as `ENGINE ENV READ` on any
read whose name is not allowed. Allowed: the `LEGAIA_DIAG_*` gates, which tier
6 declares and classifies, and `LEGAIA_DISC_BIN` in an inline test module. A
non-literal name is never allowed. Out of scope, because no browser host links
them: `engine-shell`, `engine-render`, `engine-export`, `engine-capture`, and
`engine-session`'s `native` module.

## Tier 16 - minigame cues key the live SPU

`check_page_cues` in [`tiers/page_cues.py`](../../../scripts/ci/ui_host_drift/tiers/page_cues.py), rows in
[`rows/page_cues.py`](../../../scripts/ci/ui_host_drift/rows/page_cues.py).

A cue decoded out of a VAB and handed to an `AudioBufferSourceNode` sounds like the game, so
nothing fails, but it has no ADSR, no retail volume or pan and no reverb send, and it resolves
against whatever bank the page happened to decode. The tier flags a call to a `*_sfx_*`,
`*_spin_*` or `*_sting_*` PCM export anywhere in the minigames page's sources, and a hand-built
Web Audio buffer anywhere except the BGM render in `site/js/minigame-bgm.js`. The Rust half is
`crates/web-minigames/tests/live_spu_cues_disc.rs`, which compares each cue's mix with the
director's sample for sample.

## Tier 17 - page state: the GL state and frame order the page owes

The Rust tiers cannot read the page's GL state, and the page's frame is one
function over one context, so a piece of state one branch leaves behind or a
step run a line too late is invisible until a frame shows it. Each row of
`PAGE_STATE_RULES` names one such thing a [host pair](host-pair.md#the-host-pair-run) run
found wrong, the file that has to hold it, and what it looks like when it does
not: the winding handed back with the cull, the intro readback declared ahead
of the ticks, the screen primitives' tie nudge, the hall's ambient tree taken
off the world on leaving a dance, the screen layers composed on a pause-menu
tick, zeros staged for a mesh's absent ground refs, the game's dither word
staged on the renderer every frame and read into the PSX uniform, the overlay canvas handed back to the DOM stack when the view stops, the title a party wipe lands on started without the logo stage, the frame the wipe quits on drawing nothing after the hand-over. A row is `contains` (the line is there) or `before` (the line is there,
ahead of another). It is a pin on a known defect and does not generalise.
