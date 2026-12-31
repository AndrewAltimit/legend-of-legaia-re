//! The field-to-minigame round trip shared by every minigame: the mode set, the
//! escape poll, the entry and return warps and the SFX cue drain.

use super::*;
use legaia_engine_mode::mode::SceneMode;

/// The story flags a minigame and the script that opens it write to tell the
/// venue what was picked and how it ended: a contest was signed up for
/// (`0x509`), the last game was won (`0x50A`), the arena's run-away word and
/// its first-round latches (`0x35`, `0x130..=0x132`), the dance floor asked
/// for (`0x133..=0x135`, `0x428`) and the arena's course (`0x536..=0x538`).
const MINIGAME_STORY_FLAGS: [u16; 13] = [
    0x35, 0x130, 0x131, 0x132, 0x133, 0x134, 0x135, 0x428, 0x509, 0x50A, 0x536, 0x537, 0x538,
];

impl World {
    /// Note [`MINIGAME_STORY_FLAGS`] ahead of a host's own launch of a
    /// minigame. The venue's scripts read them on the way back and clear
    /// them; a game started from a key or a list comes back to another scene,
    /// so `0x509` stayed up and the next visit to `koin1` played the scene
    /// after a contest nobody had entered. A course picked for the launch
    /// has noted them already; those stand.
    pub fn hold_minigame_story_flags(&mut self) {
        if !self.minigames.host_launch_flags.is_empty() {
            return;
        }
        self.minigames.host_launch_flags = MINIGAME_STORY_FLAGS
            .map(|f| (f, self.system_flag_test(f)))
            .to_vec();
    }

    /// Put back what [`Self::hold_minigame_story_flags`] noted. Nothing after
    /// a door's launch.
    pub(in crate::world::frame_tick) fn give_back_minigame_story_flags(&mut self) {
        for (flag, set) in std::mem::take(&mut self.minigames.host_launch_flags) {
            if set {
                self.system_flag_set(flag);
            } else {
                self.system_flag_clear(flag);
            }
        }
    }

    /// Drain the minigame SFX cue ids queued this frame (the fishing hub's
    /// and point exchange's blips; the dance stores its cues straight into
    /// the SFX ring instead, as retail does). Cosmetic - a
    /// host with no audio drops them, exactly as an unheard retail cue would
    /// be. Both hosts drain this queue, which is what keeps the two from
    /// growing separate cue paths.
    pub fn drain_minigame_sfx_cues(&mut self) -> Vec<u16> {
        std::mem::take(&mut self.minigames.pending_sfx)
    }

    /// The five mode-24 minigame scene modes, in `sub_id` order.
    pub const MINIGAME_MODES: [SceneMode; 5] = [
        SceneMode::Fishing,
        SceneMode::SlotMachine,
        SceneMode::BakaFighter,
        SceneMode::MuscleDome,
        SceneMode::Dance,
    ];

    /// Whether the world is inside one of the five mode-24 minigames.
    pub fn in_minigame(&self) -> bool {
        Self::MINIGAME_MODES.contains(&self.mode)
    }

    /// **Engine affordance, not a retail port: Start leaves any minigame.**
    ///
    /// Retail's five minigames each quit through their own overlay's SM - the
    /// slot cabinet's exit menu row, the duel's decided-match confirm, the
    /// arena's give-up arm - and every one of those is a *different* control
    /// in a *different* overlay. Some are ported (the cabinet's cash-out quit
    /// row through `SlotMachine::cash_out_input`, the duel cabinet's PAY OUT
    /// choice), but each is reachable only from its own game's screens and
    /// not every game's exit is, so without one shared exit an entered
    /// minigame can still strand the player in a mode with the BGM running.
    ///
    /// That is the invariant [`legaia_engine_scene_host::scene_host::SceneHost::drain_minigame_warp`]
    /// already states for its *failure* arms - "a script that armed a warp must
    /// never be left in a mode with no exit" - and it has to hold for the
    /// successful ones too, on every host, or a reachable minigame is a
    /// softlock. Each game's own `exit_*` runs, so the bookkeeping (cash-out,
    /// leg report, point bank) is the same as the deliberate exit; a door-warp
    /// entry additionally closes its round trip through
    /// [`Self::minigame_return_warp`].
    pub(in crate::world::frame_tick) fn poll_minigame_escape(&mut self) {
        self.carry_minigame_step();
        if !self.in_minigame() || !self.input.just_pressed(input::PadButton::Start) {
            return;
        }
        match self.mode {
            SceneMode::Fishing => {
                self.exit_fishing();
            }
            SceneMode::SlotMachine => {
                self.exit_slot_machine();
            }
            // The attract card reads Start itself (its `0x844` edge is
            // Start, Cross or L1), so there Start begins rather than quits;
            // from the player select on it quits as everywhere else.
            SceneMode::BakaFighter
                if self.minigames.baka_fighter.as_ref().is_some_and(|f| {
                    f.cabinet().state() == legaia_engine_minigames::baka_cabinet::ST_ATTRACT
                }) =>
            {
                return;
            }
            SceneMode::BakaFighter => {
                self.exit_baka_fighter();
            }
            SceneMode::MuscleDome => {
                self.leave_muscle_dome();
            }
            SceneMode::Dance => {
                self.exit_dance();
            }
            _ => unreachable!("guarded by in_minigame"),
        }
        self.close_minigame_round_trip();
    }

    /// Hold the minigame's own frame step for the field frame behind it: the
    /// field init stores the floor alone, so that frame credits the step the
    /// minigame's last frame left, as a battle's return does
    /// ([`Self::open_on_battle_step`]). The slot machine's step is
    /// unmeasured, so its return keeps the field's.
    fn carry_minigame_step(&mut self) {
        let m = &self.minigames;
        let step = match self.mode {
            SceneMode::Fishing => m
                .fishing
                .as_ref()
                .and_then(|p| u8::try_from(p.frame_step()).ok()),
            SceneMode::BakaFighter => m.baka_fighter.as_ref().map(|f| f.frame_step()),
            SceneMode::MuscleDome => Some(legaia_engine_minigames::muscle_ringside::HUB_FRAME_STEP),
            SceneMode::Dance => u8::try_from(legaia_engine_minigames::dance::HALL_FRAME_STEP).ok(),
            _ => return,
        };
        self.clock.carried_frame_step = step;
    }

    /// Close the mode-24 round trip after a minigame exit, when the entry
    /// came through the door warp (a backed-up scene name is armed):
    /// [`Self::minigame_return_warp`] restores the departure label, banks the
    /// session winnings and drops back to the field. A no-op for a session a
    /// debug launcher opened (nothing armed), and after `exit_baka_fighter`,
    /// which runs its own return warp.
    ///
    /// Every exit path calls it after its `exit_*`: the Start escape here,
    /// the native window's minigame hotkeys and the browser page's fishing
    /// button. The hotkeys and the button used to call the bare `exit_*`, so
    /// leaving a door-entered session that way kept the scene backup armed
    /// and never banked the winnings - only Start closed the trip.
    pub fn close_minigame_round_trip(&mut self) {
        if self.minigames.scene_backup.is_some() {
            self.minigame_return_warp();
        }
    }

    /// Abandon a minigame that is still live when the world is sent somewhere
    /// else by a scene load - the minigame twin of
    /// [`Self::abandon_live_battle`].
    ///
    /// Retail leaves a minigame only through its own exit, and so do its doors
    /// here. A host's scene picker can load a scene over one, and a session
    /// left up kept its text and its cabinet over the new field, its button
    /// beside the frame and its backed-up scene name for the next exit. The
    /// session's own words are kept as its exit keeps them (fishing points,
    /// the slot balance); a duel or a contest in progress pays nothing, and the
    /// party stays where the load puts it. A launch no tick has drained yet
    /// goes too. No-op outside a minigame.
    pub fn abandon_live_minigame(&mut self) {
        match self.mode {
            SceneMode::Fishing => {
                self.exit_fishing();
            }
            SceneMode::SlotMachine => {
                self.exit_slot_machine();
            }
            SceneMode::Dance => {
                self.exit_dance();
            }
            SceneMode::BakaFighter => {
                self.minigames.baka_fighter = None;
                self.restore_minigame_bgm();
            }
            SceneMode::MuscleDome => {
                self.leave_muscle_arena();
                self.minigames.muscle_dome = None;
                self.minigames.muscle_contest = None;
                // The gear a course took off and what the legs spent go back,
                // unless a load has already put another party in place
                // (`World::load_party` drops the saved copy).
                self.restore_muscle_saved_party();
            }
            _ => {
                if self.minigames.pending_warp.take().is_some() {
                    self.minigames.scene_backup = None;
                }
                self.give_back_minigame_story_flags();
                return;
            }
        }
        self.give_back_minigame_story_flags();
        self.minigames.scene_backup = None;
        self.minigames.winnings = 0;
        self.mode = SceneMode::Field;
    }

    /// Arm the mode-24 minigame door-warp: back up the active scene name and
    /// zero the session-winnings accumulator, so [`Self::minigame_return_warp`]
    /// can round-trip back to the departure scene.
    ///
    /// Mirrors the two retail halves of the entry: the field-VM `0x3E` warp
    /// arm zeroes the winnings accumulator `_DAT_80084440`, and the mode-24
    /// OTHER-INIT entry `FUN_80025980` copies the active scene name
    /// `0x80084548` into the backup at `0x8007BAE8` before the minigame
    /// overlay clobbers the field.
    // REF: FUN_80025980 (scene-name backup half), FUN_801DE840 case 0x3E
    //      (winnings-accumulator zero half)
    pub fn arm_minigame_warp(&mut self) {
        self.minigames.scene_backup = Some(self.active_scene_label.clone());
        self.minigames.winnings = 0;
    }

    /// Request the mode-24 door-warp into `sub_id` from outside a script -
    /// the developer launchers (the native window's minigame hotkeys, the
    /// browser page's `play_mg_debug_warp`). Arms the round trip exactly as
    /// the op-`0x3E` arm does and leaves the `sub_id` for the scene host's
    /// next tick to drain (`SceneHost::drain_minigame_warp`), so a launcher
    /// enters the same session, with the same BGM swap and the same return
    /// warp, as walking through the casino door.
    ///
    /// A launcher into the Muscle Dome also lists the hub's announcer lines
    /// for the prestage drain here, at the request: a host that drains the
    /// list before its next tick (the browser page's launcher does) gets the
    /// lead the door scene's own list gives a walked door
    /// ([`crate::world::field_xa::scene_minigame_door_xa_prestage`]).
    pub fn request_minigame_warp(&mut self, sub_id: u8) {
        self.arm_minigame_warp();
        self.minigames.pending_warp = Some(sub_id);
        if legaia_engine_mode::minigame_entry::MinigameSubId::from_sub_id(sub_id)
            == Some(legaia_engine_mode::minigame_entry::MinigameSubId::MuscleDome)
        {
            self.queue_xa_prestage(legaia_engine_minigames::muscle_ringside::hub_xa_prestage());
        }
    }

    /// Mode-24 minigame exit / return-warp: restore the backed-up scene name
    /// into [`Self::active_scene_label`], commit the session winnings into
    /// the casino coin bank (`casino_coins += minigame_winnings`, saturating
    /// at the retail `9_999_999` cap), and drop back to [`SceneMode::Field`]
    /// (retail latches `_DAT_8007B83C = 2`, mode 2 MAIN INIT, whose
    /// per-scene initializer reloads the restored scene; the engine keeps
    /// the field state resident underneath its minigame sessions, so
    /// restoring the label + mode completes the same round trip without a
    /// reload).
    ///
    /// Distinct from the slot overlay's cash-out ([`Self::exit_slot_machine`],
    /// an *assignment* into the bank): this commit is a delta-add of the
    /// accumulator (`_DAT_800845A4 += _DAT_80084440`).
    ///
    /// The winnings commit runs even when no warp is armed (retail's add is
    /// unconditional); only the name restore needs the backup.
    // PORT: FUN_80026018
    pub fn minigame_return_warp(&mut self) {
        self.give_back_minigame_story_flags();
        self.minigames.casino_coins = self
            .minigames
            .casino_coins
            .saturating_add(self.minigames.winnings)
            .min(9_999_999);
        if let Some(name) = self.minigames.scene_backup.take() {
            self.active_scene_label = name;
            // MAIN INIT re-enters the scene, and its MAN loader re-runs the
            // entry script (`FUN_8003AEB0` -> `FUN_8003AB2C`); the host
            // reloads it (`SceneHost::tick`).
            self.minigames.entry_rerun_pending = true;
        }
        // Give the departure scene its own track back when the minigame's
        // overlay init took the score over (dance / Baka / dome). No-op for
        // the two slots that never displaced it.
        self.restore_minigame_bgm();
        // A minigame's banks overwrite the emitters' samples (the Baka
        // duel's and the dome's) and its own sounds take their voices, so
        // a loop stayed silent for the rest of the visit after a duel.
        self.rekey_sound_emitters();
        // The return warp makes no scene-kind test of its own: it latches
        // MAIN INIT (`sh v0,-0x47C4(at)` at `0x80026038`, mode `2` with the
        // field-entry word up) and the initializer brings back whatever the
        // restored label names. An overworld departure - the fishing doors on
        // `map02` / `map03` - is the overworld again; dropped into `Field` the
        // engine ran a field tick over the kingdom map with no overworld
        // controller.
        self.mode = if legaia_engine_scene::scene::is_world_map_scene(&self.active_scene_label) {
            SceneMode::WorldMap
        } else {
            SceneMode::Field
        };
        // The field entry it lands in is MAIN INIT's warp arm, which takes
        // twenty seconds off a running escape clock (`0x8003B62C`), and
        // whose flag stores run as for a won fight: the exit raises the
        // party-survived bit before it hands back (`0x800260AC`).
        self.battle.escape_timer.field_return_penalty();
        self.apply_warp_return_flags();
        // ... and is the same field-back load a fight's end makes: the
        // post-load hold, the entry fade, the window re-centre and the
        // camera-offset seed. A cabinet left by Start used to put the player
        // straight back under the pad on a fully lit field.
        self.seat_warp_field_return();
    }
}
