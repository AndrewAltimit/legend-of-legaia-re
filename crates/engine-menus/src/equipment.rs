//! Equipment catalog: typed slot model + vanilla item table.
//!
//! Mirrors the [`crate::items::ItemCatalog`] shape but for equippable
//! gear. The retail engine uses 8 equipment slots per character; this
//! module enumerates them, maps each to an [`EquipSlot`] kind, and
//! ships a vanilla catalog covering the early-game roster.
//!
//! Each entry produces a [`legaia_engine_battle::battle_stats::ItemModifier`] that the
//! aggregator (`compute_battle_stats`) reads on commit. Engines build
//! the catalog at startup and pass it into [`EquipmentSession`] /
//! `crate::equip_session::EquipSession` for the player UI.
//!
//! The vanilla catalog is a from-scratch reconstruction approximating the
//! retail values; the actual numeric stats live in the equipment table
//! that the level_up overlay reads (still partially overlay-blocked).
//! Engines that care about exact retail values can override per-id via
//! [`EquipmentCatalog::set`].

use legaia_engine_battle::battle_stats::{EquipmentTable, ItemModifier};

/// The 8 equipment slot kinds, in the engine's own order.
///
/// This is **not** the retail `+0x196` byte order, despite the matching
/// length. Two disc tables pin retail's independently: the hub equip
/// sub-panel's `(byte +7 & 0x60) >> 5` slot resolution, and the equip
/// screen's row map `DAT_801E43E8` = `00 01 00 04 05 06 07`. Retail puts
/// **body armour at byte 0**, head at 1 and footwear at 4, and the weapon
/// at byte 2 or 3 depending on the character (`_DAT_8007B42C` = `2, 3, 2`
/// for Vahn / Noa / Gala). This enum is weapon-first with a hand-guard
/// insert, and it is the equip **session's** order only: the roster record
/// (`legaia_save::CharacterRecord::equipment`) holds retail's bytes as they
/// are. A routine that takes a record converts through
/// `equip_session::record_byte_for_engine_slot` /
/// `record_byte_for_category`; a ported kernel that walks the record in
/// retail's own index space (the hub sub-panel, `hub_panel_slots` in
/// `field_submode_screen`) reads it verbatim. Aggregation is order-blind, but
/// a trial-equip destination is not: reading the record with this enum's
/// indices makes a body-armour candidate displace the weapon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EquipSlot {
    Weapon = 0,
    Helmet = 1,
    BodyArmor = 2,
    HandGuard = 3,
    Boot = 4,
    Ring1 = 5,
    Ring2 = 6,
    Accessory = 7,
}

impl EquipSlot {
    pub fn from_index(idx: u8) -> Option<Self> {
        match idx {
            0 => Some(EquipSlot::Weapon),
            1 => Some(EquipSlot::Helmet),
            2 => Some(EquipSlot::BodyArmor),
            3 => Some(EquipSlot::HandGuard),
            4 => Some(EquipSlot::Boot),
            5 => Some(EquipSlot::Ring1),
            6 => Some(EquipSlot::Ring2),
            7 => Some(EquipSlot::Accessory),
            _ => None,
        }
    }

    pub fn as_index(self) -> u8 {
        self as u8
    }

    pub fn label(self) -> &'static str {
        match self {
            EquipSlot::Weapon => "Weapon",
            EquipSlot::Helmet => "Helmet",
            EquipSlot::BodyArmor => "Body Armor",
            EquipSlot::HandGuard => "Hand Guard",
            EquipSlot::Boot => "Boots",
            EquipSlot::Ring1 => "Ring 1",
            EquipSlot::Ring2 => "Ring 2",
            EquipSlot::Accessory => "Accessory",
        }
    }
}

/// Per-character equip restriction. Some weapons are character-locked
/// (Vahn-only swords, Noa-only knuckles, Gala-only quarterstaves).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharRestriction {
    /// Any character may equip.
    Any,
    /// Only this character (slot index in the active party).
    Only(u8),
}

/// One equipable item.
#[derive(Debug, Clone, Copy)]
pub struct EquipmentEntry {
    pub id: u8,
    pub name: &'static str,
    pub slot: EquipSlot,
    pub restriction: CharRestriction,
    /// Stat modifier applied on commit. Aggregator sums these from
    /// every equipped slot.
    pub modifier: ItemModifier,
    /// Buy price (for shop integration). 0 = unsellable / quest item.
    pub buy_price: u32,
    /// Sell price (50% of buy by retail convention; 0 = unsellable).
    pub sell_price: u32,
}

/// Catalog mapping equipment id → [`EquipmentEntry`].
#[derive(Debug, Default, Clone)]
pub struct EquipmentCatalog {
    by_id: std::collections::HashMap<u8, EquipmentEntry>,
}

impl EquipmentCatalog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, e: EquipmentEntry) {
        self.by_id.insert(e.id, e);
    }

    pub fn get(&self, id: u8) -> Option<&EquipmentEntry> {
        self.by_id.get(&id)
    }

    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &EquipmentEntry> {
        self.by_id.values()
    }

    /// Iterator filtered to a slot.
    pub fn for_slot(&self, slot: EquipSlot) -> impl Iterator<Item = &EquipmentEntry> {
        self.by_id.values().filter(move |e| e.slot == slot)
    }

    /// Iterator filtered to entries equippable by `char_slot`.
    pub fn for_char(&self, char_slot: u8) -> impl Iterator<Item = &EquipmentEntry> {
        self.by_id.values().filter(move |e| match e.restriction {
            CharRestriction::Any => true,
            CharRestriction::Only(s) => s == char_slot,
        })
    }

    /// Build an [`EquipmentTable`] from this catalog. Useful for engines
    /// that pass [`compute_battle_stats`] separately from the catalog.
    pub fn to_modifier_table(&self) -> EquipmentTable {
        let mut table = EquipmentTable::new();
        for e in self.iter() {
            table.set(e.id, e.modifier);
        }
        table
    }
}

/// Build a disc-accurate equipment modifier table keyed by **real** retail item
/// ids from the static equipment stat-bonus table
/// ([`legaia_game_tables::equip_stats`], `DAT_80074F68`). Each equippable id's
/// attack / def-up / def-down bytes (byte-exact vs the curated gamedata) map
/// onto an [`ItemModifier`].
///
/// This is the real-id counterpart to [`vanilla_equipment_catalog`]'s
/// [`EquipmentCatalog::to_modifier_table`]: the vanilla catalog keys by
/// fabricated ids (e.g. `0x20` "Bronze Sword") that collide with the real item
/// id space (`0x20` is the Mace), so a save holding a real equipped id pulls a
/// wrong / empty modifier from it. Built from the user's `SCUS_942.54`, this
/// table indexes by the same ids a character record's `equip[8]` actually
/// carries.
///
/// All five equipment-fed stats are mapped: attack (`+1`), def-up (`+2`),
/// def-down (`+3`), plus the head-gear `+0` byte (INT) and footwear `+4` byte
/// (SPD), pinned via the equip-screen aggregator's record-offset preload
/// (`FUN_801CF5D0`; see `legaia_game_tables::equip_stats`). Accuracy / evasion are
/// derived from AGL and are not equipment-fed, so they are absent here.
pub fn equip_modifier_table_from_disc(
    table: &legaia_game_tables::equip_stats::EquipStatTable,
) -> EquipmentTable {
    let mut out = EquipmentTable::new();
    for id in 0u8..=u8::MAX {
        if let Some(b) = table.bonus(id) {
            out.set(
                id,
                ItemModifier {
                    atk: b.attack() as i16,
                    udf: b.def_up() as i16,
                    ldf: b.def_down() as i16,
                    spd: b.spd_up() as i16,
                    int: b.int_up() as i16,
                    ability_bits: [0; 32],
                },
            );
        }
    }
    out
}

/// Disc-pinned per-item equip restrictions, built from the static equipment
/// stat-bonus table (`DAT_80074F68`, [`legaia_game_tables::equip_stats`]).
///
/// Two facts the equip UI needs that the modifier-only [`EquipmentTable`] view
/// drops: **which characters** may equip an item (the `+6` character mask) and
/// the item's **slot category** (the `+7` byte). The retail equip screen gates
/// each character's item list on the mask (`equip_mask & (1 << char_index)`);
/// this is the disc-accurate replacement for the engine's placeholder
/// `id >> 5` slot rule + previously-missing character gate.
///
/// Only the four disc slot *categories* (weapon / body / head / footwear) are
/// pinned - the `+7` byte does not distinguish helmet vs. ring vs. accessory
/// (all read as "head"), so this table cannot fully drive the engine's 8-slot
/// model. [`DiscEquipInfo::category`] returns the disc category; the equip
/// session maps it onto the four armament slots (retail's own filter,
/// [`crate::menu_list_rows::armament_candidate_accepts`]), the Goods slots
/// take the separate Goods family, and the engine-only Hand Guard slot takes
/// nothing.
#[derive(Debug, Clone, Default)]
pub struct DiscEquipInfo {
    entries: std::collections::HashMap<u8, DiscEquipEntry>,
    /// Item ids the **Goods** (accessory) candidate lists offer. Empty until
    /// [`Self::install_goods`] runs, because they are not in the equipment
    /// stat table at all - see that method.
    goods: std::collections::BTreeSet<u8>,
    /// `+5` of every stride-8 bonus record, in **row** order. Keyed by the
    /// item property table's `+1` bonus index, not by item id, because that is
    /// the index the retail renderer applies - see [`Self::row_passive_index`].
    row_passives: Vec<u8>,
    /// The stat bytes the armament lists rank on, per id:
    /// `(ATK +1, UDF +2, LDF +3)` ([`Self::armament_rank`]).
    rank_bytes: std::collections::HashMap<u8, (u8, u8, u8)>,
}

/// One item's disc-pinned equip restriction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiscEquipEntry {
    /// `+6` character mask (`1` Vahn/Meta, `2` Noa/Terra, `4` Gala/Ozma; `7` any).
    pub mask: u8,
    /// `+7 & 0x60` disc slot category.
    pub category: legaia_game_tables::equip_stats::EquipSlot,
    /// `+7 & 0x01`: the Genesis Tree Ra-Seru set, not the Ra-Seru stages
    /// ([`DiscEquipInfo::is_ra_seru_stage`]).
    pub is_ra_seru: bool,
    /// `+5` accessory-passive index, or `None` when the record carries the
    /// no-passive sentinel (`0x40`). This is the byte the shop's item-detail
    /// window (39, `FUN_801D5AE8`) resolves to print an equipment item's
    /// passive name + description lines; without it a host can size the
    /// window but has nothing to put in its bottom two rows.
    pub passive_index: Option<u8>,
}

impl DiscEquipInfo {
    /// Build from the parsed equipment stat-bonus table. Indexes every
    /// equippable item id (`kind == 1`) that resolves to a bonus record, and
    /// keeps the `+5` column of every parsed row for [`Self::row_passive_index`].
    pub fn from_disc(table: &legaia_game_tables::equip_stats::EquipStatTable) -> Self {
        let mut entries = std::collections::HashMap::new();
        let mut rank_bytes = std::collections::HashMap::new();
        for id in 0u8..=u8::MAX {
            if let Some(b) = table.bonus(id) {
                rank_bytes.insert(id, (b.attack(), b.def_up(), b.def_down()));
                entries.insert(
                    id,
                    DiscEquipEntry {
                        mask: b.equip_mask(),
                        category: b.slot(),
                        is_ra_seru: b.is_ra_seru(),
                        passive_index: b.has_passive().then(|| b.passive_index()),
                    },
                );
            }
        }
        let row_passives = table.rows().iter().map(|b| b.passive_index()).collect();
        Self {
            entries,
            goods: std::collections::BTreeSet::new(),
            row_passives,
            rank_bytes,
        }
    }

    /// Rebuild the per-item restrictions and stat bytes from `table` (a run
    /// rule's redealt rows in place of the disc's), keeping the Goods index
    /// [`Self::install_goods`] put in.
    pub fn reseat(&mut self, table: &legaia_game_tables::equip_stats::EquipStatTable) {
        let goods = std::mem::take(&mut self.goods);
        *self = Self::from_disc(table);
        self.goods = goods;
    }

    /// The sort key of one row of an armament candidate list, without the
    /// weapon's favour term: `FUN_800302E4` by the row's category
    /// (`0x8007B484` per content id, the same value the builder filters on).
    /// Body ranks on `+2 + +3`, helmet on `+2`, weapon on `+1` and footwear on
    /// `+1 + +3`. An id with no record ranks `0`.
    ///
    /// PORT: FUN_800302E4
    pub fn armament_rank(
        &self,
        id: u8,
        category: legaia_game_tables::equip_stats::EquipSlot,
    ) -> u32 {
        use legaia_game_tables::equip_stats::EquipSlot as Disc;
        let (atk, up, down) = self.rank_bytes.get(&id).copied().unwrap_or_default();
        let (atk, up, down) = (u32::from(atk), u32::from(up), u32::from(down));
        match category {
            Disc::Body => up + down,
            Disc::Head => up,
            Disc::Weapon => atk,
            Disc::Footwear => atk + down,
        }
    }

    /// Index the ids the equip screen's three **Goods** candidate lists
    /// offer, from the item-effect table.
    ///
    /// They are a different id space from everything else this struct holds:
    /// the four armament lists take item-record class `1` and gate on the
    /// equipment record's `+7` category and `+6` character mask, while the
    /// Goods lists take class **2** and gate on the item-effect record's
    /// `+3` byte alone ([`crate::menu_list_rows::goods_candidate_accepts`]) -
    /// no category, no character mask. A `DiscEquipInfo` built from the
    /// equipment stat table alone therefore knows nothing about them, which
    /// is why a Goods row offered no candidates at all until this ran.
    pub fn install_goods(&mut self, effects: &legaia_game_tables::item_effect::ItemEffectTable) {
        self.goods = (0u8..=u8::MAX)
            .filter(|&id| {
                let marker = effects
                    .descriptor(effects.subtype(id))
                    .map(|d| d.marker)
                    .unwrap_or(crate::menu_list_rows::GOODS_NO_PASSIVE_MARKER);
                crate::menu_list_rows::goods_candidate_accepts(effects.kind(id), marker)
            })
            .collect();
    }

    /// Install the Goods index as `(id)` pairs, for tests and for engines
    /// that source the item-effect table from somewhere else.
    pub fn install_goods_ids(&mut self, ids: impl IntoIterator<Item = u8>) {
        self.goods = ids.into_iter().collect();
    }

    /// `true` if `id` may appear in a Goods-slot candidate list.
    pub fn is_goods_candidate(&self, id: u8) -> bool {
        self.goods.contains(&id)
    }

    /// Number of ids the Goods candidate lists offer (`0` until
    /// [`Self::install_goods`] runs).
    pub fn goods_count(&self) -> usize {
        self.goods.len()
    }

    /// Build from explicit `(id, entry)` pairs. Useful for engines that
    /// source restrictions from somewhere other than the static table, and
    /// for tests. Carries no bonus-row table, so [`Self::row_passive_index`]
    /// answers the no-passive sentinel for every row.
    pub fn from_entries(entries: impl IntoIterator<Item = (u8, DiscEquipEntry)>) -> Self {
        Self {
            entries: entries.into_iter().collect(),
            goods: std::collections::BTreeSet::new(),
            row_passives: Vec::new(),
            rank_bytes: std::collections::HashMap::new(),
        }
    }

    /// The `+5` passive index of bonus **row** `bonus_index`, or the
    /// no-passive sentinel `0x40` when the row was not parsed.
    ///
    /// This is the shape `crate::shop::item_passive_index`'s equipment arm
    /// wants, and the reason it is row-keyed rather than id-keyed is that the
    /// retail renderer is: `FUN_801D5AE8` loads the item property record's
    /// `+1` byte and indexes `0x80074F68 + that * 8` directly
    /// (`0x801D5C90..0x801D5CA0`). Several item ids share a row, so an id-keyed
    /// view is a different (coarser) map even where it agrees.
    pub fn row_passive_index(&self, bonus_index: u8) -> u8 {
        self.row_passives
            .get(bonus_index as usize)
            .copied()
            .unwrap_or(legaia_game_tables::equip_stats::PASSIVE_NONE)
    }

    /// The `+5` passive index for an equippable **item id**, or `None` when it
    /// is not equipment or grants no passive.
    pub fn passive_index(&self, id: u8) -> Option<u8> {
        self.entries.get(&id).and_then(|e| e.passive_index)
    }

    /// `true` if `id` is a known equippable item.
    pub fn is_equipment(&self, id: u8) -> bool {
        self.entries.contains_key(&id)
    }

    /// Whether `id` is a Ra-Seru stage: the same answer as
    /// [`legaia_game_tables::equip_stats::EquipStatTable::is_ra_seru_stage`]
    /// over the indexed entries.
    pub fn is_ra_seru_stage(&self, id: u8) -> bool {
        use legaia_game_tables::ra_seru::{BLANK_STAGE_SLOT, is_stage};
        is_stage(id) || (id == BLANK_STAGE_SLOT && self.is_equipment(id))
    }

    /// The disc restriction record for `id`, if it is equipment.
    pub fn entry(&self, id: u8) -> Option<DiscEquipEntry> {
        self.entries.get(&id).copied()
    }

    /// The disc slot category for `id`, if it is equipment.
    pub fn category(&self, id: u8) -> Option<legaia_game_tables::equip_stats::EquipSlot> {
        self.entries.get(&id).map(|e| e.category)
    }

    /// `true` if the party member in `party_slot` (`0` Vahn, `1` Noa, `2` Gala)
    /// may equip `id`. Returns `false` for non-equipment ids and for a Ra-Seru
    /// stage, which no screen equips ([`Self::is_ra_seru_stage`]).
    pub fn can_equip(&self, id: u8, party_slot: u8) -> bool {
        if self.is_ra_seru_stage(id) {
            return false;
        }
        match self.entries.get(&id) {
            Some(e) => party_slot < 3 && (e.mask & (1 << party_slot)) != 0,
            None => false,
        }
    }

    /// Number of equippable ids indexed.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// `true` if no equippable ids were indexed.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Map an engine [`EquipSlot`] (8-slot UI model) to the disc slot category it
/// unambiguously corresponds to, or `None` for the slots the disc `+7` byte
/// cannot distinguish (hand guard + rings + accessory all collapse to the
/// "head" category, and helmet shares it). The four mapped slots are the
/// armament rows the equip session filters on category and mask; the Goods
/// slots use the Goods family and Hand Guard has no retail row. See
/// [`DiscEquipInfo`] for the disambiguation limitation.
pub fn engine_slot_disc_category(
    slot: EquipSlot,
) -> Option<legaia_game_tables::equip_stats::EquipSlot> {
    use legaia_game_tables::equip_stats::EquipSlot as Disc;
    match slot {
        EquipSlot::Weapon => Some(Disc::Weapon),
        EquipSlot::BodyArmor => Some(Disc::Body),
        EquipSlot::Helmet => Some(Disc::Head),
        EquipSlot::Boot => Some(Disc::Footwear),
        // Hand guard, both rings, and accessory are not separable from the
        // disc "head" category, so none is an armament category.
        EquipSlot::HandGuard | EquipSlot::Ring1 | EquipSlot::Ring2 | EquipSlot::Accessory => None,
    }
}

const VAHN: u8 = 0;
const NOA: u8 = 1;
const GALA: u8 = 2;

fn mk_modifier(atk: i16, udf: i16, ldf: i16, spd: i16, int: i16) -> ItemModifier {
    ItemModifier {
        atk,
        udf,
        ldf,
        spd,
        int,
        ability_bits: [0; 32],
    }
}

fn mk_modifier_with_ability(
    atk: i16,
    udf: i16,
    ldf: i16,
    spd: i16,
    int: i16,
    ability_bit: u16,
) -> ItemModifier {
    let mut bits = [0u8; 32];
    let byte = (ability_bit / 8) as usize;
    let bit = (ability_bit & 7) as u8;
    if byte < 32 {
        bits[byte] |= 1 << bit;
    }
    ItemModifier {
        atk,
        udf,
        ldf,
        spd,
        int,
        ability_bits: bits,
    }
}

/// Vanilla equipment catalog. Approximates the retail Legaia roster with
/// **fabricated ids** (e.g. `0x20` "Bronze Sword") and "feels right" stat
/// tiers - kept as a disc-free fallback / UI scaffold. The real per-equip
/// attack / def values are the static `SCUS_942.54` table (`DAT_80074F68`,
/// [`legaia_game_tables::equip_stats`]); [`equip_modifier_table_from_disc`] builds a
/// disc-accurate modifier table keyed by the real item ids, which the boot path
/// prefers when the executable is readable.
pub fn vanilla_equipment_catalog() -> EquipmentCatalog {
    let mut c = EquipmentCatalog::new();

    // ===== Weapons (slot 0) =====
    // Vahn - swords
    c.insert(EquipmentEntry {
        id: 0x20,
        name: "Bronze Sword",
        slot: EquipSlot::Weapon,
        restriction: CharRestriction::Only(VAHN),
        modifier: mk_modifier(10, 0, 0, 0, 0),
        buy_price: 100,
        sell_price: 50,
    });
    c.insert(EquipmentEntry {
        id: 0x21,
        name: "Iron Sword",
        slot: EquipSlot::Weapon,
        restriction: CharRestriction::Only(VAHN),
        modifier: mk_modifier(20, 0, 0, 1, 0),
        buy_price: 250,
        sell_price: 125,
    });
    c.insert(EquipmentEntry {
        id: 0x22,
        name: "Steel Sword",
        slot: EquipSlot::Weapon,
        restriction: CharRestriction::Only(VAHN),
        modifier: mk_modifier(35, 0, 0, 2, 0),
        buy_price: 600,
        sell_price: 300,
    });
    c.insert(EquipmentEntry {
        id: 0x23,
        name: "Mythril Sword",
        slot: EquipSlot::Weapon,
        restriction: CharRestriction::Only(VAHN),
        modifier: mk_modifier(50, 2, 0, 3, 0),
        buy_price: 1500,
        sell_price: 750,
    });

    // Noa - knuckles
    c.insert(EquipmentEntry {
        id: 0x24,
        name: "Bronze Knuckles",
        slot: EquipSlot::Weapon,
        restriction: CharRestriction::Only(NOA),
        modifier: mk_modifier(8, 0, 0, 1, 1),
        buy_price: 90,
        sell_price: 45,
    });
    c.insert(EquipmentEntry {
        id: 0x25,
        name: "Iron Knuckles",
        slot: EquipSlot::Weapon,
        restriction: CharRestriction::Only(NOA),
        modifier: mk_modifier(18, 0, 0, 2, 1),
        buy_price: 230,
        sell_price: 115,
    });
    c.insert(EquipmentEntry {
        id: 0x26,
        name: "Steel Knuckles",
        slot: EquipSlot::Weapon,
        restriction: CharRestriction::Only(NOA),
        modifier: mk_modifier(32, 0, 0, 3, 2),
        buy_price: 580,
        sell_price: 290,
    });

    // Gala - quarterstaves
    c.insert(EquipmentEntry {
        id: 0x27,
        name: "Wooden Staff",
        slot: EquipSlot::Weapon,
        restriction: CharRestriction::Only(GALA),
        modifier: mk_modifier(12, 1, 0, 0, 0),
        buy_price: 110,
        sell_price: 55,
    });
    c.insert(EquipmentEntry {
        id: 0x28,
        name: "Iron Staff",
        slot: EquipSlot::Weapon,
        restriction: CharRestriction::Only(GALA),
        modifier: mk_modifier(22, 2, 0, 1, 0),
        buy_price: 260,
        sell_price: 130,
    });
    c.insert(EquipmentEntry {
        id: 0x29,
        name: "Steel Staff",
        slot: EquipSlot::Weapon,
        restriction: CharRestriction::Only(GALA),
        modifier: mk_modifier(38, 3, 0, 2, 0),
        buy_price: 620,
        sell_price: 310,
    });

    // ===== Helmets (slot 1) =====
    c.insert(EquipmentEntry {
        id: 0x40,
        name: "Cloth Cap",
        slot: EquipSlot::Helmet,
        restriction: CharRestriction::Any,
        modifier: mk_modifier(0, 2, 0, 0, 0),
        buy_price: 80,
        sell_price: 40,
    });
    c.insert(EquipmentEntry {
        id: 0x41,
        name: "Leather Helm",
        slot: EquipSlot::Helmet,
        restriction: CharRestriction::Any,
        modifier: mk_modifier(0, 5, 0, 0, 0),
        buy_price: 200,
        sell_price: 100,
    });
    c.insert(EquipmentEntry {
        id: 0x42,
        name: "Iron Helm",
        slot: EquipSlot::Helmet,
        restriction: CharRestriction::Any,
        modifier: mk_modifier(0, 10, 0, 0, -1),
        buy_price: 500,
        sell_price: 250,
    });
    c.insert(EquipmentEntry {
        id: 0x43,
        name: "Mythril Helm",
        slot: EquipSlot::Helmet,
        restriction: CharRestriction::Any,
        modifier: mk_modifier(0, 18, 0, 0, 0),
        buy_price: 1200,
        sell_price: 600,
    });

    // ===== Body armor (slot 2) =====
    c.insert(EquipmentEntry {
        id: 0x60,
        name: "Cloth Robe",
        slot: EquipSlot::BodyArmor,
        restriction: CharRestriction::Any,
        modifier: mk_modifier(0, 0, 3, 0, 1),
        buy_price: 100,
        sell_price: 50,
    });
    c.insert(EquipmentEntry {
        id: 0x61,
        name: "Leather Vest",
        slot: EquipSlot::BodyArmor,
        restriction: CharRestriction::Any,
        modifier: mk_modifier(0, 0, 7, 0, 0),
        buy_price: 240,
        sell_price: 120,
    });
    c.insert(EquipmentEntry {
        id: 0x62,
        name: "Chain Mail",
        slot: EquipSlot::BodyArmor,
        restriction: CharRestriction::Any,
        modifier: mk_modifier(0, 0, 15, 0, -2),
        buy_price: 600,
        sell_price: 300,
    });
    c.insert(EquipmentEntry {
        id: 0x63,
        name: "Plate Mail",
        slot: EquipSlot::BodyArmor,
        restriction: CharRestriction::Any,
        modifier: mk_modifier(0, 0, 25, 0, -4),
        buy_price: 1400,
        sell_price: 700,
    });

    // ===== Hand guards (slot 3) =====
    c.insert(EquipmentEntry {
        id: 0x80,
        name: "Cloth Wrap",
        slot: EquipSlot::HandGuard,
        restriction: CharRestriction::Any,
        modifier: mk_modifier(0, 1, 1, 0, 0),
        buy_price: 60,
        sell_price: 30,
    });
    c.insert(EquipmentEntry {
        id: 0x81,
        name: "Leather Bracelet",
        slot: EquipSlot::HandGuard,
        restriction: CharRestriction::Any,
        modifier: mk_modifier(0, 3, 3, 0, 1),
        buy_price: 180,
        sell_price: 90,
    });
    c.insert(EquipmentEntry {
        id: 0x82,
        name: "Iron Gauntlets",
        slot: EquipSlot::HandGuard,
        restriction: CharRestriction::Any,
        modifier: mk_modifier(1, 6, 6, 0, -1),
        buy_price: 460,
        sell_price: 230,
    });

    // ===== Boots (slot 4) =====
    c.insert(EquipmentEntry {
        id: 0xA0,
        name: "Cloth Shoes",
        slot: EquipSlot::Boot,
        restriction: CharRestriction::Any,
        modifier: mk_modifier(0, 0, 1, 2, 0),
        buy_price: 60,
        sell_price: 30,
    });
    c.insert(EquipmentEntry {
        id: 0xA1,
        name: "Leather Boots",
        slot: EquipSlot::Boot,
        restriction: CharRestriction::Any,
        modifier: mk_modifier(0, 0, 3, 4, 0),
        buy_price: 200,
        sell_price: 100,
    });
    c.insert(EquipmentEntry {
        id: 0xA2,
        name: "Iron Boots",
        slot: EquipSlot::Boot,
        restriction: CharRestriction::Any,
        modifier: mk_modifier(0, 0, 7, 2, 0),
        buy_price: 480,
        sell_price: 240,
    });
    c.insert(EquipmentEntry {
        id: 0xA3,
        name: "Wind Boots",
        slot: EquipSlot::Boot,
        restriction: CharRestriction::Any,
        // Ability bit 12 = "evasion bonus" - mirrors retail's hidden flag.
        modifier: mk_modifier_with_ability(0, 0, 5, 2, 0, 12),
        buy_price: 1100,
        sell_price: 550,
    });

    // ===== Rings (slots 5/6) =====
    c.insert(EquipmentEntry {
        id: 0xC0,
        name: "Power Ring",
        slot: EquipSlot::Ring1,
        restriction: CharRestriction::Any,
        modifier: mk_modifier(5, 0, 0, 0, 0),
        buy_price: 800,
        sell_price: 400,
    });
    c.insert(EquipmentEntry {
        id: 0xC1,
        name: "Defense Ring",
        slot: EquipSlot::Ring1,
        restriction: CharRestriction::Any,
        modifier: mk_modifier(0, 4, 4, 0, 0),
        buy_price: 800,
        sell_price: 400,
    });
    c.insert(EquipmentEntry {
        id: 0xC2,
        name: "Speed Ring",
        slot: EquipSlot::Ring2,
        restriction: CharRestriction::Any,
        modifier: mk_modifier(0, 0, 0, 0, 5),
        buy_price: 1000,
        sell_price: 500,
    });
    c.insert(EquipmentEntry {
        id: 0xC3,
        name: "Hit Ring",
        slot: EquipSlot::Ring2,
        restriction: CharRestriction::Any,
        modifier: mk_modifier(0, 0, 0, 5, 0),
        buy_price: 1000,
        sell_price: 500,
    });

    // ===== Accessories (slot 7) =====
    c.insert(EquipmentEntry {
        id: 0xE0,
        name: "Goblin Foot",
        slot: EquipSlot::Accessory,
        restriction: CharRestriction::Any,
        // Ability bit 4 = "encounter rate down" (a synthetic catalog bit;
        // the retail encounter modifiers are the High/Low Encounter passives
        // 0x3B/0x3C consumed by World::encounter_rate_modifiers).
        modifier: mk_modifier_with_ability(0, 0, 0, 0, 0, 4),
        buy_price: 1500,
        sell_price: 750,
    });
    c.insert(EquipmentEntry {
        id: 0xE1,
        name: "Wisdom Ring",
        slot: EquipSlot::Accessory,
        restriction: CharRestriction::Any,
        // Ability bit 7 = "MP cost reduced".
        modifier: mk_modifier_with_ability(0, 2, 2, 0, 0, 7),
        buy_price: 2000,
        sell_price: 1000,
    });
    c.insert(EquipmentEntry {
        id: 0xE2,
        name: "Lucky Charm",
        slot: EquipSlot::Accessory,
        restriction: CharRestriction::Any,
        // Ability bit 9 = "bonus EXP".
        modifier: mk_modifier_with_ability(0, 0, 0, 1, 1, 9),
        buy_price: 2400,
        sell_price: 1200,
    });

    c
}

/// PORT: FUN_800430AC
///
/// Party-wide **accessory unequip-by-id**. Walks the present-party list
/// `present` in its own order (retail: member ids at `0x80084598+`, count at
/// `DAT_80084594`, records at `0x80084708 + id * 0x414`) - a roster member
/// who is not in it keeps what they wear - and scans each
/// record's three accessory ("Goods") slots - equipment indices `5..=7`,
/// record offsets `+0x19B..0x19D` (Ring 1 / Ring 2 / Accessory), then the
/// extra slots a run rule opens. On the
/// **first** slot whose byte equals `item_id` it zeroes the slot and
/// stops. Returns `true` when a slot was cleared (retail return `0`) and
/// `false` when no member carries the id (retail `0x100`).
///
/// Faithful edge: retail compares the raw slot byte, so `item_id == 0`
/// matches the first *empty* accessory slot and still reports success.
///
/// The caller is pinned, and it is not a menu flow: the field VM's
/// **TAKE_ITEM** arm reaches it as a *fallback*. That arm is op `0x4C`
/// `MENU_CTRL` outer-nibble **5**, sub-op **2** - `[4C, 52, item_id]`, entry 2
/// of the 5-entry sub-table at VA `0x801CEF30` (field overlay 0897, file
/// `+0x718`), dispatched at `0x801E1790`. It is *not* a top-level opcode,
/// which is why looking for it in the `0x21..0x4F` main table finds nothing.
/// At `0x801E1ABC..0x801E1AEC` in `FUN_801DE840` (disassembly, not the
/// decompile) the arm installs the active item window
/// (`FUN_8004313C`), consumes one of the operand id from the bag
/// (`FUN_80042310(id, 1)`), sign-extends the result and compares it
/// against the `0x100` not-found sentinel - and **only when the bag does
/// not hold the item** does it `jal FUN_800430AC` with the same id. The
/// program counter advances by `3` on both paths (the `addiu s8,s8,3`
/// sits in the call's delay slot), so the fallback costs no extra
/// operand. The sibling give path at `0x801E0448` is the same window
/// install followed by `FUN_800421D4(id, 1)`.
///
/// So a script that takes away an accessory the player is *wearing*
/// still removes it. Without the fallback the item survives on the
/// character and the script's precondition silently fails.
///
/// Wired. `FieldHostImpl` in `legaia_engine_core::world::vm_hosts` overrides
/// `take_item` - consume one from the bag, and **only** on the
/// `0x100` miss call this kernel.
///
/// The order is asserted rather than described: engine-core's `take_item` integration test
/// fails 4 of 5 without the override, and reading the sentinel the other way
/// round (running both effects) leaves only
/// `take_item_prefers_the_bag_over_the_worn_copy` failing - so each half of
/// the branch is pinned by a test that distinguishes it.
///
/// Two earlier readings of this row were wrong and are recorded because both
/// were plausible. "The engine's field VM has no take-item opcode at all" was
/// false - the arm was decoded and executed, just modelled as a "menu
/// activation poll" that halted at PC, which both named the wrong thing and
/// stalled the script on 63 disc sites across 13 scenes. And the follow-up
/// "what is left is the world-side override" was true only until that override
/// landed; this paragraph is what replaced it.
pub fn party_unequip_accessory_by_id(
    party: &mut legaia_save::Party,
    present: &[u8],
    item_id: u8,
) -> bool {
    for &id in present {
        let Some(member) = party.members.get_mut(usize::from(id)) else {
            continue;
        };
        if let Some(i) = member.accessory_position(item_id) {
            member.set_worn_slot(legaia_save::ACCESSORY_SLOT_0 + i, 0);
            return true;
        }
    }
    false
}

/// PORT: FUN_800302E4
///
/// Equipment **stat-field accessor**. Given an item `id` (whose high nibble
/// `id & 0xF000` tags its id space) and a `field` selector, resolves the id
/// to an 8-byte equip stat-bonus record (`DAT_80074F68`,
/// [`legaia_game_tables::equip_stats`]) and returns the requested stat combination.
///
/// Id-space tags (`id & 0xF000`):
/// - `0x1000` / `0x6000` / `0x9000`: `id & 0x3FF` is an **inventory-slot
///   index**; the real item id is read from the live inventory-slot block
///   (retail `0x80085958 + (id & 0x3FF) * 2`), supplied by `inventory_slot`.
/// - `0x7000`: `id & 0x3FF` is a **direct** item id.
/// - any other tag: returns `0`.
///
/// The resolved item id selects the equip record via `equip_bonus` (retail's
/// un-gated `item_table[id].byte(+1)` -> `DAT_80074F68` double-indirect; a
/// caller typically passes `|id| table.bonus(id as u8)`). `field` picks the
/// value returned:
/// - `0`: def-up (`+2`) + def-down (`+3`) — total defence
/// - `1`: def-up (`+2`)
/// - `2`: attack (`+1`) + `agility_term(resolved_id)` — where `agility_term`
///   is retail's overlay-resident `FUN_801DD0C0(_, id, 0)`, injected by the
///   caller because it needs runtime context absent from this kernel
/// - `3`: attack (`+1`) + def-down (`+3`)
/// - any other field: `0`
///
/// Returns `0` when the tag is unrecognised, the resolved id has no equip
/// record, or the field is out of range (retail falls through to the shared
/// epilogue returning `0` in each case). Note `param_1` (the retail first
/// arg) is dead except as the passthrough to `FUN_801DD0C0`, so it is folded
/// into the caller's `agility_term` closure rather than taken here.
///
/// REPLACED-BY: [`legaia_engine_battle::battle_stats::compute_battle_stats`] over a
/// trial-equipped record (`crate::equip_session::EquipSession::preview_candidate`),
/// which is what feeds the Equip screen's stat-compare columns on both hosts
/// and needs no row word at all. The argument this kernel takes is a
/// **class-tagged row-entry word** (`0x1000` / `0x6000` / `0x7000` /
/// `0x9000`) out of retail's list-node model, and nothing in the engine
/// produces one - the same substitution [`crate::menu_list_rows`] records as
/// family 2 in its module heading, for the two resolvers over that same id
/// space. Adopting the word here would be a change of representation, not a
/// call insertion, so no host is owed one.
pub fn equip_stat_field(
    id: u16,
    field: u8,
    inventory_slot: impl Fn(u16) -> u8,
    equip_bonus: impl Fn(u16) -> Option<legaia_game_tables::equip_stats::EquipBonus>,
    agility_term: impl Fn(u16) -> u32,
) -> u32 {
    let resolved = match id & 0xf000 {
        // Inventory-slot indirection: the low bits index the live slot block,
        // whose byte is the real item id (read unmasked in retail).
        0x1000 | 0x6000 | 0x9000 => inventory_slot(id & 0x3ff) as u16,
        // Direct item id.
        0x7000 => id & 0x3ff,
        _ => return 0,
    };
    let Some(b) = equip_bonus(resolved) else {
        return 0;
    };
    match field {
        0 => b.def_up() as u32 + b.def_down() as u32,
        1 => b.def_up() as u32,
        2 => b.attack() as u32 + agility_term(resolved),
        3 => b.attack() as u32 + b.def_down() as u32,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // -- party_unequip_accessory_by_id (FUN_800430AC) ------------------

    const ALL: [u8; 3] = [0, 1, 2];

    fn party_with_goods(goods: &[[u8; 3]]) -> legaia_save::Party {
        let mut p = legaia_save::Party::zeroed(goods.len());
        for (m, g) in p.members.iter_mut().zip(goods) {
            let mut eq = m.equipment();
            eq.slots[5..8].copy_from_slice(g);
            m.set_equipment(eq);
        }
        p
    }

    #[test]
    fn unequip_clears_first_matching_goods_slot_only() {
        // Member 0 carries 0x42 twice; only the first match clears.
        let mut p = party_with_goods(&[[0x42, 0x42, 0x11], [0x42, 0, 0]]);
        assert!(party_unequip_accessory_by_id(&mut p, &ALL, 0x42));
        assert_eq!(p.members[0].equipment().slots[5..8], [0, 0x42, 0x11]);
        // Member 1 untouched (the scan stopped at member 0).
        assert_eq!(p.members[1].equipment().slots[5], 0x42);
    }

    #[test]
    fn unequip_scans_later_members_when_earlier_lack_the_id() {
        let mut p = party_with_goods(&[[0x11, 0x12, 0x13], [0, 0x99, 0]]);
        assert!(party_unequip_accessory_by_id(&mut p, &ALL, 0x99));
        assert_eq!(p.members[1].equipment().slots[5..8], [0, 0, 0]);
        // Member 0 untouched.
        assert_eq!(p.members[0].equipment().slots[5..8], [0x11, 0x12, 0x13]);
    }

    #[test]
    fn unequip_misses_report_the_retail_0x100_case() {
        let mut p = party_with_goods(&[[0x11, 0x12, 0x13]]);
        assert!(!party_unequip_accessory_by_id(&mut p, &ALL, 0x99));
        // Weapon/armor slots (0..5) are never scanned - an id living
        // there does not count.
        let mut eq = p.members[0].equipment();
        eq.slots[0] = 0x99;
        p.members[0].set_equipment(eq);
        assert!(!party_unequip_accessory_by_id(&mut p, &ALL, 0x99));
        assert!(!party_unequip_accessory_by_id(
            &mut legaia_save::Party::zeroed(0),
            &ALL,
            0x11
        ));
    }

    #[test]
    fn unequip_id_zero_matches_an_empty_slot_faithfully() {
        // Retail compares the raw byte, so id 0 "clears" the first empty
        // goods slot and reports success.
        let mut p = party_with_goods(&[[0x11, 0, 0x13]]);
        assert!(party_unequip_accessory_by_id(&mut p, &ALL, 0));
        assert_eq!(p.members[0].equipment().slots[5..8], [0x11, 0, 0x13]);
    }

    #[test]
    fn slot_index_round_trip() {
        for i in 0..8u8 {
            let s = EquipSlot::from_index(i).unwrap();
            assert_eq!(s.as_index(), i);
        }
        assert!(EquipSlot::from_index(8).is_none());
    }

    #[test]
    fn slot_labels_unique() {
        let labels: Vec<&str> = (0..8u8)
            .map(|i| EquipSlot::from_index(i).unwrap().label())
            .collect();
        let unique: std::collections::HashSet<&&str> = labels.iter().collect();
        assert_eq!(unique.len(), labels.len());
    }

    #[test]
    fn vanilla_catalog_non_empty() {
        let c = vanilla_equipment_catalog();
        assert!(c.len() >= 25);
    }

    #[test]
    fn vanilla_catalog_per_slot_non_empty() {
        let c = vanilla_equipment_catalog();
        for slot in [
            EquipSlot::Weapon,
            EquipSlot::Helmet,
            EquipSlot::BodyArmor,
            EquipSlot::HandGuard,
            EquipSlot::Boot,
            EquipSlot::Ring1,
            EquipSlot::Ring2,
            EquipSlot::Accessory,
        ] {
            let count = c.for_slot(slot).count();
            assert!(count > 0, "no entries for {:?}", slot);
        }
    }

    #[test]
    fn vahn_can_equip_swords_only() {
        let c = vanilla_equipment_catalog();
        let vahn_weapons: Vec<_> = c
            .for_char(VAHN)
            .filter(|e| e.slot == EquipSlot::Weapon)
            .collect();
        // Vahn-only swords + any-character weapons (none in this catalog).
        assert!(vahn_weapons.iter().all(|e| e.name.contains("Sword")));
        assert!(vahn_weapons.len() >= 4);
    }

    #[test]
    fn noa_can_equip_knuckles_only() {
        let c = vanilla_equipment_catalog();
        let noa_weapons: Vec<_> = c
            .for_char(NOA)
            .filter(|e| e.slot == EquipSlot::Weapon)
            .collect();
        assert!(noa_weapons.iter().all(|e| e.name.contains("Knuckles")));
    }

    #[test]
    fn shared_armor_visible_to_all() {
        let c = vanilla_equipment_catalog();
        for char_slot in 0..3u8 {
            let count = c
                .for_char(char_slot)
                .filter(|e| e.slot == EquipSlot::Helmet)
                .count();
            assert!(count >= 4, "{char_slot} sees too few helmets ({count})");
        }
    }

    #[test]
    fn modifier_table_has_every_entry() {
        let c = vanilla_equipment_catalog();
        let table = c.to_modifier_table();
        for entry in c.iter() {
            assert!(
                table.get(entry.id).is_some(),
                "missing in modifier table: {:#04x}",
                entry.id
            );
        }
    }

    #[test]
    fn ability_bit_packed_correctly() {
        let m = mk_modifier_with_ability(0, 0, 0, 0, 0, 12);
        // Bit 12 => byte 1, bit 4 => 0x10.
        assert_eq!(m.ability_bits[1], 0x10);
        assert_eq!(m.ability_bits[0], 0x00);
    }

    #[test]
    fn disc_equip_info_gates_by_mask_and_category() {
        use legaia_game_tables::equip_stats::EquipSlot as Disc;
        let info = DiscEquipInfo::from_entries([
            (
                0x20,
                DiscEquipEntry {
                    mask: 1,
                    category: Disc::Weapon,
                    is_ra_seru: false,
                    passive_index: None,
                },
            ),
            (
                0xC0,
                DiscEquipEntry {
                    mask: 7,
                    category: Disc::Head,
                    is_ra_seru: false,
                    passive_index: None,
                },
            ),
        ]);
        assert!(info.is_equipment(0x20));
        assert!(!info.is_equipment(0x21));
        // Vahn-only weapon.
        assert!(info.can_equip(0x20, 0));
        assert!(!info.can_equip(0x20, 1));
        assert!(!info.can_equip(0x20, 2));
        // Universal accessory.
        assert!(info.can_equip(0xC0, 0));
        assert!(info.can_equip(0xC0, 2));
        // Non-equipment id never equips.
        assert!(!info.can_equip(0x21, 0));
        assert_eq!(info.category(0x20), Some(Disc::Weapon));
        assert_eq!(info.category(0xC0), Some(Disc::Head));
        assert_eq!(info.category(0x21), None);
        assert_eq!(info.len(), 2);
    }

    /// The `+5` column the shop's item-detail window needs. It is **row**-keyed,
    /// because the retail renderer indexes `0x80074F68 + subtype*8` off the
    /// item record's `+1` byte and several item ids share a row.
    #[test]
    fn the_passive_column_is_row_keyed_and_defaults_to_the_sentinel() {
        use legaia_game_tables::equip_stats::{EquipStatTable, PASSIVE_NONE};
        // A synthetic SCUS: PS-X EXE header, then an item property table and a
        // bonus table at their retail VAs. No Sony bytes.
        let t_addr = 0x8007_0000u32;
        let t_size = 0x0001_0000u32;
        let mut scus = vec![0u8; 0x800 + t_size as usize];
        scus[0..8].copy_from_slice(b"PS-X EXE");
        scus[0x18..0x1C].copy_from_slice(&t_addr.to_le_bytes());
        scus[0x1C..0x20].copy_from_slice(&t_size.to_le_bytes());
        let off = |va: u32| (va - t_addr) as usize + 0x800;
        // Item 0x20 -> bonus row 2, item 0x30 -> bonus row 2 as well (a shared
        // row, the case an id-keyed view would flatten).
        for (id, row) in [(0x20u32, 2u8), (0x30, 2), (0x40, 5)] {
            let base = off(0x8007_4368 + id * 0x0C);
            scus[base] = 1; // kind = equipment
            scus[base + 1] = row;
        }
        // Row 2 grants passive 0x11; row 5 carries the sentinel.
        let row = |n: u32| off(0x8007_4F68 + n * 8);
        scus[row(2) + 5] = 0x11;
        scus[row(2) + 7] = 0x40; // weapon
        scus[row(5) + 5] = PASSIVE_NONE;
        scus[row(5) + 7] = 0x40;

        let table = EquipStatTable::from_scus(&scus).expect("synthetic table parses");
        let info = DiscEquipInfo::from_disc(&table);
        // Row-keyed: the renderer's own index space.
        assert_eq!(info.row_passive_index(2), 0x11);
        assert_eq!(info.row_passive_index(5), PASSIVE_NONE);
        // Rows past the parsed set answer the sentinel, not a stale neighbour.
        assert_eq!(info.row_passive_index(200), PASSIVE_NONE);
        // Id-keyed view agrees for both ids that share row 2.
        assert_eq!(info.passive_index(0x20), Some(0x11));
        assert_eq!(info.passive_index(0x30), Some(0x11));
        // The sentinel reads as "no passive", not as index 0x40.
        assert_eq!(info.passive_index(0x40), None);
        assert_eq!(info.entry(0x40).map(|e| e.passive_index), Some(None));
        // A non-equipment id has no entry at all.
        assert_eq!(info.passive_index(0x21), None);
        // A hand-built info carries no rows, so the row view is all sentinel.
        let bare = DiscEquipInfo::from_entries([]);
        assert_eq!(bare.row_passive_index(2), PASSIVE_NONE);
    }

    #[test]
    fn engine_slot_disc_category_maps_only_unambiguous_slots() {
        use legaia_game_tables::equip_stats::EquipSlot as Disc;
        assert_eq!(
            engine_slot_disc_category(EquipSlot::Weapon),
            Some(Disc::Weapon)
        );
        assert_eq!(
            engine_slot_disc_category(EquipSlot::BodyArmor),
            Some(Disc::Body)
        );
        assert_eq!(
            engine_slot_disc_category(EquipSlot::Helmet),
            Some(Disc::Head)
        );
        assert_eq!(
            engine_slot_disc_category(EquipSlot::Boot),
            Some(Disc::Footwear)
        );
        // Ambiguous slots (the disc +7 byte can't separate them).
        assert_eq!(engine_slot_disc_category(EquipSlot::HandGuard), None);
        assert_eq!(engine_slot_disc_category(EquipSlot::Ring1), None);
        assert_eq!(engine_slot_disc_category(EquipSlot::Ring2), None);
        assert_eq!(engine_slot_disc_category(EquipSlot::Accessory), None);
    }

    #[test]
    fn buy_sell_consistent() {
        let c = vanilla_equipment_catalog();
        for entry in c.iter() {
            // Sell is exactly 50% of buy by retail convention.
            assert_eq!(
                entry.sell_price * 2,
                entry.buy_price,
                "{} buy/sell mismatch",
                entry.name
            );
        }
    }

    #[test]
    fn power_ring_atk_bonus_resolves() {
        let c = vanilla_equipment_catalog();
        let ring = c.get(0xC0).unwrap();
        assert_eq!(ring.modifier.atk, 5);
    }

    #[test]
    fn wind_boots_grant_speed_and_evasion_bit() {
        let c = vanilla_equipment_catalog();
        let boots = c.get(0xA3).unwrap();
        // Footwear boosts SPD; the evasion flavour is the hidden ability bit.
        assert!(boots.modifier.spd > 0);
        // Ability bit 12 set (evasion flag).
        assert_ne!(boots.modifier.ability_bits[1] & 0x10, 0);
    }

    // -- equip_stat_field (FUN_800302E4) -------------------------------

    use legaia_game_tables::equip_stats::EquipBonus;

    // raw = [INT, ATK, UDF, LDF, SPD, passive, mask, slot]
    const REC_10: EquipBonus = EquipBonus {
        raw: [0, 10, 5, 3, 0, 0x40, 7, 0x40],
    };

    // A closure resolving item id 0x30 -> REC_10, everything else missing.
    fn bonus_30(id: u16) -> Option<EquipBonus> {
        (id == 0x30).then_some(REC_10)
    }

    #[test]
    fn direct_id_selects_each_field() {
        // 0x7000-tagged direct id 0x30, no agility term.
        let zero = |_: u16| 0u32;
        let no_inv = |_: u16| 0u8;
        let f = |field| equip_stat_field(0x7030, field, no_inv, bonus_30, zero);
        assert_eq!(f(0), 5 + 3); // def-up + def-down
        assert_eq!(f(1), 5); // def-up
        assert_eq!(f(2), 10); // attack + agility(0)
        assert_eq!(f(3), 10 + 3); // attack + def-down
    }

    #[test]
    fn field_two_adds_agility_term_keyed_on_resolved_id() {
        // agility_term is applied only for field 2, and receives the resolved
        // id (0x30), not the tagged input.
        let agl = |resolved: u16| if resolved == 0x30 { 7 } else { 999 };
        let got = equip_stat_field(0x7030, 2, |_| 0, bonus_30, agl);
        assert_eq!(got, 10 + 7);
    }

    #[test]
    fn inventory_tag_resolves_through_slot_block() {
        // 0x1000/0x6000/0x9000 read the item id out of the inventory slot.
        // Slot 5 holds item id 0x30.
        let inv = |slot: u16| if slot == 5 { 0x30 } else { 0 };
        for tag in [0x1000u16, 0x6000, 0x9000] {
            let got = equip_stat_field(tag | 5, 1, inv, bonus_30, |_| 0);
            assert_eq!(got, 5, "tag {tag:#06x}");
        }
        // A slot holding an unequippable id yields 0 (no record).
        let got = equip_stat_field(0x1000 | 6, 1, inv, bonus_30, |_| 0);
        assert_eq!(got, 0);
    }

    #[test]
    fn unknown_tag_returns_zero() {
        // 0x2000 is not a recognised id space.
        let got = equip_stat_field(0x2030, 0, |_| 0x30u8, bonus_30, |_| 0);
        assert_eq!(got, 0);
    }

    #[test]
    fn missing_record_and_bad_field_return_zero() {
        // Direct id with no equip record.
        assert_eq!(equip_stat_field(0x7099, 0, |_| 0, bonus_30, |_| 0), 0);
        // Valid record but out-of-range field.
        assert_eq!(equip_stat_field(0x7030, 4, |_| 0, bonus_30, |_| 0), 0);
        assert_eq!(equip_stat_field(0x7030, 200, |_| 0, bonus_30, |_| 0), 0);
    }
}
