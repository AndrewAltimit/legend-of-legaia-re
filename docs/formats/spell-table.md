# Spell table

A static table in `SCUS_942.54` with one 12-byte record per spell id. It gives every cast its MP cost, target shape, display name and menu description, and its first two bytes route the cast to the battle code that performs it. Party Seru magic, Ra-Seru summons and named monster attacks all share this one id space, which is also the id space the [move-power table](move-power.md) is keyed by. It carries **no damage value**: a summon's damage comes from battle state ([below](#per-spell-damage-power-is-not-static-data---it-is-caster-state-derived)).

| Fact | Value |
|---|---|
| Stats base | `DAT_800754C8 + id * 0xC` |
| Name-pointer base | `DAT_800754D0 + id * 0xC` (the same records, viewed at `+8`) |
| Extent | 190 records, ids `0x00..=0xBD`; ends where the description-pointer table `0x80075DB0` begins |
| Readers | battle-action SM `FUN_801E295C` states `0x28` / `0x3C` ([battle-action.md](../subsystems/battle-action.md)); menu info window `FUN_801D2E74` |
| Parser | `legaia_game_tables::spell_names` (crate `game-tables`); CLI `asset spell-names <SCUS> [--json]` |
| Engine mirror | `legaia_engine_battle::retail_magic` |
| Confidence | Confirmed (byte-pinned against the executable; disc-gated `spell_names_real`, `spell_catalog_disc`) |

```mermaid
flowchart LR
    id["spell id (actor +0x1DF)"] --> rec["record = 0x800754C8 + id*0xC"]
    rec -- "+0 class" --> band{"cast class"}
    band -- "0x32" --> summon["summon band, PROT 903.. module"]
    band -- "0x14" --> plain["plain cast band"]
    band -- "0x63" --> cap["capture class: PROT 935 + byte +1"]
    rec -- "+3" --> mp["MP cost"]
    rec -- "+2" --> tgt["target shape"]
    rec -- "+4" --> desc["description via 0x80075DB0"]
    rec -- "+8" --> name["name pointer"]
```

What a higher id resolves to is in [Reading past the extent](#reading-past-the-extent).

## Record layout (12 bytes, stride `0xC`)

| Offset | Size | Field | Meaning | Confidence |
|---|---|---|---|---|
| `+0` | u8 | cast class | selects the battle-action band ([below](#cast-classes-record-byte-0)) | Confirmed |
| `+1` | u8 | sub-index | within the class; the cast-module key for capture-class casts | Confirmed |
| `+2` | u8 | target shape | side + single / all ([below](#target-shape-2)) | Confirmed |
| `+3` | u8 | MP cost | deducted from actor `+0x150` | Confirmed |
| `+4` | u8 | description index | into `u32 string_ptr[]` at `0x80075DB0`; `0` = none | Confirmed |
| `+5` | 3 | padding | zero for every record | Confirmed |
| `+8` | u32 | `name_ptr` | pointer to the display-name C string | Confirmed |

A player Seru spell's display name opens with an **icon escape** (`0xCE`, an
operand, a space) before the ASCII name. The operand
indexes the dialog font's escape table
([dialog-font.md](dialog-font.md#escape-table-0x80074050)): `0x14..=0x1A` are
the element plates, so Gimard (`0x81`) carries `0xCE 0x14`, the fire plate,
which is the authoring `^A` the preprocessor `FUN_80036514` expands. Every
surface that copies the raw name draws the plate in front of it - the battle
banner's `<spell>'s magic level increased.` (element `0x65`) and the Seru
absorb line (`0x59`). The parser stores the operand as `SpellEntry::icon` and removes the code from `name`; the port's banner code adds it again as `^X`
(`World::spell_banner_name`), which `engine-ui::battle_hud_chrome` expands.

<a id="the-1-byte-has-two-readers-and-one-of-them-is-not-the-pager"></a>

### Module byte (`+1`)

The battle-action commit also copies the `+0` / `+1` pair into `actor[+0x1E8]` / `[+0x1E9]` for every non-Item category (`0x801E3B70..0x801E3CB0`), where it selects the cue group for the cast ([battle-action.md](../subsystems/battle-action.md)). The two readers below are the ones that dispatch a module on `+1`.

The pager `FUN_8003EC70(record[+1] + 0x28)` is the reader this page's
capture-class section describes. The **second** reader is the battle image's
cast-tick dispatcher `FUN_801F2160`, which loads the acting actor's queued id
`actor[+0x1DF]`, indexes this table at `id * 0xC`, takes `+1`, bounds it with
`sltiu ..., 0x20` and jumps through the 32-slot table at `0x801CF56C`
(`0x801F2160..0x801F21D8`; the battle SM's single call site is
`jal 0x801f2160` at `0x801E50C8`, whose `bne v0,zero` keeps battle phase `0x70` running until the module is done). Both land on the same entry - PROT `935 + sub_id` - so the
byte names the module twice: once to stream it in, once to tick it.

Outside the capture class the byte is still a sub-index, but no routine dispatches on it, because no other class reaches `FUN_801F2160`. It also varies within a class: in the player Seru block (`0x32` cast class) the nine enemy-side
spells carry `+1 = 0`, while the two ally-side ones carry a different `+0` as
well - `0x83` Vera is `0x00 / 0x03` and `0x89` Orb is `0x01 / 0x04`.

Decoders: `legaia_game_tables::spell_names::SpellEntry::sub_class` (the byte),
`legaia_overlay_images::cast_effect_pool::capture_module_prot` (the byte -> PROT entry),
`legaia_engine_battle::retail_magic::RetailSpell::effect_class` (the value in the engine's player block). See
[cast-module.md](../subsystems/cast-module.md#what-the-port-runs).

### Cast classes (record byte `+0`)

The class byte selects which battle-action band executes the cast
(`FUN_801E295C` state `0x28`, dump `overlay_battle_action_801e295c.txt`
`0x801E44CC` / `0x801E4614`):

| `+0` | Class | Flow |
|---|---|---|
| `0x32` (`'2'`) | Player summon | Summon band `0x32..0x38`; pages the per-summon overlay `FUN_8003EC70(id - 0x79)` (PROT 903..); damage attributed to the slot-7 cast body ([battle-formulas.md](../subsystems/battle-formulas.md)). |
| `0x14` | Plain cast | Ordinary magic band `0x28..0x2E`, caster-anim playout (Tail Fire `0x27`, Astral Wave `0x6A`, ...). |
| `0x63` (`'c'`) | Capture-class | Routes `0x28 → 0x6E..0x71`; pages the per-spell module `FUN_8003EC70(record[+1] + 0x28)` (→ PROT `935..966`) and starts the XA cue `FUN_8003EAE4(0, record[+1])`. Covers Seru capture, the item-capture Amulet, **and the boss cinematic casts**. The `+1` sub-id names the module - the full sub-id → PROT-entry → spells map is [below](#capture-class-module-index-prot-09350966). The module carries its own baked damage constants and picks the guard-respecting or guard-bypassing finisher wrapper ([battle-formulas.md](../subsystems/battle-formulas.md)); module anatomy - image shapes, phase machine, staging ABI - on [cast-module.md](../subsystems/cast-module.md). |

### Capture-class module index (PROT `0935..0966`)

The `+1` sub-id of a capture-class record is a module index: the cast loads extraction PROT entry `935 + sub_id` into the slot-B overlay buffer
(`FUN_8003EC70(sub_id + 0x28)`, loader arithmetic `extraction = param + 0x37F`).
Because the sub-id is static spell-table data, the per-entry identity of the
whole module band is a disc fact readable straight out of `SCUS_942.54` -
enumerate every `'c'`-class record and group by sub-id
(`legaia_game_tables::spell_names::capture_class_records` /
`capture_module_prot`; disc-gated test `spell_names_real`). Modules are
shared: a module with several spells has a switch on the spell id at its start ([battle-formulas.md](../subsystems/battle-formulas.md#the-bypass-wrappers-heavy-defence-fold-does-not-mitigate-more)).

| PROT | Spells (id, name) | PROT | Spells (id, name) |
|---|---|---|---|
| 935 | `0x4A` Earthquake | 951 | `0x36` Chaos Flare; `0x5B` Scythe Wind |
| 936 | `0x4B` Hyper Crush | 952 | `0x5C` Bloody Horns; `0xB8` Astral Slash |
| 937 | `0x4C` Hyper Lightning | 953 | `0x5D` Terio Punch; `0x5E` Bull Charge |
| 938 | `0x4E` Chaos Breath; `0xB7` Mystic Circle | 954 | `0x5F` Fatal Decision |
| 939 | `0x4F` Spore Gas | 955 | `0x60` White Shield; `0x6E` Kiss of Death; `0x6F` Melt Spray; `0x70` Terror Scream; `0x72` Power Charge; `0x73` Void Accessories |
| 940 | `0x3C` Glare; `0x50` Divide; `0xAC` Mystic Shield; `0xAE` Clone | 956 | `0x71` Water Hazard; `0x75` Paralyzing Wave |
| 941 | `0x51` Steal; `0xB9` Stone Circle | 957 | `0x76` Death Game; `0x77` Thunder Storm |
| 942 | `0x52` Power Up; `0xAA` Dark Typhoon | 958 | `0x79` Blazing Slash |
| 943 | `0x40` Curse; `0xB5` Lapis Wave | 959 | `0x7A` Megaton Press |
| 944 | `0x37` Guilty Cross; `0x53` Curse All | 960 | `0x7B` Plasma Strike; `0xA6` Neo Star Slash |
| 945 | `0x54` Water Column; `0xBA` Jugger Power | 961 | `0xA1` Dead End Crisis; `0xB4` Final Crisis |
| 946 | `0x55` Call Wave; `0x56` Big Wave | 962 | `0xA2` Blade Breath; `0xA3` Thunder Needle; `0xA4` Gigaton Press; `0xA5` Ultra Charge |
| 947 | `0x57` V-Windhash; `0xA7` Neo Windhash | 963 | `0xB3` Genocidal Cannon |
| 948 | `0x58` Cross Beam | 964 | `0xAF` Element Change; `0xB0` Rogue Wind; `0xB1` Rogue Thunder; `0xB2` Rogue Flame |
| 949 | `0x59` Water Crystals | 965 | `0xB6` Doomsday |
| 950 | `0x5A` Rolling Flare; `0xAB` Shadow Break | 966 | `0xAD` Evil Seru Magic |

The sub-ids cover all entries `0935..=0966`, and every entry is the module of some cast. The table agrees with modules that were identified in other ways: the six capture-pinned boss stagers (938 / 940 /
944 / 961 / 962 / 966, mid-cast slot-B residency -
[battle-action-helpers.md](../subsystems/battle-action-helpers.md#enemy-boss-stagers--the-record-table-trim)),
the three Delilas modules (958 / 959 / 960) and two Xain modules (952 / 953), found in playtests,
and the per-module damage-wrapper census
([battle-formulas.md](../subsystems/battle-formulas.md)) - the status-only
modules it found (940 Glare / Divide / Mystic Shield / Clone, 954 Fatal
Decision, 955 the White Shield band) are exactly the cells above with no
damage spells. Two identities this map settles: 0957 heads with the
string table `Dies / Puera / Both / Damage / Recover` - Death Game's roulette
outcome labels, not a summon-effect descriptor - and 0965 is the Doomsday
module (it shares no content with the battle-tutorial overlay 0967).

### Description index (`+4`) and the `0x80075DB0` pointer table

The pause menu's spell info window (`FUN_801D2E74`, menu overlay - see
[`../subsystems/field-menu.md`](../subsystems/field-menu.md#magic-screen))
resolves each spell's description by reading the `+4` byte and indexing a
flat `u32 string_ptr[]` array at `0x80075DB0`; index `0` means "no
description" (the internal enemy-attack tiers `0x00..=0x24` carry `0`).
The strings use the MES `0x7C` line-break token; in the player block each has two lines, a title and an effect. The byte is
not an animation id: the summon effect / animation is dispatched by
`spell_id - 0x81` (see the summon section below).
Parser: `legaia_game_tables::spell_names` (`SpellEntry::desc`).

<a id="name-field-record-8---a-pointer-into-nul-padded-slack"></a>

### Name field (`+8`)

The `+8` word is a pointer to a string, and the string is followed by NUL bytes up to the next object. An edited name can use only those bytes in addition. They come from word alignment: every named string takes `4 * ceil((len + 1) / 4)` bytes, so a 13-byte name has three spare bytes and a 15-byte name one. A replacement of the same length always fits. Whether a longer one fits depends on the row. `legaia_game_tables::spell_names::name_field` finds the first non-zero byte after the terminator and returns `(file_offset, len, budget)`. `budget` is the length of the string plus its padding; the replacement needs one of these bytes for its own NUL.

Reaching a name through its record's own pointer is the only safe way to
rewrite one. **These names nest**: a text search of the image for `Hurricane`
finds the `Hurricane Kick` that contains it, so a search-and-replace rename is
one table row away from corrupting a neighbour. `legaia_art::arts_table::name_field`
does the same for the [arts-name table](art-data.md#arts-name-table-dat_80075ec4). A name that is used by both the party and enemies must be changed in both tables.

### Reading past the extent

The table has no end marker after record `0xBD`. A higher id reads the static data that follows, which on the retail disc is two known tables:

| Ids | What is read |
|---|---|
| `0xBE..=0xD4` | the description-pointer table `0x80075DB0` |
| `0xD5..` | the [arts-name table](art-data.md#arts-name-table-dat_80075ec4) `0x80075EC4` |

Both tables start at a multiple of the stride
(`0x80075DB0 − 0x800754C8 = 0xBE × 0xC`, `0x80075EC4 − 0x800754C8 = 0xD5 ×
0xC`), so such a read returns whole words of these tables. The arts table's stride is `0x14` and its name pointer is at `+0xC`. When the arts record index is `1 mod 3`, this is the same address as a spell record's `+8` name pointer - so **spell `0xD7`'s name pointer word and arts
record 1's are the same four bytes** at `0x80075EE4`, and on the retail disc
they both read `0x80014220`, `Burning Flare` (`0x80075EF4` / spell `0xDC` /
arts record 4 is the next such pair, `Cyclone`). A tool that goes through all 256 ids can therefore rename the same string twice. No cast uses ids that high.

`legaia_game_tables::spell_names` stops at the last record (`SPELL_COUNT = 190`). A reader that goes through 256 ids also prints rows that are not spells: `Spin Combo`,
`Hurricane Kick`, `Mirage Lancer` and their description strings all appear
above `0xD4`. These are Tactical Art names from the next table.

### Target shape (`+2`)

Two independent bits over a side/scope pair, read relative to the **caster**:

- bit `0x40` = the caster's **opponents** (clear = its own side)
- bit `0x20` = all targets on that side (clear = single)

| Value | Target | Used by |
|---|---|---|
| `0x44` | one opponent | single-target player magic, most monster attacks |
| `0x64` | all opponents | group player magic, the offensive Ra-Seru |
| `0x06` / `0x04` / `0x00` | one ally, or the caster | heals; the monster buff tier (Power Up `0x52`, White Shield `0x60`, Power Charge `0x72`) |
| `0x26` / `0x24` | all allies | group heals; the revive Ra-Seru Horn `0x9C` |
| `0x66` / `0x46` | all / one of the party | the capture-class boss specials (Mystic Circle `0xB7`, Final Crisis `0xB4`, Evil Seru Magic `0xAD`, Ultra Charge `0xA5`) |

Both runtime readers test exactly these bits. For monsters, `FUN_801E9FD4` loads the byte and branches on `andi 0x60` at `0x801EA5A4`: `0x40` stores
`rand() % party_count` into `+0x1DD` (`0x801EA8CC..0x801EA918`), `0x60` stores
`8` (`0x801EA934`), `0x20` stores `9` (`0x801EA8C0`, or the weakened-ally walk
for a class byte below `2`), and `0x00` takes the weakened-ally walk or the
caster's own seat (`0x801EA5E4..0x801EA710`). For the player, `FUN_801D0748` tests `andi 0x40` at `0x801D1C50` / `0x801D1C58` (PROT 0898) and then `0x20`,
as it does for the item-effect descriptors' `+2` byte at `0x801D18E0`.

A heal record's magnitude is not its MP. A cast with a class byte below `0x14` runs in the Spirit states. State `0x3F` passes `+0x1E8` / `+0x1E9` (the record's class and `+1` tier) to the item handler `FUN_800402F4` (`0x801E4108..0x801E4138`). Classes `0`
and `1` restore `min(max - hp, 0x8007655C[tier])` with a signed compare, the heal-amount
table the consumables read ([item-effect table](item-effect-table.md)): Heal (`0x2E`,
class `0` tier `0`) restores up to `200` and Hyper Heal (`0x2F`, tier `1`) up to `800`.
Every recording of a heal agrees (`battle_balden_orb_v2_hyper_heal_mid_cast`'s Orb goes `266` to
`800`).

The per-monster `switch` after it overrides the shape. Slime Divide `0x50`
carries `0x24`, and its arms store the caster's own position
(`addiu v0,s7,0x3; sb v0,0x1dd(s4)` at `0x801EB9AC`), which PROT 0940's split
saves and restores around its `9`; the cast-begin's facing store skips a self
target (`0x801E4350`).

Bit `0x02` is a third, independent flag: **field-castable**. The field Magic
list's build tests it (`andi v0,v0,0x2` at `0x800311D0`, `FUN_80030628`) and
greys every row without it ([field menu](../subsystems/field-menu.md)); the code that chooses a target does not read it. It is set on the player block's heals (`0x06` / `0x26`) and on the boss specials, which never appear in a player's list. Reading it as the bit for the side gives the right result for the four values in the player block, but a wrong one for every other byte that has one of the two bits without the other: the boss specials' `0x66` / `0x46` would be ally-side (the engine
would aim Mystic Circle at Cort himself, while retail's
capture has `+0x1DD = 8`), and Horn's `0x24` and the buffs' `0x04` would be enemy-side. Horn's byte follows the rule: `0x24` is all allies, and the revive does affect all allies (`horn_summon_mid_cast` has `+0x1DD = 8` for a party caster).

The `legaia-gamedata::magic_vs_disc` oracle joins the curated magic chart to
this table by name and verifies MP (byte-exact for all 21 Seru + 7 Ra-Seru
joins; it pinned and corrected one curated target error, Mushura / "Crazy
Driver" = single-enemy) plus target shape, with Horn pinned explicitly.

Decoded by `legaia_game_tables::spell_names::SpellEntry::target_shape`
(`SpellTargetShape`). The engine reads MP + target of the player Seru magic from the user's `SCUS_942.54` with
`legaia_engine_battle::retail_magic::seru_magic_catalog_from_scus` (falling back
to the pinned `retail_seru_magic_catalog` on a disc-free build); the disc-gated
`spell_catalog_disc` test confirms the decode reproduces all 11 pinned targets
+ MP byte-for-byte.

## Id ranges

| Ids | Contents |
|---|---|
| `0x00..=0x24` | internal enemy-attack tiers; **empty inline name pointers** (see below) |
| `0x25..=0x7f` | **named monster attacks** (`Fire Breath` `0x25`, `Tail Fire` `0x27`, …) + capture-class spells (`'c'` at `+0`) |
| `0x80` | "Flip Frog" - an entry just below the player block (`mp`/`anim` both 0) that does not belong to it |
| `0x81..=0x8b` | first 11 **player Seru-magic** spells - the engine-pinned block (`retail_magic::SERU_MAGIC`), `anim` ids `0x25..=0x2f` |
| `0x8c..=0x95` | the rest of the player Seru-magic spells: the named block actually runs `0x81..=0x95`, the 21 curated `seru`-family entries (`Gimard` … `Gilium`), every MP byte-exact |
| `0x9a..=0xa0` | **Ra-Seru summons** - `Palma`, `Mule`, `Horn`, `Jedo`, `Meta`, `Terra`, `Ozma` (egg-derived; the hidden 8th, `Juggernaut`, is not in this range) |

The `0x00..=0x24` records carry MP / element / target but their `name_ptr` is an
empty string. These are not the ids a monster's archive spell entries store
(those local `+0x4C` entry ids in `0x0C..=0x1F` only gate the AGL/action cost). The
named monster attacks live at **`0x25..`** in this same table, and an enemy is
named exactly like a party caster: the AI spell picker (`FUN_801E9FD4`,
`overlay_0898`) reads a **global** spell id from the monster record's
magic-attack array at [`+0x21..=+0x23`](../subsystems/battle.md) (values `> 1` are used), writes it into the live actor at `+0x1DF`, and the battle-action SM
prints `&DAT_800754D0 + id*0xC` (`0x27` → `Tail Fire`). The enemy spell name
is in this shared table, keyed by the record's global id, not the local entry id. Decoder: [`legaia_game_tables::spell_names`](../../crates/asset/README.md);
CLI `asset spell-names <SCUS> [--json]`.

<a id="the-hardcoded-special-cast-switch-the-second-selection-mechanism"></a>

### Special-cast switch

The `+0x21` array is not the only cast source: the picker's tail runs a
hardcoded `switch` on the **formation monster id** (`DAT_8007BD0C[slot]`,
dump `overlay_battle_action_801e9fd4.txt` `0x801EB0xx..0x801EBD24`, ~30
cases) that queues boss- and species-specific casts **directly into
`actor+0x1DF`**, gated on HP fraction, MP, the battle round counter (byte
`+0x28A` of the context at `*0x8007BD24`), RNG cadence, the not-charmed check
(`+0x16E & 0x380 == 0`),
and per-slot chain-state cells at `DAT_801C8FE0[slot+4]` (+ the one-shot
counter `DAT_801C8FE4`). Verified live: in the Zeto states saved during a cast, `+0x1DF` is `0x55/0x56` while the record's array still has its disc value
`{0x28, 0x01, 0x00}`. Notable cases:

| Formation id | Casts queued | Trigger shape |
|---|---|---|
| `0x4B` Zeto | Call Wave `0x55` → chain-cell → Big Wave `0x56` | 40% + MP >= 100; the cell triggers the follow-up |
| `0x8B` Xain | Bull Charge `0x5E` → chain-cell → Terio Punch `0x5D` | rand%3; Bloody Horns `0x5C` comes from the `+0x21` array |
| `0xA2..0xA4` Gi/Che/Lu Delilas | id − `0x29` = Blazing Slash / Megaton Press / Plasma Strike | every 3rd round |
| `0x0E` Skull Knight / `0x0F` Dead Bone | Curse `0x40` / Curse All `0x53` | `rand() % 100 < 13`, MP >= 99 / 130, not charmed, target not `+0x16E & 0x1000` |
| `0xA6` Sim-Seru Gaza | Neo Star Slash `0xA6` | odd rounds, MP >= 200 |
| `0xA8` Rogue | Element Change `0xAF`; then Rogue Wind/Thunder/Flame via `DAT_801C8FE4 − 0x50` | element-cycling counter |
| `0xB3` Songi (Seru-Kai) | Genocidal Cannon `0xB3` | at or below half HP with MP >= 255, a turn the core picked a physical strike arms record `+0x1C` (half the time); armed, every turn is the cannon |
| `0xB4` / `0xB5` / `0xB6` Cort forms | ESM `0xAD` / Mystic Circle `0xB7` / Mystic Shield `0xAC`; Ultra Charge `0xA5` → Final Crisis `0xB4`, Doomsday `0xB6`; the `0xA2..0xA5` → Dead End Crisis `0xA1` sequence by round | depends on the round |
| species bands (`0x43+`, `0x54+`, `0x59+`, `0x62+`, `0x6B+`, `0x99..0xA1`, ...) | Steal `0x51`, Power Up `0x52`, White Shield `0x60`, Rolling Flare `0x5A`, Power Charge `0x72`, Void Accessories `0x73`, Paralyzing Wave `0x75`, Death Game `0x76`, Thunder Storm `0x77`, Stone Circle `0xB9`, Chaos Breath `0x4E`, Jugger Power `0xBA`, Lapis Wave `0xB5`, ... | HP fraction and random numbers |

Rogue's case (`0x801EB910`) depends on the round number: an even round queues Element Change, an odd one the attack `DAT_801C8FE4 - 0x50`
aimed at the whole party (`+0x1DD = 8`). The counter is written by Element
Change itself - PROT 0964 draws `rand() % 3` until it differs from the word at `0x801C8FE4` (`0x801F8A20`, `0x801F8A4C`) and stores the result there (`0x801F8A90`). So each Element Change changes the colours of the record and also chooses the next attack, which is never the same as the last one. Battle init zeroes the
counter, so the first attack is Thunder or Flame, never Wind.

Curse `0x40` and Curse All `0x53` come from the switch alone: no record's
magic slots name them, and the cases for Skull Knight (`0x0E`, `0x801EAE14`,
`li v0,0x40` at `0x801EAF04`) and Dead Bone (`0x0F`, `0x801EAF08`, `li v0,0x53`
at `0x801EAFF8`) queue them. `battle_kor_dead_bone_curse_all_mid_cast` has Dead Bone's `+0x1DF = 0x53` with PROT 0944 loaded. The disc-gated
`the_ai_switch_queues_both_curse_ids` in
`crates/engine-cast/tests/cast_arm_retail_gating.rs` reads the two cases from the PROT 0898 image.

<a id="the-delilas-arm-three-ids-one-body-an-arithmetic-cast-id"></a>

#### Delilas casts

`0xA2`, `0xA3` and `0xA4` are three consecutive jump-table slots with the same target, `0x801EB7C0`, which computes the spell id from the formation id:

```text
801eb7c0  lui   v0,0x8008
801eb7c4  lw    v0,-0x42dc(v0)   ; v0 = *0x8007BD24, the battle context
801eb7cc  lbu   a0,0x28a(v0)     ; the round counter
801eb7d0  lui   v0,0xaaaa
801eb7d4  ori   v0,v0,0xaaab     ; 0xAAAAAAAB - the divide-by-3 reciprocal
801eb7d8  multu a0,v0
801eb7dc  mfhi  a3
801eb7e0  srl   v1,a3,0x1        ; v1 = round / 3
801eb7e4  sll   v0,v1,0x1
801eb7e8  addu  v0,v0,v1         ; v0 = 3 * (round / 3)
801eb7ec  subu  a0,a0,v0
801eb7f0  andi  a0,a0,0xff       ; a0 = round % 3
801eb7f4  li    v0,0x2
801eb7f8  bne   a0,v0,0x801ebdac ; fire only on round % 3 == 2
801eb7fc  _lui  v0,0x8008
801eb800  addiu v0,v0,-0x42f4    ; DAT_8007BD0C
801eb804  addu  v0,s7,v0         ; + the formation slot
801eb808  sb    a0,0x1de(s4)     ; actor[+0x1DE] = 2, the Magic category
801eb80c  lbu   v0,0x0(v0)       ; the formation monster id
801eb814  addiu v0,v0,-0x29      ; the whole mapping
801eb818  j     0x801ebdac
801eb81c  _sb   v0,0x1df(s4)     ; actor[+0x1DF] = id - 0x29
```

Monsters `162` / `163` / `164` use spells `0x79` / `0x7A` / `0x7B` (Blazing Slash, Megaton Press, Plasma Strike). The conversion is one instruction, `0x2442FFD7` (`addiu v0,v0,-0x29`) at PROT 0898 file offset
`0x1CFFC` (VA `0x801EB814`). The code has no other difference between the siblings. The banner prints the name from this table for the computed id.

(The `0xC5` MES substitution table at `DAT_80075EC4` is the [Tactical Arts name
table](art-data.md#arts-name-table-dat_80075ec4) - per-character art names, no
spells.)

## Player Seru-magic block (`0x81..=0x8b`)

MP cost + target shape are byte-exact from `SCUS_942.54`; the element column
is the element plate each name opens with (the `0xCE` icon operand), and the
curated [`gamedata`](../reference/gamedata.md) magic table matches all three
for every spell. Spell id `0x81` = Gimard also matches the save-state observation in `legaia_parity::capture_observations::seru_capture`.

| Id | Name | Element | MP | Target |
|---|---|---|---|---|
| `0x81` | Gimard | fire | 10 | one enemy |
| `0x82` | Theeder | thunder | 24 | one enemy |
| `0x83` | Vera | light | 6 | one ally |
| `0x84` | Gizam | water | 28 | all enemies |
| `0x85` | Nighto | dark | 13 | one enemy |
| `0x86` | Zenoir | fire | 36 | one enemy |
| `0x87` | Viguro | thunder | 64 | all enemies |
| `0x88` | Swordie | wind | 32 | one enemy |
| `0x89` | Orb | light | 18 | all allies |
| `0x8a` | Freed | water | 40 | all enemies |
| `0x8b` | Nova | wind | 48 | one enemy |

<a id="per-spell-damage-power-is-not-static-data---it-is-caster-state-derived"></a>

### Spell damage power

This table has no per-spell power or multiplier field, and there is no separate per-spell array. A summon's damage or healing comes from the caster's and the summon body's battle stats.

The table and the code that reads it show this:

- Record bytes `+5..+7` are zero for every spell (`+8` is the name pointer), and `+0` / `+1` are class selectors. In the player block `0x81..=0x8b` nine spells have class `0x32`; the two healing ones differ (Vera `0x83` is `0x00`, Orb `0x89` is `0x01`). So the table cannot distinguish Gimard from Nova.
- State `0x28` of the action SM (`overlay_0898_801e295c.txt` case `0x28`) reads only `+3` (MP), `+0` (the `'c'` capture test) and the name pointer.
- State `0x29` selects the per-summon effect by `spell_id - 0x81`: it sets `_DAT_8007ba2c = (&PTR_s_re_check_801f6734)[spell_id - 0x81]` and calls `func_0x8003ec70(spell_id - 0x79, 0)`.
- The attack-against-defence routine `FUN_801ec3e4` (`power = stat[+0x164] + (stat[+0x158]*4)/5 + buff`) is for melee / arts only: it returns early unless the first queued action is in `0xC..=0x1F`, and magic is `ActionConstant::Magic = 0x02`.
- The jump table `FUN_801f2d68` reads (`jr *(0x801F69D8 + state*4)`, `state < 7`) is at PROT 0900 file offset 0, the render overlay. Its five entries are different entry points into one per-frame routine that interpolates move-VM animation banks (`FUN_8003ce9c` / `ce64` / `ceb8`) and writes GPU packets to scratchpad `0x1F800314`. It has no `mult` / `div`, does not write `actor+0x14c` and does not read a power value, so it only animates and draws.

The magnitude is applied by each summon module's **tick body** - the routine PROT 0898's `0x801CF4EC` table names, not the spawn stager ([`functions/battle.md`](../reference/functions/battle.md#801dd0ac)). Across the player Seru modules (PROT 0903..0915):

| Modules | Behaviour |
|---|---|
| 0903, 0904, 0906, 0908, 0909, 0910, 0912, 0913 (plus 0914 / 0915) | **Damage** with the shared damage routine `FUN_801dd0ac` (`a0` = a baked per-module move-type constant `0x10..0x12`, `a1 = 7`, `a2` = target slot). The amount is clamped against the target's HP, added to the damage-popup accumulator `actor+0x10`, then `HP = curHP - amount`. PROT 0910 computes its damage in a separate function (`0x801F81DC`). |
| 0905 Vera (`0x83`) | **Heal** `level * 0x20 + 0xE0`, clamped against `maxHP - curHP` with a signed compare, skipping a dead or `+0x16E & 4` actor; stored negated into the popup word `+0x10` (`0x801F7C50..0x801F7D0C`). |
| 0911 Orb (`0x89`) | **Heal** `(level << 6) + 0x1C0` for each party member with an unsigned clamp (`0x801F7AD8..0x801F7AF4`); at level 3 and above it also clears status bits. |
| 0907 Nighto | **Neither**: sets `+0x14C` to zero on a successful kill roll, or sets the confuse bits. |

`level` is the caster's per-magic level byte: a 32-slot search of the `0x80084140` character record matches the cast spell id (`actor+0x1df`) against the id list at `+0x705` and reads the parallel byte at `+0x729`.

<a id="the-full-damage-roll-chain-three-stages"></a>

#### Damage computation

A summon's damage is `attacker_roll - defender_roll` after three steps. Stat names are those of the port; the actor field for "AGL" is `+0x168` and "HP" is `+0x14c`.

1. Roll - `FUN_801dd0ac`, summon branch (`param_2 == 7`), builds an attacker roll `rand % (summon_AGL + 1) + summon_HP + caster_AGL*2` (the caster term is `DAT_801C9370[ctx+0x13]`'s `+0x168`) and a defender roll `rand % ((target_AGL >> 1) + 1) + (target_HP >> 8) + (target_DEFa >> 4) + (target_DEFb >> 4) + target_AGL*2`.
2. Scale - `FUN_801dd864` scales the attacker roll by the element-affinity percent from the 8x8 byte matrix at `0x801F53E8`, then by the status-weaken bits (`+0x16e & 1` → 9/10, `& 2` → 7/10; a defender guard `+0x1de == 4` doubles its roll first), and - summon only - by the caster's magic level byte: `roll += roll*(level - 1) >> 3`. `FUN_801dd0ac` then rolls the attacker again, as `defender_roll + rand % ((summon_AGL >> 1) + 1) + summon_HP`, when the scaled attacker roll is not high enough above the defender's.
3. Finish - `FUN_801ddb30` applies the per-element resistance bits (the defender's ability words `+0x6bc` / `+0x6c0`), a `rand % 9 + 8` floor, the 9999 cap, the spirit-gauge fill, the damage-popup total, MP drain, and the lowering of a stat by element for the active field type (`*(DAT_801c9358 + 0x1d)`).

Stages 1 and 2 are pure kernels in [`legaia_engine_battle_vm::battle_formulas`](../subsystems/battle-formulas.md) (`summon_attacker_roll` / `summon_defender_roll` / `summon_predamage` / `apply_element_affinity` / `apply_status_weaken` / `apply_magic_power` / `heal_summon_amount`). Stage 3 reads about twenty battle globals and changes the battle state, so it is part of the battle context. In the port's battles the summon roll is `World::player_summon_predamage`, which does not use the `base_power` figures in `legaia_engine_battle::retail_magic`. `FUN_801dd0ac` is dumped at `ghidra/scripts/funcs/overlay_battle_action_801dd0ac.txt`; see also the `FUN_801dd0ac` / `FUN_801dd864` / `FUN_801ddb30` rows in [`reference/functions.md`](../reference/functions.md).

<a id="where-a-per-move-power-scalar-does-exist"></a>

#### Per-move power

`FUN_801dd0ac`'s **non-summon** branch (`param_2 != 7`, the arts / physical path) reads the 26-byte-stride [move-power table](move-power.md) at `0x801F4F5C` (PROT 0898 file offset `0x26744`), through the 128-byte id → index map at `0x801F4E63` (file `0x2664B`): `power_table[map[actor[+0x1df]]]`. That page describes the record layout and the map.

Move ids are the same as spell ids, so this table gives a name for every power record. Records `0x10..=0x2b` (move ids `0x25..=0x74`) are the **named monster special attacks** - each has a name here. Records `0x01..=0x0f` (move ids `0x04..=0x1f`) are the unnamed **internal enemy-attack tiers**. The disc-gated `move_power_real` test checks this boundary against the spell table.

The engine's copy of the player block is `legaia_engine_battle::retail_magic` (`SERU_MAGIC` + `retail_seru_magic_catalog`); the Seru that teach these ids are listed in `legaia_engine_battle::seru_learning::SeruRegistry::retail`.

## See also

- [Item-name table](item-table.md) - the sibling static `SCUS_942.54` name table.
- [`subsystems/battle-formulas.md`](../subsystems/battle-formulas.md) - the MP-cost and damage kernels that read these stats.
- [`reference/gamedata.md`](../reference/gamedata.md) - the curated ground-truth magic tables.
