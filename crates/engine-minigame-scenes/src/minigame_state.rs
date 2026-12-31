//! Minigame sessions (dance, fishing, slot machine, Baka Fighter, Muscle Dome) plus the casino coin / point-card wallet.
//!
//! One subsystem's state, held as a unit on the composite `World`
//! (`legaia_engine_core::world::World::minigames`).
//! Fields keep their retail provenance notes.

use legaia_engine_mode::mode::SceneMode;

/// The fishing venue's screens over the pond: the hub and the point exchange
/// with its picker words.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FishingScreens {
    pub hub: Option<legaia_engine_fishing::fishing_hub::FishingHub>,
    pub exchange: Option<(
        legaia_engine_fishing::fishing::PrizeExchange,
        legaia_engine_fishing::fishing::PrizeDialog,
    )>,
}

impl FishingScreens {
    /// What a frame that opened on `self` and left `live` behind drew. Each
    /// screen's routine steps its cursor, draws, and then reads the buttons
    /// (`0x801D0474`, `0x801D0C3C`, `0x801D092C`, `0x801D06C8`), so the
    /// screens are the ones the frame opened on, the cursors the new ones.
    pub fn drawn(mut self, live: &Self) -> Self {
        use legaia_engine_fishing::fishing::PrizeScreen;
        use legaia_engine_fishing::fishing_hub::HubScreen;
        if let (Some(h), Some(now)) = (self.hub.as_mut(), live.hub.as_ref()) {
            h.menu = now.menu;
            if h.screen == HubScreen::Tackle {
                h.tackle = now.tackle;
            }
        }
        if let (Some((ex, dlg)), Some((now, now_dlg))) =
            (self.exchange.as_mut(), live.exchange.as_ref())
            && ex.venue == now.venue
        {
            match dlg.screen {
                PrizeScreen::List => ex.cursor = now.cursor,
                PrizeScreen::Quantity => dlg.qty = now_dlg.qty,
                PrizeScreen::Confirm => dlg.confirm_row = now_dlg.confirm_row,
            }
        }
        self
    }
}

/// Minigame sessions (dance, fishing, slot machine, Baka Fighter, Muscle Dome) plus the casino coin / point-card wallet.
pub struct MinigameState {
    /// Noa dance (rhythm) minigame state. `Some` while `mode ==
    /// SceneMode::Dance`; the beat clock + hit judge run each tick. See
    /// [`legaia_engine_minigames::dance::DanceGame`] and `World::enter_dance`.
    pub dance: Option<legaia_engine_minigames::dance::DanceGame>,
    /// The scene mode to restore when the dance minigame ends
    /// (`World::enter_dance` snapshots the mode it interrupted). Mirrors the
    /// pause-menu suspend/restore contract.
    pub dance_return_mode: SceneMode,
    /// The most recent dance-press judgement, kept for the host HUD (the
    /// score/gauge banner). Reset to `None` on `World::enter_dance`; updated
    /// each frame a directional press is judged.
    pub dance_last_judge: Option<legaia_engine_minigames::dance::Judge>,
    /// Fishing minigame session. `Some` while `mode == SceneMode::Fishing`; the
    /// retail cast / wait / strike / fight / score loop runs each tick. See
    /// [`legaia_engine_fishing::fishing::PondSession`] and `World::enter_fishing`.
    pub fishing: Option<legaia_engine_fishing::fishing::PondSession>,
    /// The [`legaia_engine_fishing::fishing::PondEvent`]s the last
    /// `World::tick` raised (hook, landed, snapped, cadence
    /// splash, recast). Refreshed every fishing frame; the play hosts seed
    /// their HUD banner one-shots from it, the way the minigames page does
    /// from its own tick's return.
    pub fishing_events: Vec<legaia_engine_fishing::fishing::PondEvent>,
    /// The pond's SFX cue clock ([`PondCueClock`]): the hook cue on the
    /// strike and the celebration's cues on their retail frames.
    pub fishing_cues: PondCueClock,
    /// The hook-music latch `DAT_801D92A4`: up from the strike that swapped
    /// the battle theme in until the session swaps the venue's track back
    /// (`World::tick_fishing`).
    pub fishing_hook_music: bool,
    /// Whether the session has reached the shore since the overlay loaded:
    /// the hook latch starts at `-1` (`0x801CF358`), so the first state
    /// `0xA` replays the venue's track from its head
    /// (`World::fishing_shore_replay`).
    pub fishing_shore_reached: bool,
    /// The scene mode to restore when the fishing minigame ends
    /// (`World::enter_fishing` snapshots the interrupted mode).
    pub fishing_return_mode: SceneMode,
    /// Persistent fishing-point pool, mirroring retail's `_DAT_8008444C`
    /// counter: `World::exit_fishing` banks the session record's points
    /// here, and the point exchange spends from it
    /// (`World::fishing_exchange_buy`). Hosts seed a new session's
    /// [`legaia_engine_fishing::fishing::FishingRecord`] from this cell.
    pub fishing_points: i32,
    /// Persistent rod index (`0..`[`legaia_engine_fishing::fishing::ROD_KINDS`]), mirroring
    /// retail's `_DAT_80084454`: the cell the rod / lure select screen writes
    /// and the tension gauge divides by. The fishing bring-up re-points a
    /// stale value at an owned rod before a session reads it - see
    /// `World::resolve_fishing_entry_rod`.
    pub fishing_rod: u32,
    /// Persistent lifetime cast counter, mirroring retail's `_DAT_80084460`.
    /// The band-4 gate reads it, and its low bit picks the sign of the cast
    /// lure's walk-grid drift
    /// ([`legaia_engine_fishing::fishing_actors::LureActor::probe`]).
    pub fishing_casts: i32,
    /// Persistent one-time prize bitmask, mirroring retail's `_DAT_8008446C`:
    /// bit `row + venue * 8` latches when a `limit == 1` exchange row is
    /// bought (see [`legaia_minigame_formats::fishing_exchange`]).
    pub fishing_prizes_purchased: u32,
    /// Persistent equipped-lure row (`0..=2`), mirroring retail's
    /// `_DAT_80084450`: the spawn-table row, the HUD's lure label and the
    /// item whose count the lures-remaining row shows. The bring-up re-points
    /// it at an owned lure (`World::enter_fishing_session`).
    pub fishing_lure: u32,
    /// Persistent best single-catch award, mirroring retail's `_DAT_80084458`.
    pub fishing_best_points: i32,
    /// Species id of the best catch, mirroring retail's `_DAT_8008445C`.
    pub fishing_best_fish: u32,
    /// Persistent dance hall best score, mirroring retail's `_DAT_80084464`
    /// (save block `0x324`): the dance tick raises it to the human's score
    /// outside the how-to and free play draws it on its personal-best panel
    /// ([`legaia_engine_minigames::dance::DanceGame::best_score`]).
    pub dance_best: u32,
    /// Free play's song counter `_DAT_80084468` (save block `0x328`): which of
    /// its three songs the next free-play run streams
    /// ([`legaia_engine_minigames::dance::song_loader_index`]).
    pub dance_free_play_song: u32,
    /// Fishing point-exchange (prize shop) session. `Some` while the exchange
    /// list is open on the host's fishing screen; purchases commit through
    /// `World::fishing_exchange_buy`.
    pub fishing_exchange: Option<legaia_engine_fishing::fishing::PrizeExchange>,
    /// The exchange's picker words: which of its screens (list, quantity,
    /// confirm) takes the pad, the picked row, the quantity and the
    /// confirm's row. Reset each time the list opens.
    pub fishing_exchange_dialog: legaia_engine_fishing::fishing::PrizeDialog,
    /// The venue's screens as its last game frame drew them, in the
    /// retail-faithful pad mode; `None` draws the live ones
    /// ([`FishingScreens`]).
    pub fishing_screens_drawn: Option<FishingScreens>,
    /// The presses and the cursor-repeat pulses the venue's screens have not
    /// read yet: a game frame spans two or three vsyncs, and its pad pump
    /// holds what fell between.
    pub fishing_screen_pad: (u32, u32),
    /// The prize list's cursor between visits (`DAT_801D90A8`): only the
    /// list routine `FUN_801D0C3C` writes it and the overlay's load zeroes
    /// it, so it holds across the list's openings within a session and
    /// starts at `0` (which the list's entry clamp sends to its last row).
    pub fishing_exchange_cursor: usize,
    /// The two point-exchange venue pages (`0` Buma, `1` Vidna) PROT 0972
    /// carries beside the session tables, decoded by
    /// `SceneHost::enter_fishing_from_overlay` - the one
    /// entry the door warp and both play hosts' launchers share. `None` until
    /// a fishing session has been entered on a disc whose pages decode.
    pub fishing_prize_venues: Option<[legaia_engine_fishing::fishing::PrizeExchange; 2]>,
    /// The venue hub's text (menu rows, help pages) off PROT 0972, decoded by
    /// the same entry as [`Self::fishing_prize_venues`]
    /// ([`legaia_engine_fishing::fishing_hub::FishingHubText::from_overlay`]).
    pub fishing_hub_text: Option<legaia_engine_fishing::fishing_hub::FishingHubText>,
    /// The fishing HUD's sprite table off PROT 0972
    /// ([`legaia_minigame_formats::fishing_sprites`]), decoded by the same entry as
    /// [`Self::fishing_prize_venues`]. Every HUD glyph, digit and gauge cap
    /// is one of its records drawn out of the venue's HUD page; `None` leaves
    /// a host on its text fallback.
    pub fishing_sprites: Option<Vec<legaia_minigame_formats::fishing_sprites::FishingSprite>>,
    /// The lure row's captions off PROT 0972, resolved against the item
    /// table ([`FishingCaptionText`]); `None` leaves a host on its
    /// placeholders.
    pub fishing_captions: Option<FishingCaptionText>,
    /// The landed fish's showcase poses off PROT 0972
    /// ([`legaia_minigame_formats::fishing_species::parse_catch_poses`]):
    /// each species' angles and hang on the result plate and the vertex its
    /// line ties to. Empty leaves the plate without the fish.
    pub fishing_catch_poses: Vec<legaia_minigame_formats::fishing_species::CatchPose>,
    /// Slot-machine minigame session. `Some` while
    /// `mode == SceneMode::SlotMachine`; the reel state machine runs each
    /// tick. See [`legaia_engine_minigames::slot_machine::SlotMachine`] and
    /// `World::enter_slot_machine`.
    pub slot_machine: Option<legaia_engine_minigames::slot_machine::SlotMachine>,
    /// The scene mode to restore when the slot-machine minigame ends
    /// (`World::enter_slot_machine` snapshots the interrupted mode).
    pub slot_return_mode: SceneMode,
    /// The slot machine's runtime SFX descriptor bank (`efect.dat`, the raw
    /// extraction PROT 1199 the overlay init loads), staged by the scene host
    /// on the warp - see `World::runtime_sfx_bundle`.
    pub slot_sfx_bundle: Vec<u8>,
    /// The Muscle Dome arena's runtime SFX descriptor bundle (extraction
    /// PROT 542, which the arena init points `_DAT_8007B8D0` at), staged by
    /// the scene host on the warp - see
    /// `World::runtime_sfx_bundle`.
    pub muscle_sfx_bundle: Vec<u8>,
    /// The dance hall's runtime SFX descriptor bank (`efect.dat`, extraction
    /// PROT 1228): the dance overlay's init reads it into the buffer
    /// `_DAT_8007B8D0` points at (`0x801CF164..0x801CF16C`, PROT 0980), so
    /// every `>= 0x200` cue the dance writes to the ring resolves here.
    /// Staged by the scene host on entry - see
    /// `World::runtime_sfx_bundle`.
    pub dance_sfx_bundle: Vec<u8>,
    /// The fishing venue's runtime SFX descriptor bank: the fishing init's
    /// scene loader `FUN_8001F7C0(.., 0x4AB, 0)` (`0x801CF1D4..0x801CF1E0`,
    /// PROT 0972) reads the `other1` venue's sidecars, its event-scripts
    /// container among them, into the buffer `_DAT_8007B8D0` points at, so
    /// every `>= 0x200` cue the venue writes to the ring (the rod's creak
    /// `0x201`, the lure's landing `0x204`) resolves there rather than in the
    /// departure scene's. Staged by the scene host on entry - see
    /// `World::runtime_sfx_bundle`.
    pub fishing_sfx_bundle: Vec<u8>,
    /// Baka Fighter duel state. `Some` while `mode ==
    /// SceneMode::BakaFighter`; the exchange / round / match state machine
    /// runs each tick. See [`legaia_engine_minigames::baka_fighter::BakaFight`] and
    /// `World::enter_baka_fighter`.
    pub baka_fighter: Option<legaia_engine_minigames::baka_fighter::BakaFight>,
    /// The scene mode to restore when the Baka Fighter match ends
    /// (`World::enter_baka_fighter` snapshots the interrupted mode).
    pub baka_return_mode: SceneMode,
    /// Muscle Dome contest state. `Some` while `mode ==
    /// SceneMode::MuscleDome`; the hand-select / commit / resolve loop runs
    /// each tick. See [`legaia_engine_battle_menus::muscle_dome_session::MuscleDomeSession`] and
    /// `World::enter_muscle_dome`.
    pub muscle_dome: Option<legaia_engine_battle_menus::muscle_dome_session::MuscleDomeSession>,
    /// The scene mode to restore when the Muscle Dome contest ends
    /// (`World::enter_muscle_dome` snapshots the interrupted mode).
    pub muscle_return_mode: SceneMode,
    /// The Muscle Dome **contest** - the ladder run above the individual
    /// legs: which `(course, round)` is staged, the running coin tally, and
    /// whether the run continues. `Some` for as long as a contest is open,
    /// which outlives any one `muscle_dome` session. See
    /// [`legaia_engine_minigames::muscle_dome::DomeContest`].
    pub muscle_contest: Option<legaia_engine_minigames::muscle_dome::DomeContest>,
    /// The last Muscle Dome contest's settlement, kept after the contest
    /// itself is gone so a host can put the payout on screen.
    pub muscle_settlement: Option<legaia_engine_minigames::muscle_dome::ContestSettlement>,
    /// The **ringside still** the last dome leg left resident in VRAM
    /// (`(384, 0)`), as an extraction PROT index - `1221` or `1222`, picked
    /// off the lead's HP at the leg's end by
    /// [`legaia_engine_minigames::muscle_ringside::still_prot_index`]. `None` until a leg
    /// ends. A re-entered hub draws it as its backdrop
    /// ([`legaia_engine_minigames::muscle_ringside::ReentryHub`]).
    pub muscle_ringside_still: Option<u32>,
    /// The arena hub is between two legs of an open contest: a survived leg
    /// with the course not exhausted keeps the mode on the arena, and the
    /// hub's INTERVAL / ROUND screens play before the next fight opens
    /// (`World::begin_next_muscle_leg`).
    pub muscle_hub_between_legs: bool,
    /// The arena's battle theme, held from the leg's install until the hub
    /// hands the leg over. Retail's arena init (`FUN_801CEA6C`) only loads
    /// and opens the sequence; the play is the `FUN_80026478` at
    /// `0x801D1548` inside the fight start `FUN_801D1510`, past hub arm
    /// `0x16`. Started by `World::tick_muscle_dome`.
    pub muscle_leg_bgm: Option<u16>,
    /// The ladder rung's monster id, staged by the arena door for the leg's
    /// **ordinary battle**: retail's `FUN_801D1510` writes it to the
    /// formation cell `DAT_8007BD0C` and sets game mode `0x14`, so a leg is
    /// the shared battle (round driver `FUN_801D0748`, action SM
    /// `FUN_801E295C`), not a dome presentation. `World::tick_muscle_dome`
    /// takes it on the hand-off tick and enters the battle; `None` (no
    /// catalog entry for the monster) keeps the leg on the session's own
    /// command flow.
    pub muscle_battle_monster: Option<u16>,
    /// A leg is being fought as an ordinary battle
    /// (`World::start_muscle_battle_leg`); its end returns to the arena
    /// through `World::finish_battle`.
    pub muscle_leg_in_battle: bool,
    /// The scene's map id while a leg's battle holds the arena's
    /// (`_DAT_80084540 = 0x4C6`), put back when the leg ends.
    pub muscle_saved_map_id: Option<u32>,
    /// The leg was installed since the dome's last tick, so the arena hub
    /// has not yet put its first visit / ROUND card over it.
    pub muscle_leg_fresh: bool,
    /// The leg's battle took a Run round: retail's `0xFE` arm stored the
    /// give-up outcome `_DAT_80084448 = 4` (`0x801D328C`).
    pub muscle_leg_ran: bool,
    /// A host's fighter pick for the arena's legs (`World::set_muscle_fighter`);
    /// `None` seats retail's Vahn.
    pub muscle_fighter: Option<u8>,
    /// The arena hub's screen timers - the first visit, the leg-open ROUND
    /// card, the INTERVAL tally and the re-entered hub's backdrop - ticked by
    /// `World::tick_muscle_hub`; both play hosts draw from
    /// it.
    pub muscle_hub: legaia_engine_minigames::muscle_ringside::HubTimers,
    /// Sounds the hub fired that the host has not drained yet
    /// (`World::take_muscle_hub_sounds`).
    pub muscle_hub_sounds: legaia_engine_minigames::muscle_ringside::HubTimersFrame,
    /// The casino coin bank (`_DAT_800845A4`, the GameShark "Infinite
    /// Coins" cell). Read to seed the slot machine's playing balance and
    /// **assigned** its final balance on cash-out (the retail state-100
    /// commit is an assignment, not a delta). The coin counter
    /// (`World::open_coin_counter`) credits it as a delta instead.
    pub casino_coins: u32,
    /// The **Point Card** bank (`_DAT_800845B4`), the third purse beside
    /// [`legaia_engine_menus::party_state::PartyState::money`] and [`crate::minigame_state::MinigameState::casino_coins`]. A shop buy credits 5% of
    /// the gold spent while the party holds the Point Card
    /// ([`legaia_engine_menus::shop::POINT_CARD_ITEM_ID`]); the total is what the pause
    /// Items screen's "Points Left" line and the shop's window-31 toast
    /// print, and it is clamped to [`legaia_engine_menus::shop::POINT_CARD_CAP`].
    ///
    /// See [`legaia_engine_menus::shop::point_card_credit`] for the accrual and
    /// `docs/subsystems/shop.md` for the retail chain.
    pub point_card: i32,
    /// The mode-24 minigame door-warp's backup of the active scene name
    /// (retail `0x8007BAE8`, written by the OTHER-INIT entry `FUN_80025980`
    /// from `0x80084548`). `World::minigame_return_warp` restores it into
    /// `World::active_scene_label` on exit. `None` while no warp is armed.
    pub scene_backup: Option<String>,
    /// The minigame story flags as they stood before a host's own launch (a
    /// key, a tools list), which has no scene script to spend them: given
    /// back when the game is left. Empty in a session a door opened.
    pub host_launch_flags: Vec<(u16, bool)>,
    /// Raised by `World::minigame_return_warp` when it closes a door-warp
    /// round trip (a [`Self::scene_backup`] was armed): retail's return warp
    /// `FUN_80026018` re-enters the departure scene through MAIN INIT, whose
    /// MAN loader re-runs the scene-entry script. The scene host takes it and
    /// re-runs `P1[0]`, as it does on a battle's return.
    pub entry_rerun_pending: bool,
    /// The mode-24 session-winnings accumulator (retail `_DAT_80084440`,
    /// zeroed by the field-VM `0x3E` warp arm; the minigame overlays add
    /// their winnings here). `World::minigame_return_warp` commits it
    /// into [`crate::minigame_state::MinigameState::casino_coins`].
    pub winnings: u32,
    /// Pending **mode-24 minigame door-warp** (field-VM op `0x3E`, `op0 >=
    /// 100`): `Some(sub_id)` for the frame the arm ran on. Drained by
    /// `SceneHost::tick`, which decodes it with
    /// [`legaia_engine_mode::minigame_entry::MinigameSubId`] and enters that minigame.
    ///
    /// **Not a map id.** `sub_id` selects a code overlay, not a scene - the op
    /// carries no destination name at all. It reads like a map id (a small
    /// dense integer on a warp opcode), which is exactly why the engine used
    /// to resolve it through a CDNAME-ordinal scene table and warp the player
    /// somewhere unrelated instead of into the minigame. See
    /// [`legaia_engine_mode::minigame_entry`] for the arm's disassembly.
    pub pending_warp: Option<u8>,
    /// The dance's **pre-song count-in** (`FUN_801cf470`'s below-10 states),
    /// armed by `World::enter_dance` and played out by the
    /// world's dance tick, which holds the beat clock off until it finishes.
    /// `None` once the song is running.
    pub dance_countin: Option<legaia_engine_minigames::dance::CountIn>,
    /// The count-in banner envelope the last dance tick produced, for a
    /// host's draw list. `None` outside the count-in.
    pub dance_countin_banner: Option<legaia_engine_minigames::dance::CountInBanner>,
    /// The `GO!` banner's brightness (`acc * 2`, `FUN_801cf470` states 4 / 5)
    /// the last dance tick produced. `None` outside those states.
    pub dance_countin_go: Option<i32>,
    /// The dance's **results state** `0x14`: the fade accumulator
    /// `DAT_801D515C`, zeroed as state `0xC` hands over and stepped
    /// `dt * 4` a game frame; each frame draws the fade to black
    /// `FUN_80024EE4(0, 2, acc * 0x010101)` (`0x801CFF50..0x801CFF64`). `None`
    /// outside the state.
    pub dance_results_fade: Option<u32>,
    /// The last dance tick ran one of the hall's game frames: the count-in's
    /// animator or the song's frame, once every three vsyncs. The camera
    /// keyframe track steps on these frames alone, by their delta
    /// (`FUN_801CF470` runs its camera block once a game frame).
    pub dance_hall_frame: bool,
    /// The global `music_01` track the dance's own overlay loads, held until
    /// the count-in ends (retail starts the song when the banner clears).
    /// Chosen by song length in `World::enter_dance`.
    pub dance_pending_bgm: Option<u16>,
    /// The Disco King **how-to** tutorial actor, installed by
    /// `World::enter_dance` when the parsed game is a
    /// [`legaia_engine_minigames::dance::DanceMode::HowTo`] run and stepped beside the session.
    pub dance_tutorial: Option<legaia_engine_minigames::dance_tutorial::DanceTutorial>,
    /// The lesson's strings, read off the dance overlay when a run starts.
    pub dance_tutorial_text: legaia_engine_minigames::dance_tutorial::TutorialText,
    /// The tutorial frame the last dance tick produced (its lines and the
    /// option cursor's seat), for a host's draw list.
    pub dance_tutorial_frame: Option<legaia_engine_minigames::dance_tutorial::TutorialFrame>,
    /// The how-to hall's game-frame grid while the lesson parks it (state
    /// `2`): vsyncs since the hall's last frame there, `0` on a frame.
    pub dance_park_phase: u8,
    /// The face-button edges pressed since the lesson's last frame, which its
    /// next frame reads (the pad word `_DAT_8007B874` is built once a frame).
    pub dance_tutorial_pad: u16,
    /// The lesson actor has run once: the hall's first frame spawns it and
    /// its handler first runs the frame after.
    pub dance_tutorial_started: bool,
    /// SFX cue ids the minigame sessions queued this frame (the fishing hub's
    /// and point exchange's blips). Drained by
    /// `World::drain_minigame_sfx_cues`; cosmetic.
    pub pending_sfx: Vec<u16>,
    /// Is the dance HUD's own texture page resident in the VRAM this host is
    /// drawing with?
    ///
    /// The dance samples one 4bpp page and one CLUT strip that belong to the
    /// hall scene (`legaia_engine_minigames::dance::DANCE_HUD_ART_PROT_ENTRY`), and retail has
    /// them because the dance **is** that scene. The port suspends whichever
    /// scene the player entered from, so each host has to stage those rects
    /// itself and says so here.
    ///
    /// It is a host-written flag on purpose. Whether the page is resident is
    /// the one fact about the dance frame that only the host holding the VRAM
    /// knows, and the *choice it drives* - retail's textured sprite, or the
    /// placeholder letterforms - must be the same choice on both hosts. Left
    /// per-host it would be two predicates over two spellings of "did the
    /// upload work", which is the shape a silent one-host regression hides in.
    pub dance_hud_art_staged: bool,
    /// What the dance entry staged over the walked-in scene's globals, `Some`
    /// exactly while a dance runs - see `crate::dance_venue::sync_dance_venue`.
    pub dance_venue: Option<crate::dance_venue::DanceVenueStage>,
    /// Staging counter behind [`crate::dance_venue::DanceVenueStage::generation`].
    pub dance_venue_generation: u32,
    /// The fishing **venue actors** (wander fish, reeling line, sub-screen
    /// sway), stepped by [`crate::fishing_venue::tick_fishing_venue`] from
    /// each host's minigame frame so the ripples, bursts, venue camera and
    /// swaying prize panel reach every host that runs the pond.
    pub fishing_venue: crate::fishing_venue::FishingVenue,
}

impl MinigameState {
    /// Zero the words the save window holds, as a New Game does.
    pub fn clear_saved_words(&mut self) {
        self.casino_coins = 0;
        self.point_card = 0;
        self.fishing_points = 0;
        self.fishing_lure = 0;
        self.fishing_rod = 0;
        self.fishing_best_points = 0;
        self.fishing_best_fish = 0;
        self.fishing_casts = 0;
        self.fishing_prizes_purchased = 0;
        self.dance_best = 0;
        self.dance_free_play_song = 0;
    }

    /// The GTE projection distance of the minigame stage that frames through a
    /// camera of its own: the dance hall's entry pose or the Baka duel's.
    pub fn stage_h(&self) -> Option<f32> {
        let duel = || Some(self.baka_fighter.as_ref()?.duel_camera().view().h);
        self.dance_venue.as_ref().map(|v| v.camera.h).or_else(duel)
    }

    /// Whether the contest's frame is black but for the hub's own screens:
    /// its first visit, and the ticks a leg waits for its ordinary battle
    /// ([`Self::muscle_battle_monster`]) - the one the warp installs it on and
    /// the one the hub hands it over on. The dome session's arena is the
    /// fight only of a leg with no such battle; drawn on those two ticks it
    /// flashed between two black frames.
    pub fn muscle_arena_covered(&self) -> bool {
        self.muscle_hub.first_visit_up() || self.muscle_battle_monster.is_some()
    }

    /// The roster index a Muscle Dome leg seats: the host's pick
    /// ([`Self::muscle_fighter`]) or retail's Vahn, record `0` (the hub pins
    /// the party list to character `1`, `FUN_801CF870` `0x801CF884`).
    pub fn fighter_index(&self) -> usize {
        usize::from(self.muscle_fighter.unwrap_or(0))
    }

    /// Whether the dance's **status readout** (score / groove gauge / lane,
    /// the called arrow, the last judgement, the scrolling beat track) is on
    /// screen this frame.
    ///
    /// False while the pre-song count-in banner is up. The banner is centred
    /// on stage row `0x40` and the status pen sits just below it, so the two
    /// overprint - and there is nothing for the readout to say yet: the beat
    /// clock is held, the score is zero, and the "current beat" is beat zero
    /// of a song that has not started. This predicate is the placeholder text
    /// rows' only: retail's textured HUD ([`Self::dance_hud_quads`]) draws
    /// through the count-in too, `FUN_801D231C` being called from the driver's
    /// tail (`0x801CFFA0`) past the state switch.
    ///
    /// One predicate for every host: the rule belongs to the phase, not to a
    /// draw list.
    pub fn dance_status_visible(&self) -> bool {
        self.dance.is_some() && self.dance_countin.is_none()
    }

    /// The dance HUD's retail textured quads for this frame
    /// ([`legaia_engine_minigames::dance::DanceGame::hud_draw_quads`]) when a host can draw
    /// them: the hall's HUD page is resident ([`Self::dance_hud_art_staged`]).
    /// Empty otherwise, which is when a host draws the frame's text rows
    /// (`DanceGame::hud_frame_rows`) instead - the either/or the count-in
    /// banner takes, off the same flag, on every host. The count-in draws
    /// over this HUD: the `minigame_dance_retail_ready` capture shows the
    /// three score boxes, the gauge and the beat track under READY.
    pub fn dance_hud_quads(&self) -> Vec<legaia_engine_minigames::dance::DanceHudQuad> {
        if !self.dance_hud_art_staged {
            return Vec::new();
        }
        self.dance
            .as_ref()
            .map(|g| g.frame_quads())
            .unwrap_or_default()
    }

    pub fn new() -> Self {
        Self {
            dance: None,
            dance_return_mode: SceneMode::Field,
            dance_last_judge: None,
            fishing: None,
            fishing_return_mode: SceneMode::Field,
            fishing_points: 0,
            fishing_rod: 0,
            fishing_casts: 0,
            fishing_prizes_purchased: 0,
            fishing_lure: 0,
            fishing_best_points: 0,
            fishing_best_fish: 0,
            dance_best: 0,
            dance_free_play_song: 0,
            fishing_events: Vec::new(),
            fishing_cues: PondCueClock::default(),
            fishing_hook_music: false,
            fishing_shore_reached: false,
            fishing_exchange: None,
            fishing_exchange_dialog: Default::default(),
            fishing_screens_drawn: None,
            fishing_screen_pad: (0, 0),
            fishing_exchange_cursor: 0,
            fishing_prize_venues: None,
            fishing_hub_text: None,
            fishing_sprites: None,
            fishing_captions: None,
            fishing_catch_poses: Vec::new(),
            slot_machine: None,
            slot_return_mode: SceneMode::Field,
            slot_sfx_bundle: Vec::new(),
            muscle_sfx_bundle: Vec::new(),
            dance_sfx_bundle: Vec::new(),
            fishing_sfx_bundle: Vec::new(),
            baka_fighter: None,
            baka_return_mode: SceneMode::Field,
            muscle_dome: None,
            muscle_return_mode: SceneMode::Field,
            muscle_contest: None,
            muscle_settlement: None,
            muscle_ringside_still: None,
            muscle_hub_between_legs: false,
            muscle_leg_bgm: None,
            muscle_battle_monster: None,
            muscle_leg_in_battle: false,
            muscle_saved_map_id: None,
            muscle_leg_fresh: false,
            muscle_leg_ran: false,
            muscle_fighter: None,
            muscle_hub: Default::default(),
            muscle_hub_sounds: Default::default(),
            casino_coins: 0,
            point_card: 0,
            scene_backup: None,
            host_launch_flags: Vec::new(),
            entry_rerun_pending: false,
            winnings: 0,
            pending_warp: None,
            dance_countin: None,
            dance_countin_banner: None,
            dance_countin_go: None,
            dance_results_fade: None,
            dance_hall_frame: false,
            dance_pending_bgm: None,
            dance_tutorial: None,
            dance_tutorial_frame: None,
            dance_tutorial_text: Default::default(),
            dance_park_phase: 0,
            dance_tutorial_pad: 0,
            dance_tutorial_started: false,
            pending_sfx: Vec::new(),
            dance_hud_art_staged: false,
            dance_venue: None,
            dance_venue_generation: 0,
            fishing_venue: crate::fishing_venue::FishingVenue::default(),
        }
    }
}

impl Default for MinigameState {
    fn default() -> Self {
        Self::new()
    }
}

/// The fishing HUD's lure-row text as `FUN_801D13F0` prints it: the three
/// lure labels (each the item name its `0xC2` token names), the caption
/// before the count and the one after it - all off the user's disc
/// ([`legaia_minigame_formats::fishing_captions`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FishingCaptionText {
    pub lure_names: [String; 3],
    pub lures_left: String,
    pub suffix: String,
    /// The species names, by species id - each record's `+0x00` string
    /// (`legaia_minigame_formats::fishing_species`), which the landed catch's result
    /// plate draws (`FUN_801D5298` -> `FUN_801D73B8`). Empty until
    /// [`Self::with_species_names`] resolves them.
    pub species_names: Vec<String>,
    /// The catch HUD's columns on this disc.
    pub pens: legaia_minigame_formats::fishing_captions::CatchHudPens,
}

impl FishingCaptionText {
    /// Resolve the overlay's raw row against the item-name table. Bytes the
    /// font draws no glyph for are dropped.
    pub fn resolve(
        raw: &legaia_minigame_formats::fishing_captions::FishingCaptionsRaw,
        item_name: impl Fn(u8) -> Option<String>,
    ) -> Self {
        let glyphs = |b: &[u8]| {
            b.iter()
                .filter(|&&c| legaia_game_tables::menu_pool::is_glyph(c))
                .map(|&c| char::from(c))
                .collect::<String>()
        };
        Self {
            lure_names: raw.lure_items.map(|id| item_name(id).unwrap_or_default()),
            lures_left: glyphs(&raw.lures_left),
            suffix: glyphs(&raw.suffix),
            species_names: Vec::new(),
            pens: raw.pens,
        }
    }

    /// Species `id`'s name; empty when it did not resolve.
    pub fn species_name(&self, id: usize) -> &str {
        self.species_names.get(id).map(String::as_str).unwrap_or("")
    }

    /// The same text with the species names resolved out of the as-loaded
    /// fishing overlay. A record whose name pointer does not resolve keeps
    /// an empty name, so the indices stay species ids.
    pub fn with_species_names(mut self, overlay: &[u8]) -> Self {
        use legaia_minigame_formats::fishing_species;
        self.species_names = fishing_species::parse(overlay)
            .unwrap_or_default()
            .iter()
            .map(|sp| sp.name(overlay).unwrap_or_default())
            .collect();
        self
    }
}

/// The pond's SFX cue clock: the hook cue on a strike (`_DAT_8007B6DA`), and
/// on a catch the celebration's cues on the frames the reeling-line actor
/// (`FUN_801d4948` sub-state `4`) raises them - the stage cue once its
/// `+0x22` timer has passed `1`, the score-gated burst cues once it has
/// passed `0x72` (`0x801D4F10..`), each once on the stage word
/// `DAT_801D92A8`. Splash, snap and recast raise none here (the splash is a
/// spawn into the effect pool, not a cue).
///
/// The celebration runs on [`legaia_engine_fishing::fishing_actors::LineActorSim`],
/// the kernel the retail-exec differential pins against the overlay, so the
/// cues land when the close-up's bursts and flash do rather than on the
/// landing frame. The tiers climb the fight strength `DAT_801D91B8`
/// (`0x801D4F34`), not the points the catch scored.
///
/// One answer for every host that runs a pond: `World::tick` drives one for
/// both play hosts, and the standalone minigames page drives its own off its
/// session's events.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PondCueClock {
    /// The celebration in flight, from the landing frame to its hand-back.
    celebration: Option<legaia_engine_fishing::fishing_actors::LineActorSim>,
}

impl PondCueClock {
    /// One pond frame: `events` is this frame's session events, `strength`
    /// the session's fight strength ([`legaia_engine_fishing::fishing::PondSession::strength`])
    /// and `frame_step` the frame step the pond ran at. Returns the cues to
    /// raise this frame, in order.
    ///
    /// The landing frame is the celebration's first (its timer starts at
    /// zero on it, as the pond's lift does), so the arm ticks the frame it
    /// lands.
    pub fn frame(
        &mut self,
        events: &[legaia_engine_fishing::fishing::PondEvent],
        strength: i32,
        frame_step: i16,
    ) -> Vec<u16> {
        use legaia_engine_fishing::fishing::PondEvent;
        use legaia_engine_fishing::fishing_actors::{CELEBRATE_CUE, HOOK_CUE, LineActorSim};
        let mut cues = Vec::new();
        for e in events {
            match *e {
                // The arm's first frame is the strike's (the line actor is
                // spawned on it and stores the cue at once).
                PondEvent::Hooked(_) => {
                    self.celebration = None;
                    cues.push(u16::from(HOOK_CUE));
                }
                PondEvent::Landed(_) => {
                    let mut line = LineActorSim::hooked();
                    line.land(strength);
                    self.celebration = Some(line);
                }
                PondEvent::Snapped => self.celebration = None,
                PondEvent::Splash | PondEvent::Recast | PondEvent::LureRing(..) => {}
            }
        }
        if let Some(line) = self.celebration.as_mut() {
            let f = line.tick(frame_step);
            if f.cue == Some(CELEBRATE_CUE) {
                cues.push(u16::from(CELEBRATE_CUE));
            }
            cues.extend(f.bursts.iter().filter_map(|b| b.cue).map(u16::from));
            if f.done {
                self.celebration = None;
            }
        }
        cues
    }

    /// Drop a celebration in flight (the session closed under it).
    pub fn reset(&mut self) {
        self.celebration = None;
    }
}

#[cfg(test)]
mod tests {
    use super::PondCueClock;
    use legaia_engine_fishing::fishing::PondEvent;
    use legaia_engine_fishing::fishing_actors::{
        CELEBRATE_CUE, CELEBRATION_CUE_FRAME, CELEBRATION_STAGE_FRAMES, HOOK_CUE,
    };

    /// The strike raises the hook cue on its own frame; the catch raises
    /// nothing on the landing frame, the stage cue on the celebration's
    /// frame `2`, and every unlocked tier's cue once its timer passes `0x72`,
    /// off the fight strength rather than the points.
    #[test]
    fn the_celebration_cues_land_on_the_line_actors_stage_frames() {
        let mut clock = PondCueClock::default();
        assert_eq!(
            clock.frame(&[PondEvent::Hooked(3)], 0, 1),
            [u16::from(HOOK_CUE)]
        );
        assert!(clock.frame(&[], 0, 1).is_empty());
        // Strength 0x4B1 unlocks all four tiers (three carry a cue); the
        // award handed with the event is ignored.
        let mut heard = Vec::new();
        for frame in 0..0x100i16 {
            let events = if frame == 0 {
                vec![PondEvent::Landed(5)]
            } else {
                Vec::new()
            };
            for cue in clock.frame(&events, 0x4B1, 1) {
                heard.push((frame, cue));
            }
        }
        let burst_frame = CELEBRATION_STAGE_FRAMES.0 + 1;
        assert_eq!(
            heard,
            [
                (CELEBRATION_CUE_FRAME, u16::from(CELEBRATE_CUE)),
                (burst_frame, 0x25),
                (burst_frame, 0x26),
                (burst_frame, 0x27),
            ]
        );
    }

    /// A snapped line or a fresh strike drops a celebration in flight.
    #[test]
    fn a_new_strike_drops_the_celebration() {
        let mut clock = PondCueClock::default();
        assert!(clock.frame(&[PondEvent::Landed(0)], 0x4B1, 1).is_empty());
        assert_eq!(
            clock.frame(&[PondEvent::Hooked(0)], 0, 1),
            [u16::from(HOOK_CUE)]
        );
        for _ in 0..0x100 {
            assert!(clock.frame(&[], 0x4B1, 1).is_empty());
        }
    }
}
