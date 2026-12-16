# Live-audit triage

`port-catalog.py --live-audit` lists every Rust port (a symbol carrying a
`// PORT: FUN_<addr>` tag) that no host entry point reaches. Each such row is
one of three things: a wiring gap, a missing disclosure, or a mistake in the
audit's own call graph. This page describes how to decide which it is: the verdicts, the checks behind them, the
audit defects that produce false rows, and the common errors in a `NOT WIRED:` reason.
Read it when the audit shows a row you did not expect, or before writing a
`NOT WIRED:` / `REPLACED-BY:` tag.

## At a glance

| | |
|---|---|
| Command | `python3 scripts/ci/port-catalog.py --live-audit` |
| Output | `target/port-catalog/live-audit.md` |
| How the audit works | [`port-catalog.md`](port-catalog.md#the-audit) |
| Sections | stale tags (tagged `NOT WIRED` / `REPLACED-BY` but analysed live), undisclosed inert, disclosed inert, infra-replaced |
| This page | the undisclosed inert rows; the stale-tag section is [`stale-not-wired-triage.md`](stale-not-wired-triage.md) |
| Marker definitions | `NOT WIRED:` and [`REPLACED-BY:`](port-catalog.md#replaced-by) in `port-catalog.md` |

The row tables and cluster notes below are an **archive of settled rows**, kept
for the retail facts and the reasoning they record. They are not the live
worklist - run the audit for that. Rows are keyed by address and symbol; a
`file:line` site is where the anchor stood when the verdict was written, so find
the symbol by name.

```mermaid
flowchart TD
    row["undisclosed inert row"] --> sweep{"non-test reference in a host crate?"}
    sweep -->|"yes"| fi["FALSE INERT: fix the audit, not the source"]
    sweep -->|"no"| dup{"same retail routine already ported and live?"}
    dup -->|"identical code"| del["DELETE: move the tag to the live copy"]
    dup -->|"different mechanism does the job"| rep["REPLACE: write REPLACED-BY naming the mechanism"]
    dup -->|"no"| owed{"can a host call it today?"}
    owed -->|"yes"| wire["WIRE: add the call site"]
    owed -->|"no"| dis["DISCLOSE: write NOT WIRED naming the prerequisite"]
```

## Verdict vocabulary

| Verdict | Meaning |
|---|---|
| `FALSE INERT` | The port is on a production path and the audit could not see the edge. No source change; the audit is what gets fixed. |
| `WIRE` | Genuinely unreached, and a host call site should exist. The row names that call site. |
| `DISCLOSE` | Genuinely unreached for a structural reason. The row supplies the `// NOT WIRED:` text. |
| `DELETE` | Redundant with an existing symbol that already covers the same retail routine. |
| `REPLACE` | Genuinely unreached, and no host is owed: the engine does the routine's job through a named different mechanism. The row supplies the `// REPLACED-BY:` text. |
| `VERIFY` | Could not be settled (for example, the file was being edited elsewhere). Never paste a tag on one. |

A `DISCLOSE` reason must say *why* there is no caller. "No caller" restates the
audit. The useful form names what must exist first: a host screen, a state
shape, an id space the engine does not carry.

A `REPLACE` reason must name the mechanism, not the absence. It is the
stronger claim: not "nothing calls this" but "nothing will, because the port
does this differently". [`port-catalog.md`](port-catalog.md#replaced-by) defines
the marker and carries two worked near-misses that stayed `DISCLOSE`. The bar: a
live sibling that computes a *different observable result* is a gap, not a
substitution. `depth_cue_scale_channel` (`8004A908`) stays `DISCLOSE` because the
live depth cue lerps toward a far colour where retail computes `raw*num/den`
with a floor of 4; `equip_compare_panel_fields` (`801D1290`) stays `DISCLOSE`
because the live panel prints a fixed ATK/UDF/LDF triple where retail selects
fields by category.

A verdict is a hypothesis with evidence attached. A wrong verdict becomes a
`NOT WIRED:` tag in source, and a wrong disclosure looks exactly like a correct
one: the next audit agrees with it. Re-check a row against the disassembly
before acting on it.

### How each verdict was settled

Three independent checks, because the audit's own graph is one of the suspects:

1. **Reverse-edge walk** over the audit's graph, to the point where each chain
   stops.
2. **Textual sweep** for the anchor symbol and every intermediate caller across
   the host crates (`engine-shell`, `web-play`, `web-viewer`, `asset-viewer`,
   `engine-render`, `engine-ui`). Run it with a positive control - a symbol
   known to have host references - so a zero is a real zero.
3. **Re-run of the audit** after any correction to the reachability pass,
   diffed section by section.

A correction to the pass should only ever move anchors from inert to live.
Then nothing becomes a newly claimed wiring gap and `--not-live` stays a floor.

<a id="which-crate-an-anchor-sits-in-decides-whether-it-can-be-wired-at-all"></a>

### Crate of the anchor

`engine-core` has no `[[bin]]` and no `#[wasm_bindgen]` entry point, and neither
do the other library crates. Reachability is measured from *host* roots
(`engine-shell`, `web-play`, `web-viewer`, `asset-viewer`), so an anchor in a library crate
becomes live only through an edit in a crate that has a root.

Two consequences for scoping work. A pass limited to library files can produce
`DELETE` verdicts but structurally cannot produce a `WIRE`; if it reports one,
check what it edited. And wiring work partitions by the host whose flow is
missing, not by the crate the port lives in. The exception is a port whose
natural home is a rooted crate: the SC block checksum lives in `legaia-save`,
which `save-tool` roots, so it is live as soon as it exists.

## A hook left on its trait default

- [Live-audit triage: a hook left on its trait default](live-audit-triage/trait-default-hooks.md) - rows whose port is reached only through a trait method no host overrides.

## State no host sets up

- [Live-audit triage: state no host sets up](live-audit-triage/unset-state.md) - rows whose port reads state no host seeds, the settled and open rows, and state a scene change carries.

## Analysis defects this triage found

- [Live-audit triage: analysis defects and wrong disclosures](live-audit-triage/analysis-defects.md#analysis-defects-this-triage-found) - the call-graph defects that produce false rows and the ways a disclosure goes wrong.

<a id="how-a-disclosure-goes-wrong"></a>

## Errors in disclosures

See [Live-audit triage: analysis defects and wrong disclosures](live-audit-triage/analysis-defects.md#how-a-disclosure-goes-wrong).

## Settled rows

- [Live-audit triage: settled rows](live-audit-triage/settled-rows.md) - the settled anchors by crate, the false-inert evidence and the wire and disclose reasons.

## Cluster notes

- [Live-audit cluster notes: world map, battle, menus, field and infrastructure](live-audit-triage/clusters-world-battle-menu.md) - the world-map, battle-camera, battle, menu, op-0x49, field, minigame, render and leaf-kernel clusters.
- [Live-audit cluster notes: minigames, SCUS battle kernels, boot and prims](live-audit-triage/clusters-minigame-boot-prims.md) - the minigame disclosures, the SCUS battle kernels, the boot / CD / card drain and the prim-and-helper drain.
- [Live-audit cluster notes: camera eases, named mechanisms and the blocker index](live-audit-triage/clusters-camera-indexed.md) - the camera-ease and world-map gate block, rows with named mechanisms, the blocker index and the late rows.
- [Live-audit cluster notes: blocking structures, panels and the remainder](live-audit-triage/clusters-structures-remainder.md) - the structures the drain was blocked on, the ringside still, the battle panels, singles and the permissive-only rows.

## The permissive-graph rows

The audit's "tagged, live on the permissive graph only" section lists tagged
`REPLACED-BY` symbols with an edge on the permissive graph alone. Each of those
rows has been read: its type or module is named by nothing outside its own file,
and the edge is a method name shared with something else (`new`, `free`, `read`,
`close`, `tick`, `step`, `arm`, `reset`, `read_file`, `write_file`, `opened`). The
disclosures stand; none of them is a wiring gap. A new row is worth the same
check: grep the type's name outside its module before believing either graph.

## See also

- [`port-catalog.md`](port-catalog.md) - the catalog, the `live` axis and the
  audit that produces the input to this page.
- [`stale-not-wired-triage.md`](stale-not-wired-triage.md) - the audit's
  stale-tag section.
- [`reach-triage.md`](reach-triage.md) - ports that are statically live but
  that no replay ladder enters.
- [`worklist-classification.md`](worklist-classification.md) - the sibling
  classification for the `--missing-ports` worklist.
