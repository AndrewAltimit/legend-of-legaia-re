# PCSX-Redux probe details: pad ring and scene-name hijack

Part of [PCSX-Redux automation](../pcsx-redux-automation.md): the field pad ring probe and the scene-name hijack.

## `autorun_field_pad_ring.lua`

- **Probes:** two exec taps on the camera-relative pad remap
  `FUN_800467E8` in `SCUS_942.54` - its entry and the join its two
  early-outs and its write-back all reach - each gated on the instruction
  word the extracted image carries there. The pair is latched, so the `in`
  row (the pad word `0x8007B850` the routine was handed) and the `out` row
  (the word it wrote back) come from the **same** call; taking the two taps
  independently pairs an `in` with some other call's `out`, which is how the
  first run recorded an `out` whose direction nibble was zero. A third row
  per cell is taken at the cell's last held vsync, for the settled actor
  heading.
- **How the input space is covered.** The rotation index `gp+0x2D8` is
  scene content - its disc-wide writers are a field-VM `0x4C` arm and the
  tile-board walker - so a free-roam save sits at whatever its own scene
  authored, which for a `town01` state is `0`. The probe writes the index
  itself, one value per cell, and holds each of the eight d-pad directions
  in turn: eight rotations x eight directions in one capture. That makes
  the rotations synthetic and the ring walk, the written mask and the
  resulting heading real. Cells are ordered in opposite pairs so the sweep's
  net walk is near zero and the player stays in the open; the scene word and
  game mode ride every row, so a cell that walked into a transition is
  visible rather than silently mixed in.
- **Directions are held with `pad.force`, never by writing the mask.**
  `FUN_8001822C` rebuilds `0x8007B850` from the real pad every frame, so a
  RAM write to it does not survive to the call.
- **What it answered:** the port's `World::remap_pad_direction` reproduces
  retail's written direction nibble on every one of the 64 cells, and the
  ring table live in RAM at `DAT_800766FC` is byte-identical to the one the
  port carries and to `SCUS_942.54`'s own bytes. The settled actor heading
  at `player+0x26` equals the engine's `render_26` plus the documented
  half-turn on 61 of the 64; the three that differ are the sweep's three
  largest turns, each still short of its target at the cell's last held
  vsync, so they measure the turn rate rather than the remap.
- **One trap worth reusing:** `bit.band` in LuaJIT yields a **signed**
  32-bit integer, so a fingerprint word with bit 31 set (this routine's
  entry is `lw v0,0x2d8(gp)` = `0x8F8202D8`) never compares equal to the Lua
  number literal. Normalise both sides. A tap that gets this wrong reports
  every hit as an alias and silently records nothing - and the two taps here
  differ only in that one has the high bit and the other does not, which is
  exactly the shape that makes the defect look like a genuine finding about
  the tap that "aliased".

## `autorun_scene_name_hijack.lua`

A scene no catalogued save stands in shows nothing of what retail draws
there until a capture reaches it. The field
VM's op `0x3F` (named scene change) carries its destination **inline in the
bytecode**, `[u16 seat][u8 name_len][name bytes]`, so a probe that breaks on
the VM's per-op dispatcher `FUN_801DE840` can rewrite the name in the live MAN
buffer before the op consumes it and let retail's own loader do the rest.

- **The swap lands, and the loader honours it.** From
  `drake_castle_to_worldmap` the door is `index=85 name='map01'` at
  `bytecode 0x800F5CE7 pc 0x0014`, two vsyncs into the held press. Rewritten
  to another five-letter scene, the game's own load trace changes with it -
  `map01` stages VAB `2035`, BGM `2000`, packet size `178`; the replacement
  staged VAB `2088`, BGM `2011`, packet size `240`. So the bundle under the
  new name is what loaded.
- **The frame it produces is still not evidence about that scene.** The seat
  index belongs to the door's original destination, and this door's
  destination is a world map, so the replacement is entered through the
  world-map path and draws nothing: every frame of a 1000-vsync run is pure
  black outside the player sprite and the HUD. The **control** is what
  settles it - a hijack into a scene the game draws brightly renders exactly
  as black, at the same mean luminance and the same fraction of non-black
  pixels. Writing the seat index too (`LEGAIA_HIJACK_SEAT`) does not fix it
  from this donor either; the player lands at the same coordinates with seat
  `0` as with seat `85`. **A brightness or content question needs a
  field-to-field donor door**, where the index is a field seat.
- **Run the control every time.** Without it a black frame reads as a finding
  about the scene, and the same black frame appears for a scene that is not
  dark at all.
- **The scene-name word `0x8007050C` is an output, not an input.**
  `LEGAIA_HIJACK_SCENE_WORD=1` overwrites it instead of the bytecode; the
  word then reads the replacement name for the rest of the run and the game
  loads the original scene anyway - the Drake world map, drawn normally. The
  word is the label the loader writes, so a capture that reads a scene name
  out of RAM is reading what the loader said, not what it was asked.
- **Same-length rule.** The name is inline in the bytecode, so a replacement
  of a different length would need `name_len` changed and would shift every
  following instruction. The probe refuses the swap and says so rather than
  corrupting the script.
- **`bit.band` is signed in LuaJIT**, so `n32(a0)` on a KSEG0 pointer comes
  back negative and the usual `a0 < 0x80000000` guard then rejects every hit.
  The first run of this probe reported zero doors while the dispatcher was
  entered 1072 times. Use `tonumber` for pointers.

### Finding a donor door without running the probe

The probe's read-only mode lists the doors **one state's run** happens to
reach; `legaia-patcher doors --input <disc>` lists every op-`0x3F` door on the
disc, which is the same question answered once for all scenes. The disc carries
368 of them. 250 are field-to-field - neither end a world map - and of those, 41
have a five-letter destination, spread over 17 source scenes, so a donor for a
five-letter target is not scarce; what is scarce is a save state parked next to
one.

`juui1` is not such a scene: its `juui1_vortex_*` states come from
retail play, `conc3_field_inn_night` walked out of the inn into the Conkram
ceremony (`conc3` `P2[10]` raises `0x3E5`), then by `conc3`'s door into `conc2`
and onto the vortex, where an `ACT` facing `Z-` on tile `(86, 59)` opens the
"jump into the vortex" picker (`P2[23..30]`, each spawning the `0x3F` record
`P2[20]`); Cross takes its default Yes. Walking onto the vortex tiles does not
open it. Before that capture, two consequences held for `juui1`:

- **It has an ordinary field-to-field door of its own.** `conc2` reaches it
  directly (`index 587`, seat `(0x00,0x00)`, MAN offset `0x7F12`), so the scene
  needs no hijack at all - a state anywhere in `conc2` would enter it through
  retail's own field path, which is exactly the entry the black-frame result
  above says the question needs.
- **No catalogued PCSX-Redux state is one press from a usable donor.** Of the
  scenes with such a door, only `teien` has a state (`teien_field_run`), and a
  900-vsync run there holding the probe's default direction enters the VM
  dispatcher 600 times and sees **zero** op-`0x3F` doors. The player is not
  near that exit, so the donor has to come from a new capture either way.
