# Key functions: battle

Part of the [key function directory](../functions.md) - the conventions for reading these tables (bare hex = function entry, `0x`-prefixed = data / instruction, overlay-VA caveats) are on the [index page](../functions.md#how-to-use-this-page).

Functions that run a battle: loading, turn order, the action state machine, damage, the HUD, effects and the per-frame draw. Each table covers one code image or subsystem, and the longer notes are under [Function details](#function-details).

## Battle subsystem

The routines are grouped by what they do. An address is easiest to find with the browser's or editor's search; the groups are for reading a subject through.

### Loading and setting up a battle

From the formation id to the actors standing on the stage: files, meshes, textures, starting stats.

| Address | Role |
|---|---|
| `801D0088` | **Arena / special-battle init** (PROT 0977). Writes the **low byte** of `0x8007BAC0` and nothing else - but that does *not* mean the dome sets no restriction bit: its sibling `FUN_801CEA6C` seeds the whole word (`0x101` / `0x111` / `0x321` at `0x801CEBA0` / `0x801CEBB4` / `0x801CEBC8`, on story flags `0x536` / `0x537` / `0x538`), so a seeded course bars Item and the top one bars magic. `FUN_801D0748`, the match SM it feeds, is byte-identical in the dome and 0898 dumps. |
| `80052FA0` / `800536BC` / `80053898` / `80053a28` | Party battle-mesh assembler (equipment-section splice) + CLUT decode + TSB/CBA relocation - [details ↓](#80052fa0) |
| `80052770` / `800558fc` / `8003e8a8` | Player-file loader (Vahn/Noa/Gala/Terra battle records) - [details ↓](#80052770--800558fc--8003e8a8) |
| `800520F0` | Battle scene loader (SCUS) - [details ↓](#800520f0) |
| `800513F0` / `800542C8` | Battle-form party-mesh install - [details ↓](#800513f0--800542c8) |
| `80020050` | Flame / effect-texture atlas loader (SCUS) - [details ↓](#80020050) |
| `0x801C9370` (data) | **Battle actor pointer table** - 8 entries × 4 bytes. Slots 0..2 = party, 3..7 = monsters. Resolved by `FUN_8004E2F0` and `FUN_80054CB0`. |
| `0x80084708` (data) | Character record table base. Stride `0x414` per character. See [`subsystems/battle.md`](../../subsystems/battle.md) → "Character record layout". |
| `80054CB0` | Monster init: `(record, monster_slot)` populates `[0x801C9370 + (slot+3)*4]` from a monster record (HP/MP/stats). It opens with an unbounded name copy ([details ↓](#80054cb0)) and and builds the **hit-reaction tag map** at actor `+0x1EF..+0x1F3` (entry indices whose action tag is `2/3/4/5/0xB`, with a tag-4 → tag-2 fallback). Actor `+0x230` is **not** XP: `0x8005515C`/`0x80055164` are `lw v0,0x4(s4)` / `sw v0,0x230(v1)`, i.e. it takes record `+0x04`, the monster's battle-model / attack-effect pointer - see [`subsystems/battle.md`](../../subsystems/battle.md#monster-mesh-record-0x04). `see ghidra/scripts/funcs/80054cb0.txt`. |
| `80053CB8` | Party battle-actor init: `(file, slot)` copies the character name + seeds HP/MP/stats (with equipment bonuses via `DAT_80074F68`), zeroes `+0x1D9/+0x1DA`, and hardcodes the reaction map `+0x1EF..+0x1F3 = [2,3,4,5,0xB]` (the player files' identity entry layout). `80053cb8.txt`. |
| `8005567C` | **Battle-id → formation-cell expander** (SCUS). Reads `DAT_8007b7fc` into the formation cell `0x8007BD0C..0F`: a plain id fills slots 0/1/2 and clears slot 3; the boss ranges `0x07..0x09` / `0x49..0x4d` / `0x88..0x8b` / `0xa2..0xff` clear `DAT_8007bd0e`, collapsing it to one monster in slot 0; id `0` falls back to `[4,4,4,4]` (four `sb`s at `0x80055788..0x800557A4`; the C's three-store rendering is a reorder artifact). Ids `0xA2`/`0xA3`/`0xA4` also write the **party seat** ids `DAT_8007bd10..12` = `1`/`3`/`2`, other seats cleared - seats, not more formation slots. The **alternate** formation source to the `FUN_801DA51C` `actor[+0x94]` record path; the cell *shape* separates them. [`formats/encounter.md`](../../formats/encounter.md#scripted-battle-id-path-fun_8005567c). |
| `80055B6C` | Battle-init (SCUS). Zeroes the per-battle scratch (`DAT_801C8FA0[0..0x10]`, `_DAT_8007bd08/34/38/44/48/4c`), then resolves the formation: when `DAT_8007b7fc != 0` it calls `FUN_80055B20` + `FUN_8005567C` (battle-id path); when `0` it only refreshes the cell from `FUN_8005567C` if the cell is empty (preserving an `actor[+0x94]`-installed formation). Calls `FUN_8005567C`. |
| `80055468` | Monster battle texture / CLUT pool loader: `(pool_ptr, tmd_ptr, wide_flag, slot)`. Builds a `StoreImage` RECT keyed on the battle slot - page at `(slot*0x40 + 0x140, 0x100)` (`= (slot*64 + 320, 256)`), width `0x20`/`0x40` fb-units per the wide flag - and calls `FUN_800583C8` twice to upload the 4bpp page and the CLUT region. The `_DAT_8007BD24+0x13` read selects the active battle slot for placement. The wide flag is the monster record's `+0x20` (`0x801F1D0C`), which three slot-B summon ticks also read as a resist gate - [details](../../subsystems/battle.md#the-instant-death--status-resist-gate-record-0x20). Decoded into `legaia_actor_formats::monster_archive`; see [battle](../../subsystems/battle.md#monster-mesh-record-0x04). |
| `80055B4C` | Side-band stream request arm. Writes `_DAT_8007BD24+0x26B = slot + 1`, `+0x26C = 0` - queues one `0x10800`-byte slot of `summon.dat` / `readef.DAT` for the transfer SM in `FUN_801F17F8` (bit 7 of `slot` selects the file). Both stores are `sb`, so slot `0xFF` wraps the request byte to the idle value and **disarms**; retail has no guard, and no caller reaches it. Ported as `engine-battle-vm::battle_stream_slot::StreamSlotSm::arm`, the exact inverse of that module's `decode_request`. See [`formats/summon-readef.md`](../../formats/summon-readef.md). |
| `800557B8` | Action-record copy (the swing-record splice helper). Copies `0x2B` words (`0xAC` bytes) of action-entry header + `(parts * frames * 9 + 5) >> 2` words of the packed keyframe stream at `+0xAC` into the persistent buffer - the shape pin for the equipment swing records `FUN_80052FA0` installs at runtime slots `0xC..0xF`. Sibling `80055854` copies the equipment sections' clip-morph records linked into entry `+0x04`/`+0x08` (`battle_char_assembly::party_clip_morphs`). Ported as `legaia_actor_formats::battle_char_assembly::swing_battle_animations`. `800557b8.txt`. |
| `8002B28C` | `"ME"` stream-archive reader: `(archive, dest, n)`. Magic `'M' 'E'`, `u8 count`, `u16 entry_sizes[count]` (bit 15 = compressed → `FUN_8002A9CC`, clear → raw copy). Called by `FUN_8004AD80` with `_DAT_8007BD74` (the side-band streaming buffer) to load an art record's keyframe stream - the archives live in `readef.DAT` slots `3*char+1`/`3*char+2`. Ported as `legaia_actor_formats::me_archive`. `8002b28c.txt`. |
| `8002A9CC` | Channel-delta keyframe codec (the `"ME"` bit-15 decompressor). Header `(b0 & 0xC0) == 0x40` + u16 offsets to nibble / byte streams; selector bits pick 12-bit literal / previous-part-delta ± nibble / literal-nibble per channel; frame 0 accumulates spatially down the parts, later frames temporally; emits the packed `[parts][frames][9-byte TRS]` stream via scratchpad tables. Ported as `legaia_actor_formats::me_archive::decode_channel_delta`. `8002a9cc.txt`. |
| `800558FC` / `80055A5C` / `800559EC` / `80055AC8` | Dual-mode stream-file API (open / seek / read / close). Retail (`_DAT_8007B8C2 != 0`, verified live) ignores the path string: open consumes its 4th argument as a **retail PROT TOC index** (`FUN_8003E8A8`), seek converts a byte offset to sectors relative to the entry base (`FUN_8003E964`), read issues `FUN_8003E800`. The debug branch (`FUN_800608F0` ISO9660 by path) is a trap stub in retail. See [`formats/summon-readef.md`](../../formats/summon-readef.md). |
| `801F17F8` | `summon.dat` / `readef.DAT` side-band transfer SM (battle overlay, `FUN_800520F0` case `0xFF`). Opens TOC index `0x37F` / `0x380` (= extraction PROT 893 / 894) via `FUN_800558FC`, seeks `slot * 0x10800`, reads one slot into `*0x8007BD74`. See [`formats/summon-readef.md`](../../formats/summon-readef.md). |
| `801F12D0` | Side-band applier SM (battle overlay; dump `overlay_muscle_dome_801f12d0.txt`). 8-stage machine over `_DAT_8007BD24+0x276/+0x277`; `+0x276` is that **stage** byte - what both CD-XA cue arms test, not a tutorial flag: odd stages request slots `base..base+3` via `FUN_80055B4C`, even stages upload the arrived slot's CLUT rows (VRAM rows 486/488/490) + 4bpp texture page (`(512,0)` / `(640,0)` / `(448,256)`) and copy the big-summon part pool to `*0x8007B85C + 0x44000`. The stage-4 tail resets the SM unless bit 7 is set or `base == 0x36`, so **readef groups stop after `base+1`** - the reason a character's main `"ME"` archive is the turn-resident slot (see [`formats/summon-readef.md` § Streaming state machine](../../formats/summon-readef.md#streaming-state-machine)). |
| `801F19EC` | Summon-creature actor install (battle overlay; dump `overlay_muscle_dome_801f19ec.txt`). Fixes up the last streamed slot's in-slot offsets to pointers (`[name][TMD][texture pool]` + part table at `+0x4A/+0x4C`), routes TMD + texture pool through `FUN_80055468`, and stages the summon as a battle actor (`FUN_80024C88`) standing on the caster's `+0x34` triple with the caster's facing and target, anim rate `+0x21D = 2`. Shared by every creature-seating module; port `World::seat_summon_actor` ([creature seat](../../subsystems/cast-module/port.md#the-creature-seat)). |
| `80053CB8` | **Party battle-actor seeding** (SCUS). Copies a character record's live stats and name into its battle actor (HP `+0x6CE` -> `+0x14C`, MP `+0x6CC` -> `+0x14E`, AP `+0x6D6`, name `+0x86F` -> `+0x1BC`) and raises the Miracle marker `ctx[+0x25F + slot]` (`sb v1,0x25f(v0)` at `0x80054270`, the marker's only store) from the character's Ra-Seru equipment byte. `see ghidra/scripts/funcs/80053cb8.txt`. |
| `80051D84` | **Formation-advantage roll** (SCUS battle setup), not an "escape-state setup". Compares both sides' mean SPD under a BIOS-rand spread; writes ctx `+0x290`: `1` = **back attack** (`sb v0,0x290(v1)` at `0x80051FE0`, then `+0x46 = 0x800` on the three **party** actors), `2` = **pre-emptive strike** (`0x80052098`, then `+0x46 = 0` on the four **monster** actors) - only the disadvantaged side is turned around. Skipped when the no-escape flag ctx `+0x287` is set. `FUN_801E295C` state `0x00` latches `+0x290` into `+0x291`; the escape roll reads the latch. Ported as `battle_formulas::roll_formation_advantage` ([decode](../../subsystems/battle-formulas.md#formation-advantage-fun_80051d84)); also a [Ra-Seru raiser](#800513f0--800542c8). `see ghidra/scripts/funcs/80051d84.txt`. |
| `801DA51C` | World-map / battle-entity SM (case 1 = encounter trigger). Fills the per-slot monster-id array `DAT_8007BD0C[slot]` from the inline encounter record at `actor+0x94` (`[+3]` = count, `[+4+slot]` = ids; the `docs/formats/encounter.md` format). `801da51c.txt`. |

### Turn order, commands and the action state machine

Who acts, what they choose, whom it targets and how the action runs.

| Address | Role |
|---|---|
| `801D0290` | **Overlay-local PRNG** (battle-action overlay 0898). Twelve instructions, no frame; state is the word at `0x801F6950`. `v = s*12 + 2`, then `s = (v << 16) + (v >> 16)` - exactly `rotate_left(16)` (the `addu` cannot carry; see [the PRNG section](../../subsystems/battle-action-helpers.md#overlay-local-prng-fun_801d0290)). Its **only** caller is `FUN_801CFA48`, which re-seeds `0x801F6950` from `param[+0x1C] >> 2` on every call, so the five draws shape one effect ribbon and feed no battle quantity. Distinct from the SCUS `rand` thunk `FUN_80056798`. `overlay_0897` dumps a *different* body at this VA; read the 0898 image. Ported as `engine-battle-vm::battle_action::OverlayRng`. |
| `801EC0DC` | **Monster escape roll** (battle overlay 0898): `(slot) -> bool`, "does this monster break off and flee?" The enemy-side mirror of the party roll `FUN_801E791C` - [details ↓](#801ec0dc). Ported as `engine-battle-vm::battle_formulas::monster_escape_roll`. |
| `801DF570` | **Attack-approach distance clamp** (0898): `(slot, requested) -> i16`. Projects the attacker/target separation along the reverse bearing and clamps the requested step into `[3d/4, d]` - [details ↓](#801df570). Ported as `engine-battle-vm::battle_approach`. |
| `8003FB10` | Per-slot target-validity walker (action validator). 18-arm jump table on the arm byte; tests per-slot HP/MP quads (battle-actor table / char records per mode), stats, party indirection, system flags, and the `FUN_80046898` inventory leaf, writing per-slot validity bits. Does **not** call `FUN_800431D0`. Ported: `engine-battle-vm::battle_action::validate_action`. |
| `801EF9E4` | **Super Art tail-replace** (battle overlay). Rewrites the tail of the built action queue with the Super's own expansion and marks its starter `4` at `0x801EFBA8` - the ordinary build loop marks `1` at `0x801EF788`, which is why an Attack x2 (compare `bne v0,a1`, `a1 = 1` in `FUN_801E295C`'s refill pass) does not consume it. Also raises the shared "a Super fired this build" latch `0x801F696C = 1` at `0x801EFBD4`. See [`battle-action-queue.md`](../../subsystems/battle-action-queue.md#the-retail-queue-builder-fun_801eed1c-and-super-applier-fun_801ef9e4). |
| `801F138C` | **Phantom print of PROT 0898's `FUN_801DABA4`** (`recompute_battle_order`, row below) - `overlay_0897_xxx_dat_801f138c.txt` and its `0896` twin are mis-based dumps of that body ([`dump-corpus-integrity.md`](../../tooling/dump-corpus-integrity.md)). The bag credit this row used to call a **captured-monster item pay** is the dead-slot sweep's **Item refund**: for a dead actor still holding an unspent key with category byte `+0x1DE == 1` (Item), `FUN_800421D4(actor[+0x1DF], 1)` at `0x801DAC54..0x801DAC5C` hands the committed item back and the category is cleared. No capture is involved. |
| `8004E2F0` | Battle range / line-of-sight: `(actor_a_id, actor_b_id) -> i16 distance`. Reads `[0x801C9370 + id*4]` for both, sums `+0x1F` size bytes, clamps per-tier. |
| `80050E2C` | Generic linear pointer-table first-byte search: `(table, tag, count) -> idx_or_0xFF`. The battle-action SM resolves monster attack anims with it (tags `0x20`/`1`/`0x21`/`0x22` over the `+0x4C` action-record array); also battle UI lookups. First-match (not last) and the `0xFF` sentinel are confirmed against `SCUS_942.54` directly - the dump reports `0 instructions` and carries only decompiled C. |
| `801D0748` | Battle / level-up main tick (battle overlay). 11 KB / 2781 instructions / 26 outgoing. Per-frame driver for the battle + post-battle sequence. Reads sub-state byte at `_DAT_8007BD24[6]`; sub-states `0x1E`/`0x32`/`0x6E`/`0xFE` update camera yaw `_DAT_8007B792` from pad `DAT_1f800393`. Checks `_DAT_800846C8` (battle-active flag) and `_DAT_8007BD24[0x275]` (party-member count). After input handling calls `FUN_801D3444` + `FUN_801D9BBC`. Character-select input (L1/R1 = pad bits `0x2000`/`0x4000`/`0x1000`/`0x8000`) writes highlight byte to `(actor_table[n] + 0x1D)`. **One `jal` disc-wide**: `0x80047014` in `FUN_80046A20`, unconditional - every battle frame steps it, dome or not. Captured as `overlay_magic_level_up_801d0748.txt`. |
| `801DB81C` | Next-valid-target scan (battle overlay). 152 bytes / 10 callers. Returns the next party slot after `_DAT_8007BD24[0x13]` whose battle actor has `+0x14C != 0` (alive) and `+0x16E & 0xF84 == 0` (no death/stone/silence). Used in level-up and action-select to advance the character cursor. `overlay_battle_action_801db81c.txt`. |
| `801E295C` | Battle action state machine - [details ↓](#801e295c) |
| `801E9FD4` | Monster-AI action picker - [details ↓](#801e9fd4) |
| `801E7320` | **Monster-AI target resolver** - the `monster_setup` hook (`FUN_801E295C` `ActionSeed`, gated on `actor[+0x16e] & 0x380`). Expands the targeting class in `actor[+0x1DD]`: class `0..2` → living monster slot (`rand % ctx[+1] + 3` - `addiu a0,v1,0x3` at `0x801E73B8`; monster pool slots are fixed from 3, whatever the party size), `3..6` → living party slot (`rand % ctx[+0]`), `8`/other → `rand%3` gate for all-target codes `8`/`9` / self. Ported exactly as `engine-core::World::resolve_monster_target`. `overlay_battle_action_801e7320.txt`. |
| `801DABA4` | **`recompute_battle_order`** - picks the next actor to act. Its first loop sweeps the dead: a slot with `+0x14C == 0` and an unspent key has the key zeroed (`0x801DABF8`), Spirit `+0x170` clamped to 100, `ctx[+0x25]` bumped, and a staged Item (`+0x1DE == 1`) refunded via `FUN_800421D4(+0x1DF, 1)`. Then the living actor with the highest key wins, ties at random into `_DAT_8007BD24[0x274]`; a monster pick drives `FUN_801E9FD4`. Also seeds `ctx+0x277` per turn and, with no enemy alive, requests the `"ME"` archive ([`summon-readef.md`](../../formats/summon-readef.md#streaming-state-machine)). Port `World::next_combatant_by_initiative`. `overlay_battle_action_801daba4.txt`. |
| `801E791C` | **Run / escape roll** (battle overlay 0898). `() -> 0/1`. Called by the state-`0x64` arm of `FUN_801E295C`; writes the `_DAT_8007726C` outcome pointer. Party score = per-slot `(SPD*3)>>1 + missingHP>>4`, enemy score = `SPD + missingHP>>5`, two rand draws modulo the scores; ability bits 52/55 (Chicken Heart x1.5 / Chicken King forced tie) fold from living wearers; fail iff `roll_p < roll_e` or the scripted-fight flag `ctx+0x287` (set at battle init by `FUN_800513F0`); `ctx+0x291` is latched from `ctx+0x290` (`FUN_80051D84`). Full decode: [battle-action § escape roll](../../subsystems/battle-action-helpers.md#the-escape-roll-fun_801e791c). Ported as `battle_formulas::escape_roll` / `World::roll_battle_escape`. `see ghidra/scripts/funcs/overlay_battle_action_801e791c.txt`. |
| `801E7824` | **Captured-monster takedown** (battle overlay 0898). `(monster_slot)`. The state-`0x68` (capture-start) arm of `FUN_801E295C` calls it with the active slot: queues the monster-record action-table anim (`FUN_80050E2C(rec + 0x4C, 1, rec[0x4A])`, record from `(&DAT_801C9348)[slot - 3]`), increments the `+0x1DC` flag byte (raw `+1`), zeroes the HP pair (`+0x172` / `+0x14C`) and facing (`+0x46`), bumps the `+0x227` counter, retargets to `8`, points `_DAT_8007726C` at the ctx name buffer (`+0x1B9`) and copies the monster's name into it (`FUN_8003CA78` / `FUN_8003CAC4`), then opens the run-UI banner (`FUN_801D8DE8(0x43, 0)`). Ported as `capture_takedown` in `crates/engine-battle-vm/src/battle_action.rs`. `see ghidra/scripts/funcs/overlay_battle_action_801e7824.txt`. |
| `801DA34C` | **Auto-command string read** (PROT 0898). Resolves the acting seat's character record by indexing the per-slot roster id `DAT_8007BD10` and subtracting one (`0x801DA37C..0x801DA3B0`), then reads the staged command band at record `+0x1A7` / `+0x1B7`, choosing between them with `sltu(+0x156, +0x154)` under the gate `DAT_8007BD04`. Called from `FUN_801D0748` at `0x801D15C8` and `0x801D1734`. VA-aliased: the same address in PROT 0897 is the encounter reader ([`encounter.md`](../../formats/encounter.md)), and both are real code. |
| `801DA59C` | **Auto-command string write-back** (PROT 0898), the read's other half. Overwrites exactly one band, guarded on `+0x14C != 0` and `+0x1DE == 3`; the primary leg falls back to `+0x77F` on an empty head while the secondary zero-fills with no fallback (`beq` at `0x801DA4CC` into `0x801DA51C`). Called from `FUN_801D0748` at `0x801D22BC`. Ported: `legaia_save`'s auto-command accessors plus `World::save_auto_command_string`. |

### Damage, status effects and recovery

The rolls that change HP, and the passes that apply or clear an ailment.

| Address | Role |
|---|---|
| `800402F4` | Battle **damage primitive** (multi-arm switch). Applies HP deltas and stages the target's **hit reaction** from the `+0x1EF` map: surviving target with no get-up entry → `+0x1DA = +0x1EF` (light flinch, exit-to-idle flag), else `+0x1DA = +0x1F1` (knockdown). Its HP-heal arms also carry the **menu-cast spell-XP accrual + level-up** (the pause-menu Magic screen's leveling arm - see [`field-menu/magic.md`](../../subsystems/field-menu/magic.md#menu-cast-spell-leveling--the-window-7-notice); engine `magic_xp::accrue_and_level` via `apply_spell_outcome`). Engine mirror `World::queue_battle_reaction`. `800402f4.txt`. |
| `801DD0AC` | Summon / monster special-attack damage calculator - [details ↓](#801dd0ac) |
| `801DD864` | Damage-roll scale stage - [details ↓](#801dd864) |
| `801DDB30` | Damage-roll finisher / committer - [details ↓](#801ddb30) |
| `801E6968` | **Lost Grail "Final Heal" auto-revive** (battle overlay 0898). Called by cleanup state `0x50` of `FUN_801E295C` before its liveness count. Acting actor's target byte (`+0x1DD`) `< 3` checks that party target, `== 8` sweeps the party. A downed member (`+0x14C == 0`) with ability bit `0x27` (`+0xF8 & 0x80`, the Lost Grail passive) revives at full max HP via `FUN_800402F4(4, 1, slot)` (statuses cleared), then **one equipped Lost Grail is consumed**: the first accessory slot (`+0x19B..+0x19D`) holding item id `0xE7` is zeroed and the bit cleared, re-set when a second Grail remains. Tail: the Cort form-transition stage-id writer (`battle_stage_module::boss_transition_stage_id`). Ported as `engine-battle::final_heal`. `overlay_battle_action_801e6968.txt`. |
| `801E7250` | **HP-bar drain settle check** (battle overlay 0898). `() -> 0/1`. Dispatches on the active actor's target byte (`+0x1DD`): party target `0..=2` → returns 1 while that actor's live HP (`+0x14C`) differs from its HP-bar display value (`+0x172`); monster targets `3..=7` and `> 8` → 0 immediately; target `8` ("all") → scans every slot up to the battle actor count. The state-`0x51` (fade-down) arm of `FUN_801E295C` freezes the `+0x6D8` countdown while this returns 1, so the action never concludes mid-drain. Ported as `hp_bar_drain_pending` in `crates/engine-battle-vm/src/battle_action.rs` (the `hp` vs `hp_display` pair). `see ghidra/scripts/funcs/overlay_battle_action_801e7250.txt`. |
| `801F45A4` | **Per-round status-`0x400` RNG waker** (battle-action overlay 0898): loops the 7 battle-actor slots (`&DAT_801C9370`); for each live actor (`+0x14C != 0`) carrying status bit `0x400` in `+0x16E`, rolls the shared RNG (`FUN_80056798`) and on `rng & 7 == 0` clears exactly that bit (`andi 0xFBFF` at `0x801F4610`). The wake-up half of the bit-`0x400` lifecycle, whose one setter is PROT 0955's Kiss of Death miss arm (see [battle.md](../../subsystems/battle.md#the-0x16e-status-halfword---retail-writer-inventory)). Engine port `engine-battle-vm::battle_formulas::status_0x400_wakes`. `see ghidra/scripts/funcs/overlay_0898_static_801f45a4.txt`. |
| `801E752C` | **Per-round status DoT ticker** (battle overlay 0898). Called by the round driver `FUN_801D0748` state `0x14` when the round counter `ctx[+0x28A] != 0`. Per living actor: Toxic (`+0x16E & 2`) drains `min(max_hp >> 4, 0x100)`, else Venom (`& 1`) drains `min(max_hp >> 5, 0x80)`, both clamped to `cur_hp - 1` (never lethal); also pays the Life Grail / Magic Grail per-round recoveries. Full arithmetic in [battle-formulas.md](../../subsystems/battle-formulas.md#per-round-status-dot-ticker---fun_801e752c); ported as `engine-battle-vm::status_effects` `toxic_tick_damage` / `venom_tick_damage`. `overlay_battle_action_801e752c.txt`. |

### The end of a battle

Rewards, level-ups, the return to the field and the game-over screen, with the minigame exits that share the path.

| Address | Role |
|---|---|
| `8004E568` | Battle-end reward resolution - [details ↓](#8004e568) |
| `801E9504` | Level-up applier - [details ↓](#801e9504) |
| `801CE844` | **Game-over overlay init** - [details ↓](#801ce844) |
| `80026018` | **Mode-24 minigame exit / return-warp handler** (`(void)`; called on exit by the slot-A minigame overlays; no battle-path caller in the dump corpus). **Restores the scene the `0x3E` warp left**: `memcpy(0x80084548, 0x8007BAE8, 8)` + `_DAT_80084540` from `0x8007BAC4`; commits session winnings into the casino-coin bank (`_DAT_800845A4 += _DAT_80084440`, cap `9999999`); latches `_DAT_8007B8B8 = 2`, `DAT_8007BD60 \|= 0x80`; sets mode 2 (field MAIN INIT reloads the restored scene; `0` when `_DAT_8007B8B8 == 0`). It is not a victory XP-bank commit (gold lands in `_DAT_8008459C` in `FUN_8004E568` itself). See [`script-vm/opcodes-yield-state.md`](../../subsystems/script-vm/opcodes-yield-state.md#0x3e-warp-mode-24-minigame-door-warp); `funcs/80026018.txt`. |
| `801D0F60` | **Minigame completion reward** (overlay `other_game` / PROT 0977 at slot-A base `0x801CE818`, file `+0x2748`; the historical `FUN_801C2748` citation was this function's printed address in a mis-based `0x801C0000` import - the true base is pinned by string anchors into 0977's own monster-name table). Restores the SC block (`FUN_8001A8B0`), toggles story flags, tallies the score into `_DAT_80084440` via the per-`(DAT_801d1a90, DAT_801d1a94)` score table `DAT_801d1860`, and - once, when the round counter `DAT_801d1a94 >= 0xD` and the flag-bank bit `FUN_8003CE64(0x6CB)` is clear - awards a single fixed item via `FUN_800421D4(0xCD, 1)`. `see ghidra/scripts/funcs/overlay_0977_slotA_801d0f60.txt`. |
| `80046A20` | Post-battle **mode gate** (SCUS). Reads the transient battle-id `DAT_8007b7fc`: when `0` it selects the return game-mode `_DAT_8007b83c` (`0x18` field / `2` / `0`); a nonzero id routes the boss/scripted-battle continuation instead. The third and last **reader** of `DAT_8007b7fc` (with `FUN_8005567C` + `FUN_80055B6C`); a 47-program Ghidra sweep finds **no writer**, and a live write-watch (firehose from `chapter2_garmel_pre_zeto`, width 1 **and** 4) stayed **silent** across three Zeto fights - so it reads `0` in captured retail and may be **vestigial** (Zeto's formation comes from the `FUN_801DA51C` `actor[+0x94]` record path instead). See [`formats/encounter.md`](../../formats/encounter.md#scripted-battle-id-path-fun_8005567c). `see ghidra/scripts/funcs/80046a20.txt`. |

### Seru magic and summons

Learning, level-up, captions and side effects of spells.

| Address | Role |
|---|---|
| `800431FC` | Spell-list contains check: `(char_idx, spell_id) -> bool`. Walks `[char + 0x13d ..]` (count at `+0x13c`). |
| `800432BC` | **Seru-magic equip:** `(char_idx, spell_id, src_slot)`. Reads the summon-stash slot at `[char + 0x2B0 + src_slot*0x14]` - bytes `+1..+4` reassembled little-endian into the spell's u32 word, byte `+5` the level (**forced to 1 when zero**) - then inserts at the **head** of the spell list: shift ids `+0x13D`, levels `+0x161` and words `+0x8 + i*4` up by one, store the new entry at index 0, `count@+0x13C += 1`. Sister of `FUN_80042DBC`, which unequips. |
| `801E70BC` | **Summon-magic level-up check** (battle overlay 0898). `()`. After a summon returns (state `0x36` of `FUN_801E295C`): finds the cast spell id (`actor[+0x1DF]`) in the record spell-id list (`+0x13D`), reads the level byte (`+0x161` array) + accrued XP (u32 array at `+0x8`, fed by the `FUN_801DDB30` spell-XP tail), and levels up (`+1`, capped below 9, banner `0x65`) when `xp > (table[level-1] * mult) >> 1` (strict; table at SCUS `0x8007656C`; `mult` 3 for ids `0x86/88/8D/99/9B/A0`, else 2). Ported: `battle_formulas::summon_magic_levels_up` + `World::accrue_summon_spell_xp` + loader `magic_xp::thresholds_from_scus` - see [battle-formulas.md](../../subsystems/battle-formulas.md#summon-spell-xp--magic-level-up). `overlay_battle_action_801e70bc.txt`. |
| `801F1CC8` (ref `0x801F1ED4`) | **Summon actor/camera re-frame** (battle overlay). `(anchor)`. Bounding-boxes all live actors' ground XZ (`actor[+0x34]`/`+0x38`; party `0..2` always, monsters gated on `+0x14C`), recenters every actor on the box centroid, and adds the centroid to the world/camera anchor globals `_DAT_80089118`/`_DAT_80089120`; when the caller's angle delta `> 0x800` it also Z-compresses. Called from summon states `0x34`/`0x35`/`0x36` (returns void; **not** the creature spawn - that is the `summon.dat` applier `FUN_801F12D0`/`FUN_801F19EC`). `see ghidra/scripts/funcs/overlay_0897_801f1ed4.txt`. |
| `801E92DC` | **Seru-spell learn / list prepend** (battle-action overlay 0898). `(spell_id)`: shifts the caster's three parallel spell arrays up one slot in a single descending loop (ids `+0x13D`, levels `+0x161`, u32 XP `+0x8`, off the character record `0x80084708 + (id-1)*0x414`, the frame `+0x705` / `+0x729` names from `0x80084140` - the two differ by `0x5C8`), then writes slot 0 as `id = spell_id - 0x80`, `level = 1`, `xp = 0` and bumps the count `+0x13C` - the newest Seru always lists first. The shiny-Seru randomizer hooks patch this routine's level write (`0x801E93B4`) + shift (`0x801E9320`), see [`randomizer.md`](../../tooling/randomizer.md). Port `engine-battle::magic_xp::learn_spell_prepend`. `see ghidra/scripts/funcs/overlay_battle_action_801e92dc.txt`. |
| `801E91E8` | **Already-learned-Seru check** of the killing-blow absorb (battle overlay) - not a Miracle-command lookup. `(seru_id) -> u8`. When the acting slot is a player (`ctx[+0x13] < 3`), carries a Ra-Seru (`ctx[+0x25F + slot]`) and `_DAT_8007BAC0 == 0`, returns the Seru's 1-based position in the learned-spell list `FUN_801E92DC` prepends to (count `+0x704`, ids at `+0x705..`, compared as `id - 0x80`), `0` when absent; otherwise `1`. One caller: `jal` at `0x801EE2C0` in `FUN_801EC3E4`, id from record `+0x3E` (`0x801EE2BC`). Port `legaia_engine_battle_vm::battle_action::learned_seru_position`, live via `World::roll_seru_absorb`. `see ghidra/scripts/funcs/overlay_battle_action_{801e91e8,801ec3e4}.txt`. |
| `801F3C34` | **Seru-magic "No effect." banner pass** (battle-action overlay 0898, file `0x2541C`). `()`. At the summon's return-from-fade (state `0x36` of `FUN_801E295C`, `jal` at `0x801E4CB8`): finds the cast spell (`actor[+0x1DF]`) in the caster's `+0x13D` id list, reads its magic level (`+0x161`), and when the level is `>= 3` and the side-effect latch `0x801F6960` is zero installs the `0x801CFA20` "No effect." text at `0x800775B4` and fires banner `0x66`. Early-outs on `0x85` / `0x8E` / `>= 0x96` - the stager-free spells. Port `engine-battle-vm::move_no_effect_guard::queued_magic_message` (live). `overlay_muscle_dome_801f3c34.txt` (a 0898 body under a capture-named file). |
| `801F3D3C` | **Seru-magic side-effect stager** (battle-action overlay 0898, file `0x25524`). `()`. Called once per cast from 19 of the 21 Seru-magic summon modules. Same preamble as `801F3C34`; then the scripted-fight suppression roll (`ctx[+0x287]`, `rand()%5`, affinity `>= 0x65` or light bypasses), the per-element compare of the target's base stat halfword against the raw record (`0x801F3EB4` jump table), and the install: `0x801F6960` = percent from `0x801F6870[element][(level-3)>>1]`, `0x800775B4` = banner string, `0x801F6964 = 0xB4`, banner `0x66`. Kernel `engine-battle-vm::seru_side_effect`; see [battle-formulas.md](../../subsystems/battle-formulas.md#seru-magic-side-effects---the-element-debuffs-fun_801f3d3c--the-finisher-switch). `overlay_muscle_dome_801f3d3c.txt`. |
| `801F452C` | **Magic-level-increased banner composer** (battle-action overlay 0898, real entry): copies the cast spell's name (`DAT_800754D0[actor[+0x1DF]]`) into the context message buffer `_DAT_8007BD24 + 0x1F9` + the `"'s magic level increased."` suffix. The old "damage/HP-bar settle at `801F452C`, entry `<= 801F4498`" row described wrong-base prints: the `overlay_0896`/`0897` programs are `0x801C0000`-band imports carrying 0898's image shifted, so their "`801f452c`" fragments are interiors of `FUN_801D388C` / `FUN_801DDB30`. Port `engine-battle::magic_xp::magic_level_increased_message`. `see ghidra/scripts/funcs/overlay_0898_static_801f452c.txt`. |
| `801DBA90` | **Skill/magic cast-caption composer** (battle-family overlays; byte-identical across `battle_action` 0898 / `magic_capture` / `magic_level_up` / `muscle_dome`). Builds a two-segment caption into the context message buffer `_DAT_8007BD24 + 0x1F9`: segment one is the acting character's label - active-actor index `ctx[+0x13]` through the char-kind selector `DAT_8007BD10` (`- 1`) into the overlay label-pointer table `0x801F4DFC` (`FUN_8003CA78` string copy); segment two is the spell name from [`DAT_800754D0`](../../formats/spell-table.md) at magic index `ctx[+0x269] + 0x80` (Seru-magic block, 0xC stride) plus the fixed suffix `0x801F4C28`. Sibling of the magic-level banner `FUN_801F452C`. `see ghidra/scripts/funcs/overlay_battle_action_801dba90.txt`. |

### Equipment, passive abilities and the inventory

Stat assembly, the ability bitmask, and the item list battles share with the menus.

| Address | Role |
|---|---|
| `0x80074358..0x80074368` (data) | Global 4×u32 "active abilities" bitmask. `FUN_80042558` ORs each party member's `+0xF4..0x100` block into it every frame. The bit ids are the accessory passive-effect indices (descriptor `+3` byte); see [`formats/accessory-passive-table.md`](../../formats/accessory-passive-table.md). |
| `800431D0` | Global ability bit-test: `(bit_id) -> bool`. The read-side primitive for the bitmask above - `(&DAT_80074358)[bit_id >> 5] & (1 << (bit_id & 0x1F))`. Cited heavily across battle code. |
| `80042558` | **Stat aggregator + accessory-passive assembler** (event-driven, not per-frame). Walks each party member's equip ids `char +0x196..0x19D`: an item's passive index (`kind==1`→equip `+5`, `kind==2`→descriptor `+3`; `<0x40`) sets a bit in the ability bitfield `+0xF4..0x103`; boosts rebuild the effective-stat block `+0x104..0x11B` from base `+0x11C..0x12D`, bitfields OR into the global mask; a separate arm grants Talisman + Ra-Seru spells (`+0x13D` list). **All fields are in the character record `+0xF4..+0x13D`, NOT the battle-actor runtime struct** (`+0x14C`/`+0x150`/`+0x176` sit in the `DAT_801C9370` pool). Field map: [battle-action § aggregator](../../subsystems/battle-action-helpers.md#fun_80042558---per-frame-stat-aggregator). `see ghidra/scripts/funcs/80042558.txt`. |
| `80034250` | Goods description resolver (static): item id → descriptor `+3` passive index → `0x8007625C` record `+8` description pointer; the menu overlay's detail panel `FUN_801D0F1C` reads the same table's `+4` name pointer. |
| `0x8007625C` (data) | Passive-effect name/description table: 64 × 12-byte `[u32 scope][u32 name_ptr][u32 desc_ptr]`, indexed by the passive-effect index. Scope `1` = party-wide. |
| `80043048` | **Inventory consume-by-slot:** `(slot: i16, amount, prev) -> remaining`. The stride-2 array at `_DAT_80085958` (= `0x80084140 + 0x1818` = SC `+0x1818`) is the **item inventory**: byte 0 = item id, byte 1 = stack count. Bounds-checked (`slot < gp[+0x2D4]`); subtracts `amount` from the count, clamps at 0, zeroes the id when the count reaches 0. (Previously mis-documented as a "status-effect timer decrementer" - the `0x80085958` table is the item bag the `Have 99 Items` / `Item Modifier` GameShark codes target, not a timer table, and its sibling helpers id-match + cap stacks at 99.) |
| `80042310` | **Inventory consume-by-id:** `(id, amount) -> slot`. Scans the active window `gp[+0x2D2]..gp[+0x2D4]` of `_DAT_80085958` for `id`, then decrements that slot's count (same clamp-at-0 / zero-id-at-0 as `FUN_80043048`). Bounds-checked. |
| `80042EE0` | **Inventory find-slot-by-id:** `(id) -> slot \| 0x100`. Scans `gp[+0x2D2]..gp[+0x2D4]` of `_DAT_80085958`, returns the first matching slot index or `0x100` (not found). |
| `80042F4C` | **Inventory find-count-by-id:** `(id) -> count`. Same scan as `FUN_80042EE0` but returns the matched slot's stack count byte (`_DAT_80085959`), or `0` when absent. |
| `800423E0` | **Inventory normalize (merge + squeeze):** calls `FUN_8004313C` to set the window, then walks `gp[+0x2D2]..gp[+0x2D4]` of `_DAT_80085958` merging duplicate-id slots - adds the stack counts, **caps the merged stack at 99** (`0x63`), and zeroes the absorbed slot. It then pulls occupied slots down into holes, keying occupancy on `id != 0` alone (a live id with a zero count survives). All loop bounds gated on `gp[+0x2D4]`. **Not** called from `FUN_80042310` - consume-by-id zeroes the emptied id in place and returns, so squeezing is always a separate hop. |
| `800421D4` | Inventory add (find-or-insert) - [details ↓](#800421d4) |
| `8004313C` | **Inventory window setup.** Selects the active inventory page into `gp[+0x2D2]` (start), `gp[+0x2D4]` (end), `gp[+0x2D6]` (count = end−start): the page flag at `0x80084594` plus a fourth-flag-bank TEST (`FUN_8003CE64(0x14)`) and the party-id byte at `0x80084598` choose start = `0` vs `0x80`, end = `0x100`. Called before each compaction pass; the start/end pair is the bound every inventory accessor checks against. |
| `8020E748` | **Per-slot item swap-back sync** (overlay 0897; alias `801C0F48` in overlay 0899 - byte-identical, relocated). `(char_idx) -> n_changed`. For each of 4 slots, compares the desired id `(&DAT_801E43E8)[i]` with the id stored at `record + char_idx*0x414 + 0x75E`; on mismatch it refunds the displaced old id to the bag via the add-item trio (`FUN_80042EE0` capacity -> `FUN_80043048` reserve -> `FUN_800421D4(old_id, 1)`) then writes the new id. Reclaims a replaced equip/consumable slot into inventory - not a fresh give. `see ghidra/scripts/funcs/overlay_0897_xxx_dat_8020e748.txt`. |
| `801E01F0` | **Typed equip-with-swap-back** (menu overlay 0899; the dump file keeps its historical `0896` capture label). `(item_id, char_idx, slot)`. Capacity-checks (`FUN_80042EE0`) and reserves (`FUN_80043048`), classifies the item by its record type bits `(type & 0x60) >> 5` to resolve the destination slot, writes the new id into `record + char_idx*0x414 + 0x75E`, refunds the displaced old id via `FUN_800421D4(old_id, 1)`, and plays the equip SFX `FUN_80035BD0(0x24)`. The single-slot parameterized form of the 4-slot swap-back sync `8020E748`. `see ghidra/scripts/funcs/overlay_0896_bat_back_dat_801e01f0.txt`. |
| `801C36B0` | **Shop / exchange buy-confirm** (overlay 0971). A pad-driven 0/1 cursor + prompt render; on confirm it sets a story-flag bit, adds the selected catalog record's item via `FUN_800421D4(rec+8, qty)` (id + price in a `0xC`-stride table `_DAT_801D90B8`, qty `_DAT_801D90B0`), and subtracts `price*qty` from the purse `_DAT_8008444C`. A priced, variable-quantity give (not a fixed/chest give). `see ghidra/scripts/funcs/overlay_0971_801c36b0.txt`. |
| `80043264` | **Goods-slot** contains check: `(char_idx, item_id) -> bool`. The loop counter starts at `li v1,0x5` (`0x80043284`) and runs while `slti v1,0x8`, so it reads `char +0x19B..+0x19D` - slots 5..7 of the `+0x196..0x19D` equip block, the accessory ("Goods") slots - not all eight. The "8 slots" reading of this row contradicted [`menus.md`](menus.md); the bytes settle it. `see ghidra/scripts/funcs/80043264.txt`. |

### HUD, chips and messages

What the battle draws over the picture.

| Address | Role |
|---|---|
| `801DBB8C` / `801D84C0` | **Battle message box open / result-message build + teardown** (0898). A matched pair over the label-actor block at `0x801F4E08`: the former registers a text actor through `FUN_8003541C` and stashes the handle, the latter builds the four **battle-result messages** (victory with spoils, defeat, escaped, escape failed) and clears that block. The "party-name panel labels" reading is [falsified](../re-do-not-re-walk.md#battle--arts--level-up) - [details ↓](#801d84c0). Ported as `engine-battle-vm::battle_party_panel` (`result_subject`). |
| `801DBC30` | **Cross-out mark blit** (0898): `(x, y)`. One 1:1 `0x40 x 0x10` textured quad over `(x-8, y-4)..(x+0x37, y+0xB)`, gated on `ctx[+0x6CE] == 0`. `tpage 7` + CLUT `0x7704` resolve to the `etim` effect page `(448, 0)` through CLUT `(64, 476)`, texels `(0, 96)`-`(63, 111)` - the **red cross-out X**, not chrome; see [`battle.md`](../../subsystems/battle.md#battle-screen-chrome-packet-pinned) for what the chrome really is. Ported as `engine-battle-vm::battle_party_panel::cross_out_mark`. |
| `801DBD04` | **Rot stamp blit** (0898): the 32x24 `etim` texels at `(80, 96)` through CLUT `0x770B` - a blue hand-lettered "Rot" - stretched over the 64x16 chip span `(x-8, y-4)..(x+0x37, y+0xB)`. The ring calls it at `(0xA0, 0x42)`, the Attack chip, when the member's `+0x16E & 0x38 == 0x38`. Same `POLY_FT4` shape as `801DBC30` (tag `0x09000000`, code `0x2C808080`, `tpage 7`) and the same `ctx+0x6CE` early-out. Ported as `engine-battle-vm::battle_party_panel::rot_stamp_on_chip`. |
| `801DBEC4` | **Curse plate blit** (0898): the 64x16 `etim` texels at `(120, 96)` through CLUT `0x7700` - a blue plate lettered "Curse" - drawn 1:1 over the chip span. The ring calls it at `(0xF8, 0x42)`, the Ra-Seru chip, under the member's `+0x16E & 0x1000` (`0x801D1330..0x801D135C`, the `jal` at `0x801D135C`). The special word's `0x200` is **not** its gate: that bit crosses the same chip out with `801DBC30(0xF8, 0x42)`. The same VA in the field overlay 0897 is a mid-function label of `801DBE9C`, not an entry. Ported as `engine-battle-vm::battle_party_panel::curse_plate_on_chip`; the chip gates: [`minigame-muscle-dome.md`](../../subsystems/minigame-muscle-dome.md#what-makes-a-ra-seru-chip-render). |
| `801D5718` | **Screen-element "land" mover** `(dst_index, src_index)` on the `0x80076C10` table - third sibling of `801D5778` / `801D57E8`: copies `src+0x0A/+0x0C` into `dst`'s seat A *and* `dst+0x0A`, plus width and string. Called from `FUN_801D388C` at its `jal` site `0x801D4458` (a caller address, not one of this routine's own). The record is a two-seat pair ([`memory-map/cells.md`](../memory-map/cells.md#0x80076c10---one-table-three-names)); `FUN_801D5854` performs the record-41/42 shift inline at `0x801D5B08` / `0x801D5C58` (42 inherits 41's string, width and seat-B x; 41 takes `actor+0x1BC`, is measured by `FUN_80035F04`, and is re-seated at centre x 232, right clamp 304, park at 328 or beyond). |
| `801D5778` | **Screen-element placement re-mapped copy** (battle-action overlay 0898). `(dst_index, src_index)` - both **indices**, scaled `*0x18` into the placement table at `0x80076C10`. Copies `dst[+2] = src[+0xA]`, `dst[+4] = src[+0xC]`, `dst[+6] = src[+6]`, `dst[+0xA] = src[+0xA] - 0x140`, `dst[+0xC] = src[+0xC]`, `dst[+0x14] = src[+0x14]`. `overlay_battle_action_801d5778.txt`. |
| `801D57E8` | **Screen-element placement straight copy** (battle-action overlay 0898). `(dst_index, src_index)` over the same `0x80076C10` table and stride; clones `+0x02`, `+0x04`, `+0x06`, `+0x0A`, `+0x0C` (u16) and `+0x14` (u32), and deliberately leaves `+0x00`, `+0x08`, `+0x10`, `+0x12` alone. The un-remapped sibling of `801D5778`. `overlay_battle_action_801d57e8.txt`. |
| `800349EC` | HP / threshold UI classifier: `(char_idx) -> color_idx`. Reads `[char_base + 0x0E]` (current HP) and `[char_base + 0x0C]` (max HP), returns `2`/`6`/`7`/`9` keyed on dead / quarter / half / healthy thresholds. Drives dialog HP-color tinting. Thresholds, ailment arm and port: [`field-menu/windows.md`](../../subsystems/field-menu/windows.md#health-tier-ink-fun_800349ec--fun_80035ea8). |
| `80035EA8` | MP-side variant of `FUN_800349EC`. Reads `[char_base + 0x10]` / `[char_base + 0x12]`. Thresholds, ailment arm and port: [`field-menu/windows.md`](../../subsystems/field-menu/windows.md#health-tier-ink-fun_800349ec--fun_80035ea8). |
| `801D388C` | **Battle presentation-step driver** (battle overlay; older notes say "actor animation dispatcher"): HUD sprite layout + the per-step sub-draw script, [write-up](../../subsystems/minigame-muscle-dome.md#presentation-script-fun_801d388c). 7.8 KB / 39 callers. `(step, param_2)`. Switch on `step` (0..0x31+): cases 0/2 call `FUN_801DB318` and fall through; case 3 clears `actor[0x1E7]` and `actor[0x1DE]` for all 3 party slots; cases 5/7 compute `_DAT_80076D3A = FUN_80035F04(actor[0x1BC])` - the rendered-string-**width** of the actor's display-name buffer, i.e. the name plaque's width (nothing animation-related). Increments the battle frame counter at `_DAT_8007BD24[0x6B2]`. Actor pointers read from `DAT_801C9370/74/78`. Captured as `overlay_magic_level_up_801d388c.txt`. |
| `801D8DE8` | **HUD element renderer** (battle overlay; 3 KB / 77 incoming refs - the hottest battle helper). `(elem_id, mode, ...)`. Switches on `elem_id` through an 80-entry jump table at `0x801CEB68`, one case per on-screen element. Shared by the battle HUD and the Muscle Dome minigame: `0x0A/0x0B/0x0E` Spirit name / heading panels, `0x16..0x19` the 4-slot hand-card portraits, `0x1A` a formatted number, `0x52/0x53` player/opponent HP-bar values (`actor+0x170`), `0x58` opponent Spirit name, `0x59` (`mode==0`) the victory reward banner. The `(elem_id, mode)` pairs are the ones `PTR_DAT_801f4d34` indexes; see [`subsystems/minigame-muscle-dome.md`](../../subsystems/minigame-muscle-dome.md). `see ghidra/scripts/funcs/overlay_muscle_dome_801d8de8.txt`. |
| `801D8DE8` (effects) | It spawns **no** effect: its only `jal` targets are `8003541C`, `801DB7B0`, `8003563C`, `80035F04`, `8003CA78` and `8003CAC4`, so an element id is a placement-table index (`0x80076C10 + element*0x18`), not an `efect.dat` script id. The pool spawner `FUN_801DFDF0` is reached only from `FUN_801DEA50`, `FUN_801E09F8`, `FUN_801E22C8` and SCUS `8004998C` / `80047430`. Elements `0x59` (Seru absorbed) and `0x65` (magic level up) both render the buffer `ctx+0x1F9` (`FUN_801D84C0`, `0x801D850C` / `0x801D8514`); `0x59` composes it on raise from the per-character Ra-Seru prefix at `0x801F4DFC`, the spell name and the suffix at `0x801F4C28`. |
| `801DB8F4` | **Command-cluster D-pad glyph** (battle overlay, 52 instructions). `(x, y)`. Early-outs on `ctx+0x6CE != 0`, then posts one `POLY_FT4` (tag `0x09000000`, code `0x2C808080`) spanning `x ..= x+0xF` by `y-4 ..= y+0xB` over texels `0 ..= 0x10` by `0x70 ..= 0x80`, CLUT `0x7FC7`, tpage `0x1E`, through `FUN_8003D2C4`. The menu SM `FUN_801D0748` calls it at `(0x98, 0x58)` for the prompts and `(0xDC, 0x42)` for the ring and arts entry. The `overlay_0897` print at this VA is a `0xE818`-low arm of the field dev menu, not this routine. Ported: `battle_party_panel::dpad_glyph`. `see ghidra/scripts/funcs/overlay_battle_action_801db8f4.txt`. |
| `801DBDDC` | **Rot stamp over an arts-entry chip** (battle-overlay copy, 58 instructions). `(x, y, cost)`. Same `ctx+0x6CE` gate, `0x1F800314` pool, `0x2C808080` `POLY_FT4` and `FUN_8003D2C4` post as `FUN_801DB8F4`; samples `801DBD04`'s Rot texels (`(0x50,0x60)`, CLUT `0x770B`) over `y-8 .. y+0xF` and `x+8-h .. x+0x27+h`, `h = (cost - 0x1E) >> 1`. The phase-`0x50` arm calls it per rotted limb (`jal`s at `0x801D1DC8`, `0x801D1E08`, `0x801D1E40` and `0x801D1E50`, under the `+0x16E` limb bits `8` / `0x10` / `0x20` read from `0x801D1DA8`; the last bit stamps two chips). The `overlay_0897` body at this VA is a different routine. Ported as `engine-battle-vm::battle_party_panel::rot_stamp_on_arts_chip`. |
| `801F02D0` (ref `0x801F0348`) | **Battle-UI widget-pool teardown** (battle overlay). `()`. Walks the 40-slot (`0x28`) tracked-widget table at ctx `+0x11B4` (stride `0xC`); for each slot with flag `+0x11B7` set and a live widget pointer at ctx `+0x1074 + slot*4`, releases it via `func_0x800319A8(widget[+8])`, then clears the pointer + `+0x11B4`/`+0x11B7`; finally zeroes 16 words at `0x801C8FA0`. Called from `FUN_801E295C` at action-begin (`0x0C`) and capture-finalize (`0x70`/`0x71`). `see ghidra/scripts/funcs/overlay_0897_801f0348.txt`. |

### Bodies: animation and per-frame drawing

The passes that pose, recolour and draw each actor.

| Address | Role |
|---|---|
| `8004CE2C` | **Per-frame battle actor maintenance pass** (3 KB, 757 instructions). Four passes over the `DAT_801C9370` actor table; the last is a **CLUT status recolour** latched once per affliction, not a per-frame damage flash. Not a mode dispatcher. Pass-by-pass walk: [`subsystems/battle.md` § Per-frame actor maintenance](../../subsystems/battle.md#per-frame-actor-maintenance-fun_8004ce2c). `0x8004CE30` is the **second instruction** (`addiu sp,sp,-0x38`), not an entry. Gala's tag-`0x67` arm (`0x8004D1E8..0x8004D248`) calls the streak ribbon `FUN_801E1D98` on the target's seat vector. `see ghidra/scripts/funcs/8004ce2c.txt`. |
| `8005133C` | **Status palette restore.** Uploads a party seat's pristine 240-entry CLUT row back from `ctx[+0x894]` and sets the four recolour latches `+0x220..+0x223` to `1` again. Called by a cure that finds any of `0x3C` in the `+0x16E` word: the item applier (`0x80040EA8` / `0x80040FCC`), and the Vera, Orb, Spoon, Horn and fatal-decision modules' own copies. Undoes [`FUN_8004CE2C`](../../subsystems/battle.md#per-frame-actor-maintenance-fun_8004ce2c)'s Stone grey and Rot tint. Port `StatusClutState::sync_word`. |
| `8005126C` | **Battle actor on-screen test.** `(actor) -> bool`. Copies the `SVECTOR` at `+0x3C..+0x43` of the actor record the `&DAT_801C9370` table holds for `actor[+0x5A]` into `actor[+0x14..+0x1B]`, projects a square box of half-extent `actor[+0x58]` about it through the billboard projector `FUN_800195A8`, and reads back the **X of corner 0 and the X of corner 1** - two X coordinates, not an `(x, y)` pair; no Y is ever read. Rejects only when both are `>= 0x141` or both are `< 0`, so the test is "the box's horizontal span overlaps `[0, 0x140]`". Contrast the rectangle probe `FUN_8001B73C`: [`subsystems/renderer.md` § On-screen probes](../../subsystems/renderer.md#on-screen-probes-two-tests-that-are-not-the-same-test). `see ghidra/scripts/funcs/8005126c.txt`. |
| `8004AD80` | Battle **anim commit/transition**. Resolves `actor[+0x1DA]` to an action record (party `< 0x10`: `*(0x801C9360[slot] + id*4)`; monster: `+0x4C`-table; party `>= 0x10`: materializes from the record[0] `+0x58` art bank into dynamic slot `0x10`/`0x11`), installs `node+0x4C`, snaps `+0x1D9 = +0x1DA`, raises the Arts banner and composes the steal captions ([details ↓](#8004ad80)), seeds the clip's **loop count** from entry `+0x84` into `actor[+0x21B]` and `actor[+0x176] = +0x84 << 4` (a count, not a second rate), seeds the sound cue, runs the end-of-clip chains (tag 4 → get-up / downed-party 7; tag 7 → 8). Also hosts the Evil-God-Icon steal roll, and calls the arts-voice cue `FUN_8004C140` when a party art fires. `8004ad80.txt`. |
| `8004DC68` | **Near-camera ghost pass**, called every battle frame from `FUN_80046A20` (`jal` at `0x80047124`) - not a target-highlight dim. Sets actor `+0x8 \|= 0x83000000` (semi-transparent, blend `3`) on bodies within `dist/4` of a point on the camera's view axis, and ghosts a caster's side during states `0x28..0x2E`; a RAM replica matches 277 of 279 seated slots. `FUN_801DB9C4` clears the same bits. Engine `engine-battle-vm::battle_action::camera_ghost_pass`, drawn through `engine-battle::battle_body_blend` ([battle.md](../../subsystems/battle.md#the-near-camera-ghost-pass-fun_8004dc68)). |
| `801DA6B4` | Battle actor display-state controller (battle overlay). 204 bytes / 9 callers. `(visible)`. Walks battle actors 3..6 (`DAT_801C937C` array); for alive actors (`+0x14C != 0`): `visible=0` sets `actor[+0x21C] = 200` (opacity) and `actor[4] = 0x401004` (pose flags) for non-focused actors, `actor[+0x21C] = 5` for the focused one; `visible=1` clears `actor[+0x21C]` and `actor[+0x0C]`. `overlay_battle_action_801da6b4.txt`. |
| `8004C7B4` | Battle **facial animator** (per frame, party slots; Terra skipped). Reads the playing action entry's facial tracks (eyes `+0x8C`, mouth `+0x98`) and `MoveImage`-stamps the selected face frame over section 1's face rows from the static per-character frame tables. Called from `FUN_80047430` with the node `+0x68` cursor; live-pinned across a battle entry. The sibling pass `FUN_8004CCD4` follows (below - a mesh swap, not a stamp). Full layout: [`battle-data-pack.md` § Facial animation tracks](../../formats/battle-data-pack.md#facial-animation-tracks-entry-0x8c--0x98). `see ghidra/scripts/funcs/8004c7b4.txt`. |
| `8004CCD4` | Battle **equipment mesh-variant swap** (per frame; same guards as `FUN_8004C7B4`, called right after it). Not a stamp: writes TMD object pointers into the render node's per-channel model table (`*(node+0x44)+4`). Each surplus `0xFF` equipment object swaps onto its attach-bone channel while the playing entry's third track at `+0xA4` (two `[start,end]` byte windows per pair) is active, or unconditionally when the playing stream's part count differs from the idle's (pair from `ctx+0x240`). Re-run per after-image ghost by `FUN_80049348`. Plumbing: `FUN_80053898` / `FUN_800513F0`. Retail windows are Noa-only. Full decode: [`battle-data-pack.md`](../../formats/battle-data-pack.md#equipment-variant-track-entry-0xa4--fun_8004ccd4). `8004ccd4.txt`. |
| `80047430` | Battle per-frame **anim-node tick** + actor-update. Advances the 12.4 anim cursor (`node+0x68 += (frame_dt * actor[+0x21D] * record[+0x78]) >> 1`), detects end-of-clip - rewinding to `entry[+0x85] << 4` and draining `actor[+0x176]` by `0x10` into `+0x21B` (`0x80047768..0x8004783C`) - and calls `FUN_8004AD80` (caller unpinned - fn-ptr dispatch). Also sets the Rage AI-delegation flag on party slots, and arms the teardown still load - [details](#80047430). Its bar block also ramps the displayed HP `+0x172` by `+0x10` and, on a party seat, the displayed MP `+0x174` by `+0x178` (`0x800475A4..0x80047620`), a quarter a frame. `80047430.txt`. |
| `80048A08` | Battle per-actor draw - [details ↓](#80048a08) |
| `8004998C` | **Per-object rigid-TRS keyframe decoder.** `(actor)`. Decodes the monster-animation packed stream into per-TMD-object translation + Euler rotation, interpolating between keyframes by the actor's 12.4 fixed-point phase. The decode counterpart of the battle draw `FUN_80048A08`. Full format in [`monster-animation.md`](../../formats/monster-animation.md); ported in `crates/engine-vm/src/anim_vm.rs` (`// PORT: FUN_8004998C`). `see ghidra/scripts/funcs/8004998c.txt`. |

### Battle camera

The camera of a pose or a swing, and its angle tween.

| Address | Role |
|---|---|
| `80050D40` | **12-bit angle tween.** `(from, to, weight, slot)`. Wraps both angles into `0..0xFFF`, adds `0x1000` to whichever side makes the arc the short way round, accumulates the swept magnitude into `gp[0xA10]` (= `0x8007BD28`), records the adjusted endpoint pair as two halfwords at `0x801C9060 + (slot & 0xFF) * 4`, and returns `(to' + ((from' - to') * weight >> 4)) & 0xFFF`. A near-twin of the ANM angle interpolator `FUN_8001D088`, and **unreferenced** - see [Unreferenced SCUS entry points](#unreferenced-scus-entry-points). `see ghidra/scripts/funcs/80050d40.txt`. |
| `8004E13C` | **Swing-clip commit camera seed** (SCUS). On each committed swing, seeds `ctx[+0x6DA] = (rand % 2) * 0x800 + 0x280` and clears `ctx[+0xD]`, gated on `ctx[+0x13] < 3` (a party seat). So the per-action camera side is a coin flip taken at commit time, not a property of the art. |
| `801D5854` | Battle per-pose **camera/presentation driver** (battle overlay). 6.5 KB / 47 callers. `(actor_slot, pose_id)`. Switch on `pose_id` (0..9) via the 10-entry jump table at `0x801CEA00`, each arm building three `i16[3]` tween-target vectors on its own frame and converging on the shared tail `0x801D7130` (a label, not an entry), which calls the tween builder `FUN_801D829C`; secondary dispatch on `actor[+0x1DB]` (`0x11..0x18`, per-art camera variants). It never writes the anim fields (`+0x1D9/+0x1DA`) - the anim system proper is the `FUN_80047430` → `FUN_8004AD80` → `FUN_8004998C` chain. Poses update `_DAT_8007BD24[0x87C]` via pad accumulator and clamp `_DAT_8007BD24[0x26E/270]` at 200. Captured as `overlay_0898_801d5854.txt`. |

### Effects and screen widgets

Effect bundles, ribbons and bursts, and the iris, sprite, panel and letterbox widgets of PROT 0900.

| Address | Role |
|---|---|
| `801CFA48` | **Effect-ribbon ("thunder") geometry emitter** (battle overlay 0898, file `+0x1230`; a function entry in this image only). `(out, flags, packed, param)`. The `actor[+0x9E] & 0x2000` arm of `FUN_8001ADA4`'s multi-target case (`0x8001B0F0..0x8001B124`); siblings `FUN_8002A5A4` (`0x4000`) and `FUN_80028158` (else). Builds a synthetic Legaia TMD (`flags 0x26`, `ilen 9`, `mode 0x3C`) in `*_DAT_8007B85C + 0x5DC00`: a seeded random walk, six 8-byte vertices and six 9-word quads per segment; `flags & 3` picks the plane. PROT 0973's dev harness labels it `THERNDER1`. `0x801CFB94` is a branch label inside it, not a function. Ported as `engine-effects::effect_ribbon` and drawn on both battle hosts (`World::active_effect_kind4_draws`). |
| `801F30C4` | **Two-mode effect burst** (0898, 563 instructions spanning `0x801F30C4..0x801F398C`): `(record, mode)`. Four iterations around the compass, three spawns each, placed by a trig term plus bounded random jitter. The entry is **one loop written twice** - [details ↓](#801f30c4). Ported as `engine-vm::battle_burst`. |
| `801DE914` | Effect-bundle init / pack-fixup (battle overlay). |
| `801DFDF8` | Effect-bundle public spawn API (battle overlay): `(byte effect_id, short* world_pos, ushort angle)`. |
| `801E0088` | Effect-bundle per-frame walker (battle overlay). |
| `801F811C` | **Screen-mask (iris) widget per-frame handler** - kind 1 of the PROT-0900 widget family ([move-vm.md § widget family](../../subsystems/move-vm.md#screen-effect-widget-family-prot-0900)). `(actor)`. `+0x3c/3e/40/42` (targets) vs `+0x14/16/18/1a` (latched current) are **screen-rect edges L/T/R/B**, not a world position: `+0x9E == 0` snaps; else `+0x9C += DAT_1F800393` (clamped), each *display* edge re-interpolates from the latched value via `FUN_801DE4C8(…, 1)`, latching on `+0x9C == +0x9E`. Then emits the **4 black border quads** framing the rect (GP0 `0x28`, OT `+0x1c`). Control API `FUN_801F8D4C`. `overlay_dance_801f811c.txt`. Ported as `screen_fx::MaskWidget` (corrects the "summon-part position update" reading). |
| `801F8D4C` | Mask-widget control API (PROT 0900). `(l, t, r, b, dur)`: find-or-spawn the `FUN_801F811C` widget on the effect-actor list (`FUN_8003CF04` / `FUN_80020DE0` with the `0x801F8FFC` descriptor; fresh spawn = fully open `[x0, 0, 0x140, H-1]`), substitute the full-open default for any edge passed `-1`, set targets `+0x3c..0x42`, `+0x9C = 0`, `+0x9E = dur`. Field-VM caller: op `0x43` sub-`0x11` (`jal` at `0x801DF974`). Ported as `screen_fx::MaskWidget::{spawn, set_rect}`. |
| `801F8004` | Sprite-widget spawner (PROT 0900). `(record)` → actor bound to handler `FUN_801F7A9C` (descriptor `0x801F8FE4`). Record `[x][y][w][h][tex_x][tex_y][clut_x][clut_y]` i16s + `rgb` u24 at `+0x10`, widget script at `+0x13`; derives `texpage = (tex_x>>6) + ((tex_y & ~0xff)>>4)`, `u = (tex_x & 0x3f)<<2`, `v = tex_y & 0xff`, `clut = (clut_y<<6) + (clut_x>>4)`. Field-VM caller: op `0x43` sub-`0x10` (`jal` at `0x801DF918`, inline record). Ported as `screen_fx::SpriteRecord::parse` + `SpriteWidget::spawn`. |
| `801F7A9C` | Sprite-widget per-frame handler (PROT 0900). Interprets the byte-coded widget script at `actor+0x90` (opcode `0x40`, sub-op at `+2` via the 5-entry head table `0x801F7B14/7B28/7B54/7B8C/7D90`: kill / wait-flag-set / wait-flag-clear / tween-pos+colour / tween-colour, story flags via `FUN_8003CE64`), then emits a GP0 `0x64` SPRT + texpage packet (OT `+0xc`). Tweens re-interpolate from start slots captured at `+0x9C == 0` (`+0x3c/3e` pos, `+0x7c` colour). Ported as `screen_fx::SpriteWidget::tick`. |
| `801F849C` / `801F88FC` / `801F8E6C` | Image-panel widget (PROT 0900): per-frame handler / spawner / move-scale API. Five tweened channels (x, y, w, h, first-page width `+0x24↔+0x26`); 1–2 textured GP0 `0x2C` quads over **15bpp** texpages (spawn ORs `0x100` into the page selector; a panel wider than 256px splits across two pages, second page in `+0xa2`), OT `+0x10`. `FUN_801F8E6C(x, y, scale, dur)` scales the `+0xb8/ba/bc` base sizes by 4.12 fixed `scale`. Field-VM callers: op `0x43` sub-`0x13` / sub-`0x14` (`jal` at `0x801DFA70` / `0x801DFABC`). Ported as `screen_fx::PanelWidget`. |
| `801F8A34` / `801F8F28` | Letterbox widget (PROT 0900): per-frame handler / config API. Six i16 config `[x_left][x_right][y0][y1][y2][y3]`; draws two solid black bands (`-y_off..y0`, `y3..H`) + two gradient feather strips (white→black / black→white, GP0 `0x3B` shaded semi-transparent behind a subtractive draw-mode packet `FUN_80059010(…, 0x55, …)`), OT `+0x4`. Field-VM caller: op `0x43` sub-`0x15` (`jal` at `0x801DFACC`). Ported as `screen_fx::Letterbox`. |
| `80020DE0` | Effect-widget actor allocator (SCUS). `(descriptor, list)`: allocates an actor on `list` (the screen-effect list global `_DAT_8007C34C` for the PROT-0900 widgets) and seeds it from the 0x18-byte handler-binding descriptor - per-frame handler from `descriptor+8` into `actor+0xc`, flags `descriptor+0xc \| 2` into `+0x10`, tween clock/duration `+0x9C/+0x9E` zeroed. `80020de0.txt`. |
| `8003CF04` | Effect-widget/actor list **finder** (SCUS) - a finder, not a kill function. `(list, handler)`: walks the list for a live actor with `actor[+0xc] == handler && !(actor[+0x10] & 8)` (bit 8 = killed). The find-or-spawn half of every PROT-0900 widget control API; also how the balloon spawner locates a live predecessor (the kill itself is in the balloon handler `FUN_801DA7F0`'s first lines). `8003cf04.txt`. |
| `801DE4C8` | **Multi-mode interpolator.** `int(a target, b start, t time, D dur, mode)`. `if (a == b \|\| D <= t) return a;`. Mode 1 = plain linear `(a - b) * t / D + b` (integer truncating div, no rounding); mode 2 = quadratic ease-out `(e + (e/D)*(D-t))/D + b` with `e = (a-b)*t`; mode 3 = quadratic ease-in `((a-b)*t/D)*t/D + b`; mode 4 = two-segment ease-in-out (mode-3 to the midpoint over `D/2`, then mode-2). Overlay-resident at the field-VM RAM band - `overlay_dance_801de4c8.txt`. Ported as `engine-effects::screen_fx::interp` (all four modes; `summon::lerp_axis` delegates the mode-1 arm). |
| `801DE648` | **Sized store helper.** `void(value, *dst, size)`: `size == 1 → (u8)`, `== 2 → (u16)`, `== 4 → (u32)`. The widget tween handlers store each channel's interp result through it. `overlay_baka_fighter_801de648.txt`. Collapses to a plain field write in the engine. |

### Voices and cues

Which shout or cue an action plays, and the CD seek ahead of it.

| Address | Role |
|---|---|
| `8004DA00` | **Battle XA seek-ahead selector** - the `+0x08` tick of the [static actor template](runtime-libs.md#static-actor-templates) at `0x800767F4`, which battle init `FUN_800513F0` spawns; it always ends by running the maintenance pass `FUN_8004CE2C` above. Arms one `FUN_8003EAE4` seek per action (`CdlSetloc` + `CdlSeekL`, no read), latched at `_DAT_8007BDB0`; the line itself is played later by `FUN_8003D53C` - [details ↓](#8004da00). Docs previously named this body `FUN_8004DA08`, which is its third instruction. `see ghidra/scripts/funcs/8004da00.txt`. |
| `8004C140` | **Arts-voice cue selector.** `(char_id, action_constant, flag)`. Fires the **shout** via `FUN_8003D53C((char_id-1)*2+1, channel, dur)` - slot 1/3/5 = `XA2`/`XA4`/`XA6.XA`. Draws a channel from a per-action-constant pool (range table `0x800781A4`, tables + `dur` at `0x80077A8C`), re-rolled while it equals the last pick `gp+0xA4A` = `0x8007BD62` (`0x8004C3F8`) - **one byte party-wide**, so a one-entry pool holding the last pick would spin; the pick is stored, then forced to channel `0xC` when formation id `gp+0x9F4` is `0x4F` (`0x8004C400..0x8004C414`). Called from `FUN_8004AD80`; capture-verified. Parser `legaia_art::arts_voice`. `8004c140.txt`. |
| `801F3990` | **Cast audio-cue dispatcher** (PROT 0898 file `0x25178`): one `jal` disc-wide, at `0x801E3E04`, inside action-SM table slot `0x3D` - the Spirit / Item wait state, entered from `0x3C`'s `sb v0, 7(v1)` at `0x801E3B60`, which is unconditional because the arm's one branch (`sltiu v0, v0, 3` at `0x801E3B28`) rejoins above it. So an **item** use is the only door ([details](../../subsystems/battle-action-helpers.md#the-one-caller-is-state-0x3d-and-it-is-an-item--spirit-state)). Reads `ctx[+0x13]` and `0x8007BD10`, dispatches on `actor[+0x1E8]`, plays the cues via `FUN_8004FCC8` (enemy `0x20C..0x20E`, player `char_kind*0x10 + 0xF8..0xFC`; port `legaia_engine_battle_vm::battle_cast_cue::cast_audio_cue`). Not a move-power consumer ([`move-power.md`](../../formats/move-power.md)). |

### Staged overlay loads

The load that a battle or minigame exit steps through a frame at a time.

| Address | Role |
|---|---|
| `80025358` | **Gated sub-overlay load sequencer** (`(void) -> u32`). Runs only while `_DAT_8007BC20 == 0`. Advances a 3-state counter `DAT_8007B6C8`: state 0 waits on the loader-ready poll `FUN_8003DE7C(1)`, then issues `overlay_loader_b(0x53, 0)` (`FUN_8003EC70`, extraction PROT 978 - the `"FIELD BACK READ"` / `"efect init"` slot-B blob) and bumps the counter; state 1 waits again and bumps; state 2 calls the loaded overlay's tick `func_0x801F6B24`. Returns `1` while still loading. Invoked from the battle-end reward routine `FUN_8004E568` to stage and then tick a sub-overlay. Three callers (`0x8004E65C`, `0x8004F82C`, `0x80056428`); stages the dome stills PROT 1221 / 1222 via 0978's `FUN_801F6B24`; armed by `ctx[+0xC] = 2` (`0x8004E6E4`), gated on `ctx[+0x7] == 0x67`. |
| `801F6B24` | **Slot-B "FIELD BACK READ" staged-loader tick** (PROT 0978 at the slot-B link base `0x801F69D8`, entry = file `+0x14C`; called by `FUN_80025358` state 2). Defining row: [`minigames-debug.md`](minigames-debug.md#field-back-read-overlay-prot-0978). Its retail branch resolves PROT index `0x4C7 + sel` via `FUN_8003E8A8` - the dome stills 1221 / 1222 - with the variant selected by a party-state compare (`u16 0x8008480E < u16 0x80084824 >> 1`). |

### Ra-Seru capture overlay

All 78 functions dumped as `overlay_magic_capture_<addr>.txt`. Loaded during the
Ra-Seru capture mechanic (Gimard and other Ra-Serus); captured from a save state
taken during the capture animation. Shares actor struct layout
with the regular battle overlay (`_DAT_8007BD24` context pointer, `+0x1DE`
sub-state, `+0x07` action-type).

**There is no separate capture overlay image.** The capture overlay is the
battle-action overlay 0898, so a `overlay_magic_capture_<addr>` dump and the
`overlay_battle_action_<addr>` / `overlay_0898_<addr>` dumps of the same VA are
**byte-identical** - including `FUN_801E295C`, whose 4099 instructions match
exactly. The rows below therefore name the *capture-mode behaviour* of routines
documented above, not second copies at one address; a filename prefix names the
image a dump was taken from, never a second routine
([`dump-corpus-integrity.md`](../../tooling/dump-corpus-integrity.md)).

| Address | Capture-mode role of the routine documented above |
|---|---|
| `801D0748` | The round driver in capture mode. Same body, same `ctx+6` sub-states `0x1E`/`0x32`/`0x6E`/`0xFE` updating camera yaw - and the same single caller `0x80047014`, which is why a dome capture and a field-encounter capture are the same routine. |
| `801D388C` | The presentation-step driver, unchanged ([`minigame-muscle-dome.md`](../../subsystems/minigame-muscle-dome.md#presentation-script-fun_801d388c)). |
| `801D5854` | The per-pose camera/presentation driver, unchanged. |
| `801D8DE8` | The HUD element renderer, unchanged - 757 instructions, the 80-entry jump table at `0x801CEB68`. |
| `801E295C` | The battle action state machine reached with `_DAT_8007BD24[7]` holding the capture-specific action types `0xB`/`0xC`; the arms are cases of the one 4099-instruction body, not a capture build of it. |
| `801EC3E4` | The arms execution / melee damage kernel, which is where retail decides a Seru capture (the killing-blow absorb): it passes the monster record's Seru id `record[+0x3E]` to the already-learned check `FUN_801E91E8` at `0x801EE2C0`. Same 2502-instruction body as `overlay_battle_action_801ec3e4.txt`. See [`battle.md` § the retail capture roll](../../subsystems/battle.md#the-retail-capture-roll-fun_801ec3e4). |
| `801E9FD4` | The monster-AI action picker documented above, unchanged - its escape leg calls `FUN_801EC0DC` at `0x801EA980`. Byte-identical to `overlay_battle_action_801e9fd4.txt`, 2114 instructions each. |

## Slot-B summon / cast modules (PROT 0903..0966)

The per-spell code overlays paged into the slot-B buffer at base `0x801F69D8`
([`cast-module.md`](../../subsystems/cast-module.md)). Nothing inside a module
names its own entry points - both live in **PROT 0898**, so the two rows below
are the way into the whole band. Dumps are one Ghidra program per PROT entry
(`overlay_<label>_<entry>_<addr>.txt`), taken with
`ghidra/scripts/dump/dump_static_overlay.py`.

| Address | Role |
|---|---|
| `801F1ED4` | **Cast-tick dispatcher** (0898, file `+0x236BC`, 652 B). `()`. Loads the caster from `0x801C9370` at `ctx[+0x13]`, reads `actor[+0x1DF]`, and - when `id - 0x81 < 0x20` - jumps through the 32-slot table at `0x801CF4EC`. Every arm is a **hard-coded `jal` into the resident module** plus `s0 = v0`; id `0x98` has none (its slot points at the epilogue). The epilogue `0x801F2128` calls `FUN_801F2410` on `ctx[+0x27A] != 0`, then returns `s0`. Called by the battle SM `FUN_801E295C` from three `jal` sites **in that routine's own bytes** (each the word `0x0C07C7B5`): `0x801E4B1C` (cast start; zeroes `ctx+0x278`/`+0x279`, seeds the countdown `s7[+2] = 0x78`), `0x801E4C7C` (per-frame; expiry forces phase `0x36`), `0x801E4CA8` (advance on return `0`). Image `overlay_battle_action_0898`. |
| `801F2410` | **Cast colour-wash emitter** (0898). Mode `ctx[+0x27D]`: `0` draws screen-wide `POLY_G4` bands of height `ctx[+0x27C]` shading colour A `ctx[+0x27E..]` to B `ctx[+0x281..]`, scaled by alpha `ctx[+0x27A]`; `1` / `2` draw a textured backdrop of one-line `POLY_FT4` strips (page `0xA8`, CLUT `0x7A00`, sine-wobbled). Both link at the farthest OT bucket. Called only from the two cast dispatchers' epilogues (`jal` at `0x801F2144` in `FUN_801F1ED4`, `0x801F23F4` in `FUN_801F2160`), gated on the alpha; not a Muscle Dome routine. Ported as `legaia_render_kernels::cast_colour_wash` (`band_prims`, `scanline_prims`) ([`cast-module.md`](../../subsystems/cast-module/port-presentation.md)). |
| `801F2E10` | **Oriented-quad beam emitter** (0898). No reference of any form in SCUS or any slot-A overlay; its only callers are 11 `jal` sites in slot-B module PROT 0909 (`FUN_801F7948`), pacing widening beam pairs on `_DAT_8007BD1C`. |
| `801EFBFC` | **Displayed-arts roster insert** (0898). `(fighter, cmd)`: sorted insert of `cmd` into record `+0x186..` with the count at `+0x185`; returns 1 if already present. A second writer of the `displayed_skill_*` fields `save-record.md` documents. |
| `0x801F6734` (data) | **Module move-VM entry table** (0898, file `+0x27F1C`): 64 words, one routine VA per module, bounded by byte tables below and ASCII above. Row `i` = extraction PROT `903 + i`. The SM copies a row into `gp[+0x714]` (`0x8007BA2C`) at `0x801E44C8` (capture class, row `sub_id + 0x20`) and `0x801E4630` (row `move_id - 0x81`); **move-VM opcode `0x20`** then calls it (`lw v0, 0x714(gp); jalr v0` at SCUS `0x80023764`) with `a0` = actor and `a1`/`a2` = the move instruction's two halfwords. Corrects the older "per-summon effect-data pointer" reading of `0x8007BA2C` - it is a code pointer. |
| `0x801CF4EC` (data) | **Cast-tick arm table** (0898): 32 words, the jump targets of `FUN_801F1ED4`'s switch, one per action id `0x81..0xA0` = PROT 0903..0934. |
| Trampolines (21) | A capture-class module's `Tick` column below is usually a **trampoline**, not the choreography: it re-reads `caster[+0x1DF]` and picks a body. The band holds **21** of them carrying **48** `(action id -> body)` arms over **32** distinct bodies - the six-trampoline figure this row used to give was the subset then ported. A body VA is **not** a key: `0x801F69D8` is a tick body in six different modules, so the port seams on the pair `(entry, body)`. Map in [`cast-module.md`](../../subsystems/cast-module.md#the-trampolines-are-their-own-port-and-one-cell-holds-six-spells). |
| `801F2160` | **Capture-class cast-tick dispatcher** (0898, file `+0x23948`; `0x801F2160..0x801F2410`, 688 B with arms + epilogue). `()`. Same caster derivation as `FUN_801F1ED4`, but the key is different: it reads `caster[+0x1DF]`, indexes the static spell table `0x800754C8` at `id * 12`, takes the record's `+1` **capture-class sub-id**, bounds it `sltiu v0, sub_id, 0x20` and jumps through the 32-slot table at `0x801CF56C`. Arms are hard-coded `jal`s plus `s0 = v0`; the epilogue `0x801F23D8` mirrors `FUN_801F1ED4`'s own at `0x801F2128`. Called from **one** SM `jal` site, `0x801E50C8`. This is how the capture-class band's tick is entered - the question [`cast-module.md`](../../subsystems/cast-module.md#the-entry-tables-and-where-the-addresses-live) recorded as open. |
| `801F726C` / `801F69EC` (938), `801F6A20` / `801F77E8` (951), `801F7118` (952), `801F69D8` (965) | The six **damaging** trampoline-reached tick bodies: Chaos Breath, Mystic Circle, Chaos Flare, Scythe Wind, Bloody Horns, Doomsday. Three of them sweep the whole actor row with the kill-capable clamp shape, which is why "whole row implies a never-kill clamp" is false. Sizes, phase bounds and damage sites: [`cast-module.md`](../../subsystems/cast-module/routine-catalogue.md#the-twelve-bodies-the-trampoline-map-names). |
| `801F8F0C` / `801F86A4` / `801F7FA4` / `801F767C` / `801F7158` / `801F6A28` (all PROT 0955) | The six **non-damaging** bodies of the six-spell cell: White Shield (defence x3/2), Kiss of Death (a coin flip, the `0x400` status mark at `0x801F8CFC`, and a literal 1 HP), Melt Spray (a five-stat `-10%` floored at `1`), Terror Scream (a turn thief), Power Charge (ATK `+= x >> 2`, capped 999 at `0x801F74D4`), Void Accessories (strips one of the three Goods slots and refunds it). All twelve are ported as `legaia_engine_cast::cast_module_ticks`. |
| `801F69D8` (903, 904, 905, 908, 911, 912), `801F69F4` (906, 909), `801F69E8` (907), `801F69EC` (910), `801F69F0` (913) | The eleven **player Seru-magic tick bodies**, action ids `0x81..0x8B`, each reached from its own `0x801CF4EC` arm through a 16-byte stub at `0x801F1F3C + i * 0x10`. Five VAs cover eleven routines, so the pair `(entry, VA)` is the key. Ports: `legaia_engine_cast::seru_magic_ticks` (plus 0910's applier `801F81DC`); gates and camera arms are each module's director ([directors](../../subsystems/cast-module/camera.md#summon-band-camera)). Per-body detail [below](#the-eleven-player-seru-tick-bodies); columns and the re-measured phase census in [`cast-module.md`](../../subsystems/cast-module/routine-catalogue.md#the-player-seru-bands-tick-bodies-are-code-not-data). |
| `801F7240` / `801F78B8` (940), `801F730C` / `801F6A04` (941), `801F6EF4` / `801F6A04` (943), `801F6A04` / `801F7470` (944), `801F79F8` / `801F6A24` (950), `801F7298` (956), `801F7AE4` / `801F74A0` / `801F6D54` (962) | The **fourteen trampoline-reached arms** of PROT 0940..0962 - the band's other tick bodies, 1264..4052 B each. `801F6A04` alone is an arm in three images at three sizes. Port `legaia_engine_cast::cast_arm_ticks`, keyed on `(entry, body)`. Two of them are the band's odd ones out: PROT 0940's `0x50` / `0xAE` body allocates a battle seat, and PROT 0941's `0x51` Steal reaches no damage wrapper at all. Detail [below](#the-fourteen-trampoline-reached-arms). |
| `801F7D34` | **Power-up tick** - PROT **0942** (`cast_power_up`), *not* 0943: an 876-byte four-arm tick for action `0x52` that writes the caster's `+0x156` AGL base as `record[+0x0E] * 3/2` and stores no `+0x154`, so the buff lands the following round. The dump named `overlay_cast_curse_0943_801f7d34` is mis-attributed - a [dump filename is not evidence](../../tooling/dump-corpus-integrity.md) of which image a routine belongs to. |
| `801F88EC` | **Element-change tick** - PROT 0964, action `0xAF` (and the range `0xB0..=0xB2` on its second arm, bounded by `slti 0xaf` / `slti 0xb3`). Redraws `rand() % 3` until it differs from the cycling counter `0x801C8FE4`, then writes the enemy record's `+0x1D` element from the in-image table `0x801F9B70`; the `+0x1C` ME group is **not** from that table but the accepted roll plus `0x13` (`addiu` at `0x801F8AAC`, `sb` at `0x801F8AB4`). The only routine on the disc that mutates a live enemy record's element. |
| `801F69F4` | **Boss stage-module tick entry** (PROT 0968, the evolved-Cort stage). 7-word jump table at `0x801F69D8` on `ctx[+0x289]`; re-seeds `ctx[+0x6D6] = 0x100` per tick; called from the `jal` at SCUS `0x80056498`, inside `FUN_80056208`. Host (VA-aliasing): five other `jal` sites reach this VA in other images - see [details below](#801f69f4-hosts). Phase 0 waits on camera word `0x800840BC` passing `0xC00`; a later arm spawns its own centred banner via `FUN_8003541C` (`0x801F7098`); the hand-back block clears the stage id `0x8007B64A` (`0x801F7120`) and writes flow `0x0B` at `0x801F713C` after the countdown on `0x801F73F8`. The module walks all seven phases itself (the side-band's `0x289` writes belong to its stage-1 arm). Port: `engine-battle::battle_stage_module::arrival_tick`. |
| `801F69D8` (PROT 0969) | **Form-transition stage-module tick** - 0968's sibling, the module the stage id `3` pages in. No head table: the image opens on its own prologue and branches four ways on `ctx[+0x289]`. Phase 0 raises cue `0x20B`, forces flow byte `ctx[+0x07] = 0xFC` and writes the first monster seat's HP `+0x14C = 1`; phases 1-2 alternate camera word `0x800840BC` between `0x780` and `0x800` every other frame and then blank the four leading actor slots; phase 3 calls `FUN_8003ED04(0)`. Whole body is one function, `0x801F69D8..0x801F7024`. Ported as `engine-battle::battle_stage_module::form_transition_tick`. VA-aliased: the same VA is PROT 0901's terrain dispatcher. [phase walk](../../subsystems/battle.md#what-the-two-boss-stage-modules-do-overlays-968--969). |
| `0x801CF56C` (data) | **Capture-class arm table** (0898): 32 words, the jump targets of `FUN_801F2160`'s switch, arm `i` = PROT `935 + i`. Every arm lands on a function head recovered from that module's own bytes. |

Per module: the tick, the stager, and what the image's own bytes say about it.
The tick comes from `0x801CF4EC` for PROT 0903..0934 and from `0x801CF56C` for
0935..0966, and in the capture-class band the arm usually lands on a small
**trampoline** that picks a body by `caster[+0x1DF]`, not on the body itself -
so a "tick" of 88..204 B is a selector, and the bodies it calls are the big
routines. A size is the **frame-matched body**: a function runs from its
`addiu sp, sp, -F` prologue to the first `jr ra` whose delay slot (or, in a few
images, the word just before it) restores the same `F`. All 31 `0x801CF4EC`
arms, all 32 `0x801CF56C` arms and all 64 `0x801F6734` rows land on a function
head recovered that way from the module's own bytes and from no other extracted
image - that is the identity test for the whole band. An arm count is the
module's own `sltiu` bound, read out of the routine, not the head table's
length. Action id `0x98` (PROT 0926) is the one id with no tick arm: its
`0x801CF4EC` slot points straight at the dispatcher epilogue.

All 64 entries carry a [`static-overlays.toml`](../../../crates/asset/data/static-overlays.toml)
row, an extracted image and a dump. Three of them (0915 / 0926 / 0935) went
without a dump for longer than the rest, and the cause was neither the bytes nor
the map: their images had never been imported into the Ghidra project, because
the band was imported before those three map rows existed
([`cast-module.md`](../../subsystems/cast-module/anatomy.md#the-three-entries-that-nearly-lost-their-base-row)).
Frame matching partitions them exactly like the other 61.
Their entry VAs were known either way: those come from PROT 0898, not from the
image. The portability verdict for each address the port catalog still lists in
this band is on
[`cast-module.md`](../../subsystems/cast-module/routine-catalogue.md#the-band-as-a-port-worklist).

| PROT | Tick | Stager | Notes |
|---|---|---|---|
| 903 | `801F69D8` (3396 B) | `801F771C` (8 B) | Action id `0x81` (Gimard). 1 framed function. Spawns: `FUN_80021B04` x7. Stager row is a bare `jr ra; nop` stub. Tick also drives the pose camera `FUN_801D5854`. |
| 904 | `801F69D8` (6020 B) | `801F8EAC` (56 B) | Action id `0x82` (Theeder). 7 framed functions. Spawns: `FUN_80021B04` x4. 6 internal `jal`. |
| 905 | `801F69D8` (5792 B) | `801F8078` (364 B) | Action id `0x83` (Vera). 2 framed functions. Spawns: `FUN_80021B04` x22. Stager port `cast_module_ticks::vera_stager_spawns`. |
| 906 | `801F69F4` (3404 B) | `801F7740` (676 B, 7 arms) | Action id `0x84` (Gizam). 3 framed functions. Head table (7 words) is the stager's, run off its parts' op `0x20` (spawn arms 3..6: `gizam_stager_spawns`). Spawns: `FUN_80021B04` x7. Arm 12 tints the row blue (`+0x21C = 4`), arm 13's hits restamp it (`gizam_tick`). |
| 907 | `801F69E8` (5568 B) | `801F7FA8` (552 B) | Action id `0x85` (Nighto). 2 framed functions. Spawns: `FUN_80021B04` x7. Head ASCII `Hell's Music`. Tick leans on `FUN_80019B28` (x13) rather than a spawn wrapper. Stager reached only through its parts' op `0x20`; ported as `nighto_stager_spawns`. |
| 908 | `801F69D8` (6456 B) | `801F8310` (532 B) | Action id `0x86` (Zenoir). 3 framed functions. Spawns: `FUN_80021B04` x21. Stager reached only through its parts' op `0x20`; ported as `zenoir_stager_spawns`. |
| 909 | `801F69F4` (3924 B) | `801F7AF4` (468 B, 7 arms) | Action id `0x87` (Viguro). 5 framed functions. Head table (7 words) is the stager's, reached only through its parts' move-VM op `0x20`; arms `0` / `1` step the tick's rendezvous phases 3 / 8. Spawns: `FUN_80021B04` x7. |
| 910 | `801F69EC` (4652 B) | `801F89D4` (172 B, 5 arms) | Action id `0x88` (Swordie). 6 framed functions. Head table (5 words) is the stager's. Spawns: `FUN_80021B04` x9. 9 internal `jal`. Stager port `cast_module_ticks::swordie_stager_spawns`. |
| 911 | `801F69D8` (5648 B) | `801F7FE8` (100 B) | Action id `0x89` (Orb). 3 framed functions. Spawns: `FUN_80021B04` x4, `FUN_80050ED4` x12. Stager port `cast_module_ticks::orb_stager_spawns`; star swarm, pool flushes and the arm-9 panel raise `World::orb_arm_writes`. |
| 912 | `801F69D8` (6532 B) | `801F835C` (464 B) | Action id `0x8A` (Freed). 3 framed functions. Spawns: `FUN_80021B04` x42, seated on the body's passes (`cast_module_camera::freed_arm_spawns`); the stager runs off its parts' op `0x20` (`freed_stager_spawns`). |
| 913 | `801F69F0` (7260 B) | `801F864C` (324 B, 6 arms) | Action id `0x8B` (Nova). 2 framed functions. Head table (6 words) is the stager's. Spawns: `FUN_80021B04` x26. Stager port `cast_module_ticks::nova_stager_spawns`. |
| 914 | `801F69F0` (4240 B) | `801F7A80` (296 B, 6 arms) | Action id `0x8C` (Gola Gola). 2 framed functions. Head table (6 words) is the stager's. Spawns: `FUN_80021B04` x4. Stager port `cast_module_ticks::gola_gola_stager_spawns`. |
| 915 | `801F69D8` (5468 B) | `801F7F34` (100 B) | Action id `0x8D` (Mushura). 2 framed functions. Spawns: `FUN_80021B04` x5. Stager port `cast_module_ticks::mushura_stager_spawns`. |
| 916 | `801F69F8` (7936 B) | `801F88F8` (580 B, 8 arms) | Action id `0x8E` (Aluru). 2 framed functions. Head table (8 words) is the stager's. Spawns: `FUN_80021B04` x15. |
| 917 | `801F6A30` (6312 B) | `801F82D8` (736 B, 5 arms) | Action id `0x8F` (Barra). 3 framed functions. Head (22 words) holds three tables, all the stager's (5, 8 and 8 arms). Spawns: `FUN_80021B04` x19. Stager port `cast_module_ticks::barra_stager_spawns`. |
| 918 | `801F6C70` (7744 B) | `801F8AB0` (216 B) | Action id `0x90` (Kemaro). 3 framed functions. Spawns: `FUN_80021B04` x20. Head table (166 words) is the tick's, formed at `801F8460`. Its tick entry `801F6C70` is 664 bytes past the base - the widest head gap in the band, and the VA the battle-tutorial overlay (0967) aliases. Director: `cast_module_camera::kemaro_direct` ([directors](../../subsystems/cast-module/notes-summon-holds.md#prot-0918-0922-and-0927-directors)). Stager port `cast_module_ticks::kemaro_stager_spawns`. |
| 919 | `801F69D8` (7072 B) | `801F8578` (244 B) | Action id `0x91` (Spoon). 2 framed functions. Spawns: `FUN_80021B04` x26. Arm holds: `cast_module_camera::summon_holds` ([countdown holds](../../subsystems/cast-module/notes-summon-holds.md#summon-countdown-holds)). |
| 920 | `801F69D8` (4528 B) | `801F81E8` (8 B) | Action id `0x92` (Slippery). 3 framed functions. Spawns: `FUN_80021B04` x8. Stager row is a bare `jr ra; nop` stub. |
| 921 | `801F6A08` (5636 B, 12 arms) | `801F800C` (276 B) | Action id `0x93` (Iota). 2 framed functions. Head table (12 words) is the tick's. Spawns: `FUN_80021B04` x32. Stager port `cast_module_ticks::iota_stager_spawns`. |
| 922 | `801F6A3C` (9896 B, 25 arms) | `801F90E4` (32 B) | Action id `0x94` (Puera). 2 framed functions. Head table (25 words) is the tick's. Spawns: `FUN_80021B04` x36. Director: `cast_module_camera::puera_direct` ([directors](../../subsystems/cast-module/notes-summon-holds.md#prot-0918-0922-and-0927-directors)). |
| 923 | `801F69D8` (8632 B) | `801F8B90` (292 B) | Action id `0x95` (Gilium). 2 framed functions. Spawns: `FUN_80021B04` x67. |
| 924 | `801F6A18` (3592 B) | `801F7820` (92 B) | Action id `0x96` (Lippian). 2 framed functions. Spawns: `FUN_80050ED4` x10. Head ASCII `Ultimate Rave`. Arm holds: `cast_module_camera::summon_holds` ([countdown holds](../../subsystems/cast-module/notes-summon-holds.md#summon-countdown-holds)). Stager port `cast_module_ticks::ultimate_rave_stager_spawns`. |
| 925 | `801F6A00` (4328 B, 10 arms) | `801F7AE8` (596 B) | Action id `0x97` (Spikefish). 2 framed functions. Head table (10 words) is the tick's. Spawns: `FUN_80050ED4` x10. Arm holds: `cast_module_camera::summon_holds` ([countdown holds](../../subsystems/cast-module/notes-summon-holds.md#summon-countdown-holds)). Stager port `cast_module_ticks::spikefish_stager_spawns`. |
| 926 | - | `801F69D8` (8 B) | Action id `0x98` ((no record)). 1 framed function. Stager row is a bare `jr ra; nop` stub. |
| 927 | `801F6A84` (6948 B) | `801F85A8` (992 B, 9 arms) | Action id `0x99` (Evil Seru Magic). 2 framed functions. Spawns: `FUN_80021B04` x2, `FUN_80050ED4` x44. Head ASCII `Dark Eclipse`. Director: `cast_module_camera::juggernaut_direct` ([directors](../../subsystems/cast-module/notes-summon-holds.md#prot-0918-0922-and-0927-directors)). Stager port `cast_module_ticks::juggernaut_stager_spawns`. |
| 928 | `801F69F4` (9332 B) | `801F8E68` (928 B, 7 arms) | Action id `0x9A` (Palma). 2 framed functions. Head table (7 words) is the stager's. Spawns: `FUN_80021B04` x40. Stager port `cast_module_ticks::palma_stager_spawns`. |
| 929 | `801F69FC` (8756 B) | `801F8C30` (1140 B, 9 arms) | Action id `0x9B` (Mule). 2 framed functions. Head table (9 words) is the stager's. Spawns: `FUN_80021B04` x27. Stager port `cast_module_ticks::mule_stager_spawns`. Arm 3 spawns two additive screen fades (black to white, then back) on the stager-fade seat. |
| 930 | `801F6A74` (5168 B, 31 arms) | `801F7EA4` (1752 B, 7 arms) | Action id `0x9C` (Horn). 2 framed functions. Head (39 words) holds the tick's 31-word table, then the stager's 7-word one at `801F6A58`. Spawns: `FUN_80021B04` x1, `FUN_80050ED4` x43. Stager port `cast_module_ticks::horn_stager_spawns`. Arm 0 seats a volley of camera-locked sparkle triples on every call; the module's arm 2 waits on the side-band applier stage `ctx[+0x276]`. |
| 931 | `801F6A58` (8324 B, 32 arms) | `801F8ADC` (140 B) | Action id `0x9D` (Jedo). 2 framed functions. Head table (32 words) is the tick's. Spawns: `FUN_80021B04` x1, `FUN_80050ED4` x33. Stager port `cast_module_ticks::jedo_stager_spawns`. |
| 932 | `801F6A34` (6768 B, 23 arms) | `801F84A4` (56 B) | Action id `0x9E` (Meta). 2 framed functions. Head table (23 words) is the tick's. Spawns: `FUN_80021B04` x7, `FUN_80050ED4` x20. Stager port `cast_module_ticks::meta_stager_spawns`. |
| 933 | `801F6A30` (7448 B, 22 arms) | `801F8748` (212 B) | Action id `0x9F` (Terra). 2 framed functions. Head table (22 words) is the tick's. Spawns: `FUN_80021B04` x13, `FUN_80050ED4` x17. Stager port `cast_module_ticks::terra_stager_spawns`. |
| 934 | `801F6A40` (10348 B, 26 arms) | `801F92AC` (2396 B) | Action id `0xA0` (Ozma). 2 framed functions. Head table (26 words) is the tick's. Spawns: `FUN_80021B04` x9, `FUN_80050ED4` x33. The stager's `a2` records resolve into the image's own data tail `0x801F9C08..0x801FA9D8`. Stager port `cast_module_ticks::ozma_stager_spawns`. |
| 935 | `801F69D8` (5656 B) | `801F7FF0` (56 B) | Capture sub-id `0x00`: 0x4A Earthquake. 2 framed functions. Spawns: `FUN_80021B04` x14. |
| 936 | `801F69D8` (4600 B) | `801F7BD0` (252 B) | Capture sub-id `0x01`: 0x4B Hyper Crush. 2 framed functions. Spawns: `FUN_80021B04` x15. |
| 937 | `801F69D8` (3704 B) | `801F7850` (396 B) | Capture sub-id `0x02`: 0x4C Hyper Lightning. 2 framed functions. Spawns: `FUN_80021B04` x21. |
| 938 | `801F7A40` (120 B) | `801F7AB8` (272 B) | Capture sub-id `0x03`: 0x4E Chaos Breath; 0xB7 Mystic Circle. 4 framed functions. Spawns: `FUN_80021B04` x4, `FUN_80050ED4` x9. 2 internal `jal`. Stager port `cast_module_ticks::chaos_breath_cell_stager_spawns`. |
| 939 | `801F69D8` (2780 B) | `801F74B4` (8 B) | Capture sub-id `0x04`: 0x4F Spore Gas. 1 framed function. Spawns: `FUN_80021B04` x10. Stager row is a bare `jr ra; nop` stub. |
| 940 | `801F8228` (164 B) | `801F82CC` (8 B) | Capture sub-id `0x05`: 0x3C Glare; 0x50 Divide; 0xAC Mystic Shield; 0xAE Clone. 4 framed functions. Spawns: `FUN_80021B04` x2, `FUN_80050ED4` x9. 3 internal `jal`. Stager row is a bare `jr ra; nop` stub. |
| 941 | `801F7D38` (120 B) | `801F7DB0` (192 B, 5 arms) | Capture sub-id `0x06`: 0x51 Steal; 0xB9 Stone Circle. 4 framed functions. Head (11 words) holds the `0xB9` body's 5-word table (`801F6A04`), then the stager's 5-word one at `801F69F0`. Spawns: `FUN_80050ED4` x11. 2 internal `jal`. |
| 942 | `801F80A0` (120 B) | `801F8118` (160 B) | Capture sub-id `0x07`: 0x52 Power Up; 0xAA Dark Typhoon. 4 framed functions. Spawns: `FUN_80021B04` x5, `FUN_80050ED4` x13. 2 internal `jal`. |
| 943 | `801F7624` (120 B) | `801F769C` (212 B) | Capture sub-id `0x08`: 0x40 Curse; 0xB5 Lapis Wave. 7 framed functions. Spawns: `FUN_80021B04` x5, `FUN_80050ED4` x7. 4 internal `jal`. |
| 944 | `801F7EBC` (112 B) | `801F7F2C` (164 B) | Capture sub-id `0x09`: 0x37 Guilty Cross; 0x53 Curse All. 4 framed functions. Spawns: `FUN_80021B04` x3, `FUN_80050ED4` x10. 2 internal `jal`. Stager port `cast_module_ticks::guilty_cross_cell_stager_spawns`. |
| 945 | `801F76F4` (120 B) | `801F776C` (164 B) | Capture sub-id `0x0A`: 0x54 Water Column; 0xBA Jugger Power. 6 framed functions. Spawns: `FUN_80021B04` x12, `FUN_80050ED4` x9. 4 internal `jal`. |
| 946 | `801F69FC` (3272 B) | `801F76C4` (520 B) | Capture sub-id `0x0B`: 0x55 Call Wave; 0x56 Big Wave. 2 framed functions. Spawns: `FUN_80021B04` x20. Stager port `cast_module_ticks::call_wave_stager_spawns`. |
| 947 | `801F69F0` (3848 B) | `801F78F8` (8 B) | Capture sub-id `0x0C`: 0x57 V-Windhash; 0xA7 Neo Windhash. 1 framed function. Spawns: `FUN_80021B04` x15. Stager row is a bare `jr ra; nop` stub. |
| 948 | `801F69F0` (2172 B) | `801F8504` (96 B) | Capture sub-id `0x0D`: 0x58 Cross Beam. 3 framed functions. Spawns: `FUN_80021B04` x8. 1 internal `jal`. |
| 949 | `801F6A10` (2988 B) | `801F75BC` (116 B, 8 arms) | Capture sub-id `0x0E`: 0x59 Water Crystals. 2 framed functions. Spawns: `FUN_80021B04` x30. |
| 950 | `801F8190` (120 B) | `801F8208` (56 B) | Capture sub-id `0x0F`: 0x5A Rolling Flare; 0xAB Shadow Break. 4 framed functions. Spawns: `FUN_80050ED4` x12. 2 internal `jal`. |
| 951 | `801F816C` (112 B) | `801F81DC` (272 B) | Capture sub-id `0x10`: 0x36 Chaos Flare; 0x5B Scythe Wind. 4 framed functions. Spawns: `FUN_80021B04` x4, `FUN_80050ED4` x16. 2 internal `jal`. Stager port `cast_module_ticks::enemy_cast_stager_spawns` (tagged by dump stem `overlay_cast_chaos_flare_0951_801f81dc`, since PROT 0910 holds a different routine at the same VA). |
| 952 | `801F7B28` (120 B) | `801F7BA0` (8 B) | Capture sub-id `0x11`: 0x5C Bloody Horns; 0xB8 Astral Slash. 4 framed functions. 4 internal `jal`. Stager row is a bare `jr ra; nop` stub. |
| 953 | `801F69FC` (3112 B) | `801F7624` (420 B) | Capture sub-id `0x12`: 0x5D Terio Punch; 0x5E Bull Charge. 3 framed functions. Spawns: `FUN_80021B04` x17. 2 internal `jal`. |
| 954 | `801F6A58` (7036 B) | `801F85D4` (8 B) | Capture sub-id `0x13`: 0x5F Fatal Decision. 1 framed function. Spawns: `FUN_80021B04` x5. Stager row is a bare `jr ra; nop` stub. |
| 955 | `801F92A4` (204 B) | `801F9370` (100 B) | Capture sub-id `0x14`: 0x60 White Shield; 0x6E Kiss of Death; 0x6F Melt Spray; 0x70 Terror Scream; 0x72 Power Charge; 0x73 Void Accessories. 8 framed functions. Spawns: `FUN_80021B04` x17. 6 internal `jal`. |
| 956 | `801F7E4C` (120 B) | `801F7EC4` (260 B) | Capture sub-id `0x15`: 0x71 Water Hazard; 0x75 Paralyzing Wave. 4 framed functions. Spawns: `FUN_80021B04` x7, `FUN_80050ED4` x12. 2 internal `jal`. |
| 957 | `801F9BA8` (120 B) | `801F99F4` (436 B, 5 arms) | Capture sub-id `0x16`: 0x76 Death Game; 0x77 Thunder Storm. 4 framed functions. Spawns: `FUN_80050ED4` x19. 2 internal `jal`. Head ASCII `Puera`; `Damage`; `Recover`. The tick column is the trampoline: it picks `801F798C` (8296 B) for `0x76` and `801F6A14` (3960 B) for `0x77`. It IS reached - by arm 22 of `0x801CF56C`, at 0x801F233C - correcting the earlier 'nothing in the corpus reaches it'. |
| 958 | `801F8E60` (88 B) | `801F8D30` (304 B) | Capture sub-id `0x17`: 0x79 Blazing Slash. 3 framed functions. Spawns: `FUN_80050ED4` x15. 1 internal `jal`. |
| 959 | `801F87F4` (88 B) | `801F8250` (1444 B, 6 arms) | Capture sub-id `0x18`: 0x7A Megaton Press. 3 framed functions. Head table (6 words) is the stager's. Spawns: `FUN_80050ED4` x41. 1 internal `jal`. |
| 960 | `801F8638` (120 B) | `801F86B0` (184 B) | Capture sub-id `0x19`: 0x7B Plasma Strike; 0xA6 Neo Star Slash. 4 framed functions. Spawns: `FUN_80050ED4` x24. 2 internal `jal`. |
| 961 | `801F7A54` (96 B) | `801F78A4` (432 B) | Capture sub-id `0x1A`: 0xA1 Dead End Crisis; 0xB4 Final Crisis. 5 framed functions. Spawns: `FUN_80050ED4` x23. 3 internal `jal`. Stager port `cast_module_ticks::dead_end_crisis_stager_spawns`. |
| 962 | `801F8080` (188 B) | `801F813C` (172 B) | Capture sub-id `0x1B`: 0xA2 Blade Breath; 0xA3 Thunder Needle; 0xA4 Gigaton Press; 0xA5 Ultra Charge. 6 framed functions. Spawns: `FUN_80050ED4` x21. 4 internal `jal`. Stager port `cast_module_ticks::blade_breath_cell_stager_spawns`. |
| 963 | `801F8438` (88 B) | `801F81A0` (664 B) | Capture sub-id `0x1C`: 0xB3 Genocidal Cannon. 3 framed functions. Spawns: `FUN_80021B04` x3, `FUN_80050ED4` x46. 1 internal `jal`. |
| 964 | `801F8E3C` (124 B) | `801F8BF8` (580 B) | Capture sub-id `0x1D`: 0xAF Element Change; 0xB0 Rogue Wind; 0xB1 Rogue Thunder; 0xB2 Rogue Flame. 5 framed functions. Spawns: `FUN_80021B04` x5, `FUN_80050ED4` x30. 4 internal `jal`. |
| 965 | `801F7B1C` (88 B) | `801F7B74` (184 B) | Capture sub-id `0x1E`: 0xB6 Doomsday. 4 framed functions. Spawns: `FUN_80021B04` x1, `FUN_80050ED4` x20. 1 internal `jal`. |
| 966 | `801F6A74` (8944 B) | `801F8D64` (1020 B, 9 arms) | Capture sub-id `0x1F`: 0xAD Evil Seru Magic. 2 framed functions. Spawns: `FUN_80021B04` x2, `FUN_80050ED4` x49. |

### The eleven player-Seru tick bodies

Real entries of their own images, named by PROT 0898's `0x801CF4EC` table -
not by anything inside the module. Each arm is a 16-byte stub at
`0x801F1F3C + i * 0x10` (`jal` the body; `nop`; `j 0x801F2128`; `move s0, v0`),
read out of PROT 0898's own bytes at base `0x801CE818`, so the pairing depends
on no dump. Extents are frame-matched in the **owning** image
(`disasm-overlay-fn.py <image> --base 0x801F69D8 --addr <va>`); "arms" is the
contiguous phase run the `beq`/`slti` chain or head table names, plus the
`0xFF` terminal.

| Body | PROT (id) | Extent | Arms | Damage |
|---|---|---|---|---|
| `801F69D8` | 903 `summon_gimard` (`0x81`) | 3396 B | `0..=12`, `0xFF` | `0x801F74AC`, baked `0x12` |
| `801F69D8` | 904 `summon_theeder` (`0x82`) | 6020 B | `0..=14`, `0xFF` | `0x801F7D38`, baked `0x11` in the `jal` delay slot |
| `801F69D8` | 905 `summon_stager_x83` (`0x83` Vera) | 5792 B | `0..=10`, `0xFF` | none - restores `level * 0x20 + 0xE0` and cures status |
| `801F69F4` | 906 `summon_gizam` (`0x84`) | 3404 B | `0..=4`, `6..=14`, `0xFF` | `0x801F7370`, baked `0x12` in a delay slot |
| `801F69E8` | 907 `summon_nighto` (`0x85`) | 5568 B | `0..=15`, `0xFF` | none - a kill / confuse fork |
| `801F69D8` | 908 `summon_zenoir` (`0x86`) | 6456 B | `0..=12`, `0xFF` | three sites, [below](#damage-sites-of-prot-0908) |
| `801F69F4` | 909 `summon_viguro` (`0x87`) | 3924 B | `0,1,2,4..7,9,0x0A..0x0E`, `0xFF` | `0x801F75F4`, baked `0x12`, monster-row sweep at phase `0x0D` |
| `801F69EC` | 910 `summon_swordie` (`0x88`) | 4652 B | `0..=0x0A`, `0xFF` | in its callee `801F81DC` only |
| `801F69D8` | 911 `summon_orb` (`0x89`) | 5648 B | `0..=5`, `9`, `0x0A`, `0xFF` | none - a party-row heal plus a cleanse |
| `801F69D8` | 912 `summon_freed` (`0x8A`) | 6532 B | `0..=0x13`, `0xFF` | `0x801F8024`, baked `0x10`, monster-row sweep at `0x11` |
| `801F69F0` | 913 `summon_nova` (`0x8B`) | 7260 B | `0..=0x14`, `0xFF` | `0x801F8444`, baked `0x12`, single victim |

PROT 0907, 0908 and 0909's arm gates (countdowns, the creature's clip,
reach and height, PROT 0909's op-`0x20` rendezvous) are ported as directors
beside the bodies, `cast_module_camera::{nighto,zenoir,viguro}_direct`; see
[`cast-module.md`](../../subsystems/cast-module/notes-seru-late.md#prot-0907-nighto).
PROT 0910..0913's camera arms, drifts and captions are body-paced directors,
`cast_module_camera::{swordie,orb,freed,nova}_direct`, which ride beside the
ported bodies without holding them; see
[`cast-module.md`](../../subsystems/cast-module/notes-directors.md#body-paced-directors).

PROT 0906's arm run has a hole at phase `5` that no arm names, and PROT 0911's
arm `5` writes phase `9` directly, so its arms `6..8` are unreachable. PROT
0913 is the largest of the eleven; the band as a whole tops out at PROT
0934's 10348-byte tick.

`801F81DC` (PROT 0910, 2040 B) is the module's per-slash **applier**, reached
by `jal` at `0x801F78E8` / `0x801F7928` / `0x801F7A08` and by nothing else. It
is where PROT 0910's damage is: `addiu a0, zero, 0x12` / `addiu a1, zero, 7` /
`jal 0x801DD0AC` at `0x801F8874`..`0x801F887C`, a cap chosen from the module's
own slash counter `0x801F8DAC` (`HP - 1` on slashes 1..3, live HP on slash 4),
then `+0x10` and `sh` to `+0x14C` at `0x801F8910`. Port
`seru_magic_ticks::swordie_slash`. Every call that leaves its slash travelling
seats the blade `0x801F8C7C` instead (`0x801F883C`;
`seru_magic_ticks::swordie_blade_pose`,
[cast-module](../../subsystems/cast-module/port-spawns.md#module-stagers-and-spawn-reports)). The same VA is PROT 0951's 272-byte spawn
stager - a different routine, not a copy: the two images' words there differ in
the first instruction, so `(entry, VA)` is the key here too.

<a id="prot-0908s-three-damage-sites"></a>

#### Damage sites of PROT 0908

`0x801F69D8` in PROT 0908 is the only routine in the band that scales the
wrapper's return before clamping it, and the only one that mixes two clamp
shapes inside one routine.

| Site | arm | baked `a0` | scale | clamp |
|---|---|---|---|---|
| `0x801F76CC` | 8 | `0x12` | `dmg / 4` | `sltu` against `HP - 1` - cannot kill |
| `0x801F7C14` | 11 | `0x10` | `dmg * 3 / 4` | `sltu` against live HP |
| `0x801F7DF8` | 11 | `0x12` | `dmg * 2 / 3` | `sltu` against live HP |

All three call `FUN_801DD0AC` with `a1 = 7`. The third sweeps
`actor_table[3 ..= 6]` skipping the primary victim. Clamp shapes:
[`cast-module.md`](../../subsystems/cast-module/damage.md#the-three-clamp-shapes).

<a id="prot-0909s-rendezvous-phases"></a>

#### Rendezvous phases of PROT 0909

PROT 0909's chain does not name phases `3` or `8`: both fall through to the
epilogue with the busy register still `1`, so the tick parks. What releases
them is the module's own move-VM stager `FUN_801F7AF4`, whose arms `0` and `1`
each carry `lbu v0,0x279(v1); addiu v0,v0,1; sb v0,0x279(v1)` (`0x801F7BC8`
and `0x801F7C54`). The choreography is a rendezvous between the per-frame tick
and the effect script, and it is the only place in the band where a stager arm
other than `0` advances the phase.

#### Delay-slot constants in this set

Two baked powers are set in a **branch delay slot**, so a backward scan from
the `jal` that stops at the preceding branch loses them: PROT 0904's `0x11` at
`0x801F7D2C` and PROT 0906's `0x12` at `0x801F7364`. PROT 0907's `0xFF` arm
has the same shape for a non-damage constant - the animation rate it writes is
the `li v0, 0x2` in the dispatch chain's delay slot at `0x801F6B44`, outside
the arm entirely.

### The fourteen trampoline-reached arms

Every address here is a real function head of the image it is listed under,
reached by that module's own trampoline. A body VA is not a key: `801F6A04` is
an arm in three of these images and frame-matches at three sizes, so each row
names its PROT entry and its action id, and the port
([`legaia_engine_cast::cast_arm_ticks`](../../../crates/engine-cast/src/cast_arm_ticks.rs))
keys on the pair.

| Address (entry / id) | Role |
|---|---|
| `801F7240` (940 / `0xAC`) | **Glare Divide, blind.** 8 arms, `sltiu 8`, table `0x801F69D8`. Arm 4 blanks the first monster seat's `+0x1EF..+0x1F3` reaction-clip run; arm 7 is terminal. No damage wrapper. The seat comes from `actor_table[3]` through a **reassigned** `s0` (`lui s0, 0x801d; addiu s0, s0, -0x6c90` at `0x801F7648`), not from `caster[+0x0C]`. |
| `801F78B8` (940 / `0x50`, `0xAE`) | **Divide.** Chain over `{0,1,2,3,0xFF}`. Arm 2 allocates the seat `3 + ctx[+1]`, bumps `ctx[+1]` and `ctx[+0x1A]`, and writes the clone's `+0x16C = 0`, `+0x1DE = 2`, `+0x1DF = 0x50`, `+0x1DD = 9`, `+0x172 = +0x14C = caster[+0x14C]`. On id `0xAE` only, `rand() & 1` pins one of the two halves to HP 1 / ATK 1 / no MP / AGL `0x20`. Details [below](#battle-seat-allocation-in-the-divide-arm). |
| `801F730C` (941 / `0x51`) | **Enemy Steal.** Chain over `{0,1,2,3,0xFF}`; **no** damage wrapper. Arm 1 resolves the theft: a party victim loses a bag slot through `FUN_80042310`, a monster victim is rolled against the static steal table `0x80077828`. Details [below](#damage-path-of-the-steal-arm). |
| `801F6A04` (941 / `0xB9`) | **Whole-row sweep**, 5 arms, table `0x801F69D8`. Arm 2 rolls baked `0xC0` through `FUN_801DD4B0` per hittable seat (`0x801F6FA0` / `0x801F6FAC`), clamps unsigned at `0x801F6FD8`, stages `+0x1DA = +0x1F1` with `+0x1DC += 1` and puts every seat on `+0x21D = 2`. |
| `801F6EF4` (943 / `0x40`) | **Curse, single target.** 5 arms, `sltiu 5`, table **`0x801F69F0`** (the module's other body uses `0x801F69D8`). Arm 3 applies the status: `victim[+0x16E] \|= 0x1000` at `0x801F7408`. No damage wrapper. |
| `801F6A04` (943 / `0xB5`) | **Field-wide MP drain.** 5 arms, table `0x801F69D8`. Arm 2 walks `0 .. ctx[+0]` with no liveness guard at all: `+0x178 = +0x150`, then `+0x150 = 0` (`0x801F6D08`) and `+0x152 = 0` (`0x801F6D1C`). |
| `801F6A04` (944 / `0x37`) | **Guilty Cross.** 6 arms, `sltiu 6`, table `0x801F69D8`. Arm 0 takes the roll (`li a0, 0x38e` at `0x801F6AD0`, `jal 0x801DD6B4` - the **bypass** wrapper) and latches it in the image at `0x801F8370`, then picks its sound cue by whether it kills. Arm 3 applies it: unsigned clamp, `+0x10`, `+0x1DC = 1`, `+0x1DA = +0x1F1`, `+0x21D = 2`. |
| `801F7470` (944 / `0x53`) | **Curse, scoped.** 5 arms, table `0x801F69F0`. Arm 3's `+0x16E \|= 0x1000` covers one seat, `0 .. ctx[+0]` or the monster row `3 .. 3 + ctx[+1]`, by the caster's `+0x1DD` (`< 7` / `== 8` / else). No damage wrapper. |
| `801F79F8` (950 / `0x5A`) | **Rolling Flare.** 5 arms, table **`0x801F6A10`**. Arm 3 rolls baked `0x100` through `FUN_801DD4B0` (`0x801F7F5C` / `0x801F7F80`); arm 4 is terminal and **waits on the victim's `+0x1D9`** - clip `8` when it died, `0` when it lived - before clearing `ctx[+0x0D]`. |
| `801F6A24` (950 / `0xAB`) | **Whole-row sweep**, the band's longest arm map: 14 arms, `sltiu 0xE`, table `0x801F69D8`. Arm 10 rolls baked `0x29A` (`0x801F7700` / `0x801F770C`) per hittable seat with `+0x21D = 4`; arm 13 restores `+0x21D = 8` on every seat. |
| `801F7298` (956 / `0x71`) | **Water Hazard**, the band's only two-wrapper arm. Chain over `{0,1,2,3,0xFF}`; arm 2 holds both sites, each baking `0xD0` into `FUN_801DD4B0` (`0x801F78C4` / `0x801F78D0` and `0x801F7A38` / `0x801F7A40`). Which row it sweeps is the caster's `+0x1DD`, and the monster leg skips the caster's own seat and picks `+0x1EF` over `+0x1F1` when the seat survives with `+0x1F2 == 0`. Either leg rolls `rand() & 7 == 0` per hit seat for `+0x16E \|= 1`. |
| `801F7AE4` (962 / `0xA2`) | **Blade Breath A.** Chain over `{0,1,2,3,4,0xFF}`. Windup clip `5`; arm 3 rolls baked `0x200` (`0x801F7F08` / `0x801F7F18`) and writes `victim[+0x21F] = 1`; arm 4 waits on the victim's `+0x1D9`. |
| `801F74A0` (962 / `0xA3`) | **Blade Breath B.** Same chain. Windup clip `6` at `+0x21D = 3`; baked `0x200` at `0x801F787C` / `0x801F788C`, `victim[+0x21F] = 2`; arm 4 waits on the **caster's** clip and bumps `caster[+0x1DC]`. |
| `801F6D54` (962 / `0xA4`) | **Blade Breath C.** Same chain. Windup clip `7` at `+0x21D = 4`; baked `0x200` at `0x801F72A0` / `0x801F72B4`; no `+0x21F` write; arm 4 waits on the victim's clip. |

Arm `0` of all three PROT 0962 bodies **stores** `ctx[+0x279] = 1` outright
rather than incrementing it, then advances again only once
`FUN_8004E2F0(ctx[+0x13], caster[+0x1DD])` reports the caster has arrived - so
the approach walk is a phase that re-enters itself.

<a id="the-divide-arm-allocates-a-battle-seat"></a>

#### Battle-seat allocation in the Divide arm

`0x801F78B8` is the only routine in PROT 0903..0966 that adds an actor. The
seat index is `ctx[+1]` read **before** the increment (`lbu v0, 1(v1);
andi s3, v0, 0xff; addiu v0, v0, 1; sb v0, 1(v1)` at `0x801F7E08`), and the
actor it writes is `actor_table[s3 + 3]`, i.e. the next free monster seat. The
clone inherits the caster's monster record (`0x801C9348[s3] =
0x801C9348[ctx[+0x13] - 3]`) and its display template's model word (the
`0x80076764` row's `+0x04`, `0x801F7E78..0x801F7E9C`). `FUN_80054CB0`
initialises the seat, and `FUN_80024C88` spawns its node on the module's
split point `0x801F865C`, not on the caster. The node's pair is then
`swl`/`swr`-copied into the clone's body pair `+0x3C..+0x43` and live pair
`+0x34..+0x3B`, and its angles into `+0x44..+0x4B`, the heading being the
caster's `+0x46`. Arm 2 moves that point a side step off the caster's seat
while shaking the caster the other way, so the two halves end up side by
side ([cast-module.md](../../subsystems/cast-module.md)). The clone's colour
word is stamped `0x3FCFF3FC` (`0x801F7F6C`).

The `0xAE` branch is gated on the caster's queued id, read back off the actor
table at `0x801F80EC` and compared with `li v0, 0xae`. It renames both halves
(`FUN_8003CA38` to find the name end, `FUN_8003CA78` to append the module's own
suffix) and then flips a coin: `jal 0x80056798` / `andi v0, v0, 1` at
`0x801F8134`..`0x801F813C` - the zero half weakens the **clone** at
`0x801F8148`..`0x801F8160`, the odd half weakens the **caster** at
`0x801F816C`..`0x801F819C`. Weakening is five halfwords either way: `+0x14C = 1`,
`+0x150 = 0`, `+0x158 = 1`, `+0x156 = 0x20`, `+0x154 = 0x20`. The "nine stores"
an earlier census reported are those two exclusive branches plus the `+0x16C`
clear at `0x801F8064`, not one pass of nine.

Arm 3 does not advance the phase; it stores `0xFF` into `ctx[+0x279]`
(`0x801F81EC`), and the `0xFF` arm restores the caster's `+0x1DD` from the
image word `0x801F8658` before clearing the busy register.

<a id="the-steal-arm-reaches-no-damage-wrapper"></a>

#### Damage path of the Steal arm

`0x801F730C`'s ten distinct `jal` targets are `0x80019B28`, `0x8003CA78`,
`0x8003CAC4`, `0x80042310`, `0x8004E2F0`, `0x8004FE5C`, `0x80050E2C`,
`0x80056798`, `0x801D5854` and `0x801D8DE8`. None of them is `FUN_801DD0AC`,
`FUN_801DD4B0` or `FUN_801DD6B4`.

What arm 1 does instead splits on the victim's seat. For a **party** seat
(`< 3`) it draws one `rand()` gate (`0x801F779C`; a zero takes nothing), then
rejection-samples the bag at `0x80085958`: `slot = rand() % 0x100`,
index `slot * 2`, accept when the id byte, the count byte and the item table's
record at `id * 0xC` are all non-zero, up to `0x400` draws; a second inner
redraw floors the slot against `*(0x8007B5EA)` while `DAT_8007BD10[1] == 4`
(`lbu v1, 1($s5)` at `0x801F77E8`, `$s5` formed at `0x801F77B0`) - battle seat 1
holding roster character 4, the split-bag condition. The
accepted id is stashed at `0x801C8FE0 + (caster_seat - 3) * 4`, spliced into a
message line, and removed from the bag with `FUN_80042310(id, 1)` - the
inventory consume-by-id helper
([`inventory.md`](../../subsystems/inventory.md)).

For a **monster** seat it rolls `rand() % 100` against
`0x80077828 + monster_id * 2`, the same `[chance, item]` pair
[`steal-table.md`](../../formats/steal-table.md) documents for the player-side
steal, and a hit also bumps a per-seat counter at
`0x801C8FE0 + (caster_seat + 5) * 4`. Either way the arm ends with
`ctx[+0x18] = 0x5B` and `FUN_801D8DE8(0x5B, 0)`, the message it displays.

## Boot / `init.pak` overlay (PROT 0895)

The publisher-logo + boot overlay, slot A at `0x801CE818`
([`boot.md`](../../subsystems/boot.md#boot-initpak-prot-0895)). Dumps are
`overlay_boot_init_pak_0895_<addr>.txt`.

| Address | Role |
|---|---|
| `801CE9C0` | **Mode-16 (READ INIT) body** (0895 file `+0x1A8`, 784 B). `()`. The whole of SCUS `FUN_8002612C` is a frame, `jal 0x801CE9C0` and an epilogue, so this is the mode's real handler. Writes the CLUT / pixel VRAM rects of the four `init.pak` TIMs and uploads each through `FUN_800198E0`, selects the 640x480 env (`FUN_8001DAF8(0x400)`), `ClearImage`s `(0, 0, 640, 500)`, spawns the two boot actors (`0x801D09AC` asset SM, `0x801D09C4` logo sequencer) and stores game mode `0x11`. It **draws no logo** - see [`boot.md`](../../subsystems/boot.md#the-vram-upload). |
| `801CECD0` | **Boot asset-load state machine** - the `+0x08` tick of the first boot actor `FUN_801CE9C0` spawns (the asset SM template). 21 arms (jump table `0x801CE890`) over CD reads, LZS and a `TIM_LIST` pack walk. [`boot.md`](../../subsystems/boot.md#the-loader-fun_801cecd0). |
| `801CEFD4` | **Publisher-logo sequencer** - the `+0x08` tick of the second boot actor `FUN_801CE9C0` spawns. 13 arms (jump table `0x801CE8E8`) playing SCEA, Contrail, PROKION (each through `FUN_801CFBB8` with a record from the six-entry sprite-descriptor table that routine indexes - [`boot.md`](../../subsystems/boot.md#the-per-logo-quads)), then the white flash, the 320-wide switch and the loading bar; sets game mode `0x16` at `0x801CF4D4`. [`boot.md`](../../subsystems/boot.md#the-logo-sequencer). |
| `801CF540` | Fourth function (700 B). |
| `801CFA78` / `801CFBB8` / `801CFF68` / `801D00A4` / `801D0414` / `801D0460` / `801D0584` / `801D0630` / `801D06E0` / `801D0738` / `801D07D0` / `801D0828` / `801D0868` / `801D08F0` | The image's leaf helpers, reached by its own internal `jal`s (23 of them, 8 landing on prologues - the votes that recover the base). Sizes 64..944 B. |

## Battle overlay gap dumps (bytes-derived worklist)

Routines the disc-denominated dump worklist ([`disc-coverage.md`](../../tooling/disc-coverage.md))
surfaced in PROT 0898 - un-dumped code runs nothing cited. Dumped from
`overlay_battle_action_0898.bin` as `overlay_battle_action_0898_<addr>.txt`; the
roles below are what the bytes say so far, and a row without a role is dumped,
not yet read.

| Address | Role |
|---|---|
| `801EEAFC` | **Not an entry.** The two words `j 0x801EEB60; nop`, reached by *falling off* the last arm of the `beq` ladder at `0x801EEAE4..0x801EEAF8`. Nothing inside PROT 0898 references the address in any of the five forms, so it is a ladder arm, not a thunk anyone calls. (The one branch hit the address scan reports sits in PROT 0970, a different image at the same base - a PC-relative branch cannot leave its own image.) |
| `801EEB60` | **Not an entry either** - the join label that ladder converges on. Two `j`s (`0x801EEAFC`, `0x801EEB10`) and four `beq`s (`0x801EE9AC`, `0x801EE9EC`, `0x801EEA88`, `0x801EEAA0`) target it, all from lower addresses inside the same body, and it has no reference from outside. The nearest `jr ra` boundary above it is `0x801EC3DC`, so the owning routine begins between there and `0x801EE9AC`. |
| `801D32BC` / `801D32D4` / `801D338C` | **Living-actor cursor step**, `(dir)`: `0` = next seat, `1` = previous, any other value returns immediately. From `ctx[+0x13]` it steps `±1` masked to 8 bits while the index stays below the seat count `ctx[+0x00]`, skipping a seat whose actor (`DAT_801C9370[i]`) has `+0x14C != 0` **and** `+0x16E & 0xF84 != 0`; the shared tail writes `ctx[+0x21] = ctx[+0x20]`, then `ctx[+0x20] = ctx[+0x13] = ` the new index, and bumps `ctx[+0x1F]`. Only `801D32BC` is an entry - it sits under the previous routine's `jr ra` / `addiu sp,sp,0x48` - while `801D32D4` and `801D338C` are its two `beq` arms. The command window's **member cursor**, not a turn order (six sites, [settled](../re-settled-threads/battle.md)). Port `legaia_engine_battle_vm::battle_cursor_pose`. |
| `801DBB2C` | **Card-slot highlight reset.** Argument-less frameless entry: walks `*(u32*)(ctx + 0x1114 + i*4)` for `i < ctx[+0x275]` and stores `1` into each handle's `+0x1D`. `ctx+0x1114..+0x1120` are the four directional card-slot sprite handles and `+0x1D` their highlight byte, which the selection draw sets to `2` ([`minigame-muscle-dome.md`](../../subsystems/minigame-muscle-dome.md)). No reference of any form on the disc - filed `[unreferenced]` in `scripts/ci/port-catalog-ignore.toml`. |
| `801F2D54` / `801F2D80` / `801F2DD4` / `801F2E04` | **Cast colour-wash intensity pulse.** `801F2D54` is the entry (frameless, under the previous routine's `jr ra` / `addiu sp,sp,0x38`) and the other three are its arms. It switches on `ctx[+0x284]`: phase `0` subtracts the frame step `*(0x1F800393)` from `ctx[+0x27A]` and pins it to `0x40` (bumping the phase) once it reaches `0x40` or below; phase `1` adds the same step and pins to `0x80` (clearing the phase) once it passes `0x80`. So it ping-pongs the wash alpha `ctx[+0x27A]` that `FUN_801F2410` scales its colour by. Unreferenced in any form - filed `[unreferenced]`. |
| `801F44A0` / `801F452C` / `801F45A4` / `801F463C` | `801F44A0` is the damage-number popup the slot-B stagers call after a hit ([cast-module](../../subsystems/cast-module/routine-catalogue.md#the-band-as-a-port-worklist)). `801F463C` is a **learned-art predicate**, `(seat, art_id) -> 0/1`: it reads the character index from `DAT_8007BD10[seat & 0xFF]`, scales `index - 1` to the `0x414` record stride, and walks the learned-Arts list on the game-state window `0x80084140` (count `+0x74D`, ids from `+0x74E`; record `+0x185` / `+0x186`, [`save-record.md`](../../formats/save-record.md)), returning `1` on the first match. Unreferenced in any form - filed `[unreferenced]`. `801F452C` / `801F45A4` remain unread. |
| `801E5A08` (field overlay 0897, listed here for the phantom print) | **Per-slot equip applier** (0897 file `+0x171F0`, 324 B). Class -> equipment byte `0 / 1 / weapon index / 4`, returns the prior occupant to the bag (`FUN_800421D4`), stores the id, plays cue `0x24`; inline placer at `+0xE0`. Unreferenced on the disc; printed at the phantom VA `0x801D71F0` by two mis-based dumps. Port `legaia_engine_dev_menu::dev_equip_commit::commit_equip`. |

## Battle on-screen elements (HUD + 2D sprite/effect list)

Surfaced by the [trace-driven-coverage](../../tooling/playthrough-coverage.md) S5 (Tetsu spar) gap-set run - these SCUS functions are the always-resident on-screen-element helpers the battle HUD draws through (also used by the field/menu HUD; SCUS is shared). All confirmed live at `game_mode 0x15`.

| Address | Role |
|---|---|
| `8002C2E4` | **Party HUD row.** `(party_slot, x, y)`. For a live, unafflicted member draws an HP bar (`FUN_8002C488`) + HP number (`FUN_80034B78`); otherwise selects one **status icon** by priority from the character-record status bitfield (`record + slot*0x414 + 0x12E`, `u16`): `HP==0 → 0x20`, then bits `0x004 → 0x1a`, `0x400 → 0x1d`, `0x800 → 0x1e`, `0x380 → 0x1c`, `0x078 → 0x1b`, `0x1000 → 0x1f`, `0x002 → 0x19`, `0x001 → 0x18` (first match wins). Pins the HUD's view of the status bitfield's bit layout. |
| `8002C488` | **Icon / glyph sprite drawer.** `(x, y, icon_id) -> ...`. Emits a GP0 sprite into the OT `_DAT_1F8003A0` from the widget-class table `DAT_800732A4` (12-byte stride, base formed at `0x8002C588`), reading the record's `+3` flag byte and its `+4` UV / tpage fields. The shared status-icon / small-glyph renderer. Parser `legaia_ui_formats::ui_widgets`. |
| `8002C69C` | **Bar-widget dispatcher** (`POLY_FT4`/`SPRT` emitter). `(x, y, mode, value)`; widget kind pre-staged into `gp+0x14C` by `FUN_80034B6C`. Kind `0x31` = the status AP gauge: calls `FUN_8002C0B0` for the content, then the table-driven frame path (`0x800732A4` record class + corner/edge skin table `0x80073A00`). Kinds `0x33..0x35` route to `FUN_8002C2E4`. Its 3644-instruction body spans `0x8002C69C..0x8002FF88`, so `0x8002CDD0` (`sh v0,0xe(a1)`), `0x8002D988` (`beq v0,zero,0x8002ff00`) and `0x8002DAA4` (`sb v0,0x24(a1)`) are **interior** addresses of this row, not entries - each dump headers `(entry=8002c69c)` and none is even a branch target inside the body. |
| `8002C0B0` | **AP-gauge content renderer.** `(x, y, value)`. Meter fill = two untextured gouraud quads over `x+0x1B .. x+0x1B+value/2`, rows `y+5..y+10`, dark-red `(0x80,0x20,0x10)` -> gold `(0xC0,0xA0,0x40)` -> dark-red vertical diamond gradient; value = ICO `0x6B` ("100" glyph) at 100, else tens/ones digits ICO `0x6C+d` at `x+0x50`/`x+0x56`. See [`docs/subsystems/field-menu.md`](../../subsystems/field-menu.md). |
| `8002BDC4` | **Textured-image blit.** `(x, y, desc, clut, w, h)`. Draws a `desc`-described image (width/height default from `desc[2]/[3]`) at `(x,y)`; CLUT/tpage from `clut & 0x7F \| 0x7FC0`. HUD/label image helper. |
| `8002C0B0` | **Gauge-bar primitive.** `(x, y, value)`. Emits a filled GP0 quad (`0x39……` shaded-quad packet) whose width = `min(value>>1, 0xFF)` from `x+0x1B` - the HP/gauge bar the party HUD row draws. |
| `80021248` | **Camera-relative effect-actor spawn.** Allocates an effect actor (`FUN_80020DE0(&DAT_8007071C, _DAT_8007C34C)`), seeds position from record halfwords `[0xD]/[0xF]/[0x11]`, copies the 20-halfword body to `+0x80`, tracks it at `gp+0x750` (a fresh spawn flags the previous family actor via the `_DAT_1F800394` `0x100` latch), then **normalizes the copy against the live camera**: ten `(magnitude, reference)` pairs - 3 vs the angle triple `DAT_8007B790/92/94` (folded delta into the actor rotation, sign = fold XOR negative-delta), 3 vs `DAT_800840B8..C0`, 3 vs `DAT_80089118..20`, 1 vs GTE `H`. Ported as `legaia_engine_camera::camera_rel_actor` (module doc carries the full rules). `0x800212C4` in the gap-set is an interior instruction (label-call artifact). |
| `80031AE4` | **Screen-position tween pass** over the `gp+0x148` drawable list (the list `FUN_80032434` builds and `FUN_80031D00` draws). Moves the nodes with a tween descriptor at `+0x24`. **`node+0x20` is a signed *phase*, not a loop count**: `sel = phase + 2` over `0..=3` (`0x80031B98`) gives parked-at-A / to-A / parked-at-B / to-B for `-2..=1`; the timer runs only while moving, and expiry **decrements** the phase (`0x80031B74`). Counts moving nodes into `gp+0x868`, the [menu's slide latch](../../subsystems/field-menu/submenus.md#the-window-slide-input-lock). Ported as `MenuWidgetState::step_motion` (live, differential-checked); `engine-field::float_tween` keeps the descriptor form. |
| `800355F0` | **2D floating-element list teardown.** Drains the same `gp+0x148` list, freeing each node via `FUN_800319A8`. The free-all counterpart to `FUN_80031AE4`. |
| `8004FE5C` | **Battle SFX-cue router.** `(id, category)`. Resolves a cue id into the 4-slot pending-SFX ring `DAT_8007B6D8` (drained by `FUN_80016B6C`): `< 0x48` enqueues `id-1` (element-tinted `id+0x281` for a non-party attacker at `id >= 0x1B`), `0x48..0x63` raw, `>= 0x64` the tinted `id+0x19C` - `*(0x801C9370[cat]+0x22C)+0x80` (a sound-bank category, not an element) → byte `+4`, the **category** column of `bse.dat` record `[cue-0x200]` (`_DAT_8007B990` = `gp+0x678`). Dedupes vs `DAT_8007B724`. `id >= 0x100` from a **party** attacker instead starts the arts-voice CD-XA clip (`FUN_8003D53C`; clip `(id-0x100)>>3` remap 1/3/5 → 26/27/28, channel `&7`, duration table `0x800788B8`), gated on the tutorial byte + read-idle poll `FUN_8003DE7C(1)`. Ported as `legaia_engine_battle::sfx_cue`. |
| `800508DC` | **Per-frame anim sound-cue player.** `(actor_id, entry, frame)`. Walks the action entry's `+0x54` sound-cue track (8 x `[u16 frame][u16 cue]`, cursor at `actor+0x1F6`) against the clip cursor and routes each fired cue to `FUN_8004FE5C` - monster cues verbatim, party cues with per-band treatment (`>= 0xC8` outside the `0xD7/0xE7/0xF7/0xFA` swing set takes `+0x38`; the swing set keys the live 0x414-stride character record and may fire `FUN_8004FCC8(0x56/0x5C/0x62)` instead, RNG tiebreak `FUN_80056798`). The carrier of footsteps, whooshes and the Delilas punch-volley impacts - [monster-animation.md § sound-cue track](../../formats/monster-animation.md#sound-cue-track-entry-0x540x73). |
| `80050E00` | **3-slot table scan.** `(ptr)`. Tiny helper: scans up to 3 records, stopping at the first whose `+1` byte is `0` - counts populated entries in a 3-slot (party) action/id table. |
| `8005112C` | **Weapon-trail trigger.** `(actor)`. Gated on `actor+0x68 != 0` and a party seat (`actor+0x5A < 3`); indexes `DAT_8007BD10[seat]` (roster char id) and, matching the committed record's clip-identity byte (`*(actor+0x4C)+0x77`, the `attach_key` slot) against per-character clip ids (Vahn `0x29`, Noa `0x1E`/`0x2A`, Gala `0x64`), calls `FUN_80048310(actor, base_object, 3, rgb)` - the swept `POLY_G4` weapon trail (tints `0x802040` / `0x80FFC0` / `0x208040` / `0x204080`). Ported: `render-kernels::battle_trail` (see [`battle.md` § weapon trail builder](../../subsystems/battle.md#weapon-trail-builder-fun_8005112c--fun_80048310--fun_800485bc)). |
| `80048310` / `800485BC` | **Weapon-trail sweep + band emitter.** `80048310` re-decodes the pose up to 16 times, rewinding the anim cursor two display frames a step, and captures the control points; `800485BC` turns each step's points by the body's yaw `actor[+0x26]` (products rounding toward zero), adds the slot's ground base, projects through `FUN_800195A8` and links semi-transparent `POLY_G4` bands. Ported: `render-kernels::battle_trail` (`trail_world_point`, `project_battle_point`, `weapon_trail_prims`); both hosts call `engine-world-views::screen_passes::weapon_trail_prims`, and PROT 0904's Theeder beam projects through the same point kernel ([`battle-actor-rendering.md`](../../subsystems/battle-actor-rendering.md#weapon-trail-builder-fun_8005112c--fun_80048310--fun_800485bc)). |
| `80046A20` | **Battle-scene per-frame tick** (2576 bytes): advances timers (first the win-pose victory counter, `gp[+0x9EA] += DAT_1F800393` at `0x80046A7C`), drives the fade / hit-flash state machines, streams the next monster archive, and refreshes the party gauges. The one self-contained arithmetic kernel is the **HP/MP gauge-fill colour selector** at `0x80046AA8..0x80046D0C`: from actor `cur_hp`/`max_hp` (`+0x172`/`+0x14E`), `cur_mp`/`max_mp` (`+0x174`/`+0x152`) and a status flag (`+0x16E`) it picks a fill-colour index - `cur_hp==0 → 2`, `flag!=0 → 3`, else per bar `(max>>1)<cur → 7`, `(max>>2)<cur → 6`, else `9`. Ported (kernel only) as `legaia_engine_battle_vm::battle_gauge::gauge_colors`; the rest is render/stream glue needing the full battle runtime. |

## Battle per-frame draw (overlay 0898, trace-surfaced)

New battle-overlay (`0898`) functions the S5 trace found live (`game_mode 0x15`), attributed by containment against the `overlay_battle_action_*` dumps (the aliased `overlay_0897`/`overlay_dance`/… stems the raw hit carried are VA-alias mismatches - the resident overlay at battle time is `0898`). Called each frame from the battle per-actor draw loop (`ra` in `0x80047EXX`/`0x80048130..48`).

| Address | Role |
|---|---|
| `801E2524` / `801E2650` | **Battle Arts announcement banner** - `NEW` / `HYPER` / `MIRACLE` / `SUPER` `ARTS!!`. `FUN_801E2524` reads the banner selector `ctx[+0x28B]` (`_DAT_8007BD24`) and, while `1..4`, emits four layers via `FUN_801E2650(offset, percent, semi, position)`, then walks the slide clock `ctx[+0x28C]` by `DAT_1F800393*8` (capped `0xF0`). Each layer is a **pair of textured quads** off the value-readout sheet sliding in from opposite sides; the four are the banner at four points of its travel - a ghost trail. The "flash / fade" reading is [falsified](../re-do-not-re-walk/battle-presentation.md#the-flash-ramp-is-the-arts-announcement-banner); geometry and port in [`battle-hud.md`](../../subsystems/battle-hud.md#arts-announcement-banner-fun_801e2524--fun_801e2650). |
| `801E1AB0` | **Move-FX 2D afterimage / streak draw.** `(trail_id)`. Emits one semi-transparent textured quad (`POLY_FT4`, cmd `0x2e`, colour `0x808080`) per call: a billboard at the move actor's screen point (`+0x120` px down, `0x100` half-size, projected by GTE helper `FUN_800195a8`), jittered per corner via BIOS `rand` (`FUN_80056798`) - X `-2 + r%5`, top corners Y `-8 + r%9`, bottom `-4 + r%9` - with a brightness band `(r&3)<<5` picking a `0x20`-wide texture sub-column (UVs `band\|0x1f`/`band`, V `0..0x3f`), texpage `0x27`, CLUT `0x7700 + trail_id`. Ported as `legaia_render_kernels::afterimage::build_afterimage_quad`; projection + OT link stay caller-side. `see ghidra/scripts/funcs/overlay_battle_action_801e1ab0.txt`. |
| `801E1D98` | **Move-FX 2D chained streak ribbon.** `(actor_point, trail_id)`. The sibling of `801E1AB0` in the same move-FX draw dispatcher (`0x801E0CA0` calls the single quad, `0x801E0CD0` this) over the same move-power `+0x0b` trail id. Projects one billboard through `FUN_800195A8`, then emits a chain of `POLY_FT4`s whose every segment reuses the previous segment's top edge as its own bottom edge, climbing until the baseline leaves the screen. Draw rule, jitter magnitudes and packet fields: [`battle.md` § Move-FX streak ribbon](../../subsystems/battle.md#move-fx-streak-ribbon-fun_801e1d98). Also called per clip by `FUN_8004CE2C`'s tag-`0x67` arm, at the target's seat with trail `0xC`. Ported as `legaia_render_kernels::afterimage::build_streak_ribbon`. |
| `801DF6B8` | **Per-actor battle draw/position loop** (1848 bytes). Iterates the 8 battle actors via the ctx order/select tables (`ctx+0x318` → `DAT_801C9370` slot, `ctx+idx*4+0x83C` liveness gate), reading each live actor's screen transform (`+0x3C`) and applying a `/10` scale (`0x66666667` magic). The builder that positions the on-screen per-actor elements (HP tags / markers) each frame; the top consumer of the SCUS on-screen-element helpers above. |
| `801D829C` | **Camera angle-tween builder** (548 bytes / 137 instructions). Stages three `3 x i16` source trios into its own frame and tweens each toward a caller buffer over a frame count: the rotation trio `0x8007B790/92/94`, the translation trio `0x800840B8/BC/C0` and the focus trio `0x80089118/1C/20`. Those three bases are every global the body forms - it does **not** walk the battle actor table, and the earlier `DAT_801C9370` reading appears in no dump of it. Slot 5 (`TR.z`) is rewritten as `(z << 8) / 0xA0`; see [`battle-action-helpers.md`](../../subsystems/battle-action-helpers.md#fun_801d829c---camera-angle-tween-prescale). |
| `801D71B8` | **Per-art attack-camera framing**. Gated on the active actor (`ctx+0x13`) having a live target (`+0x14C != 0`), category `+0x1DE == 3` (Attack) and `ctx+6 == 0xFF`. Seeds a rotation / distance / look-at halfword triple, then dispatches on the character id `DAT_8007BD10[ctx+0x13]` and on `actor[+0x1DB] - 0x1A` through a **per-character** `jr` table - `0x801CEA88` / `0x801CEAD0` / `0x801CEB20`, bounds `0x11` / `0x14` / `0x11`. Its arms fold `0x801F4E10` tracks under `slti` thresholds on the anim cursor `actor[+0x22C][+0x68]`. Port: `engine-battle-vm::battle_attack_camera`; parser `legaia_game_tables::battle_attack_camera_table`. Live arms per character: [`battle-attack-camera-table.md`](../../formats/battle-attack-camera-table.md#who-reads-it-three-jump-tables-not-one). |
| `801E805C` | **Multi-cast value readout + UI teardown** (4.5 KB). Gated on `DAT_8007B64C` + the summon-overlay shared-buffer region `_DAT_801F697X`/`_DAT_8007BD14`. Two halves: it batches `FUN_801D8DE8(id, 0)` then `(id - 4, 0)` teardown pairs off the count at `_DAT_801F6974` (row `_DAT_801F6834 + (count-1)*4`), and it renders each populated slot in `_DAT_801F6988` as a label quad plus the slot's value from `_DAT_801F6980` split into decimal digits by reciprocal divides (`0xD1B71759 >> 45` = `/10000`, `0xCCCCCCCD >> 35` = `/10`), positioned off the HP-bar widget at `ctx[+0x1074 + ctx[+0x11B6 + slot*0xC]*4]`. Kernels ported as `engine-battle-vm::battle_value_readout`. |
| `801E0080` | **Effect-VM per-frame walker** (true entry; the prologue is at `0x801E0088`, two words after the `lbu` of the pool-ready byte `0x8007BD58`; the disc's one call is the `jal` at `0x80048128` in `FUN_800480D8`). Its two pools are a zeroed slice of the battle heap (`_DAT_8007BD30 = base + 0x2D000`, size `0x1390`) and its scripts are `efect.dat` (PROT 0873). Ported as `engine-vm::effect_vm`, live; the former "arena sprite scatter" duplicate port is deleted - [details ↓](#801e0080). |
| `801F0450` | **AI-side Arts command assembler** (3.7 KB, in `0898`'s render tail; hits `0x801F0740`/`0x801F0ADC` interior). Two arms on the char-record `& 0x2000` / actor `+0x16E & 0x404` pair: a blind weighted draw from the character's learned-arts list, or a weighted candidate pool over the arts command table [`DAT_801C9360[char][cmd]`](../../subsystems/arts-command-gauge.md) (cmd from `0xC`) drawn against the AP gauge `actor[+0x154]`. It **writes** `actor[+0x1DF..]`, so it is an action producer; the pool arm and its art insertion tail are the Auto command's queue builder - [details ↓](#801f0450). Ported as `engine-battle-vm::battle_arts_auto_combo`; both arms and the tail run each round from `World::begin_round_execution`. |
| `801D02C0` | **Procedural battle ground grid** - the flat tiled floor the mode-`0x15` render draws under the combatants. Two GTE passes over a `_DAT_1F8003F8 x _DAT_1F8003FA` cell grid at pitch `0x200`; see [`battle.md`](../../subsystems/battle.md#backdrop-ground---a-procedural-flat-grid-func_0x801d02c0) for its place in the backdrop and [details ↓](#801d02c0) for the per-cell emit. CPU-side kernels ported as `engine-battle-vm::battle_ground_grid`. |

## Battle sparring-tutorial overlay (PROT 0967)

A discrete overlay the [S5 trace](../../tooling/playthrough-coverage.md) surfaced: it drives the **in-battle tutorial prompts** of the scripted Tetsu sparring fight (the how-to-fight tutorial - basic attacks, items, spirit, Hyper-Arts lessons + the practice combo). Extraction **PROT 0967** (a distinct 14 KB overlay), loaded **co-resident at base `0x801F69D8`** (the shared summon/move-FX buffer `*DAT_80010390`), so its `0x801F6xxx..0x801F7xxx` code physically overlaps overlay `0898`'s *rodata* tail - `0898`'s own bytes there are menu label strings, which is why that region disassembled to garbage from the `0898` image.

The line count `FUN_801F747C` sizes its box from is
`engine-system::scus_leaf_kernels::text_line_count`. Two details of that walk are
easy to lose: the `1` seed sits in the delay slot of the empty-string branch,
so an empty prompt still measures one line, and a `0xC0..=0xCF` byte is a
two-byte escape lead whose follower is consumed untested - a `0x7C` there is
data, not a line break.

Identity + base are pinned by a live-battle-RAM (`s5_tetsu_battle`) vs static-blob byte fingerprint (`overlay_effect_0967_*.txt`, imported at `0x801F69D8`). The "shifted sibling PROT **0965**" reading (`0965[0x5FE8:] == 0967[0x0:]`) is **falsified**: shift `0x5FE8` lies wholly past 0965's real `0x2000`-byte extent, so that window compared 0967's bytes with themselves (the pre-correction entry size, see [`prot.md`](../../formats/prot.md)). The corrected entries share no content, and 0965 is the Doomsday (`0xB6`) capture-class cast module - the `static-overlays.toml` row it now carries. The overlay's tutorial-script strings are Sony text (not reproduced here).

| Address | Role |
|---|---|
| `801F71E0` | **Not an entry point** - a `bne` target inside the tutorial-message routine, and the second half of a `lui`/`lw` pair split across it. [Details ↓](#801f71e0-label). The **pacing tail** that begins here is what the S5 trace hits: it decrements the message timer `ctx[+0x6B4]` (`_DAT_8007BD24`) by `DAT_1F800393 * DAT_1F80037D` (frame-count × rate) each frame; on underflow it advances the tutorial step (`ctx[+0x289]`/step index `ctx[+0x28A]`, loading the next line pointer from `ctx[+0x88C]` into `_DAT_8007B874`) and clears the pad latches (`0x8007B874`/`B938`/`B850`). A confirm-press (`_DAT_8007B874 != 0`, with `ctx[+0x6B2]==0`) skips the current timer. Sets `ctx[+0x6AE]=0` (line counter) / `ctx[+0x6B0]=1` (active). |
| `801F6C70` / `801F6D48` | **Tutorial-step text emitters.** Call the box helper `FUN_801F747C(str, mode)` with the step's message and run the same pacing tail as `FUN_801F71E0`. `FUN_801F6D48` dispatches on the step index (`0/1/2/3` → the attack-mode / item / spirit / Hyper-Arts lessons; step 2 also calls `FUN_801F7628`). Host (VA-aliasing): these emitters are the Tetsu-tutorial-battle slot-B overlay at `0x801F69D8` (this section's header), **not** PROT 0900 — at these same VAs PROT 0900's bytes are the field render library (`0x801F6D48` is a ground/tile renderer there). See the 0900 row in `crates/asset/data/static-overlays.toml` for the byte evidence. |
| `801F747C` | **Tutorial text-box display helper** `(str, style)`. Measures the prompt (`FUN_8003CBA8` lines, `FUN_80035F04` width) and registers it as a sized kind-`0xD` text actor: `FUN_8003541C(1 + waits, 0xD, str, x, y, width, lines*14 - 4, 0x44 - waits)`. Host (VA-aliasing): this is the PROT 0967 tutorial-battle occupant. `0x801F747C` is a genuine function head **only** in the 0967 image; in PROT 0900 the same VA falls *inside* `FUN_801F7088` (the field decoration renderer), not a callable entry, and in PROT 0897 inside the inventory-hub body - three distinct occupants at one VA. Now dumped from the based static image as `overlay_battle_tutorial_0967_801f747c.txt` (428 B, `0x801F747C..0x801F7628`; the end bound is exclusive and is `FUN_801F7628`'s own head). |
| `801F7628` | **Tutorial-battle state reset** (PROT 0967), a frameless 92-byte leaf at file `0xC50..0xCAC`. Zeroes the globals `0x8007B938`, `0x8007B874` and `0x8007B850`, and seeds four fields of the battle context `*0x8007BD24`: `+0x6B0 = 1`, `+0x6B4 = 360 x *(u8 *)0x1F80037D`, `+0x884 = 0`, `+0x88C = *0x800846D4`. Reached by `jal` from `0x801F7184` and `0x801F7460` inside the image - so a slot-B image can call itself. `see ghidra/scripts/funcs/overlay_battle_tutorial_0967_801f7628.txt`. |

### `801F69F4` hosts

Six `jal` sites reach `0x801F69F4`, and only one is the routine the row above
describes. PROT 0968's tick is the SCUS one, `0x80056498` in `FUN_80056208`.
The other five are slot-B modules whose own tick entry lands on the same VA
under the shared base `0x801F69D8`: PROT 0906, 0909 and 0928 through their
`0x801CF4EC` arms, and PROT 0942 / 0943 through their own internal `jal` at
`0x801F80FC`. A dump filed at this VA therefore has to name its image; the four
in the corpus are 0906 / 0909 / 0928 / 0942, none of them PROT 0968's.

<a id="801f71e0-is-a-label-not-an-entry"></a>

### `801F71E0` (label)

Read straight out of the extracted PROT 0967 image at its own base
`0x801F69D8`, the word **at** `0x801F71E0` is `lw v1,-0x42dc(v0)` and the word
**before** it is `lui v0,0x8008` - the two halves of one address load, split
across the address. `0x801F71E0` is also the target of
`bne v1,v0,0x801f71e0` sixteen bytes earlier, and there is no `jr ra` between
it and the only prologue below it (`0x801F6B78`, `addiu sp,sp,-0x38`); the
enclosing routine's sole `jr ra` is at `0x801F7474`.
[`locate-entry-image.py`](../../../scripts/ghidra-analysis/locate-entry-image.py)
agrees across every based image: no frame here, and no in-image `jal` to it.

The dump that reported a self-entry 167-instruction body has the right bytes
at the right base; only its `entry=` is wrong, because
`dump_effect_overlay_0967.py` creates a function at each traced hit address
and a trace hit lands on whatever instruction the breakpoint sat on.

**"Label, not an entry" is a statement about PROT 0967 and only about it.** At
the same VA in the field overlay 0897 (base `0x801CE818`) the bytes are a clean
`addiu sp,sp,-0x40` prologue opening a 1070-instruction routine that forms the
per-actor pointer band `0x801C9370` - the actor-band command loop written up in
[`script-vm/overlay-0897-loops-hud.md`](../../subsystems/script-vm/overlay-0897-loops-hud.md#the-actor-band-command-loops-fun_801f71e0--fun_801f5748).
A VA above `0x801C0000` names an object only together with its image
([`port-provenance.md`](../../tooling/port-provenance.md)), so the two readings
are two occupants, not a contradiction.

## Battle command-block persistence + target menu (overlay 0898, trace-surfaced)

The [S6 trace](../../tooling/playthrough-coverage.md) (first non-tutorial battle, the Queen Bee ambush) surfaced the path that carries a party member's chosen **16-arm Arts command block** across battles and builds the enemy target list. All three live in overlay `0898` (containment-attributed against the resident battle-action image; the aliased dump stems are VA mismatches). The 16-byte block sits at live-actor `+0x1DF` and is mirrored into the persistent character record at `record[char-1]+0x1B7` (`0x80084708 + (char-1)*0x414 + 0x1B7`); the enemy formation ids come from `DAT_8007BD0C`, the same global the [charm](../../tooling/randomizer.md) / shiny-Seru features key on. See [`subsystems/arts-command-gauge.md`](../../subsystems/arts-command-gauge.md) for the command-gauge side.

| Address | Role |
|---|---|
| `801DA34C` | **Restore the lead actor's command block at battle start** (592 B). Reads the battle context `_DAT_8007BD24`; when the enter flag `DAT_8007BD04 == 0` it zeroes the live actor's 16-byte block (`DAT_801C9370[actor[+0x13]] + 0x1DF .. +0x1EE`). Otherwise, HP-gated (`+0x154 <= +0x156`), it copies one of the character record's **two** saved blocks back into the actor - `record+0x1A7` or `record+0x1B7` (`+0x76F` / `+0x77F` off `0x80084140 + (id-1)*0x414`), picked on `u16[+0x156] < u16[+0x154]` - or zeroes the window when the chosen block's head byte is clear. `DAT_8007BD10[actor]-1` selects the character record. |
| `801DA59C` | **Persist a party member's command block** (280 B). `FUN_801da59c(actor_index)`: guarded on `actor[+0x14C] != 0` and phase byte `actor[+0x1DE] == 3`, copies the actor's 16-byte `+0x1DF` block back out to `record+0x1A7` or `record+0x1B7` (the `sb` runs are at `+0x76F` and `+0x77F`); a min/max compare on `+0x154`/`+0x156` picks which of the two. The save-side inverse of `FUN_801DA34C`. |
| `801D9D3C` | **Enemy target-selection-menu builder** (1552 B). Walks the formation-id table `DAT_8007BD0C`, collapsing consecutive identical monster ids into one menu row, and for each distinct enemy copies its name (`func_0x8003ca78` string copy into `_DAT_8007BD24 + slot*0x20 + 0x29`) plus stats (`DAT_801C9370[i+3] + 0x34` / `+0x1BC`). Produces the "which enemy" list the command menu offers. |

## Field->battle transition overlay (intro camera spin)

The [S6 trace](../../tooling/playthrough-coverage.md) captured the **field->battle transition** the mid-battle S5 anchor could not: the 3D camera spin that plays between the field and the battle load, when the **field overlay 0897 is still resident but the battle overlay 0898 has not yet loaded** (dumped from `overlay_field_battle_intro.bin`, a partial 0897 image). The trace's `0x801CFxxx` cluster lives here - it is *not* 0898 code (those VAs are a data table in the 0898 image; identity was settled by fingerprinting the live queen-bee RAM back to `overlay_field_0897.bin` at base `0x801CE818`). Aliased union stems (`str_fmv`, `save_ui`, `cutscene_dialogue`, `menu`) are VA mismatches.

| Address | Role |
|---|---|
| `801CF5BC` | **Field->battle transition state machine** (752 B; the hot S6 hit, interior hits `+0x2C` `0x801CF5E8` / `+0x2D0` `0x801CF88C`). A phase counter at `arg+0x22` sequences the battle handoff: phase 1 runs the battle-mesh assembly (`FUN_80052770`), phase 2 loads the battle BGM (`func_0x800567a8("battle_bgm_%d", id)`) and the battle-scene bundle (`func_0x8001fc00(0x36F + id, ...)`). A parallel camera-spin timer `arg+0x1a` is compared against the total intro duration `DAT_801D2458`: near the end it raises the ready bits `arg+0x2a \|= 1`/`2`, and at completion (`arg+0x2a == 3`) it writes the game-mode handoff **`_DAT_8007B83C = 0x14`** (enter battle). Ambush special-case: `DAT_8007BD0C == 0xA6` (first-monster id) forces `_DAT_8007B880 = 0`. |
| `801CFBB4` | **Battle-intro swirl/shatter particle builder** (492 B). Allocates a `0xDC00`-byte primitive buffer (`func_0x80017888`) and fills a grid of `0x2C`-stride sprite records (color `0x808080`, `0x40`x`0x40`, positions stepped from `-0x1400`/`-0x500`), each rotated through the sin/cos tables `_DAT_8007B7F8`/`_DAT_8007B81C` via `func_0x80019B28` - the visual effect drawn over the camera spin. |
| `801D1D9C` | **Battle-intro curtain mid-pass emitter** (296 B, dumped from the `field_battle_intro` image itself). `FUN_80024EE4`'s shape aimed at the intermediate: a five-word `0x2B` semi-transparent quad over `x 0x140..0x140+W, y -4..H` behind a `SetDrawMode((abr << 5) \| 0xE)` packet, both `AddPrim`'d at the caller's OT layer (clamped to `0..otlen-1`). The curtain calls it `(0x1EA, 2, 0x808080)`: a per-frame subtractive decay of the whole intermediate. See [`battle.md`](../../subsystems/battle.md#the-curtain-is-a-render-to-texture-and-only-its-row-pass-is-on-screen). |

## Unreferenced SCUS entry points

Three of the battle-band routines above are entry points that **nothing on the
disc reaches**. A sweep of `SCUS_942.54`, every based overlay image and the raw
bytes of every extracted `PROT.DAT` entry finds no literal address word, no
`jal`, no `j`, no PC-relative branch and no `lui`+`addiu` materialisation for
any of them
([`address-reference-scan.md`](../../tooling/address-reference-scan.md)).

They are functions rather than interior labels, but the evidence is the
**preceding epilogue**, not a prologue of their own: each is immediately
preceded by a `jr ra` whose delay slot closes the previous frame, so nothing
falls through into it. Only `8005126C` and `80035274` then open frames
(`addiu sp,sp,-0x38` and `-0x20`). `80050D40` opens none at all - it is a
frameless leaf, and a missing prologue is not a missing function
([`worklist-classification.md`](../../tooling/worklist-classification.md#the-three-kinds-of-ignore-claim)).

| Address | What it is | The surviving path it duplicates |
|---|---|---|
| `8005126C` | battle actor on-screen test | none - the sibling rectangle probe `FUN_8001B73C` is a different test, so no live pass consults a horizontal-span verdict |
| `80035274` | item / equipment passive-**name** draw | `FUN_80034250` (same chain, draws the passive *description*) and the menu overlay's window-34 renderer `FUN_801D4A80` |
| `80050D40` | 12-bit angle tween | `FUN_8001D088`, the ANM interpolator, which every live angle blend uses |

`FUN_80050D40` is worth separating from its twin precisely because it is
*almost* the same routine. Both wrap the pair into `0..0xFFF`, add a turn to
whichever side shortens the arc, accumulate the swept magnitude into the same
global `0x8007BD28`, journal the adjusted endpoints into a slot table, and
return `(to' + ((from' - to') * weight >> 4)) & 0xFFF`. Three things differ:
this one takes the short arc on `> 0x800` where `_D088` takes it on `>= 0x800`,
shifts the scaled delta logically (`srl`) where `_D088` shifts it
arithmetically (`sra`), and masks the slot argument to a byte into a stride-4
table at `0x801C9060` where `_D088` uses the raw argument into a stride-8 one
at `0x800891A8`. A port that treats them as one function inherits the wrong
sign behaviour on a negative delta.

The pattern each one falls into is the same: a static routine that a later,
overlay-resident or differently-parameterised sibling superseded, left linked
because the linker keeps whole objects. The consequence for the port is that
there is **nothing to wire them to** - the open question for `8005126C` was
never "which pass culls with it" but "does any pass", and the answer is no.
`80035274` is worth reading anyway for one fact it is the only decoded witness
to: for an item whose property-table kind byte is `1`, the passive index comes
from the [equipment record](../../formats/equipment-table.md)'s `+0x5` rather
than the item-effect record's `+0x3` - and since every retail equipment row
carries `0x40` there, that arm draws nothing even when reached.

A fourth address of the same shape sits one level up rather than at the
function: `FUN_80025054`'s
[actor template](runtime-libs.md#static-actor-templates) is `0x80070614`, and
*that record* is what nothing materialises. Its neighbours on the same grid are
each named by a `lui`+`addiu` pair at a spawn site; `0x80070614` is not, so the
tick is unreachable without any statement about the tick itself.

That negative needs the **whole table** swept, not just the record - an address
reached as `table_base + index` is not a materialisation pair, so a per-record
result means nothing until the base is checked too. Sweeping `0x800705FC`
onward settles it in the same pass. The table head is materialised exactly once,
in the field overlay at `0x801D6D6C`, and the two instructions after it are
`lw a1, 4(s0)` and `jal FUN_80020DE0` with `addiu a0, a0, 0x5fc` in the delay
slot: the head is handed to the allocator as one record, not walked. No site
indexes the grid, and `0x80070614` appears in no image in any form.

All four addresses are filed under the ignore list's `unreferenced` section
([`worklist-classification.md`](../../tooling/worklist-classification.md#the-reachability-claim)),
except `8005126C`, which was ported before the sweep ran.

Re-run across all 1234 images (SCUS and the 1233 PROT entries), the reference scan still finds nothing for
`8005126C` in any of the five forms, which is what moves the port's row from
the wiring worklist to `REPLACED-BY`: a worklist row names a host that should
call the port, and here there is no caller to find. `80042FE8`
([`menus.md`](menus.md)) and `801D5C2C` measure the same way. The sibling
`8005567C` is not in that class - it has callers - but its port is a
replacement too, for the other reason: the engine resolves a battle through a
typed `FormationDef` lookup, so there is no four-byte formation cell for the
`[4, 4, 4, 4]` arm to fall back into, and the id arm's global has no writer
anywhere in retail ([`encounter.md`](../../formats/encounter.md)).

## Function details

Full write-ups for the rows above whose detail outgrew a table cell. Linked from each section table by **[details ↓]**.

### `80054CB0`

The routine's head copies the monster's name - the pointer at record `+0x00` - into actor `+0x1BC` (`0x80054CD4..0x80054D58`): the length is `FUN_8003CA38`'s glyph count masked to a byte, the loop copies that many bytes and stores a terminator, and nothing compares the length against the buffer. A translated name therefore keeps to the longest name retail already writes there ([`space-and-budgets.md`](../../tooling/translation/space-and-budgets.md#monster-names)).

### `80047430`

Also sets the AI-delegation flag `actor[+0x16e] \|= 0x380` **only on party slots** with ability bit 45 (`+0xF8 & 0x2000` = passive `0x2D` **Rage**, Evil Medallion), mirrored into char record `+0x12E`; normal monsters keep `0x380` clear. The delegated action *pick* is not in the dumped corpus - see [battle-action-helpers.md](../../subsystems/battle-action-helpers.md#ai-delegated-0x380-party-members---what-is-and-isnt-pinned).

Besides the anim-cursor advance, this tick is the **arm of the battle-teardown
still load**: at `0x800474CC`, for an enemy node (`node[+0x5A] >= 3`) under
`gp[+0xA48] & 0x80` and `gp[+0x9F4] != 0xB5`, it writes `ctx[+0xC] = 1` and
`node[+0x10] |= 8` together. `ctx[+0xC]` then runs the three-value teardown
machine whose `2` state ticks `FUN_80025358` (the PROT 0978 panel-still streamer)
from three sites - `0x8004E65C`, `0x8004F82C`, and `0x80056428` in
`FUN_80056208` stage 1 phase 3. See
[`minigame-muscle-dome.md`](../../subsystems/minigame-muscle-dome.md#what-arms-the-load).

### `8004DA00`

The SCUS half of the battle voice-stream census in
[`audio/voice-clips.md`](../../subsystems/audio/voice-clips.md#streamed-cue-census-fun_8003eae4--fun_80019794).
It is a per-frame tick, not a call: its address is the `+0x08` word of the
[static actor template](runtime-libs.md#static-actor-templates) at
`0x800767F4`, and every path through it ends in the actor-maintenance pass
`FUN_8004CE2C`.

**Its spawner is the battle scene-loader `FUN_800513F0`**, whose last act
before returning is `FUN_80020DE0(0x800767F4, _DAT_8007C34C)` at `0x80051D3C` -
so the selector goes resident for the whole battle and runs once per frame from
the system actor pool. Nothing calls it directly, on the disc or anywhere else;
the template word is its only reference, which is why a `jal` sweep finds no
caller for it (see
[`address-reference-scan.md`](../../tooling/address-reference-scan.md)).

A seek is armed only when all four gates pass:

- the CD is free (`_DAT_8007BC20 == 0`);
- `_DAT_8007BD71 == 0xFF`;
- the battle context `gp[0xA0C]` has `+0x26B == 0`, `+0x276 == 0` and `+0x7 != 0x5A` (`beq v0,zero,0x8004DA60` at `0x8004DA50` continues on a zero byte - the same polarity as `FUN_8004FCC8`; a reading of `!= 0` here was inverted);
- nothing is latched yet (`_DAT_8007BDB0 == -1`).

The three gates that mean "not ready yet" (`+0x26B`, `_DAT_8007BD71`,
`+0x276`) **reset the latch to `-1`** on their way out; the other two exits
(`+0x7 == 0x5A`, and a latch that is already set) leave it alone. So the latch
is cleared by the frames between actions, not by whoever consumes it.

The acting seat comes from `ctx[+0x274]`, which indexes both the party-order
byte table `DAT_8007BD10` and, for seats `0..2`, the three-entry actor-pointer
table at `0x801C9370` - the same table the on-screen test `FUN_8005126C` reads
(`lui 0x801d` + `addiu -0x6c90`; a `0x801D9370` reading of that pair is the
sign of the `addiu` dropped). The clip id then follows the action class at
`actor[+0x1DE]`:

| Class | Clip id | Files |
|---|---|---|
| `1` | `party_slot + 0x19` | `XA27`..`XA29` |
| `2` | `party_slot + 0x19` when the [spell record](../../formats/spell-table.md) `DAT_800754C8[actor[+0x1DF]]`'s first byte is `< 0x14`, else `7` | `XA27`..`XA29`, else `XA8` |
| `3`, `4` | `(party_slot - 1) * 2` | `XA1` / `XA3` / `XA5` |
| `0`, `>= 5` | none - returns without arming or touching the latch | - |
| seat `>= 3` | `0x800787AF[DAT_8007BD09[seat]]` (the class byte is never read on this arm) | the monster-side table |

`FUN_8003EAE4(0, clip)` starts it and the id is written to `_DAT_8007BDB0`, so
the latch both records what is playing and blocks a second arm until something
resets it to `-1`. `see ghidra/scripts/funcs/8004da00.txt`.

### `80052FA0`

**Party-character battle-mesh assembler + CLUT decode** (SCUS). For each active party member (`DAT_8007bd10[char] != 0`) allocates a `0x19000` work buffer and LZS-decodes `record[0]` + the 5 equipment-selected player-file sections into it.

- **Palette half**: STP-copies the embedded CLUT structs to VRAM rows `481 + slot` via `FUN_80053B9C` (CLUTs are `[u16 base][u16 count][BGR555]` at `record[0]+4`/`+8` and each flagged sub-record's trailing offset; from-scratch port `legaia_actor_formats::battle_char_palette`, byte-exact vs live battle VRAM).
- **Mesh half**: builds the character's **merged battle TMD** at `ctx+0x50` (`ctx = *(0x801C9360 + slot*4)`) - writes magic `0x80000002` at `blob+0x18`, `nobj = 0` at `blob+0x20`, then calls `FUN_800536BC` once per section.
- **`FUN_800536BC` (the object splice)**: appends the section's 7-word TMD object entries with vertex/normal/prim offsets relocated into the merged pool, copies the data words, `nobj += section_nobj`, and writes one bone-id byte per object at `blob+0` from the section's attach list - surplus objects tagged `0xFF`/`0xFE` = the equipment visual meshes.
- **`FUN_80053898` (post-pass)**: retags `0xFF`→200/201, `0xFE`→100+, records each extra's attach bone at `blob+nobj`, selection-sorts the object table so extras land last. `FUN_800513F0` then registers `blob+0x18` into `DAT_8007C018[slot]`.
- **`FUN_80053a28` (TSB/CBA relocation)**: called by `FUN_800513F0` per party slot right after the registration - rewrites every textured prim's CLUT row to `481 + slot` (column preserved) and texpage index to `0x18/0x19 + 2*slot` (the runtime band `x ∈ [512, 896), y = 256`). From-scratch port `legaia_actor_formats::battle_char_assembly::relocate_tsb_cba`; see [`formats/character-mesh.md` § Battle render](../../formats/character-mesh.md#battle-render-load-time-tsbcba-relocation).

Byte-verified against the full-party battle save (`nobj=17`, bone bytes `[0..14,200,201]`, attach `[5,8]`; every vertex pool matches its equipment section). See [`formats/character-mesh.md` § Battle form](../../formats/character-mesh.md#battle-form---assembled-from-the-player-files).

See [`formats/character-mesh.md` § Palette](../../formats/character-mesh.md).

### `80052770` / `800558fc` / `8003e8a8`

**Player-file loader (Vahn/Noa/Gala/Terra battle records).** `FUN_80052770` points each character's table entry at `data\battle\PLAYERn` and opens it via the dual-mode wrapper `FUN_800558fc(path, …, char+0x360)`. The retail ISO9660 branch `FUN_800608f0` is a **`trap` stub** on this build, so it always takes the debug branch → `FUN_8003e8a8(char+0x360)`, which reads `toc[idx+2]` (in-RAM PROT TOC `0x801C70F0`) as a **sector offset into `PROT.DAT`**: Vahn `0x361`→`0x36E8000`, Noa `0x362`→`0x3791000`, Gala `0x363`→`0x3828800`, Terra `0x364`→`0x3897800` (four contiguous player files; the extractor's `0861`/`0864`/`0865` slices begin at these regions). Case 4 selects, per descriptor section, an equipment-id-matched entry or the `id==0` separator (unequipped default).

### `800520F0`

Battle scene loader (SCUS). Sequential state machine (sub-state at `gp+0xa59`) that pulls the `befect_data` cluster (CDNAME 872) via the dual-mode loader (retail dev-path string / debug PROT index): case 0x8 loads `h:\prot\battle\etim.dat` (the **effect sprite texels**), case 0xB loads `etmd.dat` = PROT `0x36a` (**874**, the `befect_data` §0 pack) + `vdf.dat`, case 0xC walks that pack and registers every entry via `FUN_80026B4C` (asserts magic `0x80000002`) into the **effect/model window `DAT_8007C018[3..]`** (a running base index, NOT the party `[0..=2]`), then loads `efect.dat` (PROT `0x36b`/875) into `_DAT_8007BD5C`, case 0xE calls effect-bundle init `0x801DE914(0x1000, 0xA00)`.

**This loader does NOT install the party battle meshes** - those are assembled per character from the player battle files (equipment-id-selected sections; `FUN_80052770` case 4 → `FUN_80052FA0` → `FUN_800536BC`, see [`formats/character-mesh.md` § Battle form](../../formats/character-mesh.md#battle-form---assembled-from-the-player-files)) and are registered into `DAT_8007C018[0..=2]` by `FUN_800513F0` + `FUN_800542C8` (below), **not** an overlay. State `9` (`LAB_800526C8`) dispatches the just-loaded `etim.dat` pack to VRAM by calling `FUN_800198E0` (→ `LoadImage`) per pack entry. See [`formats/effect.md`](../../formats/effect.md#battle-effect-cluster-befect_data).

### `800513F0` / `800542C8`

**Battle-form party-mesh install** (SCUS; the writers of `DAT_8007C018[0..=2]` for a normal battle). Both register PROT 1204 battle meshes through the generic registrar `tmd_register` (`FUN_80026B4C`, store at `0x80026BA8`); pinned by a `DAT_8007C018[0..2]` write-watchpoint at battle entry ([`autorun_battle_party_mesh_install.lua`](../../../scripts/pcsx-redux/autorun_battle_party_mesh_install.lua); installed pointers byte-match the battle form, e.g. Vahn → `0x80165F48`).

**`FUN_800513F0`** (battle scene-loader state handler) registers the active-party meshes in a `while (i<3)` loop, **per-slot gated** by the active-member-ID array `DAT_8007bd10[i]` (`1`=Vahn/`2`=Noa/`3`=Gala/`0`=empty): `if (DAT_8007bd10[i] != 0) tmd_register(*(actor+0x50)+0x18, 0)` with `actor = *(0x801C9360 + i*4)` (active-actor table) - immediately after running the party-palette decode `FUN_80052FA0`. Vahn-solo (`[1,0,0,0]`) installs only slot 0 here; a full party (`[1,2,3,0]`) installs all three (confirmed against the `mc1`/`mc6`/`mc7` full-party battle save states, `DAT_8007C018[0..2]=0x80165E38/0x8017A908/0x8018D550`).

**`FUN_800542C8`** (battle archive loader) registers each additional party member in a per-member loop bounded by `*(rec+0x4a)` - `tmd_register(*(*rec+4), 0)`. Both are reached **indirectly** (battle state-handler dispatch), so a static cross-reference on `0x8007C018` finds no writer - which is why the install was long mis-assumed to live in an overlay. Dumps `funcs/800513f0.txt` / `800542c8.txt`.

`FUN_800513F0` also **derives the scripted-fight flag**. `ctx[+0x287]` is not read from anywhere: init computes it as `(DAT_8007BD60 >> 5) & 4` - bit `0x80` of the per-battle flags `FUN_801DA51C` raises for a formation row with a non-zero `record[+0]` - so its value space is `{0, 4}` and it means *this fight is scripted*, not *a counter-attack is pending* (that is `+0x288`). Every `FUN_801E295C` read of it gates on that meaning: the escape roll above, and two audio-duck arms plus the attack-return arm that a zero seed makes unreachable. The other thing init does per battle is load `bse.dat` into the runtime SFX descriptor bank ([`bse-dat.md`](../../formats/bse-dat.md)).

`FUN_800513F0` also clears the special-battle word `_DAT_8007BAC0` when it
holds exactly `0x200` and raises `0x200` - the Ra-Seru-forbidden bit - when
the formation's first monster is `0xAF` (`0x800519C0..0x80051A04`); its
sibling raiser is the formation roll `FUN_80051D84` (`0x8005200C..0x8005205C`,
the Rim Elm ambush). See
[battle.md](../../subsystems/battle.md#the-ra-seru-forbidden-bit-of-the-special-battle-word).

It also seats each party node's body radius `+0x58`, which the separation
pair `FUN_80051078` / `FUN_80050BB8` reads: `0x280`, overwritten with `0x400`
when the seat's roster id is 4 (Terra; `0x8005151C..0x80051538`). The engine's
separation pass takes the same pair and runs once a battle frame, since the
push reads no frame step ([battle.md](../../subsystems/battle.md)).

### `80020050`

**Flame / effect-texture atlas loader (SCUS).** Uploads PROT entry `0x366` (870 - the flame TIMs) into VRAM **twice**, via `FUN_8001fc00(0x366, 0, region, pass, …)` (a PROT-index→VRAM wrapper that dispatches `FUN_8003e8a8`, the TOC resolver). The destination VRAM region is set up by `FUN_80017888(0, 0xf000)` / `FUN_8001e54c(0, region, 0xf000)` (the `0xf000` argument recurs in both passes), then `FUN_80017b94` finalises the VRAM upload. It also calls `FUN_8002630c(hdr, body, vab_id, 1, partial)` - the libsnd VAB-bank upload helper (`SsVabOpenHead` / `SsVabTransBody` / `SsVabClose`, ignore-listed), so the effect loader installs the flame effect's associated **sound bank** alongside the texture atlas; it is not a second VRAM blit.

Gated on `_DAT_8007b868 == 0` (the same field-camera / mode gate `FUN_801dbe9c` reads). This is the VRAM blit site for PROT 870 - it is **not** loaded by the battle-bundle path `FUN_800520F0` (which pulls `0x367..0x36d`). See [`reference/open-rev-eng-threads.md`](../open-rev-eng-threads.md).

### `800421D4`

**Inventory add (find-or-insert):** `(id, amount) -> slot`. Scans the active window `gp[+0x2D2]..gp[+0x2D4]` of `_DAT_80085958` for an existing `id` stack; if absent, scans again for the first empty slot. Adds `amount` to the count, **caps the stack at 99**. BOUNDS NOTE: the **id write** `(&DAT_80085958)[slot*2] = id` (disasm `sb t0,0x1818(a0)` @ `0x800422BC`) is **unconditional and precedes the bound check** - only the count write at `+1` is guarded by `slot < gp[+0x2D4]`. When the window is full the second scan returns `slot == gp[+0x2D4]`, so the id byte is written **one slot past the window** (`0x80085958 + gp[+0x2D4]*2`) with the added item's id as the value. Whether normal play can reach a full-window add is a separate question; the helper itself does not bound the id store.

Callers - battle-loot reward writer `FUN_8004F0E8`, table item-give `FUN_8004AD80`, and the per-slot equip applier `FUN_801E5A08` (overlay 0897 - the `FUN_801D71F0` / `FUN_801D7210` dumps are its phantom `0xE818`-low prints, and nothing on the disc calls it) - do not visibly pre-check inventory room before the add, so the OOB is plausibly reachable via an item drop with a full bag (capture-confirm pending). NB this `FUN_801D71F0`/`_D7210` pair is the one earlier mis-cited as a "status-effect timer tick" on `FUN_80043048`; both are inventory item-give callers.

The full set of unchecked call sites (each a candidate full-bag trigger) is catalogued as `legaia_save::retail_inventory::AddHelperCaller`: battle-end `FUN_8004E568` (the unspent-item refund at `0x8004F380`, the drop at `0x8004F608`), shop buy-confirm `FUN_801C36B0` (variable quantity, catalog id `rec+8`), dead-slot Item refund in `FUN_801DABA4` (`actor[+0x1DF]`, `0x801DAC58`; catalogued under the stale name `CaptureItemPay` / phantom VA `801F138C`), one-shot minigame reward `FUN_801D0F60` (fixed id `0xCD`), and equip swap-back refund `FUN_8020E748`/`FUN_801E01F0`.

The from-scratch model surfaces the full-bag case as `AddOutcome::OobIdWrite { oob_target, written_id }`; the written byte is the added id and is **independent of quantity** (only the count store is guarded). Live confirmation probe: `scripts/pcsx-redux/autorun_inventory_oob_writer.lua` (watches `0x800859E8` for a store from the id-store PC `0x800422BC`).

### `8004E568`

**Battle-end reward resolution** (5984 B, spans `0x8004E568..0x8004FCC8`). The post-battle spoils routine: it accumulates the formation's gold into the party purse `_DAT_8008459C` (saturating cap `99999999`) and awards the item drop through the inventory-add helper `FUN_800421D4` (at `0x8004F608`), reading the active actor record at `gp[+0xA0C]` and gating on `gp[+0x332]`. It drives its multi-step sub-overlay loads through `FUN_80025358`. After dividing the monster XP pool by the alive-party count (`divu` at `0x8004F198`) it calls the **level-up applier `FUN_801E9504`** at `0x8004F34C` (`jal`, arg = active-party slot − 1) per surviving member.

The same per-member loop (`0x8004F1B8..0x8004F3D4`) floors a downed member's HP at 1 (`0x8004F390`), skips a Stoned one (`0x8004F248`), and after the level-up hands a standing member's unspent item back: `+0x16C != 0` (its turn never came) and `+0x1DE == 1` (Item committed) call `FUN_800421D4(+0x1DF, 1)` at `0x8004F380`. Port: `World::refund_unacted_items`.

The drop half (`0x8004F3D8..0x8004F5A0`) grants **at most one item per battle**: one `rand() % 100` per enemy seat against record `+0x49` (`+30` with Items Up), the last winning seat's `+0x48` decides, a seat whose actor has `+0x227` set is skipped, `_DAT_8007BAC0` skips the loop, and unless a seat reads 100 or Items Up applies a `rand() & 3` must be `0` (`0x8004F584`); nothing is granted at 99 held. Ported as `legaia_engine_battle_vm::battle_formulas::victory_drop_roll` - see [`battle-formulas.md`](../../subsystems/battle-formulas.md#the-victory-drop-roll).

**`FUN_8004F0E8`** - cited elsewhere as the "battle-loot reward writer" (e.g. the `FUN_800421D4` caller note above) - is an **in-body block address of this function**, not a separate entry; the reward writer's true entry is `0x8004E568`. The gold/EXP **scaling** (gold `>>1` per enemy + optional +25% ability bonus + halve; EXP `×3/4` then ceiling-split) is ported as pure kernels in `legaia_engine_battle_vm::battle_formulas` (`victory_gold_per_monster` / `victory_gold_finalize` / `victory_exp_per_member`), wired into `engine-core` `World::apply_battle_loot` / `apply_battle_xp`.

### `801E9504`

**Level-up applier** (overlay-resident; `(party_slot) -> void`). Operates directly on the persistent character record. Reads the static-SCUS per-level XP-delta table `&DAT_80076AF4` (u16), sums it to the current level, scales it (`(sum × 9999999) / 0x140FE` for `level < 0x11`, else `sum × 0x79`) with a per-character ± correction for slots 1/2, and runs a `do…while (threshold ≤ record cumulative XP)` loop (`sltu` at `0x801E9714` / `0x801E9F70`) - each iteration bumps the record level and applies one round of stat growth.

**Stat growth** grows 8 stats at record `+0x6E4..+0x6F4` from two static SCUS tables: the per-stat 98-entry curves at `DAT_800769CC` (`addiu s4,v0,0x69CC`, stride `0x62`, indexed by `level-1`) and the **per-character** parameter block at `DAT_80076918` (`addiu a0,a0,0x6918`, stride `0x3C`) - 8 contiguous 6-byte sub-records `{u16 start, u16 max, u8 jitter, u8 row}`, `start` = base stat (validated: Gala matches the new-game template on all 8 stats), `row` selects the curve. Per-level gain (`0x801E9758..0x801E97F8`) = `max(1, (max-start)×curve[row][level-1]/D + rand()%(2×jitter+1) − jitter)`, `D = 0x24C0` (AGL `0x18C0`), then caps (HP ≤ 9999, MP ≤ 999, AGL ≤ 0x118). The divisor `0x24C0` is the curve normalizer (each curve sums to `0x24C0`, so growth accumulates to exactly `max-start` by L99).

The canonical XP/growth source (supersedes the falsified `0x8007123C` / sin-LUT-slice readings).

**Validated** byte-exact against a single-level capture (Noa L2→L3: all 8 stat deltas within the core ± jitter band) - see [`subsystems/level-up.md`](../../subsystems/level-up.md) § Stat gains. Decoded structure in `legaia_game_tables::level_up_tables`; the engine drives all 8 stats from it (`LevelUpTracker::with_growth_tables` + `BootSession`, write-then-mirror into the live window). Only the per-level `rand()` jitter stream is left for a bit-exact port. Called from the reward resolver `FUN_8004E568` at `0x8004F34C`. Dump: `overlay_battle_action_801e9504.txt` (aliased into `overlay_magic_level_up` / `_magic_capture` / `_muscle_dome`).

### `801DD0AC`

**Summon / special-attack damage calculator** (battle overlay; 1028 bytes / 257 instr). `(u32 move_type, u8 attacker_slot, u8 defender_slot) -> i32 damage`. Resolves attacker/defender actors via the [8-slot actor table](../../subsystems/battle.md) `DAT_801C9370[slot]`. Two branches keyed on `attacker_slot`:

**`== 7` (summon path)** - roll = `rand % (INT@+0x168 + 1) + HP@+0x14c + DAT_801C9370[ctx+0x13]_INT * 2`; **`!= 7` (monster special attack)** - reads the `(i16)` power word `+0` of the 26-byte-stride move-power record at `0x801F4F5C` indexed by `move_type` (`move_type*0x1a + 0x801F4F5C`), folding `power` and `power>>2` terms with the attacker's INT/HP (the `+0x168` stat = record `+0x18`; `0x801DD18C..0x801DD2E4`). Both subtract a defender-mitigation term built the same way from the defender's INT/HP/DEF and `return roll - mitigation` (after `FUN_801ddb30` finalize).

**The player Seru-magic modules call this from their tick body, and eight of the eleven do.** Read off each module's own bytes at slot-B base `0x801F69D8`: PROT 0903 (`0x801F74AC`, baked `a0 = 0x12`), 0904 (`0x801F7D38`, `0x11`), 0906 (`0x801F7370`, `0x12`), 0908 (three sites - `0x801F76CC` `0x12`, `0x801F7C14` `0x10`, `0x801F7DF8` `0x12`), 0909 (`0x801F75F4`, `0x12`), 0910 (`0x801F887C`, `0x12`), 0912 (`0x801F8024`, `0x10`) and 0913 (`0x801F8444`, `0x12`) - every one with `a1 = 7`, then the clamp and `HP -= result`.

PROT 0910's site is **not** in its tick: the tick `0x801F69EC` calls the applier `0x801F81DC` from three `jal` sites, and that callee holds the roll, the cap and the `sh` to `+0x14C`. The three modules with no wrapper are PROT 0905 (Vera - restores `level * 0x20 + 0xE0`, clamped to `+0x14E - +0x14C`), PROT 0911 (Orb - restores `(level << 6) + 0x1C0` across the party row, plus a status cleanse) and PROT 0907 (Nighto - zeroes `+0x14C` outright or sets the confuse bits).

This **corrects** the earlier row here, which listed 0903 / 0910 / 0913 as heals, omitted 0909 entirely, and gave one inline formula `(power_byte << 5) + 0xE0` for all of them: only two of the eleven heal, and their two formulas differ (see [`formats/spell-table.md`](../../formats/spell-table.md#per-spell-damage-power-is-not-static-data---it-is-caster-state-derived)). The HP writer is the **tick**, not the spawn stager - a census taken over the stagers alone is what produced the "same function that spawns the parts" reading.

So summon "power" is caster/summon-state-derived, not a static per-spell scalar; the only true per-move power scalar is the `0x801F4F5C` move-power table, which feeds the monster special attacks - its id map leaves the basic-attack and Art id bands `0x08..=0x11` / `0x16..=0x18` unmapped, so it feeds neither melee, Arts nor player magic ([`battle-formulas.md`](../../subsystems/battle-formulas.md#roll---fun_801dd0ac)) - now located + parsed off the disc as `legaia_game_tables::move_power` (static battle-overlay data, PROT 0898 file `0x26744`).

`move_type` (`param_1`) is **not** the raw move id: it is `map[actor[+0x1df]]` from a 128-byte id→index map at `0x801F4E63` (the setup site `FUN_801DEA50` caches the resolved record at `ctx+0x1014`, and `FUN_801E09F8` passes `param_1 = byte_at(actor[+0x1df] + 0x801F4E63)`). The record's `+0` is power; `+0x04` seeds the action-timing counter `ctx+0x6c6`; `+0x0d` is a sound-cue id handed to `FUN_8004FCC8`. Joining the move-id space to the [spell table](../../formats/spell-table.md) labels the records: ids `0x25..0x74` = the named monster special-attacks (Tail Fire `0x27`, …), ids `0x04..0x1f` = the unnamed internal enemy-attack tiers.

The closed-form roll + scale stages of **both** branches are ported as pure kernels in `legaia_engine_battle_vm::battle_formulas` - the summon branch as `summon_predamage` and friends, the special-attack branch as `arts_attacker_roll` / `arts_bonus_roll` / `arts_physical_predamage` (defender roll shared); the `FUN_801DD864` scaler and `FUN_801DDB30` finisher it calls have their own rows below. Dump: `overlay_battle_action_801dd0ac.txt`.

### `801DD864`

**Damage-roll scale stage** (battle overlay; 716 bytes / 179 instr). `(byte attacker_slot, byte defender_slot, uint* atk_roll, uint* def_roll)`. Modifies the two rolls from `FUN_801DD0AC` in place. Resolves each side's element (party slot `< 3` → SC element byte `*(0x801F547F + DAT_8007BD10[slot])`; else the monster actor's `+0x1D`) and scales `*atk_roll *= affinity / 100` from the 8×8 byte matrix at `0x801F53E8` (`affinity[atk_elem*8 + def_elem]`; 100 = neutral, 200 = weakness, 0 = immune). Then applies the attacker's status bits `+0x16E` (`0x1` → 9/10, `0x2` → 7/10), the defender guard `+0x1DE == 4` → `*def_roll <<= 1`, and the defender's status bits the same way.

For the **summon** case (`attacker_slot == 7`) it adds the per-character magic-power tail `*atk_roll += *atk_roll * (power_byte - 1) >> 3`, with `power_byte` from the SC-block table `0x80084140 + char*0x414 + 0x729` matched against the cast spell-id at `+0x705`. Ported (affinity / status / magic-power helpers) in `legaia_engine_battle_vm::battle_formulas`. Dump: `overlay_battle_action_801dd864.txt`.

### `801DDB30`

**Damage-roll finisher / committer** (battle overlay; 3556 bytes / 889 instr). `(byte attacker_slot, byte defender_slot, uint* atk_roll, uint* def_roll, int flag)`. The deeply-coupled tail that turns the scaled rolls into committed battle state.

In order: per-element **resistance** bits read from the defender's SC ability words (`+0x6BC` / `+0x6C0` on the `0x80084140`-based record) halve the margin `*atk − *def` when the attacker's element index (`actor+0x1D`) matches the bit; a guaranteed `rand % 9 + 8` floor when `*atk ≤ *def`; the **summon power-percent re-scale** (`attacker_slot == 7`: `margin = margin * pct / 100`, `pct = table[(caster_char_id - 1) * 8 + attacker_element]` from the per-caster table at `0x801F5468` - PROT 0898 file `0x26C50`, parsed as `legaia_game_tables::element_affinity::ElementAffinity::summon_power`); the **9999 damage cap**;
the **spirit-gauge** fill at defender `+0x170` (`+ margin/4` or `/10` per `+0x6C0` bits `0x200`/`0x100`, clamped to 100) plus the death-flag (`+0x16E & 4`) instant-kill arm; MP-drain / spirit-field accumulators; and the Seru-magic side-effect stat-**debuff** switch on the summon record's element `*(DAT_801C9358 + 0x1D)` (percent staged by `FUN_801F3D3C` in `0x801F6960`) (cases 0..6 each shave a defender stat in `+0x15C..+0x16A` / `+0x150` / `+0x156` / `+0x158` by `stat * _DAT_801F6960 / 100`).

**Closed-form finalisation arithmetic ported** as pure kernels in `legaia_engine_battle_vm::battle_formulas`:
`damage_finish` (the six damage-rewrite stages - elemental-resistance halving / guard halve / `rand%9+8` floor / summon power-% scale / 9999 cap),
`spirit_gauge_fill` (the gauge accrual + the two gain-up bits), and
`summon_spell_xp_gain` (the **spell-XP accrual tail**, `attacker_slot == 7` only: the cast spell's slot in the caster record's `+0x13D` id list gains `damage * 12 / target_max_hp` per single-target hit / `* 4` group-target (the summon seat's `+0x1DD` at `8` or above at the hit, `0x801DE51C`, which a module can raise mid-cast), flat `12`/`4` on a kill, nothing from a target below 2 HP, into the `+0x8` u32 XP array - the XP `FUN_801E70BC` then checks; gates `_DAT_8007BAC0` no-reward + `_DAT_8007BDB8` unmodelled),
all unit-tested. The state-mutating tail (damage-popup accumulator, per-seat readout window, MP drain, the per-element stat-**debuff** switch) reads/writes ~20 battle globals and stays in the live battle context (see the `battle_formulas` boundary note). Dump: `overlay_battle_action_801ddb30.txt`.

### `801E295C`

**Battle action state machine** - `ctx[7]` dispatch, `+0x1DE` sub-state. 16 KB / 4099 instructions / 155 outgoing calls (the largest function in the battle overlay). Outer switch on `_DAT_8007BD24[7]` (the action-state cursor; 47 cases across bands `0x14`/`0x28`/`0x32`/`0x3C`/`0x46`/`0x50`/`0x5A`/`0x64`/`0x68`/`0x6E`); inner switch on `actor[+0x1DE]` (action category 0..5 = Martial-arts / Item / Magic / Attack / Spirit / Run). Reads battle actor pointers via `(&DAT_801C9370)[ctx[0x13]]`; ramps frame-timer at `ctx[+0x6D8]`; queues animations via `actor[+0x1DA]` and waits on `actor[+0x1D9]` to converge. Battle-end signalled via `DAT_8007BD71 = 0xFE`.

The global pseudo-action `case 0xFF` increments the battle-mode counter `_DAT_8007BD24[0x28A]` (the boss-phase gate the AI picker `FUN_801E9FD4` reads; ported as `engine-core::World::advance_battle_mode`). Cross-refs: `FUN_8004E2F0` (range/LOS, called from `0x14`/`0x16`/`0x19`), `FUN_80042558` ability bitmask (read indirectly via character record at `0x80084708 + (party_id-1)*0x414`), effect spawn via `FUN_801D8DE8` → `FUN_801DBF9C` → `FUN_801DFDF8`, pose driver `FUN_801D5854(actor, pose_id)` (~30 call sites). See [`subsystems/battle-action.md`](../../subsystems/battle-action.md). Captured from an action-menu-open save state as `overlay_battle_action_801e295c.txt`.

### `801E9FD4`

**Monster-AI action picker** (battle overlay 0898). The `overlay_magic_capture` /
`overlay_magic_level_up` / `overlay_muscle_dome` dumps at this address are the
same body, not a second routine - each of those images holds 0898 in slot A.
Called per monster from `FUN_801DABA4`. Generic core: a gate roll
`rand % (1 + nonzero_slots)` over the record's `+0x21..=+0x23` global magic
ids → physical strike, or a second roll `k` that walks the tag-`0x23` archive
entries to the cast (gated on MP `actor[+0x150]` vs `spell_table[id*0xC+3]`,
target by shape `spell_table[id*0xC+2] & 0x60`; a failed pass redraws). Then
the flee roll `FUN_801EC0DC` and a `switch` on `DAT_8007BD0C[slot]` that
overrides with scripted casts ([battle round loop](../../subsystems/battle-round-loop.md#monster-ai-fun_801e9fd4-action-picker--fun_801e7320-target-resolver)).
`DAT_8007BD0C[slot]` is the **per-slot monster id** (`FUN_801DA51C` copies the
encounter record's `[+4+slot]` ids into it), so each `switch` case is bespoke AI
for a specific monster id - not an abstract AI-type. Writes `actor[+0x1DD]`
(target/class), `+0x1DE` (action kind), `+0x1DF..` (chosen id / action chain
queue).

Some arms carry no literal cast id at all - they derive it from the monster id,
so one arm serves a whole sibling group and each member casts its own signature
spell. `actor[+0x1DF] = DAT_8007BD0C[slot] - 0x29` at `0x801EB814`, gated on the
battle-mode counter `ctx[+0x28A] % 3 == 2`; `= DAT_8007BD0C[slot] + 1` at
`0x801EB888`, gated on `ctx[+0x28A] & 1`, a `rand() & 3` roll and MP
`actor[+0x150] >= 0xC8`. Both write `+0x1DE = 2` (Magic) first, so the derived
byte is read as a [spell-table](../../formats/spell-table.md) id.

Generic core ported as `engine-core::World::pick_monster_action`; the per-monster-id switch + recent-target ring ported as `engine-battle::monster_ai` (`decide` / `apply_recent_target_ring`, over `MonsterAiState`). `overlay_battle_action_801e9fd4.txt`.

### `801EC0DC`

**Monster escape roll.** `(slot) -> bool` - the enemy-side mirror of the party
escape roll [`FUN_801E791C`](../../subsystems/battle-formulas.md#run--escape-roll---fun_801e791c),
called from the AI picker `FUN_801E9FD4`. Reads the same `ctx[+0x287]` no-escape
gate the party roll's failure arm tests and returns "no" outright when it is set.

```text
monster_sum = SUM over live monster slots:  maxHP + curHP>>1 + ATK
for each party slot:
    curHP == 0  ->  monster_sum <<= 1
    else        ->  party_sum += maxHP>>3 + curHP>>4 + ATK>>3
                    blocked |= record[+0xF8] & 0x400000
party_avg   = party_sum / party_count      +  (target.maxHP - target.curHP) >> 5
monster_avg = max(monster_sum / monster_count, (party_avg * 3) >> 1)
spread      = max(monster_avg - target.INT * 2, 1)
flee  iff   monster_avg + rand()%spread  <  party_avg + rand()%(party_avg + target.INT)
            and rand() & 7 == 0 and !blocked
```

Three things confirm the direction of the compare: a wounded monster
flees more easily (its own missing HP is added to the side it has to beat), a
winning monster flees less (each downed party member doubles the monster side),
and the blocking ability bit is `record[+0xF8] & 0x400000` = accessory-passive
index `0x36`, **No Escape** / Chicken Guard, whose in-game text is "enemies can't
escape" (see [`accessory-passive-table.md`](../../formats/accessory-passive-table.md)).
The flat `rand() & 7` gate makes a flee at most a one-in-eight event even when
the scores allow it. Stats are the actor block's ATK `+0x158` and INT `+0x168`
(see [`battle-formulas.md`](../../subsystems/battle-formulas.md)).

Ported as `engine-battle-vm::battle_formulas::monster_escape_roll`;
`see ghidra/scripts/funcs/overlay_battle_action_801ec0dc.txt`.

### `801DF570`

**Attack-approach distance clamp.** `(slot, requested) -> i16`. Resolves the
acting actor and its target (`+0x1DD`), takes the bearing between them through
`FUN_80019B28`, adds a half turn (`+0x800`, masked to 12 bits), and projects the
separation:

```text
d = |(|actor.x - target.x| * sin[a]) >> 12| + |(|actor.z - target.z| * cos[a]) >> 12|
r = requested
if d  <u r      { r = d }        // cap at the separation
if r  <u 3d/4   { r = 3d/4 }     // floor at three quarters of it
```

Each of the four magnitudes is its own `bgez`/`negu` pair - the coordinate
deltas are absolutised *before* the multiply and the two products *again* after
the shift, so one axis can never cancel the other. Both clamp compares are
**`sltu`**, and `requested` arrives sign-extended from a halfword, so a negative
request compares as a huge unsigned value and takes the cap arm rather than the
floor arm.

A clamp whose output is confined to `[3d/4, d]` cannot close the last quarter of
an approach on its own. This matters for the `0x19`
[approach softlock](../../subsystems/battle-action/state-table.md#state-table).

Ported as `engine-battle-vm::battle_approach`. Read the mapped image, not a dump: the
`overlay_0897` slice at this VA reports 94 instructions against the
battle-action image's 82.

### `8004AD80`

**The tag-8 commit raises the root-motion latch.** `+0x1DC` bit 3 is set by
the commit of an entry tagged `8` (`0x8004BF28..0x8004BF4C`), the last leg of
a downed party member's knockdown → entry `7` → entry `8` chain; entry `8` - the
downed kneel, root speed `0`, not a recover backstep - re-commits itself at each
natural end, and the knockdown's own commit clears `+0x1DC`. Engine
`world::battle::clip_ladder`; the full tag table is in
[battle.md](../../subsystems/battle.md#the-commits-clip-tag-ladder).

Its monster resolution is **unbounded** - `0x8004AF08` indexes the record's
spell-entry offsets by the staged clip, with no count test. The routine also does three jobs that
the name "anim commit" does not suggest, each read from the instructions.

*Arts banner selector.* It holds every writer of `ctx[+0x28B]`. The four
`sb ...,0x28b` sites on the disc are `0x8004ADDC` (adds `4` to a live non-zero
selector for the matching seat) and, in the `actor[+0x1DA] == 0x1A`
SpecialStarter arm, `0x8004B774` (`3`, when `ctx[+0x28D + slot]` is set),
`0x8004B80C` and `0x8004B87C` (`2`). They are not alternatives: `0x8004B774`
falls through to `0x8004B7D8`, whose read of the queue-builder side array
`0x801F6990` at `0x8004B804` is stored over the `3`. The four banner positions
are `1` NEW (build-starter mark), `2` HYPER (default), `3` MIRACLE and `4` SUPER
(super-starter mark); see
[`battle-action.md`](../../subsystems/battle-action.md#the-raiser-and-why-its-three-writes-are-not-alternatives).
An overlay-only sweep for the raiser finds nothing, which is how it read as
missing ([falsified](../re-do-not-re-walk.md#battle--arts--level-up)).

*Steal-result captions.* The disc's three `jal FUN_8003CB54`
sites are all here - `0x8004B2F8`, `0x8004B338`, `0x8004B60C` - each after a
`FUN_8003CA78` copy of a template formed at `0x80077A38` / `0x80077A4C` /
`0x80077A64`, with `FUN_8003CB54` appending the `0xC2` escape pair. The caption
is shown through `FUN_801D8DE8(0x5B)`.

*Sound-cue cursor.* The read of `+0x1F7`
at `0x8004AFD4` gates the store to the cue-track cursor `+0x1F6`
(`0x8004B05C`): a flinch, or a block under the party / first-cue gate,
re-staged while its window is up restarts at cue `1`, skipping its first
cue. It has no part in parrying or guarding. Engine
`world::battle::clip_ladder::recommit_cue_cursor`
([settled](../re-settled-threads/battle.md)).

### `801D84C0`

**Battle-result message build + teardown**, with `FUN_801DBB8C` as its opening
half. The four buffers are the result messages, not party-name labels: the two
arms copy (`FUN_8003CA78`) and append (`FUN_8003CAC4`) the pool strings at
`0x801F4C38..0x801F4CC4` in this image - a victory line with its spoils sentence,
a defeat line and the two escape outcomes. The pair is fixed by shared state: `FUN_801DBB8C` writes the label-actor
block at `0x801F4E08` (`+0x01 = 0x80`, `+0x00`/`+0x02` cleared), publishes the
active participant id minus one at `0x8007BB8C`, registers a text actor via
`FUN_8003541C(0, 0xC, 0, -0x92, 0x24, 0x8A, 0x90, 3)` and stores the handle at
`+0x04`; `FUN_801D84C0` ends by clearing `+0x01`, `+0x02` and that handle - and
notably **not** `+0x00`.

`FUN_801D84C0` forks on the *second* party slot's participant id
(`DAT_8007BD11`). Zero takes a solo arm sourcing every buffer from the first
slot's name; non-zero takes a roster arm that sources three of four from fixed
strings and locates each one's `0xC1` **name escape** with
`FUN_8003CBF8(buf, 0xC1, 1)` (`0x801D86A4` and siblings) - an offset, not a
width - storing `participant_id - 1` in the escape's operand byte. Every patch
reads the **first** seat, so a lone lead is named and a party is the lead's
team. Either way it then publishes the
four label buffers (`ctx+0xA9 / +0x129 / +0x159 / +0x189`) into the
screen-element placement table `0x80076C10`, resets **all three** party actors to `+0x1DD = 3` (target the
first monster) and `+0x1DE = 0` (Martial Arts), writes each portrait cell as
`participant_id + 0x32`, and anchors the panels by party size:

| Party size | Primary X | Secondary X |
|---|---|---|
| 1 | `0x72` | (not written) |
| 2 | `0x3F` | `0xA5` |
| 3 | `0x0C` | `0x72` |

A solo member sits centred and a pair splits outward, as the
field subsystem installer `FUN_801F1278` does with its three roster cells.

The name pointer agrees with the save record. Both arms resolve a member's name
as `0x8008459B + id * 0x414`, which is exactly
`0x80084708 + (id - 1) * 0x414 + 0x2A7` - the live character record's display
name at the offset [`save-record.md`](../../formats/save-record.md) documents.

Ported as `engine-battle-vm::battle_party_panel`. Read the mapped image: the
`overlay_0897` dump at `801D84C0` holds 212 instructions against the
battle-action image's 259, and the one at `801DBB8C` is a four-instruction
label-call slice leaving via `j 0x801EA7AC` rather than a function at all.

### `801CE844`

**Game-over overlay init.** PROT 0902 at slot-A base `0x801CE818`, entry = file
`+0x2C`; called by mode-18 `GAME OVER INIT` `FUN_80025B30` after
`FUN_8003EBE4(7)`. Retail-unreachable - nothing statically writes mode 18 - so
this is a dev harness, and worth having as the smallest complete example of the
overlay-init shape. Base pinned by the SCUS `jal`, the `+0x2C` prologue and
in-file string anchors (see the static-overlay map's 0902 row; its old slot-B row
was a `pointer_resolution` false positive -
[`static-overlay-pipeline.md`](../../tooling/static-overlay-pipeline.md)).

**Read it out of the `0902` image, not `0898`.** The VA falls inside the
battle-action image's footprint too, and the dump taken there reports `NOFUNC`
with a garbage decode window. The `0902` copy has the clean `addiu sp, sp, -0x58`
prologue: 193 instructions, 
`see ghidra/scripts/funcs/overlay_0902_xxx_dat_801ce844.txt`.

Three phases, and only the third is renderer-free:

1. **Reset + stream.** GPU/heap resets (`FUN_8001DAF8`, `FUN_8001DCF8`,
   `FUN_80058068`, `FUN_8001E3B8`, a `0x32000`-byte `FUN_80017888`), game mode
   `_DAT_8007B83C = 0x13` (GAMEOVER MODE), counter seed `_DAT_800840C0 = 3000`,
   and a `gameover.pak` load forking on `_DAT_8007B8C2` between the dev-host path
   (`FUN_8003E6BC`) and the retail CD path (`FUN_8003EB98(1, buf, 1)`).
2. **Pak walk.** A `[u32 tag][…]` chunk loop over the loaded pak, dispatching
   kind `1` to `FUN_800198E0` (per entry, plus a nested `[count][offsets]` table)
   and kind `2` to `FUN_80026B4C`. Host-side asset installation.
3. **The banner stager.** Nine fixed slots on a line, one child actor per
   non-blank slot, each seated through `FUN_80021B04` on a **shared** move record
   whose `model_sel` the loop rewrites per letter (`sh v0, 0x0(s5)` in the `jal`'s
   delay slot). `model_sel = glyph_byte - 0x3F`; scale `0x1000`; the child's
   `+0x60` takes the letter ordinal and `+0x54` the move-VM wait timer. The loop
   retires with `_DAT_8007B6F4 = 0x140`.

Two details of phase 3 come from delay slots and are lost in the C rendering. The
pen advance `addiu $s3, $s3, 0x1c2` sits in the blank test's delay slot, so it
runs on **every** slot including the skipped one - which is what keeps the two
words of the label evenly spaced rather than butted together. The stagger
accumulator `addiu $s1, $s1, 0xf0` sits inside the spawn arm, so the wait timers
count **letters**, not slots. The pen is symmetric about zero by construction:
nine slots at `0x1C2` from `-0x708` give `-1800..+1800`, centre slot on the
origin.

Phases 1 and 2 are a deliberate non-port - host emission (GPU state, heap, CD
reads, asset install) with no arithmetic of its own. Phase 3 is ported as
`engine-menus::gameover_banner`, which takes the label bytes as an argument rather
than carrying them.

### `801F30C4`

**Move-VM opcode `0x17` - the battle-side escape.** `(actor, mode)`. The first
argument is an actor: the caller is `FUN_80023070` case `0x17` and `mode` is that
instruction's single operand, making this the exact sibling of the field escape
`0x2F` ([`move-vm-overlay-ext.md`](../../subsystems/move-vm-overlay-ext.md)).
It seats **twelve child actors** - four iterations round the compass, three spawn
blocks each - on one of two static move-VM stager records in `0898`'s tail.

The span is `0x801F30C4..0x801F398C` - 563 instructions, ending exactly where the
cast audio-cue dispatcher `func_0x801F3990` begins (`0x801F3988` is the `jr ra`,
`0x801F3990` a clean `addiu sp, sp, -0x20`). **`disasm-overlay-fn.py` historically
could not read it**: that tool stopped at the first unconditional `j` and reported
18 instructions here, so use raw capstone over the mapped `0898` image at base
`0x801CE818`.

**The entry is one loop written twice.** A three-way fork on `mode` (`0`, `1`,
and a fall-through that returns immediately) reaches two loop bodies of 260
instructions each. Diffed instruction by instruction, twelve differ, and three of
those are only the loop-latch shape (arm `0` exits on `beqz` and jumps back, arm
`1` falls through on `bnez`). The nine real differences are three constants
repeated once per spawn block:

| | arm `0` | arm `1` |
|---|---|---|
| stager record | `0x801F5DA4` | `0x801F5D0C` |
| cosine divisors | `/48`, `/72`, `/96` | `/96`, `/144`, `/192` |
| tail offsets | `+0x70`, `+0xA8`, `+0x38` | `+0x30`, `+0x48`, `+0x18` |

Two exact relations follow: every arm-`1` cosine divisor is **twice** its arm-`0`
counterpart (the same magic multiply with one extra `sra`), and every arm-`1`
tail offset is exactly **3/7** of its counterpart. So `mode` selects the same
burst at a smaller radius, not a different effect.

Per spawn block: copy eight bytes from `actor[+0x24]` - the rotation triple - to
a stack scratch, fold `sin[angle] / 2^n` plus a bounded jitter into the scratch's
second halfword, call `FUN_80050ED4(actor + 0x14, scratch, record, scale)`, then
write `cos[angle] / d + jitter` to the child's `+0x3E` and a second jitter to its
`+0x98` (`sh v0, 0x18(s0)` after `addiu s0, s0, 0x80`). Block `0` indexes the LUTs
on the four cardinals (`sll $s1, $s2, 0xb`, unmasked); blocks `1` and `2` share
the diagonals (`(iteration * 1024 + 512) & 0xFFF` - only this arm masks), block
`2` reusing block `1`'s index register.

The jittered scratch halfword is `param_2[1]`, which `FUN_80021B04` masks to 12
bits into the child's `+0x96` - the rotation-LUT index move-VM op `0x03` reads.
The value **is** the child's heading, modulo the 4096-step circle.

**The scale argument is per block, not per arm.** Blocks `0` and `1` load
`actor[+0x72]` with `lhu` and pass `>> 1`; block `2` loads it with `lh` and passes
it unshifted (its `jal` delay slot carries `move $a1, $s5` instead of the `srl`).
Both arms agree, so blocks `0`/`1` spawn at half the parent's scale and block `2`
at full.

**Reciprocal divides: fourteen distinct (magic, shift, divisor) triples, all
verified against plain truncating division.** The shift is the part that gets
dropped: `0x2AAAAAAB` is `/6` read bare, `/48` with its `>> 3`, `/96` with `>> 4`
and `/192` with `>> 5` - all four appear in this one function. `0x88888889` is the
signed magic-with-add form (`mfhi`, `addu` the original, `sra 3`) and needs signed
arithmetic to reproduce; it is `/15`. All are used as `x - (x / d) * d` except the
three cosine divides.

<a id="the-two-records-and-how-the-burst-is-reached"></a>

#### Burst records and their caller

`0x801F5DA4` and `0x801F5D0C` are **move-VM stager records**, not tables:
`[i16 model_sel][u16 reserved][move-VM bytecode]`, the format
[`move-vm.md`](../../subsystems/move-vm.md#move-buffer-record-sources) documents
for every move-buffer source. Both are transform-node records terminating at op
`0x08` HALT, both run the same instruction sequence - a render-mode-2 child spawn
(op `0x23`) followed by a strictly alternating `WAIT_SET` / sprite-add strip - and
the two differ in **exactly one halfword**, operand 8 of that `0x23`, which lands
in the child's `+0xB2`. What `+0xB2` means under render mode `2` is open; the
ported actor tick names `+0xB0`/`+0xB2` for the mode-`5` SFX-emitter arm, which is
a different mode.

Each record is preceded in the tail by an 18-byte trigger of the shape
`WAIT_SET 0 / 0x17 <mode> / WAIT_SET 0 / HALT`, whose operand matches the arm
whose record follows one alignment word later (`0x801F5D90` → mode `0`,
`0x801F5CF8` → mode `1`). Those two addresses are cited on
[`level-up.md`](../../subsystems/level-up.md) as "binary animation tables passed
to particle spawner `FUN_80050ED4`" - they are neither tables nor direct callers
of the spawner. They are move programs, and it is the `0x17` inside them that
reaches it.

<a id="which-pass-the-children-first-tick-on"></a>

#### First tick of the children

The trigger and the twelve children are part-list nodes, and the list walk
`FUN_8002519C` reads a node's `next` before it calls the node's tick
(`lw s1,0x0(s1)` at `0x800251D8`), while the allocator appends every new node at
the list's tail. The effect spawner seats the trigger from a list-0 callback, so
the walk reaches it on the same pass: its part tick drains the `WAIT_SET 0`
(`0x80022B94..0x80022BA4` call the VM only once `+0x54` is negative), runs the
`0x17`, and the children land behind a trigger that is itself the tail. The walk
has already read that `next`, so on their seat pass the children draw what their
own seat run left - the first `SPRITE_ADD` frame, at the parent's point - and
take their first part tick a pass later. A `--retail-parts` film of
`battle_ropeway_party_gala_flying_knee_mid` holds it: trigger and children both
listed on one pass, the children at frame `0` (`+0xA8 = 0x00`) on the trigger's
position, frame `1` and one motion step out on the next, and the trigger halted
on that next pass. A child is then listed ten passes - eight frames, the pass
its `HALT` runs, and the pass the walk flags it `0x2000000` before unlinking it
(`FUN_800204A4`) - but draws on the first eight only: the part tick leaves for
its epilogue when the VM halted (`andi v0,v0,0x8` / `bne` at `0x80022BB4`),
before any draw, and the walk calls no tick on a halted node
(`0x800251E8..0x800252A8`).

The port queues the `0x17` with whether the caller's node had a successor
(`PendingBurst::reached`, from `ActorState::walk_successor`), and
`World::flush_battle_bursts` gives children of a tail caller only the seat run.

`FUN_80050ED4` is **not** a boundary either: it is decoded (
`see ghidra/scripts/funcs/80050ed4.txt`) - a 23-instruction scan of the 0x60-slot
pointer pool at `DAT_801C90F0` that forwards the same four arguments to
`FUN_80021B04`, sign-extending the low halfword of the fourth, stores the returned
actor pointer in the first null slot and returns it, or returns `0` when all 96
slots are taken. The port catalog carries it as subsumed glue.

Ported as `engine-vm::battle_burst`, including a record parser
(`BurstRecord::parse`) that slices an arm's record out of a supplied `0898` image
and walks its extent with the ported move-VM dispatcher rather than restating the
opcode sizes. The records are disc data; none of their bytes are reproduced, and
the structural claims above are asserted by the image-gated
`battle_burst_real_records` test.

### `80048A08`

**Battle per-actor draw.** `(actor)`. The per-frame draw for every battle actor (monster bodies, party, AND the player Seru-summon parts): loads the actor base matrix (`FUN_80026988`), runs the per-object rigid-TRS keyframe decoder `FUN_8004998C` (see [`monster-animation.md`](../../formats/monster-animation.md)), then for each TMD object composes a per-object Euler via `RotMatrixX/Y/Z` (`0x800461A4`/`629C`/`638C`) and emits through the cluster-A renderer `FUN_80043390`. Walks the actor `+0x44` mesh-table (`[u32 count, u32 group_desc_ptr[count]]`, 0x1C-byte group stride) and reads the monster-anim archive at `*(actor+0x4C)+0x88`.

**Per-object decisions.** The colour word `+0x74` and blend `+0x78` are
reloaded for each object (`0x80048BEC..0x80048C00`); for a party seat (`+0x5A
< 3`) they are overridden when the seated actor's `+0x16E` carries a Rot limb
bit and the object falls in that bit's range from the five-byte row at
`0x80077998 + (0x8007BD10[seat] - 1) * 5` (bit `0x08` `row[0]..=row[1]`,
`0x10` `row[2]..=row[3]`, `0x20` from `row[4]` up): R and G quartered, B
halved, blend `0xC00`. `+0x10 & 0x00800000` pushes every object `0x50`
ordering-table buckets deeper, `+0x72` is the render scale, and the leaf is
`FUN_8002735C` / `FUN_80029888` / `FUN_80043390` by `+0x42` / `+0x7A`. Unless
`+0x6A` is set the draw ends with a subtractive 24-segment ground-shadow disc
from `FUN_80028158` mode `1` (shape 0, XZ plane)
([`renderer.md`](../../subsystems/renderer.md#the-battle-per-actor-draw)).
Ported as `legaia_engine_battle_vm::battle_actor_draw` (`// PORT: FUN_80048A08`;
`anim_vm.rs` only cross-references it): both hosts apply the Rot limb dim, and
both draw the shadow disc (`engine-world-views::battle_draws::battle_ground_shadows`).

**Live trace - player Gimard "Burning Attack" cast (scenarios `gimard_summon_start`/`_visible`/`_burning_attack`, Vahn solo): this is the path that draws the summon - `FUN_80048A08`→`FUN_80043390` runs, while the summon-rotation candidate `FUN_801F7088` fires 0× and the move VM `FUN_80023070` only 2-3× (not a per-part driver). The player summon is posed exactly like a battle monster (per-object rigid TRS keyframes), NOT the move-VM / `FUN_801F7088` camera+local-Euler path. The draw's **rate** is one call per live actor per rendered frame; the "35-64×/frame" figure an earlier revision carried does not reproduce ([falsified](../re-do-not-re-walk/battle-casts.md#the-summon-draw-runs-35-64-times-a-frame)).** `see ghidra/scripts/funcs/80048a08.txt`.

### `801D02C0`

**Procedural battle ground grid.** Two GTE passes over a
`_DAT_1F8003F8 x _DAT_1F8003FA` cell grid, cell pitch `0x200`, sub-step `0x100`.
Grid origin is `x_min = -(w>>1) * 0x200` and `z_min = -(h>>1) * 0x200 - 0x200` -
centred in X, biased a whole cell toward the camera in Z.

Pass 1 `RTPS`-projects one probe per cell at `(x_min + 0x100 + col*0x200,
z_min + 0x100 + row*0x200)` and stores a class byte in the `0x1000`-byte buffer
`_DAT_8007B814`: `-1` when `IR3 + 0x200 <= 0` (behind the near plane), `0` when
that biased depth exceeds `0x6700` (too far), `1` otherwise. Pass 2 draws the `1`
class only.

Pass 2 `RTPT`-projects a **3x3 lattice** per visible cell (three rows of three at
the sub-step) and emits **four** `POLY_GT4` sub-quads - the cell subdivided 2x2 -
after a four-corner screen reject against `0x140 x 0xF0` (keep iff some corner is
inside each edge). Sub-quad `(row, col)` takes sub-tile `row*2 + col`, and the
four sub-tiles are the four `0x20 x 0x20` corners of the `(192..255)^2` UV window
in scan order (u rising with the column, v with the row), CBA `0x77C0`, tpage
`0x000D`, `0x34` bytes per prim.

Two readings this corrects. **The sub-tiling is deterministic**: a single 64x64
texture is stretched over one whole `0x200` cell as four quads - no cell picks a
single sub-tile and nothing about the choice is random. (The random corner mirror
does exist in the battle overlay, but it belongs to the *particle* scatter
`FUN_801E0080`, not here.) And **`Y` is the sign bit of `X`**: every vertex is
loaded as `mtc2 <x_word>, VXY<n>`, so the GTE's `VY` half takes the upper 16 bits
of the same sign-extended word - `0` for `X >= 0`, `-1` otherwise. That is the
exact sense in which the plane is "flat at `Y ~ 0`"; there is no per-cell Y.

The dump's C is not usable alone for this routine: it renders the GTE traffic as
`setCopReg`/`getCopReg` with raw immediates, drops which shifted scratchpad slot
each store lands in, and carries an
`Instruction at 0x801d06ec overlaps 0x801d06e8` warning where a branch delay slot
doubles as a jump target. Ported (CPU side) as `engine-battle-vm::battle_ground_grid`;
`see ghidra/scripts/funcs/overlay_battle_action_801d02c0.txt`.

### `801E0080`

This is the **effect-VM walker** ([`effect-vm.md`](../../subsystems/effect-vm.md)); the pools below are not disc data but a zeroed battle-heap slice driven by `efect.dat` scripts, and the pass cost increments once per live slot (a delay-slot `s6` bump at `0x801E0140` / `0x801E04AC`). The layout description stands:

**Battle-arena emitter-driven sprite scatter** (the former reading). Gated on `DAT_8007BD58 != 0` and
`DAT_8007BD71 == 0xFF` (battle live, no end signal). Two pools off the battle
scene buffer `_DAT_8007BD30`: 32 **emitters** at `+0x1010`, `0x1C` stride, and
128 **particles** at `+0x10`, `0x20` stride.

An emitter holds a spawn count (`+0x00`, zero = inactive), a spawn counter
(`+0x02`), a delay countdown (`+0x03`), a 12-bit heading (`+0x04`), a base
position (`+0x08`/`+0x0C`/`+0x10`) and a script cursor (`+0x18`). When the
countdown expires it scans the 128 particle slots for one whose `+0x00` is zero
and seeds it: type and lifetime from the definition the pointer table at
`_DAT_8007BD30+8` resolves, mirror flags from `rand() % 4`, the base position
copied through, the script's planar offset rotated by the heading (`>> 4`) and
its velocity pair rotated the same way (`>> 0xC`) - while the offset's Y is
*subtracted* scaled by `0x100` and the velocity's Y is copied unrotated.

Countdowns drain `-8` floored at zero. Positions integrate as
`pos += ((vel * script_speed * scene_scale) << 3) >> 15`. The two script advances
are **not** the same shape: the emitter reads its next delay byte at
`cursor + 1` *before* advancing 14 bytes, the particle advances 6 bytes *first*
and reads at the new `cursor + 1`.

The render pass emits one `0x28`-byte textured quad per live particle with a
brightness ramp: `total >> 3` is the fade-in length, below it the level is
`((steps+1) << 7) / ramp` and at or above it `((total - steps) << 7) /
(total - ramp)`, clamped at `0x80` by an **unsigned** `sltiu 0x81`. The level is
splatted into all three colour bytes and summed with `0x2E000000`. The mirror
bits are negative logic: with `mirror == 0` the *high* U lands in corners 0 and 2
and the *high* V in corners 0 and 1.

The whole emitter+particle update repeats: a pass that touched a live countdown
costs `1`, an idle pass costs `5`, and passes run while the accumulated cost is
below `DAT_1F800393`. Ported as `engine-vm::effect_vm` (the pool walk in `effect_vm/pool.rs`);
`see ghidra/scripts/funcs/overlay_battle_action_801e0080.txt`.

### `801F0450`

It is in overlay `0898`'s render tail, the `0x801F0000..0x801F8000` band -
a neighbourhood fact, not a property of this routine, which is why the
directory row above no longer carries those bounds. Two already-documented
neighbours share the band: `FUN_801EFE44`'s formation-recentre arm at `+0x48C`, and
`FUN_801F17F8`, the side-band streaming SM. Neither address appears anywhere in
this routine's own dump, and a row that cites one is offering somebody else's
bytes as evidence for this one.

**AI-side Arts command assembler** - the counterpart to the player queue-builder
`FUN_801EED1C`. Two arms, chosen by the character record's `+0xF8 & 0x2000` and
the actor's `+0x16E & 0x404`:

- **Bit set, status clear** - the auto-fill arm. Writes category `+0x1DE = 3`
  (Attack), rolls a target `rand() % monster_count + 3` and pushes it through the
  dead-target redirect `FUN_801DB124`, then loops: a stop roll (`rand() % 7 == 0`
  ends it), an index roll over the character's learned-arts list
  (`record[+0x185]` count, `record[+0x186 + i]` ids), and a floor test - a list
  entry below `6` for participant id `2` or below `4` otherwise is discarded and
  the slot re-rolled, otherwise `id + 0x1B` is appended. Stops at 15 entries.
- **Otherwise** - the pool arm. Scans arts commands `0x0C..=0x0F`, tracks the
  cheapest `+0x74` AP cost, gives each command a weight from a `8 -> 1 / 4 -> 2`
  ladder over two byte bands selected by the target monster's type byte
  (`+0x1E`: type `3` uses `..=0x10` and `0x16..=0x1A`, type `2` uses `0x11..=0x15`
  and `0x1B..=0x1F`, anything else leaves every weight at `8`), zeroes the weight
  when the command's guard mask at `0x801F672C` intersects the actor's `+0x16E`,
  and repeats the id that many times into a `0x10`-byte scratch. Then it draws
  uniformly from the scratch, refuses a pick the gauge `actor[+0x154]` cannot
  cover, consumes taken entries, and loops while the gauge still covers the
  cheapest cost.

So it is an action **producer** writing `actor[+0x1DF..]`, not a display builder -
which makes it the natural source of the observed AI-delegated multi-strike
streams (see
[`battle-action-helpers.md`](../../subsystems/battle-action-helpers.md#ai-delegated-0x380-party-members---what-is-and-isnt-pinned)).
The auto-fill arm's first instruction past the `+0x16E & 0x404` veto
(`bnez` at `0x801F0508`) is the `0x801F696C` special-trigger store at
`0x801F0518`, so that flag goes up for every slot the arm takes. The pool arm
runs only while the slot's Auto flag `ctx[+0x266 + slot]` is set
(`0x801F0704`) - the flag the command SM's Auto pick writes - so the pool arm
and its tail are the Auto command's queue builder.

**The art insertion tail** (`0x801F0B4C..0x801F1274`). After the spend loop
has written a run of direction swings, the tail walks the character's
art-animation bank (`*(DAT_801C9360[slot] + 0x58)`, `0xD0` stride) from
record `rand() % 5 + 0xB` (the `0x66666667` reciprocal with its high word
shifted once more, `sra a0,t4,1` at `0x801F0BB0` - not the `/10` an earlier
reading took it for) and splices learned arts' arrow strings over the end of
the still-free queue, paying out of a **local copy** of the Spirit gauge
`actor[+0x170]` that is never stored back. Each pass is gated on a
`rand() % 14 + 0x12` Spirit draw and two free slots; the per-arrow cost
(`0xB`, then `0xA`, then `6` from the fifth pass) is halved under record
`+0xF8 & 0x800` (`andi 0x800` at `0x801F0D00` - the routine's only test of
that bit, so the pool arm's AP budget is not halved); a `rand() % 100` roll,
a learned-list hit and a tier floor accept a record, whose arrows land as
`arrow + 0xB` at the region's tail. The pass-by-pass rules are in
[`battle-action-helpers.md`](../../subsystems/battle-action-helpers.md#the-art-insertion-tail-0x801f0b4c0x801f1274).

Ported as `engine-battle-vm::battle_arts_auto_combo`; the auto-fill arm raises the
flag through `battle_action::dispatch`, and the pool arm plus its tail
(`insert_arts`) run from `engine-core`'s `world/battle/auto_combo.rs`: the
command ring records the Auto pick (`BattleState::note_auto_attack_pick`),
`World::begin_round_execution` builds the queue once per round in seat order,
and the member's dispatch plays the parked queue.
`see ghidra/scripts/funcs/overlay_battle_action_801f0450.txt`.
