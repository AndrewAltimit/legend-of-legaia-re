# Cast modules: image anatomy, the phase machine and the tick ABI

Part of [cast modules](../cast-module.md): how a module image is laid out, the `ctx+0x279` phase machine and what a tick reads.

## Image anatomy

<a id="image-anatomy-recovered-from-the-bytes"></a>

A module image holds up to three jump tables, a tick routine, a stager routine and a data tail, as in the table below.

A function in these images starts at `addiu sp, sp, -F` and ends at the first `jr ra` whose delay slot restores the same `F`. Matching the two frame sizes is exact over the band. It handles a frameless leaf, an early `jr ra` inside a body, and a `jr ra` word that is tail data (PROT 0906 has one at `0x801F8070`). It recovers 196 framed functions across the 64 images, between one (0903, 0926, 0939, 0947, 0954) and eight (0955) each.

25 of the 64 images contain internal `jal`s, because a multi-spell module calls its own bodies. The rest call only SCUS and the resident battle overlay, so Ghidra dumps have to be driven from an address list and not from a call graph.

| Region | Contents |
|---|---|
| head | one to three jump tables, 0 to 256 words in all, each owned by one routine; the first function's prologue is the first word past it |
| tick | the `ctx+0x279` phase machine, reached from `0x801CF4EC` / `0x801CF56C` |
| stager | the `a1` spawn switch, reached from `0x801F6734` |
| tail | data: the spawn / emitter records handed to `FUN_80050ED4` and `FUN_80021B04`, plus the module's scratch words |

### Head tables

A head table can belong to the tick, to the stager or to a trampoline. PROT 0934's table is 26 words and its tick bounds on `sltiu a0, 0x1A`. PROT 0929's
is 9 words and its **stager** bounds on `sltiu a1, 9` (0928: 7 and 7). The
owner is the routine that forms the table's address (`lui 0x801F`, then
`addiu` of the low half) just ahead of that `sltiu`. It is not necessarily the
nearest function start above the table's words. Over the band 39 images open on a head and 25 on
none, and the 39 heads hold 51 tables. The base table at `0x801F69D8`
belongs to:

- the tick PROT 0898's table calls directly, in 16 (0918, 0921, 0922, 0925,
  0930..0934, 0946..0949, 0953, 0954, 0966);
- a tick body behind a [capture-class trampoline](../cast-module.md#capture-class-trampolines),
  in 12 (0938, 0940..0945, 0950..0952, 0958, 0963);
- the stager, in 10 (0906, 0909, 0910, 0913, 0914, 0916, 0917, 0928, 0929,
  0959);
- PROT 0955's trampoline `0x801F92A4` itself
  ([PROT 0955 is a six-spell cell](../cast-module.md#prot-0955-is-a-six-spell-cell)).

Eleven heads stack more tables after the first:

| Images | Tables |
|---|---|
| 0917 | three, all its stager's |
| 0930, 0941, 0949, 0966 | a tick or body table, then the stager's |
| 0943, 0944, 0950, 0951, 0952 | the tables of two trampoline-reached bodies |
| 0954 | two of its tick's |

0941's base table is therefore its `0xB9` body's (`sltiu 5` at `0x801F6A84`, phase byte `ctx+0x279`), not the stager's. In six of the stacks one zero word separates two tables (0917, 0930, 0941, 0943, 0952, 0966). The layout parser (`slot_b_module::parse`) reads past it, so the bare byte account claims their later tables as `toc` too (220 bytes over the six).

Two owners are less obvious. PROT 0918's 166-word table is its tick's, though the reference is deep in the 7744-byte tick (`0x801F8460`) and the switch indexes a byte other than the phase. 0946 and 0953 enter at `0x801F69FC`, four words above the prologue, and their tick forms the table at `0x801F6ABC` / `0x801F6AC0` on `sltiu 9`.

The test `crates/overlay-images/tests/slot_b_head_table_owners_real.rs` pins every table, its bound and its owner off the disc, and checks that the layout parser's head covers the whole stack.

Of the 25 table-less images, 21 open on code (0926 on its
bare `jr ra` stub) and four on an ASCII name (0907, 0924, 0927, 0957). These
25 are not the 25 images with internal `jal`s above. The per-image answer is on
[`functions/battle.md`](../../reference/functions/battle.md#slot-b-summon--cast-modules-prot-09030966).

The data tail is the bulk of the residue `disc-coverage.py` reports on these
images. PROT 0934's is `0x801F9C08..0x801FA9D8`, and the `lui 0x8020` +
negative-displacement operands its stager passes as `a2` resolve into exactly
that span.

### The three exemplar images

The three Delilas signature modules are fully decoded and show the three head shapes:

| Module | Size | Head shape | Tick trampoline | Tick body |
|---|---|---|---|---|
| PROT 958 | `0x3000` B | 256-entry VA dispatch table fills file `0x0..0x400` (default arm `0x801F8CFC`) | `0x801F8E60` | `0x801F6DD8` = file `+0x400`, 8024 B |
| PROT 959 | `0x3000` B | 6-entry head table (`0x801F8290, 82C4, 8478, 850C, 8600, 878C`), owned by its **stager** dispatcher at `0x801F8250` | `0x801F87F4` | `0x801F69F0` = file `+0x18`, 6240 B |
| PROT 960 | `0x2800` B | none, code at file `+0` | `0x801F8638` | `0x801F74E4` (`0x7B` Plasma Strike, 4436 B) / `0x801F69D8` (`0xA6` Neo Star Slash, 2828 B) |

958's 256 slots hold only 27 arms: `0..=25` and `0xFF` (`0x801F8CBC`). The other 229 point at the default exit, which returns busy without advancing. Arm 25, once its countdown runs out, stores `0xFF` to the phase (`0x801F8CB0..0x801F8CB8`), and arm `0xFF` clears the return register (`sw zero,0x28(sp)` at `0x801F8CF4`). This is the only place where the module returns done. The bound `sltiu 0x100` covers the whole byte, so a port that only increments the phase would wrap and hold state `0x70` forever.

Two interior addresses are not entries. `0x801F6E9C` (958 file `+0x4C4`) is 0xC4 bytes inside the tick body's register-save block. `0x801F8290` (959 file `+0x18B8`) is inside the 1444-byte stager `0x801F8250`.

### Inherited tails

<a id="a-module-image-ends-in-another-images-bytes"></a>

The last part of every module image is left over from another image and is not used by the module. Each of the 64 images ends in a run that is byte-identical to another extracted image at the same file offset, and the run always ends exactly at the shorter image's own length. Nine end in **PROT 0899's** bytes. That is the menu overlay, a slot-A image at a different base, which shows the direction of the copy: the module was mastered over a buffer that still held the previous build. PROT 0926 is the extreme case. 2040 of its 2048 bytes are PROT 0925's, and its own content is the eight-byte null stager at `0x801F69D8`.

#### Ownership of an address

A dump's filename does not always name the image that contains the routine. Six routines appear byte for byte, at the same file offset, in an image that only holds the residue, each run ending at the shorter image's length:

| Address | Owner | Residue in |
|---|---|---|
| `0x801F8EAC` | 0904 | 0908, 0910 |
| `0x801F7F2C` | 0944 | 0945 |
| `0x801F8118` | 0942 | 0943 |
| `0x801F8504` | 0948 | 0949 |
| `0x801F8578` | 0919 | 0920 |
| `0x801F86B0` | 0960 | 0961 |

The catalogued tick addresses `0x801F6A14` and `0x801F798C` (owner 0957, residue in 0964) and `0x801F74E4` (0960, in 0961) are of the same kind. The `jal` targets of the residual trampoline decide the owner. PROT 0961's copy of `0x801F8638` calls `0x801F69D8` and `0x801F74E4`, and in 0961's own bytes `0x801F74E4` is interior to the tick body.

`0x801F81DC` is a different case: two routines at one address. PROT 0910's words there differ from PROT 0951's in the first instruction. 0951 has a 272-byte spawn stager there and 0910 a 2040-byte damage applier.

#### Extent of an image's own content

- **The tail is not shared library code.** The words 958 and 959 hold in common past `~+0x2A00` are inherited. In the four 12288-byte images 904 / 912 / 917 / 918 the inherited words are PROT 0899's, at file offset `0x2A80`: a routine that materialises the live game-state window `0x80084140` and tail-jumps to `0x801D1298 + 0x8C`. Its printed address under the slot-B base, `0x801F9458`, names no routine.
- **A frame partition does not measure it.** An inherited tail carries the donor's prologue and epilogue pairs. PROT 0949 partitions into two framed routines, and the second, `0x801F8504`, is PROT 0948's stager in 0949's tail. 0949's own stager `0x801F75BC` is frameless, so the partition does not find it. The bound of an image's own content is the top of the record chain, walked as move-VM programs ([slot-B module layout](../../formats/slot-b-module-layout.md#bounding-the-highest-record)).
- **The boundary differs per image.** PROT 0912's tick uses three module-local words at `0x801F92A8` / `0x801F92AC` / `0x801F92B0` (file `+0x28D0` / `+0x28D4` / `+0x28D8`), inside the run `0x801F8D2C..0x801F99D8` filed as inherited from PROT 0899. The byte-identical run is file `+0x2908..+0x3000` (slot-B `0x801F92E0..0x801F99D8`, 1784 bytes). The three words are `0x38` bytes below it, in a window that is zero in 0912 while 0899 has code there, so they are the image's own scratch.

#### Residue in the coverage report

`disc-coverage.py` reports the residue as un-dumped code. Of the 137 `ambiguous = no` runs of 64 bytes or more in this band:

| Runs | Content |
|---:|---|
| 103 | the module's own data tail |
| 24 | byte-identical residue of a sibling's real function |
| 4 | the PROT 0899 tail |
| 6 | interior to a tick body (PROT 0915, 0935) |

None is an un-dumped function of the image it is filed under.

Seventeen `ambiguous = no` runs are large enough to reach the report's 64-byte floor and were derived again from the bytes; they name no new routine. Force-disassembled, each run's own half decodes 9-34% implausible opcodes, against 0% for a real body in the band. A prologue scan over the seventeen images finds five `addiu sp, sp, -F` words outside the partition (`0x801F8078`, `0x801F816C`, `0x801F88EC`, `0x801F89D4`, `0x801F9458`), each inside an inherited tail and a function head of the donor image. The run-by-run boundaries are on [`functions/cast-modules.md`](../../reference/functions/cast-modules.md), and `ghidra/scripts/dump/dump_static_overlay.py`'s `NOT_CODE` record carries the band.

### The slot-B base cross-check

<a id="the-three-entries-that-nearly-lost-their-base-row"></a>

All 64 entries carry a
[`static-overlays.toml`](../../../crates/asset/data/static-overlays.toml) row and
an extracted image. The base cross-check in
`crates/overlay-images/tests/static_overlay_extract.rs` counts each image's
`lui 0x801f` / `0x8020` + `addiu` pairs and asks how many resolve **inside**
the image. References that legitimately leave the image are excluded rather
than counted against the base, which lets the acceptance floor sit at 0.90
(0.60 when they were counted). Three entries make such references:

| Entry | Spell | Where the outside references point |
|---|---|---|
| 0915 | `0x8D` Mushura | `0x801F6978` / `0x801F6980`, below the slot-B base, inside PROT 0898's own data |
| 0935 | capture sub-id `0x00`, Earthquake | `0x801FA320..0x801FA3B8`, above the image end: post-image `.bss` working storage in the shared slot-B buffer |
| 0926 | `0x98`, no tick arm and no spell-table record | `0x801F7D3C` / `0x801F7F2C`, the same post-image scratch; a 1-sector stub has almost nothing else to measure |

All three also pass the stronger test: their `0x801F6734` row (and, for 0915,
its `0x801CF4EC` arm) lands on a byte-recovered function head.

### Null stagers and unreferenced routines

<a id="six-of-the-64-stagers-are-a-null-routine"></a>

#### Null stagers

Six stagers do nothing. PROT 0920, 0939, 0940, 0947, 0952 and 0954 answer opcode `0x20` with eight bytes, `jr ra` + `nop`, byte-identical across the six, so those spells stage nothing from the move script. PROT 0903's row (`0x801F771C`) and PROT 0926's (`0x801F69D8`) are the same routine.

#### Unreferenced routines in PROT 0909

Three functions in PROT 0909 are never called. The image partitions into five framed functions, of which two are the tick (`0x801F69F4`) and the stager (`0x801F7AF4`). The other three (`0x801F7948`, `0x801F7CC8`, `0x801F7D30`) have real prologues and clean epilogues and no reference. A sweep for five reference forms over `SCUS_942.54` and 83 mapped overlay images reports no word, `jal`, `j`, PC-relative branch or `lui`+`addiu` pair, and PROT 0909 holds no jump table that could reach them.

The sweep's only hits are cross-image aliases, which its `--home` flag filters. A PC-relative branch inside PROT 0908 lands on `0x801F793C` and one inside PROT 0949 on `0x801F7CD8`, and neither can leave its own image. PROT 0958's head table carries `0x801F7D30` as one of its own arms.

#### Frameless stager of PROT 0949

PROT 0949's stager slows and tints the victim over eight steps. It is a frameless table dispatch at `0x801F75BC` that the part programs call through move-VM op `0x20`. It bounds its operand with `sltiu v1, a1, 8`, forms the table base with `lui v0, 0x801F; addiu v0, v0, 0x69F0` and jumps through it. The table is eight words, `0x801F69F0..0x801F6A0C` inclusive (`0x801F6A10` is the next routine's `addiu sp, sp, -0x50`).

The arms write the victim's tint `+0x0C` (`0x200`..`0x1000`) and anim rate `+0x21D` (`7`..`0`). Seven are 20-byte leaves ending in `jr ra` with the `sb` in its delay slot (arm 0 at `0x801F761C` is the fall-through past the `jr`). Arm 7 at `0x801F76A8` is twelve bytes with no `jr ra` of its own and falls into the shared epilogue at `0x801F76B4`, where the out-of-range `beqz` also lands.

In `battle_jou_freed_v3_water_crystals_mid_cast` the victim's rate reads `7` from vsync `541` and then steps to `0` over vsyncs `622..651`. The hit's commit leaves it on `4` through the knockdown until the clip ends.

#### Entries without spawn records

PROT 0926 is the null stub. PROT 0952's two spawn sites are in its inherited tail (file `+0x11E8..+0x1800`, PROT 0951's bytes), and their `lui` / `addiu` pairs resolve to `0x801F8348` / `0x801F836C`, two of PROT 0951's records, past the end of 0952's `0x1800`-byte image.

### SCUS calls into slot B at one VA (PROT 0920)

<a id="scus-calls-into-slot-b-at-one-fixed-va---and-only-prot-0920-arms-it"></a>
<a id="the-arm-is-an-in-battle-frame-path-not-a-teardown"></a>

`FUN_800480D8`, the per-actor battle draw tick, calls `jal 0x801F7B88` at
`0x800481A0` under `_DAT_8007BDC0 != 0` (`lui v0,0x8008` /
`lw v0,-0x4240(v0)` / `beq` at `0x8004818C..0x800481A0`,
`see ghidra/scripts/funcs/800480d8.txt`). The `jal` alone names no image:
sixty-five of the sixty-eight slot-B rows in `static-overlays.toml` are long
enough to hold a routine at base `+0x11B0`. The gate identifies it.
`_DAT_8007BDC0` is `gp+0xAA8`, and `find-gp-relative-refs.py --va 0x8007BDC0`
finds it in exactly two images across SCUS and 83 mapped overlays: SCUS,
which only stores zero (`0x80055BBC`), and **PROT 0920** (`summon_slippery`,
the Slippery / "Deadly Rain" module).

The word is a drain **budget**, touched by five sites in PROT 0920:

| Site | Effect |
|---|---|
| `0x801F6BBC` | zeroes it before the cast |
| `0x801F6FEC` | `addiu v0,zero,0x204` ; `sw v0,-0x4240(v1)`: seeds `0x204` (516) inside the module's 64-iteration spawn loop |
| `0x801F70CC` | `sw v0,-0x4240(t0)` after `subu v0,v0,a0`: drains it per frame by `2 * byte[s0+0x7F]` (`8` per frame across 64 writes in the capture) |
| `0x801F712C` | floors it at `4`, so it never reaches zero on its own |
| `0x801F7B4C` | `sw zero,-0x4240(v0)`: clears it, in the epilogue of the function that ends at `0x801F7B84` |

`0x801F7B88` is the next routine: 1632 bytes at file `+0x11B0`
(`addiu sp,sp,-0x60`, 408 instructions, reading the per-frame scalar
`_DAT_1F800393`). It reads the budget without writing it, walks the module's own
particle records and hands them to `FUN_80021B04`.

The call is an in-battle frame path, not a teardown. `FUN_800480D8` reaches
the gate when the request byte `gp[+0xA0C]->[+0x272]` is non-zero **and** the
battle-end signal `_DAT_8007BD71` reads `0xFF`, the *battle running* value
(`0xFE` is what the end sequence raises, see
[`battle-action.md`](../battle-action.md)). The arm clears its own request byte (`sb zero, 0x272(v0)` at `0x800481B0`), so it runs once per request, at most once a frame.

Measurements (`capture`):

- Driving action id `0x92` pages PROT 0920 in (loader tracker `25`) and the `jal` fires 212 times in one cast, with `_DAT_8007BD71 = 0xFF`
  throughout, across module phases `6..10` and once at `0xFF`. The module's
  own clear closes the arm 1039 VSyncs after it opened.
- Outside a Slippery cast the gate read is entered once per rendered frame
  and blocked by the budget alone: 123 entries across `rim_elm_gimard_victory`
  (`scripts/pcsx-redux/autorun_slippery_budget_gate.lua`, 1800 vsyncs), all
  with the budget zero, and none after the victory raises `0xFE` at vsync 323.
- `_DAT_8007BDC0` reads zero in all 176 states of
  [`scripts/scenarios.toml`](../../../scripts/scenarios.toml). In the mednafen
  state `slippery_summon_mid_cast` PROT 0920 is byte-resident at slot B (8183
  of 8192 bytes) and the sixteen bytes at `0x801F7B88` equal the image's
  `+0x11B0`.

The routine is therefore a per-frame tick of the module while its effect drains. It draws the rain: it spawns, moves, projects and draws up to `0x400` streaks a call ([PROT 0920](notes-summon-holds.md#prot-0920-slippery)).

## The module phase machine (`ctx + 0x279`)

<a id="the-module-phase-byte-ctx--0x279"></a>

A tick body is a dispatcher over its own phase byte at battle-ctx `+0x279`
(ctx pointer `0x8007BD24`). It is a second, module-local phase that runs under the battle SM's band state (`0x34..0x36` for a summon, `0x70` for a
capture-class cast); probes log it alongside the battle phase `ctx+7`. The
tick seeds a saved register with `1` and returns it, so the default answer is
"busy"; only a terminal arm zeroes it.

```mermaid
stateDiagram-v2
    [*] --> Phase0: cast start zeroes the byte
    Phase0 --> Arm: advance
    Arm --> Arm: hold while the gate is closed
    Arm --> Arm: advance by one or store a literal phase
    Arm --> Done: store 0xFF
    Arm --> Returned: in-range terminal arm clears busy
    Arm --> Parked: phase stored past the dispatch bound
    Parked --> Parked: default exit returns busy
    Done --> Returned: arm 0xFF returns 0
    Returned --> [*]: band state exits
```

| Phase value | Name | What the arm does | Exits |
|---|---|---|---|
| `0` | entry | first tick of the cast, typically the opening camera cut or shot | advances to `1` (dwell is one tick in every measured walk) |
| `1 ..= N` | working arms | stage clips (`+0x1DA` / `+0x1DC`), spawn records, move the camera, roll damage, write stats; `N` comes from the module's dispatch bound (`sltiu 0x1D` in PROT 0927 and 0966, for example) | holds (returns busy) while its gate is closed; then `+1`, or a literal store that skips arms (PROT 0905 arm 5 -> 8, 0907 arm 13 -> 15, 0911 arm 5 -> 9, 0966 arm 4 -> 10) |
| in-range terminal arm | finish | spends the countdown, tests the settle state, clears the busy register and `ctx[+0x0D]`; stores **no** phase | tick returns `0` |
| past the bound | parked | the default arm: nothing | returns busy forever; a softlock if reached |
| `0xFF` | Done | chain-dispatched and table-with-`0xFF`-arm bodies store `0xFF` from their last working arm; the `0xFF` arm clears the returned register | tick returns `0` after one `0xFF` tick |

Dispatch takes two forms: a `sltiu` bound and a jump table (the head table, or
one inside the image), or a `beq` / `slti` compare chain over literals (960's
is at file `+0x0BB0..+0x0C70`, reaching arms `0..=0x10` before `0xFF`).
Measured arm sets match the bound walked: each table-dispatched body walks
exactly the arms its `sltiu` allows and stops on the terminal arm with no
`0xFF` (`0..7` for PROT 0940's `0xAC`, `0..4` for the three `sltiu 5` bodies,
`0..5` for PROT 0944's `0x37`). Each chain-dispatched body walks `0..3`
(`0..4` for PROT 0962's) and then latches `0xFF` for one tick.

### Exit rules

**Out of range.** An out-of-range phase returns busy, not done. PROT 0949's out-of-bound `beqz` at `0x801F6AA4` targets `0x801F758C`, one instruction past the `move s7, zero` at `0x801F7588`.

**Terminal arms without a phase store.** In a table-dispatched body the last arm is in range and stores no phase. It drains its countdown, tests the victim's settle state, then clears the busy register and `ctx[+0x0D]` and returns without touching `ctx[+0x279]`. A port that advances through that arm would enter the parked state.

| Body | Last arm | Clear |
|---|---|---|
| PROT 0951 Chaos Flare | 11 (`0x801F76F4`) | `0x801F77A0` |
| PROT 0951 Scythe Wind | 5 (`0x801F801C`) | `0x801F8138` |
| PROT 0952 Bloody Horns | 6 (`0x801F79DC`) | `0x801F7AF4` |
| PROT 0945 Water Column | 7 | `clear s6` at `0x801F769C` |
| PROT 0921 | 11 | `sw zero,0x38(sp)` at `0x801F7FD4` |
| PROT 0922, 0930..0934 | their last arm | |

State `0x70` or `0x36` reads the zero and leaves on that same pass, where a body that stores `0xFF` holds the band one pass more. A pass is one frame-driver `rand()` draw and one step of the yaw counter `ctx[+0x6DA]`, so an extra pass changes the Done band's framing.

**Stores on the way out.** Most capture bodies end on three stores: the busy result cleared, `sb zero,0xd` (the framing style) and `0x780` into the yaw counter `ctx[+0x6DA]` (Zora's Glare at `0x801F7208` in PROT 0940, for example). The others differ as follows:

| Bodies | Style cleared | Yaw counter | Done band's framing |
|---|---|---|---|
| PROT 0946..0948, 0953 | yes | not stored | |
| PROT 0959 Megaton Press (`sh zero,0x2(v1)` at `0x801F8214`, the base `ctx + 0x6D8`), PROT 0960 Plasma Strike (`0x801F85FC`) and Neo Star Slash (`0x801F74A8`) | yes | zeroed | case 6 frames from a counter of zero; retail films of all three read `0` on `0x71` |
| PROT 0935..0937, 0939, 0962 | no | not stored | turned by half a turn |
| PROT 0945 Water Column (`0x54`, `0x801F6EDC`), PROT 0938 Chaos Breath (`0x4E`, `0x801F726C`), PROT 0940 Slime Divide (`0x50` / `0xAE`, `0x801F78B8`), where the other body of each module has both stores | no | not stored | turned by half a turn; a film of Water Column reads it in the yaw endpoint (`ctx[+0x6DA] - facing + 0x800`) |

### Phase stores

The phase is written in two ways, and a census has to count both. Every player-Seru tick materialises a
pointer to `ctx + 0x279` in its prologue (`addiu s6, s1, 0x279` at
`0x801F6A78` in PROT 0903, `addiu s5, v1, 0x279` at `0x801F6A54` in 0908) and
writes the byte through that register at displacement zero, beside the literal
`sb rX, 0x279(rY)` form. Eight of the eleven write their terminal `0xFF`
through the register form, and PROT 0908 writes the phase six times with no literal-displacement store.

### What holds an arm

An arm holds on one of:

- the caster's or victim's clip state (`+0x1D9` playing id, see
  [staging](#tick-abi-caster-victim-staging));
- progress halfwords of the model or the scene (a travel distance, a range
  poll);
- the shared settle loop, which waits until every living party member is back
  on clip `0` and every fallen one is on clip `8` (960 file `+0x0A40`);
- a **module countdown**: one word in the module's own image, seeded as a
  multiple of the speed scalar `*(0x1F80037D)` and drained per pass by a
  multiple of the frame-delta byte `*(0x1F800393)`.

The drain per pass is part of each arm's code, so one word can drain at different rates in different arms. Three forms appear:

| Drain per pass | Arm | Instructions |
|---|---|---|
| `*(0x1F800393) * *(0x1F80037D)` | PROT 0940 `0x50` arm 1; PROT 0941 `0x51`'s last arm | `lbu 0x69(v0)` / `lbu 0x7f(v0)` off `0x1F800314`, `mult`, `mflo`, `subu` at `0x801F7A88..0x801F7AA4`, `0x801F7CCC..0x801F7CE8` |
| `*(0x1F800393) << 1` | PROT 0940 `0x50` arm 2 | `lbu 0x393(v1)`, `sll v1,v1,1`, `subu a0,a0,v1` at `0x801F7B6C..0x801F7B7C` |
| `*(0x1F800393)` | PROT 0943 `0xB5` | `lbu 0x7f(a1)` off `0x1F800314`, `subu a2,v0,v1` at `0x801F6B88..0x801F6B94` |

PROT 0940's `0x50` drains the same word `0x801F864C` by two of these expressions in two arms.

**Length of an arm.** The frame step is adaptive and changes inside a cast (the audio frame driver rewrites `DAT_1F800393` per frame, see [audio](../audio.md)), so an arm's length is the seed divided by the sum of the per-pass drains. Measured lengths are in [measured arm timing](timing.md#measured-arm-timing).

**Remainder of a drain.** A pass takes its whole drain before the test. The arm subtracts the product in one `subu`, tests the word, and an add-form re-arm keeps what is left, so the next arm starts on `seed - drain * delta` plus the residue. An arm with one drain and no gate takes `delta` frames from the next arm's span. Ozma's arm 17 drains once (`subu` at `0x801F7F20`) and arm 18 tests the same word again (`bgtz` at `0x801F7FA4`), so arm 18 runs `512 - 4 = 508`, one step-`4` pass short of the `512` that arm 16 re-armed. Gimard's arm 7 enters arm 8 on `1504` of `1536`.

The port's module ticks are one vsync each (`World::module_pass` runs `delta` of them a pass). `ModuleCountdown` therefore carries the pass's remaining ticks, and a gate that opens in the middle of a pass drains them too, as the one-drain arms do (`pass_drain`).

**Band timer.** `ctx[+0x6D8]` is a context word and not a module word. A player-Seru cast finds it at `120` (`0x78`) on its first tick, and the sustain state `0x35` drains it by the frame step. A capture-class cast leaves it at `20` throughout (333 tick entries of PROT 0959). PROT 0904, 0907 and 0908 use it as their own countdown, which holds the action SM in `0x35` until the module lets it go negative ([state `0x35`](../battle-action/states-attack-magic.md#state-0x35---summon---sustain)). Their arms in `0x35` drain the module's `rate * speed` plus the SM's `rate` a pass.

### Worked example: PROT 0903 (Gimard)

Thirteen arms and `0xFF`. Dwell counts module passes in one driven cast (see
[measured arm timing](timing.md#measured-arm-timing)). A pass lasts the frame
step, one to four vsyncs.

| Arm | What it does | Dwell |
|---:|---|---:|
| 0 | camera snap | 1 |
| 1 | camera pan | 1 |
| 2 | countdown gate | 64 |
| 3 | places the creature half a unit from the victim toward the caster, facing the victim, `0x200` under the floor with its render node's floor clip `+0x42 = 1`; spawns the arrival records | 1 |
| 4 | raises the creature a frame product a pass; camera cut, gate | 9 |
| 5 | raises the creature; gate; lands it (`+0x36 = 0`) and drops the floor clip (`0x801F701C`); prints the spell name, measured, at `x = 0xAC - width/2` (PROT 0903 and 0905 centre on 172, eight sibling modules on 166, the rest on 160 - see [name-centering.md](../../reference/glitches/name-centering.md)) | 8 |
| 6 | camera cut, gate; replaces the caption with the actor record's attack name (`FUN_8003541C(.., 0x96, ..)`); spawns the fire tunnel | 99 |
| 7 | `0xC0`-frame pan, gate | 1 |
| 8 | gate; spawns the breath | 15 |
| 9 | gate; sets the creature's render flag and tint word (`+0x21C = 3`, red) | 8 |
| 10 | gate; stores depth `ctx[+0x6D0] = 0x800` and yaw base `ctx[+0x6DA] = 0x200`; its exit queues the walk clip | 24 |
| 11 | walk-in: `FUN_801D5854(7, 6)` every pass, holds on the range poll `FUN_8004E2F0(7, victim)`; lands the hit, turns the victim onto the creature (`0x801F756C`), re-runs the target-size framing `FUN_801F0348` and scales `ctx[+0x6D0]` by `3/2` while the victim stands (`0x801F75A0..0x801F75DC`); adds `scalar * 192` to the countdown | 16 |
| 12 | drains that countdown, then waits for the victim to settle; case 8 on the caster every pass, at that depth | 87 |
| `0xFF` | Done: case 8 on the caster once more (`0x801F76E0`) | - |

Arm 11's `3/2` depends on the victim's HP after the hit. The port applies that hit one pass later, so on arm 12's first tick the victim is still standing. Without a correction the first case 8 would frame on `0x1200` where retail's reads `0xC00`, and the shot would cover five sixths of its TR z gap on that pass where retail covers a third. The port passes the corrected depth to case 8, which reads `ctx[+0x6D0]` as it builds (`0x801D67C8`), instead of the value the host installed ahead of the tick (`BattleCamera::set_action_depth_raw`).

From arm 1 to the hit is `246` passes, the sum of arms 1 to 11, and `621` vsyncs
in the cast-sequence recording of spell `0x81` (arm 1 on vsync `431`, the
victim's HP on `1052`). The two numbers do not convert by one frame step: retail
runs `134` of those passes at step `1` (arms 1 to 3, and `68` of arm 6's `99`),
the first of arm 4 and `15` of arm 6 at `3`, and the rest at `4`. The module, not
a fixed stager script, therefore sets how long battle state `0x36` lasts. Arm details
are under [spawn reports](port-spawns.md#a-module-that-reports-its-spawns) and
[the summon-band camera](camera.md#summon-band-camera).

## Tick ABI: caster, victim, staging

| Datum | Where | Notes |
|---|---|---|
| ctx | `*0x8007BD24` | battle context |
| caster | `actor_table[ctx+0x13]` | `actor_table` = `DAT_801C9370` |
| victim | `actor_table[caster+0x1DD]` | the caster's target-slot byte |
| queued action | `caster+0x1DE` (category, `2` = Magic), `+0x1DF` (id) | read by dispatchers and trampolines |
| staged clip | `+0x1DA`, restage counter `+0x1DC` | the commit mirrors the id into `+0x1D9` (playing) and `+0x1DB` |
| clip loop count | `+0x1F4` | counts loops while a staged clip repeats |
| reaction map | `+0x1F1` knockdown, `+0x1F2`, `+0x1F3` Block | the victim's own ids, copied to its `+0x1DA` |
| HP / damage popup | `+0x14C` / `+0x10` | combo accumulator at `+0x00` |
| status / targetable | `+0x16E` | bit `4` skips a seat (Stone); bit `0x400` set by the turn steal |
| anim rate | `+0x21D` | `8` is normal |
| tint / render | `+0x0C` tint, `+0x04` prim word, `+0x21C` render flag | |
| party / monster count | `ctx[+0]` / `ctx[+1]` | see [below](#ctx0-is-the-party-count-not-the-actor-count) |
| return | `v0` | non-zero = busy, `0` = done |

### Caster and victim registers

The tick prologue derives caster and victim as above (958 at
file `+0x0438..+0x0460`, 960 at `+0x0B44..+0x0B6C`). The registers differ per module, so a patch has to check each one:

- 959 keeps the victim in `$s4`, written only by the derivation and the epilogue restore.
- 960 keeps it in `$s3`, derived once at `+0x0B6C`.
- 958's `$s1` holds the victim only until an arm reuses it, and its finale arm uses `$s1/$s3/$s4` (and `$s2`) for GPU-packet constants.

### Staging clips

The module drives clips through the actor anim channel
([battle-actor-rendering.md](../battle-actor-rendering.md#one-staged-anim-channel-actor0x1da)):
store the action id to `+0x1DA` and bump `+0x1DC`. Victim reactions are staged
from the victim's own reaction map (`lbu +0x1F1` stored back to its `+0x1DA`),
with Block (`+0x1F3`'s id) held through build-up phases. Caster stores take two forms, literal (`li <id>`) and stepper (`lbu +0x1DA; addiu; sb`). The
per-module walks are on
[monster-animation.md](../../formats/monster-animation.md#a-special-attack-can-be-a-chain-of-entries).

### Paired stage and confirm gates

A clip id can appear twice in a module, once where it is staged and once where the arm tests for it. 960's
phase-5 arm stages id `0x0D` per tick and holds the phase until
`lbu caster+0x1D9` equals the same literal (compare at file `+0x118C`, VA
`0x801F7B64`), ANDed with a progress check (`ctx[+0x22C]->+0x68 >= 0x90`). An
edit that remaps the stage without the compare stalls phase 5 forever
(probe-measured on a natural duel cast). 959's two gates compare `+0x1D9`
against `+0x1F2`, register to register, so id remaps do not affect them. 958 has no
caster-literal gate: its `+0x2134` gate is victim `+0x1D9` vs `+0x1F1`, and
the shared-tail gates compare the settle id `8`, which no cast stages.

### Victim of a monster cast

The victim is the target the AI's generic core picked. The monster AI's Delilas
arms (`FUN_801E9FD4`, `0x801EB7C0..0x801EB81C`) store only `+0x1DE = 2` and
`+0x1DF = id - 0x29`; `+0x1DD` keeps the generic core's party pick, so the
derived victim is a party seat.

### Attacker seat

The two bands pass different attacker seats to the damage wrappers. Player-Seru wrapper calls pass the
summon seat `7` as a literal (`addiu a1, zero, 7` at `0x801F74A8` in PROT 0903
and `0x801F8880` in 0910; the capture reads `a1 = 7` with `ctx[+0x13] = 0`).
Capture-class bodies pass the caster's seat: PROT 0959's three sites set
`a1` from `lbu a1, 0x13(...)` (`0x801F71E4`, `0x801F7A8C`, `0x801F7EB8`), and
its tick returns to `0x801F8838`, inside slot B, not to a 0898 arm.

### Party count in `ctx[+0]`

<a id="ctx0-is-the-party-count-not-the-actor-count"></a>

The two bytes bound disjoint halves of `actor_table`:

- **`ctx[+1]` is the monster count**, the fight's seated monsters. A downed monster stays counted, and an empty slot is not. The two party-wipe sweeps read it as the loop bound (`lbu a1,1(ctx)` at `0x8004B10C`, `lbu v0,1(ctx)` at `0x8005039C`) and index `actor_table[(i + 3)]` (`addiu v0,v0,3; sll v0,v0,2` at `0x8004B12C` / `0x800503B4`), the enemy row.
- **`ctx[+0]` is the party count.** `0x8004B3F0` reads it as the bound of a loop indexing `DAT_8007BD10[i]`, the per-seat 1-based party character id, and turns it into a `0x414`-byte party-record address: `v1 = DAT_8007BD10[i] - 1`, then the shift / add chain at `0x8004B430..0x8004B444` multiplies by `0x414` and adds `0x80084140`, reading `+0x6C0` off it. Only party seats have such a record.

The port counts the engine slots that hold a monster, not the active slots, and the battle entry clears every row past the fight's layout. A slot left active by an earlier fight would otherwise hold Theeder's and Gizam's arm-14 row poll forever.

Retail seats monster `k` at pool slot `3 + k` whatever the party size, and
leaves a small party's seats `1..2` empty (`FUN_800513F0`,
`addiu s0,s2,0x3` at `0x8005185C`). In the Tetsu tutorial's solo capture those
two slots are zeroed structs: HP `0`, `+0x16E` flags `0`, prim word `+0x04`
`0`. The port's seat mapping is under [what the port runs](port.md#retail-seats-in-the-engine).

### The seat-0 hardcode

<a id="the-seat-0-hardcode-and-where-it-does-not-hold"></a>

In the three exemplars every apply site loads `actor_table[0]` (`lw rX, 0x9370(base)`) instead of the derived victim: twelve sites in 958 (six clamp / write pairs), five in 959, two in 960 (`+0x17AC` / `+0x17DC`). In retail this has no effect, because a boss cinematic's victim is the party's seat 0. A mod that points the cast at a monster would damage the party's own seat 0 through these sites. The finale makes the same assumption: its dead-victim arm declares game over at once.

The rest of the band does not do this. The [AoE sweeps](damage.md#the-two-aoe-sweeps) index the table by their own loop counter and pass that seat as `a2`.
