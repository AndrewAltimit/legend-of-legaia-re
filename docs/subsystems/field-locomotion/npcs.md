# Field locomotion: NPC facing and glide speed

Part of [field locomotion](../field-locomotion.md): how NPCs face on spawn and while live, and how fast they glide.

## NPC initial facing

The placement record carries **no facing byte**: its 4-byte header is `[model, anim, tile_x, tile_z]`. A never-walked NPC's heading comes from a **spawn-time prologue pre-run**. The placement installer `FUN_8003A1E4` ends by executing the record's leading field-VM ops one at a time through `FUN_801DE840` when the first opcode is the `0x24` / `0x25` spawn-prologue marker, stopping at a `0x21` terminator or any below-`0x20` byte (body `0x8003A474..0x8003A4F8`; `ghidra/scripts/funcs/8003a1e4.txt`).

Two prologue ops write `+0x26` from the 8-direction LUT at SCUS `0x80073F04` (entry `i` = `i * 0x200`; 16 addressable slots, only `0..=7` are directions):

- `0x4C 0x51` (nibble-5 sub-1, the NPC move-to-tile op): writes `+0x14` / `+0x18` from the tile bytes **and** `+0x26 = table[b3 & 0xF]` (`overlay_0897_801de840.txt`, case 5 sub 1). Operand byte +3 is `[bit 7 = special-model flag | low nibble = facing index]` and is read nowhere else, so the op carries no speed operand. Byte +4 is the move-anim id written to `+0x5C`; the trailing `FUN_801D81E0` is an active-list relink via `FUN_800204A4` / `FUN_80020454`.
- `0x38` CAM_CFG **simple path** (`op1 & 0x7F == 0`): `+0x26 = table[op0 & 0xF]`.

Town prologues route the facing leg through a story-flag `0x7x`-TEST branch chain (jump when the flag is **set**), so the fall-through branch is the fresh-game state.

### Port

`World::pre_run_field_channel_prologues` (the `FUN_8003A1E4` port) executes every `0x24` / `0x25` prologue against live flags with retail's stop tests (an executed `0x21`, an unmoved PC, a sub-`0x20` byte) and takes the heading from the `4C 51` / `38` / `4C 48` ops on the arm the flags select. `dolk2`'s King Drake turns to index 4 only while `0x178` is clear, and `dolk` `P1[22]` turns on a `38` that follows a `41` glide.

A prologue that names a clip also starts it. Ops `22` and `4C 51` call the clip consumer `FUN_800204F8` themselves (`0x801DEAB4`, `0x801E1A98`), which binds the clip and advances it by one step, at the frame step the departing scene left. The villager is therefore one step into his idle before the first field frame, which takes the second. The port binds after the pre-run, so `World::note_prologue_seat_step` keeps the step for the bind.

For a record that pre-run does not execute, the heading is a static decode of the fall-through leg ([`man_field_scripts::placement_initial_facing`](../../../crates/engine-field/src/man_field_scripts/npc_motion.rs), converted by `facing_index_to_engine_heading`, seeded into `World::npcs.headings` by `World::seed_field_npc_facings`); a later walk overwrites the slot as retail's does. Disc-gated `field_npc_initial_facing_disc.rs`: town01's side-by-side villagers at tiles `(29,22)` / `(30,22)` derive LUT indices 6 (X+) and 2 (X-) and face each other.

## NPC dynamic facing

Who may overwrite a heading after spawn, and whether the turn is instant. The opcode-level arithmetic is in [motion-vm.md](../motion-vm.md#how-an-actors-facing-changes).

### Snap or ramp

Which one you get is a property of the bytecode:

- **Walking snaps.** Every walk kernel writes the heading from the compass LUT at `0x80073F04` - the `0x47` tail in `FUN_8003774C` and the directional / wander steps in `FUN_80038158`. Retail has no walk-turn interpolation. The write lands **once per leg**: a frame-exact trace of the Mei dinner walk-on shows each leg (straight and diagonal alike) holding a single heading for its whole run, so the engine writes at the leg's first moving frame and on a step-direction change only.
- **Scripted turns ramp.** The four rotate ops (`0x38` / `0x4C` in `FUN_8003774C`, `0x04` / `0x0D` in `FUN_80038158`) interpolate over a frame budget the op carries, stepping `arc * speed / frames_remaining` off the *live* heading and snapping to the exact target on the terminal frame. The ramp is linear at `arc / budget`; per-op turn rates are disc data (the traced corpus spans ~16 units/frame slow turns through the ambient 32 / 64 / 128 ladder up to ~85 units/frame story beats), never an engine constant.

Only the **arc** is normalised into `0..0xFFF`. The heading write-back is raw 16-bit wrapping: a wrap-crossing ramp holds out-of-range values mid-turn (`0xFFxx` on a decreasing turn through zero; the `0x0D` tween pre-unwraps past `0x1000`) and only the terminal snap lands in range. The direction is picked once (shortest arc or operand-forced).

The `0x38` / `0x04` endpoints are always compass entries; the `0x4C` endpoint is the live arctan bearing - the interact face-the-player write is a single instant bearing write with a non-compass endpoint (`1024 -> 1075` measured), and no walk snap re-quantises it. Frame-level oracle: `crates/engine-core/tests/recomp_facing_trace.rs` (gated on `LEGAIA_RECOMP_TRACE_DIR`), raw-value exact.

<a id="which-writer-wins"></a>

### Order of heading writers

Retail resolves conflicts by **execution order inside the per-actor tick** `FUN_8003BC08`: the last writer of the frame is the facing that draws. The whole block is gated on the global freeze bit `_DAT_1F800394 & 0x400`.

| order | routine | gate | what it may write |
|---|---|---|---|
| 1 | `FUN_80039B7C` | `+0x10 & 0x100` and `+0x90 != 0` | the dialog / interaction SM, including the facing restore from `+0x5A` on interaction end |
| 2 | `FUN_8003774C` | `+0x10 & 0x400` | scripted yield legs: walk snap (`0x47`), rotate ramps (`0x38` / `0x4C`) |
| 3 | `FUN_80038158` | `*(s16 *)(_DAT_801C6EA4 + 8) == 0`, `+0x80 != 0`, `!(+0x10 & 8)` | ambient tail-section-1 motion: wander snaps, facing ramps (`0x04` / `0x0D`) |
| 4 | move-table consumer | `+0x5C > 0` or `+0x10 & 0x1000` | animation only |

A walk-on record's first slice runs ahead of every placement's driver on the frame its tile spawns it: the compare runs in the player's node (`FUN_801D1EC4` from the settle) and the record's context node sits in list `_DAT_8007C34C`, ahead of the placements' `_DAT_8007C354` in the walk `FUN_8002519C`. A slice that raises the system lock or engages the player stands every stream on that frame, so a villager mid-turn stops a step short of where its ramp was headed.
The port's compare runs behind the world tick, so on a spawning crossing (`World::walk_on_spawn_due`) the streams wait for the scene host's dispatch and run behind it. On the cutscene films (`rayman` `P2[14]`, `town0b` `P2[19]` / `P2[28]`, `town0e` `P2[6]`, `conc2` `P2[9]` / `P2[11..13]` / `P2[19]`) every placement holds retail's heading through the beat. Grade `disassembly` + `capture`.

An actor running both a scripted leg and an ambient stream in one frame faces wherever the **ambient** stream put it. Stage 3's gate word `*(s16 *)(_DAT_801C6EA4 + 8)` is a bracket guard, not a pause: the scene-init bind sweep `FUN_8003AEB0` and the field VM's script-context spawn calls set it around one call and clear it after ([motion-vm.md](../motion-vm.md#the-driver-fun_8003bc08)). Outside this tick, the spawn-prologue pre-run writes the heading once at scene load, and the player's is set by `FUN_801D01B0` straight from the remapped pad, a snap.

<a id="0x16-is-the-actors-y-and-no-consumer-reads-it-as-a-tilt"></a>

### Field `+0x16`

The actor tick's first block ramps `+0x16` from `FUN_80019278`, the floor sampler. It is a ground-follow smoother, not an angle ramp:

- skipped entirely when `+0x5C < 0` or `+0x10 & 2`;
- forced to `-actor[+0x8E]` when `+0x10 & 0x20000000`;
- **snapped** to the sampled value when `+0x10 & 0x2000` is clear;
- otherwise **ramped** toward it, clamped to `+-6 * _DAT_1F800393` per frame.

Not a tilt, by two byte sweeps:

- **Nothing angle-masks it.** A PSX angle is used by masking it `& 0xFFF` and indexing the sine / cosine tables. Of every load at displacement `0x16` with a base other than `sp`, the field overlay has **77** and masks none; `SCUS_942.54` has **44** and masks four, all of them re-bases behind a materialised `base + 0x80` (`0x80021E3C` `addiu s6,s5,0x80` in `FUN_80021DF4`, `0x80023088` `addiu s1,s2,0x80` in the move VM `FUN_80023070`), so they read `actor[+0x96]`, the tween-scale angle op `0x03` rotates ([`move-vm.md`](../move-vm.md#0x03---world_rotate_add-size-2)). The same sweep at displacement `0x26`, the real yaw, masks 10 of 42 in SCUS and 1 of 31 in the field overlay - the positive control.
- Every actor-shaped access groups it with the position pair. In the field overlay 34 accesses sit on an actor-shaped base, and all 34 co-access `+0x14` and `+0x18` within +-20 instructions. Two copy the triple as raw bytes (`0x801D2498` / `0x801D2670`: `swl 0x17` + `swr 0x14`, then `swl 0x1b` + `swr 0x18`, an unaligned copy of `+0x14..+0x1B`), and the same routines read `+0x24`, `+0x26` and `+0x28` separately.

The engine ports `+0x16` as the actor's Y, which the settle, the [ledge classifier](settle-hop.md#fun_801d1878---probe-and-post) and the tile-placement op `FUN_801d03a4` all need. The reference table agrees ([`functions/game-modes.md`](../../reference/functions/game-modes.md#8003bc08-ground-follow)).

### Live corroboration

A cold-boot `town01` sample off the static recompilation reads every field actor's `+0x26` per frame. Every *settled* heading on an on-field actor is a multiple of `0x200`, and all eight compass points appear; the only non-compass settled values belong to actors parked on the `(0x7F, 0x7F)` sentinel tile (world `16320, 16320`). The Mei dinner walk-on capture adds the dynamic half: mid-ramp headings are arbitrary (including raw values outside `0..0xFFF`), every ramp terminates on an exact compass snap, and every walk leg holds the one heading its step direction implies.

## NPC glide speed

An NPC's per-frame glide is not the player's `+0x72` walk step: `FUN_8003774C` never reads `+0x72`. Both walk kernels encode the base step **in the walk op's own operands**, on the shared ladder `numerator >> (2 + bits)` units per frame (base steps 32 / 16 / 8 / 4 / 2 / 1 for `bits` 0..5 at numerator `0x80`, floored at 1):

- **Field-VM yield ops** (`FUN_8003774C`, scripted glide legs): per-frame magnitude `_DAT_1f800393 * numerator / (4 << bits)`. `bits = (op0>>5 & 4)|(op1>>6)` for the axis-glide ops `0x37` / `0x41`; `b2 & 7` (high nibble = approach-mode selector) for the walk-to-tile op `0x47`. The numerator is `0x80` for `0x37` / `0x47` but **`0x40` for `0x41`** - half speed, the `li a1,0x40` / `li a1,0x80` split at `0x80037908`.
- **Tail-section-1 motion streams** (`FUN_80038158`, the ambient town-NPC wander; [motion-vm.md](../motion-vm.md#the-second-motion-vm---fun_80038158)): the directional steps `0x03` / `0x19` / `0x20` carry `bits` in operand byte 1's low nibble; the home-relative step `0x06` and the AABB wander `0x18` scatter a 4-bit selector over their four operand bytes' high bits (`(b1&0x80)>>4 | (b2&0x80)>>5 | (b3&0x80)>>6 | b4>>7`). All step `0x80 >> (2 + bits)`.

There is no synthesised motion bytecode for the yield ops: `0x37` / `0x41` / `0x47` are the field VM's own yield-class opcodes. The dispatcher parks the op's instruction pointer at actor `+0x94` (progress cursor `+0x54`, HALT flag `0x400`) and `FUN_8003774C` interprets the record bytes in place each frame, with the same `0x80` extended-target convention as the field VM ([script-vm.md](../script-vm.md)).

### Port

[`man_field_scripts::placement_glide_speed`](../../../crates/engine-field/src/man_field_scripts/npc_motion.rs) decodes each placement's speed from those operands. It tries the placement's bound tail-section-1 stream first (`placement_wander_step`; binding id = `N0 + placement_index`, default variant first), then the record's own pre-text yield ops (`placement_yield_step`, own-context only, with park-sentinel / locality filters on a `0x47`'s target).

The selector maps through [`World::field_npc_walk_step_speed`](../../../crates/engine-core/src/world/config.rs) into `World::npcs.glide_speeds`, and `World::start_field_npc_motion` writes it into the leg's motion-VM `speed`. Disc-gated `field_npc_glide_speed_disc.rs` pins town01's wandering villagers to their `0x18`-decoded steps (binding `0x30` = slot 12, `bits` 3 = step 4) and the plaza nudge NPCs to their `0x41`-decoded step 16.

Two fallbacks have no retail speed semantics: a placement with no walk-kernel op in either carrier reads the first local `4C 51` leg's facing nibble as a step selector (`facing_nibble_glide_speed`, a stable per-NPC variation), and a placement with no decodable motion leg at all (and the actor-VM sprite glide) takes `FIELD_NPC_MOTION_SPEED` (base step 8).
