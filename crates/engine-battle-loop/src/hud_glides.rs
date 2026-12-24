//! The battle HUD's glide and sweep state the loop steps: the commit-log
//! launch, the action / target plaques, the round prompt and ring-open
//! glides, the command pad hold, the intro-names sweep and the Arts list
//! window.

use crate::battle_state::BattleState;

/// What one engine tick adds to a battle-pass counter that retail advances
/// by the frame step, where the counter is not one the battle pass steps
/// ([`BattleState::pass_step`] is the pass's).
///
/// `FUN_801D9BBC` adds the frame step `*(0x1F800393)` per battle pass
/// (`lbu v1,0x393(v1)` / `addu v0,a0,v1` at `0x801D9C18..0x801D9C28`), and a
/// pass spans that many vsyncs, so a glide's `total` counts vsyncs: the
/// sixteen-frame raise lasts sixteen vsyncs at any cadence. A counter the
/// engine runs on every vsync tick takes `1` a tick to keep that total.
pub const BATTLE_PASS_STEP_PER_TICK: u8 = 1;

impl BattleState {
    /// The frame step a battle-pass counter takes on this tick: the step on
    /// the tick that opens a battle frame, `0` on the ticks between, `1` on
    /// the per-vsync cadence ([`Self::anim_pass_vsyncs`]). Retail runs the
    /// menu SM, its glide stepper `FUN_801D9BBC` and the frame driver's holds
    /// once a pass by `DAT_1F800393`, so the records move only on the pass:
    /// stepped by one on every vsync, a glide drew between retail's pass
    /// seats and landed up to a step's worth of vsyncs early.
    pub fn pass_step(&self) -> u8 {
        self.anim_pass_vsyncs
    }

    /// The flag byte a glide record carries: `ctx[+0x1B]`, `1` from the
    /// round reset (`li v0,0x1` / `sb v0,0x1b(a0)` at
    /// `0x801D88FC..0x801D8900`). The arts entry's own spawns clear it
    /// around their `FUN_801D8DE8` call (`0x801D3D40`) and restore it.
    pub const GLIDE_BLOCKING_FLAG: u8 = 1;

    /// Whether the battle camera's entry sweep still owns the opening
    /// (`BattleCamera::start_entry_sweep`). Retail's frame driver
    /// `FUN_80046A20` calls the battle tick `FUN_801D0748` - whose flow
    /// states `0x0A` / `0x0B` compose and drain these labels - only once its
    /// entry counter `gp+0x330` reads `0xFF` (`beq a0,v0,0x80047014` at
    /// `0x80046EF8`, `jal 0x801D0748` at `0x80047014`), so the names come up
    /// after the sweep, never under it.
    pub fn battle_entry_sweeping(&self) -> bool {
        self.camera
            .as_ref()
            .is_some_and(|c| c.entry_sweep_counter().is_some())
    }

    /// Whether the battle open still holds the first round back: retail's
    /// frame driver `FUN_80046A20` calls the battle tick `FUN_801D0748` only
    /// once its entry counter `gp+0x330` parks at `0xFF`
    /// (`beq a0,v0,0x80047014` at `0x80046EF8`), and the tick then walks
    /// `0x00 -> 0x0A`, composes the enemy names and holds `0x0B` on the intro
    /// timer `ctx[+0x6D6]` (`0x801D0DE0..0x801D0E58`) before it stores `0x14`.
    /// Nothing below that store runs under the hold: no round start, no
    /// prompt, no action.
    ///
    /// REF: FUN_80046A20, FUN_801D0748
    pub fn battle_open_held(&self) -> bool {
        self.battle_entry_sweeping() || self.intro_lead_passes > 0 || self.intro_names_frames > 0
    }

    /// One tick of the intro timer: `ctx[+0x6D6] -= 0x1F800393` per battle
    /// pass, expiring at or below zero (`0x801D0E3C..0x801D0E58`) - one a
    /// battle pass ([`Self::pass_step`]).
    /// The timer holds while the entry sweep runs
    /// ([`Self::battle_entry_sweeping`]) and through the two passes ahead of
    /// the composer ([`Self::intro_lead_passes`]).
    pub fn step_battle_intro_names(&mut self) {
        if self.battle_entry_sweeping() || self.intro_lead_passes > 0 {
            return;
        }
        let step = u16::from(self.pass_step());
        let before = self.intro_names_frames;
        self.intro_names_frames = self.intro_names_frames.saturating_sub(step);
        // The expiry pass's `FUN_800355F0` sweeps every text actor, the
        // formation banner with the names.
        if before > 0
            && self.intro_names_frames == 0
            && let Some(group) = self.open_banner_group.take()
        {
            self.tutorial_boxes.retain(|b| b.group != group);
        }
    }

    /// Raise a launch in `inbound`'s direction.
    pub fn launch_commit_log(&mut self, inbound: bool) {
        self.commit_log_launch = Some(legaia_engine_battle_vm::battle_commit_log::LogLaunch::new(
            inbound,
        ));
    }

    /// The element list's wipe `FUN_801D99BC` as it falls on the last
    /// action's closed records: its plaque, bar and panels, the target
    /// plaque and the landed line. They stay linked, off the screen, until
    /// one of the wipes (every action's seed at `0x801E2CF4`, the round's
    /// hand-off at `0x801D31E8`, an absorption's end at `0x801E640C`).
    ///
    /// REF: FUN_801D99BC
    pub fn drop_closed_action_hud(&mut self) {
        self.action_hud_close = None;
        self.target_plaque_glide = None;
        self.target_plaque_close_seat = None;
        self.landed_banner = None;
    }

    /// One pass of the launch glide ([`Self::pass_step`]). A
    /// settled inbound launch retires - the log is back at rest; a settled
    /// outbound one stays, which keeps the log hidden until the member
    /// returns to the ring or commits.
    pub fn step_commit_log_launch(&mut self) {
        let step = self.pass_step();
        if step == 0 {
            return;
        }
        if let Some(l) = self.commit_log_launch.as_mut() {
            l.step(step);
            if l.inbound && l.settled() {
                self.commit_log_launch = None;
            }
        }
    }

    /// A cast module raising the roster panels on mode `0`: PROT 0911's arm
    /// 9 pass, `FUN_801D8DE8(6, 0)` and `(0x4E + i, 0)` for `i` below
    /// `ctx[+0] - 1`, then `ctx[+0x18] = 6` (`0x801F7E64..0x801F7ED4`). Each
    /// record spawns at seat A and glides to seat B
    /// (`legaia_engine_battle_loop::battle_state::BattleState::action_panels_glide`).
    pub fn raise_module_roster_panels(&mut self) {
        use legaia_engine_battle_vm::battle_commit_log::LogLaunch;
        self.action_panels_glide = Some(LogLaunch::new(false));
    }

    /// Start the round prompt's open glide: sub-draw step 0 spawning its
    /// five records at seat A (`legaia_engine_battle_loop::battle_state::BattleState::round_prompt_glide`).
    pub fn start_round_prompt_glide(&mut self) {
        use legaia_engine_battle_vm::battle_commit_log::LogLaunch;
        self.round_prompt_glide = Some(LogLaunch::new(false));
    }

    /// Start the ring's open glide: sub-draw step 1 spawning its twelve
    /// records (`legaia_engine_battle_loop::battle_state::BattleState::ring_open_glide`).
    pub fn start_ring_open_glide(&mut self) {
        use legaia_engine_battle_vm::battle_commit_log::LogLaunch;
        self.ring_open_glide = Some(LogLaunch::new(false));
    }

    /// Start the glide a command surface's own sub-draw step costs: the
    /// records `FUN_801D388C` spawns take sixteen vsyncs to land and the menu
    /// SM dispatches nothing until they have (`0x801D0B2C`), without naming
    /// the step - the hold alone, every record drawn at rest.
    /// [`Self::set_battle_flow`] raises it on every edge into a surface and
    /// names the step the edge runs ([`surface_step_for_edge`]).
    ///
    /// PORT: FUN_801D388C (the shared tail's spawn loop, the hold it leaves)
    pub fn start_surface_hold(&mut self) {
        use legaia_engine_battle_vm::battle_commit_log::LogLaunch;
        self.surface_hold_glide = Some(LogLaunch::new(false));
        if !self.surface_step_pinned {
            self.surface_step = None;
        }
    }

    /// Start the glide of sub-draw step `step`: the hold of
    /// [`Self::start_surface_hold`], and the step whose records it moves, so
    /// the HUD draws each of them on its way between its two seats. A step
    /// named here is kept by the flow edge recorded after it while its
    /// records still glide (a commit names its step, then the ring's next
    /// tick records the flow byte's move).
    ///
    /// PORT: FUN_801D388C (the shared tail at `0x801D4BA0`: the step's pairs, each through `FUN_801D8DE8`)
    pub fn start_surface_glide(&mut self, step: u8) {
        use legaia_engine_battle_vm::battle_commit_log::LogLaunch;
        self.surface_hold_glide = Some(LogLaunch::new(false));
        self.surface_step = Some(step);
        self.surface_step_pinned = true;
    }

    /// The sub-draw step whose glide is in flight this frame, with its
    /// `(elapsed, total)`: `None` once the records have landed, or when the
    /// hold names no step.
    pub fn surface_glide(&self) -> Option<(u8, u8, u8)> {
        let g = self.surface_hold_glide.as_ref().filter(|g| !g.settled())?;
        Some((self.surface_step?, g.elapsed, g.total))
    }

    /// Land every HUD widget glide in flight on its rest seat, as
    /// `FUN_801D9BBC` does once a glide's `elapsed` reaches its `total`. The
    /// retail-compare capture seats this when the retail state's glides had
    /// all landed; no game path calls it.
    pub fn land_battle_hud_glides(&mut self) {
        for g in [
            self.action_plaque_glide.as_mut(),
            self.target_plaque_glide.as_mut(),
            self.readout_bar_glide.as_mut(),
            self.message_bar_glide.as_mut(),
            self.message_banner.as_mut().and_then(|b| b.glide.as_mut()),
            self.spirit_gauge_glide.as_mut(),
            self.action_panels_glide.as_mut(),
            self.result_windows_glide.as_mut(),
            self.round_prompt_glide.as_mut(),
            self.ring_open_glide.as_mut(),
            self.surface_hold_glide.as_mut(),
        ]
        .into_iter()
        .flatten()
        {
            g.elapsed = g.total;
            g.hold();
        }
        if let Some(c) = self.action_hud_close.as_mut() {
            c.glide.elapsed = c.glide.total;
            c.glide.hold();
        }
        if let Some(x) = self.commit_exit.as_mut() {
            x.glide.elapsed = x.glide.total;
        }
        self.widget_glide_return = 0;
        self.widget_glide_latch = 0;
        self.pass_glide_live = false;
        self.pass_glide_gated = false;
    }

    /// Land the command surfaces' own glides - the round prompt's and the
    /// ring's - and open the menu SM's gate, leaving the action plates
    /// where they are. A capture drive calls it every tick it steers: it
    /// walks the command flow to the phase a retail state froze, and the
    /// ticks a player spends waiting out each glide are not part of that
    /// state (the battle camera's prompt orbit runs on them). No game path
    /// calls it.
    pub fn release_command_pad_hold(&mut self) {
        for g in [
            self.round_prompt_glide.as_mut(),
            self.ring_open_glide.as_mut(),
            self.surface_hold_glide.as_mut(),
        ]
        .into_iter()
        .flatten()
        {
            g.elapsed = g.total;
        }
        self.widget_glide_latch = 0;
        self.pass_glide_live = self.tracked_glide_in_flight();
        self.pass_glide_gated = false;
    }

    /// One pass of the tracked widget glides, on the step the commit log's
    /// launch takes ([`Self::pass_step`]; `FUN_801D9BBC` walks
    /// every tracked widget in one pass), and the pass's return value.
    ///
    /// The stepper returns `a3`: seeded from the first live record's flag
    /// byte `+3` (`0x801D9C00..0x801D9C08`), then rewritten to
    /// `total - elapsed + 1` by every record still in flight after its step
    /// (`0x801D9D04..0x801D9D18`). A record that lands this pass leaves it
    /// alone and retires (`sb zero,0(a1)` at `0x801D9D1C`), so the landing
    /// pass still returns the flag and the pass after it returns `0`. The
    /// flag is `ctx[+0x1B]` at spawn (`lbu a2,0xa(s1)` at `0x801D93C0`),
    /// which the round reset seeds to [`Self::GLIDE_BLOCKING_FLAG`].
    ///
    /// PORT: FUN_801D9BBC (the return value)
    /// REF: FUN_801D8DE8, FUN_801DB7B0
    pub fn step_action_plate_glides(&mut self) {
        // Between passes the stepper does not run and its return stands.
        let step = self.pass_step();
        if step == 0 {
            return;
        }
        let mut ret = 0u8;
        // The Done band's closing launches are records of the same table
        // (`FUN_801D8DE8(id, 1)` registers them through `FUN_801DB7B0`), so
        // the stepper counts them in its return like any other.
        let closing = self.action_hud_close.as_mut().map(|c| &mut c.glide);
        for g in [
            self.action_plaque_glide.as_mut(),
            self.target_plaque_glide.as_mut(),
            self.readout_bar_glide.as_mut(),
            self.message_bar_glide.as_mut(),
            self.message_banner.as_mut().and_then(|b| b.glide.as_mut()),
            self.spirit_gauge_glide.as_mut(),
            self.action_panels_glide.as_mut(),
            self.round_prompt_glide.as_mut(),
            self.ring_open_glide.as_mut(),
            self.surface_hold_glide.as_mut(),
            closing,
        ]
        .into_iter()
        .flatten()
        {
            // A landed record is retired: the stepper skips it.
            if g.settled() {
                g.hold();
                continue;
            }
            if ret == 0 {
                ret = Self::GLIDE_BLOCKING_FLAG;
            }
            g.step(step);
            if !g.settled() {
                ret = g.total - g.elapsed + 1;
            }
        }
        self.widget_glide_return = ret;
        // A step an arm named stands against the flow edge that follows it
        // (the ring's next tick records it) for as long as its records
        // glide; once they land the next edge names its own.
        if self.surface_hold_glide.as_ref().is_none_or(|g| g.settled()) {
            self.surface_step_pinned = false;
        }
        // An aborted entry's chips have left with the step's other records.
        if matches!(self.surface_step, Some(0x0A | 0x2F)) && self.surface_glide().is_none() {
            self.arts_input_closing = None;
        }
        // So have a cancelled window's.
        if self.surface_glide().is_none() {
            self.item_menu_closing = None;
            self.spell_menu_closing = None;
            self.target_step_pick = None;
        }
        // The message line's record retires like the others; an unload's
        // takes the line with it.
        self.retire_landed_message_banner();
        // The confirm's exit records ride the same pass; the hold they would
        // gate is the surface hold's, raised beside them, so they stay out of
        // the return.
        if let Some(x) = self.commit_exit.as_mut() {
            x.glide.step(step);
        }
    }

    /// Whether any tracked widget glide is still in flight: a record
    /// `FUN_801D9BBC` will step (or snap) on the next battle pass.
    pub fn tracked_glide_in_flight(&self) -> bool {
        [
            self.action_plaque_glide.as_ref(),
            self.target_plaque_glide.as_ref(),
            self.readout_bar_glide.as_ref(),
            self.message_bar_glide.as_ref(),
            self.message_banner.as_ref().and_then(|b| b.glide.as_ref()),
            self.spirit_gauge_glide.as_ref(),
            self.action_panels_glide.as_ref(),
            self.round_prompt_glide.as_ref(),
            self.ring_open_glide.as_ref(),
            self.surface_hold_glide.as_ref(),
            self.action_hud_close.as_ref().map(|c| &c.glide),
        ]
        .into_iter()
        .flatten()
        .any(|g| !g.settled())
    }

    /// One battle pass of the menu SM's pre-dispatch gate, on retail's pass
    /// grid rather than the tick's: `true` when this pass's state dispatch is
    /// skipped. The stepper returns non-zero on a pass that finds a record
    /// still live - in flight, or snapping onto its seat on this very pass -
    /// so the pass is gated when a glide was in flight as the last pass
    /// ended, though the port's per-vsync step may have landed it since
    /// (`0x801D0B2C..0x801D0BA4`). A staged battle (`_DAT_8007B64A != 0`)
    /// spends the first ungated pass after a gated one clearing the latch
    /// `ctx[+0x6B2]` (`0x801D0BA8..0x801D0BCC`).
    ///
    /// The menu SM runs every battle pass, ahead of the action SM
    /// (`jal 0x801D0748` at `0x80047014`, `jal 0x801E295C` at `0x80047048`),
    /// so the gate is read on every pass whichever SM owns the round; what
    /// it holds there is the flow byte's dispatch - at the round boundary,
    /// the next round's `0x14`.
    ///
    /// PORT: FUN_801D0748 (`0x801D0B2C..0x801D0BCC`, on the pass grid)
    pub fn step_pass_glide_gate(&mut self) -> bool {
        let gated = self.pass_glide_live;
        let latch_pass = !gated && self.stage_id != 0 && self.pass_glide_gated;
        self.pass_glide_gated = gated;
        self.pass_glide_live = self.tracked_glide_in_flight();
        gated || latch_pass
    }

    /// Whether the next battle tick's menu pass will leave without reading
    /// the pad (`World::battle_command_glide_gate`): a tracked glide is
    /// still in flight, or a staged battle owes its latch pass. What a pad
    /// script waits out before it presses on a freshly opened prompt.
    pub fn battle_command_pad_held(&self) -> bool {
        // No flow state runs under the battle-entry sweep: the frame driver
        // calls the battle tick only once its entry counter parks
        // (`FUN_80046A20`, `0x80046EF8`), so no press reaches a command
        // surface there. Nor is there one to reach until the open's hold has
        // let the flow to `0x14` ([`Self::battle_open_held`]).
        // REF: FUN_80046A20
        if self.battle_entry_sweeping() || self.round_open_pending {
            return true;
        }
        // The menu SM gated the pass this battle frame opened with, and the
        // ticks between passes stand on that answer
        // (`World::battle_command_glide_gate`).
        if self.menu_gate_held {
            return true;
        }
        [
            self.action_plaque_glide.as_ref(),
            self.target_plaque_glide.as_ref(),
            self.readout_bar_glide.as_ref(),
            self.message_bar_glide.as_ref(),
            self.message_banner.as_ref().and_then(|b| b.glide.as_ref()),
            self.spirit_gauge_glide.as_ref(),
            self.action_panels_glide.as_ref(),
            self.round_prompt_glide.as_ref(),
            self.ring_open_glide.as_ref(),
            self.surface_hold_glide.as_ref(),
            self.action_hud_close.as_ref().map(|c| &c.glide),
        ]
        .into_iter()
        .flatten()
        .any(|g| !g.settled())
            || (self.stage_id != 0
                && (self.widget_glide_return != 0 || self.widget_glide_latch != 0))
    }

    /// Backstop for a session that was already open when the flow byte moved
    /// onto the round-open `Begin | Run` prompt.
    ///
    /// Retail's `0x14` arm sets `ctx[+0x06] = 0x1E` before any member picks,
    /// and the ring (`0x28`) is only reached through it - so the prompt is a
    /// property of the **round**, not of the turn. The port reads that off
    /// [`legaia_engine_battle_menus::battle_flow::BattleFlowState::TurnPrompt`]: the round boundary
    /// parks the flow there and battle entry leaves it at `Idle`, and
    /// `World::open_battle_command` now builds the session **already on the
    /// prompt** in both cases. What is left for this pass is the one ordering
    /// it cannot cover - a session opened while the flow was elsewhere and
    /// still open when the boundary parks it here. A session reopened
    /// mid-round (a submenu backed out of) finds the flow on a window state
    /// and is left alone, which is where retail's own cancel arms land.
    ///
    /// An **ambushed** party never reaches here on its lost round: the
    /// `ctx[+0x290]` side lockout (`World::reseed_initiative`) zeroes every
    /// party key, so no party turn opens - retail's `0x0B -> 0xFE` jump in the
    /// port's own seating.
    ///
    /// REF: FUN_801D0748 (states 0x14 / 0x1E)
    pub fn arm_round_open_prompt(&mut self) {
        use legaia_engine_battle_menus::battle_flow::BattleFlowState;
        use legaia_engine_battle_menus::battle_input::CommandPhase;
        if self.flow != BattleFlowState::TurnPrompt {
            return;
        }
        // State `0x14`'s `0x1E` write is the battle tick's, which the frame
        // driver does not call under the battle-entry sweep (`0x80046EF8`):
        // the prompt - and its unfold glide - opens once the sweep is over.
        if self.battle_entry_sweeping() {
            return;
        }
        let no_escape = self.no_escape;
        if let Some(session) = self.command.as_mut()
            && matches!(session.phase, CommandPhase::Menu { .. })
        {
            session.no_escape = no_escape;
            session.phase = CommandPhase::RoundPrompt { cursor: 0 };
            self.start_round_prompt_glide();
        }
    }

    /// Open the retail-model **Arts command input** for `actor`: seed the
    /// AP pool from the acting character's AGL (retail `ctx+0x6DC` <-
    /// actor `+0x154`; [`legaia_engine_battle::arts_command_input::DEFAULT_POOL`] without
    /// stats), the four per-direction press costs (Left = the arm command
    /// `0x0C`, carrying the per-(character, weapon) `+0x74` byte from
    /// `World::battle_arm_costs`; the others at the favored base), and the
    /// Triangle arts-list page count from the caster's loaded art catalog.
    ///
    /// PORT: FUN_801D0748 (state 0x50 arm)
    /// REF: FUN_801D388C
    /// `true` while a party member owns the pad in the retail-model Arts
    /// command input. Retail parks the party **status plate off-screen**
    /// for the whole session (its draws move to `y = 230`, below the
    /// 228-line display window - `docs/subsystems/minigame-muscle-dome.md`
    /// § Arts command input), so a host's battle-HUD strip reads this and
    /// emits nothing while it holds.
    pub fn arts_input_active(&self) -> bool {
        self.arts_input.is_some()
    }

    /// The actor-table index of the party member entering commands, or
    /// `None` when no session is open. The party surface has two mutually
    /// exclusive forms - roster panels, and a full-width bar for the actor
    /// that owns the pad - so a host needs the *which*, not just the
    /// *whether*.
    pub fn arts_input_actor(&self) -> Option<u8> {
        self.arts_input.as_ref().map(|s| s.actor)
    }

    /// Stand the open arts entry's Triangle list on `page` with its window's
    /// slide counter at `slide` - a retail capture's list as its RAM holds
    /// it (`_DAT_8007B458 / 5`, `0x801F4E0A`). A no-op without an entry, or
    /// for a page the character's learned count does not reach.
    pub fn seat_arts_list(&mut self, page: u8, slide: u8) {
        use legaia_engine_battle::arts_command_input::ARTS_LIST_SLIDE_MAX;
        let Some(s) = self.arts_input.as_mut() else {
            return;
        };
        if page >= s.list_pages {
            return;
        }
        s.list_page = Some(page);
        s.list_row_page = page;
        s.list_slide = slide.min(ARTS_LIST_SLIDE_MAX);
    }

    /// Step the window an ended entry left on screen one command-flow frame
    /// ([`legaia_engine_battle::arts_command_input::ArtsListWindow::step`]).
    pub fn step_arts_list_window(&mut self) {
        let step = self.anim_pass_vsyncs;
        if let Some(w) = self.arts_list_window.as_mut()
            && !w.step(step)
        {
            self.arts_list_window = None;
        }
    }

    /// Where the Spirit turn's AP bar and AP plate sit relative to their rest
    /// seats while their raise glide runs (`legaia_engine_battle_loop::battle_state::BattleState::spirit_gauge_glide`):
    /// `(bar dy, plate dx)` in stage pixels, `(0, 0)` once landed. The bar
    /// rises from `y = 234` onto `192` and the plate slides from `x = 328`
    /// onto `208` (placement records `0x0F` / `0x52`, walked by
    /// `FUN_801D9BBC`).
    pub fn spirit_gauge_glide_offsets(&self) -> (i32, i32) {
        use legaia_engine_battle_vm::battle_commit_log::LogLaunch;
        // The teardown's closing launch sends both back the way they came
        // (`FUN_801D8DE8(0x0F, 1)` / `(0x52, 1)` at `0x801E61DC..0x801E61E8`).
        if let Some(c) = self.closing_spirit_gauge() {
            return (c.offset(234, 192), c.offset(328, 208));
        }
        let g = self.spirit_gauge_glide.as_ref();
        (
            LogLaunch::seat_dy(g, 234, 192),
            LogLaunch::seat_dy(g, 328, 208),
        )
    }

    /// The teardown's closing launch while it carries a Spirit actor's AP
    /// bar and plate out ([`crate::battle_state::ActionHudClose::spirit`]).
    pub fn closing_spirit_gauge(&self) -> Option<&crate::battle_state::ActionHudClose> {
        self.action_hud_close
            .as_ref()
            .filter(|c| c.spirit.is_some() && c.in_flight().is_some())
    }
}

/// The sub-draw step the menu SM runs on the `ctx[+0x06]` edge `prev ->
/// next`, read off each arm's `jal 0x801D388C` in `FUN_801D0748`; `None`
/// for an edge whose step depends on more than the two states (the commit
/// arms name theirs through [`BattleState::start_surface_glide`]) or that
/// the port does not raise.
///
/// | Edge | Step | Site |
/// |---|---|---|
/// | `0x1E` -> `0x32` | `3` | `0x801D1128` |
/// | `0x32` -> `0x1E` | `4` | `0x801D1128` (`a0 = 4` in the branch's slot) |
/// | `0x28` -> `0x1E` | `2` | `0x801D11E0` |
/// | `0x28` -> `0x3C` / `0x46` | `5` / `7` | `0x801D13F0` / `0x801D14C8` |
/// | `0x3C` -> `0x28` / `0x46` -> `0x28` | `6` / `8` | `0x801D1278` / `0x801D1BE0` |
/// | `0x28` -> `0x78` / `0x5A` / `0x50` | `0x2A` / `0x30` / `9` | `0x801D31D8` / `0x801D161C` / `0x801D1658` |
/// | `0x78` -> `0x28` / `0x50` / `0x5A` | `0x2B` / `0x2C` / `0x2D` | `0x801D1718` / `0x801D1740` / `0x801D179C` |
/// | `0x50` -> `0x5A` | `0xC` | `0x801D202C`, `0x801D20B4` |
/// | `0x50` -> `0x28` / `0x78` | `0xA` / `0x2F` | `0x801D21AC` |
/// | `0x5A` -> `0x28` / `0x50` / `0x78` (cancel) | `0x31` / `0xF` / `0x2E` | `0x801D2380` / `0x801D23D4` / `0x801D23B8` |
/// | `0x3C` -> `0x5B` / `0x5D` / `0x64` / `0x66` | `0x12` / `0x12` / `0x16` / `0x1D` | `0x801D1958`, the shared `0x801D2D1C` |
/// | `0x5B` / `0x5D` -> `0x3C` | `0x13` | `0x801D257C` |
/// | `0x64` -> `0x3C` | `0x17` | the `0x64` cancel |
/// | `0x46` -> `0x5C` / `0x5E` / `0x65` / `0x67` | `0x19` / `0x19` / `0x1B` / `0x1F` | `0x801D1CCC`, `0x801D1D74`, the shared `0x801D2D1C` |
/// | `0x5C` / `0x5E` -> `0x46` | `0x1A` | `0x801D2710`, `0x801D28E4` |
/// | `0x65` / `0x67` -> `0x46` | `0x1C` | `0x801D2B74`, `0x801D2F24` |
/// | `0x66` -> `0x3C` | `0x1E` | `0x801D2DE4` |
/// | `0x6E` -> `0x28` / `0x1E` | `0x21` / `0x28` | `0x801D3088` / `0x801D30DC` |
/// | `0x1E` -> `0x6E` | `0x27` | `0x801D10AC` |
///
/// REF: FUN_801D0748
pub fn surface_step_for_edge(
    prev: legaia_engine_battle_menus::battle_flow::BattleFlowState,
    next: legaia_engine_battle_menus::battle_flow::BattleFlowState,
) -> Option<u8> {
    use legaia_engine_battle_menus::battle_flow::BattleFlowState as F;
    Some(match (prev, next) {
        (F::TurnPrompt, F::EscapePrompt) => 3,
        (F::EscapePrompt, F::TurnPrompt) => 4,
        (F::CategoryMenu, F::TurnPrompt) => 2,
        (F::CategoryMenu, F::ItemWindow) => 5,
        (F::ItemWindow, F::CategoryMenu) => 6,
        (F::CategoryMenu, F::MagicWindow) => 7,
        (F::MagicWindow, F::CategoryMenu) => 8,
        (F::CategoryMenu, F::AttackModePrompt) => 0x2A,
        (F::CategoryMenu, F::TargetSelect) => 0x30,
        (F::CategoryMenu, F::ArtsCommandEntry) => 9,
        (F::AttackModePrompt, F::CategoryMenu) => 0x2B,
        (F::AttackModePrompt, F::ArtsCommandEntry) => 0x2C,
        (F::AttackModePrompt, F::TargetSelect) => 0x2D,
        (F::ArtsCommandEntry, F::TargetSelect) => 0xC,
        (F::ArtsCommandEntry, F::CategoryMenu) => 0xA,
        (F::ArtsCommandEntry, F::AttackModePrompt) => 0x2F,
        (F::TargetSelect, F::CategoryMenu) => 0x31,
        (F::TargetSelect, F::ArtsCommandEntry) => 0xF,
        (F::TargetSelect, F::AttackModePrompt) => 0x2E,
        (F::ItemWindow, F::ItemEnemyTarget | F::ItemAllEnemies) => 0x12,
        (F::ItemWindow, F::TargetConfirm) => 0x16,
        (F::ItemWindow, F::ItemAllAllies) => 0x1D,
        (F::ItemEnemyTarget | F::ItemAllEnemies, F::ItemWindow) => 0x13,
        (F::TargetConfirm, F::ItemWindow) => 0x17,
        (F::ItemAllAllies, F::ItemWindow) => 0x1E,
        (F::MagicWindow, F::SpellEnemyTarget | F::SpellAllEnemies) => 0x19,
        (F::MagicWindow, F::SpellAllyTarget) => 0x1B,
        (F::MagicWindow, F::SpellAllAllies) => 0x1F,
        (F::SpellEnemyTarget | F::SpellAllEnemies, F::MagicWindow) => 0x1A,
        (F::SpellAllyTarget | F::SpellAllAllies, F::MagicWindow) => 0x1C,
        (F::CommitBegin, F::CategoryMenu) => 0x21,
        (F::CommitBegin, F::TurnPrompt) => 0x28,
        (F::TurnPrompt, F::CommitBegin) => 0x27,
        _ => return None,
    })
}
