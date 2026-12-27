# Settled threads: Battle - Encounters, scripted fights and story flags

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [battle area's pages](../battle.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

This page covers how a fight is set up from the field: encounter records, scripted fights and
tutorials, and the story flags around them. It also has some field-script threads that are filed
in this area. An *arm* is one case of a jump table. In the names of records, `P1[10]` is record 10
of partition 1 of the scene's MAN file.

## Detailed write-ups

Threads whose answer needs more than a table cell. Every other thread is a row of the table under [Threads](#threads).

- [Uru Mais warp-pad flags `0x138..0x13F`](#uru-mais-warp-pad-flags-0x1380x13f)
- [Encounter MAN sub-section layout](#encounter-man-sub-section-layout)
- [Scripted Tetsu encounter → Battle (v0.1 oracle Battle leg)](#scripted-tetsu-encounter--battle-v01-oracle-battle-leg)
- [Census of `_DAT_8007BA78`](#census-of-_dat_8007ba78)
- [The 0xF8 halt-acquire handshake](#the-0xf8-halt-acquire-handshake)
- [Target of op `0x23` MOVE_TO](#target-of-op-0x23-move_to)

## Threads

| Thread | Status | Evidence | Answer |
|---|---|---|---|
| Is every bit of the ability field at character record `+0xF4` / `+0xF8` known? | resolved (yes: they are the 64 accessory passives) | `disassembly` | The two words are one 64-bit field. `FUN_80042558`, which adds up the stats, turns each equipped item's passive index into bit `index` of `+0xF4` (`sltiu` `< 0x40` at `0x80042664`, `sllv` / `or` / `sw` at `0x80042684..0x8004268C`). It does so for all three characters, in the party or not (`0x80042D8C`), so a party-wide passive of an absent member still counts. All 64 indices are listed with names, scopes and readers on [accessory-passive-table.md](../../../formats/accessory-passive-table.md#the-64-passive-indices). The bits named on [battle-formulas.md](../../../subsystems/battle-formulas.md) are entries of that table. |
| Does the port set up the fight against monster `0xAF` (Tetsu) as retail does? | resolved (yes) | `disassembly` | Tetsu's only row, `town0d` row 4, has header byte `1`, so `ctx+0x287 = 4`, Run is refused and the formation roll is skipped. Battle init still sets `0x200`: its `0xAF` code (`0x800519DC..0x80051A04`) runs after the loop over the seats without looking at the row. The one position is `(0, 800)` in both position tables, which are identical for 1 and 2 monsters, and every library battle with one monster has it. The engine enters the row this way (`tetsu_row_is_flagged_and_forbids_the_ra_seru`). The player may lose ([script-readable outcome](../../../subsystems/battle-round-loop.md)). No save state is inside this fight. The tutorial match is monster `0x4F`, with the word `0`. |
| Why does the sparring match with Tetsu never open with a back attack? | resolved (the battle-stage id skips the formation roll) | `disassembly` | Its `3E FF` row (`town01` row 4) has header byte 0, but `FUN_80051D84` also skips the roll when `DAT_8007B64A` is set (`0x80051DB8`), and the tutorial sets it. |
| How is the encounter section of a MAN file laid out? | resolved (header shape corrected) | `disassembly` | [details ↓](#encounter-man-sub-section-layout) |
| How does the first boss fight start? | resolved | `disassembly` | A scripted battle starts with field-VM op `3E FF <formation_row>` ([battle.md](../../../subsystems/battle.md#scripted-battle-entry-3e-ff-row)): Zeto = garmel `P2[12]` row 9 (one `0x4B`), Caruban = rikuroa `P1[3]` row 17 (one `0x49`, `World::run_boss_stager_record`). `DAT_8007b7fc` has no writer in `SCUS_942.54` or any static overlay (absolute, gp-relative and constructed addresses). Its readers show that it is a debug formation id. Battle init `FUN_80055b6c` (`0x80055BF8..0x80055C24`) → `FUN_8005567c` fills the formation cells `DAT_8007BD0C+` from it (`sb` at `0x80055698..0x800556A8`), and `FUN_80046A20` goes to the mode-0 debug menu when it is not zero (`0x80046DDC`). Retail never sets it. |
| How does the scripted fight with Tetsu start (the battle part of the v0.1 test)? | resolved | `capture` | All three inputs are on the disc. The formation row is the op `3E FF 04` in `P1[10]` (row 4 = Tetsu alone). The partner is moved by `P1[10]`'s `4C 51 15 0E 07 22` NpcRun to tile `(21,14)` = `RIM_ELM_SPARRING_CARRIER_TUTORIAL_POS`. The Yes/No is an option picker inside the MES text (handler `FUN_80038050`), not a field-VM opcode. [details ↓](#scripted-tetsu-encounter--battle-v01-oracle-battle-leg) |
| Which entry numbers does `Scene::load` use for a CDNAME block (`raw = extraction + 2`)? | resolved (the engine converts; wrong attributions corrected) | `capture` | A raw-TOC number used as an extraction index is two entries too late. It misses a block's first two entries and includes two of the next. `Scene::load` converts it. Counted correctly, the `.MAP` is the FIRST entry of its block (not "two below"). "suimon == dolk2 MAN" and "rikuroa MAN = [18,70,20]" are files of the next block under the wrong label, and "urudre1 tests 0x15E" and "0x63A has no writer" are false. "0x1BE = rikuroa Zeto gate" is a flag that geremi's arrival sets once. The first blocks (defines 0/1, inside the TOC header rows) keep the old windows. See [cdname.md](../../../formats/cdname.md#numbering-space). |
| Where does the bytecode of the motion VM (`FUN_80038158`) come from, and which flags does it set? | resolved (source found; it sets none of the main story flags) | `capture` | The bytecode of the second motion VM is **MAN tail-section 1** (installer `FUN_8003A9D4`; parser `legaia_scene_formats::man_motion`; layout and op table in [`motion-vm.md`](../../../subsystems/motion-vm.md#the-second-motion-vm---fun_80038158)). A search of the disc for op-7/op-8 (`--motion-flag-census`) finds only the walking areas of overworld characters and one `town0b` clear. `0x142`/`0x482`/`0x1BE` and `549` appear in NO stream, so the claim "549 set by op-7 bytecode" is **falsified**. Test `motion_flag_census_disc.rs`. |
| How does the debug menu's "STR trigger" teleport the player and set flags? | resolved (there is no table of events per FMV; the developer tools do it) | `disassembly` | [details ↓](#the-_dat_8007ba78-census-is-closed) |
| How does a spawned record that acts on the player channel (`0xF8`) wait for ExecMove and HaltAcquire? | resolved (retail's method is known; the port's differs) | `disassembly` | [details ↓](#the-0xf8-halt-acquire-handshake) |
| Why does the `scene_destinations` scan of partition 1 miss some door names? | resolved (they are only in partition 2, which is now read too) | `capture` | Names found only in partition 2 belong to **exit doors** of towns and dungeons, whose records also move the characters: `town01`→`map01` (Rim Elm's exit to the overworld; partition 1 alone gives *zero* destinations for town01), `retockin`→`retona`, `geremi`→`map02`/`tower`, in all 13 scenes / 14 destinations. `jouinb`→`jouina` is not one of them: the partition 1 scan finds it after resynchronising. `legaia_scene_formats::man_edit::scene_destinations`, also used by the engine, reads partition 1, then the cleanly decoded records of partition 2, and removes duplicates by `(name, index)`. Test `scene_destinations_p2_disc.rs`. |
| Where do dolk2 and rikuroa get their MAN from (the "v12-embedded MAN" was an over-read)? | resolved (from a streaming entry) | `capture` | Their own `base+3` bundles are the count=4 form without a MAN, `[1,2,6,0x14]`. The "embedded MAN at 0x1000" inside their SceneV12Table entries is the start of the next scene's bundle (suimon's / geremi's; [scene-v12-table.md](../../../formats/scene-v12-table.md) § over-read). Retail reads their scripts from the type-3 chunk of the block's separate `data_field_streaming` entry (`dolk2` ext 70 `[29,73,17]`, `rikuroa` ext 157 `[13,29,64]`; a live script heap matches byte for byte at the Caruban scene). Engine: `field_man_payload` falls back to it (`streaming_man_payloads`), with the corrected `Scene::load` windows; test `v12_bundle_man_disc.rs`. |
| What do the 8 flags `[0x138..0x13F]` of the kor scenes' op-0x49 do? | resolved (they remember the destination of an Uru Mais warp pad) | `disassembly` | [details ↓](#kor-family-op-0x49-flag-window-0x1380x13f---uru-mais-warp-pad-picker) |
| What writes the forced battle id `DAT_8007B7FC`? | resolved (the debug menu, PROT 0971) | `disassembly` | The address is in its `BATTLE` row at `0x801CF9D8`, and the value editor stores through it at `0x801CEDC8` / `0x801CEE20` ([battle round loop](../../../subsystems/battle-round-loop.md#dat_8007b7fc-is-a-writer-less-debug-forced-battle-id)). |

<a id="kor-family-op-0x49-flag-window-0x1380x13f---uru-mais-warp-pad-picker"></a>

### Uru Mais warp-pad flags `0x138..0x13F`

*Status:* resolved. Evidence: `disassembly`.

Each flag is one destination row in the **teleport-pad picker** of the Uru Mais dream shrine.

- **Pad records** (kor `P2[17..20]`, kor3 `P2[9..12]`, kor4 `P2[4..7]`; extraction PROT
  483/492/501) clear all eight flags, set the flag of **their own row** (kor pads ->
  `0x138..0x13B`, kor3 -> `0x13C`/`0x13D`, kor4 -> `0x13E`/`0x13F`), and run the `FUN_801EF014`
  picker. Eight `0x71` tests follow. The code after each clears `0x612`, fades, stops the BGM and
  executes a **named `0x3F` SceneChange** (kor `P2[17]` body `+0x8D..+0x1C6`):

| rows | destination |
|---|---|
| 0..3 | `KOR` entries `(0x0E,0x35)` / `(0x1E,0x35)` / `(0x2E,0x35)` / `(0x3E,0x35)` |
| 4..5 | `KOR3` entries `(0x70,0x25)` / `(0x0D,0x36)` |
| 6..7 | `KOR4` entries `(0x27,0x27)` / `(0x1E,0x3E)` |

- **Picker behaviour.** State 0 puts the cursor on the flag that is set ("you are here") and
  clears all eight. Confirming a **different** row sets `base + selection`. The current row or a
  cancel sets nothing, so all tests fail and the code at `+0x1C9` leaves the player in place
  (clear `0x136`/`0x137`, fade back, wait).
- **Descriptor fields** (`ghidra/scripts/funcs/801ef014.txt`): `+2` `default` is the **first
  visible row** and `+3` `rows` the number of visible rows. There are two descriptors: the full
  8-row menu (selected by state flag `0x136`) and a menu of rows 4..7, the chambers only (`0x137`;
  kor3/kor4 have a pair of records per pad, one per menu).
- **`0x137` and the kor pads.** The kor `P2[17..20]` records set only `0x136`, never `0x137`. As
  far as the scripts show, neither flag can be reached from any pad.
- **`rows * 16` is the height of the menu in pixels.** The `sll v0,v0,0x4` at `0x801EF160` stores
  to `0x801F2B98 + 0x196` = record 14, field `+0xE`, of the `0x1C`-stride window-descriptor array
  (stride from `FUN_801E9B3C`'s `sll 3 / subu / sll 2`). The picker's command list at `0x801F3304`
  is `0001 000E`, window id 14. `FUN_80032434` copies `+0xE` into the live window's `+0x10`
  (`0x80032484` → `0x800325D4`), the field that `FUN_800326AC`, which creates windows for the
  menu, fills from its descriptor's `h`.
- **Cells.** System-UI plates from the widget table at SCUS `0x800732A4`: record `0x4F` is the "B1F"
  plate, `0x50..0x56` the digits 1..7, `0x57` the "F" suffix, `0x58..0x60` the same set marked in
  yellow. The legend is the Cross / Circle icons (`0x37` / `0x38`) and the field-overlay strings at
  `0x801CF0B8` / `0x801CF0C4` (records checked against a mednafen state's VRAM).

Port: `engine-field::field_submode_flag_window` runs slot `0x23` in the field, and both hosts draw
it.

### Encounter MAN sub-section layout

*Status:* resolved

`FUN_8003AEB0` shows the layout: the MAN header is followed by **six** sections, and the encounter
section of a scene can be read directly from the disc bytes.

- Header: `+0x22`, `+0x24`, `+0x26` are signed-16 **record counts** of 3-byte records (assembled
  from `lbu` pairs then `sll 16` / `sra 16` at `0x8003B04C..0x8003B098`); `+0x28` is a **u24**
  (`0x8003B108..0x8003B120`). They are not four signed-16 section offsets.
- Region table (section 3): an array of 18-byte records at `_DAT_801c6ea4 + 0x4`, after a count.
  `byte[0]` is the kind. `bytes[1..4]` are a box in tiles, `[minX, minZ, maxX, maxZ]`, which
  `FUN_801dba20(tileX, tileZ)` searches with `tile = (player_pos - 0x40) >> 7`. `bytes[5..17]` are
  a camera preset for the region. It is divided in one of three ways, by `byte[5] >> 4`, into the
  camera globals `0x8007B607..0x8007B627`, which the camera-param builder `FUN_801dab90`, the
  arrival handler `FUN_801dbec4` and camera-config `FUN_801dbc20` use.
- Records of the mask kind also copy `bytes[1..4]` to scratchpad `0x1F8003E8..EB` (the same values
  as `0x801F2778..84`): the [visible tile
  window](../../../formats/encounter.md#the-scratchpad-window-0x1f8003e8eb).
- Port: `legaia_engine_battle::encounter_man::scene_encounter_from_man` builds an `EncounterTable`
  per scene for the single towns and the kingdom-bundle scenes (`find_bundle` finds the
  `count = 6` MAN form). `legaia_engine_field::field_regions::zone_query` (`FUN_801dba20`, with
  the `.MAP` region scan `FUN_80017fbc` and the attribute refresh `FUN_800180ec`) is called by
  `World::refresh_field_regions` each time the player enters a tile.
- The section that places actors for the world overview (`FUN_8003A1E4`) is covered by the
  world-overview threads.

Owning page: [`encounter.md`](../../../formats/encounter.md#man-section-3-the-camera-region-table).

### Scripted Tetsu encounter → Battle (v0.1 oracle Battle leg)

*Status:* mostly

The first fight with Tetsu starts from a **field entity of its own in the MAN** (the sparring
partner), through dialogue. From a cold boot into a new game, the engine reaches the battle by
walking to the partner, talking and accepting. The test arranges one step itself: the cold boot
skips the part of the opening that moves the partner.

- **Launch** (`FUN_801DA51C` + RAM from states): in state 1 the entity copies its `entity[+0x94]`
  formation into cell `0x8007BD0C` and then, through the `case 2/3` fall-through, writes
  `_DAT_8007B83C = 8`, which starts the battle. Entering the scene does not start it, and neither
  does an inline op: town01's partition-1 scripts, read op by op, have zero `[1][0x4F]` sites.
- **Formation:** the ordinary scripted-battle op `3E FF 04` in `P1[10]` at record offset `+0x7F7`
  (MAN body `0x01B67`) points `actor[+0x94]` at town01 MAN formation index 4, which is monster
  archive id `0x4F` (Tetsu) alone, `EncounterRecord::rim_elm_training()`. garmel's Zeto
  (`3E FF 09`) and rikuroa's Caruban (`3E FF 11`) use the same op. It is in the branch after "Come
  at me!" (`WaitFrames 16` and flag sets before it; the adjacent `Test 0x227` / `JmpRel` targets
  are op boundaries). Test
  `rim_elm_sparring_carrier.rs::town01_p1_10_carries_the_tetsu_3e_ff_04_install`.
- **Placement of the partner:** town01 P1 places him at tile (76, 65), model `0x6A`. This is his
  place in the village after the tutorial, in an area that cannot be reached on foot from the
  spawn point (BFS: 2855 reachable sub-cells, and his is not one of them).
- **Move for the opening:** `P1[10]` (`start 0x01370`) contains twice, at record offsets `+0x1D` /
  `+0x28` (MAN body `0x0138D` / `0x01398`), the op `4C 51 15 0E 07 22` = `MenuCtrl` nibble-5
  `NpcRun { x_enc: 21, z_enc: 14, depth: 7, move_id: 0x22 }` (`field_disasm`
  `MenuCtrlKind::Nibble5NpcRun`). Tile `(21,14)` → world `(21*128+64, 14*128+64)` = `(2752, 1856)`
  = `RIM_ELM_SPARRING_CARRIER_TUTORIAL_POS`, and no other record moves anyone there. The two
  identical ops are in the two story-flag branches at the start of the record. In the capture in
  which the player accepts, `actor[+0x90]` points to the `(76,65)` / `0x6A` record. Op
  `0x23 MOVE_TO` is not involved: its only matches are false decodes inside the dialogue text.
- **Coordinates:** the runtime actor uses the same coordinates as the MAN placement.
  `FUN_8003A1E4` spawns at `tile*128 + 0x40` via `FUN_80024C88` with no other offset, and the
  player's cold-boot position `0xA40` is `tile 20*128 + 0x40`.
- **Talk and Yes / No:** talking is a button press, not a field-VM opcode (op `0x3E` with
  `op0 < 100` starts a scripted battle). The Yes / No is an option picker inside the NPC's inline
  `0x1F` dialogue text: a `0x29` that opens the menu and a table of `N*2` bytes with signed
  relative jumps (handler `FUN_80038050`, one of the `FUN_80039B7C` dialogue routines),
  `new_pc = (open + 1 + index*2) + i16_LE(entry[index])`. No opcode reads and compares the answer,
  so a linear disassembly of these records loses its place. Port `legaia_mes::Picker::jump_target` and `InlineDialogue::last_choice` (`crates/engine-field/src/inline_dialogue.rs`).
- **Engine:** entities of this kind come from the scene MAN
  (`man_field_scripts::derive_field_carriers` + `World::install_field_carriers_from_man`) and run
  in `tick_field_carriers`. `World::tick_field_interaction_probe` (`FUN_801cf9f4`) is the
  `DAT_801f2254` test for someone in front of the player: a point at radius 64 in one of the
  compass directions, tested in a box of +/-72 against the positions of the NPCs who can talk
  (`World::npcs.positions`). Talking prepares the fight (`World::carriers.slots` →
  `World::carriers.pending_engage`), and accepting the prompt (the `0x4C` n5 sub-4 op that closes
  the dialogue) starts it. `World::nav_step_toward` walks a BFS route over the collision grid.
- **Tests:** `training_battle.rs` (formation index, the entity's states, accepting in the
  dialogue, `training_reaches_battle_via_interaction_probe`);
  `v0_1_playthrough.rs::v0_1_battle_leg_reaches_battle_from_new_game`
  (`BootSession::begin_new_game` gives Vahn 180 HP, retail's state before the fight) and
  `v0_1_battle_leg_walk_talk_accept` (walk → talk → accept, no teleport; it first places the
  partner at `RIM_ELM_SPARRING_CARRIER_TUTORIAL_POS`, about 6 tiles from the spawn).

<a id="the-_dat_8007ba78-census-is-closed"></a>

### Census of `_DAT_8007BA78`

*Status:* resolved. Evidence: `disassembly`

A search for every form of reference in SCUS, all 1233 PROT entries and the overlay images finds
these:

- two stores: `0x801E30F4` = PROT 0897 `+0x148DC` (the `4C E2` op) and `0x801DDCE8` = PROT 0899
  `+0xF4D0` (the title tick);
- four loads, all in PROT 0970;
- one word with the address at PROT 0971 `+0x1238` = `0x801CFA50`, in the debug menu's pointer
  table of values that can be edited. This shows that the developer menu can change the word, as
  seen in some states;
- zero `gp`-relative `0x760(gp)` references, which a search for absolute addresses alone would
  miss.

Limits: a search of raw bytes cannot see code inside an LZS section. The reading "PROT 0896 has
the same span shifted by `0x9000`" comes from the old entry size, which read into the next entry.

Owning page: [cutscene.md](../../../subsystems/cutscene.md).

### The 0xF8 halt-acquire handshake

*Status:* resolved (retail's method is known; the port's model differs). Evidence: `disassembly`

`0xF8` stands for the player object `_DAT_8007C364` (`FUN_8003C83C`: `li v0,0xf8` /
`lw v0,-0x3c9c(v0)`; the same code is inlined at `0x800377A0` and `0x80037E04`).

- **ExecMove sets up no wait:** `0x801DE998` writes only `+0x5C` / `+0x5E` / `+0x56` and calls
  `FUN_800204F8`.
- **HaltAcquire creates the object that waits:** `0x801DF384` sets `+0x94` and ORs `0x400` into
  `+0x10` (plus the caller's when the target is the player, at `0x801DF404`).
  `0x801DF5AC jal 0x801d25ec` spawns the glide actor and the helper `0x801D5D60`, which polls
  `andi v0,v0,8` at `0x801D5DB4` and clears the halt at `0x801D5DD4` / `0x801D5DFC`.
- **The record waits at its next op for another context.** The busy test at the start of the op,
  `0x801DE90C..0x801DE944`, does not advance the PC, and the run loop reads that as "stop"
  (`0x8003CFF0`). The acquire itself advances 9 bytes (11 for sub-A/B), or 0 on failure.
- There is no PC to resume from further back: the operand `+3` / `+5` halfwords are arguments of
  the tween in `FUN_801D25EC`.

Owning page: [cutscene.md](../../../subsystems/cutscene.md).

<a id="op-0x23-move_to-keys-on-ctx-identity"></a>

### Target of op `0x23` MOVE_TO

*Status:* resolved. Evidence: `disassembly`

The code for the player is chosen by the *pointer* to the executing context, not by the bit for
the player class.

- `0x801DEC7C bne s5,v0` compares the executing context with `_DAT_8007C364`
  (`0x8007C348 + 0x1C`). Only that object reaches `func_0x80017EC8`, which centres the camera
  (`0x801DEC84..0x801DECA8`).
- Every other context takes the code at `0x801DECAC`, which sets the facing and starts the
  movement of its own actor.
- A spawned partition-2 record inherits the `0x1000000` player-class bit. A port that tests the
  bit therefore teleports the player to wherever the record puts its own actor (`keikoku`'s
  arrival record, once op `0x45` does not restart it).
