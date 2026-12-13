# Randomizer: loot and economy

Part of [the randomizer / disc patcher](../randomizer.md): keep-static items, drops, chests, shops, the casino, steals, fishing prizes and the Earth Egg threshold.

## Keep-static items

Progression / quest / key items are things the player needs in a predictable
place - door keys, garden-quest tools, letters, story books, one-off plot items.
The chest randomizer keeps the **full quest-item set** static by default, derived
from the disc rather than a short hand-list (`items::default_static_chest_items`
→ `item_price::quest_item_ids`): every **named, unsellable** item - the item
table prices quest/key/story items at `0`, the game's own "a shop never trades
this" marker - **minus** the handful of chest-found *equipment* pieces (the
Ra-Seru gear + Astral Sword) that ship price-0 only because they're never sold
but are real, randomizable gear.

This automatically covers every door/dungeon key, the egg/talisman/book
collectibles, the fishing rods, the casino cards, and the internal Ra-Seru
weapon-state template entries - no manual list to keep in sync with the game.
Buyable items (priced > 0, e.g. the Silver Compass accessory) are intentionally
left randomizable. A chest whose original item is in the set keeps that item, the id
is excluded from the shuffle multiset (so it can never move to another chest),
and it is dropped from the `random` fill pool (so it can't be placed into an
unrelated chest). If the item table can't be read, the randomizer falls back to
the curated `items::DEFAULT_STATIC_CHEST_ITEMS` subset. Override with
`--keep-static-items 0x9a,0x71,…` (decimal or `0xHH`), or pass an empty value
(`--keep-static-items ""`) to randomize every chest. The resolved set is recorded
in the run manifest.

Because an edit changes bytes *inside* an LZS stream, the whole touched stream
is re-packed, so the changed-byte count (and the PPF) is dominated by
re-compression churn, not by the gameplay delta - this is inherent to editing
compressed data, and every edit stays same-size. `--drops random` reads the SCUS
item table off the disc for the valid item pool; the other modes need no
external table.

## Equipment drops

`--equipment-drops` is **additive**: it grants one *extra* random piece of
equipment on a low per-battle chance (`--equipment-drop-chance N`, default 5%),
on top of the normal drop, which it never touches. A monster record has a single
drop slot, so no data edit can make a monster drop two things; the feature
patches the executable's reward routine instead. Every gameplay preset of the
in-browser patcher enables it; only "Vanilla" leaves it off.

Hook design: [internals](../randomizer-internals.md#equipment-drops).

## Treasure chests

A chest gives its item via the field-VM **`GIVE_ITEM` opcode `0x39`**, encoded
`[0x39, item_id]` - the item id is a **single inline operand byte** in the
per-scene field-VM script bytecode, not a per-scene table. (Pinned in the
dispatcher `FUN_801DE840` case `0x39` at `0x801E0448`: inventory-window setup
`FUN_8004313C` then add-by-id `FUN_800421D4(item_id, 1)`, PC += 2. The routine
printed `FUN_801D71F0` is not an add-item copy - it is the field overlay's
unreferenced per-slot equip applier `FUN_801E5A08` under a mis-based VA, and
its `FUN_800421D4` call is a refund. See
[script-vm.md](../../subsystems/script-vm.md).) The give sites live in the MAN
partition-1 per-actor interaction scripts (a chest is an interactable actor).

`chest::give_item_sites` finds them with a **dialogue-skipping opcode-aware
walk** - it walks each partition-1 record's interaction script from its true
entry PC with the field-VM disassembler ([`legaia_scene_formats::field_disasm`], moved
into Track 1 for exactly this reuse). A chest's give op almost always sits
**after** the inline dialogue that announces it ("There is a {item} in the
treasure chest!" → give → "{name} now has the {item}!"). That dialogue is a
stream of `0x1F`-lead glyph segments, not bytecode, so a decode error **at a
`0x1F` byte** is treated as a segment to skip (advance past `0x1F`, consume
glyphs to the terminating `0x00`, with `0xC?` top-nibble bytes as 2-byte
escapes per the dialog box-pack format), and decoding resumes - the
inter-segment control bytes (`0x24`/`0x25`/`0x48` Nop, `0x26` `JMP_REL`, `0x36`
`SCENE_FADE`, …) are genuine ops that stay in sync, so the walk reaches the
post-dialogue `0x39`. Any **other** decode error stops the walk, and each
record's walk is bounded to the next record's start offset, so it can never run
off into unrelated data and mis-read a `0x39` data byte as an op - never a naive
`0x39` byte scan. (An earlier walk stopped at the *first* `0x1F` instead of
skipping it, which silently missed the post-announcement give in roughly 85% of
sites - including every chest in a scene whose first interactable record opens
with dialogue, such as `keikoku`.) Multi-`0x39` runs are genuine multi-item
gifts (a 10× consumable chest, the fishing starter kit of a rod + several lures,
the Genesis-Tree Ra-Seru equipment sets), each `0x39 <id>` its own op.

**Display vs grant - the announcement names the item from a different byte.** A
chest's flavor text ("There is a {item} in the treasure chest!" / "{name} now has
the {item}!") renders the item *name* from a dialogue **item-name token** `0xC2
<id>`, which is a **separate byte** from the `0x39` give operand that actually
adds the item to the bag. Patching only the give operand grants the new item but
leaves the message reading the old one - verified in-game: the inventory receives
the new item while the chest still *says* the original (an `0xC2 <old_id>` token
sits resident in the loaded MAN right beside the patched `0x39 <new_id>`). Pinned
across the corpus: of every `0xC?` 2-byte dialogue escape in chest records, only
`0xC2`'s argument matches the give operand (the other escapes are character-name /
glyph controls), and 241 of 275 sites carry one (announcement + "now has"). So
`give_sites_and_display_tokens` recovers, per give site, the `0xC2` token offsets
in the same record whose id equals that site's give operand (routed to the
*nearest* give so multi-item-gift records map each token correctly), and
`SceneChests::set_site` rewrites the operand **and** those tokens together - flavor
text stays in sync with the grant. Sites whose dialogue doesn't name the item
(~34) simply have no token to sync.

Chest item ids are global inventory ids, so `apply::randomize_chests` reassigns
them **globally** across every site (`Shuffle` redistributes the existing
multiset, `Random` draws from the valid item pool), then recompresses each
touched MAN like the encounter path. A scene whose recompressed MAN overflows is
excluded from the shuffle pool entirely (determined iteratively), so its items
neither leave nor enter circulation and `Shuffle` preserves the global multiset
exactly. On the retail disc this is 275 give sites across 50 scenes (one scene,
too tight to re-pack, is skipped).

## Town shops (what stores sell)

A gold merchant's stock is **inline in the scene's field-VM script** (the MAN),
the same place chests and doors live - *not* a global table. Opening a shop is
field-VM **op `0x49` (`STATE_RESUME`)**, the multi-frame state machine that
drives the menu-request register `_DAT_8007B450`. Its sub-op-`0` inline payload,
for a shop, is `[u8 count][count× u8 item_id][ASCII name\0]` followed by the
shop's `0x1F` dialogue ("Welcome!", "Thank you!"). This was pinned from a live
PCSX-Redux capture standing in the Rim Elm Variety Store - its 10 item ids match
the curated [shop table](../../reference/gamedata.md).

`shop::SceneShops` finds sites by **scanning** the decompressed MAN for the
op-`0x49` sub-op-`0` shop signature - *not* by an opcode walk. A shop's `0x49` is
often gated behind a dialogue confirm-picker ("Buy them?") whose option-jump
table desyncs a linear disassembler before it reaches the op (Biron Monastery's
Corey vendor is the case that exposed this), so a walk silently misses those
shops. The scan doesn't care how the script reaches the op; false positives are
ruled out by strict record validation: the byte after the opcode must be `0x00`
(sub-op 0 - this alone rejects almost every stray `0x49`), the count is small and
non-zero, every id is non-zero, and the trailing shop name is a printable,
letter-initial, `0x00`-terminated string. The apply layer additionally passes a
SCUS "id names a real item" mask (`locate_with_items`), so an id that names
nothing can't anchor a false shop. `apply::randomize_shops` then reassigns the
item-id bytes **globally** across every town shop (`Shuffle` redistributes the
existing shop-item multiset, `Random` draws from the **sellable pool**),
same-size, and recompresses each touched MAN like the chest path.

**No quest items; chest gear gets a price.** The sellable pool is "items the game
prices `> 0`" (`item_price::sellable_pool`, read from the item table's per-record
price - `u16` at record `+2`, base `0x80074368`; see
[item-table.md](../../formats/item-table.md)). Quest / key / story items all ship at
price `0`, so this automatically keeps them out of shops - no hand-maintained
exclusion list. The flip side is that a handful of genuinely-equippable items are
normally *only found in chests* and so also ship at price `0` (the Ra-Seru
weapon/armor/shoe set + Astral Sword); `randomize_shops` first prices those
(`item_price::CHEST_EQUIPMENT_PRICES`, ~28800–55000 gold, approximated from the
nearest priced gear of the same type) with a same-size SCUS edit, so they're
non-free and part of the sellable pool. On the retail disc this is
34 shops (picker-gated vendors, duplicate scene clusters and per-story-phase
shop records included). `--shops shuffle|random`; read-only
`legaia-patcher shops` lists every shop's stock.

## Casino prize exchange

The **casino** prize list (redeem coins for prizes) is a different mechanism from
the gold town shops: it is a **static table** in the menu overlay's data segment
(`DAT_801e4518`), and it debits the casino **coin** bank (`_DAT_800845A4`), not
gold - which is how it's told apart from a gold merchant. It lives in **PROT
entry 899** (`0899_xxx_dat`, stored raw), file offset `0x15D00` (VA `0x801E4518`
under the overlay data-segment load base `0x801CE818`), as four `0x60`-byte
blocks of 8-byte `[u16 item_id][u16 story-gate][u32 coin-price]` records (the
high-value prizes carry a non-zero gate that locks them behind casino
progression). `casino::CasinoExchange` shuffles / randoms the whole records (so a
prize keeps its coin price and progression gate wherever it lands), a same-size
raw edit with no LZS. `--casino shuffle|random`; read-only `legaia-patcher casino`.
At runtime the prize-exchange UI is a menu-overlay session: it runs at
`game_mode 0x17` (the CARD/menu pair) with PROT 0899 resident in slot A, the
same hosting as the pause menu and the gold shop (see
[`subsystems/shop.md`](../../subsystems/shop.md)).

## Steal items (Evil God Icon)

What the player steals from a monster (Evil God Icon equipped) is a per-monster
entry in a **static `SCUS_942.54` table** at `DAT_80077828` - `[steal_chance_pct,
steal_item_id]` per 1-based monster id, item at `+id*2+1` (see
[steal-table.md](../../formats/steal-table.md)). It is **not** in the PROT 867
record. Because it's a plain executable table, an edit is the simplest of the
four: a single same-size byte overwrite of the item, applied straight to the
SCUS file via `DiscPatcher::patch_named_file` (the non-PROT sibling of
`patch_prot_entry`, built on `psx_iso::write::patch_file_logical`). No LZS
re-pack, no overflow, so nothing is ever skipped. `apply::randomize_steals`
reassigns the item for every stealable monster (`Shuffle` redistributes the
existing steal-item multiset, `Random` draws from the valid item pool) and
**preserves each monster's steal chance** - the item changes, the rate doesn't.
On the retail disc 189 monster ids carry a steal: the 185 with a PROT 867 record
and ids `187..190`, which have none. `legaia-patcher steals` lists the
current table (the audit surface).

## Fishing prize prices

The fishing minigame's prize counters (the **Buma** and **Vidna** ponds) sell
accessories and consumables for **fishing points** rather than gold. Each prize
is a 12-byte row `[u32 limit][u32 price][u32 item_id]` in the raw fishing
overlay (PROT entry **972**, `legaia_minigame_formats::fishing_exchange`). `--fishing-price
ITEM=POINTS` sets the `price` of every row granting `ITEM` (id in decimal or
`0xHH`) - e.g. `--fishing-price 0x6F=500` drops the Buma Water Egg from 20,000
to 500 points. The price is **both** the point cost and the "only appears once
you can afford it" gate (the top prize row is hidden until `price < points`), so
lowering it also makes the prize show up sooner. PROT 972 is a raw overlay, so
each edit is a same-size in-place `u32` write - no recompression. Multiple
prizes can be set at once (comma-separated or by repeating the flag), and
`legaia-patcher fishing` lists the current prizes and prices (with names). In
the browser patcher, the same edits live in the **Manual value edits** group as
`item=points` pairs.

> Verified by the `fishing_price_real` disc oracle: the Buma Water Egg row is at
> the parser's coordinate (PROT 972, offset `0x9874`, 20,000 points), a price
> edit lands as a same-size `u32` at exactly the targeted `price` fields, the
> patched overlay re-parses with the new price, re-applying the same value is a
> no-op, and an item no prize grants is refused.

## Earth Egg coin threshold

The **Earth Ra-Seru Egg** is *not* a row in the four-block casino prize table
([casino prize exchange](#casino-prize-exchange)); it is a **bespoke scripted exchange** in the
`koin1` scene's field-VM script (the MAN, retail PROT entry **543**). The Sol
Tower "Prize Counter" offers it only once the casino-coin bank clears a
threshold, then gives item `0x6E` and debits the coins. Two verified literals
drive it: the **gate** is a field-VM op-`0x4E` INVENTORY_CMP sub-op 11 (coin u32
compare) whose value is retail **99999** (`coins > 99999`, i.e. `>= 100000`),
and the **debit** is an op-`0x4C` nibble-E sub-5 add-coins of `-100000`. Retail
keeps `gate = price - 1`, `debit = price`.

`--earth-egg-price VALUE` sets both together so the repriced egg stays coherent
(require `VALUE` coins, remove exactly `VALUE`); `VALUE` is the coins required,
range `1..=8388608` (the debit is a signed 24-bit field). The threshold and
debit are same-size value swaps in the decompressed MAN, which is LZS-recompressed
and written back in place (the `koin1` MAN is zero-slack, but the re-packer fits
it). `legaia-patcher earth-egg` prints the current value. In the browser patcher
the field lives in the **Manual value edits** group.

> Verified by the `earth_egg_real` disc oracle: the gate is located in PROT 543
> at the retail shape (coins 100000 / gate 99999 / debit 100000, item `0x6E`,
> `GIVE_ITEM 0x39 0x6E` present); a price edit re-decodes to `gate = value - 1`
> and `debit = value`, changes only the threshold-half and debit bytes in the
> decompressed MAN, keeps every neighbouring descriptor + the touched sector
> EDC/ECC-valid, refuses `0` / over-range, and is a no-op on re-apply.
