# Battle internals

This page holds the detailed evidence behind [`battle.md`](battle.md): store sites, the measured heap ledger, captured record values, the regional comparison of the monster stat boost, and notes from individual recordings. It assumes the terms defined on that page.

## Battle heap ledger

The ledger lists every allocation that remains once a fight has loaded, in allocation order. It comes from an allocator trace over one battle load, with breakpoints on `FUN_8002B468` (entry and both returns), `FUN_8002B584`, `FUN_8002A880` and `FUN_8002B3D4` and each caller resolved two frames out. The formation is `[108,3]` (Mad Ogre + Demon Fly, one of the disc's two heaviest distinct-id formations), installed on the Karisto world map `map03` with a one-member party. Three traced runs agree byte for byte. "Call site" is the `jal` into the allocator wrapper, then the `jal` that reached that function. The rules behind the heap are in [`battle.md`](battle.md#battle-heap-budget).

| Allocation | Bytes | KiB | Call site |
|---|---|---|---|
| Sound resource block (pointer `0x8007B7F4`; the VAB resource table at `0x80091508` points into it) | `0x6800` = 26,624 | 26.0 | `FUN_8001E1B4` at `0x8001E244`, from `FUN_8001DCF8` at `0x8001E020` |
| Scene asset buffer `_DAT_8007B85C`; holds the party battle meshes | `0x62C00` = 404,480 | 395.0 | `FUN_8001E1B4` at `0x8001E28C` |
| GPU primitive-packet double buffer (`packet_size 0x32000 << 1`) | `0x64000` = 409,600 | 400.0 | `FUN_8001E3B8` at `0x8001E3D8`, from `FUN_80055B6C` at `0x80055D68` |
| Ordering tables, two (depth 12: `4096 + 88` words each) | `0x4160` = 16,736 each | 16.3 each | `FUN_8001F690` at `0x8001F6F4` / `0x8001F714`, from `FUN_8001E3B8` at `0x8001E510` |
| Mode-`0x14` extra buffer (pointer `0x8007B814`) | `0x1000` = 4,096 | 4.0 | `FUN_8001E3B8` at `0x8001E52C` |
| Battle context | `0x7A34` = 31,284 | 30.6 | `FUN_80055B6C` at `0x80055E98`, from `FUN_800565D8` at `0x800565E0` |
| Party actor render node, one per member (this roster is Vahn alone) | `0x9C` = 156 | 0.15 | `FUN_80020F88` at `0x80021184`, from `actor_alloc` `FUN_80020DE0` at `0x80020F18`, from `FUN_80024C88` at `0x80024CA0`; spawned by `FUN_800513F0` at `0x800514FC` |
| Enemy stager working buffer (`gp+0xA5C = 0x8007BD74`), fixed size | `0x2E390` = 189,328 | 184.9 | `FUN_800513F0` at `0x80051740`, from the battle tick `FUN_80046A20` at `0x80046F74` |
| Monster blocks, one per distinct id: Demon Fly (id 3, loaded first) and Mad Ogre (id 108) | `0xEF7C` = 61,308 and `0x101F0` = 66,032 | 59.9 and 64.5 | `FUN_800542C8` at `0x8005468C`, from `FUN_800513F0` at `0x80051798` |
| Monster actor render nodes, one per seat | `0x9C` = 156, two | 0.15 each | the same chain to `FUN_80024C88`; spawned by `FUN_800513F0` at `0x80051850` |
| Battle SFX descriptor bank ([`bse-dat.md`](../formats/bse-dat.md)) | `0x1800` = 6,144 | 6.0 | `FUN_8001FA88` at `0x8001FAB4`, from `FUN_800513F0` at `0x80051A3C` |
| Battle backdrop TMD (`scene_tmd_stream` chunk-0 size rounded to 32; `0x30F0` in every world-map stream) | `0x3100` = 12,544 | 12.3 | `FUN_8001FE70` at `0x8001FEAC`, from `FUN_800513F0` at `0x80051A50` |
| Backdrop shell render nodes, one per copy ([`battle-stage-camera.md`](battle-stage-camera.md)) | `0x9C` = 156, two | 0.15 each | `FUN_80020F88` at `0x80021184`, from `actor_alloc` called by `FUN_800513F0` at `0x80051A7C` / `0x80051AA8` |
| Text-actor list head and two label nodes (the intro enemy-name window) | `0x34` = 52, three | 0.05 each | `FUN_8003541C` at `0x80035468` (head) / `0x80035530`, from the battle overlay's `FUN_801D9D3C` at `0x801DA218` |

Two allocations are made and freed inside the load. `FUN_80052FA0` takes a `0x19000` (100.0 KiB) decode buffer at `0x80053038` (from `FUN_800513F0` at `0x80051440`) and frees it at `0x80053668`. The LZS decoder `FUN_8001A55C` takes its `0x1014` (4.0 KiB) ring at `0x8001A584` and frees it at `0x8001A680` on every decode: six times in the party load (`0x8005306C`, `0x80053128`) and once per monster block (`0x8005465C`), each freed before the block itself is allocated.

### Totals

The twenty nodes hold 1,245,848 bytes of payload and 240 of headers. After the last allocation the free ring is one node of `0x4440` = 17,472 bytes (17.1 KiB). The remaining 56 bytes are its header and 44 bytes of heap bookkeeping at the arena's two ends, which sums to the arena exactly. The party's battle meshes have no node of their own; they are in the scene asset buffer, where the installed Vahn mesh pointer `0x80165F48` falls ([battle scene loader](battle.md#battle-scene-loader-fun_800520f0)).

Four kinds of row vary between fights. The backdrop TMD's size comes from the stage's `scene_tmd_stream`, the monster blocks from the formation, the render nodes from the party size and the seated monsters (each costs `0xA8` = 168 bytes with its header), and the label nodes from the intro name window. Every other row is a fixed size.

### Block addresses

The address of a monster block depends only on the number of seated party members, the formation's ids and the blocks' `+0x08` costs. The allocator carves each block from the top of the one free node, so the blocks stack downward from a fixed end. The first ends at `0x800B9A50` with one party member seated and `0xA8` lower for each further seated member (`0x800B9900` with three), and each later block ends one 12-byte header below the last one's payload. 145 seat placements across 86 retail battle states match this.

The address matters because it determines the byte a four-slot event list reads ([monster-animation.md](../formats/monster-animation.md#event-frame-list-entry-0x100x13)). `legaia_actor_formats::monster_archive::monster_block_bases` computes it.

### Formations against the budget

After the enemy stager allocation the free ring holds `0x2823C` = 164,412 bytes (160.6 KiB), and the allocations after the blocks cost 19,576 bytes (19.1 KiB) with headers, which leaves 144,812 bytes (141.4 KiB) for two distinct blocks. `[108,3]` costs 127,340 bytes (124.4 KiB) and leaves the 17,472 bytes measured.

| Formation | Cost of the two blocks | Result |
|---|---|---|
| `[162,10]` | 123.3 KiB | Loads with about 18.1 KiB free. |
| `[108,3]`, `[107,2]` | 124.4 KiB | Loads; the largest distinct-id formations on the disc. |
| `[162,79]` | 152.2 KiB | Seats both monsters, then fails on the `0x3100` backdrop allocation. |
| `[162,163]` | 165.2 KiB | Fails on the second monster. |

`[108,3]` is Mad Ogre + Demon Fly and `[107,2]` is Ogre + Death Wings; both are on the Sebucus world map `map02`. Neither species of the first pair is heavy on its own (Mad Ogre 64.5 KiB, Demon Fly 59.9 KiB, ranks 35 and 48 of 186). The largest blocks belong to bosses, at 77-91 KiB for Cort, Zora, Xain, Songi and the Delilas trio, but each boss formation has only one species.

The three Delilas blocks cost `0x15030` / `0x144D0` / `0x147E8` (84.0 / 81.2 / 82.0 KiB), so any two exceed the budget by 21.8-24.6 KiB. The Delilas Challenge dome course fields them one per round for this reason.

Instruments: `scripts/pcsx-redux/autorun_battle_heap_ledger.lua` (the attributed trace above; offline netting `scripts/asset-investigation/battle-heap-ledger.py`), `scripts/pcsx-redux/autorun_delilas_battle_load.lua` (formation install, malloc-fail breakpoint, free-ring walk), offline `scripts/asset-investigation/battle-heap-walk.py`.

## Species-order runs

The [species-order rebuild](battle.md#species-order-rebuild) turns a three-species formation `[c0, c1, c2]` into `[c2, c2, c0]`. Write watchpoints at `0x80055D14` / `0x80055D18` plus a readback of the cells (`autorun_formation_cell_writers.lua`) show this for the forced formations `[133,151,94]`, `[94,133,151]`, `[151,133,94]` and `[32,34,14]`, with seat 1 sharing seat 0's block each time.

With the flip forced to leave the cells unchanged, `[133,151,94]` (180.0 KB) ran the heap to 0 bytes free, and `[14,150,93]` (177.2 KB) and `[162,163]` (165.2 KiB) each crashed with decoded-block bytes over the exception vector at `0x80000080`. Formations that load are 146.3 KB with 17 KB free and 137.6 KB with 6 KB free.

## Stat boost captures

Captured actors match the two [boost profiles](battle.md#battle-load-stat-boost). `ctx[+0x287]` reads `4` in boss captures and `0` in random encounters.

| Fight | Profile | Record ATK / UDF / LDF / INT | In battle |
|---|---|---|---|
| Gaza Sim-Seru (id 166) | B | `288 / 222 / 200 / 220` | `360 / 444 / 400 / 247` |
| World-map Gobu Gobu | A | `17 / 15 / 14 / 10` | `17 / 25 / 24 / 12` |
| Tetsu's opening spar (zero header byte) | A | `24 / 16 / 12 / 99` | `24 / 28 / 21 / 123` |
| Lapis, forced from the disc row's bytes | A | `680 / 975 / 987 / 999` | `680 / 1705 / 1726 / 1248` |

Lapis is the one late-game boss that the `enemies.toml` bestiary misstates. Its only formation row is unflagged, so the fight installs `680 / 1705 / 1726 / 1248` where the bestiary lists `850 / 1950 / 1974 / 1123`. The cross-region difficulty difference was first surfaced by **Zetopheonix**.

## Stat boost in the other executables

The JP and PAL executables have no boost. A byte search for the boss-profile arm (`lhu 0x12(s4); lhu 0x15A(a0); srl 2`) and for the switch load (`lbu 0x287`) finds neither in any PAL or JP image, and the spell loop follows the record copy directly:

| Executable | Record copy | Spell loop |
|---|---|---|
| `SCUS_942.54` | `0x8005516C..0x8005520C`, then the boost block | after the boost |
| `SCES_019.44` | `0x80055A60..0x80055B00` | from `0x80055B1C` |
| `SCES_019.45` | `0x80055FC0..0x80056060` | from `0x8005607C` |
| `SCPS_100.59` | `0x80056EE0..0x80056FF8` (each stat loaded twice), byte clears at `0x80057004` | from `0x80057014` |

As an example, Zeto reads `ATK 108 / UDF 95 / LDF 76 / INT 117` on PAL and `135 / 190 / 152 / 131` on the USA disc. Bestiaries printing `108 / 165 / 133 / 146` show profile A applied to the record, which no Zeto fight installs.

The gate on Seru-magic debuffs, which reads the same scripted-fight flag, is the same in the other builds. It is at `0x801F468C` in the French PROT 0898 (base `0x801CF0A8`, shared compare `0x801F4D40`, flag `ctx[+0x2A7]`) and at `0x801F7394` in the Japanese one (base `0x801D05C8`, shared compare `0x801F79BC`, flag `ctx[+0x1E7]`). The difference between the discs in how the boss ATK / DEF / INT lockout plays is therefore a product of the USA boost alone.

For the JP archive, `MonsterRecord::decode_all` reports zero populated slots because the name field is not ASCII. `--dump-block --id N` decodes the slot and shows the same stat / reward head; only the mesh offset at `+0x04` moves with the name length.

## Monster archive read

A PCSX-Redux watchpoint during the Rim Elm scripted battles identifies the archive (`scripts/pcsx-redux/autorun_monster_record_source.lua`). The relative seek `(id - 1) * 40` sectors plus the read's CdlLOC resolve to PROT.DAT offset `0x38AF000` = entry 867, and three decoded records match the live actors (Gimard id 10 = HP 99 / MP 20, Killer Bee 62 = 288 / 288, Queen Bee 63 = 888 / 888). town01's formations resolve to Gobu Gobu 4, Green Slime 7, Gimard 10, Hornet 61, Killer Bee 62, Queen Bee 63 and Tetsu 79 (the 999 / 999 sparring partner).

## Spell array store sites

`FUN_800432BC` shifts the [three spell arrays](battle.md#parallel-spell-arrays) in the loop at `0x80043338..0x80043370`, writes the new entry at index 0, then increments the count at `+0x13C` (`0x80043384` / `0x8004338C`).

| Array | Stride | Shift loop | Insert store |
|---|---|---|---|
| `+0x13D` spell id | 1 | `lbu 0x13d` `0x80043344` -> `sb` `0x8004334C` | `sb t3,0x13d(t0)` at `0x80043378` |
| `+0x161` level | 1 | `lbu 0x161` `0x80043350` -> `sb` `0x80043358` | `sb t1,0x161(t0)` at `0x8004337C` |
| `+0x08` counter | 4 | `lw 0x8` `0x80043364` -> `sw` `0x80043370` | `sw t2,0x8(t0)` at `0x80043380` |

The level byte is read from the source slot's `+0x2B5` and floored to 1 (`bne t1,zero` at `0x8004331C`, `addiu t1,t1,0x1` at `0x80043324`). The u32 counter is assembled from the slot's four bytes `+0x2B1..+0x2B4` (`0x800432F8..0x8004331C`). `FUN_80042DBC` moves the data the other way (`lbu 0x161` at `0x80042E64` -> `sb 0x2b5` at `0x80042E6C`) and runs the mirror compaction loop at `0x80042E84..0x80042E9C` on removal.

## Order of the HP, MP and AP pairs

The clamp that closes `FUN_80042558` (`0x80042CE4..0x80042D34`) copies the first halfword into the second when the second is larger, so the first is the maximum:

```
80042ce4  lhu  v1,0x104(s0)     ; max
80042ce8  lhu  v0,0x106(s0)     ; cur
80042cf0  sltu v0,v1,v0         ; max < cur ?
80042cfc  sh   v1,0x106(s0)     ; cur := max
```

It repeats for `0x108` / `0x10A` and `0x10C` / `0x10E`. Two other routines agree. The hard caps just above (`0x80042C0C..0x80042C50`) apply to `+0x104` / `+0x108` / `+0x10C` only, at `9999` / `999` / `100`; and the walk-regen tick `FUN_801D0B90` bumps `+0x106` by 8 and clamps it at `+0x104` (`0x801D0C00..0x801D0C20`).

## Captured record deltas

Vahn's record across a single character-level event (Noa and Gala are byte-identical across the pair):

| Offset | Width | Before -> after | Reading |
|---|---|---|---|
| `+0x00` | u32 | `0x4F -> 0x73` | Cumulative XP, +36 ([settled](../reference/re-settled-threads/battle.md)). |
| `+0x04` | u32 | `0x016D -> 0x02DA` | Next-level threshold, L3 to L4 (`FUN_801E9504` stores it at `0x801E9FA0`). |
| `+0x10E` | u8 | `0x3A -> 0x42` | AP current, +8. |
| `+0x11C..+0x122` | 6 x u8 | `67/1C/13/10/16/0B -> 6B/20/15/12/1A/0F` | Per-stat increments `+4 +4 +2 +2 +4 +4`. |
| `+0x130` | u8 | `0x02 -> 0x03` | Displayed level. |

Across a single magic-rank-up event (the cast also felled a monster):

| Offset | Width | Before -> after | Reading |
|---|---|---|---|
| `+0x08` | u32 | `0x30 -> 0x3C` | `spell_counter[0]`, +12. |
| `+0x9C` | u32 | `0x09 -> 0x0A` | Monsters Defeated: the cast's kill, not the rank. |
| `+0x10A` | u16 | `0x1B -> 0x11` | MP current: the cast that earned the rank. |
| `+0x161` | u8 | `0x02 -> 0x03` | Spell-level byte. |

## Runtime residency windows

These are save-state pairs that bracket a transition. Their addresses are constants in [`capture_observations`](../../crates/parity/src/capture_observations.rs) with disc-gated tests in `crates/parity/tests/real_saves.rs`.

### Battle scene init

The pair is from `map01`: encounter armed, then battle just initiated. Both frames are after the load, so the loader that reads the art-record file ([labelled `0x05C4` by outside sources](../formats/art-data.md)) and the sibling Seru blobs has already returned. Module `battle_init_overlay`, test `battle_init_overlay_pair_pins_battle_bundle_window_and_actor_tick_wiring`.

| Range | Size | What it is |
|---|---:|---|
| `0x80124690..0x801503C4` | ~168 KB | Battle-bundle residency window: field-scene payload before, battle-bundle data after. `BATTLE_BUNDLE_WINDOW`. |
| `0x801CE808..0x801D3018` | ~16 KB | Battle-overlay scratch slice, reset wholesale on entry; inside the broader overlay residency `0x801CE800..0x801F4000`. `OVERLAY_SCRATCH_WINDOW`. |
| `0x800836C8` | 4 B | Per-frame actor-tick function-pointer slot. Reads `0x80024C50` before and `0xF41D0280` (= `FUN_80021DF4`) after. `ACTOR_TICK_FN_PTR_ADDR` / `ACTOR_TICK_FN_PTR_VALUE`. |
| `0x801FFCA0..0x801FFFFE` | ~600 B | CD I/O state; rewires while the bundle pages in. |

### Item use

The pair is taken in the middle of a battle, around the use of a Healing Leaf. Module `item_use_battle_event`, test `item_use_pair_pins_field_pack_base_flip_and_script_vm_ctx_shift`.

| Address | Change | Notes |
|---|---|---|
| `_DAT_8007B8D0` | `0x8014BD30 -> 0x800ABA4C` | Field-pack base pointer flips: the item-use sub-mode reseats the active scene asset buffer. |
| `0x801BA7DC..0x801BADEC` | ~660 B | Script-VM context block, rewritten as the menu / item / target / commit pipeline runs. |
| Actor pool slots 0..4 | motion deltas | 3 party + 2 monsters; slots 5..7 stay zero. |

The pair uses a consumable, so it does not isolate the spell-learn item writer to the displayed-skills array at `+0x185`.

## Case notes

### Clip-pass order in Thunder Punch

In a Thunder Punch recording (`battle_garmel_party_gala_thunder_punch_open`, `--fx-spawns --ghost-trace`), Gala's tag-`0x17` clip reaches cursor `0x40` at the end of one frame's work. The next draw spawns the target's selector-`2` puffs (`FUN_801DFDF0` from `0x8004A838`, called with the target's facing) beside her own.

If the clip pass runs before the advance, the target is tinted a pass late. Its first puffs and their `rand()` draws then come a pass after retail's, and the random stream differs for the rest of the return. With the order the port uses and the film's recorded steps, the return draws the same words as retail on every pass. With the port's own steps it reads `.905` to `.951`. Grade `capture`.

### Separation in Blazing Slash

On `nivora_duel_mid_blazing_slash`, the port's default steps run capture phase 12 one pass short. The victim is placed in front of the caster while the caster is a pass behind retail's position, so their bodies overlap where retail's do not, and the victim is pushed sideways.

With the recording's steps (`cast-sequence.py --retail-steps`), the port separates the two on the same passes as retail: capture phase 21, victim to `x -10`, caster to `x 2`, over the four passes on which a store watch on the live pairs shows retail's push. The film then reads `.991` against `.920`.

## See also

[Battle subsystem](battle.md) · [Battle formulas](battle-formulas.md) · [Battle round loop](battle-round-loop.md) · [Encounter record](../formats/encounter.md)
