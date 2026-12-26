# Settled threads: Battle - Cast modules and the slot-B band

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [battle area's pages](../battle.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

This page covers the code behind casts and summons. A *slot-B module* is a code overlay that the
game loads into one fixed memory area, usually for one spell or summon; the 64 modules PROT
0903..0966 are called the *band*. A module has a *tick body*, which runs every frame and steps
through numbered phases (*arms*), and often a *stager*, which creates the visible parts from
*spawn records*. A *trampoline* is a short routine that picks a tick body by spell id.
*Capture-class* spells are the monsters' own special casts. A *seat* is a fighter's place in the
battle (0..2 party, 3 and up enemies), and `ctx` is the battle's main memory block. The *drain* of
a countdown is how much it falls per tick.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [`DAT_8007BD00` in a monster's walk](#dat_8007bd00-in-a-monsters-walk)
- [Element chip of the command ring](#element-chip-of-the-command-ring)
- [Trigger of the summon-then-melee softlock](#trigger-of-the-summon-then-melee-softlock)
- [The party cast trigger](#the-party-cast-trigger)
- [Player-summon presentation](#player-summon-presentation)
- [`summon.dat` / `readef.DAT` side-band streaming](#summondat--readefdat-side-band-streaming)
- [Port coverage of the slot-B modules](#port-coverage-of-the-slot-b-modules)
- [From a cast to its slot-B module](#from-a-cast-to-its-slot-b-module)
- [Data and code in a signature cast](#data-and-code-in-a-signature-cast)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| Which earlier actor did a monster's cast walk from? | resolved (the one named by `DAT_8007BD00`, the last party member shown in the gauge panel) | `disassembly` + `capture` | Case `0x52` of `FUN_801D8DE8` stores `DAT_8007BD10[ctx[+0x13]] - 1` there (`0x801D9094`). The code that prepares a Spirit action opens the panel (`0x801E2FDC`). The byte names the right seat in all nine captures in which the walk starts from an earlier actor. [Write-up](#the-earlier-actor-of-a-monsters-walk-is-dat_8007bd00). |
| Which summoned creatures did the port still place at the wrong moment? | resolved (the last three are now placed during the pass of the arm that places them in retail) | `disassembly` + `capture` | PROT 0903, 0906 and 0908 wait for the creature's data to finish loading before `jal 0x801F19EC` (Zenoir `0x801F6E20..0x801F6E28`). The creature is therefore installed, and positioned by the arm, on that same pass. With this order the `creature.csv` rows of Gimard, Gizam and Zenoir have retail's animation cursors (`0x86`: `4`, `16`, `32`). That pass takes three vsyncs in retail and one in the engine, which is a question of frame length and not of the creature. [cast-module.md](../../../subsystems/cast-module/notes-seru-late.md#prot-0908-zenoir) |
| Why did the engine advance two vsyncs per frame up to the flash of a summon with a full party, where retail advances `3`? | resolved (the difference came from a wait in state `0x32` that was counted in passes) | `capture` | In recordings of `battle_kor_spoon_strike` and `battle_tower_swordie_strike` the `cost` column reads `540..650` for `0x28`..`0x32`, and over `0x1FF` for the first two passes of the close-up. Retail drops to step `2` twenty-two vsyncs into `0x34`, the engine twenty-one ticks in, and the cameras then agree to the unit. The wait in `0x32` is a CD read, so it takes a fixed time: `15` vsyncs in retail, where eight passes at step `3` would take `24`. [battle-action](../../../subsystems/battle-action/states-attack-magic.md#state-0x32---summon---invoke) |
| Does the port give a character the summons that worn equipment teaches? | resolved (yes) | `disassembly` + `capture` | The two loops of `FUN_80042558`, one that grants summons (`0x80042714..0x80042890`) and one that removes them (`0x80042894..0x80042990`), run in `crates/retail-exec` against `CharacterRecord::sync_equipment_summons`. The whole records are equal byte for byte. [`retail-kernel-differential.md`](../../../tooling/retail-kernel-differential.md). |
| What forbids the Ra-Seru command in some battles, and where is that tested? | resolved (bit `0x200` of `_DAT_8007BAC0`, set in two places and read in two) | `disassembly` | Battle init clears the word if it is exactly `0x200` and sets the bit when the first monster is `0xAF` (`0x800519C0..0x80051A04`). The code that chooses the formation sets it for `0x3D..0x3F` on map `0x0C` / `0x15` (`0x8005200C..0x8005205C`). The command ring crosses the chip out at `0x801D12DC` and refuses the command at `0x801D1448`. No other read of the word tests `0x200` ([battle.md](../../../subsystems/battle.md#the-ra-seru-forbidden-bit-of-the-special-battle-word)). |
| What decides whether a Ra-Seru chip is drawn, and with which mark? | resolved | `disassembly` | There are three tests in order: the member's byte `ctx[+0x25F+member]`, `+0x16E & 0x1000`, then `0x8007BAC0 & 0x200`. Only the third selects a mark. The marks are drawn by `FUN_801DBC30` (`(0, 96)`, 64x16, CLUT `0x7704`, red X), `FUN_801DBD04` (`(80, 96)`, 32x24, CLUT `0x770B`, Rot stamp over the Attack chip if `+0x16E & 0x38 == 0x38`) and `FUN_801DBEC4` (`(120, 96)`, 64x16, CLUT `0x7700`, Curse plate over the Ra-Seru chip if `+0x16E & 0x1000`). All are `POLY_FT4`, tag `0x09000000`, code `0x2C808080`, tpage 7, and return early on `ctx+0x6CE`. See [`minigame-muscle-dome.md`](../../../subsystems/minigame-muscle-dome.md#what-makes-a-ra-seru-chip-render). |
| What does a cast cost? | resolved (MP, not AP) | `disassembly` | The code for a cast, `0x801D1408..0x801D1528`, writes the action queue `+0x1DF[0]`, sets `+0x1DE = 2` and `+0x1E7 = 9` and enters phase `0x46`. It uses no AP. The cost is `DAT_800754C8 + id*12 + 3` in the spell table, reduced by the ability bits `0x20` / `0x10` at `+0xF4` of the character record. See [`battle-formulas.md`](../../../subsystems/battle-formulas.md). |
| Is the code at `0x801E6218`, listed as a sweep for multiple casts, missing from the port? | resolved (no; it is the end of the code that closes an action, and it is ported) | `disassembly` | The code that runs once at the end of an action continues into it from `sb v0,0x6(s5)` at `0x801E6214`. A search of 84 images for five forms of reference finds no other way in. Its part for multiple casts is a loop that removes HUD elements (`jal 0x801D8DE8` at `0x801E62CC` / `0x801E62F0`, pair `(id, id - 4)`), ported as `done::done_band_capture_and_banner_sweep` and `battle_value_readout`. See [`battle-action-exit-gates.md`](../../../subsystems/battle-action-exit-gates.md#the-sweep-the-teardown-falls-into-0x801e62180x801e6368). |
| What do the six tick bodies of PROT 0955 that cause no damage do? | resolved | `disassembly` | White Shield sets the two defence values to 3/2 of `0x801C9348[seat-3]`, so a repeat changes nothing. Power Charge adds `x >> 2` to ATK, limited to 999 (`0x801F74D4`). Melt Spray takes `(x + 9) / 10` off ten halfwords (`0x801F8324..0x801F83E4`) and turns a zero into `1`. Void Accessories picks one of three Goods slots at `record[+0x19B+slot]`, returns the item through `FUN_800421D4` and rebuilds the bitfield with `FUN_80042558`. Terror Scream only takes the turn. Kiss of Death: [notes](../../../subsystems/cast-module/notes-enemy-casts.md#prot-0955-kiss-of-death). [Table](../../../subsystems/cast-module/routine-catalogue.md#the-twelve-bodies-the-trampoline-map-names). |
| In a module that serves several capture-class spells, which spell uses which spawn records? | resolved (each body names its own; in PROT 0955 a stager creates the parts of the two that draw a cell) | `disassembly` + `capture` | Kiss of Death creates its lips and burst in its own arms. Arm 0 of White Shield creates `0x801F93D4` and Power Charge `0x801F972C`. Both are records of twenty bytes whose op `0x20` calls the stager `FUN_801F9370` (arm 0 `0x801F93EC`, the shield; arm 1 `0x801F9744`, the aura). Melt Spray creates nothing. Chaos Flare in PROT 0951 creates two groups of seven per arm. [details](../../../subsystems/cast-module/notes-enemy-casts-late.md#prot-0955-white-shield-power-charge-melt-spray) |
| Which slot-B images write the battle stats of an actor? | resolved (**eight** images, not only the four cells of 0955) | `disassembly` | Eight of the 64 images write to `+0x150..+0x16D`: 0940 (`0x801F78B8`), 0942 (`0x801F7D34`), 0943 (`0x801F6A04`; `0x801F69D8` there is the table of the `0xB5` body and not the code that writes), 0945 (`0x801F69F8`), 0954 (`0x801F6A58`), 0955, and 0925 / 0956, which write only `+0x16C`. See [`cast-module.md`](../../../subsystems/cast-module/damage-draws.md#the-band-has-eight-stat-block-writers-not-one). |
| How many trampolines are there for capture-class casts, and what identifies a tick body? | resolved (21 trampolines with 48 entries; a body is identified by a **pair**) | `disassembly` | The 21 trampolines have 48 entries `(action id -> body)` for 32 different bodies. An address alone does **not** identify a body: `0x801F69D8` is a tick body in six different modules. The port therefore uses the key `(entry, body)`. See [`cast-module.md`](../../../subsystems/cast-module.md#the-trampolines-are-their-own-port-and-one-cell-holds-six-spells). |
| Which routine applies the damage or healing of a player's Seru module? | resolved (the tick body, not the stager) | `disassembly` | The entries of `0x801CF4EC` are routines of 3396..7260 bytes that step through the phases in `ctx+0x279`, and they write `actor+0x14C`. In PROT 0910 the write is one call deeper, in `FUN_801F81DC`, which the tick calls from three places. The stager is another routine in the same image and applies no damage. Bodies in [`cast-module.md`](../../../subsystems/cast-module/routine-catalogue.md#the-player-seru-bands-tick-bodies-are-code-not-data). |
| Which of the player's Seru modules heal, and by which formula? | resolved (**three**: Vera and Orb among the basic Seru, Spoon among the evolved ones) | `disassembly` | PROT 0905 (Vera) restores `record[+0x729 + slot] * 0x20 + 0xE0`, limited by the pair `+0x14C`/`+0x14E` and skipped if `HP == 0` or `+0x16E & 4`. It adds the value **negated** to the number shown on screen, at `0x801F7D0C`. PROT 0911 (Orb) restores `(magic_level << 6) + 0x1C0` for the party `actor_table[0..ctx[+0]]`. Both also cure status effects from level `>= 3` (kind chosen through `0x801F6960`). The level is the **level** byte of the spell (ids `+0x705`, levels `+0x729` from `0x80084140`, matched on `actor[+0x1DF]`). PROT 0919 (Spoon) restores `(level << 7) + 0x380` for seats `0..3`. All other basic Seru do damage. |
| At how many places does the body of a player's Seru module write its phase? | resolved (3..10, counting both forms of the store) | `disassembly` | Per module: 0903 4, 0904 6, 0905 4, 0906 8, 0907 10, 0908 6, 0909 6, 0910 5, 0911 3, 0912 6, 0913 5. Eight of the eleven write the final `0xFF` through a pointer computed earlier. `0x801F69D8` is the tick body in **six** of the eleven (0903 / 0904 / 0905 / 0908 / 0911 / 0912). A search for the literal `0x279` misses every store through a saved register and finds none in PROT 0908 ([falsified](../../re-do-not-re-walk.md#battle--arts--level-up)). |
| What is actor `+0x1DC` in the code where cast modules make a fighter react? | resolved (flag bits on the victim; on the caster an increment that restarts the clip) | `disassembly` | On the **victim** it is a set of bits: PROT 0903 and 0904 `ori` bits `4` and `1` into it (`0x801F7548` / `0x801F755C`, `0x801F7E38` / `0x801F7E50`), and PROT 0906 and 0908 store `5` and `1` (`0x801F7438`; `0x801F7D28`, `0x801F7D54`, `0x801F7F58`). On the **caster** the same modules add one (`addiu 1`) at `0x801F7364..0x801F7374` (0903), `0x801F71AC..0x801F71C0` (0904), `0x801F6F50..0x801F6F60` (0906) and `0x801F77D8..0x801F77F4`, `0x801F79EC..0x801F7A04` (0908). "Nothing increments it" is [falsified](../../re-do-not-re-walk.md#battle--arts--level-up). |
| What does `ctx[+0]` count in a cast module? | resolved (the members of the **party**, not all actors) | `disassembly` | `0x8004B3F0` counts the party ids in `DAT_8007BD10` to form it; `ctx[+1]` is the number of monsters. The target codes in `+0x1DD` use both: below 7 is one seat, `8` means `0..ctx[+0]`, and anything else `3..3+ctx[+1]`. PROT 0956 treats codes below 3 like `8` and leaves the caster out. |
| How does PROT 0906 leave phase 5, for which its own table has no entry? | resolved (arm 2 of the stager advances the phase) | `disassembly` | Arm 4 of the tick moves the phase byte to a value that its table does not cover, and retail stays there, busy, until the **stager** runs. `0x801F783C..0x801F7858` does `ctx[+0x279] += 1`. It is arm 2 of the seven-word table at `0x801F69D8` (`7788`, `780C`, `783C`, `785C`, `7920`, `7964`, `79A8`). |
| How does PROT 0962 test whether the approach has arrived? | resolved (it has arrived when the test returns **zero**) | `disassembly` | `bne v0,zero,<hold>` at `0x801F7C0C` and `0x801F7D08` continues the approach while `FUN_8004E2F0` returns a value other than zero, which means *not there yet*. `FUN_80050BB8`, called at the same point, only pushes fighters apart and is not the approach step. |
| How long does each arm of a player's Seru module last? | resolved (measured for each arm; there is no single constant) | `capture` | Casts started from states before the cast give the duration of each arm in module ticks for PROT 0903 / 0904 / 0905 / 0907 / 0908 / 0910 / 0911 and 0959. In PROT 0907, 15 of the 16 arms run (arm 14 is skipped). 8 of them last equally long in two fights and the other 7 do not, so no frame constant per arm fits. `ctx[+0x6D8]` starts at 120 and falls by one per tick for the player's modules, and stays at 20 for the capture-class ones. Tables in [`cast-module.md`](../../../subsystems/cast-module/timing.md#frame-gating-measured). |
| Can the stat reductions of Seru side effects and the stat boosts of encounters be observed in a running game? | resolved (yes, both, with the expected sizes) | `capture` | A side effect of a level-9 Seru lowers a monster's ATK from 17 to 14 on both halves, the documented 20%. Both boosts were seen in fights: the `[84, 17, 15, 14, 10, 30]` of a random encounter becomes `17 / 25 / 24 / 12`, and Gaza 2's `288 / 222 / 220` becomes `360 / 444 / 247`. Vera at level 3 restores 320 and Orb 640, exactly as their formulas say. The damage of PROT 0908 to other targets gives `522 -> 130` (`/4`) and `541 -> 405` (`*3/4`). |
| Is `0x801F69D8` a routine in PROT 0943? | resolved (**no**, it is a table) | `disassembly` | The body at `0x801F6A04` uses the table of five words at the start of the image: `sltiu v0,v1,5` at `0x801F6A70` limits the index, `addiu v0,v0,0x69d8` at `0x801F6A80` forms the address and `jr v0` at `0x801F6A94` jumps. The body is `0x801F6A04..0x801F6EF4` and contains the MP stores at `0x801F6D08` / `0x801F6D1C`. Citing `0x801F69D8` as the writer therefore names the table and not the code. |
| Which routine uses each jump table at the start of a slot-B image? | resolved (the one that forms its address; 51 tables at the start of 39 images) | `disassembly` | A table belongs to the routine whose `lui 0x801F` + `addiu` builds its address before the `sltiu` that limits the index, not to the nearest function start. The first table is used by the directly called tick in 16 images, by a body behind a trampoline in 12, by the stager in 10 and by 0955's trampoline. Eleven images have more than one. In 0918, 0946, 0953 it is the tick's (`0x801F8460`, `0x801F6ABC`, `0x801F6AC0`). 0941's first belongs to its `0xB9` body, the second to the stager. Test `slot_b_head_table_owners_real`. [`cast-module.md`](../../../subsystems/cast-module/anatomy.md#image-anatomy-recovered-from-the-bytes) |
| Where does the **last** spawn record of a slot-B image end? | resolved (where its own move-VM program ends) | `disassembly` + `capture` (disc walk) | Follow the program by the lengths of its opcodes to an end, and round up to 4. A `HALT` (`0x800232BC..0x800232CC`: `ori v0,v0,0x8` into actor `+0x10`) counts before an endless `0x19` / `0x1B` loop. Several `[header][program]` records can follow one pointer. If no end is found, the last WAIT `0x09 0x0FFF` that was passed is used. This gives an end for every image with a last record. Where the result is not exact it is too low, never too high. See [the layout](../../../formats/slot-b-module-layout.md#bounding-the-highest-record). |
| How long does each arm of a **capture-class** module last? | resolved for all fourteen arms with a trampoline; the countdown falls at a different rate in each arm | `capture` + `disassembly` | Each arm subtracts its **own** multiple of the frame byte at `0x1F800393`: the product with `0x1F80037D`, twice the byte, or the byte itself. No single product fits every arm; arms that seem to subtract 4 and 8 use `1x` and `2x` a byte that reads 4. All fourteen are measured, one fight each (PROT 0943's `0xAB` twice), counting one module tick per call of the only `jal 0x801F2160` in PROT 0898. Three arms wait for something else than the countdown, and arm 6 of PROT 0950 does not wait. Tables in [`cast-module.md`](../../../subsystems/cast-module/timing.md#frame-gating-measured). |
| Why do `0x40` in PROT 0943 and `0x53` in PROT 0944 crash before their first tick? | resolved (the modules are not at fault; the crash is in SCUS and comes from the choice of caster) | `capture` + `disassembly` | Both set clip `0x0B` on the caster (`sb 0x0B,0x1DA(s1)` at `0x801F6FBC` / `0x801F758C`), and `FUN_8004AD80` uses it as an index into the monster record's array of offsets (`0x8004AF08..0x8004AF18`). Gobu Gobu's array has ten entries, so index `0x0B` reads the text of its name as a pointer to unmapped memory. With a caster that has twelve entries both casts finish, arms 0..4 in 1, 9, 40, 8 and 32 ticks. No monster record lists either id among its spells, so retail never performs these casts. |
| What writes `_DAT_8007B64A`, which selects the slot-B module for a battle stage? | resolved (the tick of the field, from system flag `0x19`) | `disassembly` | A search for `gp`-relative accesses finds 14 (7 stores, 5 loads); a search for the absolute address finds none. `FUN_801DA51C`, the field's tick, clears the byte at `0x801DA69C` (delay slot of a `jal 0x8003CE64`) and sets `1` at `0x801DA6A8` when system flag `0x19` is set. `1` loads extraction 967, the battle tutorial; `0` loads nothing (`beqz` at `0x80052688`). Battle stores `3` at `0x801E6D2C`, right after `FUN_8003EC70(0x4A, 0)` has loaded 969 directly. It is cleared at SCUS `0x80046E74` / `0x800557AC` / `0x80056114`, field `0x801DA69C`, and `0x801F7120` in both stage images. |
| Which extraction entry does the argument of the slot-B loader name? | resolved (`selector + 966`) | `disassembly` + `capture` | `FUN_8003EC70` computes `a0 + 0x381` as an index into the **raw TOC**. The raw index is the extraction index `+ 2` (measured for every TOC entry), so the loader's own argument names extraction `a0 + 895`. The one call that passes the stage selector, `0x8005269C`, passes `selector + 0x47`, so selector `n` loads extraction `n + 966`: `1 -> 967`, `2 -> 968`, `3 -> 969`; `0` loads nothing. The same calculation gives the ranges of the two other calls, `+0x28 -> 935 + i` and `-0x79 -> 903..913`. |
| What do PROT 0968 and 0969 do? | resolved (they are the modules of two boss stages, one function each) | `disassembly` | Neither is a cast module: no table in PROT 0898 names them, and only the loader loads them. Each is one function that steps through the phases in `ctx[+0x289]` and controls the first monster. 0968 (`FUN_801F69F4`, seven phases through the table at `0x801F69D8`) shows the arrival: a camera move, cue `0x20A`, the banner, then the end, which clears the stage id at `0x801F7120`. 0969 (`FUN_801F69D8`, four phases, no table) shows the change of form: cue `0x20B`, the monster's HP `+0x14C = 1`, a camera shake between two positions, then `FUN_8003ED04(0)`. [details](../../../subsystems/battle.md#what-the-two-boss-stage-modules-do-overlays-968--969) |
| When a battle freezes in state `0x19` after a summon followed by a melee attack, which animation field was left with an old value? | resolved (found, and the freeze reproduced from the save of the frozen battle) | `capture` + `disassembly` | [details ↓](#the-summon-then-melee-park-trigger---the-stale-field-is-0x1dc-bit-2) |
| How does an enemy's signature cast choose the spell id it announces? | resolved | `disassembly` | `FUN_801E9FD4` does it every third round, at `0x801EB7C0..0x801EB81C` (PROT 0898 file `0x1CFF0..0x1CFFC`). The round byte `ctx[+0x28A]` is divided through the `0xAAAAAAAB` reciprocal, and the code returns unless `% 3 == 2`. It stores that remainder to `actor[+0x1DE]` (the action's category), loads the monster's byte from `0x8007BD0C + seat` and writes `actor[+0x1DF] = monster_id - 0x29`: the literal `0x2442FFD7`, with `sb v0,0x1DF(s4)` in the delay slot of the next `j`. Formation id `162` announces spell `0x79`, `163` `0x7A` and `164` `0x7B`, in the numbering of the party's spell table. See [randomizer.md](../../../tooling/randomizer/added-mechanics.md#delilas-party-swap). |
| Does `FUN_801DBF9C`, called when a party member casts, decide the outcome of the cast, or does it only set parameters? | resolved (it only sets parameters; every Seru id takes the code for summons) | `disassembly` | [details ↓](#the-party-cast-trigger-is-a-params-stager) |
| How is a player's summon shown: label, readout, hiding of the fighters, flashes, and the place of the creature? | resolved (ported at the same points at which the modules do it) | `capture` + `disassembly` | [details ↓](#player-summon-presentation) |
| How are `summon.dat` and `readef.DAT` loaded during battle? | resolved (the entries and the format) | `disassembly` | [details ↓](#summondat--readefdat-side-band-streaming) |
| How is the code of a slot-B cast or summon module called? | resolved (through two tables of fixed addresses in PROT 0898; row = extraction - 903) | `disassembly` | The first is `0x801CF4EC`, 32 tick entries used by `FUN_801F1ED4` (one `jal` each, key `actor[+0x1DF] - 0x81`; called from the battle code at `0x801E4B1C` / `0x801E4C7C` / `0x801E4CA8`). The second is `0x801F6734`, 64 words of stagers, copied into `gp[+0x714]` (`0x801E44C8` / `0x801E4630`) and called by move-VM op `0x20` (`jalr` at SCUS `0x80023764`). Both give `PROT extraction = 903 + row` (13/13 and 12/12 against the images). Most slot-B images have no `jal` of their own, so following calls attributes no dump to them. See [`cast-module.md`](../../../subsystems/cast-module.md#the-entry-tables-and-where-the-addresses-live). |
| How is the tick of a **capture-class** module called? | resolved (through a third table in PROT 0898, indexed by a byte of the spell record) | `disassembly` | `FUN_801F2160` (0898 file `+0x23948`, only caller `0x801E50C8` in the battle code) reads `caster[+0x1DF]`, looks up the spell in `0x800754C8 + id * 12`, takes the byte at `+1` (`sltiu 0x20`) and jumps through 32 entries at `0x801CF56C`. Entry `i` is a fixed `jal` into PROT `935 + i`, usually to a trampoline. The index is not `id - 0x81` as in the other tick table. |
| Are all slot-B modules mapped? | resolved (all 64 entries have a row in `static-overlays.toml`; 61 are dumped, and 0915 / 0926 / 0935 only need their extraction images) | `disassembly` | The functions were found by matching stack frames (from the start to the first `jr ra` whose delay slot restores the same frame). Every row of `0x801F6734` and every entry of both tick tables points at a function start in its own image and in no other. The 64 images have 196 such functions (1..8 each), and 25 images contain `jal`s. The extraction test counts only references into another mapped image, so references that rightly leave an image (to 0898's data, or to the `.bss` behind the image) do not hold back PROT 0915 / 0926 / 0935. |
| Is the gap of 123 KB in the code of `cutscene_str` (PROT 0970) code that was not dumped? | resolved (no; it is reserved memory filled with zeros) | `disassembly` | `0x801D1878..0x801F1A00` has 32,793 zero words out of 32,866, which is a `.bss` area inside the image. The code that was really not dumped is about 1.3 KB. Recorded in [`disc-coverage.md`](../../../tooling/disc-coverage.md). |
| Is any part of the staging of an enemy's signature cast data? | resolved (partially: the spawn records are data, in the format that arts use; the lift and the camera are module code) | `disassembly` | [details ↓](#what-of-a-signature-cast-is-data) |
| In how many ways do the slot-B modules limit damage? | resolved (in **three**, and one module chooses for each hit) | `disassembly` | The 64 images have 83 `jal` words to the damage routines, 79 of them inside a matched function. **70** use shape A (limit is the current HP, `sltu`, can kill). **Seven** use shape C (limit `HP - 1`, `sltu`, cannot kill or heal), all in tick bodies or what they call. **Two** use shape B (limit `HP - 1`, signed `slt`), the two stagers that hit all targets. PROT 0910 chooses by its slash counter at `0x801F8DAC`: `HP - 1` for slashes 1..3 and the current HP for slash 4, so there the ability to kill depends on the **hit**. List by image in [`cast-module.md`](../../../subsystems/cast-module/damage.md#the-three-clamp-shapes). |
| Where does a capture-class cast get its damage value? | resolved (from a constant in the module's code, not from a table) | `disassembly` | Each capture-class module loads its power as a constant before it calls the damage routine (PROT 0966: `li a0,0x100` at `0x801F8EFC`). There is no row per spell that could be patched or randomised; changing the power means editing that image. Values per module in [`cast-module.md`](../../../subsystems/cast-module/damage.md#the-baked-power-constants). |
| Which slot-B images affect more than one fighter? | resolved (two **stager** routines, and both reduce HP) | `disassembly` | `FUN_801F85A8` in PROT 0927 goes over the enemies `actor_table[3 ..]` up to `ctx[+1]` (`0x801F8718..0x801F87E0`), and `FUN_801F8D64` in PROT 0966 over the **party** `actor_table[0 ..]` up to `ctx[+0]` (`0x801F8FB4..0x801F8FC0`). Each calculates damage (`0x801F8758`, `0x801F8F08`), limits it to `HP - 1` with a signed `slt` (`0x801F878C`, `0x801F8F34`) and subtracts it (`sh 0x14c` at `0x801F87C4`, `0x801F8F6C`). These hits only wound; the tick of the same image can kill. "Neither subtracts HP" is [falsified](../../re-do-not-re-walk.md#battle--arts--level-up). See [`cast-module.md`](../../../subsystems/cast-module/damage.md#the-two-aoe-sweeps). |
| How do the entries of `0x801CF56C` reach the body of a spell? | resolved (in six images through a trampoline in the image) | `disassembly` | In six images entry `i` leads to a **trampoline** of 88..204 bytes in PROT `935 + i`, which reads `caster[+0x1DF]` again and calls one body per spell id. The largest is PROT 0955, with a table of 20 words for six spells. Two power constants seemed to be missing only because the register was set earlier: PROT 0918 has `0x12` at `0x801F8798` and PROT 0949 has `0xC0` at `0x801F72F8`. See [`cast-module.md`](../../../subsystems/cast-module.md#the-trampolines-are-their-own-port-and-one-cell-holds-six-spells). |
| Which drawn position of the creature does a stager use when it creates its parts? | resolved (the one from the previous pass) | `disassembly` + `capture` | Only `FUN_8004998C`, called from the drawing code `FUN_80048A08`, stores the drawn position `+0x3C..+0x40`. A stager call (move-VM op `0x20`) runs in the tick of a part, before that pass is drawn. A RAM image taken during arm 7 of PROT 0908 has its groups of rays at `(278, -334, -2540)` and `(278, -338, -2546)`. These are the creature's centre at clip cursors `544` and `624`, one pass before the cursors at which the groups were created. Port `World::stager_creature_body`; arms 4 and 5 of PROT 0906 read the same point ([notes](../../../subsystems/cast-module/notes-seru-late.md#prot-0908-zenoir)). |

<a id="the-earlier-actor-of-a-monsters-walk-is-dat_8007bd00"></a>

### `DAT_8007BD00` in a monster's walk

Grade: `disassembly` + `capture`. When a monster walks during a cast, the camera and the walk
start from the position of a fighter who acted earlier. `DAT_8007BD00` names that fighter.

Case `0x52` of `FUN_801D8DE8` (the panel with the spirit gauge, entry `0x48` of the jump table at
`0x801CEB68`) stores `DAT_8007BD10[ctx[+0x13]] - 1`, the character index of the acting member, in
`DAT_8007BD00` (`sb v0,-0x4300(v1)` at `0x801D9094`). The code that prepares a Spirit action opens
the panel (`li a0,0x52; jal 0x801D8DE8` at `0x801E2FDC`), so the byte names the last party member
who used Spirit. The walk of a monster in case 6 starts from the camera framing of that member.

The start of the walk was fitted from the frames in ten captures. In nine of them it starts from
an earlier actor, and the byte names the right seat in all nine. In the tenth,
`battle_rugi_barra_windcutter_mid_cast`, the walk starts from the command prompt. No other byte in
RAM (read as a seat, a seat plus one, a bit or an actor pointer) agrees with more than eight. The
harness reads it as `RetailBattle::gauge_actor`.

<a id="the-rings-element-chip-reads---or-the-ra-seru-and-the-gate-is-the-equipment-byte"></a>

### Element chip of the command ring

*Status:* resolved. Evidence: `disassembly`, confirmed in twenty-nine states.

- **The chip.** The case for record 10 in `FUN_801D8DE8` (`0x801D8EC8..0x801D8F2C`) sets the
  chip's text. If `ctx[+0x25F + member]` is set, the text is at `0x801F4B9E + char_id * 10`:
  `Meta` / `Terra` / `Ozma` at indices `1..=3` and a single `-` at index 4. If it is clear, the
  text is the `-`.
- **What sets that byte.** Only `FUN_80053CB8`, which prepares the party for battle
  (`0x800541D0..0x80054270`). It reads `lbu v0,0x761(v0)` relative to `0x80084140`, which is
  `+0x199` of the character record: the Ra-Seru slot of the eight equipment bytes at `+0x196`. For
  character id `2` (Noa) it reads `+0x760` (`+0x198`).
- **States.** In every catalogued state the three bytes equal `(+0x199 != 0)` for the members
  present: `0` in the sparring fight, `1` for Vahn from the capture of Meta on, `0` for Noa beside
  Terra, all `1` in the Rage state at level 99.

Port: `engine-battle-hud::battle_magic_chip`.

<a id="the-summon-then-melee-park-trigger---the-stale-field-is-0x1dc-bit-2"></a>

### Trigger of the summon-then-melee softlock

*Status:* resolved. Evidence: `disassembly` (the two animation routines `FUN_80047430` /
`FUN_8004AD80` in `ghidra/scripts/funcs/80047430.txt` / `8004ad80.txt`; the flinch at
`0x80042124..0x80042170` in `800402f4.txt`; the stores of the `0x14` fallback at `0x801E32B0` /
`0x801E32D4` in `overlay_battle_action_801e295c.txt`) + `capture` (a control run and an experiment
on the save of the frozen battle, `battle_gaza2_park_0x19_summon_melee`, with the probe
`scripts/pcsx-redux/autorun_gaza2_stale_flag_repro.lua`, whose write watches on `+0x1DA` /
`+0x1D9` / `+0x1DC` log the address of each writer).

The field that keeps an old value after the summon is the byte of animation flags `+0x1DC` in the
battle actor. Its bit 2 (mask `0x4`) means *go to idle at the end of the clip*. The frame cursor
and the clip length are not involved.

1. The summon's hit starts Gaza's light flinch with `+0x1DC |= 4|1` (go to idle at the end, and
start now; `FUN_800402F4`). The flag is normally cleared when the flinch ends.
2. The boss's melee attack follows immediately. State `0x14`, in its code for an attack without a
walk, sets the Move clip with `|= 1` first.
3. When a clip is started by such a flag, the tick clears only bits 0-1 (`andi 0xFC`). At a
natural end it clears bits 0-2 (`andi 0xF8`). The Move clip therefore starts with bit 2 still set.
4. At the first natural end of the Move clip (5 frames, rate 2, speed scale 8 → ~12 vsyncs) the
tick sees bit 2. It sets idle over the waiting clip (`sb zero,0x1da` at `0x80047B44`) and does not
repeat the clip. Both clip bytes are `0/0`, the idle clip moves by 0 per tick, and `0x19` waits
forever.

- **Control and experiment.** With the flag clear, the clip repeats after its natural end (both
  bytes stay `1/1`) and the boss arrives ~21 vsyncs later. With bit 2 set again first, the write
  from `0x80047B44` happens at exactly the first natural end, 12 vsyncs after the start, and the
  position no longer changes.
- **What the save shows.** It reads `+0x1DC == 0`, because starting the idle clip cleared the
  flag. The flag can only be seen while the fault is happening.

This is described in full in
[battle-action-exit-gates.md](../../../subsystems/battle-action-exit-gates.md#the-stale-field-0x1dc-bit-2-the-exit-to-idle-anim-event-flag)
(the mechanism) and [monster-animation.md](../../../formats/monster-animation.md#playback) (the
routines and the flag byte).

<a id="the-party-cast-trigger-is-a-params-stager"></a>

### The party cast trigger

*Status:* resolved

`FUN_801DBF9C(party, spell_id)` runs at the end of the wait in state `0x29` if the caster is a
party member. It writes only the caster's action parameters and never HP, MP or a target. The
outcome is decided by the module that is loaded (`overlay_battle_action_801dbf9c.txt`).

- It has two cases, decided by `sltiu v0,a1,0x25`. From `0x25` up it sets `actor[+0x1E0] = 9`,
  `+0x1E1 = 0x12`, `+0x1E2 = 0xFF` and returns (`0x801DC064..0x801DC09C`). Below,
  `0x801F4E64 + id - 1` selects a list of 8-byte animation pairs at `0x801F4EDC`, which is copied
  to `+0x1E0..` up to the end mark `0xFF`.
- Every player Seru id is `>= 0x25`, so every cast by the player, healing included, uses the first
  case, the one for summons. State `0x29` reads the value back (`lbu v1,0x1e0(s3); li v0,0x9; bne`
  at `0x801E45EC`).
- The value `0x12` is the id of a cast effect and not of a clip. The summon states pass it to
  `FUN_801DC0A0` every frame while the caster's `+0x1D9` stays `9` (capture
  `gimard_summon_start`).
- Port: `BattleHostImpl::spell_anim_trigger` (engine-core, `// PORT: FUN_801DBF9C`) starts the
  stager in the case for summons. The pair lists for `< 0x25` are read from the disc into
  `BattleState::spell_anim_pairs`.

### Player-summon presentation

*Status:* resolved

- **There is no spell-name label for a party caster.** State `0x28` skips the label if the acting
  id is `< 3` (`sltiu v0,v0,0x3; bne v0,zero,0x801e4460` at `0x801E43D8`), and no picture from a
  mednafen `*_summon_mid_cast` state shows one. The party's readout is hidden together with the
  fighters. It is absent in every `0x33` / `0x34` picture and in `gola_gola` (`0x35`, all seats
  hidden). In `vera` (`0x35`, stager phase 3) it is back under the caster, whose `+0x21C` is clear
  while the other seats stay `0xFF`.
- **Hiding the fighters.** `0x34` clears the primitive word and sets `+0x21C = 0xFF` for every
  party member and every living monster (`0x801E4B30..0x801E4B6C`). The PCSX states
  `gimard_summon_visible` / `_burning_attack` show this on slots 0..3 while the creature in slot 7
  is drawn. `0x36` shows the fighters again.
- **The place of the creature.** It is slot 7, at `x=185, z=-2272` (caster `82, -542`) with the
  caster's facing and the idle clip in stager phase 6, then in phase 11 at
  `z=-1606` with clip `1`. It walks from behind the party toward the target.
- **The two flashes.** The first starts at `0x33` (additive, delay `0x14`, `0x14` frames from
  black to white, hold `-1`, id `1`) together with cue `0x63`. The second starts at `0x34`
  (additive, `0x78` frames from white to black, hold `1`). In the `visible` state the actor of the
  second has finished (`+0x10 & 8`, hold counted below 0).
- **The lower sound volume.** `_DAT_8007B910` is `161` against a level of `215` in both states
  during the cast, exactly the `75/100` limit of `0x35`.

Port: the summon states (`engine-battle-vm::battle_action::summon`), the points where the stager
runs and where fighters are hidden or faded (`engine-core::world::battle::cast_band`), and the
draw tests and `fade_prim` composition of the native and the web player.

### `summon.dat` / `readef.DAT` side-band streaming

*Status:* resolved (entries + format)

The two files, read during battle in slots of `0x10800` bytes, are extraction PROT 893
(`summon.dat`) and 894 (`readef.DAT`). Both are decoded. The parser is
`legaia_actor_formats::summon_readef`, with the disc test `summon_readef_real`.

- **Entries.** In retail `FUN_800558FC` ignores its path string (`_DAT_8007B8C2 != 0`, checked
  live) and uses its 4th argument as a raw TOC index: `summon.dat` = `0x37F`, `readef.DAT` =
  `0x380` (raw - 2 = extraction, the same offset as `param + 0x381` in the overlay loaders). The
  files divide into exactly 103 / 78 slots of `0x10800`. In `battle_gimard_tail_fire_a` the buffer
  at `*0x8007BD74` equals slot 1 of entry 894, and the CLUT row and texture page of slot 0 equal
  VRAM `(0,488)` / `(512,0)` byte for byte.
- **Choosing the slot.** Case `0x32` of `FUN_801E295C` turns the action id into a first slot:
  `3*(id-1)` for `id < 0x9A`, otherwise `4*id + 0x63`; bit 7 selects the file. `FUN_801F12D0`
  loads slots `base..base+3` (for readef only up to `base+1` unless `base == 0x36`) and uploads
  CLUT rows and texture pages. `FUN_801F19EC` installs the last slot as the summoned creature
  (through `FUN_80055468`). Summon group 0 (spell `0x81`) contains the "Burning Attack" record.
- **Start value each turn.** `FUN_801DABA4` sets the first slot of the group each turn (party
  `3*(char-1)`; enemy `3 * monster_record[+0x1C]`). The code at the end of a battle requests
  `3*char+2` directly.
- **The other slots of a group.** In readef groups 0..3 (slots `3c+1` / `3c+2`, c = Vahn / Noa /
  Gala / Terra) these eight slots are the `"ME"` archives with the players' art animations.
  `FUN_8002B28C` reads them from the buffer at `*0x8007BD74` (parser
  `legaia_actor_formats::me_archive`). Which of the two is used depends on the phase of the
  battle: preparing a turn, or the win pose at the end. The loader `FUN_801F17F8` (raw TOC
  `0x380`, slot `* 0x10800`) is called for this only at `0x801F17A0`, and the cast code requests
  nothing itself. In higher groups these slots are textures, the four ME archives, or an actor
  record that is never used. The ME archives are read only for party seats `0..2`. A search of
  `DAT_8007BD10` over all states finds character 4 in seat 1 in one battle, so the archives of
  group 3 can be used.
- **Not listed yet:** the full mapping between `actor+0x1DF` ids and enemy specials (the 128 bytes
  of `map[actor+0x1df]`). The Tail Fire capture agrees with action id 1 → readef group 0.
- **CDNAME numbering.** The constants `0x37F` / `0x380` equal the `bat_back_dat 895/896` defines.
  `#define` numbers are raw TOC indices, extraction + 2 (the scoring and
  `legaia_prot::cdname::block_for_extraction_index` are on the CDNAME page).

This is described in full in [`summon-readef.md`](../../../formats/summon-readef.md),
[`battle-data-pack.md` § "ME" stream
archives](../../../formats/battle-data-pack.md#me-stream-archives-readefdat) and [`cdname.md` §
numbering space](../../../formats/cdname.md#numbering-space).

<a id="what-a-port-owes-the-slot-b-module-band"></a>

### Port coverage of the slot-B modules

*Status:* resolved, with a verdict for each address. Evidence: `disassembly`

The 65 catalogued addresses in PROT 0903..0966 are:

| Count | What |
|---|---|
| 58 | the module's stager, listed in `0x801F6734` and run by the move VM |
| 6 | tick bodies of casts, reached from the module's own `0x801CF56C` trampoline |
| 1 | a function that nothing refers to |

By content:

- 45 only create spawn records. Their arms only call `FUN_80021B04` / `FUN_80050ED4` /
  `FUN_801DFDF0` / `FUN_80024E80` with a record in the module and a constant scale, so a port can
  express them as data.
- 13 have game logic. Two *stagers* apply damage (PROT 0927 through `FUN_801DD0AC(0x12, 7, seat)`,
  PROT 0966 through `FUN_801DD4B0(0x100, ..)`, each with the limit on HP `+0x14C`). Four more
  write actor or `ctx` state.
- 7 are empty (`jr ra; nop`).

The table with every address is in
[`cast-module.md`](../../../subsystems/cast-module/routine-catalogue.md#the-band-as-a-port-worklist).

<a id="how-a-cast-reaches-its-slot-b-module"></a>

### From a cast to its slot-B module

*Status:* resolved. Evidence: `disassembly`

Two routines in PROT 0898 call the tick of a module. Between them they cover the same 64 entries.

| Routine | Index | Table → PROT |
|---|---|---|
| `FUN_801F1ED4` | id of the queued action | `0x801CF4EC` row `id - 0x81` = PROT `903 + row` |
| `FUN_801F2160` | byte `+0x01` of the spell record | `0x801CF56C` row `sub` = PROT `935 + sub` |

- `FUN_801F2160` is called only at `0x801E50C8`, while battle phase `0x70` waits.
- **Data.** The spawn records that the modules pass to `FUN_80050ED4` / `FUN_80021B04` are read
  with the shared `summon_overlay` reader into a pool in the engine
  (`legaia_overlay_images::cast_effect_pool`) and created at both points where retail does it.
- **Code.** Tick bodies are ported in `engine-vm` (`cast_module_ticks`, `cast_arm_ticks`,
  `seru_magic_ticks`, `cast_module_camera`).
  [`cast-module.md`](../../../subsystems/cast-module.md) lists for each module which bodies and
  camera arms remain.

<a id="what-of-a-signature-cast-is-data"></a>

### Data and code in a signature cast

*Status:* resolved (partially). Evidence: `disassembly`

In a signature cast the spawn records are data, and the lifting of the target is code.

- PROT 0958 / 0959 / 0960 call `FUN_80050ED4` at 15 / 41 / 24 places. At all of them the record
  pointer `a2` is a constant inside the module and `a3` a constant scale. The records have the
  same shape as the part records of summons, which the prototypes at `0x801F6324` for arts also
  use.
- They cannot be moved to the data of the arts. All 61 entries of the prototype table are in use,
  the modules' blocks are above the start of slot B and the prototypes below it, and the battle
  overlay has only 247 bytes of zeros to spare.
- The lift is an `sb` into `+0x1DA` (16 / 6 / 8 places) in the modules' arms, which no record can
  express.

This is described in full in
[`cast-module.md`](../../../subsystems/cast-module.md#what-of-the-choreography-is-data-and-what-is-code).
