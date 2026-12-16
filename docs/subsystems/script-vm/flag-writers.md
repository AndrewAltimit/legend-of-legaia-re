# Field script VM: flag-bank writers and door records

Part of [the field script VM](../script-vm.md): battle-entry flags, native writers and the door-choreography record families.

## The entity SM's battle-entry flags

The field entity tick `FUN_801DA51C` writes four low system flags on its way
into a fight, in the state that copies the encounter record into the
formation cell (`0x801DA698..0x801DA6EC`):

| Flag | Write | Site |
|---|---|---|
| `0x19` | tested, and cleared when set; the stage-id byte `0x8007B64A` takes `1` | `0x801DA698..0x801DA6B0` |
| `0x13` | tested only | `0x801DA6C8` |
| `0x00`, `0x03` | set, while `0x13` is up | `0x801DA6D8` / `0x801DA6E0` |
| `0x35` | cleared on every entry (the join states 2 and 3 enter on) | `0x801DA6E8` |

`0x19` is the sparring tutorial's one-shot arm
([battle-command-flow](../battle-command-flow.md)). `0x13` is a mode rather than
a latch: the tail never clears it, so every fight entered while it is up
reports itself through `0x03`. The reader is a scene entry script on the
return from the fight - `cave01`'s install slice tests `0x03` (`70 03` at
`P1[0]` `+0x77`, behind a clear `0x142`) and spawns `P2[17]`, Terra's
after-battle coaching, whose first op clears the flag (`60 03`). `0x35` is the
victory latch the results sequencer raises on its results frame
(`FUN_8004E568`, `0x8004EECC`), so it reads "the last fight was won" from
that frame until the next entry.

Port: `World::apply_battle_entry_flag_tail` beside the tutorial arm in
`World::enter_battle`; the flags are `engine-battle::battle_tutorial`'s
`BATTLE_REPORT_ARM_FLAG`, `BATTLE_REPORT_FLAG` and
`BATTLE_ENTRY_CLEARED_FLAG`.

The executed script bytes at the Mt. Rikuroa post-Caruban beat live in a heap-resident carrier that is **not** the scene's asset-table bundle MAN: it is a second, plain MAN shipped as the type-3 chunk of a standalone `data_field_streaming` PROT entry (the chunk header is the ordinary sub-asset descriptor `[u24 size][u8 type=0x03]`; the payload parses with `legaia_scene_formats::man_section` like any MAN).
The resident copy byte-matches PROT `0157_rikuroa`'s chunk, and the story-flag `0x142` SET (`51 42`) it carries as a *beat* is the post-victory cutscene record `P2[50]`, whose C1 gate is `0x142` itself (the self-latching one-shot). The carrier's `P1[10..12]` hold the same `51 42`, but each is one arm of a `Clear`-labelled developer flag menu ([shipped scene scripts carry developer flag-setting menus](flag-bank.md#shipped-scene-scripts-carry-developer-flag-setting-menus)) - a nine-flag Set ladder and its mirrored Clear ladder, not the beat.
The carrier's records also pin **how** `P2[50]` runs: the boss stager `P1[3]` SETs the transient marker `0x289` (`52 89`) right before its battle-entry op (`3E FF 11`),
and the scene-entry system script `P1[0]` tests that marker on the post-battle scene re-entry (`72 89` at `+0x13A`) - its taken arm (`+0x7E6`: fade, BGM, `44 5C`) issues the op-`0x44` spawn of global record `0x5C` = `P2[50]`, C1-gate-checked by the dispatcher.
The same shape sits one branch level up: `P1[0]`'s first-arrival arm spawns `P2[43]` (`44 55`) while flag `0x2FB` is clear, and that record's own `52 FB` latches it.
The from-scratch engine executes this chain organically - the host re-runs the entry script on the battle-to-field mode edge (`SceneHost::tick`) and the spawned record's own script bytes land `0x142`; disc-gated oracle `engine-scene-host/tests/organic_beat_records_disc.rs`.
Thirteen retail blocks ship such a **streaming variant MAN** (extraction indices: `dolk2` 70, `rikuroa2` 122, `rikuroa` 157, `rayman` 201, `station` 228, `balden2` 320, `ropeway2` 339, `taiku` 373, `doman` 401, `taiku2` 427, `nilboa2` 648, `edbalden` 792, `eddoman` 817); for the v12-family dungeons (`rikuroa` / `dolk2`, whose own bundle is the MAN-less `count=4` form) the streaming carrier is the scene's **only** MAN.

`system_flag_census` (and the motion / op-`0x49` censuses) walk **every** carrier per scene - the bundle MAN plus the streaming variants, enumerated by `legaia_engine_scene::man_census::scene_man_carriers` - so the variant-resident writers surface: the `0x142` setters above, the `0x63A` beat writers. Disc-gated pins: `crates/engine-scene/tests/man_variant_carrier_census_disc.rs`. CLI: `legaia-engine man-scripts --scene <name> --variant <entry_idx>` targets a variant carrier directly (census rows tag them `VARIANT-MAN`); `--p2-gates` prints every partition-2 record's C1/C2 header gate lists + name (the `FUN_8003BDE0` spawn-condition surface the inline-op censuses cannot see).

Carriers are byte-unique, and every per-scene count depends on it.
No two MAN carriers on the disc share bytes, so walking every carrier of every
scene visits each MAN exactly once and a per-scene census is a partition of the
corpus. When that does not hold, one MAN reached through two scenes' windows
inflates every count over it by an amount no assertion inside the census can
see.

Entry size is what keeps it true: a scene block with no asset-table bundle of
its own (`gameover_data`) resolves no MAN, where an entry size read past its
end would present its neighbour `town01`'s MAN as a second copy under its own
name ([`prot.md`](../../formats/prot.md)). The Rim Elm renditions gating the opening one-shot `0x225` are the three real ones
(`town01` / `town0b` / `town0c`), each a distinct PROT entry at a distinct
start LBA. The property is asserted disc-wide by
`no_two_man_carriers_share_bytes_disc_wide`.

### Decode-coherence flag

The census walker desyncs inside unframed Shift-JIS dialogue and inline data tables, where text bytes alias the `0x50..=0x7F` flag ops
(the full-width digit run `82 54 82 4F` aliases `SysFlag.Set idx=0x482`; a repeating full-width `ＥＸＩＴ` label table aliases `64 82` clears).
Every census site therefore carries `GFlagSite::clean`: `true` only when at least `CLEAN_RESYNC_INSNS` instructions decoded error-free between the walker's last decode error (or record start) and the site.
The CLI prints `DESYNCED?` on non-clean rows - treat those as byte noise until verified by hand disasm or a live capture.
`0x482` is the worked case: all 37 of its census sites are non-clean text aliases (it is neither set by the `other7` pool nor cleared by the `edbalden`/`eddoman` epilogue variants), while the live-confirmed `0x142` writer arms decode clean.

<a id="native-flag-bank-writers-the-minigame-result-toggle-0x50a--the-0x5d6-negative"></a>

## Minigame result flags `0x50A` and `0x5D6`

The script censuses cover script-op operand spaces only. The bank's helpers are also called from **native overlay code**, and that space is statically enumerable: a decoded `jal`/`j` word is a property of the bytes, not of the load base (see [call-target-integrity.md](../../tooling/call-target-integrity.md)), so a disc-wide sweep of every call word targeting `FUN_8003CE08`/`_CE34`/`_CE64` across `SCUS_942.54` + every PROT entry, with the `a0` operand classified at each site (constant `li` vs computed), enumerates every native caller. Constant-operand story-flag writers exist in exactly one family: the mode-24 minigame overlays.

One computed-operand writer sets script-chosen story flags: the `4C D3` clock actor `FUN_801D2EBC` in PROT entry 0897 calls `FUN_8003CE08` with the expiry flag at `0x801D2F60` and with the below-threshold flag at `0x801D2F84`, both loaded from the save block (`+0x482`, `+0x480`). That is flags `0x396` and `0x15` in the Floating Castle and `0x4C7` in the Fortress collapse, and it is why flag `0x396` has a script test and clear but no script setter.

<a id="0x50a-is-the-won-the-last-minigame-session-result-toggle-of-the-sol-game-hall-venues"></a>

### `0x50A`: last minigame won

Its writers:

- **Muscle Dome** (PROT 0977, dev module `other6`; the file carries the mastering path `h:\prot\field\koin1\efect.dat`, pinning `koin1` as its host scene). The post-match settle routine CLEARs `0x50A` (`jal` at `0x801CE818`-based VA `0x801D0FF8`, file `0977+0x27E8`) and re-SETs it (`0x801D101C`) iff the win global `0x801D1ADC` is set - the overlay's `WIn on` / `WIn off` debug strings label exactly this pair. The same routine mirrors the battle-victory low flag `0x35`, SETs the per-class victory latches `0x130`/`0x131`/`0x132`, pays prize gold from the table at `0x801D1860`, and past round 13 grants item `0xCD` once, gated on flag `0x6CB`.
- **The dance overlay** (PROT 0980). Session setup SETs `0x50A` unconditionally (`0x801CF968`, file `0980+0x1150`) after decoding the song select from flags `0x133`/`0x134`/`0x135` (alt `0x428`) and clearing the three; the result path CLEARs it (`0x801CFF10`) when the performance misses its score goal. There is one dance image, not three "0978/0979/0980 variants": 0978 is `field_back_read` at slot-B base `0x801F69D8`, 0979 `field_battle_intro` and 0980 `dance` at the slot-A base, each with its own row in `crates/asset/data/static-overlays.toml`. The same code prints under all three labels only when 0978's footprint is over-read under the superseded entry-size expression.

The venue linkage closes the loop. `koin1` is the whole coin-games venue, not
one game's antechamber - its scripts carry three distinct mode-24 door-warps,
three sites each:

| operand | sub-id | destination | sites |
|---|---|---|---|
| `3E 67` | 3 | casino slot machine (PROT 0975) | `P1[54..56]` |
| `3E 68` | 4 | Baka Fighter (PROT 0976) | `P1[51..53]` |
| `3E 69` | 5 | the arena (PROT 0977) | `P1[9]` |

`koin3` carries `3E 6A` (sub-id 6, dance) at four sites. The rest of the `koin`
cluster - `koin1b`, `koin2`, `koin4`, `koin6` - carries no door-warp at all.
This is why one scene is both the Muscle Dome's host (the 0977 mastering path
`h:\prot\field\koin1\efect.dat`) and "the casino floor" whose BGM id `2018` is
named *Sol casino*: they are two doors off the same room.

On return from mode 24 the venue scene re-enters and its gates re-evaluate: `koin1 P2[9]` (C2=`[0x50A]`, spawns while set) is the returned-victorious beat, `P2[10]` (C1=`[0x50A]`) the default arrangement, and `koin3`'s `P2[9]`/`P2[10]` clean TESTs branch the same way. This is why the script census correctly reports no script writer: the writers are native code, resident only while the minigame overlay occupies slot A. Anchor test: `man_variant_carrier_census_disc.rs::koin_gates_0x50a_writer_less_0x5d6_self_latched` (`0x50A` stays *script*-writer-less).

<a id="0x5d6-the-koin4-c1-gate--p115-dialogposition-variant-is-a-script-self-latch"></a>

### `0x5D6`: script self-latch

`koin4` P1[15] sets the flag it gates on: behind the "If you have money, go inside / and buy something." line sit `48` (a one-byte no-op) and `55 D6`, followed by a coherent cross-context actor run - the same shape as the town01 P2[3] latch and flag 549. Its P2[3] twin carries the same block. A walk that stops at the record's first text segment never reaches it. The sweep of the other spaces is a negative for native writers:

- Script ops: two clean SETs (`koin4` P1[15] and P2[3]) plus the two `P1[15]` TESTs. A flag op encodes as opcode then operand (`55 D6`), so a raw scan for the little-endian id bytes `D6 05` finds nothing.
- Native code: zero constant-operand call sites disc-wide. Every computed-operand site is bounded elsewhere: the dispatcher's own `0x5x`/`0x6x`/`0x7x` arms (script space),
  the move-VM overlay-extension flag sub-ops `0x13`/`0x14`/`0x1C`/`0x1D` (operand = u16 at op `+4` in the move-record stream; disc-wide scan of that space is negative for both flags),
  the motion-VM op-7/8 census (negative), the party-select family (`0x10`+`n`, `n` in `0..=2`, at `0x801D2B1C`/`0x801D2E80`),
  the timer-expiry stager (flags staged from script operands into `0x800845C0`/`0x800845C2`, consumed at `0x801D2F60`/`0x801D2F84` - operands live in script space, covered by the raw scan),
  the tile-board event bases (script-embedded headers, see [tile-board.md](../tile-board.md)),
  and a menu-overlay record-driven SET (`0x801DC580`) whose operand table is PROT 0899 static data that contains neither flag id anywhere in the file.
- The one remaining writer is the debug flag editor resident in the field overlay: a pad-driven index cell at `0x801F2AA0` (steps `±0x80`/`±8`/`±1`, clamped to `0..=0xFFF`) with SET/CLEAR of the indexed flag on demand (`0x801EA52C`/`0x801EA4F8`) - it can write any flag, including these two, but only under the debug gate.

Verdict: `0x5D6` is a `koin4`-local self-latch, not the `0x482` class. The gated content (the `P2[3]` beat; the `P1[15]` `MoveTo`/camera/dialog variant) is reached by talking to the record that raises it - no debug editor required. The editor can still write it, as it can write any index.

<a id="door-choreography-record-families-the-0x00f-busy-mutex--the-jouind-per-visit-band"></a>

## Door flags

Two partition-2 record shapes in the Drake-castle cluster (`jouinc` `[43,18,60]`, `jouind` `[.,.,17]`) look
like story-gate families in the `--p2-gates` output but are **mechanism state, not story state**. Both rest
on the C1 polarity: a C1 flag **blocks the record while SET** (the one-shot mechanism, see
[`field-locomotion.md`](../field-locomotion.md) kind-1 triggers).

### The `0x00F` busy-mutex family

`jouinc` P2[2..59] (SJIS names `Ｊ０１`..`Ｊ５８`) and `jouind`
P2[0..1]/[6..9] are all gated `C1=[0x00F]`, and every record's **first op sets `0x00F`** (`50 0F`) while its
**last clears it** (`60 0F`) before parking on a `JmpRel -2`. `0x00F` is a transient low system flag (the
same band as the `0xB`/`0xC`/`0x18` interaction locks), so the C1 gate is a **mutual-exclusion lock**: no
door record spawns while another is mid-flight, and the running record cannot re-trigger itself. The body is
door-walk choreography, one record per castle door: an extended nibble-A conditional (`CC <door_actor> A1 0A
target`) branches on the door actor's local flag 10 (open state), the door actor animates (`CB` Animate) and
flips its local-flag pose bits, the player channel `0xF8` gets the `ExecMove 6` / `ExecMove 7` / `ExecMove 2`
walk-through sequence, and the room transition is a `36 00 80 xx` + `36 04 80 00` SceneFade pair (an
intra-scene reposition, not a `0x3F` scene change). The record names are door ids, not grid coordinates.

### The jouind per-visit door band `0x4BE..0x4C2`

`jouind` P2[10..13] are gated on the *story-numbered*
band but the band is **reset by `jouina` P1[0]** (entry script clears all five flags), so it is per-castle-
visit door/lift state, not chapter-persistent progress: P2[10]/P2[11] (each `C1=[0x4C1]`, i.e. live while
`0x4C1` is clear) are door choreographies that SET `0x4BE`/`0x4BF` respectively and share a first-use latch
`0x4C2` (in-body `74 C2` test-skip + `54 C2` set); P2[12] (`C1=[0x4C0,0x4C1]`) is a two-door camera cutscene
that one-shots itself via `54 C0`; P2[14] SETs `0x4C1`, retiring the whole family for the visit; and P2[13]
(SJIS name `セット`) re-applies the door-open visuals on entry by branching on `0x4BE`/`0x4BF`. All
sites are census-clean (`--system-flag-census`, scenes `jouina`/`jouind`/`jouine`).

### Sub-op widths the static walk depends on

A missing or wrong sub-op
*width* in the disassembler desyncs a linear walk even in clean non-dialogue
code, and a site hidden that way looks identical to "no writer exists". Before
trusting any "flag F has no script writer" verdict, confirm the ops *around*
the expected site decode with known widths. A sub-op family whose width
depends on the sub must be decoded per-sub, and the executing VM
(`legaia-engine-vm`, which decodes the raw stream and never consults the
disassembler) is the reference when the two disagree. A width defect in
`legaia_scene_formats::field_disasm::decode_subops` is static-walker-only: it corrupts
the `LinearWalker` consumers (`scene_destinations`, `scene_bgm_starts`,
`scene_fmv_triggers`, `scene_stager_installs`, `boss_stager_placements`, the
door randomizer's MAN edits) and leaves runtime behaviour alone.

The `0x4C` widths pinned from the raw asm (overlay base `0x801CE818`; the
port's mirror is the VM's `menu_ctrl` module):

| Sub-op | Advance | Evidence |
|---|---|---|
| `4C E4/E5/E7/E8/E9/EA/EB/EC/ED/EE` | per sub | The dispatcher's `param_2 + N` advances. `4C ED` (`_DAT_8007BA66` write) is `+3`. |
| `4C E0` / `4C E3` | +3 | Arms `0x801E306C` / `0x801E3108` (outer-`0xE` jump table at VA `0x801CF008`). Sub-0 leaves through the `addiu s8,s8,0x3` entry at `0x801E00B8`, sub-3 there or in the `j 0x801E00BC` branch-delay slot. Neither is a halt: the decompile's `goto LAB_801e00bc` folds both entries into the no-advance label. |
| `4C 80` | +3 | Nibble-8 switch. |
| `4C 81` (actor model + anim set) | +9, unconditional | `addiu fp,fp,9` at `0x801E1FC4`. |
| `4C 83` (rect tile fill) | +7 | Exit `addiu fp,fp,7` at `0x801E2130`. |
| `4C 85` / `8E` / `8F` (halt-acquire) | +5 on acquire | `li s7,5` at `0x801E21B8`, `addu fp,fp,s7` in the `beqz` delay slot at `0x801E21D4`. Only the predicate-failure path halts. |
| `4C 86` | +15 | `addiu fp,fp,0xf` in the `jal` delay slot at `0x801E21E8`. |
| `4C 8C` | +4 | Nibble-8 switch. |
| `4C 70` / `4C 71` | 6 bytes | Collision-grid wall paint, `FUN_801DE840` case 7. Sub-0 (`byte &= 0x0F`, clear walls) and sub-1 (`byte \|= 0xF0`, block all four sub-cells) ignore the mask and carry only the four range bytes. |
| `4C 72` / `4C 73` | 7 bytes | Sub-2 (`&= ~(mask << 4)`) and sub-3 (`\|= mask << 4`) consume a trailing mask byte. |

All sixteen `0x4C` outer nibbles decode in the disassembler except `B`, which
is undefined in retail (no `case 0xb`; the default arm halts) and stays a
decode error.

What each width protects, as worked cases:

- **`4C ED` and flag 549** (`0x225`, the Rim Elm opening one-shot). `town01`
  `P2[3]` SETs it from its own script bytes (`52 25` at body `+0x3`, the record
  its own C1 gates - the `P2[50]`/`0x142` self-latch shape). Without a width
  for the preceding `4C ED`, the walk reads `ED 01 52` as a phantom Clear and
  swallows the SET. Live confirmation: SET at `ra 0x801E3598`, VM offset
  `+0xF`. Anchor test `flag_549_writer_is_the_rim_elm_p2_3_self_latch`.
- Nibble `A` and the castle doors. The `CC 06 A1 ..` extended nibble-A
  conditional jumps pepper the jou-castle door records; a walk with no nibble-A
  decoder desyncs on every one, hides clean flag sites and mints phantom ones
  from the resync garbage.
- `4C 81` and `vozz` `P1[7]`. Each `CC 0B 81 ..` is the op's 10-byte
  extended form followed by `35 64 00 05` (a BGM op) / `4A 1E 00`
  (WaitFrames). A width one byte over swallows the follower's lead byte and
  mints a phantom `Clear 0x400`.
- **Nibble 7 and `town0c` `P1[0]`**, which runs three sub-0 clears in a row. A
  fixed 7-byte read mints phantom `SysFlag.Test` rows with absurd operands
  (indices `24`/`280`, jump deltas of `~7000` in a `0x242`-byte record) and
  hides the record's real gate logic (below).

Under the pinned widths the spine verdicts hold: `0x482` stays all-alias,
`0x50A` stays script-writer-less (with its clean `koin3` TEST readers), and
`0x5D6` is the `koin4` self-latch
([above](#native-flag-bank-writers-the-minigame-result-toggle-0x50a--the-0x5d6-negative)).

<a id="rim-elms-gate-paints-are-carried-by-an-object-record-not-an-entry-script"></a>

### Rim Elm's gate paints

The Rim Elm gate is not carried the same way in every rendition. `town0c`
holds it twice - once in its scene-entry `P1[0]` and again in `P0[20]` - but
`town01` holds it **only** in `P0[20]`, and that is not an entry script. It is
the gate object's own record, bound by the `.MAP` gate-0 kind-1 trigger at
tile `(23, 43)` and executed by the scene-init bind prologue (`FUN_8003A55C`),
which runs a bound record whose first opcode is `0x24`/`0x25` through this VM
until it yields, stalls, or reaches a dialog byte (the loop conditions are
listed below).

So nibble-7 deltas must be applied from the object-bind path as well as the
entry script; an engine that applies them only from the entry script leaves
`town01`'s south gate sealed in every story state. The paints themselves,
their `327`/`321` branch and the resulting grid are in
[`world-map.md`](../world-map/scenes.md#the-drake-round-trip-rim-elm---map01---cave01);
`engine-scene-host/tests/south_gate_disc.rs` pins all three states off the disc.

<a id="none-of-the-four-paints-ends-the-dispatch-slice"></a>

#### Paints and the dispatch slice

There is no label-call
idiom in the nibble-7 arms: all four subs perform an ordinary `return`, with
two different advances:

| Sub | Exit | Net |
|---|---|---|
| 0 (`0x801e1cb4`) | `j 0x801df8dc` / `addiu fp,fp,6` | `return pc + 6` |
| 1 (`0x801e1d28`) | `j 0x801df8dc` / `addiu fp,fp,6` | `return pc + 6` |
| 2 (`0x801e1d9c`) | `j 0x801e3624` / `addiu fp,fp,7` | `return pc + 7` |
| 3 (`0x801e1e20`) | `j 0x801e3624` / `addiu fp,fp,7` | `return pc + 7` |

`0x801e3624` is `move v0,fp` falling straight into the **function epilogue**
at `0x801e3628` (`lw ra,0x104(sp)` ... `jr ra`), not a shared continue label.
`0x801df8dc` is `j 0x801e3628; move v0,fp`, the same epilogue one hop earlier.
So every nibble-7 paint leaves `FUN_801de840`.

The slice continues because the **caller loops**. In the pre-run
`FUN_8003a1e4` the `jal 0x801de840` at `0x8003a4b8` sits inside a loop that
re-enters on the returned PC and breaks on only three conditions:

- the executed opcode was `0x21` (`li s4,0x21` at `0x8003a4a8`, tested by
  `beq s1,s4` at `0x8003a4c4`);
- the PC did not advance (`beq s2,v0` at `0x8003a4d4`);
- the **masked** next opcode is below `0x20` - `andi v0,s1,0x7f` then
  `sltiu v0,v0,0x20` at `0x8003a4ec`. The mask is `& 0x7F`, not a raw
  comparison, so wide-flag opcodes with the high bit set still continue.

A paint is none of those, so retail keeps executing the same record in the
same call. A paint modelled as a yield breaks the scene-entry install pre-run
one op later: the ropeway `P1[30]` NPC's `23 2A 70` seat sits two ops past its
clear-paint, and retail seats it at `(5440,14400)`. The executing port
(`legaia-engine-vm`, field `menu_ctrl` nibble 7) returns `Advance` with the
6/7 split. Not modelled: the tail's `FUN_8003cf04(actor_list, FUN_801dd9d4)`
lookup, whose hit gets actor `flags |= 8`.
