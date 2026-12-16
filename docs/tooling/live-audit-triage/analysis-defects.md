# Live-audit triage: analysis defects and wrong disclosures

Part of [live-audit triage](../live-audit-triage.md): the call-graph defects that produce false rows and the ways a disclosure goes wrong.

## Analysis defects this triage found

Six shapes of audit false result. The first five are fixed in
`scripts/ci/port_catalog/`; each can recur with a new trait or a new tag
placement. The `FALSE INERT` rows in the tables below are the regression set:
a change to the reachability pass that flips one back to inert has reintroduced
a defect.

<a id="trait-default-methods-are-invisible-as-call-targets"></a>

### Trait default methods as call targets

A default method in a `trait` body has no `impl` block, so it was filed as a
free function while a caller writing `host.method(...)` is matched against
methods only. The two never met. Control: `set_actor_model`
(`80024e08`) is the `FieldHost` default body; the production implementor
`FieldHostImpl` does not override it, so the default is what runs. Fix:
`trait Name { }` bodies are scanned alongside `impl` blocks and a default method
takes its trait's name as `impl_type`.

<a id="winit-applicationhandler-callbacks-are-unreachable-from-main"></a>

### winit `ApplicationHandler` callbacks

The GUI hosts hand a struct to `event_loop.run_app(&mut app)`; winit then calls
`window_event` / `resumed` / `about_to_wait`. That dispatch crosses an external
crate, so the graph had no edge into it and everything below - `handle_keyboard`,
`handle_redraw`, `build_hud` and what they call - read inert. It is not a
root-set gap: `main` and `cmd_play_window` are reachable, and the chain dies one
call later. Fix: the methods of an `impl ApplicationHandler for T` block
join the root set (`EXTERNAL_DISPATCH_TRAITS`); see the
[root table](../port-catalog.md#roots).

### Type anchors need an `impl` block in the same file

A `type` anchor was live only when a method of `impl <TypeName>` in the same
file was reachable. A tag on a plain data struct whose behaviour lives in free
functions could never be live: `MapObject` (`8003a55c`) and `ClutCellFx`
(`801e4c58`) have no `impl`, and `OptionsPhase` (`801da9f8`) is a phase enum
whose machine is `OptionsSession::tick`. Fix: fall back to the file's module
scope when the file gives the type no `impl` at all.

One residual by design: an `impl` that declares no method. `ActorExit` in
`world_map_panel_actors.rs` carried an `impl` holding one associated `const`.
A `type` anchor claims the behaviour lives on the type, so a method-less `impl`
is the audit correctly saying the behaviour is somewhere else. Read it as a
question about the port, not as a false negative (the resolution there was to
give the type its `apply` method; see the world-map rows below).

### The module-disclosure regex misses the markdown-heading form

`MODULE_NOT_WIRED_RE` accepted `//! NOT WIRED:` and `//! **NOT WIRED**` but not
`//! # NOT WIRED`. A file disclosed under that heading showed its *module*
anchors as disclosed and its *function* anchors as undisclosed - a split that is
itself the tell. Fix: the leading run is `[#*\s]*`. Still unrecognised:
`// PARTLY WIRED:`.

**Corollary for mixed modules.** A module-level marker declares every port site
in the file inert. That is right for a wholly inert module and wrong the moment
one member is wired: the audit then reports the live members as stale-tagged.
The fix belongs in the source. A mixed module carries no module-level marker;
its inert members take per-function tags. A module tag with *no* marker is a
live module tag - the only thing that can be stale is a marker that exists.

<a id="a-traitmethodself--call-reaches-no-implementor"></a>

### Calls written `Trait::method(self, ..)`

A call spelt through its trait, `LoadFullTail::load_full_tail(self, sf)`,
resolved its qualifier against `impl LoadFullTail` blocks and trait default
bodies only. The body that runs sits in `impl LoadFullTail for World`, filed
under `World`, so the call contributed no edge and the escape-clock chain below
it read inert and opened a `disclosure_gap` row; the same call in method syntax
resolved fine. The BGM scene switch calls `BgmDirector::start(self, ..)` the
same way, which left the director's playback methods dead on the strict graph.
Fix: a method of `impl Trait for X` is also filed under `(Trait, name)` when
`Trait` is defined in the tree. The strict graph gates those implementors on the
receiver like any `.name(..)` edge. A std trait (`Default::default()`) reaches
no in-tree `impl Default`: that would be the `Vec::new` over-reach the
free-function fallback refuses. `--selftest` carries all three cases.

<a id="an-import-alias-erases-every-aliasassoc_fn-edge-under-it"></a>

### Import aliases

An import alias removes every `Alias::assoc_fn` edge under it. A `Qual::name`
call resolves by the qualifier as written. A call through a
`use ... as` alias looks for an `impl <alias>` nothing declares and contributes
no edge. `dev_menu_host.rs` imported `DevMenuRow as RetailRow` and called
`RetailRow::from_index(..)`; the `.is_closed(..)` method call three lines away
resolved fine, so half of one row model read wired and half did not. The fix is
in source: a `use` of the real type name scoped to the function body. This is
the counterpart of the free-function name collision in
[`stale-not-wired-triage.md`](../stale-not-wired-triage.md): a collision
manufactures edges, an alias erases them.

### Over-approximations the corrections accept

- Method-name collision hides a real gap. `EmitterGate::arm` (`801d8258`)
  is unreached, but `route_camera_events` calls `.arm(` on a `CameraMover` and
  receiver types are not inferred, so the audit reads it live. The verdict
  stands on hand evidence.
- **Collision-prone names.** `new` in `actor_node_pool.rs` resolves through
  any `new`; the receiver gate clears it
  ([`stale-not-wired-triage.md`](../stale-not-wired-triage.md#how-the-recorded-rows-were-closed)).
- <a id="a-latent-duplicate-free-function-name-landmine-defused"></a>Duplicate
  free-function names are a defect before they produce a row. Two free functions
  named `description_source` in `engine-core` and `engine-ui` would have made
  the inert one read live on the other's first non-test call. Rename on sight
  (`row_description_source`), per the
  [recipe](../stale-not-wired-triage.md#the-fix-each-mechanism-takes).

<a id="how-a-disclosure-goes-wrong"></a>

## Errors in disclosures

Re-reading already-disclosed blocks against the disassembly found the same few
errors again and again. Each makes a reason that reads correct and sends the
next reader looking for a port that already exists.

| Shape | Example |
|---|---|
| The reason describes the subsystem the routine came from, not what the port is waiting on | `post_touch` (`8003d038`): "the collision path posts no touches" while `World::check_field_walk_touch` posts them |
| It names a dispatcher or table when the blocker is the other one | the panel painters are `+0x18` callbacks of `0x801F2B98` records, not `PTR_FUN_801F33B4` slots; `expand_cue_group` waited on a dispatch, not a table |
| It quantifies over two inputs when one is absent | the pause-menu Save gate: one input was a carry gap, the other a model gap |
| A kernel with a substitutable input reads as blocked by the input it does not need | `bearing_12bit` takes its arctan table as a parameter; `bearing_12bit_approx` is the host form |
| The engine holds one retail decision twice, under two addresses | `FUN_80046A20` (gauge colour) and `FUN_800349EC` (readout colour) share a threshold shape |
| An address-keyed catalog cannot separate VA-aliased twins | `801d388c` reads ported because the Muscle Dome routine at that VA is; the battle flow SM there is not |
| It names a lane or file-ownership boundary | not a structural fact; replace with the storage or dispatch prerequisite |
| It restates the audit | "nothing dispatches to it yet" |
| It claims a negative from the writer alone | "there is no checksum" - settled only by reading the *reader* |
| The same reason repeats verbatim across many anchors | that repetition is the worklist item: one missing host |
| Retail itself never calls the routine | `spawn_arc_helper` (`801d5780`): no wiring can close it |
| `delta / param` read as a step count | the consumer, not the kernel, says whether it is a count or an increment |

Two further rules the rows taught:

- **An unwired kernel's arithmetic is never exercised**, so a misreading
  survives until something calls it. Several kernels were wrong, not merely
  unwired (`bite_interval_bias`, the `0x400` floor in `FUN_801DCEAC`, the
  `PRO-` prefix). Wiring is the test.
- An identity-valued port is the easiest to leave unwired and the cheapest to
  wire. `tile_for_slot` (`801e1934`) maps a save slot to its icon tile; the
  card rack once open-coded `slot as usize`.
