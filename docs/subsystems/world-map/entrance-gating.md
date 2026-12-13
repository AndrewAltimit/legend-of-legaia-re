# World map: entrance gating and NPC text

Part of [the world map subsystem](../world-map.md): entrance gating, the Bio Castle door and the NPC dialogue text source.

## Entrance gating

**Record-level C1/C2 gate.** `enter_world_map_scene` runs each bridge site's
`P2` record through `partition2_record_gates` + `World::p2_record_gates_pass`
(retail `FUN_8003BDE0`: C1 blocks the spawn if ANY listed flag is set, C2
requires ALL set) and installs a portal only when the gate passes. Most Drake
entrances carry empty gates; the Ravine (`keikoku`) portals carry
`C1=[0x193]`. The portal set is rebuilt each time the overworld loads, so a
flag that latched during a dungeon run re-gates the entrance on the next
arrival.

**Story-conditional destination (in-record `0x70` branch).** The destination
can change while the trigger tile stays the same. The Drake dungeon entrance
(`map01` `P2[1]` / `P2[2]`) selects its `0x3F` target by an op-`0x70`
`SysFlag.Test` on system flag `0x142`: clear falls through to `3F -> dolk`
(pre-boss), set jumps to `3F -> dolk2` (post-boss), both at arrival tile
`(49, 45)`. `overworld_portal_sites` decodes the conditional pair
(`OverworldPortalSite::conditional` / `ConditionalDest`) and the seeder
resolves it through `World::system_flag_test`. `dolk2` is reached only this
way - no interior scene lists it.

**Object-bound entrances.** A few hub entrances are a `.MAP` **object** whose
key tile binds a MAN record through a gate-0 trigger (the scene-init spawner
`FUN_8003A55C`; [field-locomotion.md](../field-locomotion.md)). The record runs
on contact and its path to a `0x3F` branches on story flags like any door.
`map01`'s Garmel mouth is `P0[6]`: it tests `0x2C5` and `0x19A` (the latter
parks it shut), and otherwise raises the place-name flag `2` and changes to
GARMEL. `P0[10]`, the Drake castle door, runs the same `0x142` `dolk` /
`dolk2` choice; the castle door is reachable only this way. The port walks
every object bind's flat record against the live flags
(`man_field_scripts::flat_record_path_walk`) and installs an
`OverworldPortal` with `object: true` at the object's contact centre for each
path ending in a `0x3F`; the crossing replays the flag writes along that path. The scene picker's arrival catalog counts the same mouths as entrances
(`man_edit::site_record_slots` joins the `0x3F` to its partition-0 record and
the record to its gate-0 bind), so a picked `garmel` enters where the Garmel
mouth lands, tile `(0x14, 0x09)`.
The object is solid, so the portal engages on **contact**: the player's
position or one of the leading actor probes (`FIELD_ACTOR_PROBES`) inside the
`+-0x50` static box, the points `FUN_801CFE4C` both refuses the step with and
posts the touch from.

**Walk-on beat records.** Not every gate-1 kind-1 tile trigger on a hub is a
portal. The Drake mist-wall bands (`map01` `P2[34..36]`, `C1=[0x482]`) carry
no `0x3F` and move nobody: each record's whole script is `21 26 FE FF`, a
`Nop` and a `JmpRel` onto itself, which the runner ends in the slice it
spawns on ([choreography wrap](../field-locomotion/trigger-block.md#kind-1-gate-1-walk-on-record-spawn)). A crossing spawns one
while `0x482` is clear, and the record does nothing else.
`SceneHost::dispatch_walk_on_trigger` runs in both field
and world-map mode: on the overworld a gate-1 trigger whose record is a portal
(`p2_record_is_portal`) is left to the entity SM, and non-portal records spawn
through the `install_gated_p2_record` cutscene-timeline path a town beat uses,
honouring the C1 one-shot latch. While such a timeline runs,
`step_world_map_locomotion` stands the player down and `World::tick`'s
world-map arm steps the timeline.

## The Bio Castle door

Once story flag `0x3BA` is up (`town0d` `P2[31]` raises it before `MV4.STR`,
whose hand-off enters `jou`), `map01` rebuilds Rim Elm's site as the fused
castle. Four disc records do it:

| Record | Effect with `0x3BA` set |
|---|---|
| `P1[0]` `0x00A2..0x00C1` | Four `4C 7x` paints: tiles `(94..98, 25)`, `(95..97, 24..27)`, `(97, 23)` walled, `(96, 27)` cleared |
| `P0[8]` (key tile `(96, 21)`) | `23 60 19` moves Rim Elm's landmark to tile `(96, 25)`; `4C 50 1E` swaps it to the castle |
| `P2[0]` (trigger `(96, 24)`) | The Rim Elm gate to `town0c` parks shut |
| `P2[37]` (trigger `(95, 23)`) | Raises flag `2` and changes to `jou`; with the flag clear it parks |

With the flag clear, `P1[0]` paints Rim Elm's gate instead (`0x00C4..0x00DF`,
a block over `(95..97, 23..24)` with quarter cells cleared).

The paint arm is `FUN_801DE840` case 7 (`0x801E1C64..0x801E1E9C`): rows run
`[z0 + 1, z1 + 2)` and columns `[x0, x1 + 1)`, which the biased wall read
(`FUN_801D56C4`, row `(z >> 7) + 1`) brings back onto the operand tiles - see
`ghidra/scripts/funcs/overlay_cutscene_dialogue_801de840.txt`.

**The door opens only from the west.** The door tile is the castle's
north-west corner: the cliffs of row 22 close its north, the painted body
its south and east, and `(96, 23)` beside it is a pocket. Every way back onto
the map seats the party on `(94, 23)`, the tile west of the door: the `jou`
exit (`P2[6]`), the Door of Light's region triple in every `jou*` room, and
the Door of Wind's Rim Elm row, which `jou` moves from record 0
(`(96, 25)`, flag `0x20`) to record 1 (`(94, 23)`, flag `0x33`) by clearing
the one flag and raising the other.

Retail measures the same. A PCSX-Redux run of
[`autorun_bio_castle_entrance.lua`](../../../scripts/pcsx-redux/autorun_bio_castle_entrance.lua)
leaves `jouind_field_card_boot` by tile pokes onto `map01`, dumps the live
grid (identical to the port's over tiles `x 86..104`, `z 15..31`), then pad-walks
from poked seats:

| Seat | Pad | Retail and port |
|---|---|---|
| `(90, 23)` | Right | Enter `jou` |
| `(91, 27)` | Down+Right | Enter `jou` |
| `(99, 23)` | Left | Rest at `(12590, 3008)` |
| `(99, 24)` | Left | Rest at `(12590, 3136)` |
| `(98, 27)` | Down+Left | Rest at `(12590, 3374)` |
| `(93, 28)` | Down+Right | Rest at `(12114, 3374)` |
| `(95, 28)` | Down | Wall-slides round the west side to tile `(93, 23)` |

Down is world `-Z` under the fixed overworld camera. The rests hold with
the leading-edge wall probes both play hosts run; under the candidate-centre
test the east walk stops `44` units deeper. 
**The port's approach cue.** A party arriving from the south or the east
meets a wall with no visible way round to the door. The enhancement
`WorldToggles::bio_castle_approach` (on by default, off under `--retail` /
`--no-bio-castle-approach`) lets a press into the castle cross the door:
`World::bio_castle_approach_cue`, run from the overworld auto-engage, engages
the door's `P2[37]` portal when a leading-edge wall probe of the held
direction lands on a wall sub-cell of one of the painted body tiles, from
outside them. The grid is only read, so the castle stays solid, and the
crossing, its flag writes and the `(0x17, 0x16)` arrival in `jou` are the
door's. With the cue on, the Down walk from `(95, 28)` and the Left walk from
`(99, 23)` enter; with it off, the seven walks above end where retail's do.
Pin: `crates/engine-session/tests/bio_castle_entrance_disc.rs`.

## NPC dialogue text source

Placement-NPC and event dialogue text is **inline** in the record, not in the
scene MES container, and is found **structurally**: a run of `0x1F`-lead /
`0x00`-terminated MES-glyph segments. `first_inline_dialog_offset` locates the
first segment directly, because a field-VM walk desyncs on glyph bytes that
look like opcodes. `OwnedDialogPanel::from_inline_dialog` decodes it through
the MES interpreter; `SceneHost::open_pending_dialog` prefers this path and
falls back to a `text_id` -> scene-MES lookup for message-table dialogue.

The `0x1F` lead is the line-start marker of a MES glyph run with nothing after
it but glyphs
([mes.md](../../formats/mes.md#dialog-window-pager---fun_801d84d0)). Box geometry
belongs to the pager ([field-menu.md](../field-menu.md#dialog-reading-box-fun_801d84d0);
row capacity `_DAT_801F2740 = 3`). Consecutive `0x1F` lines pack into one
window: `legaia_mes::pack_box` groups up to three rows,
`OwnedDialogPanel::seed_box_at_lead` types them as one box and `advance_page`
pages the chain (`field_dialog_boxpack_disc`). Which segment a talk lands on
is decided by the record's own field-VM prologue.

Field dialogue has **no opcode**. The touch / button-press interaction
resumes the actor's parked script, and the per-frame actor-dialog SM
(`FUN_80039B7C`) plus the pager (`FUN_801D84D0`) display the inline text
([`script-vm.md`](../script-vm.md#field-dialogue-has-no-opcode)). Not `0x3F`
(the named scene change; a literal `?` = `0x3F` inside a message is where
that reading comes from), and not `0x3E` with `op0 < 100` (the
scripted-battle install,
[`script-vm/opcodes-yield-state.md`](../script-vm/opcodes-yield-state.md#0x3e-scripted-battle-op0--100)).
