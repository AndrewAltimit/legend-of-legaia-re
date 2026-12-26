# World map: entrance conditions and NPC text

Part of [the world map subsystem](../world-map.md): the story conditions that open, close or
redirect an entrance, and where an overworld NPC's text comes from.

<a id="entrance-gating"></a>

## Entrance conditions

Story flags decide whether an entrance exists and where it leads. There are three forms, and some
trigger tiles are not entrances at all.

### Flags on the record

`enter_world_map_scene` runs each trigger site's `P2` record through
`partition2_record_gates` + `World::p2_record_gates_pass` and installs a portal only
when the conditions are met. This is retail `FUN_8003BDE0`: C1 blocks the spawn if ANY
listed flag is set, C2 requires ALL set. Most Drake entrances have empty lists, and the
Ravine (`keikoku`) portals have `C1=[0x193]`. The portal set is rebuilt each time the
overworld loads, so a flag set during a dungeon run takes effect on the next arrival.

### Destination chosen by a flag

The destination can change while the trigger tile stays the same. The Drake dungeon entrance
(`map01` `P2[1]` / `P2[2]`) selects its `0x3F` target by an op-`0x70` `SysFlag.Test` on system
flag `0x142`: clear falls through to `3F -> dolk` (pre-boss), set jumps to `3F -> dolk2`
(post-boss), both at arrival tile `(49, 45)`. `overworld_portal_sites` decodes the conditional
pair (`OverworldPortalSite::conditional` / `ConditionalDest`), and `World::system_flag_test`
resolves it when the portal is installed. `dolk2` is reached only this way; no interior scene
lists it.

### Entrances bound to an object

A few hub entrances are a `.MAP` **object** whose key tile binds a MAN record through a gate-0
trigger (the scene-init spawner `FUN_8003A55C`; [field-locomotion.md](../field-locomotion.md)).
The record runs on contact, and its path to a `0x3F` branches on story flags like any door.
`map01` has two:

- `P0[6]`, the Garmel mouth, tests `0x2C5` and `0x19A` (the latter parks it shut), and otherwise
  raises the place-name flag `2` and changes to GARMEL.
- `P0[10]`, the Drake castle door, makes the same `0x142` `dolk` / `dolk2` choice. The castle door
  is reachable only this way.

The port walks every object bind's flat record against the live flags
(`man_field_scripts::flat_record_path_walk`) and installs an `OverworldPortal` with `object: true`
at the object's contact centre for each path ending in a `0x3F`; the crossing replays the flag
writes along that path. The object is solid, so the portal engages on **contact**: the player's
position or one of the leading actor probes (`FIELD_ACTOR_PROBES`) inside the `+-0x50` static box,
the points `FUN_801CFE4C` uses both to refuse the step and to post the touch.

The scene picker's arrival catalog counts these mouths as entrances too
(`man_edit::site_record_slots` joins the `0x3F` to its partition-0 record and the record to its
gate-0 bind), so a picked `garmel` enters where the Garmel mouth leads, tile `(0x14, 0x09)`.

### Trigger tiles without a destination

Not every gate-1 kind-1 tile trigger on a hub is a portal. The Drake mist-wall bands
(`map01` `P2[34..36]`, `C1=[0x482]`) contain no `0x3F` and do not move the player. Each
record's whole script is `21 26 FE FF`, a `Nop` and a `JmpRel` onto itself, which the
runner ends in the slice it spawns on
([choreography wrap](../field-locomotion/trigger-block.md#kind-1-gate-1-walk-on-record-spawn)).
A crossing spawns one while `0x482` is clear, and the record does nothing else.

`SceneHost::dispatch_walk_on_trigger` runs in both field and world-map mode. On the overworld a
gate-1 trigger whose record is a portal (`p2_record_is_portal`) is left to the entity SM. Other
records spawn through the `install_gated_p2_record` cutscene-timeline path that a town's records
use, with the C1 one-shot latch applied. While such a timeline runs, `step_world_map_locomotion`
stops the player and `World::tick`'s world-map arm steps the timeline.

<a id="the-bio-castle-door"></a>

### Bio Castle door

Late in the story an entrance can also be rebuilt. Once story flag `0x3BA` is up, `map01` replaces
Rim Elm's site with the fused castle, whose door opens only from the west. The [case
notes](case-notes.md#bio-castle-door) give the records, the measured walks and the port's optional
way in from the other sides.

## NPC dialogue text source

An overworld NPC's text is stored **inline** in its own record, and not in the scene's MES
container; event dialogue works the same way. The engine finds it **structurally**, as a run of
`0x1F`-lead / `0x00`-terminated MES-glyph segments. `first_inline_dialog_offset` locates the first
segment directly, because a field-VM walk desyncs on glyph bytes that look like opcodes.
`OwnedDialogPanel::from_inline_dialog` decodes it through the MES interpreter;
`SceneHost::open_pending_dialog` prefers this path and falls back to a `text_id` -> scene-MES
lookup for message-table dialogue.

The `0x1F` lead is the line-start marker of a MES glyph run, with only glyphs after it
([mes.md](../../formats/mes.md#dialog-window-pager---fun_801d84d0)). The pager sets the box
geometry ([field-menu.md](../field-menu.md#dialog-reading-box-fun_801d84d0); row capacity
`_DAT_801F2740 = 3`). Consecutive `0x1F` lines share one window: `legaia_mes::pack_box` groups up
to three rows, `OwnedDialogPanel::seed_box_at_lead` types them as one box and `advance_page` pages
the chain (`field_dialog_boxpack_disc`). The record's own field-VM prologue decides which segment
a talk starts on.

Field dialogue has **no opcode**. The touch / button-press interaction resumes the actor's parked
script, and the per-frame actor-dialog SM (`FUN_80039B7C`) plus the pager (`FUN_801D84D0`) display
the inline text ([`script-vm.md`](../script-vm.md#field-dialogue-has-no-opcode)). Two opcodes can
be mistaken for it: `0x3F` is the named scene change (a literal `?` = `0x3F` inside a message
suggests the dialogue reading), and `0x3E` with `op0 < 100` is the scripted-battle install
([`script-vm/opcodes-yield-state.md`](../script-vm/opcodes-yield-state.md#0x3e-scripted-battle-op0--100)).
