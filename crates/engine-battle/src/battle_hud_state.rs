//! Battle HUD model - renderer-agnostic UI state for the in-battle screen.
//!
//! Holds per-slot HP / MP / AP / status-icon state plus a queue of damage
//! popups and battle-event log lines ([`BattleHud`]: the slot rows, popup
//! ring, log and combo readout, and the view structs it projects).
//! `legaia_engine_ui::battle_hud_draws_for` turns one of these into a
//! `Vec<TextDraw>` for the GPU pipeline; engines that render via a
//! different path (web / terminal) can read the same struct directly.
//! The `World` projections that feed it live in
//! `legaia_engine_battle_hud`.
//!
//! ## Frame timing
//!
//! Damage popups carry retail's ring timer, which [`BattleHud::tick_frame`]
//! steps once a battle frame as the numeral renderer `FUN_801DF6B8` does; an
//! entry retires on the frame after the draw whose stepped timer passed
//! `0x240` ([`DamagePopup::retired`]), so its life is a count of battle
//! frames, not of vsyncs. Simultaneous popups
//! are bounded by retail's 8-slot ring (`FUN_801F44A0`, delegated to
//! `legaia_engine_battle_vm::battle_gauge_rearm::DamagePopupRing` by
//! [`BattleHud::push_popup`]): a ninth push overwrites the slot the ring
//! cursor names instead of growing the list.

use crate::ap_gauge::ApGauge;
use legaia_engine_battle_vm::battle_gauge_rearm::DamagePopupRing;
use legaia_engine_battle_vm::battle_value_readout::ComboStyle;
use legaia_engine_battle_vm::battle_value_readout::{
    COMBO_SLIDE_FRAMES, COMBO_SLIDE_IN_X, combo_slide,
};
use legaia_engine_battle_vm::status_effects::{StatusEffectTracker, StatusIcon, StatusKind};

mod slot;
mod subdraw;
#[cfg(test)]
mod tests;

pub use slot::*;
pub use subdraw::*;

/// One battle-event log line, ringed in the HUD's left column. Engines
/// push lines from world-event drains; the buffer is bounded by
/// [`BattleHud::log_capacity`].
#[derive(Debug, Clone)]
pub struct LogLine {
    pub text: String,
    /// Optional accent (party / monster / system colour). The renderer
    /// maps each variant to a colour.
    pub accent: LogAccent,
}

/// Accent colour for [`LogLine`]. Engines pick the variant by event type;
/// the renderer chooses the actual RGBA.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogAccent {
    /// Default white.
    Neutral,
    /// Pale blue - party action.
    Party,
    /// Pale red - monster action.
    Monster,
    /// Yellow - critical hit, level up, status applied.
    Highlight,
    /// Green - heal / cure.
    Heal,
}

/// The HUD model.
#[derive(Debug, Clone)]
pub struct BattleHud {
    /// Per-slot panels (8 = 3 party + 5 monsters, mirrors the actor table).
    pub slots: [BattleSlotHud; 8],
    /// Damage / heal / status popups, drained per frame by [`Self::tick`].
    ///
    /// Bounded at [`POPUP_RING_SLOTS`](legaia_engine_battle_vm::battle_gauge_rearm::POPUP_RING_SLOTS): every push routes through
    /// [`Self::push_popup`], which delegates the cursor bookkeeping to
    /// retail's 8-slot ring ([`Self::popup_ring`]) - a ninth simultaneous
    /// popup overwrites the slot the cursor names rather than growing the
    /// list. Read freely; push through the `push_*` methods.
    pub popups: Vec<DamagePopup>,
    /// Retail's damage-popup ring state (`ctx+0x262` write cursor,
    /// `ctx+0x273` push counter) - the bookkeeping authority for
    /// [`Self::popups`], advanced only by [`Self::push_popup`].
    pub popup_ring: DamagePopupRing,
    /// Ring slot each `popups` entry occupies (parallel to `popups`).
    /// Private: the pairing is what makes the overwrite land on the same
    /// *slot* retail's cursor names.
    popup_ring_slots: Vec<u8>,
    /// The battle frame [`Self::seat_popup_ring`] stood the numerals on: the
    /// seated timers have had that frame's draw.
    pub popups_seated_on: Option<u64>,
    /// Battle event log (ring buffer, oldest first).
    pub log: Vec<LogLine>,
    /// Maximum log lines retained. Older lines fall off the front when a
    /// new line is pushed past this cap. Default 6 - matches the retail
    /// 6-line scrolling log column.
    pub log_capacity: usize,
    /// The status CLUT recolour latch + party palette copies - pass 4 of
    /// `FUN_8004CE2C`. Armed by [`Self::sync_status`] (which every host
    /// already calls once per slot per frame) and
    /// drained by the host's mid-battle VRAM pass through
    /// [`crate::battle_status_clut::StatusClutState::step`].
    pub status_clut: crate::battle_status_clut::StatusClutState,
    /// The right-hand combo counter the current action has put up - `N HIT`
    /// / `TOTAL x` for a physical chain, `DAMAGE x` for a cast - or `None`
    /// while nothing has landed. Accumulated by [`Self::push_popup`] from
    /// the per-hit damage FX, armed and torn down per action by
    /// [`Self::arm_combo`] (which [`sync_battle_hud_rows`] drives from the
    /// live world). Retail closes the cluster in the action SM's `0x51`
    /// fade-down (`FUN_801D8DE8(0x50, 1)`, placement record 80).
    pub combo: Option<ComboReadout>,
    /// The style the action in flight would draw its hits in; `None`
    /// outside an action, which is what keeps a stray popup from raising a
    /// cluster on its own.
    combo_style: Option<ComboStyle>,
    /// The acting actor the cluster belongs to - a new actor is a new
    /// cluster even when the style repeats.
    combo_actor: Option<u8>,
    /// Hits land without opening the cluster ([`Self::hold_combo`]).
    combo_held: bool,
    /// The battle frame a held cluster was let go on, still to open
    /// ([`Self::hold_combo_at`]).
    pending_release: Option<u64>,
    /// The battle frame [`Self::latch_gauge_tiers`] last latched on.
    gauge_frame: Option<u64>,
    /// The value window of a cast aimed at the whole monster row
    /// ([`MultiReadout`]); the combo cluster stays shut while it is armed.
    pub multi_readout: Option<MultiReadout>,
    /// The action in flight is a melee string (armed [`ComboStyle::HitTotal`]):
    /// its hits count on the cluster without opening it, and only the hit
    /// that lands the target's accumulated total opens it
    /// ([`Self::land_combo_total`]).
    combo_melee: bool,
    /// A landed melee total waiting for the next battle frame to open the
    /// cluster ([`Self::defer_combo_total`]): `(attacker, frame it landed on)`.
    pending_land: Option<(u8, u64)>,
    /// A cast hit's cluster waiting to open ([`Self::release_cast_open`]):
    /// `Some(None)` until the battle frame it landed on is stamped.
    pending_cast_open: Option<Option<u64>>,
    /// The target-select plaque's slide ([`TargetSelectSlide`]), seated by
    /// [`Self::sync_target_select`] and stepped by [`Self::tick`].
    pub target_select: Option<TargetSelectSlide>,
}

/// One target-select plaque the picker shows: its identity (the pointed
/// actor slot, or `0xFF` for a preset label), name and element badge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetSelectPlate {
    pub key: u8,
    pub name: String,
    pub badge: Option<u8>,
}

/// The target-select plaque pair on its glide: placement record `0x29` (the
/// pointed name) spawned at seat A, `max(rest + 0x80, 0x148)`, and walking to
/// its rest seat, and record `0x2A` (the name the cursor left) walking from
/// that name's rest seat out to its disc seat B, `x = 328`.
///
/// Retail re-seats the pair in the pose driver's target arm
/// (`FUN_801D5854`, `0x801D5B08..0x801D5BAC`: record `0x2A` takes record
/// `0x29`'s string, width and rest `x` as its seat A, then `0x29` is measured
/// off the new target), and the cursor's step (`FUN_801D388C(0xD)` from the
/// `0x5A` arm at `0x801D2218` / `0x801D2264`; `0x14` / `0x18` on the item
/// steps) opens both on mode `0`, sixteen vsyncs each (`FUN_801D9BBC`). A
/// step that opens the cursor (`0x2D`, `0x30`) carries `29/0` alone, so the
/// first plaque slides in with nothing going out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetSelectSlide {
    pub incoming: TargetSelectPlate,
    pub outgoing: Option<TargetSelectPlate>,
    /// The glide record's `elapsed` byte; both records share it.
    pub elapsed: u8,
    /// The glide record's `total` byte (`0x10`).
    pub total: u8,
}

impl TargetSelectSlide {
    /// Has the pair landed (the incoming plaque at rest, the outgoing one
    /// off the screen)?
    pub fn settled(&self) -> bool {
        self.elapsed >= self.total
    }

    /// `FUN_801D9BBC`'s linear step for a record gliding `from -> to`:
    /// `from + (to - from) * elapsed / total`, `to` once settled.
    pub fn seat(&self, from: i32, to: i32) -> i32 {
        if self.settled() {
            return to;
        }
        from + (to - from) * i32::from(self.elapsed) / i32::from(self.total.max(1))
    }
}

/// The value window `0x801F6980` a cast aimed at the whole monster row keeps
/// instead of the combo cluster: the action seed lists the targets
/// (`FUN_801E6D84`), the finisher adds each hit to its target's row
/// (`0x801DE3C4..0x801DE43C`) and raises the readout flag, and the flag's pass
/// opens a value record and a name plaque per row (`FUN_801E805C`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiReadout {
    /// The acting seat the window was armed for.
    pub actor: u8,
    /// `(target slot, running value)`, in the seed's list order.
    pub rows: Vec<(u8, u32)>,
    /// A raised flag opened the rows; a held hit counts without opening.
    pub open: bool,
    /// Frames since the latest raise opened the rows, or since the close.
    pub age: u16,
    /// The `0x51` teardown closed them: they glide back out.
    pub closing: bool,
}

impl MultiReadout {
    /// The rows' offset off their rest seat, on the combo cluster's glide:
    /// the value records' two seats stand `160` apart as record `0x50`'s do.
    pub fn slide(&self) -> i32 {
        if self.closing {
            COMBO_SLIDE_IN_X - combo_slide(self.age)
        } else {
            combo_slide(self.age)
        }
    }

    /// The rows' values, in list order.
    pub fn values(&self) -> Vec<u32> {
        self.rows.iter().map(|&(_, v)| v).collect()
    }
}

/// The combo counter cluster's running values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComboReadout {
    pub style: ComboStyle,
    /// Landed hits so far (drawn only for [`ComboStyle::HitTotal`]).
    pub hits: u16,
    /// Running damage the value row shows.
    pub total: u32,
    /// Frames since the latest landed hit re-opened the cluster - drives
    /// the slide-in, which every hit starts over ([`BattleHud::push_popup`])
    /// - or, once [`Self::closing`], since the close began.
    pub age: u16,
    /// The `0x51` fade-down closed the cluster: it slides back out to its
    /// off-screen seat over the same sixteen frames
    /// ([`BattleHud::close_combo_on_fade_down`]).
    pub closing: bool,
    /// The hits so far landed under a hold ([`BattleHud::hold_combo`]): the
    /// cluster counts them but is not on the screen yet.
    pub hidden: bool,
}

impl ComboReadout {
    /// Horizontal offset from the rest seats this frame
    /// (`battle_value_readout::combo_slide`; the close runs it backwards).
    pub fn slide(&self) -> i32 {
        if self.closing {
            COMBO_SLIDE_IN_X - combo_slide(self.age)
        } else {
            combo_slide(self.age)
        }
    }

    /// Has the slide-in finished?
    pub fn settled(&self) -> bool {
        self.age >= COMBO_SLIDE_FRAMES
    }
}

impl Default for BattleHud {
    fn default() -> Self {
        Self::new()
    }
}

impl BattleHud {
    pub fn new() -> Self {
        Self {
            slots: Default::default(),
            popups: Vec::new(),
            popup_ring: DamagePopupRing::default(),
            popup_ring_slots: Vec::new(),
            popups_seated_on: None,
            log: Vec::new(),
            log_capacity: 6,
            status_clut: Default::default(),
            combo: None,
            combo_style: None,
            combo_actor: None,
            combo_held: false,
            pending_release: None,
            gauge_frame: None,
            multi_readout: None,
            combo_melee: false,
            pending_land: None,
            pending_cast_open: None,
            target_select: None,
        }
    }

    /// Seat the target-select plaque the picker points at this tick
    /// ([`TargetSelectSlide`]). A new identity starts the pair's glide, the
    /// plaque it replaces going out; the same one leaves the glide running;
    /// `None` (no cursor) drops both, as the next step's handle-list reset
    /// does.
    /// [`Self::sync_target_select`] on a step that sends the plaque off
    /// (`29/1`: a target step's cancel back to its surface, the cursor's
    /// cancel to the ring or the prompt): with no cursor left to point at,
    /// the plaque the cursor last stood on stays while its record leaves.
    pub fn sync_target_select_leaving(&mut self, plate: Option<TargetSelectPlate>, leaving: bool) {
        if plate.is_none() && leaving && self.target_select.is_some() {
            return;
        }
        self.sync_target_select(plate);
    }

    pub fn sync_target_select(&mut self, plate: Option<TargetSelectPlate>) {
        let Some(plate) = plate else {
            self.target_select = None;
            return;
        };
        match &mut self.target_select {
            Some(s) if s.incoming.key == plate.key => {
                // Same target: a renamed label (a dedup suffix) keeps its seat.
                s.incoming = plate;
            }
            slot => {
                let outgoing = slot.take().map(|s| s.incoming);
                *slot = Some(TargetSelectSlide {
                    incoming: plate,
                    outgoing,
                    elapsed: 0,
                    total: legaia_engine_battle_vm::battle_commit_log::LAUNCH_GLIDE_FRAMES,
                });
            }
        }
    }

    /// Replace the per-slot HP / MP / status row from a slice of party
    /// names + a battle-actor table view. Engines pre-resolve names from
    /// the save record; this function does not touch popups / log.
    pub fn sync_slot(&mut self, slot: u8, info: SlotSyncInfo<'_>) {
        if (slot as usize) >= self.slots.len() {
            return;
        }
        let s = &mut self.slots[slot as usize];
        s.name = info.name.to_string();
        s.active = true;
        s.is_party = info.is_party;
        s.alive = info.alive;
        s.hp = info.hp;
        s.hp_max = info.hp_max;
        s.mp = info.mp;
        s.mp_max = info.mp_max;
        if let Some(ap) = info.ap {
            // "Filled" in HUD terms is the amount of AP committed to the
            // queue this turn - `ceiling - current` (spent so far).
            let ceiling = ap.ceiling();
            s.ap_filled = ceiling.saturating_sub(ap.current_ap);
            s.ap_max = ceiling;
        } else {
            s.ap_filled = 0;
            s.ap_max = 0;
        }
    }

    /// Pull the active status icons for `slot` from a tracker. Replaces
    /// any previously stored icons.
    ///
    /// Also folds the slot's Stone bit and Rot limb bits into
    /// [`Self::status_clut`] - retail's appliers write the
    /// `actor[+0x220..=+0x223]` latches that `FUN_8004CE2C`'s fourth pass
    /// consumes, and this is the one per-slot-per-frame call every host
    /// already makes with the tracker in hand.
    pub fn sync_status(&mut self, slot: u8, tracker: &StatusEffectTracker) {
        if (slot as usize) >= self.slots.len() {
            return;
        }
        let icons: Vec<StatusKind> = tracker.statuses(slot).iter().map(|s| s.kind).collect();
        // The pass reads the whole word (`lhu v0,0x16e(s0)` at `0x8004D6C0`):
        // the row's seated word when a host has one, else the tracker's bits.
        let word = self.slots[slot as usize]
            .status_word
            .unwrap_or_else(|| tracker.display_flags(slot));
        self.status_clut.sync_word(slot, word);
        self.slots[slot as usize].set_status_icons(icons);
    }

    /// Set the slot's displayed level - the count retail draws beside the
    /// no-ailment base marker (char record `+0x130`,
    /// [`legaia_save::CharacterRecord::magic_rank`]). Separate from
    /// [`Self::sync_slot`] because the level lives on the save record rather
    /// than on the battle actor the row is otherwise built from.
    pub fn sync_level(&mut self, slot: u8, level: u8) {
        if let Some(s) = self.slots.get_mut(slot as usize) {
            s.level = level;
        }
    }

    /// Mark whether the slot's HP / MP readout is drawn as `?` cells
    /// ([`BattleSlotHud::hidden_readout`]).
    ///
    /// Retail decides it per present-party character id in the readout
    /// spawner `FUN_801D8DE8`: both the roster-panel arm
    /// (`lbu v1,0(DAT_8007BD10 + member)` / `li v0,4` / `beq` at
    /// `0x801D949C..0x801D94A4`, taken to `0x801D9664`) and the
    /// active-actor bar arm (`0x801D9734..0x801D973C`, taken to `0x801D98D0`)
    /// register the HP and MP number records through `FUN_8003563C` with
    /// type `5` for id `4`, Terra, where every other member gets type `2`.
    pub fn sync_hidden_readout(&mut self, slot: u8, hidden: bool) {
        if let Some(s) = self.slots.get_mut(slot as usize) {
            s.hidden_readout = hidden;
        }
    }

    /// Seat the slot's whole `+0x16E` status word - the world's raw half OR
    /// its tracker (`World::raw_status_word`) - for the status element and
    /// the gauge colour, which read the word in retail (`FUN_8002C2E4`,
    /// `FUN_80046A20`).
    pub fn sync_status_word(&mut self, slot: u8, word: u16) {
        if let Some(s) = self.slots.get_mut(slot as usize) {
            s.status_word = Some(word);
        }
    }

    /// Seat the character record's copy of the slot's status word
    /// (`World::record_status_word`), the status element's own input: the
    /// node tick writes it once a pass, so it can trail
    /// [`Self::sync_status_word`]'s by one.
    pub fn sync_record_status_word(&mut self, slot: u8, word: u16) {
        if let Some(s) = self.slots.get_mut(slot as usize) {
            s.record_status_word = Some(word);
        }
    }

    /// Seat whether the character record's copy of the slot's HP is above
    /// zero (`World::record_alive`), the status element's `Faint` test.
    pub fn sync_record_alive(&mut self, slot: u8, alive: bool) {
        if let Some(s) = self.slots.get_mut(slot as usize) {
            s.record_alive = Some(alive);
        }
    }

    /// Mark a slot as inactive (empty actor pool entry). Clears name and
    /// gauges so the renderer skips the row.
    pub fn clear_slot(&mut self, slot: u8) {
        if (slot as usize) < self.slots.len() {
            self.slots[slot as usize] = BattleSlotHud::default();
        }
    }

    /// Push a fresh damage popup with the default lifetime.
    pub fn push_damage(&mut self, slot: u8, amount: u16) {
        self.push_popup(DamagePopup::damage(slot, amount));
    }

    /// Push a fresh heal popup.
    pub fn push_heal(&mut self, slot: u8, amount: u16) {
        self.push_popup(DamagePopup::heal(slot, amount));
    }

    /// Push a status-applied popup (no HP delta).
    pub fn push_status(&mut self, slot: u8, status: StatusKind) {
        self.push_popup(DamagePopup::damage(slot, 0).with_status(status));
    }

    /// Push a pre-built popup through retail's popup ring.
    ///
    /// Retail has no growable popup list: `FUN_801F44A0` writes the pushed
    /// value / parameter / timer at the battle context's write cursor
    /// (`ctx+0x262`) and advances it `(cursor + 1) & 7`, so at most
    /// [`POPUP_RING_SLOTS`](legaia_engine_battle_vm::battle_gauge_rearm::POPUP_RING_SLOTS) popups exist at once and a ninth simultaneous
    /// push **overwrites** the slot the cursor names - the first popup,
    /// when none has expired. The cursor + push-counter bookkeeping is
    /// delegated to the ported kernel ([`DamagePopupRing::push`], the
    /// `PORT: FUN_801F44A0` site), and each display entry is keyed to the
    /// ring slot its push landed in, so the overwrite target is the *slot*
    /// the cursor names - retail's cursor is independent of expiry, not a
    /// front-of-queue rule.
    ///
    /// The ring's `value` is the signed HP delta retail pushes (a heal
    /// stores negative); its `param` byte carries the target slot.
    ///
    /// REF: FUN_801F44A0
    pub fn push_popup(&mut self, popup: DamagePopup) {
        self.push_numeral(popup);
        self.count_combo_hit(popup);
    }

    /// [`Self::push_popup`]'s ring push alone: the numeral of a cast body's
    /// own `FUN_801F44A0` call with no damage finisher behind it. Such a
    /// push raises no readout flag (`DAT_8007B64C`), so the cluster neither
    /// counts it nor opens: Kiss of Death's hit leg throws its `1`
    /// (`jal 0x801F44A0` at `0x801F8D6C`) and adds to `+0x10` with no store
    /// to the flag, and no `DAMAGE` line stands on its recordings.
    ///
    /// REF: FUN_801F44A0
    pub fn push_numeral(&mut self, popup: DamagePopup) {
        // `popups` is a public field; if something mutated it out-of-band,
        // re-pair the slot record defensively. `0xFF` never matches a
        // cursor (`& 7`), so unpaired entries are simply never overwritten.
        self.popup_ring_slots.resize(self.popups.len(), 0xFF);
        let slot = self.popup_ring.cursor & 0x7;
        let magnitude = popup.amount.min(i16::MAX as u16) as i16;
        let value = if popup.is_heal { -magnitude } else { magnitude };
        self.popup_ring.push(value, popup.slot);
        match self.popup_ring_slots.iter().position(|&s| s == slot) {
            Some(i) => self.popups[i] = popup,
            None => {
                self.popups.push(popup);
                self.popup_ring_slots.push(slot);
            }
        }
    }

    /// [`Self::push_popup`]'s cluster half.
    fn count_combo_hit(&mut self, popup: DamagePopup) {
        // The combo cluster counts every landed damage hit of the action in
        // flight: one more `HIT`, its amount into `TOTAL` / `DAMAGE`. Heals
        // and status tags carry no numeral on the cluster.
        //
        // A cast's hit opens (and re-opens) the cluster on the battle frame
        // after it lands: the finisher `FUN_801DDB30` raises the readout
        // flag `DAT_8007B64C` per hit (`0x801DE39C` / `0x801DE428`), which
        // the next pass answers ([`Self::release_cast_open`]). A melee hit does not
        // ([`Self::land_combo_total`]): it is counted here and the cluster
        // stays off the screen until the hit that lands the total.
        if !popup.is_heal
            && popup.status.is_none()
            && popup.amount > 0
            && let Some(m) = self.multi_readout.as_mut()
        {
            if let Some(row) = m.rows.iter_mut().find(|(s, _)| *s == popup.slot) {
                row.1 += u32::from(popup.amount);
                if !self.combo_held {
                    // The flag the finisher raises for a row hit
                    // (`0x801DE428`) is answered a pass on, as a single
                    // target's is: `0x801E80B4..0x801E818C` spawns the
                    // value and plate records at their seat A.
                    self.pending_cast_open = Some(None);
                }
            }
        } else if !popup.is_heal
            && popup.status.is_none()
            && popup.amount > 0
            && let Some(style) = self.combo_style
        {
            let held = self.combo_held || self.combo_melee;
            // Every cluster opens off the readout flag a pass on, so
            // it is seated hidden ([`Self::release_cast_open`],
            // [`Self::land_combo_total`], [`Self::hold_combo`]).
            let c = self.combo.get_or_insert(ComboReadout {
                style,
                hits: 0,
                total: 0,
                age: 0,
                closing: false,
                hidden: true,
            });
            c.hits = c.hits.saturating_add(1);
            // The cluster's word is the hit count's, not the action's: the
            // readout pass draws `DAMAGE` when the count `ctx[+0x273]` reads
            // `1` and `HIT` / `TOTAL` otherwise (`lbu v1,0x273` / `li v0,1` /
            // `bne` at `0x801E8AB0..0x801E8AB8`, and again at `0x801E8B64`
            // before the `HIT` word). So Megaton Press (eleven wrapper hits)
            // closes on `11 HIT` / `TOTAL 378`, a one-hit cast
            // (`battle_gimard_tail_fire_a`'s Tail Fire) shows `DAMAGE`, and
            // so does a monster's one-hit strike (the Ogre's on
            // `battle_geremi_ogre_strike`'s film reads `DAMAGE 39`).
            c.style = if c.hits > 1 {
                ComboStyle::HitTotal
            } else {
                ComboStyle::Damage
            };
            c.total = c.total.saturating_add(u32::from(popup.amount));
            if !held {
                // The flag is answered a pass on and the record glides a
                // pass after that ([`Self::release_cast_open`]); a cluster
                // already up stays where it stands until then.
                self.pending_cast_open = Some(None);
            }
        }
    }

    /// Open (or restart) the cluster a cast's hit raised its flag for, on the
    /// battle frame after the one it landed on.
    ///
    /// The finisher `FUN_801DDB30` raises `DAT_8007B64C = 0x78` on the hit's
    /// pass (`0x801DE39C` / `0x801DE428`); the readout pass `FUN_801E805C`
    /// answers it in the **next** pass's prologue (`lbu v0,-0x49B4(s0)` at
    /// `0x801E8068`, from the action SM's head) with `FUN_801D8DE8(0x50, 0)`,
    /// which seats record 80 at seat A, and the record takes its first glide
    /// step on the pass after - the delay [`Self::hold_combo_at`] gives a
    /// released module cluster. The glides step ahead of the opens
    /// ([`Self::step_slides`]), so a cluster opened here holds seat A for its
    /// pass. On Gigaton Press's film the `DAMAGE` word stands one step in two
    /// passes past the hit.
    pub fn release_cast_open(&mut self, frame: u64) {
        let Some(stamp) = self.pending_cast_open.as_mut() else {
            return;
        };
        let landed = *stamp.get_or_insert(frame);
        if frame > landed {
            self.pending_cast_open = None;
            if self.combo_held {
                return;
            }
            if let Some(m) = self.multi_readout.as_mut() {
                m.open = m.rows.iter().any(|&(_, v)| v > 0);
                m.closing = false;
                m.age = 0;
            } else if let Some(c) = self.combo.as_mut() {
                c.hidden = false;
                c.age = 0;
            }
        }
    }

    /// Hold (or release) the cluster's opening. A hit raises the readout
    /// flag `DAT_8007B64C = 0x78` the action SM's readout pass answers by
    /// opening the cluster (`FUN_801E805C`); PROT 0959's wrapper hits store
    /// `0` there instead (`sb zero,-0x49B4` at `0x801F7244` / `0x801F7AF4` /
    /// `0x801F7F18`) and its arm `0x0F` raises it once as it passes
    /// (`0x801F802C..0x801F8034`), so the eleven hits open the cluster on the
    /// barrage's last pass, already counted. Releasing a held cluster opens
    /// it then.
    /// Latch each slot's tier input as a new battle frame opens: the
    /// displayed HP / MP and the status word the last sync left, which the frame's ramp step
    /// has not moved yet ([`BattleSlotHud::gauge_fill_indices`]). Called
    /// once per tick ahead of the row syncs.
    pub fn latch_gauge_tiers(&mut self, frame: u64) {
        if self.gauge_frame == Some(frame) {
            return;
        }
        let first = self.gauge_frame.is_none();
        self.gauge_frame = Some(frame);
        for s in &mut self.slots {
            s.tier_hp_mp = (!first).then_some((s.hp, s.mp));
            s.tier_status = (!first).then(|| s.status_display_flags());
        }
    }

    /// [`Self::hold_combo`] on the battle-frame clock. The flag a module
    /// raises is answered by the readout pass in the **next** pass's
    /// prologue (`FUN_801E805C`, `lbu v0,-0x49B4(s0)` at `0x801E8068`, called
    /// from the action SM's head), which seats the records at seat A; they
    /// take their first glide step on the pass after. So a let-go cluster
    /// opens on the battle frame after the frame that released it. On the
    /// `0x82` film, paired on retail's frame steps, the `DAMAGE` word stands
    /// at `x = 288` on the same pass of arm 13 on both sides; opened a frame
    /// later, the port's stood there a pass behind retail's (`x = 287`
    /// against retail's landed `249`) and arm 13 read `.991` for `.998`.
    pub fn hold_combo_at(&mut self, held: bool, frame: u64) {
        if held || !self.combo_held {
            self.pending_release = None;
            self.hold_combo(held);
            return;
        }
        let released = *self.pending_release.get_or_insert(frame);
        if frame > released {
            self.pending_release = None;
            self.hold_combo(false);
        }
    }

    /// Hold (or release) the cluster's opening: see the note above.
    pub fn hold_combo(&mut self, held: bool) {
        if self.combo_held
            && !held
            && let Some(m) = self.multi_readout.as_mut().filter(|m| !m.open)
        {
            m.open = m.rows.iter().any(|&(_, v)| v > 0);
            m.age = 0;
        }
        if self.combo_held
            && !held
            && let Some(c) = self.combo.as_mut().filter(|c| c.hidden)
        {
            c.hidden = false;
            c.age = 0;
        }
        self.combo_held = held;
    }

    /// The melee kernel landed `attacker`'s accumulated total on its
    /// target's live HP: open the cluster (or start its slide over).
    ///
    /// The kernel raises the readout flag `DAT_8007B64C = 0x78` and stores
    /// the total in `DAT_8007BD14` inside the arm that writes the total to
    /// `+0x14C` (`0x801EEA10..0x801EEA78`), its only store to the flag; a
    /// hit the apply mode leaves banked writes neither. The readout pass the
    /// action SM's prologue calls every pass (`FUN_801E805C`, from
    /// `0x801E2A70`) answers a raised flag with `FUN_801D8DE8(0x50, 0)` and
    /// clears it (`0x801E808C..0x801E80B0`): mode `0` spawns placement
    /// record 80 at seat A and registers a fresh glide to seat B
    /// (`0x801D92E8..0x801D93D8`), so the slide starts over.
    /// `battle_melee_hit_spark` holds the cluster (`3 HIT`, `TOTAL 29`)
    /// twelve vsyncs into its slide on the Somersault's parked last beat;
    /// `minigame_muscle_dome_retail_skeleton_hyper_arts` holds three swings'
    /// `430` banked on the Skeleton (`+0x00`), full HP, `DAT_8007BD14 = 0`
    /// and no cluster as the Hyper Art commits.
    pub fn land_combo_total(&mut self, attacker: u8) {
        if self.combo_actor != Some(attacker) || self.combo_held {
            return;
        }
        if let Some(c) = self.combo.as_mut() {
            c.hidden = false;
            c.age = 0;
        }
    }

    /// The melee total landed on battle frame `frame`: open the cluster on
    /// the next frame's pass ([`Self::release_combo_total`]).
    ///
    /// The flag the kernel raises in the anim tick (`0x801EEA64`) is read by
    /// the action SM's prologue (`FUN_801E805C` from `0x801E2A70`), and the
    /// frame driver runs the SM ahead of the actor-list walk that ticks the
    /// anims (`FUN_80046A20`'s `jal 0x801E295C` at `0x80047048` comes before
    /// the battle nodes' `FUN_80047430`): a total landed on one frame opens
    /// the cluster on the next. `map03_speed_wolf_strike`'s film shows retail's
    /// cluster at `x = 274` twelve vsyncs past the bank on the displayed frame,
    /// where the same-tick open put the engine's there in eight.
    pub fn defer_combo_total(&mut self, attacker: u8, frame: u64) {
        self.pending_land = Some((attacker, frame));
    }

    /// Open a deferred total ([`Self::defer_combo_total`]) once the battle
    /// has moved past the frame it landed on.
    pub fn release_combo_total(&mut self, frame: u64) {
        if let Some((attacker, landed)) = self.pending_land
            && frame > landed
        {
            self.pending_land = None;
            self.land_combo_total(attacker);
        }
    }

    /// Arm (or tear down) the combo cluster for the action the world is in.
    ///
    /// `style` is [`battle_combo_style`]'s answer this frame and `actor` the
    /// acting slot: `None` (no action in flight) or a change of actor drops
    /// the cluster, matching retail's per-action open / `0x51` close. Called
    /// once per simulation tick by [`sync_battle_hud_rows`].
    ///
    /// A cluster the `0x51` teardown has closed outlives its action: record
    /// 80's mode-`1` launch is a row of the glide table, which nothing
    /// wipes before the next action's seed (`FUN_801D99BC` at
    /// `0x801E2CF4`), and the teardown starts it under twelve units from
    /// the band's end with sixteen to run. The end gate `0x5A` and the
    /// passes after it draw the last of the slide ([`Self::step_slides`]
    /// drops it where it lands).
    pub fn arm_combo(&mut self, style: Option<ComboStyle>, actor: u8) {
        let owner = style.map(|_| actor);
        let leaving = owner.is_none() && self.combo.is_some_and(|c| c.closing);
        if owner != self.combo_actor && !leaving {
            self.combo = None;
        }
        self.combo_style = style;
        self.combo_actor = owner;
        self.combo_melee = style == Some(ComboStyle::HitTotal);
    }

    /// Arm the value window for `actor`'s action on the listed targets, or
    /// disarm it for an action that lists none. An action arms it once: the
    /// seed lists the monsters living when it ran.
    pub fn arm_multi_readout(&mut self, actor: u8, rows: Option<Vec<u8>>) {
        match rows {
            Some(rows) => {
                if self.multi_readout.as_ref().is_none_or(|m| m.actor != actor) {
                    self.multi_readout = Some(MultiReadout {
                        actor,
                        rows: rows.into_iter().map(|s| (s, 0)).collect(),
                        open: false,
                        age: 0,
                        closing: false,
                    });
                }
            }
            None => self.multi_readout = None,
        }
    }

    /// Whether the value row is on its way out behind its action: its closing
    /// glide runs, or the pass that ended the band is the one that starts it
    /// ([`Self::close_combo_on_fade_down`]).
    pub fn multi_readout_leaving(&self, action_state: u8, torn_down: bool) -> bool {
        self.multi_readout.as_ref().is_some_and(|m| {
            m.open
                && if m.closing {
                    m.age < COMBO_SLIDE_FRAMES
                } else {
                    torn_down
                        && action_state
                            == legaia_engine_battle_vm::battle_action::ActionState::EndOfAction
                                .as_byte()
                }
        })
    }

    /// Close the cluster in the action SM's `0x51` fade-down, as retail
    /// does: the band's teardown (countdown under `0xC`, latched once per
    /// action, `0x801E6158..0x801E6214`) hard-resets the element list
    /// (`FUN_801D99BC` at `0x801E6170`) and, when the action landed damage
    /// (`_DAT_8007BD14 != 0`), re-spawns record 80 with mode `1` -
    /// `FUN_801D8DE8(0x50, 1)` at `0x801E6360` - which places it at seat B
    /// and glides it to seat A (`0x801D935C..0x801D93D8`), off the right
    /// edge. `torn_down` is the engine's twin of that latch
    /// (`BattleActionCtx::done_ui_torn_down`); the continuation band `0x52`
    /// lies past it, so the cluster is closed there whatever the latch reads.
    /// `rim_elm_gimard_seru_capture_after` (`0x52`) shows no cluster.
    ///
    /// The teardown can run on the pass that leaves the band: a level-up
    /// banner's pad skip snaps the countdown to `-1` from above `0xC`
    /// (`0x801E6078..0x801E60B4`), so one pass both stores `0x5A` and falls
    /// into the teardown at `0x801E6158`. The state the pass leaves is then
    /// `0x5A` with the latch up, and the cluster leaves on its glide all the
    /// same; the latch stays up until the next action's `0x50` re-arms it
    /// (`0x801E5F60`), so `0x5A` is the only later state it is read in.
    pub fn close_combo_on_fade_down(&mut self, action_state: u8, torn_down: bool) {
        use legaia_engine_battle_vm::battle_action::ActionState as S;
        let closed = ((action_state == S::DoneFadeDown.as_byte()
            || action_state == S::EndOfAction.as_byte())
            && torn_down)
            || action_state == S::DoneSeruAbsorb.as_byte();
        if closed && let Some(c) = self.combo.as_mut().filter(|c| !c.closing) {
            c.closing = true;
            c.age = 0;
        }
        if closed && let Some(m) = self.multi_readout.as_mut().filter(|m| m.open && !m.closing) {
            m.closing = true;
            m.age = 0;
        }
    }

    /// Append a battle log line. When the log exceeds [`Self::log_capacity`],
    /// the oldest entry is dropped.
    pub fn push_log(&mut self, text: impl Into<String>, accent: LogAccent) {
        self.log.push(LogLine {
            text: text.into(),
            accent,
        });
        let cap = self.log_capacity;
        if self.log.len() > cap {
            let drop = self.log.len() - cap;
            self.log.drain(0..drop);
        }
    }

    /// The popups in the order retail's renderer `FUN_801DF6B8` visits the
    /// ring: slot `(cursor + i) & 7` for `i` in `0..8`, from the slot the
    /// next push overwrites (the oldest) to the newest
    /// (`0x801DF700..0x801DF714`, the loop closing at `0x801DFDB8`). Every
    /// live entry is drawn, several on one actor among them, and a zero one
    /// is passed over ([`DamagePopup::is_blank`]). An entry with no ring slot (pushed out of band into [`Self::popups`]) comes first.
    ///
    /// REF: FUN_801DF6B8
    pub fn popups_in_ring_order(&self) -> Vec<&DamagePopup> {
        let slot_of = |i: usize| self.popup_ring_slots.get(i).copied().unwrap_or(0xFF);
        let cursor = self.popup_ring.cursor & 0x7;
        let mut out: Vec<&DamagePopup> = (0..self.popups.len())
            .filter(|&i| slot_of(i) > 0x7)
            .map(|i| &self.popups[i])
            .collect();
        for k in 0..8u8 {
            let slot = (cursor + k) & 0x7;
            if let Some(i) = (0..self.popups.len()).find(|&i| slot_of(i) == slot) {
                out.push(&self.popups[i]);
            }
        }
        out.retain(|p| !p.is_blank());
        out
    }

    /// Drop every queued popup. Engines call this on battle abort / scene
    /// transition so stale popups don't bleed into the next encounter.
    pub fn clear_popups(&mut self) {
        self.popups.clear();
        self.popup_ring_slots.clear();
        // The ring lives in the battle context, which retail rebuilds per
        // encounter - reset the cursor + counter with the display list.
        self.popup_ring = DamagePopupRing::default();
        self.combo = None;
        self.combo_actor = None;
        // The openings the dropped cluster was waiting on are the fight's
        // too: a stale cast flag would stamp the next fight's first frame
        // and open whatever cluster stood two frames on.
        self.pending_cast_open = None;
        self.pending_land = None;
    }

    /// Drop every log line.
    pub fn clear_log(&mut self) {
        self.log.clear();
    }

    /// One-frame advance on a host that draws a battle frame every vsync
    /// ([`Self::tick_frame`] with a step of one).
    pub fn tick(&mut self) -> usize {
        self.step_slides(Some(1));
        self.tick_frame(Some(1))
    }

    /// Step the HUD's placement-record glides - the combo cluster (record
    /// `80`), the multi-row value window and the target-select plaque pair -
    /// as the glide stepper `FUN_801D9BBC` does: once a battle pass, by the
    /// frame step (`lbu v1,0x393(v1)` / `addu` at `0x801D9C18..0x801D9C28`),
    /// so `total` counts vsyncs but the records move only on the pass. A
    /// record that lands within the step snaps to its seat, which is where a
    /// saturating `elapsed` draws it.
    ///
    /// `pass_step` is the step of the battle frame this vsync opens, `None`
    /// on a vsync inside one ([`Self::tick_frame`]'s). The stepper runs in the
    /// menu SM (`jal 0x801D0748` at `0x80047014`) ahead of the action SM whose
    /// readout pass spawns the cluster, so a host steps the slides ahead of
    /// the tick's opens: a record spawned on a pass draws its first frame at
    /// `elapsed = 0`. Stepped by one on every vsync instead, a slide drew
    /// between retail's pass positions on two vsyncs of every three at step
    /// `3`.
    ///
    /// REF: FUN_801D9BBC
    pub fn step_slides(&mut self, pass_step: Option<u8>) {
        let Some(step) = pass_step else {
            return;
        };
        let step = step.max(1);
        if let Some(c) = &mut self.combo {
            c.age = c.age.saturating_add(u16::from(step));
        }
        if let Some(m) = &mut self.multi_readout {
            m.age = m.age.saturating_add(u16::from(step));
        }
        if let Some(t) = &mut self.target_select
            && !t.settled()
        {
            t.elapsed = t.elapsed.saturating_add(step).min(t.total);
            if t.settled() {
                t.outgoing = None;
            }
        }
        // A closed cluster is gone once its slide-out has run.
        if self
            .combo
            .is_some_and(|c| c.closing && c.age >= COMBO_SLIDE_FRAMES)
        {
            self.combo = None;
        }
    }

    /// One-vsync advance of the popups. Returns the number of popups
    /// remaining after the tick.
    ///
    /// `pass_step` is the step of the battle frame this vsync opens, `None`
    /// on a vsync inside one - or on any vsync the numeral renderer does not
    /// run. Retail's numeral renderer `FUN_801DF6B8` runs in the frame's draw
    /// tick, once a battle frame, and steps each live entry's timer by
    /// `0x10 * DAT_1F800393` there, so a numeral pushed on a frame is first
    /// drawn at `0x10 * step` and holds until the next frame's draw
    /// ([`DamagePopup::step_timer`]). The draw that steps an entry past
    /// `0x240` is its last ([`DamagePopup::retired`]): the next frame's
    /// renderer skips it, so it leaves the list on that frame. Between
    /// frames, and while the renderer does not run, nothing retires.
    pub fn tick_frame(&mut self, pass_step: Option<u8>) -> usize {
        // Keep the ring-slot record paired with the entries that survive.
        self.popup_ring_slots.resize(self.popups.len(), 0xFF);
        if let Some(step) = pass_step {
            let slots = &mut self.popup_ring_slots;
            let mut i = 0;
            self.popups.retain(|p| {
                let keep = !p.retired();
                if keep {
                    i += 1;
                } else {
                    slots.remove(i);
                }
                keep
            });
            for p in self.popups.iter_mut() {
                p.step_timer(step);
            }
        }
        for p in self.popups.iter_mut() {
            p.vsyncs = p.vsyncs.saturating_add(1);
        }
        self.popups.len()
    }

    /// Stand the numeral ring where a captured state's stood: `(slot, value,
    /// timer)` a live entry, oldest first, each on the timer `ctx[+0x85C]` its
    /// last draw left. A film's gate seat (a harness's alone): the entries of
    /// the replay's own round go, and the cluster's counts stay.
    pub fn seat_popup_ring(&mut self, entries: &[(u8, i16, i32)], step: u8, frame: u64) {
        self.popups_seated_on = Some(frame);
        self.popups.clear();
        self.popup_ring_slots.clear();
        for &(slot, value, timer) in entries {
            let ring = self.popup_ring.cursor & 0x7;
            self.popup_ring.push(value, slot);
            let base = if value < 0 {
                DamagePopup::heal(slot, value.unsigned_abs())
            } else {
                DamagePopup::damage(slot, value.unsigned_abs())
            };
            self.popups.push(DamagePopup {
                vsyncs: (timer / 0x10).max(0) as u16,
                timer,
                drawn_step: if timer > 0 { step.max(1) } else { 0 },
                ..base
            });
            self.popup_ring_slots.push(ring);
        }
    }

    /// Number of slots currently active.
    pub fn active_slots(&self) -> usize {
        self.slots.iter().filter(|s| s.active).count()
    }

    /// Iterate active slots in (slot_index, slot_hud) order.
    pub fn iter_active(&self) -> impl Iterator<Item = (u8, &BattleSlotHud)> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| if s.active { Some((i as u8, s)) } else { None })
    }

    /// Build a sequence of plain [`SlotView`]s suitable for handing to
    /// `engine-ui::battle_hud_draws_for`. Owned data - engines that
    /// want zero-copy can iterate `iter_active()` and build their own
    /// view structs.
    pub fn slot_views(&self) -> Vec<SlotView> {
        self.iter_active()
            .map(|(slot_idx, s)| {
                let (hp_fill, mp_fill) = s.gauge_fill_indices();
                SlotView {
                    slot: slot_idx,
                    name: s.name.clone(),
                    is_party: s.is_party,
                    alive: s.alive,
                    hp: s.hp,
                    hp_max: s.hp_max,
                    mp: s.mp,
                    mp_max: s.mp_max,
                    ap_filled: s.ap_filled,
                    ap_max: s.ap_max,
                    hp_fill,
                    mp_fill,
                    status_sprite: s.status_sprite(),
                    level: s.level,
                    hidden_readout: s.hidden_readout,
                }
            })
            .collect()
    }

    /// Plain view for popups, without renderer types.
    pub fn popup_views(&self) -> Vec<PopupView> {
        self.popups
            .iter()
            .map(|p| PopupView {
                slot: p.slot,
                amount: p.amount,
                is_heal: p.is_heal,
                is_crit: p.is_crit,
                status_letter: p.status.map(status_kind_letter),
                alpha: p.alpha(),
            })
            .collect()
    }

    /// Plain view for log lines, without renderer types. Each entry's
    /// `color_rgba` is filled from a shared palette so engines don't have
    /// to re-derive it.
    pub fn log_views(&self) -> Vec<LogView> {
        self.log
            .iter()
            .map(|l| LogView {
                text: l.text.clone(),
                color_rgba: log_accent_color(l.accent),
            })
            .collect()
    }
}

/// Plain HUD slot view - owned strings + bytes, no renderer types.
/// Engines convert into `legaia_engine_ui::HudSlotView` trivially:
/// the field shapes match by name.
#[derive(Debug, Clone)]
pub struct SlotView {
    pub slot: u8,
    pub name: String,
    pub is_party: bool,
    pub alive: bool,
    pub hp: u16,
    pub hp_max: u16,
    pub mp: u16,
    pub mp_max: u16,
    pub ap_filled: u8,
    pub ap_max: u8,
    /// Gauge fill-colour indices (retail `FUN_80046A20` code space) - see
    /// [`BattleSlotHud::gauge_fill_indices`].
    pub hp_fill: u8,
    pub mp_fill: u8,
    /// Retail status-element sprite id (`0x18..=0x20`), or `0` for the
    /// no-ailment base marker. See [`BattleSlotHud::status_sprite`] - retail
    /// draws exactly one, never a strip.
    pub status_sprite: u8,
    /// Displayed character level, the base-marker arm's count
    /// ([`BattleSlotHud::level`]).
    pub level: u8,
    /// The HP / MP figures draw as `?` cells
    /// ([`BattleSlotHud::hidden_readout`]).
    pub hidden_readout: bool,
}

/// Plain popup view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PopupView {
    pub slot: u8,
    pub amount: u16,
    pub is_heal: bool,
    pub is_crit: bool,
    pub status_letter: Option<u8>,
    pub alpha: f32,
}

/// Plain log view with the resolved colour pre-baked.
#[derive(Debug, Clone)]
pub struct LogView {
    pub text: String,
    pub color_rgba: [f32; 4],
}

/// Standard colour for each [`LogAccent`]. Engines that want a custom
/// palette can override per-line.
pub fn log_accent_color(accent: LogAccent) -> [f32; 4] {
    match accent {
        LogAccent::Neutral => [1.0, 1.0, 1.0, 1.0],
        LogAccent::Party => [0.7, 0.85, 1.0, 1.0],
        LogAccent::Monster => [1.0, 0.7, 0.7, 1.0],
        LogAccent::Highlight => [1.0, 0.95, 0.4, 1.0],
        LogAccent::Heal => [0.5, 1.0, 0.5, 1.0],
    }
}
