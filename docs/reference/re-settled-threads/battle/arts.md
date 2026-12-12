# Settled threads: Battle - Arts, commands and AP

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [battle area's pages](../battle.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

The command ring and commit log, Arts and the Super / Miracle chain, AP costs and Spirit.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [Super / Miracle Arts trigger chain](#super--miracle-arts-trigger-chain)
- [Super Art connectors and physical inputs - the tokenizer keeps the leading arrows](#super-art-connectors-and-physical-inputs---the-tokenizer-keeps-the-leading-arrows)
- [The runtime art-record chase - the `+4` and the `- 0x10` grid origin](#the-runtime-art-record-chase---the-4-and-the---0x10-grid-origin)
- [Character-record HP/MP/AP pair order](#character-record-hpmpap-pair-order)
- [The Miracle marker is an equipment byte](#the-miracle-marker-is-an-equipment-byte)
- [Attack x2, the swing class and the apply-mode arms](#attack-x2-the-swing-class-and-the-apply-mode-arms)
- [What an art body costs in AP](#what-an-art-body-costs-in-ap)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| What does the anim commit's read of the juggle byte `+0x1F7` decide? | resolved (where the re-staged clip's sound-cue track starts) | `disassembly` | `FUN_8004AD80` stores `0` to the cue cursor `+0x1F6` on every commit (delay slot `0x8004AFD0`) and `1` (`0x8004B05C`) when the staged entry is the playing one (`bne` `0x8004AFCC`), `+0x1F7` is up (`0x8004AFD4`), and the entry is `+0x1EF` / `+0x1F0`, or `+0x1F3` on a party seat (`0x8004B010`) or with first cue `entry[+0x56] >= 0x64` (`0x8004B048..0x8004B050`). A juggled re-hit replays its reaction without the first cue. It is not a counter or guard window, and it reads the juggle counter's own byte. Port `clip_ladder::recommit_cue_cursor` ([battle-formulas.md](../../../subsystems/battle-formulas.md#the-commits-read-is-a-sound-cue-skip)). |
| Which arts directions does Rot disable? | resolved (Left `0x08`, Right `0x10`, Up and Down `0x20`) | `disassembly` | `0x801D1E60..0x801D1F7C`, each refused press answered with cue `0x23`. The ring refuses Attack at `0x38` (`0x801D1560`) and Magic under Curse (`0x801D1434`). Port `rot_blocks` / `ring_arm_refused`. |
| How is the command-phase commit log laid out? | resolved (records `0x2B + 3n`, seated off the name's width) | `disassembly` + `capture` | `FUN_801D388C`'s commit arms land name, command and target through `FUN_801D5718`, seat them at `x = 16`, `name_w + 0x20`, `name_w + 0x60`, and scroll rows `170` / `146, 170` / `146, 170, 194`; an all-target commit logs record `0x3D` / `0x3E`. Settled at `0x801D3E38..0x801D3E48` (`n * 3 + 0x2B`), the three `jal`s `0x801D3E4C` / `5C` / `6C`, the seats `0x801D3E8C` / `EA8` / `EC4`, the rows `0x801D4540..0x801D4548` and the all-target records `0x801D4418` / `0x801D4438`. `party_basic_attack_vs_gobu_gobu` holds the one-row case ([`battle.md`](../../../subsystems/battle.md#the-commit-log)). |
| What does the `0x6E` commit-confirm screen gate, and where does `Reselect` land? | resolved (party-wide, after the last able member; one step back onto the last able member) | `disassembly` + `capture` | Every commit site stores `0x6E` instead of `0x28` once `FUN_801DB81C` equals the party count, for every party size and behind no option; with nobody able, the prompt's `Begin` stores it directly (`0x801D10A0`). `Reselect` is `FUN_801D388C(0x21)` -> `FUN_801D32BC(1)` (`0x801D4750`), and the dispatcher refunds the landing member's Item (`0x801D30BC`); the `party_basic_attack_vs_gobu_gobu` display list holds the two `64 x 20` plates at `(84, 82)` / `(172, 82)`. Both hosts stage it ([`battle.md`](../../../subsystems/battle.md#the-commit-confirm-screen-0x6e)). |
| What restricts a special battle's commands (`0x8007BAC0`)? | resolved | `disassembly` | Bit `0x100` bars Item, `0x200` bars magic, course = `((word - 1) & 0xFF) >> 4`. **Two** writer families: SCUS battle init keys on the first enemy monster id (`0x800519DC`; `0x8005200C` under mode `0xC`/`0x15`), and the **arena seeds the word itself**: `FUN_801CEA6C` stores `0x101` / `0x111` / `0x321` over a zero at `0x801CEBA0` / `0x801CEBB4` / `0x801CEBC8` on story flags `0x536` / `0x537` / `0x538`, last match winning - so a seeded visit bars Item on every course and magic on the top one. 13 stores over 84 images, 5 clearing. Five readers gate on non-zero; `0x100` also gates the award arms `0x801E7978` / `0x801E7B40`. |
| How does a learned skill enter the displayed list? | resolved (ordered insert, not head insert) | `disassembly` | Both list writers insert in **ascending** order: the party-slot learned-Arts list at `+0x74D` (selector `0x0B`) and the displayed-skill list at `+0x186` (arm `0x80041FB4`). A head insert would have reversed both displays. |
| How does the battle AP gauge fill, and what does a level-9 heal do to it? | resolved (`+8` per action, `+32` for Spirit **instead**, damage taken, and a level-9 light heal **doubles** it) | `disassembly` | Actor `+0x170`. State `0x50` of `FUN_801E295C` (`0x801E5D60..`) subtracts the art cost, then adds the accumulator `+0x224 = 8` (`0x20` for a Spirit action), capped at 100; the defender of a hit gains `max(1, damage * 100 / maxHP)`; and cure tier `4` of Vera / Orb / Spoon (`sll` at `0x801F7F2C` / `0x801F7E18` / `0x801F839C`) doubles each cured seat's gauge under the same cap. The attacker's own hit credits it nothing. First reported by the_rabidsquirel (retail save-state testing; [every writer](../../../subsystems/battle-formulas.md#the-battle-ap-gauge---every-writer)). |
| What does an arts book write, and to whom? | resolved (the **class** picks the character, the **tier** is the art id) | `disassembly` | `FUN_800402F4`'s arm at `0x80041FB4` turns the class into a roster slot with `addiu v1,v1,-0xb` at `0x80041FC0`, so classes `11`/`12`/`13` are Vahn / Noa / Gala and the ally the player picked is never read; the tier byte is stored verbatim as the learned id by `sb s6,0x74e(a0)` at `0x80042064`, into the sorted position the loop above it opens. The nine book records carry Fire and Thunder `I`/`II`/`III` = `3`/`2`/`1` and Wind = `5`/`4`/`1`, which is a per-character art-id space and not a book level. [`item-effect-table.md`](../../../formats/item-effect-table.md#arts-books-class-111213-the-tier-is-an-art-id) |
| What is the `!= 4` term in the battle selectable scans? | resolved (a **seat**, not an action state) | `disassembly` | `DAT_8007BD10` is the per-slot roster character id: `FUN_801DA34C` indexes it and subtracts one to reach a character record (`0x801DA37C..0x801DA3B0`). `4` is the AI-companion seat, so the scans are excluding a seat the player does not command. It is not an action-state byte, and no "removed / done" state `4` exists ([falsified](../../re-do-not-re-walk.md#battle--arts--level-up)). |
| What is the auto-command string pair at record `+0x1A7` / `+0x1B7`? | resolved (a staged queue and its backup) | `disassembly` | Gated on `DAT_8007BD04`; the band is chosen by `sltu(+0x156, +0x154)`. The primary leg falls back to `+0x77F` when its head is empty; the secondary zero-fills with **no** fallback (`beq` at `0x801DA4CC` into `0x801DA51C`). The write-back overwrites exactly one band and is guarded on `+0x14C != 0` and `+0x1DE == 3`. The `0x5C8` save-window delta corroborates the pair: `0x76F - 0x5C8 = 0x1A7`, and the patcher's performed-Super mask `+0x75D` lands at record `+0x195`. |
| When does the commit log glide off the ring? | resolved (on a member leaving or returning, never at round start) | `disassembly` | The flow SM's tail table at `0x801CE948` runs `FUN_801D5778`'s copy loops for steps `5`, `7`, `9`, `0x2A` and `0x30` (slide out, mode 0) and `0x2B`, `0x31` and `8` (slide in, mode 1); Begin (`0x24` / `0x29`) just exits. The glide is linear in `FUN_801D9BBC` over `ctx[+0x1C]`, set to `0x10` at `0x801D8904`. Engine: `battle_commit_log::LogLaunch`. |
| Super / Miracle Arts trigger chain | resolved (all 15 Supers live-executed) | `disassembly` + `capture` | [details ↓](#super--miracle-arts-trigger-chain) |
| Arts command sequence - independent source | resolved | `capture` | The SCUS arts-name table (`DAT_80075EC4`) glyph string is byte-exact ground truth for every art's directional command; `legaia_art::ArtsOracle` exposes it, and disc-gated contract tests validate both the best-effort PROT `0x05C4` `parse_record` command-decode and the curated gamedata `directions`/`ap` columns against it (one documented walkthrough error: Hyper Elbow). |
| Weapon-specialty arm width (off-class widens the Arms command) | resolved | `capture` | Not a runtime favored-class comparison. The arm command's AP cost is a per-(character, weapon) byte in the player battle file, at the weapon section's swing record (`section[+0x04]`) `+0x74` (favored `0x1E` / off-class `0x2A` / far `0x36`); LZS-decoded and copied verbatim into the runtime gauge (`DAT_801C9360[char][0x0C]+0x74`) at battle load by `FUN_800557B8`, read by gauge builder `FUN_801D388C` case 9. Byte-validated across all three player files; randomized by `legaia_patcher::weapon_specialty`. See [`docs/subsystems/arts-command-gauge.md`](../../../subsystems/arts-command-gauge.md). |
| Character-record HP/MP/AP pair order (`+0x104..0x110`) is `(max, cur)` | resolved (relabeled throughout) | `disassembly` | [details ↓](#character-record-hpmpap-pair-order) |
| Battle command-flow byte `ctx[+0x06]` | resolved | `disassembly` | The *other* battle SM - `FUN_801D0748`, the menu half, distinct from the action SM's `ctx[+0x07]` and overlapping its value space. Its dispatch is a compare tree (`0x801D0C84..0x801D0DC8`) whose selection band is regular decimal tens `30..120` (turn prompt / category menu / escape / item / magic / arts entry / target / target confirm / commit / attack-mode), which is what identifies it as the tutorial hook table's key: the nine live hook slots are that band minus the magic window. Engine mirror `engine-battle-menus::battle_flow`. [details ↓](../../../subsystems/battle.md#the-command-flow-byte-ctx0x06---what-the-hook-table-indexes) |
| What is the arts-name table's `+4` halfword (`DAT_80075EC4`)? | resolved (an authored tier constant with no reader) | `disassembly` | Eight sites materialise the table base; a delta-tracked walk of every load off them reaches only `+0` / `+1` / `+2` / `+8` / `+0xC` / `+0x10`, and a five-form sweep of `0x80075EC8` finds no reference. The values are a per-art tier ladder keyed to list position (`60000` Miracle, `50000..30000` the elemental arts, `20000`, `15000..5000` by input count, `1` terminator) - neither AP nor input count. |
| Where is the Spirit AP-halving flag? | resolved (character record `+0xF8`, bit `0x800`) | `disassembly` | It is accessory passive `0x2B` (*AP Used Down*) in the persistent per-character ability bitfield, tested by the queue builder `FUN_801EED1C` at `0x801EF364` and by the status panel `FUN_801D33D8` at `0x801D4520`. Not a per-battle actor bit ([falsified](../../re-do-not-re-walk.md#battle--arts--level-up)). |
| Does an Attack x2 consume the Super Art starter? | resolved (no - the starter survives) | `disassembly` | The compare is `bne v0,a1` with `a1 = 1` at `0x801E3A4C`: the build loop marks an accepted art's starter `1` at `0x801EF788` and the Super tail-replace `FUN_801EF9E4` marks `4` at `0x801EFBA8`, so a doubled ordinary attack tests against the wrong constant and leaves the Super starter standing. See [`battle-action.md`](../../../subsystems/battle-action.md#the-retail-queue-builder-fun_801eed1c-and-super-applier-fun_801ef9e4). |
| What is the spell-XP accrual's second skip `_DAT_8007BDB8`? | resolved (never raised) | `disassembly` | The accrual tail tests it after the spell-slot search (`lw v0,-0x4248(v0)` / `bne` at `0x801DE4E0..0x801DE4E8`). A sweep of `SCUS_942.54`, every overlay image and every PROT entry for the word (literal, `lui` pair, `$gp` displacement `0xAA0`, base plus displacement) finds one other reference, the battle init's `sw zero,0xAA0(gp)` (`0x80055BD0` in `FUN_80055B6C`): it reads `0` in every fight, and the skip is dead. [`battle-formulas.md`](../../../subsystems/battle-formulas.md#the-second-accrual-skip-is-never-raised) |

### Super / Miracle Arts trigger chain

*Status:* resolved - matcher, tables, builder chain and runtime effect all pinned. Evidence:
`disassembly` + `capture`.

- **Preseed.** `FUN_801DA34C` copies the saved chain from the char record `+0x76F` / `+0x77F` verbatim
  (`lbu +0x76F → sb +0x1DF`): the char-record chain uses the queue-space encoding directly
  (`0x0C/0x0D/0x0E/0x0F` = L/R/D/U, `0x1A` starter, `0x1B..0x32` art constants).
- **Builder.** `FUN_801EED1C` (battle overlay 0898, ActionSeed state `0x0C`) rewrites arrow runs to
  art constants and applies the Miracle replacement inline, then delegates the Super find →
  tail-replace to `FUN_801EF9E4`. Miracle-before-Super is structural.
- **Super tables.** Keyed on `(actor slot, char index)`: find cells `[len][bytes]` at
  `0x801F6524 + char*65 + row*13`, replace at `0x801F65E8 + char*80 + row*16`, first match wins.
- **Queue.** Exactly 16 bytes, `actor[+0x1DF..+0x1EE]`; `+0x1EF..` is neighbouring data.
- **Verification.** The resident find / replace tables match the modeled
  `crates/art/src/{miracle,super_art}.rs` byte-exact, and all 15 Supers are live-executed: the
  applier-entry injection probe `scripts/pcsx-redux/autorun_super_art_queue_inject.lua` breakpoints
  `FUN_801EF9E4`, writes the target Super's `find` bytes into the queue, retargets the char-index
  register, and reads the tail-replaced queue back at the return site - 15/15 byte-exact, with the two
  hand-driven combos (Noa's Miracle, Vahn's Tri-Somersault) as positive controls. One post-applier
  library state per character is re-checked by `crates/parity/tests/super_art_queue_replace.rs`.

Owning page:
[battle-action.md](../../../subsystems/battle-action.md#the-retail-queue-builder-fun_801eed1c-and-super-applier-fun_801ef9e4).

### Super Art connectors and physical inputs - the tokenizer keeps the leading arrows

*Status:* resolved. Evidence: `disassembly` (`FUN_801EED1C` `0x801EF2EC..0x801EF858`) + `capture`
(reproduces the in-the-wild Tri-Somersault queue byte-exact) + an independent table (fourteen of
fifteen walkthrough inputs agree).

The `0F` / `0E` "connector" directions in a Super's `find` pattern are the leading arrows of the
arts themselves: the queue builder does not compact a matched arrow run down to `19 <art>`.

- **Normalisation loop.** On a full match it writes the starter over the run's **last** arrow
  (`sb v1,0x1df(v0)` at `0x801EF6F8`, `v1` = `FUN_801EFBFC`'s verdict `+ 0x18`), shifts the tail up
  one slot (`0x801EF708..0x801EF750`) and inserts the constant after it (`0x801EF7A0`). The leading
  arrows stay.
- **Walk order.** The outer walk runs tail-first (`s8` from 15 down, `0x801EF848`) and restarts at
  `s8 + 1` after every match, so runs overlap.
- **Examples.** `↑↓↑` alone tokenizes to `0F 0E 19 27`. Tri-Somersault's `19 27 0F 19 1F 0E 19 27` is
  what the seven-arrow input `↑↓↑↑↑↓↑` tokenizes to (Somersault 0..2, Cyclone 1..4, Somersault 4..6);
  the capture's leading `0F 0E` are Somersault's own first two arrows. Laying the three arts end to
  end tokenizes to four arts and never triggers.
- **Derived inputs.** Every retail Super's pattern derives to a unique shortest input, all 7..=9
  arrows (`legaia_art::tokenize::derive_super_input`, searched over the chain arts' directions). The
  curated walkthrough table agrees on fourteen; the fifteenth (Dragon Fangs, printed as six arrows in
  the walkthrough) drops one and never performs Swan Driver, so the curated entry carries the
  seven-arrow form.
- **Downstream.** `--show-super-arts` draws each Super Art's real arrow string: sixty bytes for all
  fifteen, against the ~330 a concatenation of chain strings costs.

Port: [`legaia_art::tokenize`](../../../../crates/art/src/tokenize.rs). Owning page (table + citations):
[art-data.md](../../../formats/art-data.md#super-arts).

### The runtime art-record chase - the `+4` and the `- 0x10` grid origin

*Status:* resolved - `record(c) = *(*(DAT_801C9360[char]) + 0x58) + 4 + (c - 0x10) * 0xD0`, with
`+0x10` the name field and `+0x24` the power bytes.

- **The chase** (`0x8004B6FC..0x8004B718`): `lui/addiu` builds `DAT_801C9360`, `lw` the per-character
  block, `lw +0x58` the array pointer, `addiu s0,v0,0x4`.
- **What `s0` is the base of.** `FUN_8004AD80`'s own three uses of `s0` each multiply the action
  constant by `0xD0` with the identical `sll 1 / addu / sll 2 / addu / sll 4` chain and then subtract
  a constant:

| Site | Expression | Resolves to | Consumed as |
|---|---|---|---|
| `0x8004BBE8..0x8004BC10` | `s0 + 0xD0*c - 0xCF0` | `record + 0x10` | the art's display-name pointer (`sw` into `0x8007634C`/`0x80076344`) |
| `0x8004BC60..0x8004BC80` | `s0 + 0xD0*c - 0xCDC` | `record + 0x24` | the per-strike power bytes |
| `0x8004BCA0..0x8004BCC4` | `s0 + 0xD0*c - 0xCF6` | `record + 0x0A` | a byte handed to `FUN_8002B28C` |

- `0xD0 * 0x10 = 0xD00`, so each constant is `0xD00 - field_offset`: the array is indexed from
  constant `0x10` and `s0` is the base of record `0x10` itself.
- The `+0x10` name and `+0x24` power offsets are the same ones `super_art_power` edits off the decoded
  `record0`, so the runtime base and the file-side `art_block_base` are one address in two spaces.
- `--show-super-arts` chases the name through this chain; its planner re-proves it per disc by
  requiring all fifteen Super Art records to carry their own names at `+0x10` before writing anything.

### Character-record HP/MP/AP pair order

*Status:* resolved. Evidence: `disassembly`.

`+0x104` / `+0x108` / `+0x10C` are the effective **maxima**; `+0x106` / `+0x10A` / `+0x10E` are the
**currents**.

- **Clamp triple.** The stat aggregator's closing sequence at `0x80042CE4` is `lhu v1,0x104(s0)` /
  `lhu v0,0x106(s0)` / `sltu` / `sh v1,0x106(s0)`, repeated identically for `0x108`/`0x10a` and
  `0x10c`/`0x10e`: it clamps the *second* halfword of each pair to the first.
- **Cap ladder** (`0x80042C0C..0x80042C50`) is per-field, not a flat 999: `+0x104` → 9999, `+0x108` →
  999, `+0x10C` → 100, `+0x110` → 280, then 999 for five more. A 100-cap on `+0x10C` is the AP
  maximum, which corroborates the pair order.
- **Walk-regen** `FUN_801D0B90` bumps `+0x106`, clamping at `+0x104`.
- **The aggregator** rewrites `+0x104` per frame from base stats plus %-passives; a per-frame
  recompute cannot be current HP.
- **GameShark "Infinite HP"** codes write `+0x106` at every character stride - they pin the current.
- A fresh save cannot distinguish the orders, because `cur == max` at seed.

Port: `legaia_save::HpMpSp` and every consumer carry the `(max, cur)` order; the status AP gauge reads
the AP current at `+0x10E`.

### The Miracle marker is an equipment byte

*Status:* resolved - there is no input recognizer. Evidence: `disassembly` (+ `capture` for the card
corroboration)

- `ctx[+0x25F + slot]` has exactly one store in the dump corpus: `sb v1,0x25f(v0)` at `0x80054270`
  inside the SCUS party battle-actor seeding routine `FUN_80053CB8`.
- The value is the acting character's Ra-Seru equipment byte: record-relative `+0x199`, or `+0x198`
  for roster character id `2` (`beq v0,a3` at `0x800541E4`; the weapon-index table `_DAT_8007B42C` =
  `2, 3, 2` names the *other* member of the pair).
- The marker gates all four special art records at `0x801EF4C8`, not only the Miracle.
- Memory cards: the byte is small and per-character banded, zero for a member not yet bonded.

### Attack x2, the swing class and the apply-mode arms

*Status:* resolved. Evidence: `disassembly` + measurement

- `ctx[+0x16]` has two writers, both in the strike loop and both keyed on the War God Icon (record
  `+0xF4 & 0x2000`):
  - the end-of-stream refill at `0x801E3A20..0x801E3A64` runs only while the counter is zero (`bnez`
    at `0x801E3A18`), lifts it to `1`, rewinds the strike cursor and rewrites every marked queue slot
    to `0x19`;
  - the stage site's tail bumps it at `0x801E37AC..0x801E37BC`, only when it is already non-zero
    (`beqz` at `0x801E37B4`), so the second pass's first stage lifts it to `2` - the value that ends
    the damage kernel's carry arm
    ([`battle-action.md`](../../../subsystems/battle-action.md#the-war-god-icons-per-stage-bump)).
- Monster record `+0x1E` is the limb-vs-height **swing class**, read through `0x801C9348` by
  `FUN_801EED1C` (class `2` gets one low swing) and by `FUN_801EC3E4` twice: its head miss gate
  (`0x801EC488..0x801EC554`: a party hit of the wrong class does nothing but raise `ctx[+0x263]`) and
  its apply-mode look-ahead (class `2` connects only with power bytes `0x01..=0x10`, class `3` only
  with `0x11..=0x15`).
- Across the archive's 186 records the class reads `0` x127, `1` x1, `2` x52, `3` x6, so both arms
  are ordinary play. Both kernel copies gate everything on a monster target.

### What an art body costs in AP

*Status:* resolved - computed, not disc data. Evidence: `disassembly`

`FUN_801EED1C` derives it:

- multiplier `11` / `10` / `6` by the builder's *visit* ordinal (`0`, `1..3`, `>= 4`) - not the
  arts-grid display index;
- halved before the multiply under the actor's `0x800` flag (`srl` at `0x801EF378`);
- times the art's command count;
- accrued into `actor[+0x224]` and spent from Spirit `actor[+0x170]` at `0x801E5D74`.

Port: `engine-battle::ap_gauge::art_spirit_cost`.
