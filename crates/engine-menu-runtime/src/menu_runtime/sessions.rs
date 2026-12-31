//! Opening the menu's sessions (field overlay, shop, prize exchange) and the
//! open / suspend / cover state queries hosts read.

use super::*;
use legaia_engine_menus::menu_slide_lock::MenuScreen;

impl MenuRuntime {
    /// Take the UI cue the last [`Self::tick`] raised (a shop blip), if any.
    /// Both hosts key it through their SFX channel right after the tick -
    /// the shop's cues are the engine's decision, the voice is the host's.
    pub fn take_ui_cue(&mut self) -> Option<u8> {
        self.ui_cue.take()
    }

    /// Open whichever menu-overlay screen the field VM requested this tick -
    /// an op-`0x49` sub-0 gold shop (`World::take_pending_field_shop`) or the
    /// sub-7 casino prize counter (`World::take_pending_prize_exchange`) -
    /// and answer whether one opened.
    ///
    /// The tick that opens a screen steps it on **no** edge
    /// ([`Self::session_edge`]): the press that tick carried already went to
    /// the field - typically the Cross that closed the merchant's line and
    /// ran the script into op `0x49` - and handing it to the screen too
    /// commits the picker's first row on the same press. Retail's screen
    /// comes up on a later frame, once the menu overlay has swapped in. Both
    /// play hosts drain the requests through this and step the opening tick
    /// through [`Self::session_edge`]; each used to spell the drain itself.
    pub fn open_field_overlay_requests(&mut self, world: &mut World) -> bool {
        let mut opened = false;
        if let Some(shop) = world.take_pending_field_shop() {
            self.open_shop_menu(shop);
            opened = true;
        }
        if let Some(exchange) = world.take_pending_prize_exchange() {
            self.open_prize_exchange(exchange);
            opened = true;
        }
        // The screen's list opens on a clean repeat count, whatever was held
        // coming in (`FUN_80030628` zeroes the chord, `sw zero,0x854(gp)`).
        // This is the one reset: a closed runtime's per-tick step resets
        // nothing, so a list another owner drives (a battle item or spell
        // window, a field picker) keeps its auto-repeat, and a host that
        // steps the closed runtime every tick (the window) counts the same
        // vsyncs as one that skips it (the page).
        if opened {
            world.input.reset_menu_repeat();
        }
        opened
    }

    /// The field-overlay poll both play hosts run once per sim tick: open
    /// whichever screen the field VM requested
    /// ([`Self::open_field_overlay_requests`]) and take that screen's first
    /// step, on no edge ([`Self::session_edge`]).
    ///
    /// `None` when nothing opened. `Some(cue)` on the tick a screen opened,
    /// carrying the blip its first step raised for the host to key.
    ///
    /// The first step belongs to the opening tick rather than to the next
    /// one: the shop's field fade and window slides are tick-counted from it,
    /// so a host that deferred it ran them a tick behind the other. A host
    /// that also steps open sessions every tick ([`Self::step_field_session`])
    /// skips that step on a tick this returned `Some`.
    pub fn poll_field_overlay(&mut self, world: &mut World) -> Option<Option<u8>> {
        self.drop_abandoned_screen(world);
        if !self.open_field_overlay_requests(world) {
            return None;
        }
        // The opening tick is the frame of the press that ran the talk into
        // op `0x49`: the box that press left is still drawn on it, so this
        // step skips the expiry `step_field_session` makes.
        Some(self.step_open_session(world, Self::session_edge(true, 0)))
    }

    /// Take the shop or prize counter down when the scene it was opened in
    /// is gone ([`World::abandon_scene_screens`]): no closing slide, no
    /// curtain over the new scene, and no script to resume.
    fn drop_abandoned_screen(&mut self, world: &mut World) {
        if !std::mem::take(&mut world.shops.screen_abandoned) {
            return;
        }
        self.shop_session = None;
        self.trade_session = None;
        self.recipient_session = None;
        self.quantity_session = None;
        self.prize_session = None;
        self.prize_closing = None;
        self.point_card_toast = None;
        self.stay_cursor = None;
        self.reset_shop_frames();
        self.shop_wipe.reset();
        self.shop_wipe_waits = false;
        self.shop_dispatch_in = 0;
        self.shop_reload_left = 0;
        self.shop_close_resumed = false;
        self.ctx.state = MenuState::Closed.as_byte();
        self.ctx.cursor = 0;
    }

    /// The pad edge a session step takes this tick: none on the tick a
    /// screen opened ([`Self::open_field_overlay_requests`]), else the
    /// tick's own.
    pub const fn session_edge(opened_this_tick: bool, pressed_edge: u16) -> u16 {
        if opened_this_tick { 0 } else { pressed_edge }
    }

    /// One sim tick of an open field session (shop, prize exchange) on
    /// that tick's pad **edges**, then the unpark of whatever
    /// field script a closed session left suspended - the whole per-tick
    /// step both play hosts run, so neither can tick the screen on a
    /// different clock or release the merchant op on a different test.
    ///
    /// Returns the screen's blip for the host to key.
    ///
    /// Call once per sim tick while [`Self::is_open`] holds, and on the tick
    /// a session closes: the shop's curtain ([`Self::shop_curtain`]) and
    /// window slides are tick-counted, so a host that stepped this once per
    /// display frame ran them at its monitor's rate rather than retail's.
    /// The edge goes to the first tick of a frame only; catch-up ticks pass
    /// `0`.
    pub fn step_field_session(&mut self, world: &mut World, edge: u16) -> Option<u8> {
        self.drop_abandoned_screen(world);
        // The field does not run under the session, so no pager call clears
        // the box the talk's last press drew for its own frame only: retire
        // it here, or it stays over the whole screen.
        if self.suspends_field() {
            world.drop_press_frame_held_boxes();
        }
        self.step_open_session(world, edge)
    }

    /// [`Self::step_field_session`] without the held-box expiry: the
    /// opening tick's step ([`Self::poll_field_overlay`]).
    fn step_open_session(&mut self, world: &mut World, edge: u16) -> Option<u8> {
        let mut cue = None;
        // The window-slide input lock over the screens with a retail window
        // program (the prize counter): nothing reaches the screen while a
        // window slides (`_DAT_8007BB80`).
        let open = self.session_slide_gate(world);
        if self.is_open() {
            // The window kernel's cursor auto-repeat (`gp+0x86C`), and in
            // the retail-faithful mode the pad pipeline's latency
            // (`World::screen_edge`).
            // A list window's kernel steps inside the draw, on the frame's own
            // edge.
            let list = self.shop_kernel_list();
            let edge = world.screen_edge_with(edge, !list, 0);
            let mut edge = if open { edge } else { 0 };
            let mut early = None;
            if self.shop_session.is_some()
                && !world.toggles.immediate_pad
                && !world.input.screen_immediate()
            {
                (edge, early) = self.shop_retail_edge(world, edge);
            }
            self.tick(world, menu_input_from_pad_edges(edge));
            cue = early.or(self.take_ui_cue());
        }
        // A field-VM-armed shop the player has now closed: the suspended
        // op-`0x49` resumes (Armed -> Done) and the field VM advances past
        // the merchant op next tick. Keyed on the whole runtime being
        // closed, not on the shop session alone: the buy list's sub-screens
        // (quantity, recipient picker, Point Card toast) outlive a cleared
        // `shop_session` for a beat, and the merchant must not resume under
        // them.
        if world.shops.shop_open && !self.is_open() {
            world.finish_field_shop();
        }
        // Safety net for the prize exchange (its own Exit already calls
        // `finish_prize_exchange` through the tick): if the screen closed by
        // any other path, unpark the counter script rather than wedge it.
        if world.shops.prize_exchange_open && !self.is_open() {
            world.finish_prize_exchange();
        }
        cue
    }

    /// The retail sub-screen the session screens stand on, for the slide
    /// lock: the casino prize counter (`0x20`, its Yes / No window a step of
    /// its own). The shop's screens keep their own slide model
    /// (`shop::ShopSlides`) and are not keyed here.
    pub fn session_screen(&self) -> Option<MenuScreen> {
        self.prize_session.as_ref().map(|p| {
            if p.confirming() {
                MenuScreen::step(0x20, 1)
            } else {
                MenuScreen::at(0x20)
            }
        })
    }

    /// One frame of the session screens' window-slide lock
    /// ([`legaia_engine_menus::menu_slide_lock`]); whether the pad reaches the
    /// screen this frame.
    ///
    /// REF: FUN_801DC1CC (`0x801DC334` / `0x801DC438`, the latch reads)
    fn session_slide_gate(&self, world: &mut World) -> bool {
        let screen = self.session_screen();
        let delta = legaia_engine_menus::menu_slide_lock::MENU_FRAME_DELTA;
        let m = &mut world.menu;
        m.session_slide_lock
            .frame(&mut m.widgets, m.widget_scripts.as_ref(), screen, delta)
    }

    /// Install the disc-pinned equip restrictions the retail buy dispatch
    /// reads ([`legaia_engine_menus::equipment::DiscEquipInfo`], built from the static
    /// `SCUS_942.54` equipment stat-bonus table).
    pub fn install_equip_info(&mut self, info: DiscEquipInfo) {
        self.equip_info = Some(info);
        self.equip_info_gen = None;
        self.equip_info_reseated = false;
    }

    /// Follow a run's gear redeal ([`World::run_tables_equip_redealt`]): the
    /// installed restrictions are reseated on the world's table while the
    /// redeal is in, and once more when it goes. A retail run leaves what the
    /// host installed alone.
    pub(super) fn sync_equip_info(&mut self, world: &World) {
        let generation = world.tables.equip_stats_gen;
        if self.equip_info_gen == Some(generation) {
            return;
        }
        self.equip_info_gen = Some(generation);
        let redealt = world.run_tables_equip_redealt();
        if !(redealt || self.equip_info_reseated) {
            return;
        }
        if let (Some(info), Some(table)) =
            (self.equip_info.as_mut(), world.tables.equip_stats.as_ref())
        {
            info.reseat(table);
            self.equip_info_reseated = redealt;
        }
    }

    /// Install a shop session and prepare for `ShopBuy` entry. Engines call
    /// this when the field VM triggers a shop transition.
    pub fn open_shop(&mut self, session: ShopSession) {
        self.shop_session = Some(session);
        self.reset_shop_frames();
        self.shop_buy_row = 0;
        self.shop_root_row = 0;
        // A direct open (tooling / tests) skips the curtain and the load
        // hold; the merchant path (`open_shop_menu`) runs them.
        self.shop_wipe.reset();
        self.shop_dispatch_in = 0;
    }

    /// Open a shop into its **top-level Buy / Sell / Trade picker**
    /// ([`MenuState::ShopMenu`]) - the field-VM op-`0x49` merchant trigger path.
    /// The Trade row appears only when the disc enabled seru trading; selecting
    /// it opens this vendor's [`legaia_engine_battle::seru_trade::SeruTradeSession`].
    pub fn open_shop_menu(&mut self, session: ShopSession) {
        self.shop_session = Some(session);
        self.reset_shop_frames();
        self.shop_buy_row = 0;
        self.shop_root_row = 0;
        self.shop_wipe.open();
        self.shop_wipe_waits = true;
        self.shop_dispatch_in = SHOP_DISPATCH_PASSES;
        self.shop_close_resumed = false;
        self.trade_session = None;
        self.recipient_session = None;
        self.ctx.state = MenuState::ShopMenu.as_byte();
        self.ctx.cursor = 0;
    }

    /// Open a shop directly into its **buy list** - the field-VM op-`0x49`
    /// merchant trigger path (distinct from the pause-menu [`Self::open`]).
    /// Installs the session and enters `ShopBuy` at the top of the list, so a
    /// host that drained [`legaia_engine_core::world::World::take_pending_field_shop`] can
    /// hand the player straight into the store.
    pub fn open_shop_buy(&mut self, session: ShopSession) {
        self.shop_session = Some(session);
        self.reset_shop_frames();
        self.shop_buy_row = 0;
        self.shop_root_row = 0;
        // A direct open (tooling / tests) skips the curtain and the load
        // hold; the merchant path (`open_shop_menu`) runs them.
        self.shop_wipe.reset();
        self.shop_dispatch_in = 0;
        self.ctx.state = MenuState::ShopBuy.as_byte();
        self.ctx.cursor = 0;
    }

    /// Open the menu (entry-point - typically called when the field VM
    /// requests menu via op `0x4C` sub-1).
    pub fn open(&mut self) {
        open(&mut self.ctx);
    }

    /// `true` while the menu is active (ctx state != Closed), or while a
    /// prize-exchange session owns the pad (it runs outside the
    /// [`MenuState`] graph, so `ctx.state` stays `Closed` under it).
    pub fn is_open(&self) -> bool {
        self.ctx.state != MenuState::Closed.as_byte() || self.prize_session.is_some()
    }

    /// `true` while the open screen is one retail runs as a **menu-overlay
    /// session**, under which the field does not advance at all.
    ///
    /// A gold shop and the casino prize exchange are both menu-overlay
    /// sessions: their UI and tables live in the menu overlay (PROT 0899),
    /// which shares slot A with the field overlay (PROT 0897) and replaces it
    /// while it runs. A save state taken inside the ticket-counter prize shop
    /// holds game mode `0x17` with 0899's clean prefix resident and the field
    /// overlay swapped out (`scripts/scenarios.toml` `casino_prize_shop`), so
    /// no field code - locomotion, NPC motion, the field VM - can run under
    /// the screen. An inn stay is not one of these: retail's inn is an
    /// ordinary field-VM dialogue, so the field keeps its tick under it.
    ///
    /// Hosts skip the world tick while this holds. The browser page always
    /// froze the field under a shop; the native window used to tick it with a
    /// neutral pad, so NPCs kept walking and scene programs kept running
    /// behind the buy list.
    pub fn suspends_field(&self) -> bool {
        self.is_open() && !self.field_resumed_under_close() && !self.field_runs_under_open()
    }

    /// `true` once the field is back behind a closed shop while the menu still
    /// stands on its closing beats: retail is in mode `3`, and the field ticks
    /// and draws under its lifting curtain
    /// ([`legaia_engine_core::world::World::start_menu_return_lift`]).
    pub fn field_resumed_under_close(&self) -> bool {
        self.shop_close_resumed
            && matches!(
                MenuState::from_byte(self.ctx.state),
                Some(MenuState::Closing | MenuState::Deactivate)
            )
    }

    /// `true` while the opening curtain is closing over a field that still
    /// runs: retail's session raises the wipe from the field's own actor
    /// lists, and the field stops when the mode word moves to `CARD INIT`,
    /// a frame after the pass that spawns the menu.
    pub(super) fn field_runs_under_open(&self) -> bool {
        use legaia_engine_system::pause_wipe::PauseWipe;
        match self.shop_wipe {
            PauseWipe::Picking { .. } | PauseWipe::Spawning { .. } => true,
            PauseWipe::Opening { .. } => !self.shop_wipe.menu_spawned(),
            _ => false,
        }
    }

    /// `true` while the screen behind the menu is **black** rather than the
    /// field: the same menu-overlay sessions as [`Self::suspends_field`],
    /// once their curtain has shut. With the field overlay swapped out
    /// nothing draws the scene. Hosts skip the 3D pass and clear black while
    /// this holds.
    pub fn covers_field(&self) -> bool {
        self.suspends_field() && self.shop_curtain().is_none()
    }

    /// The level of the curtain a shop or the prize counter is closing over
    /// the field as it opens, `None` once the screen is up (or with none up).
    /// Hosts draw it with the pause menu's wipe
    /// (`legaia_render_kernels::wipe_curtain`), as retail does: both open
    /// through the one session, `FUN_801ED308`. Through the menu overlay's
    /// load it stands on the last field frame, then shut.
    ///
    /// Filmed at Retock's Items Shop: the merchant's box gone on vsync `383`,
    /// mode `0x16` on `399`, `0x17` on `411` and the shop's first pass on
    /// `457`.
    pub fn shop_curtain(&self) -> Option<u8> {
        if self.shop_session.is_none() && self.prize_session.is_none() {
            return None;
        }
        // Shut until the overlay's first dispatch opens the windows.
        self.shop_wipe.curtain_level().or_else(|| {
            (self.shop_dispatch_in > 0)
                .then_some(legaia_engine_system::pause_wipe::PAUSE_WIPE_FULL as u8)
        })
    }

    /// Harness seat: end the menu overlay's load where a recording's ends
    /// ([`PauseWipe::seat_load`](legaia_engine_system::pause_wipe::PauseWipe::seat_load)).
    pub fn seat_menu_load(&mut self, ends: bool) {
        self.shop_wipe.seat_load(ends);
    }

    /// Open the casino prize-exchange screen (field-VM op-`0x49` sub-op 7) -
    /// the counterpart of [`Self::open_shop_menu`] for the session drained
    /// from `World::take_pending_prize_exchange`.
    pub fn open_prize_exchange(
        &mut self,
        session: legaia_engine_minigames::prize_exchange::PrizeExchangeSession,
    ) {
        self.prize_session = Some(session);
        self.prize_closing = None;
        self.reset_shop_frames();
        self.shop_wipe.open();
        self.shop_wipe_waits = true;
        self.shop_dispatch_in = SHOP_DISPATCH_PASSES;
        self.shop_close_resumed = false;
    }

    /// Raw state byte of the underlying [`MenuCtx`].
    pub fn ctx_state(&self) -> u8 {
        self.ctx.state
    }

    /// Cursor position within the current screen.
    pub fn cursor(&self) -> u8 {
        self.ctx.cursor
    }

    /// The seru-trade offer currently being confirmed at `ShopTradeConfirm`
    /// (the one picked in `ShopTrade`), for the host to label the prompt.
    pub fn pending_trade_offer(&self) -> Option<legaia_game_tables::seru_trade::OwnerTrade> {
        self.trade_session
            .as_ref()
            .and_then(|t| t.offers.get(self.trade_pending_offer).copied())
    }
}
