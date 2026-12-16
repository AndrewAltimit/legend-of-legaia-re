# Field locomotion: collision probes and touch dispatch

Part of [field locomotion](../field-locomotion.md): `FUN_801cfe4c`'s wall and actor probes and the touch and interact dispatch.

`FUN_801cfe4c(player, scene, dir)` returns `0` when the move is clear. It ORs together bit `2` (a static wall blocks it) and bits `1` / `4` from the actor probe `FUN_801cfc40`. The controller commits a 2-unit axis step only on `0`, so NPCs and props block exactly like walls.

It samples the **per-scene collision grid** at `*(_DAT_1f8003ec) + 0x4000`: one byte per `128x128` world tile, `0x80`-byte rows, up to `0x80` rows. That byte is two fields and this routine reads only one: the **high** nibble is four sub-cell wall bits (the tile split into four `64x64` quadrants), isolated with `byte >> 4`. The low nibble is the floor-elevation tier the floor sampler reads. The layout is under [Collision byte](collision-grid.md#collision-byte-walls--floor-height).

## Wall probes

<a id="leading-edge-footprint-not-a-centre-point"></a>

### Probe points

A direction is blocked if **any** of three probe points along the player's leading edge hits a wall sub-cell. The offsets are the per-direction table `DAT_801f2214` (16-byte stride; `dir` in `{0=Z-, 1=X-, 2=Z+, 3=X+}`), three `(dx, dz)` pairs each, applied as `(x+dx, z-dz)` at the player's **pre-step** position. The footprint is a row of three points **47-48 units ahead** of the player centre, **spread +-16 laterally** - 48 in the positive directions and 47 in the negative ones. Each on-disc row carries a fourth half-distance centre pair the wall probe never reads.

| `dir` | leading-edge probes `(dx, dz)` | edge |
|---|---|---|
| `0` Z- | `(-16,+48) (0,+48) (+16,+48)` | `z-48`, +-16 in X |
| `1` X- | `(-47,-16) (-47,0) (-47,+16)` | `x-47`, +-16 in Z |
| `2` Z+ | `(-16,-47) (0,-47) (+16,-47)` | `z+47`, +-16 in X |
| `3` X+ | `(+48,-16) (+48,0) (+48,+16)` | `x+48`, +-16 in Z |

For each probe the byte and sub-cell are derived as:

```text
zc   = (z >> 6) + 2                      ; Z floored, then +2
xc   = ((x + 0x3f) >> 6) - 1             ; X rounded up, then -1 (negative-coordinate corrections apply)
byte = (xc/2 & 0x7f) + ((zc >> 1) * 0x80) + 0x4000
quad = 1 << ((zc & 1) << 1 | (xc & 1))   ; tested against byte >> 4
```

The `+2` (Z) and round-up / `-1` (X) push the half-tile-centred player (positions are `tile*128 + 64`) onto the **forward** tile, which is how the ~47-unit lookahead lands a full tile ahead.

<a id="the-2-z-bias-is-authored-into-the-wall-bits"></a>

### The `+2` Z bias

The floor sampler `FUN_80019278` indexes the *same bytes* with no bias (`>> 6`, then halved toward zero, so `-64..0` is tile `0`) for the low nibble, while the wall probe applies the bias to the high nibble. So one byte's two nibbles live under two different world-to-cell mappings, and grid **row 0's wall bits are unreachable** for `z >= 0`. In X, `ceil - 1` equals the floor everywhere except exact 64-multiples, where it still reads the column to the west. Capture evidence is under [Engine model](collision-engine-model.md).

`FUN_801D56C4` (PROT 0897, `0x801D56C4..0x801D577C`) is the single-point form of the same sampler - same row / column / high-nibble / quadrant shape - which the wall-slide resolver calls. (`0x801D5718` is that probe's own row-index `sll` at `+0x54`, not an entry.)

<a id="a-wall-that-is-the-only-gate"></a>

### Passages gated by walls alone

Some walk-on records carry no story gate, and the collision grid is what keeps the player off them. Octam station's lift is one. `station` `P2[17]` (tiles `(119..=120, 117)`, up) and `P2[18]` (tile `(120, 86)`, down) have empty C1 and C2 lists. The `.MAP` walls both doorways, and the entry script (`P1[0]` `+0xF1`) opens them with six `4C 72` paints only while `0x1D7` is set. The one record that sets it is the attendant `P1[8]`, who is off the map until `0x1D4` (Dohati's castle).

The platform the lift serves has no other way out on foot, so a ride before `0x1D7` would strand the party behind the upper doorway's wall. A player cannot take it: the footprint stops them short of the band from every side. A test of the centre alone does not hold the line `x = 15232`, where the wall read takes column `118` (open) and the walk-on compare (`x >> 7`) already takes tile `119`. Disc-gated: `engine-shell/tests/station_lift_gate_disc.rs`.

`legaia-engine --no-edge-collision` walks that centre test, and it does let a player ride early: held up and right from the lift room's west edge (`x = 15104`, `z = 14720`), the walk slides onto `P2[17]` in either direction decode, and the ride sets the party down on the upper platform at `(15168, 11072)` with `0x1D7` still clear. The platform's door leads to a room at tiles `(40..=54, 100..=104)`. Flooded on the footprint, that room and the platform join nothing else; flooded on the centre test, the room's walls leak into the rest of the map, so such a player walks out through a seam the footprint closes rather than staying stranded.

## Actor probes (`FUN_801cfc40`)

Before the wall probes, `FUN_801cfe4c` makes three calls to `FUN_801cfc40` with the pairs of the **sibling table `DAT_801f21b4`** (same stride and application; the fourth pair is unread here too). The actor sweep is wider than the wall edge - **64 ahead in the positive directions / 63 in the negative, spread +-32 laterally** - because actors block with a body box:

| `dir` | actor probes `(dx, dz)` |
|---|---|
| `0` Z- | `(-32,+64) (0,+64) (+32,+64)` |
| `1` X- | `(-63,-32) (-63,0) (-63,+32)` |
| `2` Z+ | `(-32,-63) (0,-63) (+32,-63)` |
| `3` X+ | `(+64,-32) (+64,0) (+64,+32)` |

### The three probe tables

The 192 bytes `0x801F21B4..0x801F2274` at the head of the field overlay's data segment (file `0x2399C..0x25000`; 231 sites in PROT 0897 form addresses into that segment) are three tables, each starting at a base some consumer forms:

| Base | File offset | Rows | Content | Formed at |
|---|---|---|---|---|
| `0x801F21B4` | `0x2399C` | 6 | actor-collision probes; rows `4..5` pair a `+64` lead with a `+-32` lateral and have no reader on the locomotion path | `0x801CFE74` (`FUN_801cfe4c`), `0x801D5A70` (`FUN_801d5a68`) |
| `0x801F2214` | `0x239FC` | 4 | leading-edge wall probes | `0x801CFEE8`, `0x801CFFC0`, `0x801D009C` |
| `0x801F2254` | `0x23A3C` | 8 points | interact facing compass, `+-64` | `0x801D0834` |

The last ends at `0x801F2274`, a `lw` / `sw` scalar. The bases are pinned in [`legaia_disc_audit::field_probe_tables`](../../../crates/disc-audit/src/field_probe_tables.rs), each re-derived from its `lui` pairs.

`FUN_801cfc40(actor, scene, dx, dz, ex, ez)` walks the **collision candidate table** `DAT_801c93c8` (count `_DAT_8007b6b8`) and box-tests the probe point against each other actor:

- A **static entity** (`+0x10 & 0x1020000 == 0`) anchors at its live `+0x14` / `+0x18` plus a **collision-footprint offset** from its `.MAP` object record (`actor[+0x60]` indexes the `+0x0000` record table): `off = (rec[+6]*0x80 + rec[+0xE]*0x10, rec[+7]*0x80 + rec[+0xF]*0x10)`. When the actor's `+0x52 & 8` is set (mirrored at spawn from record flag bit `0x8`) it is further corrected by `(-x_off, +z_off)` from record halfwords `+0` / `+4`. It blocks within `+-(0x40+0x10)` = **80 units** per axis (strict).
- A **moving actor** uses its live position with caller extents `+-(0x40 + ex - 0x18)`; the locomotion passes `ex = ez = 0`, so +-40.
- A hit links the pair mutually at `+0x98`, posts `func_0x8003d038(other[+0x50])`, and contributes result bit `1` (`flags & 0x40020000` class) or `4` (static prop). `func_0x8003d038` stores the touched bind-record index into `DAT_80073F1C` unless the per-record `DAT_801C6470` byte is `0x8C`; the motion-VM wait-for-touch opcode at `0x8003882C` consumes and resets it.
- When the actor table is full (`_DAT_8007b6b8 == 0x20`) the whole call delegates to the `FUN_801cf9f4` box-test variant.

The static anchor is live-verified against four catalogued captures (town01 records 315 and 137 - the latter the correction arm - town0c 331, koin3 116): the live actor position equals the placement spawn position and the live-computed centre equals the disc-computed one (`parity/tests/field_prop_colliders_live.rs`).

**The candidate table is rebuilt per frame by `FUN_801cf754`** (`ghidra/scripts/funcs/overlay_0897_door2_801cf754.txt`). It walks the actor list at the scene control block's `+0x0C` (the controller loads `0x8007C354` into `s6` at `0x801D0344`; every `jal 0x801cf754` site takes `lw a1,0xc(v0)`), culls to +-`0x180` of the player, caps at `0x20` entries, and **skips any actor whose `+0x10 & 3 != 0`**. `FUN_801cf9f4` applies the same skip inline (`0x801cfa4c`). Those two bits are the placed-prop collision / touch kill switch, and prop bind scripts author them:

- A **door's touch pass runs `31 00`** (field-VM CFLAG_SET bit 0 on its own `+0x10`) right after its swing-start ops (`2C 07 / 2C 01 / 2B 03`, e.g. `town01` P0[0] offset `0x24`) and before the `2D 08` end-latch spin. A closed door is solid; its collision and touch box drop **as the swing starts**, not at full-open. Props born pass-through carry `31 00` in their spawn prologue.
  Nothing in the door's own record clears the bit again: the record that shuts it is another one, writing the same `+0x10` through the extended prefix (the dispatcher resolves `<id>` into `s5` at `0x801DE8A8`, and `0x32` clears `s5`'s word at `0x801DEDD8`). In `town01` that is `P2[15]` behind every house exit and `P2[6]` as the hunters' return ends: `CC 00 A0 00 05 00` skips the close while the door is shut, then `AB 00 07` plays the clip back and `B2 00 00` makes the door solid.
  The port keeps the door's own writes on its object channel as well as its prop, so the shutting write finds the bit to clear (`World::sync_prop_from_ctx`; disc-gated `engine-shell/tests/rim_elm_opening_issues.rs`).
  Every other route to the object's words keeps the two copies in step the same way. A cross-context write from a spawned record, the system script or a placement's slice carries the bits it moved onto the prop, after the copy has taken the bits the clip tick owns. A door record still running takes the prop's `+0x10` at each slice, so a write from another record between its slices survives.
- Every partition-1 placement is a candidate, talker or not. `FUN_8003A1E4` ORs `0x20000` (plus `0x1000000` for a special model) into each placement actor's `+0x10` at spawn, so it is boxed on the moving arm at its live position, and the table builder's only exemption is `+0x10 & 3`. A script-only placement is solid until its script raises bit 0, and solid again once a script drops it. `rayman`'s plank bridges (`P1[70..=83]`, row 10) run `31 00` while they stand, and the ledge row stays walkable in the base grid; once the collapse flag is up (`0x1EB` east, `0x1FC` west) the same spawn section runs `32 00`, and the fallen planks wall the row off on their own tiles. Raised-height balcony NPCs (`bylon` `P1[39]`, `conc` `P1[57]`) run `31 00` and are walked through.
  Bit 1 is not the script's: it is the visibility cull `FUN_801D79E8` rewrites every actor tick ([motion-vm.md](../motion-vm.md#the-driver-fun_8003bc08)), so an actor outside the region box or the camera's tile window is no candidate however near it stands. Across the library's field captures the engine's bit 0 matches retail's on every placed placement but one mid-load capture, and most retail placements carry bit 1 because they are off-window (`parity/tests/field_npc_state_parity_disc.rs`).
- A **searchable prop's spawn prologue runs `31 1E`** (`+0x10 |= 0x40000000`, e.g. the `town01` cupboard P0[12] offset `0x09`), flipping its contact class to result bit `1`. It still blocks, but the locomotion dispatch never auto-posts bit-1 partners. That one authored op is the whole door-vs-cupboard discriminator: doors open on body contact, cupboards only on the interact button. `31 11` (bit 17, `0x20000`) also selects the bit-1 class and the moving-arm box.

<a id="the-overworld-walk-runs-the-same-probe"></a>

### Overworld walk

The world-map overlay's `FUN_801cfe4c` is instruction-identical to the field overlay's (217 instructions, matching by VA; `ghidra/scripts/funcs/overlay_0897_801cfe4c.txt` and `overlay_world_map_top_801cfe4c.txt`), both tables it indexes are data in overlay 0897, and the world-map-walk `FUN_801d01b0` commits in the same 2-unit increments (`overlay_world_map_walk_801d01b0.txt`).

A higher overworld speed buys more sub-steps per frame, not a longer reach. The three kingdom maps carry real wall data (about 7968 / 2283 / 3837 high-nibble wall sub-cells). See [`world-map.md`](../world-map/walking.md#overworld-collision--walkability).

<a id="there-is-no-second-per-direction-probe"></a>

### Probe count per direction

`FUN_801c1634` is this same function printed at a phantom VA: an `overlay_0897` import based at `0x801C0000`, where `0x801CFE4C - 0x801C1634` is exactly the real base's `0xE818`. No overlay image bases below `0x801CE818`. See [`overlay-va-aliases.md`](../../reference/overlay-va-aliases.md) and [`dump-corpus-integrity.md`](../../tooling/dump-corpus-integrity.md).

## Touch and interact dispatch

Each sub-step the controller also runs the touch / interact dispatch (`0x801d07c0..0x801d08dc`). It is gated off while the player's `+0x10 & 0x80000` engaged flag, scratchpad `_DAT_1f800394 & 0x400`, or the scene control block's touch hold `_DAT_801c6ea4+0x62` is set ([below](timed-warp.md#the-touch-hold)). The controller itself sits behind the player tick's walk gate, so a kind-0 warp in flight or an undrained pad hold `_DAT_8007B6B4` keeps the talk probe off too. The script runner's release leaves that hold at `0x10`: retail's `vozz` Genesis Tree record releases the player at vsync `555` (step `3`, hold `16, 13, 10, 7, 4, 1, 0`), ignores a Cross at `560` and takes one at `570`. The port's probe (`World::tick_field_interaction_probe`) tests the same gate.

- Prop walk-touch is automatic for the static (bit-4) class only. A step whose probe result carries bit `4` posts the event on the spot - `FUN_801d5b5c` on the `+0x98` partner (test at `0x801d0800..0x801d0804`, post at `0x801d0750..0x801d0754`), every contact step, no button.
  The probe runs before each 2-unit sub-step moves, from where that sub-step starts, so a step that ends one unit short of a box has not touched it: the next frame's first sub-step does, and is refused. `mei_house_door_pcsx` (`10-70:UP`) steps into `town01`'s doorway at vsync `12` and engages on `14`.
  The port's walk-touch dispatch (`World::check_field_walk_touch`) runs after the step and takes its leading points from the step's last probe (`FieldLocomotion::walk_probe_from`); probed from where the step ended, it touched a frame early and stood the player short of retail's step. The partner is the last actor any of the step's three probe points hit, so when one point is in a static prop and a later-tested one is in an NPC, the prop's contact is answered by the NPC. A bit-1-class prop (the `31 1E` cupboards) never reaches this arm.
- **Everything else is button-gated.** With no bit `4`, and only when the interact button is **just pressed** (`_DAT_8007b874 & _DAT_800846d0`), it runs one facing-indexed probe: the table `DAT_801f2254` supplies one `(dx, dz)` pair per 45-degree facing sector (`sector = (facing & 0xfff) >> 9`), a single **radius-64 compass point ahead of the player**, box-tested through `FUN_801cf9f4` with extents `0x20`.

| sector (facing) | `(dx, dz)` | probe point `(x+dx, z-dz)` |
|---|---|---|
| 0 (`0` = Z-) | `(0, +64)` | 64 ahead in Z- |
| 2 (`0x400` = X-) | `(-64, 0)` | 64 ahead in X- |
| 4 (`0x800` = Z+) | `(0, -64)` | 64 ahead in Z+ |
| 6 (`0xC00` = X+) | `(+64, 0)` | 64 ahead in X+ |
| odd | `(+-64, +-64)` | diagonals |

`FUN_801cf9f4` walks the **whole actor list**: the box is `0x40 + 0x20 - 0x18` = 72 around a moving-class actor's live position (`flags & 0x01020000`), or `0x50` around a static actor's footprint centre, and the hit is a talk when the actor carries `0x40020000`.

A bit-`1` hit posts the touch event to the player's `+0x98` partner - the **last** actor in list order whose box the point is in, not the actor that produced the bit: every box hit runs `sw t3,0x98(t6)` (`0x801CFB40`), the walk has no early exit, and the caller tests only bit 1 (`0x801D085C..0x801D0860`) before `lw a0,0x98(s2)` / `jal 0x801d5b5c` (`0x801D0868..0x801D086C`). Scene init appends partition-1 actors before placed props (`0x8003B8D4`, then `0x8003B908`; tail append `FUN_80020454`), so a point inside an NPC's box and a static prop's box counts as a talk and is delivered to the prop ([the Juggernaut Room door](../../reference/glitches/field-sequence-breaks.md#juggernauts-room-door)).

The post turns the player toward the partner when it is a plain moving-class actor (`flags & 0x20010 == 0x20000`; `func_0x80019b28` arctan-LUT angle into player `+0x26`), and raises the field-control interact flag `_DAT_801c6ea4+0x60 = 1`. This probe is the whole talk trigger - no field-VM opcode opens a conversation (op `0x3E` with `op0 < 100` is the scripted-battle install; see [`script-vm/opcodes-yield-state.md`](../script-vm/opcodes-yield-state.md#0x3e-scripted-battle-op0--100)).

The probe compares the player's position against each actor's `+0x14` / `+0x18` directly, so **the runtime actor frame is the MAN placement frame**. `FUN_8003A1E4` spawns each partition-1 placement at `world = tile*128 + 0x40` (the placement's [`world_x`](../../formats/encounter.md)) and `FUN_80024C88` writes it straight into `actor[+0x14/+0x16/+0x18]` with no anchor subtraction. A patrolling NPC reads at a different tile than its placement, but the frame is identical.

**`FUN_801d5b5c`, the touch event post**, marks the engagement:

- player `flags |= 0x80000` (the bit that suppresses the controller);
- touched actor `flags |= 0x100`, its touch counter `+0x2a += 1`, the field-control event counter `_DAT_801c6ea4+0xA += 1`;
- the actor's facing `+0x26` saved into `+0x5A`;
- `FUN_8003c9ac`, which sweeps the scene actor list and copies byte `0` of each moving-class actor's `0x801C6470` record (its standing move) into the requested-move pair `+0x5C` / `+0x88`. That is a clip request, not a hold: nothing counts down and the motion VM keeps running ([`motion-vm.md`](../motion-vm.md#the-motion-pause-kick)).

<a id="the-snap-toward-the-player-is-the-dialog-sms-at-the-line"></a>

### When the speaker turns

The touch post only saves `+0x26`. The talker turns when its record lands on a text byte: `FUN_80039B7C` tests `sltiu v0,a2,0x20` at `0x80039F38` and, for a moving-class actor (`flags & 0x420000 == 0x20000`), stores the bearing `FUN_80019B28(player, self)` into `+0x26` at `0x80039F80`.

A record that runs ops before its first line turns its speaker only then: `casino`'s ticket-counter talk turns the clerk beside the speaker for 21 vsyncs first, and the speaker snaps on the frame its box opens. The touch's own turn of the player is onto the `+0x98` partner, which for a talk proxy is the proxy, not the speaker its talk runs. Port: `World::save_talk_facing` at the touch, `World::snap_talker_to_player` where the inline runner opens a line, `World::field_interact_probe_hit` for the partner.

<a id="a-leg-on-a-placement-spawned-before-the-talker-starts-a-frame-later"></a>

### Spawn order and turn timing

The target's own actor tick runs the walk kernel (`FUN_8003BC08`), and the actor walk `FUN_8002519C` ticks placements in spawn order, so a talk that turns an earlier placement has already passed it this frame: the first step is the next frame's, and the leg's landing comes ahead of the talker's SM, so an op waiting on it runs on the landing frame. Port: `World::passed_by_talker`.

The **teardown** is the dialog SM's exit path (`FUN_80039b7c`): it restores `+0x26` from the `+0x5A` save (moving-class partners), subtracts the actor's `+0x2A` out of the global `+0xA`, and when the global reaches zero clears the player's `0x80000` flag and `ctrl+0x60`. Overlapping touches therefore keep locomotion suppressed until every one is dismissed. Decode `FUN_801d5b5c` from a live overlay image; the static `overlay_0897` copy is garbled in this region.

<a id="contact-resumes-the-script-it-does-not-run-the-scripts-last-instruction"></a>

<a id="contact-resumes-the-script-it-does-not-run-the-scripts-last-instruction"></a>

### Contact and script resumption

`FUN_801d5b5c` resumes the touched actor's parked script from where it stopped. A `koin1` casino cabinet's script is a coin compare into a confirm dialogue, and only the taken arm reaches its `0x3E` minigame warp - brushing a slot machine costs nothing and opens nothing. A port that applies a script's structurally-decoded terminal effect on contact skips both gates.
