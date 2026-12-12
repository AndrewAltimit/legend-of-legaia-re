# Settled threads: Field / locomotion

One area of the [settled reverse-engineering threads](../re-settled-threads.md) register.
The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../re-settled-threads.md#the-evidence-column).

This area covers what happens while the player walks a town, dungeon or cutscene scene: movement,
collision, warps and doors; the scene scripts, walk-on triggers and story flags that drive a scene; the
field camera, fog and ambient animation; the pause menu, shops and inns; and the minigames the field
hosts. Each row is a question about retail behaviour with its answer, the evidence that answer rests
on, and the port code and reference page that carry the detail. Check here before re-opening a field
question, or when a behaviour of the port needs its retail justification.

## Pages

The area's threads, by topic. The site's register page renders them as one area.

- [Menus, shops, inns and minigames](field/menus-minigames.md) - the pause menu and its sub-screens, equip, shops and inns, and the fishing, dance and Baka Fighter minigames the field hosts.
- [Scene loading, assets and destinations](field/scenes-assets.md) - how a scene's map, MAN, bundle and textures are found and loaded, door destinations, the chapter-1 frontier and VRAM residency.
- [Field camera, fog, ambient animation and drawing](field/camera-render.md) - the field camera's pose and zone queries, fog and screen-effect fades, ambient animation and what a field frame draws.
- [Movement, collision, doors and warps](field/movement-doors.md) - the player's walk and its collision, clips and hops, walk-on tiles, warps and doors, NPC facing and the pad locks around them.
- [Story flags and scripted beats](field/story-flags.md) - story flags and their writers, the region gate families, entrance gating and the scripted beats that set or read them.
- [Scene scripts, ops and contexts](field/scripts.md) - field-VM ops and their sub-dispatchers, script contexts and slices, record spawning, motion ops and the overlay routines scripts reach.
