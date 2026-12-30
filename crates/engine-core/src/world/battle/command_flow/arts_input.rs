//! The Arts menu and command-string input: the menu tick, the input views, the
//! Spirit gauge view and the input open / tick.

use super::*;

impl World {
    /// Drive the open battle Arts submenu one frame from [`World::input`].
    ///
    /// Edge-triggered pad → one [`legaia_engine_battle::battle_arts::BattleArtsInput`] per
    /// frame. A confirmed row commits its direction string
    /// ([`Self::run_battle_art`]); the queue is built and the attack band
    /// armed at the caster's dispatch. Backing out reopens the command menu.
    pub(in crate::world) fn tick_battle_arts_menu(&mut self) {
        use legaia_engine_battle::battle_arts::{ArtsResolution, BattleArtsInput};
        use legaia_engine_system::input::PadButton;

        let Some(mut menu) = self.battle.arts_menu.take() else {
            return;
        };

        // Same validator-backed target rows as the command menu.
        let (party, monsters) = self.battle_target_rows();

        let ev = BattleArtsInput {
            up: self.input.just_pressed(PadButton::Up),
            down: self.input.just_pressed(PadButton::Down),
            left: self.input.just_pressed(PadButton::Left),
            right: self.input.just_pressed(PadButton::Right),
            cross: self.input.confirm_pressed(),
            circle: self.input.cancel_pressed(),
        };
        menu.input(ev, party, monsters);

        match menu.resolved() {
            Some(ArtsResolution::Confirmed {
                art_index,
                target_row,
                target_slot,
            }) => {
                let caster = menu.actor;
                // A saved-chain row is its directional string: the same
                // arrows the command input would have produced, run through
                // the same queue-builder.
                let sequence = menu
                    .arts
                    .get(art_index as usize)
                    .map(|a| a.sequence.clone())
                    .unwrap_or_default();
                self.run_battle_art(caster, &sequence, target_row, target_slot);
            }
            Some(ArtsResolution::Aborted) => {
                let actor = self.battle_ctx.active_actor;
                self.open_battle_command(actor);
            }
            None => {
                self.battle.arts_menu = Some(menu);
            }
        }
    }

    /// Renderer-agnostic view of the open Arts command input, or `None`
    /// when no session is up. Both hosts build the pinned chrome from
    /// this and nothing else.
    ///
    /// A Muscle Dome leg runs the same entry screen (its command flow embeds
    /// the battle's entry session, `muscle_dome::DomeMenu`), so during one
    /// this is the dome fighter's entry - one view, one chrome, both kinds of
    /// fight.
    pub fn arts_input_view(
        &self,
    ) -> Option<legaia_engine_battle::arts_command_input::ArtsInputView<'_>> {
        if self.mode == legaia_engine_mode::mode::SceneMode::MuscleDome {
            return self.minigames.muscle_dome.as_ref()?.arts_input_view();
        }
        let s = self.battle.arts_input.as_ref()?;
        Some(self.arts_session_view(s))
    }

    /// The entry an abort closed while its chips and AP bar leave, as the
    /// same view the open entry draws from: the chips on their exit
    /// (`chip_exit`, on the step's own clock), the AP plate not drawn (step
    /// `0xA` and `0x2F` snap it, `52/3`, and the surface coming in carries
    /// its own), the D-pad and the Rot stamps gone with the entry. `None`
    /// once the step's records have landed.
    ///
    /// REF: FUN_801D388C (steps `0xA` / `0x2F`)
    pub fn arts_input_closing_view(
        &self,
    ) -> Option<legaia_engine_battle::arts_command_input::ArtsInputView<'_>> {
        use legaia_engine_battle::arts_command_input::{
            AP_PLATE_SEAT_A_X, AP_PLATE_SEAT_B_X, ArtsInputScreen,
        };
        if self.mode != legaia_engine_mode::mode::SceneMode::Battle
            || self.battle.arts_input.is_some()
        {
            return None;
        }
        let s = self.battle.arts_input_closing.as_ref()?;
        let elapsed = match self.battle.surface_glide() {
            Some((0x0A | 0x2F, elapsed, _)) => elapsed,
            Some(_) => return None,
            // The abort's own frame, ahead of the surface that records the
            // flow edge: the records stand where they rose.
            None if self.battle.flow
                == legaia_engine_battle_menus::battle_flow::BattleFlowState::ArtsCommandEntry =>
            {
                0
            }
            None => return None,
        };
        let mut view = self.arts_session_view(s);
        view.phase = ArtsInputScreen::Review;
        view.chip_slide = None;
        view.chip_exit = Some(elapsed);
        view.plate_dx = AP_PLATE_SEAT_A_X - AP_PLATE_SEAT_B_X;
        view.pennant_glides = &[];
        view.pennant_retreat = None;
        Some(view)
    }

    fn arts_session_view<'a>(
        &'a self,
        s: &'a legaia_engine_battle::arts_command_input::ArtsCommandInputSession,
    ) -> legaia_engine_battle::arts_command_input::ArtsInputView<'a> {
        legaia_engine_battle::arts_command_input::ArtsInputView {
            buffer: &s.buffer,
            spent: &s.spent,
            pennants: s.bar_commands(),
            pennant_spent: s.bar_spent(),
            pool: s.pool,
            pool_max: s.pool_max,
            costs: s.costs,
            chip_icons: {
                let roster = self.party_roster_slot(s.actor as usize);
                let equip = self.member_look_equipment(roster);
                legaia_engine_battle::arts_command_input::retail_chip_icons(
                    roster as u8 + 1,
                    &equip,
                )
            },
            // The right-hand plate reads the caster's **Spirit** gauge and
            // never moves during entry - the entry budget's visible form is
            // the bar. Without a live Spirit value the pool stands in.
            plate_value: self.spirit_gauge(s.actor).min(100) as u8,
            list_page: s.list_page,
            list_pages: s.list_pages,
            list_slide: s.list_slide,
            phase: (&s.phase).into(),
            status: self.raw_status_word(s.actor),
            pennant_glides: &s.pennant_glides,
            pennant_retreat: s.pennant_retreat.as_ref(),
            chip_slide: s.chip_slide,
            chip_exit: s.chip_exit,
            plate_dx: s.plate_dx(),
        }
    }

    /// The **Spirit turn's** AP bar + AP plate, as the same view the
    /// arts-entry chrome draws from, or `None` outside a party member's
    /// Spirit action.
    ///
    /// Retail's Spirit dispatch arm raises the arts screen's own two gauge
    /// elements - placement records `0x0F` (the AP bar) and `0x52` (the AP
    /// plate) - and the spirit band then grows the bar to the extended gauge
    /// the next turn's entry pool will have, and climbs the plate by the
    /// Spirit the turn earns (`legaia_engine_battle_vm::battle_action`'s spirit
    /// band, [`legaia_engine_battle_vm::battle_action::BattleActionCtx::spirit_bar_width`] /
    /// `spirit_plate_value`). The Done band's tail unloads both. So the view
    /// is up from the band's entry (`0x46`) until the `0x51` fade-down's
    /// once-only UI teardown runs (the retail `0x51` captures of a Spirit turn
    /// still carry both), with no pennants and no chips (the entry-only half), the bar sized by
    /// the live width (`width + 6` is the gauge value the arts bar scales
    /// off) and the plate reading the live ramp.
    ///
    /// Both hosts draw it through the arts-entry chrome builders when no
    /// entry session is open ([`Self::arts_input_view`] takes precedence).
    pub fn spirit_gauge_view(
        &self,
    ) -> Option<legaia_engine_battle::arts_command_input::ArtsInputView<'static>> {
        use legaia_engine_battle::arts_command_input::{ArtsInputScreen, ArtsInputView};
        if self.mode != legaia_engine_mode::mode::SceneMode::Battle
            || self.battle.arts_input.is_some()
        {
            return None;
        }
        use legaia_engine_battle_vm::battle_action::ActionState as S;
        let state = self.battle_ctx.action_state;
        let up = (S::SpiritArtsEntry.as_byte()..=S::DoneCleanup.as_byte()).contains(&state)
            || (state == S::DoneFadeDown.as_byte() && self.battle_ctx.done_ui_torn_down == 0);
        // A gauge-extension item (Fury Boost) raises the same pair as its
        // `0x3E` leaves (`0x801E3F04..0x801E3F10`) and bumps the same teardown
        // latch, which the seed clears. `0x40` zeroes the category on its way
        // out, so the latch is what tells its Done band apart.
        let item_raise = self.battle_ctx.spirit_action_count != 0
            && ((S::SpiritFireDamage.as_byte()..=S::DoneCleanup.as_byte()).contains(&state)
                || state == S::DoneFadeDown.as_byte() && self.battle_ctx.done_ui_torn_down == 0);
        let up = up || item_raise;
        // Past the teardown the pair rides its closing glide
        // (`FUN_801D8DE8(0x0F, 1)` / `(0x52, 1)` at `0x801E61DC..0x801E61E8`)
        // until the next seed's handle-list reset.
        let closing = self
            .battle
            .closing_spirit_gauge()
            .and_then(|c| c.spirit)
            .filter(|_| !up && self.battle.command.is_none());
        if !up && closing.is_none() {
            return None;
        }
        let slot = closing.unwrap_or(self.battle_ctx.active_actor);
        if usize::from(slot) >= usize::from(self.party.party_count.max(1)) {
            return None;
        }
        let actor = self.actors.get(usize::from(slot))?;
        if !item_raise
            && closing.is_none()
            && actor.battle.action_category
                != legaia_engine_battle_vm::battle_action::ActionCategory::Spirit.as_byte()
        {
            return None;
        }
        let width = self.battle_ctx.spirit_bar_width;
        Some(ArtsInputView {
            buffer: &[],
            spent: &[],
            pennants: &[],
            pennant_spent: &[],
            pool: 0,
            pool_max: width
                .saturating_add(legaia_engine_battle_vm::battle_action::SPIRIT_BAR_WIDTH_BIAS)
                .max(0) as u16,
            costs: [legaia_engine_battle::arts_command_input::FAVORED_COST; 4],
            chip_icons: [0x0F, 0x0E, 0x11, 0x10],
            plate_value: self.battle_ctx.spirit_plate_value.clamp(0, 100) as u8,
            list_page: None,
            list_pages: 0,
            list_slide: 0,
            phase: ArtsInputScreen::Review,
            status: 0,
            pennant_glides: &[],
            pennant_retreat: None,
            chip_slide: None,
            chip_exit: None,
            plate_dx: 0,
        })
    }

    /// The Triangle arts list's window while it is on screen: `(actor, row
    /// page, slide)` off the open entry, else off the window an ended entry
    /// left sliding out ([`legaia_engine_battle_loop::battle_state::BattleState::arts_list_window`]).
    /// `None` at slide `0`. On a dome leg it is the dome entry's window
    /// (actor `0`, the player's fighter), and only once the host has named
    /// whose learned list it pages over
    /// (`MuscleDomeSession::set_arts_list_owner`).
    pub fn arts_list_window(&self) -> Option<(u8, u8, u8)> {
        self.arts_list_source()
            .map(|(_, actor, page, slide)| (actor, page, slide))
    }

    /// The help caption the arts-list driver `FUN_801D3444` keeps up after
    /// the entry ended: a closed list's `View Hyper Arts list` stays latched
    /// while the window it left slides out
    /// ([`legaia_engine_battle::arts_command_input::ArtsListWindow::caption`]).
    /// `None` while an entry is open - its caption is the entry view's.
    pub fn arts_list_lingering_caption(
        &self,
    ) -> Option<legaia_engine_battle_vm::arts_list_driver::ArtsListDriverCaption> {
        if self.mode == legaia_engine_mode::mode::SceneMode::MuscleDome {
            return self
                .minigames
                .muscle_dome
                .as_ref()?
                .arts_list_lingering_caption();
        }
        if self.battle.arts_input.is_some() {
            return None;
        }
        self.battle.arts_list_window.and_then(|w| w.caption())
    }

    /// [`Self::arts_list_window`] with the roster slot whose record the rows
    /// read: `(char slot, actor, row page, slide)`.
    fn arts_list_source(&self) -> Option<(usize, u8, u8, u8)> {
        if self.mode == legaia_engine_mode::mode::SceneMode::MuscleDome {
            let dome = self.minigames.muscle_dome.as_ref()?;
            let owner = dome.arts_list_owner()?;
            let (page, slide) = dome.arts_list_window()?;
            return Some((usize::from(owner), 0, page, slide));
        }
        let (actor, page, slide) = match self.battle.arts_input.as_ref() {
            Some(s) => s.list_window().map(|(page, slide)| (s.actor, page, slide)),
            None => self
                .battle
                .arts_list_window
                .map(|w| (w.actor, w.row_page, w.slide)),
        }?;
        Some((
            self.party_roster_slot(usize::from(actor)),
            actor,
            page,
            slide,
        ))
    }

    /// The rows the Triangle arts list's window shows, in row order, or
    /// `None` while the window is off-screen ([`Self::arts_list_window`]) or
    /// the arts-name table is not installed ([`Self::install_menu_text`]).
    ///
    /// The list renderer `FUN_80034358` walks the acting character's learned
    /// ids (record `+0x186..`, count `+0x185`) from the pager's row offset
    /// (`_DAT_8007B458`, five rows a page), and for each scans the arts-name
    /// table for `[character, id]`. An id the table does not carry leaves its
    /// row empty (`None`): the row pitch still advances (`0x8003474C`).
    /// `0xC1 XX` substitutions in a name are spliced with party member
    /// `XX`'s name, as the text kernel's expander `FUN_80036514` does.
    ///
    /// PORT: FUN_80034358 (row model)
    pub fn arts_list_rows(
        &self,
    ) -> Option<Vec<Option<legaia_engine_battle::arts_command_input::ArtsListRow>>> {
        use legaia_engine_battle::arts_command_input::{ARTS_LIST_ROWS_PER_PAGE, ArtsListRow};
        let (char_slot, _, page, _) = self.arts_list_source()?;
        let table = self.menu.text.as_ref()?.arts.as_ref()?;
        let record = self.party.roster.members.get(char_slot)?;
        let skills = record.displayed_skills();
        let count = usize::from(skills.count).min(skills.ids.len());
        let halved = record.ability_bits()[5] & 0x08 != 0;
        let character = self.caster_character(char_slot as u8);
        let first = usize::from(page) * ARTS_LIST_ROWS_PER_PAGE;
        // An expansion pack's known arts list after the record's own.
        let pack = self.expansion_arts_list_rows(character, halved);
        let total = count + pack.len();
        let rows = (first..total.min(first + ARTS_LIST_ROWS_PER_PAGE))
            .map(|i| {
                if i >= count {
                    return pack.get(i - count).cloned();
                }
                let id = skills.ids[i];
                let e = table
                    .iter()
                    .find(|e| e.character == character && e.index == id)?;
                Some(ArtsListRow {
                    name: self.expand_art_name(&e.name_bytes),
                    ap: if halved { e.ap >> 1 } else { e.ap },
                    glyphs: e.glyphs.clone(),
                })
            })
            .collect();
        Some(rows)
    }

    /// An arts-name table record's name bytes with its `0xC1 XX` party-name
    /// splices expanded (the text kernel's expander `FUN_80036514`); the
    /// `0xCF XX` ink escapes stay.
    // REF: FUN_80036514
    pub(crate) fn expand_art_name(&self, raw: &[u8]) -> Vec<u8> {
        let mut name = Vec::with_capacity(raw.len());
        let mut b = raw.iter().copied();
        while let Some(c) = b.next() {
            if c == 0xC1 {
                let who = b.next().unwrap_or(0);
                name.extend_from_slice(&legaia_engine_menus::name_entry::glyph_bytes(
                    self.party_name(usize::from(who)),
                ));
            } else {
                name.push(c);
            }
        }
        name
    }

    /// The name the battle label prints for `character`'s art constant
    /// `action`, off the disc: the arts-name table's record for
    /// `[character, action - 0x1B]`, else the name the art's animation record
    /// carries (`+0x10`), which is what names a Super or Miracle finisher.
    /// `None` without the disc's tables.
    // REF: FUN_8004C650 (the table walk)
    // REF: FUN_8004AD80 (`0x8004BC08..0x8004BC38`, the record name first)
    pub fn battle_art_label(&self, character: legaia_art::Character, action: u8) -> Option<String> {
        let record = action.checked_sub(0x1B)?;
        let listed = self
            .menu
            .text
            .as_ref()
            .and_then(|t| t.arts.as_ref())
            .and_then(|t| {
                t.iter()
                    .find(|e| e.character == character && e.index == record)
            });
        let name = match listed {
            Some(e) => self.art_name_text(e),
            None => legaia_art::ActionConstant::from_byte(action)
                .and_then(|a| self.tables.art_records.get(&(character, a)))?
                .name
                .clone()?,
        };
        (!name.is_empty()).then_some(name)
    }

    /// The string retail measures for the label of an art the arts-name
    /// table does not list: the table's record 17 (`0x80076024`).
    pub fn unlisted_art_label_measure(&self) -> Option<String> {
        let table = self.menu.text.as_ref()?.arts.as_ref()?;
        table.get(17).map(|e| self.art_name_text(e))
    }

    /// An arts-name record as plain text: party-name splices expanded, ink
    /// escapes dropped.
    fn art_name_text(&self, e: &legaia_art::arts_table::ArtTableEntry) -> String {
        let bytes = self.expand_art_name(&e.name_bytes);
        let mut out = String::with_capacity(bytes.len());
        let mut b = bytes.into_iter();
        while let Some(c) = b.next() {
            if c == 0xCF {
                b.next();
            } else {
                out.push(char::from(c));
            }
        }
        out
    }

    /// The text a dialog `0xC5 XX` token splices: the arts-name table record
    /// for character `XX / 0x40`, art `XX % 0x40` (the arm peels `0x40` off
    /// the operand per character, `0x80036310..0x80036328`, then scans the
    /// 20-byte records for `[character, art]`), name escapes expanded. `None`
    /// without the table or when no record matches.
    ///
    /// REF: FUN_80036044 (the `0xC5` arm)
    pub fn arts_name_token(&self, operand: u8) -> Option<Vec<u8>> {
        let table = self.menu.text.as_ref()?.arts.as_ref()?;
        let (character, art) = (operand >> 6, operand & 0x3F);
        let e = table
            .iter()
            .find(|e| e.character as u8 == character && e.index == art)?;
        Some(self.expand_art_name(&e.name_bytes))
    }

    /// The `+0x16E` status word of the member the command ring is open for,
    /// `None` without a command session. The ring's Rot / Curse marks read
    /// it (`legaia_engine_battle_hud::battle_ring_marks`), as its refusals do
    /// (`legaia_engine_battle_menus::battle_input::RingGates`).
    pub fn battle_command_status_word(&self) -> Option<u16> {
        let cmd = self.battle.command.as_ref()?;
        Some(self.raw_status_word(cmd.actor))
    }

    pub(in crate::world) fn open_arts_command_input(&mut self, actor: u8) {
        use legaia_engine_battle::arts_command_input::{
            ARTS_LIST_ROWS_PER_PAGE, ArtsCommandInputSession, DEFAULT_POOL, FAVORED_COST,
        };
        let char_slot = self.party_roster_slot(actor as usize) as u8;
        // The pool is the battle actor's **live** gauge `+0x154`
        // (`801d4e10 lhu v0,0x154(v0)`), not the record's AGL: after a Spirit
        // turn the round boundary has extended it, and that longer gauge is
        // the whole point of the command. A battle actor the setup never
        // seeded (a synthetic fight) falls back to the record.
        let pool = self
            .actors
            .get(actor as usize)
            .map(|a| a.battle.agl)
            .filter(|&a| a > 0)
            .or_else(|| {
                self.party
                    .roster
                    .members
                    .get(char_slot as usize)
                    .map(|r| r.live_stats().agl)
                    .filter(|&a| a > 0)
            })
            .unwrap_or(DEFAULT_POOL);
        // Cost order = Command byte order (Left, Right, Down, Up) = the
        // runtime action slots `0xC..=0xF` the disc bytes are keyed by.
        let costs = self
            .battle
            .swing_costs
            .get(char_slot as usize)
            .copied()
            .unwrap_or([FAVORED_COST; 4]);
        // The gauge build stores each direction command's cost byte into
        // `ctx[+0x14 + i]`, `i` walking the command ids `[0x0C, 0x0F, 0x0E,
        // 0x0D]` at `0x801F4B8C` (`sb v0,0x3(a2)` at `0x801D3B3C`, `a2 =
        // ctx + 0x11 + i`). Only `i = 2`, the Low command `0x0E`, lands on a
        // byte anything reads before it is rewritten: `ctx[+0x16]` is the War
        // God Icon's Attack x2 pass counter, so a hand-typed turn starts with
        // the counter at the Low cost and refuses the second pass until some
        // approach exits state `0x19` and clears it. `+0x14` has no reader,
        // the seed zeroes the strike cursor `+0x15`, and state `0x50` clears
        // `+0x17`. The Auto command never builds the gauge.
        // REF: FUN_801D388C (case 9, `0x801D3B3C`)
        self.battle_ctx.attack_x2_pass = costs[2] as u8;
        let character = self.caster_character(char_slot);
        let n_arts = self
            .tables
            .art_records
            .iter()
            .filter(|((ch, _), rec)| *ch == character && !rec.commands.is_empty())
            .count();
        let pages = n_arts.div_ceil(ARTS_LIST_ROWS_PER_PAGE) as u8;
        // Retail preseeds the queue window from the character's auto command
        // string as the entry opens (`jal FUN_801DA34C` at `0x801D1734`, the
        // `sb 0x50` phase store in its delay slot); a bare confirm replays it.
        let preseed = self.preseed_arts_entry_string(actor);
        let loaded = preseed.len();
        // The Triangle list pages over the character's learned arts
        // (`record[+0x185]`), the count the retail pager reads.
        let pack_known = self
            .expansion_arts_list_rows(character, false)
            .len()
            .min(usize::from(u8::MAX)) as u8;
        let learned = self
            .party
            .roster
            .members
            .get(char_slot as usize)
            .map(|r| r.displayed_skills().count);
        let mut session =
            ArtsCommandInputSession::new(actor, actor, pool, costs, pages).with_preseed(preseed);
        if let Some(n) = learned {
            // An expansion pack's known arts page on after the record's own.
            session = session.with_list_rows_and_pack(n, pack_known);
        }
        // The gauge build cuts the window at the first command one full pool
        // cannot pay, zeroing that one byte (`sb zero,0x1df(a1)` at
        // `0x801D4DC4`).
        let kept = session.preseed.len();
        if kept < loaded
            && let Some(b) = self
                .actors
                .get_mut(usize::from(actor))
                .and_then(|a| a.battle.params.get_mut(kept))
        {
            *b = 0;
        }
        // The entry's window registration (`FUN_801DBB8C`) zeroes the slide
        // counter: an older window still sliding out is gone.
        self.battle.arts_list_window = None;
        self.battle.arts_input = Some(session);
    }

    /// Load `actor`'s auto command string into its `+0x1DF` window
    /// ([`Self::preseed_auto_command_string`]) and return it as the entry's
    /// command bytes (`Command::as_byte()`), for the arts input to replay.
    /// The saved window holds the entered arrows as the gauge wrote them -
    /// the swing bytes `0x0C..=0x0F` - so the string ends at its first byte
    /// outside that range.
    pub(super) fn preseed_arts_entry_string(&mut self, actor: u8) -> Vec<u8> {
        let n = self.preseed_auto_command_string(actor);
        let Some(a) = self.actors.get(usize::from(actor)) else {
            return Vec::new();
        };
        a.battle.params[..n]
            .iter()
            .map_while(|&b| swing_byte_command(b))
            .map(legaia_art::Command::as_byte)
            .collect()
    }

    /// Drive the open Arts command input one frame from [`World::input`].
    ///
    /// On a confirmed Begin the entered sequence is committed
    /// ([`Self::run_battle_art`]); retail's queue-builder runs over it at
    /// the caster's dispatch and the attack band stages the result. Backing
    /// out (empty buffer + Circle, or no valid target) reopens the command
    /// menu.
    pub(in crate::world) fn tick_battle_arts_input(&mut self) {
        use legaia_engine_battle::arts_command_input::{ArtsCommandPad, ArtsInputResolution};
        use legaia_engine_system::input::PadButton;

        let Some(mut session) = self.battle.arts_input.take() else {
            return;
        };
        let (party, monsters) = self.battle_target_rows();
        // The flow's `s2`: a direction held across the pump's 32-vsync
        // window records once a pass, as retail's entry does
        // (`Self::battle_command_held_repeat`).
        // A press parked while the entry's glide held the pass is the word of
        // the first dispatched one ([`World::take_command_pad_buffer`]).
        let s2 = self.battle_command_s2();
        let word = self.take_command_pad_buffer();
        let mut ev = ArtsCommandPad {
            up: word.up,
            down: word.down,
            left: word.left,
            right: word.right,
            cross: word.cross,
            circle: word.circle,
            triangle: s2 & PadButton::Triangle.mask() != 0,
            window_dirs: self.input.retail_pad().held_32 as u16
                & (PadButton::Up.mask()
                    | PadButton::Down.mask()
                    | PadButton::Left.mask()
                    | PadButton::Right.mask())
                != 0,
        };
        // A rotted limb's direction is refused during entry, with the buzz
        // cue (`legaia_engine_battle::arts_command_input::rot_blocks`).
        if matches!(
            session.phase,
            legaia_engine_battle::arts_command_input::ArtsInputPhase::Entering
        ) {
            let status = self.raw_status_word(session.actor);
            let mut refused = false;
            for (pressed, cmd) in [
                (&mut ev.left, legaia_art::Command::Left),
                (&mut ev.up, legaia_art::Command::Up),
                (&mut ev.down, legaia_art::Command::Down),
                (&mut ev.right, legaia_art::Command::Right),
            ] {
                if *pressed && legaia_engine_battle::arts_command_input::rot_blocks(status, cmd) {
                    *pressed = false;
                    refused = true;
                }
            }
            if refused {
                // `FUN_8004FCC8(ROT_REFUSED_CUE)` (`0x801D1EA0..0x801D1F78`):
                // the dispatcher stores `id - 1` on the ring.
                self.push_battle_ui_cue(legaia_engine_battle_loop::ui_cues::BattleUiCue::Back);
            }
        }
        let was_entering = matches!(
            session.phase,
            legaia_engine_battle::arts_command_input::ArtsInputPhase::Entering
        );
        let phase_before = session.phase.clone();
        // A direction the entry takes sounds the commit cue whatever the
        // gauge makes of it (`0x801D1F80..0x801D1F98`). The Triangle list
        // toggle is read ahead of the arrows here.
        let direction =
            (ev.left || ev.up || ev.down || ev.right) && !(ev.triangle && session.list_pages > 0);
        // The `0x5A` cursor stands on the member's current target before its
        // first step ([`World::attack_cursor_seat`]), and its Up / Down commit
        // only under the directional entry.
        session.target_seat = self.attack_cursor_seat(session.actor);
        session.cross_entry = self.toggles.battle_command
            == legaia_engine_system::option_values::BattleCommandOpt::CrossButton;
        session.input(ev, party, monsters);
        // The entry's exits into `0x5A` raise the cursor on the same pass
        // (`FUN_801D388C(0xC)` and the ring build): the target plaque and
        // the camera's target framing come up before the first press.
        session.raise_cursor(party, monsters);
        // The raise ends in `FUN_801DA6B4(0)` (`0x801D20C4`), the monster
        // tint the cursor walks; leaving the cursor clears it.
        let cursor_before = matches!(
            phase_before,
            legaia_engine_battle::arts_command_input::ArtsInputPhase::Targeting { .. }
        );
        if cursor_before || session.picker().is_some() {
            let state = session.picker().map(|p| p.state());
            self.apply_target_cursor_tint(session.actor, state);
        }
        // `FUN_801D0748` runs the arts-list driver `FUN_801D3444` after the
        // frame's input: the Triangle list window slides by the frame step.
        session.step_list_slide(self.battle.anim_pass_vsyncs);
        // Whatever ends the entry this frame leaves its window on screen.
        let left = legaia_engine_battle::arts_command_input::ArtsListWindow::left_by(&session);
        if let Some(cue) = legaia_engine_battle_loop::ui_cues::arts_phase_cue(
            &phase_before,
            &session.phase,
            ev.cross,
            direction,
        ) {
            self.push_battle_ui_cue(cue);
        }

        // Sparring tutorial: the entry's own two flow states. Leaving the
        // entry is retail's `0x50 -> 0x5A` (the confirm, or the exhausting
        // press), whose hook checks the hyper-arts drill against the swing
        // bytes the gauge wrote to `actor[+0x1DF..]`; the review's cancel is
        // `0x5A -> 0x50` and re-raises the entry hook. The commit is the
        // `110` validator with category `3` (an art is an Attack). The drill
        // check's refusal stands over the cursor, whose cancel is the way
        // back to the entry.
        if self.battle.tutorial.is_some() {
            use legaia_engine_battle::arts_command_input::ArtsInputPhase as P;
            use legaia_engine_battle_menus::battle_flow::BattleFlowState as Flow;
            match &session.phase {
                P::Entering if !was_entering => {
                    self.battle.set_battle_flow(Flow::ArtsCommandEntry);
                }
                P::Review | P::Targeting { .. } | P::Confirmed { .. } if was_entering => {
                    let mut buf = [0u8; 5];
                    for (dst, &b) in buf.iter_mut().zip(session.committed_string()) {
                        *dst = legaia_art::Command::from_byte(b)
                            .map_or(0, |c| c.as_action().as_byte());
                    }
                    if let Some(tut) = self.battle.tutorial.as_mut() {
                        tut.inputs.command_buffer = buf;
                        // The `Command` chip cleared the Auto flag.
                        tut.inputs.auto_attack = false;
                    }
                    self.battle.set_battle_flow(Flow::TargetSelect);
                }
                _ => {}
            }
            if matches!(session.phase, P::Confirmed { .. }) {
                self.battle.battle_tutorial_commit(3);
            }
        }

        match session.resolved() {
            Some(ArtsInputResolution::Confirmed {
                target_row,
                target_slot,
            }) => {
                let caster = session.actor;
                // A replayed preseed commits exactly as a typed string does
                // - retail's bare confirm enters the same `0x5A` state.
                let sequence = session.committed_string().to_vec();
                self.battle.arts_list_window = left;
                self.run_battle_art(caster, &sequence, target_row, target_slot);
            }
            Some(ArtsInputResolution::Aborted) => {
                let actor = self.battle_ctx.active_actor;
                self.battle.arts_list_window = left;
                // The abort's step sends the chips and the bar off as the
                // next surface opens (`arts_input_closing_view`): the
                // attack-mode prompt under the `Select` option word (step
                // `0x2F`), the ring otherwise (`0xA`).
                self.battle.arts_input_closing = Some(session);
                let prompt = self.toggles.select_attack
                    == legaia_engine_system::option_values::SelectAttackOpt::Select;
                self.return_to_battle_command(actor, prompt);
            }
            None => {
                self.battle.arts_input = Some(session);
            }
        }
    }
}
