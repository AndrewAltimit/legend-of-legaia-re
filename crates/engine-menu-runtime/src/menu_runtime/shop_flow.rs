//! The shop sub-sessions the menu tick drives: buy recipient, quantity picker, panel
//! slides, the prize exchange, and the purchases they apply.

use super::*;

impl MenuRuntime {
    /// Drop the shop's window and list frame state (a shop opens).
    pub(super) fn reset_shop_frames(&mut self) {
        self.shop_slides.reset();
        self.shop_list = Default::default();
        self.shop_staged = None;
        self.shop_list_white = true;
        self.shop_list_stashed = false;
        self.shop_leave = None;
        self.shop_cue_given = false;
        self.quantity_gone = None;
        self.recipient_gone = None;
    }

    /// Whether the pad drives one of the shop's two kernel lists.
    pub(super) fn shop_kernel_list(&self) -> bool {
        use legaia_engine_menus::shop::ShopScreenPhase as P;
        self.shop_leave.is_none()
            && self.point_card_toast.is_none()
            && matches!(self.shop_screen_phase(), Some(P::BuyList | P::SellList))
    }

    /// The edge the shop reads this frame on the retail pad, and the cue the
    /// list kernel sounds in its draw: nothing while a window slides
    /// (`_DAT_8007BB80`), and on a list a confirm or cancel is taken by the
    /// draw and acted on by the next frame's handler. A row the kernel
    /// refuses buzzes and goes no further.
    pub(super) fn shop_retail_edge(&mut self, world: &World, edge: u16) -> (u16, Option<u8>) {
        use legaia_engine_system::input::PadButton;
        let edge = if self.shop_settled_frames() >= 1 {
            edge
        } else {
            0
        };
        if !self.shop_kernel_list() {
            return (edge, None);
        }
        let cross = PadButton::Cross.mask();
        if edge & cross != 0 && self.shop_row_refused(world) {
            return (edge, None);
        }
        let decide = cross | PadButton::Circle.mask() | PadButton::Triangle.mask();
        let out = self.shop_list.take_edge(edge, decide);
        let taken = edge & decide & !out;
        if taken != 0 {
            self.shop_cue_given = true;
            let cue = if taken & cross != 0 {
                legaia_engine_menus::menu_cues::MENU_CONFIRM_CUE
            } else {
                legaia_engine_menus::menu_cues::MENU_CANCEL_CUE
            };
            return (out, Some(cue));
        }
        (out, None)
    }

    /// Whether the list kernel draws the row under the hand dim, which is
    /// what makes a confirm on it buzz (`0x80032D0C`).
    fn shop_row_refused(&self, world: &World) -> bool {
        let row = usize::from(self.ctx.cursor);
        match MenuState::from_byte(self.ctx.state) {
            Some(MenuState::ShopSell) => Self::sell_list_rows(world).get(row).is_none_or(|r| r.dim),
            _ => self.shop_session.as_ref().is_none_or(|s| {
                s.inventory.items.get(row).is_none_or(|i| {
                    let held = world.party.inventory.get(&i.item_id).copied().unwrap_or(0);
                    legaia_engine_menus::shop::shop_buy_row_ink(
                        false,
                        i16::from(held),
                        world.party.money,
                        i.price as i32,
                        false,
                    ) != legaia_engine_menus::shop::shop_buy_row_ink(false, 0, i32::MAX, 0, false)
                })
            }),
        }
    }

    /// One frame of the list state, after the slides: the root's phase 0
    /// parks the list and zeroes the staged id, a list goes live the frame
    /// after its windows land and stages its row from the frame after that,
    /// and the steppers leave what the list staged.
    pub(super) fn step_shop_list(&mut self, world: &World) {
        use legaia_engine_menus::menu_slide_lock::MenuScreen;
        use legaia_engine_menus::shop::ShopScreenPhase as P;
        let Some(phase) = self.shop_screen_phase() else {
            return;
        };
        if self.shop_leave.is_some() {
            return;
        }
        let row = matches!(phase, P::BuyList | P::SellList).then_some(usize::from(self.ctx.cursor));
        let screen = MenuScreen::at(match phase {
            P::Root => 0x1A,
            P::BuyList => 0x1B,
            P::BuyRecipient => 0x1C,
            P::BuyQuantity => 0x1D,
            P::SellList => 0x1E,
            P::SellQuantity => 0x1F,
        });
        let open = self.shop_settled_frames() >= 2;
        self.shop_list.step(Some(screen), row, open);
        // The stepper and recipient scripts move window 40 off to a place of
        // its own (`02 28 A52E`) instead of closing it; it is back from there
        // once the buy list has the pad again.
        match phase {
            P::BuyQuantity | P::BuyRecipient => self.shop_list_stashed = true,
            P::BuyList if !self.shop_list.is_live() => {}
            _ => self.shop_list_stashed = false,
        }
        match phase {
            P::Root => {
                self.shop_list_white = true;
                self.shop_staged = None;
            }
            P::BuyList | P::SellList => {
                self.shop_list_white &= !self.shop_list.is_live();
                // The sell handler falls from the phase that makes the list
                // live into the one that stages (`0x801DBCF4`), and its parked
                // list has already answered for its row.
                let staged = match phase {
                    P::SellList => self.shop_list.staged().or(row),
                    _ => self.shop_list.staged(),
                };
                if let Some(row) = staged.filter(|_| self.shop_list.is_live()) {
                    self.shop_staged = match phase {
                        P::SellList => Self::sell_list_rows(world).get(row).map(|r| r.id),
                        _ => self
                            .shop_session
                            .as_ref()
                            .and_then(|s| s.inventory.items.get(row))
                            .map(|i| i.item_id),
                    }
                    .filter(|&id| id != 0);
                }
            }
            _ => self.shop_list_white = false,
        }
    }

    /// The item windows 34, 39 and 41 print this frame.
    pub fn shop_staged(&self) -> Option<u8> {
        self.quantity_session
            .as_ref()
            .map(|q| q.item_id())
            .or(self.recipient_session.as_ref().map(|r| r.item_id))
            .or(self.shop_staged)
    }

    /// Whether the list kernel drives the buy / sell list this frame: a
    /// bobbing hand and blinking page arrows.
    pub fn shop_list_live(&self) -> bool {
        self.shop_kernel_list() && self.shop_list.is_live()
    }

    /// Whether the list stands in the root's parked mode, every row white and
    /// no hand on it.
    pub fn shop_list_white(&self) -> bool {
        self.shop_list_white
    }

    /// Whether window 40 slides from and to the place the stepper scripts put
    /// it at ([`legaia_engine_menus::shop::SHOP_LIST_STASH_X`]).
    pub fn shop_list_stashed(&self) -> bool {
        self.shop_list_stashed
    }

    /// Whether the open screen's windows are closing ahead of the next
    /// screen's request.
    pub fn shop_leaving(&self) -> bool {
        self.shop_leave.is_some()
    }

    /// Whether shop window `id` is on screen this frame. A shop whose slides
    /// have not been stepped has its screen's windows up.
    pub fn shop_window_up(&self, id: usize) -> bool {
        let on = self.shop_slides.draw_list();
        if on.is_empty() {
            let toast = self.point_card_toast.is_some();
            return self.shop_screen_phase().is_some_and(|p| {
                legaia_engine_menus::shop::shop_screen_windows(p, toast).contains(&id)
            });
        }
        on.iter().any(|&(w, _)| w == id)
    }

    /// The stepper's content while its window is up: the live one's, or the
    /// last one's as the window slides out.
    pub fn quantity_shown(&self) -> Option<QuantityView> {
        self.quantity_view()
            .or(self.quantity_gone)
            .filter(|q| self.shop_window_up(if q.buying { 35 } else { 37 }))
    }

    /// The recipient picker while window 36 is up, as
    /// [`Self::quantity_shown`].
    pub fn recipient_shown(&self) -> Option<&BuyRecipientSession> {
        self.recipient_session
            .as_ref()
            .or(self.recipient_gone.as_ref())
            .filter(|_| self.shop_window_up(36))
    }

    /// Whether `input` takes the shop from the root to the sell list or back,
    /// the two steps with a close script of their own.
    pub(super) fn shop_leaves_on(
        &self,
        world: &World,
        state: Option<MenuState>,
        input: MenuInput,
    ) -> bool {
        if self.shop_session.is_none() || self.shop_slides.draw_list().is_empty() {
            return false;
        }
        match state {
            Some(MenuState::ShopMenu) => {
                input.cross
                    && shop_menu_rows(world.seru_trade_enabled()).get(usize::from(self.ctx.cursor))
                        == Some(&MenuState::ShopSell)
                    && !Self::sell_list_rows(world).is_empty()
            }
            Some(MenuState::ShopSell) => input.cancel() && !input.cross,
            _ => false,
        }
    }

    /// The windows this frame's screen wants up.
    fn shop_window_target(&self) -> Option<Vec<usize>> {
        let phase = self.shop_screen_phase()?;
        if self.shop_leave.is_some() {
            // `0x801E4E54` / `0x801E4EFC`: all but the plate and the purse.
            return Some(vec![33, 32]);
        }
        let mut set =
            legaia_engine_menus::shop::shop_screen_windows(phase, self.point_card_toast.is_some());
        if self
            .quantity_session
            .as_ref()
            .is_some_and(|q| !q.window_open())
        {
            set.retain(|&w| w != 35);
        }
        Some(set)
    }

    /// Run the screen's window script in the middle of the frame
    /// ([`legaia_engine_menus::shop::ShopSlides::retarget`]).
    pub(super) fn retarget_shop_slides(&mut self) {
        if let Some(set) = self.shop_window_target() {
            self.shop_slides.retarget(&set);
        }
    }

    /// Drive the live buy-recipient picker one frame (retail sub-screen
    /// `0x1C`, `FUN_801DB380`). Confirming row 0 buys one copy into the bag;
    /// a party row buys **and equips immediately**, returning the displaced
    /// piece to the bag - both then drop back to the buy list.
    ///
    /// Both purchase arms carry the retail commit's **Point Card accrual**
    /// (`FUN_801DB380` at `0x801db4dc` / `0x801db73c`, the same
    /// `(price / 20) * 1` credit the quantity commit runs): the session is
    /// opened with the live gate ([`World::point_card_held`]), so a party
    /// carrying the card credits the bank and holds the window-31 toast for
    /// a press before the picker closes.
    pub(super) fn tick_recipient(&mut self, world: &mut World, input: MenuInput) {
        let Some(session) = self.recipient_session.as_mut() else {
            return;
        };
        let buttons = legaia_engine_system::menu_input::NavButtons::new(
            input.cross,
            input.cancel(),
            input.up,
            input.down,
        );
        let event = session.tick(buttons);
        self.ui_cue = recipient_ui_cue(&event);
        let done = session.is_done();
        // The credit only exists once the purchase actually landed - a
        // refusal (short purse, full stack, no equip record) must bank
        // nothing and show no window.
        let landed_credit = match event {
            BuyRecipientEvent::BoughtToBag {
                item_id,
                cost,
                point_credit,
            } => Self::apply_recipient_bag_buy(world, item_id, cost).then_some(point_credit),
            BuyRecipientEvent::BoughtAndEquipped {
                party_index,
                item_id,
                cost,
                point_credit,
            } => self
                .apply_recipient_equip_buy(world, party_index, item_id, cost)
                .then_some(point_credit),
            _ => None,
        };
        if let Some(credit) = landed_credit {
            self.arm_point_card_toast(world, credit);
        }
        if self.point_card_toast.is_some() && landed_credit.is_some() {
            self.retarget_shop_slides();
        }
        if done || self.recipient_session.as_ref().is_some_and(|s| s.is_done()) {
            self.recipient_gone = self.recipient_session.take();
            // The picker's own `ToastWait` already consumed the press that
            // dismissed window 31; the paint flag goes with the session.
            self.point_card_toast = None;
        }
    }

    /// Open the retail quantity stepper for whatever the list just staged
    /// (`FUN_801DB7F4` phase 0 buying, `FUN_801DBD94` phase 0 selling).
    ///
    /// The bound is the same kernel the row list used to draw
    /// ([`legaia_engine_menus::shop::buy_qty_max`] / the staged stack's count), so the
    /// screen changed interaction without changing what it allows. A staged
    /// item the bag cannot supply (a sell row with a zero count) opens no
    /// picker at all, which leaves the VM on the screen it routed to.
    pub(super) fn open_quantity_picker(&mut self, world: &mut World) {
        let Some(session) = self.shop_session.as_ref() else {
            return;
        };
        let Some(item_id) = session.pending_item_id else {
            return;
        };
        let held = world.party.inventory.get(&item_id).copied();
        if session.pending_is_buying {
            let price = session
                .inventory
                .find(item_id)
                .map(|i| u16::try_from(i.price).unwrap_or(u16::MAX))
                .unwrap_or(0);
            let max = legaia_engine_menus::shop::buy_qty_max(world.party.money, price, held);
            if max < 1 {
                return;
            }
            self.quantity_session = Some(legaia_engine_menus::shop::QuantityPicker::Buy(
                legaia_engine_menus::shop::BuyQuantitySession::new(
                    item_id,
                    price,
                    world.party.money,
                    held,
                    world.point_card_held(),
                ),
            ));
        } else {
            // Selling prices off the static item table, not the merchant's
            // stock row - the sell side has no per-shop price.
            let price = world
                .shops
                .item_shop_data
                .as_ref()
                .map(|d| d.price(item_id))
                .or_else(|| {
                    session
                        .inventory
                        .find(item_id)
                        .map(|i| u16::try_from(i.price).unwrap_or(u16::MAX))
                })
                .unwrap_or(0);
            let staged = session
                .pending_bag_slot
                .map(|slot| world.party.inventory.slot(slot).1)
                .or(held)
                .unwrap_or(0);
            if staged == 0 {
                return;
            }
            self.quantity_session = Some(legaia_engine_menus::shop::QuantityPicker::Sell(
                legaia_engine_menus::shop::SellQuantitySession::new(item_id, price, staged),
            ));
        }
    }

    /// Which retail shop screen the open shop is showing, or `None` outside
    /// the gold shop (inn, seru trade, the transient exit beat, no shop).
    ///
    /// The sub-sessions decide it before the state byte does: a quantity
    /// stepper or the recipient picker owns the screen while the list state
    /// it was opened from stays parked underneath. A host feeds the result
    /// to [`legaia_engine_menus::shop::shop_screen_windows`] for the window set.
    pub fn shop_screen_phase(&self) -> Option<legaia_engine_menus::shop::ShopScreenPhase> {
        use legaia_engine_menus::shop::ShopScreenPhase as P;
        self.shop_session.as_ref()?;
        if let Some(view) = self.quantity_view() {
            return Some(if view.buying {
                P::BuyQuantity
            } else {
                P::SellQuantity
            });
        }
        if self.recipient_session.is_some() {
            return Some(P::BuyRecipient);
        }
        match MenuState::from_byte(self.ctx.state)? {
            MenuState::ShopMenu => Some(P::Root),
            MenuState::ShopBuy | MenuState::ShopQuantity | MenuState::ShopConfirm => {
                Some(P::BuyList)
            }
            MenuState::ShopSell => Some(P::SellList),
            _ => None,
        }
    }

    /// The ticks this runtime has run, for the host trace. The blink gates
    /// read the play counter (`World::play_vsync_counter`) instead.
    pub fn ui_frame(&self) -> u32 {
        self.ui_frames
    }

    /// The shop windows on screen this frame with their slide progress,
    /// `(window id, progress)` in draw order - see [`legaia_engine_menus::shop::ShopSlides`].
    pub fn shop_slides(&self) -> Vec<(usize, u8)> {
        if self.shop_session.is_none() {
            return Vec::new();
        }
        self.shop_slides.draw_list()
    }

    /// [`Self::shop_slides`] with each window's direction of travel
    /// (`ShopSlides::motion_list`).
    pub fn shop_slide_motion(&self) -> Vec<(usize, u8, bool)> {
        if self.shop_session.is_none() {
            return Vec::new();
        }
        self.shop_slides.motion_list()
    }

    /// Frames the current screen's window set has stood home
    /// ([`legaia_engine_menus::shop::ShopSlides::home_ticks`]), `0` while a
    /// window moves or while the set on screen is not the current phase's -
    /// the press frame, before the slides have stepped toward the new set.
    pub fn shop_settled_frames(&self) -> u8 {
        let Some(set) = self.shop_window_target() else {
            return 0;
        };
        let on = self.shop_slides.draw_list();
        if on.len() != set.len() || !on.iter().all(|(id, _)| set.contains(id)) {
            return 0;
        }
        self.shop_slides.home_ticks()
    }

    /// Step the shop slides one frame toward the current screen's window
    /// set. A shop that is closing (the transient exit beat) slides every
    /// window out; no shop drops them.
    pub(super) fn tick_shop_slides(&mut self) {
        // The windows wait for the field's fade to finish.
        if self.shop_curtain().is_some() {
            self.shop_slides.tick(&[]);
            return;
        }
        if let Some(prize) = self.prize_session.as_ref() {
            // Windows 43 (tab), 44 (list), 45 (coins); 46, the Yes / No.
            let mut set = vec![43, 44, 45];
            if prize.confirming() {
                set.push(46);
            }
            if self.prize_closing.is_some() {
                set.clear();
            }
            self.shop_slides.tick(&set);
            return;
        }
        match self.shop_window_target() {
            Some(set) => self.shop_slides.tick(&set),
            None if self.shop_session.is_some() => self.shop_slides.tick(&[]),
            None => self.shop_slides.reset(),
        }
    }

    /// The row the shop list's hand stands on this frame, absolute (its page
    /// is derived from it).
    ///
    /// While a quantity stepper owns the pad, the VM's route into
    /// `ShopQuantity` has dropped the menu cursor to `0`, but retail's list
    /// keeps its own `(scroll_top, selected)` pair: the sell stepper's phase 0
    /// (`FUN_801DBD94`, `0x801DBDE4..0x801DBE40`) only sets the kind-4 list
    /// mode `_DAT_8007BB94` to `0` and touches neither `_DAT_8007BB90` nor
    /// `_DAT_8007BB98`, and the kernel `FUN_80032A44` goes on drawing the
    /// same page with the hand on the same row (`0x80032F5C..0x80032FB4`: a
    /// static hand in mode 0, no page triangles). So the list window under
    /// the stepper shows the row it was confirmed on - the row the hand also
    /// returns to when the stepper closes.
    pub fn shop_list_cursor(&self) -> u8 {
        if self.quantity_session.is_some() {
            self.quantity_list_row
        } else {
            self.ctx.cursor
        }
    }

    /// The live quantity screen's content, for the window a host draws over
    /// the parked list. `None` while no stepper owns the pad.
    pub fn quantity_view(&self) -> Option<QuantityView> {
        let picker = self.quantity_session.as_ref()?;
        Some(QuantityView {
            buying: picker.is_buying(),
            item_id: picker.item_id(),
            quantity: picker.quantity(),
            max: picker.max(),
            price: picker.price(),
        })
    }

    /// Drive the live quantity stepper one frame (retail's two sibling
    /// quantity sub-screens).
    ///
    /// Confirm commits straight out of the stepper - retail has no Yes/No
    /// screen between the number and the transaction - so the engine's
    /// `ShopConfirm` state is never entered from this path. A cancel hands
    /// the pad back to the list the flow came from.
    pub(super) fn tick_quantity(&mut self, world: &mut World, input: MenuInput) {
        let pressed = menu_input_pad_word(input);
        let landed = self.shop_settled_frames() >= 2;
        let Some(picker) = self.quantity_session.as_mut() else {
            return;
        };
        let buying = picker.is_buying();
        let event = picker.tick(pressed, 1, landed);
        self.ui_cue = quantity_ui_cue(&event);
        match event {
            legaia_engine_menus::shop::QuantityPickerEvent::Confirmed => {
                self.retarget_shop_slides();
            }
            // Held, not credited, is what raises the notice
            // ([`Self::arm_point_card_toast`]).
            legaia_engine_menus::shop::QuantityPickerEvent::NoticeRaised { point_credit } => {
                self.arm_point_card_toast(world, point_credit);
                self.retarget_shop_slides();
            }
            legaia_engine_menus::shop::QuantityPickerEvent::Bought { item_id, qty, cost } => {
                let _ = Self::apply_quantity_buy(world, item_id, qty, cost);
            }
            legaia_engine_menus::shop::QuantityPickerEvent::Sold {
                item_id,
                qty,
                credit,
            } => {
                self.apply_quantity_sell(world, item_id, qty, credit);
                let empty = world.party.inventory.iter().all(|(_, c)| *c == 0);
                if self
                    .quantity_session
                    .as_ref()
                    .is_some_and(|p| p.quantity() == p.max())
                {
                    self.shop_staged = None;
                    self.shop_list.clear_staged();
                }
                if let Some(p) = self.quantity_session.as_mut() {
                    p.finish_whole_stack(empty);
                }
            }
            _ => {}
        }
        let cancelled = matches!(
            event,
            legaia_engine_menus::shop::QuantityPickerEvent::Cancelled
        );
        let done = cancelled || self.quantity_session.as_ref().is_some_and(|p| p.is_done());
        if !done {
            return;
        }
        let to_root = self
            .quantity_session
            .as_ref()
            .is_some_and(|p| p.exits_to_shop_root());
        self.quantity_gone = self.quantity_view();
        self.quantity_session = None;
        // The picker's own `ToastWait` already consumed the press that
        // dismissed window 31, so the paint flag goes with the session -
        // leaving it set would stall the buy list for a second press.
        self.point_card_toast = None;
        if let Some(session) = self.shop_session.as_mut() {
            session.pending_item_id = None;
            session.pending_bag_slot = None;
        }
        self.ctx.state = match (to_root, buying) {
            (true, _) => MenuState::ShopMenu,
            (false, true) => MenuState::ShopBuy,
            (false, false) => MenuState::ShopSell,
        }
        .as_byte();
        // The list kept its selection behind the stepper: the hand returns
        // to its row. A sale that emptied the last row leaves the hand on
        // the new last row - with the page derived from the cursor, that is
        // also the sell commit's scroll fix-up (`0x801dbef0..0x801dbf4c`),
        // which steps a lone last-page row back one page.
        let rows = match MenuState::from_byte(self.ctx.state) {
            Some(MenuState::ShopSell) => Self::sell_list_rows(world).len(),
            Some(MenuState::ShopBuy) => self
                .shop_session
                .as_ref()
                .map(|s| s.buy_item_count() as usize)
                .unwrap_or(0),
            _ => 0,
        };
        self.ctx.cursor = if rows == 0 {
            0
        } else {
            (self.quantity_list_row as usize).min(rows - 1) as u8
        };
        if to_root {
            self.shop_buy_row = 0;
            self.ctx.cursor = self.shop_root_row;
        }
        self.widget_state_seen = self.ctx.state;
    }

    /// The row of the buy list the root picker shows under it, and that the
    /// list opens on: where the player left it. Opening the sell list sends
    /// it home, since retail keeps one page and row pair for both lists.
    pub fn shop_buy_row(&self) -> u8 {
        self.shop_buy_row
    }

    /// Keep the shop's rows over a transition the menu VM has just made: it
    /// drops the cursor to `0` on each, where retail's picker and lists
    /// return to the row they were left on.
    pub(super) fn keep_shop_rows(&mut self, from: Option<MenuState>, row: u8) {
        use MenuState as M;
        match (from, MenuState::from_byte(self.ctx.state)) {
            (Some(M::ShopMenu), Some(to @ (M::ShopBuy | M::ShopSell | M::ShopTrade))) => {
                self.shop_root_row = row;
                match to {
                    M::ShopBuy => self.ctx.cursor = self.shop_buy_row,
                    M::ShopSell => self.shop_buy_row = 0,
                    _ => {}
                }
            }
            (Some(from @ (M::ShopBuy | M::ShopSell | M::ShopTrade)), Some(M::ShopMenu)) => {
                if from == M::ShopBuy {
                    self.shop_buy_row = row;
                }
                self.ctx.cursor = self.shop_root_row;
            }
            _ => {}
        }
    }

    /// The quantity screen's **buy** commit: the bag add plus the purse
    /// debit (retail's bag-add helper plus the case-3 purse store), refused
    /// past the shared 99-per-id stack cap or on a short purse.
    pub(super) fn apply_quantity_buy(world: &mut World, item_id: u8, qty: u8, cost: i32) -> bool {
        let owned = *world.party.inventory.get(&item_id).unwrap_or(&0);
        if world.party.money < cost
            || u32::from(owned) + u32::from(qty)
                > u32::from(legaia_engine_menus::shop::SHOP_HELD_CAP)
        {
            return false;
        }
        // The buy only subtracts (`FUN_801DB380`, `FUN_801DB7F4`): the
        // 9,999,999 clamp is the sale's.
        world.party.money = (world.party.money - cost).max(0);
        world.party.inventory.add(item_id, qty);
        true
    }

    /// The quantity screen's **sell** commit: take the units off the staged
    /// bag slot (the id path is the fallback for a row list built without
    /// slots) and credit the purse, clamped by
    /// [`legaia_engine_menus::shop::apply_sale_gold`].
    fn apply_quantity_sell(&mut self, world: &mut World, item_id: u8, qty: u8, credit: i32) {
        world.party.money = legaia_engine_menus::shop::apply_sale_gold(world.party.money, credit);
        let staged_slot = self.shop_session.as_ref().and_then(|s| s.pending_bag_slot);
        match staged_slot {
            Some(slot) => {
                world.party.inventory.consume_slot(slot, qty);
            }
            None => {
                let entry = world.party.inventory.entry(item_id).or_insert(0);
                *entry = entry.saturating_sub(qty);
                if *entry == 0 {
                    world.party.inventory.remove(&item_id);
                }
            }
        }
    }

    /// One frame of the casino prize exchange: drive the session's browse /
    /// Yes-No SM, apply a Yes commit against the live coin bank / inventory /
    /// system flags ([`legaia_engine_minigames::prize_exchange::apply_redeem`] - the retail
    /// state-3 deltas), and on the browse cancel drop the session + flip the
    /// suspended op-`0x49` Armed -> Done so the counter script resumes.
    pub(super) fn tick_prize(&mut self, world: &mut World, input: MenuInput) {
        let Some(session) = self.prize_session.as_mut() else {
            return;
        };
        // The counter steps through the list kernel `FUN_801D688C`
        // (`0x801DC354` browsing, `0x801DC454` Yes / No), which reads Up
        // (`0x1000`) and Down (`0x4000`) of the held-pad word and nothing on
        // the other axis.
        let buttons = legaia_engine_system::menu_input::NavButtons::new(
            input.cross,
            input.cancel(),
            input.up,
            input.down,
        );
        let coins = world.minigames.casino_coins;
        let inventory = &world.party.inventory;
        let event = session.tick(buttons, coins, |id| {
            inventory.get(&id).copied().unwrap_or(0)
        });
        // The counter's cue for this frame, on the channel the shop's
        // screens use (`MenuRuntime::step_field_session` hands it to the
        // host's blip path).
        self.ui_cue = event.cue();
        match event {
            legaia_engine_minigames::prize_exchange::PrizeEvent::Redeemed {
                item_id,
                price,
                gate,
            } => {
                let flags = &mut world.flags.system_flags;
                let applied = legaia_engine_minigames::prize_exchange::apply_redeem(
                    &mut world.minigames.casino_coins,
                    &mut world.party.inventory,
                    &mut |g| {
                        // `World::system_flag_set`, inlined over the split
                        // borrow (MSB-first, idx >> 3).
                        let byte = (g >> 3) as usize;
                        if byte >= flags.len() {
                            flags.resize(byte + 1, 0);
                        }
                        flags[byte] |= 0x80u8 >> (g & 7);
                    },
                    item_id,
                    price,
                    gate,
                );
                if applied {
                    let flags = &world.flags.system_flags;
                    session.rebuild(|g| {
                        let byte = (g >> 3) as usize;
                        flags
                            .get(byte)
                            .is_some_and(|b| b & (0x80u8 >> (g & 7)) != 0)
                    });
                }
            }
            legaia_engine_minigames::prize_exchange::PrizeEvent::Exit => {
                self.prize_closing = Some(if world.toggles.skip_load_holds {
                    0
                } else {
                    SHOP_LOAD_HOLD_CLOSE
                });
            }
            _ => {}
        }
    }

    /// One tick of the opening curtain; whether the screen behind it runs.
    pub(super) fn step_shop_wipe(&mut self, world: &World) -> bool {
        if self.shop_session.is_none() && self.prize_session.is_none() {
            self.shop_wipe.reset();
        }
        let clock = &world.clock;
        let pass = clock.game_tick_fired || !clock.game_tick_live;
        if self.shop_wipe_waits {
            // The actor's first pass is its state pick, on the frame the
            // pager goes idle; the ramp starts on the next.
            self.shop_wipe_waits = !pass || world.dialog.pager_rest.box_ramp().is_some();
            return false;
        }
        let was_field = self.field_runs_under_open();
        self.shop_wipe.tick(clock.frame_step);
        // The frame behind the spawning pass ends with the field's own.
        let mut since = clock.frame_step.max(1) + 1;
        if pass && let Some(ran) = self.shop_wipe.finish_spawn(clock.frame_step) {
            since = ran;
        }
        if was_field && !self.field_runs_under_open() && !world.toggles.skip_load_holds {
            self.shop_wipe.hold_for_load(since);
        }
        if !self.shop_wipe.menu_spawned() {
            return false;
        }
        self.shop_dispatch_in = self.shop_dispatch_in.saturating_sub(1);
        self.shop_dispatch_in == 0
    }

    /// The field takes its frames back behind a closed shop or prize counter,
    /// under the curtain it lifts. Its first frame opens a whole step on:
    /// retail's pacer has run the close on the field's two-vsync cadence since
    /// the windows went, and the frame after the one that stores mode `3` is
    /// the first to run the field.
    pub(super) fn resume_field_behind_shop(&mut self, world: &mut World) {
        self.shop_close_resumed = true;
        world.clock.actor_vsync_accum = 0;
        world.ambient.clut_vsync_accum = 0;
        world.start_menu_return_lift();
    }

    /// One tick of the prize counter's close: the windows slide out, the
    /// screen stands black while the field overlay reloads, then the session
    /// goes and the field comes back under its lifting curtain, as behind a
    /// gold shop.
    pub(super) fn tick_prize_close(&mut self, world: &mut World) {
        if !self.shop_slides.draw_list().is_empty() {
            return;
        }
        if let Some(left) = self.prize_closing.as_mut().filter(|n| **n > 0) {
            *left -= 1;
            return;
        }
        self.prize_closing = None;
        self.prize_session = None;
        self.resume_field_behind_shop(world);
        world.finish_prize_exchange();
    }

    /// The prize counter's windows on screen this frame: `(window id,
    /// progress, leaving)`, the shape of [`Self::shop_slide_motion`].
    pub fn prize_slide_motion(&self) -> Vec<(usize, u8, bool)> {
        if self.prize_session.is_none() {
            return Vec::new();
        }
        self.shop_slides.motion_list()
    }

    /// Row-0 commit of the recipient picker: one copy into the bag plus the
    /// gold debit (retail `FUN_800421D4(id, 1)` + the purse store), refused
    /// past the 99-per-id stack cap the buy paths share. `false` when the
    /// refusal fired and nothing changed.
    pub(super) fn apply_recipient_bag_buy(world: &mut World, item_id: u8, cost: i32) -> bool {
        let owned = *world.party.inventory.get(&item_id).unwrap_or(&0);
        if owned >= legaia_engine_menus::shop::SHOP_HELD_CAP || world.party.money < cost {
            return false;
        }
        // The buy only subtracts (`FUN_801DB380`, `FUN_801DB7F4`): the
        // 9,999,999 clamp is the sale's.
        world.party.money = (world.party.money - cost).max(0);
        let _ = world.party.inventory.add(item_id, 1);
        true
    }

    /// Party-row commit: the buy **equips directly** - the piece never
    /// enters the bag - and the previously equipped item in the record byte
    /// the disc category names for that character returns to the bag
    /// (`FUN_801DB380` at `0x801db6a4`), then the gold debit runs and the
    /// ability bits rebuild (`FUN_80042558` - engine side
    /// `World::refresh_party_ability_bits`).
    ///
    /// The destination is a record `+0x196` byte resolved by
    /// [`legaia_engine_menus::equip_session::record_byte_for_category`], the
    /// rule the Equip screen lands on too - body armour on byte `0`, the
    /// weapon on the character's own weapon byte.
    ///
    /// `false` when the item has no disc equip record, the purse is short,
    /// or the party index is out of range - nothing changed in each case.
    fn apply_recipient_equip_buy(
        &self,
        world: &mut World,
        party_index: u8,
        item_id: u8,
        cost: i32,
    ) -> bool {
        let Some(entry) = self.equip_info.as_ref().and_then(|i| i.entry(item_id)) else {
            return false;
        };
        if world.party.money < cost {
            return false;
        }
        // The picker's row is a party-list position; the record it equips
        // is that entry's character (`0x80084597 + row`, then
        // `char * 0x414` at `0x801DB678`).
        let Some(&ch) = world.present_party_list().get(party_index as usize) else {
            return false;
        };
        let idx = legaia_engine_menus::equip_session::record_byte_for_category(entry.category, ch);
        let Some(record) = world.party.roster.members.get_mut(usize::from(ch)) else {
            return false;
        };
        let mut equip = record.equipment();
        let displaced = equip.slots[idx];
        equip.slots[idx] = item_id;
        record.set_equipment(equip);
        if displaced != 0 {
            let _ = world.party.inventory.add(displaced, 1);
        }
        // The buy only subtracts (`FUN_801DB380`, `FUN_801DB7F4`): the
        // 9,999,999 clamp is the sale's.
        world.party.money = (world.party.money - cost).max(0);
        world.refresh_party_ability_bits();
        true
    }
}
