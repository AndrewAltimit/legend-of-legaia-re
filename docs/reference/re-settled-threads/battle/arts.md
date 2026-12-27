# Settled threads: Battle - Arts, commands and AP

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [battle area's pages](../battle.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

This page covers the command ring and the log of chosen commands, Arts and the Super / Miracle
chain, AP costs and Spirit. A *seat* is a slot of the battle actor table, and an *arm* is one case
of a jump table.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [Super / Miracle Arts trigger chain](#super--miracle-arts-trigger-chain)
- [Super Art connectors and physical inputs](#super-art-connectors-and-physical-inputs)
- [Runtime art-record lookup](#runtime-art-record-lookup)
- [Character-record HP/MP/AP pair order](#character-record-hpmpap-pair-order)
- [The Miracle marker](#the-miracle-marker)
- [Attack x2, the swing class and the apply-mode arms](#attack-x2-the-swing-class-and-the-apply-mode-arms)
- [AP cost of an art](#ap-cost-of-an-art)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| What does the code that starts a clip use the juggle byte `+0x1F7` for? | resolved (it chooses the first sound cue when the same clip restarts) | `disassembly` | `FUN_8004AD80` sets the cue cursor `+0x1F6` to `0` for every new clip (delay slot `0x8004AFD0`), or to `1` (`0x8004B05C`) if all of this holds: the entry is already playing (`bne` `0x8004AFCC`), `+0x1F7` is set (`0x8004AFD4`), and the entry is `+0x1EF` / `+0x1F0`, or `+0x1F3` on a party seat (`0x8004B010`) or with first cue `entry[+0x56] >= 0x64` (`0x8004B048..0x8004B050`). A juggled target hit again repeats its reaction without the first cue. The byte is the juggle counter itself. Port `clip_ladder::recommit_cue_cursor` ([battle-formulas.md](../../../subsystems/battle-formulas.md#the-commits-read-is-a-sound-cue-skip)). |
| Which arts directions does Rot disable? | resolved (Left `0x08`, Right `0x10`, Up and Down `0x20`) | `disassembly` | The tests are at `0x801D1E60..0x801D1F7C`, and each refused press plays cue `0x23`. The ring refuses Attack when the bits read `0x38` (`0x801D1560`), and Magic under Curse (`0x801D1434`). Port `rot_blocks` / `RingGates`. |
| How is the log of chosen commands laid out? | resolved (records `0x2B + 3n`, placed by the width of the name) | `disassembly` + `capture` | `FUN_801D388C` adds name, command and target through `FUN_801D5718` (records `n * 3 + 0x2B` at `0x801D3E38..0x801D3E48`, the three `jal`s `0x801D3E4C` / `5C` / `6C`). They are at `x = 16`, `name_w + 0x20`, `name_w + 0x60` (`0x801D3E8C` / `EA8` / `EC4`). Rows scroll through `170` / `146, 170` / `146, 170, 194` (`0x801D4540..0x801D4548`). A command that targets everyone uses record `0x3D` / `0x3E` (`0x801D4418` / `0x801D4438`). `party_basic_attack_vs_gobu_gobu` shows the case of one row ([`battle.md`](../../../subsystems/battle.md#the-commit-log)). |
| When does the confirmation screen `0x6E` appear, and where does `Reselect` lead? | resolved (after the last member who can act; back to that member) | `disassembly` + `capture` | Every place that confirms a command stores `0x6E` instead of `0x28` once `FUN_801DB81C` equals the party count. This is so for every party size, and no option changes it. When nobody can act, `Begin` stores it directly (`0x801D10A0`). `Reselect` is `FUN_801D388C(0x21)` -> `FUN_801D32BC(1)` (`0x801D4750`), and that member's Item is given back (`0x801D30BC`). The `party_basic_attack_vs_gobu_gobu` display list has the two `64 x 20` plates at `(84, 82)` / `(172, 82)`. Both hosts show the screen ([`battle.md`](../../../subsystems/battle.md#the-commit-confirm-screen-0x6e)). |
| How does `0x8007BAC0` restrict the commands of a special battle? | resolved | `disassembly` | Bit `0x100` forbids Item, `0x200` forbids magic, and the course is `((word - 1) & 0xFF) >> 4`. Two kinds of code write the word. SCUS battle init uses the first monster's id (`0x800519DC`; `0x8005200C` under mode `0xC`/`0x15`). The **arena** (`FUN_801CEA6C`) stores `0x101` / `0x111` / `0x321` over a zero at `0x801CEBA0` / `0x801CEBB4` / `0x801CEBC8` for story flags `0x536` / `0x537` / `0x538`, and the last match wins. An arena visit therefore forbids Item on every course and magic on the top one. There are 13 stores in 84 images, 5 of them clears, and five readers test for non-zero. `0x100` also controls the award code `0x801E7978` / `0x801E7B40`. |
| Where in the displayed list does a newly learned skill go? | resolved (into its place in the order, not at the front) | `disassembly` | Both lists are kept in **ascending** order: the party slot's learned Arts at `+0x74D` (selector `0x0B`) and the displayed skills at `+0x186` (`0x80041FB4`). Adding at the front would reverse both displays. |
| How does the AP gauge fill in battle, and what does a level-9 heal do to it? | resolved (`+8` per action, or `+32` for Spirit **instead**, plus damage taken; a level-9 light heal **doubles** it) | `disassembly` | The gauge is actor `+0x170`. State `0x50` of `FUN_801E295C` (`0x801E5D60..`) subtracts the art's cost, then adds the accumulator `+0x224 = 8` (`0x20` for a Spirit action), up to 100. A target that is hit gains `max(1, damage * 100 / maxHP)`, and the attacker gains nothing for the hit. Cure tier `4` of Vera / Orb / Spoon (`sll` at `0x801F7F2C` / `0x801F7E18` / `0x801F839C`) doubles the gauge of each cured seat, also up to 100. Reported by the_rabidsquirel (retail save-state testing; [every writer](../../../subsystems/battle-formulas.md#the-battle-ap-gauge---every-writer)). |
| What does an arts book teach, and to whom? | resolved (its **class** selects the character, its **tier** is the art id) | `disassembly` | At `0x80041FB4`, `FUN_800402F4` turns the class into a roster slot with `addiu v1,v1,-0xb` (`0x80041FC0`), so classes `11`/`12`/`13` are Vahn / Noa / Gala, and the ally that the player picked is never read. The tier byte is stored unchanged as the learned id by `sb s6,0x74e(a0)` at `0x80042064`, at the sorted position that the loop before it finds. In the nine book records Fire and Thunder `I`/`II`/`III` are `3`/`2`/`1` and Wind is `5`/`4`/`1`. These are art ids per character, not book levels. [`item-effect-table.md`](../../../formats/item-effect-table.md#arts-books-class-111213-the-tier-is-an-art-id) |
| What does the test `!= 4` mean in the loops that look for a selectable party member? | resolved (it is a **character id**, not an action state) | `disassembly` | `DAT_8007BD10` is the roster character id per slot: `FUN_801DA34C` reads it and subtracts one to find the character record (`0x801DA37C..0x801DA3B0`). `4` is the AI companion, so the loops leave out a member that the player does not command. No "removed / done" action state `4` exists ([falsified](../../re-do-not-re-walk.md#battle--arts--level-up)). |
| What are the two strings of automatic commands at record `+0x1A7` / `+0x1B7`? | resolved (a prepared queue and its backup) | `disassembly` | They are used when `DAT_8007BD04` is set, and `sltu(+0x156, +0x154)` chooses between them. The first falls back to `+0x77F` when it is empty. The second is filled with zeros and has **no** fallback (`beq` at `0x801DA4CC` into `0x801DA51C`). Writing back overwrites exactly one of them, and only if `+0x14C != 0` and `+0x1DE == 3`. The offset `0x5C8` of the save window agrees with the pair (`0x76F - 0x5C8 = 0x1A7`; the patcher's mask of performed Supers `+0x75D` is at record `+0x195`). |
| When does the log of chosen commands slide off the ring? | resolved (when a member's turn to choose ends or returns, never at the start of the round) | `disassembly` | The table at `0x801CE948`, at the end of the flow state machine, runs `FUN_801D5778`'s copy loops for steps `5`, `7`, `9`, `0x2A` and `0x30` (slide out, mode 0) and `0x2B`, `0x31` and `8` (slide in, mode 1). Begin (`0x24` / `0x29`) does nothing there. The movement is linear in `FUN_801D9BBC` over `ctx[+0x1C]`, set to `0x10` at `0x801D8904`. Engine: `battle_commit_log::LogLaunch`. |
| How are Super and Miracle Arts triggered? | resolved (all 15 Supers executed live) | `disassembly` + `capture` | [details ↓](#super--miracle-arts-trigger-chain) |
| Is there a second source for the directions of each art? | resolved (yes, the glyph strings of the arts-name table) | `capture` | The strings in the SCUS arts-name table (`DAT_80075EC4`) give every art's directional command exactly, and `legaia_art::ArtsOracle` reads them. Disc-gated tests check two other sources against them: the commands that `parse_record` decodes from the art-record file (`0x05C4` label), and the `directions`/`ap` columns of the hand-made game data (which found one error in the walkthrough: Hyper Elbow). |
| Why does the Arms command get wider with a weapon that does not suit the character? | resolved (the width is stored per character and weapon) | `capture` | Retail does not compare weapon classes at run time. The AP cost of the arm command is a byte for each (character, weapon) at `+0x74` of the weapon's swing record (`section[+0x04]`) in the player battle file: suitable `0x1E`, off-class `0x2A`, far `0x36`. `FUN_800557B8` copies it unchanged into the gauge data (`DAT_801C9360[char][0x0C]+0x74`) when a battle loads, and `FUN_801D388C` case 9 reads it to build the gauge. Checked against the bytes of all three player files; `legaia_patcher::weapon_specialty` randomizes it. See [`docs/subsystems/arts-command-gauge.md`](../../../subsystems/arts-command-gauge.md). |
| In what order are the HP/MP/AP pairs of the character record (`+0x104..0x110`)? | resolved (`(max, cur)`; all names corrected) | `disassembly` | [details ↓](#character-record-hpmpap-pair-order) |
| What is the battle command-flow byte `ctx[+0x06]`? | resolved | `disassembly` | It is the state of the *other* battle state machine, `FUN_801D0748`, which runs the menus. It is separate from the action state machine's `ctx[+0x07]`, although both use the same numbers. The dispatch is a tree of comparisons (`0x801D0C84..0x801D0DC8`). The states for making a choice are the decimal tens `30..120` (turn prompt / category menu / escape / item / magic / arts entry / target / target confirm / commit / attack-mode). The tutorial's hook table uses the same numbers: its nine used slots are those tens without the magic window. Engine mirror `engine-battle-menus::battle_flow`. [details ↓](../../../subsystems/battle.md#the-command-flow-byte-ctx0x06---what-the-hook-table-indexes) |
| What is the arts-name table's `+4` halfword (`DAT_80075EC4`)? | resolved (a constant per art that nothing reads) | `disassembly` | Eight places form the table's base. Following every load from them reaches only `+0` / `+1` / `+2` / `+8` / `+0xC` / `+0x10`, and a search for five forms of reference to `0x80075EC8` finds none. The values decrease with the position in the list (`60000` Miracle, `50000..30000` the elemental arts, `20000`, `15000..5000` by input count, `1` terminator). They are neither AP nor the number of inputs. |
| Where is the flag that halves AP costs? | resolved (character record `+0xF8`, bit `0x800`) | `disassembly` | It is accessory passive `0x2B` (*AP Used Down*) in the ability bits stored per character. The queue builder `FUN_801EED1C` tests it at `0x801EF364`, and the status panel `FUN_801D33D8` at `0x801D4520`. It is not a bit of the actor for one battle ([falsified](../../re-do-not-re-walk.md#battle--arts--level-up)). |
| Does Attack x2 use up the starter of a Super Art? | resolved (no) | `disassembly` | The comparison is `bne v0,a1` with `a1 = 1` at `0x801E3A4C`. The build loop marks an accepted art's starter `1` at `0x801EF788`, and `FUN_801EF9E4`, which replaces the end of the queue for a Super, marks `4` at `0x801EFBA8`. The doubling therefore never matches a Super's starter. See [`battle-action-queue.md`](../../../subsystems/battle-action-queue.md#the-retail-queue-builder-fun_801eed1c-and-super-applier-fun_801ef9e4). |
| What is `_DAT_8007BDB8`, the second condition that skips the gain of spell XP? | resolved (a word that is never set) | `disassembly` | The code tests it after it has searched for the spell's slot (`lw v0,-0x4248(v0)` / `bne` at `0x801DE4E0..0x801DE4E8`). A search of `SCUS_942.54`, every overlay image and every PROT entry for the word (literal, `lui` pair, `$gp` displacement `0xAA0`, base plus displacement) finds one other reference, the battle init's `sw zero,0xAA0(gp)` (`0x80055BD0` in `FUN_80055B6C`). It is `0` in every fight. [`battle-formulas.md`](../../../subsystems/battle-formulas.md#the-second-accrual-skip-is-never-raised) |

### Super / Miracle Arts trigger chain

*Status:* resolved (the matching code, the tables, the queue builder and the effect at run time
are all known). Evidence: `disassembly` + `capture`.

- **Saved chain.** `FUN_801DA34C` copies the saved chain from the char record `+0x76F` / `+0x77F`
  unchanged (`lbu +0x76F → sb +0x1DF`). The record therefore uses the queue's own codes
  (`0x0C/0x0D/0x0E/0x0F` = L/R/D/U, `0x1A` starter, `0x1B..0x32` art constants).
- **Builder.** `FUN_801EED1C` (battle overlay 0898, ActionSeed state `0x0C`) replaces runs of
  arrows with art constants and applies the Miracle replacement itself. Then it calls
  `FUN_801EF9E4`, which finds a Super and replaces the end of the queue. A Miracle is therefore
  always tested before a Super.
- **Super tables.** Indexed by `(actor slot, char index)`: find cells `[len][bytes]` at
  `0x801F6524 + char*65 + row*13`, replace at `0x801F65E8 + char*80 + row*16`. The first match is
  used.
- **Queue.** Exactly 16 bytes, `actor[+0x1DF..+0x1EE]`; `+0x1EF..` belongs to other data.
- **Verification.** The find / replace tables in memory match
  `crates/art/src/{miracle,super_art}.rs` byte for byte. The probe
  `scripts/pcsx-redux/autorun_super_art_queue_inject.lua` stops at `FUN_801EF9E4`, writes each
  Super's `find` bytes into the queue, sets the register with the char index, and reads the queue
  again at the return: 15/15 match exactly. Noa's Miracle and Vahn's Tri-Somersault, entered by
  hand, are the positive controls. `crates/parity/tests/super_art_queue_replace.rs` checks one
  library state per character taken after the replacement.

Owning page:
[battle-action-queue.md](../../../subsystems/battle-action-queue.md#the-retail-queue-builder-fun_801eed1c-and-super-applier-fun_801ef9e4).

<a id="super-art-connectors-and-physical-inputs---the-tokenizer-keeps-the-leading-arrows"></a>

### Super Art connectors and physical inputs

*Status:* resolved. Evidence: `disassembly` (`FUN_801EED1C` `0x801EF2EC..0x801EF858`) + `capture`
(reproduces a Tri-Somersault queue recorded in play byte for byte) + an independent table
(fourteen of fifteen walkthrough inputs agree).

The `0F` / `0E` "connector" directions in a Super's `find` pattern are the first arrows of the
arts themselves. The queue builder does not reduce a matched run of arrows to `19 <art>`.

- **Replacement loop.** On a full match it writes the starter over the run's **last** arrow
  (`sb v1,0x1df(v0)` at `0x801EF6F8`, `v1` = `FUN_801EFBFC`'s result `+ 0x18`), moves the rest up
  one slot (`0x801EF708..0x801EF750`) and inserts the constant after it (`0x801EF7A0`). The first
  arrows stay.
- **Direction.** It starts at the end (`s8` from 15 down, `0x801EF848`) and restarts at `s8 + 1`
  after every match, so runs can overlap.
- **Examples.** `↑↓↑` alone becomes `0F 0E 19 27`. Tri-Somersault's `19 27 0F 19 1F 0E 19 27` is
  what the seven-arrow input `↑↓↑↑↑↓↑` becomes (Somersault 0..2, Cyclone 1..4, Somersault 4..6),
  and the `0F 0E` at the start of the capture are Somersault's own first two arrows. Entering the
  three arts one after the other gives four arts and never triggers the Super.
- **Derived inputs.** Every retail Super's pattern has a unique shortest input of 7..=9 arrows
  (`legaia_art::tokenize::derive_super_input`). The walkthrough agrees on fourteen. Its six-arrow
  Dragon Fangs never performs Swan Driver, so the project's table has the seven-arrow form.
- **Use.** `--show-super-arts` shows each Super Art's real arrows (sixty bytes for all fifteen,
  not the ~330 of chain strings joined together).

Port: [`legaia_art::tokenize`](../../../../crates/art/src/tokenize.rs). Owning page (table + citations):
[art-data.md](../../../formats/art-data.md#super-arts).

<a id="the-runtime-art-record-chase---the-4-and-the---0x10-grid-origin"></a>

### Runtime art-record lookup

*Status:* resolved: `record(c) = *(*(DAT_801C9360[char]) + 0x58) + 4 + (c - 0x10) * 0xD0`, with
the name field at `+0x10` and the power bytes at `+0x24`.

- **The lookup** (`0x8004B6FC..0x8004B718`): `lui/addiu` forms `DAT_801C9360`, `lw` reads the
  per-character block, `lw +0x58` the array pointer, and `addiu s0,v0,0x4` gives the base.
- **What `s0` is the base of.** `FUN_8004AD80` uses `s0` three times. Each use multiplies the
  action constant by `0xD0` with the same `sll 1 / addu / sll 2 / addu / sll 4` sequence and then
  subtracts a constant:

| Site | Expression | Resolves to | Used as |
|---|---|---|---|
| `0x8004BBE8..0x8004BC10` | `s0 + 0xD0*c - 0xCF0` | `record + 0x10` | the art's display-name pointer (`sw` into `0x8007634C`/`0x80076344`) |
| `0x8004BC60..0x8004BC80` | `s0 + 0xD0*c - 0xCDC` | `record + 0x24` | the per-strike power bytes |
| `0x8004BCA0..0x8004BCC4` | `s0 + 0xD0*c - 0xCF6` | `record + 0x0A` | a byte passed to `FUN_8002B28C` |

- `0xD0 * 0x10 = 0xD00`, so each constant is `0xD00 - field_offset`. The array is indexed from
  constant `0x10`, and `s0` is the base of record `0x10` itself.
- `super_art_power` edits the same `+0x10` name and `+0x24` power offsets in the decoded
  `record0`. The runtime base and the file's `art_block_base` are therefore the same address, once
  in RAM and once in the file.
- `--show-super-arts` finds the names through this lookup. Before writing, it checks on each disc
  that all fifteen Super Art records have their own names at `+0x10`.
  requiring all fifteen Super Art records to have their own names at `+0x10` before writing.

### Character-record HP/MP/AP pair order

*Status:* resolved. Evidence: `disassembly`.

`+0x104` / `+0x108` / `+0x10C` are the effective **maxima**; `+0x106` / `+0x10A` / `+0x10E` are
the **current values**.

- **Three clamps.** The routine that adds up the stats ends at `0x80042CE4` with
  `lhu v1,0x104(s0)` / `lhu v0,0x106(s0)` / `sltu` / `sh v1,0x106(s0)`, repeated for
  `0x108`/`0x10a` and `0x10c`/`0x10e`. It limits the *second* halfword of each pair to the first.
- **The caps** (`0x80042C0C..0x80042C50`) differ per field: `+0x104` → 9999, `+0x108` → 999,
  `+0x10C` → 100, `+0x110` → 280, then 999 for five more. A cap of 100 on `+0x10C` is the AP
  maximum, which agrees with the order.
- **Regeneration while walking**, `FUN_801D0B90`, raises `+0x106` up to `+0x104`.
- **The same routine** writes `+0x104` again every frame from base stats plus %-passives, which
  would be impossible for current HP.
- **GameShark "Infinite HP"** codes hold `+0x106` at every character stride.
- A new save cannot show the order, because `cur == max` at the start.

Port: `legaia_save::HpMpSp` and every user of it have the `(max, cur)` order. The status screen's
AP gauge reads the current AP at `+0x10E`.

<a id="the-miracle-marker-is-an-equipment-byte"></a>

### The Miracle marker

*Status:* resolved (no code recognizes an input). Evidence: `disassembly` (+ `capture` for memory
cards, which agree)

- `ctx[+0x25F + slot]` has exactly one store in all dumps: `sb v1,0x25f(v0)` at `0x80054270`
  inside `FUN_80053CB8`, the SCUS routine that fills in the party's battle actors.
- The value is the character's Ra-Seru equipment byte: record-relative `+0x199`, or `+0x198` for
  roster character id `2` (`beq v0,a3` at `0x800541E4`; the weapon-index table `_DAT_8007B42C` =
  `2, 3, 2` names the *other* byte of the pair).
- The marker is a condition for all four special art records at `0x801EF4C8`, not only for the
  Miracle.
- On memory cards the byte is small, in a separate range per character, and zero for a member who
  has no Ra-Seru yet.

### Attack x2, the swing class and the apply-mode arms

*Status:* resolved. Evidence: `disassembly` + measurement

- `ctx[+0x16]` is written in two places, both in the strike loop and both only with the War God
  Icon (record `+0xF4 & 0x2000`): - at the end of the queue, `0x801E3A20..0x801E3A64` runs only
  while the counter is zero (`bnez` at `0x801E3A18`). It sets the counter to `1`, moves the strike
  cursor back to the start and rewrites every marked queue slot to `0x19`; - when a strike starts,
  `0x801E37AC..0x801E37BC` raises it, only if it is already non-zero (`beqz` at `0x801E37B4`). The
  first strike of the second round therefore sets it to `2`, the value at which the damage routine
  stops holding back the total
  ([`battle-action-queue.md`](../../../subsystems/battle-action-queue.md#the-war-god-icons-per-stage-bump)).
- Monster record `+0x1E` is the **swing class**, which says at which height a monster can be hit.
  It is read through `0x801C9348` by `FUN_801EED1C` (class `2` gets one low swing) and twice by
  `FUN_801EC3E4`. The test for a miss at its start (`0x801EC488..0x801EC554`) makes a party hit of
  the wrong class do nothing except set `ctx[+0x263]`. The check of the remaining hits uses it too
  (class `2` can be hit only with power bytes `0x01..=0x10`, class `3` only with `0x11..=0x15`).
- In the archive's 186 records the class is `0` x127, `1` x1, `2` x52, `3` x6, so both cases occur
  in ordinary play. Both copies in the damage routine apply it only when the target is a monster.

<a id="what-an-art-body-costs-in-ap"></a>

### AP cost of an art

*Status:* resolved (computed, not stored on the disc). Evidence: `disassembly`

`FUN_801EED1C` computes it:

- a multiplier `11` / `10` / `6` by the order in which the builder *reaches* the art (`0`, `1..3`,
  `>= 4`), which is not its position in the arts grid;
- halved before the multiplication under the actor's `0x800` flag (`srl` at `0x801EF378`);
- times the number of commands in the art;
- added to `actor[+0x224]` and subtracted from Spirit `actor[+0x170]` at `0x801E5D74`.

Port: `engine-battle::ap_gauge::art_spirit_cost`.
