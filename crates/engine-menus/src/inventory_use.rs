//! Inventory item-use session.
//!
//! State machine that drives the "open inventory → pick item → pick target
//! → use it" flow shared between the field menu and the battle command
//! menu. Engines own a single [`InventoryUseSession`] for the lifetime of
//! the inventory screen; per-frame they push input events and drain
//! [`InventoryUseEvent`]s to forward into render / sound / world side-
//! effects.
//!
//! ## State graph
//!
//! ```text
//! Browsing(item_cursor)
//!    ↓ Confirm        ↑ Cancel
//! TargetSelect(target_cursor)
//!    ↓ Confirm        ↑ Cancel
//! Done(ItemOutcome)    ← terminal; engines re-construct the session for
//!                       the next inventory open
//! ```
//!
//! `Cancel` from `Browsing` returns `Aborted` (engine closes the menu).
//! `Cancel` from `TargetSelect` falls back to `Browsing` with the same
//! `item_cursor`. `Confirm` on a row whose item isn't usable in the current
//! context (battle / field) bounces with no state change.
//!
//! ## Inputs
//!
//! Engines forward generic [`InventoryUseInput`] events. The mapping from
//! actual key bindings (Z = Confirm, X = Cancel, arrows for navigation)
//! lives in `legaia_engine_system::input` and is engine-side.

use crate::items::{ItemCatalog, ItemEffect, ItemEntry, ItemOutcome, TargetSnapshot, status_bit};
use legaia_engine_battle_vm::status_effects::StatusKind;

/// Where the session is being driven from. Filters which items show up
/// (`usable_in_battle` vs `usable_in_field`) and which targets are
/// pickable (party only in field, party + monsters in battle).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InventoryContext {
    Battle,
    Field,
}

impl InventoryContext {
    /// `true` if `entry` is usable in this context.
    pub fn allows(&self, entry: &ItemEntry) -> bool {
        match self {
            InventoryContext::Battle => entry.usable_in_battle,
            InventoryContext::Field => entry.usable_in_field,
        }
    }
}

/// Per-target view the session shows in the target-select column.
#[derive(Debug, Clone)]
pub struct TargetRow {
    /// Slot index (0..=2 party, 3..=7 monster).
    pub slot: u8,
    /// Display name. Engines populate from save record / monster data.
    pub name: String,
    /// `true` if the target is `is_dead == false`.
    pub alive: bool,
    /// `true` for an enemy (monster) row. Offensive items (Damage / Capture)
    /// require this; heals / cures / revives require it to be `false`.
    pub is_enemy: bool,
    pub hp: u16,
    pub hp_max: u16,
    pub mp: u16,
    pub mp_max: u16,
    /// Bitset of [`StatusKind`]s currently afflicting this target (bit
    /// `status_bit(kind)`). Drives the cure-item usability gate: an
    /// Antidote / Medicine is only offered when a curable status is present.
    /// Builders that don't track status leave this `0` (no afflictions).
    pub status_mask: u8,
}

impl TargetRow {
    pub fn new(slot: u8, name: impl Into<String>) -> Self {
        Self {
            slot,
            name: name.into(),
            alive: true,
            is_enemy: false,
            hp: 0,
            hp_max: 0,
            mp: 0,
            mp_max: 0,
            status_mask: 0,
        }
    }

    pub fn with_stats(mut self, hp: u16, hp_max: u16, mp: u16, mp_max: u16) -> Self {
        self.hp = hp;
        self.hp_max = hp_max;
        self.mp = mp;
        self.mp_max = mp_max;
        self
    }

    /// Mark this row as an enemy (monster) target. Offensive items route here.
    pub fn with_enemy(mut self, is_enemy: bool) -> Self {
        self.is_enemy = is_enemy;
        self
    }

    /// Set the raw affliction bitset (see [`Self::status_mask`]).
    pub fn with_status_mask(mut self, mask: u8) -> Self {
        self.status_mask = mask;
        self
    }

    /// Set the affliction bitset from an iterator of [`StatusKind`]s.
    pub fn with_statuses(mut self, kinds: impl IntoIterator<Item = StatusKind>) -> Self {
        self.status_mask = kinds.into_iter().fold(0, |m, k| m | status_bit(k));
        self
    }

    /// `true` if `kind` currently afflicts this target.
    pub fn has_status(&self, kind: StatusKind) -> bool {
        self.status_mask & status_bit(kind) != 0
    }

    pub fn is_dead(&self) -> bool {
        !self.alive
    }

    /// Snapshot the target's stats for the item resolver.
    pub fn snapshot(&self) -> TargetSnapshot {
        TargetSnapshot {
            hp: self.hp,
            hp_max: self.hp_max,
            mp: self.mp,
            mp_max: self.mp_max,
            is_dead: !self.alive,
            status_mask: self.status_mask,
        }
    }
}

/// Inputs the session consumes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InventoryUseInput {
    Up,
    Down,
    /// Page back - the list kernel's Left (`0x80032B90`). Only a session
    /// built with [`InventoryUseSession::with_list_kernel_rows`] pages; any
    /// other list ignores it.
    Left,
    /// Page forward - the list kernel's Right (`0x80032C1C`).
    Right,
    Confirm,
    Cancel,
}

/// Rows one page of the battle Item window shows: placement record `0x16`'s
/// content box is `131 x 120`, and the list allocator's
/// `visible = (content_h - 4) / 0xE` makes that `8` (`FUN_80030104`). The
/// window builder's `battle_item_ui::ROWS_PER_PAGE` is the same number.
pub const BATTLE_ITEM_LIST_ROWS: usize = 8;

/// The kind-4 list kernel's view of a session's rows: one row per entry of
/// [`InventoryUseSession::items`], in the builder's order, each enabled or
/// disabled (`0x800`), paged `page_rows` at a time. See
/// [`InventoryUseSession::with_list_kernel_rows`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListKernelRows {
    /// The row's `0x800` bit: drawn grey, a Confirm on it buzzes.
    pub disabled: Vec<bool>,
    /// Rows one page shows (`visible = (content_h - 4) / 0xE`).
    pub page_rows: usize,
}

/// State the session is currently in. Engines render based on this plus
/// the `cursor`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InventoryUseState {
    /// Browsing the item list. `cursor` indexes into [`InventoryUseSession::filtered_items`].
    Browsing { cursor: usize },
    /// Picking a target. `cursor` indexes into [`InventoryUseSession::targets`].
    /// `item_cursor` is preserved so Cancel returns to the same item row.
    TargetSelect { item_cursor: usize, cursor: usize },
    /// An all-party item's confirm: no row to pick, Confirm applies it to the
    /// whole party and Cancel returns to the list (the field's sub-screen `9`,
    /// `FUN_801D7FF8`, `FUN_801D688C` over zero rows; the battle's `0x66`).
    AllPartyConfirm { item_cursor: usize },
    /// An all-enemies item's confirm (the descriptor's `0x40 | 0x20`, the
    /// battle's `0x5D`): no row to pick, Confirm commits it on the whole
    /// enemy row and Cancel returns to the list. The Spikefish Flute is the
    /// one retail consumable that raises it.
    AllEnemiesConfirm { item_cursor: usize },
    /// Terminal - the engine should drain the outcome and dispose of the
    /// session.
    Done(ItemOutcome),
    /// Terminal - the player cancelled out of `Browsing`.
    Aborted,
}

/// Per-frame events the session emits. Engines react: play a UI blip,
/// log to the battle HUD, etc.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InventoryUseEvent {
    /// Cursor moved (item list or target list - the state field tells
    /// you which).
    CursorMoved,
    /// Confirm pressed but the action wasn't valid (no items / dead
    /// target / etc.). Engines play a buzz blip.
    InvalidConfirm,
    /// Successful confirm on an item row - entered target-select.
    EnteredTargetSelect,
    /// Successful confirm on a target row - completed with outcome.
    Used { slot: u8, outcome: ItemOutcome },
    /// Cancelled out (either back to browse, or out of session).
    Cancelled,
}

/// One rendered row of the item-use list: a unique item id with its stack
/// count, in first-seen bag order (see [`InventoryUseSession::menu_view`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemMenuRow {
    pub id: u8,
    /// Catalog display name, or the `Item NN` fallback for an uncataloged id.
    pub name: String,
    /// Stack count across every bag slot holding this id.
    pub count: u8,
    /// `true` when the id passes the active context filter; failing rows
    /// draw dimmed but stay visible.
    pub admissible: bool,
}

/// Windowed-menu projection of an [`InventoryUseSession`] - the row list
/// both hosts render, with the cursor already mapped into it.
#[derive(Debug, Clone, Default)]
pub struct ItemMenuView {
    pub rows: Vec<ItemMenuRow>,
    /// Index into [`Self::rows`] of the row under the item cursor (the
    /// browsing cursor, or the held row during target select). `None` when
    /// the filtered bag is empty or the session is terminal.
    pub cursor_row: Option<usize>,
    /// `true` while the session is picking a target.
    pub target_select: bool,
    /// Cursor into the session's `targets` while `target_select`.
    pub target_cursor: usize,
    /// The item id under the cursor, if any.
    pub selected_id: Option<u8>,
}

/// One target row of the battle item window's target-select panel.
#[derive(Debug, Clone, Default)]
pub struct BattleItemTargetRow {
    pub name: String,
    pub hp: u16,
    pub hp_max: u16,
    pub mp: u16,
    pub mp_max: u16,
    pub alive: bool,
}

/// Owned projection of the open **battle** item menu - what both play
/// hosts hand to `legaia_engine_ui::battle_item_ui` (built by
/// `legaia_engine_battle_hud::battle_item_menu_model`, which is the single place the gating
/// and text resolution live).
#[derive(Debug, Clone, Default)]
pub struct BattleItemMenuModel {
    pub view: ItemMenuView,
    /// The highlighted item's disc info-window line, when resolved.
    pub description: Option<String>,
    /// Acting party member's display name (the middle breadcrumb).
    pub actor_name: String,
    /// `(rows, cursor)` while the session is picking a target.
    pub targets: Option<(Vec<BattleItemTargetRow>, usize)>,
}

/// One inventory use session.
#[derive(Debug, Clone)]
pub struct InventoryUseSession {
    /// Items the player currently holds (count > 0 entries from the
    /// player's inventory). Order is the canonical "first picked up
    /// first shown" - engines pre-sort if they want a different order.
    pub items: Vec<u8>,
    /// Available targets (party in field; party + monsters in battle).
    pub targets: Vec<TargetRow>,
    /// Per-item filtered indices into `items` (only usable-in-context
    /// items show up).
    pub filtered_items: Vec<usize>,
    /// Physical **bag slot** of each entry in [`Self::items`], parallel to it.
    ///
    /// Retail's list rows carry a slot, not an id: the selected payload
    /// `_DAT_8007BB88` is a bag slot index, and the Throw Out confirm zeroes
    /// `bag[cursor*2]` - the slot the row named. A bag holed at slots 1 / 3 / 6
    /// still shows six rows, so the row ordinal and the slot diverge as soon as
    /// anything above the selection is empty; removing by the row's id instead
    /// picks whichever slot the window scan reaches first.
    ///
    /// Empty when the host built the session without a slot-indexed bag, which
    /// is the disc-free case; consumers fall back to the id-addressed removal.
    pub bag_slots: Vec<u8>,
    /// Bag count per entry of `items`, for a session whose entries are one
    /// per stack. Empty: every entry is one unit.
    pub bag_counts: Vec<u8>,
    pub state: InventoryUseState,
    pub events: Vec<InventoryUseEvent>,
    pub context: InventoryContext,
    /// The catalog the session resolves item ids against.
    pub catalog: ItemCatalog,
    /// Slots the completed use applied to. A single-target use records one
    /// slot; an all-party item ([`ItemCatalog::is_all_party`]) records every
    /// living ally it healed. Consumers (field + battle item menus) iterate
    /// this to fold the outcome into the world, decrementing one item copy
    /// regardless of how many targets were affected.
    pub used_slots: Vec<u8>,
    /// The item id the completed use consumed. `None` until a use completes
    /// (or if the session aborts). Set explicitly because [`Self::current_item`]
    /// returns `None` once the session reaches [`InventoryUseState::Done`].
    pub used_item: Option<u8>,
    /// Physical bag slot [`Self::used_item`] came out of, when known.
    pub used_slot: Option<u8>,
    /// Item ids the pause-menu Throw Out sub-flow discarded (whole stacks -
    /// the retail confirm zeroes both bytes of the bag slot pair,
    /// `FUN_801D8734`). Applied to the world by
    /// `legaia_engine_menu_runtime::field_menu_dispatch::apply_inventory_outcome` regardless of
    /// whether a use also completed.
    pub thrown_items: Vec<u8>,
    /// Physical bag slot of each entry in [`Self::thrown_items`], when the
    /// session was built with [`Self::bag_slots`]. Same length or empty.
    pub thrown_slots: Vec<u8>,
    /// Item ids a **special Use route** committed one copy of - the fixed
    /// ids `FUN_801D8A58` / `FUN_801D8B90` / `FUN_801D8D94` each hand
    /// `FUN_80042310(id, 1)` on their confirm beat (Door of Light `0x88`,
    /// Door of Wind `0x89`, Incense `0x8A`).
    ///
    /// Separate from [`Self::used_item`] because those routes never enter
    /// this session's own use flow (they bypass the catalog and the target
    /// panel entirely), and separate from [`Self::thrown_items`] because a
    /// throw-out zeroes the whole stack while these take exactly one copy.
    /// A list, not an `Option`, because the Incense route returns to the Use
    /// list and can commit again before the screen closes.
    /// Drained by `legaia_engine_menu_runtime::field_menu_dispatch::apply_inventory_outcome`.
    pub consumed_items: Vec<u8>,
    /// Display names by item id, ahead of [`Self::catalog`]'s.
    ///
    /// The catalog holds the **usable** items (the effect-descriptor rows), so
    /// a weapon or key item in the bag has no entry there. The battle Item
    /// window lists every held id (unusable ones dimmed), and without these
    /// names such a row printed its raw id (`Item 22`, `Item A6`) where retail
    /// prints the static item-name table's name (issue #556). Hosts fill it
    /// from the disc's name table; empty falls back to the catalog.
    pub item_names: std::collections::BTreeMap<u8, String>,
    /// The field list's applicability answers from retail's own probe: the
    /// ids `FUN_8003043C` (the action validator over the present party)
    /// answers "would do nothing" for. `None` keeps the catalog-side
    /// reconstruction [`item_has_valid_target`], which is what a host without
    /// the disc item-effect table has. Battle never reads it.
    pub field_unaffected: Option<Vec<u8>>,
    /// The `(item id, target slot)` pairs retail's target confirm accepts,
    /// when the host can answer for it: `FUN_801D8308` runs the action
    /// validator `FUN_8003FB10` on the picked member (`0x801D8448`) and buzzes
    /// cue `0x23` on a refusal. So a heal refuses a member at full HP, an MP
    /// restore a fallen one, and a Hyper-Art book every member but its owner
    /// (arms `0x0B..=0x0D` match the slot exactly and ignore HP). `None`
    /// keeps the catalog-side [`target_valid_for_effect`].
    pub field_target_gate: Option<Vec<(u8, u8)>>,
    /// The list kernel's rows, when the session draws one row per bag slot
    /// and steps its cursor the way `FUN_80032A44` does (the battle Item
    /// window). `None` keeps the id-merged rows and the filtered-cursor walk.
    pub list_rows: Option<Box<ListKernelRows>>,
    /// Retail's single-enemy item picker (state `0x5B`), when the host runs
    /// it (the host holds its ring): the picker's confirm
    /// (`0x801D24AC..0x801D2540`) takes whatever seat the ring put the cursor
    /// on, an ally included, so the battle confirm skips the side test for
    /// the two items it serves. `false` keeps the fixed picker. See
    /// `docs/reference/glitches/items-and-equipment.md` (enemy items aimed
    /// at an ally).
    pub retail_enemy_confirm: bool,
}

/// The ring retail's single-enemy item picker walks, built as the picker
/// opens with the acting member's stored target as its head **unchecked**
/// (`FUN_801D8A88`, `sb v0,0x245(v1)` at `0x801D8B30`, ahead of the
/// monster-seat test at `0x801D1918..0x801D1950`), in retail pool space
/// (party seats `0..=2`, monster seats `3..=7`): `ring[0]` the live-monster
/// count, `ring[1]` the head (the acting member's stored target), `ring[2..]`
/// the three nearest other monsters (`ctx[+0x244..+0x248]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetailEnemyRing {
    pub ring: [u8; 5],
}

/// Whether `effect` is one the single-enemy picker serves: the item window's
/// `0x40`-set, `0x20`-clear descriptor fork, which on the disc is the Point
/// Card and the Lippian Flute.
pub fn single_enemy_item(effect: &ItemEffect) -> bool {
    matches!(
        effect,
        ItemEffect::PointCardStrike | ItemEffect::SummonFlute
    )
}

impl InventoryUseSession {
    /// Construct a fresh session. The session enters [`InventoryUseState::Browsing`]
    /// at cursor 0 if there's at least one filtered item; otherwise it
    /// starts in `Aborted` state (engines should still render the empty
    /// menu, but Confirm will no-op).
    pub fn new(
        catalog: ItemCatalog,
        items: Vec<u8>,
        targets: Vec<TargetRow>,
        context: InventoryContext,
    ) -> Self {
        let filtered_items = filter_items(&items, &catalog, context, &targets, None);
        // Empty filter still starts at the browsing screen - engines need
        // to render the "no items" overlay rather than insta-abort.
        let state = InventoryUseState::Browsing { cursor: 0 };
        Self {
            items,
            targets,
            filtered_items,
            state,
            events: Vec::new(),
            context,
            catalog,
            used_slots: Vec::new(),
            used_item: None,
            used_slot: None,
            thrown_items: Vec::new(),
            thrown_slots: Vec::new(),
            consumed_items: Vec::new(),
            bag_slots: Vec::new(),
            bag_counts: Vec::new(),
            item_names: std::collections::BTreeMap::new(),
            field_unaffected: None,
            field_target_gate: None,
            list_rows: None,
            retail_enemy_confirm: false,
        }
    }

    /// Drive the list the way retail's kind-4 list kernel `FUN_80032A44`
    /// does, over rows the SCUS content builder `FUN_80030628` built.
    ///
    /// `items` (with [`Self::bag_counts`] / [`Self::bag_slots`] parallel to
    /// it) must already be the builder's rows: **one per bag slot**, so an id
    /// held in two slots - Vahn's and Noa's halves of the bag before a
    /// normalize merges them - is two rows, each with its own count.
    /// `disabled` is each row's `0x800` bit.
    ///
    /// Under this mode the browsing cursor is the kernel's selected row:
    ///
    /// - it rests on every row, disabled ones included; a Confirm on a
    ///   disabled row buzzes (`0x80032D04`, cue `0x23`);
    /// - Up / Down wrap **inside the page** (`0x80032AE8..0x80032B84`: Down
    ///   past the page's last row, or the list's, lands on the page top);
    /// - Left / Right flip a page while one is there
    ///   (`0x80032B90..0x80032C70`), Right clamping the row to the last.
    ///
    /// PORT: FUN_80032A44 (navigation and the disabled-row confirm)
    pub fn with_list_kernel_rows(mut self, disabled: Vec<bool>, page_rows: usize) -> Self {
        self.list_rows = Some(Box::new(ListKernelRows {
            disabled,
            page_rows: page_rows.max(1),
        }));
        self.refresh_filter();
        self
    }

    /// The pad press that moves the browsing cursor one step toward list row
    /// `row` under the list kernel's law - Right / Left to reach its page,
    /// then Down inside it - or `None` when the cursor is on it (or the
    /// session is not browsing). For a scripted hand: Down alone never leaves
    /// a page.
    pub fn browse_pad_toward(&self, row: usize) -> Option<u16> {
        use legaia_engine_system::input::PadButton;
        let InventoryUseState::Browsing { cursor } = self.state else {
            return None;
        };
        if cursor == row || row >= self.filtered_items.len() {
            return None;
        }
        let Some(rows) = self.list_rows.as_ref().map(|l| l.page_rows) else {
            return Some(PadButton::Down.mask());
        };
        let pad = match (row / rows).cmp(&(cursor / rows)) {
            std::cmp::Ordering::Greater => PadButton::Right,
            std::cmp::Ordering::Less => PadButton::Left,
            std::cmp::Ordering::Equal => PadButton::Down,
        };
        Some(pad.mask())
    }

    /// Whether filtered row `idx` can be confirmed: a list-kernel row
    /// without the disabled bit, or any row of a filtered list.
    pub fn row_enabled(&self, idx: usize) -> bool {
        idx < self.filtered_items.len() && !self.row_disabled(idx)
    }

    /// Whether row `idx` carries the list kernel's disabled bit.
    fn row_disabled(&self, idx: usize) -> bool {
        self.list_rows
            .as_ref()
            .and_then(|l| l.disabled.get(idx).copied())
            .unwrap_or(false)
    }

    /// Answer the field list's applicability gate with retail's probe
    /// ([`Self::field_unaffected`]): `unaffected` are the ids it greys.
    pub fn with_field_probe(mut self, unaffected: Vec<u8>) -> Self {
        self.field_unaffected = Some(unaffected);
        self.refresh_filter();
        self
    }

    /// Answer the target confirm with retail's validator
    /// ([`Self::field_target_gate`]): `accepted` are the `(id, slot)` pairs
    /// it takes.
    pub fn with_field_target_gate(mut self, accepted: Vec<(u8, u8)>) -> Self {
        self.field_target_gate = Some(accepted);
        self
    }

    /// Install display names by id ([`Self::item_names`]).
    pub fn with_item_names(mut self, names: std::collections::BTreeMap<u8, String>) -> Self {
        self.item_names = names;
        self
    }

    /// The row label for `id`: the installed name, else the catalog's, else
    /// the raw id in hex.
    pub fn item_label(&self, id: u8) -> String {
        self.item_names
            .get(&id)
            .cloned()
            .or_else(|| self.catalog.get(id).map(|e| e.name.to_string()))
            .unwrap_or_else(|| format!("Item {id:02X}"))
    }

    /// Remove the item at flat index `idx` from the session's list (the
    /// pause-menu Throw Out delete), re-derive the context filter and
    /// The physical bag slot the item cursor currently sits on, or `None`
    /// when the session carries no [`Self::bag_slots`].
    ///
    /// Works in both list states: browsing, and target select (which preserves
    /// the item cursor so Cancel returns to the same row).
    pub fn cursor_bag_slot(&self) -> Option<u8> {
        let cursor = match self.state {
            InventoryUseState::Browsing { cursor } => cursor,
            InventoryUseState::TargetSelect { item_cursor, .. }
            | InventoryUseState::AllPartyConfirm { item_cursor }
            | InventoryUseState::AllEnemiesConfirm { item_cursor } => item_cursor,
            _ => return None,
        };
        let idx = *self.filtered_items.get(cursor)?;
        self.bag_slots.get(idx).copied()
    }

    /// Install the per-entry bag counts: the session's entries are one per
    /// stack, and a row prints the bag's count.
    pub fn with_bag_counts(mut self, counts: Vec<u8>) -> Self {
        self.bag_counts = counts;
        self
    }

    /// The bag count entry `idx` stands for: one per entry when the session
    /// was built with the bag's stacks flattened to one entry per unit.
    fn bag_count_of(&self, idx: usize) -> u8 {
        self.bag_counts.get(idx).copied().unwrap_or(1)
    }

    /// Install the per-entry bag slots (the row payloads).
    pub fn with_bag_slots(mut self, slots: Vec<u8>) -> Self {
        self.bag_slots = slots;
        self
    }

    /// clamp a browsing cursor back into the filtered range. No-op when
    /// `idx` is out of range.
    pub fn remove_item_at(&mut self, idx: usize) {
        if idx >= self.items.len() {
            return;
        }
        self.items.remove(idx);
        self.refresh_filter();
    }

    /// Re-derive [`Self::filtered_items`] after an external edit of
    /// [`Self::items`] (throw-out delete, Arrange reorder) and clamp a
    /// browsing cursor back into the filtered range.
    pub fn refresh_filter(&mut self) {
        // The list kernel's cursor rests on every row: the filter is the
        // identity, and the disabled bit gates the confirm instead.
        self.filtered_items = if self.list_rows.is_some() {
            (0..self.items.len()).collect()
        } else {
            filter_items(
                &self.items,
                &self.catalog,
                self.context,
                &self.targets,
                self.field_unaffected.as_deref(),
            )
        };
        if let InventoryUseState::Browsing { cursor } = &mut self.state {
            *cursor = (*cursor).min(self.filtered_items.len().saturating_sub(1));
        }
    }

    /// True if this session is in a terminal state (`Done` / `Aborted`).
    pub fn is_done(&self) -> bool {
        matches!(
            self.state,
            InventoryUseState::Done(_) | InventoryUseState::Aborted
        )
    }

    /// The item row currently highlighted under the browsing cursor.
    /// Returns `None` if the session is in a non-browsing state, or if
    /// the filtered list is empty.
    pub fn current_item(&self) -> Option<&ItemEntry> {
        let cursor = match self.state {
            InventoryUseState::Browsing { cursor } => cursor,
            InventoryUseState::TargetSelect { item_cursor, .. }
            | InventoryUseState::AllPartyConfirm { item_cursor }
            | InventoryUseState::AllEnemiesConfirm { item_cursor } => item_cursor,
            _ => return None,
        };
        let item_idx = self.filtered_items.get(cursor).copied()?;
        let id = self.items.get(item_idx).copied()?;
        self.catalog.get(id)
    }

    /// Drain the event log. Engines call this once per frame to surface
    /// UI blips / log entries.
    pub fn drain_events(&mut self) -> Vec<InventoryUseEvent> {
        std::mem::take(&mut self.events)
    }

    /// Project the session into the shared windowed-menu shape: one row per
    /// unique item id in first-seen bag order with its stack count, plus
    /// where the cursor sits **in that row list**.
    ///
    /// The cursor mapping is the point: [`InventoryUseState::Browsing`]'s
    /// cursor indexes [`Self::filtered_items`], while the drawn list shows
    /// every owned id (inadmissible ones dimmed) - so a renderer that
    /// highlights `rows[cursor]` directly puts the highlight on the wrong
    /// row as soon as a filtered-out item precedes the selection. Both
    /// hosts draw from this projection instead.
    pub fn menu_view(&self) -> ItemMenuView {
        let filter_set: std::collections::HashSet<usize> =
            self.filtered_items.iter().copied().collect();
        let mut rows: Vec<ItemMenuRow> = Vec::new();
        let mut row_of_id: std::collections::HashMap<u8, usize> = std::collections::HashMap::new();
        let kernel = self.list_rows.is_some();
        for (i, id) in self.items.iter().enumerate() {
            // The list kernel's rows are the builder's, one per bag slot:
            // nothing merges, and the row's own bit decides its ink.
            if kernel {
                rows.push(ItemMenuRow {
                    id: *id,
                    name: self.item_label(*id),
                    count: self.bag_count_of(i),
                    admissible: !self.row_disabled(i),
                });
                continue;
            }
            match row_of_id.get(id) {
                Some(&r) => {
                    rows[r].count = rows[r].count.saturating_add(self.bag_count_of(i));
                }
                None => {
                    row_of_id.insert(*id, rows.len());
                    let name = self.item_label(*id);
                    rows.push(ItemMenuRow {
                        id: *id,
                        name,
                        count: self.bag_count_of(i),
                        admissible: filter_set.contains(&i),
                    });
                }
            }
        }
        let (item_cursor, target_select, target_cursor) = match self.state {
            InventoryUseState::Browsing { cursor } => (Some(cursor), false, 0),
            InventoryUseState::TargetSelect {
                item_cursor,
                cursor,
            } => (Some(item_cursor), true, cursor),
            InventoryUseState::AllPartyConfirm { item_cursor }
            | InventoryUseState::AllEnemiesConfirm { item_cursor } => (Some(item_cursor), true, 0),
            _ => (None, false, 0),
        };
        let selected_id = item_cursor
            .and_then(|c| self.filtered_items.get(c).copied())
            .and_then(|idx| self.items.get(idx).copied());
        let cursor_row = if kernel {
            item_cursor.filter(|&c| c < rows.len())
        } else {
            selected_id.and_then(|id| row_of_id.get(&id).copied())
        };
        ItemMenuView {
            rows,
            cursor_row,
            target_select,
            target_cursor,
            selected_id,
        }
    }

    /// Whether item `id` is used on the whole party in one confirm.
    pub fn is_all_party(&self, id: u8) -> bool {
        self.catalog.is_all_party(id)
    }

    /// Advance the session by one input event.
    pub fn input(&mut self, input: InventoryUseInput) {
        match self.state {
            InventoryUseState::Browsing { cursor } => self.input_browsing(cursor, input),
            InventoryUseState::TargetSelect {
                item_cursor,
                cursor,
            } => self.input_target_select(item_cursor, cursor, input),
            InventoryUseState::AllPartyConfirm { item_cursor }
            | InventoryUseState::AllEnemiesConfirm { item_cursor } => match input {
                InventoryUseInput::Confirm => {
                    if let Some(entry) = self.current_item().copied() {
                        self.confirm_all_party(entry);
                    }
                }
                InventoryUseInput::Cancel => {
                    self.state = InventoryUseState::Browsing {
                        cursor: item_cursor,
                    };
                    self.events.push(InventoryUseEvent::Cancelled);
                }
                _ => {}
            },
            // Terminal states swallow input.
            _ => {}
        }
    }

    fn input_browsing(&mut self, cursor: usize, input: InventoryUseInput) {
        let n = self.filtered_items.len();
        if let Some(page_rows) = self.list_rows.as_ref().map(|l| l.page_rows) {
            use legaia_engine_system::input::PadButton;
            let pad = match input {
                InventoryUseInput::Up => Some(PadButton::Up),
                InventoryUseInput::Down => Some(PadButton::Down),
                InventoryUseInput::Left => Some(PadButton::Left),
                InventoryUseInput::Right => Some(PadButton::Right),
                _ => None,
            };
            if let Some(pad) = pad {
                if n == 0 {
                    return;
                }
                let next = crate::pause_screens::list_kernel_navigate_rows(
                    cursor,
                    n,
                    pad.mask(),
                    page_rows,
                );
                self.state = InventoryUseState::Browsing { cursor: next };
                // Up / Down always queue the step cue (`0x80032C74`); a page
                // flip only when it flipped (`blez` at `0x80032B98`, the
                // `slt` at `0x80032C2C`).
                if matches!(pad, PadButton::Up | PadButton::Down) || next != cursor {
                    self.events.push(InventoryUseEvent::CursorMoved);
                }
                return;
            }
            if input == InventoryUseInput::Confirm && self.row_disabled(cursor) {
                self.events.push(InventoryUseEvent::InvalidConfirm);
                return;
            }
        }
        match input {
            // Only the list kernel pages.
            InventoryUseInput::Left | InventoryUseInput::Right => {}
            InventoryUseInput::Up => {
                if n == 0 {
                    return;
                }
                let new_cursor = if cursor == 0 { n - 1 } else { cursor - 1 };
                self.state = InventoryUseState::Browsing { cursor: new_cursor };
                self.events.push(InventoryUseEvent::CursorMoved);
            }
            InventoryUseInput::Down => {
                if n == 0 {
                    return;
                }
                let new_cursor = if cursor + 1 >= n { 0 } else { cursor + 1 };
                self.state = InventoryUseState::Browsing { cursor: new_cursor };
                self.events.push(InventoryUseEvent::CursorMoved);
            }
            InventoryUseInput::Confirm => {
                if n == 0 || self.targets.is_empty() {
                    self.events.push(InventoryUseEvent::InvalidConfirm);
                    return;
                }
                let entry = self.current_item().copied();
                // An all-enemies item (descriptor `0x40 | 0x20`) picks no row
                // either: the window's commit raises `0x5D` and a second press
                // commits it on the enemy row (`0x801D1968`, `0x801D278C`).
                if let Some(entry) = entry
                    && self.context.allows(&entry)
                    && self.catalog.is_enemy_side(entry.id)
                    && self.catalog.is_all_party(entry.id)
                {
                    if self
                        .targets
                        .iter()
                        .any(|t| target_valid_for_effect(&entry.effect, t))
                    {
                        self.state = InventoryUseState::AllEnemiesConfirm {
                            item_cursor: cursor,
                        };
                        self.events.push(InventoryUseEvent::EnteredTargetSelect);
                    } else {
                        self.events.push(InventoryUseEvent::InvalidConfirm);
                    }
                    return;
                }
                // All-party items (Healing Bloom / Fruit) pick no row: their
                // confirm screen takes one more Cross, which fans out across
                // every valid ally in one use.
                if let Some(entry) = entry
                    && self.context.allows(&entry)
                    && self.catalog.is_all_party(entry.id)
                    && effect_is_party_distributable(&entry.effect)
                {
                    if self
                        .targets
                        .iter()
                        .any(|t| target_valid_for_effect(&entry.effect, t))
                    {
                        self.state = InventoryUseState::AllPartyConfirm {
                            item_cursor: cursor,
                        };
                        self.events.push(InventoryUseEvent::EnteredTargetSelect);
                    } else {
                        self.events.push(InventoryUseEvent::InvalidConfirm);
                    }
                    return;
                }
                // Start the cursor on the first target that's valid for this
                // item's effect, so offensive items land on an enemy and heals
                // land on an ally without the player scrolling past the wrong
                // side. Falls back to row 0 when nothing matches.
                let start = entry
                    .map(|e| e.effect)
                    .and_then(|eff| {
                        // Land on the target that actually benefits (the hurt
                        // ally / the afflicted member), falling back to the
                        // first merely-valid row, then the first row on the
                        // item's own side (retail seeds the party band's
                        // cursor even when nobody needs the item), then 0.
                        self.targets
                            .iter()
                            .position(|t| effect_benefits_target(&eff, t))
                            .or_else(|| {
                                self.targets
                                    .iter()
                                    .position(|t| target_valid_for_effect(&eff, t))
                            })
                            .or_else(|| {
                                self.targets
                                    .iter()
                                    .position(|t| target_on_effect_side(&eff, t))
                            })
                    })
                    .unwrap_or(0);
                self.state = InventoryUseState::TargetSelect {
                    item_cursor: cursor,
                    cursor: start,
                };
                self.events.push(InventoryUseEvent::EnteredTargetSelect);
            }
            InventoryUseInput::Cancel => {
                self.state = InventoryUseState::Aborted;
                self.events.push(InventoryUseEvent::Cancelled);
            }
        }
    }

    /// Step the target cursor to the next row **on the item's own side**,
    /// wrapping - the retail walk shape. In battle state `0x64`
    /// (`FUN_801D0748`, `0x801D2BE8`/`0x801D2C78`) the item target cursor
    /// wraps strictly inside the seated party band `[0, ctx[+0x00])`; the
    /// enemy-side states (`0x5B`) ring over the monster seats instead. A
    /// wrong-side row is never reachable, whatever else (liveness, effect
    /// relevance) it may satisfy - retail's walk applies no other predicate.
    fn step_target_cursor(&self, cursor: usize, forward: bool) -> Option<usize> {
        let n = self.targets.len();
        if n == 0 {
            return None;
        }
        let side_ok = |i: usize| {
            self.current_item()
                .map(|e| target_on_effect_side(&e.effect, &self.targets[i]))
                .unwrap_or(true)
        };
        let step = |i: usize| {
            if forward {
                if i + 1 >= n { 0 } else { i + 1 }
            } else if i == 0 {
                n - 1
            } else {
                i - 1
            }
        };
        let mut i = step(cursor);
        for _ in 0..n {
            if side_ok(i) {
                return Some(i);
            }
            i = step(i);
        }
        None
    }

    fn input_target_select(&mut self, item_cursor: usize, cursor: usize, input: InventoryUseInput) {
        match input {
            // The battle tick folds the horizontal pad into Up / Down here
            // (state `0x64` steps on it); the session itself takes no page.
            InventoryUseInput::Left | InventoryUseInput::Right => {}
            InventoryUseInput::Up => {
                let Some(new_cursor) = self.step_target_cursor(cursor, false) else {
                    return;
                };
                self.state = InventoryUseState::TargetSelect {
                    item_cursor,
                    cursor: new_cursor,
                };
                self.events.push(InventoryUseEvent::CursorMoved);
            }
            InventoryUseInput::Down => {
                let Some(new_cursor) = self.step_target_cursor(cursor, true) else {
                    return;
                };
                self.state = InventoryUseState::TargetSelect {
                    item_cursor,
                    cursor: new_cursor,
                };
                self.events.push(InventoryUseEvent::CursorMoved);
            }
            InventoryUseInput::Confirm => {
                let Some(target) = self.targets.get(cursor).cloned() else {
                    self.events.push(InventoryUseEvent::InvalidConfirm);
                    return;
                };
                let Some(entry) = self.current_item().copied() else {
                    self.events.push(InventoryUseEvent::InvalidConfirm);
                    return;
                };
                if !self.context.allows(&entry) {
                    self.events.push(InventoryUseEvent::InvalidConfirm);
                    return;
                }
                // The battle sub-cursors commit on any seat they stand on: the
                // one-ally cursor `0x64` takes the confirm with no test of the
                // seat (`0x801D2A64..0x801D2AA4`, the commit through
                // `FUN_801DB81C`), and the item is spent at the commit and
                // lands at the dispatch through the applier, which does
                // nothing to a seat it cannot help. The cursor's walk keeps it
                // on the item's own side. The field screens ask the action
                // validator first and refuse (`FUN_801D8308` / `FUN_801D7FF8`).
                // PORT: FUN_801D0748 (`0x801D2A64..0x801D2AA4`, the one-ally confirm)
                let valid = match &self.field_target_gate {
                    Some(accepted) if self.context == InventoryContext::Field => {
                        accepted.contains(&(entry.id, target.slot))
                    }
                    // Retail's single-enemy picker commits whatever seat its
                    // ring put the cursor on, an ally included
                    // (`0x801D24AC..0x801D2540` re-validates nothing).
                    _ if self.context == InventoryContext::Battle
                        && self.retail_enemy_confirm
                        && single_enemy_item(&entry.effect) =>
                    {
                        true
                    }
                    _ if self.context == InventoryContext::Battle => {
                        target_on_effect_side(&entry.effect, &target)
                    }
                    _ => target_valid_for_effect(&entry.effect, &target),
                };
                if !valid {
                    self.events.push(InventoryUseEvent::InvalidConfirm);
                    return;
                }
                let outcome = crate::items::apply_effect(entry.effect, &target.snapshot());
                self.used_slots.push(target.slot);
                self.used_item = Some(entry.id);
                self.used_slot = self.cursor_bag_slot();
                self.state = InventoryUseState::Done(outcome);
                self.events.push(InventoryUseEvent::Used {
                    slot: target.slot,
                    outcome,
                });
            }
            InventoryUseInput::Cancel => {
                self.state = InventoryUseState::Browsing {
                    cursor: item_cursor,
                };
                self.events.push(InventoryUseEvent::Cancelled);
            }
        }
    }

    /// Resolve an all-party item against every valid ally target in one use.
    /// Records each affected slot in [`Self::used_slots`] and emits a `Used`
    /// event per ally; the terminal [`InventoryUseState::Done`] carries the
    /// first ally's outcome as a representative. Bounces with `InvalidConfirm`
    /// when no valid ally is present (e.g. the whole party is down). An
    /// all-enemies item takes the same path: its effect's validity names the
    /// living enemy rows instead.
    fn confirm_all_party(&mut self, entry: ItemEntry) {
        let mut first: Option<ItemOutcome> = None;
        for target in &self.targets {
            if !target_valid_for_effect(&entry.effect, target) {
                continue;
            }
            let outcome = crate::items::apply_effect(entry.effect, &target.snapshot());
            self.used_slots.push(target.slot);
            self.events.push(InventoryUseEvent::Used {
                slot: target.slot,
                outcome,
            });
            first.get_or_insert(outcome);
        }
        match first {
            Some(outcome) => {
                self.used_item = Some(entry.id);
                self.used_slot = self.cursor_bag_slot();
                self.state = InventoryUseState::Done(outcome);
            }
            None => self.events.push(InventoryUseEvent::InvalidConfirm),
        }
    }
}

/// Whether an effect makes sense to fan out across the whole party. The
/// all-party flag also rides on field-utility items (warp / encounter-rate),
/// so the session only distributes ally-beneficial restorative effects;
/// anything else falls back to the single-target flow.
fn effect_is_party_distributable(effect: &ItemEffect) -> bool {
    matches!(
        effect,
        ItemEffect::Heal { .. }
            | ItemEffect::HealAll
            | ItemEffect::HealMp { .. }
            | ItemEffect::HealMpAll
            | ItemEffect::Cure { .. }
            | ItemEffect::CureAll
    )
}

fn filter_items(
    items: &[u8],
    catalog: &ItemCatalog,
    context: InventoryContext,
    targets: &[TargetRow],
    field_unaffected: Option<&[u8]>,
) -> Vec<usize> {
    let mut out = Vec::new();
    for (i, id) in items.iter().enumerate() {
        // The relevance gate is the field list's only. The SCUS list builder
        // `FUN_80030628` branches on the menu context word `gp+0x85C`: in the
        // field (`0`) a field-usable row (descriptor `+2 & 0x02`) is enabled
        // only when `FUN_8003043C` finds a member it would help
        // (`0x800309A4`); in battle (`1`) the battle-usable bit (`+2 & 0x04`,
        // `0x800309C8..0x800309E4`) alone enables the row. A Healing Leaf at
        // full party HP is therefore pickable in a fight - greying it there
        // left the battle Item window with no selectable row, no cursor and
        // a dead Confirm.
        let applicable = |entry: &ItemEntry| match field_unaffected {
            Some(ids) => !ids.contains(id),
            None => item_has_valid_target(entry, targets),
        };
        if let Some(entry) = catalog.get(*id)
            && context.allows(entry)
            && (context == InventoryContext::Battle || applicable(entry))
        {
            out.push(i);
        }
    }
    out
}

/// The retail menu-usability gate: an item is only offered when at least one
/// currently-eligible target would actually *benefit* from it. A Healing Leaf
/// is greyed out (omitted) when every living ally is at full HP, an Antidote
/// when nobody is poisoned, a Phoenix when nobody has fallen. The retail check
/// walks the party (`+0x458` class byte) calling the shared per-target
/// relevance/validity predicate `FUN_8003fb10(class, tier, target)`; its
/// item-relevance arms are re-implemented here by [`effect_benefits_target`]
/// (the liveness/kind arms live in `target_picker`). The all-party descriptor flag
/// (`& 0x20`) collapses the per-member loop into a single check, which falls
/// out naturally from the `targets.iter().any(...)` below.
///
/// Field context only: the battle list skips it (see [`filter_items`]).
///
/// This is the disc-free stand-in. A host with the disc item-effect table
/// answers the gate with retail's probe itself
/// ([`InventoryUseSession::with_field_probe`]); the two differ wherever the
/// validator's arm differs from the catalog effect (an MP restore refuses a
/// fallen member, a stat seed a member at the stat's cap, a one-member item
/// any other member).
///
/// REF: FUN_8003043c (ported as
/// `legaia_engine_menu_runtime::menu_validator::item_affects_anyone`)
/// REF: FUN_8003fb10 (16-arm target-relevance validator)
fn item_has_valid_target(entry: &ItemEntry, targets: &[TargetRow]) -> bool {
    // Effects with no per-target relevance notion (Escape, permanent stat-up /
    // spirit) are always offered. Key items are gated and their benefit
    // predicate is always false, so they fall out below.
    if !effect_gated_by_target_state(&entry.effect) {
        return true;
    }
    targets
        .iter()
        .any(|t| effect_benefits_target(&entry.effect, t))
}

/// `true` when an effect's *usability* depends on a target's live state (HP /
/// MP / status / liveness). The relevance gate only filters these; everything
/// else (Escape, StatBoost, Spirit) is always offered.
fn effect_gated_by_target_state(effect: &ItemEffect) -> bool {
    matches!(
        effect,
        ItemEffect::Heal { .. }
            | ItemEffect::HealAll
            | ItemEffect::HealMp { .. }
            | ItemEffect::HealMpAll
            | ItemEffect::Cure { .. }
            | ItemEffect::CureAll
            | ItemEffect::Revive { .. }
            | ItemEffect::Damage { .. }
            | ItemEffect::Capture { .. }
            | ItemEffect::KeyItem
    )
}

/// Whether `target` would actually benefit from `effect` right now - the
/// per-target relevance predicate. Side + liveness mirror
/// [`target_valid_for_effect`]; on top of that a heal needs HP below max, an
/// MP restore needs MP below max, a cure needs the matching affliction
/// present, and a revive needs a fallen ally. HP/MP maxes of `0` read as
/// "unknown" and stay permissive so a builder that didn't populate stats
/// never hides a restorative item.
fn effect_benefits_target(effect: &ItemEffect, target: &TargetRow) -> bool {
    match effect {
        ItemEffect::Revive { .. } => target.is_dead() && !target.is_enemy,
        ItemEffect::KeyItem => false,
        ItemEffect::Damage { .. }
        | ItemEffect::Capture { .. }
        | ItemEffect::PointCardStrike
        | ItemEffect::SummonFlute => target.alive && target.is_enemy,
        ItemEffect::Heal { .. } | ItemEffect::HealAll => {
            target.alive && !target.is_enemy && (target.hp_max == 0 || target.hp < target.hp_max)
        }
        ItemEffect::HealMp { .. } | ItemEffect::HealMpAll => {
            target.alive && !target.is_enemy && (target.mp_max == 0 || target.mp < target.mp_max)
        }
        ItemEffect::Cure { kind } => target.alive && !target.is_enemy && target.has_status(*kind),
        ItemEffect::CureAll => target.alive && !target.is_enemy && target.status_mask != 0,
        // Escape / StatBoost / Spirit: not target-state gated (handled by the
        // caller before reaching here), but keep a sensible living-ally default.
        _ => target.alive && !target.is_enemy,
    }
}

/// Which side of the field an effect's target roster lives on - the retail
/// rule the battle item window enforces **structurally**, not per-confirm.
/// `FUN_801D0748`'s state-`0x3C` descriptor-flag fork sends an item either
/// to state `0x64`, whose cursor walk wraps inside the seated party band
/// `[0, ctx[+0x00])` and cannot represent a monster seat, or (for the
/// enemy-side classes - reachable code with **no reachable data** on the
/// retail disc, see `docs/formats/item-effect-table.md`) to the monster
/// ring states `0x5B`/`0x5D`. So a heal item's target list simply never
/// contains an enemy row; the port's synthetic offensive items take the
/// mirror rule.
pub fn target_on_effect_side(effect: &ItemEffect, target: &TargetRow) -> bool {
    match effect {
        ItemEffect::Damage { .. }
        | ItemEffect::Capture { .. }
        | ItemEffect::PointCardStrike
        | ItemEffect::SummonFlute => target.is_enemy,
        _ => !target.is_enemy,
    }
}

/// Validate that the picked target makes sense for the chosen effect, and
/// that it is on the right side of the field. Revive needs a dead ally;
/// offensive items (Damage / Capture) need a living enemy; Escape doesn't
/// care which side; key items are never usable here; everything else
/// (heals / cures / stat boosts / spirit) needs a living ally.
fn target_valid_for_effect(effect: &ItemEffect, target: &TargetRow) -> bool {
    match effect {
        ItemEffect::Revive { .. } => target.is_dead() && !target.is_enemy,
        ItemEffect::KeyItem => false,
        ItemEffect::Damage { .. }
        | ItemEffect::Capture { .. }
        | ItemEffect::PointCardStrike
        | ItemEffect::SummonFlute => target.alive && target.is_enemy,
        ItemEffect::Escape => target.alive,
        _ => target.alive && !target.is_enemy,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::ItemCatalog;

    fn party_targets() -> Vec<TargetRow> {
        vec![
            TargetRow::new(0, "Vahn").with_stats(100, 200, 10, 30),
            TargetRow::new(1, "Noa").with_stats(150, 200, 5, 20),
        ]
    }

    /// Small synthetic catalog with stable ids covering every session-logic
    /// case (single heal, revive, field-only, battle-only, offensive). These
    /// tests exercise the *session* state machine, so they use fixed test ids
    /// rather than [`ItemCatalog::vanilla`]'s real retail ids/amounts (those are
    /// validated in `items.rs` + the disc-gated `item_catalog_disc` test).
    fn test_catalog() -> ItemCatalog {
        use crate::items::{ItemEffect, ItemEntry};
        let mut c = ItemCatalog::new();
        let heal = |id, name| ItemEntry {
            id,
            name,
            effect: ItemEffect::Heal { amount: 100 },
            usable_in_battle: true,
            usable_in_field: true,
        };
        c.insert(heal(0x01, "Test Heal A"));
        c.insert(heal(0x02, "Test Heal B"));
        c.insert(heal(0x03, "Test Heal C"));
        c.insert(ItemEntry {
            id: 0x0C,
            name: "Test Revive",
            effect: ItemEffect::Revive { factor: 128 }, // 50%
            usable_in_battle: true,
            usable_in_field: true,
        });
        c.insert(ItemEntry {
            id: 0x0E,
            name: "Test Field-Only",
            effect: ItemEffect::Heal { amount: 50 },
            usable_in_battle: false,
            usable_in_field: true,
        });
        c.insert(ItemEntry {
            id: 0x10,
            name: "Test Battle-Only",
            effect: ItemEffect::Spirit { amount: 5 },
            usable_in_battle: true,
            usable_in_field: false,
        });
        c.insert(ItemEntry {
            id: 0x13,
            name: "Test Offensive",
            effect: ItemEffect::Damage { amount: 200 },
            usable_in_battle: true,
            usable_in_field: false,
        });
        c.insert(ItemEntry {
            id: 0x14,
            name: "Test Antidote",
            effect: ItemEffect::Cure {
                kind: StatusKind::Venom,
            },
            usable_in_battle: true,
            usable_in_field: true,
        });
        c
    }

    fn empty_session(items: Vec<u8>, ctx: InventoryContext) -> InventoryUseSession {
        InventoryUseSession::new(test_catalog(), items, party_targets(), ctx)
    }

    #[test]
    fn empty_inventory_starts_at_browsing_with_no_items() {
        let s = empty_session(vec![], InventoryContext::Battle);
        assert!(matches!(s.state, InventoryUseState::Browsing { cursor: 0 }));
        assert_eq!(s.filtered_items.len(), 0);
        assert!(s.current_item().is_none());
    }

    #[test]
    fn confirm_with_empty_inventory_logs_invalid() {
        let mut s = empty_session(vec![], InventoryContext::Battle);
        s.input(InventoryUseInput::Confirm);
        let evs = s.drain_events();
        assert_eq!(evs, vec![InventoryUseEvent::InvalidConfirm]);
    }

    #[test]
    fn cancel_from_browsing_aborts_session() {
        let mut s = empty_session(vec![0x01, 0x02], InventoryContext::Battle);
        s.input(InventoryUseInput::Cancel);
        assert!(matches!(s.state, InventoryUseState::Aborted));
        assert!(s.is_done());
    }

    #[test]
    fn confirm_browsing_enters_target_select() {
        let mut s = empty_session(vec![0x01], InventoryContext::Battle);
        s.input(InventoryUseInput::Confirm);
        assert!(matches!(
            s.state,
            InventoryUseState::TargetSelect {
                item_cursor: 0,
                cursor: 0
            }
        ));
        let evs = s.drain_events();
        assert_eq!(evs, vec![InventoryUseEvent::EnteredTargetSelect]);
    }

    fn mixed_targets() -> Vec<TargetRow> {
        vec![
            TargetRow::new(0, "Vahn").with_stats(100, 200, 10, 30),
            TargetRow::new(3, "Slug")
                .with_stats(60, 60, 0, 0)
                .with_enemy(true),
        ]
    }

    #[test]
    fn offensive_item_starts_cursor_on_the_enemy_row() {
        // Bomb (0x13) is offensive: confirming from browsing should skip the
        // ally row and land the target cursor on the enemy.
        let mut s = InventoryUseSession::new(
            test_catalog(),
            vec![0x13],
            mixed_targets(),
            InventoryContext::Battle,
        );
        s.input(InventoryUseInput::Confirm);
        match s.state {
            InventoryUseState::TargetSelect { cursor, .. } => assert_eq!(cursor, 1),
            other => panic!("expected TargetSelect, got {other:?}"),
        }
    }

    #[test]
    fn healing_item_cursor_never_reaches_an_enemy_row() {
        // Healing Leaf (0x01) is ally-only. Retail's item target walk wraps
        // strictly inside the party band (state 0x64, `FUN_801D0748`
        // `0x801D2BE8`/`0x801D2C78`) - an enemy seat is unrepresentable, so
        // stepping the cursor must skip the enemy row entirely rather than
        // land on it and buzz at confirm.
        let mut s = InventoryUseSession::new(
            test_catalog(),
            vec![0x01],
            mixed_targets(),
            InventoryContext::Battle,
        );
        s.input(InventoryUseInput::Confirm); // -> TargetSelect, cursor on ally (0)
        s.input(InventoryUseInput::Down); // wraps within the party band
        s.drain_events();
        match s.state {
            InventoryUseState::TargetSelect { cursor, .. } => {
                assert_eq!(cursor, 0, "sole ally row - the walk wraps onto itself");
            }
            ref other => panic!("expected TargetSelect, got {other:?}"),
        }
        s.input(InventoryUseInput::Up);
        match s.state {
            InventoryUseState::TargetSelect { cursor, .. } => assert_eq!(cursor, 0),
            ref other => panic!("expected TargetSelect, got {other:?}"),
        }
        // Confirm lands on the ally and uses the item.
        s.input(InventoryUseInput::Confirm);
        assert!(matches!(s.state, InventoryUseState::Done(_)));
    }

    /// The Spikefish Flute's descriptor (`0xE4`: `0x40` enemy side, `0x20`
    /// all) raises the all-enemies confirm `0x5D`, not the all-allies one,
    /// and its second press commits on every living enemy row.
    #[test]
    fn an_all_enemies_item_takes_the_all_enemies_confirm() {
        let mut cat = test_catalog();
        cat.insert(ItemEntry {
            id: 0x99,
            name: "Flute",
            effect: ItemEffect::SummonFlute,
            usable_in_battle: true,
            usable_in_field: false,
        });
        cat.set_all_party(0x99, true);
        cat.set_enemy_side(0x99, true);
        let mut targets = mixed_targets();
        targets.push(
            TargetRow::new(4, "Slug")
                .with_stats(60, 60, 0, 0)
                .with_enemy(true),
        );
        let mut s = InventoryUseSession::new(cat, vec![0x99], targets, InventoryContext::Battle);
        s.input(InventoryUseInput::Confirm);
        assert!(matches!(
            s.state,
            InventoryUseState::AllEnemiesConfirm { item_cursor: 0 }
        ));
        s.input(InventoryUseInput::Cancel);
        assert!(matches!(s.state, InventoryUseState::Browsing { cursor: 0 }));
        s.input(InventoryUseInput::Confirm);
        s.input(InventoryUseInput::Confirm);
        assert!(matches!(s.state, InventoryUseState::Done(_)));
        assert_eq!(s.used_slots, vec![3, 4], "every living enemy, no ally");
        assert_eq!(s.used_item, Some(0x99));
    }

    /// A one-enemy flute (`0xC4`, the Lippian Flute) opens the enemy ring.
    #[test]
    fn a_one_enemy_flute_opens_the_enemy_ring() {
        let mut cat = test_catalog();
        cat.insert(ItemEntry {
            id: 0x98,
            name: "Flute",
            effect: ItemEffect::SummonFlute,
            usable_in_battle: true,
            usable_in_field: false,
        });
        cat.set_enemy_side(0x98, true);
        let mut s =
            InventoryUseSession::new(cat, vec![0x98], mixed_targets(), InventoryContext::Battle);
        s.input(InventoryUseInput::Confirm);
        assert!(matches!(
            s.state,
            InventoryUseState::TargetSelect { cursor: 1, .. }
        ));
    }

    #[test]
    fn offensive_item_cursor_never_reaches_an_ally_row() {
        // The mirror rule: the Bomb's walk rings the enemy seats only
        // (retail state 0x5B's monster ring).
        let mut s = InventoryUseSession::new(
            test_catalog(),
            vec![0x13],
            mixed_targets(),
            InventoryContext::Battle,
        );
        s.input(InventoryUseInput::Confirm); // -> TargetSelect on the enemy
        s.input(InventoryUseInput::Down);
        match s.state {
            InventoryUseState::TargetSelect { cursor, .. } => {
                assert_eq!(cursor, 1, "sole enemy row - the ring wraps onto itself");
            }
            ref other => panic!("expected TargetSelect, got {other:?}"),
        }
    }

    #[test]
    fn down_in_browsing_wraps_around_at_end() {
        let mut s = empty_session(vec![0x01, 0x02], InventoryContext::Battle);
        s.input(InventoryUseInput::Down);
        assert!(matches!(s.state, InventoryUseState::Browsing { cursor: 1 }));
        s.input(InventoryUseInput::Down);
        assert!(matches!(s.state, InventoryUseState::Browsing { cursor: 0 }));
    }

    #[test]
    fn up_in_browsing_wraps_to_last() {
        let mut s = empty_session(vec![0x01, 0x02, 0x03], InventoryContext::Battle);
        s.input(InventoryUseInput::Up);
        assert!(matches!(s.state, InventoryUseState::Browsing { cursor: 2 }));
    }

    #[test]
    fn cancel_from_target_returns_to_browsing() {
        let mut s = empty_session(vec![0x01, 0x02], InventoryContext::Battle);
        // Move to second item, enter target select, then cancel.
        s.input(InventoryUseInput::Down);
        s.input(InventoryUseInput::Confirm);
        s.input(InventoryUseInput::Cancel);
        assert!(matches!(s.state, InventoryUseState::Browsing { cursor: 1 }));
    }

    /// An all-party heal fans out across every living ally in one Confirm
    /// (no target-select), records each slot in `used_slots`, and emits a
    /// `Used` event per ally.
    #[test]
    fn all_party_item_fans_out_across_living_allies() {
        let mut cat = test_catalog();
        // Mark the test heal id 0x01 as an all-party item.
        cat.set_all_party(0x01, true);
        let mut targets = party_targets(); // Vahn 100/200, Noa 150/200
        targets.push(TargetRow::new(2, "Gala").with_stats(0, 200, 0, 0)); // dead
        targets[2].alive = false;

        let mut s = InventoryUseSession::new(cat, vec![0x01], targets, InventoryContext::Field);
        s.input(InventoryUseInput::Confirm);

        // The confirm screen picks no row and applies nothing yet; Cancel
        // backs out to the list, one more Confirm applies.
        assert!(matches!(
            s.state,
            InventoryUseState::AllPartyConfirm { item_cursor: 0 }
        ));
        assert!(s.used_slots.is_empty());
        s.input(InventoryUseInput::Cancel);
        assert!(matches!(s.state, InventoryUseState::Browsing { cursor: 0 }));
        s.input(InventoryUseInput::Confirm);
        s.input(InventoryUseInput::Confirm);

        assert!(matches!(s.state, InventoryUseState::Done(_)));
        // Applied to the two living allies (slots 0 and 1), not the dead one.
        assert_eq!(s.used_slots, vec![0, 1]);
        assert_eq!(s.used_item, Some(0x01));
        // One Used event per healed ally.
        let used: Vec<u8> = s
            .events
            .iter()
            .filter_map(|e| match e {
                InventoryUseEvent::Used { slot, .. } => Some(*slot),
                _ => None,
            })
            .collect();
        assert_eq!(used, vec![0, 1]);
    }

    /// An all-party heal with no living ally bounces with InvalidConfirm.
    #[test]
    fn all_party_item_with_no_living_ally_buzzes() {
        let mut cat = test_catalog();
        cat.set_all_party(0x01, true);
        let mut targets = party_targets();
        for t in &mut targets {
            t.alive = false;
        }
        let mut s = InventoryUseSession::new(cat, vec![0x01], targets, InventoryContext::Field);
        s.input(InventoryUseInput::Confirm);
        assert!(matches!(s.state, InventoryUseState::Browsing { .. }));
        assert!(s.used_slots.is_empty());
        assert!(
            s.drain_events()
                .contains(&InventoryUseEvent::InvalidConfirm)
        );
    }

    /// A single-target use records exactly one slot in `used_slots` + the id.
    #[test]
    fn single_target_use_records_one_slot() {
        let mut s = empty_session(vec![0x01], InventoryContext::Battle);
        s.input(InventoryUseInput::Confirm); // -> TargetSelect
        s.input(InventoryUseInput::Confirm); // confirm on slot 0
        assert_eq!(s.used_slots, vec![0]);
        assert_eq!(s.used_item, Some(0x01));
    }

    #[test]
    fn confirm_target_completes_with_heal_outcome() {
        // Healing Leaf (id 0x01) heals 100 HP. Vahn at 100/200 -> +100.
        let mut s = empty_session(vec![0x01], InventoryContext::Battle);
        s.input(InventoryUseInput::Confirm);
        s.input(InventoryUseInput::Confirm);
        match s.state {
            InventoryUseState::Done(ItemOutcome::HealedHp { amount }) => {
                assert_eq!(amount, 100);
            }
            other => panic!("expected HealedHp, got {:?}", other),
        }
        // The Used event records the slot.
        let evs = s.drain_events();
        let used = evs
            .iter()
            .find(|e| matches!(e, InventoryUseEvent::Used { .. }));
        assert!(used.is_some());
    }

    #[test]
    fn down_in_target_select_wraps_around() {
        let mut s = empty_session(vec![0x01], InventoryContext::Battle);
        s.input(InventoryUseInput::Confirm);
        s.input(InventoryUseInput::Down);
        if let InventoryUseState::TargetSelect { cursor, .. } = s.state {
            assert_eq!(cursor, 1);
        }
        s.input(InventoryUseInput::Down);
        if let InventoryUseState::TargetSelect { cursor, .. } = s.state {
            assert_eq!(cursor, 0);
        }
    }

    #[test]
    fn heal_filtered_out_when_every_ally_is_at_full_hp() {
        // The menu-usability gate omits a heal item when no ally can benefit.
        let targets = vec![
            TargetRow::new(0, "Vahn").with_stats(200, 200, 30, 30),
            TargetRow::new(1, "Noa").with_stats(200, 200, 20, 20),
        ];
        let s =
            InventoryUseSession::new(test_catalog(), vec![0x01], targets, InventoryContext::Field);
        assert_eq!(s.filtered_items.len(), 0);
    }

    #[test]
    fn heal_offered_when_one_ally_is_hurt() {
        // One ally below max HP -> the heal item is offered again.
        let targets = vec![
            TargetRow::new(0, "Vahn").with_stats(200, 200, 30, 30),
            TargetRow::new(1, "Noa").with_stats(40, 200, 20, 20),
        ];
        let s =
            InventoryUseSession::new(test_catalog(), vec![0x01], targets, InventoryContext::Field);
        assert_eq!(s.filtered_items.len(), 1);
    }

    #[test]
    fn cure_item_gated_by_a_present_affliction() {
        let healthy = vec![TargetRow::new(0, "Vahn").with_stats(200, 200, 30, 30)];
        let s =
            InventoryUseSession::new(test_catalog(), vec![0x14], healthy, InventoryContext::Field);
        assert_eq!(
            s.filtered_items.len(),
            0,
            "antidote greyed with nobody poisoned"
        );

        let poisoned = vec![
            TargetRow::new(0, "Vahn").with_stats(200, 200, 30, 30),
            TargetRow::new(1, "Noa")
                .with_stats(200, 200, 20, 20)
                .with_statuses([StatusKind::Venom]),
        ];
        let s2 = InventoryUseSession::new(
            test_catalog(),
            vec![0x14],
            poisoned,
            InventoryContext::Field,
        );
        assert_eq!(
            s2.filtered_items.len(),
            1,
            "antidote offered with a poisoned ally"
        );
    }

    #[test]
    fn revive_filtered_out_when_every_ally_is_alive() {
        // The retail menu-usability gate (FUN_8003043c): a revive item is
        // greyed / omitted when nobody has fallen, so it never reaches the
        // browse list. party_targets() are both alive. Field context: the
        // gate is the field list's only (`FUN_80030628`, `gp+0x85C == 0`).
        let s = empty_session(vec![0x0C], InventoryContext::Field);
        assert_eq!(s.filtered_items.len(), 0);
    }

    #[test]
    fn battle_list_skips_the_relevance_gate() {
        // `FUN_80030628`'s battle arm (`gp+0x85C == 1`) enables a row on the
        // battle-usable bit alone: a Healing Leaf with the whole party at full
        // HP is still pickable, and so is a revive with nobody fallen.
        let full = vec![
            TargetRow::new(0, "Vahn").with_stats(200, 200, 30, 30),
            TargetRow::new(1, "Noa").with_stats(200, 200, 20, 20),
        ];
        let mut s = InventoryUseSession::new(
            test_catalog(),
            vec![0x01],
            full.clone(),
            InventoryContext::Battle,
        );
        assert_eq!(
            s.filtered_items.len(),
            1,
            "heal offered in battle at full HP"
        );
        assert_eq!(
            s.menu_view().cursor_row,
            Some(0),
            "the cursor sits on the row"
        );
        s.input(InventoryUseInput::Confirm);
        assert!(
            matches!(s.state, InventoryUseState::TargetSelect { .. }),
            "Confirm opens the target step"
        );
        let r =
            InventoryUseSession::new(test_catalog(), vec![0x0C], full, InventoryContext::Battle);
        assert_eq!(r.filtered_items.len(), 1, "revive offered in battle");
    }

    #[test]
    fn a_battle_revive_on_a_living_ally_is_spent_on_that_ally() {
        // With one fallen ally the revive item IS offered; the start cursor
        // lands on the fallen member, and the player can still scroll to a
        // living one. Retail's one-ally cursor `0x64` commits on any seat
        // it stands on, so the confirm spends the item there; the applier
        // at the dispatch does nothing to a living member.
        let mut targets = party_targets(); // Vahn (slot 0) alive, Noa (slot 1) alive
        targets[1].alive = false;
        targets[1].hp = 0;
        let mut s = InventoryUseSession::new(
            test_catalog(),
            vec![0x0C],
            targets,
            InventoryContext::Battle,
        );
        assert_eq!(s.filtered_items.len(), 1);
        s.input(InventoryUseInput::Confirm); // -> target select (cursor on the fallen Noa)
        s.input(InventoryUseInput::Up); // move to the living Vahn (slot 0)
        s.input(InventoryUseInput::Confirm); // confirm on a living ally
        assert!(matches!(s.state, InventoryUseState::Done(_)));
        assert_eq!(s.used_slots, vec![0]);
    }

    #[test]
    fn revive_targeting_dead_actor_completes() {
        let mut targets = party_targets();
        targets[0].alive = false;
        targets[0].hp = 0;
        let mut s = InventoryUseSession::new(
            test_catalog(),
            vec![0x0C],
            targets,
            InventoryContext::Battle,
        );
        s.input(InventoryUseInput::Confirm);
        s.input(InventoryUseInput::Confirm);
        match s.state {
            InventoryUseState::Done(ItemOutcome::Revived { hp_after }) => {
                // 50% of 200 = 100.
                assert_eq!(hp_after, 100);
            }
            other => panic!("expected Revived, got {:?}", other),
        }
    }

    #[test]
    fn field_only_item_filtered_out_of_battle_context() {
        // Power Tonic (0x0E) is field-only.
        let s = empty_session(vec![0x0E], InventoryContext::Battle);
        assert_eq!(s.filtered_items.len(), 0);
    }

    #[test]
    fn battle_only_item_filtered_out_of_field_context() {
        // Spirit Sphere (0x10) is battle-only.
        let s = empty_session(vec![0x10], InventoryContext::Field);
        assert_eq!(s.filtered_items.len(), 0);
    }

    #[test]
    fn current_item_after_navigation_returns_correct_entry() {
        let mut s = empty_session(vec![0x01, 0x02, 0x03], InventoryContext::Battle);
        s.input(InventoryUseInput::Down);
        s.input(InventoryUseInput::Down);
        let entry = s.current_item().unwrap();
        assert_eq!(entry.id, 0x03);
    }

    #[test]
    fn drain_events_returns_log_then_clears() {
        let mut s = empty_session(vec![0x01, 0x02], InventoryContext::Battle);
        s.input(InventoryUseInput::Down);
        s.input(InventoryUseInput::Down);
        let evs = s.drain_events();
        assert_eq!(evs.len(), 2);
        assert!(
            evs.iter()
                .all(|e| matches!(e, InventoryUseEvent::CursorMoved))
        );
        // Second drain returns empty.
        assert!(s.drain_events().is_empty());
    }

    #[test]
    fn session_swallows_input_in_done_state() {
        let mut s = empty_session(vec![0x01], InventoryContext::Battle);
        s.input(InventoryUseInput::Confirm);
        s.input(InventoryUseInput::Confirm);
        let prior_state = s.state;
        s.input(InventoryUseInput::Up);
        s.input(InventoryUseInput::Confirm);
        assert_eq!(s.state, prior_state);
    }

    #[test]
    fn target_row_snapshot_carries_dead_flag() {
        let mut t = TargetRow::new(0, "Vahn").with_stats(0, 200, 0, 0);
        t.alive = false;
        let snap = t.snapshot();
        assert!(snap.is_dead);
        assert_eq!(snap.hp_max, 200);
    }

    #[test]
    fn key_item_target_validation_always_false() {
        let target = TargetRow::new(0, "Vahn").with_stats(100, 100, 0, 0);
        assert!(!target_valid_for_effect(&ItemEffect::KeyItem, &target));
    }

    #[test]
    fn inventory_context_allows_field_or_battle_per_entry() {
        let cat = test_catalog();
        let healing_leaf = cat.get(0x01).unwrap();
        assert!(InventoryContext::Battle.allows(healing_leaf));
        assert!(InventoryContext::Field.allows(healing_leaf));

        let spirit = cat.get(0x10).unwrap();
        assert!(InventoryContext::Battle.allows(spirit));
        assert!(!InventoryContext::Field.allows(spirit));
    }

    /// `menu_view` dedups stacks in first-seen order and maps the filtered
    /// cursor into the **drawn** row list - the case that breaks a naive
    /// `rows[cursor]` highlight is an inadmissible row ahead of the
    /// selection, which is exactly this bag: the field-only 0x0E sits at
    /// row 0, dimmed, while the battle cursor's row 0 is really drawn row 1.
    /// A session built one entry per stack prints the bag's counts, as the
    /// battle item window's rows do (`battle_item_window_gaza2_retail`).
    #[test]
    fn menu_view_prints_the_stacks_bag_count() {
        let s = InventoryUseSession::new(
            test_catalog(),
            vec![0x01, 0x02],
            party_targets(),
            InventoryContext::Battle,
        )
        .with_bag_counts(vec![99, 13]);
        let v = s.menu_view();
        assert_eq!((v.rows[0].count, v.rows[1].count), (99, 13));
    }

    #[test]
    fn menu_view_maps_the_filtered_cursor_onto_drawn_rows() {
        let mut s = InventoryUseSession::new(
            test_catalog(),
            vec![0x0E, 0x01, 0x01, 0x02],
            party_targets(),
            InventoryContext::Battle,
        );
        let v = s.menu_view();
        assert_eq!(v.rows.len(), 3, "stacks dedup to one row per id");
        assert_eq!(
            (v.rows[0].id, v.rows[0].count, v.rows[0].admissible),
            (0x0E, 1, false),
            "field-only item keeps its row, dimmed"
        );
        assert_eq!((v.rows[1].id, v.rows[1].count), (0x01, 2));
        // Browsing cursor 0 = first *filtered* item (0x01) = drawn row 1.
        assert_eq!(v.cursor_row, Some(1));
        assert_eq!(v.selected_id, Some(0x01));
        assert!(!v.target_select);
        // Walk one down and enter target select: the held row stays mapped.
        s.input(InventoryUseInput::Down);
        s.input(InventoryUseInput::Confirm);
        let v = s.menu_view();
        assert!(v.target_select);
        assert_eq!(v.selected_id, Some(0x01), "second bag slot of the stack");
        assert_eq!(v.cursor_row, Some(1));
    }

    /// The battle Item window under the list kernel: an id held in two bag
    /// slots is two rows with their own counts (issue #590), and the cursor
    /// rests on the greyed rows the builder sorted to the tail.
    #[test]
    fn list_kernel_rows_are_one_per_slot() {
        // Vahn's Healing Leaf x2, a Magic Leaf, then Noa's Healing Leaf x1,
        // and a greyed key item at the tail.
        let s = empty_session(vec![0x01, 0x03, 0x01, 0x0E], InventoryContext::Battle)
            .with_bag_counts(vec![2, 1, 1, 1])
            .with_list_kernel_rows(vec![false, false, false, true], BATTLE_ITEM_LIST_ROWS);
        let v = s.menu_view();
        let rows: Vec<(u8, u8, bool)> = v
            .rows
            .iter()
            .map(|r| (r.id, r.count, r.admissible))
            .collect();
        assert_eq!(
            rows,
            vec![
                (0x01, 2, true),
                (0x03, 1, true),
                (0x01, 1, true),
                (0x0E, 1, false)
            ]
        );
        assert_eq!(s.filtered_items, vec![0, 1, 2, 3]);
    }

    /// Down at a page's last row wraps to that page's top, Right pages,
    /// Left pages back, and a disabled row buzzes on Confirm (issue #588:
    /// the kind-4 kernel `FUN_80032A44`).
    #[test]
    fn list_kernel_cursor_wraps_in_the_page_and_pages_sideways() {
        let items = vec![0x01; 11];
        let mut disabled = vec![false; 11];
        disabled[9] = true;
        let mut s = empty_session(items, InventoryContext::Battle)
            .with_list_kernel_rows(disabled, BATTLE_ITEM_LIST_ROWS);
        let cursor = |s: &InventoryUseSession| match s.state {
            InventoryUseState::Browsing { cursor } => cursor,
            other => panic!("not browsing: {other:?}"),
        };
        for _ in 0..7 {
            s.input(InventoryUseInput::Down);
        }
        assert_eq!(cursor(&s), 7, "the page's last row");
        s.input(InventoryUseInput::Down);
        assert_eq!(cursor(&s), 0, "Down wraps to the page top");
        s.input(InventoryUseInput::Up);
        assert_eq!(cursor(&s), 7, "Up wraps to the page's last row");
        s.input(InventoryUseInput::Right);
        assert_eq!(cursor(&s), 10, "Right pages, clamped to the last row");
        assert_eq!(s.menu_view().cursor_row, Some(10));
        s.input(InventoryUseInput::Down);
        assert_eq!(cursor(&s), 8, "the last page wraps inside itself");
        s.input(InventoryUseInput::Down);
        assert_eq!(cursor(&s), 9, "the cursor rests on a greyed row");
        s.drain_events();
        s.input(InventoryUseInput::Confirm);
        assert_eq!(s.drain_events(), vec![InventoryUseEvent::InvalidConfirm]);
        assert_eq!(cursor(&s), 9);
        s.input(InventoryUseInput::Left);
        assert_eq!(cursor(&s), 1, "Left pages back one page");
        s.drain_events();
        s.input(InventoryUseInput::Left);
        assert_eq!(cursor(&s), 1, "no page before the first");
        assert!(s.drain_events().is_empty(), "a refused flip is silent");
        // A scripted hand reaches a row on another page through Right.
        assert_eq!(
            s.browse_pad_toward(10),
            Some(legaia_engine_system::input::PadButton::Right.mask())
        );
        assert_eq!(
            s.browse_pad_toward(4),
            Some(legaia_engine_system::input::PadButton::Down.mask())
        );
        assert_eq!(s.browse_pad_toward(1), None);
        assert!(!s.row_enabled(9) && s.row_enabled(10));
    }
}
