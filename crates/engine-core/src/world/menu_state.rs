//! Pause-menu runtime state: disc-parsed text / widget tables and the pending warp / escape requests.
//!
//! One subsystem's state, held as a unit on the composite [`World`].
//! Fields keep their retail provenance notes.

/// Pause-menu runtime state: disc-parsed text / widget tables and the pending warp / escape requests.
#[derive(Debug)]
pub struct MenuState {
    /// Disc-derived pause-menu text (item names + descriptions, spell
    /// names / descriptions, accessory passive lines). `None` on a
    /// PROT.DAT-only load; install via [`crate::world::World::install_menu_text`] when
    /// the executable is reachable. The Items / Magic pause screens read
    /// it through `legaia_engine_world_views::pause_screens`.
    pub text: Option<legaia_engine_menus::pause_screens::MenuTextTables>,
    /// The Items screen's Arrange sort ranks, parsed from the menu
    /// overlay (PROT 0899 VA `0x801E4A88`,
    /// [`legaia_engine_menus::menu_arrange::parse_arrange_rank_table`]). `None` on a
    /// load without the overlay - Arrange then falls back to id order.
    pub arrange_rank: Option<legaia_engine_menus::menu_arrange::ArrangeRankTable>,
    /// Labels for the two entry-context screens the pause menu opens under
    /// kind [`legaia_engine_menus::pause_screens::ROOT_MENU_CONTEXT_LOCKED`] - the notice
    /// panel's lines (window `6`) and the ready check's headings (window
    /// `5`), read out of the same PROT 0899 image
    /// ([`legaia_engine_menus::pause_screens::ContextLockedLabels`]). Empty on a load
    /// without the overlay, and an empty set is what keeps the panels from
    /// drawing invented text.
    pub context_labels: legaia_engine_menus::pause_screens::ContextLockedLabels,
    /// The Door of Light / Incense confirm windows' prompt lines (windows
    /// `10` / `12`), read out of the same PROT 0899 image
    /// ([`legaia_engine_menus::pause_screens::UseRoutePrompts`]). Empty on a
    /// load without the overlay.
    pub use_route_prompts: legaia_engine_menus::pause_screens::UseRoutePrompts,
    /// The Throw Out confirm's labels (window 9), out of the same image
    /// ([`legaia_engine_menus::pause_screens::ThrowConfirmLabels`]).
    pub throw_confirm_labels: legaia_engine_menus::pause_screens::ThrowConfirmLabels,
    /// The save and load screens' lines, out of the same image; the USA
    /// disc's wording without it.
    pub save_text: legaia_game_tables::save_text::SaveScreenText,
    /// Window 7's raw sentence (the spell level-up notice), out of the same
    /// image at
    /// [`legaia_engine_menus::pause_screens::SPELL_LEVEL_NOTICE_TEMPLATE_VA`].
    pub spell_level_template: Option<Vec<u8>>,
    /// The shop windows' labels (picker rows, compare notes, quantity
    /// prompts, recipient rows, sell detail, Point Card toast), read out of
    /// the same PROT 0899 image ([`legaia_engine_menus::shop::ShopLabels`]).
    /// Empty on a load without the overlay: the shop then draws no label
    /// text rather than invented text.
    pub shop_labels: legaia_engine_menus::shop::ShopLabels,
    /// Window-widget bytecode programs resolved from the menu-overlay
    /// image (PROT 0899) by [`crate::world::World::install_menu_overlay_tables`] -
    /// the disc source the window-script VM (`legaia_engine_vm::run`,
    /// retail `FUN_801D6628`) interprets. `None` on a load without the
    /// overlay; the shop then opens without window choreography.
    pub widget_scripts: Option<legaia_engine_menus::menu_widget::MenuWidgetScripts>,
    /// The menu overlay's weapon **category / favour** table (PROT 0899 VA
    /// `0x801E4B88`, [`legaia_engine_menus::menu_item_category::parse_category_table`]) -
    /// the data `FUN_801DD0C0` walks and the Best-Equipment chooser scores
    /// its weapon candidates against. Empty on a load without the overlay,
    /// which is exactly the retail routine's empty-table arm (score 0 for
    /// every weapon, so the pick falls back to raw ATK).
    /// Installed by [`crate::world::World::install_menu_overlay_tables`].
    pub item_category: Vec<legaia_engine_menus::menu_item_category::CategoryEntry>,
    /// The quick-travel landmark tables out of `SCUS_942.54`
    /// (`DAT_80073A98` placement records + `DAT_80073B18` names,
    /// [`legaia_game_tables::worldmap_menu`]). Installed by
    /// [`crate::world::World::install_menu_text`]; `None` on a PROT.DAT-only load, and
    /// the pause menu's Door of Wind list is then empty rather than
    /// invented. Also the world-map landmark menu's source.
    pub worldmap_menu: Option<legaia_game_tables::worldmap_menu::WorldmapMenu>,
    /// Destination staged by a committed **Door of Wind** pause-menu use -
    /// retail's `0x80084624` / `0x80084628` / `0x8008462C` triple written
    /// by `FUN_801D8B90` phase 3 right before it hands the outer menu SM
    /// exit code [`legaia_engine_menus::pause_screens::MENU_EXIT_CODE_WORLD_MAP_WARP`].
    /// `None` until a warp commits; the world tick's
    /// [`crate::world::World::drain_staged_menu_warp`] resolves it through
    /// [`crate::world::DiscTables::scene_toc_names`] into the named scene transition the scene
    /// host consumes.
    pub pending_warp: Option<legaia_engine_menus::pause_screens::StagedWarp>,
    /// Set by a committed **Door of Light** pause-menu use - retail's
    /// `_DAT_8007B43C = 4` dungeon-escape handoff (`FUN_801D8A58`). `None`
    /// until an escape commits.
    pub pending_escape: bool,
    /// The pause-menu session's post-menu half while a Door item's travel art
    /// runs ([`crate::world::World::tick_pause_session`]). `None` otherwise.
    pub pause_session: Option<crate::world::pause_session::PauseSession>,
    /// The window list those programs drive
    /// ([`legaia_engine_menus::menu_widget::MenuWidgetState`], the `vm::Host` impl).
    /// Run against it via [`crate::world::World::run_shop_widget_open`] /
    /// [`crate::world::World::run_shop_widget_sell_away`].
    pub widgets: legaia_engine_menus::menu_widget::MenuWidgetState,
    /// The pause menu's window-slide input lock over [`Self::widgets`]
    /// ([`legaia_engine_menus::menu_slide_lock`]); stepped once per menu frame
    /// by `legaia_engine_menu_runtime::field_menu_dispatch::pause_slide_gate`.
    pub pause_slide_lock: legaia_engine_menus::menu_slide_lock::MenuSlideLock,
    /// The frame state of the list window the pause menu's screen drives
    /// ([`legaia_engine_menus::list_frame`]), stepped with
    /// [`Self::pause_slide_lock`].
    pub pause_list_frame: legaia_engine_menus::list_frame::ListFrame,
    /// The same lock over the field-overlay screens `MenuRuntime` drives
    /// (the casino prize counter), stepped by
    /// `legaia_engine_menu_runtime::menu_runtime::MenuRuntime::step_field_session`.
    pub session_slide_lock: legaia_engine_menus::menu_slide_lock::MenuSlideLock,
    /// The notify window's message template (menu overlay `0x801E4700`,
    /// [`legaia_engine_menus::pause_screens::notify_template_from_menu_overlay`]).
    /// Installed by [`crate::world::World::install_menu_overlay_tables`];
    /// `None` without the overlay, and no art-learned notice is composed then.
    pub notify_template: Option<Vec<u8>>,
    /// A pause-menu item use taught an art: the window-8 notice waiting for
    /// a host to park it on its menu runtime
    /// (`legaia_engine_menu_runtime::field_menu_dispatch::apply_inventory_outcome` fills it).
    pub pending_art_notice: Option<legaia_engine_menus::pause_screens::ArtLearnedNotice>,
    /// The spell-level notice a cast raised while the Magic screen stayed up;
    /// the session's finish path hands it to the host.
    pub pending_spell_notice: Option<legaia_engine_battle::magic_xp::SpellLevelNotice>,
    /// The window-7 / window-8 notice of an apply screen is up: the screen
    /// stands on `menu_slide_lock::STEP_NOTICE`, whose programs slide the
    /// window in and out. Raised and lowered by the menu runtime
    /// (`MenuRuntime::arm_raised_notices`, `dismiss_menu_notice`).
    pub apply_notice: bool,
    /// The scene mode the pause menu suspended, while its wipe still draws
    /// that scene: from a pressed open until the menu spawns
    /// ([`crate::world::World::draw_mode`]). Set by the session's menu
    /// press, cleared at the spawn and the close.
    pub suspended_mode: Option<legaia_engine_mode::mode::SceneMode>,
    /// The scene mode whose last frame stands under the curtain while the
    /// spawned menu's overlay loads (retail-faithful mode's
    /// `PauseWipe::Loading` hold): the field is stopped and retail shows its
    /// last frame, drawn by the field's own rules, though the mode word is
    /// already `CARD INIT`. Set and cleared by the session's wipe step
    /// ([`crate::world::World::draw_mode`]).
    pub held_frame_mode: Option<legaia_engine_mode::mode::SceneMode>,
    /// The pause menu's shared party cursor, retail's `DAT_801E46C4 & 0xFFF`:
    /// a position in the present-party list. The menu driver zeroes it when
    /// the menu opens (`FUN_801DC6B4` state 0, `sw zero` at `0x801DC8FC`) and
    /// nothing between screens resets it: the Status screen's step 0 keeps it
    /// (`0x801DA2DC..0x801DA338` stores it back masked) and the Equip
    /// character picker only masks it (`FUN_801D98F0`), so either screen
    /// reopens on the member the last one left the cursor on. The Status
    /// **page** is not kept: the root picker's phase 0 writes `0x1000` over
    /// `DAT_801E46C0` (`0x801D6B6C`) and Status step 0 masks that to page `0`.
    pub party_cursor: u8,
    /// The pause screens' pointing-hand state: kind `0` of the cursor
    /// primitive `FUN_8002B994`, which every hand in the menu overlay calls
    /// (`clear a0` ahead of each `jal 0x8002B994` in PROT 0899), and the play
    /// clock it was last stepped at. See [`crate::world::World::pause_hand_bob`].
    pub pause_hands: std::cell::RefCell<PauseHands>,
}

/// Kind `0` of the cursor primitive as the pause screens drive it.
#[derive(Debug, Clone, Default)]
pub struct PauseHands {
    pub sprites: legaia_engine_dialog::cursor_sprite::CursorSprites,
    /// The play clock's vsync count at the last step, `None` before one.
    pub stepped_at: Option<u32>,
    /// Timers per kind to take on the next step
    /// (`World::seat_pause_cursor_timers`).
    pub seat: Option<[i32; 4]>,
    /// The last step's calls, which the frame that requests another screen
    /// makes again ([`World::pause_cursor_carried`]).
    ///
    /// [`World::pause_cursor_carried`]: crate::world::World::pause_cursor_carried
    pub calls: Vec<(usize, legaia_engine_dialog::cursor_sprite::HandCall)>,
    /// The vsync count at the page mark's last step ([`World::pause_page_mark`]).
    ///
    /// [`World::pause_page_mark`]: crate::world::World::pause_page_mark
    pub mark_stepped_at: Option<u32>,
}

impl MenuState {
    pub fn new() -> Self {
        Self {
            text: None,
            arrange_rank: None,
            context_labels: Default::default(),
            use_route_prompts: Default::default(),
            throw_confirm_labels: Default::default(),
            save_text: Default::default(),
            spell_level_template: None,
            shop_labels: Default::default(),
            widget_scripts: None,
            item_category: Vec::new(),
            worldmap_menu: None,
            pending_warp: None,
            pending_escape: false,
            pause_session: None,
            widgets: Default::default(),
            pause_slide_lock: Default::default(),
            pause_list_frame: Default::default(),
            session_slide_lock: Default::default(),
            notify_template: None,
            pending_art_notice: None,
            pending_spell_notice: None,
            apply_notice: false,
            suspended_mode: None,
            held_frame_mode: None,
            party_cursor: 0,
            pause_hands: Default::default(),
        }
    }

    /// The display label for item `id`: its SCUS table name, or - on a
    /// load without the executable - the raw id in hex (`Item 2A`), the
    /// form the engine's own pause-screen builders already print.
    ///
    /// The shop's list and panes print this on both hosts. The fallback used
    /// to be spelled per call site and had drifted (`item 42` in the native
    /// shop, `Item 2A` on the page and in the native bag), so one nameless id
    /// read differently in the shop than in the bag, and on the native window
    /// than on the page.
    pub fn item_label(&self, id: u8) -> String {
        self.text
            .as_ref()
            .and_then(|t| t.item_name(id))
            .map(str::to_string)
            .unwrap_or_else(|| format!("Item {id:02X}"))
    }
}

impl Default for MenuState {
    fn default() -> Self {
        Self::new()
    }
}
