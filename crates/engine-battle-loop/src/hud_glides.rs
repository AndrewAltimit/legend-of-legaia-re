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
    /// SM dispatches nothing until they have (`0x801D0B2C`). The port draws
    /// these surfaces at rest, so what it keeps of the glide is the hold.
    /// [`Self::set_battle_flow`] raises it on every edge into a surface.
    ///
    /// PORT: FUN_801D388C (the shared tail's spawn loop, the hold it leaves)
    pub fn start_surface_hold(&mut self) {
        use legaia_engine_battle_vm::battle_commit_log::LogLaunch;
        self.surface_hold_glide = Some(LogLaunch::new(false));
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
        }
        if let Some(c) = self.action_hud_close.as_mut() {
            c.glide.elapsed = c.glide.total;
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
