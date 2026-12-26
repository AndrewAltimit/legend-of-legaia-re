# Settled threads: Battle - Encounters, scripted fights and story flags

One area of the [settled reverse-engineering threads](../../re-settled-threads.md) register,
one of the [battle area's pages](../battle.md). The evidence grades (`disassembly` / `capture` / `decompiled-C` / `inference`) are defined on
[the index page](../../re-settled-threads.md#the-evidence-column).

How a fight is set up from the field: encounter records, scripted fights and tutorials, the story flags around them, and field-script threads filed in this area.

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
| Is the per-character ability bitfield at record `+0xF4` / `+0xF8` catalogued? | resolved (yes - the 64 passive indices) | `disassembly` | The two words are one 64-bit field: the stat aggregator `FUN_80042558` turns each equipped item's passive index into bit `index` of `+0xF4` (`sltiu` `< 0x40` at `0x80042664`, `sllv` / `or` / `sw` at `0x80042684..0x8004268C`) over all three character records with no membership test (`0x80042D8C`), so an absent member's party-wide passive still reaches the global mask; and all 64 indices are tabulated with their names, scopes and readers on [accessory-passive-table.md](../../../formats/accessory-passive-table.md#the-64-passive-indices). The bits named on [battle-formulas.md](../../../subsystems/battle-formulas.md) are entries of that table. |
| Does the fight against monster `0xAF` (Tetsu) seat and flag as retail does? | resolved (yes) | `disassembly` | Tetsu's only row, `town0d` row 4, carries header byte `1`, so `ctx+0x287 = 4`, Run is refused and the roll is skipped. Battle init still raises `0x200`: its `0xAF` arm (`0x800519DC..0x80051A04`) runs straight-line after the seat loop, ungated by the row. The lone seat is `(0, 800)` from either seat family - counts 1 and 2 are authored identical in both, and every solo library battle reads it. The engine enters the row this way (`tetsu_row_is_flagged_and_forbids_the_ra_seru`). Losing is allowed ([script-readable outcome](../../../subsystems/battle-round-loop.md)). No state inside the fight exists; the tutorial spar is monster `0x4F` with the word `0`. |
| Why does the Tetsu spar never open on a back attack? | resolved (the battle-stage id skips the formation roll) | `disassembly` | Its `3E FF` row (`town01` row 4) carries header byte 0, but `FUN_80051D84` also skips the roll on `DAT_8007B64A` at `0x80051DB8`, which the tutorial arm sets. |
| Encounter MAN sub-section layout | resolved (header shape corrected) | `disassembly` | [details ↓](#encounter-man-sub-section-layout) |
| First boss trigger → Battle | resolved | `disassembly` | The scripted-battle arm is the field-VM op `3E FF <formation_row>` ([battle.md](../../../subsystems/battle.md#scripted-battle-entry-3e-ff-row)): Zeto = garmel `P2[12]` row 9 (lone `0x4B`), Caruban = rikuroa stager `P1[3]` row 17 (lone `0x49`, `World::run_boss_stager_record`). `DAT_8007b7fc` is writer-less across `SCUS_942.54` + every static overlay (absolute, gp-relative and materialisation sweep); readers pin it as the debug forced-battle formation id - battle init `FUN_80055b6c` (`0x80055BF8..0x80055C24`) → `FUN_8005567c` seeds the formation cells `DAT_8007BD0C+` from it (`sb` at `0x80055698..0x800556A8`), and `FUN_80046A20` routes a nonzero value to its mode-0 debug-menu exit (`0x80046DDC`). Retail never sets it. |
| Scripted Tetsu encounter → Battle (v0.1 oracle Battle leg) | resolved | `capture` | All three inputs are disc bytes: the formation row is the scripted-battle op `3E FF 04` in `P1[10]` (row 4 = lone Tetsu), the partner's reposition is `P1[10]`'s `4C 51 15 0E 07 22` NpcRun to tile `(21,14)` = `RIM_ELM_SPARRING_CARRIER_TUTORIAL_POS`, and the Yes/No is a MES-embedded option picker (handler `FUN_80038050`), not a field-VM opcode. [details ↓](#scripted-tetsu-encounter--battle-v01-oracle-battle-leg) |
| CDNAME scene-window frame (`raw = extraction + 2`) in `Scene::load` | resolved (engine converts; misattributions corrected) | `capture` | A raw-TOC define used as an extraction index lands two entries late, dropping each block's first two retail entries and bleeding in the next block's; `Scene::load` converts. In the right frame the `.MAP` is the retail block's FIRST entry (not "two below"); "suimon == dolk2 MAN" and "rikuroa MAN = [18,70,20]" are next-block sidecars under the wrong label; "urudre1 tests 0x15E" and "0x63A has no writer" are false; "0x1BE = rikuroa Zeto gate" is geremi's arrival one-shot. Head blocks (defines 0/1, inside the TOC header rows) keep legacy windows. See [cdname.md](../../../formats/cdname.md#numbering-space). |
| Motion-VM (`FUN_80038158`) bytecode carrier + flag census | resolved (carrier pinned; spine flags negative) | `capture` | The second motion VM's bytecode source is **MAN tail-section 1** (installer `FUN_8003A9D4`; parser `legaia_scene_formats::man_motion`; layout + op table in [`motion-vm.md`](../../../subsystems/motion-vm.md#the-second-motion-vm---fun_80038158)). Disc-wide op-7/op-8 census (`--motion-flag-census`): overworld walking-band choreography + one `town0b` clear; `0x142`/`0x482`/`0x1BE` and `549` appear in NO stream - the "549 set by op-7 bytecode" carrier claim is **falsified**. Anchor test `motion_flag_census_disc.rs`. |
| Debug-menu "STR trigger teleports + sets flags" mechanism | resolved (no per-FMV event table; dev-menu tools explain it) | `disassembly` | [details ↓](#the-_dat_8007ba78-census-is-closed) |
| Spawned-record player-channel (`0xF8`) ExecMove/HaltAcquire handshake | resolved (retail machine traced; the port's model diverges) | `disassembly` | [details ↓](#the-0xf8-halt-acquire-handshake) |
| `scene_destinations` P1-table scan misses P2-only door names | resolved (P2 pass folded in) | `capture` | The P2-only class is the town/dungeon **exit door** (a P2 door-choreography record): `town01`→`map01` (Rim Elm's overworld exit; the P1 pass alone sees *zero* town01 destinations), `retockin`→`retona`, `geremi`→`map02`/`tower` - 13 scenes / 14 destinations disc-wide. `jouinb`→`jouina` is not in the class: it is P1-visible (the over-walk resyncs across that record). Merged kernel `legaia_scene_formats::man_edit::scene_destinations` (P1 pass as prefix + clean-gated P2 pass, `(name, index)` dedupe); the engine delegates to it; disc pins `scene_destinations_p2_disc.rs`. |
| dolk2/rikuroa MAN source (the "v12-embedded MAN" was an over-read) | resolved (streaming carrier) | `capture` | Their own `base+3` bundles are the MAN-less count=4 form `[1,2,6,0x14]`; the "embedded MAN at 0x1000" inside their SceneV12Table entries is an over-read onto the next scene's bundle (suimon's / geremi's; [scene-v12-table.md](../../../formats/scene-v12-table.md) § over-read). Retail sources their partition scripts from the block's standalone `data_field_streaming` entry's type-3 chunk (`dolk2` ext 70 `[29,73,17]`, `rikuroa` ext 157 `[13,29,64]`; live script-heap byte-match at the Caruban beat). Engine: `field_man_payload` streaming fallback (`streaming_man_payloads`) + retail-frame `Scene::load` windows; pins `v12_bundle_man_disc.rs`. |
| kor-family op-0x49 flag window `[0x138..0x13F]` - what the 8 flags gate | resolved (Uru Mais warp-pad destination memory) | `disassembly` | [details ↓](#kor-family-op-0x49-flag-window-0x1380x13f---uru-mais-warp-pad-picker) |
| What writes the forced battle id `DAT_8007B7FC`? | resolved (the debug menu, PROT 0971) | `disassembly` | Its `BATTLE` row at `0x801CF9D8` holds the address, and the value editor stores through it at `0x801CEDC8` / `0x801CEE20` ([battle round loop](../../../subsystems/battle-round-loop.md#dat_8007b7fc-is-a-writer-less-debug-forced-battle-id)). |

<a id="kor-family-op-0x49-flag-window-0x1380x13f---uru-mais-warp-pad-picker"></a>

### Uru Mais warp-pad flags `0x138..0x13F`

*Status:* resolved. Evidence: `disassembly`.

Each flag is one destination row of the Uru Mais dream-shrine **teleport-pad picker**.

- **Pad records** (kor `P2[17..20]`, kor3 `P2[9..12]`, kor4 `P2[4..7]`; extraction PROT 483/492/501)
  clear the whole window, pre-set **their own row** (kor pads -> `0x138..0x13B`, kor3 ->
  `0x13C`/`0x13D`, kor4 -> `0x13E`/`0x13F`), run the `FUN_801EF014` picker, then dispatch an 8-way
  `0x71` test ladder in which each arm clears `0x612`, fades, stops the BGM and executes a **named
  `0x3F` SceneChange** (kor `P2[17]` body `+0x8D..+0x1C6`):

| rows | destination |
|---|---|
| 0..3 | `KOR` entries `(0x0E,0x35)` / `(0x1E,0x35)` / `(0x2E,0x35)` / `(0x3E,0x35)` |
| 4..5 | `KOR3` entries `(0x70,0x25)` / `(0x0D,0x36)` |
| 6..7 | `KOR4` entries `(0x27,0x27)` / `(0x1E,0x3E)` |

- **Picker behaviour.** State 0 cursors to the pre-set bit ("you are here") and clears the window;
  confirming a **different** row sets `base + selection`; the current row or a cancel sets nothing,
  so the test ladder falls through to the stay-put arm (`+0x1C9`: clear `0x136`/`0x137`, fade
  back, park).
- **Widget semantics** (`ghidra/scripts/funcs/801ef014.txt`): descriptor `+2` `default` = **first
  visible row**, `+3` `rows` = visible row count. The paired descriptors are the full 8-row menu
  (selected by state flag `0x136`) vs the rows-4..7 chambers-only menu (`0x137`; kor3/kor4 carry
  per-pad record pairs, one per variant).
- **`0x137` and the kor pads.** The kor `P2[17..20]` records set `0x136` only, never `0x137`;
  neither flag reads as reachable from any pad.
- **Menu pixel height `rows * 16` reaches the renderer as a height.** The `sll v0,v0,0x4` at
  `0x801EF160` stores to `0x801F2B98 + 0x196` = record 14, field `+0xE`, of the `0x1C`-stride
  window-descriptor array (stride from `FUN_801E9B3C`'s `sll 3 / subu / sll 2`); the picker's command
  list at `0x801F3304` is `0001 000E`, window id 14; and `FUN_80032434` moves `+0xE` into the live
  window's `+0x10` (`0x80032484` → `0x800325D4`), the field the menu-side creator `FUN_800326AC` fills
  from its descriptor's `h`.
- **Cells.** System-UI plates from the widget table at SCUS `0x800732A4`: record `0x4F` is the "B1F"
  plate, `0x50..0x56` the digits 1..7, `0x57` the "F" suffix, `0x58..0x60` the same set marked in
  yellow. The legend is the Cross / Circle icons (`0x37` / `0x38`) and the field-overlay strings at
  `0x801CF0B8` / `0x801CF0C4` (records checked against a mednafen state's VRAM).

Port: `engine-field::field_submode_flag_window` hosts slot `0x23` on the field path, drawn on both
hosts.

### Encounter MAN sub-section layout

*Status:* resolved

`FUN_8003AEB0` is decoded: the MAN header chains **six** sections, and the per-scene encounter
section reads straight from disc bytes.

- Header: `+0x22`, `+0x24`, `+0x26` are signed-16 **record counts** of 3-byte records (assembled from
  `lbu` pairs then `sll 16` / `sra 16` at `0x8003B04C..0x8003B098`); `+0x28` is a **u24**
  (`0x8003B108..0x8003B120`). They are not four signed-16 section offsets.
- Region table (section 3): the count-prefixed array of 18-byte records at `_DAT_801c6ea4 + 0x4`.
  `byte[0]` = kind selector; `bytes[1..4]` = tile-space box `[minX, minZ, maxX, maxZ]` queried by
  `FUN_801dba20(tileX, tileZ)` with `tile = (player_pos - 0x40) >> 7`; `bytes[5..17]` = a per-region
  camera preset (three mode-keyed splits on `byte[5] >> 4` into the camera globals
  `0x8007B607..0x8007B627`, consumed by the camera-param builder `FUN_801dab90`, the arrival handler
  `FUN_801dbec4` and camera-config `FUN_801dbc20`).
- Mask-kind records side-copy `bytes[1..4]` to scratchpad `0x1F8003E8..EB` (mirrors
  `0x801F2778..84`): the [visible tile window](../../../formats/encounter.md#the-scratchpad-window-0x1f8003e8eb).
- Port: `legaia_engine_battle::encounter_man::scene_encounter_from_man` builds per-scene
  `EncounterTable`s for the standalone towns and the kingdom-bundle scenes (the `count = 6` MAN form
  resolves through `find_bundle`); `legaia_engine_field::field_regions::zone_query` (`FUN_801dba20`,
  with the `FUN_80017fbc` `.MAP` region scan + `FUN_800180ec` attribute refresh) drives
  `World::refresh_field_regions` per tile crossing.
- The world-overview actor-placement section (`FUN_8003A1E4`) belongs to the world-overview threads.

Owning page: [`encounter.md`](../../../formats/encounter.md#man-section-3-the-camera-region-table).

### Scripted Tetsu encounter → Battle (v0.1 oracle Battle leg)

*Status:* mostly

The opening Tetsu fight is launched by a **dedicated MAN-placed field entity** (the sparring
partner), dialogue-driven; the engine reaches Battle from a new-game cold boot by walking to the
partner, talking and accepting. The test stages one step: the cold boot skips the opening sequence's
carrier reposition.

- **Launch** (`FUN_801DA51C` + corpus RAM): on reaching SM state 1 the carrier copies its
  `entity[+0x94]` formation into cell `0x8007BD0C` and, via the `case 2/3` fall-through, writes
  `_DAT_8007B83C = 8` (the battle handoff). It is not scene-entry-driven and not an inline arm op: an
  opcode-aware walk of town01's partition-1 scripts finds zero `[1][0x4F]` arm sites.
- **Formation install:** the standard field-VM scripted-battle op `3E FF 04` in `P1[10]` at record
  offset `+0x7F7` (MAN body `0x01B67`) points `actor[+0x94]` at town01 MAN formation index 4 = the
  lone monster archive id `0x4F` (Tetsu), `EncounterRecord::rim_elm_training()`; the same case-`0x3E`
  arm as garmel's Zeto (`3E FF 09`) and rikuroa's Caruban (`3E FF 11`), in the post-"Come at me!"
  branch (`WaitFrames 16` + flag sets ahead; the adjacent `Test 0x227` / `JmpRel` targets land on op
  boundaries). Test
  `rim_elm_sparring_carrier.rs::town01_p1_10_carries_the_tetsu_3e_ff_04_install`.
- **Carrier placement:** town01 P1 placement at tile (76, 65), model `0x6A` - its post-tutorial
  village spot, in a sub-area not walk-reachable from the spawn (BFS: 2855 reachable sub-cells,
  carrier not among them).
- **Opening reposition:** `P1[10]` (`start 0x01370`) carries, twice, at record offsets `+0x1D` /
  `+0x28` (MAN body `0x0138D` / `0x01398`), the op `4C 51 15 0E 07 22` = `MenuCtrl` nibble-5
  `NpcRun { x_enc: 21, z_enc: 14, depth: 7, move_id: 0x22 }` (`field_disasm`
  `MenuCtrlKind::Nibble5NpcRun`). Tile `(21,14)` → world `(21*128+64, 14*128+64)` = `(2752, 1856)` =
  `RIM_ELM_SPARRING_CARRIER_TUTORIAL_POS`, and no other record NpcRuns there. The two identical ops
  are the story-flag two-branch scene-entry prologue; the dialogue-accept capture's `actor[+0x90]`
  resolves to the `(76,65)` / `0x6A` record. Not op `0x23 MOVE_TO`: its only hits are false decodes
  in the desyncing dialog region.
- **Frames:** the runtime actor frame equals the MAN placement frame - `FUN_8003A1E4` spawns at
  `tile*128 + 0x40` via `FUN_80024C88` with no anchor, and the player cold-spawn `0xA40` is
  `tile 20*128 + 0x40`.
- **Talk and Yes / No:** talking is a button press, not a field-VM opcode (op `0x3E` with
  `op0 < 100` is the scripted-battle install). The Yes / No is an MES-embedded option picker inside
  the NPC's inline `0x1F` dialog segment: a `0x29` menu-open and an `N*2`-byte signed relative-jump
  table (handler `FUN_80038050`, the `FUN_80039B7C` dialog-SM family),
  `new_pc = (open + 1 + index*2) + i16_LE(entry[index])`; with no read-and-compare opcode, these
  records desync under linear disassembly. Port `legaia_mes::Picker::jump_target` +
  `InlineDialogue::last_choice` (`crates/engine-field/src/inline_dialogue.rs`).
- **Engine:** carriers derive from the scene MAN (`man_field_scripts::derive_field_carriers` +
  `World::install_field_carriers_from_man`) and tick through `tick_field_carriers`.
  `World::tick_field_interaction_probe` (`FUN_801cf9f4`) runs the `DAT_801f2254` facing probe: a
  radius-64 compass point ahead of the player, box-tested at +/-72 against the talkable NPCs'
  placements (`World::npcs.positions`). Talking arms the engage (`World::carriers.slots` →
  `World::carriers.pending_engage`) and accepting the prompt (the `0x4C` n5 sub-4 dialog dismiss)
  engages it; `World::nav_step_toward` walks a BFS route over the collision grid.
- **Tests:** `training_battle.rs` (formation index, carrier SM, dialogue-accept,
  `training_reaches_battle_via_interaction_probe`);
  `v0_1_playthrough.rs::v0_1_battle_leg_reaches_battle_from_new_game` (`BootSession::begin_new_game`
  seeds Vahn at 180 HP - the new-game state is retail's pre-fight state) and
  `v0_1_battle_leg_walk_talk_accept` (walk → talk → accept, no teleport; it places the carrier at
  `RIM_ELM_SPARRING_CARRIER_TUTORIAL_POS` first, a ~6-tile reachable hop from the spawn).

<a id="the-_dat_8007ba78-census-is-closed"></a>

### Census of `_DAT_8007BA78`

*Status:* resolved. Evidence: `disassembly`

A sweep in every reference form over SCUS, all 1233 PROT entries and the overlay images finds these references:

- two stores: `0x801E30F4` = PROT 0897 `+0x148DC` (the `4C E2` op) and `0x801DDCE8` = PROT 0899
  `+0xF4D0` (the title tick);
- four loads, all in PROT 0970;
- one literal-word reference at PROT 0971 `+0x1238` = `0x801CFA50`, the debug menu's
  editable-globals pointer table - the static witness for dev-menu editing in the corpus states;
- zero `gp`-relative `0x760(gp)` references (the form an absolute-only scan cannot see).

Limits: a raw scan cannot see code inside an LZS section. A "PROT 0896 carries the same span shifted
by `0x9000`" reading is an entry-size over-read artifact.

Owning page: [cutscene.md](../../../subsystems/cutscene.md).

### The 0xF8 halt-acquire handshake

*Status:* resolved - retail machine traced; the port's model diverges. Evidence: `disassembly`

`0xF8` resolves to the player object `_DAT_8007C364` (`FUN_8003C83C`: `li v0,0xf8` /
`lw v0,-0x3c9c(v0)`; inlined again at `0x800377A0` and `0x80037E04`).

- **ExecMove arms nothing:** `0x801DE998` writes only `+0x5C` / `+0x5E` / `+0x56` and calls
  `FUN_800204F8`.
- **The halt-acquire creates the wait object:** `0x801DF384` sets `+0x94` and ORs `0x400` into
  `+0x10` (plus the caller's when the target is the player, at `0x801DF404`); `0x801DF5AC jal
  0x801d25ec` spawns the glide actor and the release helper `0x801D5D60`, which polls
  `andi v0,v0,8` at `0x801D5DB4` and clears the halt at `0x801D5DD4` / `0x801D5DFC`.
- **The record parks at the next cross-context op,** in the prologue busy gate
  `0x801DE90C..0x801DE944`, whose unadvanced PC the run loop reads as "stop" (`0x8003CFF0`). The
  acquire itself advances 9 bytes (11 for sub-A/B), 0 on failure.
- No backward resume PC: the operand `+3` / `+5` halfwords are `FUN_801D25EC` tween arguments.

Owning page: [cutscene.md](../../../subsystems/cutscene.md).

<a id="op-0x23-move_to-keys-on-ctx-identity"></a>

### Target of op `0x23` MOVE_TO

*Status:* resolved. Evidence: `disassembly`

The player arm is chosen by ctx *pointer* identity, not by the player-class bit.

- `0x801DEC7C bne s5,v0` compares the executing ctx against `_DAT_8007C364` (`0x8007C348 + 0x1C`);
  only that identity reaches the camera re-centre `func_0x80017EC8` (`0x801DEC84..0x801DECA8`).
- Every other ctx takes `0x801DECAC`'s facing + movement-init arm on its own actor.
- A spawned partition-2 record inherits the `0x1000000` player-class bit, so keying on the bit
  teleports the player to wherever the record seats its own actor (`keikoku`'s arrival record, once
  op `0x45` does not restart it).
