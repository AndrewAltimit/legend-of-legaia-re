# The porting method: worked examples

Four examples from this project. The first follows one small routine through the
whole method: the instructions, the Rust written from them, the test that runs
the original beside the port, and the two defects that it led to. The other
three are defects that left the game playable, each found in a different way: by
a film, by a player and by an audit.

The [site
page](https://andrewaltimit.github.io/legend-of-legaia-re/tooling/porting-by-reimplementation-example.html)
covers the same material with diagrams.

## Porting one routine

`FUN_80019B28` in `SCUS_942.54` computes a 12-bit bearing: given two points on
the ground plane it returns a heading, `0x000` towards `+Z` and `0x400` towards
`+X`. Battle code calls it whenever an actor turns to face another (a strike's
approach, a cast's caster turn), and so do the move VM and the field facings. It
is a leaf of 138 instructions with no stack frame ([battle action
helpers](subsystems/battle-action-helpers.md)).

| Stage | Retail, from the disassembly | Rust, `bearing12` |
|---|---|---|
| Displacement | `subu a2,a2,a0` and `subu a3,a3,a1`, in 32 bits | The two distances as `i32` |
| Quadrant | Two `bgez` tests set `v1` to 0, 1, 2 or 3 | Negate each negative leg; `quad \|= 2`, `quad \|= 1` |
| Ratio | `sll v0,a3,0xb`, then `div v0,a2`, with a zero divisor branched round | `(numer << 11) / denom`, from 0 to `0x800` |
| Table | `lh` from the table at `0x8006F4C8` | `trunc(atan(i / 2048) * 4096 / 2pi)`, computed and not copied |
| Result | The quadrant's constant added or subtracted, then `andi 0xfff` | The same constants, then `(raw & 0xFFF) as u16` |

### The instructions

Grade `disassembly`, from the dump `ghidra/scripts/funcs/80019b28.txt`, which is
not committed.

1. **Displacement.** The four arguments are halfwords in `a0..a3`: `p1z`, `p1x`,
   `p2z`, `p2x`. `subu a2,a2,a0` at `0x80019B2C`, and `subu a3,a3,a1` in the
   delay slot at `0x80019B34`, take the displacement in 32 bits, so a delta
   between two extreme halfwords runs past `i16` and does not wrap.
2. **Quadrant.** Two `bgez` tests negate each negative leg and build a quadrant
   code in `v1`: `2` for a negative `dz` (`li v1,0x2` at `0x80019B3C`), plus `1`
   for a negative `dx` (`0x80019B4C`). A `beq` tree at `0x80019B50..0x80019B78`
   dispatches the four codes.
3. **Ratio.** Each quadrant compares the legs with `slt` and branches round the
   divide when the shorter leg is zero, so no `div` has a zero divisor.
   Otherwise it shifts the shorter leg left by 11 and divides by the longer
   (`sll v0,a3,0xb; div v0,a2`), which gives an index in `0..=0x800`.
4. **Table and mask.** The index reads a signed halfword (`lh`) from a table at
   `0x8006F4C8` (`lui v1,0x8007; addiu v1,v1,-0xb38`), and the quadrant's
   constant (`0x400`, `0x800`, `0xC00` or `0x1000`) is added or subtracted.
   Every path ends at one `andi v0,v1,0xfff` (`0x80019D44`).

### The Rust

`legaia_engine_system::trig::bearing12` in
[`crates/engine-system/src/trig.rs`](../crates/engine-system/src/trig.rs) has
the tag and the same arithmetic. It takes the displacement as `i32` for the
reason in item 1. Abridged and reformatted:

```
// PORT: FUN_80019B28
pub fn bearing12(dz: i32, dx: i32) -> u16 {
    let lut = atan_lut();
    let (mut dz, mut dx) = (dz, dx);
    let mut quad = 0u32;
    if dz < 0 { dz = -dz; quad |= 2; }
    if dx < 0 { dx = -dx; quad |= 1; }
    let at = |n: i32, d: i32| i32::from(lut[((n << 11) / d) as usize]);
    let raw: i32 = match quad {
        0 if dz >= dx => if dx == 0 { 0 } else { at(dx, dz) },
        0 => 0x400 - at(dz, dx),
        // ... quadrants 1, 2 and 3 likewise, with their constants
    };
    (raw & 0xFFF) as u16
}
```

The table is computed and not copied from the game. `atan_lut()` computes entry
`i` as `trunc(atan(i / 2048) * 4096 / 2pi)`, the arctangent of the ratio in
4096ths of a turn, truncated toward zero.

### The test

[`crates/retail-exec/tests/bearing.rs`](../crates/retail-exec/tests/bearing.rs)
has two tests, and both skip without a disc:

- `the_bearing_is_the_retail_bearing` starts with
  `differential!(scus(BEARING))`, so it fails unless the interpreter entered
  `0x80019B28` with the bytes of the disc's `SCUS_942.54` there. It calls the
  retail routine on twenty thousand random point pairs, drawn at four spans from
  the whole `i16` plane down to sixteen units, and on a grid of short distances
  round the origin. It compares `v0 & 0xFFF` with the port on each.
- `the_port_arctan_table_is_the_retail_one` runs no routine, so it is declared
  `not_a_differential!` with that reason and is not counted as coverage. It
  compares all `0x801` computed entries with the table in the disc's executable.

```
LEGAIA_DISC_BIN=/path/to/disc.bin \
  cargo test -p psx-retail-exec --test integration bearing
```

### What it found

**A rounded table.** The first port of the table rounded where retail truncates.
Rounding moves 1037 of the 2049 entries up by one unit, and the port disagreed
with the retail routine on about half of the inputs. A heading that is off by
one 4096th of a turn cannot be seen in a still and is below the noise of a film,
so no other check would have shown it.

**A mirrored caller.** Making every caller use the one exact port led to a
second defect, found by reading the callers' instructions. Move VM sub-op `0x3A`
calls this routine with the player as `p2` (`0x801D484C..0x801D486C`). The port
had used a floating-point `atan2` measured from `+X`, so every angle it wrote
was `0x400` minus retail's. Its unit test expected the mirrored convention, so
the test passed.

**Limits.** The test does not show that the battle code calls the bearing with
the right points at the right moment. The films and stills measure that. In [the
next example](#a-caster-facing-the-wrong-way) the bearing was right and its
caller passed the wrong point.

## Three defects in the engine

Addresses are from the disassembly. The visible effects are from captures and
play.

### A caster facing the wrong way

Water Hazard is a monster spell whose presentation is the cast module in PROT
0956. Arm 0, the first branch of the module's state machine, turns the caster
onto its target before the first cut. For a group target it measures the group's
centroid (`jal 0x801DCEAC` at `0x801F73A0`) and takes the bearing to it plus a
half turn (`0x801F73D4..0x801F73E4`). Every later shot is framed from that
facing.

The port passed the centroid to four other modules but not to this one, so the
caster turned towards the victim's seat. It faced `2533` against retail's
`2364`, which is 169 units of a 4096-unit turn (about fifteen degrees), and
every shot of the cast was framed off by that much.

The [cast-sequence oracle](tooling/cast-sequence-oracle.md) showed the offset on
every paired frame, but these docs at first attributed it to the instrument.
Reading arm 0 gave the cause. Two other differences that had been written up
separately, a brighter water column and a ring two frames early, came from the
same camera error. Five more casts whose modules call `FUN_801DCEAC` had the
same missing turn. A disc-gated test now derives that list from the module bytes
([cast modules](subsystems/cast-module.md)).

### A villager drawn as a prop

A field script can swap the model that a placement draws (`CC <id> 50`). Retail
allocates every placement's actor again on each map install, from the placement
header (`FUN_8003A1E4`: the header's model byte plus the bank base, stored at
`0x8003A324`, then `jal 0x80024C88` at `0x8003A398`). A swap therefore ends with
its scene.

The port keeps one table of live models by placement slot and never cleared it.
A story scene in `uru` swaps the models of slots 7 to 14. Afterwards, the next
scene's villagers in those slots looked up the old id in the new scene's bank,
and in `bubu1` one of them walked its loop drawn as a one-object prop.

The project owner found this while playing. It appears only after that route.
The stills seed each scene from a retail state, and no captured state stands in
`bubu1` after that scene, so no check could have shown it. Scene entry now
clears the table, and a disc-gated test plays the route ([menu-control
ops](subsystems/script-vm-menuctrl.md)).

### Battle state kept between fights

Retail's battle init allocates the battle block for each fight and zeroes all of
it (`FUN_80055B6C`: a `sw zero` loop at `0x80055F14..0x80055F24` bounded by
`sltiu a1,0x1E8D`; the context, block base plus `0x37B4`, is stored to
`0x8007BD24` at `0x80055EC8`). The engine keeps its copies of that context on a
structure that outlives a fight, so a second fight started with values from the
first:

- its first hit was priced with the last strike's guard ramp
- its first prompt waited one pass on the last fight's camera glide
- its frame-cost history began where the last fight had ended

A still seeds one fight from a state, so it cannot show this. The full-game
ladder plays many fights but compares nothing with retail. The defect was found
by listing what retail allocates or zeroes at each scene and mode entry, and
checking the engine field by field ([state a scene change
carries](tooling/live-audit-triage/unset-state.md#state-a-scene-change-carries)).
A test now ends one fight by fleeing and one by winning, enters another, and
compares every field of the battle state with a fresh first entry. Each allowed
difference is named.

### What the defects have in common

The last two have the same cause, which is specific to reimplementation. A
decompilation or a recompilation runs retail's own allocations and zeroing
loops, so its state is reset where retail's is. An engine with one long-lived
game state has to reset each field itself, and nothing fails when it does not.
The audit against retail's allocation and clear sites checks for that.

The first defect shows that a score can point at a difference without giving its
cause. Only reading the instructions settled it.

## See also

- [The porting method](porting-by-reimplementation.md)
- [Checking a port against the original](tooling/retail-oracle-method.md)
- [Retail kernel differential](tooling/retail-kernel-differential.md)
