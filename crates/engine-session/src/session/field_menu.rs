//! The in-field pause menu on the session: open / press / close, the pause
//! wipe, the save rack, and the per-tick menu and sub-screen steps.

use super::*;
use legaia_engine_menus::menu_slide_lock::SUBSCREEN_EXIT;

/// The player's engaged bit (`+0x10 & 0x80000`) the menu accept raises.
const PAUSE_ENGAGED_BIT: u32 = 0x0008_0000;

/// Where a closed pause session stands ([`BootSession::pause_session_holds_player`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PauseRelease {
    /// The lifting ramp runs (or the reload hold ahead of it).
    Ramp,
    /// The ramp has run out: the session's teardown frame, `vsyncs` left.
    Teardown(u8),
}

impl<S: AudioSink> BootSession<S> {
    /// Open the in-field pause menu (the retail Start-press path into the
    /// CARD mode pair, `game_mode 0x17`). Builds a [`FieldMenuSession`]
    /// seeded with the world's money + play time - the same construction the
    /// windowed host uses - then remembers the current
    /// [`SceneMode`] and switches the world into [`SceneMode::Menu`], so
    /// field dispatch suspends while the menu owns the frame. Idempotent
    /// while a menu is already open.
    ///
    /// This is the **builder**, and it enforces only the refusal retail puts
    /// inside the controller itself (the engaged bit). A host's *Start edge*
    /// must additionally consult
    /// [`World::field_menu_open_allowed`](legaia_engine_core::world::World::field_menu_open_allowed),
    /// which adds the mode test, instead of spelling one out locally. That
    /// separation is deliberate: headless drivers and oracles legitimately
    /// build the session from any mode, but a pad route that hard-codes
    /// `SceneMode::Field` silently drops the three kingdom overworlds, and
    /// those are the only scenes where the Save row is legal at all.
    pub fn open_field_menu(&mut self) {
        if self.open_field_menu_session() {
            self.enter_card_mode();
        }
    }

    /// The menu session's half of an open: build the session, raise the
    /// row gates, end an unlinked balloon. `false` when nothing opened.
    /// The scene mode is left alone: a pressed open keeps the field running
    /// under the wipe until the menu spawns ([`Self::step_pause_wipe`]).
    fn open_field_menu_session(&mut self) -> bool {
        if self.field_menu.is_some() {
            return false;
        }
        // Start is inert while a dialogue engagement owns the player. Retail's
        // menu-open accept lives in `FUN_801D01B0`'s pre-movement header,
        // *after* the engaged-bit branch at `0x801D01F0` - so with
        // `player+0x10 & 0x80000` raised the pad never reaches it and no menu
        // (and no deny buzz) happens at all.
        // REF: FUN_801D01B0
        // A script's own menu press (a save point's `49 01`) comes from the
        // interaction the engagement belongs to, so it is not refused.
        if self.host.world.dialogue_owns_input() && !self.host.world.scripted_menu_open_pending() {
            return false;
        }
        let world = &mut self.host.world;
        // The menu button's installer re-reads the region under the player
        // before the menu opens (`FUN_801F1278` calls `FUN_801D9E1C(player,
        // 0)` at `0x801F12F8`), so the Door items answer for the tile stood
        // on, not for the last one a step landed on - in another scene, on
        // the first open after a door.
        world.apply_region_battle_setup_at_player();
        // Menu-open state 0 (`FUN_801DC6B4`, `0x801DC7EC..0x801DC800`): a
        // non-zero casino coin bank raises the system flag the money box's
        // coin row tests. The flag is never cleared.
        if legaia_engine_menus::field_menu::menu_open_raises_coin_row(world.minigames.casino_coins)
        {
            world.system_flag_set(legaia_engine_menus::field_menu::SYSTEM_FLAG_CASINO_COIN_ROW);
        }
        // The same state zeroes the menu's cursor words (`0x801DC8E8..
        // 0x801DC908`), the shared party cursor `DAT_801E46C4` among them.
        world.menu.party_cursor = 0;
        let mut session = FieldMenuSession::new();
        session.money = world.party.money.max(0) as u32;
        session.play_time_seconds = world.clock.play_time_seconds;
        // Sample the two row gates retail keeps as globals and reads at every
        // draw: the op-`0x49` entry context (`*_DAT_8007B450`, which blocks
        // Load) and the scene's save permission (`_DAT_8007B6A8`, seeded at
        // scene load from the MAN header bit, which blocks Save). Both are
        // scene-scoped and the menu suspends the field, so sampling once at
        // open is equivalent to retail's per-frame re-read.
        session.set_gate(FieldMenuGate {
            entry_context_kind: world.menu_entry_context_kind(),
            // The save-anywhere enhancement lifts the scene gate; retail
            // (the toggle off) reads the scene's own bit only.
            save_allowed: world.party.scene_save_allowed || world.toggles.save_anywhere,
        });
        // Retail's driver picks the *starting* sub-screen off that same kind
        // byte, so a locked context opens on the notice panel rather than on
        // the root picker (`FUN_801DC6B4`, `0x801dc8d0..0x801dc8e4`).
        session.open_entry_screen();
        // The accept raises the player's engaged bit, which ends a balloon
        // with no parent link (the place-name banner).
        world.end_unlinked_balloon_on_engage();
        self.field_menu_resume = world.mode;
        // A fresh menu: no window is up, and the root picker's slide-in is
        // the first thing the slide lock sees.
        reset_pause_slide_lock(world);
        self.field_menu = Some(session);
        true
    }

    /// The mode word's half: the world leaves the field for
    /// [`SceneMode::Menu`] and the seat enters `CARD INIT`.
    fn enter_card_mode(&mut self) {
        let world = &mut self.host.world;
        world.mode = SceneMode::Menu;
        world.player_pack_dropped = true;
        world.menu.suspended_mode = None;
        // Retail opens the menu by writing the mode word, not by calling the
        // menu: `CARD INIT` (22) stages the menu overlay and hands the word to
        // `CARD MODE` (23) at `0x80025974`, which is the mode every menu-open
        // capture holds. Going through the seat is what runs the mode-change
        // edge - in particular the pad-edge swallow, so the Start press that
        // opened the menu is not also delivered as the menu's first input.
        self.mode_seat.request_card_mode();
        let plan = self
            .mode_seat
            .enter(legaia_engine_mode::mode::GameMode::CardInit, world);
        debug_assert!(
            plan.is_none(),
            "CARD INIT stages no overlay-A request in the port's model"
        );
    }

    /// One menu-button press, as every host answers it: the pause menu's whole
    /// open rule in one place, so the native window, the browser page and a
    /// headless [`Self::tick`] cannot answer the same press differently.
    ///
    /// - A script's own menu press (an op-`0x49` save point / ready check,
    ///   [`World::scripted_menu_open_pending`](legaia_engine_core::world::World::scripted_menu_open_pending))
    ///   opens the menu with no Start edge and past the engagement gate.
    /// - A Start edge opens it when
    ///   [`World::field_menu_open_allowed`](legaia_engine_core::world::World::field_menu_open_allowed)
    ///   says so - the scene mode, the system / menu locks, the warp hold, the
    ///   opening chain, a narration crawl or title card, a shop, and a dialogue
    ///   engagement (retail's engaged-bit branch at `0x801D01F0` sits ahead of
    ///   the accept, so Start mid-dialogue opens nothing and buzzes nothing).
    /// - A Start edge the menu lock refuses queues the deny buzz (`0x23`);
    ///   every other refusal is silent.
    ///
    /// No-op ([`PauseMenuPress::None`]) while a menu is already open: what
    /// Start does inside the menu is the picker's own rule.
    ///
    /// REF: FUN_801D01B0 (`0x801D0250`, the menu-open accept)
    pub fn press_field_menu(&mut self, start_edge: bool) -> PauseMenuPress {
        if self.field_menu.is_some() {
            return PauseMenuPress::None;
        }
        let scripted = self.host.world.scripted_menu_open_pending();
        if scripted || (start_edge && self.host.world.field_menu_open_allowed()) {
            if !self.open_field_menu_session() {
                return PauseMenuPress::None;
            }
            if scripted {
                self.host.world.note_scripted_menu_opened();
            }
            // The field darkens before the menu exists (`FUN_801ED308`
            // phase 1): hosts draw the field under the wipe and route no
            // input to the menu until `pause_wipe().menu_spawned()`. Until
            // then the field runs: retail stays in game mode `3` from the
            // accept to the spawn (`CARD INIT` `0x16` the vsync after it,
            // `autorun_pause_wipe_step.lua` over `conc`), its NPCs, clips
            // and fog going on under the curtain. The accept raises the
            // player's engaged bit (`+0x10 |= 0x80000`,
            // `0x801D02F0..0x801D0308`), which holds the walk, the talk and
            // the menu accept themselves.
            self.pause_wipe.open();
            self.pause_release = None;
            let resume = self.field_menu_resume;
            let world = &mut self.host.world;
            world.menu.suspended_mode = Some(resume);
            if let Some(a) = world
                .player_actor_slot
                .and_then(|s| world.actors.get_mut(usize::from(s)))
            {
                a.move_state.flags |= PAUSE_ENGAGED_BIT;
            }
            return PauseMenuPress::Opened { scripted };
        }
        if start_edge && self.host.world.field_menu_press_denied() {
            return PauseMenuPress::Denied;
        }
        PauseMenuPress::None
    }

    /// Close the pause menu and restore the suspended scene mode (the mode
    /// the world ran when [`Self::open_field_menu`] fired). No-op when no
    /// menu is open.
    pub fn close_field_menu(&mut self) {
        if self.field_menu.take().is_some() {
            // The hold counts from the closing press, and the windows have
            // been sliding off since (`pause_menu_finished`).
            let lock = &self.host.world.menu.pause_slide_lock;
            let slid = match lock.screen() {
                Some(s) if s.subscreen == SUBSCREEN_EXIT => lock.frames(),
                _ => 0,
            };
            reset_pause_slide_lock(&mut self.host.world);
            // Retail-faithful mode holds black while the field overlay
            // reloads (`LOAD_HOLD_CLOSE_VSYNCS`), the world still in `Menu`
            // so the field stays stopped; `step_pause_wipe` hands the mode
            // back when the lifting ramp starts. Only a menu the wipe opened
            // has a field to reload under it.
            let reload = !self.host.world.toggles.skip_load_holds
                && matches!(
                    self.pause_wipe,
                    legaia_engine_system::pause_wipe::PauseWipe::Opening { .. }
                );
            // The field brightens back under the lifting wipe (phase 4).
            if reload {
                self.pause_wipe.close_with_reload(slid);
            } else {
                self.pause_wipe.close();
            }
            // The sub-session goes with it: a menu closed out from under an
            // open screen must not leave that screen holding the pad the next
            // time the menu opens.
            self.field_menu_sub = None;
            self.save_flow.reset();
            let world = &mut self.host.world;
            // The menu actor's last state hands the field's mode back and
            // restarts the battle pre-stage's loader from its first file
            // (`DAT_8007B648 = 0` at `0x800243D0`). A `kor` Door of Light
            // finds the third member's head on the drive when it warps, and
            // the departure waits that read out.
            // REF: FUN_80024190
            world.restart_battle_prestage_loader();
            if reload {
                world.menu.suspended_mode = Some(self.field_menu_resume);
            } else {
                world.mode = self.field_menu_resume;
                world.menu.suspended_mode = None;
            }
            // The engaged bit the press raised stays up while the session
            // runs on past the close. On a Door of Wind or Door of Light the
            // travel art runs on from the pause session with the player still
            // engaged, up to the warp (a retail Door of Wind film reads the
            // player's `+0x10` at `0x090A0880` from the close to the warp,
            // `captures/film-retail/_w84-s2c/menu_doorwind`), and the party
            // HUD's rearm arm (`0x801D0DC0`) holds the readout down; the warp
            // releases it. On a plain close the session lifts the level in
            // phase `4` and tears down a frame after it reaches `0`: phase 4
            // ends by storing the exit code less one as the next state
            // (`0x801ED4F4..0x801ED508`), which is the teardown arm for a
            // plain close and the travel arms for a door. The player's tick
            // skips the pad controller under the bit the whole time - no walk,
            // no talk, no menu accept: a cold-booted PCSX-Redux run over
            // `rikuroa` reads the bit up for `30` vsyncs from the field's
            // return at step `2` and the Triangle pressed on the return's
            // first vsync opens nothing. A menu closed before its wipe ramped
            // has no session to wait on.
            // REF: FUN_801ED308 (phase 4, `0x801ED4CC..0x801ED508`), FUN_801D1344 (`0x801D1694`)
            let travel = world.menu.pending_warp.is_some()
                || world.menu.pending_escape
                || world.pause_session_active();
            let ramps = matches!(
                self.pause_wipe,
                legaia_engine_system::pause_wipe::PauseWipe::Closing { .. }
                    | legaia_engine_system::pause_wipe::PauseWipe::Reloading { .. }
            );
            if !travel && ramps {
                self.pause_release = Some(PauseRelease::Ramp);
            } else if !travel
                && let Some(a) = world
                    .player_actor_slot
                    .and_then(|s| world.actors.get_mut(usize::from(s)))
            {
                a.move_state.flags &= !PAUSE_ENGAGED_BIT;
            }
            // The word follows the world back out of `CARD MODE`; the seat
            // takes the edge (and the pad swallow) on the next frame, so the
            // confirm that closed the menu does not walk the player.
            if !reload {
                self.mode_seat.adopt_scene_mode(self.field_menu_resume);
            }
            // A scripted menu press (a save point's `49 01`, a `49 0D` ready
            // check) parks its op until the menu it opened closes; the close
            // resumes it once. Twin of `play_menu_close` on the browser host.
            self.host.world.release_menu_entry_context_park();
        }
    }

    /// The pause menu's field wipe: whether the menu has spawned yet and the
    /// fade quad to draw over the field while it ramps.
    pub fn pause_wipe(&self) -> &legaia_engine_system::pause_wipe::PauseWipe {
        &self.pause_wipe
    }

    /// Harness seat: end the menu overlay's load where a recording's ends
    /// ([`PauseWipe::seat_load`](legaia_engine_system::pause_wipe::PauseWipe::seat_load)).
    pub fn seat_menu_load(&mut self, ends: bool) {
        self.pause_wipe.seat_load(ends);
    }

    /// Advance the pause wipe one frame. [`Self::tick`] does this itself; a
    /// host that runs the menu frames without ticking the session (both play
    /// hosts) calls it on those frames until the menu has spawned.
    pub fn step_pause_wipe(&mut self) {
        let step = self.host.world.clock.frame_step;
        // Over a running field the lifting ramp steps with the field's own
        // passes, behind the tick ([`Self::finish_pause_pass`]).
        if !self.ramp_steps_with_field() {
            self.pause_wipe.tick(step);
            self.step_pause_release(step);
        }
        self.hand_over_spawned_menu(step.max(1) + 1);
        // The load hold: the field is stopped and its last frame stands under
        // the curtain, drawn by the field's rules (`World::draw_mode`), until
        // the hold ends.
        self.host.world.menu.held_frame_mode = (matches!(
            self.pause_wipe,
            legaia_engine_system::pause_wipe::PauseWipe::Loading { .. }
        ) && self.host.world.mode == SceneMode::Menu)
            .then_some(self.field_menu_resume);
        // The close's reload hold has run out: the field comes back under
        // the lifting ramp, on the mode the menu suspended (unless something
        // else, a scene entry, took the mode word meanwhile).
        if self.field_menu.is_none()
            && !self.pause_wipe.reloading()
            && let Some(resume) = self.host.world.menu.suspended_mode
        {
            let world = &mut self.host.world;
            world.menu.suspended_mode = None;
            if world.mode == SceneMode::Menu {
                world.mode = resume;
                self.mode_seat.adopt_scene_mode(resume);
            }
        }
    }

    /// The frame after the pass that spawns the menu hands the mode word
    /// over: the field runs that frame whole (`PauseWipe::Spawning`), and
    /// retail's `CARD INIT` (`0x16`) reads from the vsync its draws land on,
    /// where the field stops. [`Self::tick`] ends the frame as its world tick
    /// returns ([`Self::finish_pause_spawn`]). `since` is the vsyncs since
    /// the spawning pass, which the load hold counts from.
    fn hand_over_spawned_menu(&mut self, since: u8) {
        if self.field_menu.is_some()
            && self.host.world.menu.suspended_mode.is_some()
            && self.pause_wipe.menu_spawned()
        {
            self.enter_card_mode();
            // Retail-faithful mode: the menu overlay's CD load before the
            // menu's first frame (`LOAD_HOLD_OPEN_VSYNCS`).
            if !self.host.world.toggles.skip_load_holds {
                self.pause_wipe.hold_for_load(since);
            }
        }
    }

    /// End the frame after the spawning pass on the tick that ran it: the
    /// field's work is done and the mode word moves (`CARD INIT`). A host
    /// that ticks the world itself calls it after a world tick.
    pub fn finish_pause_spawn(&mut self) {
        let world = &self.host.world;
        if !world.clock.game_tick_fired {
            return;
        }
        let step = world.clock.frame_step;
        if let Some(since) = self.pause_wipe.finish_spawn(step) {
            self.hand_over_spawned_menu(since);
        }
    }

    /// Whether a pause session whose menu has closed still runs and holds
    /// the player's engaged bit: through the lifting ramp and the session's
    /// teardown frame after it.
    pub fn pause_session_holds_player(&self) -> bool {
        self.pause_release.is_some()
    }

    /// One vsync of a closed pause session: the ramp's end starts the
    /// teardown frame, whose end drops the engaged bit the press raised. Over
    /// a field paced in game frames [`Self::finish_pause_pass`] does this.
    fn step_pause_release(&mut self, step: u8) {
        self.pause_release = match self.pause_release {
            Some(PauseRelease::Ramp)
                if self.pause_wipe == legaia_engine_system::pause_wipe::PauseWipe::Idle =>
            {
                Some(PauseRelease::Teardown(step.max(1)))
            }
            Some(PauseRelease::Teardown(left)) if left > 1 => {
                Some(PauseRelease::Teardown(left - 1))
            }
            Some(PauseRelease::Teardown(_)) => {
                self.drop_pause_engagement();
                None
            }
            other => other,
        };
    }

    /// Whether the closed menu's session runs as a node of a field that is
    /// back and paced in game frames.
    fn ramp_steps_with_field(&self) -> bool {
        let world = &self.host.world;
        world.clock.game_tick_live
            && matches!(world.mode, SceneMode::Field | SceneMode::WorldMap)
            && self.field_menu.is_none()
            && !self.pause_wipe.reloading()
    }

    /// The closed menu's session on a field pass, behind the world tick.
    ///
    /// Its node stands behind the player's in the actor walk. The field's
    /// first pass back draws the full level and each one behind it lowers it
    /// by the step it opened on. The pass after the one that spends the level
    /// drops the engaged bit, which the player's tick has read up by then: the pad
    /// moves him from the next pass on. A retail film over `conc` with Down
    /// held across the return keeps him standing for `15` passes of the
    /// field's own, and one over `map03`, whose first pass back opens on a
    /// step of `2` and the rest on `3`, takes `30` off on the second.
    // REF: FUN_801ED308 (phase 4), FUN_801D1344 (`0x801D1694`)
    pub(super) fn finish_pause_pass(&mut self) {
        if !self.ramp_steps_with_field() || !self.host.world.clock.game_tick_fired {
            return;
        }
        if self.pause_wipe != legaia_engine_system::pause_wipe::PauseWipe::Idle {
            self.pause_wipe.lift(self.host.world.clock.frame_step);
        } else if self.pause_release.take().is_some() {
            self.drop_pause_engagement();
        }
    }

    fn drop_pause_engagement(&mut self) {
        let world = &mut self.host.world;
        if let Some(a) = world
            .player_actor_slot
            .and_then(|s| world.actors.get_mut(usize::from(s)))
        {
            a.move_state.flags &= !PAUSE_ENGAGED_BIT;
        }
    }

    /// Whether the open pause menu reads the pad on its next frame: it has
    /// spawned, and its windows have stopped sliding (the slide lock,
    /// [`pause_slide_gate`]). A driver that presses into the menu waits on
    /// this, as a player waits for the windows to land. `true` with no menu.
    pub fn field_menu_settled(&self) -> bool {
        if self.field_menu.is_none() {
            return true;
        }
        self.pause_wipe.menu_spawned()
            && legaia_engine_menu_runtime::field_menu_dispatch::pause_slide_settled(
                &self.host.world,
                self.field_menu.as_ref(),
                self.field_menu_sub.as_ref(),
            )
    }

    /// Whether the in-field pause menu is open (the engine equivalent of
    /// retail `game_mode 0x17`; [`World::mode`](legaia_engine_core::world::World::mode)
    /// is [`SceneMode::Menu`] while `true`).
    pub fn field_menu_is_open(&self) -> bool {
        self.field_menu.is_some()
    }

    /// The mode the 3D frame draws under: the suspended scene's while the
    /// pause wipe draws it under [`SceneMode::Menu`] (`World::draw_mode`),
    /// else the world's. Retail's field
    /// keeps drawing through its own renderer under the pause wipe (back faces
    /// culled, primitives at their links) until the menu covers it, and the
    /// draw rules the hosts read off the mode (`camera_frame::nclip_cull_mode`,
    /// `camera_frame::prim_link_order`) are the field's on those frames, not
    /// the menu's. So are they through retail-faithful mode's load hold
    /// (`PauseWipe::Loading`), while the field's last frame stands under a
    /// full curtain with the mode word already `CARD INIT`.
    pub fn frame_draw_mode(&self) -> SceneMode {
        self.host.world.draw_mode()
    }

    /// Install the rack the Load / Save rows build their sub-session against,
    /// plus the block list behind each of its ports.
    ///
    /// The rack's kind decides the flow ([`SaveRack::CardPorts`] = retail's
    /// two-stage pill-row -> block-grid screen), which is why it arrives as
    /// one value instead of a rack and a mode flag: a host cannot make that
    /// call differently from another host. `port_blocks[p]` answers the
    /// card-read beat for port `p`; ports past its end read as unmounted.
    pub fn set_save_rack(&mut self, rack: SaveRack, port_blocks: Vec<Vec<SlotSnapshot>>) {
        self.save_rack = rack;
        self.save_port_blocks = port_blocks;
        self.save_flow.reset();
    }

    /// The rack currently behind the Load / Save rows.
    pub fn save_rack(&self) -> &SaveRack {
        &self.save_rack
    }

    /// The two-stage card flow driving an open Save / Load sub-session -
    /// the block grid, its cursor, and which port was read.
    pub fn save_flow(&self) -> &SaveScreenFlow {
        &self.save_flow
    }

    /// The edge word a pause-menu tick reads: the tick's new presses with
    /// the window kernel's cursor auto-repeat folded in (`gp+0x86C`,
    /// `FUN_80035C24`), so a direction held on a list steps again after
    /// `0x14` vsyncs and then every three. Every pause-menu driver takes its
    /// edge through here: this session's own step and both play hosts'
    /// menu screens. The repeat is raised by the tick's pad pump
    /// (`claim_tick` on a host, `set_pad` under a headless driver).
    ///
    /// `sub` is the open sub-screen (`None` on the root list): in the
    /// retail-faithful mode the root's and most screens' cursor reads the
    /// window kernel's word a frame late, the Save / Load grid and the list
    /// kernel's windows the frame's own (`World::screen_edge_with`).
    pub fn pause_menu_edge(&mut self, edge: u16, sub: Option<&FieldMenuSubsession>) -> u16 {
        menu_edge(&mut self.host.world, edge, sub)
    }

    /// Drive one frame of the open pause menu, both levels. Returns `true`
    /// when the root session reached an outcome and the caller should close.
    ///
    /// Retail's pause menu suspends the root list on confirm and hands the
    /// pad to the routed sub-screen; this is that second level. Before it
    /// existed here, a confirmed row was resumed on the spot, so a driver
    /// built on `set_pad` + [`Self::tick`] could move the root cursor and
    /// gate rows but could not enter Items / Equip / Save at all - while both
    /// shipped hosts implemented the stack privately. Keeping it on the
    /// session is what lets an oracle and a host walk the same screens.
    pub(super) fn tick_field_menu(&mut self) -> bool {
        self.pause_menu_blip = None;
        // No menu exists until the wipe spawns it; the pad goes nowhere,
        // and no press sounds (retail's menu has not run).
        if !self.pause_wipe.menu_spawned() {
            // The list opens on a clean count, whatever was held coming in.
            self.host.world.input.reset_menu_repeat();
            return false;
        }
        // The edge word every menu surface in this subsystem reads, with the
        // window kernel's cursor auto-repeat folded in (`gp+0x86C`).
        let pad = &self.host.world.input;
        let edge = pad.pad() & !pad.pad_prev();
        let mut pressed = menu_edge(&mut self.host.world, edge, self.field_menu_sub.as_ref());
        // Retail's sub-screens read nothing while a window slides
        // (`_DAT_8007BB80`); the lock is stepped every menu frame.
        if !pause_slide_gate(
            &mut self.host.world,
            self.field_menu.as_ref(),
            self.field_menu_sub.as_ref(),
        ) {
            pressed = 0;
        }

        // The blip, as the play hosts key it: off the edge the menu reads,
        // ahead of the step. The Save / Load grid's blip waits for the edge
        // its card flow lets through (`tick_field_menu_sub`).
        if !matches!(self.field_menu_sub, Some(FieldMenuSubsession::Save(_))) {
            self.pause_menu_blip = pause_frame_blip(
                pressed,
                self.field_menu_sub.is_none(),
                self.field_menu.as_ref(),
                self.field_menu_sub.as_ref(),
            );
        }
        if self.field_menu_sub.is_some() {
            self.tick_field_menu_sub(pressed);
        } else {
            // Root list. A confirm suspends it on the routed row; build that
            // row's sub-session and control moves there next frame.
            let menu = self.field_menu.as_mut().expect("field_menu is Some");
            // Select with an expansion pack active opens its Journal.
            if let Some(view) = journal_on_select(pressed, &self.host.world)
                && let Some(journal) = open_journal(menu, view)
            {
                self.field_menu_sub = Some(journal);
            } else if let Some(row) = tick_root_list(menu, pressed) {
                self.save_flow.reset();
                let world = &self.host.world;
                let chain_library = world.chain_library();
                self.field_menu_sub = Some(FieldMenuSubsession::build(
                    row,
                    world,
                    &self.options_state,
                    &self.save_rack,
                    &chain_library,
                    &world.tables.spell_catalog,
                    &world.tables.equipment_table,
                ));
            }
        }

        legaia_engine_menu_runtime::field_menu_dispatch::pause_menu_finished(
            &self.host.world,
            self.field_menu.as_ref(),
        )
    }

    /// The pause menu's blip for the last [`Self::tick`] that stepped it, as
    /// a play host keys it on its own channel (`AudioDirector::queue_ui_cue`)
    /// off the same rule (`field_menu_dispatch::pause_frame_blip`) and the
    /// same edge: the one the menu read, so in the retail-faithful mode a
    /// press sounds on retail's pipeline (two vsyncs on for a confirm, three
    /// for a cursor step), and nothing sounds before the wipe spawns the
    /// menu. A harness that films a menu (the walk film's cue column) takes
    /// it here rather than spelling the rule over the raw pad.
    pub fn take_pause_menu_blip(&mut self) -> Option<legaia_engine_menus::menu_cues::MenuBlip> {
        self.pause_menu_blip.take()
    }

    /// Route one pad edge into the open sub-session and, when it finishes,
    /// drain its outcome into the world before resuming the root list -
    /// through the same engine steps both shipped hosts call
    /// ([`tick_open_subsession`], [`finish_subsession`]).
    fn tick_field_menu_sub(&mut self, pressed: u16) {
        let Some(active) = self.field_menu_sub.as_mut() else {
            return;
        };
        // The Save / Load rows run under the two-stage card flow: it
        // pre-empts the grid edges and resolves the card-read beat.
        let mut edge = pressed;
        let mut save_edge = None;
        if let FieldMenuSubsession::Save(s) = active {
            if let Some(port) = self.save_flow.pending_read(s) {
                let blocks = self
                    .save_port_blocks
                    .get(port as usize)
                    .cloned()
                    .unwrap_or_default();
                self.save_flow.install_blocks(port, blocks);
            }
            edge = self.save_flow.before_tick(s, pressed);
            save_edge = Some(self.save_flow.blip_edge(edge));
            // A card Save's write: `BootSession` has no save backend, so the
            // write is the latch below and always goes through.
            if self.save_flow.save_request(s).is_some() {
                self.save_flow.finish_save_request(s, true);
            }
        }
        // The grid's blip, off the edge its card flow let through; a grid
        // confirm the flow refused still sounds (`blip_edge`).
        if let Some(e) = save_edge {
            self.pause_menu_blip = pause_frame_blip(e, false, None, Some(active));
        }
        // No key table here: a headless driver has no bindings to rebind.
        let _ = tick_open_subsession(active, edge, None, &mut self.host.world);
        // A use or cast that raised window 7 / 8 leaves its screen up; a
        // renderer-less driver just latches the notice.
        let raised = take_raised_notices(&mut self.host.world);
        if raised.spell_level_notice.is_some() {
            self.spell_level_notice = raised.spell_level_notice;
        }
        if raised.art_learned_notice.is_some() {
            self.art_learned_notice = raised.art_learned_notice;
        }
        if !self
            .field_menu_sub
            .as_ref()
            .is_some_and(FieldMenuSubsession::is_done)
        {
            return;
        }
        let finished = self.field_menu_sub.take().expect("sub was Some");
        let done = finish_subsession(finished, &mut self.host.world);
        let close_menu = done.close_menu;
        // A renderer-less driver just latches the notices.
        if done.spell_level_notice.is_some() {
            self.spell_level_notice = done.spell_level_notice;
        }
        if done.art_learned_notice.is_some() {
            self.art_learned_notice = done.art_learned_notice;
        }
        match done.handoff {
            SubsessionHandoff::Applied => {}
            // The outcome names the card port, the grid names the block.
            // Persisting it is the host's: `BootSession` has no save
            // backend, so the pick is latched for the caller.
            SubsessionHandoff::Save(s) => {
                self.last_save_commit = self
                    .save_flow
                    .commit(&s)
                    .or_else(|| s.outcome().and(self.save_flow.written_save()))
            }
            SubsessionHandoff::Options(state) => self.options_state = state,
        }
        if let Some(menu) = self.field_menu.as_mut() {
            if close_menu {
                menu.close_from_sub();
            } else {
                let _ = menu.resume(false);
            }
        }
    }
}

/// Drop the pause menu's slide lock and the window list it drives: the menu
/// opened or closed.
fn reset_pause_slide_lock(world: &mut legaia_engine_core::world::World) {
    world.menu.pause_slide_lock.reset();
    world.menu.widgets.reset();
}

/// The edge word the root list or the sub-screen `sub` reads: the screen's
/// own (`World::screen_edge_with`), where L1 confirms and L2 cancels. Three
/// of the port's own screens keep them: the Journal's pages, the Status
/// screen's member step outside the retail-faithful mode, and the Key Config
/// screen, where a key bound to L2 is one to bind and not a cancel.
fn menu_edge(
    world: &mut legaia_engine_core::world::World,
    edge: u16,
    sub: Option<&FieldMenuSubsession>,
) -> u16 {
    use legaia_engine_system::pad::PadButton;
    if matches!(sub, Some(FieldMenuSubsession::Save(_))) {
        return world.card_screen_edge(edge);
    }
    let l1 = PadButton::L1.mask();
    let own = match sub {
        Some(FieldMenuSubsession::Config(s)) if s.key_rebind().is_some() => {
            l1 | PadButton::L2.mask()
        }
        Some(FieldMenuSubsession::Journal { .. }) => l1,
        Some(FieldMenuSubsession::Status(_)) if world.toggles.immediate_pad => l1,
        _ => 0,
    };
    world.screen_edge_with(edge, cursor_lags(sub), own)
}

/// Whether the open pause-menu screen's cursor reads the window kernel's word
/// a frame late: the pickers do (`FUN_801D688C` runs ahead of the kernel's
/// pass). A list window's cursor reads the frame's own edge: its kernel
/// `FUN_80032A44` steps inside that pass. (The Save / Load screen reads
/// another word, `World::card_screen_edge`.)
fn cursor_lags(sub: Option<&FieldMenuSubsession>) -> bool {
    !sub.is_some_and(|s| {
        legaia_engine_menu_runtime::field_menu_dispatch::kernel_list_row(s).is_some()
    })
}
