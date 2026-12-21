//! The command-flow byte and the sparring tutorial's prompt boxes: the
//! flow state the HUD and the tutorial read, the lesson groups the flow
//! changes queue, and the sparring caption.

use crate::battle_state::BattleState;
use legaia_engine_battle::battle_sideband as sb;
use legaia_engine_battle::battle_tutorial::{BattleTutorial, BattleTutorialScript, TutorialLesson};
use legaia_engine_battle_menus::battle_flow::{ActiveTutorialBox, BattleFlowState};

impl BattleState {
    /// The sparring fight past its completion tail: the prompt machine's
    /// countdown (phase `2`, `ctx[+0x6B4] != 0` with the flow closed at
    /// `ctx[+0x06] = 0xC8`) or the teardown staging (phase `3`) owns the
    /// frame. Retail runs neither battle state machine through it: the flow
    /// byte `0xC8` is no `FUN_801D0748` case and the hook holds it
    /// (`ctx[+0x6B0] = 1`), and the action SM only runs off the command
    /// flow's `0xFF` (`0x80047024..0x8004702C`).
    pub fn sparring_closing(&self) -> bool {
        self.stage_id == sb::STAGE_SPARRING
            && (self.sideband.phase >= 3 || self.tutorial.as_ref().is_some_and(|t| t.finished))
    }

    /// Queue the sparring caption - `IntroCaption`'s host half: the caption
    /// string `0x80078CB4` behind HUD element `0x5A`, carried on the tutorial
    /// box queue (both hosts draw it framed and text-measured) at the retail
    /// frame's placement, the emitter's style `9` corner. The side-band's own
    /// timer dismisses it, so the box never ages itself out.
    ///
    /// A world with no caption text (no disc) skips the hold outright rather
    /// than showing an empty window.
    pub fn raise_sparring_caption(&mut self) {
        use legaia_engine_battle::battle_tutorial::{
            SPARRING_CAPTION_FRAMES, SPARRING_CAPTION_RECT, SPARRING_CAPTION_STYLE,
        };
        use legaia_engine_battle_menus::battle_flow::ActiveTutorialBox;
        let Some(text) = self
            .ui_strings
            .get(legaia_ui_formats::battle_ui_strings::BattleUiLabel::SparringIntro)
            // The SCUS string carries the text engine's `'|'` hard break; the
            // box queue holds newlines (`ActiveTutorialBox::text`), and its
            // line count sizes the rect - left as `'|'` the two-line caption
            // registered a one-line box, 14 px short and 14 px low.
            .map(|s| s.replace('|', "\n"))
        else {
            self.sideband.phase = 2;
            self.sideband.hold = 0;
            return;
        };
        let group = self.next_battle_tutorial_group();
        self.tutorial_boxes.push_back(ActiveTutorialBox {
            text,
            style: SPARRING_CAPTION_STYLE,
            waits_for_input: false,
            frames_remaining: SPARRING_CAPTION_FRAMES,
            group,
            any_press_dismisses: true,
            // HUD element `0x5A`'s own placement record, not a measured box.
            placed: Some(SPARRING_CAPTION_RECT),
            stands: false,
        });
    }

    /// Install the disc-read prompt corpus. Text only - this does **not** arm
    /// anything, because in retail nothing about having the strings decides
    /// whether the tutorial runs.
    ///
    /// Hosts call this once the PROT index is open (the engine does it at
    /// scene entry via `SceneHost::ensure_battle_tutorial_script`), and the
    /// arming then comes from the disc's own condition - see
    /// `World::take_battle_tutorial_arm`. A world with no script still arms
    /// normally; it just resolves no box text and so shows nothing.
    pub fn set_battle_tutorial_script(&mut self, script: BattleTutorialScript) {
        self.tutorial_script = script;
    }

    /// Force the sparring tutorial onto the next `World::enter_battle`,
    /// regardless of the disc condition, and install `script`.
    ///
    /// This is a **debug affordance**, not the port of anything: it exists so
    /// a host can reach the prompt machine in one run without playing to the
    /// Tetsu spar. The faithful path is `World::take_battle_tutorial_arm`,
    /// which needs nothing from the host.
    pub fn prime_battle_tutorial(&mut self, script: BattleTutorialScript) {
        self.tutorial_script = script;
        self.tutorial_pending = true;
    }

    /// Arm the sparring tutorial right now, using the already-primed script.
    /// Called by `World::enter_battle` when a tutorial battle was primed;
    /// hosts and tests can call it directly.
    pub fn arm_battle_tutorial(&mut self) {
        self.tutorial = Some(BattleTutorial::new());
        self.stage_id = legaia_engine_battle::battle_tutorial::TUTORIAL_STAGE_ID;
        self.tutorial_pending = false;
        self.tutorial_boxes.clear();
        self.clear_tutorial_standing();
        self.flow = BattleFlowState::Idle;
    }

    /// `true` while a tutorial box is on screen. The battle loop parks on this
    /// (retail `ctx[+0x6B2]`).
    pub fn battle_tutorial_box_up(&self) -> bool {
        !self.tutorial_boxes.is_empty()
    }

    /// The box currently on screen, if any: the queue's head, or with the
    /// queue empty the standing prompt
    /// (`legaia_engine_battle_loop::battle_state::BattleState::tutorial_standing`). Hosts park the
    /// HUD surfaces a box covers on it.
    pub fn battle_tutorial_box(&self) -> Option<&ActiveTutorialBox> {
        self.tutorial_boxes
            .front()
            .or(self.tutorial_standing.as_ref())
            .or(self.tutorial_standing_wait.as_ref())
    }

    /// Every box on screen this frame: the standing prompts in text-actor
    /// key order (key `1`, then key `2`, which the list walker draws over
    /// it), then the **front group** of the queue (the sparring caption, the
    /// battle-open banner).
    ///
    /// One retail hook dispatch registers all of its boxes at once - the
    /// lesson intro at the top and its explainer at the bottom share the
    /// frame at `Begin | Run` - and each is its own text actor, so a host
    /// draws every one of them, not one.
    pub fn battle_tutorial_boxes_on_screen(&self) -> impl Iterator<Item = &ActiveTutorialBox> + '_ {
        let group = self.tutorial_boxes.front().map(|b| b.group);
        self.tutorial_standing
            .iter()
            .chain(self.tutorial_standing_wait.iter())
            .chain(
                self.tutorial_boxes
                    .iter()
                    .take_while(move |b| Some(b.group) == group),
            )
    }

    /// `FUN_800355F0` over the tutorial's text actors: both standing prompts
    /// and any emission still waiting to register.
    pub fn clear_tutorial_standing(&mut self) {
        self.tutorial_standing = None;
        self.tutorial_standing_wait = None;
        self.tutorial_boxes_due.clear();
        self.tutorial_rewind_due = false;
    }

    /// Register a box under its text-actor key: a self-dismissing style is
    /// key `1`, a "waiting" style key `2`, and a registration reuses the
    /// node its key already holds (`FUN_8003541C`'s compare at
    /// `0x80035520`).
    ///
    /// PORT: FUN_8003541C (the key-sorted node reuse, for the 967 prompts)
    pub fn register_tutorial_box(&mut self, b: ActiveTutorialBox) {
        if b.waits_for_input {
            self.tutorial_standing_wait = Some(b);
        } else {
            self.tutorial_standing = Some(b);
        }
    }

    /// Register the last dispatch's boxes ([`Self::tutorial_boxes_due`]):
    /// the hook's first unsuppressed pass after the state's glide. The
    /// caller decides the pass - the menu SM reading its pad again
    /// (`BattleState::battle_command_pad_held` clear).
    pub fn register_due_tutorial_boxes(&mut self) {
        for b in std::mem::take(&mut self.tutorial_boxes_due) {
            self.register_tutorial_box(b);
        }
    }

    /// The wrong choice's exit, on the first pass after its surface has
    /// landed: register the refusal's prompt and start the countdown that
    /// holds the surface on screen. Returns whether one was due.
    ///
    /// The hook dispatches with the glide stepper's return at `0`, and
    /// `FUN_801F7628` raises the hold and clears the pad masks in the same
    /// call, so the refused surface never reads a press of its own.
    ///
    /// REF: FUN_801F6B70, FUN_801F7628
    pub fn arm_due_tutorial_rewind(&mut self) -> bool {
        if !std::mem::take(&mut self.tutorial_rewind_due) {
            return false;
        }
        self.register_due_tutorial_boxes();
        if let Some(tut) = self.tutorial.as_mut() {
            tut.arm_countdown();
        }
        // `FUN_801F7628`: `ctx[+0x884]`, the parked press, goes with the masks.
        self.command_pad_buffer = None;
        true
    }

    /// The next free dispatch group id for the box queue.
    pub fn next_battle_tutorial_group(&self) -> u32 {
        self.tutorial_boxes
            .back()
            .map_or(0, |b| b.group.wrapping_add(1))
    }

    /// The lesson the sparring fight is currently teaching, when armed.
    pub fn battle_tutorial_lesson(&self) -> Option<TutorialLesson> {
        self.tutorial.as_ref().map(BattleTutorial::lesson)
    }

    /// Move the command flow to `next`, dispatching the tutorial hook on a
    /// change. Returns `true` when the hook took the rewind exit. The caller
    /// opens the surface all the same: it stands under the refusal's prompt
    /// for the countdown, and the Cancel press the countdown ends on backs
    /// the player out of it ([`Self::arm_due_tutorial_rewind`]).
    ///
    /// The latch clear on entry is retail `0x801F71E8`; the dispatch is
    /// `FUN_801F6B70`.
    pub fn set_battle_flow(&mut self, next: BattleFlowState) -> bool {
        if self.flow == next {
            return false;
        }
        let prev = std::mem::replace(&mut self.flow, next);
        // Every `ctx[+0x06]` edge into a surface runs a sub-draw step, and
        // each step's records glide: the pad is not read until they land.
        // REF: FUN_801D0748 (each `jal 0x801D388C`, the gate at `0x801D0B2C`)
        if next != BattleFlowState::Idle {
            match crate::hud_glides::surface_step_for_edge(prev, next) {
                // A step the arm that moved the byte already named (a
                // commit's) stands.
                _ if self.surface_step_pinned => self.start_surface_hold(),
                Some(step) => self.start_surface_glide(step),
                None => self.start_surface_hold(),
            }
        }
        self.surface_step_pinned = false;
        // An aborted entry's chips leave only on the abort's own steps.
        if !matches!(self.surface_step, Some(0x0A | 0x2F)) {
            self.arts_input_closing = None;
        }
        // A cancelled window's records leave on the cancel's own step.
        if self.surface_step != Some(6) {
            self.item_menu_closing = None;
        }
        if self.surface_step != Some(8) {
            self.spell_menu_closing = None;
        }
        let Some(tut) = self.tutorial.as_mut() else {
            return false;
        };
        // Entering a state re-arms the one-shot latch (retail 0x801F71E8), so
        // this state's hook gets exactly one dispatch.
        tut.enter_flow_state();
        if next != BattleFlowState::Idle {
            self.drain_tutorial_on_step();
        }
        // The edge's emission replaces one still waiting on the last
        // state's glide: retail's hook only ever dispatches the state the
        // flow stands on once the stepper returns `0`.
        self.tutorial_boxes_due.clear();
        self.tutorial_rewind_due = false;
        self.dispatch_battle_tutorial(next)
    }

    /// The text-actor drain the edge's sub-draw step runs: `FUN_801D388C`
    /// reads its step's anim byte (`lbu v1,0x1(s0)` at `0x801D4BB8`) and
    /// for `1` or `3` calls `FUN_801D99BC`, whose `FUN_800355F0`
    /// (`0x801D9A24`) frees every node on the list - the tutorial's standing
    /// prompts with the widgets. Anim `2` (`FUN_801D9AE8`) frees only the
    /// widget handles, and `0` nothing, so a prompt stands across those
    /// steps (the arts entry's confirm `0x50 -> 0x5A`, step `0xC`). An edge
    /// whose step the port does not name takes the common anim `1`.
    ///
    /// Entering the target cursor also lets go of key `1`: the hook's
    /// suppressed path frees keys `0` and `1` at flow `0x5A` while the
    /// latch is up (`0x801F71BC..0x801F71D8`), which is the cursor's entry
    /// glide after the arts entry's prompt.
    ///
    /// REF: FUN_801D388C, FUN_801D99BC, FUN_801F6B70
    fn drain_tutorial_on_step(&mut self) {
        use legaia_engine_battle::battle_hud_state::SUBDRAW_TABLE;
        let anim = self
            .surface_step
            .and_then(|s| SUBDRAW_TABLE.get(usize::from(s)))
            .map_or(1, |row| row.0);
        if matches!(anim, 1 | 3) {
            self.clear_tutorial_standing();
        } else if self.flow == BattleFlowState::TargetSelect {
            self.tutorial_standing = None;
        }
    }

    /// The completion tail on a frame with no flow edge (the side-band's
    /// per-frame hook call): queue the sign-off box it emits.
    pub fn run_sparring_completion_tail(&mut self) {
        let Some(mut tut) = self.tutorial.take() else {
            return;
        };
        let mut tick = legaia_engine_battle::battle_tutorial::TutorialTick::default();
        tut.completion_tail(&mut tick);
        self.tutorial = Some(tut);
        // The tail runs inside the hook call itself, suppressed or not, so
        // its sign-off registers on the spot.
        self.queue_tutorial_boxes(&tick.emission);
        self.register_due_tutorial_boxes();
    }

    /// Stage one dispatch's boxes for registration
    /// ([`Self::tutorial_boxes_due`]). They join the standing prompts,
    /// never the box queue: no 967 prompt holds the battle.
    pub fn queue_tutorial_boxes(
        &mut self,
        emission: &legaia_engine_battle::battle_tutorial::TutorialEmission,
    ) {
        for b in &emission.boxes {
            let Some(text) = self.tutorial_script.text(b.message) else {
                // No disc text for this VA - skip it rather than showing a
                // placeholder. A host booted without a disc shows no boxes.
                continue;
            };
            let waits_for_input = b.placement().is_some_and(|p| p.waits_for_input);
            self.tutorial_boxes_due.push(ActiveTutorialBox {
                stands: true,
                text: text.to_string(),
                style: b.style,
                waits_for_input,
                frames_remaining: 0,
                group: 0,
                any_press_dismisses: false,
                placed: None,
            });
        }
    }

    /// Run one hook dispatch for `state` and queue the resulting boxes.
    pub fn dispatch_battle_tutorial(&mut self, state: BattleFlowState) -> bool {
        let Some(mut tut) = self.tutorial.take() else {
            return false;
        };
        let tick = tut.tick(state.raw());
        let rewind = tick.emission.rewind;
        // Every wrong-lesson exit calls `FUN_801F7628` (`0x801F7184` and its
        // siblings): the `ctx[+0x6B4]` countdown holds the command flow
        // until it runs out or a press lands. It starts where the hook would
        // dispatch, once the surface has landed.
        self.tutorial_rewind_due = rewind;
        self.queue_tutorial_boxes(&tick.emission);
        // The completion tail closes the command flow (`ctx[+0x06] = 0xC8`):
        // no menu pass follows to register on, so its prompt goes up now.
        if tick.battle_over {
            self.register_due_tutorial_boxes();
        }
        // The completion tail (`tick.battle_over`) wrote ctx[0x06] = 0xC8 /
        // ctx[0x07] = 0xFF and armed the `ctx[+0x6B4]` countdown. The machine
        // stays armed: its per-frame countdown (the side-band's phase-2 hook,
        // `World::tick_battle_sideband`) is what ends the fight, and the
        // closed command flow never raises another hook state.
        self.tutorial = Some(tut);
        rewind
    }

    /// Recompute the flow state from `phase` plus the live submenus, and
    /// dispatch the hook on a change. `phase` is passed in rather than read off
    /// `legaia_engine_battle_loop::battle_state::BattleState::command` because the command flow drives its session
    /// detached from the World for the frame.
    pub fn sync_battle_flow(
        &mut self,
        phase: Option<&legaia_engine_battle_menus::battle_input::CommandPhase>,
    ) -> bool {
        use legaia_engine_battle_menus::battle_flow::{BattleMenuKind, flow_state_for};

        let menu = if self.item_menu.is_some() {
            BattleMenuKind::Item
        } else if self.spell_menu.is_some() {
            BattleMenuKind::Magic
        } else if self.arts_menu.is_some() || self.arts_input.is_some() {
            BattleMenuKind::Arts
        } else {
            BattleMenuKind::None
        };
        let next = flow_state_for(phase, menu);
        self.set_battle_flow(next)
    }

    /// Run the commit hook (flow state `110`) for a resolution that commits
    /// `category` (the retail `actor[+0x1DE]` byte). Returns `true` when the
    /// tutorial rejected it. The commit goes through to the `Begin` /
    /// `Reselect` screen either way, as retail's does; a rejection ends in the
    /// Cancel press that is that screen's `Reselect`.
    ///
    /// On acceptance the lesson is marked due to advance; the bump lands at the
    /// next turn start so this validator kept the lesson it validated against.
    pub fn battle_tutorial_commit(&mut self, category: u8) -> bool {
        if self.tutorial.is_none() {
            return false;
        }
        if let Some(tut) = self.tutorial.as_mut() {
            tut.inputs.action_category = category;
        }
        let rewind = self.set_battle_flow(BattleFlowState::CommitBegin);
        if !rewind && let Some(tut) = self.tutorial.as_mut() {
            let expected = tut.lesson().expected_action_category();
            if expected == Some(category) {
                tut.pending_advance = true;
            }
        }
        rewind
    }
}
