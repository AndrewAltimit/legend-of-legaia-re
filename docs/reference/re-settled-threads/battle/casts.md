# Settled threads: Battle - Cast modules and the slot-B band

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [battle area's pages](../battle.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

How a cast or summon reaches its slot-B module, the band's identity, entry tables and trampolines, tick bodies, damage clamps, seats and spawn records.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [The earlier actor of a monster's walk is `DAT_8007BD00`](#the-earlier-actor-of-a-monsters-walk-is-dat_8007bd00)
- [The ring's element chip reads `-` or the Ra-Seru, and the gate is the equipment byte](#the-rings-element-chip-reads---or-the-ra-seru-and-the-gate-is-the-equipment-byte)
- [The summon-then-melee park trigger - the stale field is `+0x1DC` bit 2](#the-summon-then-melee-park-trigger---the-stale-field-is-0x1dc-bit-2)
- [The party cast trigger is a params stager](#the-party-cast-trigger-is-a-params-stager)
- [Player-summon presentation](#player-summon-presentation)
- [`summon.dat` / `readef.DAT` side-band streaming](#summondat--readefdat-side-band-streaming)
- [What a port owes the slot-B module band](#what-a-port-owes-the-slot-b-module-band)
- [How a cast reaches its slot-B module](#how-a-cast-reaches-its-slot-b-module)
- [What of a signature cast is data](#what-of-a-signature-cast-is-data)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| Which earlier actor did a monster's cast walk from? | resolved (`DAT_8007BD00`, the gauge panel's last member) | `disassembly` + `capture` | `FUN_801D8DE8`'s case `0x52` stores `DAT_8007BD10[ctx[+0x13]] - 1` there (`0x801D9094`), and the action seed's Spirit arm raises the panel (`0x801E2FDC`). It names the fitted seat on all nine captures that walk from an earlier actor. [Write-up](#the-earlier-actor-of-a-monsters-walk-is-dat_8007bd00). |
| Which creature seats do the directors still not carry? | resolved (the last three seat on their arm's pass) | `disassembly` + `capture` | PROT 0903, 0906 and 0908 poll the creature stream ahead of `jal 0x801F19EC` (Zenoir `0x801F6E20..0x801F6E28`), so the installer and the arm's stores land on the arm's pass. Seated as the phase reached the arm, the creature stood a pass early on the caster and took an extra advance; on the pass, Gimard's, Gizam's and Zenoir's `creature.csv` rows read retail's cursors (`0x86`: `4`, `16`, `32`). The seat pass's own length (retail three vsyncs, the engine one) is the frame span's. [cast-module.md](../../../subsystems/cast-module/notes-seru-late.md#prot-0908-zenoir) |
| Why does a full party's summon run step `2` into the flash where retail runs `3`? | resolved (it does not; a `0x32` drive hold counted in passes did it) | `capture` | Recordings of `battle_kor_spoon_strike` and `battle_tower_swordie_strike` with the `cost` column read `0x28`..`0x32` at `540..650` and the close-up's first two passes over `0x1FF`; retail drops to `2` twenty-two vsyncs into `0x34`, the engine twenty-one ticks in, its camera on retail's to the unit. Counted in passes, `0x32`'s drive wait runs eight (`24` vsyncs at step `3`) against retail's `15`; a CD read is wall-clock, so the port counts it in vsyncs. [battle-action](../../../subsystems/battle-action.md#state-0x32---summon---invoke) |
| Does the port grant the summons worn gear teaches? | resolved (it does now; it had no code for it) | `disassembly` + `capture` | `FUN_80042558`'s grant scan (`0x80042714..0x80042890`) and revoke scan (`0x80042894..0x80042990`) run in `crates/retail-exec` against `CharacterRecord::sync_equipment_summons`, byte-equal over whole records. [`retail-kernel-differential.md`](../../../tooling/retail-kernel-differential.md). |
| Who forbids the Ra-Seru chip, and where is it read? | resolved (bit `0x200` of `_DAT_8007BAC0`: two raisers, two readers) | `disassembly` | Battle init clears a word of exactly `0x200` and raises the bit for first monster `0xAF` (`0x800519C0..0x80051A04`); the formation roll raises it for `0x3D..0x3F` on map `0x0C` / `0x15` (`0x8005200C..0x8005205C`). The ring crosses the chip out at `0x801D12DC` and refuses its arm at `0x801D1448`; no other load of the word tests `0x200` ([battle.md](../../../subsystems/battle.md#the-ra-seru-forbidden-bit-of-the-special-battle-word)). |
| What makes a Ra-Seru chip render? | resolved | `disassembly` | Three gates in order, and only the third selects a mark: the member's own chip byte `ctx[+0x25F+member]`, then `+0x16E & 0x1000`, then the special-battle word `0x8007BAC0 & 0x200`. Three emitters draw the marks - `FUN_801DBC30` (`(0, 96)`, 64x16, CLUT `0x7704`, the red X), `FUN_801DBD04` (`(80, 96)`, 32x24, CLUT `0x770B`, the Rot stamp, over the Attack chip under `+0x16E & 0x38 == 0x38`) and `FUN_801DBEC4` (`(120, 96)`, 64x16, CLUT `0x7700`, the Curse plate, over the Ra-Seru chip under `+0x16E & 0x1000`) - all `POLY_FT4`, tag `0x09000000`, code `0x2C808080`, tpage 7, each early-out on `ctx+0x6CE`. See [`minigame-muscle-dome.md`](../../../subsystems/minigame-muscle-dome.md#what-makes-a-ra-seru-chip-render). |
| What does a cast cost? | resolved (MP, not AP) | `disassembly` | The cast path `0x801D1408..0x801D1528` writes the action queue `+0x1DF[0]`, sets `+0x1DE = 2` and `+0x1E7 = 9` and enters phase `0x46`; it spends no AP. The cost is the spell table's `DAT_800754C8 + id*12 + 3`, discounted by the character record's `+0xF4` ability bits `0x20` / `0x10`. See [`battle-formulas.md`](../../../subsystems/battle-formulas.md). |
| `0x801E6218` - the multi-cast sweep the port was said to be missing | resolved (the latch's fall-through tail, ported; nothing else enters it) | `disassembly` | It is the tail of the once-per-action teardown latch, entered only by falling through from `sb v0,0x6(s5)` at `0x801E6214`; a five-form reference sweep over 84 images finds nothing else that reaches it. Its multi-cast part is a widget unload loop (`jal 0x801D8DE8` at `0x801E62CC` / `0x801E62F0`, pair `(id, id - 4)`), not a separate sweep, and is ported (`done::done_band_capture_and_banner_sweep`, `battle_value_readout`). See [`battle-action-exit-gates.md`](../../../subsystems/battle-action-exit-gates.md#the-sweep-the-teardown-falls-into-0x801e62180x801e6368). |
| PROT 0955's six no-damage tick bodies | resolved | `disassembly` | White Shield multiplies the defence pair by 3/2 idempotently from `0x801C9348[seat-3]`; Power Charge adds `x >> 2` to ATK capped at 999 (`sltiu 0x3E8` at `0x801F74D4`); Melt Spray takes `(x + 9) / 10` off ten halfwords (the `0x66666667` reciprocal with `sra 2`, `0x801F8324..0x801F83E4`) and floors an exact zero at `1`, so a stat of `0` or `1` reads `1` after it; Void Accessories rolls one of three Goods slots off `record[+0x19B+slot]`, refunds through `FUN_800421D4` and rebuilds the bitfield with `FUN_80042558`; Kiss of Death is the row above; Terror Scream steals only the turn. Table in [`cast-module.md`](../../../subsystems/cast-module/routine-catalogue.md#the-twelve-bodies-the-trampoline-map-names). |
| Which of the capture bodies sharing a module image seat records nobody has placed? | resolved (each body names its own; PROT 0955's stager seats the two that draw) | `disassembly` + `capture` | Kiss of Death seats its lips and burst per arm; White Shield's arm 0 seats `0x801F93D4` and Power Charge's `0x801F972C`, each a twenty-byte record whose op `0x20` calls the cell's stager `FUN_801F9370` (arm 0 `0x801F93EC`, the shield; arm 1 `0x801F9744`, the aura); Melt Spray makes no spawn call. PROT 0951's Chaos Flare seats two runs of seven per arm. [details](../../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0955-white-shield-power-charge-melt-spray) |
| Which slot-B images write the actor stat block? | resolved (**eight**, not 0955's four) | `disassembly` | Eight of the 64 images write `+0x150..+0x16D`: 0940 (`0x801F78B8`), 0942 (`0x801F7D34`), 0943 (`0x801F6A04` - `0x801F69D8` there is the `0xB5` body's head table, not the writer), 0945 (`0x801F69F8`), 0954 (`0x801F6A58`), 0955's own cells, and 0925 / 0956 which touch `+0x16C` only. See [`cast-module.md`](../../../subsystems/cast-module/damage-draws.md#the-band-has-eight-stat-block-writers-not-one). |
| How many capture trampolines are there, and what keys a tick body? | resolved (21 trampolines / 48 arms; the key is a **pair**) | `disassembly` | The band holds 21 trampolines carrying 48 `(action id -> body)` arms over 32 distinct bodies. A body VA is **not** a key: `0x801F69D8` is a tick body in six different modules, so the seam is keyed `(entry, body)`. See [`cast-module.md`](../../../subsystems/cast-module.md#the-trampolines-are-their-own-port-and-one-cell-holds-six-spells). |
| Which routine applies a player-Seru module's magnitude? | resolved (the tick body, not the stager) | `disassembly` | The `0x801CF4EC` arms are `ctx+0x279` phase machines of 3396..7260 bytes, and the `actor+0x14C` write lives in them - in PROT 0910's case one call deeper still, in the applier `FUN_801F81DC` its tick reaches three times. The per-entry "data stager" is a different routine in the same image and carries no magnitude. Bodies in [`cast-module.md`](../../../subsystems/cast-module/routine-catalogue.md#the-player-seru-bands-tick-bodies-are-code-not-data). |
| Which player-Seru modules heal, and by what formula? | resolved (**three**: Vera and Orb in the base band, Spoon in the evolved one) | `disassembly` | PROT 0905 (Vera) restores `record[+0x729 + slot] * 0x20 + 0xE0`, clamped to the `+0x14C`/`+0x14E` pair, skipped at `HP == 0` or `+0x16E & 4`, and pushed to the popup accumulator as a **negated** value at `0x801F7D0C`. PROT 0911 (Orb) restores `(magic_level << 6) + 0x1C0` over the party row `actor_table[0..ctx[+0]]`. Both unlock a status cleanse at level `>= 3` (tier chosen through `0x801F6960`). The input is the per-magic **level** byte (ids `+0x705`, levels `+0x729` off `0x80084140`, matched on `actor[+0x1DF]`). PROT 0919 (Spoon) restores `(level << 7) + 0x380` over party seats `0..3`. Everything else in the base band subtracts. |
| How many phase stores does a player-Seru body make? | resolved (3..10, counting both store forms) | `disassembly` | Per module: 0903 4, 0904 6, 0905 4, 0906 8, 0907 10, 0908 6, 0909 6, 0910 5, 0911 3, 0912 6, 0913 5; eight of the eleven write the terminal `0xFF` through a pre-formed pointer. `0x801F69D8` is the tick arm for **six** of the eleven (0903 / 0904 / 0905 / 0908 / 0911 / 0912). A census keyed on the literal `0x279` displacement misses every store through a saved register and reads PROT 0908 as zero ([falsified](../../re-do-not-re-walk.md#battle--arts--level-up)). |
| What is actor `+0x1DC` at the cast band's reaction sites? | resolved (flag bits on the victim, a restage bump on the caster) | `disassembly` | On the **victim** it is a bitfield: PROT 0903 and 0904 `ori` bits `4` and `1` into it (`0x801F7548` / `0x801F755C`, `0x801F7E38` / `0x801F7E50`), and PROT 0906 and 0908 store `5` and `1` (`0x801F7438`; `0x801F7D28`, `0x801F7D54`, `0x801F7F58`). On the **caster** the same modules bump it (`addiu 1`, the restage trigger) at `0x801F7364..0x801F7374` (0903), `0x801F71AC..0x801F71C0` (0904), `0x801F6F50..0x801F6F60` (0906) and `0x801F77D8..0x801F77F4`, `0x801F79EC..0x801F7A04` (0908). "Nothing increments it" is [falsified](../../re-do-not-re-walk.md#battle--arts--level-up). |
| What does `ctx[+0]` count in a cast module? | resolved (the **party**, not the whole actor table) | `disassembly` | `0x8004B3F0` walks `DAT_8007BD10`'s party ids to form it, and `ctx[+1]` is the monster count. The `+0x1DD` group codes read against it: below 7 is one seat, `8` sweeps `0..ctx[+0]`, anything else sweeps `3..3+ctx[+1]` (PROT 0956 folds codes below 3 into the `8` case and skips the caster). |
| What escapes PROT 0906's phase-5 dispatch hole? | resolved (the stager's arm 2) | `disassembly` | The tick's arm 4 advances the phase byte into a slot its own table does not serve, and retail parks there busy until the **stager** runs: `0x801F783C..0x801F7858` is `ctx[+0x279] += 1`, reached as arm 2 of the seven-word head table at `0x801F69D8` (`7788`, `780C`, `783C`, `785C`, `7920`, `7964`, `79A8`). |
| What is PROT 0962's arrival predicate? | resolved (it arrives when the test reads **zero**) | `disassembly` | `bne v0,zero,<hold>` at `0x801F7C0C` and `0x801F7D08` holds the approach while `FUN_8004E2F0` returns non-zero, so a non-zero return is *not yet there*. `FUN_80050BB8` on that path is the separation nudge, not the approach step. |
| What gates each player-Seru arm's dwell? | resolved (measured per arm - and it is not one constant) | `capture` | Driving casts from pre-cast states gives per-arm dwell in module ticks for PROT 0903 / 0904 / 0905 / 0907 / 0908 / 0910 / 0911 and 0959. PROT 0907 holds 8 of its 16 arms identical across two fights and moves the other 7, so a single per-arm frame constant is the wrong model. `ctx[+0x6D8]` seeds 120 and drains one per tick on the player half and holds a constant 20 on the capture half. Tables in [`cast-module.md`](../../../subsystems/cast-module/timing.md#frame-gating-measured). |
| Do the Seru side-effect debuffs and the encounter boost profiles reproduce live? | resolved (yes, both, at measured magnitudes) | `capture` | A level-9 Seru debuff takes a monster's ATK from 17 to 14 on both halves - the documented 20%. Both boost profiles reproduce off a live fight: a random encounter's `[84, 17, 15, 14, 10, 30]` becomes `17 / 25 / 24 / 12`, and Gaza 2's `288 / 222 / 220` becomes `360 / 444 / 247`. Vera at level 3 restores 320 and Orb 640, matching their closed forms exactly; PROT 0908's splash reproduces `522 -> 130` (`/4`) and `541 -> 405` (`*3/4`). |
| Is `0x801F69D8` a routine in PROT 0943? | resolved (**no** - it is a head table) | `disassembly` | The five-word table at the image base is dispatched by the body at `0x801F6A04`: `sltiu v0,v1,5` at `0x801F6A70` bounds the index, `addiu v0,v0,0x69d8` at `0x801F6A80` forms the entry, `jr v0` at `0x801F6A94` takes it. The body runs `0x801F6A04..0x801F6EF4` and the MP-pair stores at `0x801F6D08` / `0x801F6D1C` are inside it, so citing `0x801F69D8` as the writer names the table that points at the writer. |
| Which routine owns each slot-B head table? | resolved (the one forming its address; 51 tables in 39 heads) | `disassembly` | The owner is the routine whose `lui 0x801F` + `addiu` builds the table's VA before its `sltiu` bound, not the nearest function start. The base table is the directly called tick's in 16 images, a trampoline-reached body's in 12, the stager's in 10 and 0955's trampoline's once; eleven heads stack a second or third table. 0918, 0946 and 0953 are the tick's (`0x801F8460`, `0x801F6ABC`, `0x801F6AC0`); 0941's base table is its `0xB9` body's, and its stager owns the second. Test `slot_b_head_table_owners_real`. [`cast-module.md`](../../../subsystems/cast-module/anatomy.md#image-anatomy-recovered-from-the-bytes) |
| Where does a slot-B module image's **highest** spawn record end? | resolved (its own move-VM program bounds it) | `disassembly` + `capture` (disc walk) | Walk the opcode widths to a terminator and round the end up to 4, because the records are word-aligned. `HALT` (arm `0x800232BC..0x800232CC`: `ori v0,v0,0x8` into actor `+0x10`) outranks an armed `0x19` / `0x1B` idle loop, the walk chains `[header][program]` rather than assuming one record per pointer, and where it dies with no terminator the last maximal `0x09 0x0FFF` WAIT it stepped over bounds the record. Every image that has a highest record bounds it; the residue misses **below** or lands on the end and never terminates above it. See [the layout](../../../formats/slot-b-module-layout.md#bounding-the-highest-record). |
| What gates each **capture-class** arm's dwell? | resolved for all fourteen trampoline arms; the drain is per arm | `capture` + `disassembly` | The countdown is drawn down by a **per-arm** multiplier of the scratchpad frame byte at `0x1F800393` - its product with `0x1F80037D`, twice it, or once it; no single product fits every arm (arms that read as constants 4 and 8 are `1x` and `2x` a byte reading 4). All fourteen are measured, one fight each (PROT 0943's `0xAB` twice), reading the single `jal 0x801F2160` site in PROT 0898 as one module tick; the last two need a caster with enough spell entries. Three arms park rather than gate and PROT 0950's arm 6 has no gate. Tables in [`cast-module.md`](../../../subsystems/cast-module/timing.md#frame-gating-measured). |
| Why do PROT 0943's `0x40` and PROT 0944's `0x53` fault before their first tick? | resolved (they do not - the fault is SCUS walking the caster) | `capture` + `disassembly` | Both stage clip `0x0B` on the caster (`sb 0x0B,0x1DA(s1)` at `0x801F6FBC` / `0x801F758C`), and the anim commit `FUN_8004AD80` resolves a staged clip by indexing the monster record's spell-entry offset array with it (`0x8004AF08..0x8004AF18`). Gobu Gobu's array holds ten entries, so index `0x0B` reads the record's name text as a pointer, an unmapped read. Forced on a twelve-entry caster both casts complete with zero unmapped accesses, walking arms 0..4 in 1, 9, 40, 8 and 32 ticks. No monster record's magic slots name either id, so both are casts retail never performs. |
| What writes the slot-B stage selector `_DAT_8007B64A`? | resolved (the field entity tick, off system flag `0x19`) | `disassembly` | A `gp`-relative sweep finds 14 accesses - 7 stores, 5 loads - where an absolute-address scan finds none. The value writer is the field entity tick `FUN_801DA51C`: it clears the byte at `0x801DA69C` (in the delay slot of a `jal 0x8003CE64`) and raises `1` at `0x801DA6A8` when system flag `0x19` is set, which the consumer then reads back. `1` pages extraction 967, the battle tutorial; `0` skips the load (`beqz` at `0x80052688`). Battle latches `3` at `0x801E6D2C`, right after `FUN_8003EC70(0x4A, 0)` pages 969 directly. Zeroing sites: SCUS `0x80046E74` / `0x800557AC` / `0x80056114`, field `0x801DA69C`, and both stage images at `0x801F7120`. |
| Which extraction entry does the slot-B pager's argument name? | resolved (`selector + 966`) | `disassembly` + `capture` | `FUN_8003EC70` computes `a0 + 0x381` in **raw TOC** space, and raw is extraction `+ 2` (measured across every TOC entry), so the pager's own index is extraction `a0 + 895`. The one site that hands it the stage selector, `0x8005269C`, passes `selector + 0x47`, so selector `n` pages extraction `n + 966`: `1 -> 967`, `2 -> 968`, `3 -> 969`, and `0` skips the load. The same algebra reproduces the band's other two call sites, `+0x28 -> 935 + i` and `-0x79 -> 903..913`. |
| What do PROT 0968 and 0969 do? | resolved (the two boss-stage modules, one function each) | `disassembly` | Neither is a cast module: none of the three PROT 0898 entry tables names them, and only the pager loads them. Each is one function over its whole image, a phase machine on `ctx[+0x289]` driving the first monster seat. 0968 (`FUN_801F69F4`, seven phases behind the table at `0x801F69D8`) is the arrival staging - camera walk, cue `0x20A`, banner, then a hand-back clearing the stage id at `0x801F7120`. 0969 (`FUN_801F69D8`, four phases, no head table) is the form transition - cue `0x20B`, the seat's HP `+0x14C = 1`, a two-position camera shake, then `FUN_8003ED04(0)`. [details](../../../subsystems/battle.md#what-the-two-boss-stage-modules-do-overlays-968--969) |
| `0x19` fallback approach drive - which anim-driver field does summon staging leave stale? | resolved (pinned + causally reproduced on the parked save) | `capture` + `disassembly` | [details ↓](#the-summon-then-melee-park-trigger---the-stale-field-is-0x1dc-bit-2) |
| How an enemy's signature cast picks the spell id it announces | resolved | `disassembly` | `FUN_801E9FD4`'s round-counter arm, `0x801EB7C0..0x801EB81C` (PROT 0898 file `0x1CFF0..0x1CFFC`): the round byte `ctx[+0x28A]` goes through the `0xAAAAAAAB` reciprocal, the arm returns unless `% 3 == 2`, then stores that remainder to `actor[+0x1DE]` (action category), loads the seat's byte from the formation cell `0x8007BD0C + seat`, and writes `actor[+0x1DF] = monster_id - 0x29` - the literal `0x2442FFD7`, with `sb v0,0x1DF(s4)` in the next `j`'s delay slot. Formation id `162` announces spell `0x79`, `163` `0x7A`, `164` `0x7B`, in the party spell table's own id space. See [randomizer.md](../../../tooling/randomizer.md#delilas-party-swap). |
| The party cast trigger `FUN_801DBF9C` - outcome producer or params stager? | resolved (a params stager; every Seru id takes the summon arm) | `disassembly` | [details ↓](#the-party-cast-trigger-is-a-params-stager) |
| Player-summon presentation - label, readout, hide, flashes, creature seat | resolved (ported behind the band's own seams) | `capture` + `disassembly` | [details ↓](#player-summon-presentation) |
| `summon.dat` / `readef.DAT` side-band streaming | resolved (entries + format) | `disassembly` | [details ↓](#summondat--readefdat-side-band-streaming) |
| How is a slot-B cast / summon module entered? | resolved (two link-time tables in PROT 0898; row = extraction - 903) | `disassembly` | The 32-slot cast-tick table `0x801CF4EC` behind `FUN_801F1ED4` (`jal` per arm, key `actor[+0x1DF] - 0x81`; called from the battle SM at `0x801E4B1C` / `0x801E4C7C` / `0x801E4CA8`), and the 64-word move-VM entry table `0x801F6734` copied into `gp[+0x714]` (`0x801E44C8` / `0x801E4630`) and called by move-VM op `0x20` (`jalr` at SCUS `0x80023764`). Both give `PROT extraction = 903 + row`, verified 13/13 and 12/12 against the extracted images. Most slot-B images carry no internal `jal`, so a call-graph walk attributes no dump to them. See [`cast-module.md`](../../../subsystems/cast-module.md#the-entry-tables-and-where-the-addresses-live). |
| How is a **capture-class** cast module's tick entered? | resolved (a third link-time table in PROT 0898, keyed on the spell record's sub-id) | `disassembly` | `FUN_801F2160` (0898 file `+0x23948`, sole caller `0x801E50C8` in the battle SM) reads `caster[+0x1DF]`, indexes the static spell table `0x800754C8 + id * 12`, takes the record's `+1` capture-class sub-id (`sltiu 0x20`) and jumps through 32 arms at `0x801CF56C`; arm `i` is a hard-coded `jal` into PROT `935 + i`. Most arms land on a per-spell trampoline (88..204 bytes) that re-reads `caster[+0x1DF]` and calls one body per spell id. It is not keyed `id - 0x81` like the cast-tick table. |
| Is the whole slot-B band mapped? | resolved (all 64 entries carry a `static-overlays.toml` row; 61 are dumped, and 0915 / 0926 / 0935 wait only on their extraction images) | `disassembly` | Function extents recovered by frame matching (prologue → the first `jr ra` whose delay slot restores the same frame); every `0x801F6734` row and every arm of both tick tables lands on a recovered head in its image and no other. The band holds 196 framed functions (1..8 per image), 25 images with internal `jal`s. The extraction test's pointer-resolution gate counts only references landing inside another mapped image, so references that legitimately leave an image (0898's data, the post-image `.bss`) do not hold PROT 0915 / 0926 / 0935 back. |
| Is `cutscene_str` (PROT 0970)'s 123 KB code gap un-dumped code? | resolved (a zero-filled reservation) | `disassembly` | `0x801D1878..0x801F1A00` is 32,793 zero words of 32,866 - a `.bss`-shaped hole. The image's real un-dumped code is about 1.3 KB. Recorded in [`disc-coverage.md`](../../../tooling/disc-coverage.md). |
| Is any of an enemy signature cast's choreography data-driven? | resolved (partially - the spawn layer is data in the art path's own record format; the lift and camera are module code) | `disassembly` | [details ↓](#what-of-a-signature-cast-is-data) |
| How many damage-clamp shapes does the slot-B cast band use? | resolved (**three**, and one module picks per hit) | `disassembly` | Over the 83 wrapper `jal` words in the 64 images, 79 of them inside a frame-matched function of the image carrying them: **70** take shape A (cap live HP, `sltu`, kills), **seven** shape C (cap `HP - 1`, `sltu` - neither kills nor heals), **two** shape B (cap `HP - 1`, signed `slt` - the two AoE stagers). Every shape-C site is a tick body or a body a tick calls. PROT 0910's applier picks its cap from its own slash counter at `0x801F8DAC` - `HP - 1` on slashes 1..3, live HP on slash 4 - so kill capability there is per **hit**, not per module. Image by image in [`cast-module.md`](../../../subsystems/cast-module/damage.md#the-three-clamp-shapes). |
| Where does a capture-class cast get its damage constant? | resolved (baked into the module image, not read from a table) | `disassembly` | Each capture-class module carries its own power constant as an immediate ahead of its wrapper call (read here for PROT 0966: `li a0,0x100` at `0x801F8EFC`; the other modules' values are the owning page's), so there is no per-spell power row to patch and no table to randomise - editing the number means editing that image. Per-module values in [`cast-module.md`](../../../subsystems/cast-module/damage.md#the-baked-power-constants). |
| Which slot-B images touch more than one seat? | resolved (two **stager** routines, and both subtract HP) | `disassembly` | PROT 0927's `FUN_801F85A8` sweeps the enemy row `actor_table[3 ..]` to `ctx[+1]` (`0x801F8718..0x801F87E0`) and PROT 0966's `FUN_801F8D64` the **party** row `actor_table[0 ..]` to `ctx[+0]` (`0x801F8FB4..0x801F8FC0`) - not the whole table. Each rolls a wrapper (`0x801F8758`, `0x801F8F08`), caps the roll at `HP - 1` with a signed `slt` (`0x801F878C`, `0x801F8F34`) and subtracts it (`sh 0x14c` at `0x801F87C4`, `0x801F8F6C`). A sweep wounds and cannot kill; the kill is the same image's tick. "Neither subtracts HP" is [falsified](../../re-do-not-re-walk.md#battle--arts--level-up). See [`cast-module.md`](../../../subsystems/cast-module/damage.md#the-two-aoe-sweeps). |
| How do the `0x801CF56C` capture-class arms reach a spell body? | resolved (through a per-image trampoline in six of them) | `disassembly` | Arm `i` is a hard-coded `jal` into PROT `935 + i`, and in six images the landing site is a **trampoline** of 88..204 bytes that re-reads `caster[+0x1DF]` and dispatches one body per spell id - PROT 0955 is the extreme case, a 20-word jump table serving six spells from one cell. Two power constants that looked missing are register reuse: PROT 0918 carries `0x12` at `0x801F8798` and PROT 0949 carries `0xC0` at `0x801F72F8`. See [`cast-module.md`](../../../subsystems/cast-module.md#the-trampolines-are-their-own-port-and-one-cell-holds-six-spells). |

### The earlier actor of a monster's walk is `DAT_8007BD00`

Grade: `disassembly` + `capture`. `FUN_801D8DE8`'s case `0x52` (the spirit-gauge panel, entry `0x48` of the jump table at `0x801CEB68`) stores `DAT_8007BD10[ctx[+0x13]] - 1` to `DAT_8007BD00` (`sb v0,-0x4300(v1)` at `0x801D9094`), the acting member's character index. The action seed's Spirit arm raises the panel (`li a0,0x52; jal 0x801D8DE8` at `0x801E2FDC`), so the byte names the last party member to act on a Spirit, the framing a monster's case-6 walk sets out from.

Over the ten captures whose walk start was once read off the frame, the byte names the fitted seat on all nine that walk from an earlier actor; the tenth, `battle_rugi_barra_windcutter_mid_cast`, walks off the prompt and reads no seat. No other RAM byte, as a seat, seat plus one, bit or actor pointer, agrees with the fits on more than eight. The harness reads it (`RetailBattle::gauge_actor`).

### The ring's element chip reads `-` or the Ra-Seru, and the gate is the equipment byte

*Status:* resolved. Evidence: `disassembly`, corroborated across twenty-nine states.

- **The chip.** `FUN_801D8DE8`'s case for record 10 (`0x801D8EC8..0x801D8F2C`) writes the chip's
  string pointer as `0x801F4B9E + char_id * 10` (the run `Meta` / `Terra` / `Ozma` at indices `1..=3`,
  a lone `-` at index 4) when `ctx[+0x25F + member]` is set, and the `-` entry when it is clear.
- **The gate's one writer** is the party battle-actor init `FUN_80053CB8` (`0x800541D0..0x80054270`):
  `lbu v0,0x761(v0)` off the `0x80084140` display alias, i.e. the live character record's `+0x199`,
  the Ra-Seru slot of the eight equipment bytes at `+0x196` - or `+0x760` (`+0x198`) on the arm
  character id `2` (Noa) takes.
- **States.** In every catalogued state the three gate bytes equal `(+0x199 != 0)` for the seated
  members: `0` in the sparring fight, `1` for Vahn from the Meta capture on, `0` for Noa beside Terra,
  all `1` at the level-99 Rage state.

Port: `engine-battle-hud::battle_magic_chip`.

### The summon-then-melee park trigger - the stale field is `+0x1DC` bit 2

*Status:* resolved. Evidence: `disassembly` (the driver pair `FUN_80047430` / `FUN_8004AD80` in
`ghidra/scripts/funcs/80047430.txt` / `8004ad80.txt`; the flinch staging at `0x80042124..0x80042170`
in `800402f4.txt`; the SM's `0x14` fallback stores at `0x801E32B0` / `0x801E32D4` in
`overlay_battle_action_801e295c.txt`) + `capture` (causal control / experiment replay on the parked
save `battle_gaza2_park_0x19_summon_melee`, probe
`scripts/pcsx-redux/autorun_gaza2_stale_flag_repro.lua` with write-watchpoints on `+0x1DA` / `+0x1D9`
/ `+0x1DC` logging writer PCs).

The field the summon staging leaves stale is the battle actor's anim event-flag byte `+0x1DC`, bit 2
(mask `0x4`), the **stage-idle-at-clip-end** flag - not a frame cursor or a clip-length latch.

1. The summon's hit stages Gaza's light flinch with `+0x1DC |= 4|1` (exit-to-idle + commit-now,
   `FUN_800402F4`); the flag is normally consumed at the flinch's natural end.
2. The boss's melee follows immediately: state `0x14`'s walk-less fallback stages the Move clip with
   `|= 1` first.
3. The tick's **event-path** commit clears only bits 0-1 (`andi 0xFC`; the natural-end path clears
   0-2, `andi 0xF8`), so the Move clip installs with bit 2 set.
4. At the Move cycle's first natural end (5 frames, rate 2, speed scale 8 → ~12 vsyncs) the tick sees
   bit 2 and stages idle over the queued clip (`sb zero,0x1da` at `0x80047B44`) instead of re-looping:
   pair `0/0`, idle per-tick speed 0, and `0x19` re-polls forever.

- **Control / experiment.** With the flag clear the bounce (state → `0x14`) loops the clip across its
  natural end (pair stays `1/1`) and arrives ~21 vsyncs later; re-arming bit 2 first reproduces the
  kill write from `0x80047B44` at exactly the first natural end, 12 vsyncs after engage, position
  frozen thereafter.
- **Visibility.** The park save reads `+0x1DC == 0` because the killing commit consumed the flag; it
  is only visible in flight.

Owning pages:
[battle-action.md](../../../subsystems/battle-action.md#the-stale-field-0x1dc-bit-2-the-exit-to-idle-anim-event-flag)
(mechanism); [monster-animation.md](../../../formats/monster-animation.md#playback) (driver + flag byte).

### The party cast trigger is a params stager

*Status:* resolved

`FUN_801DBF9C(party, spell_id)` runs at the end of state `0x29`'s wait for a party caster and only
writes the caster's action-parameter stream; no store touches HP, MP or a target. The outcome is the
streamed module's (`overlay_battle_action_801dbf9c.txt`).

- Two arms on `sltiu v0,a1,0x25`. At or above `0x25`: `actor[+0x1E0] = 9`, `+0x1E1 = 0x12`,
  `+0x1E2 = 0xFF`, return (`0x801DC064..0x801DC09C`). Below: index `0x801F4E64 + id - 1` selects an
  8-byte anim-pair list at `0x801F4EDC`, copied into `+0x1E0..` up to the `0xFF` terminator.
- Every player Seru id is `>= 0x25`, so every player cast - healing included - takes the summon arm.
  State `0x29` reads the sub-route back (`lbu v1,0x1e0(s3); li v0,0x9; bne` at `0x801E45EC`).
- The staged `0x12` is a cast-effect id, not a clip: the argument the summon band hands
  `FUN_801DC0A0` each frame while the caster's `+0x1D9` stays `9` (capture `gimard_summon_start`).
- Port: `BattleHostImpl::spell_anim_trigger` (engine-core, `// PORT: FUN_801DBF9C`) arms the stager
  on the summon arm; the `< 0x25` pair lists are read off the disc into
  `BattleState::spell_anim_pairs`.

### Player-summon presentation

*Status:* resolved

Read off the capture corpus and the summon band's disassembly:

- **No spell-name label for a party caster.** State `0x28`'s label block is skipped for an acting id
  `< 3` (`sltiu v0,v0,0x3; bne v0,zero,0x801e4460` at `0x801E43D8`); the mednafen `*_summon_mid_cast`
  display crops show the acting-actor plaque, the caster close-up or the flash's white and the
  additive burst, and no label. The party readout follows the hide: absent in every `0x33` / `0x34`
  crop and in `gola_gola` (`0x35`, all seats hidden), back under the caster in `vera` (`0x35`,
  stager phase 3, the caster's `+0x21C` cleared while the other seats stay `0xFF`).
- **The hide.** `0x34` zeroes the prim word and sets `+0x21C = 0xFF` on every party seat and every
  living monster (`0x801E4B30..0x801E4B6C`); the PCSX `gimard_summon_visible` / `_burning_attack`
  states read exactly that on slots 0..3 while the creature at slot 7 stays drawn; `0x36` restores.
- **The creature seat.** Slot 7 at `x=185, z=-2272` (caster `82, -542`) with the caster's facing on
  the idle clip at stager phase 6, then `z=-1606` on clip `1` at phase 11: it walks in from behind
  the party toward the target.
- **The two flashes.** Flash-in at `0x33` (additive, delay `0x14`, ramp `0x14` black → white, hold
  `-1`, id `1`) plus cue `0x63`; flash-out at `0x34` (additive, ramp `0x78` white → black, hold `1`).
  The `visible` state carries the flash-out actor finished (`+0x10 & 8`, hold counted below 0).
- **The duck.** `_DAT_8007B910` reads `161` against level `215` in both mid-cast states - the
  `75/100` floor of `0x35`, exactly.

Port: the summon band (`engine-battle-vm::battle_action::summon`), the stager and the hide / fade seams
(`engine-core::world::battle::cast_band`), both hosts' draw gates and `fade_prim` composition.

### `summon.dat` / `readef.DAT` side-band streaming

*Status:* resolved (entries + format)

The two `0x10800`-slot battle streaming files are extraction PROT 893 (`summon.dat`) and 894
(`readef.DAT`), both decoded. Parser `legaia_actor_formats::summon_readef`, disc-gated `summon_readef_real`.

- **Entries.** `FUN_800558FC` ignores its path string in retail (`_DAT_8007B8C2 != 0`, verified live)
  and consumes its 4th argument as a raw-TOC index: `summon.dat` = `0x37F`, `readef.DAT` = `0x380`
  (raw - 2 = extraction, the same offset as the overlay loaders' `param + 0x381`). The footprints
  divide into exactly 103 / 78 slots of `0x10800`. In `battle_gimard_tail_fire_a` the stream buffer
  at `*0x8007BD74` equals entry 894 slot 1, and slot 0's CLUT row / texture page match VRAM
  `(0,488)` / `(512,0)` byte-for-byte.
- **Slot selection.** `FUN_801E295C` case `0x32` maps action id → base slot: `3*(id-1)` for
  `id < 0x9A`, else `4*id + 0x63`; bit 7 selects the file. The applier `FUN_801F12D0` streams slots
  `base..base+3` (readef groups stop after `base+1` unless `base == 0x36`) and uploads CLUT rows +
  texture pages; `FUN_801F19EC` installs the final slot as the summon creature (via `FUN_80055468`).
  Summon group 0 (spell `0x81`) carries the "Burning Attack" record.
- **Per-turn seed.** `FUN_801DABA4` seeds the group base per turn (party `3*(char-1)`; enemy
  `3 * monster_record[+0x1C]`); the battle-end arms request `3*char+2` directly.
- **Aux slots.** The eight aux slots of readef groups 0..3 (slots `3c+1` / `3c+2`, c = Vahn / Noa /
  Gala / Terra) are the player art-animation `"ME"` stream archives, consumed by `FUN_8002B28C` out
  of the `*0x8007BD74` buffer (parser `legaia_actor_formats::me_archive`); the main-vs-base pick is per battle
  phase (turn staging vs battle-end win-pose staging). Loader `FUN_801F17F8` (raw TOC `0x380`, slot
  `* 0x10800`) has a single staging `jal` at `0x801F17A0`; the cast band originates no request of its
  own. Higher groups' aux slots are textures, the four ME archives, or a never-staged actor record
  (the aux-slot row in this area's table). The ME read is gated to party seats `0..2`, and a sweep of
  `DAT_8007BD10` over the state corpus finds char 4 at seat 1 in one battle, so group 3's archives
  are reachable.
- **Unenumerated:** the full `actor+0x1DF` id ↔ enemy-special mapping (the `map[actor+0x1df]`
  128-byte band). The Tail Fire capture is consistent with action id 1 → readef group 0.
- **CDNAME number space.** `#define` numbers are raw-TOC indices, a uniform -2 to extraction: every
  byte-pinned loader constant for a dev-named file equals the same-named define (`summon.dat` /
  `readef.DAT` `0x37F` / `0x380` = `bat_back_dat 895/896`), and semantic scoring over decidable
  blocks is 217/225 at -2 vs 209/225 at 0 (`scripts/asset-investigation/cdname_shift_analysis.py`).
  `legaia_prot::cdname::block_for_extraction_index` gives the retail-space name; the identities and
  exceptions are tabulated on the owning page.

Owning pages: [`summon-readef.md`](../../../formats/summon-readef.md),
[`battle-data-pack.md` § "ME" stream archives](../../../formats/battle-data-pack.md#me-stream-archives-readefdat),
[`cdname.md` § numbering space](../../../formats/cdname.md#numbering-space).

### What a port owes the slot-B module band

*Status:* resolved as a per-address verdict. Evidence: `disassembly`

Of the 65 catalogued addresses in PROT 0903..0966:

| Count | What |
|---|---|
| 58 | the module's `0x801F6734` move-VM spawn-stager entry |
| 6 | cast tick bodies reached from the module's own `0x801CF56C` trampoline |
| 1 | a framed routine nothing references |

By content:

- 45 are pure spawn choreography - an arm switch whose arms only call `FUN_80021B04` /
  `FUN_80050ED4` / `FUN_801DFDF0` / `FUN_80024E80` with a module-resident record and a scale literal
  - expressible as the spawn-record data layer.
- 13 carry game logic: two *stagers* apply damage (PROT 0927 through `FUN_801DD0AC(0x12, 7, seat)`,
  PROT 0966 through `FUN_801DD4B0(0x100, ..)`, each with the HP `+0x14C` clamp); four more write
  actor or `ctx` state.
- 7 are empty (`jr ra; nop`).

Owning page: [`cast-module.md`](../../../subsystems/cast-module/routine-catalogue.md#the-band-as-a-port-worklist)
(per-address table).

### How a cast reaches its slot-B module

*Status:* resolved. Evidence: `disassembly`

Both PROT 0898 tick dispatchers key the same 64-entry band.

| Dispatcher | Key | Table → PROT |
|---|---|---|
| `FUN_801F1ED4` | queued action id | `0x801CF4EC` row `id - 0x81` = PROT `903 + row` |
| `FUN_801F2160` | spell record's `+0x01` byte | `0x801CF56C` row `sub` = PROT `935 + sub` |

- `FUN_801F2160` has a single call site, `0x801E50C8`, in battle phase `0x70`'s hold.
- Data half: the spawn records the modules pass `FUN_80050ED4` / `FUN_80021B04` are recovered with
  the shared `summon_overlay` reader into an engine pool (`legaia_overlay_images::cast_effect_pool`), staged
  at both retail seams.
- Code half: module tick bodies are ported in `engine-vm` (`cast_module_ticks`, `cast_arm_ticks`,
  `seru_magic_ticks`, `cast_module_camera`); which modules' bodies and camera arms remain is
  listed per module on [`cast-module.md`](../../../subsystems/cast-module.md).

### What of a signature cast is data

*Status:* resolved (partially). Evidence: `disassembly`

A signature cast's spawn records are data; its lift is code.

- At all 15 / 41 / 24 `jal FUN_80050ED4` sites in PROT 0958 / 0959 / 0960 the record pointer `a2` is
  a module-resident constant and `a3` a scale literal; the records are the summon part-record shape
  the art path's `0x801F6324` prototypes use.
- Moving them into the art path is blocked by residency and capacity: the prototype table's 61
  entries are all populated, the module blocks sit above the slot-B base while the prototypes sit
  below it, and the battle overlay has 247 bytes of zero slack.
- The lift is `sb` into `+0x1DA` (16 / 6 / 8 sites) from the modules' phase arms, which no record
  can express.

Owning page:
[`cast-module.md`](../../../subsystems/cast-module.md#what-of-the-choreography-is-data-and-what-is-code).
