# PCSX-Redux probe details: pad ring and scene-name hijack

Part of [PCSX-Redux automation](../pcsx-redux-automation.md): the field pad ring probe and the
scene-name hijack. [The first details page](probe-details-1.md) explains the terms.

In both probes a comparison fails if it forgets that `bit.band` in LuaJIT returns a **signed**
32-bit integer. A fingerprint word with bit 31 set (`lw v0,0x2d8(gp)` = `0x8F8202D8`) never equals
the Lua number literal, and `n32(a0)` on a KSEG0 pointer is negative, so a guard `a0 < 0x80000000`
rejects every hit. Normalise both sides, and use `tonumber` for pointers. The symptom is a probe
that records nothing and reports every hit as another overlay's code, or reports zero doors while
the dispatcher was entered 1072 times.

## `autorun_field_pad_ring.lua`

This probe checks the port's camera-relative pad remap against retail's for every rotation and
direction.

- **Method:** exec breakpoints on the remap `FUN_800467E8` in `SCUS_942.54`, at its entry and at
  the join that its two early-outs and its write-back all reach, each compared with the
  instruction word of the extracted image. The pair is latched, so that the `in` row (the pad word
  `0x8007B850` that the routine was handed) and the `out` row (the word that it wrote back) come
  from the same call. A third row per cell, at the cell's last held vsync, has the settled actor
  heading.
- **Input space:** the rotation index `gp+0x2D8` comes from the scene (its disc-wide writers are a
  field-VM `0x4C` arm and the tile-board walker), so a `town01` state always has `0`. The probe
  writes the index itself, one value per cell, and holds each of the eight d-pad directions in
  turn: eight rotations x eight directions in one capture. Only the rotations are synthetic. Cells
  are ordered in opposite pairs, so that the player stays in the open, and the scene word and game
  mode are on every row, so that a cell that walked into a transition is visible.
- **Holding a direction:** use `pad.force`. `FUN_8001822C` rebuilds `0x8007B850` from the real pad
  every frame, so a RAM write to it does not last until the call.
- **Result:** the port's `World::remap_pad_direction` gives retail's direction nibble on all 64
  cells, and the ring table in RAM at `DAT_800766FC` is byte-identical to the port's and to
  `SCUS_942.54`'s. The settled actor heading at `player+0x26` equals the engine's `render_26` plus
  the documented half-turn on 61 of the 64. The other three are the sweep's largest turns, which
  had not finished at the cell's last held vsync.

## `autorun_scene_name_hijack.lua`

This probe tries to enter a scene for which there is no save state. The field VM's op `0x3F`
(named scene change) carries its destination inline in the bytecode,
`[u16 seat][u8 name_len][name bytes]`. A breakpoint on the VM's per-op dispatcher `FUN_801DE840`
can therefore rewrite the name in the live MAN buffer before the op reads it, and retail's own
loader does the rest.

- **The loader follows the new name.** From `drake_castle_to_worldmap` the door is
  `index=85 name='map01'` at `bytecode 0x800F5CE7 pc 0x0014`, two vsyncs into the held press.
  `map01` stages VAB `2035`, BGM `2000`, packet size `178`; with the name changed to another
  five-letter scene it stages VAB `2088`, BGM `2011`, packet size `240`.
- **The picture says nothing about that scene**, unless the donor door leads to a field scene. The
  seat index belongs to the door's original destination, and this one is a world map, so the
  replacement is entered through the world-map path and draws nothing: every frame of a 1000-vsync
  run is black outside the player sprite and the HUD. A control into a scene that the game draws
  brightly renders as black, at the same mean luminance. Writing the seat index too
  (`LEGAIA_HIJACK_SEAT`) does not help from this door: the player lands at the same coordinates
  with seat `0` as with seat `85`. Always run the control.
- **The scene-name word `0x8007050C` is an output.** `LEGAIA_HIJACK_SCENE_WORD=1` overwrites it
  and leaves the bytecode alone. The word then reads the replacement name for the rest of the run,
  and the game loads the original scene, the Drake world map. The loader writes the word as a
  label, so a scene name read from RAM is what the loader reported.
- **The new name must have the same length.** Another length would need `name_len` changed and
  would shift every following instruction, so the probe refuses the swap and says so.

### Finding a donor door without running the probe

The probe's read-only mode lists only the doors that one state's run reaches.
`legaia-patcher doors --input <disc>` lists every op-`0x3F` door on the disc, 368 of them. 250 are
field-to-field (neither end is a world map), and of those 41 have a five-letter destination,
spread over 17 source scenes. What is scarce is a save state next to one. Of the scenes with such
a door, only `teien` has a catalogued state (`teien_field_run`), and its player is not near the
exit: a 900-vsync run there holding the probe's default direction enters the VM dispatcher 600
times and sees zero op-`0x3F` doors.

#### `juui1`

`juui1` needs no hijack. `conc2` reaches it by an ordinary field-to-field door (`index 587`, seat
`(0x00,0x00)`, MAN offset `0x7F12`), and the `juui1_vortex_*` states come from retail play:
`conc3_field_inn_night` walks out of the inn into the Conkram ceremony (`conc3` `P2[10]` raises
`0x3E5`), then by `conc3`'s door into `conc2` and to the vortex. An `ACT` facing `Z-` on tile
`(86, 59)` there opens the "jump into the vortex" picker (`P2[23..30]`, each spawning the `0x3F`
record `P2[20]`), and Cross takes its default Yes. Walking onto the vortex tiles does not open it.
