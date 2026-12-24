# Runtime reach triage

The port catalog says which ported functions a host *can* reach. This page lists the ones that a
scripted playthrough does not execute, and why.
[`replay-port-coverage.py`](../../scripts/ci/replay-port-coverage.py) joins `cargo llvm-cov`
output for the replay ladders (tests that play the game by pad or by a seeded state) against the
catalog's `// PORT:` anchors. The functions that it calls *live but never entered* are the reach
worklist. Each address on that list gets one verdict here: a gap in the port, a gap in the
ladders, or neither.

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

A row leaves this page in one of four ways: a ladder enters it, the wiring lands, its static
verdict stops being `live`, or an existing test that already drives it is added to the set of
ladders. The page gives no totals, because every new ladder changes all of them; run the report
for current figures.

In this page, to *convert* a row is to make some ladder enter it, and the *union* is the set of
ladders whose coverage is joined, `CANONICAL_LADDERS` in
`scripts/ci/replay_port_coverage/ladders.py`.

Sections of this page:
[Running it](#running-it),
[Reading the report](#reading-the-report),
[Converting a row](#converting-a-row),
[Errors when reading a figure](#errors-when-reading-a-figure),
[Code a pad-only ladder cannot reach](#code-a-pad-only-ladder-cannot-reach),
[Open rows](#open-rows),
[`engine-core`](#engine-core),
[Per-crate verdicts](#per-crate-verdicts),
[Actor VM bytecode source](#actor-vm-bytecode-source),
[The op-`0x49` submode screens](#the-op-0x49-submode-screens),
[Cast-module band](#cast-module-band),
[Battle render, battle target and arts swing](#battle-render-battle-target-and-arts-swing),
[Ladder proposals](#ladder-proposals),
[Gates of the (b) rows](#gates-of-the-b-rows),
[Rows that no test entered](#rows-that-no-test-entered),
[Rows added by refreshes](#rows-added-by-refreshes).

## Running it

```bash
python3 scripts/ci/replay-port-coverage.py --list-ladders   # <test> <package> per union member
scripts/ci/export-replay-coverage.sh                        # one target/cov-<test>.json per ladder (hours)
scripts/ci/export-replay-coverage.sh battle_render_ladder   # only the named ladders
python3 scripts/ci/replay-port-coverage.py                  # join every target/cov-*.json
python3 scripts/ci/port-catalog.py --live                   # writes target/port-catalog/catalog.csv
python3 scripts/ci/replay-port-coverage.py --page-audit     # no export needed
```

`export-replay-coverage.sh` writes one `target/cov-<test>.json` per ladder, the two disc-heavy
ladders last; the script's module docstring explains the recipe. The join keeps a `.reduced` file
beside each export with only the spans it reads, and reuses it while it is newer than the export.
The script exits 0 when no export is present.

| Option | Effect |
|---|---|
| `--json PATH` (repeatable) | reads the named exports instead of globbing |
| `--out` | report path (default `target/port-catalog/replay-port-entry.md`) |
| `--fail-on-disclosed` | exits non-zero when a `NOT WIRED` anchor ran |
| `--selftest` | exercises the item-verdict resolver |

<a id="a-row-can-leave-this-page-without-a-ladder-reaching-it"></a>

### Page audit

`--page-audit` joins every backticked address on this page against the catalog CSV. It names the
rows that are ported but no longer `live`, with the reason (`REPLACED-BY:` or a `NOT WIRED:`
disclosure). Such a row belongs to `--live-audit` and
[`live-audit-triage.md`](live-audit-triage.md): remove its citation here. Run the audit before an
export, since an export is a full instrumented build per ladder.

The audit checks addresses only. Nothing checks that the text of a row still describes work to do,
so before quoting a row, look up its ladder in `CANONICAL_LADDERS`; a fresh export settles it.

## Reading the report

<a id="buckets"></a>

| Set | Meaning |
|---|---|
| entered | Some run executed a region of the anchor's function |
| never entered, worklist | Live, not executed, and needs a verdict in one of the buckets below |
| never entered, disclosed and receiver-gated dead | The source says that it is not wired, and the strict graph agrees ([below](#a-live-row-its-own-tag-and-the-strict-graph-both-call-dead)) |
| entered, through a facade | The tag is on a file that only declares submodules ([below](#a-facade-tag-reads-its-subtree)) |
| not observable (const) | The tag is above a `const` / `static` / `type` alias, which has no lines to execute |
| not observable in any binary | No binary in the union has a record for the anchor ([below](#a-row-can-also-be-neither-entered-nor-never-entered)) |
| defect lists | Disclosed `NOT WIRED` anchors that executed, and the item-verdict defects. Normally empty |

A const anchor resolves through executed references (`port-catalog.py: item_reference_patterns` /
`item_reference_hit`), and otherwise is listed as not observable. Type anchors resolve through the
executed methods of the type's own `impl` blocks.

<a id="a-live-row-its-own-tag-and-the-strict-graph-both-call-dead"></a>

### Disclosed and receiver-gated dead

Every permissively-live anchor of such an address carries `NOT WIRED:` or `REPLACED-BY:`, and the
strict graph reaches none of them (`disclosed_dead_addresses`). It is not reach work. A row that
the report marks *no record* has no function record in any ladder binary, because nothing links
the function. It is listed here and not as unmeasured, since the only ladder that could enter it
would call what the source disclaims. If a ladder later enters one, it appears as *disclosed
executed*. The memory-card I/O machines (`card_bu_io.rs`, `card_flow.rs`), the in-field save actor
`80024190`, the stream-file reader and `scene_name_sync.rs` are such rows.

<a id="a-facade-tag-reads-its-subtree"></a>

### Facade tags

A `//! PORT:` tag on a `foo.rs` that only declares the submodules under `foo/` names a file with
no function, so no binary has a record for it. The module tag means "anything in this module ran",
and for a facade the module is its subtree, so the verdict is read from the files under `foo/`.

<a id="a-row-can-also-be-neither-entered-nor-never-entered"></a>

### Not observable in any binary

If no binary in the union has a record for the anchor's file (link-time dead-code removal), the
verdict is unmeasured, and converting it means linking the crate from a ladder. A function anchor
is also listed here when its file is present but no record overlaps the function's own span. A
generic function, for example, is emitted only where it is instantiated, and reading the next
function's record instead would credit the wrong routine. The measured cases are
`actor_node_pool.rs` (`engine-vm`), `overlay_rng.rs` and `battle_stream_slot.rs`
(`engine-battle-vm`), `clut_fade_actor.rs` and `code_lock_actor.rs` (`engine-field`) and
`incense_window.rs` (`engine-system`).

Membership of this set is a link-time property of the union's binaries, so it changes when the
ladder set changes and says nothing about the port. These files have had records in one export and
none in the next, with no change to them. Bucket (c) below is therefore defined by a scan of the
source, which gives the same answer whatever binaries exist.

### Buckets of the worklist

- **(a) NO-LADDER** - reachable in real play on at least one host, but no ladder drives that
  content. It needs a fixture, not a wire.
- **(b) GATED** - reachable only behind a story flag, scene or game state that the ladders do not
  reach. The gate is named per row.
- **(c) HOST-DEAD** - the static graph finds a caller, and nothing on any host reaches it in play.
  These are `live` in the permissive graph, so `--live-audit`'s *undisclosed inert ports* section
  cannot see them. Never assign this from the static verdict: each row needs a strict caller scan
  with comment lines dropped and `#[cfg(test)]` bodies excluded.
- **(d) NOT-PLAYTHROUGH** - no playthrough would run it. A preservation parser whose host is a CLI
  subcommand is *wired* ([`stale-not-wired-triage.md`](stale-not-wired-triage.md)); "no engine
  consumer" is a different claim and is written as one.

A bucket describes the Rust anchor and not the retail routine. The question is which host calls
this item.

<a id="rows-a-refresh-added-and-nobody-has-bucketed-yet"></a>

### Rows without a bucket

A refresh converts rows and also adds them, because every port that landed since the last export
arrives without a verdict. Until someone has read the port, list a new row here with the one fact
that the refresh establishes, that no ladder entered it.

| address | crate | anchor |
|---|---|---|
| *(none)* | | |

## Converting a row

<a id="a-third-way-a-row-closes-promote-the-oracle-that-already-drove-it"></a>

### Check the existing tests first

Before writing a fixture for an (a) row, grep the test corpus for its address. A passing test
outside `CANONICAL_LADDERS` exports nothing, so its rows keep reading *never entered*; adding it
to the list ("promoting" it) converts them. Add a new ladder to the list in the commit that writes
it.

<a id="the-fastest-converter-is-the-test-corpus-run-under-coverage"></a>

To check the whole corpus at once, build every engine integration test instrumented, export each
alone, and join each against the never-entered set. This costs about as much as one canonical
union. A hit is only a candidate: a test converts the row only if it drives it through the path
that a host calls. These were declined for that reason:

- the move-VM census tests, which run a `NullHost`;
- `stream_file_real`, which runs the test-only `StreamFileHost`;
- `scene_chain_e2e`, which calls `SceneHost::bgm_seq_bytes` itself (`FUN_800243F0`'s tag is on
  `SceneHost::music_bank_entry_bytes`).

A promoted test that is not pad-driven joins the list with the disclosure of the L3 members
(record-seated, driven through the ordinary engine path), and it counts sites, not disc
occurrences. A `#[cfg(test)]` module cannot be a member, because the list takes `--test <name>`
integration targets.

### Rules for a fixture

| Rule | Reason | Example |
|---|---|---|
| Seed the state that the gate tests, then run the ordinary engine path | Each gate so far is one write that the engine already makes somewhere; a pad stream may never earn it | the `MAN_LOAD_RESUME` flags, the talk lock, the confuse-class bitfield, the `4C D3` scene, the ledge, the visited-map record |
| Take script bytecode from the disc through the field-VM disassembler | A hand-built script proves that the interpreter runs, not that a shipped scene reaches the arm | `field_vm_op_arms_disc`, `gated_field_arms_disc` |
| Assert a positive effect | Idempotence, determinism and "the total did not change" also hold when the kernel never ran | [the Arrange rung](#arrange-rung) |
| Check that the rung reaches the code and not only the screen | Code behind a won match, an afforded row or a matched note is not run by opening the screen | [rungs that stop short](#rungs-that-stop-short) |
| Give a render-pass row a ladder that composes a frame | No headless ladder calls a render pass | [the fog emitter](#a-render-pass-row-needs-a-composing-ladder-not-a-deeper-one) |
| Look for a production caller of one named address before writing a ladder for a group | A ladder cannot enter what no host constructs | [the composed-overworld rows](#the-composed-overworld-trio-has-no-constructor-on-any-host) |

<a id="the-op-census-names-both-carriers"></a>

### Field-VM ops

For a row behind a field-VM op, the question is whether any shipped scene carries the op. The [op
census](field-op-census.md) answers it for any opcode, by sub-arm, at decoded opcode boundaries. The censuses of `legaia-engine man-scripts` (`--system-flag-census`, `--motion-flag-census`, `--op49-window-census`) each report one family of ops. A byte scan does not answer it, because every `0x37` / `0x41` byte in dialog text would count. A clean count
of zero moves the row from (a) to (d), since there is no fixture to write. Any other count names
the scene to write one against.

| Op | Carriers | Row |
|---|---|---|
| `4C EA` | three coherent occurrences, one per kingdom world-map bundle (`map01` / `map02` / `map03`). The `map03` one, partition 2 record 9, is the reference: a named scene change, a self-looping jump, the op, then a wait and another self-loop, so the hand-off never returns | `8003c7ec`, entered |
| `4C 52` | seventy across twenty-five scenes (`geremi` and the two `ropeway` variants among them): the chest script's item consume, one `0x1F` line into every record that carries it. The op reaches its unequip leg only when the bag misses, so the fixture puts the item on a character | `800430ac`, entered |
| `43 0C` | 35 clean occurrences across five scenes (`town0c`, `balden` and its `balden2` variant, `deroa`, `station3`): the cinematic wipe | `801dd784`, entered |
| `43 09` | zero, clean or total: the position tween | `801dd4c4`, (d) |

The census walk has to continue past a record's first text segment; one that stops there counts
one `4C EA` and three `4C 52`.

<a id="a-wire-that-lands-with-its-ladder-never-becomes-a-row"></a>

### Wires added with their ladder

A change that wires a field-VM arm should measure the arm against its disc carriers in the same
change, so that it never becomes a row here. `clone_reflection_effect_arms_disc` does this for
three arms. It has the form of `field_vm_op_arms_disc`: sites are taken from the disc corpus at
decoded instruction boundaries behind the census tools' clean-resync run, one per scene, then
stepped in a real `World`.

| arm | what the ladder drives | carriers it takes |
|---|---|---|
| `4C 14` actor clone (`FUN_801D835C`) | the seat, then the clip-fade pool kernel (`FUN_801D820C`) to the frame its 12-bit accumulator fills and the retire sweep collects it | `vozz`, `retona`, `urudre3` |
| `4C 86` reflection install (`FUN_801E573C`) | the seat's two endpoints, then one pool pass of the tick (`FUN_801E5154`) mirroring the source's pose across the instruction's own plane | `concnow`, `urudre2`, `conc2` |
| `34 0x` screen-effect tween (`FUN_801DE2B0`) | both selectors recomputed from the sub-op byte, then one pool pass turning the seated tween into a screen push (`FUN_80024EE4`) | `town01`, `town0b`, `town0c` |

Each ladder also steps the pool tick, because the install alone writes no pose and the tween alone
emits no push. `chapter1_frontier_ladder`, the member that walks scenes, enters the clone seat and
the reflection pair too, through the `conc` band and the clone's carriers. It does not enter the
clip-fade tick or the reflection tick's *spawner*, because it never stays in the beat that holds
those instructions.

## Errors when reading a figure

| Case | What happens | What to do |
|---|---|---|
| <a id="a---release-export-cannot-tell-never-called-from-inlined"></a>`--release` export | `-C instrument-coverage` emits one counter per function; an optimised build inlines small ones and leaves the out-of-line record at zero. Measured: `advance_slice` 40 executions on the default profile against 0 | Re-measure an (a)/(b) row on the default profile; `release-test` has the same fault. A (c) row is unaffected: its evidence is the source-side caller scan |
| <a id="a--p-scoped-export-reports-one-crate-however-many-it-ran"></a>`-p`-scoped export | `cargo llvm-cov -p <pkg> --test <name> --json` limits the report to that package's sources. A ladder whose yield is in other crates reads as changing nothing | Run with `--no-report`, then a bare `cargo llvm-cov report --json` over the profiles |
| <a id="a-ladder-that-fails-and-a-ladder-nobody-exported-are-the-same-line"></a>partial union | The `PARTIAL UNION` line names members with no `cov-*.json`; a member that nobody exported and one whose run failed look the same | Read the line against the export run's log. A failed member hides every row it converts |
| <a id="a-worktree-export-is-a-disc-free-export-unless-the-data-is-found"></a>worktree export | Most members find `extracted/` and `saves/library` by relative path, and `critical_path_replay` / `minigame_replay` by the compile-time `CARGO_MANIFEST_DIR`. In a worktree they skip, pass and still export | Newer members take `LEGAIA_EXTRACTED_DIR` / `LEGAIA_SAVES_LIBRARY`. For the rest, run from a shadow crate directory whose `../..` links the real data. A member that found its data prints no `[skip]` line |
| dirty export | An export built partly before and partly after a source edit mixes two line maps for that file | Export from a clean tree; a member whose own test file changed can be re-exported alone |
| stale export | An old export is scored against today's line map. A function that moved reads as never entered (the tutorial machine `801f6b70` / `801f747c` did), and a new function has no record at all | Re-export every member whose code paths changed before reading a row |
| <a id="a-tag-between-two-functions-is-scored-by-the-next-function-that-has-regions"></a>tag between two functions | `FileCoverage.verdict_at` takes the next span at or after the tag. The three `mode_init_bare` tags took a later function's "executed" and read as disclosed-anchor-executed | Confirm that a caller exists before believing a "disclosed `NOT WIRED` anchor executed" row |
| <a id="a-module-tag-answers-for-its-file-not-for-its-routine"></a>module tag | A `//! PORT:` tag reads as "something in this file executed". `FUN_801CFA48` read entered only because a sibling borrowed the file's `RetailTrig` LUT | Put a tag on the function. A function-level tag in the same file decides, and the module tag is used only for an address that has none. A `type` anchor does not silence it |
| <a id="the-other-way-that-category-misfires-a-disclosure-about-one-arm"></a>disclosure about one arm | The `NOT WIRED:` marker applies to the anchor. Written about one branch, it disclaims the whole routine | Write a gap in an arm's data as prose. `FUN_801DBF9C` (the party cast trigger) runs on every pre-cast expiry; only its `spell_id < 0x25` arm lacks the overlay table at `0x801F4E64` / `0x801F4EDC` |
| first-site attribution | The report emits one row per address, with `sites[0]`. `8002174c`'s row names `apply_morph_weights`, while the address is live through `MorphWeightEnvelope::tick` | Read the anchor list, not the row's symbol |
| file-scoped tags | A `//!` tag, or a `///` tag on a data `struct` with no `impl`, gets a verdict for the whole file. The seven `engine-vm/src/lib.rs` actor-VM addresses read entered while only `Position::new` executed ([`vm-inventory.md`](../subsystems/vm-inventory.md#ported-but-inert)) | Move the tag to the implementing function. A tag above a `const` anchors to the item ([`port-catalog.md`](port-catalog.md)); `80037174` sits on `pub struct CutsceneNarration`, and `801d603c` on `choice_panel_draws_for` |
| group cells | One verdict for several addresses hides the ones that a ladder does not enter | Check each address of a group in the report |
| executor is setup code | A ladder that calls the function from its own test body enters the row while no ladder runs the production route | [Seru capture](#seru-capture) |
| truncated caller search | A workspace grep lists the definition, its unit tests and the compose test first, and the call sites may be past a `head` | Grep the host directories by name: `crates/web-play/src`, `crates/web-viewer/src`, `crates/engine-shell/src/bin` |

Under the module-tag rule three addresses need a function-level reading:

| address | bucket | why |
|---|---|---|
| `801cfa48` | (a), promoted | Wired on both battle hosts (`World::active_effect_kind4_draws`); no pad ladder drives a move program issuing op `0x42`. `effect_ribbon_carriers_real` stages all four shipped carriers (PROT 0923 / 0934 / 0957 / 0964) through `World::spawn_summon` and `World::tick_summon`, and is a canonical member under the promoted-test disclosure. `801d0290` is the same gap: the ribbon is that generator's only consumer |
| `801d9110` | (a), converted | `pause_learned_content_ladder` seeds a learned field heal, MP and a hurt lead, confirms caster and spell by pad, and requires the phase that the spell's `+2` flag selects plus an HP rise |
| `801dba90` | (d), converted | `reward_banner`, live only through the Muscle Dome session's reward path. Nothing in retail reaches the routine ([`engine-vm`](#engine-vm)), but the minigames page composes its victory banner through it; `dome_ladder_and_hub_real` plays a contest to `won` and requires the banner |

<a id="a-shared-kernel-has-no-address-so-this-instrument-is-silent-about-it"></a>

### What the report cannot show

- **Code without an address.** A per-frame decision that both play hosts share (the occlusion
  fade's arming gate and body centre, the save-select phase layout, the field HUD's projection) is
  not a port of a retail routine, so it has no `// PORT:` tag and never appears.
  [`host-drift.md`](host-drift.md)'s paired-kernel tiers and one ladder per host cover it:
  `crates/web-play/tests/play_page_host_parity_ladder.rs` drives the page's per-frame read surface
  over two disc scenes, and `native_minigame_ladder`'s spawned `play-window` rungs each open on a
  field scene with the occlusion fade at its default.
- **Drawing.** A function can be live, tagged and entered while no host draws its result. The
  `34 0x` arm seats a `ScreenTintPush` per frame, and its row would have closed before any host
  read the pushes. Both hosts composite them through
  `legaia_render_kernels::screen_prim::screen_effect_push_prims`, and
  `crates/web-play/tests/screen_effect_page_prims.rs` checks the draw list: it enters a shipped
  scene whose entry script issues the instruction and reads the page's uploaded primitives back.
- **Which host.** A bucket says what a fixture would do. Whether the other host also owes a call
  is [`host-drift.md`](host-drift.md)'s question.

<a id="what-a-pad-only-ladder-structurally-cannot-execute"></a>

## Code a pad-only ladder cannot reach

The headless ladders drive `BootSession`, which constructs no renderer, no audio device and no
draw list. Each exclusion below comes from the harness, and each has a union member that covers
it.

| Exclusion | Why | What covers it |
|---|---|---|
| draw-list builders (`engine-ui`) | `crates/engine-session/src/session.rs` names neither `engine-ui` nor `engine-render` | `play_compose_ladder` (`crates/web-play/tests/`) drives the play page's `LegaiaRuntime` by pad and composes its whole per-frame read surface |
| `engine-render` | A hard wgpu link that `web-play` does not carry | A spawned `play-window` run: `LLVM_PROFILE_FILE` is inherited by child processes, so a test that spawns `CARGO_BIN_EXE_legaia-engine` gets the child's profile merged into the export |
| `bin/`-resident code | No `#[test]` can *call* into a `bin/` target | The same spawn route. The native window's composition is library code (`crates/engine-shell/src/window/`) |
| native minigames | The window opens each from `WindowEvent::KeyboardInput` (`Ctrl+K` dance, `Ctrl+U` how-to, `Ctrl+L` fishing, `Ctrl+O` slots, `Ctrl+M` Muscle Dome, `Ctrl+B` Baka, `Ctrl+P` prize exchange); `--pad-script` writes a pad word and that handler never runs | `--key-script` (`TICK:KEY`, `TICK:Ctrl+KEY`), composed with `--pad-script`; `native_minigame_ladder` asserts that each rung's captured frame differs from the same tick with nothing open. Needs a display |
| the standalone minigames page | Neither `minigame_replay` nor `play_compose_ladder` drives it | Its own tests in `crates/web-play/tests/` |
| the BGM route | No pad ladder holds a `BgmDirector`: `critical_path_replay`, `minigame_replay` and `play_compose_ladder` never call `SceneHost::route_bgm_events`, and the `BootSession` ladders set `enable_audio: false`. No pad ladder enters a `0x35` sub-op arm or the mixer path | `scene_bgm_transition_ladder` and `crates/engine-audio/tests/audio_session_ladder.rs` (through `legaia_engine_audio::TestAudioSink`). They run a session and are not pad-driven |
| `mdec` | The play page has no STR playback (its FMV arm auto-skips) | A spawned `play-str` run |
| render-pass callers | No headless fixture composes a frame | A composing ladder ([render-pass rows](#a-render-pass-row-needs-a-composing-ladder-not-a-deeper-one)) |

A headless `BootSession::tick` does run the naming prompt's pad edges
(`World::step_name_entry_frame`, so a run that only ticks crosses the opening's op `0x49`; see the
[full-game ladder](full-game-ladder.md#seeding)). It also runs the world side of the hosts' frame
tail, through `World::step_world_frame_tail` plus `World::step_field_vram_effects`: the pending
move-FX seat, the three effect scene-graphs, the battle effect-script spawns, the ANIMATE cues and
the scripted VRAM effects. What the tail returns for drawing is dropped, and the summon-spawn
request stays on the world for a host's mesh seat.

## Open rows

Four rows are bucket (d) on the current worklist, with no carrier or no playthrough to run them:

| address | why |
|---|---|
| `801d31b0` | `emit_strip`, wired on both hosts' render passes from the move-VM extension's sub-op `0x2C` requests. No shipped move program issues `2F 2C`: `move_ext_strip_census_disc.rs` walks every scene's stager records and every type-`0x05` MOVE slot and finds none ([`move-vm-overlay-ext.md`](../subsystems/move-vm-overlay-ext.md#the-scanline-strip-emitter-0x2b--0x2c--0x2d)). A hand-built program would prove the interpreter, not reach |
| `801d553c` | `baka_cabinet.rs`, the developer action-table dump that retail writes as `ot5stat.txt` |
| `801dd4c4` | `field_actor_timers.rs`, the three-axis tween `EasedMove::step`. Its only spawn is field-VM `0x43 09` (`tween_actor_position`, retail `FUN_801DE698`'s one caller), which no shipped script carries ([op census](#the-op-census-names-both-carriers)) |
| `801f1a00` | `strv2_table.rs` (`mdec`). Retail's play loop expands this table once per FMV, but the port never selects the STRv2 arm: only slots 9 and 10 clear the Iki flag and neither file is on the released disc. The `strv2_decode` module states the same chain |

One row is gated, (b). `801db9c4` needs a pose `>= 6` on battle actor slot `>= 8`. It is called by
`FUN_801D5854`'s invalid-slot guard (`0x801D58C8..0x801D58E8`: `sltiu v0,s4,0x6` then
`sltiu v0,s5,0x8`, and only when both fail `li s4,0x9` + `jal 0x801DB9C4`). The Item band issues
it: states `0x3F` / `0x40` pass the stacked target byte, which is a group code (`8` / `9`) for an
all-target item such as Healing Bloom.

The [fourth refresh](#a-fourth-refresh-thirty-added-rows-two-of-them-closable-here) added rows
that are also open, all (a) or (b) and each waiting for a ladder rung: the shatter renderer
(`80029888`, `80029dd8`), the sixteen-way split `80045bb4`, Swordie's two packet builders
(`801f7c18`, `801f7dd0`) and the slot-B stagers' spawn arms. The (c) rows are in the tables by
crate.

<!-- BEGIN engine-core -->

## `engine-core`

Every address of the crate in the never-entered set has a row here, except those that a refresh
has just added ([rows without a bucket](#rows-a-refresh-added-and-nobody-has-bucketed-yet)).

<a id="host-dead-and-what-an-anchors-scope-was-hiding"></a>

### HOST-DEAD rows

| group | addresses | state |
|---|---|---|
| `cd_dma.rs` | `8003dda0` | [`REPLACED-BY`](#replaced-by-rows-are-not-reach-work). `ProtCdDmaHost` is constructed only inside `#[cfg(test)]` and the disc-gated `cd_dma_real_prot` test; no crate outside `engine-core` names `cd_dma`, and `overlay_loader`'s only non-test implementor is that same host |
| `stream_file.rs` | `800559ec` `80055ac8` | [`REPLACED-BY`](#replaced-by-rows-are-not-reach-work). `StreamFileHost` has one production mention, its own `impl` line. Every construction is a unit test or the disc-gated `stream_file_real` test |
| `scene_name_sync.rs` | `8001d7f8` | Disclosed. `sync_scene_name` is called only from that file's tests. The `fn` and a `//! PORT:` module tag share the address, and the module tag carries the liveness verdict, so both need the disclosure |
| `card_bu_io.rs` | `801e0598` `801e3d68` `801e380c` `801e435c` | `REPLACED-BY` `legaia_save::emu::CardView` + `legaia_save::card` |
| `card_flow.rs` | `801e13b8` | `REPLACED-BY` `legaia_save`'s synchronous card writer |
| `field_save_screen_actor.rs` | `80024190` | `REPLACED-BY` the save screen as host screen state ([below](#the-save-screen-actor-is-a-replacement-not-a-wire)) |
| `camera_rel_glide.rs` | `8002149c` | Disclosed. No producer for the family's 20-halfword spawn record |
| `mode.rs` | `80017978` `80025eec` `80025f2c` `80025f74` | Wired: `mode::ModeSeat` wraps `ModeDriver` and `engine-session`'s `BootSession` drives one every frame; `World::tick` resolves `runs_master_frame_driver` (and so `per_frame_stage`) on every host ([below](#the-mode-driver-seat-and-why-scene_mode-cannot-be-the-bridge)) |
| `prize_exchange.rs` | `801dc1cc` | Wired: `World::try_arm_prize_exchange` (op-`0x49` sub-op 7) stages the session and `MenuRuntime::tick` drives it on both hosts; the koin1 test `prize_exchange_disc.rs` reaches it from a real record |
| `save_select/card_io.rs` | `801e3294` | Wired: the flow keeps a `CardIoMachine` while a card screen is up and advances it through `card_frame_tick` each frame, with the poll status from the host's own block backend |
| `ambient_emitter.rs` | `801d5d60` `801d6058` | `801d6058` is wired: `World::install_field_scene_elements` seats the emitter on every cold field entry. `801d5d60` (and `801d5c08`) were duplicate ports, removed: every allocation from their templates is the hop-arc family, live as `field_ledge_hop_arc::{advance_hop_arc, release_watcher_tick}` |
| `effect_ribbon.rs` | `801cfa48` | Wired: the move VM's op-`0x42` carriers arm it and both battle hosts draw `World::active_effect_kind4_draws` ([module tags](#a-module-tag-answers-for-its-file-not-for-its-routine)) |
| `scene_transition_actor.rs` | `80021934` | Wired: `SceneHost::tick` parks every named transition and overworld-portal crossing in `SceneTransitionHold`, which keeps the departing scene ticking and the player engaged for the `0x46`-frame countdown, so a door's exit fade lands before the switch on the actor's mode-2 hand-off. The streaming half stays with the `Scene` load |
| `morph_weight_apply.rs` | `8002174c` | Wired: field-VM `4C D8` -> `FUN_801D77F4` -> descriptor `0x8007068C`, seated by `World::spawn_morph_weight_actor`. `MorphWeightEnvelope::tick` steps from `World::tick_handler_actors`, and `apply_morph_weights` poses the mesh through `World::morph_weight_posed_tmd` on both hosts |
| `shop.rs` | `801db7f4` `801dbd94` | Wired: `MenuRuntime::quantity_session` installs the retail stepper when a list stages a stack and takes the pad for the screen; `ShopConfirm` is not reached from the shop flow ([shop.md](../subsystems/shop.md#the-quantity-screen-is-a-stepper)) |

Three of the routines are heavily used on the disc, so the gap is a port that is not reached and
not a port of dead code. A five-form [address-reference scan](address-reference-scan.md) finds
`FUN_8003DE7C` at 127 `jal` sites spanning `SCUS_942.54` and eleven overlay images, and
`FUN_800558FC` at four (two in SCUS, two in the battle-action overlay). `FUN_80025EEC` is in
twelve slots of the game-mode table at `0x8007078C`: every other entry, the odd-indexed per-frame
modes that the port's tag claims.

#### File-scoped tags on dead rows

A dead routine whose tag is file-scoped reads `live` whenever anything else in its file runs.
`--live-audit`'s *undisclosed inert ports* section then cannot see it, and a truthful `NOT WIRED:`
disclosure on it is reported as false. The fix is to move each `PORT:` tag to the function that
implements the address, with the disclosure on the same item, and to leave a `REF:` on the data
descriptor. `FUN_80020038` was ported as a values-only `const`, so it had no function to tag;
`DrawEnvInit::stores` now holds the three pair offsets at which the values are stored.

<a id="replaced-by-rows-are-not-reach-work"></a>

#### `REPLACED-BY` rows

Most of the `cd_dma.rs` / `stream_file.rs` cluster carries `REPLACED-BY: crate::scene::ProtIndex`.
A synchronous whole-entry read has nothing to wait for, so the job of the CD-DMA read's 127 `jal`
sites is done by the port in another way. The battle party panel's label-actor lifecycle is the
same case: `legaia_engine_ui::battle_hud_draws_for` rebuilds every `TextDraw` from the live model
each frame. A `REPLACED-BY` row is in neither half of the wiring ratio
([`port-catalog.md`](port-catalog.md)). The rows that keep a `NOT WIRED:` disclosure (the CD-DMA
entry point, `read` / `close` in `stream_file.rs`, the `DRAW_ENV_INIT` values, the field
load-entry plan and the party panel's label build) are `--live-audit`'s declared wiring worklist.

Method names affect these verdicts. The receiver gate does not resolve a name with a single
definition in the workspace, so while `StreamFileHost::seek` was the only `seek`, every
`File::seek` linked to the retail seek shim; the method is named `seek_bytes` for this reason. In
the other direction, `read` and `close` in `stream_file.rs` and the four handler addresses keyed
to `mode::per_frame_stage` (through a `.tick(` collision on `ModeDriver`) stay `live` in the
permissive graph, and the receiver-gated graph calls all six inert.

<a id="the-mode-driver-seat-and-why-scene_mode-cannot-be-the-bridge"></a>

### Mode-driver seat

Both hosts drive retail's game-mode table. `BootSession` owns a `mode::ModeSeat` and drives it
once per frame from `tick`; the browser play page's `LegaiaRuntime` owns one too and reconciles it
from its own frame path. [The boot page](../subsystems/boot.md#the-ports-seat-at-the-mode-table)
describes the structure.

Retail's `main` (`FUN_80015E90`, `0x8001615C..0x8001620C`) is a loop over the mode table:

```text
  mode = gp[0x524];  if (mode < 0) exit
  loop:
    handler = *(u32*)(0x8007078C + mode*24 + 0x10);  handler()
    if (gp[0x524] != gp[0x494]) { <mode-change edge> }
    if (gp[0x524] >= 0) goto loop
```

Mode dispatch is the outer level, the per-frame handlers (`per_frame_stage`) are the middle one,
and a handler calls the master frame driver `FUN_80016444`, which is `World::tick` in the port.

| Subject | Rule |
|---|---|
| from mode word to scene mode | `ModeDriver::tick` first sets `world.mode = self.scene_mode()`, which resolves the `(GameMode, warp sub-id)` pair through `GameMode::scene_mode_with_warp`, so a running fishing / dance / casino / duel session is not dropped into `Title`. `mode::WARP_SUB_ID_ADDR` is pinned at both ends: the writer is the field VM's `0x3E` arm at `0x801E07B0`, the reader mode 24's init at `0x80025A14` |
| from scene mode to mode word | This direction loses information, so `ModeSeat::adopt_scene_mode` stages the sub-id with the word whenever the scene mode maps to `OTHER MODE` |
| Muscle Dome | The dome hub is PROT 0977, warp sub-id `5`, entered by mode 24. A dome round hands off to an ordinary battle: `dome_leg_ends_on_ko_real` asserts that the arena overlay's one game-mode store writes `BattleInit` |
| INIT modes | Both hosts enter `MAIN INIT` at field entry and `CARD INIT` on the pause-menu open through `ModeSeat::enter`, which resolves the INIT column's plan and hands the word to the mode's RUN sibling before it returns. An INIT mode therefore never shows in a sample taken after the call. `engine-shell/tests/mode_seat_host_parity.rs` drives both hosts over field entry, menu open and menu close, and asserts that the chains of words and the edge counts match |
| still missing | `ModeSeat::enter` walks `mode_init_stage`, `other_warp_init_stage` and `mode_init_bare`, but nothing loads an image at a base and calls the entry that the plan names. That gap belongs to `crate::overlay_loader` |

#### Mode-change edge

Retail's `0x800161B8..0x80016200` runs a fixed sequence on every transition: the CD read-wait poll
`FUN_8003DE7C`, an overlay wait `FUN_8003ED04`, the mode-transition routine `FUN_80016230`
(`engine-render::mode_transition`), `FUN_80058104(0)`, the pad-report re-publish `FUN_8001822C`
(`engine-system::input::set_pad_reports`), and four clears: `gp+0x3D8` (the frame-begin-skip
flag), `gp+0x538`, `0x8007B938` (at `0x800161F4`) and `gp+0x55C`. The `gp+0x564` / `gp+0x494`
stores that close the block copy the new mode word; `gp+0x494` is the previous-mode cell that the
loop's own `bne` compares against.

The seat performs the two pad clears and the frame-begin-skip clear. The pad clears go through
`InputState::clear_edges`, so the button that caused a transition is not delivered again as the
first input of the new mode. They apply only to a transition that a host performs synchronously,
because the port publishes the frame's pad *before* the tick and retail polls it *after* the edge.
The rest are device-layer calls that the port replaces.

The frame-begin skip never runs in a retail playthrough. `World::clock.frame_begin_skip` has a
reader (the seat clears it on every edge and `ModeDriver::tick` reads it) and no writer outside
tests. Retail's only setter, the toggle at `0x80018850`, is in `FUN_8001822C`'s tail behind
`beq v0,zero` at `0x800185FC` on the dev-build word `_DAT_8007B98C`, which is zero on retail. It
is a debug pause (R1 held, Start pressed)
([`live-audit-triage/clusters-camera-indexed.md`](live-audit-triage/clusters-camera-indexed.md#worldclockframe_begin_skip-has-no-producer-because-retail-has-none)).

#### Pause menu and the frame driver

Retail runs no actor tick pass, no render pass and no display flip while the pause menu is up.
Mode 23 CARD is the mode of every menu-open capture, and its handler `FUN_80025F74` is frame-begin
-> `FUN_80017978` -> frame-end. `FUN_80017978` (`0x80017978..0x800179BC`, eighteen instructions)
calls the debug chord, the card actor's `+0x0C` handler and the dev HUD, and has no
`jal 0x80016444`.

`World::tick` follows this. It resolves `mode::runs_master_frame_driver` from its own `SceneMode`
and, when the answer is no, suspends the effect pool, the move VMs, actor physics, the
handler-actor pass, the actor motions, the banners, the narration roller, the text balloon, the
register ramps and the scripted countdown. Neither shipped host ticks the world at all while its
menu has the frame, so both freeze more than retail does: retail keeps the CARD handler's
frame-begin and frame-end passes running, which include the timed sound release and the cadence
resolver.

<a id="the-five-sub-screens-were-behind-an-entry-context-no-host-constructs"></a>

### Save-menu sub-screens

All eight `save_subscreen.rs` bodies run: three from `SaveScreenFlow`'s own card-rack ticking and
five from `save_subscreen_ladder`.

`SaveScreenMachine::new` takes a `SaveEntryContext`, which decides the sub-screen that the flow
opens on. `SaveScreenFlow`, the only production constructor, passes the card context. No host
constructs `ShopEntry`, `PostSave`, `CasinoPrizeCounter` or `DebugParamEditor`, so the sub-screens
behind them are reach without wiring. That no host opens a shop through this machine is a row of
`--live-audit`.

`save_subscreen_ladder` enters through `SaveEntryContext::ShopEntry`, which is the op-`0x49`
record's own kind byte (`0x00`, `0x801DC89C`). It opens on the mode select, whose Sell row goes to
the quantity spinner and back and whose Quit row goes to the terminal screen and leaves the flow.
The other two bodies (`tick_pad_release_wait`, `tick_party_picker`) have no predecessor that this
module ports, so the ladder writes the screen id, as retail's own transition does, and then drives
each by pad to both of its exits. Each rung asserts the screen it moves to, the exit code it
writes, or the effect it asks the host to perform.

<a id="the-save-screen-actor-is-a-replacement-not-a-wire"></a>

### Save-screen actor

`80024190` is replaced and needs no wire. Retail reaches the routine only as a function pointer: a
five-form sweep of the disc returns one reference, the handler word of the actor template of which
it is the `+0x08`, and no `jal`, `j`, branch or `lui` pair. Its eleven states order three things:

| States | Job | In the port |
|---|---|---|
| eight | two overlay loads through `FUN_8003EBE4` plus the five queue waits that poll them, and one slot-B image pick | `overlay_loader` replaces `FUN_8003EBE4` with on-demand PROT resolution. There is no RAM window to page into, so no mid-swap frame for the cover fill to hide; the mode seat asserts that CARD INIT stages no overlay request |
| `0` and `10` | the mode bounce | `BootSession::open_field_menu` writes `SceneMode::Menu` and enters `GameMode::CardInit` through the mode seat |
| `4` | the call into the save UI | `FieldMenuSubsession::build` opens the Save / Load row on the running field session and `SaveScreenFlow` runs the card half, on both hosts |

The decoded state walk, the cover-fill depth arithmetic and the jump table stay in the module as
the measured specification.

### Pad remap

`800467e8` (`world/field_movement/locomotion.rs`) runs from the driven walks.
`remap_pad_direction` ports the retail 45-degree camera-relative pad remap. Its tag declines to
route the live pad path through it, because the two implementations agree on every even `rot`,
that is, on every camera that a retail field scene installs, so the wire would change nothing.

### Escape pair

`801e791c` is entered by `battle_flee_ladder` (`crates/engine-core/tests/battle_flee_ladder.rs`),
a canonical member whose first rung is an assured escape that leaves the battle.

<a id="the-escape-pair-reads-as-a-contradiction-and-both-halves-are-true"></a>

"A pad ladder drives it" and "no run in the union entered it" are different claims, and both can
be true. Only the binaries in `CANONICAL_LADDERS` count, and a ladder that seats the player by
building a `World` by hand measures something else even if the rest of its run is pad-driven. For
such a row, promote the existing seeded test or drive the same content from a ladder that is
already a member, and name the existing driver in the row.

<a id="no-ladder-harness-blind"></a>

### NO-LADDER, harness-blind

These rows are wired and reached in real play on a host that the headless harness cannot execute.
`play_compose_ladder` converted the rows of the browser play page, `native_minigame_ladder` those
of the native window, `page_compose_ladder` the browser cards page's directory walk and the dance
page's sting rows, and `dialog_picker_ladder` and `fmv_handoff_ladder` two native rows that were
blocked by scene content.

`80065034` (`engine-audio::sfx.rs`) is converted by `native_minigame_ladder` rung 9 through the
slot machine's reel motor, a directly keyed voice (`World::take_sfx_voice_keys` -> the native
director). That rung runs without `--no-audio` and seeds the coin bank so that the machine spins;
it skips on a machine with no output device. The dome tally's key-on (`801d1288`, the per-lane
voice resolve that keys it) is taken only by the native minigame side-channel and the standalone
minigames page.

`801d5510`, the shop's buy-quantity panel, is a both-hosts panel; see [`engine-ui`](#engine-ui).

#### Converted by `native_minigame_ladder`

`--pad-script` cannot open a surface that the keyboard handler opens, so one ladder runs
everything that the native window paints for a minigame.

| group | addresses | what runs it |
|---|---|---|
| `dance/` (HUD + banner) | `801d231c` `801d3e28` `801d32f8` `801d2524` `801d2d98` `801d2f38` `801d387c` | `40:K`, then judged face-button presses |
| `fishing_chrome.rs` | `801d03b0` `801d78c0` `801d74b0` `801d70ec` | `40:L` + a cast; the venue panel needs `P` |
| `fishing_actors.rs` | `801d2050` `801d2278` `801d4948` | the same run's wander / line / celebration actors |
| `minigame_floor.rs` | `801d2a10` `801d6028` | the fishing venue's floor solve |
| `baka_fighter.rs` (digit strips) | `801d6a18` `801d6f44` `801d69e4` | a duel played to a **player win**; a lost match installs no tally and two of the three do not run |
| `dance_tutorial.rs` | `801d0750` | `40:U`, the Disco King how-to |
| `fishing/prize.rs` (prize row remainder) | `801d092c` | a **committed** prize purchase; opening the panel is not enough |
| `crates/engine-shell/src/window/field_render.rs` | `8001ada4` | any spawned `play-window` frame loop |

Three addresses near these are entered another way or not at all:

- `801d765c` is entered by rung 8. `tracked_point_separation`'s only production caller is the
  native window's fishing developer readout, behind
  `debug_readout_visible(dev_menu.is_some(), held)`: the dev menu open and the pack-debug modifier
  held on the same frame that the HUD draws. The rung sets `LEGAIA_DEV_MENU` on the child, presses
  `40:L` and holds R2 (the raw word's `0x0200`, which the packed word carries as `0x0002`). It
  compares with the same run without the held bit, and every pixel that differs must be in the
  readout line's stage band.
- `801d7a5c` is entered by `world_frame_tail_ladder` ([its
  route](#rows-no-ladder-converts-and-why)).
- `801e6f70` is the coin counter's entry panel, which runs only while op-`0x49` sub-op 6 has the
  counter open (`engine-core::field_submode_screen`). `O` arms the mode-24 door warp like every
  other launcher, so no native rung opens that screen.

<a id="no-ladder-content-not-driven"></a>

### NO-LADDER rows for undriven content

These rows are wired through `engine-core` and reachable by a headless ladder in principle. All
are entered. `play_compose_ladder` also converted the battle-HUD row bake, the dialog-atlas bake,
a `4C 60` stamp, a scripted CLUT-cell arm and the effect-script reader.

| group | addresses | what enters it |
|---|---|---|
| `screen_fx.rs` | `801de4c8` `801f8d4c` `801f811c` `801f8004` `801f7a9c` `801f88fc` `801f8e6c` `801f849c` `801f8f28` `801f8a34` | `chapter1_frontier_ladder`, whose scene walk reaches scenes whose scripts spawn an iris mask, letterbox or image panel |
| `fishing/` (session kernels) | `801d5298` `801d0474` `801d0f5c` `801d26cc` `801d3db4` `801d746c` | `fishing_pond_ladder` casts, matches the reel cadence and lands a catch (the point credit, the band roll, the species spawn, the cadence); `fishing_tackle_pick_ladder` adds the two picker screens ([fishing pair](#the-fishing-pair-a-precondition-is-not-a-screen-and-the-row-was-owed-both)) |
| `muscle_dome/` | `801cf074` `801d1184` `801d1510` `801d9bbc` | entered. `801d9bbc` is entered through its second anchor, `engine-battle-vm::battle_value_readout`'s per-handle step, which the battle numerals run on both hosts; its `muscle_dome/hub.rs` anchor has no producer |
| `baka_fighter*.rs` (tally + intro) | `801d6710` `801d239c` `801d2a28` `801d59d4` | `baka_duel_ladder` plays the duel from its intro card to a player win and drains the tally. The door entry is a separate rung and arms neither |
| `pause_screens.rs` (special Use) | `801d7e50` `801d8a58` `801d8b90` `801d8d94` | `pause_special_use_ladder` seeds the bag (no `debug_` helper grants `0x88` / `0x89` / `0x8A`) and drives Door of Light's confirm and Door of Wind's destination pick to their commits |
| `other_game_overlay.rs` | `801d14b0` | `baka_duel_ladder`'s tally drain: `baka_fighter::tally_drain_step` (`801d6710`) is `other_game_overlay::step_scale`. `FUN_801D6710` and `FUN_801D14B0` (the PROT 0977 hub overlay's copy) are twenty-four instructions each and agree opcode for opcode, except for the `lui`/`lw` pair that loads the bypass flag and the relocated branch targets. The arena's own driver is one call away |
| `battle_tutorial.rs` | `801f6b70` `801f747c` | `battle_tutorial_ladder` primes the script, walks into a real encounter and drives the box |
| `world_map.rs` | `800196a4` `801d8258` | `world_map_render_ladder`: rung 2 taps L1 on the overworld and runs the fade ramp to its mode-12 hand-off, and the horizon-gate rung arms the emitter through `World::tick`. `801d8258`'s horizon params are the ladder's, so it shows the chain `World::tick` -> `tick_world_map` -> the arm -> the emitter body, and not that a shipped scene sets those globals |
| `fog_particles.rs` | `8003f348` `8003f3fc` `8003f86c` | `fog_page_prims` ([render-pass rows](#a-render-pass-row-needs-a-composing-ladder-not-a-deeper-one)) |
| `cutscene_narration.rs` | `80037174` | `narration_ladder` drives the opening-prologue subtitle roller |
| `world/narration/dialogue_drive.rs` | `8003cf7c` | `narration_ladder` drives the inline field-VM conversation path; every other ladder drives the pre-decoded dialog panel |
| `world/battle/stats.rs` + `battle_formulas/escape.rs` | `801e791c` | `battle_flee_ladder` |
| `fade.rs` | `80020b00` | the same rung: `victory.rs`'s `BattleEndCause::Escaped` arm loads `escape_fade_template()` on the teardown |
| `world/vm_hosts/field_host/scene_host.rs` (op `4C EA`) | `8003c7ec` | `field_vm_op_arms_disc`, promoted |
| `equipment.rs` + `world/vm_hosts/field_host/party_inventory.rs` (op `4C 52`) | `800430ac` | `field_vm_op_arms_disc`, promoted. The op's fallback leg runs only when the bag misses, and the test drives the same real instruction under both bag states |
| `publisher_logos.rs` | `801cefd4` | `boot_logos_ladder` (`crates/web-play/tests/`) opens the logo phase on the browser play page and steps the sequencer to its end on a neutral pad, then again with Start. It is the only member that starts before the title card |
| `menu_arrange.rs` | `801d64a8` | `menu_depth_ladder`'s Items rung picks command-window row 2 ([the Arrange rung](#arrange-rung)) |
| `save_subscreen.rs` (sub-`0x15` list source) | `801da2a0` | `pause_learned_content_ladder` ([gates](#gates-behind-the-b-rows)) |
| `menu/window_painters.rs` (window 37) | `801d5944` | `menu_depth_ladder`'s sell rung drives the root picker's Sell row to the quantity screen. `sell_quantity_draws_for` has one call site that both hosts reach (`legaia_engine_screens::shop_window_draws`, filtering window id 37) |
| `menu/screens/records_screen.rs` | `801ed710` | `play_compose_ladder`'s dev-menu rung taps Square for the Records page and asserts that `records_screen_draws_for` drew |

<a id="a-render-pass-row-needs-a-composing-ladder-not-a-deeper-one"></a>

#### Render-pass rows

A row whose only callers are render passes needs a ladder that composes frames, and its row should
say so. No headless fixture enters it, however far it walks into the content. Look among the
passing tests outside `CANONICAL_LADDERS` too: `fog_page_prims` existed there before it was added.

The fog emitter is the example. `World::fog_render_step` was called from render passes only: by
the native window from its draw prep and by the browser page from its screen-prim assembly. The
step now belongs to the session, `BootSession::step_field_fog`, run once per sim tick:

| Driver | Route |
|---|---|
| native window | the tick body's frame tail (`run_sim_ticks` -> `tick_frame_tail_effects`) |
| page | `tick_field_fog_prims` |
| a driver that draws nothing | `BootSession::fog_render_tick` (the retail-compare battle drives and the capture seeding) |

Any driver of the window's tick body therefore reaches it now, including `HeadlessPlayWindow`, the
tick body with no renderer, which `host_frame_parity`'s fogged-field scenario drives over `vell`.

Two conditions have to hold. The gate `_DAT_8007B854` is raised and cleared by the field-VM `0x4C`
nibble-3 pair; the [op census](field-op-census.md) finds `[4C 30]` and `[4C 31]` each in dozens of
scenes, `town01` among them. The pool also needs a spawn: `FogPool::spawn` (`FUN_801D629C`) runs
from the cutscene element path.

`fog_page_prims` (`crates/web-play/tests/`) drives the page's per-tick assembly (`tick_frame` ->
`tick_field_fog_prims` -> `World::fog_render_step`) over the first scene whose scene-controller
record raises the gate unconditionally, found by the same walk as the native census
`fog_gate_census`. It asserts that the page's screen-prim pass carries at least as many primitives
as the pool drew quads and that the uploaded geometry is non-empty.

<a id="the-fishing-pair-a-precondition-is-not-a-screen-and-the-row-was-owed-both"></a>

#### Fishing pair

`fishing_pond_ladder` passes the lure and the rod to `PondSession::new`, so it never moves a
cursor, refuses an unowned lure row or walks past an unowned rod slot.
`fishing_tackle_pick_ladder` drives both picker screens by pad over a tackle bag and then opens
the pond on what they returned. Venue 0's band-4 preconditions (Normal lure, third rod) come from
the picks, and the hooked species is the one that the picked lure's spawn row names.

No host has either screen, so this is reach without wiring. The native window and the browser play
page enter the pond directly and take the rod from a dev constant; the standalone minigames page
takes rod and lure as `fishing_pond_start` arguments and models no tackle inventory, so
`RodLureSelect`'s owned-count probe has nothing to count. Both kernels say so in their doc blocks.

#### BGM plumbing

`crates/engine-scene-host/tests/scene_bgm_transition_ladder.rs` converts the BGM addresses
(`80019898` `800243f0`) and the scripted CLUT-cell cross-fade arm (`801e4c58`). The BGM rows
needed a `BgmDirector`; the ladder drives the sub-ops that the scenes' own MANs carry, in the
order in which a transition performs them, which tests the pause/resume pair together.

Sub-op 8 computes retail's level (`FUN_80019898`'s `(raw << 15) >> 16`) and every host discards
it. `BgmDirector::reattach_volume` has a default no-op body, and neither rendering host overrides
it: `AudioDirector` implements `pause` / `resume` / `stop` / `unhalt_pause`, and the browser
runtime's director matches. The primitive for it exists
(`legaia_engine_audio::Sequencer::set_master_vol`).

The no-op is the correct behaviour, because the sound-source record that sub-op 8 replays carries
no stream in any captured state
([`audio/bgm-control.md`](../subsystems/audio/bgm-control.md#sub-op-8-replays-an-empty-record)),
so the volume lands on a sequence that sounds nothing.

The level itself is not constant. `FUN_80019898`'s source global is `DAT_8007B6EC`, and two of its
stores are the cold-reset leaves that clear the `0x80084140` game-state block, `FUN_8001DCF8`
(`0x8001DEC4`) and `FUN_8001FFA4` (`0x80020004`), both `li v0,-0x1`. A third is `gp`-relative:
`FUN_8001698C` stores the live duck cell into it on each frame that the cell changes
(`sw a0,0x3d4(gp)` at `0x80016A30`) and applies it halved through `FUN_8002614C`
([`audio/port-sequencer.md`](../subsystems/audio/port-sequencer.md#a-sequence-volume-change-re-volumes-the-held-notes)).
In the mednafen library the word reads `215` (`0xD7`) in the un-ducked states and the ducked level
in the summon states (`161` to `213`, two or three units behind the live duck cell
`_DAT_8007B910`), and every playing BGM record's sequence volume `+0x58` is that word halved
(`parity/tests/mednafen_voice_parity.rs`).

### Converted gates

These were reachable only from a state that the ladders did not seed. Each has a canonical ladder
that writes that state and then runs the ordinary engine path.

| group | addresses | what enters it |
|---|---|---|
| `world/battle/casting.rs` | `801dd4b0` `801dd6b4` | `capture_class_cast_ladder` seeds one disc monster record's magic list and lets the monster AI pick the cast, so the route is `World::tick` -> the action SM -> the fold ([below](#the-two-capture-wrappers-and-why-only-one-of-them-shows-up-in-a-damage-contrast)) |
| `world/battle/capture.rs` + `battle_formulas/victory.rs` | `801e70bc` | `seru_cast_magic_xp_ladder` seeds the spell |
| `magic_xp.rs` | `801e92dc` | `seru_capture_ladder` ([Seru capture](#seru-capture)) |
| `magic_xp.rs` | `801f452c` | `seru_cast_magic_xp_ladder`: round prompt to spell submenu to the threshold cross and the level-up banner |
| `field_actor_program.rs` | `801d4a60` `801d5a24` | `scripted_scene_program_gate` sets system flag `0x17` / `0x0C` (the `MAN_LOAD_RESUME` flags) and loads a scene, which is what the flag means in retail (an opener ran and its closer did not), then steps the program that the loader seats |
| `world/vm_hosts/field_host/talk.rs` | `801d2d38` | the three-actor talk. Its one shipped carrier is a `43 02` in `nilboa`; `gated_field_arms_disc` finds it by disassembling the scene corpus and executes that record ([below](#three-actor-talk)) |
| `world/battle/monster_ai.rs` | `801e7320` | the confuse-class target resolver. `confused_monster_target_gate` lands Confuse on a monster and drives the fight, against an unconfused monster in the same battle |
| `world/field_movement/locomotion.rs` | `801d2404` | the ledge hop: `field_ledge_hop_disc`, promoted, walks the player into a real `town01` ledge and checks the whole arc |
| opening naming prompt | `801f03f0` | `play_compose_ladder`'s opening rung drives the `town01` prompt to its commit |
| `battle_status_clut.rs` | `8004ce2c` | a Stone landed on an actor. The impact-selector ladder carries only Venom / Toxic / Rot; Stone's applier is `FUN_800402F4`'s class-9 arm, reached only by the streamed capture-class boss modules with the class as a code literal. It is wired as `World::apply_enemy_agl_status` (roll kernel `status_effects::agl_status_inflict_roll`). `world/tests/battle_stone_gaze.rs` drives cast -> Stone -> `sync_status` -> CLUT-row grey, and the composition ladder's fight lands an ailment stamp in play |

Two notes on these. `field_actor_program.rs`'s `NOT WIRED:` disclosure names three BGM-gated
states, and two do not block it: `0x02` belongs to program 0, an *opener*, which the loader never
spawns, and `0x19` gates on the CD-XA counter, which the same disclosure says is not a blocker.
Program 3 reads no BGM field.

Confused damage lands where the resolver points. The resolver rewrites `+0x1DD` onto the caster's
own band, and `World::resolve_attack_target` (`world/battle/loop_driver.rs`) honours an armed
*living* target wherever it is; the side fallback applies only to an unset or dead target. Retail
has no clamp to the opposing side: `FUN_801EC3E4` resolves against whatever the action SM left in
`+0x1DD`. `the_retarget_lands_the_damage_on_an_ally_not_on_the_party` asserts the hit on the ally.

<a id="the-two-capture-wrappers-and-why-only-one-of-them-shows-up-in-a-damage-contrast"></a>

#### Capture wrappers

`World::tick` is the only public way into the fold: every seam between a host and it
(`arm_monster_cast`, `fold_pending_cast`, `cast_spell_on_slots_prepaid`, `enemy_move_predamage`)
is `pub(in crate::world)`. An in-crate test that calls `World::cast_spell_on_slots` directly takes
another route.

`capture_class_cast_ladder` runs the same fight twice, once with the disc spell table installed,
so that the class byte routes the hit, and once without it, so that the hit takes the shared
kernel `FUN_801DD0AC`:

| Wrapper | Move | Routed | Shared kernel |
|---|---|---|---|
| resist-bypass `FUN_801DD6B4` | `0x37` | 972 HP | 311 |
| guard-respecting `FUN_801DD4B0` | `0x36` | 251 | 251 |

The guard-respecting wrapper has the same arithmetic as the shared kernel's defender roll
(`battle_damage_wrappers`), so its rung asserts the routing and not the damage: the band module
resolves on the routed half and does not on the other.

The class byte also selects the Magic band. The record's `+0x00` class is read by
`is_capture_class_move` and by the action-seed band pick
(`legaia_engine_battle_vm::battle_action`'s `action_seed`, which compares it against `0x14`). The
routed half therefore reaches the fold 21 frames later, and a comparison of this kind must not
require the two halves to land on the same frame.

#### Three-actor talk

`FUN_801D27E0`, retail's talk controller, is the six-state leader-cycle machine. State 0 polls
flag `0xD` (`0x801D28C8`), and once the *script* clears it state 5 despawns (`0x801D2D04`). The controller never restores the party count and leader (`0x801D2AE4..0x801D2B20` does not do it) and never clears the lock; membership after the talk
comes from the scene script's own party ops.

There is no timer. Six instructions after `nilboa`'s `43 02` the script runs `44 <n>`
(SPAWN_RECORD) and then a two-byte `nop` / `jmp -2` park loop. The spawned partition-2 record
branches on the leader flags `0x10` / `0x11` / `0x12`, installs that leader's destination banner
and tile walls, and parks the same way. Neither clears `0xD`. The instruction therefore arms a hub
in which the party leader is the player's choice, and the lock drops when the scene sends the
player on.

The engine ports the flag-poll → despawn edge as `World::tick_three_actor_talk`. Because the
op-`0x43` collapse discards the party list, it restores the snapshot that the arm captures
(`ThreeActorTalk::saved_party`), which is disclosed as engine bookkeeping; later script party ops
give the same membership. `a_three_actor_talk_ends_when_the_lock_drops_not_on_a_timer` asserts
both halves.

<a id="seru-capture"></a>

#### Seru capture

A row whose only executor is a ladder's setup code reads entered although nothing drives it.
`battle_depth_replay`, a canonical member, calls `magic_xp::learn_spell_prepend` (`801e92dc`) from
its own test body to seat a caster, while the production route ran in no ladder.

`seru_capture_ladder` drives that route: a capture spell cast in a live fight, the roll landed on
a weakened monster, `World::finish_battle` -> `World::resolve_captures` ->
`seru_learning::record_capture` -> the record-side prepend, asserted on the record. It seeds two
preconditions. The monsters have 1 HP, because retail's roll scales with the missing-HP fraction,
and the capture-points total is just under the Seru's learn threshold, as a resumed save carries
it, because one fight gives one capture's worth. The ladder's export reports `0 unique`, since
other members enter every address it enters, so the report does not show that it closed anything.

### NOT-PLAYTHROUGH

| group | addresses | why |
|---|---|---|
| `new_game.rs` | `8001ffa4` | `GAME_STATE_COLD_RESET` is a `const`, read in production by `scene/host/lifecycle` and `world/frame_tick`, so it is wired; the report resolves an item anchor through its executed references, so the row follows those readers' coverage |
| `baka_cabinet.rs` | `801d553c` | [open rows](#open-rows) |
| `save_screen_spawn.rs` | `801d841c` | reached only from the dev world-map panel's fade/flash actor |

The dev-menu editors are not in this bucket, because the play page's dev-menu opt-in is pad-driven
library code. The composition ladder walks the rows of the character-parameter editor
(`801d6e18`). `dev_menu_equip_ladder` opens the EVENT FLAG editor (`801ea51c` value edit,
`801ea10c` list cursor, both printed `0xE818` low by their dumps), steps the value and walks the
list. The cursor kernels walk the field overlay's own flag table (`DAT_801F2E94`, 72 records
ending on an `'X'` name), which both hosts seed from extraction entry `0897`
(`SceneHost::dev_flag_list_tags`); on an unseeded session, which the ladder compares against, the
list press edits the value instead.

<!-- END engine-core -->

## Per-crate verdicts

Rows are grouped by module. The `reach` column names the ladder that enters an (a) row, the gate
that blocks a (b) row, or the disclosure state of a (c) row. A `disclosed` row carries a
`NOT WIRED` disclosure at its own tag, and appears here only because the permissive graph also
calls it live.

### engine-vm

| module | bucket | reach | addresses |
|---|---|---|---|
| `battle_action.rs` | - | a `//!` module anchor, not a routine verdict ([below](#two-of-the-added-rows-were-the-anchor-mechanism-not-a-gap)) | `801d5854` |
| `battle_action/overlay_rng.rs` | (c) | disclosed | `801d0290` |
| `battle_burst.rs` | (c) | disclosed | `801f30c4` |
| `incense_window.rs` | (c) | disclosed | `80046870` |
| `battle_stream_slot.rs` | (c) | disclosed | `80055b4c` `801f17f8` |
| `field_actor_timers.rs` | (d), no carrier | [open rows](#open-rows). Its sibling, the cinematic wipe `801dd784` (`ShutterBars::step`, op `0x43 0C`), has carriers and is entered | `801dd4c4` |
| `field_subsystem_enter.rs` | wired, context writes (c) | the handler decision is `installer_entry`, which `engine-core`'s `field_submode_screen::installed_handler` calls on every op-`0x49` arm and every scripted-menu-press test; the context-write kernels beside it (`enter_context`, `MaskedBytes`, `resolve_current_member`, `rearm_state`) carry their own disclosures | `801f1278` |
| `field_passive_hud.rs` | (b), converted | `passive_badge_page` ([gates](#gates-behind-the-b-rows)) | `801d095c` |
| `actor_node_pool.rs` | (c) | disclosed | `800203ec` `80020424` `80020454` `800204a4` |
| `clut_fade_actor.rs` | (a), one scene | `ClutBlendFade`, spawned by field-VM `4C DB` ([composed-overworld rows](#the-composed-overworld-trio-has-no-constructor-on-any-host)) | `801e4d8c` |

Ladders that closed whole clusters of this crate:

| Ladder | Cluster |
|---|---|
| `submode_screen_ladder` | `submode_hub_actors.rs` (thirteen addresses; [op-`0x49` screens](#the-op-0x49-submode-screens)) |
| the widget-script resolver and `play_compose_ladder` | the `lib.rs` actor-VM seven ([actor VM](#the-actor-vm-a-resolved-bytecode-source)) |
| `battle_render_ladder` | the `battle_intro_*` / `battle_target_group` / `pool_ops` render rows |
| `world_map_render_ladder` and the dev-menu ladder | `world_map_dim`, `world_map_horizon`, `world_map_overlay`, `world_map_panel` and `world_map_panel_actors` |
| the driven fights and the page ladders | `camera_mover`, `dev_equip_commit`, `battle_gauge_rearm`, `battle_cast_dispatch` and `battle_formulas/stat_init` |
| `crates/engine-core/tests/battle_item_cast_band.rs` | `battle_action/spirit.rs` (`801f3990`, the cast-audio cue), `battle_cue_group.rs` (`801e22c8`, the cue-group expansion) and, through the SummonFlute reroute, `battle_action/summon.rs` (`801f3c34`, the queued-magic guard). The battle Item command arms the action SM's category-1 band on all three hosts |

The two dispatchers of `battle_cast_dispatch.rs` are disclosed `NOT WIRED`: they resolve to retail
VAs with no engine channel. `801dba90` is an entry point that retail never calls, and its
instruction-identical twin (`FUN_801D8DE8` case `0x59`) is the wired one.

World-map rows fall in three groups by what opens them: a host hotkey that a pad ladder cannot
press (`dev-menu`), panel-actor screens that the spine ladder does not open (`world-map-panel`),
and the overworld render pass (`world-map`).

#### Escape timer, ledge hop and travel arts

- `escape_timer.rs` (`801d2ebc`). `FUN_801D2EBC` is the field-VM `4C D3` scripted countdown, not
  the battle flee, which is the action SM's run band plus the `FUN_801E791C` roll.
  `gated_field_arms_disc` disassembles the corpus for `4C D3` and drives every carrier through
  `World::tick`: nine sites across `taiku`, `map03` and `chitei2`, five of them writing a zero
  duration (retail's own "leave it disarmed" case). The armed ones carry durations `2400`, `21600`
  and `35999`. The fixture drives short carriers to expiry and long ones far enough to pin the
  readout and the ink band.
- `field_ledge_hop_arc.rs` (`801d2298`), with its `engine-core` sibling `801d2404`:
  `field_ledge_hop_disc`, promoted.
- `travel_art_actor.rs` (`801ee094` `801ee328`). Both `PORT:` tags are on one function, which
  `world_map_render_ladder` reaches through the sub-list picker's row-1 hand-off.
  `travel_art_visited_gate` covers the scan miss arm (retail's `"UNFIND MAP NUMBER"` park), a
  multi-record visited table, and both handlers' dwell pairs.

The Rula binding has no production installer, as in retail: the sub-list's state 3 is the
`FUN_801D84B4` return-to-title hand-off (`801ed590.txt`), and both travel arts are dev-band
handlers reached only through the dev handler-id table. The `TravelArt::Riremito` hand-off in
`world/worldmap.rs` is the one deliberate synthetic binding, disclosed at the site, and the Rula
arm is driven through `PanelActorHost::install`.

The visited table holds one record per kingdom. `tick_world_map_panels` keys each visit on the
kingdom that the party stands on (`kingdom_index_for_scene_base`, falling back to the entry fade's
derived index and the active `mapNN` label), and
`each_kingdom_crossed_gets_its_own_visited_record` asserts it.

<a id="the-composed-overworld-trio-has-no-constructor-on-any-host"></a>

#### Composed-overworld rows

`AtmosphericFogTick` (`801e3e00`), `ClutBlendFade` (`801e4d8c`) and `ParticleBurst` look like (a)
rows that a drawing host on the overworld would enter, because each retail routine is an actor
tick that the world-map pass runs. In the port nothing constructed one outside `#[cfg(test)]`
bodies in its own file, so no overworld frame could enter them. They also carried no `NOT WIRED:`
disclosure, and stayed out of `--live-audit`'s *undisclosed inert ports* section only because the
permissive graph resolved their `tick` / `new` through another type's method of the same name.

| Type | Outcome |
|---|---|
| `AtmosphericFogTick` | removed as a second port of the attached light's keyframe script. `FUN_801E3E00`'s one reference is a `jal` inside the light's tick `FUN_801E4470`, whose port runs from `World::tick_field_attached_lights`, so the address is reached |
| `ParticleBurst` | removed, and listed under the ignore list's `unreferenced` rows. Its tick is reached only through a template whose one materialising routine has no reference of any form on the disc ([world-map.md](../subsystems/world-map/panel-subpanels.md#the-sparkle-burst-has-no-spawner)) |
| `ClutBlendFade` | wired. Field-VM `4C DB` installs it through `FUN_801E57F0` from descriptor `0x801F2930`, and `world::effects`' blend-fade arm (`ClutBlendFx`) drives it on both hosts. The op has one carrier, `jouine`'s bundle MAN with four clean occurrences in the [field-op census](field-op-census.md), so a ladder enters it only by playing that scene's records |

<a id="the-cursor-pose-module-is-four-leaves-with-no-caller-at-all"></a>

#### Cursor-pose module

`battle_cursor_pose.rs` holds `step_actor_cursor`, `element_placement_copy`,
`element_placement_copy_remapped` and `release_widget_pool`. `801d32bc` and `801d57e8` have
production callers (the ring cancel's member step and the battle commit log) and are entered,
`801d57e8` by an all-target commit on the play page ([rows that no ladder
converts](#rows-no-ladder-converts-and-why)). The copy pair needs a mutable screen-element
placement array in a crate that a drawer can see. The fourth carries `REPLACED-BY:`, because the
port's battle UI rebuilds every widget from world state each frame and no pool has a lifetime to
end.

If nothing at all references a function, check the report's *not observable* set before reading it
as never entered: there may be no counter for it ([not observable in any
binary](#a-row-can-also-be-neither-entered-nor-never-entered)).

### engine-ui

| module | bucket | reach | addresses |
|---|---|---|---|
| `battle_trail.rs` | (b), converted | the weapon trail, drawn on both hosts' battle render passes (`redraw_passes.rs`, `play_battle.rs`) by `weapon_trail_prims`; entered by `battle_render_ladder`'s rung 6 ([below](#weapon-trail)) | `800485bc` |
| `menu/window_painters.rs` | (a), converted by `prize_confirm_page` | the casino prize-exchange Yes/No confirm (window 46). Both hosts draw it through `engine-ui::prize_exchange::prize_exchange_draws_for` (`legaia_engine_screens::prize_window_draws`) while the session's confirm phase is up. The ladder seeds coins and the clerk's `49 07` arm and walks a prize past the coin and held-cap gates on the `koin1` counter | `801d603c` |
| `menu/window_painters.rs` | (a), converted by `w4a_shop_quantity_compose` | the buy-quantity panel (window 35; [below](#buy-quantity-panel)) | `801d5510` |
| `gte/math.rs` | (b), converted | `GteMat3::rot_y` runs inside `camera_view_rotation` (the `FUN_8001CF50` port) on both hosts' part passes, only for a part whose `+0x52` keeps yaw. One disc word does: `urudre1` stager record 14's `0x0080` ([`renderer.md`](../subsystems/renderer/view-matrix.md#camera-relative-nodes-fun_8001cf50)). `dream_yaw_part_page_ladder` walks the play page onto the dream's walk-on band at tile `(97, 10)`, pages cutscene record `P2[1]` to its `34 30 05`, and composes the sprite-arm quads that record 14 spawns through `play_field_fx_sync` | `8004629c` |

The other builders of the crate are entered by:

| Ladder | Builders |
|---|---|
| `play_compose_ladder` | pause-menu screens, field panels, window painters, name entry, dev-menu list, records screen, live fishing HUD rows |
| `fishing_banner_ladder` | the five one-shot banner animators |
| `battle_render_ladder` | the five `battle_intro.rs` styles; the four Theeder beam-packet builders in `engine-ui::cast_theeder` (`801f815c`, `801f83a4`, `801f8634`, `801f8b84`), which both drawing hosts call, through its seated Theeder rung |
| `native_minigame_ladder` | the `muscle_dome_hud.rs` dome rows |
| `pause_special_use_ladder`, `menu_depth_ladder` | the special-use confirms, the item target panel, the entry-context pair, the spell-level notice and the title/save screens |

#### Weapon trail

The gate is the committed clip's `+0x77` identity byte. `FUN_8005112C` fires only on four swing
clips (Vahn `0x29`, Noa `0x1E` / `0x2A`, Gala `0x64`); the `+0x0b` move-power byte is the gate of
`801e1ab0` and not of this routine. On the disc, Vahn's `0x29` is his art-bank clip `0x2B`. The
rung seats that clip in a forced fight through the page's `debug_stage_battle_anim` and requires
the page to plan and compose the sweep, against the same fight before seating, which plans none.

#### Buy-quantity panel

`engine-ui::menu::window_painters::buy_quantity_draws_for` (window 35) is called from the shared
shop compositor in `engine-screens::shop`, so both hosts draw it and either one, driven to the
buy-quantity phase, enters it. Its `engine-core` session siblings `801db7f4` / `801dbd94` are one
layer down. The window carries the held count, the unit price and the running total, so a host
that does not draw it leaves a buyer without those three numbers.

Window 35 is also the shop's only pens-returning renderer (no `MenuWindowPainter` variant resolves
`FUN_801D5510`), so both hosts filter the id on the descriptor's own `renderer_va`.
`crates/engine-shell/tests/menu_window_dispatch_real.rs` pins that constant against the disc's
table. A builder-reachability check does not catch a panel that only one host draws when the
kernel it composes is in `engine-core`.

The window-25 / window-41 stat-compare chain in `menu/equip_stat_compare.rs` is partly orphaned.
`compare_panel_draws_for` and `party_compare_panel_fields` have no caller outside their file, but
both are called inside `recipient_picker_draws_for`, which both hosts use for the shop recipient
window; a grep can mistake those sites for tests, because they are past the module's test
boundary. The window-25 half (`equip_compare_panel_fields` and its category chain) has no caller,
is disclosed at its tag and is waived by the drift gate.

### Crates with no open row

| Crate | What enters its rows |
|---|---|
| `engine-audio` | `80065034` by `native_minigame_ladder` rung 9 ([harness-blind](#no-ladder-harness-blind)). The SFX delay ring ticks on the browser play page's frame path. The seven `sequencer` / `sfx` / `vab_bind` rows needed a mixer-attached tick, which `legaia_engine_audio::TestAudioSink` gives without a device by driving the same mixing core as the cpal callback. The audio session ladder also enters the ten `seq_calc` / `seq_events` addresses, the SsAPI per-frame calc tier whose host is the `note-trace` CLI, and `seq_slots.rs`'s `8001ff58` has left the page; read its current state from `target/port-catalog/catalog.csv`. The footstep cadence copied `FUN_80018DB0`, which is the rumble actuator in `engine-system::rumble` |
| `asset` | mesh assembly (`character_pack_real`), the pose decoders and face animator (`arts_swing_ladder`), the save-icon sheet (`menu_depth_ladder`), the summon side-band slots (`battle_render_ladder`) and the boot-overlay resolver (`boot_overlay_disc`, which spawns `asset boot-overlay`, the module's only host). `8002574c` is a **const** anchor and is in the *not observable (const)* set |
| `mdec` | `fmv_ladder` plays every retail `fmv_id` through the dispatch slot / `StrPlayer` / `MdecDecoder` chain and spawns `CARGO_BIN_EXE_mdec` for the hardware half. `801f1a00` is in [open rows](#open-rows) |
| `engine-render` | The mesh-variant swap (`8004ccd4`) is in `engine-battle::battle_attach_swap`, where the battle anim tick runs it. `80034e4c` and `8003c1f8` are module-scope tags whose bodies are the `engine-ui` menu-ink and sprite builders (the zero-padded decimal field and the separator glyph), entered by the dev menu's records page and the shop's sell quantity row. `battle_render_ladder` enters the `afterimage` and `battle_intro` rows. Executed regions in the crate itself come from the spawned `play-window` of `native_minigame_ladder` |
| `save` | `card_inventory_ladder` runs the `card.rs` checksum and the six `retail_inventory.rs` accessors over a real memory card's SC block. They are `(d) cli`: nothing on the engine's frame path constructs a `RetailInventory`, deliberately |
| `engine-shell` | `native_minigame_ladder` covers the ocean-animation row (`8001ada4`) several thousand times per run: `advance_ocean_animation` is on the window's per-tick path, and a spawned `play-window` writes its own profile. A `bin/` target cannot be called by a test, but it can be covered |
| `prot` | `cdname_retail_parse_disc` runs `retail_name_table` (`8001d8fc`) over the real file, its `(d) cli` host. It is deliberately the *lossy* CDNAME reader and must never be on a resolution path |

<a id="the-actor-vm-a-resolved-bytecode-source"></a>

## Actor VM bytecode source

`FUN_801D6628` is the window-widget VM, the first VM ported and the `Host` trait shape that later
VM ports follow. Its interpreter is `legaia_engine_vm::run`. To reach its seven tagged addresses a
host needs a bytecode source, because running the interpreter on invented operands would be a fake
wire.

The programs are data in the menu overlay itself (PROT 0899, a program table in the overlay's data
segment, [`window-script.md`](../formats/window-script.md)). They are per-boot overlay data and
not per-scene, and the menu code path selects the program. `legaia_game_tables::widget_script`
parses and scans the programs. `World::install_menu_overlay_tables` (both hosts call it with the
real overlay bytes) resolves them. `MenuRuntime::tick` feeds them into `legaia_engine_vm::run`
over the `engine-menus::menu_widget` window-list host on the shop picker entry / Sell transition
edges, the transitions that retail's `FUN_801DAFD4` drives.
`crates/engine-menu-runtime/tests/menu_widget_scripts_real.rs` pins it against the disc.

`World::run_actor_bytecode` (`crates/engine-core/src/world/effects/vm_entry.rs`), the field-actor
host, is reached only from `FieldDemoHandler::run` in
`crates/engine-core/src/world/mode_world.rs`, a handler that synthesizes its bytecode and is
constructed only in that file's `#[cfg(test)]` module. It is a demo, disclosed at both ends.

## The op-`0x49` submode screens

A script opens a submode screen through an op-`0x49` sub-op, and retail's 14-byte table at
`0x801F33A4` maps the sub-op to a handler slot
([`script-vm/overlay-0897.md`](../subsystems/script-vm/overlay-0897.md#which-screen-a-sub-op-opens-the-table-at-0x801f33a4)).
Without the table `slot_for_op49_sub_op` would answer "close tick" for all eleven non-dedicated
sub-ops, and every screen would close on its first frame.
`crates/engine-core/tests/submode_screen_ladder.rs` drives four of the screens from a field-VM
instruction, by pad, through `World::tick`.

Six of the thirteen `submode_hub_actors.rs` addresses are still not reachable from a script. They
are panel painters installed by handler slots with no ported body (`0x20` `FUN_801EE90C`, `0x21`
`FUN_801EED58`, `0x31` `FUN_801ED590`, and one of `FUN_801E9B3C`'s own descriptor-op handlers),
plus `801f1d90`, whose slot `0x13` no immediate in the field overlay ever stores to `+0x50`. The
ladder paints those through the host-pinned window and says so; porting the three handler slots
would make them reachable.

<a id="the-cast-module-band-the-largest-cluster-on-this-page-and-the-one-with-no-rows"></a>

## Cast-module band

The modules PROT `0903..=0966` hold the per-spell tick bodies that
`crates/engine-cast/src/cast_module_ticks.rs` (with its `cast_module_ticks/` submodules),
`cast_arm_ticks.rs` and `seru_magic_ticks.rs` port. Every tagged body is entered. The gate of each
row was one spell or summon id: `World::cast_module_for(spell_id)`
(`crates/engine-core/src/world/battle/cast_band/module_spawn.rs`) resolves a cast's spell id onto
a module and only then selects its tick body and sweep arm. No pad input selects a module, so
these rows need a seeded cast of the id with the band resolved.

`crates/engine-core/src/world/tests/cast_band.rs` walks the id-to-module resolution per id and can
never be a union member, because it is a `#[cfg(test)]` module. Five ladders do the work, each
counting something different:

| ladder | one case per | what that covers |
|---|---|---|
| `cast_band_ladder` | spell id | whether a band entry's body is reached at all. It seats one representative id per PROT entry (`seat.entry(entry).or_insert(id)`), so it misses a module's other trampoline arms |
| `seru_ticks_0x81_0x86_ladder` / `seru_ticks_0x87_0x8b_ladder` | phase depth, ids `0x81..=0x8b` | bodies that are `beq` chains fifteen arms deep, whose simulation writes are in the late arms |
| `trampoline_arms_ladder` | `(PROT entry, action id)` pair | a body is reached only through its module's trampoline, and one cell can hold two |
| `cast_band_body_ladder` | `// PORT:` address read from three band modules' sources | cannot go stale when someone adds a body to one of those three; does not read `cast_module_ticks.rs` |
| `cast_module_bodies_ladder` | `// PORT:` address read from `cast_module_ticks.rs` and its submodules, by dispatch seam | the fourth module |

<a id="the-eleventh-hour-row-set-a-source-denominated-ladder-for-cast_module_ticksrs"></a>

### Ladder for `cast_module_ticks.rs`

`cast_module_bodies_ladder` enters the eleven addresses that the first four ladders miss:
`801f69f8` `801f6a0c` `801f6a14` `801f6a28` `801f7158` `801f767c` `801f77e8` `801f7fa4` `801f85a8`
`801f86a4` `801f8d64`. Five are arms of PROT 0955, which holds six choreographies, and three are
the second arm of PROT 0945 / 0951 / 0952 / 0957. The remaining two are the whole-row AoE sweep
stagers (PROT 0927's `801f85a8`, PROT 0966's `801f8d64`).

The module has several dispatch seams, and a row that names the wrong one passes without entering
anything. The ladder keys each row on its seam:

| Seam | Keyed by |
|---|---|
| the trampoline | `(entry, action id)` |
| the no-trampoline band arm | the band entry |
| the AoE stager | `World::run_cast_module_aoe`, the call that `fold_pending_cast` makes for the two modules whose damage lands inside their own sweep. `run_cast_module_code` never calls them |
| the five inline stagers, which run before the tick match and report no `CastTickStep` | the state that the stager itself writes (`ctx[+0x278] = 3`). PROT 0923 has a stager and no tick body, so `tick_ported` stays false for it. PROT 0906's Gizam stager writes only fields that the cast-band seam does not carry back out of its view, so its credit is the unconditional call site |

<a id="battle-render-battle-target-and-arts-swing-are-built"></a>

## Battle render, battle target and arts swing

Two ladders cover this content: `crates/web-play/tests/battle_render_ladder.rs` (the intro styles
and the attack-target ring) and `crates/engine-shell/tests/arts_swing_ladder.rs` (the shout bank,
the facial animator and the XA-clip census). Each needs its own `cargo llvm-cov` export joined
into the union, without `--release`.

The four non-default transition styles are selected by data. `select_intro_style` keys on the
formation's first monster id, and the ids that select the confetti / curtain / swirl belong to
formations that no scene of the composition ladder registers, so its fights all take the default
`TileShatter` arm.

Four addresses are not entered by those ladders:

| address | state |
|---|---|
| `801f44a0` | wired: `engine-core`'s `BattleHud::push_popup` delegates every popup push to `DamagePopupRing::push`, retail's 8-slot wrapping ring, so a ninth simultaneous popup overwrites the first on both battle-HUD hosts |
| the battle party panel's three | `panel_anchors` is called in production (`engine-ui`'s `party_panel_stage_x` reads it for the roster name pens); `cross_out_mark` and the Rot / Curse stamps are drawn by both play hosts' command ring; `panel_labels` is disclosed `NOT WIRED` and the label-actor lifecycle `REPLACED-BY` |
| `801e1ab0` | gated by content: the streak needs a move-FX scene whose move-power record carries a non-zero trail texture page (`+0x0b`) |

A test that pins two copies of the same constants passes while the ported kernel is never called.
`party_panel_stage_x` reads `panel_anchors` directly for this reason, and the shell test asserts
that the production path returns the kernel's values.

The `PORT` tags here are on the routines they name (`pick_channel`, `build_afterimage_quad`,
`LabelState::opened`, `cross_out_mark`, `panel_labels`) and not at module scope, where each would
resolve to an unrelated neighbour: `ArtsShoutBank::new`, `streak_half_width`, `name_field_ptr`.

<a id="the-address-is-wired-and-its-anchor-is-not"></a>

### One retail routine ported as two items

When one retail routine is ported as two Rust items, the address belongs to the item that has the
tag. Check `target/port-catalog/catalog.csv` before writing a verdict, and if the wired half
should have the address, move the tag.

`FUN_801D84C0`, retail's panel build + teardown, is an example. Its `reach` cell cannot be written
from a description of the retail routine, because the two halves have opposite verdicts:

- `panel_anchors`, the per-party-size X anchors, is called in production from `engine-ui` and has
  no `PORT:` tag.
- `panel_labels`, the two build arms, has `PORT: FUN_801D84C0` and a `NOT WIRED:` disclosure:
  `engine-ui` does not model the four label buffers at all.

The row is therefore `(c) disclosed`. The label-actor lifecycle registers a **retained-mode** SCUS
text actor and stores its handle. The port rebuilds every `TextDraw` from the live model each
frame, so there is no handle to hold, and it carries `REPLACED-BY:`.

## Ladder proposals

A proposal for a new ladder is a claim about the rows it would move. Take one address that it
names, look for a production caller, and only then count it; a ladder is the most expensive thing
on this page to write.

| ladder | state | what it drives |
|---|---|---|
| FMV | *built* | `fmv_ladder`; one `mdec` row is left |
| Baka Fighter hub | *built* | `submode_screen_ladder` opens the op-`0x49` submode screens; no `submode_hub_actors.rs` row is left |
| audio | *built* | `audio_session_ladder` attaches the mixer; one `engine-audio` row is left |
| world-map panels | *built* | `world_map_render_ladder` and the dev-menu ladder between them |
| boot chain | *built* | `boot_logos_ladder` opens the publisher-logo phase; every other member starts after it |
| field fog | *built* | `fog_page_prims` composes the page's screen-prim pass over a scene whose entry script raises the gate |
| draw composition | *built* | `crates/web-play/tests/play_compose_ladder.rs`. Its fights build the intro, the ground grid, the party HUD, the assembled meshes and the attack camera, its menu rungs run the ink and sprite builders, and its opt-in rung walks the dev list and records page |
| composed overworld | *withdrawn* | the three rows it named had no constructor on any host ([composed-overworld rows](#the-composed-overworld-trio-has-no-constructor-on-any-host)) |
| field actors | *withdrawn* | the allocator rows and the pool's `init` had no production caller; they carry `REPLACED-BY`, naming the per-site allocation and the per-battle `Pool::new()` that do their jobs |

The native window's composition is driven by spawning it: `native_minigame_ladder` runs
`play-window` per rung and the child's profile merges into the export. The standalone browser
minigames page and the `cards` page are outside the union.

<a id="gates-behind-the-b-rows"></a>

## Gates of the (b) rows

`801db9c4` is the one gate left ([open rows](#open-rows)). The gates that closed:

| gate | rows | what closed it |
|---|---|---|
| bit `0x200` of the special word in a command ring that a member opens | `801dbc30` | Two things raise it: the dome's Master course (flag `0x538`, word `0x321`) and battle init's first-monster arm, Tetsu, monster `0xAF`, whose one row is `town0d` row 4. A forced fight there is an ordinary play-page encounter. `raseru_cross_out_page` opens that ring and a `map01` control ring, and asserts the mark on the first ring frame of the one and its absence from the other. Both hosts draw it through one builder (`battle_command_ui::battle_command_menu_sprites`, switched by `battle_raseru_cross_out`) |
| a learned spell on a record | `801da2a0` | `sub15_list_source` is reached from `ListOrderSession::open`, which the Status screen's `Cross` arm calls with `status_spell_rows`' list for the shown character: each living member's own `spell_list()` from its `0x414`-byte record. A cold-start party has `count = 0`, because Seru magic is learned and not granted, so the open takes its reject arm. `pause_learned_content_ladder` prepends one Seru spell to the lead record (`magic_xp::learn_spell_prepend`, plus the Ra-Seru that the list length is gated on) and drives Status -> Cross -> the page's latch/exchange by pad |
| one of the six HUD-badge ability bits on a party member | `801d095c` | `passive_badge_page` equips a badge-bit accessory through the Equip screen by pad and requires the badge against the same menu walk with nothing seeded. `hud_anchor_offsets` is reached only through `WorldPassiveHud::passive_hud_points`, behind `WorldPassiveHud::passive_hud_active()`, and a cold-start party holds none of the six. A card load derives the mask from the loaded equipment, so a save whose party wears one also converts the row; the played-through card of the page ladders wears none |
| a bonus round on the slot machine | `801cec94` `801cfff0` `801d069c` `801d0fa8` `801d3230` | the `legaia_minigame_formats::minigame_slot_scene` kernels, entered by `slot_bonus_marquee` (the disc-data half, which also spawns `asset slot-scene`) and `slot_bonus_marquee_ladder` (a played bonus round) |
| the id of one cast module, or a capture-class cast | - | the [cast-module ladders](#the-cast-module-band-the-largest-cluster-on-this-page-and-the-one-with-no-rows) and `capture_class_cast_ladder` |

A gate row can outlive its gate, because nothing joins this table against an export.

<a id="rows-no-ladder-converts-and-why"></a>

## Rows that no test entered

No test in the engine crates entered these rows when the
[corpus](#the-fastest-converter-is-the-test-corpus-run-under-coverage) was surveyed, or the only
one that did was declined.

| address | bucket | route or reason |
|---|---|---|
| `80035bd0` | (a), converted | the SFX ring's replace-last op. `World::replace_last_sfx_cue` produces it and only the hosts' SFX schedulers consume it. The native one exists only with an audio device; the page's exists on every build, so `world_map_sublist_sfx_page` drives the overworld sub-list (Square, then Cross on row 0) and requires cue `0x20` to come due on the page ring (`play_sfx_state_json`'s `last_ring_cue`) |
| `8004c650` | (c) | `find_arts_record` carries `REPLACED-BY` (the typed arts catalog) and is live only through the permissive graph. The address's live anchor `banner_x` (the battle move-name label's placement) is entered |
| `801d65f8` | (a), converted | the Baka duel cameo's eye blit (`BakaDuelAssets::apply_wink`). The cameo spawns only when the round setup reads Triangle held (`0x801D0190..0x801D01C4`); `play_minigames_host` plays the cabinet twice, with and without Triangle held, and requires the page's duel VRAM to differ. `801d6310` (`cameo_pose`) converts with it |
| `80057914` | (a), converted | a shipped `43 12` stepped by the field VM, drained by `World::step_field_vram_effects`. The ending band's op-`0x43` sub-`0x12` carriers queue copies that only the frame tail drains |
| `801e45bc` | (a), converted | a shipped Bezier stager (its move program issues `2F 0E` / `2F 12`) seated with `World::spawn_field_stager` and advanced by `World::step_world_frame_tail` |
| `801d57e8` | (a), converted | `commit_log_all_target_page`: a played-through card (a cold start's ring refuses the Magic arm, status bit `0x1000`), the cheapest whole-row spell of the disc's spell table learned to the top of the lead's list, and the pad's Begin / Magic / row 0. The commit lands the row label while the next member's ring is up |
| `801d7a5c` | (a), converted | a reel gesture matching a cadence template in the world's fishing tick. The Splash event is a cadence match while the lure waits, not the `Casting -> Fighting` edge |
| `801e0418` | (a), converted | the save-select backdrop, drawn on both hosts by `title_band_sprites`' dim arm, which returns `title_strip_sprites`. `title_backdrop_parity` walks the page's title Continue into its Continue screen and compares the backdrop strip for strip; the `legaia-engine` binary's `title_backdrop_tests` hold the native `boot_title_band_state` to the same list |

`world_frame_tail_ladder` drives `80057914`, `801e45bc` and `801d7a5c` through a named shipped
carrier each. The full-game ladder's own segments also enter the first two, because
`BootSession::tick` runs the world side of the frame tail
([above](#what-a-pad-only-ladder-structurally-cannot-execute)).

<a id="a-kernel-a-ladder-cannot-enter-and-one-that-nothing-shipped-can"></a>

### Kernels without an address

Two shared kernels were entered by no ladder on either host:

- **The scripted view.** `frame_step::scripted_view` runs once per frame from each host's camera
  resolve, only in the scripted branch, so a ladder has to be in a scripted beat.
  `crates/web-play/tests/screen_effect_page_prims.rs` adds the rung and asserts the published
  camera frame's own `arm` word: `"cutscene"` is the branch that calls it.
- **The ocean fallback.** `clut_walk_anim::ClutWalkAnim::Ocean` installs only when a kingdom
  bundle's slot-5 CLUT-walk table fails to parse. All three retail kingdoms ship one, and the rung
  beside the scripted view enters each and reads the walker every time. Only a modified disc
  reaches the fallback, so no ladder should: it would have to fabricate a damaged bundle.

Reading the exports for the symbols of such shared kernels puts the occlusion pair and the
cull-mode selector on both hosts, and the save-select phase layout and the page's HUD projection
on the page only, which has no second host for them.

<a id="a-wire-is-two-halves-and-a-refresh-can-enter-only-one-of-them"></a>

### Wires with one half executed

A producer on both hosts has two halves that the report scores separately: the engine seat that
makes the state, and each host's draw of it. Most draws are untagged host functions, so the report
does not list them when nothing enters them.

| wire | producer entered by | host draw | what closes it |
|---|---|---|---|
| morph-weight actor (`4C D8`, `FUN_801D77F4`) | `chapter1_frontier_ladder`, `narration_ladder` | page `play_dynamic_actor_mesh` -> `World::morph_weight_posed_tmd` | `morph_page_ladder`: all three seating carriers issue the op from `P1[0]`, so a plain field entry is the fixture |
| Arts banner (`FUN_801E2524` tick, `FUN_801E2650` quads) | the tick, by every battle ladder (stage `0` every frame) | `flash_quads` (`801e2650`), only when a battle commits a SpecialStarter | `arts_banner_ladder`: the pad-typed Super drive, reading `battle_arts_banner_quads` per frame where both hosts read it |
| live position anchor (`sync_field_ctx_player_anchor`) | every field ladder | not a draw: a flag that flips as the player crosses a `CD F8` box | `conc_flag_6de_position_latch_disc`, promoted: it walks the player across `conc`'s box both ways |
| Baka digit strips (E11) | `native_minigame_ladder` (native) | page `baka_hud_text_draws` | `play_minigames_host`, promoted: its duel door-warp rung reads the page HUD |
| fishing point exchange (E14) | `native_minigame_ladder` (native) | page `fishing_exchange_draws`, which returns empty unless the page holds the sub-mode open | `play_screen_parity_disc`: the page toggles the sub-screen through `play_fishing_exchange_input` and the rows join `play_fishing_hud_json` ([`host-drift.md`](host-drift/decisions-battle-audio.md#the-fishing-point-exchange-sub-screen-one-session-on-two-hosts-a-query-on-the-third)) |
| save-commit refusal (C12) | `SaveScreenFlow::refusal` read by four ladders | `save_refusal_panel_draws_for` / `save_refusal_text_draws_for`; native entered by none | `page_compose_ladder` rung 2b pulls the card between the grid read and the Load commit, the only refusal that a pad can reach, because the directory walk prices an unparseable save as an empty cell. The native half needs the same drive through a `--card` window session |
| title art behind the boot save-select (C11) | - | page `boot_title_backdrop_draws_json`, entered by none | (a): a boot CONTINUE with a card inserted; `page_compose_ladder` inserts cards from the pause menu |

In the disc-free drive the Arts banner draws for one frame. The next commit on the same actor
takes the prologue's retire arm (`0x8004ADBC..0x8004ADE8`), and a disc-free world has no clips, so
that commit lands a frame later. Whether retail's slide runs its full clock depends on the
SpecialStarter clip's length on the disc, which needs a capture.

## Rows added by refreshes

The tables above hold a verdict per area. These are the rows that arrived as a group when the
coverage was refreshed, with what the reading of the port found.

| addresses | verdict | where |
|---|---|---|
| `8003f348` `8003f3fc` `8003f86c` | (a), converted | [render-pass rows](#a-render-pass-row-needs-a-composing-ladder-not-a-deeper-one) |
| `80057914` | (a), converted | [rows that no test entered](#rows-no-ladder-converts-and-why) |
| `801d095c` | (b), converted | [gates](#gates-behind-the-b-rows) |
| `8003c7ec` `800430ac` `801cefd4` | (a), converted | [content not driven](#no-ladder-content-not-driven) |
| `801d1288` `80065034` | (a), one gate | [harness-blind](#no-ladder-harness-blind): the producer and its consumer |
| `800485bc` | (b), converted | [weapon trail](#weapon-trail) |
| `801d32bc` `801d57e8` `801d5778` | (c), the first two since wired | [cursor-pose module](#the-cursor-pose-module-is-four-leaves-with-no-caller-at-all) |
| `801dd4c4` `801dd784` | (d) and entered | [op census](#the-op-census-names-both-carriers) |
| `801ea51c` `801ea10c` `801d603c` `8004c650` | converted | the dev menu's EVENT FLAG pair, the prize counter's confirm, and `banner_x` |
| `801d3748` | (a), converted | the battle arts entry's Triangle list pager. `arts_swing_ladder` seeds one learned art (not the swung one, so that learn-on-use still fires) and presses Triangle twice before the combo, requiring page 0 to open and the second press to close it |
| `801ed710` `801d64a8` `801da2a0` `801d5944` | converted | [content not driven](#no-ladder-content-not-driven) |
| `801cf5e8` | (a), converted | the L1 map display's location stepper, run only by Square on the open display: Circle's own step arm (`0x801CEE54`) is behind the exit test, which takes the same bit first. `map_display_disc`, promoted: on every kingdom map Square must step from the player to the kingdom's last record and seat the survey on its clamped cell |
| `801d24ec` | (a), converted | the fishing pond's sky backdrop, built by `FishingSurface::frame`, which both play hosts call per frame during a fishing session. `play_compose_ladder`'s fishing rung poses the surface as `play-minigames.js` does, on entry and after every cast |
| `801f7628` | (a), converted | the sparring tutorial's countdown arm, called only from the completion tail after the fourth lesson ([`worklist-classification.md`](worklist-classification.md#an-images-inherited-tail-is-not-its-code)). `battle_tutorial_ladder` uses Cross alone and never finishes the drill; `sparring_exit_retail_capture`, promoted, plays each lesson's command by pad until the fight hands back to the field |

<a id="a-third-refresh-nine-added-rows-and-three-rungs-that-were-not-reaching"></a>

### Rungs that stop short

Several rows had a rung that opened the right screen and stopped one input before the routine.
Assert a positive effect, and check the rung against a run without its precondition.

| addresses | verdict | what was missing |
|---|---|---|
| `801cf760` | (a), converted | The Equip row opens on the character picker (`0x12`), so `menu_depth_ladder`'s Equip rung needs two Crosses to reach Best Equipment. It also seeds a better sword, because a cold bag gives the applier nothing to change and the confirm is a buzz either way |
| `801d3fd0` `801d40dc` | (a), converted | The dance's sequence-clear banner needs a **matched** note. `play_minigames_host` reads the run's judged symbol and presses it as the beat clock wraps; on lane 0 only a closed chain scores, so it asserts that the score moves |
| `801d6310` | (a), converted | the Baka cameo's pose, with `801d65f8` ([above](#rows-no-ladder-converts-and-why)) |
| `801dbddc` `801dbec4` | (b), converted | the Rot stamp on the arts entry and the Curse plate on the ring, both behind an ailment on the acting member. `status_marks_page` seeds it through the tracker that an inflicting strike writes and scores each mark against the same fight with no ailment. The pad has to be released first: the ladder's Left press was ignored while it was still held from the previous prompt |
| `801f6d48` `801f7088` | (b), converted | retail's visible-tile crop, which the shared kernel answers only at the retail camera preset, while both hosts start on a wider one. `view_window_crop_page` takes the page's distance control to `retail` and back |
| `801f2134` | (c), wired | the hub's close tick (slot `0`): `FUN_80035A4C` begins closing every panel, then the text actors tick and `scene[+0x3E]` clears once the input lock `_DAT_8007BB80` is down. Three retire arms store `+0x50 = 0` (slots `4` / `6`, `FUN_801F1CD8` / `FUN_801F1D48`, and `FUN_801EE5D4`'s case 4 at `0x801EE8EC`). `PanelActorHost::retire` follows id `0` into `PanelActorKind::CloseTick` and retires from the tick, and `world_map_render_ladder`'s fill-fade rung requires the tick to have run |
| `801d6058` | **tag move** | the `PORT:` tag was on `AmbientEmitter::step`, a collecting wrapper that only unit tests call; the world tick runs `step_with` on every cold field entry, and the tag is on that |

<a id="arrange-rung"></a>

#### Arrange rung

`menu_depth_ladder`'s Arrange rung passed while `arrange_bag_slots` and
`PauseItemsSession::arrange` (`801d64a8`) ran zero times. It drove Throw Out first and emptied a
small cold-boot bag, and retail's "scan the bag, buzz if empty" dispatch then swallowed the
Arrange confirm. Its check was idempotence, which also holds when the sort never runs. Arrange now
runs first, on the untouched bag, behind an explicit non-empty precondition.

<a id="two-of-the-added-rows-were-the-anchor-mechanism-not-a-gap"></a>

### Rows caused by the anchor mechanism

A `//!` module block has no span of its own, so a module anchor takes the verdict of the function
that follows it. Two rows were caused by this and needed a **tag** move, not a fixture:

- `8004fe5c`: the tag is on `route_sfx_cue`, and `sfx_cue.rs`'s module line is a `REF:`. The
  function is called from the melee-impact path in `world/battle/loop_driver.rs`, behind retail's
  own `target_anim < 0x10` guard, so any driven fight that lands a physical hit runs it.
- `801d5854`: the ported body is `battle_cam_script::apply_death_reframe`, called from `drive`,
  the battle camera's per-frame script, on the case-8 arm when the framed target's HP reaches
  zero. `battle_action.rs` lists `FUN_801D5854` as a `REF:` among eleven addresses on two
  `//! PORT:` lines, and the address belongs to the function tags on its arms.

<a id="a-fourth-refresh-thirty-added-rows-two-of-them-closable-here"></a>

### Fourth refresh

This export covered every canonical member but `full_game_ladder`, whose instrumented debug run
was stopped before it finished. Its row in the `PARTIAL UNION` line is a missing export, so any
row that only that ladder enters reads never entered until it is exported, first or alone. The
wipe `801dd784` is the one such row known: no other member walks a script of `town0c`, `balden`,
`balden2`, `deroa` or `station3` to op `43 0C`. The recipe stays debug-instrumented deliberately
([the `--release` error](#a---release-export-cannot-tell-never-called-from-inlined)).

| addresses | verdict | what the reading found |
|---|---|---|
| `801dce20` | (b), converted | window 31, the Point Card toast. `MenuRuntime::arm_point_card_toast` returns early unless the bag holds item `0xFE`. `point_card_toast_page` seeds the card through the page's item cheat, buys into the bag from the equipment shop's recipient picker by pad, and requires the toast and a composed frame that differs from the same walk with no card |
| `801d6f10` | (c), retail-dead | the fishing miss / retry banner. The fishing overlay's state word `0x801D926C` is referenced from no other image, and none of its stores writes `0x2D`; the banner's timer `0x801D9268` is stored only inside case `0x2D` itself. `FishingBanners::miss` has no starter in the port ([`minigame-fishing.md`](../subsystems/minigame-fishing.md#open)) |
| `80029888` `80029dd8` | (a) battle, (b) field | the shatter renderer ([below](#shatter-renderer)) |
| `80045bb4` | (a), effects | the bank-3 `GT4` sixteen-way split, built by `engine-effects::effect_default_arm` only for a default-arm node whose mode carries bit `0x20`. No composing battle member stages one |
| `801f7c18` `801f7dd0` | (a), cast | Swordie's (spell `0x88`, PROT 0910) split-panel and slash-streak packets, composed by `engine-screens::screen_layers` while that module is up. No composing member casts Swordie |
| `801f76c4` `801f7820` `801f78a4` `801f7a80` `801f7ae8` `801f7ea4` `801f7f2c` `801f7f34` `801f7fa8` `801f7fe8` `801f800c` `801f8078` `801f813c` `801f82d8` `801f835c` `801f84a4` `801f8748` `801f89d4` `801f8ab0` `801f8adc` `801f8c30` `801f8e68` `801f92ac` | (a), cast | the slot-B stagers' spawn arms, dispatched by `World::run_part_stager_calls` (`cast_band/module_stager_spawns.rs`) from the op-`0x20` calls that a module's parts queue. The function runs under `battle_depth_replay` and `soak_harness`, but no ladder's cast reaches a part that issues op `0x20`, so its per-module arms do not run |

The shatter, split, Swordie and stager rows have a production caller on both hosts. Each needs a
rung that composes frames or drives a cast.

#### Shatter renderer

The producers run headless (`battle_depth_replay` builds a non-zero `ShatterInput` from a cast's
`+0x1BA`), but the kernel runs only in the hosts' draw paths, and no composing member holds a
shatter word. In the field the `43 07` carriers are sixteen scenes
(`asset field-op-census --only "43 07"`). A page entry of each, ticked 1800 frames, raises none,
so every carrier is behind a talk or story gate. It needs a `battle_render_ladder` rung in a cast
that raises `+0x1BA`, or a page ladder that seeds one carrier's gate.
