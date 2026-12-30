//! The encounter roll per field step, the battle intro tick, the holds it
//! places on the field, and the hand-off into and out of battle.

use super::*;
use legaia_engine_mode::mode::SceneMode;

/// Vsyncs a retail encounter's controller jolt lasts: the game-mode-`8`
/// window between the entity SM's `0xFF` stores and the intro overlay's
/// first zeroing (PCSX-Redux capture of `rim_elm_queen_bee_battle`, both
/// words `0xFF` for six vsyncs before mode `9`).
pub const ENCOUNTER_JOLT_VSYNCS: u8 = 6;

/// The mode-`8` window's tick on which the intro init's audio half runs:
/// the third, retail's `T + 3` (the battle music timeline in
/// `docs/subsystems/audio.md`). The init's key-offs (`0x801CE974`,
/// `0x801CE994`, `0x801CEB6C`) precede its display capture and mask-bit loop
/// (the `jal`s from `0x801CEB74` on), which take the rest of the window.
pub const INTRO_INIT_AUDIO_TICK: u8 = 2;

/// Ticks a walked roll leads its load window by: the roll's own frame, and
/// the next, on which the encounter SM's state `1` arm (`FUN_801DA51C`,
/// `0x801DA5C0..0x801DA724`) copies the formation and stores mode `8` - the
/// frame retail's per-vsync logs first read mode `8` on. The mode-`8`
/// handler runs on the frame after the store.
pub const INTRO_STORE_LEAD_TICKS: u8 = 2;

/// The display's side of the mode-`8` window ([`World::intro_picture`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntroPicture {
    /// The frame is drawn as any other.
    Live,
    /// Drawn, and the last one that is: the next tick may open the window.
    Keep,
    /// The display holds the last frame drawn.
    Held,
    /// The style runs. It holds that frame too until it has drawn
    /// (`BattleIntro::field_held`).
    Style,
}

impl World {
    /// Field-step trigger. Engines call this once per "the player walked
    /// one map cell" (typically when the player actor's grid coord moves)
    /// to advance the encounter tracker. Returns `true` if a battle
    /// transition was triggered this step.
    ///
    /// The method is a no-op when no [`legaia_engine_battle::encounter::EncounterSession`]
    /// is installed, when the session is not in `Idle`, or when the world
    /// is not in [`SceneMode::Field`].
    pub fn on_field_step(&mut self) -> bool {
        if !matches!(self.mode, SceneMode::Field) {
            return false;
        }
        // Scripted/forced formation (install_man_formation /
        // install_encounter_from_record): a one-shot override that fires on this
        // step regardless of any per-region random tracker. Retail copies the
        // carrier's `entity[+0x94]` formation into the battle cell independent of
        // the random-roll path (`FUN_801D9E1C`), so a 0%-random scene still
        // starts the scripted fight. Drive the forced 0xFF session directly and
        // consume the flag.
        if self.encounters.scripted_formation_pending {
            self.encounters.scripted_formation_pending = false;
            let rng = self.next_rng();
            return match self.encounters.session.as_mut() {
                Some(session) => {
                    // Retail's scripted path bypasses the rate math entirely;
                    // keep the forced 0xFF-rate roll free of the accessory /
                    // status modifiers (a >>1 would halve a forced trigger).
                    session.tracker_mut().set_rate_modifiers(Default::default());
                    session.on_step(rng)
                }
                None => {
                    log::error!(
                        "encounter: a scripted formation was armed for scene '{}' but no encounter \
                         session is installed - the scripted fight is lost",
                        self.active_scene_label
                    );
                    false
                }
            };
        }
        // An expansion pack that owns this scene's encounter rate rolls in
        // place of both retail paths below.
        if let Some(fired) = self.expansion_encounter_step() {
            return fired;
        }
        // Per-region path: when a field region tracker is installed, the
        // player's active region (rate increment + formation-range pick)
        // drives the roll (`FUN_801D9E1C`) instead of the session's
        // aggregated mean rate. The session still owns the transition /
        // grace SM, so only roll while it is `Idle` (mirroring
        // [`legaia_engine_battle::encounter::EncounterSession::on_step`]'s own gate) and feed
        // a trigger through [`legaia_engine_battle::encounter::EncounterSession::trigger_with`].
        // REF: FUN_801D9E1C (ported in legaia_engine_battle::region_encounter)
        if self.terrain.region_tracker.is_some() {
            // The region roll owns the rate AND the formation pick; the
            // session owns nothing but the frames between trigger and battle.
            // A host that dropped the session after scene entry (the New Game
            // reset is one) must not therefore silently swallow every roll:
            // the region tracker consumes RNG, latches its anti-repeat and
            // re-seeds its counter on a trigger, so a discarded roll is a
            // fight that happened and then didn't. Re-install the bare
            // bracket instead.
            if self.encounters.session.is_none() {
                self.install_encounter_bracket();
            }
            let idle = self.encounters.session.as_ref().is_none_or(|s| {
                matches!(
                    s.phase(),
                    legaia_engine_battle::encounter::EncounterPhase::Idle
                )
            });
            if !idle {
                return false;
            }
            let Some(slot) = self.player_actor_slot else {
                return false;
            };
            let (wx, wz) = match self.actors.get(slot as usize) {
                Some(a) => (a.move_state.world_x, a.move_state.world_z),
                None => return false,
            };
            // Take the tracker out so the RNG closure can borrow `self`
            // (same borrow-window pattern as `live_world_map_tick`).
            let mut tracker = self.terrain.region_tracker.take().expect("is_some checked");
            tracker.set_modifiers(self.encounter_rate_modifiers());
            // Re-run the scene's condition walk against the live story-flag
            // bank before rolling. Retail does this every step, and it is not
            // cosmetic: a scene's regions are several story-state variants
            // laid end to end, so the group choice decides which rates,
            // formations and backdrop the step can see at all.
            tracker.select_group(|flag| self.encounter_condition_flag_test(flag));
            // The reader's battle-setup half runs on every step that lands in
            // a region, before - and regardless of - the roll.
            self.store_region_setup_at(tracker.table(), wx, wz);
            // The Incense window (`_DAT_8007B600`) skips the roll outright
            // while it is non-zero - `lw v0,-0x4a00(v0)` / `bne v0,zero` at
            // `0x801DA174`, after the setup half and before the rate scale,
            // so the step counter does not move either.
            if self.locomotion.walk_regen_window != 0 || self.encounter_roll_held() {
                self.terrain.region_tracker = Some(tracker);
                return false;
            }
            tracker.set_rate_permille(self.run_encounter_rate_permille());
            let roll = tracker.on_step(wx, wz, || self.next_rand());
            // Per-step roll diagnostics (trace level; off in normal runs):
            // which tile the step landed on and how far the region counter
            // has drained. A step outside every region logs no counter
            // movement - the signature of "walking where nothing rolls".
            log::trace!(
                "field step at ({wx}, {wz}): region counter {}",
                tracker.counter()
            );
            self.encounters.step_counter = tracker.counter();
            self.encounters.last_formation = tracker.last_formation();
            self.terrain.region_tracker = Some(tracker);
            return match roll {
                Some(r) => {
                    let er = legaia_engine_battle::encounter::EncounterRoll {
                        formation_id: r.formation_id as u16,
                        row_index: r.formation_id as usize,
                        roll_q8: 0,
                    };
                    // An expansion pack's encounter override picks the fight.
                    let er = self.expansion_substitute_roll(er);
                    // The run rules' randomizer redraws the fight's seats.
                    let er = self.run_rules_substitute_roll(er);
                    log::info!(
                        "encounter: region roll in '{}' at ({wx}, {wz}) -> formation row {}",
                        self.active_scene_label,
                        r.formation_id
                    );
                    match self.encounters.session.as_mut() {
                        Some(s) => s.trigger_with(er),
                        None => {
                            // Unreachable: the bracket is installed above.
                            log::error!(
                                "encounter: region roll dropped - no session sink after the \
                                 bracket install"
                            );
                            false
                        }
                    }
                }
                None => false,
            };
        }
        // Same Incense and engaged gates on the mean-rate stand-in (see the
        // region arm).
        if self.locomotion.walk_regen_window != 0 || self.encounter_roll_held() {
            return false;
        }
        let rng = self.next_rng();
        let modifiers = self.encounter_rate_modifiers();
        if self.expansion_substitutes_rolls() || self.run_rules_rerolls_encounters() {
            // The session's own `on_step`, opened up so the pack's override
            // can pick the rolled fight before the transition is armed.
            let roll = match self.encounters.session.as_mut() {
                Some(s)
                    if matches!(
                        s.phase(),
                        legaia_engine_battle::encounter::EncounterPhase::Idle
                    ) =>
                {
                    s.tracker_mut().set_rate_modifiers(modifiers);
                    s.tracker_mut().on_step(rng)
                }
                _ => None,
            };
            let Some(roll) = roll else {
                return false;
            };
            let roll = self.expansion_substitute_roll(roll);
            let roll = self.run_rules_substitute_roll(roll);
            return self
                .encounters
                .session
                .as_mut()
                .is_some_and(|s| s.trigger_with(roll));
        }
        match self.encounters.session.as_mut() {
            Some(session) => {
                session.tracker_mut().set_rate_modifiers(modifiers);
                session.on_step(rng)
            }
            None => false,
        }
    }

    /// Per-frame tick of the encounter session timers. Drives the
    /// `Transition` and `Grace` countdowns, and - while the session is in
    /// `Transition` - the field-to-battle intro state machine.
    ///
    /// A transition opens on retail's game mode `8`: the mode-table handler
    /// `FUN_80025E68` copies (or loads) the intro overlay, runs `FUN_8003DE7C`
    /// and calls the init `FUN_801CE8CC`, whose last act stores mode `9`; the
    /// transition entity first ticks on the frame after. Nothing else runs in
    /// that window - no field frame, no entity tick, no countdown - and the
    /// display holds the field's last frame. Three PCSX-Redux captures (the
    /// Queen Bee ambush and two `retona_field_card_boot` intros, a scatter and
    /// a shatter) read the window as [`ENCOUNTER_JOLT_VSYNCS`] vsyncs, the
    /// span the encounter jolt covers. The world holds the session for those
    /// ticks before its first transition frame
    /// ([`Self::hold_intro_load`]).
    pub fn tick_encounter(&mut self) {
        if self.hold_intro_load() {
            return;
        }
        if let Some(session) = self.encounters.session.as_mut() {
            session.tick_frame();
        }
        self.tick_battle_intro();
    }

    /// Retail's mode word reads `8` or `9`: the encounter's load window or its
    /// spin. The scene mode here stays the field's across both, so what retail
    /// gates on the word (the cue drainer's voice count, an emitter's key-on)
    /// asks this beside it.
    pub fn in_battle_intro(&self) -> bool {
        self.battle.intro.is_some() || self.encounters.intro_load_hold.is_some()
    }

    /// The field score is off for a fight that is starting and has not begun
    /// yet ([`Self::key_field_bgm_off_for_intro`]).
    pub fn field_music_off_for_intro(&self) -> bool {
        self.audio.bgm_keyed_off_for_intro
    }

    /// What the display shows of the field while an encounter opens.
    ///
    /// Retail's frame pacer `FUN_80016B6C` puts the page drawn last on screen
    /// (`PutDispEnv` at `0x80017230`) and then draws this pass's table into
    /// the other page (`DrawOTag` at `0x80017288`). The pass that stores mode
    /// `8` is drawn like any other, but the intro's init `FUN_801CE8CC` runs
    /// before the next flip: it copies the page on screen over the one just
    /// drawn (`MoveImage` at `0x801CEBC8`, the page picked by the parity word
    /// `_DAT_8007B74C`) and stores that page for its styles. So the picture
    /// of the pass before the store stays on screen through the load window,
    /// and it is what the styles tear apart.
    ///
    /// With the field's smooth bodies on, the display runs between game
    /// frames and the field is drawn on.
    ///
    // REF: FUN_80016B6C, FUN_801CE8CC
    pub fn intro_picture(&self) -> IntroPicture {
        use legaia_engine_battle::encounter::EncounterPhase;
        let session = self.encounters.session.as_ref();
        if self.toggles.smooth_actors
            || !self.clock.game_tick_live
            || !matches!(
                session.map(|s| s.phase()),
                Some(EncounterPhase::Transition { .. })
            )
        {
            IntroPicture::Live
        } else if self.battle.intro.is_some() {
            IntroPicture::Style
        } else if self.encounters.intro_load_hold.is_some() {
            IntroPicture::Held
        } else {
            IntroPicture::Keep
        }
    }

    /// Whether the cue ring drains under the field's voice limit: retail's
    /// mode `3` (the field, the overworlds' too) and `0x17`, the card mode a
    /// pause menu runs in. Every other mode, the encounter's `8` / `9`
    /// included, sounds one voice more of each cue, which is what the third
    /// tone of the battle-start cues (`0x1F`, `0x4D`) needs.
    ///
    /// REF: FUN_80016B6C (`0x80016BAC..0x80016BBC`)
    pub fn cue_ring_in_field_family(&self) -> bool {
        use legaia_engine_mode::mode::SceneMode;
        matches!(
            self.mode,
            SceneMode::Field | SceneMode::WorldMap | SceneMode::Menu
        ) && !self.in_battle_intro()
    }

    /// The mode-`8` load window ahead of a transition's first tick: `true`
    /// on each tick of it, when the session neither counts nor ticks the
    /// intro. The encounter jolt starts with it (the entity SM's `0xFF`
    /// stores precede the mode-`8` store) and runs out with it.
    ///
    /// The window's length is measured, not computed: the handler's work
    /// (`FUN_80025E68`, the init's capture and its mask-bit loop) is CPU
    /// time on retail.
    // REF: FUN_80025E68, FUN_801CE8CC
    fn hold_intro_load(&mut self) -> bool {
        use legaia_engine_battle::encounter::EncounterPhase;
        let in_transition = matches!(
            self.encounters.session.as_ref().map(|s| s.phase()),
            Some(EncounterPhase::Transition { .. })
        );
        if !in_transition {
            self.encounters.intro_load_hold = None;
            self.encounters.intro_store_lead = 0;
            self.audio.intro_audio_silenced = false;
            return false;
        }
        if self.battle.intro.is_some() {
            return false;
        }
        // A walked roll stores mode `8` a frame after it rolls, and the
        // window opens on the frame after the store. The jolt's `0xFF`
        // stores (`0x801DA70C..0x801DA718`) sit in the store's own arm.
        // The lead is game frames: the store is the entity SM's (an actor
        // tick), so at step `3` it lands three vsyncs after the roll, not
        // one. `karisto_sol_pre_encounter` rolls on vsync `36` and reads mode
        // `8` from `39`. A tick with no game-tick clock counts a frame.
        if self.encounters.intro_load_hold.is_none() && self.encounters.intro_store_lead > 0 {
            if self.clock.game_tick_live && !self.clock.game_tick_fired {
                return true;
            }
            self.encounters.intro_store_lead -= 1;
            if self.encounters.intro_store_lead == 0 {
                self.encounter_rumble();
                self.tick_intro_rumble();
                self.encounters.intro_load_hold = Some(ENCOUNTER_JOLT_VSYNCS);
            }
            return true;
        }
        let left = match self.encounters.intro_load_hold {
            Some(left) => left,
            None => {
                self.encounter_rumble();
                ENCOUNTER_JOLT_VSYNCS
            }
        };
        if left == 0 {
            self.encounters.intro_load_hold = Some(0);
            return false;
        }
        // The init runs inside the window, and its key-offs come before its
        // capture: the field's music and cue voices stop here, not on the
        // transition's first tick.
        if ENCOUNTER_JOLT_VSYNCS - left == INTRO_INIT_AUDIO_TICK {
            self.silence_field_audio_for_intro();
        }
        self.tick_intro_rumble();
        self.encounters.intro_load_hold = Some(left - 1);
        true
    }

    /// The battle's **first monster id** - retail's `DAT_8007BD0C`, slot 0 of
    /// the resolved formation cell.
    ///
    /// Three sources, in the order retail's own value becomes available:
    ///
    /// 1. the rolled formation row's own slot 0. This is the only source that
    ///    answers while the encounter sits in its `Transition` phase, which is
    ///    when the intro is armed: the world is still in Field mode there and
    ///    [`World::battle_monster_slots`] returns empty outside
    ///    `SceneMode::Battle`;
    /// 2. the live actor table, for an in-battle re-arm (a second wave, a
    ///    scripted re-entry) where the formation row is not the authority;
    ///    and
    /// 3. the formation id itself - a **row index**, not a monster id, and
    ///    therefore wrong for the selector. It is the last resort only
    ///    because the emitter must produce some style.
    pub fn battle_intro_slot0(&self, formation_id: u16) -> u8 {
        self.tables
            .formation_table
            .formation(formation_id)
            .and_then(|d| d.slots.first())
            .map(|s| s.monster_id as u8)
            .or_else(|| {
                self.battle_monster_slots()
                    .first()
                    .map(|&(_, id, _)| id as u8)
            })
            .unwrap_or(formation_id as u8)
    }

    /// All three intro-style selector inputs for `formation_id` - the retail
    /// globals `DAT_8007BD60`, `DAT_8007BD0C` and `DAT_80084540`.
    ///
    /// `battle_flags` is `DAT_8007BD60`, of which the selector reads only bit
    /// `0x80`; the entity SM's confirm state ORs that bit in when the rolled
    /// row's `record[+0]` is non-zero (`FUN_801DA51C` at
    /// `0x801DA5F8..0x801DA61C`), which is what makes the scripted / boss arm
    /// reachable at all. `scene_index` is `DAT_80084540`, the loaded scene's
    /// raw CDNAME define ([`legaia_engine_battle_loop::battle_state::BattleState::map_id`]) - not
    /// `Scene::start`, which is two below it in the extraction frame. None of
    /// the three is a host choice, so both hosts and the transition length
    /// read them from here.
    pub fn battle_intro_style_inputs(
        &self,
        formation_id: u16,
    ) -> legaia_render_kernels::battle_intro_styles::IntroStyleInputs {
        legaia_render_kernels::battle_intro_styles::IntroStyleInputs {
            battle_flags: self
                .tables
                .formation_table
                .formation(formation_id)
                .map(|d| d.per_battle_flags())
                .unwrap_or(0),
            formation_slot0: self.battle_intro_slot0(formation_id),
            scene_index: self.battle.map_id,
        }
    }

    /// One frame of the field-to-battle transition entity, `FUN_801CF5BC`.
    ///
    /// The encounter session's `Transition` phase *is* this transition: retail
    /// runs the intro overlay (PROT 0979 `field_battle_intro`) between the
    /// encounter trigger and the battle scene coming up, and its entity's
    /// `+0x22` phase counter sequences the same handoff the engine performs at
    /// [`World::enter_battle_from_formation`]. The entity is armed on the frame
    /// the session enters `Transition` and dropped when it leaves.
    ///
    /// The music moves at the init, at phase 0 and at the end, and phase 2
    /// moves nothing. The init `FUN_801CE8CC` keys off the field-BGM source for
    /// sound set `0` (`0x801CEB58..0x801CEB70`)
    /// and every cue voice (`0x801CE990..0x801CE9A8`), so the spin plays under
    /// the battle-start cue alone. For a set above `0` phase 0 fades the source
    /// over `100` vsyncs (`0x801CF678..0x801CF6A0`), and it is keyed off six
    /// vsyncs ahead of the end (`0x801CF8AC`). Phase 2 only reads the bundle (its
    /// `FUN_800567A8` is a debug print). The completion arm installs and attaches
    /// the battle track (`0x801CF91C..0x801CF930`), beside its mode-`0x14` store,
    /// and [`World::enter_battle_from_formation`] is that moment here. A capture
    /// of a walked fight reads the field sequence stopped three vsyncs after the
    /// mode-`8` store and the battle sequence playing on the mode-`0x14` vsync, 139
    /// after it. The phase-0 `SetAudioCue` is the battle-start sound: retail
    /// stores the cue id (`0x1F` plain, `0x4D` for a flagged/boss row) straight
    /// into slot 0 of the pending SFX ring `_DAT_8007B6D8`, and the engine's
    /// carrier for that ring is [`crate::world::AudioState::battle_sfx_cues`] -
    /// the queue both hosts drain into their SFX scheduler every frame - so the
    /// cue is pushed there. Because retail's store is a slot-0 **overwrite** (no
    /// ring-counter bump), only the last `SetAudioCue` of the tick is pushed. The
    /// remaining effects (mesh assembly, the bundle read, the load waits) are
    /// recorded in
    /// [`legaia_engine_battle_loop::battle_state::BattleState::intro_effects`] for a host that owns those reads.
    ///
    /// The kernel's own load-wait response is reported idle: the engine has
    /// already resolved the formation by the time the session reaches
    /// `Transition`, so nothing is in flight to hold a phase.
    ///
    /// PORT: FUN_801CF5BC (live wiring; the kernel is
    /// `legaia_render_kernels::battle_intro_transition::tick_transition`)
    fn tick_battle_intro(&mut self) {
        use legaia_engine_battle::encounter::EncounterPhase;
        use legaia_render_kernels::battle_intro_transition::{
            BGM_LEVEL_RAMP_TICKS, TransitionEffect, TransitionGlobals, TransitionResponses,
            tick_transition,
        };

        let phase = self.encounters.session.as_ref().map(|s| s.phase());
        let Some(EncounterPhase::Transition {
            frames_remaining,
            roll,
        }) = phase
        else {
            self.battle.intro = None;
            self.battle.intro_effects.clear();
            self.battle.intro_mode_handoff = false;
            return;
        };
        // First frame of the transition: the style the intro's init picks
        // fixes `DAT_801D2458` (132, or 252 for the swirl), and the session
        // armed before it was known. Rebase the countdown onto it. A session
        // whose length a caller set to something else (a test or tool
        // shortening the bracket) keeps its own.
        if self.battle.intro.is_none() {
            self.raise_hud_short_idle();
            // A window that ran out before the init's audio tick (a caller
            // seating the hold) still keys the field off with the init.
            if !self.audio.intro_audio_silenced {
                self.silence_field_audio_for_intro();
            }
            use legaia_render_kernels::battle_intro_styles::{
                INTRO_DURATION_FRAMES, INTRO_DURATION_FRAMES_SWIRL, IntroStyle,
                intro_duration_frames, select_intro_style,
            };
            let choice = select_intro_style(&self.battle_intro_style_inputs(roll.formation_id));
            let style = choice.style;
            // Its completion frame's price rides into the fight's entry
            // (`World::seat_opening_first_step`), with the bundle phase 2
            // reads now: the completion arm attaches what that read loaded
            // (`*(0x8007BAAC)`, `0x801CF91C..0x801CF924`), whatever a script
            // stores to the sound set later.
            // A tile shatter's completion frame is priced from the records
            // its walk still draws there, which the seeder's delays decide
            // (`battle_intro_tiles::shatter_live_at_completion`, replayed off
            // the stream word the seeder draws from, as the emitter does).
            let shatter_drawn = match (style, choice.sub_style) {
                (IntroStyle::TileShatter, sub @ 0..=2) => {
                    use legaia_render_kernels::battle_intro_tiles::{
                        TileSubStyle, shatter_live_at_completion,
                    };
                    let sub = match sub {
                        0 => TileSubStyle::NegSpinRandomDelay,
                        1 => TileSubStyle::PosSpinRandomDelay,
                        _ => TileSubStyle::RadialDelayWithTumble,
                    };
                    let mut env = legaia_render_kernels::battle_intro_particles::IntroEnv::new(
                        self.rng_state,
                    );
                    Some(shatter_live_at_completion(sub, &mut env) as u16)
                }
                _ => None,
            };
            self.battle.intro_completion_style = Some((
                style.selector() as u8,
                choice.sub_style as u8,
                self.intro_battle_bundle(),
                shatter_drawn,
            ));
            // The init's `_DAT_8007B8FC` store: the battle fades in from the
            // colour this style's tail leaves on screen.
            self.battle.entry_fade_white =
                legaia_render_kernels::battle_intro_styles::intro_leaves_white(
                    style,
                    choice.sub_style,
                );
            // The init's seeder draws its `rand()`s off the one global
            // seed: record where they start (the emitter replays them from
            // there) and step the world's stream past them.
            self.battle.intro_rand_state = self.rng_state;
            for _ in 0..legaia_render_kernels::battle_intro_styles::intro_seeder_draws(
                style,
                choice.sub_style,
            ) {
                self.next_rng();
            }
            let frames = intro_duration_frames(style) as u16;
            if let Some(session) = self.encounters.session.as_mut()
                && [INTRO_DURATION_FRAMES, INTRO_DURATION_FRAMES_SWIRL]
                    .contains(&i32::from(session.transition_frames))
            {
                session.set_transition_length(frames);
            }
        }
        let frames_remaining = match self.encounters.session.as_ref().map(|s| s.phase()) {
            Some(EncounterPhase::Transition {
                frames_remaining, ..
            }) => frames_remaining,
            _ => frames_remaining,
        };
        let total = self
            .encounters
            .session
            .as_ref()
            .map(|s| s.transition_frames)
            .unwrap_or(0);
        self.tick_intro_rumble();
        let mut entity = self.battle.intro.take().unwrap_or_default();
        // `+0x1A` counts display frames against `DAT_801D2458`; the session's
        // own countdown is the same clock read the other way round.
        entity.elapsed = total.saturating_sub(frames_remaining) as i16;
        let globals = TransitionGlobals {
            // `_DAT_8007B880` - the battle sound set the field script left
            // (op-`0x35` sub-op `7`; zeroed on every scene entry), not the
            // formation: nothing on the encounter path writes the word. `-1`
            // is a script's "no battle track" choice, and the only arm that
            // reads the flags byte for the cue.
            battle_id: self.audio.battle_sound_set,
            // `DAT_8007B64B`: the region record's alternate-default-bundle
            // bit, read by phase 2 only for sound set `0`.
            alt_default_bundle: u8::from(
                self.encounters
                    .region_setup
                    .and_then(|s| s.keep_backdrop_object_1)
                    .unwrap_or(false),
            ),
            // `DAT_8007BD0C` - the formation cell's slot 0, which the
            // completion arm compares against `0xA6`.
            formation_slot0: self
                .tables
                .formation_table
                .formation(roll.formation_id)
                .and_then(|d| d.slots.first())
                .map_or(0, |s| s.monster_id as u8),
            total_duration: i32::from(total),
            // `DAT_8007BD60`. Bit `0x80` is the only bit this kernel reads,
            // and it is a property of the rolled formation row: the entity
            // SM's confirm state raises it when the row's `record[+0]` is
            // non-zero (`FUN_801DA51C` at `0x801DA5F8..0x801DA61C`). The
            // scripted / boss rows are exactly those rows, and the raised bit
            // makes the flagged battle-start cue (`0x4D`) overwrite the plain
            // one (`0x1F`) in ring slot 0.
            battle_flags: self
                .tables
                .formation_table
                .formation(roll.formation_id)
                .map(|d| d.per_battle_flags())
                .unwrap_or(0),
            // `DAT_8007B648 == 0x80` is retail's "battle-mesh assembly
            // finished" byte, which phase 1 spins on. The engine assembles
            // battle meshes synchronously at battle entry, so the answer is
            // always "done" and the phase passes on its first tick.
            assembly_state: 0x80,
            // `DAT_80070536` - the field-BGM sound-source actor's bound voice
            // id (`0x8007052C + 0xA`), runtime-written when the field track
            // attaches. The engine's BGM director owns a single sequencer
            // slot, so its id is 0. The only reader is the `FadeFieldBgm`
            // effect, whose consumer addresses that slot.
            bgm_voice_id: 0,
            // `_DAT_8007B910` - the live audio level. The engine models no
            // field-mode duck, so the level sits where the MAN loader rests
            // it: the configured level `_DAT_8008457C` (`0xD7` from a cold
            // boot, a loaded save's own word after a load;
            // `docs/subsystems/battle-action.md` § audio duck).
            audio_level: self.audio.levels.configured_level,
            // `DAT_8007B8C2`, the build halfword: non-zero on the retail
            // disc, where phase 5 takes the PROT-index lookup. The dev
            // build's zero would name the by-path one in `intro_effects`.
            phase5_selector: 1,
            // `DAT_8007BAAC` is the pointer phase 2's read left; the engine
            // resolves the bundle by index when the fight is entered
            // (`World::intro_battle_bundle`) and has no handle to pass.
            bundle_handle: 0,
        };
        let tick = tick_transition(&mut entity, &globals, &TransitionResponses::default());
        self.battle.intro = Some(entity);
        let mut battle_start_cue = None;
        for effect in &tick.effects {
            match effect {
                // Retail's slot-0 overwrite: the last cue written this tick
                // is the one the ring drainer plays.
                TransitionEffect::SetAudioCue { cue } => battle_start_cue = Some(*cue),
                // The field score's fade under the spin, which only a set
                // above `0` hears: the init keyed the score off for set `0`.
                // The amount is the halved audio level the sequence plays at,
                // so the slide's clamp makes it the whole volume.
                TransitionEffect::FadeFieldBgm { .. } => {
                    if self.audio.battle_sound_set > 0 && self.audio.battle_bgm.is_some() {
                        self.pending_field_events.push(FieldEvent::Bgm {
                            text_id: BGM_LEVEL_RAMP_TICKS as u16,
                            sub_op: crate::world::BGM_SUB_OP_ENGINE_DECRESCENDO,
                        });
                    }
                }
                // Ahead of the hand-off the source's key-off
                // (`FUN_80026740(0x8007052C)`, `0x801CF8AC`).
                TransitionEffect::StopFieldBgmVoice => self.key_field_bgm_off_for_intro(),
                _ => {}
            }
        }
        if let Some(cue) = battle_start_cue {
            // Retail's write is the ring's slot 0 itself (`sh v0,-0x4928`
            // at `0x801CF644` / `0x801CF694`, `0x8007B6D8`); the port hands
            // the cue to the hosts on the battle channel below, so a harness
            // reading the ring's writes (`World::open_sfx_ring_tap`) is shown
            // the slot write here.
            if let Some(tap) = self.audio.sfx_ring_tap.as_mut() {
                tap.push(legaia_engine_system::sound_state::SfxRingOp::WriteSlot(
                    0, cue as i16,
                ));
            }
            // The battle-start sound (`0x1F` plain / `0x4D` flagged). `kind`
            // is the resolved ring id, which for sub-`0x64` cues is the
            // static SFX descriptor index both hosts' schedulers key their
            // banks by; slot fields are HUD context only - no actor is
            // attacking during the spin.
            self.audio
                .battle_sfx_cues
                .push(legaia_engine_battle::battle_events::BattleSfxCue {
                    kind: cue,
                    timing_frames: 0,
                    actor_slot: 0,
                    target_slot: 0,
                });
        }
        // The completion arm zeroes the sound set after the fight whose
        // first monster is `0xA6` (`0x801CF934..0x801CF94C`): the Gaza fight
        // selects `-1` for its own score, and the next fight must not
        // inherit it.
        if tick.cleared_battle_id {
            self.audio.battle_sound_set = 0;
        }
        self.battle.intro_effects = tick.effects;
        // The master mode hand-off (`_DAT_8007B83C = 0x14` at `0x801CF8F8`).
        // Latching, not level-triggered: retail writes the word once, at the
        // end of the spin, and never unwrites it inside the transition.
        self.battle.intro_mode_handoff |= tick.entered_battle_mode;
    }

    /// The encounter's controller jolt. The entity SM's battle handoff
    /// (`FUN_801DA51C`, `0x801DA6F0..0x801DA718`, the arm that also stores
    /// game mode `8`) sets both motor words to `0xFF` unless the options
    /// screen's Encounters vibration row is Off (`lw v1,0x45cc(v0)` /
    /// `bnez` at `0x801DA6F8`). It stores no decay rate: nothing in the field
    /// runs the words down, and the intro overlay zeroes them instead.
    ///
    /// Retail's jolt lasts the mode-`8` window, the vsyncs the intro
    /// overlay (PROT 0979) takes to load before its init and tick zero the
    /// words: [`ENCOUNTER_JOLT_VSYNCS`] in a retail capture of the Queen Bee
    /// ambush. The port loads the intro at once, so the window is held
    /// here, on the transition's first frame, for that many ticks.
    ///
    /// PORT: FUN_801DA51C (`0x801DA6F0..0x801DA718`, the encounter rumble)
    /// The intro init's audio half: every cue voice off, and the field track
    /// keyed off when the sound set is `0`. A set above `0` leaves the track to
    /// phase 0's fade, and `-1` plays it through the fight.
    ///
    /// The init's mode-init call `FUN_8001DCF8(0xA)` (`jal` at `0x801CE974`)
    /// comes first, and its unconditional `jal 0x80017910` (`0x8001DDA8`)
    /// tears down a held sustained run (voices `7 ..`) here, on the init's
    /// tick of the mode-`8` window ([`INTRO_INIT_AUDIO_TICK`]), not at the
    /// battle's own mode init a spin later.
    ///
    /// PORT: FUN_801CE8CC (0x801CE974, 0x801CE990..0x801CE9A8, 0x801CEB58..0x801CEB70)
    fn silence_field_audio_for_intro(&mut self) {
        self.audio.intro_audio_silenced = true;
        self.release_sustained_sfx();
        self.audio.sfx_voice_stops.extend(0x10..=0x17);
        // A looping emitter's voices just went off under it: its latch drops,
        // so the first field tick after the fight keys it again.
        self.rekey_sound_emitters();
        if self.audio.battle_sound_set == 0 {
            self.key_field_bgm_off_for_intro();
        }
    }

    /// Key the field score off, once a transition, where the battle's own is
    /// to replace it (a host with no battle track configured plays the field
    /// score through).
    ///
    /// REF: FUN_80026740
    fn key_field_bgm_off_for_intro(&mut self) {
        if self.audio.battle_bgm.is_some() && !self.audio.bgm_keyed_off_for_intro {
            self.audio.bgm_keyed_off_for_intro = true;
            self.pending_field_events.push(FieldEvent::Bgm {
                text_id: 0,
                sub_op: 3,
            });
        }
    }

    /// The same hand-off arm raises the field party HUD's short-idle marker:
    /// `addiu v0,zero,1` / `sw v0,-0x4a0c(a0)` at `0x801DA6FC..0x801DA704`
    /// stores `_DAT_8007B5F4 = 1`, the one writer of a non-zero value
    /// disc-wide. Every field fight passes the arm, a boss included: the word
    /// reads `1` in every library battle state but the Muscle Dome and the
    /// forced Koru fights, which do not start from the field.
    ///
    /// PORT: FUN_801DA51C (`0x801DA6FC..0x801DA704`, the HUD short-idle marker)
    fn raise_hud_short_idle(&mut self) {
        self.encounters.hud_short_idle_raises =
            self.encounters.hud_short_idle_raises.wrapping_add(1);
    }

    fn encounter_rumble(&mut self) {
        if !self.encounter_vibration_off() {
            self.rumble.motors.pulse = 0xFF;
            self.rumble.motors.level = 0xFF;
        }
        self.rumble.encounter_window = ENCOUNTER_JOLT_VSYNCS;
    }

    /// The intro's own rumble stores: its init (`FUN_801CE8CC`,
    /// `0x801CF134..0x801CF144`) and every tick of `FUN_801CF5BC`
    /// (`0x801CF5D8..0x801CF5E4`, unconditional at entry) zero both words,
    /// so nothing rumbles through the spin. They start once the encounter
    /// jolt's load window ([`Self::encounter_rumble`]) has run.
    ///
    /// PORT: FUN_801CF5BC (`0x801CF5D8..0x801CF5E4` and `0x801CF808..0x801CF844`, the rumble stores)
    /// REF: FUN_801CE8CC (`0x801CF134..0x801CF144`, the same zeroing at init)
    fn tick_intro_rumble(&mut self) {
        if self.rumble.encounter_window > 0 {
            self.rumble.encounter_window -= 1;
        } else {
            self.rumble.motors = Default::default();
        }
    }

    /// Whether the battle-intro spin is still holding the master mode word
    /// back from `BATTLE MODE`.
    ///
    /// The engine seats the battle **scene** synchronously at the trigger
    /// (`World::enter_battle_from_formation`), where retail seats it at the
    /// end of the spin, so `World::mode` reads `Battle` for the whole
    /// transition. The mode *word* must not follow it that early:
    /// `FUN_801CF5BC` writes `_DAT_8007B83C = 0x14` only once the intro clock
    /// has passed its full duration **and** `TransitionEntity::ready == 3`
    /// (`legaia_render_kernels::battle_intro_transition::TransitionTick::entered_battle_mode`).
    /// [`legaia_engine_mode::mode::ModeSeat::adopt_world_mode`] consults this, so both
    /// hosts take the retail edge rather than the trigger frame.
    ///
    /// False outside a transition, so nothing else is gated by it.
    pub fn battle_mode_word_held(&self) -> bool {
        matches!(
            self.encounters.session.as_ref().map(|s| s.phase()),
            Some(legaia_engine_battle::encounter::EncounterPhase::Transition { .. })
        ) && !self.battle.intro_mode_handoff
    }

    /// `true` from the frame a battle is committed (a latched scripted fight,
    /// or the encounter session's intro transition) until it opens: the
    /// window in which no field script context may step.
    ///
    /// Retail's battle intro is its own slot-A overlay (PROT 0979,
    /// `field_battle_intro`, base `0x801CE818`, own content `0x4000`), loaded
    /// over the field overlay's head - which holds the field frame pump
    /// `FUN_801D1344` that drives the script contexts. So between the
    /// commit and the battle nothing field-side runs, and a scene's
    /// post-battle beat only starts on the return. The Rim Elm bee beat
    /// depends on it: `P1[21]` raises `0x5C0` and fires `3E FF 03`, and the
    /// scene system script `P1[0]`, whose loop tests `0x5C0`, spawns the
    /// outcome record `P2[29]` (a flag-1 test at its head) - on the
    /// post-battle pass, where flag 1 holds this fight's outcome.
    // REF: FUN_801D1344, FUN_801CF5BC
    pub fn field_scripts_held_for_battle(&self) -> bool {
        self.carriers.pending_battle.is_some()
            || matches!(
                self.encounters.session.as_ref().map(|s| s.phase()),
                Some(legaia_engine_battle::encounter::EncounterPhase::Transition { .. })
            )
    }

    /// `true` while the field-to-battle intro owns the frame (the encounter
    /// session's `Transition` phase).
    ///
    /// The intro's init rebuilds the actor lists (`FUN_801CE8CC` ->
    /// `FUN_8001DCF8` -> `FUN_8001E1B4`, sentinels at
    /// `0x8001E338..0x8001E364`) and stores game mode `9`, so no field actor
    /// node is walked again until the fight returns: no placement's driver
    /// `FUN_8003BC08`, and so no ambient stream `FUN_80038158` and none of
    /// its `rand()` draws. `rim_elm_queen_bee_battle`'s retail film holds the
    /// seed for the whole intro window (`0xE49D91B4` from the intro's seeding
    /// to the battle's first draw); the engine's wanderers had drawn on
    /// through it, so the fight opened on another seed.
    // REF: FUN_801CE8CC, FUN_8001E1B4, FUN_8003BC08
    pub fn battle_intro_owns_frame(&self) -> bool {
        // Until the mode-`8` store the field frame runs whole: the roll's
        // frame and the store's walk the actor lists as any field frame does
        // (`World::hold_intro_load`'s store lead).
        matches!(
            self.encounters.session.as_ref().map(|s| s.phase()),
            Some(legaia_engine_battle::encounter::EncounterPhase::Transition { .. })
        ) && self.encounters.intro_store_lead == 0
    }

    /// `true` while a step must not roll a random encounter: retail's region
    /// reader `FUN_801D9E1C` returns without scaling the rate or draining the
    /// counter when the player carries the engaged bit
    /// (`*(_DAT_8007C364)+0x10 & 0x80000`), while the dialogue-pacing
    /// countdown `_DAT_8007B6B4` is running, or while the kind-0 warp timer
    /// `_DAT_8007B6B0` is up (`0x801DA130..0x801DA164` - after the region's
    /// battle-setup half, ahead of the Incense test).
    ///
    /// The engaged bit is raised by a talk or touch and by the script runner
    /// `FUN_80039B7C` on every frame it steps a context
    /// (`0x80039DB8..0x80039DD4`), so a door record carrying the party out,
    /// a scripted walk and an open box all hold the roll; the engine's
    /// readings of the three are [`Self::dialogue_owns_input`],
    /// [`Self::script_context_engages_player`] and
    /// [`Self::field_warp_in_flight`]. A step onto an overworld door
    /// therefore never also starts a fight.
    ///
    /// REF: FUN_801D9E1C (`0x801DA130..0x801DA164`), FUN_80039B7C
    pub fn encounter_roll_held(&self) -> bool {
        self.dialogue_owns_input()
            || self.script_context_engages_player()
            || self.field_warp_in_flight()
            // The post-warp / post-load hold `_DAT_8007B6B4`: `lw v0,-0x494c`
            // / `bnez` at `0x801DA14C..0x801DA154`, between the engaged-bit
            // and the warp-timer tests. A scene load leaves `0x28` of it, so
            // the first steps out of a door or a fight roll nothing.
            || self.locomotion.warp.hold != 0
            || self
                .player_actor_slot
                .and_then(|s| self.actors.get(usize::from(s)))
                .is_some_and(|a| a.move_state.flags & 0x0008_0000 != 0)
    }

    /// `true` while the region reader `FUN_801D9E1C` returns at its top: bit
    /// `0x8000` of the scratch flag word `0x1F800394` (`andi` / `bne` at
    /// `0x801D9E7C..0x801D9E80`), which only the subsystem actor raises - its
    /// installer `FUN_801F1278` sets it at `0x801F1360` and `FUN_801F159C`
    /// clears it at `0x801F167C..0x801F1684` once the screen hands back. The
    /// return comes ahead of the reader's tile resync (`entity[+0x8E/+0x8F]`,
    /// `0x801D9E98..0x801D9EC8`), so a screen up skips the step's setup half
    /// and leaves the last sampled tile standing: a player moved a tile while
    /// it was open takes that step's roll on the first tick after it closes.
    /// The same installer raises the player's engaged bit, so the pad cannot
    /// walk the player meanwhile; only a script seat can move the tile.
    ///
    /// The pause menu is the same actor, and the port leaves the field for
    /// [`SceneMode::Menu`] there, which skips the sampling outright; the
    /// screens a field script parks on (op `0x49`) stay in the field and are
    /// [`crate::field_submode_screen::SubmodeScreen::is_open`].
    ///
    /// REF: FUN_801D9E1C (`0x801D9E70..0x801D9E80`), FUN_801F1278
    pub fn region_reader_suspended(&self) -> bool {
        self.field_vm.submode_screen.is_open()
    }

    /// `true` from the step a random or scripted fight is committed until it
    /// opens. Retail's region reader raises the player's engaged bit on the
    /// trigger itself (`player+0x10 |= 0x80000`, `0x801DA2C0..0x801DA2D8`),
    /// so the pad controller stops walking the player for the whole battle
    /// intro: a step that rolled a fight cannot carry on onto a door.
    ///
    /// REF: FUN_801D9E1C (`0x801DA2C0..0x801DA2D8`)
    pub fn encounter_owns_player(&self) -> bool {
        self.carriers.pending_battle.is_some()
            || matches!(
                self.encounters.session.as_ref().map(|s| s.phase()),
                Some(
                    legaia_engine_battle::encounter::EncounterPhase::Transition { .. }
                        | legaia_engine_battle::encounter::EncounterPhase::Triggered(_)
                )
            )
    }

    /// Return the resolved [`legaia_engine_battle::monster_catalog::FormationDef`] for the
    /// currently-triggered encounter, if any. Engines call this after the
    /// session reports `Triggered` to drain the roll and resolve into a
    /// concrete monster set; the session advances to `Battling` as a
    /// side-effect.
    pub fn drain_encounter_formation(
        &mut self,
    ) -> Option<legaia_engine_battle::encounter::EncounterRoll> {
        self.encounters
            .session
            .as_mut()
            .and_then(|s| s.drain_triggered())
    }

    /// Mark that the active battle finished. Engines call this from the
    /// post-battle resolution path so the session enters its grace window
    /// (suppresses encounters for `grace_frames` frames).
    pub fn end_encounter_battle(&mut self) {
        if let Some(session) = self.encounters.session.as_mut() {
            session.end_battle();
        }
    }
}
