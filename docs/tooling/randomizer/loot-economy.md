# Randomizer: loot and economy

Part of [the randomizer / disc patcher](../randomizer.md): keep-static items, drops, chests, shops, the casino, steals, fishing prizes and the Earth Egg threshold.

## Keep-static items

The chest randomizer leaves progression items where they are: door keys, garden-quest tools,
letters, story books and other plot items that the player needs in a known place. The set is
derived from the disc (`items::default_static_chest_items` → `item_price::quest_item_ids`). It
holds every named item that cannot be sold, which the item table marks with a price of `0`, except
the few pieces of equipment that also have price 0 because they are only found in chests (the
Ra-Seru gear and the Astral Sword).

This covers every door and dungeon key, the egg, talisman and book collectibles, the fishing rods,
the casino cards and the [Ra-Seru stages](../../formats/equipment-table.md#ra-seru-stages). Items with a price, such as the
Silver Compass accessory, are randomized. A chest whose original item is in the set keeps it, and
the item is left out of both the shuffle and the `random` pool, so it never appears in another
chest. If the item table cannot be read, the curated `items::DEFAULT_STATIC_CHEST_ITEMS` subset is
used.

`--keep-static-items 0x9a,0x71,…` (decimal or `0xHH`) replaces the set, and an empty value
(`--keep-static-items ""`) randomizes every chest. The resolved set is recorded in the run
manifest.

## Monster drops

`--drops shuffle|random` reassigns the item that each monster drops. `random` reads the SCUS item
table off the disc for its pool (`items::valid_item_pool`: every named item except the
[Ra-Seru stages](../../formats/equipment-table.md#ra-seru-stages), which are named but are not items;
random steals and chests share it); the other modes need no external table. An edit changes bytes
inside an LZS stream, so the whole stream is re-packed. Most of the changed bytes, and most of the
PPF, come from the recompression. Every edit stays the same size.

## Equipment drops

`--equipment-drops` gives one extra random piece of equipment on a low chance per battle
(`--equipment-drop-chance N`, default 5%), in addition to the normal drop. A monster record has a
single drop slot, so this cannot be done by editing data; the feature patches the executable's
reward routine. Every gameplay preset of the browser patcher turns it on.

Hook design: [internals](../randomizer-internals.md#equipment-drops).

## Treasure chests

`--chests shuffle|random` reassigns the contents of treasure chests and other item gifts. Item ids
are global, so the pass works across every site on the disc. On the retail disc that is 275 sites
in 50 scenes; one scene is too tight to re-pack and is skipped.

### Where a chest's item is stored

A chest gives its item through the field-VM `GIVE_ITEM` opcode `0x39`, encoded `[0x39, item_id]`.
The item id is one inline byte in the scene's field-VM script, in the MAN partition-1 interaction
script of the chest's actor. The dispatcher `FUN_801DE840` handles it in case `0x39` at
`0x801E0448`: inventory-window setup `FUN_8004313C`, then add-by-id `FUN_800421D4(item_id, 1)`, PC
+= 2. (The routine printed as `FUN_801D71F0` is the field overlay's unreferenced per-slot equip
applier `FUN_801E5A08` under a wrong base address, and its `FUN_800421D4` call is a refund. See
[script-vm.md](../../subsystems/script-vm.md).)

Several `0x39` ops in a row are one gift of several items: a 10× consumable chest, the fishing
starter kit of a rod and lures, the Genesis Tree's Ra-Seru equipment sets.

### Finding the sites

`chest::give_item_sites` walks each partition-1 record's interaction script from its entry PC with
the field-VM disassembler ([`legaia_scene_formats::field_disasm`]). The give op usually follows
the dialogue that announces it ("There is a {item} in the treasure chest!" → give → "{name} now
has the {item}!"), and that dialogue is text and not bytecode, so the walk has to skip it:

- A decode error at a `0x1F` byte is the start of a text segment. The walk consumes glyphs up to
  the closing `0x00`, reading bytes with a `0xC?` top nibble as 2-byte escapes, and then resumes
  decoding. The control bytes between segments (`0x24`/`0x25`/`0x48` Nop, `0x26` `JMP_REL`, `0x36`
  `SCENE_FADE`, …) are real ops and stay in sync.
- Any other decode error ends the walk, and each record's walk stops at the next record's start,
  so a `0x39` data byte is never read as an op.

A walk that stopped at the first `0x1F` would miss most sites, including every chest in a scene
whose first record opens with dialogue (`keikoku`).

### The item name in the dialogue

The dialogue takes the item's name from a separate token, `0xC2 <id>`, so changing only the give
operand would grant the new item while the text still named the old one. 241 of the 275 sites have
such tokens, for the announcement and the "now has" line; the other 34 or so do not name the item.
Across all chest records, `0xC2` is the only `0xC?` escape whose argument matches the give
operand; the others are character names and glyph controls.

`give_sites_and_display_tokens` finds, for each give site, the `0xC2` tokens in the same record
whose id equals the operand. In a gift of several items each token goes to the nearest give.
`SceneChests::set_site` rewrites the operand and those tokens together.

### Assigning items

`apply::randomize_chests` reassigns the ids across every site (`Shuffle` redistributes the
existing set, `Random` draws from the valid item pool) and recompresses each MAN it changes. A
scene whose recompressed MAN does not fit is removed from the shuffle pool, repeating until
everything fits, so `Shuffle` preserves the global multiset.

## Town shops (what stores sell)

`--shops shuffle|random` changes what gold merchants sell. On the retail disc there are 34 shops,
counting vendors behind a dialogue choice, duplicate scene clusters and separate stock per story
phase. `legaia-patcher shops` lists every shop's stock.

A shop's stock is inline in the scene's field-VM script (the MAN), like chests and doors. The shop
opens through field-VM op `0x49` (`STATE_RESUME`), the state machine that drives the menu-request
register `_DAT_8007B450`. Its sub-op-`0` payload for a shop is
`[u8 count][count× u8 item_id][ASCII name\0]`, followed by the shop's `0x1F` dialogue ("Welcome!",
"Thank you!"). The layout was confirmed on a live capture in the Rim Elm Variety Store, whose 10
item ids match the curated [shop table](../../reference/gamedata.md).

`shop::SceneShops` scans the decompressed MAN for that payload. A disassembler walk misses some
shops: the op can follow a dialogue choice ("Buy them?") whose jump table puts a linear decoder
out of step, as at Biron Monastery's Corey vendor. The scan rejects false matches by checking the
whole record. The byte after the opcode must be `0x00`, which alone rejects almost every stray
`0x49`; the count must be small and non-zero; every id must be non-zero and name a real item in
the SCUS table (`locate_with_items`); and the name must be printable, start with a letter and end
in `0x00`.

`apply::randomize_shops` then reassigns the ids across every shop (`Shuffle` redistributes the
existing shop items, `Random` draws from the sellable pool) at the same size, and recompresses
each MAN it changes.

The sellable pool is every item with a price above 0 (`item_price::sellable_pool`, the `u16` at
record `+2` of the item table, base `0x80074368`; see
[item-table.md](../../formats/item-table.md)). Quest, key and story items have price `0`, so shops
never sell them. The gear that is normally found only in chests (the Ra-Seru weapon, armor and
shoe set and the Astral Sword) also has price `0`, so `randomize_shops` first gives it one
(`item_price::CHEST_EQUIPMENT_PRICES`, about 28800–55000 gold, taken from the nearest priced gear
of the same type) with a same-size SCUS edit.

## Casino prize exchange

`--casino shuffle|random` rearranges the prizes that casino coins buy. Whole records move, so a
prize keeps its coin price and its progression gate. `legaia-patcher casino` lists the current
table.

The prize list is a static table in the menu overlay's data segment (`DAT_801e4518`), and the
exchange debits the casino coin bank (`_DAT_800845A4`) instead of gold. It is in PROT entry 899
(`0899_xxx_dat`, stored raw) at file offset `0x15D00` (VA `0x801E4518` under the overlay
data-segment load base `0x801CE818`), as four `0x60`-byte blocks of 8-byte
`[u16 item_id][u16 story-gate][u32 coin-price]` records. The high-value prizes have a non-zero
gate that locks them behind casino progression. `casino::CasinoExchange` edits it at the same
size, with no LZS. At runtime the exchange is a menu-overlay session at `game_mode 0x17` (the
CARD/menu pair) with PROT 0899 resident in slot A, like the pause menu and the gold shop
([`subsystems/shop.md`](../../subsystems/shop.md)).

## Steal items (Evil God Icon)

`--steals shuffle|random` changes what the player steals from each monster with the Evil God Icon
equipped. Each monster keeps its steal chance; only the item changes. On the retail disc 189
monster ids can be stolen from: the 185 with a PROT 867 record and ids `187..190`, which have
none. `legaia-patcher steals` lists the current table.

The steals are in a static `SCUS_942.54` table at `DAT_80077828`,
`[steal_chance_pct, steal_item_id]` per 1-based monster id, with the item at `+id*2+1`
([steal-table.md](../../formats/steal-table.md)). Each edit is a single byte written to the SCUS
file through `DiscPatcher::patch_named_file` (the equivalent of `patch_prot_entry` for named
files, built on `psx_iso::write::patch_file_logical`). There is no LZS re-pack, so nothing is ever
skipped. `apply::randomize_steals` does the assignment (`Shuffle` redistributes the existing
items, `Random` draws from the valid item pool).

## Fishing prize prices

`--fishing-price ITEM=POINTS` sets what a prize costs at the fishing counters (the Buma and Vidna
ponds), which sell accessories and consumables for fishing points. `ITEM` is an id in decimal or
`0xHH`; `--fishing-price 0x6F=500` lowers the Buma Water Egg from 20,000 to 500 points. Several
prizes can be set by separating them with commas or repeating the flag. `legaia-patcher fishing`
lists the current prizes and prices. In the browser patcher the option is in the Manual value
edits group, as `item=points` pairs.

The price also decides when a prize appears, because the top prize row is hidden until
`price < points`; a lower price makes the prize show up sooner. Each prize is a 12-byte row
`[u32 limit][u32 price][u32 item_id]` in the raw fishing overlay (PROT entry 972,
`legaia_minigame_formats::fishing_exchange`), and the option writes the `price` of every row that
grants `ITEM` in place.

The `fishing_price_real` disc oracle checks that the Buma Water Egg row is at the parser's
coordinate (PROT 972, offset `0x9874`, 20,000 points), that an edit changes only the targeted
`price` fields and re-parses with the new price, that re-applying the same value changes nothing,
and that an item no prize grants is refused.

## Earth Egg coin threshold

`--earth-egg-price VALUE` sets how many casino coins the Earth Ra-Seru Egg costs (retail 100000),
range `1..=8388608`. The exchange then requires `VALUE` coins and removes `VALUE`.
`legaia-patcher earth-egg` prints the current value, and in the browser patcher the field is in
the Manual value edits group.

The egg is not a row of the [casino prize table](#casino-prize-exchange). It is a scripted
exchange in the `koin1` scene's field-VM script (the MAN, retail PROT entry 543): the Sol Tower
"Prize Counter" offers it once the coin bank passes a threshold, gives item `0x6E` and debits the
coins. Two literals set the price:

| Literal | Op | Retail value |
|---|---|---|
| gate | op-`0x4E` INVENTORY_CMP sub-op 11 (coin u32 compare) | 99999 (`coins > 99999`, i.e. `>= 100000`); always `price - 1` |
| debit | op-`0x4C` nibble-E sub-5 add-coins, a signed 24-bit field | `-100000`; always `-price` |

Both are changed at the same size in the decompressed MAN, which is then recompressed and written
back in place. The `koin1` MAN has no slack, but the re-packer fits it.

The `earth_egg_real` disc oracle checks that the gate is in PROT 543 at the retail shape (coins
100000 / gate 99999 / debit 100000, item `0x6E`, `GIVE_ITEM 0x39 0x6E` present); that an edit
decodes to `gate = value - 1` and `debit = value` and changes only those bytes of the decompressed
MAN; that every neighbouring descriptor and the EDC/ECC of each touched sector stay valid; that
`0` and over-range values are refused; and that re-applying changes nothing.
