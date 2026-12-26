# Kernel differential findings: loading and scene set-up

Part of [the retail kernel differential](../retail-kernel-differential.md): battle init and the
battle's loaders, the scene and MAN installers, the asset dispatcher, the CD layer and the mode
loop. Each entry states what retail's routine does and, where a run exposed one, the defect in the
port. The defects are fixed unless the entry says that the port differs on purpose. A name in
parentheses is the test under `crates/retail-exec/tests/`.

## Battle loading

### Battle init

`FUN_80055B6C` and the setup `FUN_800513F0` each run whole with their loaders stubbed
(`battle_init`, `battle_setup`). Both of these draws were missing from the port, and both change
the battle's `rand()` stream from its first value:

- The [species-order rebuild](../../subsystems/battle.md#the-species-order-rebuild). A formation
  of two species draws one `rand()` and, on an odd draw, starts with the other species in front.
  The port always used the order in the formation data.
- The [opening clip phase](../../subsystems/battle.md#the-opening-clip-phase). The setup draws one
  `rand()` for each fighter. The port started every idle on frame `0`, so monsters of one kind
  idled in step.

The seat tables, both family addends, the scripted-fight byte, the special-word arms, the battle
tally, the rumble seed and both entry fades match. The first-live-monster scan `FUN_801DB8B4`
returns the fifth monster's seat when the first four are down; the port returned the end of the
band. The party-table rebuild `FUN_801DE190` matches `rebuild_battle_party_table` (`party_table`),
which the battle entry's companion seat reads. Retail would also append Terra to a full party, or
to one that already has her. The engine refuses this.

### Monster loader

`FUN_80055468` (`monster_load`), over every monster at every slot, uploads its CLUT row as a
`256 x 1` rectangle from the pool's start, so the row's last sixteen entries are the 4bpp page's
first halfwords. The port wrote only the fifteen palettes. The page, the relocated primitives and
the upload gate on the acting seat's queue byte match. The monster install `FUN_80054CB0` matches
on both boost profiles and the reaction map (`monster_install`).

### Party meshes

The party battle mesh's splice `FUN_800536BC`, post-pass `FUN_80053898` and texture relocation
`FUN_80053A28` (`battle_char_splice`) match over the four player files and random loadouts. The
assembler `FUN_80052FA0`, run whole for three seats from the loader's stream table, matches the
port's merged TMD, swing entries and texture uploads.

The player-file streamer's equipment selector (`FUN_80052770` case 4) stores on every entry that
matches an equipped id, so the last one remains; the port kept the first. It also takes the
section default when the stored size is still zero. No shipped player file repeats an id inside a
section.

### Summon installer

`FUN_801F19EC`, run over every player cast's creature record from `summon.dat`, matches the record
layout that the port reads. The name, TMD and pool words become pointers relative to the record.
Each part word is a pointer relative to the record or, for the seven big summons, to `*0x8007B85C
+ 0x44000`, where the previous slot's part pool is loaded and from which the port reads those
parts. Each part's links are resolved through the record's table. The resets of the seat match
`World::seat_summon_actor`. The stores that the module's own seat arm makes are counted as part of
that arm.

### Loading routines that match

| Routine | Test |
|---|---|
| TMD registrar `FUN_800268DC`, over every TMD in the raw PROT entries | `tmd_register` |
| Sprite arm `FUN_8002A5A4`, over every mode word | `sprite_arm` |
| Back-read loader tick `FUN_801F6B24` | `panel_backread` |
| Teardown sequencer `FUN_80025358`, with that tick on its field path, to the end of the load | `teardown_load` |
| Battle loader `FUN_800520F0`, the stage overlay it names | |
| `"ME"` reader `FUN_8002B28C` and codec `FUN_8002A9CC`, over every slot of `summon.dat` / `readef.DAT` | |
| Battle XA seek-ahead | `battle_voice` |

## Scene set-up

### MAN installer

`FUN_8003AEB0` (`man_install`) runs whole over a generated MAN, with the scene control block reset
and the map-install tail live beneath it. It matches the port's functions in the order in which it
does the same work: the entry flag, the save permission, the flag stores after a battle with the
change to game over and the escape clock's penalty, and the place-name banner with the flag that
it clears.

System flag `0x16` is cleared on every scene load and set only if the boot latch `DAT_8007B71C` is
set, so it means "the first scene since boot". It is set in a card save made in such a scene, and no
scene script on the disc reads it. In the port the latch is `World::man_load_boot_latch`. The test
sets it to the value of each case and compares the bit with the rest.

The MAN section-0 carve `FUN_8003A110` and the motion-script installer `FUN_8003A9D4` match over
every scene.

### Position of a loaded save

The same run compares the card-load seat (`0x8003B764..0x8003B798`) with
`SceneHost::arm_resume_seat`, over the position that `read_retail_field_position` reads off the
save block. The two position words go into the entry operand, and the arrival facing is zeroed.
The engine differs in one case. If the snapshot in a save is `(0, 0)`, because it was never taken,
the engine uses the scene's start position, and retail puts the party on the corner of the grid.

### Field initialiser

This large routine is only partly ported. It runs whole with `Cpu::stub_outside` and its few live
callees hooked. `FUN_801D6704` (`field_init`) matches `field_spawn`, `field_bgm_plan` and
`field_prim_buffer_bytes` over every entry mode. The two-part one-shot `_DAT_8007B9B8` gates the
BGM wait barrier as well as the read.

The environment words vary too: sound-flag bit 2, the field and battle BGM sources, the descriptor
walker's status (pack read, scene objects, MAN decode argument), the field SFX bank latch and the
read time that the `0x7E` floor absorbs. They are compared against
`World::release_field_init_voices`, `SfxBankResidency::field_init` and `FIELD_INIT_FLOOR_VSYNCS`.
If the MAN decode takes the party-wipe arm (game mode `0x16`), it skips the BGM poll and keeps
CARD INIT with both sources closed. The engine handles a wipe directly after the battle instead
(`take_party_wipe`) and does not queue a field track during its wait.

### Scene-change packet

`FUN_8001FD44` runs with its resolver `FUN_8001D7F8` over the define table that the loader builds.
The buffer at `0x80084558` contains the destination's own label: on the shipped arm
(`_DAT_8007B8C2 != 0`) the packet copies the active buffer into it after the resolver has
overwritten that buffer with the staged name. Every block on the library cards has the active
label there. The port wrote the scene that the player had left.

### Set-up routines that match

| Routine | Test |
|---|---|
| Boot init `FUN_8001D424` against the initmap sanitiser | |
| Duel arena initialiser `FUN_801CF00C`, its record of seeds | `duel_init` |
| Mode-entry prologue `FUN_80016230`, its verdicts | `mode_transition` |
| `READ INIT` body `FUN_801CE9C0`. Its CLUT-row load at `(0, 500)` sets two of its sixteen entries and takes the rest from the routine's uninitialised stack | |
| Map install tail `FUN_8003ADAC`, fade spawner `FUN_80024E80`, positioned spawn `FUN_80024C88` | `map_install` |
| `main`'s mode loop `FUN_80015E90`, master frame driver `FUN_80016444`'s pass plan, mode table's per-frame and INIT handlers | |
| Scene and sound leaves | `scus_core_leaves`, `field_scus_hosts` |

## Asset dispatch and the CD

### Asset dispatcher

`FUN_8001F05C` with its registrars live beneath it (`asset_dispatch`), over generated chunks of
every type byte in both storage modes, installs what `decode` returns and registers the members
that `parse_pack` and `vdf_entry` find. The flag types and the unknown ones have no effect. When
the two walkers call it over every scene block, it registers each scene's models in
`SceneModelBank`'s order. The VDF record table at `0x80083E58` continues from one install to the
next: `edbalden` stages a bundle slot and a stream chunk, and a reader's buffer is the last one.

### Chunk walks

- The streaming-chunk installer `FUN_8001E54C` (`chunk_install`) reads the next word as the next
  header when a chunk is shorter than a word, and its type-3 budget is plain wrapping subtraction.
  The port stopped the walk and saturated. No stream on the disc has either form.
- The battle-stage stream walker `FUN_8001FE70` (`container_walkers`) copies its lead chunk whole
  and tests the type only of the headers after it, so a lead chunk of type `0x02` does not end the
  walk. The port's walk stopped on it.

### CD layer

`cd_plumbing` simulates the drive: the libcd calls return "done", and the VSync call in a blocking
wait delivers the sectors that the start of the read calculated. The stream-file shims and the
cursor seek match `StreamFileHost` on the cursor, the storing of a deferred op and the bytes read.

The DMA primitives showed three defects in the offline host, which only tests build:

- A read starts from the cursor that a completed wait advances (`0x8003E030..0x8003E050`). The
  host read from the last lookup's start, so a second read repeated the first.
- The lookup waits for a read that is in progress.
- The blocking wait returns `2`, where the host returned `0`.

The stream load queue `FUN_8003DDA0`, the overlay loaders `FUN_8003EBE4` / `FUN_8003EC70` and the
read sync `FUN_8005EA84` match.

The CD-XA stop `FUN_8003EE00` (`field_xa_stop`) starts the field's battle pre-stage again, or
stops its loader while the mode switch is not `0`, only in game mode `3` (`0x8003EE30`). The port
did so in every mode, so a voice line that ended after the start of a fight restarted the loader
during the fight.

### LZS decoder

`FUN_8001A55C` matches over every container section on the disc and both packers.
