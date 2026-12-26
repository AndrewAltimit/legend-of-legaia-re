# Field script VM: overlay 0897 command loops and HUD renderers

Part of [the field script VM](../script-vm.md): the actor-band command loops, the decimal-string tail, the chimera dump and the roster / passive HUD.

## The actor-band command loops (`FUN_801F71E0` / `FUN_801F5748`)

`FUN_801F71E0` (1070 instr) and `FUN_801F5748` (2777 instr, overlay base `0x801CE818`, contains `switchD_801D2830`) iterate the per-actor pointer band based at `0x801C9370` (`= 0x801D0000 - 0x6C90`), touching command fields `+0x1D9`, `+0x1DF` (the [move-power](../../formats/move-power.md) action id), `+0x249`, `+0x24D` and the HP field `+0x14C`. They are large, global-entangled queue/command processors.

<a id="neither-address-is-a-portable-entry"></a>

### Entry addresses

The code above is real, but the two addresses are not usable as entry points.

- `0x801F71E0`: the field-overlay occupant carries its own
  `addiu sp,sp,-0x40` prologue, but in **PROT 0967** loaded at its own base
  `0x801F69D8` the same VA is a `bne` target inside the tutorial-message
  routine, with the `lui`/`lw` halves of one address load straddling it (scope
  row `worklist_interior`;
  [`functions/battle.md`](../../reference/functions/battle.md#801f71e0-label)).
  Each of these is true only for its own image.
- `0x801F5748`: a phantom VA of PROT 0897's own `0x25000` over-read. File
  `+0x26F30` is PROT 0898's battle dispatcher `FUN_801D0748` printed at the
  field base (scope row `worklist_misbased_print`).

> **Most rows in the table are VA-aliased or truncated, not standalone
> field-VM entries.** The direct `overlay_0897_<addr>.txt` dump at many of
> these VAs is a mis-based slice (a 1-instruction stub carrying only
> decompiled C, or a fragment of an unrelated function), while the real body
> lives in another overlay image (the `battle_action(898)` / `dance(980)`
> captures) or in a better-based field capture (`overlay_cutscene_dialogue_*`
> / `overlay_cutscene_mapview_*`, which the classifier confirms *are* the
> field overlay 0897). Check `classify-worklist.py --explain` and read the
> body-bearing dump first; a filename prefix is not evidence of base
> correctness ([`dump-corpus-integrity.md`](../../tooling/dump-corpus-integrity.md)).

## The decimal-string expansion tail family

`801DA0F0`, `801D9978` and `801D9804` are three near-identical tails that convert
a signed integer to decimal ASCII in place. Each enters mid-computation with the
dividend in `s1` and the divisor in `a3`/`v0` (no prologue - register handoff from
a caller that already set up the value), runs a reciprocal-multiply `÷10` loop
(magic constant `0x66666667`, guarded by `break 0x1C00` / `0x1800` for the `÷0`
and `INT_MIN / -1` cases), stores each `'0' + digit` byte into the stack buffer at
`sp+0x18`, and bounds the loop by a global digit count (`*(int*)(t2 + 0x2B80)`).
The tail ends `jal 0x8001AA68` - the block copy that puts the finished string into the draw buffer. `801DA0F0` is the `j`-reached tail of the label-spread pass
`801F07AC`; `801D9978` / `801D9804` use the same code and are reached from the number-draw branches. The classifier marks all three UNCERTAIN because the dumped
window ends at the `jal` with no `jr ra` - the window is truncated, not the
function. `see ghidra/scripts/funcs/overlay_0897_801da0f0.txt`.

<a id="the-overlay_0897_801dbc30-dump-is-a-chimera-of-two-prot-entries"></a>

## The `overlay_0897_801dbc30` dump

`0x801DBC30` and `0x801DBB8C` are real entries - in **PROT 0898**, where they
are the command ring's chip cross-out mark and the battle message box's open
half (the "party-name panel" reading is
[falsified](../../reference/re-do-not-re-walk.md#battle--arts--level-up)), ported as
`engine-battle-vm::battle_party_panel` ([`functions/battle.md`](../../reference/functions/battle.md)).
What is not real is the *routine the `overlay_0897_*` dumps print at those
addresses*. Resolved from the bytes, that listing is stitched out of two
different PROT entries and neither piece is a field-VM entry:

| Printed VA | Where those bytes live | What is there |
|---|---|---|
| `801DBB8C` | PROT 0897 `0x801EA3A4` (file `0x1BB8C`) | `nop` / `addiu v0,v0,-1` / `j 0x801EA7AC` / `sb v0,0xd4(v1)` - an interior fragment, no prologue |
| `801DBC30` | PROT 0897 `0x801EA448` (file `0x1BC30`) | `lui v1,0x1f80` / `ori v1,v1,0x314` / `lbu v0,0xd5(v1)` / `addiu v0,v0,-1` / `j 0x801EA7AC` / `sb v0,0xd5(v1)` |
| `801EA7A8..801EA7C8` | PROT 0898 `0x801D3FC0..0x801D3FE0` | the seeding loop below |

`0x801EA448 - 0x801DBC30 = 0xE818` is exactly the re-key delta
[`phantom-print-index.md`](../../tooling/phantom-print-index.md) records for the
`overlay_0897_*` dump program, so the two heads are that program's own offsets.
The **loop** is a second, independent failure of the same dump. A `j` target is
encoded absolutely in the bytes, so `0x801EA7AC` is resolved correctly - but in
a program based at `0x801C0000` that address lands at file `0x2A7AC`, past PROT
0897's own `0x25000` of content and therefore inside its over-read of PROT 0898.
Everything the dump lists after the jump is **0898's** code at 0898's own
`0x801D3FC0`. In PROT 0897 itself `0x801EA7AC` is a shared continuation label a
dozen arms of the enclosing routine branch to, and the two fragments above do
nothing but step a scratchpad byte before jumping to it: `0x1F8003E8` /
`0x1F8003E9`, two cells of the camera's visible-tile window (op `0x46`, [opcode table](../script-vm.md#opcode-table)),
not a table pointer.

<a id="the-seeding-loop-and-what-it-really-seeds"></a>

### The seeding loop

The loop belongs to PROT 0898's `FUN_801D3894` (prologue
`addiu sp,sp,-0x38`), which carries thirteen loops of this family - one per
HUD layout it installs - of which `0x801D3FC0` is the one the dump picked up:

```text
0x801D3FAC  addiu a0,zero,0xaa
0x801D3FB0  addiu a2,zero,0x148
0x801D3FB4  lui   v0,0x8007
0x801D3FB8  addiu v0,v0,0x6c10
0x801D3FBC  addiu v1,v0,0x408      ; 0x408 / 0x18 = record 43
0x801D3FC0  lhu   v0,0xa(v1)       ; the record's PREVIOUS +0xA, before it is overwritten
0x801D3FC4  addiu a1,a1,0x1
0x801D3FC8  sh    a0,0x4(v1)
0x801D3FCC  sh    a0,0xc(v1)
0x801D3FD0  sh    a2,0xa(v1)
0x801D3FD4  sh    v0,0x2(v1)
0x801D3FD8  sltiu v0,a1,0x2e
0x801D3FDC  bne   v0,zero,0x801D3FC0
0x801D3FE0  _addiu v1,v1,0x18      ; delay slot: next record
```

The destination is **not** PSX scratchpad. The base is `0x80076C10` - the
battle placement / window-descriptor table
[`battle-action.md`](../battle-action.md#what-each-halfword-is-read-off-the-draw-site)
documents, `0x18` stride - entered at record `43`, and `a1` is seeded `0x2B`
(43) by the `beq` delay slot at `0x801D3F38`. So `sltiu 0x2e` is the table's
index bound (46) and each pass walks records **43, 44 and 45** - three records,
not forty-six.

Read against that table's own field map the loop is a slide-in, not an
initialiser: `+0x04` / `+0x0C` take the seat pair's y (`0xAA`), `+0x0A` puts position B back at x `0x148` (328, off the right edge), and `+0x02` - seat A's x -
receives whatever seat B's x was on the previous frame. The twelve sibling loops
differ only in which of those halfwords they write, and one variant adds `-0x140` to the captured value and does not move position B back.

## Party-roster panel renderers

`801D0D38` (387 insn) is a per-frame panel builder in the op-`0x49`
subsystem-actor family (sibling of `801F1278` / `801F159C`, [the op-`0x49` subsystem actor](overlay-0897.md#the-op-0x49-subsystem-actor-fun_801f1278--fun_801f159c)). It
walks the live roster - member count `DAT_80084594`, records `DAT_800845C4`,
player context `_DAT_8007C364` - and the cursor context `DAT_801F3488..348C`,
drawing per-member numerics through `func_0x80034B78` and screen-projecting
cell anchors through the GTE wrapper `func_0x800195A8`. It builds GPU
primitives, so its packet half is **render-track** - but the routine is
**ported**, split across the two crates that own its halves:
`engine-field::world_map_panel_actors::HudDecision` carries the
suppress / rearm / count-down / draw decision, and
`engine-ui::field_party_hud::field_party_hud_draws_for` carries the layout.
(`locate-entry-image.py 801d0d38` confirms the entry is PROT 0897's, so the
field reading of the address holds.) Its direct `overlay_0897_801d0d38` dump is
a truncated alias; the full body is in the cutscene-dialogue / cutscene-mapview
field captures.
`see ghidra/scripts/funcs/overlay_cutscene_dialogue_801d0d38.txt`.

The panel sits at the top of the screen, or at the bottom while the player's projected row is under
`0x30`. A player behind the camera still has a row: `RTPS` clamps `SZ3` to `0` and caps the
quotient, so `SY` runs to the edge of its range on the side the eye-space `Y` is on
(`world_map_panel_actors::hud_stage_row`). `garmel_zeto_threshold` stands its camera two rooms away
from the player, who is behind and below it. His row reads `1023` and the panel stays on top. Grade
`disassembly` + `capture`.

`FUN_800195A8` first takes the player's eye-space point off `FUN_8003D344` and keeps the low
halfword of each word (`lhu` / `sh` at `0x800195D0..0x80019614`), so a player further than a
halfword reaches wraps to the other side. `kor5_post_43a_checkpoint`'s player stands about `34600` eye units
below the shot, reads as above it, and the panel drops to the low row. Grade `disassembly` +
`capture`.

## The passive-ability indicator HUD (`FUN_801D095C`)

`801D095C` is not a money / counter variant of `801D0D38`. The body at
field-overlay file offset `0x2144` contains no clamp, no `0x80084140`, no
stride-`0x414` walk and no number drawer. Its thirteen calls are the global
ability bit-test `FUN_800431D0`, the icon sprite `FUN_8002C488`, and one GTE
three-point transform `FUN_8005BA68`.

It draws the small column of badges above the player's head while a passive effect of an accessory is active. Three stack points share
the player's X (`+0x14`) and Z (`+0x18`) and lift Y (`+0x16`) by three
fractions of the player's height half-word `+0x72` - `(h*13)>>9`, `h>>6` and
`(h*43)>>10`. The three points go through `FUN_8005BA68`. The anchor that retail then uses combines two of them: the X of the first projected point and the Y of the third.

Two groups hang off that anchor, neither table-driven - every bit and icon id
is an immediate:

- **Encounter badge.** Retail computes the *parity* of ability bits `0x3B` (High Encounter) and `0x3C` (Low Encounter). If both are set, nothing is drawn, because the two accessories cancel. Plate icon `0x4A` at
  `x - 0x14`; chevron `0x4B` at `(x - 0x10, y - 8)` for `0x3B`, `0x4C` at
  `(x - 0x10, y + 0xA)` for `0x3C`; bit `0x3D` adds icon `0x4D` at `x - 0x1E`
  and independently forces the plate.
- **Centred stack.** Bits `0x38` / `0x39` / `0x3A` draw icons `0x47` / `0x48` /
  `0x49` at `x + 2` on a 10-pixel pitch, starting at `y + (5 - 5*n)` for `n`
  set bits - i.e. the column is centred on the anchor.

Ported: [`legaia_engine_field::field_passive_hud`](../../../crates/engine-field/src/field_passive_hud.rs).
`see ghidra/scripts/funcs/overlay_cutscene_dialogue_801d095c.txt`.
