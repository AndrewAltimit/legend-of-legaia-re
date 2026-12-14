# Settled threads: Battle - Records, tables and loading

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [battle area's pages](../battle.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

Character, monster, spell and item records, the battle loader and its packs.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [Stat growth-rate source](#stat-growth-rate-source)
- [Monster stat-record archive source](#monster-stat-record-archive-source)
- [Monster mesh + texture pool](#monster-mesh--texture-pool)
- [readef groups 19..21 and monster record `+0x1C`](#readef-groups-1921-and-monster-record-0x1c)
- [Growing a scene TMD pack member](#growing-a-scene-tmd-pack-member)
- [Dome ringside panel stills PROT 1221 and 1222](#dome-ringside-panel-stills-prot-1221-and-1222)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| What actually breaks a rebuilt PROT 0874 container at battle load? | resolved (a truncated pack) | `disassembly` + `capture` | `FUN_8001E890` does check integrity in its own frame, on one arm of three: with `gp+0x6AC` at `2` it reads the raw container back out of VRAM (`0x8005842C`, four rects from `(0x180, 0)`), re-sums every word at `0x8001E9C4..0x8001E9F4` against the boot sum at `gp+0x6B8`, and reloads on a mismatch. The guard covers the decompress **source** and the register-only arm (`bne v1, v0` at `0x8001E974`) skips it, so the gate's writers are what keep a clobbered pack unwalked. The "header size word" and the "decoded length" are one descriptor field; a rebuild cannot vary one alone. [`character-mesh.md`](../../../formats/character-mesh.md). |
| Which entry does the battle loader's VDF registration walk? | resolved (raw TOC 874 = extraction 872, `vdf`) | `disassembly` | It reads raw entries `873`+`874` (`etmd`+`vdf`) in one contiguous transfer, keeps the **second** half's base in `_DAT_8007B878`, and walks a flat `[u32 count][u32 offsets[count]]` pack there, handing each `base + offsets[i]` to `FUN_8001FBCC` at `0x80052584`. Its four constants `0x368..0x36B` are raw TOC `872..875` = extraction `870..873`, the whole `befect_data` block. The player-character pack is extraction 874 = raw `0x36C`, a *different* entry. Body in [`battle.md`](../../../subsystems/battle.md#battle-scene-loader-fun_800520f0). |
| `FUN_80043264` - how many equipment slots does it scan? | resolved (three, not eight) | `disassembly` | The counter starts at `li v1,0x5` (`0x80043284`) and runs while `slti v1,0x8`, so it walks `char +0x19B..+0x19D` - the three accessory ("Goods") slots of the `+0x196..0x19D` block. Row on [`functions/battle.md`](../../functions/battle.md). |
| Is the monster record's `+0x20` a per-monster death-immunity byte? | resolved (**no** - a double-width texture-page flag) | `disassembly` | `lbu a2,0x20(v0)` at `0x801F1D0C` hands it to `FUN_80055468`, which widens the model's VRAM rect from `0x20` to `0x40` halfwords at `0x800554E0..0x800554F4`; 37 of 186 records set it. PROT 0907 / 0908 / 0916 read the same byte as a "big model" resist proxy under the scripted-fight flag; it is not an immunity list ([falsified](../../re-do-not-re-walk.md#battle--arts--level-up)). |
| How large is the item bag, and what bounds a reader? | resolved (256 slots behind an **active window**) | `disassembly` | One 256-slot array at `0x80085958`, reached through five SCUS helpers that each check the window pair `gp[+0x2D2]` (start) / `gp[+0x2D4]` (end), with `gp[+0x2D6]` the count. `FUN_8004313C` is the sole writer of that pair: a page flag at `0x80084594`, a fourth-bank flag test and the party-id byte at `0x80084598` choose start `0` or `0x80` against end `0x100`, which is the "split bag" a lone character sees. A real three-member memory-card block carries items up to index 159; a 72-slot bound (a cheat page's display page, not a capacity) drops 88 of them. |
| Does the spell record's `+0x00` class byte reach the action seed? | resolved (yes - it moves the fold by 21 frames) | `capture` | The action seeder's Magic arm compares the byte against `0x14`, and flipping it moves the damage fold 21 frames in a driven cast. |
| Is the battle loader's model-pack pointer `*(gp+0x6BC)` sane at battle time? | resolved (**no** - the battle load reuses the block) | `capture` | Across the catalogued state population the pointer names the same heap block in 97 of 98 states; it is sane in 37 of 37 field states and garbage in 61 of 61 battle states. The unclamped registrar inside `FUN_8001E890` - `lw a0,0x6BC(gp)` at `0x8001EAFC`, count off `+0x00` at `0x8001EB10`, `jal 0x80026B4C` per entry at `0x8001EB4C` - is reached on all three arms of the `gp+0x6AC` fork, so nothing in its **own frame** keeps it away from such a block; the gate's writers do (the registrar-entry row). |
| How does the character-pack loader size its section buffers? | resolved (from the container header, so a rebuild cannot change the decoded size) | `disassembly` | `FUN_8001ED60` takes the section-0 and section-1 buffer sizes from the container header words held at `gp+0x69C` and `gp+0x6C8`, and the LZS decode is length-driven by the descriptor. A header-byte-exact rebuild whose decoded size differs therefore gets a **truncated** pack rather than a larger one. The battle loader itself reads neither: `*0x8007B878` is the `vdf` pack and `gp+0xA8C` the `etmd` pack. |
| What are PROT 1221 and 1222? | resolved (the party's ringside **reaction pair**) | `capture` + `disassembly` | Two headerless BGR555 stills, `0x28000` bytes each, uploaded as four 320x64 bands to VRAM `(384, 0)`; one is the cheering party and the other the dejected one, which is what the loader's index rule encodes - the variant is chosen from the lead character's live HP (`u16 0x8008480E < u16 0x80084824 >> 1`). See [`ringside-still.md`](../../../formats/ringside-still.md). |
| Is the model-pack registrar ever entered while `*(gp+0x6BC)` holds a reused block? | resolved (**no** - six routes, five entries, count 5 every time) | `capture` | Breakpointing `FUN_8001E890`'s entry, its gate, the registrar at `0x8001EAFC` and every `jal 0x80026B4C`, and write-watching both words, over a door warp, a boss fight resolving to the field, a field walk into an encounter, a cold boot into NEW GAME and a cold boot through CONTINUE into a card load: the routine is entered five times, always over `0x8014D53C`, and the registrar reads count 5 every time. The field-to-battle route enters it zero times. State `1` (register only) occurs solely with the field pack intact; states `0` and `2` always have the file read and the decompress between the gate and the registrar. |
| Can a RAM clobber of the resident PROT 0874 container trip `FUN_8001E890`'s checksum? | resolved (**no** - the sum is over VRAM) | `capture` | Forcing `gp+0x6AC = 2` reaches the sum arm; a genuine mismatch enters `0x8001EA08` and self-heals in about 45 vsyncs (clear the gate, `j 0x8001E900`, CD re-read, `gp+0x6AC := 1` at `0x8001EB0C`). Four XOR'd words of the resident container left the sum byte-identical (`0x7BF74962`), because it is taken over a `StoreImage` (`0x8005842C`) read-back of VRAM. Only VRAM at `(0x180 + 0x40i, 0)` or the boot sum at `gp+0x6B8` can break it. Probe `scripts/pcsx-redux/autorun_w5a_0874_clobber.lua`. |
| Does anything read the second 8x8 percentage block after the element-affinity matrix (PROT 0898 `0x801F5428`)? | resolved (no; dead data in USA, PAL and Japanese builds) | `disassembly` | Both address scans over every image (`--prot`) find no reference of any form to any of its 64 bytes. The matrix base `0x801F53E8` is formed at eight `lui` sites, including the Seru side-effect stager `FUN_801F3D3C` at `0x801F3E4C`, each indexing `atk * 8 + def` unchecked; no character, monster or summon cast element exceeds `7`, so no index reaches the block ([`battle-formulas.md`](../../../subsystems/battle-formulas.md#element-affinity-matrix-fun_801dd864-0x801f53e8)). |
| Is the player battle idle channel-delta encoded, like the readef "ME" bodies? | resolved (no - raw packed inline in `record[0]`) | `capture` | Each action entry in a player battle file's `record[0]` carries `[u8 parts][u8 frames]` at `+0xAC` then `parts * frames` raw 9-byte TRS records - the monster archive's own packing, no codec between disc and RAM. Entries tile the block: Vahn's slot 0 is 15 parts x 9 frames ending at `0x5CD`, slot 1 opens at `0x5D0`, and so on down the table (Noa's rig is 16 parts to Vahn's and Gala's 15). `battle_party_pose_live` byte-matches the disc stream against live PSX RAM at `record0_base + stream_off`. So an idle rewritten at its exact retail length leaves every later entry offset valid and needs no relocation. |
| Stat growth-rate source | resolved (validated + wired; core + opt-in jitter) | `capture` | [details ↓](#stat-growth-rate-source) |
| Monster stat-record archive source | resolved | `capture` | [details ↓](#monster-stat-record-archive-source) |
| Monster mesh + texture pool | resolved | `capture` | [details ↓](#monster-mesh--texture-pool) |
| Equipment stat-bonus table - slot model | resolved (slot model + passives) | `disassembly` | The stat-bonus table (`DAT_80074F68`, 8-byte stride) is decoded from `FUN_801CF650`/`FUN_801CF5D0` (`legaia_game_tables::equip_stats`): `+0`=INT, `+1`=ATK, `+2`=UDF, `+3`=LDF, `+4`=SPD (not AGL / evasion). Five `lbu`/add pairs at `0x801CF6C0..0x801CF72C`; `equip+0` lands on the *last* accumulator, out of sequence with `+1..+4`, which a linearised-C reading misses. AGL takes no equipment add at all. The four `+7` categories are Legaia's four weapon/armour slots (body/head/footwear exact by name; none of the 77 accessories appear in this table). Wired: `DiscEquipInfo` gates `EquipSession`'s per-character list. |
| What is per-character record `+0x131`, the second byte the new-game seed inits to 1? | resolved (nothing - it is write-only) | `disassembly` | `sb $v0, 0x6f9($s0)` at `0x800561C8` is its only writer on the disc; an opcode-decoding sweep for `lb` / `lbu` / `sb` at displacement `0x131` and at the four slots' block-relative `0x6f9` / `0xb0d` / `0xf21` / `0x1335` over SCUS + 80 based overlay images finds no reader, and no wider access spans `+0x130..+0x131`. Nor is `+0x9C` a rank counter: it is the Monsters Defeated word ([save-record.md](../../../formats/save-record.md#the-battle-records-words)). |
| What does item-effect flag bit `0x40` mean? | resolved (the descriptor's target side - set = the enemy party) | `disassembly` | Read once, at `0x801D18E0` in `FUN_801D0748` (PROT 0898), forked with `andi 0x20` at `0x801D18E8` into phases `0x5B` / `0x5D` / `0x64` / `0x66` (one enemy / all enemies / one ally / all allies); the spell table's `+2` byte runs the same ladder at `0x801D1C50` / `0x801D1C58`. The five carriers are the Point Card and the two summon-flute pairs. `FUN_801D0F1C` never reads the bit (see the falsified row). |
| What are PROT 1221 / 1222 (`other5` / `other6`)? | resolved (`int.tim` / `int2.tim` - the Muscle Dome's two ringside panel stills) | `disassembly` | [details ↓](#dome-ringside-panel-stills-prot-1221-and-1222) |
| What do the higher readef groups' aux slots carry? | resolved (no new kind - textures, the four ME archives, or a never-staged actor record) | `disassembly` | `FUN_801F12D0` is an 8-stage machine (jump table `0x801CF4CC`): stage 2 uploads slot `base` to CLUT row 488 / page `x = 512`, stage 4 uploads `base+1` to row 490 / `x = 640`, gated at `0x801F1500` / `0x801F150C` on `base >= 0x42 \|\| 0x0C <= base <= 0x36`. That gate partitions the file exactly: textures inside it, the four ME archives below it, and in the three excluded groups (`base` `0x39` / `0x3C` / `0x3F`, actions `0x14..0x16`) an actor record byte-identical to its `base+2` twin, which the applier never stages. See [`summon-readef.md`](../../../formats/summon-readef.md). |
| Can a scene TMD pack member be grown in place? | resolved (nothing outside the pack holds a byte offset into it - rebuild is the only cost) | `disassembly` + `capture` | [details ↓](#growing-a-scene-tmd-pack-member) |
| Why are Noa's battle-file sections 2 and 3 swapped against Vahn's and Gala's? | resolved (the file follows her record's equip bytes) | `disassembly` | The battle-file loader matches section `k` against record byte `+0x196 + k` (`FUN_80052770` case 4: `lbu v1,0x75E(v0)` at `0x800529D0`, `0x80084140 + (char - 1) * 0x414 + k`). Noa's record keeps her Ra-Seru in byte 2 and her weapon in byte 3, as the SCUS halfword tables say: weapon byte `0x8007B42C` = `2, 3, 2`, Ra-Seru byte `0x8007B424` = `3, 2, 3`. [`battle-data-pack.md`](../../../formats/battle-data-pack.md#descriptor-table) |
| What do the record's `+0x00` and `+0x04` hold across a captured level-up? | resolved (cumulative XP and the next threshold; one level, not four) | `disassembly` | `FUN_801E9504` compares the cumulative XP at `+0x00` with the threshold (`lw v0,0x5C8(s7)` / `sltu` at `0x801E9F68..0x801E9F70`, looping while it still reaches it), stores the next threshold to `+0x04` (`sw a2,0x5CC(v0)` at `0x801E9FA0`) and zeroes it at level 99 (`0x801E9698`). The captured `0x16D -> 0x2DA` is Vahn's L3 to L4 threshold beside a level byte `2 -> 3`, so the `+0x00` step `0x4F -> 0x73` is 36 XP, not a four-level jump. [`battle-round-loop.md`](../../../subsystems/battle-round-loop.md#captured-stat-growth-observations) |
| What is the character record's `+0x08` array? | resolved (spell experience; `+0x00` and `+0x04` are XP words) | `disassembly` | `FUN_801E70BC` compares it against the threshold table `0x8007656C` (`lw 0x5D0(v0)` at `0x801E7208`), so the array has a consumer ([the three parallel spell arrays](../../../subsystems/battle.md#the-three-parallel-spell-arrays)). |

### Stat growth-rate source

*Status:* resolved + validated + wired (core + opt-in jitter)

The per-character stat-grant source is static `SCUS_942.54` tables read by the level-up applier
`FUN_801E9504`.

- Parameter block `DAT_80076918`: per character (stride `0x3C`), 8 contiguous 6-byte sub-records
  `{u16 start, u16 max, u8 jitter, u8 row}`. `start` = base stat (Gala matches the new-game template
  on all 8); `row` selects one of 3 curves at `DAT_800769CC`.
- Per-level gain =
  `max(1, (max-start) * curve[row][level-1] / D + rand() % (2*jitter+1) - jitter)`, then caps.
  `D = 0x24C0`, the curve normalizer (each curve sums to `0x24C0`, so growth accumulates to exactly
  `max-start` by L99), for every stat but AGL, whose block divides by `0x18C0` (its own `0xA57EB503`
  magic at `0x801E993C`); AGL meets its `0x118` cap well before L99.
- Capture: a single-level step (Noa L2 → L3, the `noa_levelup_*` saves) has all 8 deltas within the
  core +/- jitter band; the `noa/gala_4_level_jump` observations are not usable for this check. Not
  the "Seru struct `+0x74`".
- Parser `legaia_game_tables::level_up_tables::GrowthTables::{char_params,level_gain_core}` (disc-gated).
- Engine: `StatGain` carries HP / MP + the six battle stats; `LevelUpTracker::with_growth_tables` +
  `BootSession` install per-character curves from the user's SCUS, and `apply_to_record` grows the
  record-side window then mirrors to live (a disc-gated boot test pins Noa's L2 → L3 core).
  `LevelUpTracker::with_level_up_jitter(seed)` draws one `BiosRand` `rand()` per stat per level on the
  unfloored core; it is off by default so determinism oracles stay bit-identical (bit-exactness
  needs the runtime BIOS-rand seed).
- The slots-1/2 XP-threshold correction is on the owning page.

Owning page: [`level-up.md`](../../../subsystems/level-up.md#stat-gains).

### Monster stat-record archive source

*Status:* resolved

The monster archive is **PROT entry `0867_battle_data`** (extended footprint; the 15.9 MB archive
lives in the entry's trailing-gap sectors). Retail-semantically it is the `monster_data` block: the
define `monster_data 869` names extraction entry 867 under the raw-TOC -2 correction
([`cdname.md`](../../../formats/cdname.md#numbering-space)).

- `FUN_800542C8` streams per-monster `0x14000` LZS slots at `(id-1)*0x14000`, each
  `[u32 dec_size][LZS]`, decoding to a block whose head is the `FUN_80054CB0` stat record.
- Record: name `@0x00`; battle-model TMD offset `@0x04`; HP `@0x0C`; MP `@0x10`; stat u16s
  `@0x0E/0x12/0x14/0x16/0x18/0x1A` (ATK / UDF / LDF / INT / SPD / AGL); rewards (XP / drop) inline at
  `@0x44..0x49`; magic count `@0x4A`; spell-ptr array `@0x4C`.
- Capture: live-battle PCSX-Redux watchpoint (`autorun_monster_record_source.lua`) - relative seek
  `(id-1)*40` sectors + `disc_read` CdlLOC → PROT.DAT `0x38AF000` = entry 867; three records match
  live actor stats byte-for-byte.
- Parser `legaia_actor_formats::monster_archive`; bridge
  `legaia_engine_battle::monster_catalog::catalog_from_monster_archive`, wired into
  `enter_field_scene`.

### Monster mesh + texture pool

*Status:* resolved

The monster's 3D battle model is a [Legaia TMD](../../../formats/tmd.md) embedded in each PROT 867
archive block at the offset in stat record `+0x04`; its texture / CLUT pool is at record `+0x08`.

- The TMD is installed at battle-actor `+0x230`; the `0x1C`-stride records `FUN_80049858` /
  `FUN_800495C8` walk are its object table. 186 of 194 slots parse cleanly.
- Pool layout (from the battle loader `FUN_80055468`): a `0x1E0`-byte region of fifteen 16-colour
  CLUTs, then a 4bpp page (always 256 rows tall, 128 or 256 texels wide; palette = `cba & 0x3F`).
  Byte-exact against pool sizes.
- The on-disc CBA / TSB are nominal defaults the loader relocates per slot, so the raw pool is not
  verbatim in a battle VRAM dump.
- Parser `legaia_actor_formats::monster_archive::{mesh, MonsterMesh::texture}`; CLI `--obj` +
  `--texture-png`; WASM `monster_mesh_*` + `monster_texture_*` accessors drive the enemy-table site
  page's per-row WebGL viewer.

### readef groups 19..21 and monster record `+0x1C`

*Status:* resolved-negative - nothing names them. Evidence: `disassembly` + disc census

Monster record `+0x1C` is the readef animation-group index, and no shipped record selects groups
19..21.

- Reader: the initiative scheduler `FUN_801DABA4` reads it record-direct (`lbu v1,0x1c(v0)` at
  `0x801DB098` / `0x801DB0C8`) and seeds the streaming applier's base slot with `3 * group`.
- Census over the 186 populated records: the byte stays in `0..=25` and never takes 1, 2, 5, 12, 19,
  20, 21 or 23; group 0 is the default.
- Second reader: the AI spell picker `FUN_801E9FD4` (`0x801EBB90`) compares the first enemy seat's
  byte against `0x17`; no shipped record satisfies it.
- Groups 19..21's duplicated actor records (slots 58 / 59 / 71 and 64 / 65 / 68 are byte-identical)
  are unreachable through the enemy path.
- Parser field `readef_group` in `legaia_actor_formats::monster_archive`.

Owning page: [`summon-readef.md`](../../../formats/summon-readef.md#which-monsters-name-which-readef-group).

### Growing a scene TMD pack member

*Status:* resolved - rebuild is the only cost. Evidence: `disassembly` (the walk) + `capture` (the disc-wide offset census)

Every external reference to a pack member is an index, so a member can grow if the pack is rebuilt.

- The mesh pool is the descriptor walk's registration order (`FUN_8001F05C` →
  `FUN_80026B4C(buf + offsets[i] * 4)`: `lw a0,0x4(s1)` / `sll a0,a0,0x2` / `jal 0x80026B4C` with `addu a0,s2,a0` in its delay slot, `0x8001F2AC..0x8001F2BC`, looping to the pack's count word at `0x8001F2D4`); placements name a pool slot; scene ANM records name a record
  number; the bundle's descriptors hold offsets into the bundle entry, not the separately streamed
  pack.
- Disc-wide, each of PROT 0639's members `106 / 107 / 108` word offsets occurs exactly once (in the
  pack's own table), the byte-offset form zero times, and the declared length `347476` zero times
  outside its chunk header.

Owning page:
[`man-relocation.md`](../../../formats/man-relocation.md#the-same-question-for-a-container-formatspack-growing-a-mesh-member).

### Dome ringside panel stills PROT 1221 and 1222

*Status:* resolved. Evidence: `disassembly`

Two 320x256 BGR555 stills in the dome's `other6` bundle, picked by a computed index that no literal
names.

- Streamed in four `0xA000` strips by `FUN_801F6B24` (PROT 0978) into VRAM `(384, 0)` (rect
  `0x801F735C`); `320*256*2` is the entry size exactly, the first five sectors a 16-line top pad.
- Selection: `addiu a0,s0,0x4c7` at `0x801F6C3C` with `s0 = (party slot 0 current HP < max / 2)`, so
  `int2.tim` is the below-half-HP variant.
- Corroboration: the overlay's dev path strings `h:\prot\field\other6\tim\int.tim` / `int2.tim`,
  selected by the same `s0`.

Owning page:
[`minigame-muscle-dome.md`](../../../subsystems/minigame-muscle-dome.md#inttim--int2tim---the-ringside-panel-stills).
