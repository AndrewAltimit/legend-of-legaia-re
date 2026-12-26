# Field locomotion: vertical settle and the ledge hop

Part of [field locomotion](../field-locomotion.md): the step-delta globals, settle and trigger, the hop probe, the scripted hop arc and their port.

The walk controller only writes X and Z. Height, and the step up onto a ledge, belong to a **second per-frame controller**, `FUN_801d1ba0`, which runs after the walk commits and reads what the walk left behind.

## The step-delta globals

`FUN_801d01b0` records the last **committed** sub-step direction into `0x8007BDE0` (X) and `0x8007BDE4` (Z) alongside each 2-unit position write. `0x801d0550` clears the pair before the direction decode; `0x801d07bc` and its per-axis siblings write `+-8`. The magnitude is a **probe scale, not a distance**: nothing moves 8 units, the value exists so the hop probe can derive its sample points. A wall-blocked axis records `0`, which keeps a hop from being attempted along an axis the walk never moved on.

## `FUN_801d1ba0` - settle, then trigger

The routine runs `0x801D1BA0..0x801D1EC0`.

```mermaid
flowchart TD
    A["FUN_801D1BA0"] --> B{"locked, 0x400 lock,<br/>or +0x9E not 0x10?"}
    B -- yes --> N["no-hop arm 0x801D1CC8:<br/>+0x9E 0 becomes 0x10,<br/>glide only if +0x9E is 0x10"]
    B -- no --> GL["glide +0x16 toward floor,<br/>clamped to 12 units per vsync"]
    GL --> HG{"warp timer idle, pad hold 0,<br/>step delta non-zero?"}
    HG -- yes --> P["FUN_801D1878 probe"]
    P -- "ledge" --> HOP["FUN_801D2404 start hop"]
    P -- "flat or walled" --> TAIL
    HG -- no --> TAIL
    N --> TAIL["tail: FUN_801D1EC4 tile triggers,<br/>clip pick, FUN_800204F8 bind"]
```

<a id="its-gates-decide-the-hop-not-the-glide"></a>

### Gates on the hop

The movement-disabled flag `+0x10 & 0x80000` or scratchpad `_DAT_1F800394 & 0x400` (`0x801d1bb4..0x801d1bd8`) sends it to the no-hop arm at `0x801D1CC8`; so does a `+0x9e` other than the grounded `0x10`. That arm promotes a `+0x9e` of `0` to `0x10` (`0x801D1CE8`) and still glides whenever `+0x9e` is `0x10`; any other `+0x9e` (mid-hop, scripted motion) skips the glide too.

**The glide** moves `+0x16` toward the floor beneath the actor at `delta_scalar * 12` units per frame, halved for the `+0x10 & 0x2000` slow-fall class. The step is clamped to that rate, so a tall drop takes several frames. An actor carrying `+0x10 & 0x20000000` takes `-(+0x8E)` instead of the sample, in both arms.

The glide (`0x801D1C30..0x801D1C68`: `jal 0x80019278`, `subu a0, v0, v1`, two `slt` clamps against `+-rate`, `sh v0, 0x16(s1)`) stores into `+0x16` before the `jal 0x801d1878` at `0x801D1CB0` reads it back. So when the classifier runs, `+0x16` is the actor's **footing**, and the rise it measures is the local step ahead. Both wall-press captures park the player on `town0c`'s `-192` floor and read `player + 0x16 == -192`.

**The hop** is considered only on the grounded, unlocked path, when `_DAT_8007B6B0 <= 0` (the kind-0 warp timer), `_DAT_8007B6B4 == 0` (the post-warp pad hold) and the step delta is non-zero (`0x801D1C6C..0x801D1CA8`).

### The tail

Every frame that did not start a hop, with `+0x9e <= 0x10`, ends in the animation tail - the locked arm included, so it runs through a hop: `jal 0x801D1EC4`, then the [clip pick](clip-base-settle.md) into `+0x5C` from `_DAT_8007BDD8`, `_DAT_8007B8F8 * 7` and `_DAT_8007B6AC`, and `FUN_800204F8` (`0x801D1D80..0x801D1EAC`).

The bind call is skipped when scratchpad `0x1F800394 & 0x400` is set or the picked clip is `0`. The arithmetic is byte-for-byte the unreferenced field-overlay helper `FUN_801E58A8` (`legaia_engine_field::pooled_actor_seed::actor_clip_pick`) plus the two bind gates; the override arm clears the party-bank bit around the bind and restores it after.

## `FUN_801d1878` - probe and post

It scales the step delta by 4 (`s1 = dx << 2`) and tests two forward points against the collision grid:

| Point | Offset from the actor | Body |
|---|---|---|
| near | `pos + 2 * delta * 4` (64 units, one sub-cell) | `0x801d18b0..0x801d1984` |
| far | `pos + 3 * delta * 4` (96 units) | `0x801d198c..0x801d1a5c` |

**Both must be clear**; a wall at either returns `0`. The wall test is `FUN_801cfe4c`'s sampler inlined instruction for instruction (same biases, row index, quadrant selector and high-nibble read).

Both clear, it samples the floor one delta ahead: the actor is temporarily moved to `(x + s1, z + s0)`, `FUN_80019278` is called, and the position is restored, with the sample stashed in the half-word `0x8007BDE2` between the two step-delta globals (`0x801d1ac4..0x801d1b04`). Then it classifies the rise:

| `floor_ahead - +0x16` | Apex passed as `a1` | Meaning |
|---|---|---|
| `>= +0x61` | `0x10` | drop - the floor ahead is *lower* |
| `< -0x60` | `0x18` | step up - the floor ahead is *higher* |
| otherwise | - | flat ground; no hop |

**World Y grows downward**, so a numerically larger floor ahead sits further down; the `>= +0x61` arm is the drop and gets the shorter apex. The class byte **is** the apex height, passed straight into `FUN_801d2404`'s `a1`.

The landing triple (`x + 3 * s1`, sampled height, `z + 3 * s0`) plus the class goes to `FUN_801d2404`, and `FUN_801d1878` returns `1`. The landing *height* is the sample taken 32 units ahead while the landing *position* is 96 ahead - retail does not re-sample at the far point.

<a id="the-two-wall-probes-do-not-by-themselves-stop-a-hop-into-a-wall"></a>

### Wall probes before a hop

They refuse only once a probe crosses into the wall's sub-cell. At `rimelm_wall_press_left` the wall occupies sub-cell column `27`, the walk rests the player at `1838`, and both forward probes still read the open column `28` from anywhere at `1892` or beyond.

What refuses the hop on those approach frames is the height band: the floor ahead is the floor underfoot, so the rise is `0`. The wall probes catch the other case, a ledge whose landing is walled off. Since **the arc runs no collision**, one frame that passes both gates in error puts the player inside the wall.

## The scripted hop-arc controller

A hop is the setup `FUN_801d2404` plus two per-frame ticks on two helper actors. It is a single-instance arc controller with its own cursor pair (`actor+0x9c` / `actor+0x9e`), separate from the prop system's `+0x68` / `+0x6A` clip cursor. It works on the field-scene control block at `0x8007c348` (cleared by `FUN_801d6704`, which memsets `0x7b0c` bytes through `func_0x8001a8b0`): `+0x1c` is `_DAT_8007c364`, the player pointer ([`script-vm.md`](../script-vm.md)), and `+0x4` is the pool handle the spawn allocator takes.

```mermaid
stateDiagram-v2
    [*] --> Setup
    Setup --> Flight: cursor 0 then clip base 6 and SFX 0x2A
    Flight --> Recovery: cursor crosses 0x10 then clip base 7
    Recovery --> [*]: cursor reaches 0x16 then clip base 1 and SFX 0x29
    note right of Setup
        FUN_801D2404 spawns both helpers
        and raises the movement lock
    end note
    note right of Flight
        arc helper moves the player along the curve
        and seats it exactly on the landing
    end note
    note right of Recovery
        six frames, then the lock is released
    end note
```

**`FUN_801d2404` - arc setup** (122 instructions, file `+0x3BEC`). The image holds exactly one `jal 0x801D2404`, at `0x801D1B70` inside `FUN_801d1878`. `a0` points at the three-half-word landing triple built at `sp+0x18`, `a1` is the apex (`0x10` drop, `0x18` step up) and `a2` is the clip length in frames (always `0x10`).

1. If the player pointer is null, return.
2. Spawn the **arc helper** from pool allocator `func_0x80020de0` with template `0x801f227c`. Copy the player's 8-byte transform (`+0x14..+0x1b`) into it as start point `P0`; store the landing triple into `+0x24` / `+0x26` / `+0x28` as end point `P2`.
3. Write the three midpoints to `+0x3c` / `+0x3e` / `+0x40`, then **overwrite the Y one** with the quadratic Bezier control point `C = mid + 2 * (min(P0y, P2y) - a1 - mid)`. At `t = 0.5` the curve gives `(P0y + 2C + P2y) / 4 = min(P0y, P2y) - a1` exactly, so the hop peaks `a1` units above whichever endpoint is higher.
4. Seed the clip: `+0x9c = 0`, step `+0x9e = (a2 <= 0) ? 0x1000 : 0x1000 / a2`.
5. Spawn the **paired helper** from template `0x801f2294` (`+0x9e = a2`, `+0x9c = 0`) and raise the player's lock `+0x10 |= 0x80000`. If this spawn fails, the arc helper gets the tear-down bit `8` in its `+0x10` and the hop is abandoned.

An actor template is six words and word `2` is its tick pointer ([`runtime-libs.md`](../../reference/functions/runtime-libs.md#static-actor-templates)), which settles which routine ticks which helper:

| Template | File offset | Tick |
|---|---|---|
| `0x801F227C` - arc helper | `0x23A64` | `FUN_801d5c08` |
| `0x801F2294` - paired helper | `0x23A7C` | `FUN_801d2298` |
| `0x801F22AC` - emitter | `0x23A94` | `FUN_801d5d60` |

Both ticks are template words invoked by the actor-list walk; neither has a caller. (`0x801F5748` is not their driver: it lies `0x1F30` past PROT 0897's own `0x25000` bytes, and the bytes there are PROT 0898's `FUN_801D0748`.)

**`FUN_801d5c08` - the arc tick** (86 instructions, file `0x73F0`). It bails when the parent (`+0x90`, the player) already carries the pool tear-down bit `+0x10 & 8`. Otherwise:

1. `+0x9c += (s16)(+0x9e) * DAT_1f800393`, stored back with `sh`. The scalar **multiplies** here where the phase tick adds it, which keeps the two in step at any cadence.
2. While `(s16)+0x9c < 0x1000`, it evaluates the Bezier at the cursor (control point `+0x3c`, start `+0x14`, end `+0x24`) through the shared fixed-point evaluator `FUN_801e45bc` (file `0x15DA4`) and copies the result into the **parent's** `+0x14..+0x1b`.
3. At `0x1000` or past it, `+0x9c` is clamped, the end point is copied into the parent verbatim (the landing is exact by construction), and the helper sets its own tear-down bit. A non-player parent additionally gets `-P2y` written to its `+0x8e`.

`FUN_801e45bc` splits each basis coefficient into integer and fractional halves (`sra 12` / `andi 0xfff`) so the accumulator fits 32 bits, folds the fractional sum down by `sra 12` and shifts once more: `floor(numerator / 0x1000^2)`. Floor, not truncate, matters because world Y is routinely negative. The same evaluator is a **linear blend** for a caller that seeds the control point with the plain midpoint - the move VM's [ext sub-ops `0x0E` / `0x12`](../move-vm-overlay-ext.md) and the [cutscene position tween](../cutscene.md) use it that way. The hop's one overwritten Y midpoint is the whole difference between a slide and an arc.

**`FUN_801d2298` - the phase tick**, called with the paired helper in `a0`. It writes no position. Each frame it re-transforms the player actor (`func_0x801db510` then `func_0x801daa50`) and steps a small state on the cursor `+0x9c` against the extent `+0x9e`, all through `*(0x8007c348 + 0x1c)`:

| Phase | Condition | Effect |
|---|---|---|
| start | `+0x9c == 0` | set bit `8` of player `+0x62`, OR `0x200000` into `+0x10`, clip base `0x8007bdd8 = 6`, SFX `0x2a` |
| advance | every frame | `+0x9c += DAT_1f800393`, **unclamped** |
| mid | `+0x9c` crosses `+0x9e` this frame | clear `0x200000`, set bit `8` of `+0x62`, clip base `= 7` |
| end | `+0x9c >= +0x9e + 6` | clear bit `8` of `+0x62`, clear `0x80000` (release the lock), clip base `= 1`, SFX `0x29`, set bit `8` of helper `+0x10` (tear-down) |

The cursor store sits in a branch delay slot (`sh a0, 0x9c(s0)` at `0x801D233C`) and no arm clamps it; a saturated cursor could never reach `+0x9e + 6` and the hop would hold the lock forever. A hop is 16 frames of arc plus six of recovery, with the player unable to steer throughout.

<a id="two-more-entries-share-the-arithmetic"></a>

### Related entries

`FUN_801d5780` is the four-argument standalone form (start point from the `a0` actor, no paired helper, no lock). `FUN_801d25ec` inlines that body and chains an **emitter** record from template `0x801F22AC` carrying the caller's encounter-record pointer at `+0x94`, asset pointer at `+0x74`, class byte at `+0x5C`, the raw frame count at `+0x9E` and an `owner == player` flag at `+0x50`; if that allocation fails it sets tear-down bit `8` on the arc helper and abandons the spawn.

<a id="fun_801d5780-is-dead-code-in-the-retail-image"></a>

### `FUN_801d5780`

It has no reference of any form - `jal`, `j` or literal word - in `SCUS_942.54`, any base-mapped overlay image, or any extracted PROT entry, and none of the three templates names it. `FUN_801d2404` and `FUN_801d25ec` are each found by `jal` and `FUN_801d2298` as a table word at `0x801F229C`, which makes the zero a real one.

The bytes are a complete routine (file `0x6F68`, opening `addiu sp, sp, -0x28`, null-`a0` bail at `0x801D57A4`). Do not use `ghidra/scripts/funcs/801d5780.txt` to check: it is a wrong-image import resolving `entry=801d56fc`, and the VA is a different function's entry in the cutscene images.

## Engine port of the settle and hop

`World::step_field_vertical` (`FUN_801d1ba0`) runs in the field frame tick after `step_field_locomotion`. The movement lock, an input-owning dialogue and the warp pair withhold the hop but not the glide; the tail is `World::field_settle_clip_tail`, which also runs through a hop in flight. It calls `World::try_field_ledge_hop` (`FUN_801d1878`), which starts the hop through `World::start_field_ledge_hop` (`FUN_801d2404`). The step-delta pair is `World::locomotion.step_delta`.

<a id="retail-does-not-test-the-landing"></a>

On a kingdom overworld `World::tick_world_map` runs the same settle after its own walk, once a game pass and whether or not the player is engaged. A door's crossing is tested on the pass too, behind the player's tick, so the pass that takes the door still eases the camera onto him, and he goes on gliding to the door tile's floor under the exit fade. The door films of `map01`, `map02` and `map03` match retail's height and focus on those frames, apart from `map03`'s boat tile, where retail runs a ride and the port a scene change. The port posts no ledge hop off the overworld's walk.

### Landing test

`FUN_801d1878` checks the wall bits at `2s` and `3s` and clears the same two points through the actor sweep `FUN_801cfc40`; `FUN_801d2404` builds the arc and `FUN_801d5c08` writes the Bezier (`jal 0x801e45bc`) into the player's `+0x14..+0x18` with no other call. So a hop whose landing sub-cell is open but walled in can set the player where the leading-edge probes refuse all four directions, and with no committed step the classifier never runs again. A diagonal step-up hop in `jouind` lands at `(2880, 2886)`, the corner of a raised 4 x 3 sub-cell pocket, exactly so. The port's `WorldToggles::hop_landing_guard` (an enhancement, on by default, off under `pin_retail`) refuses such a hop; with it off the hop flies as retail's does.

The arc family lives in [`legaia_engine_vm::field_ledge_hop_arc`](../../../crates/engine-vm/src/field_ledge_hop_arc.rs): `build_hop_arc` (setup), `advance_hop_arc` with `bezier_at` (arc tick), `advance_hop_session` (phase tick, returning the frame's writes). `engine-core` has no actor pool, so both clips live on the `World::locomotion.ledge_hop` session and `step_field_vertical` advances them through `World::tick_field_ledge_hop` before anything else. A started session is a committed clip: releasing the pad does not cancel it, and the record is reaped the tick after it finishes, which leaves the landing frame's cue readable.

Deliberate differences:

- The glide is the hosts' height law, not a bare `World`'s. Both play hosts raise `World::locomotion.vertical_settle` beside `World::locomotion.follow_terrain_height`, and the glide then owns the footing: the committed-step snap stands aside. With the snap alone Y lands on the floor sample at each committed step; with neither set Y is untouched, which is what the locomotion oracles pin. The hop classifier therefore cannot read `World::world_y` as retail's `+0x16` unconditionally. `World::field_actor_footing` supplies the baseline: `world_y` when either height controller runs, and the floor sampled under the actor otherwise (the value retail's glide converges to).
- A carried player glides too. The walk kernel `FUN_8003774C` stores `+0x14` and `+0x18` and never `+0x16` (grade: disassembly), so a player a script walks (op `0x47`'s walk-to-tile, the `0x37` / `0x41` compass legs) climbs by the settle, which runs under the movement lock. `tower_field_walk`'s film reads it: a carried stair step goes `-32, -8, 0` a pass on both sides (grade: capture). The port's walker legs leave Y to the glide when it runs (`World::snap_player_y_unless_settling`). Op `0x23`'s seat is different: it samples the floor itself (`jal 0x80019278`, `sh v0, 0x16(s5)` at `0x801DEC60`) unless the actor carries `0x20000000` or neither `0x20200` nor `0x8007B6A8` is set; the port snaps there on every seat.
- The two forward points are cleared with `World::field_actor_point_blocked`, the single-point shape of the sweep the classifier calls (`0x801D1A8C` / `0x801D1AB0`), not the walk controller's three-point footprint.

Coverage: `engine-core/tests/field_ledge_hop_wired.rs` (the whole flight on a synthetic grid: take-off, peak above both endpoints, exact landing, lock release, reap); `field_ledge_hop_footing.rs` (what the rise is measured from - flat non-zero ground classifies nothing, an authored step does, and a wall press on a non-zero-tier floor starts no hop); disc-gated `field_ledge_hop_disc.rs` (an authored ledge in a real scene's `.MAP`).

Authored ledges are common - retail's predicate finds candidates in most field scenes, Rim Elm included. The full-scene wall-press legs in `parity/tests/field_collision_discriminator.rs` also catch a misclassifying hop, as a 42-unit overshoot into the wall.
