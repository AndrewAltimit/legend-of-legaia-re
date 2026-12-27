//! Builders for each pause-menu sub-session from the live `World`.

use super::*;

/// The members a pause-menu picker lists, as `(roster id, record)`: the
/// **present party** in party-list order, not every roster record.
///
/// Retail's item and spell flows hand the cursor kernel the party count
/// (`lbu a1,0x454(s0)` over `0x80084140`, i.e. `0x80084594`) and resolve the
/// picked row through the roster id bytes (`lbu a2,0x458(v0)`, `0x80084598 +
/// cursor`) before calling the applier - `FUN_801D8308` at `0x801D83C0` /
/// `0x801D851C` for an item, `FUN_801D9594` at `0x801D964C` / `0x801D96BC`
/// for a spell. The New Game template seeds every record, so a roster walk
/// offered Noa, Gala and Terra as heal targets to a Vahn travelling alone,
/// and an item used on one of them was spent on a member not in the party.
// REF: FUN_801D8308, FUN_801D9594
fn present_members(world: &World) -> Vec<(usize, &legaia_save::CharacterRecord)> {
    world
        .present_party_list()
        .into_iter()
        .filter_map(|slot| {
            let i = usize::from(slot);
            let member = world.party.roster.members.get(i)?;
            (member.hp_mp_sp().hp_max != 0).then_some((i, member))
        })
        .collect()
}

pub(super) fn build_spell_session(world: &World, catalog: &SpellCatalog) -> SpellMenuSession {
    let names = world.party.roster_names();
    let party: Vec<SpellCasterSlot> = present_members(world)
        .into_iter()
        .map(|(i, member)| {
            let hms = member.hp_mp_sp();
            let list = member.spell_list();
            let n = list.count as usize;
            // An expansion pack's spells the member knows, under their menu
            // ids, after the record's own.
            let mut spells = list.ids[..n].to_vec();
            let mut spell_levels = list.levels[..n].to_vec();
            for id in world.expansion_pack_spell_ids(i as u8) {
                let level = world
                    .expansion_pack_spell(id)
                    .and_then(|s| world.pack_spell_progress().level(i as u8, &s.key))
                    .map_or(1, |l| l.level);
                spells.push(id);
                spell_levels.push(level);
            }
            SpellCasterSlot {
                slot: i as u8,
                name: names.get(i).cloned().unwrap_or_default(),
                hp: hms.hp_cur,
                mp: hms.mp_cur,
                hp_max: hms.hp_max,
                mp_max: hms.mp_max,
                level: member.magic_rank(),
                spells,
                spell_levels,
                // Per-caster MP-cost ability bits: retail's kernel reads the
                // caster's own record `+0xF4` word (`0x800353B4`), so this is
                // keyed by the roster record, not by battle ordinal (the
                // `character_ability_bits` mirror is ordinal-indexed and
                // names a different member once `active_party` reorders).
                ability_bits: legaia_engine_battle::spells::record_ability_word(member),
                // Retail's caster gate reads `record[0x196 + table[char]]`,
                // the halfword table at 0x8007B424 (`lbu v0,0x75e(v0)` at
                // 0x801D908C), and buzzes on an empty Ra-Seru byte.
                ra_seru_missing: legaia_engine_menus::equip_session::RETAIL_RASERU_EQUIP_BYTE
                    .get(i)
                    .is_some_and(|&b| member.equipment().slots[b as usize] == 0),
            }
        })
        .collect();
    let targets: Vec<SpellTargetRow> = present_members(world)
        .into_iter()
        .map(|(i, member)| {
            let hms = member.hp_mp_sp();
            SpellTargetRow {
                slot: i as u8,
                name: names.get(i).cloned().unwrap_or_default(),
                hp: hms.hp_cur,
                hp_max: hms.hp_max,
            }
        })
        .collect();
    // Retail's list build asks the spell-record broadcast `FUN_8003053C`
    // whether each spell would affect anybody (`0x80031210`), and both cast
    // flows ask again before they commit (`0x801D954C` / `0x801D98B4`).
    let mut unaffected: Vec<u8> = Vec::new();
    for c in &party {
        for &id in &c.spells {
            if crate::menu_validator::spell_affects_anyone(world, id) == Some(false)
                && !unaffected.contains(&id)
            {
                unaffected.push(id);
            }
        }
    }
    SpellMenuSession::new(party, targets, catalog.clone())
        .with_unaffected_spells(unaffected)
        .with_caster_cursor(legaia_engine_menus::field_menu::party_cursor_on_entry(
            legaia_engine_menus::field_menu::PartyCursorScreen::SpellCaster,
            world.menu.party_cursor,
        ))
}

fn build_inventory_session(world: &World) -> InventoryUseSession {
    let names = world.party.roster_names();
    // Retail's Use-list row order when the on-disc effect table is installed
    // (`WorldBagRows::bag_use_rows`, the SCUS content-id-3 builder over the bag's
    // active window): slot walk, three-buffer grouping, field context. The
    // id-sorted fallback is what a disc-free host gets - with no descriptors
    // there is nothing to group by. The paired PauseItemRow list is built in
    // the same order; keep these in lockstep.
    let (items, bag_slots): (Vec<u8>, Vec<u8>) = match world.bag_use_rows(false) {
        Some(rows) => (
            rows.iter().map(|r| r.id).collect(),
            rows.iter().map(|r| r.slot).collect(),
        ),
        None => {
            let mut v: Vec<u8> = world
                .party
                .inventory
                .iter()
                .filter_map(|(id, qty)| if *qty > 0 { Some(*id) } else { None })
                .collect();
            v.sort_unstable();
            (v, Vec::new())
        }
    };
    let targets: Vec<InvTargetRow> = present_members(world)
        .into_iter()
        .map(|(i, member)| {
            let hms = member.hp_mp_sp();
            let mut row = InvTargetRow::new(i as u8, names.get(i).cloned().unwrap_or_default())
                .with_stats(hms.hp_cur, hms.hp_max, hms.mp_cur, hms.mp_max)
                .with_statuses(
                    world
                        .battle
                        .status_effects
                        .statuses(i as u8)
                        .iter()
                        .map(|s| s.kind),
                );
            // A fallen ally (HP 0) gates revive items in / heals out.
            row.alive = !(hms.hp_cur == 0 && hms.hp_max > 0);
            row
        })
        .collect();
    let names = items
        .iter()
        .filter_map(|&id| Some((id, world.item_display_name(id)?)))
        .collect();
    // The list's applicability gate is retail's probe `FUN_8003043C` when the
    // disc item-effect table is installed, so a row it greys cannot be used.
    let unaffected: Vec<u8> = items
        .iter()
        .copied()
        .filter(|&id| crate::menu_validator::item_affects_anyone(world, id) == Some(false))
        .collect();
    let ids = items.clone();
    let session = InventoryUseSession::new(
        world.tables.item_catalog.clone(),
        items,
        targets,
        InventoryContext::Field,
    );
    let session = if world.tables.item_effects.is_some() {
        // The target confirm is the validator too (`FUN_801D8308`), per
        // item and present member.
        let accepted: Vec<(u8, u8)> = ids
            .iter()
            .flat_map(|&id| {
                session
                    .targets
                    .iter()
                    .map(move |t| (id, t.slot))
                    .collect::<Vec<_>>()
            })
            .filter(|&(id, slot)| {
                crate::menu_validator::item_target_valid(world, id, slot) == Some(true)
            })
            .collect();
        session
            .with_field_probe(unaffected)
            .with_field_target_gate(accepted)
    } else {
        session
    };
    session
        .with_item_names(names)
        // The row payloads: retail's list entries carry a bag slot, and Use /
        // Throw Out remove from the slot the row named.
        .with_bag_slots(bag_slots)
}

/// Resolve one item id's name / description / passive lines through the
/// world's disc text tables, with the curated catalog and a raw-id spelling
/// as fallbacks.
///
/// Lifted out of the Items-screen session builder because it is not the
/// Items screen's: retail's item-info panel (`FUN_801D0F1C`) is opened by
/// window 17 on the Items screen **and** by window 24 on the Equip screen's
/// candidate step, off the same table. Keeping the resolution inside one
/// screen's builder is why the Equip screen showed raw ids where retail
/// shows names.
pub fn item_display_text(world: &World, id: u8) -> ItemDisplayText {
    let text = world.menu.text.as_ref();
    ItemDisplayText {
        name: if id == legaia_engine_menus::equip_session::REMOVE_ROW_ID {
            // Id 0 names no item: it is the equip list's Remove row, whose
            // word the executable holds. Empty makes the screen use its own.
            text.and_then(|t| t.remove_row.clone()).unwrap_or_default()
        } else {
            world
                .item_display_name(id)
                .or_else(|| {
                    world
                        .tables
                        .item_catalog
                        .get(id)
                        .map(|e| e.name.to_string())
                })
                .unwrap_or_else(|| format!("Item {id:02X}"))
        },
        desc: text
            .and_then(|t| t.item_desc(id))
            .unwrap_or_default()
            .to_string(),
        passive: text.and_then(|t| t.item_passive_text(id)),
        // `FUN_801D0F1C` asks for the scope icon only on a kind-2 item that
        // grants a passive.
        scope_icon: text
            .and_then(|t| t.passives.as_ref()?.passive_index(id))
            .and(world.tables.item_effects.as_ref())
            .filter(|e| e.kind(id) == 2)
            .and_then(|e| e.descriptor(e.subtype(id)))
            .map(|e| legaia_engine_menus::pause_screens::item_scope_icon(&e)),
        detail: text.and_then(|t| t.item_detail.as_ref()).map(|tables| {
            use legaia_engine_menus::shop::{expand_name_escapes_bytes, item_detail_line};
            let line = item_detail_line(tables, id);
            let names = world.party.roster_names();
            ItemDetailText {
                text: expand_name_escapes_bytes(&line.text, |esc, who| {
                    (esc == 0xC1).then(|| names.get(usize::from(who)).cloned())?
                }),
                stats: line
                    .stats
                    .iter()
                    .map(|st| {
                        (
                            tables
                                .stat_labels
                                .get(st.label)
                                .cloned()
                                .unwrap_or_default(),
                            st.label_dx,
                            st.value_dx,
                            st.value,
                        )
                    })
                    .collect(),
            }
        }),
    }
}

/// Build the retail Items screen session: the item-use flow plus the
/// per-row display data (real bag counts; names / descriptions /
/// accessory passive lines resolved through the world's disc text tables
/// with catalog + raw-id fallbacks).
pub fn build_pause_items_session(world: &World) -> PauseItemsSession {
    let inner = build_inventory_session(world);
    let slots = inner.bag_slots.clone();
    // The dim / alt-ink bits each list build gives a slot - the row ink the
    // list kernel stages from them is per list (`list_row_ink`).
    let ink_bits = |rows: Option<Vec<crate::bag_rows::BagRow>>| {
        rows.unwrap_or_default()
            .into_iter()
            .map(|r| {
                let mut bits = 0u16;
                if r.dim {
                    bits |= legaia_engine_menus::menu_list_rows::ROW_DISABLED;
                }
                if r.alt_ink {
                    bits |= legaia_engine_menus::menu_list_rows::ROW_ALT_INK;
                }
                (r.slot, bits)
            })
            .collect::<std::collections::HashMap<u8, u16>>()
    };
    let use_bits = ink_bits(world.bag_use_rows(false));
    let throw_bits = ink_bits(world.bag_throw_out_rows());
    let rows: Vec<PauseItemRow> = inner
        .items
        .iter()
        .enumerate()
        .map(|(i, &id)| {
            let t = item_display_text(world, id);
            let slot = slots.get(i).copied().unwrap_or(0);
            PauseItemRow {
                id,
                slot,
                name: t.name,
                count: world.party.inventory.get(&id).copied().unwrap_or(0),
                desc: t.desc,
                passive: t.passive,
                detail: t.detail,
                scope_icon: t.scope_icon,
                use_bits: use_bits.get(&slot).copied().unwrap_or(0),
                throw_bits: throw_bits.get(&slot).copied().unwrap_or(0),
            }
        })
        .collect();
    // The Throw Out command's own row order (content id 0x22). The screen is
    // built in the Use order (content id 3), and this is a bag-slot sequence,
    // so the command window can permute the rows it already holds.
    let throw_out_slots: Vec<u8> = world
        .bag_throw_out_rows()
        .map(|rows| rows.iter().map(|r| r.slot).collect())
        .unwrap_or_default();
    PauseItemsSession::new(inner, rows)
        .with_arrange_rank(world.menu.arrange_rank.clone())
        .with_warp_destinations(warp_destinations(world))
        .with_throw_out_row_order(throw_out_slots)
        .with_incense_window(world.locomotion.walk_regen_window)
        .with_party_cursor(world.menu.party_cursor)
}

/// The visible rows of the quick-travel landmark list - the Door of Wind
/// destination list, and the same set the world-map landmark menu shows.
///
/// A faithful walk of `FUN_80030628` case `0x19`
/// (`0x80031870..0x800318dc`) over the disc placement table
/// ([`legaia_game_tables::worldmap_menu`], installed by
/// [`World::install_menu_text`]):
///
/// - records run to the `name_idx == 0xFF` terminator (the parser already
///   stops there);
/// - a record whose `name_idx` repeats the **last accepted** row's is
///   skipped (`0x800318a8`: the compare is against `s0`, which only
///   advances on an accept, so a locked landmark does not shadow the next
///   record that shares its name);
/// - the survivor is gated on system flag `discovery_flag + 0x20`
///   (`0x800318b4`, `FUN_8003CE64` = [`World::system_flag_test`]);
/// - an accepted row is pushed as the string id `0x8000 | record_index`
///   (`0x800318c0`), which is why [`WarpDestination::record_index`] is the
///   record ordinal and not the visible one.
///
/// Empty when the executable was not reachable at boot - the route then
/// opens an empty list rather than an invented one.
///
/// PORT: FUN_80030628 (case 0x19: the landmark-list build)
pub fn warp_destinations(
    world: &World,
) -> Vec<legaia_engine_menus::pause_screens::WarpDestination> {
    let Some(menu) = world.menu.worldmap_menu.as_ref() else {
        return Vec::new();
    };
    let rows = legaia_engine_menus::menu_list_rows::landmark_list_rows(
        menu.placements
            .iter()
            .map(|p| (p.index, p.name_idx, p.discovery_flag)),
        |flag| world.system_flag_test(flag),
    );
    let mut out = Vec::new();
    for row in rows {
        let index = u32::from(row & !legaia_engine_menus::menu_list_rows::CLASS_LANDMARK);
        let Some(p) = menu.placements.iter().find(|p| p.index == index) else {
            continue;
        };
        out.push(legaia_engine_menus::pause_screens::WarpDestination {
            record_index: p.index,
            name: menu
                .names
                .get(p.name_idx as usize)
                .cloned()
                .unwrap_or_default(),
            scene_id: p.scene_id,
            menu_x: p.menu_x,
            menu_y: p.menu_y,
        });
    }
    out
}

pub(super) fn build_equip_session(
    world: &World,
    char_slot: u8,
    equipment: &EquipmentTable,
) -> EquipSession {
    // The session works in the engine's slot order; the record's `+0x196`
    // bytes are retail's, reordered per character on the way in.
    let record_for = |slot: u8| {
        world
            .party
            .roster
            .members
            .get(slot as usize)
            .map(|c| {
                let mut r = stat_record_from_character(c);
                r.equip =
                    legaia_engine_menus::equip_session::engine_equip_from_record(r.equip, slot);
                r
            })
            .unwrap_or_default()
    };
    let session = EquipSession::new(
        record_for(char_slot),
        world.party.inventory.clone(),
        equipment.clone(),
        StatusModifiers::default(),
        Vec::new(),
    );
    // The Best-Equipment chooser's weapon arm scores each candidate through
    // `FUN_801DD0C0` against the menu overlay's category table. Without the
    // table installed the check returns 0 for every weapon and the pick
    // collapses onto raw ATK - which is the routine's own empty-table arm,
    // but not what a retail disc produces. `World::install_menu_overlay_tables`
    // fills it, so both hosts get it from the boot call they already make.
    let session = session
        .with_active_party_slot(char_slot)
        .with_goods_slots(world.accessory_slots() as u8)
        .with_weapon_category(world.menu.item_category.clone());
    // Disc restrictions when the boot parsed them: the candidate list is
    // then the retail one - the `+6` character mask and `+7` category for
    // the four armament rows, and the class-2 Goods index for the three
    // Goods rows - instead of the `id >> 5` placeholder rule, which offers
    // a Goods row the wrong id band entirely. Both hosts reach this one
    // builder, so the screens cannot disagree.
    match world.tables.equip_stats.as_ref() {
        Some(stats) => {
            let mut info = legaia_engine_menus::equipment::DiscEquipInfo::from_disc(stats);
            if let Some(effects) = world.tables.item_effects.as_ref() {
                info.install_goods(effects);
            }
            session.with_restrictions(info, char_slot)
        }
        None => session,
    }
}
