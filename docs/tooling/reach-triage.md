# Runtime reach triage

The port catalog says which ported functions a host *can* reach. This page lists the ones that a scripted playthrough does not execute, and why.
[`replay-port-coverage.py`](../../scripts/ci/replay-port-coverage.py) joins
`cargo llvm-cov` output for the replay ladders against the catalog's
`// PORT:` anchors, and the set it calls *live but never entered* is the reach
worklist. Each address in that set gets one verdict here - a gap in the port, a
gap in the ladders, or neither - so nobody has to work it out again.

```mermaid
flowchart LR
    L["Canonical ladders<br/>(CANONICAL_LADDERS)"] --> C["cargo llvm-cov<br/>one cov-*.json each"]
    C --> J["replay-port-coverage.py<br/>join on PORT anchors"]
    P["port-catalog.py --live<br/>catalog.csv"] --> J
    J --> E["entered"]
    J --> N["never entered"]
    J --> X["not observable (const)<br/>or no record in any binary"]
    N --> W["reach worklist:<br/>buckets (a)-(d) below"]
    N --> D["disclosed and<br/>receiver-gated dead"]
```

The counts the report prints are properties of the ladder set, not of the
port: every ladder that lands moves all of them, so the page carries no totals.
Re-derive them with a bare run. A row leaves this page when a ladder enters it,
when the wiring lands, when its static verdict stops being `live`, or when an
oracle that already drives it is promoted into the union.

The current worklist is short. `801d31b0`, `801d553c`, `801dd4c4` and
`801f1a00` are bucket (d). The four Theeder beam-packet builders in
`engine-ui::cast_theeder` (`801f815c`, `801f83a4`, `801f8634`, `801f8b84`)
were bucket (a) - both drawing hosts call them and no ladder cast the spell -
and read entered through `battle_render_ladder`'s seated Theeder rung.
`8004629c`, `801f2134`,
`800485bc` and `801dba90` read entered.

Three rows were bucket (a) and are converted, two by promoting a test that
already drove the content and one by a rung:

| address | what reaches it | what enters it |
|---|---|---|
| `801cf5e8` | The L1 map display's location stepper, run only by Square on the open display: Circle's own step arm (`0x801CEE54`) sits behind the exit test, which takes the same bit first. | `map_display_disc`, promoted: on every kingdom map Square must step from the player to the kingdom's last record and seat the survey on its clamped cell. |
| `801d24ec` | The fishing pond's sky backdrop, built by `FishingSurface::frame` - the per-frame call both play hosts make while a fishing session is live. | `play_compose_ladder`'s fishing rung, which now poses the surface the way `play-minigames.js` does, on entry and after every cast. |
| `801f7628` | The sparring tutorial's countdown arm, called only from the completion tail after the fourth lesson ([`worklist-classification.md`](worklist-classification.md#an-images-inherited-tail-is-not-its-code)). `battle_tutorial_ladder` walks the hooks with Cross alone and never finishes the drill. | `sparring_exit_retail_capture`, promoted: it plays each lesson's command by pad through a real encounter until the fight hands back to the field. |

## Running it

```bash
python3 scripts/ci/replay-port-coverage.py --list-ladders   # <test> <package> per union member
scripts/ci/export-replay-coverage.sh                        # one target/cov-<test>.json per ladder (hours)
scripts/ci/export-replay-coverage.sh battle_render_ladder   # only the named ladders
python3 scripts/ci/replay-port-coverage.py                  # join every target/cov-*.json
python3 scripts/ci/port-catalog.py --live                   # writes target/port-catalog/catalog.csv
python3 scripts/ci/replay-port-coverage.py --page-audit     # no export needed
```

The export recipe is `export-replay-coverage.sh`, explained in the script's
module docstring: one `target/cov-<test>.json` per ladder, the two disc-heavy
ladders last. The join keeps a `.reduced` file beside each export holding only
the spans it reads, and reuses it while it is newer than the export. `--json PATH` (repeatable) names exports
instead of globbing; `--out` sets the report path (default
`target/port-catalog/replay-port-entry.md`); `--fail-on-disclosed` exits
non-zero when a `NOT WIRED` anchor ran; `--selftest` exercises the item-verdict
resolver. The script exits 0 when no export is present.

<a id="a-row-can-leave-this-page-without-a-ladder-reaching-it"></a>

`--page-audit` joins every backticked address on this page against the catalog
CSV and names the rows that are ported but no longer `live`, with the reason
(`REPLACED-BY:` or a `NOT WIRED:` disclosure). Such a row belongs to
`--live-audit` and [`live-audit-triage.md`](live-audit-triage.md), not here -
remove its citation rather than explaining it. Run it before spending an
export: an export is a full instrumented build per ladder.

## Reading the report

<a id="buckets"></a>

| Set | Meaning |
|---|---|
| entered | Some run executed a region of the anchor's function. |
| never entered, worklist | Live, unexecuted, and owed a verdict in one of the buckets below. |
| <a id="a-live-row-its-own-tag-and-the-strict-graph-both-call-dead"></a>never entered, disclosed and receiver-gated dead | Every permissively-live anchor carries `NOT WIRED:` or `REPLACED-BY:` and the strict graph reaches none of them (`disclosed_dead_addresses`). Three instruments agree, so it is not reach work. A row the report marks *no record* has no function record in any ladder binary - what a function nothing links leaves - and is filed here rather than as unmeasured, because the only ladder that could enter it would call what the source disclaims. If a ladder later enters one it surfaces as *disclosed executed*. The memory-card I/O machines (`card_bu_io.rs`, `card_flow.rs`), the in-field save actor `80024190`, the stream-file reader and `scene_name_sync.rs` have this shape. |
| <a id="a-facade-tag-reads-its-subtree"></a>entered, through a facade | A `//! PORT:` tag on a `foo.rs` that only declares the submodules under `foo/` names a file with no function, so no binary carries a record for it. The module tag means "anything in this module ran", and for a facade the module is its subtree: the verdict is read off the files under `foo/`. |
| not observable (const) | A tag above a `const` / `static` / `type` alias has no lines to execute. It resolves through executed references (`port-catalog.py: item_reference_patterns` / `item_reference_hit`) and otherwise files here - never "entered", never "never entered". Type anchors resolve through the executed methods of the type's own `impl` blocks. |
| <a id="a-row-can-also-be-neither-entered-nor-never-entered"></a>not observable in any binary | No binary in the union carries a record for the anchor's file (link-time dead-code removal). The reach verdict is unmeasured; converting it means linking the crate from a ladder. A function anchor is also filed here when its file is present but no record overlaps the function's own span - a generic function is emitted only where it is instantiated, and reading the next function's record instead credits the wrong routine. The measured cases: `actor_node_pool.rs` (`engine-vm`), `overlay_rng.rs` and `battle_stream_slot.rs` (`engine-battle-vm`), `clut_fade_actor.rs` and `code_lock_actor.rs` (`engine-field`), `incense_window.rs` (`engine-system`). |
| defect lists | Disclosed `NOT WIRED` anchors that executed, and the item-verdict defects. Normally empty. |

Worklist buckets:

- **(a) NO-LADDER** - reachable in real play on at least one host, but no
  ladder drives that content. The fix is a fixture, not a wire.
- **(b) GATED** - reachable only behind a story flag, scene or game state the
  ladders do not reach. The gate is named per row.
- **(c) HOST-DEAD** - the static graph finds a caller, and nothing on any host
  reaches it in play. These are `live` in the permissive graph, so
  `--live-audit`'s *undisclosed inert ports* section cannot see them. Never
  assigned off the static verdict: each rests on a strict caller scan with
  comment lines dropped and `#[cfg(test)]` bodies excluded.
- **(d) NOT-PLAYTHROUGH** - not playthrough-shaped. A preservation parser whose
  host is a CLI subcommand is *wired*
  ([`stale-not-wired-triage.md`](stale-not-wired-triage.md)); "no engine
  consumer" is a different claim and is written as one.

<a id="a-third-way-a-row-closes-promote-the-oracle-that-already-drove-it"></a>

Before writing a fixture for an (a) row, grep the test corpus for its address.
`CANONICAL_LADDERS` in `scripts/ci/replay_port_coverage/ladders.py` is the only
statement of union membership, and a green test outside it exports nothing.
`field_vm_op_arms_disc` drove the `4C EA` and `4C 52` rows off the disc's own
bytecode for as long as they sat here. The bulk version of that grep is a
measurement: build every engine integration test instrumented, export each
alone, and join each against the never-entered set (<a
id="the-fastest-converter-is-the-test-corpus-run-under-coverage"></a>about the
cost of one canonical union). A hit is a candidate, not a promotion - only a
test that drives the row through the path a host calls converts it. Declined as
executors of the other kind: the move-VM census tests (a `NullHost`),
`stream_file_real` (the test-only `StreamFileHost`), and `scene_chain_e2e`
(calls `SceneHost::bgm_seq_bytes` itself; `FUN_800243F0`'s tag sits on
`SceneHost::music_bank_entry_bytes`). A promoted oracle that is not pad-driven
joins the list with the L3 members' disclosure (record-seated, driven through
the ordinary engine path), and it counts sites, not disc occurrences.

## Traps when reading a figure

| Trap | What happens | What to do |
|---|---|---|
| <a id="a---release-export-cannot-tell-never-called-from-inlined"></a>`--release` export | `-C instrument-coverage` emits one counter per function; an optimised build inlines small ones and leaves the out-of-line record at zero. Measured: `advance_slice` 40 executions on the default profile against 0. | Re-measure an (a)/(b) row on the default profile. A (c) row is unaffected: its evidence is the source-side caller scan. |
| <a id="a--p-scoped-export-reports-one-crate-however-many-it-ran"></a>`-p`-scoped export | `cargo llvm-cov -p <pkg> --test <name> --json` scopes the report to that package's sources. A ladder whose yield is in other crates reads as changing nothing. | Run with `--no-report`, then a bare `cargo llvm-cov report --json` over the profiles. |
| <a id="a-ladder-that-fails-and-a-ladder-nobody-exported-are-the-same-line"></a>partial union | The `PARTIAL UNION` line names members with no `cov-*.json`; a member nobody exported and one whose run failed look the same. | Read the line against the export run's log. A red member silences every row it converts. |
| <a id="a-worktree-export-is-a-disc-free-export-unless-the-data-is-found"></a>worktree export | Most members find `extracted/` and `saves/library` by relative path, and `critical_path_replay` / `minigame_replay` off the compile-time `CARGO_MANIFEST_DIR`. In a worktree they skip-pass and still export. | Newer members honour `LEGAIA_EXTRACTED_DIR` / `LEGAIA_SAVES_LIBRARY`. For the rest, run from a shadow crate directory whose `../..` links the real data. A member that found its data prints no `[skip]` line. |
| dirty export | An export built partly before and partly after a source edit mixes two line maps for that file. | Export from a clean tree; a member whose own test file changed can be re-exported alone. |
| stale export | A union that mixes exports from an older tree with fresh ones scores each old export against today's line map. A function that moved reads as never entered (the tutorial machine `801f6b70` / `801f747c` did), and a new function has no record in it at all. | Re-export every member whose code paths changed before reading a row; treat a never-entered row as a claim until a fresh export of the ladder that should enter it agrees. |
| <a id="a-tag-between-two-functions-is-scored-by-the-next-function-that-has-regions"></a>tag between two functions | `FileCoverage.verdict_at` falls through to the next span at or after the tag. The three `mode_init_bare` tags inherited a later function's "executed" and read as disclosed-anchor-executed. | Treat a "disclosed `NOT WIRED` anchor executed" row as a claim: confirm a caller exists. |
| <a id="a-module-tag-answers-for-its-file-not-for-its-routine"></a>module tag | A `//! PORT:` tag reads as "something in this file executed". A function-level tag in the same file now decides; the module tag is consulted only for an address that has none. A `type` anchor does not silence it. | `FUN_801CFA48` read entered only because a sibling borrowed the file's `RetailTrig` LUT. |
| <a id="the-other-way-that-category-misfires-a-disclosure-about-one-arm"></a>disclosure about one arm | The `NOT WIRED:` marker is anchor-level. Written about one branch, it disclaims the whole routine. | Write a gap in an arm's data as prose. `FUN_801DBF9C` (the party cast trigger) runs on every pre-cast expiry; only its `spell_id < 0x25` arm lacks the overlay table at `0x801F4E64` / `0x801F4EDC`. |
| first-site attribution | The report emits one row per address carrying `sites[0]`. `8002174c`'s row names `apply_morph_weights`, while the address is live through `MorphWeightEnvelope::tick`. | Read the anchor list, not the row's symbol. |
| file-scoped tags | A `//!` tag, or a `///` tag on a data `struct` with no `impl`, gets a file-wide verdict: "does anything in this file run". It can produce pseudo-entries: the seven `engine-vm/src/lib.rs` actor-VM addresses read entered while only `Position::new` executed ([`vm-inventory.md`](../subsystems/vm-inventory.md#ported-but-inert)). | Re-key the tag onto the implementing function. A tag above a `const` anchors to the item ([`port-catalog.md`](port-catalog.md)); `80037174` sits on `pub struct CutsceneNarration`, and `801d603c` on `choice_panel_draws_for`. |
| group cells | A cell that names the *screen* an address is drawn on credits every routine on it. | A rung that reaches a screen is not a rung that reaches the code on it. |

Three addresses moved from entered to never entered under the module-tag rule:

| address | bucket | why |
|---|---|---|
| `801cfa48` | (a), promoted | Wired on both battle hosts (`World::active_effect_ribbons`); no pad ladder drives a move program issuing op `0x42`. `effect_ribbon_carriers_real` stages all four shipped carriers (PROT 0923 / 0934 / 0957 / 0964) through `World::spawn_summon` and `World::tick_summon`, and is a canonical member under the promoted-oracle disclosure. `801d0290` is the same gap: the ribbon is that generator's only consumer. |
| `801d9110` | (a), converted | `pause_learned_content_ladder` seeds a learned field heal, MP and a hurt lead, confirms caster and spell by pad, and requires the phase the spell's `+2` flag selects plus an HP rise. |
| `801dba90` | (d), converted | `reward_banner`, live only through the Muscle Dome session's reward path. Retail reaches the routine from nowhere ([`battle_cast_dispatch.rs`'s note](#engine-vm)), but the minigames page composes its victory banner through it; `dome_ladder_and_hub_real` plays a contest to `won` and requires the banner. |

<a id="what-a-pad-only-ladder-structurally-cannot-execute"></a>

## Code a pad-only ladder cannot reach

The headless ladders drive `BootSession`, which constructs no renderer, no
audio device and no draw list. Each exclusion below is a fact about a harness,
and each has a union member that lifts it.

| Exclusion | Why | What lifts it |
|---|---|---|
| draw-list builders (`engine-ui`) | `crates/engine-session/src/session.rs` names neither `engine-ui` nor `engine-render`. | `play_compose_ladder` (`crates/web-play/tests/`) drives the play page's `LegaiaRuntime` by pad and composes its whole per-frame read surface. |
| `engine-render` | A hard wgpu link `web-play` does not carry. | A spawned `play-window` run: `LLVM_PROFILE_FILE` is inherited by child processes, so a test that spawns `CARGO_BIN_EXE_legaia-engine` gets the child's profile merged into the export. |
| `bin/`-resident code | No `#[test]` can *call* into a `bin/` target. | The same spawn route: a ladder that runs the subcommand covers it. The native window's composition is library code (`crates/engine-shell/src/window/`). |
| native minigames | The window opens each from `WindowEvent::KeyboardInput` (`Ctrl+K` dance, `Ctrl+U` how-to, `Ctrl+L` fishing, `Ctrl+O` slots, `Ctrl+M` Muscle Dome, `Ctrl+B` Baka, `Ctrl+P` prize exchange); `--pad-script` writes a pad word and that handler never runs. | `--key-script` (`TICK:KEY`, `TICK:Ctrl+KEY`), composed with `--pad-script`; `native_minigame_ladder` asserts each rung's captured frame differs from the same tick with nothing open. Needs a display. |
| the standalone minigames page | Neither `minigame_replay` nor `play_compose_ladder` drives it. | Its own oracles in `crates/web-play/tests/`. |
| the BGM route | No pad ladder holds a `BgmDirector`: `critical_path_replay`, `minigame_replay` and `play_compose_ladder` never call `SceneHost::route_bgm_events`, and the `BootSession` ladders set `enable_audio: false`. Every `0x35` sub-op arm and the mixer path are unentered by construction. | `scene_bgm_transition_ladder` and `crates/engine-audio/tests/audio_session_ladder.rs` (through `legaia_engine_audio::TestAudioSink`). They are session-shaped, not pad-driven. |
| `mdec` | The play page has no STR playback (its FMV arm auto-skips). | A spawned `play-str` run. |
| render-pass callers | A row whose only callers are render passes needs a **composing** ladder; no headless fixture reaches it however deep it walks. | See [the fog rows](#a-render-pass-row-needs-a-composing-ladder-not-a-deeper-one). |

What a headless `BootSession::tick` does run: the naming prompt's pad edges
(`World::step_name_entry_frame`, so a run that only ticks crosses the opening's
op `0x49` - see the [full-game ladder](full-game-ladder.md#seeding)), and the
world side of the hosts' frame tail through `World::step_world_frame_tail` plus
`World::step_field_vram_effects`: the pending move-FX seat, the three effect
scene-graphs, the battle effect-script spawns, the ANIMATE cues and the
scripted VRAM effects. What the tail hands back for drawing is dropped, and the
summon-spawn request is left on the world for a host's mesh seat.

<!-- BEGIN engine-core -->

## `engine-core`

`engine-core` carries the largest crate share of the never-entered set. Every
address in it has a row below except the ones a refresh has just added -
see [the unverdicted rows](#rows-a-refresh-added-and-nobody-has-bucketed-yet),
which is where an address goes the day the export first reports it.

Per-bucket totals are not written here: they are a function of every row at
once, they rot with every ladder that lands, and `replay-port-coverage.py`
recomputes them each run.

<a id="the-escape-pair-reads-as-a-contradiction-and-both-halves-are-true"></a>

### Escape pair

`801e791c` is filed NO-LADDER below while the `engine-vm` table further down
says the flee roll is "ladder-covered
(`crates/engine-core/tests/battle_flee_ladder.rs`)". Both statements hold, and
the join between them is the denominator: only the test binaries named in
`CANONICAL_LADDERS` (`replay_port_coverage/ladders.py`) are in the union, and a
ladder that seats the player by building a `World` by hand measures a different
thing however pad-driven the rest of its run is. `CANONICAL_LADDERS` is the only
statement of membership; this page deliberately does not restate it, because a
ladder joins the union by being added there and a copy here would go stale the
moment one is.

So "a pad ladder drives it" and "no run in the denominator entered it" are
different claims, and a row can satisfy the first while failing the second. For
such a row the fix is not a new fixture: it is promoting an existing seeded
oracle into the canonical set, or driving the same content from a ladder that
is already in it. Rows of that shape name their existing driver.

<a id="host-dead-and-what-an-anchors-scope-was-hiding"></a>

### HOST-DEAD rows and anchor scope

Every row here now carries a `NOT WIRED:` disclosure naming its own
prerequisite, and the way they got one is the reusable part.

Each was `live` for a reason that had nothing to do with the routine: its tag
was file-scoped, by one of the three routes above, and a file-wide verdict
answers "does anything in this file run", not "does this port run". Two
consequences, and the second is why the rows sat here:

- the address reads `live`, so `--live-audit`'s *undisclosed inert ports*
  section cannot see it, however dead it is;
- a truthful disclosure on it becomes unwritable, because the stale-tag
  test reads the same file-wide verdict and would report the disclosure as a
  false accusation.

The fix was a per-anchor re-key: each `PORT:` tag moved onto the function that
implements that address, with the disclosure on the same item. The data
descriptors the tags used to sit on keep a `REF:` pointing at the new home, so
the address is still findable from the shape it describes. Where no function
existed to key onto - `FUN_80020038`, whose port was a values-only `const` -
the missing half of the routine was written instead: `DrawEnvInit::stores`
carries the three *pair offsets* the values are stored at, which a value-only
descriptor drops.

| group | n | addresses | why |
|---|---|---|---|
| `cd_dma.rs` | 1 | `8003dda0` | **Re-verdicted `REPLACED-BY`** - see below. `ProtCdDmaHost` is constructed only inside `#[cfg(test)]` and the disc-gated `cd_dma_real_prot` test; no crate outside `engine-core` names `cd_dma`, and `overlay_loader`'s only non-test implementor is that same test-only host. Six sibling addresses have left this page - see below. |
| `stream_file.rs` | 2 | `800559ec` `80055ac8` | **Re-verdicted `REPLACED-BY`** - see below. `StreamFileHost` has exactly one production mention - its own `impl` line. Every construction is a unit test or the disc-gated `stream_file_real` oracle. Three sibling addresses have left this page - see below. |
| `mode.rs` | 4 | `80017978` `80025eec` `80025f2c` `80025f74` | Closed: `mode::ModeSeat` wraps `ModeDriver` and `engine-session`'s `BootSession` owns one, driving it every frame; `World::tick` resolves `runs_master_frame_driver` (and so `per_frame_stage`) on every host. |
| `prize_exchange.rs` | 1 | `801dc1cc` | Closed: `World::try_arm_prize_exchange` (op-`0x49` sub-op 7) stages the session and `MenuRuntime::tick` drives it on both hosts; the koin1 interaction oracle `prize_exchange_disc.rs` reaches it from a real record. |
| `scene_name_sync.rs` | 1 | `8001d7f8` | `sync_scene_name` is called only from that file's tests. Two anchors share the address - the `fn` and a `//! PORT:` module tag - and it is the module tag that carries the liveness verdict, so both need the disclosure. |
| `save_select/card_io.rs` | 1 | `801e3294` | Closed: the same flow keeps a `CardIoMachine` for as long as a card screen is up and advances it through `card_frame_tick` each frame, with the poll status taken from the host's own block backend. |

Three of these name routines that are heavily used on the disc, so the gap is a
port that is not reached rather than a port of dead code. A five-form
[address-reference scan](address-reference-scan.md) puts `FUN_8003DE7C` at 127
`jal` sites spanning `SCUS_942.54` and eleven overlay images, `FUN_800558FC` at
four (two in SCUS, two in the battle-action overlay), and `FUN_80025EEC` in
twelve slots of the game-mode table at `0x8007078C` - every other entry, which
is the odd-indexed per-frame modes the port's own tag claims.

<a id="replaced-by-rows-are-not-reach-work"></a>

#### `REPLACED-BY` rows

Most of the `cd_dma.rs` / `stream_file.rs` cluster carries `REPLACED-BY:
crate::scene::ProtIndex`: a synchronous whole-entry read has nothing left to
wait for, so the CD-DMA read's 127 `jal` sites are a heavily used *retail*
routine whose job the port does by construction. The battle party panel's
label-actor lifecycle is the same shape one layer up
(`legaia_engine_ui::battle_hud_draws_for` rebuilds every `TextDraw` from the
live model each frame). A `REPLACED-BY` row is in neither half of the wiring
ratio ([`port-catalog.md`](port-catalog.md)). The rows that keep a
`NOT WIRED:` disclosure - the CD-DMA entry point, `read` / `close` in
`stream_file.rs`, the `DRAW_ENV_INIT` values, the field load-entry plan and the
party panel's label build - are `--live-audit`'s declared wiring worklist.

Two call-graph properties surfaced in the re-key. `StreamFileHost::seek` was
the workspace's only in-tree definition of that name, and the receiver gate
declines to resolve a one-definition name, so every `File::seek` linked to the
retail seek shim in both graphs; it is `seek_bytes` now. The mirror case keeps
six rows permissively `live`: `read` and `close` in `stream_file.rs`, and the
four handler addresses keyed to `mode::per_frame_stage` through a `.tick(`
collision on `ModeDriver`. The receiver-gated graph calls all six inert.

<a id="the-mode-driver-seat-and-why-scene_mode-cannot-be-the-bridge"></a>

### Mode-driver seat

"The hosts bypass the mode table" reads like architectural drift - the port
reimplements retail's top-level dispatch spine and then runs its own. It is
worth stating precisely what retail's spine is before proposing a seat,
because the disassembly settles two of the three questions the framing raises.

Retail's `main` (`FUN_80015E90`, `0x8001615C..0x8001620C`) is a mode-table
loop and nothing else:

```text
  mode = gp[0x524];  if (mode < 0) exit
  loop:
    handler = *(u32*)(0x8007078C + mode*24 + 0x10);  handler()
    if (gp[0x524] != gp[0x494]) { <mode-change edge> }
    if (gp[0x524] >= 0) goto loop
```

So the mode dispatch is genuinely the outermost level, the per-frame handlers
([`per_frame_stage`]) are the middle one, and the master frame driver
`FUN_80016444` is what a handler calls. The port has the middle level's *shape*
in `per_frame_stage` and the inner level wired to every host as `World::tick`
(tagged `FUN_80016444`, with the split spelled out at its own site). The outer
level is what has no seat.

The seat is taken on both hosts, and two of the three blockers this page named
were gone before it was. `engine-session`'s `BootSession` owns a
`mode::ModeSeat` and drives it once per frame from `tick`; the browser play
page's `LegaiaRuntime` owns one too and reconciles it from its own frame path.
`docs/subsystems/boot.md` ([the port's
seat](../subsystems/boot.md#the-ports-seat-at-the-mode-table)) carries the
shape. What made it takeable:

- The mode map is not lossy. `ModeDriver::tick`'s first act is
  `world.mode = self.scene_mode()`, and that resolves the `(GameMode, warp
  sub-id)` pair through `GameMode::scene_mode_with_warp`, so a running
  fishing / dance / casino / duel session is not dropped into `Title` on the
  frame a host takes the seat. The bridge this page called "a missing join"
  landed as `mode::WARP_SUB_ID_ADDR` plus that method, pinned at both ends
  (writer: the field VM's `0x3E` arm at `0x801E07B0`; reader: mode 24's init at
  `0x80025A14`).
- The direction that stays lossy is the other one, and the seat handles it
  rather than avoiding it: `ModeSeat::adopt_scene_mode` stages the sub-id
  alongside the word whenever the scene mode it is adopting maps to
  `OTHER MODE`.

The Muscle Dome sentence on this page over-read its own evidence and is
corrected here. `dome_leg_ends_on_ko_real` asserts that the arena overlay's
one game-mode store writes `BattleInit` - that is a dome *round* handing off
to an ordinary battle, which is the negative result the test exists for. The
dome *hub* is PROT 0977, warp sub-id `5`, entered by mode 24 like the other
four; "not `OtherMode` at all" is true of the round and false of the ladder.

**The mode-change edge is wired**, and it is the half with observable
behaviour. Retail's `0x800161B8..0x80016200` runs a fixed sequence on every
transition: the CD read-wait poll `FUN_8003DE7C`, an overlay wait
`FUN_8003ED04`, the mode-transition routine `FUN_80016230`
(`engine-render::mode_transition`), `FUN_80058104(0)`, the pad-report
re-publish `FUN_8001822C` (`engine-system::input::set_pad_reports`), and clears
of `gp+0x3D8` (the frame-begin-skip flag), `gp+0x538`, `0x8007B938` and
`gp+0x55C`. The seat performs the two pad clears - through
`InputState::clear_edges`, so the button that caused a transition is not
re-delivered as the first input of the mode it opened - and the frame-begin-skip
clear. The pad half is applied only to a transition a host performs
synchronously, because the port publishes the frame's pad *before* the tick
where retail polls it *after* the edge; the boot page carries that ordering
note. The rest are device-layer calls the port replaces.

Two readings of that block are corrected while it is being cited: it holds
four clears, not three (`0x8007B938` at `0x800161F4` sits between
`gp+0x538` and `gp+0x55C`), and the `gp+0x564` / `gp+0x494` stores that close it
are *copies of the new mode word*, not clears - `gp+0x494` being the
previous-mode cell the loop's own `bne` compares against.

**Holding a seat is not the same as driving it**, and the difference is
invisible in the word. Both hosts also enter two INIT modes by hand -
`MAIN INIT` at field entry and `CARD INIT` on the pause-menu open - through
`ModeSeat::enter`, which resolves the INIT column's plan and hands the word to
the mode's RUN sibling before it returns. So an INIT mode never appears in a
sample taken after the call, on either host, and a host that reached
`MAIN MODE` by letting `adopt_world_mode` follow the world's scene mode walks
the same chain of words as one that entered `MAIN INIT` first. What it
does not do is take the extra mode-change edge, which is what
`engine-shell/tests/mode_seat_host_parity.rs` compares: it drives both hosts
over one ladder (field entry, menu open, menu close) and asserts the chains
and the edge counts match.

**What is still owed**, now that the seat exists:

- the residency model. `ModeSeat::enter` resolves the INIT column's staging
  plan and performs each mode's own hand-off store, so `mode_init_stage`,
  `other_warp_init_stage` and `mode_init_bare` are walked - but nothing loads
  an image at a base and calls the entry the plan names, which is
  `crate::overlay_loader`'s gap, not the seat's.
- nothing, on the frame-begin skip's side. `World::clock.frame_begin_skip`
  has a consumer on a host (the seat clears it on every edge and
  `ModeDriver::tick` reads it) and no writer outside tests, which is retail's
  shape too: the flag's only setter, the toggle at `0x80018850`, sits in
  `FUN_8001822C`'s tail behind `beq v0,zero` at `0x800185FC` on the dev-build
  word `_DAT_8007B98C`, zero on retail. It is a debug pause (R1 held, Start
  pressed), so the "a skipped frame runs no frame-end pass" law is unexercised
  by any retail playthrough, not by a missing wire
  ([`live-audit-triage/clusters-camera-indexed.md`](live-audit-triage/clusters-camera-indexed.md#worldclockframe_begin_skip-has-no-producer-because-retail-has-none)).

**One of the laws in that unreached shape is a live gameplay divergence**, and
it is the reason the family is worth more than its four rows. Mode 23 CARD is
what every menu-open capture holds, and `per_frame_stage` records that its body
replaces the master frame driver rather than parameterising it. The
disassembly is unambiguous: `FUN_80025F74` is frame-begin -> `FUN_80017978` ->
frame-end, and `FUN_80017978` (`0x80017978..0x800179BC`, eighteen instructions)
calls the debug chord, the card actor's `+0x0C` handler and the dev HUD - there
is no `jal 0x80016444` in it. So retail runs no actor tick pass, no render
pass and no display flip while the pause menu is up.

That law is now in `World::tick`: it resolves
`mode::runs_master_frame_driver` off its own `SceneMode` and suspends the
effect pool, the move VMs, actor physics, the handler-actor pass, the actor
motions, the banners, the narration roller, the text balloon, the register
ramps and the scripted countdown when the answer is no. What is left is a
host-side asymmetry in the *other* direction: neither shipped host ticks the
world at all while its menu owns the frame, so both freeze more than retail
does - retail keeps the CARD handler's frame-begin and frame-end passes
running, and those are where the timed sound release and the cadence resolver
live.

### HOST-DEAD, disclosed

Same verdict, already stated in the source. No further disclosure work; they are
listed so the bucket count is the whole of what no host reaches.

| group | n | addresses | why |
|---|---|---|---|
| `card_bu_io.rs` | 4 | `801e0598` `801e3d68` `801e380c` `801e435c` | **`REPLACED-BY`** `legaia_save::emu::CardView` + `legaia_save::card` - out of the wiring denominator, not owed a host. |
| `ambient_emitter.rs` | 2 | `801d5d60` `801d6058` | Since closed both ways. `801d6058` has a producer - `World::install_field_scene_elements` seats the emitter on every cold field entry, so any field ladder enters it. `801d5d60` (and `801d5c08`) were duplicate ports: every allocation from their templates is the hop-arc family, ported and live as `field_ledge_hop_arc::{advance_hop_arc, release_watcher_tick}`, so the element-channel copies were deleted rather than wired. |
| `camera_rel_glide.rs` | 1 | `8002149c` | No producer for the family's 20-halfword spawn record. |
| `card_flow.rs` | 1 | `801e13b8` | **`REPLACED-BY`** `legaia_save`'s synchronous card writer - out of the wiring denominator. |
| `effect_ribbon.rs` | 1 | `801cfa48` | Wired: the op-`0x42` carriers arm it and both battle hosts draw `World::active_effect_ribbons`. Not reached - the "since reached" this cell carried was a module-tag credit; see [the module-tag note](#a-module-tag-answers-for-its-file-not-for-its-routine). |
| `field_save_screen_actor.rs` | 1 | `80024190` | **`REPLACED-BY`** the save screen as host screen state - out of the wiring denominator, not owed a host. |
| `scene_transition_actor.rs` | 1 | `80021934` | Since wired: `SceneHost::tick` parks every named transition and overworld-portal crossing in `SceneTransitionHold`, ticks the actor while the departing scene runs, and commits on its mode-2 hand-off, so any ladder that crosses a door enters it. |
| `morph_weight_apply.rs` | 1 | `8002174c` | Since wired: `MorphWeightEnvelope::tick` steps from `World::tick_handler_actors` over every `4C D8` actor, and `apply_morph_weights` poses the mesh through `World::morph_weight_posed_tmd` on both hosts (see [the two-halves table](#a-wire-is-two-halves-and-a-refresh-can-enter-only-one-of-them)). |

Two groups have left this table by being entered, and neither was wired to get
there. All eight `save_subscreen.rs` bodies run - three from `SaveScreenFlow`'s
own card-rack ticking and five from `save_subscreen_ladder`, whose gate was the
entry context rather than a pad stream (see
[below](#the-five-sub-screens-were-behind-an-entry-context-no-host-constructs))
- and `world/field_movement/locomotion.rs`'s `800467e8` runs from the driven
walks. The wiring claim underneath the first is unchanged: no host opens a shop
through that machine, which is `--live-audit`'s row and not this page's.

#### Per-row wiring verdicts for this table

Five of these rows are the ones a drain pass is most often pointed at, and the
answer for all five is the same shape: a named prerequisite capability, not
a missing call. Recorded per row so the decision is not re-derived:

| rows | verdict | the capability that is missing |
|---|---|---|
| `card_bu_io.rs` x4, `card_flow.rs` | already `REPLACED-BY` | nothing - the tree re-verdicted these; a drain pass that re-opens them is counting work that will never be done |
| `shop.rs` `801db7f4` `801dbd94` | resolved | `MenuRuntime::quantity_session` installs the retail stepper when a list stages a stack and takes the pad for the screen; `ShopConfirm` is not reached from the shop flow. See [shop.md](../subsystems/shop.md#the-quantity-screen-is-a-stepper) |
| `morph_weight_apply.rs` `8002174c` | resolved | the spawn site exists and is hosted: field-VM `4C D8` -> `FUN_801D77F4` -> descriptor `0x8007068C`, seated by `World::spawn_morph_weight_actor` |
| `effect_ribbon.rs` `801cfa48` | resolved | the move VM's op-`0x42` carriers arm it and both battle hosts draw its mesh through `World::active_effect_ribbons` |
| `scene_transition_actor.rs` `80021934` | resolved | the deferred drain: `SceneTransitionHold` holds the parked request for the `0x46`-frame countdown with the departing scene ticking and the player engaged, so a door's exit fade lands before the switch. The streaming half stays with the `Scene` load |
| `field_save_screen_actor.rs` `80024190` | **`REPLACED-BY`**, taken | see [the verdict below](#the-save-screen-actor-is-a-replacement-not-a-wire) |

<a id="the-five-sub-screens-were-behind-an-entry-context-no-host-constructs"></a>

#### The five sub-screens

`SaveScreenMachine::new` takes a `SaveEntryContext`, and the context decides
which sub-screen the flow opens on. `SaveScreenFlow` - the only production
constructor in the workspace - passes the card context and nothing else, so
four of retail's five contexts have no host at all, and every sub-screen behind
them is unreachable however a pad is driven.

`save_subscreen_ladder` takes the chain that is a real retail entry:
`SaveEntryContext::ShopEntry` is the op-`0x49` record's own kind byte
(`0x00`, `0x801DC89C`) and opens on the mode select, whose Sell row walks to the
quantity spinner and back and whose Quit row walks to the terminal screen and
exits the flow. Three bodies, by pad, through the dispatcher. The other two
(`tick_pad_release_wait`, `tick_party_picker`) have no predecessor this module
ports, so the ladder writes the screen id - which is what retail's own
transition is, a store - and then drives each body by pad to both of its exits.

Each rung asserts the body's observable product: the screen it moves to, the
exit code it writes, or the effect it asks the host to perform. What the
conversion does not establish is the wiring: no host constructs
`ShopEntry`, `PostSave`, `CasinoPrizeCounter` or `DebugParamEditor`, and that
gap is unchanged.

<a id="the-save-screen-actor-is-a-replacement-not-a-wire"></a>

#### Save-screen actor

`80024190` was the page's closest call, held open by the disclosure's own
alternative ("a deliberate decision to model the swap latency"). It is settled
against bytes now, and the swap-latency option has no consumer: the engine's
own mode-seat entry asserts that CARD INIT stages no overlay request.

The routine is reached only as a function pointer - a five-form sweep of the
disc returns one reference, the handler word of the actor template it is the
`+0x08` of, and no `jal`, `j`, branch or `lui` pair anywhere. Its eleven states
order three things: two overlay loads through `FUN_8003EBE4` plus the five
queue waits that poll them, one slot-B image pick, and one call into the save
UI. `overlay_loader` already carries `FUN_8003EBE4` as a replacement (on-demand
PROT resolution), so eight of the eleven states sequence a mechanism the tree
has already ruled nobody is owed; the engine resolves a PROT entry when it
needs the bytes and has no RAM window to page into, which also means there is
no mid-swap frame for the cover fill to hide.

What remains is the mode bounce (states `0` and `10`) and the UI (state `4`),
and both are live Rust: `BootSession::open_field_menu` writes `SceneMode::Menu`
and enters `GameMode::CardInit` through the mode seat, then
`FieldMenuSubsession::build` opens the Save / Load row on the running field
session and `SaveScreenFlow` runs the card half. Both shipped hosts own that
flow.

The decoded state walk, the cover-fill depth arithmetic and the jump table stay
in the module as the measured spec of the retail beat - a replacement retires
the wiring obligation, not the RE.

`800467e8` is the one to read before proposing a wire. `remap_pad_direction` is
a faithful port of the retail 45-degree camera-relative pad remap, and the tag
declines to route the live pad path through it because the two implementations
agree on every even `rot` - that is, on every camera a retail field scene
installs. Wiring it would be a provable identity, which is worse than the gap.

### NO-LADDER, harness-blind

Wired, and reached in real play on a host the ladder harness cannot execute.
The composition ladder converted the rows whose host is the browser *play
page*; `native_minigame_ladder` converted the rows whose host is the native
window; `page_compose_ladder` converted the browser cards page's
directory walk and the dance page's sting rows; `dialog_picker_ladder` and
`fmv_handoff_ladder` converted the two native rows whose blocker was scene
content rather than an entry point.

| group | n | addresses | host |
|---|---|---|---|
| `engine-audio::sfx.rs` | 1 | `80065034` | Converted by `native_minigame_ladder` rung 9, through a different producer than the cell named: the slot machine's reel motor, a directly keyed voice (`World::take_sfx_voice_keys` -> the native director). The rung is the one run without `--no-audio` and seeds the coin bank so the machine spins; it skips on a machine with no output device. The dome tally's key-on (`801d1288`'s consumer) is still taken only by the native minigame side-channel and the standalone minigames page |

One row moved rather than converting. `801d5510` (the shop's buy-quantity panel) is not a *host* gap: the missing native window-35 painter that
its column called for is written, so the kernel is a both-hosts panel and
what enters it is either host driven to the buy-quantity phase. It sits in
[the `engine-ui` table](#engine-ui) with its history, which is worth reading -
the column was wrong twice, and the second correction was a wire.

### Converted by `native_minigame_ladder`

Everything the native window paints for a minigame. Each was dark for the same
reason - `--pad-script` cannot open a surface the keyboard handler owns - and
all of it executes under one ladder now.

| group | n | addresses | what runs it |
|---|---|---|---|
| `dance/` (HUD + banner) | 7 | `801d231c` `801d3e28` `801d32f8` `801d2524` `801d2d98` `801d2f38` `801d387c` | `40:K`, then judged face-button presses |
| `fishing_chrome.rs` | 4 | `801d03b0` `801d78c0` `801d74b0` `801d70ec` | `40:L` + a cast; the venue panel needs `P`. A sixth address, `801d7a5c`, was credited here and this rung does not enter it; `world_frame_tail_ladder` does - see [its route](#rows-no-ladder-converts-and-why) |
| `fishing_actors.rs` | 3 | `801d2050` `801d2278` `801d4948` | the same run's wander / line / celebration actors. A fourth address was credited here and is not converted - see the note below |
| `minigame_floor.rs` | 2 | `801d2a10` `801d6028` | the fishing venue's floor solve |
| `baka_fighter.rs` (digit strips) | 3 | `801d6a18` `801d6f44` `801d69e4` | a duel played to a **player win** - a lost match installs no tally and two of the three stay dark |
| `dance_tutorial.rs` | 1 | `801d0750` | `40:U`, the Disco King how-to |
| `fishing/prize.rs` (prize row remainder) | 1 | `801d092c` | a **committed** prize purchase; the panel alone stops one gate short |
| `crates/engine-shell/src/window/field_render.rs` | 1 | `8001ada4` | any spawned `play-window` frame loop |

**`801e6f70` left this ladder.** It was credited to `40:O`, whose empty-bank path bought coins through the quote; `O` now arms the mode-24 door warp like every other launcher, and the routine is the coin counter's entry panel, which runs only while op-`0x49` sub-op 6 has the counter open (`engine-core::field_submode_screen`). No native ladder rung opens that screen.

`801d765c` was credited to rung 1 and is entered by rung 8. Rung 1 opens
the fishing minigame and the wander actor runs, but
`tracked_point_separation` is not on that path: its only production caller is
the native window's fishing developer readout, behind
`debug_readout_visible(dev_menu.is_some(), held)` - the dev menu open *and*
the pack-debug modifier held on the same frame the HUD draws. Rung 8 is the
rung that gate names: `LEGAIA_DEV_MENU` on the child, `40:L`, and R2 held
(the raw word's `0x0200`, which the packed word carries as `0x0002`). It is
scored against the same run without the held bit, and every pixel that
differs must sit in the readout line's stage band.

The way it was mis-credited is the general one: the cell named the *screen*
the address is drawn on, and a rung that reaches a screen is not a rung that
reaches every routine on it - the same distinction the two rows below draw
for the duel tally and the prize cap. Three addresses in the group did
convert, which is what makes a group cell dangerous: it reads as one verdict
and is four.

Two of these are worth reading as a pattern rather than as rows. `801d6a18` /
`801d6f44` and `801d092c` were not blocked by the entry at all - the duel HUD
and the prize panel were both plainly on screen while they stayed dark, because
the drawers sit behind a *won* match and the cap behind an *afforded* row. A
rung that reaches the screen is not a rung that reaches the code on it, and a
screenshot cannot tell the two apart.

<a id="no-ladder-content-not-driven"></a>

### NO-LADDER rows for undriven content

Wired through `engine-core` and reachable by a headless ladder in principle -
these were the rows a new or deeper fixture would convert. (The composition
ladder converted the battle-HUD row bake, the dialog-atlas bake, a `4C 60`
stamp, a scripted CLUT-cell arm and the effect-script reader; the rows below
are what it did not reach.)

All but one are closed now, and the `reach` column is kept rather than deleted
because what closed each one is the useful part - the note under the table is
about the cells that outlived their own fixtures.

| group | n | addresses | what reaches it |
|---|---|---|---|
| `screen_fx.rs` | 10 | `801de4c8` `801f8d4c` `801f811c` `801f8004` `801f7a9c` `801f88fc` `801f8e6c` `801f849c` `801f8f28` `801f8a34` | Closed: `chapter1_frontier_ladder` enters all ten - a scene whose script spawns an iris mask, letterbox or image panel is exactly what its scene walk drives. |
| `fishing/` (session kernels) | 6 | `801d5298` `801d0474` `801d0f5c` `801d26cc` `801d3db4` `801d746c` | Closed: `fishing_pond_ladder` casts, matches the reel cadence and lands a catch (the point credit, the band roll, the species spawn, the cadence), and `fishing_tackle_pick_ladder` adds the two picker screens it could not reach - see the note below on why a second ladder was the only way |
| `muscle_dome/` | 4 | `801cf074` `801d1184` `801d1510` `801d9bbc` | Closed, and `801d9bbc` closed elsewhere: the export enters it through its second anchor, `engine-battle-vm::battle_value_readout`'s per-handle step, which the battle numerals now run on both hosts. Its `muscle_dome/hub.rs` anchor still has no producer, and an address-level verdict cannot say so - see the anchor note above |
| `baka_fighter*.rs` (tally + intro) | 4 | `801d6710` `801d239c` `801d2a28` `801d59d4` | Closed: `baka_duel_ladder` plays the duel from its intro card to a player win and drains the tally. The door entry is a separate rung and still arms neither |
| `pause_screens.rs` (special Use) | 4 | `801d7e50` `801d8a58` `801d8b90` `801d8d94` | Closed: `pause_special_use_ladder` seeds the bag (no `debug_` helper grants `0x88` / `0x89` / `0x8A`) and drives Door of Light's confirm and Door of Wind's destination pick to their commits |
| `other_game_overlay.rs` | 1 | `801d14b0` | Closed by delegation: `baka_fighter::tally_drain_step` (`801d6710`) is `other_game_overlay::step_scale`, one routine linked twice, so the duel ladder's tally drain enters the anchor. The arena's own driver is still one call away |
| `battle_tutorial.rs` | 2 | `801f6b70` `801f747c` | Closed: `battle_tutorial_ladder` primes the script, walks into a real encounter and drives the box; `training_battle` was never the only route |
| `world_map.rs` | 2 | `800196a4` `801d8258` | Closed by `world_map_render_ladder` - rung 2 taps L1 on the overworld and runs the fade ramp to its mode-12 hand-off, and the horizon-gate rung arms the emitter through `World::tick`. Read the second with its own caveat (see below) |
| `fog_particles.rs` | 3 | `8003f348` `8003f3fc` `8003f86c` | Closed by `fog_page_prims`, a *composing* member of the union. The step is a per-tick session step now (`BootSession::step_field_fog`), so a headless driver of the window's tick body reaches it too; see [the composing-host note](#a-render-pass-row-needs-a-composing-ladder-not-a-deeper-one) |
| `cutscene_narration.rs` | 1 | `80037174` | Closed: `narration_ladder` drives the opening-prologue subtitle roller |
| `world/narration/dialogue_drive.rs` | 1 | `8003cf7c` | Closed: the same ladder drives the inline field-VM conversation path, as opposed to the pre-decoded dialog panel every other ladder drives |
| `world/battle/stats.rs` + `battle_formulas/escape.rs` | 1 | `801e791c` | Closed: `battle_flee_ladder` is a canonical member now, and its first rung is an **assured** escape that leaves the battle |
| `fade.rs` | 1 | `80020b00` | Closed with it: `victory.rs`'s `BattleEndCause::Escaped` arm loads `escape_fade_template()` on the teardown that same rung reaches |
| `world/vm_hosts/field_host/scene_host.rs` (op `4C EA`) | 1 | `8003c7ec` | Closed, and by the third exit rather than by a new fixture: `field_vm_op_arms_disc` already drove the op from the disc's own bytecode and was simply not in `CANONICAL_LADDERS`. See [the promoted-oracle note](#a-third-way-a-row-closes-promote-the-oracle-that-already-drove-it) |
| `equipment.rs` + `world/vm_hosts/field_host/party_inventory.rs` (op `4C 52`) | 1 | `800430ac` | Closed by the same promotion, and it is the sharper of the two: the op's fallback leg only runs when the bag misses, so the row was gated twice over, and the oracle drives the same real instruction under both bag states rather than once. See [the promoted-oracle note](#a-third-way-a-row-closes-promote-the-oracle-that-already-drove-it) |
| `publisher_logos.rs` | 1 | `801cefd4` | Closed: `boot_logos_ladder` (`crates/web-play/tests/`) opens the logo phase on the browser play page and steps the sequencer to its end on a neutral pad, then again with Start. It is the only union member that starts before the title card, which is why one rung was enough |
| `menu_arrange.rs` | 1 | `801d64a8` | Closed: `menu_depth_ladder`'s Items rung picks command-window row 2. It named that step before it reached it - the rung drove Arrange on a bag its own Throw Out leg had emptied, so retail's buzz-on-empty dispatch swallowed the confirm; Arrange runs first now |
| `save_subscreen.rs` (sub-`0x15` list source) | 1 | `801da2a0` | Closed by seeding its gate: `pause_learned_content_ladder` prepends one Seru spell to the lead record (plus the Ra-Seru the list length is gated on) and drives Status -> Cross -> the page's latch/exchange by pad, and the exchange reaches the record |
| `menu/window_painters.rs` (window 37) | 1 | `801d5944` | Closed: `menu_depth_ladder`'s sell rung drives the root picker's Sell row to the quantity screen. It was a pure reach gap on both hosts - `sell_quantity_draws_for` has one call site both hosts reach (`legaia_engine_screens::shop_window_draws`, filtering window id 37) - and the union's other shop rungs all buy |
| `menu/screens/records_screen.rs` | 1 | `801ed710` | Closed: `play_compose_ladder`'s dev-menu rung taps Square for the Records page and asserts it drew, which is the one row selection the cell asked for |

Every row in the table is converted but one, and that one left as a **gate**
rather than as a fixture (`801da2a0`, the reorder page). Most of the rest were
converted by ladders that already existed and were already canonical while the
table went on naming the fixture each one needed. A coverage export over the
full canonical union confirms it at the level the rows are written at - every
address in the table that a headless ladder can reach at all is entered, the
last two being the fishing menu pair, where the cell claimed a screen the ladder
never opened until one was written for it. The `fog_particles.rs` row was the
last exception and closed last, through a different *kind* of fixture rather
than a deeper one - see the note below it. That is worth more than the row
count, because it is the failure mode this page is most exposed to: a row's
`reach` cell is a claim with no instrument behind it. `--page-audit` checks the
address column against the catalog and says nothing about the prose; nothing
checks that a cell still names work. The cheap guard is to re-read a cell
against `CANONICAL_LADDERS` before quoting it - membership is one grep - and the
expensive one is the coverage export, which is what actually moves a row.

Two of them also close *differently* from the way their cell predicted, and
both distinctions survive the row:

- `801d14b0` is not a second routine. `FUN_801D6710` (the Baka tally drain) and
  `FUN_801D14B0` (the PROT 0977 hub overlay's copy) are twenty-four
  instructions each and agree opcode for opcode, differing only in the
  `lui`/`lw` pair that loads the bypass flag and in the relocated branch
  targets, so the port holds one implementation and the Baka entry delegates
  to it. A ladder that drives either drives the anchor.
- `801d8258`'s horizon params are the *ladder's*, not the disc's. What its
  coverage proves is the chain `World::tick` -> `tick_world_map` -> the arm ->
  the emitter body; whether any shipped scene sets those globals is a separate
  question the ladder deliberately does not answer, and its own test name says
  so.

<a id="a-render-pass-row-needs-a-composing-ladder-not-a-deeper-one"></a>

#### Render-pass rows

The fog emitter is the row that separates "no fixture drives this content" from
"no fixture of this *kind* exists", and the two read identically in the
never-entered set.

Its three addresses sit under `World::fog_render_step`, which was a **render
pass** call when the row was written: the native window made it from its draw
prep and the browser page from its screen-prim assembly, so a headless ladder
could walk the scene that raises the gate and still never touch them.

That premise does not hold, and the reason is a host fix rather than a fixture. The step moved into the session as `BootSession::step_field_fog`,
run once per sim tick: natively from the tick body's frame tail
(`run_sim_ticks` -> `tick_frame_tail_effects`), on the page from
`tick_field_fog_prims`, and for a driver that draws nothing through
`BootSession::fog_render_tick` (the retail-compare battle drives and the
capture seeding call it). So `HeadlessPlayWindow` - the window's own tick body
with no renderer, which `host_frame_parity`'s fogged-field scenario drives
over `vell` - reaches the step without composing a frame. The rule below is
still the right reading of *this row's history*; for the fog emitter today,
any driver of the window's tick body, or of `fog_render_tick`, is a candidate
fixture.

The gate itself is not the gap. `_DAT_8007B854` is raised and cleared by the
field-VM `0x4C` nibble-3 pair, and the [op census](field-op-census.md) finds
both arms widely carried - `[4C 30]` and `[4C 31]` each land in dozens of
scenes, `town01` among them, which is the scene both composing ladders sit in.
What the pool still needs is a spawn: `FogPool::spawn` (`FUN_801D629C`) runs
from the cutscene element path, so the frame the row wants is one where the
gate is up *and* the pool is populated *and* a host is drawing.

So the convert is a rung on a composing ladder - `play_compose_ladder` or a
`play-window` spawn - parked in such a frame, and the useful generalisation is
that a row whose only callers are render passes should say so in its cell:
otherwise it reads as content the next headless fixture will pick up, and no
headless fixture ever will.

The rung existed and was not in the union. `fog_page_prims`
(`crates/web-play/tests/`) drives the browser play page's per-tick
screen-prim assembly - `tick_frame` -> `tick_field_fog_prims` ->
`World::fog_render_step` - over the first scene whose scene-controller record
raises the gate unconditionally, re-derived from the same walk the native
census `fog_gate_census` uses so the two oracles cannot pick different
scenes. It asserts that the page's screen-prim pass carries at least as many
primitives as the pool drew quads and that the uploaded geometry is non-empty,
which is the composing half; the pool's own spawn comes from the scene's
cutscene element path rather than from the fixture. So the three addresses
convert through a ladder that was written, green and unlisted - the
[fourth exit](#a-third-way-a-row-closes-promote-the-oracle-that-already-drove-it)
again, and on the one row the page had called structurally open.

The row is worth keeping for the part that did not change: none of this
made a headless fixture work. `fog_page_prims` converts the rows because
it composes, and the rule the cell now states - a row whose only callers are
render passes needs a drawing host - is what made "which fixture" answerable
at all. What the page got wrong was the second half of the sentence, that no
such fixture existed: the search for one has to include the ladders that are
green and outside `CANONICAL_LADDERS`, because that set is where a fixture
sits between being written and being counted.

#### The op census names both carriers

`8003c7ec` and `800430ac` are the first rows on this page whose bucket turns on
a question about the disc's own bytecode - does any shipped scene carry op
`4C EA` / `4C 52` at a decoded opcode boundary. Nothing here could answer it:
`legaia-engine man-scripts` has a disc-wide walk with the field-VM
disassembler behind `--system-flag-census`, `--motion-flag-census` and
`--op49-window-census`, but each reports one *family* of ops. A byte scan is
not a substitute - that is the false-positive trap the scripted-encounter hunt
already records, where every `0x37` / `0x41` byte in dialog text reads as a hit.

[`field-op-census.md`](field-op-census.md) is the missing instrument, keyed on
an arbitrary opcode and broken out by sub-arm, and it answers both rows:

- **`4C EA`** has three coherent occurrences disc-wide, one per kingdom
  world-map bundle (`map01` / `map02` / `map03`); the `map03` one, partition 2
  record 9, is the reference shape - a named scene change, a self-looping
  jump, the op, then a wait and another self-loop. A scripted hand-off that
  never returns. (An earlier census counted one: its walk ended at each
  record's first text segment.)
- **`4C 52`** has seventy, across twenty-five scenes: it is the chest
  script's item consume, one `0x1F` line into every record that carries it.
  (The census first counted three - `geremi` and the two `ropeway` variants -
  the only sites a walk that ended at the first text segment could reach.)

Both rows are closed now - by
[promoting the oracle](#a-third-way-a-row-closes-promote-the-oracle-that-already-drove-it)
that was already driving both arms off the disc corpus - and the census is
what made them specifiable: before it, neither row could say whether a carrier
existed at all. The `4C 52` row keeps its second gate as well - the op
only falls through to the unequip leg when the bag misses, so the fixture has
to put the item on a character rather than in the bag.

The general rule the census adds to this page: a clean count of zero means
no shipped scene reaches that arm through the field VM's own bytecode, which
moves a row out of `(a)` NO-LADDER and towards `(d)` NOT-PLAYTHROUGH - there is
no fixture to write. A non-zero count names the scene to write one against.

A third row settled the other way. The field-actor timers ask for a script
issuing `0x43 0C` or `0x43 09`, and an earlier census found no coherent
occurrence of either, only incoherent ones inside records its walk had already
desynced in. With the partition record spans corrected, `0x43 0C` has 35 clean
occurrences across five scenes (`town0c`, `balden` and its `balden2` variant,
`deroa`, `station3`) and the cinematic wipe it spawns is entered; `0x43 09` has
zero, clean or total. The tween row is therefore `(d)`: there is no
shipped carrier to write a fixture against.

<a id="the-fishing-pair-a-precondition-is-not-a-screen-and-the-row-was-owed-both"></a>

#### Fishing pair

`fishing_pond_ladder` passes the lure and the rod to `PondSession::new`,
so nothing in it moves a cursor, refuses an unowned lure row or walks past an
unowned rod slot - which is why two kernels the row counted stayed at zero
however deep the pond run went. `fishing_tackle_pick_ladder` takes the
other denominator: it drives both screens by pad over a tackle bag and then
opens the pond on what they returned, so venue 0's band-4 preconditions
(Normal lure, third rod) arrive from the picks rather than from constructor
arguments, and the hooked species is the one the picked lure's own spawn row
names.

The row converts and the wiring question does not, which is the distinction
[the Seru-capture note](#gates-behind-the-b-rows) draws: no host owns either
screen. The native window and the browser play page enter the pond directly
and take the rod from a dev constant; the standalone minigames page takes rod
and lure as `fishing_pond_start` arguments and models no tackle inventory at
all, so `RodLureSelect`'s owned-count probe has nothing to count. Both kernels
say so in their own doc blocks. Read the converted row as reach, and the host
gap as still owed.

Rows left this table through the scene-session ladder
(`crates/engine-scene-host/tests/scene_bgm_transition_ladder.rs`): the BGM
plumbing addresses (`80019898` `800243f0`) and the
scripted CLUT-cell cross-fade arm (`801e4c58`). The BGM rows needed a
`BgmDirector` more than they needed a scene - see the structural exclusion
above - and driving the sub-ops the scenes' own MANs carry, in the order a
transition performs them, is what makes the pause/resume pair falsifiable
rather than independent hook calls.

Driving them surfaced a wiring gap the reach number cannot show, because the gap
is on the far side of the trait. `BgmDirector::reattach_volume` has a default
no-op body, and neither rendering host overrides it - `AudioDirector` implements
`pause` / `resume` / `stop` / `unhalt_pause` and not this one, and the browser
runtime's director matches. So sub-op 8 computes retail's level
(`FUN_80019898`'s `(raw << 15) >> 16`) and every host discards it. The primitive
it would drive already exists
(`legaia_engine_audio::Sequencer::set_master_vol`).

The wire stays declined, but not for the reason first given. That reason was
that `FUN_80019898`'s source global `DAT_8007B6EC` is a session-long constant:
the two stores the dumped corpus holds to it - `FUN_8001DCF8` (`0x8001DEC4`) and
`FUN_8001FFA4` (`0x80020004`), the two cold-reset leaves that clear the
`0x80084140` game-state block - both write `li v0,-0x1`. The mednafen library
falsifies the premise: the word reads `215` (`0xD7`) in the un-ducked states and
the ducked level in the summon states (`161` to `213`, two or three units behind
the live duck cell `_DAT_8007B910`), and every playing BGM record's sequence
volume `+0x58` is that word halved (`parity/tests/mednafen_voice_parity.rs`).
The writer that sweep missed is `gp`-relative: `FUN_8001698C` stores the live
duck cell into it each frame the cell changes (`sw a0,0x3d4(gp)` at
`0x80016A30`) and applies it halved through `FUN_8002614C`
([`audio/port-sequencer.md`](../subsystems/audio/port-sequencer.md#a-sequence-volume-change-re-volumes-the-held-notes)).

The proof that does hold is on the record, not the level: the sound-source
record sub-op 8 replays carries no stream in any captured state
([`audio/bgm-control.md`](../subsystems/audio/bgm-control.md#sub-op-8-replays-an-empty-record)), so the
volume it re-applies lands on a sequence that sounds nothing, and the
default no-op is the faithful director behaviour.

Reachable only from a game state the ladders do not seed. The fix is a seeded
save or a longer spine, not a pad stream.

| group | n | addresses | gate |
|---|---|---|---|
| `world/battle/casting.rs` | 2 | `801dd4b0` `801dd6b4` | Closed - `capture_class_cast_ladder` seeds one disc monster record's magic list and lets the monster AI pick the cast, so the route is `World::tick` -> the action SM -> the fold. See [below](#the-two-capture-wrappers-and-why-only-one-of-them-shows-up-in-a-damage-contrast) |
| `world/battle/capture.rs` + `battle_formulas/victory.rs` | 1 | `801e70bc` | Closed - `seru_cast_magic_xp_ladder` seeds the spell and is a canonical member now. The gate sentence was written while it was not, and the row outlived the ladder |
| `magic_xp.rs` | 1 | `801e92dc` | Closed - `seru_capture_ladder` casts the capture spell in a live fight, lands the roll on a weakened monster and lets battle teardown reach the record-side commit. The row had been satisfied for the wrong reason first; see [the gates table](#gates-behind-the-b-rows) |

##### The two capture wrappers, and why only one of them shows up in a damage contrast

The in-crate oracle the old row cell named can never be a union member - it is
a `#[cfg(test)]` module, and `CANONICAL_LADDERS` takes `--test <name>` binaries.
It is also a different route: it calls `World::cast_spell_on_slots` directly,
while every seam between a host and the fold (`arm_monster_cast`,
`fold_pending_cast`, `cast_spell_on_slots_prepaid`, `enemy_move_predamage`) is
`pub(in crate::world)`, so the only public way in is `World::tick`.

Driving it that way measured two things the oracle's arithmetic form could not.

The guard-respecting wrapper is invisible to a damage contrast. Running the
same fight twice - once with the disc spell table installed so the class byte
routes the hit, once without it so the same hit takes the shared kernel
`FUN_801DD0AC` - separates the resist-bypass wrapper `FUN_801DD6B4` cleanly
(measured 972 HP against 311 on the same seat, on move `0x37`). It does not
separate `FUN_801DD4B0`: on the same stat bridge and the same draw stream the
respect wrapper and the shared kernel produce the same number (measured 251
against 251, on move `0x36`), which is what `battle_damage_wrappers`' own note
about "identical arithmetic to the shared kernel's defender roll" amounts to
end to end. So a contrast rung for that arm has to assert the routing - the
band module resolves on the routed half and does not on the other - rather than
the magnitude.

The class byte steers two decisions, not one. The routed half reaches the fold
21 frames later than the shared half, because the record's `+0x00` class is read
by `is_capture_class_move` *and* by the action-seed band pick
(`legaia_engine_battle_vm::battle_action`'s `action_seed`, which compares the
same byte against `0x14`). Installing the table moves the whole Magic band, so a
contrast of this shape must not require the two halves to land on the same
frame.

#### Four rows converted by seeding the gate

Each of these was reachable in retail and unreachable from a cold-boot pad
stream, and each is now driven by a fixture that writes exactly the one piece
of state the gate *is* and then runs the ordinary engine path. All four are in
`CANONICAL_LADDERS`.

- `field_actor_program.rs` (`801d4a60` `801d5a24`) - the `MAN_LOAD_RESUME`
  flags. `scripted_scene_program_gate` sets system flag `0x17` / `0x0C` and
  loads a scene, which is what the flag means in retail (an opener ran and its
  closer did not), then steps the program the loader seats.
- `world/vm_hosts/field_host/talk.rs` (`801d2d38`) - the three-actor talk. Its one shipped
  carrier is a `43 02` in `nilboa`; `gated_field_arms_disc` finds it by
  disassembling the scene corpus and executes that record.
- `world/battle/monster_ai.rs` (`801e7320`) - the confuse-class target
  resolver. `confused_monster_target_gate` lands Confuse on a monster and
  drives the fight, contrasting against an unconfused monster in the same
  battle so "it targeted the party band" cannot pass vacuously.
- `world/field_movement/locomotion.rs` (`801d2404`) - the ledge hop. No fixture was
  needed: `field_ledge_hop_disc` already walked the player into a real
  `town01` ledge and verified the whole arc, and the row survived only because
  that test was not in the union.

Driving them surfaced three things the addresses alone do not show.

The step function's `NOT WIRED:` disclosure overstates its own blocker: of the
three BGM-gated states it names, `0x02` belongs to program 0 - an *opener*,
which the loader never spawns - and `0x19` gates on the CD-XA counter the same
disclosure says is not a blocker. Program 3 reads no BGM field at all.

`FUN_801D27E0`, retail's talk controller, is the six-state leader-cycle
SM: state 0 polls flag `0xD` (`0x801D28C8`) and, once the *script* clears it,
state 5 despawns (`0x801D2D04`). It never writes the party count back and
never clears the lock itself - retail's post-talk membership comes from the
scene script's own party ops. (An earlier reading here had the controller
restoring count and leader at `0x801D2AE4..0x801D2B20`; the disassembly
falsifies that.) The engine ports the flag-poll → despawn edge as
`World::tick_three_actor_talk`, and because the op-`0x43` collapse discards
the party list, it restores the arm-time snapshot the arm captures
(`ThreeActorTalk::saved_party`) - disclosed as engine bookkeeping, since later
script party ops converge on the same membership.

There is no timer, and the repro that assumed one is gone. An `#[ignore]`d
test used to tick 2000 frames waiting for the party back, blaming a missing
port. Its carrier's own bytes say otherwise: six instructions after `nilboa`'s
`43 02` the script runs `44 <n>` (SPAWN_RECORD) and then a two-byte
`nop` / `jmp -2` park loop, and the spawned partition-2 record branches on the
leader flags `0x10` / `0x11` / `0x12`, installs that leader's destination
banner and tile walls, and parks the same way. Neither clears `0xD`. So the
instruction arms a persistent hub in which the party leader *is* the player's
choice - which is also what makes the leader-cycle swap a reachability
question rather than a curiosity - and the lock drops when the scene sends the
player on. `a_three_actor_talk_ends_when_the_lock_drops_not_on_a_timer` asserts
those two halves and runs live.

Where confused damage lands is now retail's answer on both sides. The resolver
rewrites `+0x1DD` onto the caster's own band, and `World::resolve_attack_target`
(`world/battle/loop_driver.rs`) honours an armed *living* target wherever it
points - the opposing-side clamp the port once applied has no retail counterpart
(`FUN_801EC3E4` resolves against whatever the action SM left in `+0x1DD`), so
the side fallback applies only to an unset or dead target.
`the_retarget_lands_the_damage_on_an_ally_not_on_the_party` - formerly an
`#[ignore]`d repro of the clamp - asserts the ally hit live.

Three older rows of this table converted. The `town01` opening naming prompt
(`801f03f0`) left through the composition ladder, whose opening rung drives
the prompt to its commit instead of booting past it. `battle_status_clut.rs`
(`8004ce2c`) was gated on "a Stone landed on an actor", and no gameplay path
could land one: the impact-selector ladder carries only Venom / Toxic / Rot,
and Stone's applier is `FUN_800402F4`'s class-9 arm, reached only by the
streamed capture-class boss modules with the class as a code literal. The arm
is now ported and wired (`World::apply_enemy_agl_status`, roll kernel
`status_effects::agl_status_inflict_roll`),
`world/tests/battle_stone_gaze.rs` drives cast -> Stone -> `sync_status` ->
CLUT-row grey end to end, and the composition ladder's driven fight lands an
ailment stamp in play. `magic_xp.rs` (`801f452c`) is driven by the pad ladder
`seru_cast_magic_xp_ladder` - round prompt to spell submenu to the threshold
cross and the level-up banner.

### NOT-PLAYTHROUGH

| group | n | addresses | why |
|---|---|---|---|
| `new_game.rs` | 1 | `8001ffa4` | `GAME_STATE_COLD_RESET` is a `const`, read in production by `scene/host/lifecycle` and `world/frame_tick` - wired; the reach report resolves an item anchor through its executed references (the const-anchor note above), so the row reports off those readers' own coverage |
| `baka_cabinet.rs` | 1 | `801d553c` | the developer action-table dump retail writes as `ot5stat.txt` |
| `save_screen_spawn.rs` | 1 | `801d841c` | reached only from the dev world-map panel's fade/flash actor |

The character-parameter editor (`801d6e18`) left this bucket: the play page's
dev-menu opt-in is itself pad-driven library code, so the composition ladder
walks its rows and the "not playthrough-shaped" reading does not hold for the browser host. The EVENT FLAG editor (`801ea51c` value edit, `801ea10c`
list cursor, both printed `0xE818` low by their dumps) followed it the same
way, once the list had something to walk:
the cursor kernels walk the field overlay's own flag table (`DAT_801F2E94`,
72 records ending on an `'X'` name), which neither host loaded, so Up / Down
fell through to the value editor and the list cursor could not move. Both
hosts now seed the list from extraction entry `0897`
(`SceneHost::dev_flag_list_tags`), and `dev_menu_equip_ladder` opens the
page by pad, steps the value and walks the list - checked by contrast against
an unseeded session, where the list press edits the value instead.

<!-- END engine-core -->

## Per-crate verdicts

Rows are grouped by module: one address is rarely a distinct decision from its
neighbour in the same file, and a flat table of one-line rows would hide that.
The `reach` column names the ladder that would enter an (a) row, the gate that
blocks a (b) row, or the disclosure state of a (c) row.

### engine-vm

| module | n | bucket | reach | addresses |
|---|---|---|---|---|
| `battle_action.rs` | 1 | - | a `//!` module anchor, not a routine verdict - see [the added rows' note](#two-of-the-added-rows-were-the-anchor-mechanism-not-a-gap) | `801d5854` |
| `battle_action/overlay_rng.rs` | 1 | (c) | disclosed | `801d0290` |
| `battle_burst.rs` | 1 | (c) | disclosed | `801f30c4` |
| `incense_window.rs` | 1 | (c) | disclosed | `80046870` |
| `battle_stream_slot.rs` | 2 | (c) | disclosed | `80055b4c` `801f17f8` |
| `field_actor_timers.rs` | 1 | (d), no carrier | the three-axis tween `EasedMove::step`, whose only spawn is field-VM `0x43 09` (`tween_actor_position`, retail `FUN_801DE698`'s one caller). The [op census](#the-op-census-names-both-carriers) counts zero `43 09` occurrences disc-wide, clean or total, so no shipped script reaches it. Its sibling, the cinematic wipe `801dd784` (`0x43 0C`), has carriers and is entered | `801dd4c4` |
| `field_subsystem_enter.rs` | 1 | wired, context writes (c) | the handler decision is `installer_entry`, which `engine-core`'s `field_submode_screen::installed_handler` calls on every op-`0x49` arm and every scripted-menu-press test; the context-write kernels beside it (`enter_context`, `MaskedBytes`, `resolve_current_member`, `rearm_state`) carry their own disclosures | `801f1278` |
| `field_passive_hud.rs` | 1 | (b), converted | `passive_badge_page` equips a badge-bit accessory through the Equip screen by pad and requires the badge against the same menu walk with nothing seeded. The gate it closes: a party member holding one of the six HUD-badge ability bits. `hud_anchor_offsets` is reached only through `WorldPassiveHud::passive_hud_points`, itself behind `WorldPassiveHud::passive_hud_active()`, and a cold-start party holds none of the six - so the badge column never anchors and the offsets never resolve. A card load now re-derives the mask from the loaded equipment (it used to stay empty until a battle entry), so a library save whose party wears one of the six converts the row; the played-through card the page ladders use wears none | `801d095c` |
| `actor_node_pool.rs` | 4 | (c) | disclosed. Read with the note below: whether these are measured at all moves with the ladder set, so the verdict rests on the caller scan | `800203ec` `80020424` `80020454` `800204a4` |
| `clut_fade_actor.rs` | 1 | (c) | undisclosed, same trio - and the coverage side cannot corroborate it, because no binary in the union carries the file (the report's *not observable* set) | `801e4d8c` |

Seven module rows this table used to carry are closed by ladders that are now
canonical, and the shape of what closed them is the useful part rather than
the count. The `submode_hub_actors.rs` cluster (thirteen addresses, the page's
largest single (a) group) went with `submode_screen_ladder`; the `lib.rs` actor-VM
seven went with the widget-script resolver and the composition ladder; the
`battle_intro_*` / `battle_target_group` / `pool_ops` render rows went with
`battle_render_ladder`; `world_map_dim`, `world_map_horizon`,
`world_map_overlay`, `world_map_panel` and `world_map_panel_actors` went with
`world_map_render_ladder` and the dev-menu ladder; `camera_mover`,
`dev_equip_commit`, `battle_gauge_rearm`, `battle_cast_dispatch` and
`battle_formulas/stat_init` went with the driven fights and the page ladders.

Whether the `(c)` rows are measured is not a property of the rows. The
page's [unmeasured bucket](#a-row-can-also-be-neither-entered-nor-never-entered)
named `actor_node_pool.rs`, `overlay_rng.rs`, `clut_fade_actor.rs`,
`battle_stream_slot.rs`, `incense_window.rs` and `code_lock_actor.rs` as
addresses no binary in the union carried a record for - outside both counts,
so their verdict was *unmeasured* rather than never-entered. A later export
had a record for each of them and the page said so; the export after that
has none of them again, every one back in the report's *not observable*
set.

Nothing about those rows changed in between, which is the point. The bucket
is a **link-time** property of the union's binaries - whether some crate a
ladder links references the function at all - so it moves when the ladder set
moves and says nothing about the port. Read against it, "it is measured now"
is not a durable statement, and this paragraph should never have made one.

What does not move is the caller scan, which is why bucket (c) is defined on
it: a source-side scan with `#[cfg(test)]` bodies excluded answers the same
way whatever binaries exist. The verdicts below stand on that, and the
coverage side is corroboration when it happens to be present.

The `disclosed` rows carry a `NOT WIRED` disclosure at their own tag, so they
are inert by the source's own account; they appear here only because the
permissive graph also calls them live. The `lib.rs` row was measured before
the widget-script resolver landed and is superseded - written up under
[The actor VM: a resolved bytecode source](#the-actor-vm-a-resolved-bytecode-source).

Four former "spirit-cast" / "summon-cast" rows left the table when the wiring
landed: the live loop's battle Item command now arms the action SM's
category-1 band instead of parking at `EndOfAction`, which puts
`battle_action/spirit.rs` (`801f3990`, the cast-audio cue),
`battle_cue_group.rs` (`801e22c8`, the cue-group expansion) and - through the
SummonFlute reroute - `battle_action/summon.rs` (`801f3c34`, the queued-magic
guard) on the playthrough path of all three hosts; the pad ladder is
`crates/engine-core/tests/battle_item_cast_band.rs`. The three
`battle_cast_dispatch.rs` addresses were re-bucketed on their own module's
account: the two dispatchers are disclosed `NOT WIRED` (they resolve to retail
VAs with no engine channel), and `801dba90` is a retail-dead entry point whose
instruction-identical twin (`FUN_801D8DE8` case `0x59`) is the wired one -
none of that is a "spirit-cast" gate.

Three (b) rows converted by seeding their gate, all now in
`CANONICAL_LADDERS`:

- `escape_timer.rs` (`801d2ebc`). Its gate was misnamed once and the name has
  already misled: `FUN_801D2EBC` is the field-VM `4C D3` scripted countdown,
  not the battle flee (that is the action SM's run band plus the
  `FUN_801E791C` roll, both covered by `battle_flee_ladder`). What no ladder
  reached was a *scene* whose script arms it. `gated_field_arms_disc`
  disassembles the corpus for `4C D3` and drives every carrier it finds
  through `World::tick`: nine sites across `taiku`, `map03` and `chitei2`,
  five of them writing a zero duration (retail's own "leave it disarmed"
  case). The armed ones carry durations `2400`, `21600` and `35999`, so the
  fixture drives short carriers to expiry and long ones far enough to pin the
  readout and the ink band.
- `field_ledge_hop_arc.rs` (`801d2298`), with its `engine-core` sibling
  `801d2404`. No fixture was needed - `field_ledge_hop_disc` already drove a
  real `town01` ledge end to end and was simply outside the union.
- `travel_art_actor.rs` (`801ee094` `801ee328`). Both `PORT:` tags sit on one
  function, and `world_map_render_ladder` was already reaching it through the
  sub-list picker's row-1 hand-off. `travel_art_visited_gate` covers what that
  ladder cannot: the scan miss arm (retail's `"UNFIND MAP NUMBER"` park), a
  multi-record visited table, and both handlers' dwell pairs. Two findings came
  with it, and both are settled. The Rula binding has no production installer
  *by retail's own layout*: the sub-list's state 3 is the `FUN_801D84B4`
  return-to-title hand-off (`801ed590.txt`), and both travel arts are dev-band
  handlers reached only through the dev handler-id table - so the
  `TravelArt::Riremito` hand-off in `world/worldmap.rs` is the one deliberate
  synthetic binding, disclosed at the site, and the Rula arm is driven through
  `PanelActorHost::install`. And the visited table holds one record per kingdom:
  `tick_world_map_panels` keys each visit on the kingdom the party stands on
  (`kingdom_index_for_scene_base`, falling back to the entry fade's derived
  index and the active `mapNN` label) - it once read `visited.last().map_id`
  back out of the table it was writing, which pinned the whole session to record
  `0`. `each_kingdom_crossed_gets_its_own_visited_record`, formerly the
  `#[ignore]`d repro of that defect, asserts the multi-record behaviour live.

The world-map cluster splits three ways and the split is worth keeping: the
`dev-menu` rows sit behind a host hotkey a pad ladder cannot press, the
`world-map-panel` rows behind the panel-actor screens the spine ladder does not
open, and the plain `world-map` rows behind the overworld render pass.

<a id="the-composed-overworld-trio-has-no-constructor-on-any-host"></a>

#### Composed-overworld trio

Three rows were filed `(a)` behind one fixture - "a **drawing** host parked on
the overworld" - and it was the wrong bucket for all three. `AtmosphericFogTick`
(`801e3e00`), `ClutBlendFade` (`801e4d8c`) and `ParticleBurst` are
each named, outside their own definition and `impl`, only by `#[cfg(test)]`
bodies in their own file. Nothing on any of the three hosts constructs one, so
no overworld frame enters them however it is composed, and a ladder written
against that proposal would have drawn the whole overworld and converted
nothing.

What made the misfiling easy to write is worth more than the correction. The
retail routines *are* render-pass consumers - each is an actor tick the
world-map pass runs - and that reading is about the disc, not about the port.
A reach bucket is a property of the Rust anchor, the same rule
[the split-port note](#the-address-is-wired-and-its-anchor-is-not) records for
`panel_labels`: the question is which host calls *this item*, and for these
three the answer is none. The cell said what would drive the retail actor.

The page already carried the contradiction and nothing joined it up.
`clut_fade_actor.rs` is named in the paragraph above as one of the
[unmeasured rows](#a-row-can-also-be-neither-entered-nor-never-entered) that
now has a record and reads never entered - which is the coverage half of
exactly this verdict - while its table row still read `(a) world-map`. A
never-entered measurement plus a `(a)` cell naming a fixture is the shape to
re-read: if the fixture were the gap, the measurement would not be there yet.

All three are undisclosed, which is the part that is work: each carries a
`PORT:` tag with no `NOT WIRED:` marker, and each stays out of `--live-audit`'s
*undisclosed inert ports* section only because the permissive graph resolves
its `tick` / `new` through some other type's method of the same name. They owe
a disclosure naming their own prerequisite - a world-map render pass that
builds the actor rather than the arithmetic - and until they have one the
address is invisible to both instruments at once.

Two of the three have since been settled from the bytes, neither by a host.
`AtmosphericFogTick` was a second port of the attached light's keyframe script:
`FUN_801E3E00`'s one reference is a `jal` inside the light's tick
`FUN_801E4470`, and the live port of it runs from
`World::tick_field_attached_lights`, so the copy is removed and the address is
reached. `ParticleBurst`'s tick is reached only through a template whose one
materialising routine has no reference of any form on the disc, so it is filed
under the ignore list's `unreferenced` rows and the port is removed
([world-map.md](../subsystems/world-map/panel-subpanels.md#the-sparkle-burst-has-no-spawner)).
`ClutBlendFade` closed by its spawner: field-VM `4C DB` installs it through
`FUN_801E57F0` from descriptor `0x801F2930`, and `world::effects`' blend-fade
arm (`ClutBlendFx`) drives the port on both hosts. The op has one carrier on
the disc - `jouine`'s bundle MAN, four clean occurrences in the
[field-op census](field-op-census.md) - so a ladder enters it only by playing
that scene's records.

<a id="the-cursor-pose-module-is-four-leaves-with-no-caller-at-all"></a>

#### Cursor-pose module

This section describes the module before its wiring: `801d32bc` and
`801d57e8` now have production callers (the ring cancel's member step and the
battle commit log), and both are entered - `801d57e8` by an all-target
commit on the play page (see
[the rows no ladder converts](#rows-no-ladder-converts-and-why)).

Most `(c)` rows on this page have *some* caller - a unit test, a sibling
module, a `pub use` - and the finding is that none of them is a host.
`battle_cursor_pose.rs` is the degenerate case: `step_actor_cursor`,
`element_placement_copy`, `element_placement_copy_remapped` and
`release_widget_pool` are referenced nowhere in the workspace outside their
own definitions. That is worth naming rather than filing quietly, for two
reasons.

First, it is consistent with the [link-time
removal](#a-row-can-also-be-neither-entered-nor-never-entered) that puts a
function outside both counts: nothing in a linked binary references these, so
there may be no counter for them to be zero. A row of this shape should be
checked against the report's *not observable* set before it is read as
never-entered, or a missing measurement is read as a gap.

Second, three of the four already carry a `NOT WIRED:` disclosure that names a
concrete prerequisite - the round boundary adopting retail's cursor order for
`801d32bc`, and a mutable screen-element placement array, in a crate a drawer
can see, for the copy pair - and the fourth carries `REPLACED-BY:` because the
port's battle UI rebuilds every widget from world state each frame, so no pool
has a lifetime to end. That fourth is therefore out of the wiring denominator
and leaves this page the way the [no-ladder
rule](#a-row-can-leave-this-page-without-a-ladder-reaching-it) allows.

### engine-ui

| module | n | bucket | reach | addresses |
|---|---|---|---|---|
| `battle_trail.rs` | 1 | (b), converted | the weapon-trail gate is the committed clip's `+0x77` identity byte, not the move-power record: `FUN_8005112C` fires only on four swing clips (Vahn `0x29`, Noa `0x1E` / `0x2A`, Gala `0x64`), and the earlier reading here borrowed `801e1ab0`'s `+0x0b` gate. On the disc, Vahn's `0x29` is his art-bank clip `0x2B`. `battle_render_ladder`'s rung 6 seats that clip in a forced fight through the page's `debug_stage_battle_anim` and requires the page to plan and compose the sweep, against the same fight before seating, which plans none. `weapon_trail_prims` is called on both hosts' battle render passes (`redraw_passes.rs`, `play_battle.rs`) | `800485bc` |
| `menu/window_painters.rs` | 1 | (a), converted by `prize_confirm_page` | the casino prize-exchange Yes/No confirm (window 46). Not a disclosure: both hosts draw it through `engine-ui::prize_exchange::prize_exchange_draws_for` (`legaia_engine_screens::prize_window_draws`) whenever the session's confirm phase is up, so what enters it is a ladder that walks a prize past the coin and held-cap gates on the `koin1` counter. Its sibling `801d5510` (window 35, see below) is entered by the promoted `w4a_shop_quantity_compose` | `801d603c` |
| `gte/math.rs` | 1 | (b), converted | `GteMat3::rot_y` runs inside `camera_view_rotation` (the `FUN_8001CF50` port) on both hosts' part passes, only for a part whose `+0x52` keeps yaw. One disc word does: `urudre1` stager record 14's `0x0080` ([`renderer.md`](../subsystems/renderer/view-matrix.md#camera-relative-nodes-fun_8001cf50)). `dream_yaw_part_page_ladder` walks the play page onto the dream's walk-on band at tile `(97, 10)`, pages cutscene record `P2[1]` to its `34 30 05`, and composes the sprite-arm quads record 14 spawns through `play_field_fx_sync` | `8004629c` |

With no rendering host in the union, every anchored builder of the crate would read never-entered at once, the largest one-reason cluster this page could hold. None does. The composition ladder took the
pause-menu screens, field panels, window painters, name entry, dev-menu list,
records screen and the live fishing HUD rows; `fishing_banner_ladder`
took the five one-shot banner animators; `battle_render_ladder` took the
five `battle_intro.rs` styles; `native_minigame_ladder` took the
`muscle_dome_hud.rs` dome rows; `pause_special_use_ladder` and
`menu_depth_ladder` took the special-use confirms, the item target panel,
the entry-context pair, the spell-level notice and the title/save screens.

`801d5510`'s host column has been wrong twice, and the second correction
is a wire rather than a re-reading. It first named a fixture that could not
exist: the buy-quantity panel had exactly one caller in the workspace, in the
browser host, while the native window's descriptor draw path painted windows
32 / 33 / 34 / 37 and carried no buy-side block at all, so no native ladder
could reach it however it drove the shop. The kernel is now
`engine-ui::menu::window_painters::buy_quantity_draws_for`
(window 35), called from the one shared shop compositor in `engine-screens::shop`,
so it is a both-hosts panel and the row is a reach gap rather than a host
gap: what enters it is either host driven to the buy-quantity phase. Its
`engine-core` session siblings `801db7f4` / `801dbd94` are the same gap one
layer down and sit in the engine-core tables above.

The gap was player-visible while it lasted, which is the part worth keeping.
Window 35 carries the held count, the unit price and the running total, so a
native-window buyer sized a stack with none of the three numbers the decision
needs on screen - and every gate was green throughout, because a panel only one
host draws is invisible to a builder-reachability check when the kernel it
composes lives in `engine-core` rather than in `engine-ui`. Window 35 is also
the shop's only pens-returning renderer (no `MenuWindowPainter` variant
resolves `FUN_801D5510`), so both hosts filter the id on the descriptor's own
`renderer_va`; that constant is pinned against the disc's table by
`crates/engine-shell/tests/menu_window_dispatch_real.rs`.

One near-miss is worth recording because the grep that finds it is wrong. The
window-25 / window-41 stat-compare chain in `menu/equip_stat_compare.rs`
reads like an orphan cluster: `compare_panel_draws_for` and
`party_compare_panel_fields` have no caller outside their own file, and their
in-file call sites sit at line numbers past the module's test boundary. They are
not in a test - both are inside `recipient_picker_draws_for`, which both hosts
call from their shop recipient window. Only the *window-25* half
(`equip_compare_panel_fields` and its category chain) is genuinely orphaned, and
that half is disclosed at its tag and waived by the drift gate.

### engine-audio

| module | n | bucket | reach | addresses |
|---|---|---|---|---|
| `sfx.rs` | 1 | converted | `native_minigame_ladder` rung 9 keys the slot reel motor's voice through the native director - see [the harness-blind table](#no-ladder-harness-blind) | `80065034` |

The SFX delay ring left this table through the composition ladder - it ticks
on the browser play page's frame path. The footstep cadence beside it is gone:
the kernel it copied, `FUN_80018DB0`, is the rumble actuator in
`engine-system::rumble`. The seven `sequencer` / `sfx` / `vab_bind` rows left it through the
audio session ladder: what they needed was a mixer-attached tick, which
`legaia_engine_audio::TestAudioSink` supplies without a device by driving the
same mixing core the cpal callback drives.

The ten `seq_calc` / `seq_events` addresses were filed `(d) differential` - the
SsAPI per-frame calc tier, whose host is the `note-trace` CLI rather than the
audio output path - and the full union enters every one of them. The verdict was
about the production route and the measurement is about the binaries: the audio
session ladder links the crate and runs the tier. Read their tags for what calls
them; the reach column has nothing to say, so the rows are not listed.

`seq_slots.rs`'s `8001ff58` has also left, and its exit is the useful one to
record because its cell named an **owner** rather than a tick:
`SeqResourceTable` was instantiated nowhere in the workspace. Whatever now
references it, the row is a statement about the tree rather than about the
ladders, so re-read it from `target/port-catalog/catalog.csv` before quoting
the old blocker.

### asset

No row. Every address this table carried is entered over the full union, and
the split is worth keeping because the table's own reading was that the
*render-facing* half of the crate was structurally out of reach: mesh
assembly (`character_pack_real`), the pose decoders and face animator
(`arts_swing_ladder`), the save-icon sheet (`menu_depth_ladder`),
the summon side-band slots (`battle_render_ladder`) and the boot-overlay
resolver (`boot_overlay_disc`) each found a driver. `8002574c` is the one
that did not convert the way the others did - it is a **const** anchor now
and resolves through references, so it sits in the report's
*not observable (const)* bucket rather than in either count.

`boot_overlay` was also called "the only genuinely tooling-only module here",
and that stands as a statement about its host (`asset boot-overlay`); what
changed is that a ladder spawns the subcommand, and a spawned bin's profile
merges into the export.

### mdec

| module | n | bucket | reach | addresses |
|---|---|---|---|---|
| `strv2_table.rs` | 1 | (d) | no-input | `801f1a00` |

Seventeen of the eighteen rows this table held were one fact - no pad-only
ladder plays a movie - and `fmv_ladder` is that ladder: it plays every
retail `fmv_id` through the dispatch slot / `StrPlayer` / `MdecDecoder`
chain and spawns `CARGO_BIN_EXE_mdec` for the hardware half.

`strv2_table` is the exception, and it is (d) on disc evidence rather than on
harness evidence. Retail's play loop does expand this table once per FMV, but
the port never selects the STRv2 arm: only slots 9 and 10 clear the Iki flag and
neither file is on the released disc, so no playthrough of a retail image can
reach it. The `strv2_decode` module states the same prerequisite chain.

### engine-render

No row. The mesh-variant swap (`8004ccd4`) that was the last one moved to
`engine-battle::battle_attach_swap`, where the battle anim tick runs it. `80034e4c` and `8003c1f8`
are module-scope tags whose real bodies are the `engine-ui` menu-ink and
sprite builders - the zero-padded decimal field and the
separator glyph - and both are entered, by the dev menu's records page and by
the shop's sell quantity row respectively. They closed with a draw ladder,
the way the cell said they would, and the crate's `afterimage` and
`battle_intro` rows went with `battle_render_ladder` before them. `engine-render` itself is still the hard wgpu link
the browser composition ladder cannot carry - what reports executed regions in
it is the spawned `play-window` of `native_minigame_ladder`.

### save

No row. The `card.rs` checksum and the six `retail_inventory.rs` accessors
were bulk-classified `(d) cli` on the module's own statement plus a caller
scan, and `card_inventory_ladder` runs the whole family over a real
memory card's SC block. The classification stands - nothing on the engine's
frame path constructs a `RetailInventory`, deliberately - and the reach column
has nothing left to say.

### engine-shell

No row. The ocean-animation row (`8001ada4`) was the worked example of the
`bin/` exclusion and is now the worked example of what that exclusion
actually bounds: `native_minigame_ladder` covers it several thousand times
per run, because `advance_ocean_animation` is on the window's per-tick path
and a spawned `play-window` writes its own profile. "Unreachable by call" and
"unreachable by coverage" were never the same claim.

### prot

No row. `retail_name_table` (`8001d8fc`) is deliberately the *lossy* CDNAME
reader and must never sit on a resolution path; `cdname_retail_parse_disc`
runs it over the real file, which is its `(d) cli` host doing exactly what
the verdict said it would.

<a id="the-actor-vm-a-resolved-bytecode-source"></a>

## Actor VM bytecode source

`FUN_801D6628` is the actor / sprite VM - the first VM ported and the `Host`
trait shape every later VM port follows. Its interpreter is
`legaia_engine_vm::run`. What a host needs to reach the seven tagged addresses
is a bytecode source, not a call site: without the VM's programs resolved out of
the disc, any call site could only synthesize its operands, and a call proving
the interpreter runs on invented input would be a fake wire.

The source exists. The programs are data resident in the menu overlay itself
(PROT 0899 - a program table in the overlay's data segment,
[`window-script.md`](../formats/window-script.md)), which also dissolves the
"per-scene lookup" framing: the carrier is per-boot overlay data, and what
selects a program is the menu code path, not a field-VM or scene-entry event.
The wired chain: `legaia_game_tables::widget_script` parses + scans the
programs, `World::install_menu_overlay_tables` (both hosts call it with the real
overlay bytes) resolves them, and `MenuRuntime::tick` feeds them into
`legaia_engine_vm::run` over the `engine-menus::menu_widget` window-list host on
the shop picker entry / Sell transition edges - the transitions retail's
`FUN_801DAFD4` drives. Disc-gated pins:
`crates/engine-menu-runtime/tests/menu_widget_scripts_real.rs`.

What stays true from the old verdict: `World::run_actor_bytecode`
(`crates/engine-core/src/world/effects/vm_entry.rs`), the field-actor host, is still
reached only from `FieldDemoHandler::run` in
`crates/engine-core/src/world/mode_world.rs` - a handler that synthesizes its bytecode
and is constructed nowhere outside the `#[cfg(test)]` module in the same
file. That edge is a demo, disclosed at both ends; the production route is
the menu-widget one above. A rerun of the replay reach report is what moves
the seven addresses out of the (c) table rows above, which record the
pre-resolver measurement.

## The op-`0x49` submode screens

The `submode_hub_actors.rs` row above was the page's largest single (a) cluster,
and its blocker was not a missing ladder: the engine had no mapping from an
op-`0x49` sub-op to a handler slot, so `slot_for_op49_sub_op` answered "close
tick" for all eleven non-dedicated sub-ops and every screen a script asked for
closed itself on its first frame. The mapping is retail's own 14-byte table at
`0x801F33A4`
([`script-vm/overlay-0897.md`](../subsystems/script-vm/overlay-0897.md#which-screen-a-sub-op-opens-the-table-at-0x801f33a4)),
now ported; `crates/engine-core/tests/submode_screen_ladder.rs` drives four of
the screens from a field-VM instruction, by pad, through `World::tick`.

Six of the thirteen are still not script-reachable, and the reason is
structural rather than a ladder gap: they are panel painters installed by
handler slots with no ported body (`0x20` `FUN_801EE90C`, `0x21`
`FUN_801EED58`, `0x31` `FUN_801ED590`, and one of `FUN_801E9B3C`'s own
descriptor-op handlers), plus `801f1d90`, whose slot `0x13` no immediate in
the field overlay ever stores to `+0x50`. The ladder paints those through the
host-pinned window and says so; porting the three handler slots is what would
make them script-reached.

## Ladder proposals

Ranked by how many of this page's (a) rows each would move. The counts are for
the non-`engine-core` slice only, so a shared ladder moves more than its row
here says.

The top proposal of this table's earlier state is built:
`crates/web-play/tests/play_compose_ladder.rs` is the draw-composition
ladder, a canonical member of the report's union, and it also swallowed most
of what the *battle render*, *menu render* and *dev menu* proposals covered -
its driven fights build the intro, the ground grid, the party HUD, the
assembled meshes and the attack camera, its menu rungs run the ink and sprite
builders, and its opt-in rung walks the dev list and records page. What each
remaining proposal would still move:

| ladder | rows | what it drives |
|---|---|---|
| FMV | *built* | `fmv_ladder` plays every retail `fmv_id` and spawns `CARGO_BIN_EXE_mdec`; one `mdec` row is left |
| Baka Fighter hub | *built* | `submode_screen_ladder` opens the op-`0x49` submode screens; no `submode_hub_actors.rs` row is left |
| audio | *built* | `audio_session_ladder` attaches the mixer; one `engine-audio` row is left |
| world-map panels | *built* | `world_map_render_ladder` and the dev-menu ladder between them; the panel-actor cluster is gone |
| boot chain | *built* | `boot_logos_ladder` opens the publisher-logo phase - the one stage every other member starts after |
| field fog | *built* | `fog_page_prims` composes the page's screen-prim pass over a scene whose entry script raises the gate; the `fog_particles.rs` trio is the one cluster no *headless* member could have taken |
| composed overworld | *withdrawn* | the three rows it named have no constructor on any host, so a drawing host parked on the overworld enters none of them - see [the trio](#the-composed-overworld-trio-has-no-constructor-on-any-host) |
| field actors | *withdrawn* | the allocator rows and the pool's `init` had no production caller, so no fixture could move them; they carry `REPLACED-BY` now, naming the per-site allocation and the per-battle `Pool::new()` that do their jobs |

Quote that table's *rows* column against a fresh
`replay-port-coverage.py` run rather than as a standing figure: it is the count
of this page's rows a ladder would move, and every ladder that lands changes it.
The `built` rows are kept rather than deleted because a proposal that closed is
the evidence for the next one - each named a denominator no existing ladder had,
and that is what made it worth writing.

A **withdrawn** row is kept for the opposite reason, and it is the cheaper
lesson: a proposal is a claim about the rows it would move, and nothing
checks it. *Composed overworld* named a fixture that would have worked - a
drawing host on the overworld is a real thing to build, and two of the three
addresses it named describe retail actors the overworld pass really does tick
- and it would still have converted no row, because the port has no
constructor for any of them. So a proposal is worth costing the way a row is:
take one address it names, scan for a production caller, and only then count
it. A ladder is the most expensive thing on this page to write, and the
cheapest thing to write *against the wrong bucket*.

The native window's composition is driven by spawning it -
`native_minigame_ladder` runs `play-window` per rung and the child's
profile merges into the export (the `bin/` exclusion bounds calls, not
coverage; see above). The standalone browser minigames page and the `cards`
page remain outside the union and keep their harness-blind rows above.

<a id="battle-render-battle-target-and-arts-swing-are-built"></a>

### Battle render, battle target and arts swing

Three proposals left this table together, as two files:
`crates/web-play/tests/battle_render_ladder.rs` (the intro styles and
the attack-target ring) and `crates/engine-shell/tests/arts_swing_ladder.rs`
(the shout bank, the facial animator and the XA-clip census). Each needs its
own `cargo llvm-cov` export joined into the union, without `--release`.

Why the styles needed a ladder at all is worth keeping: the four non-default
transition styles are not a beat a player reaches, they are a *data* arm.
`select_intro_style` keys on the formation's first monster id, and the ids
that select the confetti / curtain / swirl belong to formations no scene the
composition ladder enters registers - so the driven fights all took the
default `TileShatter` arm and four ported style bodies never ran once.

Four addresses did not move with those ladders. Two named wiring gaps
rather than reach gaps and are wired since; the other two name their own
gates:

| address | why it stayed |
|---|---|
| `801f44a0` | resolved: `engine-core`'s `BattleHud::push_popup` delegates every popup push to `DamagePopupRing::push`, so simultaneous popups are ring-bounded on both battle-HUD hosts |
| the battle party panel's three | `panel_anchors` is production-called (`engine-ui`'s `party_panel_stage_x` reads it for the roster name pens); `cross_out_mark` and the Rot / Curse stamps are drawn by both play hosts' command ring; the rest (`panel_labels`, the label-actor lifecycle) stays disclosed `NOT WIRED` or `REPLACED-BY` - and the address follows the *anchor*, see below |
| `801e1ab0` | content-gated: the streak needs a move-FX scene whose move-power record carries a non-zero trail texture page (`+0x0b`) |

The party-panel row was the sharper finding: `engine-ui` reproduced
`panel_anchors`' constants as its own `party_panel_stage_x` literals, and an
`engine-shell` test pinned the two equal - the gate passed, the numbers agreed,
and the ported kernel was dead. `party_panel_stage_x` reads `panel_anchors`
directly, and the shell test asserts the production path returns the kernel's
values. `DamagePopupRing` was the same shape one level down: it models retail's
8-slot wrapping ring while the live HUD kept an unbounded `Vec<DamagePopup>`;
`BattleHud::push_popup` delegates every push to the ring, so retail's "a ninth
simultaneous popup overwrites the first" holds in the port.

Four `PORT` tags moved off module scope in the same pass, onto the routines
they name (`pick_channel`, `build_afterimage_quad`, `LabelState::opened`,
`cross_out_mark`, `panel_labels`). At module scope each would have resolved,
under the anchor fallback above, to an unrelated neighbouring function -
`ArtsShoutBank::new`, `streak_half_width`, `name_field_ptr` - so constructing
a bank would have read as "the arts-voice selector ran".

<a id="the-address-is-wired-and-its-anchor-is-not"></a>

### Wired address with an unreached anchor

The panel build's address sat in the per-crate table as an `(a)` row reading
*wired - `party_panel_stage_x` reads `panel_anchors` on every battle-HUD frame*.
The sentence is true and the row was wrong, because a bucket is a property of
the anchor, not of the retail routine. `FUN_801D84C0` is retail's panel build +
teardown; this workspace splits it in two, and the halves have opposite
verdicts:

- `panel_anchors` - the per-party-size X anchors - is production-called from
  `engine-ui`, and carries no `PORT:` tag. It is a section comment.
- `panel_labels` - the two build arms - carries `PORT: FUN_801D84C0` plus a
  `NOT WIRED:` disclosure naming its own prerequisite (`engine-ui` does not
  model the four label buffers at all).

The third address of the trio has since parted company with the other two.
The label-actor lifecycle registers a **retained-mode** SCUS text actor and
stashes its handle;
the port's battle HUD rebuilds every `TextDraw` from the live model each frame
on both hosts, so there is no handle to hold and no host is owed one. It carries
`REPLACED-BY:` and is out of the wiring denominator, while the panel build
remains a declared gap. The cross-out mark is not one: both play hosts draw it over the command ring.

So every instrument that keys on the address answers for `panel_labels`, and
the catalog reads it inert with a disclosure. Crediting the row as
wired credited the *unported* half. The row is filed `(c) disclosed` with its
two siblings.

The shape generalises, and it is the reason a `reach` cell should never be
written from a prose claim about the retail routine: when one retail routine
is ported as two Rust items, the address belongs to whichever item wears the
tag. Check `target/port-catalog/catalog.csv` before writing a verdict; if the
wired half is the one that deserves the address, move the tag rather than the
row.

<a id="the-cast-module-band-the-largest-cluster-on-this-page-and-the-one-with-no-rows"></a>

## Cast-module band

`crates/engine-cast/src/cast_module_ticks.rs` (with its `cast_module_ticks/`
submodules) is still the largest single-module
cluster in the never-entered set, and it is still the only cluster of any size
not cited anywhere else on this page - the file arrived whole and never went
through the per-row pass the rest of the buckets did.

What has closed is all of it, and the denominator worth quoting is tagged
bodies, which is a property of the sources rather than of the ladder set. The
modules `cast_arm_ticks.rs` and `seru_magic_ticks.rs` were the first to reach
zero never-entered; the eleven that outlasted them were all in
`cast_module_ticks.rs` - `801f69f8` `801f6a0c` `801f6a14` `801f6a28` `801f7158`
`801f767c` `801f77e8` `801f7fa4` `801f85a8` `801f86a4` `801f8d64` - and
[`cast_module_bodies_ladder`](#the-eleventh-hour-row-set-a-source-denominated-ladder-for-cast_module_ticksrs)
drives every one.

Five ladders did that, and each is a different *denominator*, which is the
transferable part:

| ladder | denominated in | why the axis matters |
|---|---|---|
| `cast_band_ladder` | spell ids | asks whether a band entry's body is reached at all; blind to what runs inside it |
| `seru_ticks_0x81_0x86_ladder` / `seru_ticks_0x87_0x8b_ladder` | phase depth, ids `0x81..=0x8b` | those bodies are `beq` chains fifteen arms deep whose simulation writes live in the late arms |
| `trampoline_arms_ladder` | `(PROT entry, action id)` pairs | a body is reached only through its module's trampoline, and one cell can hold two |
| `cast_band_body_ladder` | `// PORT:` addresses scraped from three band modules' sources | cannot go stale when a later lane adds a body to one of those three |
| `cast_module_bodies_ladder` | `// PORT:` addresses scraped from `cast_module_ticks.rs` and its submodules, by dispatch seam | the fourth module, and the three seams its bodies are reached through |

<a id="the-eleventh-hour-row-set-a-source-denominated-ladder-for-cast_module_ticksrs"></a>

### Ladder for `cast_module_ticks.rs`

The eleven that outlasted the other three modules did so for two reasons at
once, and neither is a gate a pad stream could open.

The first is a hole in the scrape. `cast_band_body_ladder` takes its
denominator from the sources and cannot go stale - but only over the three
modules it `include_str!`s, and `cast_module_ticks.rs` is not one of them. A
source-denominated ladder is only unstaleable over the sources it reads.

The second is the id axis. `cast_band_ladder` seats one representative
spell id per PROT entry (`seat.entry(entry).or_insert(id)`), which is exactly
blind to a module holding several choreographies behind different trampoline
arms: PROT 0955 holds six, and only the lowest id's body ever ran. Five of the
eleven are PROT 0955's other five arms; three more are the second arm of PROT
0945 / 0951 / 0952 / 0957.

The remaining two are neither - they are the whole-row AoE sweep stagers
(PROT 0927's `801f85a8`, PROT 0966's `801f8d64`), which `run_cast_module_code`
never calls at all. Their seam is `World::run_cast_module_aoe`, the one
`fold_pending_cast` takes for the two modules whose damage lands inside their
own sweep rather than in the generic fold, and a ladder that only drives the
tick seam cannot reach them however many ids it seats.

So the module has three dispatch seams and a row that names the wrong one
passes without entering anything. `cast_module_bodies_ladder` keys each row
on its seam - the trampoline (`(entry, action id)`), the no-trampoline band arm,
and the AoE stager - and a fourth kind for the five inline stagers, which
run before the tick match and report no `CastTickStep` at all: PROT 0923 carries
a stager and no tick body, so `tick_ported` stays false for it and "entered" has
to be the state the stager itself writes (`ctx[+0x278] = 3`). Four of the five
get such a probe; PROT 0906's Gizam stager writes only fields the cast-band seam
does not carry back out of its view, so its credit is the unconditional call
site.

All four were written before they were in `CANONICAL_LADDERS`, and until they
were named there the export recipe did not produce a `cov-*.json` for them, so
every row they drive kept reading *never entered* with the ladder green. A
ladder converts nothing until it is in that list; when a lane adds one, it
belongs there in the same commit.

Every row was bucket (b) GATED, and they all shared one gate. The engine reaches
these bodies through `World::cast_module_for(spell_id)`
(`crates/engine-core/src/world/battle/cast_band/module_spawn.rs`), which
resolves a cast's spell id onto a PROT `0903..=0966` module and only then
selects that module's tick body and sweep arm. So the gate is not "a battle",
and it is not "a cast" - the union already drives both, and the seeded cast
ladder enters 110 live addresses. The gate is the specific spell or summon id,
one per row.

This is the intro-style shape one layer down: a data arm rather than a beat a
player reaches. A pad fixture cannot convert these rows however long it plays,
because nothing about pad input selects a module; what converts one is a seeded
cast of that id with the band resolved.

The work was one integration ladder that seats a cast per id and steps it, and
it converted rows in proportion to the ids it covered - four such ladders now
exist and the table above says what each measures. The constraint that shaped
them is still worth knowing: `crates/engine-core/src/world/tests/cast_band.rs`
walks the id-to-module resolution per id and can never be a union member,
because it is a `#[cfg(test)]` module rather than a test binary and the list
takes `--test <name>` integration targets.

`screen_fx.rs`'s ten rows had the same shape and are closed: the scene-frontier
ladder enters them, which is the reading the table below predicted - they were
gated on a scene whose script spawns the effect, not on anything a pad does.

<a id="a-wire-that-lands-with-its-ladder-never-becomes-a-row"></a>

## Wires added with their ladder

Every row on this page arrived the same way: a port landed, the next refresh
reported it live and unentered, and someone read it a wave later. The cheaper
order is the other one, and it costs a ladder rather than a triage pass - so
when a wave wires a field-VM arm, the arm's disc carriers are what the same
wave measures it against.

`clone_reflection_effect_arms_disc` is that ladder for three arms at once, and it is
`field_vm_op_arms_disc`'s shape rather than a new one: sites taken from
the disc corpus at decoded instruction boundaries behind the census tools'
clean-resync run, one per scene, then stepped in a real `World`.

| arm | what the ladder drives | carriers it takes |
|---|---|---|
| `4C 14` actor clone (`FUN_801D835C`) | the seat, then the clip-fade pool kernel (`FUN_801D820C`) to the frame its 12-bit accumulator fills and the retire sweep collects it | `vozz`, `retona`, `urudre3` |
| `4C 86` reflection install (`FUN_801E573C`) | the seat's two endpoints, then one pool pass of the tick (`FUN_801E5154`) mirroring the source's pose across the instruction's own plane | `concnow`, `urudre2`, `conc2` |
| `34 0x` screen-effect tween (`FUN_801DE2B0`) | both selectors recomputed from the sub-op byte, then one pool pass turning the seated tween into a screen push (`FUN_80024EE4`) | `town01`, `town0b`, `town0c` |

The rule each rung is built on is the one this page draws between a fixture
that proves the interpreter runs and one that proves the content exists: each
arm already had a sibling oracle writing its instruction out as a byte array,
and a hand-built instruction can be correct about the decode while no shipped
scene issues it. What the disc walk adds is the carrier; what driving the pool
tick adds is the consumer, because a seat nothing steps is indistinguishable
from a seat that never ran - the install alone writes no pose, and the tween
alone emits no push.

Two of the three turn out to have a second driver, and it is the one union
member denominated in scenes: `chapter1_frontier_ladder` walks the chapter-1
closure, which contains the `conc` band and the clone's carriers, so the
clone seat and the reflection pair are entered by a scene walk as well as by
the arm ladder. The pool kernels behind them are not: the clip-fade tick and
the reflection tick's *spawner* register only through the ladder written for
them, because a scene walk that never parks in the beat those instructions sit
in never reaches the frame that steps the actor they seat.

The screen-effect tween's consumer is the case this page exists for. The `34 0x`
arm seats a `ScreenTintPush` per frame, and for a while a workspace scan with
`#[cfg(test)]` bodies excluded found no reader on either host: the field pushes
were produced and nothing drew them. The arm's reach row would have closed with
the feature still invisible to a player, which is the distinction between this
page's question and [`host-drift.md`](host-drift.md)'s. Both hosts now composite
the frame's pushes through
`legaia_render_kernels::screen_prim::screen_effect_push_prims`, and the ladder
that says so is a **draw-list** assertion rather than a pool one:
`crates/web-play/tests/screen_effect_page_prims.rs` enters a shipped scene whose
entry script issues the instruction and reads the page's uploaded primitives
back.

The shape to keep from it: a producer can be live, tagged, entered by a
ladder and pinned by a disc-gated oracle, and still be drawn by nobody. Reach
answers "is this code executed", not "does a frame change".

<a id="a-kernel-a-ladder-cannot-enter-and-one-that-nothing-shipped-can"></a>

### Kernels that no ladder can enter

Two of the shared kernels above were live on both hosts and entered by no
ladder on either, and the two have different answers.

The scripted view is a ladder gap. `frame_step::scripted_view` runs once per
frame from each host's camera resolve, and only in the scripted branch, so a
ladder that never parks in a scripted beat never reaches it - every rung this
tree had opened on a town or an arena.
`crates/web-play/tests/screen_effect_page_prims.rs` adds the rung, and the
assertion is the published camera frame's own `arm` word: `"cutscene"` is the
branch that calls it, so the rung cannot pass by entering a scene that never
leaves the follow arm.

The ocean fallback is a content gap, and no ladder closes it. The ocean-head
fallback (`clut_walk_anim::ClutWalkAnim::Ocean`) installs only when a kingdom
bundle's slot-5 CLUT-walk table fails to parse, and all three retail kingdoms
ship one - the rung beside it enters each and reads the walker every time. So
the arm is reachable only from a modified disc, and the rung's value is that
negative: it measures that the fallback is not shipped content rather than
leaving "never entered" to read as neglect. A ladder that entered it would have
to fabricate a damaged bundle, which is a fixture, not a playthrough.

<a id="a-shared-kernel-has-no-address-so-this-instrument-is-silent-about-it"></a>

### Shared kernels without an address

Per-frame decisions each play host once made locally now sit in one
`engine-core` kernel apiece - the occlusion fade's arming gate and body centre,
the save-select phase layout, the field HUD's projection. None of them appears
in this report, ever, and the reason is structural rather than a gap: they carry
no `// PORT:` tag, because they are not ports of a retail routine with an
address. The report joins coverage against the catalog's anchors, so an untagged
kernel is outside its denominator in the same way an untagged helper is.

That is worth stating rather than leaving implicit, because the natural
reading of a silent instrument is that it approves. What answers for these is
[`host-drift.md`](host-drift.md)'s paired-kernel tiers plus a ladder per host:
`crates/web-play/tests/play_page_host_parity_ladder.rs` drives the page's own
per-frame read surface over two disc scenes, and the native half is in a
`bin/` target, so what runs it is a spawned `play-window` -
`native_minigame_ladder`'s rungs each open on a field scene with the
occlusion fade at its default, which is the native arm's own gate.

Reading the coverage exports directly for the symbol - which is what one has
to do for an untagged kernel - puts the occlusion pair and the cull-mode
selector on both hosts, the save-select phase layout and the page's HUD
projection on the page only (they have no second host to reach), and leaves
one entered by neither: the ocean-head animation fallback, which needs a kingdom
bundle with no CLUT-walk table. It is an ordinary `(a)` content gap, and it can
never be a row here, because it has no address for the report to key on.

<a id="a-wire-is-two-halves-and-a-refresh-can-enter-only-one-of-them"></a>

### Wires with one half executed

A wave that lands a producer on both hosts lands two things a reach refresh
scores separately: the engine seat that makes the state, and each host's
draw of it. The refresh after such a wave entered every producer and none of
the draws, and only one of the gaps could show up as a row at all - the
others are untagged host functions, which the report cannot key on:

| wire | producer entered by | host draw | what closes it |
|---|---|---|---|
| morph-weight actor (`4C D8`, `FUN_801D77F4`) | `chapter1_frontier_ladder`, `narration_ladder` | page `play_dynamic_actor_mesh` -> `World::morph_weight_posed_tmd`: entered by none | `morph_page_ladder` - all three seating carriers issue the op from `P1[0]`, so a plain field entry is the fixture |
| Arts banner (`FUN_801E2524` tick, `FUN_801E2650` quads) | the tick, by every battle ladder (stage `0` every frame) | `flash_quads` (`801e2650`): entered by none, because no ladder's battle commits a SpecialStarter | `arts_banner_ladder` - the pad-typed Super drive, reading `battle_arts_banner_quads` per frame where both hosts read it |
| live position anchor (`sync_field_ctx_player_anchor`) | every field ladder | not a draw - a flag that flips as the player crosses a `CD F8` box | `conc_flag_6de_position_latch_disc`, promoted: it walks the player across `conc`'s box both ways |
| Baka digit strips (E11) | `native_minigame_ladder` (native) | page `baka_hud_text_draws`: entered by none in the union | `play_minigames_host`, promoted - its duel door-warp rung reads the page HUD |
| fishing point exchange (E14) | `native_minigame_ladder` (native) | page `fishing_exchange_draws`: entered by two ladders, and until the page held the sub-mode open it returned empty every time - an entered function is not a drawn screen | `play_screen_parity_disc`: the page toggles the sub-screen through `play_fishing_exchange_input` and the rows join `play_fishing_hud_json` ([`host-drift.md`](host-drift/decisions-battle-audio.md#the-fishing-point-exchange-sub-screen-one-session-on-two-hosts-a-query-on-the-third)) |
| save-commit refusal (C12) | `SaveScreenFlow::refusal` read by four ladders | `save_refusal_panel_draws_for` / `save_refusal_text_draws_for`: page side driven by `page_compose_ladder` rung 2b; native by none | the page rung pulls the card between the grid read and the Load commit - the only refusal a pad can reach, because the directory walk prices an unparseable save as an empty cell. The native half needs the same drive through a `--card` window session |
| title art behind the boot save-select (C11) | - | page `boot_title_backdrop_draws_json`: entered by none | (a) a boot CONTINUE with a card inserted, which the page ladders never take (`page_compose_ladder` inserts cards from the pause menu, not from the title) |

The banner rung also measures something the tick alone hides: in the
disc-free drive the banner draws for one frame. The next commit on the
same actor takes the prologue's retire arm (`0x8004ADBC..0x8004ADE8`), and a
disc-free world has no clips, so that commit lands a frame later. Whether
retail's slide runs its full clock depends on the SpecialStarter clip's length
on the disc, which is a capture question, not a reach one.

<a id="rows-a-refresh-added-and-nobody-has-bucketed-yet"></a>

## Rows without a bucket

A coverage refresh does two things at once: it converts rows, and it *adds*
them - every port that landed since the last export arrives with a reach
verdict nobody has written. The added ones have no home in the tables above
until someone reads them, and the failure mode to avoid is the silent one:
leaving them out entirely, so the page reads as complete while the instrument
knows otherwise.

So they are listed here, with the only thing the refresh establishes - that no
ladder in the canonical union entered them - and no bucket. Assigning one
means reading the port: (a) if a fixture would drive it, (b) if a game gate
stands in front, (c) if nothing on any host reaches it, (d) if it is not
playthrough-shaped. A row leaves this section when it gains that verdict, not
when someone guesses.

| address | crate | anchor |
|---|---|---|
| *(none)* | | |

`801d3748`, the battle arts entry's Triangle list pager, is `(a)` and converted:
`arts_swing_ladder` seeds one learned art (not the swung one, so learn-on-use
still fires) and presses Triangle twice before the combo, requiring page 0 to
open and the second press to close it. The four this section held before them
have verdicts - see the table after the next one, and the correction under it.

The same refresh converted four rows: the dev menu's EVENT FLAG pair
`801ea51c` / `801ea10c` (the flag list now seeded from the field overlay, see
[NOT-PLAYTHROUGH](#not-playthrough)), the prize counter's Yes/No confirm
`801d603c` (`prize_confirm_page`: coins and the clerk's `49 07` arm seeded, the
pad walks a prize to the confirm), and `8004c650`, whose live anchor
`banner_x` (the battle move-name label's placement) is now entered by the union.

The set this section held before them is bucketed, and where each went is the
part worth keeping rather than the fact that it emptied:

| addresses | verdict | where it went |
|---|---|---|
| `8003f348` `8003f3fc` `8003f86c` | (a) | [content not driven](#no-ladder-content-not-driven) - the fog emitter, which only a **composing** ladder could enter while its step ran from the draw path (it is a per-tick session step now) |
| `80057914` | (a), since converted | the op-`0x43` sub-`0x12` carriers the census names, drained by the headless frame tail - see [the rows no ladder converts](#rows-no-ladder-converts-and-why) |
| `801d095c` | (b), since converted | the [`engine-vm` table](#engine-vm), on a party that holds a HUD-badge ability - `passive_badge_page` equips one |
| `8003c7ec` `800430ac` `801cefd4` | (a) | [content not driven](#no-ladder-content-not-driven) - two field-VM op carriers and the boot chain |
| `801d1288` `80065034` | (a) | [harness-blind](#no-ladder-harness-blind), as one gate - the producer and its consumer |
| `800485bc` | (b), converted | the [`engine-ui` table](#engine-ui): the gate is a clip identity, not `801e1ab0`'s move-power byte, and a seated rung drives it |
| `801d32bc` `801d57e8` `801d5778` | (c) | the [`engine-vm` table](#engine-vm), disclosed, with no caller of any kind |
| `801dd4c4` `801dd784` | (a), then split | the [`engine-vm` table](#engine-vm), on the op that spawns each timer: the wipe `801dd784` is entered now, and the tween `801dd4c4` is (d) - its only spawn, `43 09`, has no carrier on the disc |
| `8004fe5c` `801d5854` | measurement | neither is a gap - see below |

A later refresh added four more, and the first reading of them - that each is
wired on a host inside the union and each waits on a **rung nobody wrote**, so
all four are (a) - held for three. Reading the ports rather than the addresses
moves one of them and corrects the *reason* for another two:

| address | verdict | what the reading found |
|---|---|---|
| `801ed710` | (a), converted | `play_compose_ladder`'s dev-menu rung already taps Square for the Records page and asserts it drew; the export enters `records_screen_draws_for`. The step the row named existed |
| `801d64a8` | (a), converted | the step the row named also existed - and did not work. `menu_depth_ladder`'s Arrange rung drove the row and the sort never ran; see below |
| `801da2a0` | **(b)**, since closed | not a missing rung. The reorder page opens off the Status screen's confirm, and `ListOrderSession::open` takes its own reject arm on an empty list - so the gate is a record with a spell in it, which `pause_learned_content_ladder` seeds |
| `801d5944` | (a), converted | the bucket was right and the step was writable: a shop sell driven to its quantity window, now a rung. The host claim attached to the row was wrong - see below |

`801da2a0` is a gate, not a fixture. `sub15_list_source` is reached from
`ListOrderSession::open`, which the Status screen's `Cross` arm calls with
`status_spell_rows`' list for the shown character - each living member's own
`spell_list()` off its `0x414`-byte record. A cold-start party carries
`count = 0` there, retail's Seru magic being learned rather than granted, so the
confirm hits the `None` arm and the page never opens. That is [a gate that
closes by seeding the one piece of state it is](#gates-behind-the-b-rows): one
learned spell on one record, which is a write the engine already makes
(`magic_xp::learn_spell_prepend`, the Seru-capture ladder's own route).

**`801d64a8` is the sharper of the two**, because the rung that names it was
canonical, green, and not reaching the code. The export over that ladder's own
binary reports `arrange_bag_slots` and `PauseItemsSession::arrange` at zero
while the rung passed: it drove Throw Out first, discarded a cold-boot bag
small enough to empty, and retail's own "scan the bag, buzz if empty" dispatch
then swallowed the Arrange confirm. The idempotence check the rung scores on
cannot see that, because a sort that never runs leaves the drawn list
identical to itself - the assertion is true of both outcomes it was written to
separate. Arrange runs first, on the untouched bag, behind an explicit
non-empty precondition.

The generalisable part is the shape rather than the bag: an invariant
assertion passes vacuously when its subject did not execute. Idempotence,
determinism, "the total did not change" and "the list is still sorted" are all
of that family, and each is exactly what an unreached kernel produces. A rung
scored on one needs either a precondition that fails when the kernel is
skipped, or a positive effect to assert - and a coverage export is the only
thing here that tells the two apart.

`801d5944` was filed here with a second question attached - that its painter is
called from the browser play page and from no native site, so "no ladder entered
it" and "one host cannot enter it" were both true of the address and only the
first was a reach verdict. The host half of that is wrong.
`sell_quantity_draws_for` had a native call site in the same block as the
buy-side painter, filtering the same descriptor id 37, since long before the row
was written; today that block is the shared
`legaia_engine_screens::shop_window_draws` both hosts call. What survives is the
distinction the row was drawn to make: a reach bucket answers what a fixture
would do, whether the other host owes a call is
[`host-drift.md`](host-drift.md)'s question, and conflating them would let a
drift row be closed by writing a ladder. What does not survive is this row as
its example - the address is an ordinary `(a)`, and a shop sell rung on either
host converts it.

The way it got written is the reusable part, because the grep that produces it
looks conclusive. A workspace-wide search for the symbol answers with the
`engine-ui` definition, its own unit tests and the compose oracle first, and
both call sites sit past a `| head` boundary - so a scan that is not counted,
or is read off a truncated pipe, reports the definition side and no callers at
all. The cheap guard is to grep the host directories by name
(`crates/web-play/src`, `crates/web-viewer/src`, `crates/engine-shell/src/bin`) rather than the tree,
because a host claim is about those places and nowhere else.

The pairing was the verdict-shaped part of the set, and it held: `801d1288` is
the Muscle Dome tally's per-lane voice resolve and `80065034` is the audio side
it keys, so they are one row's worth of work and not two.

<a id="a-third-refresh-nine-added-rows-and-three-rungs-that-were-not-reaching"></a>

#### Rows from the third refresh

The next refresh added nine, plus `801d6058` - a row this page had already
closed. Every one has a verdict, and the shape of the closures is the reusable
part: four rows were behind a rung or a fixture that looked like it
reached them.

| addresses | verdict | what closed it |
|---|---|---|
| `801cf760` | (a), converted | `menu_depth_ladder`'s Equip rung named Best Equipment and never ran it: the Equip row opens on the character picker (`0x12`), so its one Cross picked the character. It now presses twice and seeds a better sword, because a cold bag gives the applier nothing to change and the confirm is a buzz either way |
| `801d3fd0` `801d40dc` | (a), converted | the dance's sequence-clear banner needs a **matched** note. `play_minigames_host` reads the run's judged symbol and presses it as the beat clock wraps; on lane 0 only a closed chain scores, so the score moving is the assertion |
| `801d6310` | (a), converted | the Baka cameo's pose, with `801d65f8` - see [the rows no ladder converts](#rows-no-ladder-converts-and-why) |
| `801dbddc` `801dbec4` | (b), converted | the Rot stamp on the arts entry and the Curse plate on the ring, both behind an ailment on the acting member. `status_marks_page` seeds it through the tracker an inflicting strike writes and scores each mark against the same fight with no ailment |
| `801f6d48` `801f7088` | (b), converted | retail's visible-tile crop, which the shared kernel answers only at the retail camera preset - and both hosts start on a wider one. `view_window_crop_page` takes the page's distance control to `retail` and back |
| `801f2134` | (c), wired | the hub's close tick (slot `0`): `FUN_80035A4C` begins closing every panel, then the text actors tick and `scene[+0x3E]` clears once the input lock `_DAT_8007BB80` is down. Three retire arms store `+0x50 = 0` (slots `4` / `6`, `FUN_801F1CD8` / `FUN_801F1D48`, and `FUN_801EE5D4`'s case 4 at `0x801EE8EC`). `PanelActorHost::retire` follows id `0` into `PanelActorKind::CloseTick` and retires off the tick rather than dropping the actor at that exit, and `world_map_render_ladder`'s fill-fade rung requires the tick to have run |
| `801d6058` | **tag move** | the `PORT:` sat on `AmbientEmitter::step`, a collecting wrapper only unit tests call; the world tick runs `step_with` on every cold field entry. The tag is on `step_with` now - the row was the anchor, not the reach |

Three of these failed the same way the Arrange rung did above: a rung, a
door-warp test, or a page that opens the right screen and stops one input
short of the routine - a character picker in front of the slot browse, a
press off the beat, a pad still held from the previous prompt (the status
ladder's Left press was swallowed until the ring frame was released first).
Each new rung asserts a positive effect and was checked against the run
without its precondition.

<a id="two-of-the-added-rows-were-the-anchor-mechanism-not-a-gap"></a>

#### Rows caused by the anchor mechanism

`8004fe5c` and `801d5854` are both `//!` module anchors, and a module block
has no span of its own, so each inherited the verdict of whatever function
followed it - the fall-through this page already documents. Read against the
address instead of against the anchor, both are ordinary production code:

- `8004fe5c`'s `route_sfx_cue` is called from the melee-impact path in
  `world/battle/loop_driver.rs`, behind retail's own `target_anim < 0x10`
  guard, so any driven fight that lands a physical hit runs it.
- `801d5854`'s ported body is `battle_cam_script::apply_death_reframe`, called
  from `drive` - the battle camera's own per-frame script - on the case-8 arm
  when the framed target's HP reaches zero. Its `battle_action.rs` module
  anchor is one of eleven addresses on two `//! PORT:` lines and says nothing
  about this routine at all.

So the work these two named was a **tag** move, not a fixture, and both have
moved: `sfx_cue.rs`'s module line is a `REF:` and the `PORT:` sits on
`route_sfx_cue`, and `battle_action.rs` lists `FUN_801D5854` as a `REF:`,
leaving the address to the function tags on its arms (`apply_death_reframe`
among them).

<a id="a-fourth-refresh-thirty-added-rows-two-of-them-closable-here"></a>

#### Rows from the fourth refresh

The next refresh exported every canonical member but `full_game_ladder`, whose
instrumented debug run outlasted the round and was stopped - so its row in
the `PARTIAL UNION` line is a missing export, not a red one, and any row only
that ladder entered reads never entered until it is re-exported. The wipe
`801dd784` (`ShutterBars::step`, op `43 0C`) is the one row that moved back
for that reason as far as the rest of the union shows: its carriers are
`town0c`, `balden`, `balden2`, `deroa` and `station3`, and no other member
walks a script of theirs to the op. The recipe stays debug-instrumented on
purpose ([the `--release` trap](#a---release-export-cannot-tell-never-called-from-inlined)
applies to `release-test` too); the cost is answered by exporting that ladder
first, or alone.

The thirty added rows, with verdicts:

| addresses | verdict | what the reading found |
|---|---|---|
| `801dce20` | (b), converted | window 31, the Point Card toast. `MenuRuntime::arm_point_card_toast` returns early unless the bag holds item `0xFE`, and a cold bag never does, so every shop rung bought without painting it. `point_card_toast_page` seeds the card through the page's item cheat, buys into the bag off the equipment shop's recipient picker by pad, and requires the toast and a composed frame that differs from the same walk with no card |
| `801d6f10` | (c), retail-dead | the fishing miss / retry banner. Disassembly of the fishing overlay: the driver's state word `0x801D926C` is referenced from no other image, and none of its stores writes `0x2D`; the banner's timer `0x801D9268` is stored only inside case `0x2D` itself. Nothing seeds it in retail, and `FishingBanners::miss` has no starter in the port - see [`minigame-fishing.md`](../subsystems/minigame-fishing.md#open) |
| `80029888` `80029dd8` | (a) battle, (b) field | the shatter renderer. The producers run headless - `battle_depth_replay` builds a non-zero `ShatterInput` off a cast's `+0x1BA` - but the kernel runs only in the hosts' draw paths, and no composing member holds a shatter word. On the field the `43 07` carriers are sixteen scenes (`asset field-op-census --only "43 07"`); a page entry of each, ticked 1800 frames, raises none, so every carrier sits behind a talk or story gate. Next step: a `battle_render_ladder` rung parked on a cast that raises `+0x1BA`, or a page ladder that seeds one carrier's gate |
| `80045bb4` | (a), effects | the bank-3 `GT4` sixteen-way split, built by `engine-effects::effect_default_arm` only for a default-arm node whose mode carries bit `0x20`. No composing battle member stages one |
| `801f7c18` `801f7dd0` | (a), cast | Swordie's (spell `0x88`, PROT 0910) split-panel and slash-streak packets, composed by `engine-screens::screen_layers` while that module is up. No composing member casts Swordie |
| `801f76c4` `801f7820` `801f78a4` `801f7a80` `801f7ae8` `801f7ea4` `801f7f2c` `801f7f34` `801f7fa8` `801f7fe8` `801f800c` `801f8078` `801f813c` `801f82d8` `801f835c` `801f84a4` `801f8748` `801f89d4` `801f8ab0` `801f8adc` `801f8c30` `801f8e68` `801f92ac` | (a), cast | the slot-B stagers' spawn arms, dispatched by `World::run_part_stager_calls` (`cast_band/module_stager_spawns.rs`) off the op-`0x20` calls a module's parts queue. The function runs under `battle_depth_replay` and `soak_harness`, but its per-module arm dispatch never executes in any member: no ladder's cast reaches a part that issues op `0x20`. The cast ladders seat modules without running their parts' move programs that far |

The shatter, split, Swordie and stager rows belong to the battle effects and
cast work, and each needs a composing or cast-driving rung rather than a wire:
every one has a production caller on both hosts.

<a id="rows-no-ladder-converts-and-why"></a>

## Rows that no ladder converts

The rows below are never entered over the current union and were either not
cited on this page before or were cited with a verdict that does not hold.
Each carries the reason the [corpus survey](#the-fastest-converter-is-the-test-corpus-run-under-coverage)
found no driver - either no test in the engine crates enters it, or the only
one that does was declined for the reason given.

| address | bucket | why |
|---|---|---|
| `80035bd0` | (a), converted | the SFX ring's replace-last op. `World::replace_last_sfx_cue` produces it and only the hosts' SFX schedulers consume it. The native one exists only with an audio device; the page's exists on every build, so `world_map_sublist_sfx_page` drives the overworld sub-list (Square, then Cross on row 0) and requires cue `0x20` to come due on the page ring (`play_sfx_state_json`'s `last_ring_cue`) |
| `8004c650` | (c) | `find_arts_record` carries `REPLACED-BY` (the typed arts catalog) and is live only through the permissive graph; no host is owed a call |
| `801d31b0` | (d), no carrier | `emit_strip`, wired on both hosts' render passes off the move-VM extension's sub-op `0x2C` requests. No shipped move program issues `2F 2C`: `move_ext_strip_census_disc.rs` walks every scene's stager records and every type-`0x05` MOVE slot and finds none (see [`move-vm-overlay-ext.md`](../subsystems/move-vm-overlay-ext.md#the-scanline-strip-emitter-0x2b--0x2c--0x2d)). The earlier "a composing member parked where a shipped program issues it" had no such place to park; a hand-built program would prove the interpreter, not reach |
| `801d65f8` | (a), converted | the Baka duel cameo's eye blit (`BakaDuelAssets::apply_wink`). The cameo spawns only when the round setup reads Triangle held (`0x801D0190..0x801D01C4`); `play_minigames_host` plays the cabinet twice, with and without Triangle held, and requires the page's duel VRAM to differ. `801d6310` (`cameo_pose`) converts with it |
| `801db9c4` | (b) | see [the gate table](#gates-behind-the-b-rows) - disassembly-grounded |

Four rows left. Three went through the headless frame tail and the ladder
written on it, `world_frame_tail_ladder`, and one through a page ladder. The two corpus rows did not need the ladder to be
reachable - they needed a headless run to execute the world side of the
frame tail at all (see
[the structural note](#what-a-pad-only-ladder-structurally-cannot-execute)).
Once `BootSession::tick` ran it, the full-game ladder's own segments entered
both: `801e45bc` through a shipped field stager whose move program issues
`2F 0E` / `2F 12`, and `80057914` through the ending band's op-`0x43`
sub-`0x12` carriers, whose queued copies nothing had ever drained. The ladder
drives each through a named shipped carrier as well, so neither verdict rests
on how far the full-game ladder happens to get:

| address | was | route |
|---|---|---|
| `80057914` | (a), no ladder enters the ending band | a shipped `43 12` stepped by the field VM, drained by `World::step_field_vram_effects` |
| `801e45bc` | (a), census under a `NullHost` only | a shipped Bezier stager seated with `World::spawn_field_stager` and advanced by `World::step_world_frame_tail` |
| `801d57e8` | (a), no member commits an all-target command | `commit_log_all_target_page`: a played-through card (a cold start's ring refuses the Magic arm, status bit `0x1000`), the cheapest whole-row spell off the disc's spell table learned to the top of the lead's list, and the pad's Begin / Magic / row 0 - the commit lands the row label while the next member's ring is up |
| `801d7a5c` | (a), minigame | a reel gesture matching a cadence template in the world's fishing tick - the Splash event is a cadence match while the lure waits, not the `Casting -> Fighting` edge the old verdict named |

Two rows left the table above through page ladders, and both were closer
than their verdicts said. `801e0418` was already drawn on both hosts - the
save-select backdrop is `title_band_sprites`' dim arm, which returns
`title_strip_sprites` - so the row was reach, not wiring:
`title_backdrop_parity` walks the page's title Continue into its Continue screen
and holds the backdrop to `title_strip_sprites` strip for strip, and the
`legaia-engine` binary's `title_backdrop_tests` hold the native
`boot_title_band_state` to the same list. `801dbc30` was drawn on both hosts
too; it now rides one builder (`battle_command_ui::battle_command_menu_sprites`,
switched by `battle_raseru_cross_out`), and its gate had a second raiser the
row missed - see below.

## Gates behind the (b) rows

| gate | rows | what has to happen |
|---|---|---|
| a pose `>= 6` on battle actor slot `>= 8` | `801db9c4` | `FUN_801D5854`'s invalid-slot guard (`0x801D58C8..0x801D58E8`: `sltiu v0,s4,0x6` then `sltiu v0,s5,0x8`, and only when both fail `li s4,0x9` + `jal 0x801DB9C4`). The Item band issues it: states `0x3F` / `0x40` pass the stacked target byte, which is a group code (`8` / `9`) for an all-target item such as Healing Bloom |

The Master-course gate closed on the other raiser. `801dbc30` needs bit
`0x200` of the special word in a command ring a member opens. The dome's Master
course is one raiser (flag `0x538`, word `0x321`); battle init's first-monster
arm is the other - Tetsu, monster `0xAF`, whose one row is `town0d` row 4 - and
a forced fight there is an ordinary play-page encounter. `raseru_cross_out_page`
opens that ring and a `map01` control ring, and asserts the mark on the first
ring frame of the one and its absence from the other.

The learned-spell gate this table last held (`801da2a0`) closed the way this
page's other gates did - `pause_learned_content_ladder` writes the one
learned spell a capture would leave, and the pad does the rest. The two rows
it held before that are gone too, and they went different ways.

slot-bonus was stale, not open. Its five
`legaia_minigame_formats::minigame_slot_scene` kernels (`801cec94` `801cfff0`
`801d069c` `801d0fa8` `801d3230`) are entered - a coverage export over the full
union measures every one of them - and the pair of ladders that does it,
`slot_bonus_marquee` (the disc-data half, which also spawns `asset slot-scene`)
and `slot_bonus_marquee_ladder` (a played bonus round), have both been canonical
for some time. A gate row outlives its gate silently, because nothing joins this
table against an export; re-read a gate against `CANONICAL_LADDERS` before
quoting it, the same guard the `reach`-cell note above asks for.

Seru capture closed with a ladder, and the coverage number could not tell.

The former spirit-cast (5 rows) and summon-cast (3 rows) gates opened with
the item-band wiring and the summon-spawn ladder; the "battle-escape" gate
was a misnomer for the timed-flags scene countdown. Two more closed with the
ladders above: the cast-module id gate (11 rows) and the capture-class
cast gate (2 rows).

The Seru-capture row (`801e92dc`, `magic_xp::learn_spell_prepend`) never needed
a fixture to make its *number* move: the coverage side was already satisfied,
because `battle_depth_replay` - a canonical member - calls
`learn_spell_prepend` from its own test body to seat a caster. That executes
the function, so the reach row read converted while the production route
(`World::resolve_captures`, reached from battle teardown) ran in no ladder at
all. A row whose only executor is a ladder's setup code is entered and undriven
at the same time, which is the one shape this page's buckets cannot express.

`seru_capture_ladder` drives the route: a capture spell cast in a live
fight, the roll landed on a weakened monster, `World::finish_battle` ->
`World::resolve_captures` -> `seru_learning::record_capture` -> the record-side
prepend, asserted on the record rather than on the call. Its two seeds are both
preconditions and neither is the gate's behaviour - the monsters sit at 1 HP
because retail's roll scales with the missing-HP fraction, and the
capture-points total is seeded just under the Seru's learn threshold the way a
resumed save carries it, because one fight banks one capture's worth and the
learn edge is otherwise unreachable from a cold start.

The instrument cannot see that this happened. The ladder's own export
reports `0 unique` - every address it enters, some other member enters too -
so the closure is invisible to the number and visible only here. That is the
honest cost of the shape: when a row's executor was setup code, the fixture
that fixes it converts nothing.

Four more gates closed the same way, and the pattern is worth naming: a
gate closes by seeding the one piece of state it is, not by waiting for a pad
stream to earn it. The `MAN_LOAD_RESUME` flags, the talk lock, the
confuse-class bitfield, the `4C D3` scene, the ledge and the visited-map
record are all one write each, and every one of them is a write the engine
already makes somewhere. What a fixture must not do is invent the *content* -
three of the six take their bytecode from the disc corpus through the field-VM
disassembler, because a hand-built script proves the interpreter runs and not
that any shipped scene reaches the arm.
