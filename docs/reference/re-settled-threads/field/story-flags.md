# Settled threads: Field - Story flags and scripted beats

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [field area's pages](../field.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

This page covers story flags: which scripts set and read them, which records and entrances depend
on them, and in which order they are set. A *system flag* is one bit of the bank at
`DAT_80085758`, named by its number. A cutscene or event is a *record* of the scene's MAN file,
written `P2[6]` (partition 2, record 6). Its header can list flags that decide whether it runs:
`C1` flags must all be clear, and `C2` flags must all be set. A *self-latch* is a record that sets
the flag in its own `C1`, so it runs only once. A *variant* is a second MAN for the same place at
another point of the story.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [Region story-flag gate families](#region-story-flag-gate-families)
- [Spine flag `0x482` (Drake mist-wall) writer](#spine-flag-0x482-drake-mist-wall-writer)
- [Flag `0x63A`, the `vell` / `vozz` `P2[7]` gate](#flag-0x63a-the-vell--vozz-p27-gate)
- [The `cave01` `P2[16]` spawner](#the-cave01-p216-spawner)
- [Byte `+3` of op `4C 51`](#byte-3-of-op-4c-51)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| What starts the hunters' return in Rim Elm, and why does it not start when the player steps out after being measured? | resolved (Tetsu's talk after the training fight) | `disassembly` + `capture` | `town01` `P2[6]` runs only when `0x227` (the measuring, `P2[5]`) and `0x20B` (the training fight) are set. Only Tetsu's talk starts it (`P1[10]` `44 5F`), and only if `0x20C` is set, which happens at the end of the fight if `0x227` was already set. In `v0_1_pre_battle_tetsu` the player is outside the house with `0x227` set and `0x22E` clear. Page: [`cutscene.md`](../../../subsystems/cutscene/case-notes.md#rim-elm-event-order). |
| If the player fights Tetsu before being measured, does the hunters' return never happen in retail? | resolved (yes, it can no longer happen) | `disassembly` + `capture` | The end of the fight sets `0x20C` only when `0x227` is set, nothing else on the disc writes `0x20C`, and the only script that starts the return needs it. From `s5_tetsu_battle` (played by a person, `0x227` clear) the end of the fight leaves `0x20C` clear. Page: [`field-sequence-breaks.md`](../../glitches/field-sequence-breaks.md#sparring-with-tetsu-before-the-measuring). |
| Does a later version of keikoku stop pushing the player back at the inner doorway (`P2[7]`)? | resolved (no; the doorway is closed on every visit) | `capture` (disc census) | The Ravine has one MAN, the one in its bundle, and no streaming variant. `P2[7]` has no flags in its header and decides by flags of its own. `0x142` (Mt. Rikuroa after Caruban) splits it into two halves, and each counts visits with three flags (`0x2BB..=0x2BD`, `0x2BE..=0x2C0`, set nowhere else on the disc). In every case the dialogue names another goal and the player is walked back. The `map01` portals close on `0x193`, so no state in which the player can enter lets him through. Test: `keikoku_inner_doorway_record_has_no_variant_and_no_foreign_writer`, which decodes every MAN on the disc. |
| Why is `kor5`'s `0x619` set on entry and clear after its chain of events? | resolved (the record sets it whenever the scene is loaded anew) | `disassembly` + `capture` | `P1[2]`'s `SET 0x619` is between its first `0x25` and first `0x21`, so `FUN_8003A1E4` runs it at every entry that loads the MAN. `FUN_801D6704` passes `loader mask & 4` to `FUN_8003AEB0`, which skips the loop that creates placements (`0x8003B8A0`) when the same scene is loaded again. The loads after a battle therefore do not set the flag again after `P2[4]` has cleared it ([`script-vm.md`](../../../subsystems/script-vm.md)). |
| Does P2[5] set `kor5`'s `0x436` in the normal course of play? | resolved (yes) | `capture` (synthetic: two trigger-tile pokes, Gaza's HP held at `1`) | From `kor5_post_43a_checkpoint`, P1[0] starts P2[5] when the scene is loaded after the battle. P2[5] sets `0x436` at `+0xD0D` through `FUN_8003CE08` (`ra 0x801E3598`), 3,336 vsyncs after `0x464` is cleared. P2[8] then sets `0x6C4` when the player first steps on `(32, 86)` (`kor5_post_436_organic`). The capture ran without a separate copy of the disc, so the [caveat about patched discs](../../../tooling/pcsx-redux-automation.md) applies. |
| Which flags are written on entry to retock, doman and nilboa? | resolved (each scene has its own set) | `capture` | Each was measured from a memory-card save before the entry; all writes go through the field VM's SET (`0x801E3598`) and CLEAR (`0x801E35C0`). retock sets `0x493`, `0x01F`, `0x52A` and clears `0x19B..0x1AA` and `0x527..0x52E`. doman sets `0x49C`, `0x01F`, `0x6E7`. nilboa sets `0x014`, `0x499`, `0x01F`, `0x52A`. retock's `0x502` is not written on entry: apart from debug menus, one record writes it, `P2[33]`, started by touching `P1[32]`, Eliza's stand-in. The stand-in is placed only while `0x357` is set and `0x33B` (set in `jagaroom`) is clear (`disassembly`). |
| Which records write the late flags of `kor5` and those of `doman` and `son`? | resolved (`kor5`'s `0x436` was set by hand) | `capture` | `kor5`: P2[3] `0x43A` -> P2[4] `0x464` and battle 165 -> reload, where P1[0] clears `0x464` and starts P2[5] -> P2[8] writes `0x6C4` at `+0x75` (tile `(32,86)`, `C1 {0x6C4}`, `C2 {0x436}`). `doman`: P2[4] on tiles `(67,108..110)` writes `0x3FB` at `+0x98D`, reached from `korb2` across the world map by moving the player onto door tiles. `son`: the arrival starts P2[5] (`0x60D`); P2[3] `(18,85)` sets `0x3A6`, P2[4] `(24,76)` sets `0x3A7`. The entry clears `0x3A6..0x3A8` each time, so they last for one visit. |
| How do story flags open and close entrances on the overworld and in towns? | resolved | `capture` | The C1/C2 lists of the entrance's own partition-2 record decide (`FUN_8003BDE0`), against the flag bank `_DAT_80085758`. Ops `0x50/0x60/0x70` (SET/CLEAR/TEST) use `idx = ((opcode & 0x8F) << 8) \| operand`, the raw flag number. Checked on the disc with `man-scripts --system-flag-census`: map01's keikoku portals `C1=[0x193]` (set only by `vozz` P1[7], checked by `chapter1_hub_depth_oracle.rs`), the mist walls `P2[34..36] C1=[0x482]`, and town01's dinner `P2[4]`→550→`P2[5]`→551, which does not happen again. See [world-map.md](../../../subsystems/world-map.md) and [field-locomotion.md](../../../subsystems/field-locomotion.md). |
| Do the engine's NPCs and story flags match retail in all saved states? | resolved (a test over all of them) | `capture` | `crates/parity/tests/field_npc_state_parity_disc.rs` compares every field-mode state in the library with a cold entry in the engine, after copying the state's flag bank `DAT_80085758` into the engine. It checks which NPCs are on the map, that they are within their patrol area, the heading (for information) and that the entry changes no flags. Known differences are listed in the test (`KNOWN_DIVERGENCES`). Most come from states saved in the middle of an event that had moved NPCs after retail's own entry, while the engine shows a FRESH entry (compared with other states of the same scene, for example rikuroa `pre_caruban`). |
| What sets `549`, the flag of the Rim Elm opening? | resolved (the opening's own record) | `capture` | **town01 `P2[3]` itself**, in one place: a plain `52 25` SET at body `+0x3` of the record that has the flag in its C1 (like `0x142` in rikuroa `P2[50]`). A watch from `s2_rimelm_town01` sees the SET at `ra 0x801E3598`, script PC `+0xF`. A decoder reaches it only if it knows the length of the `4C ED` op before it; otherwise it is one byte off. There is no second place in a "dev copy" in `gameover_data`: that is town01's own MAN, seen through the range of a neighbouring block. See [script-vm.md](../../../subsystems/script-vm.md); test `flag_549_writer_is_the_rim_elm_p2_3_self_latch`. |
| Which records move NPCs in the middle of a visit (the market crowd in dolk2, the scene before Zeto in garmel)? | resolved | `disassembly` + `capture` | dolk2: `P2[11]`, started by walk-on triggers in the `.MAP` (C1=[`0x27C`], C2=[`0x142`]). Eight `CC <crowd> E3 <day>` ops (op `4C` nE sub-3, `0x801E3108`) put P1[53..60] on the tiles of the daytime people, and `A3` moves those off the map to `(127,127)`. garmel: `P2[12]` puts P1[3]/P1[4] beside the player (n3 sub-7, which copies the player's position, `0x801E0FB0`), and entries after the battle run the flag tests of `P1[0]`. See [script-vm.md](../../../subsystems/script-vm/flag-actor-lists.md#mid-visit-npc-re-arrangement-beats-dolk2-market-swap--garmel-boss-staging); test `engine-scene/tests/man_midvisit_rearrangement_disc.rs`. |
| Which story flags control each region's events, through the C1/C2 lists in the record headers? | resolved (the structure; the order from saves at each milestone; two orders that nothing decides cannot be observed) | `capture` + `disassembly` | [details ↓](#region-story-flag-gate-families) |
| What reads descriptor 0 of `0455_urudre1`? | resolved (nothing; it is a disabled duplicate) | `disassembly` | Its type byte is `0x0A`, a flag type whose data the loader never reads (entry `0x0A` of `FUN_8001F05C`'s table `0x80010638` is `0x8001F574`, which ORs `0xA00` into the return value and leaves). Its data has the same SHA-256 as the first 343,480 bytes of the copy that the scene does load. It is a valid pack left over from development, and there is no reader to look for. The unused descriptor-0 data of the three towns are equal to each other for the same reason. |
| Does retail clear flag `0x6DE` on a cold entry into `conc`? | resolved (yes, twice; the flag shows the player's **position**) | `capture` | With a write watch from the memory-card load screen, the scene load clears it twice (`ra 0x801E35C0`, the field overlay's CLEAR): in the opening ops of `P1[1]` (`+0x10`) and in the entry script `P1[0]` (`+0x18`). `P1[0]` then sets it every other frame at `+0x10B` (`ra 0x801E3598`), after the test `CD F8 0A 0E 33 48` at `+0x100`, as long as the player is outside tiles `10..=51` x `14..=72`. Moving the player inside stops this (60 SETs before, 0 in 280 ticks after). The card save is at `(17, 97)`. [Flag bank](../../../subsystems/script-vm/flag-bank.md#a-system-flag-can-be-a-live-position-test-not-progress) |
| Does any scene use the second form of op `0x34` sub-0? | resolved (**no**; nothing that runs sets the bit it needs) | `disassembly` + `capture` | The op branches on `_DAT_1F800394 & 0x800000` (`lui v1, 0x80` at `0x801DFD1C` and `0x801DFEB0` in PROT 0897; set -> `FUN_80024E80`, clear -> `FUN_801DE2B0`). A search for writers of bit 23 in SCUS, every mapped overlay and every scene file finds no store that the game executes (`scratch_global_bit_writers_real`, and the field-op census), so retail never takes the first branch. A search for stores cannot exclude that a block copy into the scratchpad sets the bit. |
| What places the two characters who walk in when the player arrives in `concnow` and `concend`? | resolved (the arrival's record, not the opening ops of their own records) | `disassembly` | `concnow` `P2[13]` places actors `0x32` / `0x33` with `CC 32 51 1E 1C 84 0A` / `CC 33 51 1E 1C 84 11` (`+0x7A`, `+0x81`) and walks them to tiles `(31, 29)` and `(29, 29)` with `C7 32 1F 1D 33` / `C7 33 1D 1D 33`. `concend`'s record does the same with `CC 07 51 2E 27` / `CC 08 51 2E 27` and `C7 07 2F 28 33` / `C7 08 2D 28 33`. On a cold entry they are off the map, as in retail. |
| What sets flag `0x482`, which would remove the mist walls in Drake? | resolved (nothing; the assumption that code sets it directly is falsified) | `capture` | [details ↓](#spine-flag-0x482-drake-mist-wall-writer) |
| What sets flag `0x63A`, on which `P2[7]` of vell and vozz depends? | resolved (scripts do; they were missed because of the shift by 2 in CDNAME numbers) | `capture` | [details ↓](#flag-0x63a---the-vellvozz-p27-gate-with-no-script-writer) |
| What starts cave01 `P2[16]`, which sets the entry flag `0x15D`? | resolved (a chain of records that counts talks) | `capture` | [details ↓](#cave01-p216-spawner---the-slot-counted-interact-chain) |
| What does byte `+3` of op `4C 51` mean, `[bit7 special-model \| facing nibble]` or a speed (`depth & 7`)? | resolved (the facing; the speed belongs to other ops) | `disassembly` | [details ↓](#0x4c-0x51-byte-3-reconcile---facing-wins-no-motion-bytecode-synthesis) |

### Region story-flag gate families

*Status:* resolved as a structure for the regions of chapters 2 and 3. The order of play is
confirmed by captures for `retona`, `dohaty`, `taiku`, the main story of Sebucus, `korb3`, the
start of the `kor5` chain and the flag in `map03`. For `rayman`, `bubu2`, retock and deroa's
`0x46D` the order between two saves comes from the disassembly. Two orders that no flag decides
cannot be observed (see [the play-order residual](#the-play-order-residual)).

The MAN of every field scene has one **partition-2 record** per cutscene or story event. The
record's *header* has two lists of flags, which `FUN_8003BDE0` checks before it starts the record:

- **C1**, run once: the record is not started if any flag in the list is set.
- **C2**, all required: the record is started only if every flag in the list is set.

Almost all progress in a region is controlled by these headers. They are not `0x50` / `0x60` /
`0x70` ops, so the count of flag ops (`man-scripts --system-flag-census`) does not see them, and a
flag that only a header reads looks as if it were never read.
`legaia_engine_field::man_field_scripts::partition2_record_gates` decodes the headers, and the
tests named below check the exact lists of each region.

**Self-latches** are records that set a flag which is also in their own C1.

- `0x1BE` (Jeremi's arrival): `geremi P2[0]` (test `geremi_p2_0_is_the_0x1be_self_latch`).
- `549` / `0x225` (the Rim Elm opening): the same in all versions of Rim Elm. The lengths of the
  `4C 0xE_` ops must be known to read it.

**Chapter 2: Sebucus (`map02` and its dungeons).** The main story needs no engine code of its own.
Each event's script sets its flag with the ordinary field-VM `SysFlag.Set`, so the general
mechanism drives it. The chain is `teien` (`0x1C8` -> `0x1C9` -> `0x332`), then `tower` (`0x1C7`,
which needs the teien flags), then an event in `geremi` after the tower. `balden` sets `0x5B3` for
itself, and `map02 P2[9]` repeats the teien flag for the overworld. Tests:
`chapter2_sebucus_spine_oracle`, `chapter2_sebucus_gate_spine` and
`chapter2_sebucus_hub_sweep_disc`, which goes through real `0x3F` scene changes.

| Scenes | Flags | Test |
|---|---|---|
| `taiku` / `doman` / `rayman` | Pairs of self-latches and the `rayman` chain `0x201` -> `0x1FB` -> `0x200` -> `0x1FC`. `rayman2` is the same MAN with the low flag `0x7` in every C1, which selects the version. | `chapter2_dungeon_gate_families` |
| `balden` / `balden2` / `station` | `balden` has a group around `0x1D5`, the flag for having reached it. `balden2` is another copy with the same flags, selected by the streaming slot and not by a flag. `balden` needs the switches of `ropeway2`; `station` / `station3` need `taiku`'s `0x38F`. | `chapter2_balden_station_gate_families` |
| `ropeway` / `ropeway2` / `jiji` | `ropeway2` has a puzzle with four switches (`0x3FF`-`0x402`); see below. | `chapter2_ropeway_jiji_gate_families` |
| `retona` | Five steps, `0x353` -> `0x354` / `0x355` -> `0x356` -> `0x357`; see below. | - |
| `dohaty` / `retock` / `retockin` / `stone` | `dohaty` starts with six records for the first visit (`0xF`). `retock` needs `balden`'s `0x1D5`, and retona's `0x357` before its own `0x502`. `retockin` is the interior version with `0x7`, and shares `0x502` / `0x357`. `stone` has one record that runs once. | `chapter2_dohaty_retock_stone_gate_families` |
| `tunnelb` / `tunnelc` | A few records that run once; only the tunnels read their flags. | - |
| `map02` hub | Connects the other scenes. It has two records with flags, both of which repeat for the overworld that a dungeon is finished. | `chapter2_map02_hub_gate_family` |

Details for Sebucus:

- **`rayman`'s streaming variant** adds `P2[18..20]`, which set `0x34D` / `0x34C` (`P2[18]` body
  `+0x2C2`, on a `JmpRel` branch after tests of `0x1FE` / `0x1FF`).
- **`taiku`'s variant `P2[16]`** sets `0x380` and `0x382` near its start (body `+0x11` / `+0x21`,
  between `SceneFade` and the particle emitters). `0x382` is used **in another chapter**:
  `son P1[14]` chooses its dialogue by it (body `+0x4A`), and clean reads are also in `doman(V)` /
  `retockin` / `ropeway` / `ropeway2` / `map03` / `koin2` / `korout`.
- **`ropeway2`**: the records after the puzzle, `P2[31..=34]`, have all four switches and `0x359`
  in their C2. The count of flag ops cannot see this.
- **`jiji P2[8]`** sets `0x304` on three branches of one cutscene (each `4C CD` -> `Set` ->
  `JmpRel` to the common end; bodies `+0x912` / `+0xCD6` / ..).
- **`retona`'s records.** `P2[8..14]` depend on `0x353` / `0x354` / `0x356`. `P2[15]` has
  C2=`0x354` / C1=`0x355`. `P2[17]` (C1=`0x357`, C2=`0x356`) is the version before the event.
  `P2[18]` (C2=`0x356`) is the event that sets `0x357` (body `+0x5EF`, after the `4C 73` tiles and
  a music cue). `P2[10]` sets `0x354` (`+0x673`), which `rugi` reads.
- **`retona`'s correction on entry.** The entry script `P1[0]` does nothing if `0x357` is set;
  otherwise, if `0x3AD` is set, it sets `0x357` at `+0xF4`. `0x3AD` is also in the C2 of
  `map02 P2[10]`, the overworld copy that `0x357` ends.
- **`0x357` connects several scenes of the Jeremi story.** It is read in `retock` / `retockin` /
  `map02` / `geremi` / `edretoin`, so the first half of retock's `0x357 -> 0x502` chain comes from
  retona.
- **`stone`**: walk-on scripts of partition 0 set local flags: `P0[2]` -> `0x32B`, `P0[3]` ->
  `0x32A`, `P0[4]` -> `0x32D`, `P0[5]` -> `0x32C` (`+0xB7F`, then `SpawnRecord 0x1E`).
- **`0x32C` is set and never read.** Every read in the census (about 50 scenes) is the ASCII pair
  `s,` in dialogue, and no C1 / C2 list in these regions has the flag. A scan of `SCUS_942.54` and
  all 15 static overlay images (`crates/asset/data/static-overlays.toml`) finds no load of `0x32C`
  into a register, no access to the flag's byte `0x800857BD` through any possible `lui` / `addiu`
  pair, and no constant `0x32C` in a call of a flag helper (`FUN_8003CE08` set / `FUN_8003CE34`
  clear / `FUN_8003CE64` test). Only the flag browser of the 0897 developer menu can read it, as
  it can read any flag.
- **`tunnelb P2[34]`** sets `0x322` / `0x326`. **`tunnelc P1[4]`** sets `0x360` + `0x362` on two
  branches (bodies `+0x107..+0x110` / `+0x2AB..+0x2B4`), and **`tunnelc P2[6]`** sets `0x34A`.

**Versions of Rim Elm.** `town01`, `town0b` and `town0c` have the same opening chain (`549` ->
`0x226` -> `0x227`, and shorter ones beside it) byte for byte in `P2[3..=11]`. They are one town
at different points of the story. `town0d` is the later version with `0x7`. The visit to `town0c`
in the chapter-2 capture is a return to the town; the word "scene" next to it is the heading of a
CSV column and not a map. Test `town0c_is_a_rim_elm_state_variant_not_a_ch2_spoke`.

**Returning to Rim Elm (`town0b`, flags `0x228..0x233`).** This is a second group of flags besides
the opening chain.

| Record | C1 | C2 | Writes |
|---|---|---|---|
| `town0b P2[7]` | `0x22B`, `0x141` | `0x147` | sets `0x22B` for itself at its start (`+0x26`, before the flash and the waits); sets `0x228` / `0x229` / `0x22A` on branches (`+0x377` / `+0x804` / `+0x8F9`, each next to a `JmpRel` between camera and emitter ops) |
| `town01` / `town0c P2[7]` | `0x22B` | `0x147` | the same header; only `town0b`'s copy sets the flags |
| `town0b P2[8]` | `0x231` | `0x22F` | sets `0x231` |
| `town0b P2[9]` | `0x232` | `0x141` | sets `0x232` |
| `town0b P2[10]` | `0x233` | `0x232` | sets `0x233` |
| `town0b P2[11]` | `0x141` | `0x231` | - |

- `P1[1]` prepares the state: it sets `0x22F` + `0x147` and clears `0x141` (`town0c` has the same
  record).
- Readers: `town01 P0[1]` (the walk-on script at the entrance) branches on `0x22F` / `0x229`
  (`+0x69` / `+0x6D`). The NPC record `town0b P1[39]` chooses its dialogue by `0x22F` / `0x148` /
  `0x147` / `0x228` / `0x229` / `0x22A`, in that order.
- Later, `town0b P2[30]` / `town0c P2[29]` set `0x5C4` once (`+0x3CD`, after a `Test 0x35` for a
  won battle). The ending scene `edlast` reads it.
- There are three versions, not four. The CDNAME range of `gameover_data` is part of `town01`'s
  and has no asset bundle. A MAN that seems to be in it is `town01`'s own, reached by reading past
  the end of an entry
  ([script-vm.md](../../../subsystems/script-vm/flag-bank.md#a-second-script-byte-carrier-the-streaming-variant-man)).

**The last version of Rim Elm (`town0e`), one flag per NPC, `0x5DC..0x5F0` + `0x6DC`.** Every NPC
record `P1[1..24]` starts in the same way: `Test <own flag>` -> skip, `Set <own flag>`, then a
`Test` of the neighbouring NPCs' flags (`P1[2]`: `Set 0x5DC` at `+0x20`, then tests of
`0x5D8..0x5DB`). This records whether the player has talked to everyone. It matters only in this
scene and not for the story. The record numbers correspond one to one to the flags.

**Uru Mais (`uru` / `uru2`).** The last cutscenes of `uru` set `0x3BE` (`P2[30]`), `0x3BF`
(`P2[34]`), `0x3C0` (`P2[32]`) and `0x3FC` (`P2[38]`, body `+0x8B7` after a music cue). In
`P2[30]` the party is put together again: `PartyAdd char 1` + `Set 0x11`, `PartyAdd char 2` +
`Set 0x12`, then `Set 0x3BE` (`+0x72`) while the camera is changed. Only `uru` reads these four
flags.

**Nivora Ravine (`nilboa`).** It has a group of records on entry that share `0x456`, a puzzle with
the `0x47x` flags, and a later record that needs `0x370` from another scene. `nilboa2` is the
version with `0xF`. Test `nilboa_nivora_ravine_gate_family`.

- `0x456`: `nilboa P2[11]` both sets and clears it (`Set 0x455` + `Set 0x456` at `+0x37..+0x39`,
  inside a run of `CC .. C3` ops for the actors).
- `0x370` is set by record `P1[15]` of the `doman` variant at MAN offset `0x06397`, with a `53 70`
  among ordinary ops. The record's `JmpRel` returns to the flag tests at its start, whose
  `Test 0x370 -> +0x301E` jumps to the very next op (Dr. Usha's explanation, "Do you understand?
  The first TimeSpace..."), so it is a self-latch. The other three `53 70` in the record are text,
  "Time**Sp**ace Bomb".
- `0x370` is read at the start of `doman` `P1[3..=18]`, which choose their dialogue by it. These
  operands cannot be text. Test
  `man_variant_carrier_census_disc.rs::flag_0x370_writer_is_the_doman_p1_15_usha_latch`; a SET
  during normal play (the recording tool saves a state for flag 880) confirms the order.

**Chapter 3: Karisto (`map03` and its scenes).** Test `map03_karisto_region_gate_families`.

- `map03` connects the other scenes and has no records with flags. It does set one flag in a
  script: `map03 P2[15]` sets `0x378` (`+0x9E`, between a 180-frame camera wait and the particle
  emitters), which `doman` and `map03` itself read.
- `bubu2`: a short chain through C2 lists. `bubu1` has no field MAN.
- `son` and `deroa`: a few records that run once. `deroa` leads to the underground `chitei2`.
  `son`'s NPC records start with one flag per NPC (`P1[14]`: `Test 0x62E` -> skip / `Set 0x62E` at
  `+0x52`) and also test taiku's `0x382`.
- `korb3`, the way to the Karisto castle: nine records `P2[5..=13]`, each with a flag of its own
  and all with `0x403`, "all done".

**Chapter 3: inside the Karisto castle (`kor` / `koin` scenes and `chitei2`).** Tests
`chapter3_karisto_castle_gate_families` and `chapter3_koin_family_and_writer_pins`.

- `kor`: events that run once (`0x408`, read by `korout`; `0x409` / `0x40A`, set by their own
  records) and a **group of doors** with `0x612` in their C2. The entry scripts of partition 0 set
  `0x612`, and each door's record clears it again. `kor3` / `kor4` use the same flag for their
  doors.
- `kor5`: a chain of three steps, `0x43A -> 0x436 -> 0x6C4`.
- `koin1b` is `koin1` at another point of the story (the same headers, with a pair of ops for
  `0x00B` added). It has the SET of `0x3DA`, which `koin1` needs. `koin1`'s `P2[9..10]` are a pair
  that sets and clears `0x50A`.
- `chitei2`: the groups `0x470` / `0x4F0` and `0x4C4` / `0x4C6` / `0x4C8` / `0x4C9`.
  `map03 P2[19]` also sets `0x4C8`.
- `korb2` / `koin2` / `koin6` have no records with flags.
- `koin3 P2[8]` and the old copy `other7 P2[5]` both set `0x430` (`koin3` body `+0xA40`, on a
  `JmpRel` branch between `CC` camera ops), which the ending scene `edlast` reads.
- **`0x50A` is the result of a minigame in the Sol game hall, and the minigame overlays write it
  in native code**, which a count over MAN scripts cannot see. The Muscle Dome (PROT 0977) clears
  it after a match (`0x801D0FF8`) and sets it after a win (`0x801D101C`; the overlay's own debug
  strings say `WIn on` / `WIn off`). The dance overlays (0978..0980) set it at the start
  (`0x801CF968`) and clear it when the goal is missed (`0x801CFF10`). `koin1` has the doors to the
  Muscle Dome and Baka Fighter (`3E 69` / `3E 68`), `koin3` those to the dance (`3E 6A`), and
  `koin1 P2[9]` (C2=[`0x50A`]) is the return after a victory.
- **`0x5D6` is set by the script that depends on it.** In `koin4 P1[15]`, after the line "If you
  have money", come `48` (a one-byte op without effect) and `55 D6`; `P2[3]` has the same block.
  The bytes to search for are `55 D6` and not `D6 05`, and a decoder that stops at a record's
  first text does not reach them. The search of native code
  (`scripts/asset-investigation/flag_helper_call_sweep.py`, the flag sub-ops of the move VM, the
  count over the motion VM) excludes only **native** writers. See
  [script-vm.md](../../../subsystems/script-vm.md) § native flag-bank writers; test
  `koin_gates_0x50a_writer_less_0x5d6_self_latched`.
- Test at run time, `chapter3_karisto_spine_oracle.rs`: Conkram -> deroa -> chitei2, the `kor5`
  chain, the doors and the koin pair all work through `p2_record_gates_pass` +
  `install_gated_p2_record`, without engine code for this chapter.

**Chapter 3: Conkram (`conc*`, the scenes in the past).** Test `chapter3_conkram_gate_families`.

- The central pair is `0x3E1` / `0x3E5`. `conc2 P2[12]` sets `0x3E1`, which `deroa` needs for the
  way down to `chitei2`. `conc3` sets `0x3E5` for itself (`P2[10]`) and also `0x3F9` (`P2[9]`, no
  condition), and `conc P2[10]` needs both.
- `conc` / `concnow` have rows of **soldiers** `r1..rN`, all with the low flag `0x007` in their
  C1. `concnow P0[34]` and `conc2 P0[21]` set it when the soldiers leave.
- `conc` has eleven doors that need `0x6DE`. The entry script sets it by testing the player's
  position, in the same way as kor's `0x612`. The entry scripts of all four scenes (`conc` /
  `conc2` / `conc3` / `concnow P1[0]`) set `0x6DE`.
- `concend` has one record, the epilogue, without a condition.
- `concnow`'s records run once each and set the flag in their own C1: `P2[13]` -> `0x3ED`,
  `P2[14]` -> `0x3EE`, `P2[15]` -> `0x3D2` (at its end, `+0x1483`), `P2[16]` -> `0x3CE`, `P2[18]`
  -> `0x423`, and `P2[20]` -> `0x3CF`.
- **`0x3EF` means that the truth about Conkram is known,** and many scenes test it.
  `concnow P2[15]` sets it on a branch (`+0xDDD`, after the emitters and a music cue, with a jump
  to the end of the record). Its operand byte is not an ASCII character, so the reads that are
  found are real: `Test` ops in fifteen scenes, in Sebucus (`balden` / `balden2` / `bylon` /
  `dolk2` / `geremi` / `jiji` / `rayman` / `rayman2` / `retock` / `ropeway`) and Karisto (`koin1`
  / `koin2` / `son` / `doman`).
- **`0x423` is a message to another scene.** `concnow` sets it, and the next visit to `conc2` uses
  it up: `conc2 P1[0]` runs `Test 0x423` -> `Clear 0x423`, `Set 0x664`, `SpawnRecord 0x69` at
  `+0xDB..+0xE8`. `conc` reads `0x664`.

**Patterns in all regions.**

- Two low flags select a version of a scene and are in the header of nearly every record of that
  version: `0x7` (`rayman2`, `retockin`, `town0d`) and `0xF` (`dohaty`, `nilboa`, `nilboa2`).
- `0x7` is set at the end of the opening of a new game, when `opdeene` hands over to `town01`,
  together with `549` / `0x226` (`captures/state_poll/2026-07-29T20-20-05Z`). The selection of
  versions is thus prepared from the start.
- The scenes that connect a region have few or no flags; the dungeons control the story.
- `0x522..0x531` lie among the story flags, but the engine uses them as scratch: one of them
  selects the exit, and the others synchronize the fade, in the entry script of nearly every scene
  ([script-vm.md](../../../subsystems/script-vm.md) § the `0x527..0x531` scene-transition scratch
  band).
- If a flag's operand byte is a printable ASCII character, reads that look clean can be pairs of
  letters in dialogue (`ta` / `s,` / `Sp`). The long lists of readers of `0x461` and `0x32C`
  disappear completely under this check ([script-vm.md](../../../subsystems/script-vm.md) § ASCII
  dialogue aliases).

**Order of play from recordings.** The recordings are `captures/state_poll/2026-07-29T20-20-05Z` /
`2026-07-29T22-21-04Z` / `2026-07-29T22-53-56Z`, read with `analyze_state_poll.py --only flags`.
Loading a save state also changes flags, and these changes have to be excluded. They can be
recognized by a change of mode, `flagclr` rows and a complete rewrite of the inventory in one
tick, with the new scene appearing about 43 ticks later.

| Region | Order in which the flags are set (tile) |
|---|---|
| `retona` | `0x354` @(67,80) -> `0x355` @(69,78) -> `0x356` @(68,80) -> `0x3AD` @(66,79). `0x357` is set on the next entry (in a mode-2 frame after a visit to the overworld), when `P1[0]` replaces `0x3AD` by it. Then `0x367` @(67,78). `0x353` is already set in the starting state. |
| `dohaty` | One walk along the corridor: `0x343` + `0x63D` @(23,42) -> `0x344` @(23,50) -> `0x345` @(23,53), with `0x39F` / `0x65A` in between. Both the `0x344` of `P2[10]` and the `0x63D` pair happen. The last event @(23,56) sets `0x1D4`, which is in the C1 list of `balden P2[0]`. |
| `taiku` | `0x517` @(54,17) -> `0x519` @(54,7) -> `0x38F` @(54,40) -> the `P2[16]` pair `0x380` + `0x382` @(16,28), in one tick. The other self-latch, `0x390`, is not set (a branch or optional content). |
| `kor5` | `0x43A` @(32,92) -> `0x436` @(32,40). `0x6C4` appears only among the changes from loading a state. |
| `korb3` | `0x41D` @(36,21) (its C2 includes kor5's `0x436`, set earlier in normal play) -> `0x41E` @(36,23) -> `0x41F` @(37,24). |
| `map03` hub | `P2[15]` `0x378` @(93,69). |
| Main story of Sebucus | teien `0x1C8` @(41,45) -> `0x1C9` @(44,43) -> `0x332` @(44,47) -> tower `0x1C7` @(13,69) -> geremi `0x1BF` @(34,117). `tunnelc P2[6]` sets `0x34A` @(23,45); its `P1[4]` `0x360` / `0x362` are not set (they are on branches). balden's `0x1D5` is set at the exit tile of `tunnelc` (60,16), and its own `0x5B3` is not set. |
| Rim Elm opening | `549` at the end of the opening, with `0x226` in the same event. |

- **`korb3`'s nine records do not work as their description suggests.** `0x403` is set on the
  overworld `map03` at the way to the castle (72,41), *before* any of the nine flags. All nine C2
  flags (`0x43E..=0x444`, `0x459`, `0x45C`) are then set together on arrival in `korb3` (the music
  stops, nine sets, new music; no sign of a loaded state). `0x403` in their C1 therefore stops the
  nine records before they can ever run.
- `ropeway` / `ropeway2` / `jiji` are also visited in normal play in these recordings.
- Visited in these recordings **without** setting any flag of their group: `retock` / `retockin`
  (entered with `0x357` set; `0x502` is not set), `doman` (only `0x379` is set, whose purpose is
  not known; `0x3FB` is not), `nilboa` / `nilboa2` and `son` (entered from loaded states in the
  middle of their story; the only nilboa changes are from a load).

**Order between two saves (disassembly).** The saves on the playthrough cards place each remaining
group between two milestones. If a group has several writes between the same two saves, the
scripts decide their order. Only real story SETs are counted (decoded cleanly, not text and not a
developer's flag menu):

- **`rayman`: `0x201 -> 0x1FB -> 0x200 -> 0x1FC` is the only possible order.** The talk record
  `P1[47]` sets `0x201`; `P2[12]` (C2 `0x201`) sets `0x1FB`, `P2[18]` (C2 `0x1FB`) sets `0x200`,
  and `P2[19]` (C2 `0x200`) sets `0x1FC`. Each flag has one writer, and each writer needs the flag
  before.
- **`bubu2`: `0x609`, then `0x3D3`, in one event.** Once `0x608` is set (between the two saves
  before), `P2[0]` (C1 `0x3D3`, C2 `0x608`) sets `0x609` and `0x3D3` in adjacent instructions
  (body `+0x1E` / `+0x20`). `P2[2]` has `0x608` in its C1, and the `0x609` from `P2[0]` stops
  `P2[3]`.
- **retock: `0x502` before `0x33B`.** `retock P2[33]` (C1 `0x502`, C2 `0x357`) sets `0x502`. Two
  records contain a spawn of it. `P1[32]`, a stand-in for Eliza at `(121, 14)`, is placed only
  while `0x357` is set and `0x33B` is clear. Touching it starts `P2[16]`, which sets `0x63C`, and
  after that `P2[33]`. Eliza's own talk `P1[31]` has the same spawn behind a test of `0x33B`, but
  it is off the map until `0x33B` is set, and from then on the test goes to her later lines, so
  that spawn never runs.
  `jagaroom P2[8]` sets `0x33B` (C2 `0x351`, which the actor of `jagaroom P1[8]` sets when it is
  created), and nothing there waits for `0x502`. A player who gets `0x33B` first can never set
  `0x502`; the Dohati save has both. The whole chain is
  `0x357 -> 0x63C -> 0x502 -> 0x33B -> 0x34F` (`jagaroom P2[9]`, C2 `0x33B`).
- **deroa: `0x3E1` before `0x46D`.** `P2[4]` has C1 `0x46D`, C2 `0x3E1`; `P2[5]` / `P2[6]` have
  only their own flag.
- `retock P1[1]` / `retockin P1[1]` also write `0x33B`, `0x502` and `0x357`, but these are
  developers' flag menus (runs of flag ops that end in a `JmpRel` back to the choice) and not part
  of the story.

Test: `man_variant_carrier_census_disc.rs::region_gate_in_bracket_write_order`.

#### The play-order residual

This section lists what no recording shows in normal play, and why it leaves no question open. The
general C1 / C2 mechanism handles every group.

**Arrival measured, events not played:** `rayman`, `station`, `station3`, `bubu1` / `bubu2` and
`deroa`, each entered from a memory-card save
([`script-vm/flag-bank.md`](../../../subsystems/script-vm/flag-bank.md#what-arriving-in-a-spoke-writes)).

- No group of flags is set on arrival. Each scene sets only its own arrival flag in
  `0x491..0x49C`, at `+0x18` of the entry script. `map03` keeps the stage of the story as one of
  the flags `0x56D..0x570`, and every entry clears `0x526..0x52E`.
- The chains need the player to step on a tile or talk: `rayman`'s
  `0x201 -> 0x1FB -> 0x200 -> 0x1FC`, `bubu2`'s C2 list, `station` / `station3` after `taiku`'s
  `0x38F`, `deroa`'s way down after `0x3E1`. `rayman2` also needs flag `0x1D5`, which every
  playthrough save from Mt. Letona on has.

**Visited without setting a flag of the group:** `retock` / `retockin`. `0x357` is already set,
and `0x502` is not set because its record is started by touching Eliza's stand-in `P1[32]`. Captured in other
recordings: `doman`'s `0x3FB` (`P2[4]`), the flags of `son`'s arrival, and `kor5`'s last flag
`0x6C4` (`P2[8]`, with its `0x436` set by hand and not played). The flags on entry to retock /
doman / nilboa are measured ([field / locomotion](../field.md)). `retock`, `doman`, `nilboa`,
`son` and the end of `kor5` can be played from a card save in the catalogue. The other scenes
cannot be reached from any card.

**Saves place every remaining group between two milestones.** The two playthrough cards have one
retail save per milestone of the story. A flag that is clear in one save and set in the next was
written between them (`region_gate_card_brackets`, which needs the saves).

| Flags | Between |
|---|---|
| `rayman`'s `0x201`, `0x1FB`, `0x200`, `0x1FC` | Sky Gardens and the Fire Path |
| `0x1D5` | the Fire Path and Mt. Letona |
| retock's `0x357` | Mt. Letona and Ratayu |
| `0x33B`, `0x502` | Ratayu and Dohati's Castle |
| `bubu2`'s `0x608` | Dohati and Sol Tower |
| `bubu2`'s `0x3D3` / `0x609`, doman's `0x3FB` | the Sol Tower B2 and Usha saves |
| the end of `kor5` | the two Sol Tower saves |
| `0x370` | Usha and Nivora |
| `0x378`, `0x3A6`, `0x60D` | Nivora and Zora |
| `0x38F`, `0x3A7` | Zora and Conkram |
| deroa's `0x3E1` / `0x46D..0x46F` | Rogue's Tower and Jette's Fortress |

**The scripts leave two orders open,** and neither can be observed:

- **doman's `0x3FB` and bubu2's pair.** `doman P2[4]` depends only on its own C1 flag, so the
  order is the player's route between the two scenes.
- **deroa's `0x46E` / `0x46F` and `0x46D`.** `P2[5]` and `P2[6]` depend only on their own C1 flag,
  and no op `0x44` in deroa starts them. A walk-on tile does, so the order is where the player
  walks.
- Every reader of the three flags reads only that one. `0x3FB` has no field-VM `TEST` anywhere. It
  is in the C1 of its writer `doman P2[4]` and of `P2[3]` in the two ending scenes `edbalden` /
  `eddoman`, each with `[0x3FB]` alone.
- `0x46E` has one reader, `deroa P2[8]`, which contains only that test, `[4C 38]` (looking up the
  camera region at the player's tile) and an idle loop.
- `0x46F` has two readers, objects in deroa: `P0[0]` moves its object off the map with
  `MoveTo 7F 7F` when the flag is set, and `P0[5]` uses `[4C 42]` with target `-600` when it is
  set and `-1500` when it is clear.
- No record has any of the three in its C2, and SCUS and the overlay images have no literal call
  of the flag helpers `FUN_8003CE08` / `_CE34` / `_CE64` with these ids. The saves before and
  after confirm each flag's value. Test `region_gate_unordered_flags_have_no_joint_reader`.

**Measuring the arrival in a scene without walking there.** A walk-on door is an exact tile in the
`.MAP` kind-1 trigger table. Writing the position of a door tile into the player object goes
through the door in about ninety vsyncs
([`autorun_w5a_poke_walk.lua`](../../../../scripts/pcsx-redux/autorun_w5a_poke_walk.lua); the door
tiles are in the `+0x10000` / `+0x12000` trigger rows of each `.MAP`). A door with a Yes / No
question also needs one press of confirm. With the write watch on a single flag
([`autorun_w5a_flag_watch.lua`](../../../../scripts/pcsx-redux/autorun_w5a_flag_watch.lua)) this
takes one run per scene from a card save in the region. It measures the arrival and never the
walk. A flag that the entry script writes every other frame selects one of several states or shows
a position; it does not record progress (`chitei2`, `conc`;
[`script-vm/flag-bank.md`](../../../subsystems/script-vm/flag-bank.md#a-system-flag-can-be-a-live-position-test-not-progress)).

### Spine flag `0x482` (Drake mist-wall) writer

*Status:* resolved, nothing writes it. Evidence: `capture`.

**The flag is never set.** The C1 of `map01` P2[34..36] therefore never blocks these records, and
the walls do not disappear because of a flag.

- A write watch on byte `0x800857E8` (`autorun_flag_writer_watch.lua`) covered everything after
  the Zeto fight (end of the battle, the video in which the mist clears, arrival in `map01`). The
  only write is the SET helper setting `0x484` again (store `FUN_8003CE08+0x28`, `ra 0x801E3598`).
  `0x482` never changes.
- It is clear in every state up to the Karisto part of the game (its neighbours `0x484..0x487` are
  at `0x0F`), and all 37 census sites are `DESYNCED`, that is, decoded out of step.
- The flag could matter only if the engine set the C1 flag itself when the record runs (when the
  player walks into a wall).

<a id="flag-0x63a---the-vellvozz-p27-gate-with-no-script-writer"></a>

### Flag `0x63A`, the `vell` / `vozz` `P2[7]` gate

*Status:* resolved, scripts set it. Evidence: `capture`.

- With the scene ranges in retail's numbering the census shows eight **clean** sites. They are
  pairs of Set and Clear in the variant of rikuroa after Caruban (PROT 0157 P2[29]/[30], op
  `0x56`/`0x66`), rikuroa2 (PROT 0122 variant), retockin (PROT 0281 P2[7]/[8]) and edretoin (PROT
  0800 P2[7]/[8]).
- These come late in the game, so the C1 `[0x63A, 0x7]` of vell and vozz lets the record run
  during the whole first visit.
- Retail states agree: `0x63A` is clear up to the Karisto part, while its byte already has `0x0C`
  (`0x63C`/`0x63D` set).
- The byte of `0x63A` is `0x80085758 + (0x63A >> 3) = 0x8008581F` (not `0x800858C7`).

<a id="cave01-p216-spawner---the-slot-counted-interact-chain"></a>

### The `cave01` `P2[16]` spawner

*Status:* resolved. Evidence: `capture`.

`P2[16]`, which sets `0x15D`, has no condition of its own. `P2[12]` starts it once a counter
reaches 8, and every talk with a creature increases the counter. PROT numbers are extraction
indices (cave01 = PROT extraction 38).

| Record | Role | Bytes / offsets |
|---|---|---|
| `P2[16]` (global `0x1E`) | sets `0x15D`, no condition | `51 5D` at body `+0x22`, MAN `0x3C10` |
| `P2[12]` (global `0x1A`) | increases counter 0, tests it and starts `P2[16]` | starts with `4C CB 00 01 00` (counter 0 += 1); test `4E 00 50 08 00 06 00` at `+0x15`; `44 1E` at body `+0x1C`, MAN `0x35B9` |
| `P1[3..7]` | the five talks with creatures; each starts `P2[12]` once per talk | `44 1A` at the end of the branch for the first talk: `P1[3]` `+0x2CC` = MAN `0x1CE4`, the others at `0x1FCC` / `0x22B6` / `0x259E` / `0x2888` |
| `P1[2]` | the main NPC, whose record tests `0x15E`/`0x15D`/…/`0x157` in turn; sets counter 0 to zero | `4C CA 00 00 00` at `+0x0C` |

- **The test** is op `0x4E` **sub-5, which compares a counter**. While `0x801C6460[0]` < 8 it
  jumps past the start of `P2[16]` (to the `0x166`→`0x167`→`0x168` counter at `+0x20`); at 8 it
  continues into the `44 1E`.
- **How five creatures give a count of 8.** The flags for "already talked", `0x161..0x165`, are
  cleared again inside the talk scripts (`P1[3]` `+0x82..+0x8A`), so the player can talk to a
  creature more than once.
- All op-`0x4E` sub-ops `0..9` compare something: [the 0x4E
  details](../../re-do-not-re-walk/battle.md#op-0x4e-sub-op-family---every-sub-op-09-is-a-compare).

<a id="0x4c-0x51-byte-3-reconcile---facing-wins-no-motion-bytecode-synthesis"></a>

### Byte `+3` of op `4C 51`

*Status:* resolved. Evidence: `disassembly`.

- **`4C 51`** (dispatcher `overlay_0897_801de840.txt`, case 5 sub 1) uses byte `+3` **only** as
  `[bit7 -> actor render flag 0x1000000 (special model) | low nibble -> +0x26 = heading LUT 0x80073F04[b & 0xF]]`.
  The op has **no speed operand**. Byte `+4` is the id of the movement clip, written to `+0x5C`
  and used by `FUN_800204F8`. Targets other than the player also store their current tile in
  `+0x8C/+0x8D`. The `FUN_801D81E0` at the end moves the actor in the active list (`FUN_800204A4`
  / `FUN_80020454`, unlink and link) and builds no bytecode.
- **The speed `depth & 7`** belongs to the **third operand of the walking op `0x47`**. In
  `FUN_8003774C`, case `0x47` computes `4 << (b & 7)` (step per frame `0x80 * dt / that`), and the
  high nibble selects how the actor approaches. Ops `0x37`/`0x41` encode the step as
  `(op0 >> 5 & 4) | (op1 >> 6)` in their two operand bytes (`ghidra/scripts/funcs/8003774c.txt`).
- **No motion bytecode is generated.** The field-VM ops `0x37`/`0x41`/`0x47`, and `0x38` with a
  time, store the address of the current instruction at actor `+0x94`, set the progress `+0x54` to
  zero and set actor flag `0x400` (dispatcher cases `0x37/0x41`, `0x38`, `0x47`). `FUN_8003774C`
  then reads the record's bytes **where they are**. It even understands the field VM's `0x80` form
  with a target (`0xF8` player / `0xFB` world-map entity / placement id, compared with actor
  `+0x50`).

In the port, `placement_glide_speed` takes the speed from the operands of `0x37`/`0x41`/`0x47`
(`placement_yield_step`) and of the wandering ops in section 1 (`placement_wander_step`). Reading
the facing nibble as a speed remains only as a documented last resort. Byte `+3` of `4C 51` sets
only the facing and the special-model flag (`placement_initial_facing`). This is described in full
in [field-locomotion.md](../../../subsystems/field-locomotion.md) § NPC initial facing / § NPC
glide speed.
