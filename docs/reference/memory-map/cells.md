# RAM map: global and cell details

Part of [the RAM map](../memory-map.md): one section per global whose meaning needs more than a table row.

Full write-ups for the rows above whose detail outgrew a table cell. Linked from the section tables by **[details ↓]**.

## The camera re-query gate

The field's per-frame controller `FUN_801D1344` holds the only per-frame call
into the camera-zone query, at `0x801D17FC..0x801D1830`, and it is gated on
`_DAT_1F800394 & 0x400000`. With the bit clear the frame only eases
(`FUN_801DB510`) and clamps (`FUN_801DAA50`), so **a bare tile crossing never
re-queries the camera**; the block is held from wherever the player last crossed
a tile some *other* site queried.

The bit cannot arrive by accident. The word's per-mode reseed copies a `u16` out
of the mode table, so the whole upper half starts clear on every mode change, and
only a script raises it - ops `0x2E` / `0x2F` with operand `0x16`. Eight of the
disc's scenes carry such a site (`ropeway`, `station`, `tunnela`, `tunnelb`, `tunnelc`, `nilboa`, `nilboa2`, `noaru`). That makes "does this scene follow the camera
per frame" a property of the scene's own data rather than of the engine, which is
why a port must read it rather than pick a policy. The arms and the other seven
query sites are in
[`script-vm-menuctrl.md`](../../subsystems/script-vm-menuctrl.md#0x4c-nibble-0x380x3e---the-camera-zone-arms).

The ease-and-clamp pair itself sits behind a second gate in the same routine:
the local raised at `0x801D1648` when `_DAT_1F800394 & 0x10000` is up, or at
`0x801D16C0` when the player's `+0x10 & 0x80000` (the movement lock) and the
word's `0x400` are both clear. With it down (`beq s3` at `0x801D17DC`) the frame
calls only the shake `FUN_801D9D30`, so a locked player - a conversation, a sit,
a scripted walk - holds the camera where the lock found it, focus included. The
ease writes the focus (`0x801DB820`) only when the player moved, so a player
carried while locked leaves the focus behind until it next walks.

## `0x1F80035C` - the floor-elevation ladder

Sixteen signed heights, indexed by the low nibble of a collision byte. Three
things install a ladder and three read one. It is not an "inverted-Y mirror
table", and it is at `0x1F800314 + 0x48`, not at `0x1F800314`.

**Writers.** Scene entry: `FUN_8003AEB0` copies the MAN header's sixteen
**negated** `short`s from `_DAT_8007B898 + 2`. Script: field-VM op `0x4C`
nibble-9 sub-`0xE` rewrites the whole ladder, subs `0..2` set one rung
oscillating through `FUN_801DDE34` -> `FUN_801DA930`, and sub-`0xF` retires the
oscillators. The fishing bring-up `FUN_801CF070` seeds its own sixteen rungs
descending `-0x20 * n` from `0x1F80037A`, so a fishing venue does not inherit
the field scene's ladder.

**Readers.** The object/actor spawn iterator `FUN_8003A55C`, the bilinear
ground sampler `FUN_80019278` (which is what makes it a *height* table - its
other two inputs are the actor's X and Z), and the bulk terrain-cell emitter
`FUN_801F89B8` at `0x801F8A7C`.

The nibble-9 arm's own write-up is in
[`script-vm-menuctrl.md`](../../subsystems/script-vm-menuctrl.md#nibble-9-is-the-floor-height-ladder-not-a-fade).

## `0x8007B83C` - the front-end mode chain

Six stores carry a cold boot from the logo to the field, and each one lives in
the handler that hands off - there is no table field naming the next mode. A
trace that samples the mode word once, early, sees `0x10`; the title screen
runs under `0x17`.

| Store site | Writes | Meaning |
|---|---|---|
| `0x8001D5B8` | `0x10` | READ INIT - one frame of logo initialisation |
| `0x801CEC94` | `0x11` | the `init.pak` hand-off, in a `jal` delay slot |
| `0x801CF4D4` | `0x16` | (the alternate arm at `0x801CF4E4` is the dev CONFIG route on the entry word) |
| `0x80025974` | `0x17` | **CARD** - the mode the title screen actually runs under (`li v0,0x17` at `0x8002596C`) |
| `0x801DFC00` | `0x02` | MAIN INIT, from the menu overlay PROT 0899's NEW GAME arm |
| `0x80025E50` | `0x03` | MAIN - field per-frame |

See [`boot.md`](../../subsystems/boot.md).

## `0x80085958` - Item inventory

Mechanism-first treatment (the window, the helper family, the design intent, the folklore): [`inventory.md`](../../subsystems/inventory.md).

The array is save block `+0x1818`, on a 2-byte stride `(id, count)`; stacks cap at 99. The read / consume / merge accessors (`FUN_80042310`/`_42EE0`/`_42F4C`/`_423E0`/`_43048`) all scan and write within the active window `gp[+0x2D2]..gp[+0x2D4]` and fully bound the slot index on `gp[+0x2D4]`. The `Have 99 Items` cheat targets the count bytes over `0x80085958..0x800859E8`, which is that cheat's 72-slot general-item **page**, not an engine bound.

**The active window is context state, installed by `FUN_8004313C`** - the sole `SCUS_942.54` writer of either halfword (11 callers; `FUN_800423E0` calls it before normalizing). It branches on the party-member count at save block `+0x454` (`0x80084594`):

| members | window installed |
|---|---|
| `0` | none - the previous window stays intact |
| `1` | story flag 20 (`FUN_8003CE64`) set: `[0, 256)`; clear: the half chosen by `0x80084598` - `[128, 256)` when nonzero, else `[0, 128)` |
| `>= 2` | `[0, 256)`, no flag test |

The length also lands in `gp[+0x2D6]`, so `gp[+0x2D4]` is only ever `128` or `256`. A mid-game battle state with a three-member party reads `3` at `0x80084594`, `(start, end, len) = (0, 256, 256)` and 160 contiguous occupied slots.

**The menu has no raw-index sort / swap primitive.** Across the item-menu overlay (`overlay_menu.bin`, all 129 functions via `dump_menu_inventory_refs.py`) one routine writes the array directly: the Throw Out confirm `FUN_801D8734` zeroes the selected slot's id and count itself (`sb zero` at `0x801D88FC` / `0x801D8910`, see [`inventory.md`](../../subsystems/inventory.md)). Every other inventory op calls the SCUS helpers, passing item ids or helper-returned slots.

**The add helper stores the id before its bound check.** In `FUN_800421D4` the id store at `0x800422BC` precedes the guard and only the count store is guarded (see [`functions.md`](../functions.md)), so a full-window add writes the item id **one slot past** the window, at `0x80085958 + gp[+0x2D4]*2`. With `FUN_8004313C`'s only two `end` values that is `0x80085A58` (`end = 128`) or `0x80085B58` (`end = 256`) - the latter the first byte past the save block, where the sound-driver work area begins. It is not `0x800859E8` (save block `+0x18A8`), which is only the end of the 72-slot cheat page.

A hit on the `pc=0x800422BC` store is not out-of-window evidence by itself: it executes on *every* successful add, and the free-slot scan before it exits either at the first `id == 0` slot (ordinary, in-window) or at `i == end` (the primitive). Captured writes of `id=0x9C` at `0x800859E8` (casino prize exchange) and `id=0xD0` at `0x800859EA` (equip-unequip) are consecutive slots 72 and 73 - the ordinary id store for a bag whose first free slot was 72.

**The primitive is unreachable through the retail add call sites in normal play.** A `[0,256)` window holds at most 255 distinct ids (the merge pass keys on the id byte, `0` is the empty sentinel), so a hole always remains and the free-slot scan exits in-window; the half-windows are a transient solo phase whose real item population is well below 128. Only a non-add path (debug menu / cheat / crafted save) can force the `i == end` exit. See [`re-settled-threads.md`](../re-settled-threads/title-boot-overlays.md#full-window-item-add-oob-reachability).

A memory-safe model of this accessor family, with the primitive surfaced as `AddOutcome::OobIdWrite { oob_target, written_id }`, lives in [`legaia_save::retail_inventory`](../../../crates/save/src/retail_inventory.rs).

## `0x8007C018` - Global TMD pointer table

Installer `FUN_80026B4C @ 0x80026BA8` is the *sole* writer, across SCUS and every world-map overlay ([`find_addr_materializer_dat_8007c018.py`](../../../ghidra/scripts/find/find_addr_materializer_dat_8007c018.py)). Every populated entry `[0..DAT_8007BB38]` is a post-fixup Legaia TMD: magic `0x80000002`, flags = 1, `group_count` at `+0x8`, group-descriptor array (`0x1C`-byte stride) at `+0xC`.

Only asset-dispatcher cases `0x02` / `0x09` reach `FUN_80026B4C`. The type-`0x05` slot-4 bank does **not** install into `DAT_8007C018`, so the slot-4 outer-pack signature is absent from steady-state RAM.

A settled **field-scene** state (scene `dolk`, `game_mode 0x03`, scene id `0x3c`) holds 143 entries:

- `[0..4]` - 5 character-mesh TMDs. Disc source: PROT 0874 `befect_data` section 0, byte-equality verified; see [`world-map-overlay.md` § Disc-side source of `[0..4]`](../formats/world-map-overlay.md#disc-side-source-of-04).
- `[5..142]` - 138 **scene-pack** TMDs, the scene's field-file TMD pack, installed as one contiguous pack by the single descriptor walk `FUN_80020224` → `FUN_8001f05c` case 2 → `FUN_80026B4C`. The `0x8011xxxx` addresses in it are TMDs from that pack, not slot-4 bodies.

A mid-load state (the `geremi` field scene, scene id `0xa5`) shows fewer installed entries. Entries past `DAT_8007BB38` are stale pointers from the previous game state, and no consumer reads them.

Consumers: `FUN_801F69D8` (world-map top view), `FUN_80021B04` / `FUN_80024D78` (SCUS actor allocators), `FUN_801D77F4` (overlay actor allocator), `FUN_801D8280` (table walker), `FUN_8001E890` (per-pack count override), `FUN_8001EBEC` (per-party-member group-descriptor patch - the equipment-conditional mesh swap for 3 party slots at `DAT_8007C018[DAT_8007B824 + 0..2]`).

## `0x80076C10` - one table, three names

Three subsystems index this array, each under its own name: a battle **pose-slot array**, the party-panel **publish target**, and the Muscle Dome's **element layout table** / "battle HUD block base". All three cite the same base and the same `0x18` stride; they are one table. Prefer "screen-element placement table".

A record is a **screen-element placement**, not a pose. `FUN_801D5778` clones a record and writes `dst[+0xA] = src[+0xA] - 0x140`; `0x140` is 320, the PSX display width, so the field it shifts is a **screen X** and the operation is the slide-in idiom "place this element one screen to the left". The initialised data agrees: `+0x0A`/`+0x0C` carry a second x/y that goes negative (e.g. `-44`) where `+0x02`/`+0x04` do not, and `+0x14` is either null or a pointer into the `0x8007B6xx` gp-pool band.

| Offset | Field |
|---|---|
| `+0x00` / `+0x01` | element id, seat A / seat B (usually equal; records 41 / 42 carry them byte-swapped) |
| `+0x02` / `+0x04` | seat A x / y |
| `+0x06` / `+0x08` | content width / box height (shared by both seats) |
| `+0x0A` / `+0x0C` | seat B x / y - the pair `FUN_801D5778` pushes by a screen width. "From / to" is the safe name: the plaque, chip and panel families park at B, record 42 parks at A |
| `+0x0E` / `+0x0F` | kind, seat A / seat B |
| `+0x10` | `13` on the framed-window and roster rows (kinds `0x03` / `0x07` / `0x44`), `0` elsewhere; no spawn arm reads it |
| `+0x12` | zero in all 103 records |
| `+0x14` | content **string** pointer - measured by the rendered-width kernel `FUN_80035F04` into `+0x06`; the battle name plaque points it at the acting actor's display-name buffer `actor+0x1BC` (not an animation descriptor) |

`+0x08` is not one constant: `0x0C` is the 12-pixel line height of the plate-run family (name plaque, party status bar, command chips), while the roster panels carry `50` and the framed windows `120` / `42` / `28` / `26`.

The record is a **two-seat pair**: `FUN_801D8DE8` has one spawn arm per seat (`0x801D92E8` for A, `0x801D935C` for B, chosen by `mode & 1`) and arms the glide `FUN_801DB7B0` toward the seat it did not spawn from. Three movers copy records around the table: `FUN_801D5718` (land: seat B into both seats), `FUN_801D5778` (launch: seat B pushed `-0x140`), `FUN_801D57E8` (clone). Records 41/42 (`+0x3D8` / `+0x3F0`) are the pair `FUN_801D5854` shifts inline: 42 inherits 41's string, width and seat-B x; 41 takes `actor+0x1BC`, is measured, and is re-seated at centre x 232 with a right clamp at 304 and a park at 328 or beyond.

The array holds **103 initialised records**, `0x80076C10..0x800775B8`; parser `legaia_ui_formats::screen_elements`, disc-gated oracle `crates/ui-formats/tests/screen_elements_real.rs`. The disc bytes bound the extent. It is not 200 records to `0x80077ED0`: index 129 is `0x80077828`, the per-monster [steal table](../../formats/steal-table.md), so 129 is a hard ceiling, and the placement shape itself stops at 103 - every record below keeps all four coordinates within `+/-416` while record 105 already carries `-1000`.

A record is a **content box**, and the chrome around it is derived rather than stored - `pen = (x, y - 2)` and `plate = (x - 8, y - 6)` sized `(w + 16, 20)`. [`battle.md`](../../subsystems/battle.md#one-placement-record-derives-every-plate) has the packet evidence and the per-surface table.

## `0x8007B8C2` - build-mode (dev/retail) loader selector

This halfword is the single most-consulted build-mode switch in the executable.
Every one of its 40 read sites is an `lh` (signed halfword) at `0x8007B8C2`, and
every one splits the same way:

- **`!= 0` - retail.** Open by PROT-TOC index from the in-RAM table at
  `0x801C70F0` (`FUN_8003E8A8` + `FUN_8003E800`, or `FUN_8003EB98`).
- **`== 0` - dev.** Open by filename through `FUN_800608F0`, whose entire body
  is `break 0x103` - a PsyQ dev-station host trap. Retail hardware cannot
  service it, and the `h:\` paths it opens are not on the disc.

Read sites include the `FUN_8001FD44` scene-change packet
([`subsystems/asset-loader.md`](../../subsystems/asset-loader.md)), field
locomotion's streaming read
([`subsystems/field-locomotion.md`](../../subsystems/field-locomotion.md)), the
battle-data archive open at `FUN_8003E8A8(0x365)`
([`subsystems/battle.md`](../../subsystems/battle.md)), and the world-map overlay
pool fill ([`formats/world-map-overlay.md`](../../formats/world-map-overlay.md)).

**Retail boots with the halfword at `1`.** `main()` (`FUN_80015E90`) writes it
once during cold-boot init:

```
80015f00  jal  0x8003F084      ; body is `jr ra` / `addiu v0,zero,0x1` - returns 1
80015f04  nop
80015f08  sh   v0,0x5aa(gp)    ; gp = 0x8007B318, so EA = 0x8007B8C2
```

`FUN_8003F084` is a two-instruction leaf that returns the constant `1`
unconditionally, and `0x80015F00` is its only caller - a stubbed-out build-mode
predicate the dev build presumably returned `0` from. The store is **gp-relative**,
so a sweep for only the absolute `lui 0x8008` / `-0x473e` form finds no writer (see
[`tooling/ghidra.md`](../../tooling/ghidra.md#decompiler-artifacts-that-have-produced-false-claims)).

The flag is **not** established by BSS zero-init: `SCUS_942.54`'s PS-X EXE header
carries `b_addr = 0, b_size = 0`, so the BIOS clears no BSS for this executable
at all (see [Static work area](gp-globals.md)). The boot-time store is the only thing that sets it. Live save states
agree: the halfword reads `1` in all 60 captured states, across field, battle,
world-map, stock-disc and randomized runs.

The companion in-game debug-menu enable `0x8007B98F` is **not** stripped. It has no *byte-granular* reader because
it is byte +3 (MSB, little-endian) of the 32-bit debug-mode word `_DAT_8007B98C`,
and that word is the consumer surface - statically pinned at `FUN_8001822C` plus the
resident field-overlay gates. Poking `_DAT_8007B98F = 1` brings up the debug menu on
SELECT+triangle in the NA retail build. See
[`re-settled-threads.md`](../re-settled-threads/title-boot-overlays.md#_dat_8007b98f-is-byte-3-of-the-debug-mode-word-_dat_8007b98c).
None of the 557 catalogued GameShark / Pro-Action-Replay codes in
[`legaia-cheats`](../cheats.md) target `0x8007B8C2` or `0x8007B98F`.

**Not reachable from the script-VM flag ops.** The field-VM SET/CLEAR/TEST flag
ops (`0x50`/`0x60`/`0x70` → `FUN_8003CE08`/`_CE34`/`_CE64`, shared with the move
VM) write `(&DAT_80085758)[(int)idx >> 3]` (`sra`, i.e. arithmetic shift) into
the single fourth flag bank at `0x80085758`. The field-VM dispatcher constructs
`idx = (opcode & 0x8F) << 8 | operand` in full-width registers - always positive,
max `0x8FFF` - so its window is `[0x80085758, 0x80086957]`. The move-VM widget
wait-op instead reads its flag operand as an **i16**, whose sign-extended
negatives reach down to `0x80085758 - 0x1000 = 0x80084758`. Neither window
includes `0x8007B8C2` (it lies below both lower bounds) - there is no
out-of-bounds flag-index path from script bytecode to the build-mode selector or
the debug-menu enable. A from-scratch engine should treat both as build-time
constants and keep its flag-bank writes bounded.

## `0x800797D8` - the callback stack

`ResetCallback` (`FUN_8005FF20`) clears `0x800797D8..0x8007A83F` word by word at boot and points the PsyQ interrupt-callback stack at its top, `0x8007A7F0`.

- The stack is `0xFDC` bytes. The lowest non-zero byte in 274 of 275 library states is `0x8007A570`, about 640 bytes of use.
- The floor below that is zero on the disc and in every state. Because the block is cleared at boot, code placed there has to be copied in at run time, after `ResetCallback`; bytes patched into the image do not survive.
- The cheat-derived `0x8007A6BC` row (the acting character's HP/MP scratch) falls inside the used part of this stack.

## `0x8007B64A` - the battle stage id

The byte selects which boss-stage image the battle loader pages into slot B.

- **Reader.** The `0x8005269C` site hands the slot-B pager `FUN_8003EC70` this byte `+ 71`, and the pager's index is `a0 + 895` with no upper clamp, so `2` / `3` page PROT `0968` / `0969` and `0` skips the load.
- **Value writers.** The field entity tick `FUN_801DA51C` clears it at `0x801DA69C` and writes `1` at `0x801DA6A8` when system flag `0x19` is set; battle latches `3` at `0x801E6D2C`.
- **Zeroing sites.** SCUS `0x80046E74` / `0x800557AC` / `0x80056114`, field `0x801DA69C`, and both stage images at `0x801F7120` (PROT 0968 and 0969) when the module hands the flow back.

Every access is `gp`-relative, so an absolute-address sweep sees none of them.

## `0x8007B6F8` - the kingdom-TMD prefix offset

The count of party-character TMDs that precede the kingdom-bundle (scene) TMDs in `DAT_8007C018`. Three consumers add it to a model index:

- The world-map dispatcher does `DAT_8007C018[(actor_kind8 + DAT_8007B6F8) * 4]`, which shifts world-map actor-kind indices past the party prefix.
- The scripted motion VM's op `0x0E` uses it as the low-operand model base (the high-operand base is `0x8007B824`).
- Field-VM `4C D8` reads it as a halfword (`lhu s0, -0x4908(v1)` at `0x801E2DE0`) and adds its model operand, so that operand is a **scene-bank** index ([`script-vm-menuctrl.md`](../../subsystems/script-vm-menuctrl.md#the-model-operand-is-a-scene-bank-index)).

Writers: `FUN_80020118` (field-load entry; resets to 0) and `FUN_8001E890` / `FUN_8001E928` (set to `DAT_8007B824 + *player_pack_count`).

## `0x8007B9D4` - the PROT 0874 section-0 buffer

The pointer to the decoded character pack. Its readers are `FUN_8001E890`'s decode arms and the model-pack registrar at `0x8001EAFC`, which takes the pack count off `+0x00` with no clamp and `jal`s `FUN_80026B4C` once per word offset.

It names the same heap block in 97 of 98 catalogued states. In the battle states it reads as another allocation, because the battle load reuses the block - but the registrar is never *entered* over a reused block, because its `gp+0x6AC` gate (`0x8007B9C4`) is reset first ([settled](../re-settled-threads/battle.md)).

## `0x8007BAC0` - the special-battle restriction word

Any set bit suppresses gold, EXP, drop, steal, absorb, spell XP and a granted monster flee ([settled](../re-settled-threads/battle.md)). Bit `0x100` also gates `0x801E7978` / `0x801E7B40`.

Two writer families:

- **SCUS battle init**, keyed on the first enemy monster id (`0x800519FC`; `0x8005200C` on map `0xC` / `0x15`).
- **The arena, seeding the word whole.** `FUN_801CEA6C` stores zero at `0x801CEB8C` and then `0x101` / `0x111` / `0x321` at `0x801CEBA0` / `0x801CEBB4` / `0x801CEBC8` on story flags `0x536` / `0x537` / `0x538`, last match winning. All three seeds carry `0x100`, the top one `0x200`.

## `0x8007BAC8` - the BGM request id

Four `sw` sites disc-wide, all in PROT 0897 and all `gp`-relative, so only a `gp`-relative sweep reaches them:

| Site | Writer |
|---|---|
| `0x801E012C` | field-VM op `0x35` sub-1 |
| `0x801E0254` | field-VM op `0x35` sub-9 |
| `0x801EAD1C` | the dev menu's `BGM CALL` row, installing a sound-test table id |
| `0x801D6844` | a conditional `sw $zero` inside the per-scene field initializer `FUN_801D6704` |

So the scene **loader clears** the id and the script installs it. The value `0x1000` is a park sentinel: the resolver compares against it at `0x8002454C` and copies the pending index onto the loaded-index barrier, skipping the load.

## `0x8007BD0C` - the formation cell

The cells run `0x8007BD09 + seat`, so seat 3 (monster 0) is `0x8007BD0C`.

- The AI picker `FUN_801E9FD4` switches on the cell (`0x801EB73C`), so each case is bespoke AI for one monster id. `see ghidra/scripts/funcs/overlay_battle_action_801e9fd4.txt`.
- The same body indexes the PROT 0898 179-arm `jr` table at `0x801CF1CC` with it (`lbu(0x8007BD0C + $s7) - 4` at `0x801EA9FC`, bound `0xB3`) and writes it back at actor `+0x1DE`.
- The battle draw tick `FUN_800480D8` reads `0x8007BD0D` as `gp+0x9F5`, zero meaning a lone monster.

## `0x8007BD24` - battle context fields

Offsets into the battle context block the pointer names (the battle-actor / AI ctx block):

| Offset | Field |
|---|---|
| `+0x07` | the action-state cursor the whole battle keys on |
| `+0x9` | the pending-SFX write counter |
| `+0x13` | active slot |
| `+0x27` | the steal latch, set by `FUN_8004AD80` at `0x8004B3E4` and cleared at each strike chain's exit (`0x801E3A84` in `FUN_801E295C`) |
| `+0x276` | the side-band applier's stage byte, written by `FUN_801DABA4`, `FUN_801E295C` and `FUN_801F12D0`; both CD-XA cue arms (`FUN_8004FCC8` and `FUN_8004FE5C`) test it. Not a tutorial flag |
| `+0x279` | module phase byte while a capture-class [cast module](../../subsystems/cast-module.md) is paged |
| `+0x28A` | battle-mode counter |

## `0x8007BDD8` - the field clip base writers

- The pad controller `FUN_801D01B0` is the main writer (`0x801D0424..0x801D04A4`): idle `2`, walk `1`, run `3`, `99` under `0x8007B6A8`.
- The hop phase machine `FUN_801D2298` writes `6` / `7` / `1`.
- `FUN_801D1EC4` writes `2` on one arm (`0x801D21AC`).
- The system channel's `FUN_80039B7C` stores `2` every field tick at `0x80039D94`, after the settle has read the base, which is why the player idles whenever the pad step is skipped ([`field-locomotion/clip-base-settle.md`](../../subsystems/field-locomotion/clip-base-settle.md#retail-capture-of-the-base-writers)).

## `0x800917B0` - the SPU address table

`FUN_800265E8` seeds the table as words (`sw` at `+0x4` .. `+0x2C`), as the values above `0xFFFF` require:

| Entries | SPU address |
|---|---|
| `[0]`, `[10]` | `0x1010` |
| `[1]`, `[5]` | `0x10010` |
| `[2]`, `[6]` | `0x33010` |
| `[3]` | `0x60010` |
| `[4]`, `[7]` | `0x65010` |
| `[8]` | `0x6C810` |
| `[11]` | `0x6F010` |

Entries 10 and 0 share a base, so the credits bank (`0x1010..0x641C0`) lands over the resident SFX banks of slots 0 to 3 but short of slot 4 / 7.

## `0x801C6ED8` - the CD-XA clip table

Each of the 34 slots is `[CdlLOC][u32 byte_len]`: `+0x0` is the 4-byte BCD-MSF `CdlLOC` disc start, `+0x4` the length, and zero marks an empty slot.

- **Fill.** `FUN_801CFA78` (PROT 0895 `init.pak`) sprintf-generates `\XA\XA%d.XA;1` per slot and stages `[BCD-MSF][size]` via the ISO9660 lookup `FUN_8005DBB4`. No XA LBA is stored absolutely, so the table survives a disc relayout.
- **Read.** The XA cue starter `FUN_8003D53C` converts the entry through `msf_to_lba` (`FUN_8005C42C`) and drives the CdSync-callback state machine `FUN_8003D764`, which issues `CdlSetfilter {file 1, chan}` per cue. See [`cutscene.md`](../../subsystems/cutscene.md#xa-channel-selection).

## `0x801F696C` - the special-trigger flag

Three sites set the flag to `1` after `FUN_801EED1C` clears it at its head (`0x801EED88`):

- the Miracle arm (`sw` at `0x801EF5B8`, the delay slot of the `j` at `0x801EF5B4`);
- the Super tail match (`0x801EFBD4`);
- `FUN_801F0450` at `0x801F0518` - the head of its **auto-fill** arm, the first instruction past the `+0x16E & 0x404` veto, not its art insertion tail - so it is raised for every party slot that arm takes.

Its one reader, `0x801E3840`, gates the strike loop's per-frame swing drift for a clip that carries a header byte (port `swing_drift`). That reader is what makes Miracle-before-Super ordering observable. See [`battle-action.md`](../../subsystems/battle-action.md).

## `0x1F800393` - the per-frame tick byte

The frame pacer is the block at `0x80016E4C` inside `FUN_80016B6C` (`see ghidra/scripts/funcs/80016e4c.txt`).

- **Vsync-locked leg:** `sb v0,0x393(at)` at `0x80017068`.
- **Measured leg:** picks `1` / `2` / `3` / `4` against the elapsed-time thresholds `0xF1` / `0x1FF` / `0x2D1` at `0x80017124..0x8001715C`, then caps the result against `_DAT_8007B9D8`.

Readers: op `0x4A` `WAIT_FRAMES`; the `0xFFFF` sentinel in op `0x4C` nibble-C sub-B/C; and the title-attract countdown at `0x801EF16C`, which subtracts it every tick ([`boot.md`](../../subsystems/boot.md#tick-function)).

## `0x1F800394` - the transient flag word

The **lower 16 bits** are re-seeded on every mode switch from `mode_table[_DAT_8007B83C].param` (`+0x14`; the table row is `(&DAT_800707A0)[_DAT_8007B83C * 0x18]`) by `FUN_8001DCF8 @ 0x8001E17C`, the word's sole non-RMW writer ([`save-screen.md`](../../subsystems/save-screen.md)). The upper half therefore starts clear on every mode change.

| Bit | Meaning |
|---|---|
| bit 0 | kingdom-overworld flag (own row in the scratchpad table) |
| bit 1 (`0x2`) | the frame's full-screen fill: the frame-begin driver `FUN_8001698C` latches it into `gp+0x3B4` (`0x800169E0..0x800169F8`), and while that word is set the frame-end driver `FUN_80016B6C` links one `GP0 0x60` rectangle at `(0, 0)` the size of the screen words `0x1F80038C` / `0x1F80038E`, in the colour bytes `0x80083F5D..0x80083F5F`, into the ordering table's last slot (`0x80016FA8..0x80017030`). Set in every play state the execution census runs; it is a mode `param` bit, not a debug switch |
| `0x800` | the play-time counter's gate: the frame-end driver adds the frame step to `0x80084570` while it is set (`0x80016ED0..0x80016EFC`; `GameMode::play_counter_runs`) |
| `0x40` | scene-transition pending, set by the scene-change packet `FUN_8001FD44`. Not a "dialog active" lock |
| bit 22 (`0x400000`) | the [camera re-query gate](#the-camera-re-query-gate) |
| bit 23 | forks op `0x34` sub-0 (own row in the scratchpad table) |
| `0x01000000` / `0x02000000` | gate op `0x4C` nibble-4 sub-9's tristate dispatch |
