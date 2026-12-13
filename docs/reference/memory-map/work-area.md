# RAM map: actor tables, the save block and work buffers

Part of [the RAM map](../memory-map.md): the rest of the static work area, `0x8007C000-0x800917FF`.

## Actor and mesh tables (`0x8007C000-0x8008413F`)

<a id="world-map-tmd-and-actor-tables"></a>The global TMD pointer table every scene load fills, the actor allocator and its list heads, and the VDF sub-entry table. The install counters and bases these tables are walked with (`0x8007B6F8`, `0x8007B774`, `0x8007B824`, `0x8007BB38`) are in the `gp` block above. The same `DAT_8007C018` table is filled identically by every field-scene load - towns, dungeons and the walk-view world map - through the single descriptor walk `FUN_80020224`.

| Address | Type | Purpose |
|---|---|---|
| `0x8007C018` | `void *[N]` | **Global TMD pointer table.** Installer `FUN_80026B4C @ 0x80026BA8` is the *sole* writer. - [details ↓](cells.md#0x8007c018---global-tmd-pointer-table) |
| `0x8007C348` | u32 | Actor allocator free-stack **top index** (`0x8E` when full); the stack itself is `+0x28 + 4*i`, 143 entries. Seven list sentinels follow at `+0x04..+0x24` (written by `FUN_8001E1B4` at `0x8001E338..0x8001E364`), with the player slot at `+0x1C` (written by field MAIN_INIT at `0x801D6D7C`). |
| `0x8007C34C..0x8007C36C` | u32[7] | Actor-list slot table consumed by `FUN_8002519c`. Seven linked-list heads at strides of 4 bytes (`+0x00`/`+0x04`/`+0x08`/`+0x0C`/`+0x10`/`+0x14`/`+0x20`). `FUN_80016444` walks five of them per frame as separate render passes; per-node entry-point is `node[+0x0C]` invoked via `jalr`. `_DAT_8007C354` and `_DAT_8007C364` are also read by `func_0x8003C83C` for the `0xF8`/`0xFB` motion-VM channel lookups (same list, two consumers). |
| `0x8007C364` | ptr | **Player field ctx pointer** (`0x8007C348 + 0x1C`, written by field MAIN INIT at `0x801D6D7C`). Corpus-stable at `0x80083794` across field and battle captures. `+0x10` carries the `0x80000` "encounter active" flag the entity SM raises during install and clears at the battle handoff. Op-`0x23` MOVE_TO and the `0x43` arm pick the player by comparing the executing ctx against it; `func_0x8003C83C` reads it (with `0x8007C354`) for the motion-VM `0xF8` / `0xFB` channel lookups. |
| `0x80083E58` | `void *[N]` | Parallel VDF sub-entry pointer table. First entry points into VDF buffer; subsequent entries point into the actor-instance area. Filled from **two** sources: the asset dispatcher's VDF case, one call per sub-entry, and the **battle** loader, one call per offset of the `vdf` pack (raw TOC 874 = extraction 872) at `0x80052584`. |
| `0x800840B8` | i32[3] | **Camera eye-space translation trio** - `0x800840B8` X, `0x800840BC` Y, `0x800840C0` Z. Written verbatim into the view matrix's `t` by `FUN_8005B4B8` and uploaded as the GTE `TR`, in GTE units the base matrix below does not scale, so it *is* the eye-space offset and there is no separate eye-back depth constant. The camera composer stages it and the ease walks it; two scene-entry writers seed it (`FUN_80025C24` then `FUN_801DE37C`, in that order), and the follow composer replaces both within one vsync. |
| `0x800840F8` | u32 | Pad driver receive buffer `FUN_8001822C` hands the libpad call (`0x80018F94`, `a1 = 0x800840F8`). |

## Save block (`0x80084140-0x80085B57`)

The live game state a save is composed from: the save composer `FUN_801E1934` copies `0x1A18` bytes from `0x80084140` to the front of the `0x2000`-byte card block (`jal 0x8001A8B0` at `0x801E1BD4`, `a2 = 0x1A18`), and a card load copies the same span back (`FUN_8001A8B0(0x80084140, 0x801E5120, 0x1A18)` at `0x801DFA98`, destination first), so a save-block offset is `VA - 0x80084140`. It holds the four character records, party and money, the fishing and arena records, the fourth flag bank (`+0x1618`) and the item bag (`+0x1818`) - [`save-screen.md`](../../subsystems/save-screen.md), [`save-record.md`](../../formats/save-record.md).

| Address | Type | Purpose |
|---|---|---|
| `0x80084448` | u32 | Muscle Dome arena leg outcome; `4` = the party ran (flow `0xFE`'s tail, `0x801D328C`). |
| `0x8008444C` / `0x80084458` / `0x8008445C` |  | Fishing: persistent **point record** - the points pool (capped) at `0x8008444C` and two record words, `0x80084458` the best catch the HUD row reads ([`minigame-fishing.md`](../../subsystems/minigame-fishing.md)). |
| `0x80084450` |  | Fishing: persistent **equipped lure** row (`0..=2`, item `0x9D` + row), written by the tackle picker. |
| `0x80084454` |  | Fishing: persistent **rod** stat (`0..=2`), the divisor row of the reel tug. |
| `0x80084460` | u32 | Persistent **lifetime cast counter** (save block `+0x320`). Its low bit is the only thing that picks which way an obstructed cell drifts the lure (`0x801D2E28`), and its sole writer is the bite tick's hook arm at `0x801D296C`, so the drift direction alternates between casts. |
| `0x8008446C` |  | Fishing: persistent **purchased** bitmask of the point exchange - bit `row + venue * 8`. |
| `0x80084540` | u16 | The loaded scene's **raw CDNAME define** (the raw in-RAM TOC index of its block) - two above the extraction-frame `Scene::start`: `town01` `3`, `town0b` `0x0C`, `town0c` `0x15`, `map01` `0x55`, across 98 catalogued states. The battle formation roll's map arms key on it. Also the cheat database's "Map Modifier". Cheat: `View Credits` writes `0x030C` (the credits scene). |
| `0x80084548` | char[] | Current scene-name buffer; `FUN_8001FD44` copies the name it loads into it. |
| `0x80084570` | u32 | Game-time play counter - counts vsyncs (`+= DAT_1F800393` per game frame while `_DAT_1F800394 & 0x800`, `FUN_80016B6C`), 60/s, NOT per-second (the save screen divides it down for the `HH:MM:SS` display); a maxed save reads ~10.4M ≈ 48 h at 60/s. Cheat: `Game Time 0:00:00` zeroes it. |
| `0x80084594` | u8 | Party member count; `FUN_8004313C` sizes the item bag's active window off it. Cheat: `Character Activator` writes `0x03`. |
| `0x80084598` | u8[] | Party member IDs (sorted insertion, cap 4). |
| `0x80084599` | u8 | Noa "join the party" gate. Cheat: `Noa Activator` writes `0x01`. |
| `0x8008459A` | u8 | Gala join-party gate. Cheat: `Gala Activator` writes `0x02`. |
| `0x8008459C` | u32 | Party gold. Cheat: `Infinite Gold (Never Glitchy)`. |
| `0x800845A0` | u32 | `4C D3` clock, **remaining** ticks (save block `+0x460`); see [`script-vm-menuctrl.md`](../../subsystems/script-vm-menuctrl.md). |
| `0x800845A4` | u32 | Casino coin bank. Cheat: `Infinite Coins` writes `0x05F5_E0FF`. |
| `0x800845B4` | u32 | **Point Card counter** (unmapped by every public cheat archive). The shop buy commit `FUN_801db7f4` (menu overlay) accrues `price/20 * qty` into it when item `0xFE` (the Point Card) is held (`func_0x80042f4c(0xFE)` inventory-has gate), capped at `9,999,999`. Menu display readers at `0x801d1008`/`0x801dce84`. Also the sink of applier selector `0x0E` (Point Card discharge), clamped to `min(counter, 0x270F)`. GameShark-style max: 16-bit pair `800845B4 967F` + `800845B6 0098`. `see ghidra/scripts/funcs/overlay_shop_save_801db7f4.txt`. |
| `0x800845B8` | u32 | `4C D3` clock **duration** (`+0x478`); non-zero = running. |
| `0x800845BC` | u32 | `4C D3` clock **threshold** (`+0x47C`). |
| `0x800845C0` | u32 | `4C D3` clock **flag pair** (`+0x480`): expiry flag in the high half, below-threshold flag in the low half. Played memory-card saves hold `0x03960382` after the Floating Castle and `0x00070007` after the Fortress collapse. |
| `0x800845DC` | u32 | Records-page play time (`FUN_801ED710`), zero until op `4C EE` copies `_DAT_80084570` into it in `edlast`; `0` in played retail states with the live counter running. Engine: `FrameClock::records_play_seconds`. |
| `0x80084624` / `0x80084628` / `0x8008462C` | 3 x i16/i32 | World-map **return triple**, stored by the region re-read `FUN_801D9E1C` (row `0x8007BD60`). `0x80084628` is also written by field-VM op `0x4C` nibble-8 sub-8. |
| `0x800846C4` | u32 | Saved **Auto / Command** battle-preference word - inside the saved block, alongside the button-mask config at `0x800846D0`. |
| `0x800846D0..DC` | 4 × u32 | Button-mask config words: `0x44` Cross\|L1, `0x21` Circle\|L2, `0x10` Triangle, `0x48` Cross\|R1 (the field run button, tested against the held mask `_DAT_8007B850`). Seeded once by the new-game data init `FUN_80034A6C`; inside the saved block; no other writer. |
| `0x80084708 + n*0x414` | u8[0x414] | Per-character record, four slots at `0x80084708`, `0x80084B1C`, `0x80084F30`, `0x80085344`; display name at `+0x2A7` ([`save-record.md`](../../formats/save-record.md)). Slot 3 is Terra, the New Game template's fourth roster entry, never a battle-party member; its record ends exactly where the fourth flag bank begins (`0x80085344 + 0x414 = 0x80085758`). Cheat: hundreds of cheats. |
| `0x8008489E` | u8[8] per character | Equipment slot bytes (record `+0x196..+0x19D`, window `+0x75E`). Op `0x3B` target: `*(0x80084140 + 0x75E + (sel & 0xF) + (sel >> 4) * 0x414) = item`, followed by the stat rebuild `FUN_80042558` ([`script-vm.md`](../../subsystems/script-vm.md)). Not the item bag, which is at `0x80085958`. |
| `0x80085600..0x80085800` | u8[512] | The cheat database's "story-flag" window. Its start lies inside record slot 3's tail (`0x80085600` = slot 3 `+0x2BC`); the flag bank proper begins at `0x80085758`, and the cheat that names the window, `Access All Towns`, writes `0x8008575C` / `0x8008575E` - the Door of Wind visited-towns mask inside the flag bank. Cheat: `Access All Towns` writes `0xF77F` / `0xF8FF`. |
| `0x80085758` | u8[] | **Fourth flag bank** - bitfield accessed via SET / CLEAR / TEST `(idx >> 3, 0x80 >> (idx & 7))` (`FUN_8003CE08`/`_CE34`/`_CE64`). The field-VM opcode encoding spans `idx = 0x000..=0xFFF` plus `0x8000..=0x8FFF` (extended-prefix opcodes `0xD0..=0xFF`), so it is **not** a fixed 256-bit array. It is save-block `+0x1618`, not a separate region; field-VM ops `0x50` / `0x60` / `0x70` and the move VM all reach it through these three helpers ([`script-vm.md`](../../subsystems/script-vm.md)). Flag `0x6DE` (`0x80085833` bit `0x02`) is a live [position predicate](../../subsystems/script-vm/flag-bank.md#a-system-flag-can-be-a-live-position-test-not-progress), not a latch. |
| `0x80085758` flags `0x491..0x49C` | flags | Per-spoke arrival latches, written at each spoke's entry script `+0x18` (`rayman` `0x491`, `bubu1` / `bubu2` `0x497`, `station3` `0x498`, `deroa` `0x49B`). Flags `0x56D..0x570` are `map03`'s one-hot story-stage word; `0x526..0x52E` is a one-hot band every entry clears. See [`script-vm/flag-bank.md`](../../subsystems/script-vm/flag-bank.md#what-arriving-in-a-spoke-writes). |
| `0x80085758` bit `0x20` | flag | **System flag `2`** - the place-name banner's one-shot arm. The kingdom MANs' entrance records set it ahead of their `0x3F`; `FUN_8003AEB0` tests it before spawning the banner and clears it on every path (`0x8003BBD4`). See [`place-names.md`](../../formats/place-names.md#site-3---the-scene-display-name). |
| `0x80085958` | u8[256 x 2] | **Item inventory** (= save block `+0x1818`), 2-byte stride `(id, count)`; the active window is 128 or 256 slots, installed only by `FUN_8004313C` - [details ↓](cells.md#0x80085958---item-inventory). Cheat: `Have 99 Items` and `Item Modifier`. |

## Work buffers (`0x80085B58-0x800917FF`)

Above the save block: the libsnd sound-driver work area handed to `FUN_800644C0` at boot (`0x80085B58`), the resident CDNAME table, the camera focus trio, the pad history ring and the SPU address table.

| Address | Type | Purpose |
|---|---|---|
| `0x80087AF8` | u32 | Result of `FUN_80020224` descriptor walker, set by town-overlay MAIN INIT. |
| `0x80088758` | record[] | Resident **CDNAME define table** (`FUN_80019788` returns it): `0x10`-byte records, a scene name with an `s16` define at `+0xC` (read by `FUN_8003CE9C`); 125 records in a retail image. The travel arts scan it for their destination - it is not a visited-map table. |
| `0x80089118` | i32[3] | **Camera focus trio** - `0x80089118` X, `0x8008911C` Y, `0x80089120` Z, each stored **negated** (`subu v0,zero,v0` at `0x801DAB64` / `0x801DAB80` in `FUN_801DAA50`, off the script-set focus tiles `0x8007B628` / `0x8007B62A`, which field-VM op `0x4C` fills from the operand tile or - operand `0xFF` - from the player's own `+0x14` / `+0x18`). In the **field** only X and Z are written, so `0x8008911C` reads `0` on every sampled frame and the vertical framing rides the eye trio instead. The world-map top view scrolls X with Left / Right and Z with Up / Down (`0x801E7834..0x801E78BC`), not the other way round. |
| `0x80089128` | u32[32] | 32 × u32 held-mask history ring, one entry per elapsed vsync (write index `gp+0x62C` = `0x8007B944`). |
| `0x800917B0` | u32 per VAB id | The fixed SPU address `FUN_8002630C` (`a3 = 0`) opens VAB `vabid` at through `FUN_80068D34` (`0x80026344..0x80026358`); `a3 = 1` sends more of the body instead (`0x80069230`). Seeded by `FUN_800265E8`; engine `legaia_engine_audio::spu_layout`. [Values ↓](cells.md#0x800917b0---the-spu-address-table) |
