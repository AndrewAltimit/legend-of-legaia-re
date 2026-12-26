# Case notes

Part of [the retail comparison corpus](../retail-compare.md): findings about one
state or one capture, kept apart from the general rules so that the hub and the
[reference](reference.md) describe the check itself. Each note names the rule it
illustrates.

The topic pages keep their own case notes at the end of each page:

- [Channels: case notes](channels.md#case-notes) - the facing and npcs channels
  on single states.
- [The image channel: case notes](image.md#case-notes) - single frames examined
  closely.
- [Battle states: ease-out camera cases](battle-camera-ease-cases.md) - the
  captures behind the ease-out camera rules.
- [Divergence shapes: field scripts, flags and
  geometry](divergence-field.md) and [arrivals, tracks and cutscene
  captures](divergence-arrival.md) - the low-scoring field states, each with
  what was measured.

## Field states captured across a door

The rule is in [names of field states](reference.md#names-of-field-states): a
state captured between a door's scene-change packet and the destination's field
init is scored as the scene that is running.

Such a state still has the old scene's records. The engine leaves that scene when it
resumes after the gate (the captured script position) and replays the scene change. A still
is sampled at the gate's deadline. A [walk film](../walk-film.md) starts at the gate if the
engine reaches it. `s2_rimelm_town01` and `son_arrival_from_doman` do so on the outgoing
world map, late in its cutscene. If the engine never reaches the gate, the state is seeded
again with the gate at the end of the settle window, and the film runs from there. An
example is `doman_arrival_from_korb2`: its gate is map03's flat `49` on its idle `26` at
`+0x2E`, a record that the engine's map03 never runs as a context.

## A record retail ran earlier in the visit

`LEGAIA_RC_NPC_EXTRA=1` lists the placements that the engine puts on the map and that have
no retail node with their flat index ([report switches](reference.md#reading-the-report)).
On `chapter2_garmel_pre_songi` the extras are records retail ran earlier in the
visit: `P2[12]` / `P2[14]` retire slots 13..26 before the capture.

## Shiny Seru: one draw short

The rule is in [states made on a patched
disc](reference.md#states-made-on-a-patched-disc): the shiny-Seru patch calls
`rand()` once at battle init, and the run turns the engine's equivalent roll
back on for those states. Without it, the child replays the Gimard cast of
`shiny_refactor_gimard_levelup` with one random draw too few, and its frame shows the
cast's hit counter where retail shows the magic level-up notice.

## Delilas captures

These record defects of the patcher builds they were made on
(the welded hammer slab and its stray texels, Gi's detached fist). On those images the
engine draws the same defects. To see the same battle on the current patch, put a new
`legaia-patcher` build in a directory under the capture's image name and point
`LEGAIA_PATCHED_DISCS` at it. The result is a check of the mod and does not count as a
score, because the retail frame still shows the old build.
