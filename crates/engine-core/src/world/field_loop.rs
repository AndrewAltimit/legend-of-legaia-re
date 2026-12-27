//! Live field<->battle loop, encounter/formation battle entry, battle BGM swap, field player install/seating, and step_field.

use super::*;
use legaia_engine_mode::mode::SceneMode;

/// The actor-tick flag that pins a field actor's Y to `-(+0x8E)` - here,
/// the player's.
pub(crate) const PLAYER_Y_FROM_8E: u32 = 0x2000_0000;

/// The player's `+0x10` slow-fall class bit: the settle glide runs at half
/// rate while it is up (`0x801D1C30..0x801D1C68`).
pub(crate) const PLAYER_SLOW_FALL_BIT: u32 = 0x0000_2000;

/// The AI companion's roster record: char id `4`, Terra
/// (`DAT_8007BD10[slot] == 4`, `docs/subsystems/battle-action-helpers.md`).
pub(crate) const AI_COMPANION_ROSTER_SLOT: u8 = 3;
/// The system flag `FUN_801DE190` seats the companion on
/// (`jal 0x8003CE64` with `a0 = 0x13` at `0x801DE204`).
pub(crate) const AI_COMPANION_SYSTEM_FLAG: u16 = 0x13;

/// The field overlay's party-table rebuild `FUN_801DE190` (PROT 0897) over
/// the battle party table `DAT_8007BD10`: bytes `0..=2` cleared, then
/// `id + 1` for each of the first `min(count, 3)` present ids (a count of
/// four or more reads as three, `0x801DE1AC..0x801DE1C8`), then id `4` -
/// Terra - at the next byte when system flag `0x13` is up
/// (`0x801DE204..0x801DE220`). Byte `3` is written only by that append.
/// `count` is `0x80084594`, `list` the present ids at `0x80084598`.
///
/// PORT: FUN_801DE190
pub fn rebuild_battle_party_table(count: u8, list: &[u8; 4], companion: bool, table: &mut [u8; 4]) {
    table[..3].fill(0);
    let n = if count < 4 { usize::from(count) } else { 3 };
    for i in 0..n {
        table[i] = list[i].wrapping_add(1);
    }
    if companion {
        table[n] = 4;
    }
}

impl World {
    /// The roster slot retail seats only as the battle companion: Terra,
    /// char id `4`, never a member of the field list.
    pub const AI_COMPANION_ROSTER_SLOT: u8 = AI_COMPANION_ROSTER_SLOT;

    /// Seat Terra the way retail does: raise system flag `0x13`, which the
    /// party-table rebuild `FUN_801DE190` tests to append her, last, to the
    /// battle table (`0x801DE204..0x801DE220`). The field list is left
    /// alone; the battle entry reads the flag beside one or two present
    /// members and seeds her record from the new-game template when it
    /// carries no stats.
    pub fn seat_ai_companion(&mut self) {
        self.system_flag_set(AI_COMPANION_SYSTEM_FLAG);
    }

    // --- live gameplay loop: Field <-> Battle round trip ------------------

    /// Per-frame field-side driver for the live gameplay loop. Gated by
    /// [`crate::world::WorldToggles::live_gameplay_loop`] in [`Self::tick`]; never called when the
    /// flag is off.
    ///
    /// Composes the already-existing encounter pieces into the per-frame
    /// flow the retail field loop runs:
    ///
    /// 1. **Step detection.** A "step" is the player actor crossing into a
    ///    new 128-unit collision tile (`pos >> 7`), sampled once per actor
    ///    game tick ([`legaia_engine_vm::frame_clock::FrameClock::game_tick_fired`]). Each step drives one
    ///    [`Self::on_field_step`] roll - matching the retail per-step
    ///    counter rather than rolling every frame.
    /// 2. **Timers.** [`Self::tick_encounter`] advances the session's
    ///    `Transition` / `Grace` countdowns every frame regardless of
    ///    movement.
    /// 3. **Transition.** When the session reaches `Triggered`,
    ///    [`Self::drain_encounter_formation`] yields the rolled formation and
    ///    [`Self::begin_encounter_battle`] flips `Field -> Battle`.
    pub(crate) fn live_field_tick(&mut self) {
        // (1) step detection on tile crossing.
        if let Some(slot) = self.player_actor_slot
            && let Some(actor) = self.actors.get(slot as usize)
        {
            let tile = (actor.move_state.world_x >> 7, actor.move_state.world_z >> 7);
            // No region refresh on a tile crossing: retail's walk never
            // rewrites the region-type mask. Its per-frame writer is gated on
            // scratchpad bit 22 and runs in the player's tick
            // (`Self::requery_region_mask_per_frame`, from the field arm).
            // The encounter step is sampled on the actor game tick only.
            // Retail reaches the region reader from an actor handler
            // (`FUN_801DA51C` state 0, `jal 0x801D9E1C` at `0x801DA5B0`), so
            // it compares the player's tile once every `frame_step` vsyncs
            // (2 in a field scene). Sampling per vsync counted a diagonal
            // that crosses its X and Z boundaries on different vsyncs of one
            // game tick as two steps where retail sees one.
            if self.clock.game_tick_fired && self.encounters.roll_hold != 0 {
                // The roll hold a touch or a record spawn armed spends this
                // tick in place of the reader (`0x801DA58C..0x801DA598`).
                self.encounters.roll_hold -= 1;
            } else if self.clock.game_tick_fired
                // A screen up returns the region reader before its tile
                // resync; a forced formation is the carrier's, not the
                // reader's, and still fires.
                && (!self.region_reader_suspended() || self.encounters.scripted_formation_pending)
            {
                match self.terrain.step_tile {
                    Some(prev) if prev != tile => {
                        self.terrain.step_tile = Some(tile);
                        // A jump of two or more tiles (a script seating the
                        // player, a warp landing) is not a step to the
                        // region reader; a forced scripted formation still
                        // fires.
                        let step = legaia_engine_battle::region_encounter::is_region_step(
                            (i32::from(prev.0), i32::from(prev.1)),
                            (i32::from(tile.0), i32::from(tile.1)),
                        );
                        if (step || self.encounters.scripted_formation_pending)
                            && self.on_field_step()
                        {
                            self.keep_stride_into_battle();
                            self.encounters.intro_store_lead =
                                super::encounters::INTRO_STORE_LEAD_TICKS;
                        }
                    }
                    None => self.terrain.step_tile = Some(tile),
                    _ => {}
                }
            }
        }
        // (2) advance transition / grace timers.
        self.tick_encounter();
        // (3) Triggered -> begin battle.
        if let Some(roll) = self.drain_encounter_formation() {
            self.begin_encounter_battle(roll);
        }
    }

    /// Resolve `roll` to a concrete formation and flip into battle.
    ///
    /// Snapshots the field actor table (restored verbatim on victory),
    /// remembers the formation for [`Self::apply_battle_loot`], and seeds the
    /// battle actor table from the formation + monster catalog.
    ///
    /// An unregistered `formation_id` bails back to the field (the session has
    /// already advanced to `Battling`, so the next
    /// [`Self::end_encounter_battle`] cleans it up) - but **loudly**. This is
    /// the last gate a rolled encounter passes, so a quiet return here is a
    /// battle that the player saw the transition for and never got, with
    /// nothing in the log to say so. `install_man_encounter` cross-checks the
    /// same pairing at scene entry; if this ever fires, that check was bypassed
    /// or the table was replaced after it ran.
    pub(crate) fn begin_encounter_battle(
        &mut self,
        roll: legaia_engine_battle::encounter::EncounterRoll,
    ) {
        let Some(formation) = self
            .tables
            .formation_table
            .formation(roll.formation_id)
            .cloned()
        else {
            log::error!(
                "encounter: rolled formation {} in scene '{}' is not registered - the battle is \
                 dropped and the field resumes (registered rows: {:?})",
                roll.formation_id,
                self.active_scene_label,
                self.registered_formation_ids()
            );
            self.end_encounter_battle();
            return;
        };
        if formation.slots.is_empty() {
            // Retail's reader clears the formation cell for a `count == 0` row
            // and spawns nothing, so this is not an error - but it is still a
            // step that produced no fight, and worth saying once.
            log::debug!(
                "encounter: rolled formation {} in '{}' carries no monsters (retail no-spawn row)",
                roll.formation_id,
                self.active_scene_label
            );
            self.end_encounter_battle();
            return;
        }
        self.field_return = Some(FieldReturnState {
            actors: self.actors.clone(),
            player_actor_slot: self.player_actor_slot,
            party_count: self.party.party_count,
        });
        self.battle.return_mode = SceneMode::Field;
        // No engine-side battle staging: a scripted boss fight's transient
        // staged marker (rikuroa's `0x289`) is SET by the stager record's own
        // script bytes (`P1[3]`'s `52 89`, executed through
        // [`Self::run_boss_stager_record`]) immediately before its `3E FF`
        // battle-entry op reaches this path.
        let seated = self.enter_battle_from_formation(&formation);
        self.battle.active_formation = Some(seated);
    }

    /// Seed the battle actor table from `formation` and enter
    /// [`SceneMode::Battle`].
    ///
    /// Party slots `0..party_count` keep their HP / MP (seeded from the
    /// roster by the boot path); monster slots take HP / attack / defense
    /// from [`crate::world::DiscTables::monster_catalog`]. Every combatant is marked alive,
    /// `action_category = Attack`, and party members target the first
    /// monster. The battle-action context is seeded at `Begin` with the
    /// Attack action queued. This is the live-loop counterpart to the
    /// generic [`Self::enter_battle`] placement helper.
    /// Configure the battle BGM track id. `Some(id)` enables the
    /// Battle↔Field music swap (the live loop switches to `id` on encounter
    /// and restores the field track on battle end); `None` disables it. See
    /// [`crate::world::AudioState::battle_bgm`].
    pub fn set_battle_bgm(&mut self, bgm_id: Option<u16>) {
        self.audio.battle_bgm = bgm_id;
    }

    /// Switch to the configured battle track at encounter start. No-op when
    /// [`crate::world::AudioState::battle_bgm`] is `None` or the swap is already active. Stashes
    /// the current field track for [`World::restore_field_bgm`] and queues a
    /// `FieldEvent::Bgm` start so the host's BGM director cross-fades to it.
    ///
    /// Which track follows the battle sound set `_DAT_8007B880` the field
    /// script left ([`crate::world::AudioState::battle_sound_set`]), as the
    /// intro `FUN_801CF5BC` does: `-1` loads nothing (phase 2's `bltz` at
    /// `0x801CF6EC`) and skips the completion arm's field stop and battle
    /// start (`0x801CF8FC..`), so the field score - a boss theme the event
    /// started - plays through the fight and nothing is stashed; `0` loads
    /// the default bundle (`0x370` instead of `0x36F` when `DAT_8007B64B` is
    /// set, `0x801CF6FC..0x801CF724`), which the port answers with the
    /// configured track; `N > 0` loads bundle `0x36F + N`
    /// ([`legaia_engine_system::music_labels::battle_bank_bgm_id`]).
    pub(crate) fn swap_to_battle_bgm(&mut self) {
        let Some(configured) = self.audio.battle_bgm else {
            return;
        };
        // A pack boss's own track wins over the sound-set pick.
        let pack_track = self.expansion_battle_bgm();
        let alt = self
            .encounters
            .region_setup
            .and_then(|s| s.keep_backdrop_object_1)
            .unwrap_or(false);
        let Some(battle) = pack_track.or_else(|| {
            legaia_engine_system::music_labels::battle_track_for_sound_set(
                self.audio.battle_sound_set,
                alt,
                configured,
            )
        }) else {
            return;
        };
        let keyed_off = std::mem::take(&mut self.audio.bgm_keyed_off_for_intro);
        // The completion arm's attach of the battle source
        // (`FUN_80026478(0x8007056C)`, `0x801CF930`) disarms a timed release
        // the field armed (`0x800264A0`); a set of `-1` attaches nothing and
        // leaves it counting through the fight.
        self.disarm_sound_release();
        if self.audio.battle_bgm_active || self.audio.current_bgm == Some(battle) {
            // The field track is the battle's own, keyed off by the intro: the
            // attach plays it from its head (sub-op `4`'s re-attach).
            if keyed_off && !self.audio.battle_bgm_active {
                self.pending_field_events.push(FieldEvent::Bgm {
                    text_id: 0,
                    sub_op: 4,
                });
            }
            return;
        }
        self.audio.field_bgm_resume = self.audio.current_bgm;
        self.audio.current_bgm = Some(battle);
        self.audio.battle_bgm_active = true;
        self.pending_field_events.push(FieldEvent::Bgm {
            text_id: battle,
            sub_op: 1,
        });
    }

    /// Restore the field track stashed by [`World::swap_to_battle_bgm`] when
    /// a battle ends. No-op unless a battle swap is active. Queues a
    /// `FieldEvent::Bgm` start for the stashed track, or a stop
    /// ([`crate::world::BGM_SUB_OP_ENGINE_STOP`]) when no field track was
    /// playing at encounter start.
    ///
    /// The battle score goes first, through the field close
    /// ([`crate::world::BGM_SUB_OP_ENGINE_FIELD_CLOSE`]). On the battle-return
    /// word (`_DAT_8007B8B8 == 2`) with the battle source open, the field init
    /// ramps that source's sequence to silence over `0xB4` ticks while the map
    /// reads (`FUN_80062004` at `0x801D6B7C`), and the init's poller loop
    /// closes it at stage 4 before the field's track loads, so nothing of the
    /// battle score sounds under the field track's head. With an instant load
    /// the close is the same compressed ramp a door's takes; a held one takes
    /// these commands on the init's own clock ([`Self::take_battle_return_bgm`]). The
    /// init's cue-voice mutes do not run on this word (`0x801D6BA8`).
    ///
    /// PORT: FUN_801D6704 (0x801D6B30..0x801D6B80, the battle-source ramp)
    // REF: FUN_80062004, FUN_800243F0
    pub(crate) fn restore_field_bgm(&mut self) {
        if !self.audio.battle_bgm_active {
            return;
        }
        self.audio.battle_bgm_active = false;
        self.pending_field_events.push(FieldEvent::Bgm {
            text_id: 0,
            sub_op: crate::world::BGM_SUB_OP_ENGINE_FIELD_CLOSE,
        });
        match self.audio.field_bgm_resume.take() {
            // The word the return loads names nothing: the poller copies it
            // (`0x80024558`) and no track attaches. The word stands and the
            // score is gone until a script starts another.
            Some(crate::world::BGM_PARK_SENTINEL) => {
                self.audio.current_bgm = Some(crate::world::BGM_PARK_SENTINEL);
                self.audio.bgm_parked_over_track = false;
                self.pending_field_events.extend([
                    FieldEvent::Bgm {
                        text_id: crate::world::BGM_PARK_SENTINEL,
                        sub_op: 1,
                    },
                    FieldEvent::Bgm {
                        text_id: 0,
                        sub_op: crate::world::BGM_SUB_OP_ENGINE_STOP,
                    },
                ]);
            }
            Some(track) => {
                self.audio.current_bgm = Some(track);
                self.pending_field_events.push(FieldEvent::Bgm {
                    text_id: track,
                    sub_op: 1,
                });
            }
            None => {
                self.audio.current_bgm = None;
                self.pending_field_events.push(FieldEvent::Bgm {
                    text_id: 0,
                    sub_op: crate::world::BGM_SUB_OP_ENGINE_STOP,
                });
            }
        }
    }

    /// Whether a battle's return owes score commands
    /// ([`Self::take_battle_return_bgm`]): the fight had a score of its own.
    pub fn owes_battle_return_bgm(&self) -> bool {
        self.pending_field_events.iter().any(|e| {
            matches!(e, FieldEvent::Bgm { sub_op, .. }
                if *sub_op == crate::world::BGM_SUB_OP_ENGINE_FIELD_CLOSE)
        })
    }

    /// Take the score commands [`Self::restore_field_bgm`] queued this tick
    /// (the battle source's close and the field track's start), for a host
    /// whose return holds the load: retail runs them inside the field init,
    /// each on its own vsync. Empty where the fight played the field's score.
    pub fn take_battle_return_bgm(&mut self) -> Vec<FieldEvent> {
        let close = |e: &FieldEvent| {
            matches!(e, FieldEvent::Bgm { sub_op, .. }
                if *sub_op == crate::world::BGM_SUB_OP_ENGINE_FIELD_CLOSE)
        };
        let Some(at) = self.pending_field_events.iter().position(close) else {
            return Vec::new();
        };
        let (bgm, rest) = self
            .pending_field_events
            .split_off(at)
            .into_iter()
            .partition(|e| matches!(e, FieldEvent::Bgm { .. }));
        self.pending_field_events.extend::<Vec<_>>(rest);
        bgm
    }

    /// Hand the score to an in-world minigame's own global-pool track.
    ///
    /// The three minigames whose overlay init loads a track of its own - the
    /// dance chart loops, the Baka Fighter overture, the Muscle Dome battle
    /// theme - call this from the shared door-warp entry
    /// ([`legaia_engine_scene_host::scene_host::SceneHost::drain_minigame_warp`]), so **both** hosts
    /// start the same music on the same frame. The slot machine and fishing
    /// pass `None` and inherit the host scene's BGM, which is retail's own
    /// behaviour for those two.
    ///
    /// Queued as an ordinary `FieldEvent::Bgm` start (sub-op 1) rather than
    /// played here: the host's BGM director is the only layer that can resolve
    /// a `music_01` entry, and routing it as an op-`0x35` start is what makes
    /// the native window and the browser play page reach the same code.
    /// `current_bgm` is deliberately **not** overwritten - it names the
    /// *scene's* track, which [`Self::restore_minigame_bgm`] resumes.
    pub fn swap_to_minigame_bgm(&mut self, bgm_id: u16) {
        if self.audio.minigame_bgm_active {
            return;
        }
        self.audio.minigame_bgm_resume = self.audio.current_bgm;
        self.audio.minigame_bgm_active = true;
        self.pending_field_events.push(FieldEvent::Bgm {
            text_id: bgm_id,
            sub_op: 1,
        });
    }

    /// Stop the music for a minigame that keys its own track later than its
    /// entry, remembering the scene's track for
    /// [`Self::restore_minigame_bgm`] the way [`Self::swap_to_minigame_bgm`]
    /// does.
    ///
    /// The Muscle Dome's arena init (`FUN_801CEA6C`) releases both BGM
    /// sound sources (`FUN_800266E0` / `FUN_80026520` on `0x8007052C` and
    /// `0x8007056C`, `0x801CEFBC..0x801CEFDC`) before it loads the battle
    /// theme, and it runs on the door and again after every leg - so the
    /// Welcome card, the INTERVAL tally and the ROUND card all play with no
    /// music under them.
    pub fn silence_for_minigame_bgm(&mut self) {
        if !self.audio.minigame_bgm_active {
            self.audio.minigame_bgm_resume = self.audio.current_bgm;
            self.audio.minigame_bgm_active = true;
        }
        self.pending_field_events.push(FieldEvent::Bgm {
            text_id: 0,
            sub_op: crate::world::BGM_SUB_OP_ENGINE_STOP,
        });
    }

    /// Stop the scene's track for a minigame without releasing it: the
    /// dance overlay's init stops the field source (`FUN_800266E0(0x8007052C)`
    /// at `0x801CF3FC..0x801CF404`) and raises pause bit 1 of `_DAT_8007B750`
    /// (`0x801CF320..0x801CF328`), so the hall's `2055` stays open on the
    /// source, not playing, through the count-in until the song attaches on
    /// the minigame source. Routed as the script's own pause (sub-op `2`,
    /// the same `FUN_800266E0`); the scene's track comes back through
    /// [`Self::restore_minigame_bgm`].
    ///
    /// REF: FUN_801CEF54, FUN_800266E0
    pub fn pause_for_minigame_bgm(&mut self) {
        if !self.audio.minigame_bgm_active {
            self.audio.minigame_bgm_resume = self.audio.current_bgm;
            self.audio.minigame_bgm_active = true;
        }
        self.pending_field_events.push(FieldEvent::Bgm {
            text_id: 0,
            sub_op: 2,
        });
    }

    /// Start a minigame's own track now, whether or not the scene's music
    /// was already displaced ([`Self::silence_for_minigame_bgm`] or an
    /// earlier [`Self::swap_to_minigame_bgm`]); the scene's track still
    /// comes back through [`Self::restore_minigame_bgm`].
    pub fn start_minigame_track(&mut self, bgm_id: u16) {
        if !self.audio.minigame_bgm_active {
            self.swap_to_minigame_bgm(bgm_id);
            return;
        }
        self.pending_field_events.push(FieldEvent::Bgm {
            text_id: bgm_id,
            sub_op: 1,
        });
    }

    /// Whether a minigame's own track stands on the director: retail's second
    /// sound source (`0x8007056C`), beside the field's.
    pub fn minigame_owns_bgm(&self) -> bool {
        self.audio.minigame_bgm_active
    }

    /// Resume the field track a minigame's own music displaced, on the
    /// mode-24 return warp. No-op unless [`Self::swap_to_minigame_bgm`] armed
    /// the swap. A scene that had no track at entry gets a stop
    /// ([`crate::world::BGM_SUB_OP_ENGINE_STOP`]) rather than being left with the minigame's music running under the
    /// field.
    pub(crate) fn restore_minigame_bgm(&mut self) {
        if !self.audio.minigame_bgm_active {
            return;
        }
        self.audio.minigame_bgm_active = false;
        match self.audio.minigame_bgm_resume.take() {
            Some(track) => {
                self.audio.current_bgm = Some(track);
                self.pending_field_events.push(FieldEvent::Bgm {
                    text_id: track,
                    sub_op: 1,
                });
            }
            None => {
                self.audio.current_bgm = None;
                self.pending_field_events.push(FieldEvent::Bgm {
                    text_id: 0,
                    sub_op: crate::world::BGM_SUB_OP_ENGINE_STOP,
                });
            }
        }
    }

    /// The battle loader's HP / MP seat for the first `party_count` members
    /// ([`Self::enter_battle_from_formation`], `FUN_80053CB8`): each member's
    /// live HP, max HP, MP and max MP from its roster record, the HP-bar cursor
    /// settled on it. A member without a record, or one whose record was
    /// never filled (max HP `0` - a synthetic world with no roster), keeps
    /// the values already on its actor.
    ///
    /// PORT: FUN_80053CB8 (`0x80053D8C..0x80053E58`, the HP / MP stores)
    pub(crate) fn seed_party_battle_hp_from_records(&mut self, party_count: u8) {
        for slot in 0..usize::from(party_count).min(self.actors.len()) {
            let Some(hms) = self
                .party
                .roster
                .members
                .get(self.party_roster_slot(slot))
                .map(|r| r.hp_mp_sp())
            else {
                continue;
            };
            if hms.hp_max == 0 {
                continue;
            }
            let a = &mut self.actors[slot].battle;
            a.hp = hms.hp_cur;
            a.max_hp = hms.hp_max;
            a.mp = hms.mp_cur;
            a.mp_max = hms.mp_max;
            if a.hp_display.is_some() {
                a.hp_display = Some(hms.hp_cur);
            }
        }
    }

    /// The formation as battle init seats it: the species-order rebuild over
    /// the first four seats (`FUN_80055B6C`, `0x80055C7C..0x80055D2C`,
    /// [`legaia_engine_battle::battle_seats::rebuild_species_order`]). A
    /// formation of two species draws one `rand()` and, on an odd draw, opens
    /// with the other species in front; a single species draws nothing.
    pub(crate) fn formation_in_species_order(
        &mut self,
        formation: &legaia_engine_battle::monster_catalog::FormationDef,
    ) -> legaia_engine_battle::monster_catalog::FormationDef {
        let mut cells = [0u16; 4];
        for (c, s) in cells.iter_mut().zip(&formation.slots) {
            *c = s.monster_id;
        }
        let before = cells;
        let mut out = formation.clone();
        if legaia_engine_battle::battle_seats::rebuild_species_order(&mut cells, || {
            self.next_rand()
        }) {
            // A rebuilt cell takes the first authored seat of its species.
            let seats: Vec<_> = cells
                .iter()
                .take_while(|&&id| id != 0)
                .filter_map(|id| {
                    let from = before.iter().position(|b| b == id)?;
                    formation.slots.get(from).copied()
                })
                .collect();
            let tail = formation.slots.iter().skip(4).copied();
            out.slots = seats.into_iter().chain(tail).collect();
        }
        out
    }

    /// The formation in a capture's seat order
    /// ([`legaia_engine_battle::encounter_state::EncounterState::seat_pin`]):
    /// each pinned id takes the first authored seat of its species among the
    /// four init cells, as the rebuild's own rewrite does. Draws nothing. A
    /// pin that names a species the formation does not carry, or the authored
    /// order itself, leaves the formation as authored.
    pub(crate) fn formation_in_pinned_order(
        formation: &legaia_engine_battle::monster_catalog::FormationDef,
        ids: &[u16],
    ) -> legaia_engine_battle::monster_catalog::FormationDef {
        let head = &formation.slots[..formation.slots.len().min(4)];
        if head.iter().map(|s| s.monster_id).eq(ids.iter().copied()) {
            return formation.clone();
        }
        let seats: Option<Vec<_>> = ids
            .iter()
            .take(4)
            .map(|id| head.iter().find(|s| s.monster_id == *id).copied())
            .collect();
        let mut out = formation.clone();
        if let Some(seats) = seats.filter(|s| !s.is_empty()) {
            let tail = formation.slots.iter().skip(4).copied();
            out.slots = seats.into_iter().chain(tail).collect();
        }
        out
    }

    /// Enter the battle `formation` describes and return the formation as it
    /// was seated: battle init may reorder its species
    /// ([`Self::formation_in_species_order`]).
    pub fn enter_battle_from_formation(
        &mut self,
        formation: &legaia_engine_battle::monster_catalog::FormationDef,
    ) -> legaia_engine_battle::monster_catalog::FormationDef {
        // A capture's seat order stands in for the roll, and its bodies'
        // opening phases for the setup's draws (`EncounterState::seat_pin`).
        let pin = self.encounters.seat_pin.take();
        let seated = match &pin {
            Some(ids) => Self::formation_in_pinned_order(formation, ids),
            None => self.formation_in_species_order(formation),
        };
        let formation = &seated;
        // An expansion pack's monsters take their seats' catalog entries for
        // the fight (identity with no pack).
        self.expansion_prepare_battle(formation);
        // The run rules' randomizer, over whatever the pack seated.
        self.run_rules_prepare_battle(formation);
        // **The Tetsu spar is Vahn alone** - an engine rule, not a port.
        // Retail seats whoever is in the present-party list `DAT_8007BD10`
        // (`FUN_80052FA0` counts its non-zero ids into `ctx[+0]`,
        // `FUN_800513F0` loads one actor per id) and has no stage-keyed
        // override; the spar is solo only because the story's party is. The
        // prompt machine is written for one fighter (its lessons walk one
        // member's command flow), so a fuller party - `--party`, a save, a
        // debug force - would sit two idle members through a tutorial that
        // never addresses them. The field composition comes back at
        // [`World::finish_battle`].
        // Vahn is roster record 0 (char id 1, `0x80084708`).
        const VAHN_ROSTER_SLOT: u8 = 0;
        let mut party_count = self.party.party_count.clamp(1, 3);
        if self.sparring_fight_pending() && party_count > 1 {
            self.battle.battle_party_restore = Some(std::mem::replace(
                &mut self.party.active_party,
                vec![VAHN_ROSTER_SLOT],
            ));
            party_count = 1;
        }
        // **The AI companion's seat.** Retail's battle party table
        // `DAT_8007BD10` is not the field list alone: the field overlay's
        // party-table rebuild `FUN_801DE190` (PROT 0897, called by the party
        // ops `0x3C` / `0x3D` and op `4C 33`) writes `id + 1` for each
        // present member (`0x801DE1E4..0x801DE1FC`), then tests system flag
        // `0x13` (`jal 0x8003CE64` with `a0 = 0x13` at `0x801DE204`) and,
        // when it is up, appends id `4` - Terra (`0x801DE214..0x801DE220`).
        // `terra_party_battle` holds the table at `02 04` beside a present
        // list of Noa alone (`0x80084594 = 1`, `0x80084598 = [1]`): Noa's
        // Snowdrift / Mt. Rikuroa stretch is fought by Noa and the wolf.
        // The engine's battle composition is the field list, so the flag is
        // read here, at the seat the table feeds; the scripts raise and
        // lower `0x13` beside the party ops that rebuild it (`cave01` P1[0],
        // `rikuroa` P2[48]: `60 12`, `60 13`, then the ops).
        // The engine seats the companion only beside one or two members who
        // are not already Terra; a fuller list keeps the field composition.
        if self.battle.battle_party_restore.is_none() {
            let list = self.present_party_list();
            if !list.is_empty()
                && list.len() < 3
                && !list.contains(&AI_COMPANION_ROSTER_SLOT)
                && self.system_flag_test(AI_COMPANION_SYSTEM_FLAG)
            {
                if let Some(tpl) = self.tables.starting_party.clone() {
                    let missing: Vec<u8> = (0..=AI_COMPANION_ROSTER_SLOT)
                        .filter(|&r| {
                            self.party
                                .roster
                                .members
                                .get(usize::from(r))
                                .is_none_or(|m| m.hp_mp_sp().hp_max == 0)
                        })
                        .collect();
                    if !missing.is_empty() {
                        self.seed_party_members(&tpl, &missing);
                    }
                }
                let mut ids = [0u8; 4];
                ids[..list.len()].copy_from_slice(&list);
                let mut table = [0u8; 4];
                rebuild_battle_party_table(list.len() as u8, &ids, true, &mut table);
                let seated: Vec<u8> = table
                    .iter()
                    .take_while(|&&id| id != 0)
                    .map(|&id| id - 1)
                    .collect();
                debug_assert_eq!(seated.last(), Some(&AI_COMPANION_ROSTER_SLOT));
                party_count = seated.len() as u8;
                self.battle.battle_party_restore =
                    Some(std::mem::replace(&mut self.party.active_party, seated));
            }
        }
        let monster_count = formation.slots.len().min(5) as u8;
        // Drop any field dialogue left open across the transition. The
        // engage conversation already played in the field; a leftover
        // inline-script runner would otherwise re-walk the NPC's whole
        // segment bank over the battle (and nothing in battle mode owns
        // its input). Retail's in-battle tutorial boxes are a separate
        // stage-overlay (extraction 967) channel, not the field box.
        //
        // A prop run dropped here never reaches its teardown, which is what
        // clears the player's engaged bit; release it with the run, or the
        // field comes back with the pad controller locked for good.
        if self
            .dialog
            .inline
            .as_ref()
            .is_some_and(|id| id.prop_anchor.is_some())
        {
            self.set_player_engaged(false);
        }
        self.dialog.inline = None;
        self.dialog.closing_box = None;
        self.dialog.current = None;
        self.carriers.menu = None;
        self.carriers.pending_engage = None;
        // Reuse the placement helper for actor spawn + seating, then overlay
        // per-slot stats.
        self.enter_battle(party_count, monster_count);
        // The step the sweep's first pass runs on: what the intro's
        // completion frame left (`World::seat_opening_first_step`).
        let first_step = self.seat_opening_first_step();
        // Each seated body opens its first clip at a random phase: one
        // `rand()` a party seat, then one a monster seat, in seat order
        // (`0x80051544` / `0x800518D0`, `(rand() % frames) << 4` into the
        // node cursor `+0x68`). The setup seats four monsters at most.
        // A pinned entry's bodies stand where the capture's did.
        let drawn_seats = if pin.is_some() {
            0
        } else {
            usize::from(party_count) + usize::from(monster_count.min(4))
        };
        // The loader that draws them (and the formation roll below) runs on
        // the frame driver's first sweep pass at entry counter `0x84` or
        // more, behind that pass's discard (`jal 0x800513f0` at
        // `0x80046F74`): the species order's word, one discard a pass from
        // `0x80` (the first pass on `first_step`, the rest on `1`), then
        // these - four discards on a first step of `2`, two on `4`, five on
        // `1`. The port seats the fight here, so it deals them the words that
        // far along and hands the stream back for the sweep's discards to
        // walk up to (`BattleState::entry_load_draws`).
        // PORT: FUN_80046A20 (`0x80046F00..0x80046F78`, the loader's pass)
        let load_ahead =
            if self.toggles.battle_pass_rand_draw && self.toggles.battle_opening_rand_order {
                legaia_engine_battle_vm::battle_cam_script::entry_stage_load_pass(first_step)
            } else {
                0
            };
        let load_from = self.rng_state;
        for _ in 0..load_ahead {
            self.rng_state = legaia_engine_system::rand::world_lcg_step(self.rng_state);
        }
        let load_words_from = self.rng_state;
        for slot in 0..drawn_seats {
            let draw = self.next_rand();
            if let Some(a) = self.actors.get_mut(slot) {
                a.battle_idle_phase_draw = Some(draw);
            }
        }
        // The scripted-fight flag `ctx[+0x287]`, derived the way retail's
        // battle init does: `FUN_800513F0` stores `(DAT_8007BD60 >> 5) & 4`,
        // i.e. "the formation's `record[+0]` header byte is non-zero"
        // (`FUN_801DA51C` ORs `0x80` in for exactly those rows). The field
        // VM's scripted-battle op writes no flag of its own, so a `3E FF`
        // row with a zero header byte (the Rim Elm ambush) is an ordinary,
        // escapable fight. A `no_escape` a host or test raised before entry
        // still counts - it is the same byte set from outside.
        //
        // It has to be settled here, before the monster seed below: the
        // battle loader's stat boost profile is picked by this flag.
        self.battle.scripted_fight = formation.per_battle_flags() != 0 || self.battle.no_escape;
        let scripted = self.battle.scripted_fight;
        // One retail byte, so one value: the escape roll (`FUN_801E791C`),
        // the monster flee roll (`FUN_801EC0DC`) and the formation roll
        // (`FUN_80051D84`) all read `ctx+0x287` itself.
        self.battle.no_escape = scripted;
        // The same byte inside the action context, `ctx[+0x287]`. All three
        // of `FUN_801E295C`'s reads of it (`0x801E4F94`, `0x801E5058`,
        // `0x801E5554`) are gates on this flag - the counter-attack byte is
        // `+0x288`. Retail's own value is `4` (`(DAT_8007BD60 >> 5) & 4`,
        // `FUN_800513F0` `0x80051430`), not `1`.
        self.battle_ctx.scripted_fight = if scripted { 4 } else { 0 };
        // The same flag picks the monster seat family (`FUN_800513F0`'s row
        // index adds it), so a scripted fight is seated on rows `5..8`; the
        // map-gated arm (`0x800517A0..0x800517E0`) adds a second `+4`.
        let first_id = formation.slots.first().map_or(0, |s| s.monster_id);
        let map_arm =
            matches!(self.battle.map_id, 0x0C | 0x15) && (0x3D..=0x3F).contains(&first_id);
        self.seat_monster_family(monster_count, u8::from(scripted) + u8::from(map_arm));
        // Retail's party loader (`FUN_80053CB8`) seats every member's HP and
        // MP from the **character record**, not from any field actor: per
        // present-party id `n = DAT_8007BD10[slot]`, record
        // `0x80084140 + (n - 1) * 0x414` gives `+0x6CE` -> `+0x14C` (also
        // the bar cursor `+0x172`), `+0x6CC` -> `+0x14E`, `+0x6D2` -> `+0x150`
        // (`0x80053D8C..0x80053E10`). The engine's party band is the field
        // actor table, which a scene's script can reset (`opurud` blanks
        // slots 1 / 2), so a fight entered there would seat Noa and Gala at
        // whatever the blank actors held.
        self.seed_party_battle_hp_from_records(party_count);
        let first_monster = party_count;
        for slot in 0..party_count as usize {
            // The Spirit (AP) gauge `+0x170` opens at the character record's
            // saved AP `+0x10E`: the party loader's last store
            // (`FUN_80053CB8`, `lhu v0,0x6d6(record)` / `sh v0,0x170(actor)`
            // at `0x800542BC..0x800542C4`). The results arms write it back
            // ([`World::persist_battle_party_hp`]), so the gauge carries from
            // fight to fight rather than restarting empty.
            let saved_ap = self
                .party
                .roster
                .members
                .get(self.party_roster_slot(slot))
                .map(|r| r.hp_mp_sp().sp_cur);
            let a = &mut self.actors[slot];
            if let Some(ap) = saved_ap {
                a.battle.spirit_gauge = ap;
            }
            a.battle.liveness = 1;
            a.battle.action_category = 3; // Attack
            a.battle.active_target = first_monster;
            // A member leaves an escape on the looping walk the success arm
            // stages (`+0x1DA = 1`), and nothing on the way out stages idle
            // over it. Retail builds every battle actor afresh at load; a
            // member carried into the next fight still committed to the walk
            // holds the magic band's animation census (`ctx[+0x249]`) open,
            // so the first cast parks `0x2E` forever.
            a.battle.current_anim = 0;
            a.battle.queued_anim = 0;
            a.battle_staged_anim = None;
            a.battle_reaction = None;
            a.battle_reaction_entry = None;
            a.battle_reaction_next = None;
            a.battle_reaction_stage = None;
            a.battle_pose = None;
            // Party members are not monsters - clear any id left from a
            // previous battle that placed an enemy in this slot.
            a.battle_monster_id = None;
            a.battle_element = None;
        }
        // Fold the roster's live stats + equipped-gear bonuses onto the party
        // combatants' attack / defense (no-op for a zeroed roster).
        self.seed_party_battle_stats();
        // Clear any monster-slot SPD / accuracy / evasion / defence split left
        // over from a previous battle so this formation's values are the only
        // ones seen. The split matters here as much as the scalars: a slot that
        // held a party member in the previous battle carries that member's
        // (UDF, LDF) pair, and a formation whose monster id misses the catalog
        // would otherwise keep defending with it.
        for s in self.battle.speed.iter_mut().skip(party_count as usize) {
            *s = 0;
        }
        for s in self.battle.accuracy.iter_mut().skip(party_count as usize) {
            *s = 0;
        }
        for s in self.battle.evasion.iter_mut().skip(party_count as usize) {
            *s = 0;
        }
        for s in self
            .battle
            .defense_split
            .iter_mut()
            .skip(party_count as usize)
        {
            *s = None;
        }
        for (i, fslot) in formation.slots.iter().take(5).enumerate() {
            let mslot = party_count as usize + i;
            if mslot >= self.actors.len() {
                break;
            }
            // Tag the slot with its monster id so a renderer can fetch the
            // battle mesh, even if the catalog has no stats for it.
            // A slot that seated another monster in an earlier fight still
            // carries that monster's action clips: the scene host installs
            // clips only for a seat that has none, so a stale set survived
            // into this fight and the strike loop staged the old record's
            // entries (Gobu Gobu's block clip as Gimard's swing). Retail's
            // loader stages each seated record's own entries per fight.
            if self.actors[mslot].battle_monster_id != Some(fslot.monster_id) {
                let a = &mut self.actors[mslot];
                a.battle_action_clips = None;
                a.battle_animation = None;
                a.battle_staged_anim = None;
                a.battle_pose = None;
            }
            self.actors[mslot].battle_monster_id = Some(fslot.monster_id);
            self.actors[mslot].battle_element = None;
            self.seed_monster_seat_stats(mslot, fslot.monster_id, scripted);
        }
        // Retail's record -> actor copy writes each stat into BOTH halfwords
        // of its pair, so every base half opens the fight equal to its working
        // half. That is what makes the base half a usable "has a debuff moved
        // this stat?" probe for the Seru side-effect stager.
        self.battle.sync_battle_stat_bases();
        // A monster seat that kept its clip set from an earlier fight (the
        // same id in the same slot) gets no install from the scene host, so
        // its idle is seated here, at the phase drawn above.
        for slot in usize::from(party_count)..usize::from(party_count + monster_count) {
            if self
                .actors
                .get(slot)
                .is_some_and(|a| a.battle_action_clips.is_some())
            {
                self.seat_battle_setup_idle(slot);
            }
        }

        // Roll for a rare shiny capturable enemy now that every monster slot
        // carries its stats + id (so capturability + the +35% boost see final
        // values). Clears last battle's flags first.
        self.seru.shiny_enemy_slots.clear();
        self.seru.shiny_captures.clear();
        self.roll_shiny_enemy(first_monster);

        // Roll this battle's formation advantage (`FUN_80051D84` -> `ctx+0x290`)
        // now that both sides' SPD is final. Retail skips the roll entirely
        // when `ctx+0x287` is set (`0x80051DA4`) or the battle-stage id
        // `DAT_8007B64A` is (`0x80051DB8`), so the flagged boss fights and
        // the sparring tutorial (stage 1, a zero-header `3E FF` row) never
        // open on a back attack or a pre-emptive strike. The Rim Elm ambush
        // is neither, so it rolls, and its map-gated force is what raises
        // the Ra-Seru bit.
        // `enter_battle` above installs a fresh `battle_ctx`, so `+0x290` /
        // `+0x291` (and the arm's one-shot flag) are already zero - there is
        // one copy of each and it lives there.
        // Battle init's pass over the special-battle word (`FUN_800513F0`,
        // `0x800519C0..0x80051A04`), ahead of the roll that may raise the
        // same bit again.
        let lead_monster = formation
            .slots
            .first()
            .map(|s| s.monster_id as u8)
            .unwrap_or(0);
        self.battle.special_word =
            legaia_engine_battle_vm::battle_formulas::battle_init_special_word(
                self.battle.special_word,
                lead_monster,
            );
        // The stage id as battle init leaves it: the tutorial arm
        // `enter_battle` consumed, or the `0xB5` override (`FUN_80055B6C`,
        // `0x80055D2C..0x80055D44`), which pages the arrival module in.
        if let Some(stage) =
            legaia_engine_battle::battle_stage_module::battle_init_stage_override(lead_monster)
        {
            self.battle.stage_id = stage;
        }
        let stage_set = self.battle.stage_id != 0;
        if !scripted && !stage_set {
            self.roll_battle_formation(formation);
        }
        // The loader's words are dealt: count them, and give the stream back
        // to the discards that precede them.
        if load_ahead != 0 {
            let mut words = 0u8;
            let mut at = load_words_from;
            while at != self.rng_state && words < u8::MAX {
                at = legaia_engine_system::rand::world_lcg_step(at);
                words += 1;
            }
            self.rng_state = load_from;
            self.battle.entry_load_draws = (words != 0).then_some((load_ahead, words));
        }

        self.battle_ctx.queued_action = 3;
        self.battle_ctx.active_actor = 0;
        // Fresh battle: clear the monster-AI cooldowns / phase counter / ring.
        self.battle.monster_ai_state.reset();
        // ...and the stolen band + steal latch, which retail zeroes with the
        // same battle-load sweep (`legaia_engine_battle::battle_steal`).
        self.battle.steal = legaia_engine_battle::battle_steal::StealBand::default();
        self.battle.steal_caption = None;
        self.battle.move_label_closed = false;
        self.battle.monster_move_label = None;
        self.battle.cast_label_commit = None;
        // The turn-order keys are not rolled here. Retail's seeder
        // `FUN_801DA780` runs from the flow's round start (state `0x14`,
        // `jal 0x801da780` at `0x801D0ED8`; the back-attack arm of `0x0B`,
        // `0x801D0E8C`), behind the opening's sweep and name hold and every
        // discard they draw, and `World::begin_battle_round` rolls them
        // there, finding no key live. With the opening's rand order lowered
        // they are rolled here, off the loader's words.
        if !self.toggles.battle_opening_rand_order {
            self.seed_battle_initiative();
        }
        // Flow state `0x0A`'s banners off the unlatched `+0x290`. The action
        // SM's latch is not here: retail's state `0x00` runs at each round's
        // `0xFE` (`World::run_round_state_zero`), after round one's commands.
        self.open_battle_formation();
        // Switch to the battle track (if configured) - the host's BGM
        // director cross-fades from the field music.
        self.swap_to_battle_bgm();
        // Round 1 - retail `0x0B -> 0x14`, or `0x0B -> 0xFE` on a back
        // attack: the actor sweep, the keys seeded above (ahead of the latch,
        // so the side lockout read the unlatched `+0x290`), and `Begin | Run`
        // for the round's first party command. Nobody - whoever won
        // initiative - acts before the last member commits
        // (`World::begin_battle_round`).
        self.battle.round_flow = legaia_engine_battle_loop::round_flow::RoundFlow::default();
        self.begin_battle_round();
        seated
    }

    /// Seat monster `monster_id`'s catalog stats on actor slot `mslot` for a
    /// fight of class `scripted`: HP / MP, the action gauge and the installed
    /// stat block. A monster the catalog does not hold keeps the slot as it
    /// is. The battle's own entry runs it per formation slot; an expansion
    /// pack's later waves run it per arriving monster.
    pub(in crate::world) fn seed_monster_seat_stats(
        &mut self,
        mslot: usize,
        monster_id: u16,
        scripted: bool,
    ) {
        let stat_permille = self.run_enemy_stat_permille(monster_id);
        if let Some(def) = self
            .tables
            .monster_catalog
            .get(monster_id)
            .map(|d| scale_monster_def(d, stat_permille))
        {
            // The installed stat block for THIS fight's class. The catalog
            // is built at scene entry, before any formation is chosen, so
            // it carries the scripted profile; a random encounter installs
            // the other one (x7/4 defence, unboosted ATK) and that is
            // every rollable fight in the game.
            //
            // `[AGL, ATK, UDF, LDF, INT, SPD]`.
            let bs = self.toggles.region_rules.installed_stats(&def, scripted);
            let (agl, attack, udf, ldf, intel, speed) = (bs[0], bs[1], bs[2], bs[3], bs[4], bs[5]);
            let a = &mut self.actors[mslot];
            a.battle.hp = def.hp;
            a.battle.max_hp = def.hp;
            a.battle.mp = def.mp;
            // `+0x152` from the monster record's `+0x10` (`FUN_80054CB0`,
            // `0x80055184..0x8005518C`), the same halfword as `+0x150`.
            a.battle.mp_max = def.mp;
            a.battle.liveness = 1;
            a.battle.action_category = 3;
            // Live + base action gauge (actor `+0x154` / `+0x156`). The
            // round boundary restores the live one from the base each
            // round (`FUN_801D88CC` loop A); the swing-budget loop spends
            // it.
            a.battle.agl_base = agl;
            a.battle.agl = agl;
            if let Some(s) = self.battle.attack.get_mut(mslot) {
                *s = attack;
            }
            // Both defence facets, not one collapsed scalar. Retail's melee
            // kernel picks UDF (`+0x15C`) or LDF (`+0x160`) by the swing's
            // command parity (`FUN_801EC3E4` at `0x801ECE14`), and the same
            // pair feeds the art-strike and summon-roll defenders. Seeding
            // only `max(udf, ldf)` made every enemy defend with its better
            // half against every swing and left the kernel's parity branch
            // dead for the whole monster band.
            if let Some(s) = self.battle.defense_split.get_mut(mslot) {
                *s = Some((udf, ldf));
            }
            if let Some(s) = self.battle.defense.get_mut(mslot) {
                // Kept as the scalar fallback (and the Defense-buff target);
                // the split above is what the physical path reads.
                *s = udf.max(ldf);
            }
            if let Some(s) = self.battle.speed.get_mut(mslot) {
                *s = speed;
            }
            // INT into the `+0x168` halfword, whole: `FUN_80054CB0`
            // stores the boosted record `+0x18` with `sh`
            // (`0x8005520C`, `0x8005530C`), and every reader
            // (`FUN_801DD0AC`, both damage wrappers, selector 9 of
            // `FUN_800402F4`) loads it with `lhu`. A byte clamp here
            // understated every late boss's magic attack and magic
            // defence - Songi's 324 read as 255.
            if let Some(s) = self.battle.accuracy.get_mut(mslot) {
                *s = intel;
            }
            if let Some(s) = self.battle.evasion.get_mut(mslot) {
                *s = intel;
            }
        }
    }

    /// Configure the actor at `slot` as the field player and reset the
    /// per-scene collision grid.
    ///
    /// REF: FUN_8003aeb0
    ///
    /// Mirrors the player-actor setup in the
    /// scene-entry map-init `FUN_8003aeb0` (`player[+0x72] = 0x1000`) plus
    /// the per-frame delta scalar `DAT_1f800393` (defaulted to `1` when the
    /// world hasn't installed one). Idempotent across scene transitions.
    pub fn install_field_player(&mut self, slot: u8) {
        self.player_actor_slot = Some(slot);
        if let Some(actor) = self.actors.get_mut(slot as usize) {
            actor.active = true;
            actor.move_state.field_72 = FIELD_PLAYER_SPEED_MULT;
        }
        // Scene entry resets the ramp pool (`FUN_8003CDA8`): a ramp the last
        // scene left running must not resize the player on this one.
        self.locomotion.player_scale_ramps.reset_pool();
        // The player's height law and its slot tweens start clear on every
        // scene: a held height the last scene's script raised must not pin
        // the player on this one.
        self.locomotion.player_slot_ramps.reset_pool();
        self.locomotion.player_8e = 0;
        // ...and so does the eased move's `+0x8E` mirror. The MAN load drops
        // the moves themselves (`World::man_load_actor_reset`), so the tick
        // that would take the latch down with its last move never runs: a
        // lift that a scene change cut short held the player at its height
        // in every scene after.
        self.locomotion.eased_mirror_y = None;
        if let Some(actor) = self.actors.get_mut(slot as usize) {
            actor.move_state.flags &= !PLAYER_Y_FROM_8E;
            // A shadow a script dropped (`B1 F8 15`) belongs to that scene:
            // the field initializer allocates a fresh player object from its
            // template on a load (`FUN_801D6704`, `0x801D6D68..0x801D6D7C`).
            // REF: FUN_801D6704
            actor.move_state.flags &=
                !(legaia_render_kernels::drop_shadow::SHADOW_SUPPRESS_BIT | PLAYER_SLOW_FALL_BIT);
            // ...and so do its `+0x24` / `+0x28` angles: the tweens that
            // drive them were just dropped, and a tilt the last scene left
            // would otherwise draw on this one (`World::player_draw_tilt`).
            actor.move_state.render_24 = 0;
            actor.move_state.render_28 = 0;
        }
        self.spawn_player_clip();
        // Every side buffer is fresh on a scene entry (`+0x9A = -1`).
        self.npcs.looks.clear();
        if self.move_vm.ramp_ratio == 0 {
            self.move_vm.ramp_ratio = 1;
        }
        self.reset_field_collision_grid();
    }

    /// Seat the player actor at a field tile centre (`world = tile*128 +
    /// 0x40` - the same tile->world mapping the MAN placement spawns and the
    /// op-`0x3E` region check use, whose inverse is `(world - 0x40) >> 7`).
    ///
    /// This is the warp-arrival placement: a door transition (field-VM op
    /// `0x3F`) carries the destination entry tile in its trailing bytes, and
    /// [`legaia_engine_scene_host::scene_host::SceneHost::tick`] calls this after the destination
    /// scene loads so the player stands at the door it arrived through
    /// instead of the cold-boot spawn. The floor height is sampled so the
    /// player lands on the destination's terrain tier rather than `y = 0`.
    ///
    /// The tile operand is taken **exactly** - retail writes the decoded
    /// coordinate straight onto the player and never consults the collision
    /// grid on arrival, and an authored door tile routinely *is* a closed
    /// cell: a door is a gap in a wall, so its trigger pad sits on the wall
    /// row. Nudging such a seat onto open floor lands the player off the
    /// destination's walk-on band, which is a dead door rather than a
    /// rescued one. Callers naming a *derived* tile - the
    /// `LEGAIA_START_TILE` debug seat, an encounter region's AABB centre -
    /// want [`World::seat_player_at_tile_rescued`] instead.
    ///
    /// The arrival leaves the region box alone: the destination's entry
    /// latched it at this same seat ([`World::seat_player_at_tile`] is the
    /// seat that re-latches).
    pub fn seat_player_on_arrival_tile(&mut self, tile_x: u8, tile_z: u8) {
        self.seat_player_at_tile_inner(tile_x, tile_z, false);
    }

    /// [`World::seat_player_on_arrival_tile`] for a seat no door wrote - a
    /// driver or test placing the player mid-scene. The tile is taken
    /// exactly, and the seat latches the region box and re-plans the
    /// windowed object list at the new tile, as
    /// [`World::seat_player_at_tile_rescued`] and [`World::debug_seat_player`]
    /// do. Without the latch the box stayed on wherever the player stood
    /// before: a New Game seated from Vahn's house into the village kept the
    /// house's box, so the actor cull (`FUN_801D79E8`) dropped every village
    /// placement from the collision candidates and the player walked through
    /// Tetsu.
    pub fn seat_player_at_tile(&mut self, tile_x: u8, tile_z: u8) {
        self.seat_player_at_tile_inner(tile_x, tile_z, false);
        if self.mode == SceneMode::Field {
            self.refresh_field_regions();
            self.recentre_field_window_on_player();
        }
    }

    /// [`World::seat_player_on_arrival_tile`] with a bounded wall rescue: a tile the
    /// walkability grid marks closed is nudged to the nearest open sub-cell
    /// ([`World::nearest_standable_seat`]), and past that radius the
    /// coordinate is returned unchanged.
    ///
    /// For callers whose tile is **derived rather than authored**, where
    /// there is no walk-on band to miss and landing inside a wall blocks
    /// every direction of [`World::step_field_locomotion`] with nothing on
    /// screen to explain it. Never use it on an op-`0x3F` arrival: see
    /// [`World::seat_player_on_arrival_tile`] for why a door tile reads as a wall.
    ///
    /// The seat is a placement no door wrote, so it latches the region box
    /// and re-plans the windowed object list at the new tile, as
    /// [`World::debug_seat_player`] does: a seat that kept the entry's box
    /// left the walk region, the visible-tile crop and the actor cull
    /// planned for wherever the scene put the player first, which drew the
    /// whole map around the seated player until something re-centred.
    pub fn seat_player_at_tile_rescued(&mut self, tile_x: u8, tile_z: u8) {
        self.seat_player_at_tile_inner(tile_x, tile_z, true);
        if self.mode == SceneMode::Field {
            self.refresh_field_regions();
            self.recentre_field_window_on_player();
        }
    }

    fn seat_player_at_tile_inner(&mut self, tile_x: u8, tile_z: u8, rescue: bool) {
        let Some(slot) = self.player_actor_slot else {
            return;
        };
        // Retail entry-byte decode (`FUN_801DE840` case 0x3F): the low 7
        // bits are the tile, the high bit selects the far half of the tile.
        use legaia_engine_vm::field::dispatch_leaves::warp_entry_coord;
        let (ax, az) = (warp_entry_coord(tile_x), warp_entry_coord(tile_z));
        let (wx, wz) = if rescue {
            self.nearest_standable_seat(ax, az)
        } else {
            (ax, az)
        };
        let wy = self.sample_field_floor_height(wx as i32, wz as i32) as i16;
        if let Some(actor) = self.actors.get_mut(slot as usize) {
            actor.move_state.world_x = wx;
            actor.move_state.world_y = wy;
            actor.move_state.world_z = wz;
        }
    }

    /// Arm the arrival facing from a warp's compass sector - the op-`0x3F`
    /// trailing `dir` byte. Retail resolves `dir & 7` through the 8-entry
    /// i16 table at SCUS `0x80073F04` (`[0, 0x200, 0x400, .. 0xE00]` - the
    /// eight 45-degree compass points of the 12-bit angle space) into the
    /// arrival-facing global `_DAT_80073EFC` (`0x801DEBAC`), which the
    /// destination's entry script hands the player (`4C 3A`).
    ///
    /// REF: FUN_801DE840 (case 0x3F facing write, table 0x80073F04)
    pub fn arm_arrival_facing(&mut self, dir: u8) {
        self.locomotion.arrival_facing =
            legaia_engine_vm::field::dispatch_leaves::warp_arrival_facing(dir);
    }

    /// Op `4C 3A`: the player's heading `+0x26` takes the arrival facing.
    /// The table values are retail headings (`0` = facing -Z), the engine's
    /// `render_26` the same angle plus the half-turn (`0` = +Z), so index 0
    /// is a hero facing the default camera rather than turned away from it.
    ///
    /// REF: FUN_801DE840 (`4C 3A`, 0x801E10DC..0x801E10F4)
    pub fn apply_arrival_facing(&mut self) {
        let heading = self.locomotion.arrival_facing.wrapping_add(0x800) & 0x0FFF;
        if let Some(actor) = self
            .player_actor_slot
            .and_then(|slot| self.actors.get_mut(usize::from(slot)))
        {
            actor.move_state.render_26 = heading;
        }
    }

    /// The warp arm's heading store: `_DAT_80073EFC` takes the player's own
    /// `+0x26`, so the entry script a battle's or a minigame's return re-runs
    /// applies the heading the player left with. Without it the `4C 3A`
    /// turned the player to the last door's sector after every fight.
    ///
    /// PORT: FUN_8003AEB0 (`0x8003B628..0x8003B638`)
    pub fn store_arrival_facing_from_player(&mut self) {
        let Some(actor) = self
            .player_actor_slot
            .and_then(|slot| self.actors.get(usize::from(slot)))
        else {
            return;
        };
        let retail = actor.move_state.render_26.wrapping_sub(0x800) & 0x0FFF;
        self.locomotion.arrival_facing = retail;
    }

    /// Capture alignment: stand the player in a retail heading (`+0x26`,
    /// `0` = -Z), with the arrival facing the battle return's loader stored
    /// from it ([`Self::store_arrival_facing_from_player`]), which the
    /// re-run entry script applies. The battle-end film's child only.
    pub fn seed_player_heading(&mut self, heading: i16) {
        if let Some(actor) = self
            .player_actor_slot
            .and_then(|slot| self.actors.get_mut(usize::from(slot)))
        {
            actor.move_state.render_26 = heading.wrapping_add(0x800) & 0x0FFF;
        }
        self.store_arrival_facing_from_player();
    }

    /// Face the player along a warp-arrival compass sector: arm the arrival
    /// facing ([`Self::arm_arrival_facing`]) and apply it at once
    /// ([`Self::apply_arrival_facing`]), the pair the door's `0x3F` and the
    /// destination's entry `4C 3A` perform.
    pub fn face_player_sector(&mut self, dir: u8) {
        self.arm_arrival_facing(dir);
        self.apply_arrival_facing();
    }

    /// One field-VM step. Drives `field_ctx` + `field_pc` from the loaded
    /// `field_bytecode`. No-op when no bytecode is loaded.
    pub fn step_field(&mut self) -> Option<FieldStepResult> {
        if self.field_bytecode.is_empty() {
            return None;
        }
        if let Some(res) = self.step_field_cross_context_cflag() {
            return Some(res);
        }
        if let Some(res) = self.step_field_cross_context_actor_op() {
            return Some(res);
        }
        if let Some(res) = self.step_field_cross_context_bbox() {
            return Some(res);
        }
        // A facing op aimed at a placement (`B8 <id> ..`, `CC <id> 85 ..`)
        // turns that placement, not the system context.
        let pc = self.field_pc;
        let bc = std::mem::take(&mut self.field_bytecode);
        // A facing op that acquires its target (a `B8` turn with a budget,
        // `CC <id> 85|8E|8F`) opens with the acquire guard
        // (`0x801DEE90..0x801DEED8`, `0x801E2148..0x801E2190`): the system
        // caller passes the prologue's halted-target test, and the arm still
        // refuses a target whose halt is up while the spawn bracket is down,
        // keeping the PC for the next pass. The port keeps a placement's halt
        // as its in-flight leg (one landed this game frame included: retail
        // clears the bit on the target's own tick, after the system node, so
        // a zero-budget snap leaves it clear by the next pass).
        if self.facing_acquire_refused(&bc, pc) {
            self.field_bytecode = bc;
            return Some(FieldStepResult::Halt { final_pc: pc });
        }
        let routed = self.run_placement_facing_op(&bc, pc);
        self.field_bytecode = bc;
        if let Some(next_pc) = routed {
            self.field_pc = next_pc;
            return Some(FieldStepResult::Advance { next_pc });
        }
        // The context and the script buffer leave the world for the step, so
        // the host's `&mut World` aliases neither. No host method reaches
        // `world.field_ctx` or `world.field_bytecode`; one that did would
        // see the emptied value, and the assert below names it.
        let mut ctx = std::mem::take(&mut self.field_ctx);
        let bc = std::mem::take(&mut self.field_bytecode);
        let pc = self.field_pc;
        self.note_route_fallthrough(
            crate::world::route_census::RouteRunner::System,
            None,
            &bc,
            pc,
        );
        let mut host = FieldHostImpl { world: self };
        // A player-aimed `+0x72` write (every kingdom map's entry script
        // opens with `CC F8 40 00 0C 00 00`) lands on the player, not on the
        // system context: `field_step_routed`.
        let res = field_step_routed(&mut host, &mut ctx, &bc, pc);
        debug_assert!(
            self.field_bytecode.is_empty(),
            "a field-host method installed a script mid-step"
        );
        self.field_ctx = ctx;
        self.field_bytecode = bc;
        match &res {
            FieldStepResult::Advance { next_pc } => self.field_pc = *next_pc,
            FieldStepResult::Yield { resume_pc } => self.field_pc = *resume_pc,
            FieldStepResult::Halt { final_pc } => self.field_pc = *final_pc,
            FieldStepResult::Pending { pc, .. } | FieldStepResult::Unknown { pc, .. } => {
                self.field_pc = *pc;
            }
        }
        Some(res)
    }

    /// A system-script `CFLAG_SET` / `CFLAG_CLR` aimed at another actor
    /// (`B1 <id> <bit>` / `B2 <id> <bit>`): `FUN_8003C83C` resolves `<id>`
    /// through the actor list and the write lands on **that** actor's
    /// `+0x10`, not on the system context. Raising bit 8 (`0x100`) engages
    /// the target: its per-actor tick then runs its script from where its
    /// last interaction's `0x21` left the PC (`FUN_8003BC08`,
    /// `0x8003BD10..0x8003BD38` -> `FUN_80039B7C`). `tunnelc`'s `P1[0]` is
    /// the case: on the post-battle pass it tests `0x361` and runs
    /// `B1 0C 08`, which restarts Xain's record past the `3E FF 0A` / `21`
    /// that staged the fight - the post-fight scene that sets `0x1D5`.
    ///
    /// A placed object's bind context resolves here too: the write lands on
    /// its `+0x10` as on a placement's, and only a placement's bit-8 write
    /// queues an engagement. `jouind`'s `P1[0]` raises bit 12 on objects
    /// `9..=12` (`B1 <id> 0C`, behind the `0x4C0` / `0x4C1` tests) after their
    /// bind prologues dropped it (`32 0C`), so their op-`0x4B` morphs draw
    /// held at peak - the collapsed flesh walls; routed to the system
    /// context instead, the walls stood at full height. The player (`0xF8`)
    /// and the system context (`0xFB`) take the ordinary step. The system
    /// context bypasses the halted-target early-out, as retail's
    /// `+0x50 == 0xFB` test does (`0x801DE90C..0x801DE940`).
    ///
    /// REF: FUN_801DE840 (cases 0x31 / 0x32), FUN_8003C83C, FUN_8003BC08
    fn step_field_cross_context_cflag(&mut self) -> Option<FieldStepResult> {
        let pc = self.field_pc;
        let op = *self.field_bytecode.get(pc)?;
        if op != 0xB1 && op != 0xB2 {
            return None;
        }
        let target = *self.field_bytecode.get(pc + 1)?;
        let bit = *self.field_bytecode.get(pc + 2)? & 0x1F;
        if !self.poke_channel_cflag(op, target, bit) {
            return None;
        }
        let next_pc = pc + 3;
        self.field_pc = next_pc;
        Some(FieldStepResult::Advance { next_pc })
    }

    /// Land a cross-context `CFLAG_SET` / `CFLAG_CLR` (`B1 <id> <bit>` /
    /// `B2 <id> <bit>`) on the target actor's `+0x10`: the write
    /// [`Self::step_field_cross_context_cflag`] makes for the system script
    /// and the talk runner makes for a conversation. `false` when `<id>` is
    /// the player, the system context or no channel, so the caller keeps its
    /// own step. See that function for the bit-8 engagement.
    ///
    /// REF: FUN_801DE840 (cases 0x31 / 0x32), FUN_8003C83C
    pub(crate) fn poke_channel_cflag(&mut self, op: u8, target: u8, bit: u8) -> bool {
        if target == legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET || target == 0xFB {
            return false;
        }
        let Some(ci) =
            legaia_engine_field::field_channels::resolve_target(&self.field_vm.channels, target)
        else {
            return false;
        };
        let ch = &mut self.field_vm.channels[ci];
        let mask = 1u32 << bit;
        if ch.object_bind {
            let before = ch.ctx.flags;
            if op == 0xB1 {
                ch.ctx.flags |= mask;
            } else {
                ch.ctx.flags &= !mask;
            }
            // The object's prop carries the same word for the collision
            // layer ([`Self::poke_object_prop_cflags`]).
            let (key, after) = (ch.placement_index, ch.ctx.flags);
            self.poke_object_prop_cflags(key, before, after);
        } else if op == 0xB1 {
            // The engine runs no placement channel on its own (the touch
            // and this engagement play its interactions), so a stale `0x100`
            // left by the spawn pre-run does not mean the context is already
            // running: every bit-8 write queues the interaction.
            let engaging = mask == 0x100;
            ch.ctx.flags |= mask;
            if mask == 0x100 {
                ch.ctx.saved_26 = ch.ctx.field_26;
            }
            if engaging
                && !self
                    .field_vm
                    .pending_engagements
                    .contains(&ch.placement_index)
            {
                self.field_vm.pending_engagements.push(ch.placement_index);
            }
        } else {
            ch.ctx.flags &= !mask;
        }
        true
    }

    /// A system-script op aimed at another actor's own words: `FUN_8003C83C`
    /// resolves the extended target `<id>` through the actor list and the op
    /// runs against **that** actor's context, not the system context's.
    /// Two families route here:
    ///
    /// - `MOVE_TO` (`A3 <id> <x> <z>`), for any channel: the seat lands on the
    ///   target's `+0x14` / `+0x18`. A placed object parked at the hide box
    ///   `(0x7F, 0x7F)` stops drawing ([`Self::hidden_object_records`]), and a
    ///   placement the op moves has its position surfaced at once, as the
    ///   cutscene timeline's poke does.
    /// - the clip-control writes on a **placed object** - `LFLAG_SET` /
    ///   `LFLAG_CLR` (`AB` / `AC <id> <bit>`) and `4C 35` / `4C 36`
    ///   (`CC <id> 35`, the hold + restart + clamp freeze): the bits land on
    ///   the object's `+0x62`, which its anim tick reads every frame, so the
    ///   prop's clip state takes them at once.
    ///
    /// `rugi`'s `P1[0]`, with the wall opened (`0x57B`), is the case for
    /// both: it freezes the two gate leaves (`CC 01 35`, `CC 02 35`) on the
    /// first frame of their clips - the lowered pose - and parks partition-0
    /// record 6, the stone block the opening leaves behind, with
    /// `A3 06 7F 7F`. Stepped on the system context, the leaves kept looping
    /// their raise and the block stayed, a wall across the floor in front of
    /// the save crystal.
    ///
    /// The player (`0xF8`) and the system context (`0xFB`) take the ordinary
    /// step, as does an id no channel carries. A halted target does not
    /// refuse the op: the dispatcher's halted-target early-out exempts a
    /// system-context caller (`0x801DE938..0x801DE940`), so `conc2`'s entry
    /// script parks its light shaft (`A3 0B 7F 7F`) while the shaft's own
    /// compass walk still holds `0x400`, and the walk lands it one step on
    /// from the hide box, where retail RAM holds it (`(16192, 16320)`).
    ///
    /// REF: FUN_801DE840 (cases 0x23, 0x2B, 0x2C, 0x4C nibble 3), FUN_8003C83C
    fn step_field_cross_context_actor_op(&mut self) -> Option<FieldStepResult> {
        let pc = self.field_pc;
        let op = *self.field_bytecode.get(pc)?;
        let target = *self.field_bytecode.get(pc + 1)?;
        if op == 0xA3 && target == legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET {
            return self.step_field_player_move_to();
        }
        if target == legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET || target == 0xFB {
            return None;
        }
        let clip_control = op == 0xAB
            || op == 0xAC
            || (op == 0xCC && matches!(self.field_bytecode.get(pc + 2), Some(&(0x35 | 0x36))));
        let object_seat = op == 0xCC && self.field_bytecode.get(pc + 2) == Some(&0x51);
        // Every other op whose arm works off `s5` lands on the actor the id
        // names, as it does from any record: `koin1`'s entry re-stages the
        // six cabinet objects with `CC 02..07 50 <model>`, `town0e`'s loop
        // waits on a villager's clip cursor (`CC 07 8C 05 00`) before it
        // installs the ambient tree at the villager (`B4 07 30 01`), and
        // `nilboa` lifts its objects with `CC 09 42 ..`. Run on the system
        // context, the models never changed, the cursor test always passed
        // and the tree staged at the system context's seat.
        // REF: FUN_801DE840 (0x801DE894..0x801DE8B4), FUN_8003C83C
        if is_resolved_actor_word_op(&self.field_bytecode, pc)
            && let Some(ci) =
                legaia_engine_field::field_channels::resolve_target(&self.field_vm.channels, target)
            && !(clip_control && self.field_vm.channels[ci].object_bind)
        {
            let bc = std::mem::take(&mut self.field_bytecode);
            let res = {
                let mut host = FieldHostImpl { world: self };
                step_on_resolved_channel(&mut host, ci, 0xFB, &bc, pc)
            };
            self.field_bytecode = bc;
            match &res {
                FieldStepResult::Advance { next_pc } => self.field_pc = *next_pc,
                FieldStepResult::Yield { resume_pc } => self.field_pc = *resume_pc,
                FieldStepResult::Halt { final_pc } => self.field_pc = *final_pc,
                FieldStepResult::Pending { pc, .. } | FieldStepResult::Unknown { pc, .. } => {
                    self.field_pc = *pc;
                }
            }
            return Some(res);
        }
        if op != 0xA3 && !clip_control && !object_seat {
            return None;
        }
        let ci =
            legaia_engine_field::field_channels::resolve_target(&self.field_vm.channels, target)?;
        let object = self.field_vm.channels[ci].object_bind;
        if (clip_control || object_seat) && !object {
            return None;
        }
        let width = legaia_scene_formats::field_disasm::decode(&self.field_bytecode, pc)
            .ok()
            .map(|i| i.size)
            .filter(|&n| n > 0)?;
        let mut channels = std::mem::take(&mut self.field_vm.channels);
        let bc = std::mem::take(&mut self.field_bytecode);
        // A placed object's `+0x62` is one word, which its clip tick writes
        // too: the copy the op works on takes the tick's bits first, and only
        // the bits the op moved reach the prop after
        // ([`Self::poke_object_prop_words`]), as from any other record.
        if clip_control && object {
            let key = channels[ci].placement_index;
            self.mirror_object_tick_bits(key, &mut channels[ci].ctx.local_flags);
        }
        let clip_words = (channels[ci].ctx.local_flags, channels[ci].ctx.field_6a);
        self.field_vm.executing_channel = (!object).then_some(channels[ci].placement_index as u8);
        self.field_vm.executing_object = object.then_some(channels[ci].placement_index as u16);
        // The caller is the system context (`+0x50 == 0xFB`), which the
        // dispatcher lets through a halted target: a placed object mid-walk
        // still takes the seat (`conc2`'s light shaft, parked by `A3 0B 7F 7F`
        // while its bind prologue's compass walk runs).
        let res = {
            let mut host = FieldHostImpl { world: self };
            vm::field::step_from_caller(&mut host, &mut channels[ci].ctx, 0xFB, &bc, pc)
        };
        self.field_vm.executing_channel = None;
        self.field_vm.executing_object = None;
        let c = &channels[ci];
        if op == 0xA3
            && !object
            && let Ok(slot) = u8::try_from(c.placement_index)
        {
            self.npcs
                .positions
                .insert(slot, (c.ctx.world_x as i16, c.ctx.world_z as i16));
            self.npcs.motions.remove(&slot);
        }
        // Written whole, the copy's stale bits landed on the prop with the
        // op's: a restart request the tick had long consumed re-snapped the
        // clip, an end latch it had raised dropped, and the bits the prop's
        // spawn program left were lost.
        // REF: FUN_801DE840 (cases 0x2B / 0x2C at 0x801DED04 / 0x801DED24 on `s5`), FUN_800204F8
        if clip_control {
            self.poke_object_prop_words(
                c.placement_index,
                (clip_words.0, c.ctx.local_flags),
                (clip_words.1, c.ctx.field_6a),
            );
        }
        self.field_vm.channels = channels;
        self.field_bytecode = bc;
        let next_pc = match res {
            FieldStepResult::Advance { next_pc } => next_pc,
            _ => pc + width,
        };
        self.field_pc = next_pc;
        Some(FieldStepResult::Advance { next_pc })
    }

    /// A system-script `BBOX_TEST` aimed at an actor other than the player
    /// (`CD <id> x0 z0 x1 z1 lo hi`): the box is tested against **that**
    /// actor's position. The dispatcher resolves the id through
    /// `FUN_8003C83C` and the `0x4D` arm reads the resolved actor's
    /// `+0x14` / `+0x18`; stepped on the system context, every such test read
    /// the player instead (the context [`Self::sync_field_ctx_player_anchor`]
    /// seats on the player for the `CD F8` tests).
    ///
    /// `nilboa`'s entry script is the case: it raises `0x4F2`, which lets the
    /// Three Tunnels' boulders `P1[13]` / `P1[14]` be pushed, while the leader
    /// **or member `0x31`** stands in `(53..55, 62..64)` (`+0x4D4` / `+0x4DF`).
    /// The Fire Ravine leader pushes them while the member left behind in
    /// the box holds the flag up; read off the player, the flag dropped the
    /// moment the leader swapped away.
    ///
    /// A placed NPC answers with its live field position (the outgoing
    /// leader's actor takes the player's pose there on a swap); an id no
    /// channel carries takes the ordinary step.
    ///
    /// REF: FUN_801DE840 (case 0x4D), FUN_8003C83C
    fn step_field_cross_context_bbox(&mut self) -> Option<FieldStepResult> {
        let pc = self.field_pc;
        if *self.field_bytecode.get(pc)? != 0xCD {
            return None;
        }
        let target = *self.field_bytecode.get(pc + 1)?;
        if target == legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET || target == 0xFB {
            return None;
        }
        let ci =
            legaia_engine_field::field_channels::resolve_target(&self.field_vm.channels, target)?;
        let c = &self.field_vm.channels[ci];
        let mut ctx = c.ctx.clone();
        if !c.object_bind
            && let Ok(slot) = u8::try_from(c.placement_index)
            && let Some(&(x, z)) = self.npcs.positions.get(&slot)
        {
            ctx.world_x = x as u16;
            ctx.world_z = z as u16;
        }
        let bc = std::mem::take(&mut self.field_bytecode);
        let res = {
            let mut host = FieldHostImpl { world: self };
            vm::field::step(&mut host, &mut ctx, &bc, pc)
        };
        self.field_bytecode = bc;
        match res {
            FieldStepResult::Advance { next_pc } => {
                self.field_pc = next_pc;
                Some(FieldStepResult::Advance { next_pc })
            }
            other => Some(other),
        }
    }

    /// A system-script `MOVE_TO` aimed at the player (`A3 F8 <x> <z>`):
    /// `FUN_8003C83C(0xF8)` returns the player object `*0x8007C364`, so the
    /// op's seat writes the **player's** `+0x14` / `+0x18`, and the identity
    /// compare at `0x801DEC7C` (`bne s5, *(0x8007C348 + 0x1C)`) takes the
    /// player arm: the camera re-centre `FUN_80017EC8` on the operand tile.
    /// Stepped on the system context instead, the seat landed on the system
    /// context's own words and the player stayed where the arrival put it.
    ///
    /// The inn dreams are the case: `dream` P2[5] hands the party back with a
    /// `0x3F` whose entry tile is the off-map `(0x7F, 0x7F)`, and the
    /// destination's entry script seats them - `retock` P1[0] tests `0x588`,
    /// clears it and runs `A3 F8 F4 8B`, the bed in the inn.
    ///
    /// REF: FUN_801DE840 (case 0x23, `0x801DEBB0..0x801DECA8`), FUN_8003C83C
    fn step_field_player_move_to(&mut self) -> Option<FieldStepResult> {
        let pc = self.field_pc;
        let mut player_ctx = vm::field::FieldCtx {
            script_id: u16::from(legaia_engine_scene::field_env::PLAYER_ANCHOR_TARGET),
            flags: 0x0100_0000,
            ..Default::default()
        };
        let bc = std::mem::take(&mut self.field_bytecode);
        let res = {
            let mut host = FieldHostImpl { world: self };
            vm::field::step(&mut host, &mut player_ctx, &bc, pc)
        };
        self.field_bytecode = bc;
        let next_pc = match res {
            FieldStepResult::Advance { next_pc } => next_pc,
            _ => pc + 4,
        };
        if let Some(slot) = self.player_actor_slot
            && let Some(a) = self.actors.get(slot as usize)
        {
            let (x, z) = (a.move_state.world_x, a.move_state.world_z);
            let y = self.sample_field_floor_height(i32::from(x), i32::from(z)) as i16;
            if let Some(a) = self.actors.get_mut(slot as usize) {
                a.move_state.world_y = y;
            }
        }
        // The slice's later `CD F8` box tests read the player where it now
        // stands (`balden`'s per-frame loop tests the inn bands right after
        // its `A3 F8 F7 CC`).
        self.sync_field_ctx_player_anchor();
        self.field_pc = next_pc;
        Some(FieldStepResult::Advance { next_pc })
    }

    /// One retail **frame slice** of the loaded field-VM script: keep
    /// executing opcodes until the context parks, exactly as retail's
    /// per-context runner does.
    ///
    /// [`Self::step_field`] is a single *instruction*. Retail never runs a
    /// context one instruction per frame - `FUN_8003CF7C` (and the identical
    /// loop `FUN_8003AB2C` runs when it installs the ctx-`0xFB` system script
    /// at scene load) calls the VM in a loop and leaves it only when one of
    /// three things happens:
    ///
    /// 1. the instruction it just executed was the `0x21` NOP - the authored
    ///    end-of-frame marker (`beq s0,s4` against `li s4,0x21`);
    /// 2. the returned PC equals the PC it went in with - a wait / halt
    ///    parking the context on its own instruction (`beq s2,v0`);
    /// 3. the byte at the new PC has `op & 0x7F < 0x20` - the text-segment /
    ///    terminator band, i.e. the script has walked into a dialogue payload
    ///    (`andi v0,s0,0x7f; sltiu v0,v0,0x20`).
    ///
    /// The same guard is applied before the first instruction, so a slice
    /// never *starts* inside text either.
    ///
    /// The per-actor channel runner has always paced itself this way (retail `FUN_80039B7C`'s own `0x21` break); the
    /// system script did not, and one op per tick is a ~20x slowdown on a
    /// scene's per-frame system loop. Concretely, `town01` `P1[0]` starts BGM
    /// 2016 at `+0x000C` and stops it 32 instructions later at `+0x0061` on a
    /// first visit: retail does both inside the load frame and nothing is
    /// heard, while one-op-per-tick plays half a second of it. The same loop
    /// carries the player-position bbox tests that pick the scene's per-region
    /// clear colour (`4C 13`), so those tracked the player at 3 Hz instead of
    /// per frame.
    ///
    /// Returns the last [`FieldStepResult`] the slice produced, or `None` when
    /// there is no bytecode / the PC already sits in the text band.
    ///
    /// REF: FUN_8003CF7C (the loop is `inline_dialogue::run_to_next_text`)
    /// REF: FUN_8003AB2C (the same loop, run once at scene-script install)
    ///
    /// The first slice after a field entry stands for the install's own
    /// (`FUN_8003AB2C`), which the field init runs before it settles the BGM
    /// swap and clears sound-flag bit 2: it ends the entry latch
    /// ([`crate::world::AudioState::bgm_entry_latch`]).
    pub fn step_field_frame_slice(&mut self) -> Option<FieldStepResult> {
        // The system channel's tick is the entity tick `FUN_801DA51C`, once a
        // game frame: it runs the script and then, at its tail, clears a
        // `-1000` landed sentinel a kind-0 warp parked in `_DAT_8007B6B0`
        // (`0x801DA7C4..0x801DA7D8`). So the pass after a landing reads the
        // sentinel - `4C 2x` turns the player by the octants it moves under it
        // - and the word is gone before the next.
        let channel_tick = self.clock.script_slice_due()
            || self.field_vm.system_install_pass
            || self.audio.bgm_field_init_open;
        if channel_tick {
            self.field_vm.system_slice_ops = (0, 0);
        }
        let last = self.run_field_frame_slice();
        if channel_tick {
            legaia_engine_field::field_warp_tile::clear_landed_sentinel(&mut self.locomotion.warp);
        }
        self.field_vm.system_install_pass = false;
        self.field_vm.ambient_emitter_linked = true;
        self.audio.end_field_init_bgm_window();
        last
    }

    fn run_field_frame_slice(&mut self) -> Option<FieldStepResult> {
        if self.field_bytecode.is_empty() {
            return None;
        }
        // A minigame's way back latches MAIN INIT (`sh v0,-0x47C4(at)` at
        // `0x80026038`), so the script the floor was left on takes no further
        // slice: the entry re-run installs it afresh. A slice here spent the
        // arena's return latch (`koin1`, `0x509`) on the old copy, and the
        // loser's record never spawned.
        // REF: FUN_80026018
        if self.minigames.entry_rerun_pending {
            return None;
        }
        // Retail's pre-loop guard: a context whose PC sits on a text /
        // terminator byte executes nothing at all this frame.
        if self.field_bytecode.get(self.field_pc)? & 0x7F < 0x20 {
            return None;
        }
        // The system SM runs from the actor-list walk, once per game frame
        // (`FrameClock::script_slice_due`). The install's own pass (the
        // first slice after a load) runs whenever it comes.
        // REF: FUN_8002519C, FUN_801DA51C, FUN_8003AB2C
        if !self.clock.script_slice_due()
            && !self.field_vm.system_install_pass
            && !self.audio.bgm_field_init_open
        {
            return None;
        }
        // The system script is driven by the SYSTEM entity's tick
        // `FUN_801DA51C`, which runs it through the interaction runner
        // `FUN_80039B7C` only while the entity state `+0x8A` is 0 (not mid
        // encounter, `0x801DA750`) - and which starts a NEW pass only while
        // the player's `+0x10 & 0x80000` is down (`0x801DA794..0x801DA7AC`);
        // a pass already open continues regardless (`0x801DA78C`). Every
        // engaged interaction context raises that player bit on each frame
        // it runs (`0x80039DB8..0x80039DD4`), so a scene's system loop sits
        // out an NPC beat, a spawned record or a cutscene and resumes when
        // they release the player. The Rim Elm bee beat depends on it: its
        // `SET 0x5C0` precedes `3E FF 03` by an eight-frame wait, and the
        // system loop's `0x5C0` test spawns the fight's outcome record - it
        // must see the flag only on the post-battle pass.
        // The bit is the one the records left last frame: the system node
        // stands ahead of them in the walk. `town0b` `P2[19]` and `P2[28]`
        // close on `4C CD` / `21`, and the scene script snaps its zone pose
        // a game frame later.
        if self.field_scripts_held_for_battle()
            || (!self.field_vm.system_pass_open
                && (std::mem::take(&mut self.field_vm.engaged_ahead_of_records)
                    || self.engaged_bit_holds_system_pass()
                    || self.dialogue_owns_input()))
        {
            return None;
        }
        self.field_vm.system_pass_open = true;
        let mode = self.mode;
        // Re-seat the system context's position anchor on the live player
        // before the slice runs. See [`Self::sync_field_ctx_player_anchor`].
        // The kingdom overworld is a mode-3 field-run scene in retail and its
        // `P1[0]` park loop opens on the same `CD F8` whole-map box test, so
        // it needs the anchor as much as a field does.
        if matches!(
            mode,
            legaia_engine_mode::mode::SceneMode::Field
                | legaia_engine_mode::mode::SceneMode::WorldMap
        ) {
            self.sync_field_ctx_player_anchor();
        }
        // The slice itself is retail's helper
        // ([`legaia_engine_field::inline_dialogue::run_to_next_text`]): (1) the
        // `0x21` NOP is the authored frame boundary; (2) a PC that did not
        // move is a park (wait, halt, unimplemented op); (3) the next byte
        // being a text segment ends the slice.
        let mut last = None;
        let slice = legaia_engine_field::inline_dialogue::run_to_next_text(
            self,
            self.field_pc,
            FIELD_FRAME_SLICE_BUDGET,
            |w, pc| w.field_bytecode.get(pc).copied(),
            |w, pc| {
                let op = w.field_bytecode.get(pc).copied().unwrap_or(0);
                w.field_vm.system_slice_ops.0 += 1;
                w.field_vm.system_slice_ops.1 += u32::from(op & 0x80 != 0);
                last = w.step_field();
                last.as_ref()?;
                // Retail has no fourth condition here because a scene change
                // tears the context down; the engine queues the request and
                // drains it after the tick, so the loop has to stop itself or
                // the ops after a `0x3F` run against the scene that is already
                // going away. Same for a mode flip (a scripted battle) - the
                // frame belongs to the new mode from that instruction on.
                //
                // No entry script exercises this today: a disassembly of
                // `P1[0]` in all 124 CDNAME scenes finds zero `SceneChange`
                // ops, and scene changes live in the partition-2 timeline
                // records and the partition-1 interaction records that other
                // steppers drive. It is here because the cost of being wrong is
                // executing a dead scene's bytecode, and this is the only
                // driver that runs a whole slice.
                if w.mode != mode
                    || w.pending_named_scene_transition.is_some()
                    || w.pending_scene_transition.is_some()
                {
                    return None;
                }
                Some(w.field_pc)
            },
        );
        if Self::slice_ends_runner_pass(&slice) {
            // The pass ends: the runner clears the context's engaged bit on
            // the executed `0x21` (`0x80039E68..0x80039E7C`).
            self.field_vm.system_pass_open = false;
        }
        last
    }

    /// Whether the script runner's op loop ends its context's pass on this
    /// slice: an executed raw `0x21` (`beq s0,s4` at `0x80039E20`), or a
    /// slice whose last byte reads `0x21` once its extended bit is masked off
    /// (`andi a2,s0,0x7f` / `bne a2,0x21` at `0x80039E58..0x80039E60`) - a
    /// stalled `A1 <id>`, whose target the dispatcher did not resolve, so it
    /// returned the PC it was given (`0x801DE8BC..0x801DE8DC`).
    ///
    /// PORT: FUN_80039B7C (`0x80039E20`, `0x80039E58..0x80039E60`, the pass's end test)
    pub fn slice_ends_runner_pass(slice: &legaia_engine_field::inline_dialogue::Slice) -> bool {
        use legaia_engine_field::inline_dialogue::SliceEnd;
        match slice.end {
            SliceEnd::FrameMark => true,
            SliceEnd::Parked => slice.byte & 0x7F == 0x21,
            SliceEnd::Text | SliceEnd::Stopped => false,
        }
    }

    /// Run the just-loaded scene-entry system script's **install slice**: the
    /// one `0x21`-bounded pass retail runs inside the MAN loader, before the
    /// scene's first frame. Returns whether it ran.
    ///
    /// `FUN_8003AEB0` calls `FUN_8003AB2C` at `0x8003BAD8`, after the
    /// partition-1 spawn loop (`FUN_8003A1E4`, `0x8003B8D4`), the object
    /// binds (`FUN_8003A55C`, `0x8003B908`) and the player's entry seat
    /// (`0x8003BAA4..0x8003BAC4`, from `_DAT_80073EF4` / `_DAT_80073EF8`).
    /// The install gates on the first opcode being `0x24` / `0x25`
    /// (`0x8003AD18..0x8003AD20`) and on it not being a text byte
    /// (`0x8003AD2C..0x8003AD34`), then calls the dispatcher until the op it
    /// ran was `0x21` (`0x8003AD58`), the PC did not move (`0x8003AD68`) or
    /// the next byte is text (`0x8003AD84`) - the loop
    /// [`Self::step_field_frame_slice`] runs once per frame. The first frame
    /// then runs the script's **second** pass.
    ///
    /// The engine's scene entry hands the world on to its host's own staging
    /// (the live loop, the save hydration, the door seat), so the slice runs
    /// at the head of the first tick
    /// ([`Self::step_install_slice_ahead_of_records`]), and that tick's system
    /// pass is the second. Run as the tick's only pass, the engine stood one
    /// pass behind retail for the whole visit.
    ///
    /// The same routine tops the encounter step counter up ahead of its tests
    /// on the script (`0x8003AC78..0x8003ACAC`). A battle's or a minigame's
    /// return leaves that to this call, so its two `rand()` draws fall inside
    /// the load, as in retail, and not on the fight's last frame.
    ///
    /// PORT: FUN_8003AB2C (the install slice, `0x8003AD0C..0x8003AD88`)
    pub fn run_entry_script_install_slice(&mut self) -> bool {
        if std::mem::take(&mut self.encounters.return_top_up_owed) {
            self.top_up_encounter_step_counter();
        }
        if !self.field_vm.system_install_pass
            || !matches!(self.field_bytecode.get(self.field_pc), Some(&(0x24 | 0x25)))
        {
            return false;
        }
        let before = self.queued_sfx_ring_ops();
        self.field_vm.in_install_slice = true;
        self.step_field_frame_slice();
        self.field_vm.in_install_slice = false;
        self.settle_load_cues(before);
        true
    }

    /// Run the install slice inside a held field load, where retail runs it:
    /// `FUN_801D6704` calls the MAN loader (whose `FUN_8003AB2C` runs the
    /// slice) ahead of its poller loop (`0x801D72D4..0x801D7320`), so a start
    /// the slice makes is loaded and sounding while the screen is still
    /// black. The host calls this on the hold tick the track's read ends
    /// ([`legaia_engine_system::mode_entry_init::field_init_track_settled`]),
    /// which is when the start is first heard; nothing the slice writes is
    /// read by anything before that.
    ///
    /// Everything but the BGM words waits for the first field frame
    /// ([`Self::release_load_slice_queues`]): the hosts step their cue ring,
    /// camera and effects on every tick, a hold's included, and retail steps
    /// none of them in mode `2`. Returns whether the slice ran; one that did
    /// leaves the first tick only the script's second pass.
    ///
    // REF: FUN_801D6704 (the order of the install and the poller loop)
    // REF: FUN_8003AEB0, FUN_8003AB2C, FUN_800243F0
    pub fn run_install_slice_in_load(&mut self) -> bool {
        use legaia_engine_field::field_events::FieldEvent;
        if self.field_vm.load_slice_queues.is_some() || !self.run_entry_script_install_slice() {
            return false;
        }
        let (bgm, events) = std::mem::take(&mut self.pending_field_events)
            .into_iter()
            .partition(|e| {
                // The ending theme is no poller's track: the init reads it
                // and starts it as the last thing it does (`0x801D72BC`), so
                // it waits for the field with the rest.
                // REF: FUN_801D6704 (0x801D71A0..0x801D72D0)
                matches!(e, FieldEvent::Bgm { text_id, .. }
                    if u32::from(*text_id)
                        != legaia_engine_system::mode_entry_init::FIELD_BGM_TWO_PART_ID)
            });
        self.pending_field_events = bgm;
        self.field_vm.load_slice_queues = Some(Box::new(crate::world::LoadSliceQueues {
            events,
            ring_ops: std::mem::take(&mut self.audio.sfx_ring_ops),
            xa_cues: std::mem::take(&mut self.audio.field_xa_cues),
            zone_requests: std::mem::take(&mut self.camera.zone_requests),
        }));
        // Parked arms snap on the live player when they run.
        self.camera.zone_request_players.clear();
        true
    }

    /// Park the cues the scene's install left on the ring
    /// ([`Self::settle_load_cues`]) for the first field frame: nothing drains
    /// or ages the ring inside a held load. The mode init's sustained
    /// teardown (`FUN_80017910`) is not a ring write and stays where it is.
    /// The host calls this as it arms the hold.
    ///
    // REF: FUN_801D6704, FUN_8003AEB0
    pub fn park_load_install_cues(&mut self) {
        use legaia_engine_system::sound_state::SfxRingOp;
        let (now, cues) = std::mem::take(&mut self.audio.sfx_ring_ops)
            .into_iter()
            .partition(|op| matches!(op, SfxRingOp::ReleaseSustained));
        self.audio.sfx_ring_ops = now;
        self.field_vm.load_install_cues = cues;
    }

    /// Hand the first field frame what [`Self::run_install_slice_in_load`]
    /// and [`Self::park_load_install_cues`] parked, ahead of what the frame
    /// queues itself.
    pub fn release_load_slice_queues(&mut self) {
        let mut cues = std::mem::take(&mut self.field_vm.load_install_cues);
        let Some(parked) = self.field_vm.load_slice_queues.take() else {
            self.audio.sfx_ring_ops.splice(0..0, cues);
            return;
        };
        cues.extend(parked.ring_ops);
        self.audio.sfx_ring_ops.splice(0..0, cues);
        self.pending_field_events.splice(0..0, parked.events);
        self.audio.field_xa_cues.splice(0..0, parked.xa_cues);
        self.camera.zone_requests.splice(0..0, parked.zone_requests);
    }

    /// Seat the ctx-`0xFB` system context's position anchor on the **live**
    /// player actor.
    ///
    /// The scene system script addresses the player as cross-context target
    /// `0xF8`, which retail resolves to the live player object
    /// (`_DAT_8007C364`) and reads `+0x14`/`+0x18` off *each time*. The
    /// system context has no position of its own, so the engine keeps the
    /// player's in `field_ctx` - and it has to re-seat it every frame slice,
    /// not once at scene load, because the script's park loop re-evaluates
    /// its `CD F8` bounding-box tests on every pass.
    ///
    /// Seeding it once was a live defect rather than a rounding error: the
    /// script buffer's install resets `field_ctx` to the default (position
    /// `0, 0`), and only the three opening scenes run the load-frame pre-run
    /// that re-seats it, so every other scene evaluated its `CD F8` tests
    /// against the **origin** for the whole visit. `conc`'s entry script is
    /// the measurable case: its park loop sets system flag `0x6DE` whenever
    /// the player is outside tiles `10..=51` x `14..=72`, and tile `(-1,-1)`
    /// is outside, so the flag latched on regardless of where the player
    /// stood. The same loop carries each scene's camera-parameter bbox
    /// gates.
    ///
    /// REF: FUN_8003CF7C (the per-frame slice this precedes)
    pub fn sync_field_ctx_player_anchor(&mut self) {
        if let Some(slot) = self.player_actor_slot
            && let Some(a) = self.actors.get(slot as usize)
        {
            self.field_ctx.world_x = a.move_state.world_x as u16;
            self.field_ctx.world_z = a.move_state.world_z as u16;
        }
    }

    /// Run the just-loaded scene-entry system script (ctx `0xFB`) through the
    /// passes retail runs before the scene's cutscene record takes the player.
    ///
    /// Retail's install (`FUN_8003AB2C`, `0x8003AD3C..0x8003AD88`) calls the
    /// dispatcher `FUN_801DE840` op after op and leaves after the op it ran
    /// was `0x21` (`beq s0,s4`, `s4 = 0x21`, at `0x8003AD58`), on a PC that did
    /// not move (`0x8003AD68`), or on a text byte (`0x8003AD84`). Each later
    /// frame the system SM `FUN_801DA51C` runs one more `0x21`-bounded pass,
    /// until a context holds the player - here, the opening's cutscene record,
    /// which the entry script itself spawns with op `0x44`: `opstati` inside
    /// the install slice, `opurud` on the second pass, `opdeene` on the third
    /// (after its body has run the `0x52F` arrival-fade arm and the one-hot
    /// region selector `0x19B..0x1AA` at the arrival tile).
    ///
    /// The engine installs those records as the cutscene timeline at scene
    /// entry, so the timeline would hold the player from the first tick and
    /// the passes before the spawn would never run. This runs them in the
    /// load frame instead: whole `0x21`-bounded passes, ending with the pass
    /// that executes the spawn, which leaves the system context where
    /// retail's sits once the record has taken over (`opdeene`: PC `0x99`, the
    /// pass closed). Without the pass boundary the run went on through the
    /// per-frame loop until its step budget, re-evaluating the region
    /// selector and ending mid-pass with the pass open - so the next tick
    /// finished the pass at whatever seat it then saw.
    ///
    /// REF: FUN_8003AB2C (system-script install slice), FUN_801DA51C (system
    /// SM pass gate)
    ///
    /// Returns whether the script spawned its record. `opdeene`'s tests flag
    /// `0x566` ahead of the spawn (`+0x90`) and raises it with it (`+0x94`),
    /// so an entry with the flag up plays no opening.
    pub fn pre_run_entry_script(&mut self) -> bool {
        const ENTRY_SCRIPT_STEP_BUDGET: usize = 2048;
        // Passes retail runs at most before the spawn (opdeene's three), with
        // headroom; a script that never spawns stops here.
        const ENTRY_SCRIPT_PASS_LIMIT: usize = 8;
        self.sync_field_ctx_player_anchor();
        let mut passes = 0usize;
        let mut spawned = false;
        for _ in 0..ENTRY_SCRIPT_STEP_BUDGET {
            let op = self.field_bytecode.get(self.field_pc).copied();
            let result = self.step_field();
            if op == Some(0x44) {
                spawned = true;
                if passes == 0
                    && let Some(tl) = self.cutscene.timeline.as_mut()
                {
                    tl.ahead_of_emitter = true;
                }
            }
            if op == Some(0x21) {
                // The executed `0x21` ends the pass - and the first pass is
                // the install's slice, which ends the entry latch.
                self.field_vm.system_pass_open = false;
                self.audio.end_field_init_bgm_window();
                passes += 1;
                self.field_vm.ambient_emitter_linked = true;
                if spawned || passes >= ENTRY_SCRIPT_PASS_LIMIT {
                    break;
                }
                self.field_vm.system_pass_open = true;
            }
            match result {
                // Continue through `Yield` as well as `Advance`: several
                // dispatcher arms exit via retail's `addiu s8, s8, N` PC-delta
                // idiom (e.g. the nibble-7 tile-wall ops), which the VM models
                // as a yield even though retail continues the same frame.
                // Real parks stop the run: `WaitFrames` mid-wait reports
                // `Halt` at PC, and unimplemented / text ops report Pending /
                // Unknown.
                Some(FieldStepResult::Advance { .. } | FieldStepResult::Yield { .. }) => continue,
                _ => break,
            }
        }
        // Retail runs the install pass in the load and one pass a field
        // frame after it, and a record spawned on pass `n` takes its first
        // slice in that pass's frame (the walk reaches it behind its
        // spawner), so the record the engine installed at entry first runs
        // on field frame `n - 2`.
        self.cutscene.record_frames_owed = if spawned {
            u8::try_from(passes.saturating_sub(2)).unwrap_or(u8::MAX)
        } else {
            0
        };
        self.cutscene.record_deferred = self.cutscene.record_frames_owed > 0;
        // The load-frame run is the install's slice: the entry latch ends.
        self.field_vm.system_install_pass = false;
        self.audio.end_field_init_bgm_window();
        spawned
    }
}

#[cfg(test)]
mod cross_context_cflag_tests {
    use crate::world::World;

    fn channel(slot: usize, script_id: u16) -> legaia_engine_field::field_channels::FieldChannel {
        legaia_engine_field::field_channels::FieldChannel {
            placement_index: slot,
            ctx: legaia_engine_vm::field::FieldCtx {
                script_id,
                ..Default::default()
            },
            record_offset: 0,
            pc: 0,
            done: false,
            object_bind: false,
        }
    }

    /// `tunnelc` `P1[0]`'s post-battle `B1 0C 08` lands on the actor whose
    /// id is `0x0C` - Xain's placement - not on the system context, and
    /// raising bit 8 queues that placement's interaction.
    /// An install slice run inside a held load hands its music out at once
    /// and parks every other queue for the first field frame, which then
    /// runs the script's second pass.
    #[test]
    fn a_load_slice_parks_all_but_its_music() {
        use legaia_engine_field::field_events::FieldEvent;
        let mut w = World::new();
        w.release_field_init_voices();
        w.drain_field_events();
        // The install gate's op, an op-0x35 start of 2005, the boundary.
        w.load_field_script_at(vec![0x24, 0x35, 0xD5, 0x07, 0x01, 0x21, 0x21], 0);
        use legaia_engine_system::sound_state::SfxRingOp;
        // The scene's install: a teardown, a cue with no countdown (lost to
        // the first frame's ager) and one with a countdown.
        w.release_sustained_sfx();
        w.push_sfx_cue(0x20C);
        w.push_sfx_cue(0x20D);
        w.audio.sfx_ring_ops.push(SfxRingOp::SetLastDelay(30));
        w.settle_load_cues(0);
        w.park_load_install_cues();
        assert_eq!(w.audio.sfx_ring_ops, [SfxRingOp::ReleaseSustained]);
        w.audio.sfx_ring_ops.clear();
        w.push_sfx_cue(0x21);
        w.pending_field_events.push(FieldEvent::ActorSpawned {
            slot: 3,
            kind: 0,
            variant: 0,
            record: Vec::new(),
        });
        assert!(w.run_install_slice_in_load());
        assert!(
            w.pending_field_events
                .iter()
                .all(|e| matches!(e, FieldEvent::Bgm { .. }))
        );
        assert_eq!(w.audio.current_bgm, Some(2005));
        assert!(w.audio.sfx_ring_ops.is_empty());
        assert!(!w.run_install_slice_in_load(), "one install a load");
        w.release_load_slice_queues();
        assert_eq!(
            w.audio.sfx_ring_ops,
            [
                SfxRingOp::Push(0x20D),
                SfxRingOp::SetLastDelay(30),
                SfxRingOp::Push(0x21)
            ],
            "the install's cue, then the slice's"
        );
        assert!(matches!(
            w.pending_field_events.first(),
            Some(FieldEvent::ActorSpawned { slot: 3, .. })
        ));
        assert!(!w.run_entry_script_install_slice(), "the install is spent");
    }

    #[test]
    fn system_script_bit8_engages_the_target_placement() {
        let mut w = World::default();
        w.field_vm.channels = vec![channel(3, 0x0B), channel(4, 0x0C)];
        w.load_field_script_at(vec![0xB1, 0x0C, 0x08, 0xB2, 0x0C, 0x16, 0x21], 0);
        w.step_field();
        assert_eq!(w.field_vm.channels[1].ctx.flags & 0x100, 0x100);
        assert_eq!(
            w.field_ctx.flags & 0x100,
            0,
            "the system context stays disengaged"
        );
        assert_eq!(w.field_vm.pending_engagements, vec![4]);
        w.field_vm.channels[1].ctx.flags |= 1 << 0x16;
        w.step_field();
        assert_eq!(w.field_vm.channels[1].ctx.flags & (1 << 0x16), 0);
        assert_eq!(w.field_pc, 6);
    }

    /// `rugi` `P1[0]`'s opened-wall arm: `CC 01 35` freezes the gate leaf on
    /// its object's own `+0x62`, and `A3 06 7F 7F` parks partition-0 record 6
    /// at the hide box - both on the target object, none on the system
    /// context.
    #[test]
    fn system_script_seats_and_freezes_the_target_object() {
        let mut w = World::default();
        let mut leaf = channel(1, 1);
        leaf.object_bind = true;
        leaf.ctx.local_flags = legaia_engine_scene::field_env::ANIM_SPAWN_FLAGS;
        leaf.ctx.field_72 = 0x1000;
        let mut block = channel(6, 6);
        block.object_bind = true;
        block.ctx.world_x = 11072;
        block.ctx.world_z = 6208;
        block.ctx.field_72 = 0x1000;
        w.field_vm.channels = vec![leaf, block];
        w.load_field_script_at(vec![0xCC, 0x01, 0x35, 0xA3, 0x06, 0x7F, 0x7F, 0x21], 0);
        w.step_field();
        assert_eq!(w.field_pc, 3);
        assert_eq!(w.field_vm.channels[0].ctx.local_flags, 0x021F);
        assert_eq!(
            w.field_ctx.local_flags, 0,
            "the system context keeps its word"
        );
        w.step_field();
        assert_eq!(w.field_pc, 7);
        assert!(w.hidden_object_records().contains(&6));
        assert!(!w.hidden_object_records().contains(&1));
    }

    /// `son`'s sky: `P0[5]` opens parked and the cutscene seats it with
    /// `CC 05 51`, heading from the depth byte's compass index.
    #[test]
    fn a_system_script_npc_run_seats_a_parked_object() {
        let mut w = World::default();
        let mut sky = channel(5, 5);
        sky.object_bind = true;
        sky.ctx.world_x = 0x3FC0;
        sky.ctx.world_z = 0x3FC0;
        sky.ctx.field_72 = 0x1000;
        w.field_vm.channels = vec![sky];
        assert!(w.hidden_object_records().contains(&5));
        w.load_field_script_at(vec![0xCC, 0x05, 0x51, 0x08, 0x10, 0x05, 0x00, 0x21], 0);
        w.step_field();
        assert_eq!(w.field_pc, 7);
        let ctx = &w.field_vm.channels[0].ctx;
        assert_eq!((ctx.world_x, ctx.world_z), (1088, 2112));
        assert_eq!(ctx.field_26, 0xA00);
        assert!(!w.hidden_object_records().contains(&5));
        assert_eq!((w.field_ctx.world_x, w.field_ctx.world_z), (0, 0));
    }

    /// The player anchor and an unresolved id take the ordinary step.
    #[test]
    fn unresolved_targets_fall_through() {
        let mut w = World::default();
        w.field_vm.channels = vec![channel(4, 0x0C)];
        w.load_field_script_at(vec![0xB1, 0x0D, 0x08, 0x21], 0);
        w.step_field();
        assert!(w.field_vm.pending_engagements.is_empty());
    }
}

#[cfg(test)]
mod arrival_facing_tests {
    use crate::world::World;

    fn world_with_player() -> World {
        let mut w = World {
            mode: legaia_engine_mode::mode::SceneMode::Field,
            ..World::default()
        };
        w.spawn_actor(0);
        w.player_actor_slot = Some(0);
        w
    }

    /// The entry script's `4C 3A` stands the player on the arrival facing.
    /// A card load zeroes the word, and retail heading `0` faces the default
    /// camera: the engine's `render_26` is that plus the half-turn. Read
    /// straight, it turned every card-loaded hero's back to the camera
    /// (`kor5_field_card_boot`: retail `+0x26 = 0`).
    #[test]
    fn op_4c_3a_applies_the_arrival_facing_a_half_turn_round() {
        let mut w = world_with_player();
        w.actors[0].move_state.render_26 = 0x123;
        w.load_field_script_at(vec![0x4C, 0x3A, 0x21], 0);
        w.step_field();
        assert_eq!(w.actors[0].move_state.render_26, 0x800);
    }

    /// A battle's return stores the player's own heading ahead of the
    /// entry script's `4C 3A` (`gimard_solo`'s recording: `-0x200` in both
    /// words), so the script leaves the player as they stood rather than
    /// turned to the last door's sector.
    #[test]
    fn a_battle_return_keeps_the_players_heading_through_4c_3a() {
        let mut w = world_with_player();
        w.face_player_sector(6);
        w.actors[0].move_state.render_26 = 0x600;
        w.seat_warp_field_return();
        assert_eq!(w.locomotion.arrival_facing, 0xE00);
        w.load_field_script_at(vec![0x4C, 0x3A, 0x21], 0);
        w.step_field();
        assert_eq!(w.actors[0].move_state.render_26, 0x600);
    }

    /// A door's `dir` sector arms the word through the compass table; the
    /// applied heading is the table's retail angle plus the half-turn.
    #[test]
    fn a_door_sector_faces_the_player_on_the_table_angle() {
        let mut w = world_with_player();
        w.face_player_sector(6);
        assert_eq!(w.locomotion.arrival_facing, 0xC00);
        assert_eq!(w.actors[0].move_state.render_26, 0x400);
    }
}

#[cfg(test)]
mod placement_facing_op_tests {
    use crate::world::World;

    fn world_with_channel() -> World {
        let mut w = World::new();
        w.field_vm.channels = vec![legaia_engine_field::field_channels::FieldChannel {
            placement_index: 5,
            ctx: legaia_engine_vm::field::FieldCtx {
                script_id: 0x21,
                ..Default::default()
            },
            record_offset: 0,
            pc: 0,
            done: false,
            object_bind: false,
        }];
        w.npcs.positions.insert(5, (1000, 1000));
        w
    }

    /// `rikuroa`'s entry script stands a chest with `B8 21 84 00`: the
    /// compass write lands on placement `0x21`, not on the system context
    /// running it (retail `+0x26 = 0x800`, engine `0x000`).
    #[test]
    fn a_system_script_compass_write_turns_the_named_placement() {
        let mut w = world_with_channel();
        w.load_field_script_at(vec![0xB8, 0x21, 0x84, 0x00, 0x21], 0);
        w.step_field();
        assert_eq!(w.npcs.headings.get(&5), Some(&0x000));
        assert_eq!(w.field_pc, 4);
    }

    /// A budgeted turn on another placement runs as its own leg while the
    /// script runs on, and snaps onto the compass entry.
    #[test]
    fn a_system_script_rotate_leg_plays_out_on_the_field_tick() {
        let mut w = world_with_channel();
        w.npcs.headings.insert(5, 0x800);
        w.load_field_script_at(vec![0xB8, 0x21, 0x86, 0x08, 0x21], 0);
        w.step_field();
        assert_eq!(w.field_pc, 4, "the caller runs on");
        assert!(w.npcs.rotate_legs.contains_key(&5));
        for _ in 0..8 {
            w.tick_field_npc_motions();
        }
        assert!(w.npcs.rotate_legs.is_empty());
        assert_eq!(w.npcs.headings.get(&5), Some(&0x400));
    }
}

/// `def` under the enemy stat scale (`WorldToggles::enemy_stat_permille`, the
/// uniform `--enemy-stat-scale` twin): HP, MP and the record's ATK / UDF /
/// LDF / INT / SPD scaled with the patcher's `scale_stats` rule
/// ([`crate::world::scale_stat_permille`]), before the battle loader's boost
/// re-derives the installed block - the record is where the patch writes. AGL
/// (the action gauge), the rewards and Tetsu
/// ([`crate::world::SCALE_PINNED_MONSTER_ID`]) are untouched. A synthetic
/// monster with no raw block scales its built fields instead.
pub(in crate::world) fn scale_monster_def(
    def: &legaia_engine_battle::monster_catalog::MonsterDef,
    permille: u16,
) -> std::borrow::Cow<'_, legaia_engine_battle::monster_catalog::MonsterDef> {
    use crate::world::scale_stat_permille as sc;
    if permille == crate::world::SCALE_RETAIL || def.id == crate::world::SCALE_PINNED_MONSTER_ID {
        return std::borrow::Cow::Borrowed(def);
    }
    let mut d = def.clone();
    d.hp = sc(d.hp, permille);
    d.mp = sc(d.mp, permille);
    if d.raw_stats == [0u16; 6] {
        d.attack = sc(d.attack, permille);
        d.udf = sc(d.udf, permille);
        d.ldf = sc(d.ldf, permille);
        d.intel = sc(d.intel, permille);
        d.speed = sc(d.speed, permille);
    } else {
        for v in d.raw_stats.iter_mut().skip(1) {
            *v = sc(*v, permille);
        }
    }
    std::borrow::Cow::Owned(d)
}
