//! The retail side of a comparison: [`RetailObs`], everything read out of
//! one library state's RAM and VRAM that the engine is seeded with and scored
//! against, and [`read_retail`] which builds it.

use super::*;

/// The camera observables, both sides use the same shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameraObs {
    pub pitch: i16,
    pub yaw: i16,
    pub h: i16,
    pub eye: [i32; 3],
    /// The focus X / Z words as retail stores them (negated world X / Z).
    /// Without them a frame aimed at the wrong place scores its camera whole:
    /// rotation and eye are all relative to the focus.
    pub focus: [i32; 2],
}

/// The armed entry context (`_DAT_8007B450`), which the walk tick points at
/// the field overlay's Incense notice record when the window runs out.
const ARMED_RECORD: u32 = 0x8007_B450;
/// The field overlay's Incense wear-off record (kind `0x0B`, `0x801F2278`).
const INCENSE_NOTICE_RECORD: u32 = 0x801F_2278;

/// Everything read off one retail state.
#[derive(Clone)]
pub struct RetailObs {
    pub scene: String,
    /// `0x80084540`: the raw CDNAME define of the scene actually loaded.
    pub loaded_define: u16,
    /// The label a scene-change packet had already written when the state
    /// was taken, when it names a scene other than the loaded one
    /// ([`RetailObs::settle_on_loaded_scene`]).
    pub pending_scene: Option<String>,
    pub game_mode: u8,
    pub class: StateClass,
    /// `(X, footing, Z)`.
    pub player: Option<[i16; 3]>,
    /// The height a script holds the player at, when one does: the
    /// player's `+0x8E` while `+0x10 & 0x20000000` is up. Op `0x4C` nibble-4
    /// sub-2 ramps `+0x8E` and, with that bit set, writes `world_y = -value`
    /// over the floor, so the `Y` above is the script's and not a floor
    /// sample (`docs/subsystems/script-vm.md`, the actor `+0x8E` row).
    pub script_height: Option<i16>,
    pub camera: CameraObs,
    /// The follow camera's staging pose (`0x801F3580`) with the live focus,
    /// where the ease `FUN_801DB510` is heading, on a field or overworld
    /// state. The ease runs only on a frame the player moved, so a capture
    /// can hold the live pose anywhere short of it. The `camera` channel takes
    /// whichever of the two poses the engine stands nearer: the seat composes
    /// the target and has no walk to ease over, and a script's shot leaves
    /// this stale, with the engine on the live pose instead.
    pub camera_staging: Option<CameraObs>,
    pub bgm_id: u16,
    /// Whether the field BGM slot `0x8007052C` is attached and at a non-zero
    /// volume: the playing word `0x8007B708` (raised by the replay primitive
    /// `FUN_80026478`, cleared by the stop / pause / timed-release arms) and
    /// the slot's `SsSeqSetVol` word `+0x6` (`FUN_8002657C`, zeroed by the
    /// same arms and by the battle intro's field-voice stop).
    pub bgm_sounding: bool,
    /// `_DAT_8007B854 != 0`.
    pub fog_gate: bool,
    /// The region-type mask `_DAT_8007B8F4`: `1 << type` over every `.MAP`
    /// region holding the player's tile, rebuilt by the field's per-tile
    /// refresh (`FUN_800180EC`) and left alone by a fight - on every battle
    /// capture that holds a position snapshot it is the mask of that tile.
    pub region_mask: u32,
    /// The destination-entry operand `_DAT_80073EF4` / `_DAT_80073EF8`: where
    /// the scene's last entry seated the player.
    pub entry_operand: (i16, i16),
    /// The visible-tile window, scratchpad `0x1F8003E8..EB` as signed tile
    /// offsets `[near X, near Z, far X, far Z]`
    /// (`docs/formats/encounter.md`): the field primer's stamp, or whatever
    /// op `0x46` or a camera-region record has since written over it. Set by
    /// [`RetailObs::seat_view_window`] from the state's scratchpad, on a
    /// field state only - `None` when the state carries no scratchpad.
    pub view_window: Option<[i8; 4]>,
    /// The same window on a battle state: the fight leaves the field's bytes
    /// alone, so it is the one the field it returns to had. Handed to the
    /// child as `LEGAIA_DIAG_RETURN_VIEW_WINDOW`.
    pub return_view_window: Option<[i8; 4]>,
    /// The walk-region box on a battle state, for the field it returns to
    /// ([`Self::region_box`]). Handed to the child as
    /// `LEGAIA_DIAG_RETURN_REGION_BOX`.
    pub return_region_box: Option<[u8; 4]>,
    /// The title menu's row counter `_DAT_8007B820` on a battle state: no
    /// title resets it, so a party wipe opens the title on the row the
    /// session was started from. Handed to the child as
    /// `LEGAIA_DIAG_RETURN_TITLE_ROW`.
    pub return_title_row: u8,
    /// The walk-region box, scratchpad `0x1F800384..87`, as the last
    /// re-centre latched it (`FUN_800180EC`), on a field state. Not always
    /// the box of the player's tile: a state whose player was moved by a
    /// RAM poke after the latch (`kor5_post_43a_checkpoint`, latched in the
    /// temple and poked outside) keeps the old box. Set by
    /// [`RetailObs::seat_view_window`].
    pub region_box: Option<[u8; 4]>,
    /// The state's main RAM, kept on a field or overworld state in a run that
    /// films, for the walk film's score seat (`score_seat::score_timeline`),
    /// which reads the libsnd records off it once the scene host can name the
    /// track.
    pub score_ram: Option<Vec<u8>>,
    /// The field menu lock, bit `0x0800_0000` of the scratchpad story word
    /// `_DAT_1F800394` ([`legaia_engine_core::world::FIELD_MENU_LOCK_BIT`]),
    /// on a field state. A record raises it with `2E 1B` and the word is not
    /// in the save, so a card load past the record comes up without it; the
    /// field party HUD `FUN_801D0D38` bails on it (`0x801D0D98..0x801D0DAC`).
    /// Set by [`RetailObs::seat_menu_lock`].
    pub menu_lock: bool,
    /// The packets and fog sheets in the table the state's frame is building
    /// ([`retail_frame_table`]); `None` without a scratchpad image.
    pub frame_table: Option<(usize, usize)>,
    /// The live game-state window lifted as a save.
    pub save: Option<legaia_save::SaveFile>,
    /// The field party HUD's idle countdown `_DAT_801F348C` (field-overlay
    /// data, so read on a [`StateClass::Field`] state only). The image
    /// channel lands the engine's countdown on it at the capture tick, so
    /// the readout is up in the engine frame exactly when it is in retail's.
    pub hud_countdown: Option<i16>,
    /// The countdown the displayed frame held, where [`Self::hud_countdown`]
    /// was still running down at the RAM's pass ([`displayed_countdown`]).
    pub hud_countdown_shown: Option<i16>,
    /// The position pair the HUD's countdown compares the player's against
    /// (`_DAT_801F3488` / `_DAT_801F348A`), beside [`Self::hud_countdown`].
    pub hud_cached: Option<(i16, i16)>,
    /// The HUD's short-idle marker `_DAT_8007B5F4`, beside
    /// [`Self::hud_countdown`].
    pub hud_short_idle: Option<bool>,
    /// The player's engaged bit (`+0x10 & 0x80000`), which holds the HUD's
    /// countdown at its rearm.
    pub player_engaged: bool,
    /// The field camera parameter block (`0x8007B607..0x8007B627`) on a
    /// walkable state: the camera-region record a script or a walk-on
    /// loader last installed. The seat composes its arrival snap from it
    /// rather than from a tile re-query, because which loader ran last is
    /// walk history the save does not carry (`kor5`'s tile-X 26 / 28 band
    /// loads `P2[1]` / `P2[0]`).
    pub camera_block: Option<legaia_engine_field::camera_zone::CameraZoneConfig>,
    /// The same block when the camera has not composed from it since it was
    /// loaded ([`Self::camera_block`] is then `None`): the seat's snap
    /// composes the pose from the tile re-query, which reproduces the
    /// previous block's, and leaves this one loaded for the next compose
    /// (`legaia_engine_field::camera::ZoneFollow::seat_block_after_snap`).
    pub camera_block_after_snap: Option<legaia_engine_field::camera_zone::CameraZoneConfig>,
    /// The focus pair (`0x80089118` / `0x80089120`, stored form) on a
    /// walkable state, or a menu over one, whose focus is not on the player
    /// (the Retock shop captures poke the player beside the merchant, so the
    /// focus stays where the door left it): history the seat
    /// cannot replay. The follow ease writes the focus only on a frame it
    /// runs and the player moved (`FUN_801DB510`'s stationary test at
    /// `0x801DB578..0x801DB5A4`), and the player tick skips the ease
    /// entirely while the player is movement-locked (`FUN_801D1344`,
    /// branch at `0x801D17DC`), so a player that was poked, or carried by a
    /// script while locked, stands away from a focus that stays where the
    /// last eased frame left it. The image child takes it as
    /// `LEGAIA_SEAT_FOCUS` so it frames what retail framed; the headless
    /// `camera` channel does not, so it keeps reporting the focus miss.
    pub seat_focus: Option<[i32; 2]>,
    /// The eye translation (`0x800840B8/BC/C0`) on a walkable state, which
    /// the image child lands after its seat's snap (`LEGAIA_SEAT_EYE`). The
    /// follow ease steps the eye only on a frame the player moved and not at
    /// all while the player is movement-locked, so the eye of a state whose
    /// player stopped short of the ease's close is walk history the snap
    /// cannot replay (`town01_npc16_dialogue_first_page`: eye Y `1117`, the
    /// pose the snap composes `1444`). The headless `camera` channel keeps
    /// the snap's eye, so it goes on scoring the compose.
    pub seat_eye: Option<[i32; 3]>,
    /// Pitch / yaw / `H` on a walkable state, which the image child lands
    /// after its seat's snap (`LEGAIA_SEAT_ANGLES`) for the reason it lands
    /// the eye: the follow ease steps all six descriptor-list globals on the
    /// same moved-frame legs, so a player who stopped mid-sweep leaves them
    /// short of the target (`rimelm_wall_press_left`: yaw `220`, the snap's
    /// `233`). The headless `camera` channel keeps the snap's angles.
    pub seat_angles: Option<[i32; 3]>,
    /// The screen shake's jitter pair as the state holds it (the scene
    /// control block `*(0x801C6EA4)` `+0x18` / `+0x1C`), on a field state:
    /// `[0, 0]` once the amplitude `_DAT_8007B630` is zero. Each frame the
    /// player tick's `FUN_801D9D30` takes the last pair back out of eye
    /// X / Y and draws the next, so a shot snapped while the screen shook
    /// keeps the pair that was live at the snap taken out of it for as long
    /// as it stands. That offset is `rand()` history no replay draws again,
    /// so the image child stands a scripted shot on the RAM's eye X / Y and
    /// pair (`LEGAIA_SEAT_SHAKE`). With the amplitude live the displayed
    /// frame carries the pass before's pair, which the RAM no longer holds:
    /// the seat lands the shot's own pose and leaves that pair a residual.
    pub shake_pair: Option<[i32; 2]>,
    /// The player `(X, Z)` the image child stands on, when it is not the
    /// RAM's: a capture taken while the pad walked the player shows a frame
    /// two passes old, so the child stands one walk step behind the
    /// previous-pass pair and lands the follow camera two ease steps back
    /// (`seat_eye` / `seat_angles` carry the rewound pose,
    /// [`super::walk_rewind`]).
    pub image_seat: Option<[i16; 2]>,
    /// A walking capture's last two passes, which
    /// [`Self::seat_walk_rewind`] turns into the rewound seat.
    pub walk: Option<super::walk_rewind::WalkHistory>,
    /// The walk-region box (scratchpad `0x1F800384..87`) the rewind composed
    /// against, kept for [`Self::reseat_walk_rewind_on_floors`].
    pub walk_attr_box: Option<[u8; 4]>,
    /// The minigame a minigame-class state runs ([`super::minigame_run`]).
    pub minigame: Option<super::RetailMinigame>,
    /// The displayed frame, when the state carries VRAM + display registers.
    pub frame: Option<Frame>,
    /// A movie-class state's fmv id and stream frame word.
    pub movie: Option<super::movie_run::RetailMovie>,
    /// Battle observables for a battle-class state; `Err` names why the
    /// state cannot seed a battle.
    pub battle: Option<std::result::Result<crate::retail_compare_battle::RetailBattle, String>>,
    /// The pause-menu screen a menu-class state shows; `Err` names why the
    /// state is not one the seed can drive to.
    pub menu: Option<std::result::Result<RetailMenu, String>>,
    /// A menu-class state's raw sub-screen word `DAT_801E46A4`, read whether
    /// or not the seed drives to that screen (the capture-coverage census,
    /// [`crate::retail_coverage`]).
    pub menu_word: Option<u8>,
    /// The field-VM contexts the state holds
    /// ([`crate::retail_compare_script`]).
    pub scripts: crate::retail_compare_script::RetailScripts,
    /// The flat indices of the record contexts ahead of the ambient emitter
    /// on actor list `0` ([`records_ahead_of_emitter`]).
    pub records_ahead_of_emitter: Vec<u16>,
    /// A screen-effect widget is linked behind a record context on actor
    /// list `0` ([`widget_behind_records`]).
    pub widget_behind_records: bool,
    /// The flat indices of actor list `2`'s contexts in link order.
    pub placement_link_order: Vec<u16>,
    /// The credits latch (`_DAT_8007B9B8`): the ending theme is up and the
    /// chain's loads poll no track.
    pub credits_latch: bool,
    /// The field-BGM source `0x8007052C` is open (`_DAT_80070534`, a
    /// halfword: `lh` at `0x801D6A9C`; the next one is the sequence number,
    /// which outlives the close).
    pub field_bgm_open: bool,
    /// The field VM's script-counter slot table (`0x801C6460`, signed
    /// halfwords). It sits outside the save window, so the card-load seed
    /// cannot restore it; scripts keep timers in it (the door-fade
    /// handshake's frame count, `jouind`'s spawn delay), and a timer seeded
    /// at `0` instead of its captured count fires on a different frame.
    pub slot_table: Option<[i16; 256]>,
    /// The BIOS `rand()` seed word (`0x80009010`,
    /// [`legaia_engine_system::rand::BIOS_RAND_SEED_ADDR`]): the position of
    /// the one stream every `jal 0x80056798` draws from. Field and overworld
    /// classes only; a battle drive searches its own streams.
    pub rand_seed: Option<u32>,
    /// The world seed under a `Menu`-class screen, for the walk film alone:
    /// a shop closes onto the field's wanderers, which draw from it
    /// ([`Self::ambient_streams`]). The still corpus keeps its menu states
    /// on the seed's own stream.
    pub menu_rand_seed: Option<u32>,
    /// The op-`0x35` sub-op `5` timed release as the state holds it
    /// (`FUN_800267A8`'s cells): armed (`gp+0x808`), deadline (`gp+0x814`)
    /// and elapsed vsyncs (`gp+0x81C`), and whether the field-BGM source's
    /// sequence plays (`0x8007052C` `+0xA`, its libsnd record's `+0x98`
    /// bit 0). Field and overworld classes only. [`seat_timed_release`]
    /// stands the engine's where retail's is when the script gate meets, as
    /// the glide in flight is.
    pub timed_release: Option<(bool, i32, i32, bool)>,
    /// The side-band request the state was captured under: the pair
    /// `_DAT_8007BABC` / `_DAT_8007BAA0` when it is settled on a bank
    /// (field and overworld classes). A record's request is history a card
    /// load does not replay: `conc3`'s entry requests `2116`, the inn's
    /// `P2[9]` `2070` (`36 01 80 16 08` at `+0xCD`), and the ceremony
    /// `P2[10]` keys its rows out of `2070`'s bank until its own `2116` at
    /// its end. Seated at the resume ([`seat_side_band`]).
    pub side_band: Option<i16>,
    /// The pair when the state was captured inside a side-band load: the
    /// request and the acknowledge apart, both of them banks (field and
    /// overworld classes). Seated beside [`Self::side_band`]
    /// ([`seat_side_band`]), so the record waiting on the load waits in the
    /// engine too.
    pub side_band_in_flight: Option<(i32, i32)>,
    /// The live mode-3 CLUT-cell cyclers ([`retail_cell_fx`]), handed to the
    /// image child as `LEGAIA_SEAT_CLUT_FX` so the cycled palettes show the
    /// captured phase.
    pub cell_fx: Vec<legaia_engine_field::clut_cell_fx::ClutCellFx>,
    /// The live fog-pool records ([`retail_fog`]), handed to the image child
    /// as `LEGAIA_SEAT_FOG` and installed on the frame it captures.
    pub fog: Vec<legaia_engine_field::fog_particles::FogParticle>,
    /// The same records with no step back to the displayed frame
    /// ([`retail_fog_live`]): what the walk film resumes from.
    pub fog_live: Vec<legaia_engine_field::fog_particles::FogParticle>,
    /// `_DAT_8007BCA8`, the live count the last render step wrote and the
    /// next pass's spawner tests against the cap. A state saved between a
    /// pass's spawns and its render step holds more alive records than this:
    /// the spawns are in, and the records the step is about to free are
    /// still up.
    pub fog_live_count: u16,
    /// The fog record a state saved inside its walk holds in flight
    /// ([`retail_fog_in_flight`]), walked already and listed in
    /// [`Self::fog_live`].
    pub fog_in_flight: Option<u8>,
    /// `_DAT_8007BCAC`, the camera's eased vertical offset, which the sheets
    /// stand against (`FUN_8003F3FC` at `0x8003F448`): a clock of the steps the
    /// player walked, handed over as `LEGAIA_SEAT_FOG_OFFSET`.
    pub fog_offset: i32,
    /// The fog tint `_DAT_8007BCB8..BA` (op `4C 12`, `0x80` neutral) of the
    /// frame on screen ([`retail_fog_tint`]), whose one reader is the fog
    /// update `FUN_8003F3FC`: a state caught inside a ramp holds it part way,
    /// which the card load's replay runs to its end. Handed over as
    /// `LEGAIA_SEAT_FOG_TINT`.
    pub fog_tint: [u8; 3],
    /// The step the displayed pass's fog walk ran at
    /// ([`retail_fog_displayed`], or the sidecar's drift between two passes),
    /// where it can be read: the child's walk over the seated records runs at
    /// it (`LEGAIA_SEAT_FOG_DT`) and not at the next pass's.
    pub fog_dt: Option<u8>,
    /// The region roll's step counter `_DAT_8007B5FC` (`FUN_801D9E1C`): the
    /// steps left before the next random fight, walk history the card load
    /// does not carry. The walk film seats it, so a walk rolls where retail's
    /// rolled (`karisto_sol_pre_encounter` holds `14`).
    pub encounter_step_counter: i32,
    /// Vsyncs since the frame pacer's last `VSync(step)` returned: libetc's
    /// vblank counter `0x8007A894` less the count `FUN_8005FB84` stored on
    /// return (`0x800797D4`, `0x8005FC8C..0x8005FCA0`). The game frame opens
    /// on that return, so this says which vsync of retail's frame the state
    /// was saved on - the phase a walk film resumes on.
    pub vsync_phase: u32,
    /// The state was saved in the frame prologue `FUN_8001698C`, the frame
    /// handler's first call (`jal` at `0x80025EF4`): none of that frame's
    /// passes has run, and the film's first vsync runs them all
    /// ([`Self::seat_frame_owed`]).
    pub frame_owed: bool,
    /// The scene-change actor's countdown (`gp+0x710`, `0x8007BA28`) when a
    /// state was saved mid-departure: the actor's state 0 writes the screen
    /// byte `0x8007B648 = 0x80`, which reads `0x80` until mode `0x02`.
    /// `None` on a state with no departure in flight.
    pub departure_countdown: Option<i32>,
    /// The scene-change actor's own state (`actor+0x1A` of the live actor
    /// whose handler `+0x0C` is `FUN_80021934`), beside
    /// [`Self::departure_countdown`]: `3` while it waits on the CD queue for
    /// its chunk, `4` once it only waits on the countdown.
    pub departure_state: Option<u16>,
    /// Sectors the CD driver's read in flight still has to deliver (the count
    /// `gp+0x968`, `0x8007BC80`, which each sector's interrupt lowers) while
    /// the driver word `gp+0x988` (`0x8007BCA0`) holds a read the poll
    /// `FUN_8003DE7C(1)` has not yet seen end; `Some(0)` for one that has
    /// delivered its last sector and waits on that poll. `None` with no read.
    pub cd_read_sectors_left: Option<u32>,
    /// The music poller's battle pre-stage at the save
    /// ([`legaia_engine_core::world::BattlePrestage`]): its stage
    /// `_DAT_8007BA98`, the loader's state byte `DAT_8007B648`, the settle
    /// counter `_DAT_8007B858`, the loader's member `gp+0xA7C` and section
    /// `gp+0xA68`. Field and world-map states only.
    pub battle_prestage: Option<[u8; 5]>,
    /// The seek-ahead starter's stage word `0x8007B9C8` while the busy byte
    /// `0x8007B648` still reads the `0x80` it armed (`FUN_80019794` restarts
    /// on any other).
    pub xa_seek_stage: Option<u8>,
    /// Sectors the CD driver's read in flight asked for (`gp+0x97C`,
    /// `0x8007BC94`): equal to [`Self::cd_read_sectors_left`] while none has
    /// arrived, so the read still has its first-sector latency to run.
    pub cd_read_sectors: u32,
    /// The CD driver's read timeout (`gp+0x958`, `0x8007BC70`): `0xF0` from
    /// the read command's start (`0x8003DC54` in the response dispatcher
    /// `FUN_8003DAA8`), one less each vsync after it, `0` once the read
    /// ends. `0xF0` less it is the vsyncs the read in flight has run at the
    /// save (a breakpoint-free watch of the word under `noaru`'s pre-stage:
    /// `240` on the vsync a read issues, down by one a row).
    pub cd_read_timeout: u32,
    /// The field talk controller alive at the save (the actor whose handler
    /// `+0x0C` is `FUN_801D27E0`, spawned by `FUN_801D2D38`): its three
    /// participants' flat MAN indices (`+0x50` of the actors at `+0x80`,
    /// `+0x84`, `+0x88`), its presence-flag base `+0x50`, its phase `+0x54`
    /// and its fade counter `+0x9E`, and the global index of the record a
    /// swap spawns: `+0x72` plus the scene MAN header's first two partition
    /// counts, which the spawner subtracted (`FUN_8003D064` on
    /// `_DAT_8007B898 + 0x22` at `0x801D2DA8`). Field states only.
    pub talk_controller: Option<([u8; 3], u16, i16, u16, u8)>,
    /// The BGM swap poller has a track change in flight at the save: the
    /// requested and the loaded index differ (`_DAT_8007BAB8` /
    /// `_DAT_8007BA9C`, `FUN_800243F0`).
    pub bgm_swap_in_flight: bool,
    /// The buttons libpad's port-1 buffer (`0x800840F8`, refreshed at every
    /// vblank) held at the save, in the host pad's layout (the buffer's
    /// active-low halfword at `+2`, inverted): what the frame pacer's pad
    /// build (`FUN_8001822C`) latched into the held word for the next frame.
    pub pad_buffer: u16,
    /// Vsyncs left on a field CD-XA one-shot's read at the save: `0` with the
    /// drive word `0x8007BC20` clear, else the sectors from the head the
    /// stop watch last polled (`gp+0x970`, stored at `0x8003D9DC`) to the
    /// clip's end (`gp+0x974`) at the drive's double speed, what the polls
    /// put the head behind that clock over them
    /// ([`legaia_engine_battle_loop::frame_clock::xa_read_tail_vsyncs`]'s
    /// share a vsync), and the vsync the stop `FUN_8003EE00` takes to clear
    /// the word. `None` for a seek's
    /// `1` ([`Self::xa_seek_parked`]).
    pub xa_drive_left: Option<u16>,
    /// The drive word reads `1`: a seek-ahead parked the head and no clip
    /// has started since.
    pub xa_seek_parked: bool,
    /// The frame pacer's history at the capture: the sixteen frame times of
    /// `DAT_80084098` and the write cursor `gp+0x440`
    /// ([`crate::retail_compare_battle::frame_cost_ring`]). `None` where the
    /// history does not set the step.
    pub frame_history: Option<([i16; 16], usize)>,
    /// The pause menu's Field Move word `0x800846CC` (Walk `0` / Run `1`):
    /// the run default the walk film stands the engine on.
    pub field_move_run: bool,
    /// The pacer's step bytes off the scratchpad, `(0x1F800392, 0x1F800393)`:
    /// the wait of the frame the state holds and the step resolved at its
    /// end. `None` without a scratchpad image. A history entry reading
    /// `0x2BC` is a clamped long frame or a raw `700`, and only the step
    /// byte says which ([`Self::frame_cost_seat`]).
    pub step_bytes: Option<(u8, u8)>,
    /// The live draw-kind-4 parts, sprite-arm sheets and others
    /// ([`retail_sprite_arms`]),
    /// handed to the image child as `LEGAIA_SEAT_SPRITE_ARMS` and installed on
    /// the frame it captures.
    pub sprite_arms: Vec<legaia_engine_core::world::ambient::SpriteArmSeed>,
    /// The live mesh-bearing ambient parts ([`retail_mesh_parts`]), handed
    /// to the image child as `LEGAIA_SEAT_MESH_PARTS` and installed on the
    /// frame it captures.
    pub mesh_parts: Vec<legaia_engine_core::world::ambient::SpriteArmSeed>,
    /// The live ambient parts that turn ([`retail_turning_parts`]), their
    /// render banks as the displayed frame drew them, handed to the image
    /// child as `LEGAIA_SEAT_TURNING_PARTS`.
    pub turning_parts: Vec<legaia_engine_core::world::ambient::AmbientBankSeed>,
    /// The live ambient parts' move-VM program words ([`retail_part_vm`]),
    /// which the walk film seats so the parts' waits run in retail's phase.
    pub part_vm: Vec<legaia_engine_core::world::ambient::AmbientVmSeed>,
    /// The options screen's nine config words, which a card load restores.
    pub options: Option<legaia_save::card::RetailOptions>,
    /// The script runner's yielded latch `DAT_80073F02` (`lbu v0,0x3f02(v1)`
    /// at `0x80039F1C`): a film that opens inside a record owes the release
    /// hold when the record ends.
    pub script_yield_latch: bool,
    /// The live sheets whole ([`super::seeds::retail_whole_parts`]), for a
    /// film whose seed holds no part of their record.
    pub whole_parts: Vec<legaia_engine_core::world::ambient::AmbientPartSeed>,
    /// The keyframe-pose parts' pose blocks
    /// ([`super::seeds::retail_part_keyframes`]), seated with [`Self::part_vm`].
    pub part_keyframes: Vec<legaia_engine_core::world::ambient::AmbientKeyframeSeed>,
    /// The CLUT-walk actors ([`super::seeds::retail_clut_walk`]), which the
    /// film's window stands its own walkers on.
    pub clut_walk: legaia_engine_scene::clut_walk_anim::ClutWalkSeat,
    /// A battle state's field ambient parts as the battle parked them
    /// ([`retail_stashed_part_vm`]), handed to the child as
    /// `LEGAIA_DIAG_RETURN_PART_VM` and seated on the field's first frame
    /// after the return.
    pub return_part_vm: Vec<legaia_engine_core::world::ambient::AmbientVmSeed>,
    /// ... with its live sheets whole and its posed parts' blocks
    /// ([`super::seeds::retail_stashed_whole_parts`]), handed over as
    /// `LEGAIA_DIAG_RETURN_PARTS` / `_PART_KEYFRAMES`.
    pub return_whole_parts: Vec<legaia_engine_core::world::ambient::AmbientPartSeed>,
    pub return_part_keyframes: Vec<legaia_engine_core::world::ambient::AmbientKeyframeSeed>,
    /// A battle state's field placements as the battle parked them
    /// ([`retail_stashed_streams`]), handed to the child as
    /// `LEGAIA_DIAG_RETURN_STREAMS` beside [`Self::return_part_vm`].
    pub return_streams: Vec<RetailAmbientStream>,
    /// The same field's clip words, morph lanes and player
    /// ([`retail_stashed_field`]), handed to the child as
    /// `LEGAIA_DIAG_RETURN_FIELD_*` beside [`Self::return_part_vm`].
    pub return_field: RetailStashedField,
    /// The live positional sound emitters ([`retail_emitters`]), which an
    /// audio seed spawns where the engine's history did not
    /// ([`seat_missing_emitters`]).
    pub emitters: Vec<legaia_engine_core::world::ambient::AmbientEmitterSeed>,
    /// The text balloon the displayed frame drew ([`retail_balloon`]) - the
    /// place-name banner a door leaves up - for a field state, handed to the
    /// image child as `LEGAIA_SEAT_BALLOON` (`none` when it drew none).
    pub balloon: Option<Option<legaia_engine_dialog::text_balloon::TextBalloon>>,
    /// The same balloon where the state's own instant holds it
    /// ([`super::seeds::retail_live_balloon`]), for a film.
    pub live_balloon: Option<legaia_engine_dialog::text_balloon::TextBalloon>,
    /// The Incense wear-off notice is up: the field overlay's notice record
    /// ([`INCENSE_NOTICE_RECORD`]) is the armed entry context
    /// `_DAT_8007B450`. Handed to the image child as
    /// `LEGAIA_SEAT_INCENSE_NOTICE`, which raises it.
    pub incense_notice: bool,
    /// The live mode-4 scroller rects and their captured texels
    /// ([`retail_scroll_rects`]), handed to the image child as a
    /// `LEGAIA_SEAT_VRAM_RECTS` file.
    pub scroll_rects: Vec<SeededVramRect>,
    /// A field state's whole VRAM, raw: what the child's scene entry finds in
    /// the words its own files do not upload ([`Self::entry_vram_env`]).
    pub entry_vram: Vec<u8>,
    /// The live scroller rects as the state's VRAM holds them, not
    /// taken back to the displayed frame: a film stands on the state's own
    /// instant.
    pub scroll_rects_now: Vec<SeededVramRect>,
    /// The live palette cyclers' captures ([`retail_cell_sources`]): the dance
    /// hall's go to the image child as a `LEGAIA_SEAT_CELL_SOURCES` file, a
    /// field's into the memory its scene is entered over
    /// ([`Self::entered_over`]).
    pub cell_sources: Vec<SeededVramRect>,
    /// The source column of the effect palette row `(224, 476)` a battle
    /// state holds ([`retail_cue_clut_source`]): the swap an earlier action's
    /// cue group made, handed to the image child as `LEGAIA_SEAT_CUE_CLUT`.
    pub cue_clut_source: Option<u8>,
    /// Drawn field actors' live model ids ([`retail_object_models`]), handed
    /// to the image child as `LEGAIA_SEAT_OBJECT_MODELS` for the placed
    /// objects a motion stream re-binds.
    pub object_models: Vec<(u16, i16)>,
    /// Drawn field actors' semi-transparency flag bytes
    /// ([`retail_object_draw_flags`]), handed to the image child as
    /// `LEGAIA_SEAT_OBJECT_FLAGS`.
    pub object_flags: Vec<(u16, u8)>,
    /// Drawn field actors' clip words ([`retail_object_clips`]), handed to
    /// the image child as `LEGAIA_SEAT_OBJECT_CLIPS`.
    pub object_clips: Vec<ObjectClipSeed>,
    /// The same clip words as the RAM holds them
    /// ([`retail_object_clips_ram`]): the walk film's seat, which runs on
    /// from the RAM's pass rather than drawing the displayed one.
    pub object_clips_ram: Vec<ObjectClipSeed>,
    /// Drawn field placements' X / Z Euler angles as the displayed frame
    /// drew them ([`retail_object_tilts`]), handed to the image child as
    /// `LEGAIA_SEAT_TILTS`.
    pub object_tilts: Vec<(u16, i16, i16)>,
    /// The field placements' look turns as the displayed frame drew them
    /// ([`retail_looks`]), handed to the image child as `LEGAIA_SEAT_LOOKS`.
    pub looks: Vec<(u16, u8, [i16; 3])>,
    /// Field actors' render scales as the displayed frame drew them
    /// ([`retail_object_scales`]), handed to the image child as
    /// `LEGAIA_SEAT_OBJECT_SCALES`.
    pub object_scales: Vec<(u16, u16)>,
    /// Field actors' headings as the displayed frame drew them
    /// ([`retail_object_headings`]), handed to the image child as
    /// `LEGAIA_SEAT_OBJECT_HEADINGS`.
    pub object_headings: Vec<(u16, u16)>,
    /// Placements a ramp-pool slot tints, both words as the displayed frame
    /// drew them ([`retail_actor_tints`]), handed to the image child as
    /// `LEGAIA_SEAT_TINTS`.
    pub actor_tints: Vec<(u16, u32, u16)>,
    /// Each bind record's collision-exempt bits `+0x10 & 3`
    /// ([`retail_object_exempt_bits`]): the walk film's seat of a door the
    /// state holds open.
    pub object_exempt: Vec<(u16, u32)>,
    /// The player's script-swapped body ([`retail_player_rig`]), handed to
    /// the image child as `LEGAIA_SEAT_PLAYER_RIG`.
    pub player_rig: Option<(i16, bool, u8)>,
    /// The player's clip words ([`retail_player_clip`]), handed to the image
    /// child as `LEGAIA_SEAT_PLAYER_CLIP`.
    pub player_clip: Option<ObjectClipSeed>,
    /// The player's clip words as the RAM holds them
    /// ([`retail_player_clip_ram`]): the walk film's seat.
    pub player_clip_ram: Option<ObjectClipSeed>,
    /// A script-carried player's displayed seat
    /// ([`retail_carried_player_seat`]), handed to the image child as
    /// `LEGAIA_SEAT_CARRIED_PLAYER`.
    pub carried_player: Option<(i16, i16, i16)>,
    /// Field actors' live VDF morph envelopes ([`retail_morphs`]), handed to
    /// the image child as `LEGAIA_SEAT_MORPHS`.
    pub morphs: Vec<MorphSeed>,
    /// The same envelopes as the RAM holds them ([`retail_morphs_ram`]):
    /// the walk film's seat.
    pub morphs_ram: Vec<MorphSeed>,
    /// The `4C D8` morph-weight actors' envelopes ([`retail_morph_weights`]),
    /// handed to the image child as `LEGAIA_SEAT_MORPH_WEIGHTS`.
    pub morph_weights: Vec<legaia_engine_capture::field_seeds::MorphWeightSeed>,
    /// The floor-ladder oscillators' live words ([`retail_floor_bobs`]). The
    /// headless sample writes them as they stand, the image child takes them
    /// back by the display lag.
    pub floor_bobs: Vec<legaia_engine_capture::field_seeds::FloorBobSeed>,
    /// The sixteen rungs of the live floor ladder (scratchpad `0x1F80035C`).
    /// Set by [`RetailObs::seat_view_window`].
    pub floor_ladder: Option<[i16; 16]>,
    /// The windowed static objects as they stand ([`retail_window_actors`]),
    /// handed to the image child as `LEGAIA_SEAT_WINDOW_ACTORS`.
    pub window_actors: Vec<legaia_engine_capture::field_seeds::WindowActorSeed>,
    /// Ambient walkers' live seats ([`retail_walkers`]), handed to the image
    /// child as `LEGAIA_SEAT_WALKERS`.
    pub walkers: Vec<WalkerSeed>,
    /// Every other placement the RAM catches mid-move, at its displayed
    /// seat ([`retail_displayed_movers`], on an overworld
    /// [`retail_overworld_movers`]): the image child's only, ahead of
    /// the scripted seats in `LEGAIA_SEAT_PLACEMENTS`.
    pub displayed_movers: Vec<WalkerSeed>,
    /// Every ambient stream's live state in actor-list order
    /// ([`retail_ambient_streams`]): what a run resuming from the state, so
    /// its `rand()` stream can match retail's, seats after the settle.
    pub ambient_streams: Vec<RetailAmbientStream>,
    /// The placements' actor list ([`retail_actor_list`]), for the same
    /// states.
    pub actor_list: Vec<u16>,
    /// Every placement turning under a budgeted op-`0x38` at the save
    /// ([`retail_held_turns`]): its flat index, the op's two operands and the
    /// kernel's spent frames.
    pub held_turns: Vec<(u16, u8, u8, u16)>,
    /// Every placement mid-way through a compass walk at the save
    /// ([`retail_held_walks`]).
    pub held_walks: Vec<RetailHeldWalk>,
    /// The placement a talk holds engaged and the pre-talk heading the touch
    /// saved on it ([`retail_talk_facing_save`]), which the walk film seats
    /// so the talk's end restores it.
    pub talk_facing_save: Option<(u16, u16)>,
    /// A shop state's engaged merchant: `(flat, record cursor, saved
    /// heading)` ([`retail_engaged_talk`]), the talk parked on the op `0x49`
    /// the shop opened from, which the menu drive seats so the record
    /// resumes past the op when the shop closes.
    pub engaged_talk: Option<(u16, u16, u16)>,
    /// The touch mailbox `DAT_80073F1C` the state holds posted (the posted
    /// actor's `+0x50`), which the walk film seats on that placement's
    /// stream ([`World::seed_ambient_touch_mailbox`]).
    ///
    /// [`World::seed_ambient_touch_mailbox`]: legaia_engine_core::world::World::seed_ambient_touch_mailbox
    pub touch_mailbox: Option<u16>,
    /// The touch hold the state holds ([`retail_touch_hold`]), which the
    /// walk film seats so a press in its tail talks to no one.
    pub touch_hold: u8,
    /// Placements a finished partition-2 beat left on a script-literal tile
    /// ([`scripted_seats`]): set by the corpus run, which holds the scene's
    /// MAN; seated, position only, by the headless seed and by the image
    /// child (`LEGAIA_SEAT_PLACEMENTS`).
    pub scripted_seats: Vec<WalkerSeed>,
    /// Placements a finished beat turned to a compass literal on a seat the
    /// card load reproduces ([`scripted_heading_seats`]): set by the corpus
    /// run, turned by the headless seed and by the image child
    /// (`LEGAIA_SEAT_HEADINGS`) where the engine stands them on retail's seat.
    pub scripted_headings: Vec<WalkerSeed>,
    /// The scenario's `kept_bgm`: the track a door kept sounding into the
    /// scene under its own word, which the seed starts before the card-load
    /// entry with the keep raised (`seed_and_settle`).
    pub kept_bgm: Option<u16>,
    /// The scenario's `entered_under_flags`: system flags the scene's entry
    /// ran under and lowered itself, raised in [`Self::seed_save`] so the
    /// seed's replay of the entry takes retail's arm.
    pub entered_under_flags: Vec<u16>,
    /// The live image-panel widget ([`retail_panel`]), handed to the image
    /// child as `LEGAIA_SEAT_PANEL`; the texels it shows ride the
    /// `LEGAIA_SEAT_VRAM_RECTS` file beside the scroller rects.
    pub panel: Option<legaia_engine_effects::screen_fx::PanelWidget>,
    /// The texels [`Self::panel`] samples, by rect.
    pub panel_rects: Vec<SeededVramRect>,
    /// The scene's live scripted grade ([`retail_scene_grade`]), handed to
    /// the image child as `LEGAIA_SEAT_GRADE`, its clock taken back by the
    /// display lag.
    pub grade: Option<legaia_engine_field::actor_colour_tween::ColourTween>,
    /// The live attached lights ([`retail_attached_lights`]), handed to the
    /// image child as `LEGAIA_SEAT_LIGHTS`, their keyframe clocks taken back
    /// by the display lag.
    pub lights: Vec<legaia_engine_core::world::AttachedLightSeed>,
    /// Whether the state holds a live screen-effect sprite widget
    /// ([`retail_has_sprite_widget`], the ending crawl's lines): the image
    /// child runs those on to the record's RAM wait (`LEGAIA_SEAT_SPRITE_WAIT`).
    pub sprite_widgets: bool,
    /// The live sprite widgets' fields ([`retail_sprite_seats`]).
    pub sprite_seats: Vec<legaia_engine_effects::screen_fx::SpriteSeat>,
    /// The frame's clear colour - the draw environment's `r0 / g0 / b0`
    /// (`0x8007BF5D..5F`) - handed to the image child as `LEGAIA_SEAT_CLEAR`
    /// ([`retail_clear_rgb`]).
    pub clear_rgb: Option<[u8; 3]>,
    /// The overworld curvature table's build offset ([`retail_curve_bias`]),
    /// handed to the image child as `LEGAIA_SEAT_CURVE_BIAS` when the map
    /// display has left one.
    pub curve_bias: Option<i16>,
    /// The dialogue page mark's displayed strip frame ([`retail_page_mark`]),
    /// handed to the image child as `LEGAIA_SEAT_PAGE_MARK`.
    pub page_mark: Option<u8>,
    /// The cursor primitive's displayed timers ([`retail_cursor_timers`]),
    /// handed to a menu or battle state's image child as
    /// `LEGAIA_SEAT_CURSOR_TIMERS`.
    pub cursor_timers: Option<[i32; 4]>,
    /// The cursor primitive's state as the RAM holds it
    /// ([`retail_cursor_words`]).
    pub cursor_words: [legaia_engine_dialog::cursor_sprite::CursorWords; 4],
    /// The play counter on the displayed frame ([`retail_play_counter`]),
    /// handed to a menu or battle state's image child as
    /// `LEGAIA_SEAT_PLAY_CLOCK`.
    pub play_counter: Option<u32>,
    /// The play counter's own word at the save, for a film's seat: it moves
    /// a frame step at the end of each game frame (`FUN_80016B6C`).
    pub play_word: u32,
    /// The play time the records screen prints (`0x800845DC`), which op
    /// `4C EE` copied from the play counter.
    pub records_play_word: u32,
    /// The player's heading `+0x26` (retail space, `0` = -Z), when it still
    /// equals the arrival facing `_DAT_80073EFC` the entry script's `4C 3A`
    /// gave it; `None` once the pad has turned the player.
    pub player_facing: Option<i16>,
    /// The player's heading `+0x26` (retail space), whatever turned it: the
    /// seed stands the player in it, as it seats the position.
    pub player_heading: Option<i16>,
    /// `_DAT_80073EFC`, the arrival facing.
    pub arrival_facing: i16,
    /// Every field-actor-ticked placement's heading ([`retail_actor_facings`]).
    pub actor_facings: Vec<ActorFacing>,
    /// The same placements with every word the NPC census compares.
    pub npc_rows: Vec<super::npc_census::NpcRow>,
    /// The system flags the scene was entered on, where the recording says so
    /// ([`super::npc_census::entry_flags`]): a record running at the save has
    /// raised its own latch by then, and the placements read the bank before it.
    pub entry_flags: Option<Vec<u8>>,
    /// The save-allow word `_DAT_8007B6A8` is raised: the scene is a kingdom
    /// overworld, or a capture probe poked it (the scenario's `ram_poked`
    /// names that). The seed lands the same bit, so the pause menu's Save
    /// row opens as it did in retail.
    pub save_allowed: bool,
    /// The memory-card image the capture ran with (the scenario's
    /// `memory_card`), which a card-screen seed mounts in port 1. Set by the
    /// corpus run, not read from RAM.
    pub memory_card: Option<PathBuf>,
    /// The frame on the state's screen as its capture recorded it
    /// ([`super::displayed_sidecar`]), when the state carries the sidecar:
    /// the image child stands on its words in place of the rewinds from RAM
    /// ([`Self::seat_displayed_sidecar`]). Read from the file beside the
    /// state, not from RAM.
    pub displayed: Option<super::displayed_sidecar::DisplayedFrame>,
    /// The field actors the displayed pass drew, from a sidecar with `actor`
    /// rows ([`Self::seat_displayed_sidecar`]): the placements' and placed
    /// objects' seats, headings and clip words in place of the rewinds from
    /// RAM ([`Self::displayed_walker`], [`Self::displayed_clip`]).
    pub displayed_actors: Vec<super::displayed_sidecar::ActorRow>,
    /// The battle seats' tint words the displayed pass drew with, from a
    /// sidecar with `tint` rows: a blend the RAM's pass holds spent, in place
    /// of `ram_read::displayed_tint_blend`'s reading of the RAM.
    pub displayed_tints: Vec<super::displayed_sidecar::TintRow>,
    /// Where that pass drew each battle seat's body, from a sidecar with
    /// `body` rows, in place of the walk-backs off the RAM's rings.
    pub displayed_bodies: Vec<super::displayed_sidecar::BodyRow>,
}

/// One field actor's heading as a retail state holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActorFacing {
    /// `+0x50`, the record's flat MAN index.
    pub flat: u16,
    /// `+0x26`, the yaw (retail space: `0` = -Z, 12-bit).
    pub facing: i16,
    /// `+0x14` / `+0x18`.
    pub x: i16,
    pub z: i16,
    /// `+0x16`, the footing or a script-held height.
    pub y: i16,
    /// `+0x64`, the live model id (bank-relative ids are not resolved).
    pub model: i16,
    /// `+0x10`.
    pub flags: u32,
    /// The heading is ambient history: the actor runs the ambient motion VM
    /// (`FUN_80038158`, [`retail_ambient_heading`]) on a stream that turns
    /// it, so `+0x26` is where the stream's ramps and `rand()`-picked
    /// wanders stood at the capture instant - time and stream history since
    /// the entry, which no seed replays.
    pub ambient: bool,
    /// The stream's first heading op, for the `LEGAIA_RC_FACING_DUMP`
    /// diagnostic (a wander `0x18` is `rand()` history, a ramp `0x04` time).
    pub ambient_op: Option<u8>,
    /// The flat index a script keeps the actor turned to
    /// (`npc_census::retail_watch`), [`u16::MAX`] for none.
    pub watch: u16,
}

/// The Field HP Display option (`_DAT_800845C4`), which picks the readout's
/// idle.
const FIELD_HP_DISPLAY: u32 = 0x8008_45C4;

/// The readout's idle countdown two passes of `step` before `n`, the lag of
/// the frame on screen, no higher than the idle it starts from. `None` for a
/// finished countdown, which says nothing of when it ended.
///
/// `FUN_801D0D38` takes `DAT_1F800393` off `_DAT_801F348C` a pass and draws
/// on the pass that reaches zero, so a state read one step short of its end
/// shows a frame still two more short of it.
pub(crate) fn displayed_countdown(n: i16, step: i16, option: i32) -> Option<i16> {
    let idle = legaia_engine_field::world_map_panel_actors::hud_idle_frames(option, false);
    (n > 0).then(|| n.saturating_add(2 * step).min(idle.max(n)))
}

impl RetailObs {
    pub(super) fn from_ram(ram: &[u8], frame: Option<Frame>) -> Self {
        let scene = game_anchors::scene_name(ram);
        let game_mode = game_anchors::game_mode(ram);
        let player = game_anchors::player_ptr(ram).map(|p| {
            [
                rd16(ram, p + 0x14),
                rd16(ram, p + 0x16),
                rd16(ram, p + 0x18),
            ]
        });
        let script_height = game_anchors::player_ptr(ram)
            .filter(|&p| game_anchors::u32_at(ram, p + 0x10) & PLAYER_SCRIPT_HEIGHT != 0)
            .map(|p| rd16(ram, p + 0x8E));
        let class = StateClass::classify(game_mode, &scene, player.is_some());
        let menu = (class == StateClass::Menu).then(|| RetailMenu::from_ram(ram, &scene));
        // A pause menu or shop over a field keeps the field's actor pool and
        // fog pool resident and frozen, and the field resumes from them: seat
        // the film from what the state holds, as a field state's is. Without
        // it `menu_door_wind_map03_retail` resumed on an empty fog pool and
        // the engine's own warm-up parts, whose smoke outlived retail's by
        // forty frames. A harness seat; `LEGAIA_RC_NO_MENU_FIELD_SEAT=1`
        // keeps the menu state unseated.
        let menu_field_seat =
            class == StateClass::Menu && std::env::var_os("LEGAIA_RC_NO_MENU_FIELD_SEAT").is_none();
        let camera = CameraObs {
            pitch: rd16(ram, CAM_ROT),
            yaw: rd16(ram, CAM_ROT + 2),
            h: rd16(ram, GTE_H),
            eye: [
                rd32(ram, CAM_EYE),
                rd32(ram, CAM_EYE + 4),
                rd32(ram, CAM_EYE + 8),
            ],
            focus: [rd32(ram, CAM_FOCUS), rd32(ram, CAM_FOCUS + 8)],
        };
        let bgm_id = game_anchors::u16_at(ram, BGM_ID);
        let fog_gate = game_anchors::u32_at(ram, FOG_GATE) != 0;
        let lo = (LIVE_STATE_VA & 0x1F_FFFF) as usize;
        let mut save = ram.get(lo..lo + LIVE_STATE_LEN).and_then(|win| {
            let mut block = win.to_vec();
            block.resize(SC_BLOCK_LEN, 0);
            legaia_save::SaveFile::from_retail_sc_block(
                &block,
                legaia_save::RETAIL_SC_PARTY_RECORDS,
            )
            .ok()
        });
        let battle = (class == StateClass::Battle)
            .then(|| crate::retail_compare_battle::RetailBattle::from_ram(ram));
        // A capture on the results frame or after it holds the party with
        // the fight's rewards already applied; the seed replays the fight,
        // which applies them again.
        if let (Some(save), Some(Ok(b))) = (save.as_mut(), battle.as_ref()) {
            crate::retail_compare_battle::ungrant_results_rewards(save, b, ram);
            crate::retail_compare_battle::ungrant_magic_level_up(save, b);
        }
        let mut obs = Self {
            scene,
            loaded_define: game_anchors::u16_at(ram, LOADED_SCENE_DEFINE),
            pending_scene: None,
            game_mode,
            class,
            player,
            script_height,
            camera,
            bgm_id,
            bgm_sounding: game_anchors::u16_at(ram, BGM_PLAYING) != 0
                && game_anchors::u16_at(ram, BGM_SLOT + 6) != 0,
            fog_gate,
            region_mask: game_anchors::u32_at(ram, REGION_MASK),
            entry_operand: (
                rd32(ram, ENTRY_OPERAND) as i16,
                rd32(ram, ENTRY_OPERAND + 4) as i16,
            ),
            view_window: None,
            return_view_window: None,
            return_region_box: None,
            return_title_row: 0,
            region_box: None,
            score_ram: None,
            menu_lock: false,
            frame_table: None,
            save,
            hud_countdown: matches!(class, StateClass::Field | StateClass::WorldMap)
                .then(|| rd16(ram, HUD_COUNTDOWN)),
            hud_countdown_shown: None,
            hud_cached: matches!(class, StateClass::Field | StateClass::WorldMap)
                .then(|| (rd16(ram, HUD_COUNTDOWN - 4), rd16(ram, HUD_COUNTDOWN - 2))),
            hud_short_idle: matches!(class, StateClass::Field | StateClass::WorldMap)
                .then(|| rd32(ram, 0x8007_B5F4) == 1),
            player_engaged: matches!(class, StateClass::Field | StateClass::WorldMap) && {
                let p = game_anchors::u32_at(ram, game_anchors::PLAYER_PTR_VA);
                p != 0 && game_anchors::u32_at(ram, p + 0x10) & 0x0008_0000 != 0
            },
            camera_block: matches!(class, StateClass::Field | StateClass::WorldMap)
                .then(|| camera_block_bytes(ram))
                .flatten()
                .and_then(|b| {
                    legaia_engine_field::camera_zone::CameraZoneConfig::from_retail_block(&b)
                })
                .filter(|b| camera_block_composed(ram, b)),
            camera_block_after_snap: matches!(class, StateClass::Field | StateClass::WorldMap)
                .then(|| camera_block_bytes(ram))
                .flatten()
                .and_then(|b| {
                    legaia_engine_field::camera_zone::CameraZoneConfig::from_retail_block(&b)
                })
                .filter(|b| !camera_block_composed(ram, b)),
            seat_focus: match (class, player) {
                (StateClass::Field | StateClass::WorldMap | StateClass::Menu, Some([x, _, z]))
                    if camera.focus != [-i32::from(x), -i32::from(z)] =>
                {
                    Some(camera.focus)
                }
                _ => None,
            },
            xa_seek_parked: game_anchors::u32_at(ram, 0x8007_BC20) == 1,
            camera_staging: (matches!(class, StateClass::Field | StateClass::WorldMap)
                && player.is_some())
            .then(|| super::walk_rewind::follow_staging_pose(ram, &camera)),
            seat_eye: (matches!(class, StateClass::Field | StateClass::WorldMap)
                && player.is_some())
            .then_some(camera.eye),
            seat_angles: (matches!(class, StateClass::Field | StateClass::WorldMap)
                && player.is_some())
            .then_some([
                i32::from(camera.pitch),
                i32::from(camera.yaw),
                i32::from(camera.h),
            ]),
            shake_pair: (matches!(class, StateClass::Field) && player.is_some())
                .then(|| shake_pair(ram))
                .flatten(),
            image_seat: None,
            walk: None,
            walk_attr_box: None,
            minigame: (class == StateClass::Minigame).then(|| super::RetailMinigame::from_ram(ram)),
            frame,
            battle,
            menu,
            menu_word: (class == StateClass::Menu)
                .then(|| game_anchors::u8_at(ram, MENU_SUBSCREEN)),
            save_allowed: game_anchors::u32_at(ram, SAVE_ALLOW) != 0,
            memory_card: None,
            scripts: crate::retail_compare_script::RetailScripts::from_ram(ram),
            cell_fx: if matches!(
                class,
                StateClass::Field
                    | StateClass::WorldMap
                    | StateClass::Battle
                    | StateClass::Minigame
            ) {
                retail_cell_fx(ram)
            } else {
                Vec::new()
            },
            fog: if matches!(class, StateClass::Field | StateClass::WorldMap) {
                retail_fog(ram)
            } else {
                Vec::new()
            },
            fog_live: if matches!(class, StateClass::Field | StateClass::WorldMap)
                || menu_field_seat
            {
                retail_fog_live(ram)
            } else {
                Vec::new()
            },
            fog_live_count: game_anchors::u16_at(ram, 0x8007_BCA8),
            fog_in_flight: if matches!(class, StateClass::Field | StateClass::WorldMap)
                || menu_field_seat
            {
                retail_fog_in_flight(ram)
            } else {
                None
            },
            fog_offset: game_anchors::u32_at(ram, 0x8007_BCAC) as i32,
            fog_tint: retail_fog_tint(ram),
            fog_dt: None,
            encounter_step_counter: game_anchors::u32_at(ram, 0x8007_B5FC) as i32,
            vsync_phase: game_anchors::u32_at(ram, 0x8007_A894)
                .wrapping_sub(game_anchors::u32_at(ram, 0x8007_97D4)),
            frame_owed: false,
            departure_countdown: (game_anchors::u8_at(ram, 0x8007_B648) == 0x80)
                .then(|| game_anchors::u32_at(ram, 0x8007_BA28) as i32)
                .filter(|c| (-0x20..=0x46).contains(c)),
            pad_buffer: !game_anchors::u16_at(ram, 0x8008_40FA),
            xa_drive_left: match game_anchors::u32_at(ram, 0x8007_BC20) {
                0 => Some(0),
                2 => {
                    let cur = game_anchors::u32_at(ram, 0x8007_BC88) as i32;
                    let end = game_anchors::u32_at(ram, 0x8007_BC8C) as i32;
                    let span = ((end - cur).max(0) * 2 / 5).min(0x7000) as u16;
                    // The part of the read's tail that grows with it.
                    use legaia_engine_battle_loop::frame_clock::xa_read_tail_vsyncs as tail;
                    Some(span + (tail(span) - tail(0)) + 1)
                }
                _ => None,
            },
            bgm_swap_in_flight: game_anchors::u16_at(ram, 0x8007_BAB8)
                != game_anchors::u16_at(ram, 0x8007_BA9C),
            cd_read_sectors_left: (game_anchors::u32_at(ram, 0x8007_BCA0) != 0)
                .then(|| game_anchors::u32_at(ram, 0x8007_BC80).min(0x1_0000)),
            cd_read_sectors: game_anchors::u32_at(ram, 0x8007_BC94).min(0x1_0000),
            cd_read_timeout: game_anchors::u32_at(ram, 0x8007_BC70),
            talk_controller: matches!(class, StateClass::Field)
                .then(|| {
                    crate::retail_compare_script::actor_nodes(ram)
                        .into_iter()
                        .find(|&n| game_anchors::u32_at(ram, n + 0x0C) == TALK_CONTROLLER_HANDLER)
                })
                .flatten()
                .and_then(|n| {
                    let mut ids = [0u8; 3];
                    for (i, id) in ids.iter_mut().enumerate() {
                        let a = game_anchors::u32_at(ram, n + 0x80 + 4 * i as u32);
                        if !(0x8000_0000..0x8020_0000).contains(&a) {
                            return None;
                        }
                        *id = u8::try_from(game_anchors::u16_at(ram, a + 0x50)).ok()?;
                    }
                    let man = game_anchors::u32_at(ram, 0x8007_B898);
                    let pair = i32::from(game_anchors::u16_at(ram, man + 0x22) as i16)
                        + i32::from(game_anchors::u16_at(ram, man + 0x24) as i16);
                    let record = i32::from(game_anchors::u16_at(ram, n + 0x72) as i16) + pair;
                    Some((
                        ids,
                        game_anchors::u16_at(ram, n + 0x50),
                        game_anchors::u16_at(ram, n + 0x54) as i16,
                        game_anchors::u16_at(ram, n + 0x9E),
                        u8::try_from(record).ok()?,
                    ))
                }),
            battle_prestage: matches!(class, StateClass::Field | StateClass::WorldMap).then(|| {
                [
                    game_anchors::u32_at(ram, 0x8007_BA98).min(2) as u8,
                    game_anchors::u8_at(ram, 0x8007_B648),
                    game_anchors::u32_at(ram, 0x8007_B858).min(2) as u8,
                    game_anchors::u8_at(ram, 0x8007_BD94),
                    game_anchors::u32_at(ram, 0x8007_BD80).min(5) as u8,
                ]
            }),
            xa_seek_stage: (matches!(class, StateClass::Field)
                && game_anchors::u8_at(ram, 0x8007_B648) == 0x80)
                .then(|| game_anchors::u32_at(ram, 0x8007_B9C8).min(4) as u8),
            departure_state: crate::retail_compare_script::actor_nodes(ram)
                .into_iter()
                .filter(|&n| game_anchors::u32_at(ram, n + 0x0C) == 0x8002_1934)
                .map(|n| game_anchors::u16_at(ram, n + 0x1A))
                .max(),
            frame_history: crate::retail_compare_battle::frame_cost_ring(ram)
                .map(|(e, c)| (e.map(|v| v.min(0x7FFF) as i16), usize::from(c))),
            step_bytes: None,
            field_move_run: game_anchors::u32_at(ram, 0x8008_46CC) & 1 != 0,
            sprite_arms: if matches!(class, StateClass::Field | StateClass::WorldMap) {
                retail_sprite_arms(ram, crate::retail_compare_battle::display_lag_vsyncs(ram))
            } else {
                Vec::new()
            },
            mesh_parts: if class == StateClass::Field {
                retail_mesh_parts(ram, crate::retail_compare_battle::display_lag_vsyncs(ram))
            } else {
                Vec::new()
            },
            live_balloon: (class == StateClass::Field)
                .then(|| super::seeds::retail_live_balloon(ram))
                .flatten(),
            balloon: (class == StateClass::Field)
                .then(|| retail_balloon(ram))
                .flatten(),
            incense_notice: class == StateClass::Field
                && game_anchors::u32_at(ram, ARMED_RECORD) == INCENSE_NOTICE_RECORD,
            turning_parts: if matches!(class, StateClass::Field | StateClass::WorldMap) {
                retail_turning_parts(ram, crate::retail_compare_battle::display_lag_vsyncs(ram))
            } else if game_mode == GAME_MODE_MAP_DISPLAY {
                super::seeds::retail_map_pointer(
                    ram,
                    crate::retail_compare_battle::display_lag_vsyncs(ram),
                )
            } else {
                Vec::new()
            },
            part_vm: if matches!(class, StateClass::Field | StateClass::WorldMap) || menu_field_seat
            {
                retail_part_vm(ram)
            } else {
                Vec::new()
            },
            options: ram
                .get(0x8_4140..)
                .and_then(legaia_save::card::read_retail_options),
            script_yield_latch: ram.get(0x7_3F02).is_some_and(|b| *b != 0),
            whole_parts: if matches!(class, StateClass::Field | StateClass::WorldMap)
                || menu_field_seat
            {
                super::seeds::retail_whole_parts(ram)
            } else {
                Vec::new()
            },
            part_keyframes: if matches!(class, StateClass::Field | StateClass::WorldMap) {
                super::seeds::retail_part_keyframes(ram)
            } else {
                Vec::new()
            },
            clut_walk: Default::default(),
            return_part_vm: Vec::new(),
            return_whole_parts: Vec::new(),
            return_part_keyframes: Vec::new(),
            return_streams: Vec::new(),
            return_field: RetailStashedField::default(),
            emitters: if matches!(class, StateClass::Field | StateClass::WorldMap) {
                retail_emitters(ram)
            } else {
                Vec::new()
            },
            scroll_rects: Vec::new(),
            entry_vram: Vec::new(),
            scroll_rects_now: Vec::new(),
            cell_sources: if class == StateClass::Battle {
                Vec::new()
            } else {
                retail_cell_sources(ram)
            },
            cue_clut_source: None,
            panel: None,
            panel_rects: Vec::new(),
            sprite_widgets: false,
            sprite_seats: Vec::new(),
            grade: matches!(class, StateClass::Field)
                .then(|| retail_scene_grade(ram))
                .flatten(),
            lights: if matches!(class, StateClass::Field) {
                retail_attached_lights(ram)
            } else {
                Vec::new()
            },
            scripted_seats: Vec::new(),
            scripted_headings: Vec::new(),
            kept_bgm: None,
            entered_under_flags: Vec::new(),
            movie: (class == StateClass::Cutscene)
                .then(|| super::movie_run::RetailMovie::from_ram(ram)),
            walkers: if matches!(class, StateClass::Field) {
                retail_walkers(ram)
            } else {
                Vec::new()
            },
            displayed_movers: match class {
                StateClass::Field => retail_displayed_movers(ram),
                StateClass::WorldMap => retail_overworld_movers(ram),
                _ => Vec::new(),
            },
            // A shop or inn screen (`Menu`, mode `0x17`) stands over a field
            // frame it freezes, not one it tears down: the wanderers hold
            // their seats and streams under it and walk on from them when it
            // closes. The read keeps only the field driver's nodes
            // (`FUN_8003BC08`), so a title or save screen yields none.
            ambient_streams: if matches!(
                class,
                StateClass::Field | StateClass::WorldMap | StateClass::Menu
            ) {
                retail_ambient_streams(ram)
            } else {
                Vec::new()
            },
            actor_list: if matches!(class, StateClass::Field | StateClass::WorldMap) {
                retail_actor_list(ram)
            } else {
                Vec::new()
            },
            held_turns: if matches!(class, StateClass::Field | StateClass::WorldMap) {
                retail_held_turns(ram)
            } else {
                Vec::new()
            },
            held_walks: if matches!(class, StateClass::Field | StateClass::WorldMap) {
                retail_held_walks(ram)
            } else {
                Vec::new()
            },
            talk_facing_save: if matches!(class, StateClass::Field | StateClass::WorldMap) {
                retail_talk_facing_save(ram)
            } else {
                None
            },
            engaged_talk: if matches!(class, StateClass::Menu) {
                retail_engaged_talk(ram)
            } else {
                None
            },
            touch_mailbox: if matches!(class, StateClass::Field | StateClass::WorldMap) {
                match game_anchors::u32_at(ram, 0x8007_3F1C) {
                    0xFF => None,
                    id => u16::try_from(id).ok(),
                }
            } else {
                None
            },
            touch_hold: if matches!(class, StateClass::Field | StateClass::WorldMap) {
                retail_touch_hold(ram)
            } else {
                0
            },
            morphs: if matches!(class, StateClass::Field | StateClass::WorldMap) {
                retail_morphs(ram)
            } else {
                Vec::new()
            },
            morphs_ram: if matches!(class, StateClass::Field | StateClass::WorldMap) {
                retail_morphs_ram(ram)
            } else {
                Vec::new()
            },
            morph_weights: if matches!(class, StateClass::Field | StateClass::WorldMap) {
                retail_morph_weights(ram)
            } else {
                Vec::new()
            },
            floor_bobs: if matches!(class, StateClass::Field | StateClass::WorldMap) {
                retail_floor_bobs(ram)
            } else {
                Vec::new()
            },
            floor_ladder: None,
            window_actors: if class == StateClass::Field {
                retail_window_actors(ram)
            } else {
                Vec::new()
            },
            object_models: if matches!(class, StateClass::Field | StateClass::WorldMap) {
                retail_object_models(ram)
            } else {
                Vec::new()
            },
            object_flags: if matches!(class, StateClass::Field | StateClass::WorldMap) {
                retail_object_draw_flags(ram)
            } else {
                Vec::new()
            },
            player_rig: (class == StateClass::Field)
                .then(|| retail_player_rig(ram))
                .flatten(),
            player_clip: if matches!(class, StateClass::Field | StateClass::WorldMap) {
                retail_player_clip(ram)
            } else {
                None
            },
            player_clip_ram: if matches!(class, StateClass::Field | StateClass::WorldMap) {
                retail_player_clip_ram(ram)
            } else {
                None
            },
            carried_player: if matches!(class, StateClass::Field | StateClass::WorldMap) {
                retail_carried_player_seat(ram)
            } else {
                None
            },
            object_clips: match class {
                StateClass::Field => retail_object_clips(ram),
                // On an overworld the bodies a stream carries, seated with
                // the rest of what their time since the entry left them.
                StateClass::WorldMap => {
                    let movers = retail_overworld_movers(ram);
                    let mut clips = retail_object_clips(ram);
                    clips.retain(|c| movers.iter().any(|m| m.flat == c.record));
                    clips
                }
                _ => Vec::new(),
            },
            looks: if matches!(class, StateClass::Field) {
                retail_looks(ram)
            } else {
                Vec::new()
            },
            object_tilts: if matches!(class, StateClass::Field) {
                retail_object_tilts(ram)
            } else {
                Vec::new()
            },
            object_headings: if matches!(class, StateClass::Field) {
                retail_object_headings(ram)
            } else {
                Vec::new()
            },
            object_scales: if matches!(class, StateClass::Field) {
                retail_object_scales(ram)
            } else {
                Vec::new()
            },
            actor_tints: if matches!(class, StateClass::Field) {
                retail_actor_tints(ram)
            } else {
                Vec::new()
            },
            // A kingdom map's placements tick through the same driver
            // (`FUN_8003BC08`), so their clips seat the same way (`map01`'s
            // parked flats `15..=17` hold cursor `132` in the state).
            object_clips_ram: if matches!(class, StateClass::Field | StateClass::WorldMap) {
                retail_object_clips_ram(ram)
            } else {
                Vec::new()
            },
            records_ahead_of_emitter: records_ahead_of_emitter(ram),
            widget_behind_records: widget_behind_records(ram),
            placement_link_order: actor_list(ram, 0x8007_C354)
                .into_iter()
                .filter(|n| n.0 == 0x8003_BC08)
                .map(|n| n.1)
                .collect(),
            credits_latch: ram.get(0x7_B9B8..0x7_B9BC).is_some_and(|w| w != [0; 4]),
            field_bgm_open: ram.get(0x7_0534..0x7_0536).is_some_and(|w| w != [0; 2]),
            object_exempt: if matches!(class, StateClass::Field | StateClass::WorldMap) {
                retail_object_exempt_bits(ram)
            } else {
                Vec::new()
            },
            clear_rgb: matches!(class, StateClass::Field).then(|| retail_clear_rgb(ram)),
            curve_bias: matches!(class, StateClass::WorldMap)
                .then(|| retail_curve_bias(ram))
                .flatten(),
            // The Incense notice's painter draws the pager's mark from the
            // same primitive state, with no page waiting.
            page_mark: matches!(class, StateClass::Field | StateClass::WorldMap)
                .then(|| {
                    retail_page_mark(ram).or_else(|| {
                        (class == StateClass::Field
                            && game_anchors::u32_at(ram, ARMED_RECORD) == INCENSE_NOTICE_RECORD)
                            .then(|| retail_mark_strip_frame(ram))
                            .flatten()
                    })
                })
                .flatten(),
            // The battle item / magic window's hand rides the same timers.
            // So does the name entry's hand, on a field state.
            cursor_timers: matches!(
                class,
                StateClass::Menu | StateClass::Battle | StateClass::Field
            )
            .then(|| retail_cursor_timers(ram)),
            cursor_words: retail_cursor_words(ram),
            play_counter: matches!(class, StateClass::Menu | StateClass::Battle)
                .then(|| retail_play_counter(ram)),
            play_word: game_anchors::u32_at(ram, 0x8008_4570),
            records_play_word: game_anchors::u32_at(ram, 0x8008_45DC),
            // Only while the player still faces the way the entry stood it:
            // after a pad turn the heading is walk history the seat does
            // not replay.
            player_facing: game_anchors::player_ptr(ram)
                .map(|p| rd16(ram, p + 0x26))
                .filter(|&h| h == rd16(ram, ARRIVAL_FACING)),
            player_heading: game_anchors::player_ptr(ram).map(|p| rd16(ram, p + 0x26)),
            arrival_facing: rd16(ram, ARRIVAL_FACING),
            actor_facings: if matches!(class, StateClass::Field) {
                retail_actor_facings(ram)
            } else {
                Vec::new()
            },
            entry_flags: None,
            npc_rows: if matches!(class, StateClass::Field) {
                retail_npc_rows(ram)
            } else {
                Vec::new()
            },
            slot_table: {
                let lo = (SLOT_TABLE_VA & 0x1F_FFFF) as usize;
                ram.get(lo..lo + 0x200)
                    .map(|b| std::array::from_fn(|i| i16::from_le_bytes([b[i * 2], b[i * 2 + 1]])))
            },
            rand_seed: matches!(
                class,
                StateClass::Field | StateClass::WorldMap | StateClass::Minigame
            )
            .then(|| rd32(ram, legaia_engine_system::rand::BIOS_RAND_SEED_ADDR) as u32),
            menu_rand_seed: (class == StateClass::Menu)
                .then(|| rd32(ram, legaia_engine_system::rand::BIOS_RAND_SEED_ADDR) as u32),
            side_band: matches!(class, StateClass::Field | StateClass::WorldMap)
                .then(|| (rd32(ram, SIDE_BAND_REQUESTED), rd32(ram, SIDE_BAND_ACKED)))
                .filter(|&(req, ack)| req == ack && req >= 0)
                .and_then(|(req, _)| i16::try_from(req).ok()),
            side_band_in_flight: matches!(class, StateClass::Field | StateClass::WorldMap)
                .then(|| (rd32(ram, SIDE_BAND_REQUESTED), rd32(ram, SIDE_BAND_ACKED)))
                .filter(|&(req, ack)| req != ack && req >= 0 && ack >= 0),
            timed_release: matches!(class, StateClass::Field | StateClass::WorldMap).then(|| {
                (
                    rd32(ram, TIMED_RELEASE_ARMED) != 0,
                    rd32(ram, TIMED_RELEASE_DEADLINE),
                    rd32(ram, TIMED_RELEASE_ELAPSED),
                    field_bgm_playing(ram),
                )
            }),
            displayed: None,
            displayed_actors: Vec::new(),
            displayed_tints: Vec::new(),
            displayed_bodies: Vec::new(),
        };
        // A walking capture's frame is two passes old ([`super::walk_rewind`]);
        // a focus off the player is a poked or script-carried seat, which
        // the follow ease never ran for.
        if matches!(class, StateClass::Field | StateClass::WorldMap) && obs.seat_focus.is_none() {
            obs.walk = super::walk_rewind::walk_history(ram, &obs.camera);
        }
        obs
    }
}

/// The side-band request / acknowledge pair (`_DAT_8007BABC` /
/// `_DAT_8007BAA0`).
const SIDE_BAND_REQUESTED: u32 = 0x8007_BABC;
const SIDE_BAND_ACKED: u32 = 0x8007_BAA0;

/// Stand the engine's side-band request on the state's, at the resume of the
/// gate's record: the cues the record keys read their rows' programs out of
/// that bank, and under the card load's request they key nothing. A record
/// that requests again on its way to the gate replaces it, as retail's did.
/// Harness seat: the request law is op `0x36` sub `1`'s.
pub(crate) fn seat_side_band(world: &mut legaia_engine_core::world::World, retail: &RetailObs) {
    if let Some(request) = retail.side_band {
        world.seat_side_band_request(request);
    }
    if let Some((requested, acked)) = retail.side_band_in_flight {
        world.seat_side_band_in_flight(requested, acked);
    }
}

/// `FUN_800267A8`'s cells: `gp+0x808` armed, `gp+0x814` deadline,
/// `gp+0x81C` elapsed (`gp = 0x8007B318`).
const TIMED_RELEASE_ARMED: u32 = 0x8007_BB20;
const TIMED_RELEASE_DEADLINE: u32 = 0x8007_BB2C;
const TIMED_RELEASE_ELAPSED: u32 = 0x8007_BB34;

/// Stand the engine's timed release where the state's is, at the instant
/// the script gate meets the capture's PC: the seed replays the record from
/// an earlier op, and a sub-op `5` it re-arms has run the engine's vsyncs
/// since, not retail's. A release retail has already spent fires now (its
/// stop reaches the hosts as the expiry's sub-op `2`); one still counting
/// takes retail's elapsed count. Harness seat: the release law is
/// `World::tick`'s.
pub(crate) fn seat_timed_release(world: &mut legaia_engine_core::world::World, retail: &RetailObs) {
    let Some((armed, deadline, elapsed, playing)) = retail.timed_release else {
        return;
    };
    world.seat_sound_release(armed, deadline, elapsed, !playing);
}

/// Whether the field-BGM source `0x8007052C` is open on a playing libsnd
/// sequence: `+0x8` open, `+0xA` the sequence, whose record
/// (`*(0x801CD2C0 + seq * 4)`) holds the play bit `0x1` at `+0x98`.
fn field_bgm_playing(ram: &[u8]) -> bool {
    const SOURCE: u32 = 0x8007_052C;
    if game_anchors::u16_at(ram, SOURCE + 8) == 0 {
        return false;
    }
    let seq = u32::from(game_anchors::u16_at(ram, SOURCE + 0xA)) % 32;
    let rec = game_anchors::u32_at(ram, 0x801C_D2C0 + seq * 4);
    (0x8000_0000..0x8020_0000).contains(&rec) && game_anchors::u32_at(ram, rec + 0x98) & 1 != 0
}

/// The field VM's script-counter slot table
/// (`legaia_engine_core::world::FieldVmState::slot_table`).
pub(super) const SLOT_TABLE_VA: u32 = 0x801C_6460;

/// Re-assert the capture's script timers before a seeding tick.
///
/// The slot table is RAM outside the save window, so the card-load seed
/// cannot restore it, and the settle window is a warm-up, not elapsed game
/// time: a timer left to run would fire inside the window an arm retail is
/// still counting towards (a door-fade handshake 36 frames into its 46, a
/// spawn delay 24 into its 50) and score that as an engine miss. Holding the
/// captured counts keeps every timer where retail's was.
/// Re-assert the capture's `rand()` stream position before a seeding tick,
/// for the same reason as [`hold_slot_table`]: a field script that rolls
/// every frame (`map03`'s cart clock, `4E 00 41 01 ..` once its counter
/// holds `240`) would otherwise roll the warm-up's ticks as game time. Held,
/// each tick draws the value retail's next draw would.
/// Stand every ambient stream where the capture holds it and put the world
/// `rand()` stream on the capture's seed: after this a tick draws what
/// retail's next tick draws. The ambient-stream analogue of
/// [`hold_rand_seed`], for a run that lets the stream run on past the seat
/// (the walk film and its test).
/// Spawn the positional sound emitters retail holds that the seed's history
/// never spawned ([`legaia_engine_core::world::World::seat_missing_emitters`]):
/// a scene beat before the save installed them, which a card load does not
/// replay. Run for an audio seed, which hears the emitter, and for a film,
/// whose stagers' pool guard counts its slot. Returns the records seated, for
/// [`legaia_engine_core::world::World::retire_seated_emitter_duplicates`].
pub fn seat_missing_emitters(session: &mut NativeSession, retail: &RetailObs) -> Vec<usize> {
    session.host.world.seat_missing_emitters(&retail.emitters)
}

/// The field talk controller's handler (`FUN_801D27E0`, the leader swap).
pub const TALK_CONTROLLER_HANDLER: u32 = 0x801D_27E0;

/// Stand the records the state's scene load spawned ahead of the ambient
/// emitter, as the state's list holds them ([`records_ahead_of_emitter`]),
/// and the placements in the state's own link order.
/// A harness seat: the seed installs them after the load.
pub fn seat_emitter_order(session: &mut NativeSession, retail: &RetailObs) {
    let world = &mut session.host.world;
    if retail.widget_behind_records {
        world.field_vm.widget_linked_tick = Some(u64::MAX);
    }
    let Some(man) = world.field_vm.channels_man.clone() else {
        return;
    };
    let Ok(file) = legaia_scene_formats::man_section::parse(&man) else {
        return;
    };
    let [n0, n1, _] = file.header.partition_counts.map(|n| n.max(0) as usize);
    let order: Vec<usize> = retail
        .placement_link_order
        .iter()
        .filter_map(|&f| usize::from(f).checked_sub(n0))
        .filter(|&i| i < n1)
        .collect();
    world.seat_placement_link_order(&order);
    for &flat in &retail.records_ahead_of_emitter {
        let Some((start, _, len)) = usize::from(flat).checked_sub(n0 + n1).and_then(|i| {
            legaia_scene_formats::field_disasm::partition_record_span(&file, &man, 2, i)
        }) else {
            continue;
        };
        let body = &man[start..start + len];
        for tl in world
            .cutscene
            .timeline
            .iter_mut()
            .chain(&mut world.field_vm.helper_contexts)
            .filter(|tl| tl.bytecode.as_slice() == body)
        {
            tl.ahead_of_emitter = true;
        }
    }
}

/// The record contexts (tick word `FUN_8003BC08`) list `0` holds ahead of
/// the ambient emitter (`FUN_801D6058`), by the flat index at `+0x50`: the
/// ones the scene's load spawned. Empty without an emitter on the list.
fn records_ahead_of_emitter(ram: &[u8]) -> Vec<u16> {
    let mut ahead = Vec::new();
    for (tick, flat) in actor_list_0(ram) {
        match tick {
            0x801D_6058 => return ahead,
            0x8003_BC08 => ahead.push(flat),
            _ => {}
        }
    }
    Vec::new()
}

/// Whether list `0` holds one of the four screen-effect widgets (mask,
/// sprite, panel, letterbox) behind a record context.
fn widget_behind_records(ram: &[u8]) -> bool {
    use legaia_engine_field::actor_handler as h;
    let widgets = [
        h::VA_SCREEN_SPRITE,
        h::VA_SCREEN_MASK,
        h::VA_SCREEN_PANEL,
        h::VA_SCREEN_LETTERBOX,
    ];
    actor_list_0(ram)
        .into_iter()
        .skip_while(|n| n.0 != 0x8003_BC08)
        .any(|n| widgets.contains(&n.0))
}

/// The nodes of actor list `0` (`_DAT_8007C34C`), as [`actor_list`].
fn actor_list_0(ram: &[u8]) -> Vec<(u32, u16)> {
    actor_list(ram, 0x8007_C34C)
}

/// The nodes of the actor list headed at `head`, in walk order: each one's
/// tick word (`+0x0C`) and flat index (`+0x50`).
fn actor_list(ram: &[u8], head: u32) -> Vec<(u32, u16)> {
    let word = |va: u32| {
        let at = (va & 0x1F_FFFF) as usize;
        ram.get(at..at + 4)
            .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let (mut node, mut nodes) = (word(head), Vec::new());
    while node >> 24 == 0x80 && nodes.len() < 512 {
        nodes.push((word(node + 0x0C), word(node + 0x50) as u16));
        node = word(node);
    }
    nodes
}

/// Seat the field talk controller a save holds alive
/// ([`RetailObs::talk_controller`]): the seed's replay starts after the
/// op-`0x43` sub-`2` arm that spawned it, so without it the swap a script
/// asks for later never runs (`nilboa`'s Delilas intro: the state holds the
/// controller over flats `48`, `49`, `50` with flag base `0x451`, and its
/// swap from Gala to Vahn on vsync `319` re-points the battle pre-stage).
/// A harness seat; `LEGAIA_RC_NO_TALK_SEAT=1` keeps the seed's.
pub fn seat_talk_controller(session: &mut NativeSession, retail: &RetailObs) {
    if std::env::var_os("LEGAIA_RC_NO_TALK_SEAT").is_some() {
        return;
    }
    if let Some((ids, flag_base, phase, counter, record)) = retail.talk_controller {
        session
            .host
            .world
            .seat_three_actor_talk(ids, flag_base, phase, counter, record);
    }
}

/// The CD driver's read timeout at its start (`li v0,0xF0` at `0x8003DC54`).
pub const CD_READ_TIMEOUT_START: u32 = 0xF0;

/// The issue's own timeout (`li v0,0xB4` at `0x8003F1C4`), which the read
/// command's start overwrites with [`CD_READ_TIMEOUT_START`] within the
/// vsync: a value at or under it does not count the read's vsyncs.
pub const CD_READ_TIMEOUT_ISSUE: u32 = 0xB4;

/// Vsyncs the battle pre-stage's read in flight at a save still holds its
/// poll, as the engine's drive counts them ([`legaia_engine_core::world::World::seat_battle_prestage`]):
/// the read's whole time ([`legaia_engine_core::world::prestage_read_vsyncs`]
/// of the sectors it asked for) less the vsyncs its timeout has run, plus
/// the save's own vsync, which the film's tick `0` spends. `noaru`'s save
/// stands `3` vsyncs into a `9`-sector section (timeout `237`), the loader's
/// poll finds it done on row `13`; `conc2`'s `12` into a `PLAYER` head
/// (`228`), done on row `8`. With no timeout to read, the sectors still to
/// arrive and the pause, plus two.
pub fn prestage_read_left_at_save(retail: &RetailObs) -> u32 {
    let Some(s) = retail.cd_read_sectors_left else {
        return 0;
    };
    let t = retail.cd_read_timeout;
    if s > 0 && t > CD_READ_TIMEOUT_ISSUE && t <= CD_READ_TIMEOUT_START {
        let total = retail.cd_read_sectors.clamp(1, u32::from(u16::MAX)) as u16;
        let whole = u32::from(legaia_engine_core::world::prestage_read_vsyncs(total));
        return (whole + 1).saturating_sub(CD_READ_TIMEOUT_START - t).max(1);
    }
    legaia_engine_field::scene_transition_actor::chunk_read_left_vsyncs(s) + 2
}

/// Seat the battle pre-stage on the state's words, with the read in flight
/// its own when the machine stands on a poll of it (stage `1`, or loader
/// state `2`, `7` or `9`) or a seek-ahead's stage `1` does: the starter's
/// stage `0` parks the loader over a read it leaves running, and waits it
/// out (`garmel_zeto_defeat_pre_line`, five vsyncs into a six-sector
/// section): [`prestage_read_left_at_save`]. A harness seat;
/// `LEGAIA_RC_NO_PRESTAGE_SEAT=1` keeps the seed's, which its replayed field
/// entry armed.
pub fn seat_battle_prestage(session: &mut NativeSession, retail: &RetailObs) {
    if std::env::var_os("LEGAIA_RC_NO_PRESTAGE_SEAT").is_some() {
        return;
    }
    let Some([stage, loader, settle, member, section]) = retail.battle_prestage else {
        return;
    };
    let parked_over = retail.xa_seek_stage == Some(1);
    let polling = stage == 1 || (stage == 2 && matches!(loader, 2 | 7 | 9)) || parked_over;
    let read_left = if polling {
        prestage_read_left_at_save(retail).min(0xFFFF) as u16
    } else {
        0
    };
    session
        .host
        .world
        .seat_battle_prestage(stage, loader, settle, member, section, read_left);
    let sectors = retail.cd_read_sectors.min(0xFFFF) as u16;
    session.host.world.seat_battle_prestage_sectors(sectors);
}

pub fn seat_ambient_streams(session: &mut NativeSession, retail: &RetailObs) {
    let world = &mut session.host.world;
    let order: Vec<u16> = retail.ambient_streams.iter().map(|s| s.seat.flat).collect();
    world.seed_ambient_order(&order);
    if !retail.actor_list.is_empty() {
        world.seed_actor_list(&retail.actor_list);
    }
    for s in &retail.ambient_streams {
        world.seed_ambient_walker(s.seat.flat, s.x, s.z, s.heading);
        world.seed_ambient_stream(&s.seat);
    }
    // A turn the state holds in flight, as far along as retail's: the seed's
    // own run armed and landed it long before (`doman` flat 21's prologue
    // `38 80 3C`, whose stream defers to it for the film's first twenty
    // vsyncs). A harness seat; `LEGAIA_RC_NO_TURN_SEAT=1` keeps the seed's.
    if std::env::var_os("LEGAIA_RC_NO_TURN_SEAT").is_none() {
        for &(flat, op0, op1, spent) in &retail.held_turns {
            world.seed_npc_turn(flat, op0, op1, spent);
        }
    }
    // A walk in flight on both sides stands where retail's does. A harness
    // seat; `LEGAIA_RC_NO_WALK_LEG_SEAT=1` keeps the seed's.
    if std::env::var_os("LEGAIA_RC_NO_WALK_LEG_SEAT").is_none() {
        for w in &retail.held_walks {
            world.seat_npc_walk_leg(w.flat, w.body, w.spent, w.pos);
        }
    }
    if let Some((flat, heading)) = retail.talk_facing_save {
        world.seed_talk_facing_save(flat, heading);
    }
    // The touch mailbox a post before the state left pending. A harness
    // seat; `LEGAIA_RC_NO_MAILBOX_SEAT=1` keeps the seed's empty slot.
    if let Some(flat) = retail.touch_mailbox
        && std::env::var_os("LEGAIA_RC_NO_MAILBOX_SEAT").is_none()
    {
        world.seed_ambient_touch_mailbox(flat);
    }
    // The touch hold a talk's last page left, as far drained as retail's.
    // A harness seat; `LEGAIA_RC_NO_TOUCH_HOLD_SEAT=1` keeps the seed's.
    if std::env::var_os("LEGAIA_RC_NO_TOUCH_HOLD_SEAT").is_none() {
        world.dialog.touch_hold = retail.touch_hold;
    }
    if let Some(seed) = retail.rand_seed.or(retail.menu_rand_seed) {
        world.rng_state = seed;
    }
}

pub(crate) fn hold_rand_seed(session: &mut NativeSession, retail: &RetailObs) {
    if let Some(seed) = retail.rand_seed {
        session.host.world.rng_state = seed;
    }
}

pub(crate) fn hold_slot_table(session: &mut NativeSession, retail: &RetailObs) {
    if let Some(slots) = retail.slot_table {
        session.host.world.field_vm.slot_table = slots;
    }
}

impl RetailObs {
    /// The save the seed lands: the lifted save with the gate record's own
    /// run latches cleared ([`legaia_engine_capture::script_gate::run_latches`]).
    ///
    /// Retail's record set those flags after the scene entry ran, so the
    /// entry never saw them; a card load runs the entry over the whole save
    /// and an entry that tests one takes the arm retail did not.
    /// `minigame_dance_pcsx` is caught on `koin3` `P2[6]` two ops past
    /// `55 9C`, the flag the entry (`P1[0]` `+0x178`) reads as "back from
    /// the dance floor": seeded with it up, the entry cleared it and spawned
    /// the judging record `P2[9]` over the frame. The comparand is
    /// [`Self::save`] unchanged.
    ///
    /// The seed raises them again at the settle tick
    /// ([`Self::seed_latches`]), once the entry has run: retail's state holds
    /// them, and a record the seed never reaches would otherwise leave the
    /// flags channel short. Raised straight after the landing, an entry still
    /// running read them anyway - the slot-machine floor's entry restarted
    /// its track on one.
    pub fn seed_save(&self) -> Option<legaia_save::SaveFile> {
        let mut save = self.save.clone()?;
        clear_system_flags(&mut save, &self.seed_latches());
        for &f in &self.entered_under_flags {
            set_system_flag(&mut save, f, true);
        }
        Some(save)
    }

    /// Read the field scrollers' captured rects ([`retail_scroll_rects`]).
    ///
    /// A battle state takes its live scrollers alone: a battle effect's
    /// mode-4 part rolls its rect on the same part tick, and its rotation
    /// count is time since the effect was seated - for the Mystic Shield's
    /// page scroller (`0x80078720`), an earlier turn the replay never runs.
    pub(super) fn seat_scroll_rects(&mut self, ram: &[u8], vram: Option<&[u8]>) {
        if let Some(v) = vram
            && matches!(self.class, StateClass::Field | StateClass::WorldMap)
        {
            self.clut_walk = super::seeds::retail_clut_walk(ram, v);
            self.entry_vram = v.to_vec();
        }
        // The field the battle returns to keeps its ambient parts parked in
        // VRAM ([`retail_stashed_part_vm`]), and so does the hall a settled
        // contest hands back to.
        if let Some(v) = vram
            && (self.class == StateClass::Battle
                || self.minigame.as_ref().is_some_and(|m| m.dome_end.is_some()))
        {
            self.return_part_vm = retail_stashed_part_vm(ram, v);
            (self.return_whole_parts, self.return_part_keyframes) =
                super::seeds::retail_stashed_whole_parts(ram, v);
            self.return_streams = retail_stashed_streams(ram, v);
            self.return_field = retail_stashed_field(ram, v);
        }
        if self.class == StateClass::Battle {
            self.return_title_row = game_anchors::u8_at(ram, super::seeds::TITLE_ROW) & 1;
        }
        if let Some(v) = vram
            && self.class == StateClass::Battle
        {
            // `LEGAIA_RC_SCROLL_LAG=<frames>` (the cast-sequence driver): a
            // cast film lands the rects on its first pass, which rolls them,
            // so they go back to the table the GPU drew, not the displayed
            // frame ([`retail_scroll_rects_lagged`]).
            let lag = std::env::var("LEGAIA_RC_SCROLL_LAG")
                .ok()
                .and_then(|v| v.trim().parse::<i32>().ok())
                .unwrap_or(DISPLAY_LAG_FRAMES);
            self.scroll_rects = retail_scroll_rects_lagged(ram, v, lag);
            // `LEGAIA_RC_RETIRED_SCROLLS=1` (the cast-sequence driver): the
            // rects the state's fight scrolled with parts it has since
            // retired, as its VRAM holds them ([`retail_retired_scroll_rects`]).
            if std::env::var_os("LEGAIA_RC_RETIRED_SCROLLS").is_some() {
                // A retired rect a live scroller's overlaps is that page's
                // old rect: the live part rolls it now, and the seed takes
                // its texels back by the live part's rolls. Written after
                // it, the retired copy would stand the overlap on the
                // state's own instant (Genocidal Cannon's `(512, 0, 64,
                // 255)` over the live `(512, 0, 128, 256)` put the sphere's
                // left half three rows on from its right).
                let live = self.scroll_rects.len();
                for r in retail_retired_scroll_rects(ram, v) {
                    if !self.scroll_rects[..live]
                        .iter()
                        .any(|(q, _)| rects_overlap(*q, r.0))
                        && !self.scroll_rects.iter().any(|(q, _)| *q == r.0)
                    {
                        self.scroll_rects.push(r);
                    }
                }
            }
            self.cue_clut_source = retail_cue_clut_source(v);
            return;
        }
        if let Some(v) = vram
            && matches!(
                self.class,
                StateClass::Field | StateClass::WorldMap | StateClass::Minigame
            )
        {
            self.scroll_rects = retail_scroll_rects(ram, v);
            self.scroll_rects_now = retail_scroll_rects_lagged(ram, v, 0);
            self.panel = retail_panel(ram);
            self.sprite_widgets = retail_has_sprite_widget(ram);
            self.sprite_seats = retail_sprite_seats(ram);
            if let Some(p) = self.panel {
                self.panel_rects = panel_source_rects(&p, v);
                self.scroll_rects.extend(self.panel_rects.iter().cloned());
            }
            // The flipbooks' targets, on the row the displayed frame sampled.
            self.scroll_rects.extend(retail_flipbook_rects(ram, v));
            // The CLUT walk's water and shimmer cells, likewise.
            self.scroll_rects.extend(retail_clut_walk_rects(ram, v));
            // The cycled CLUT cells as the frame after the displayed one
            // uploaded them, written after the engine's own cycler output.
            self.scroll_rects
                .extend(retail_older_buffer_cell_rects(ram));
        }
    }

    /// The latches [`Self::seed_save`] holds back from the scene entry.
    pub fn seed_latches(&self) -> Vec<u16> {
        if self.menu.is_some() || !matches!(self.class, StateClass::Field | StateClass::WorldMap) {
            return Vec::new();
        }
        let Some(first) = self.scripts.running.first() else {
            return Vec::new();
        };
        // A set the straight-line walk passes can sit on an arm the record
        // jumped over: `town0e` `P2[5]` reaches `+0x8B` past `55 F5` at
        // `+0x89`, the target of the Triangle test `42 01 0B` at `+0x81`,
        // by the jump `26 04 00` at `+0x86`. Retail's flags say which arm
        // ran; a latch the state does not hold was not set, and raised at
        // the settle tick it would be a bit retail lacks.
        let mut out: Vec<u16> = first
            .latches
            .iter()
            .copied()
            .filter(|&l| self.save.as_ref().is_none_or(|s| system_flag_held(s, l)))
            .collect();
        // The system pass that spawned the record ended on the spawn, so the
        // entry retail ran saw its latch down ([`crate::retail_compare_script::system_spawn_arm`]). Held
        // back, the seed's system script takes the same arm - it spawns the
        // record and parks after the `21` where retail's stands - instead of
        // jumping the latched arm into a loop body retail has not run.
        if let Some((record, latch)) = self.scripts.system_spawn
            && record == first.flat_index
            && !out.contains(&latch)
        {
            out.push(latch);
        }
        out
    }

    /// The capture-alignment environment the image child takes on top of
    /// its seat: held-back latches, CLUT-cell phases, fog-pool records and
    /// scroller rects (the last through a file beside the child's frame).
    pub fn seat_env(&self, out_dir: Option<&Path>, label: &str) -> Vec<(&'static str, String)> {
        let mut env: Vec<(&'static str, String)> = self.seed_latches_env().into_iter().collect();
        env.extend(self.menu_lock_env());
        if !self.cell_fx.is_empty() {
            env.push(("LEGAIA_SEAT_CLUT_FX", cell_fx_env(&self.cell_fx)));
        }
        if !self.fog.is_empty() {
            env.push(("LEGAIA_SEAT_FOG", fog_env(&self.fog)));
            // The displayed pass's fog walk read its own offset, which the
            // sidecar holds; the RAM holds the newest pass's.
            let offset = self
                .displayed
                .and_then(|d| d.fog_offset)
                .unwrap_or(self.fog_offset);
            env.push(("LEGAIA_SEAT_FOG_OFFSET", offset.to_string()));
            let [r, g, b] = self.fog_tint;
            env.push(("LEGAIA_SEAT_FOG_TINT", format!("{r},{g},{b}")));
            if let Some(dt) = self.fog_dt {
                env.push(("LEGAIA_SEAT_FOG_DT", dt.to_string()));
            }
        } else if self.fog_gate && matches!(self.class, StateClass::Field | StateClass::WorldMap) {
            // A raised gate over an empty pool says so: the child's own pool
            // spawned on its own `rand()` stream, and its sheets are not
            // retail's. `urudre2_dark_floor` holds the gate up and no live
            // record, every sheet its emitter spawned in the shot having
            // culled off screen on its first walk.
            env.push(("LEGAIA_SEAT_FOG", "none".to_string()));
        }
        // A field or overworld state that holds no sheet says so: the child
        // ran the scene from its entry, and an emitter that spawned on the way
        // (`bubu2`'s breath puff) leaves sheets the captured frame no longer
        // draws.
        if !self.sprite_arms.is_empty() {
            env.push((
                "LEGAIA_SEAT_SPRITE_ARMS",
                sprite_arms_env(&self.sprite_arms),
            ));
        } else if matches!(self.class, StateClass::Field | StateClass::WorldMap) {
            env.push(("LEGAIA_SEAT_SPRITE_ARMS", "none".to_string()));
        }
        if !self.mesh_parts.is_empty() {
            env.push(("LEGAIA_SEAT_MESH_PARTS", sprite_arms_env(&self.mesh_parts)));
        }
        if let Some(b) = &self.balloon {
            env.push(("LEGAIA_SEAT_BALLOON", balloon_env(b.as_ref())));
        }
        if self.incense_notice {
            env.push(("LEGAIA_SEAT_INCENSE_NOTICE", "1".to_string()));
        }
        if !self.turning_parts.is_empty() {
            env.push((
                "LEGAIA_SEAT_TURNING_PARTS",
                turning_parts_env(&self.turning_parts),
            ));
        }
        if !self.object_flags.is_empty() {
            env.push((
                "LEGAIA_SEAT_OBJECT_FLAGS",
                self.object_flags
                    .iter()
                    .map(|(r, b)| format!("{r}:{b}"))
                    .collect::<Vec<_>>()
                    .join(","),
            ));
        }
        if !self.object_models.is_empty() {
            env.push((
                "LEGAIA_SEAT_OBJECT_MODELS",
                self.object_models
                    .iter()
                    .map(|(r, m)| format!("{r}:{m}"))
                    .collect::<Vec<_>>()
                    .join(","),
            ));
        }
        if !self.object_clips.is_empty() {
            let clips: Vec<ObjectClipSeed> = self
                .object_clips
                .iter()
                .map(|c| self.displayed_clip(*c))
                .collect();
            env.push(("LEGAIA_SEAT_OBJECT_CLIPS", object_clips_env(&clips)));
            // The flats whose displayed clip is not the RAM's: a clip the
            // gate's record bound inside the display lag. The child binds
            // the displayed one for these (`World::seed_displayed_placement_clip`).
            let rebound: Vec<String> = self
                .object_clips
                .iter()
                .zip(&clips)
                .filter(|(ram, shown)| ram.clip != shown.clip)
                .map(|(ram, _)| ram.record.to_string())
                .collect();
            if !rebound.is_empty() {
                env.push(("LEGAIA_SEAT_SIDECAR_CLIPS", rebound.join(",")));
            }
        }
        if let Some((model, party, over)) = self.player_rig {
            env.push((
                "LEGAIA_SEAT_PLAYER_RIG",
                format!("{model}:{}:{over}", u8::from(party)),
            ));
        }
        if let Some(c) = self.player_clip {
            env.push(("LEGAIA_SEAT_PLAYER_CLIP", object_clips_env(&[c])));
        }
        // A pad walk's rewind seats its own player.
        if let Some((x, y, z)) = self.carried_player
            && self.walk.is_none()
        {
            env.push(("LEGAIA_SEAT_CARRIED_PLAYER", format!("{x},{y},{z}")));
        }
        if !self.looks.is_empty() {
            env.push((
                "LEGAIA_SEAT_LOOKS",
                legaia_engine_capture::field_seeds::looks_env(&self.looks),
            ));
        }
        if !self.object_tilts.is_empty() {
            env.push(("LEGAIA_SEAT_TILTS", tilts_env(&self.object_tilts)));
        }
        if !self.object_headings.is_empty() {
            let headings: Vec<(u16, u16)> = self
                .object_headings
                .iter()
                .map(|&(flat, h)| {
                    let shown = self.displayed_actor(flat).map(|a| a.heading & 0x0FFF);
                    (flat, shown.unwrap_or(h))
                })
                .collect();
            env.push((
                "LEGAIA_SEAT_OBJECT_HEADINGS",
                legaia_engine_capture::field_seeds::scales_env(&headings),
            ));
        }
        if !self.object_scales.is_empty() {
            env.push((
                "LEGAIA_SEAT_OBJECT_SCALES",
                legaia_engine_capture::field_seeds::scales_env(&self.object_scales),
            ));
        }
        if !self.actor_tints.is_empty() {
            env.push((
                "LEGAIA_SEAT_TINTS",
                legaia_engine_capture::field_seeds::tints_env(&self.actor_tints),
            ));
        }
        if !self.morphs.is_empty() {
            env.push(("LEGAIA_SEAT_MORPHS", morphs_env(&self.morphs)));
        }
        if !self.morph_weights.is_empty() {
            env.push((
                "LEGAIA_SEAT_MORPH_WEIGHTS",
                legaia_engine_capture::field_seeds::morph_weights_env(&self.morph_weights),
            ));
        }
        if let Some(w) = &self.view_window {
            env.push((
                "LEGAIA_SEAT_VIEW_WINDOW",
                legaia_engine_capture::field_seeds::view_window_env(w),
            ));
        }
        if let Some(b) = &self.region_box {
            env.push((
                "LEGAIA_SEAT_REGION_BOX",
                legaia_engine_capture::field_seeds::region_box_env(b),
            ));
        }
        if let Some(ladder) = &self.floor_ladder {
            env.push((
                "LEGAIA_SEAT_FLOOR_LADDER",
                legaia_engine_capture::field_seeds::floor_ladder_env(ladder),
            ));
        }
        if !self.floor_bobs.is_empty() {
            let back = usize::from(self.frame_step())
                * crate::retail_compare_battle::DISPLAY_LAG_PASSES as usize;
            let shown: Vec<_> = self
                .floor_bobs
                .iter()
                .map(|&b| rewind_floor_bob(b, back))
                .collect();
            env.push((
                "LEGAIA_SEAT_FLOOR_BOBS",
                legaia_engine_capture::field_seeds::floor_bobs_env(&shown),
            ));
        }
        if !self.window_actors.is_empty() {
            env.push((
                "LEGAIA_SEAT_WINDOW_ACTORS",
                legaia_engine_capture::field_seeds::window_actors_env(&self.window_actors),
            ));
        }
        if !self.walkers.is_empty() {
            let walkers: Vec<WalkerSeed> = self
                .walkers
                .iter()
                .map(|w| self.displayed_walker(*w))
                .collect();
            env.push(("LEGAIA_SEAT_WALKERS", walkers_env(&walkers)));
        }
        // A scripted seat names a finished beat's tile, which outranks a
        // mover's extrapolated one for the same placement.
        let mut placements: Vec<WalkerSeed> = self
            .displayed_movers
            .iter()
            .filter(|m| !self.scripted_seats.iter().any(|s| s.flat == m.flat))
            .map(|m| self.displayed_walker(*m))
            .collect();
        placements.extend(self.scripted_seats.iter().copied());
        if !placements.is_empty() {
            env.push(("LEGAIA_SEAT_PLACEMENTS", walkers_env(&placements)));
        }
        if !self.scripted_headings.is_empty() {
            env.push((
                "LEGAIA_SEAT_HEADINGS",
                walkers_env(&self.displayed_headings(None)),
            ));
        }
        if let Some([r, g, b]) = self.clear_rgb {
            env.push(("LEGAIA_SEAT_CLEAR", format!("{r},{g},{b}")));
        }
        if let Some(pairs) = &self.scripts.glide_pairs {
            env.push((
                "LEGAIA_SEAT_GLIDE_PAIRS",
                legaia_engine_capture::script_gate::glide_pairs_env(pairs),
            ));
        }
        if let Some([x, y, z]) = self.seat_eye {
            env.push(("LEGAIA_SEAT_EYE", format!("{x},{y},{z}")));
        }
        // A scripted shot with no glide in flight stands on the RAM's eye
        // X / Y and jitter pair ([`Self::shake_pair`]).
        if self.scripts.glide_left.is_none_or(|left| left <= 0)
            && let (Some([x, y, _]), Some([px, py])) = (self.seat_eye, self.shake_pair)
        {
            env.push(("LEGAIA_SEAT_SHAKE", format!("{x},{y},{px},{py}")));
        }
        if let Some([p, y, h]) = self.seat_angles {
            env.push(("LEGAIA_SEAT_ANGLES", format!("{p},{y},{h}")));
        }
        // A scripted shot drawn while the screen shook stands on the
        // displayed pass's eye X / Y, its jitter pair in it: the RAM holds
        // only the newest pair ([`Self::shake_pair`]).
        if let Some(d) = self.displayed
            && self.class == StateClass::Field
            && d.at_draw.amp != 0
        {
            let [x, y, _] = d.at_draw.eye;
            env.push(("LEGAIA_SEAT_SHOT_EYE", format!("{x},{y}")));
        }
        // The script counters the seed holds through its settle window
        // (`hold_slot_table`): RAM outside the save window, so the child's
        // card load cannot bring them either.
        if let Some(slots) = &self.slot_table {
            env.push((
                "LEGAIA_SEAT_SLOT_TABLE",
                legaia_engine_capture::field_seeds::slot_table_env(slots),
            ));
        }
        if let Some(bias) = self.curve_bias.filter(|&b| b != 0) {
            env.push(("LEGAIA_SEAT_CURVE_BIAS", bias.to_string()));
        }
        env.push(("LEGAIA_SEAT_FRAME_STEP", self.seat_step().to_string()));
        // ... and holds it: the frame-cost model is play's estimate, the
        // state's step a measurement (`run_engine`'s seat).
        env.push(("LEGAIA_FIELD_FRAME_COST", "0".to_string()));
        if let Some(f) = self.page_mark {
            env.push(("LEGAIA_SEAT_PAGE_MARK", f.to_string()));
        }
        // The cursor primitive's bob phase (the name entry's hand).
        if let Some(t) = self.cursor_timers {
            env.push((
                "LEGAIA_SEAT_CURSOR_TIMERS",
                t.map(|v| v.to_string()).join(","),
            ));
        }
        if let Some(mut t) = self.grade {
            let back =
                u16::from(self.frame_step()) * crate::retail_compare_battle::DISPLAY_LAG_PASSES;
            // A held tween's clock stops where its ramp ends (the tick's hold
            // arm leaves `+0xC8` alone), so there it is no longer a clock: the
            // displayed pass drew the target, as both of the state's tables do.
            let landed = t.hold == legaia_engine_field::actor_colour_tween::TWEEN_HOLD_FOREVER
                && i32::from(t.clock as i16) >= i32::from(t.delay) + i32::from(t.duration);
            if !landed {
                t.clock = (t.clock as i16).saturating_sub(back as i16).max(0) as u16;
            }
            env.push((
                "LEGAIA_SEAT_GRADE",
                legaia_engine_capture::field_seeds::grade_env(&t),
            ));
        }
        if !self.lights.is_empty() {
            let back = i16::from(self.frame_step())
                * crate::retail_compare_battle::DISPLAY_LAG_PASSES as i16;
            let lights: Vec<_> = self
                .lights
                .iter()
                .cloned()
                .map(|mut l| {
                    l.rewind = back;
                    l
                })
                .collect();
            env.push((
                "LEGAIA_SEAT_LIGHTS",
                legaia_engine_capture::field_seeds::lights_env(&lights),
            ));
        }
        if let Some(p) = self.panel {
            // The display shows the tween two game frames back.
            let back = i16::from(self.frame_step())
                * crate::retail_compare_battle::DISPLAY_LAG_PASSES as i16;
            env.push(("LEGAIA_SEAT_PANEL", panel_env(&rewind_panel(p, back))));
        }
        // The frame child always stands in retail's heading: it seats no
        // arrival facing of its own, and the image channel scores no heading.
        // The displayed pass's heading where the sidecar holds it: the pad
        // controller stores the heading with the step it takes
        // (`FUN_801D01B0`, `0x801D04C4..0x801D0548`), so the RAM's is the
        // newest pass's.
        let heading = match self.displayed {
            Some(d) if self.class == StateClass::Field && self.player.is_some() => {
                Some(d.at_draw.heading as i16)
            }
            _ => self.player_heading,
        };
        if let Some(h) = heading {
            env.push(("LEGAIA_SEAT_HEADING", (h & 0x0FFF).to_string()));
        }
        if let Some(kv) = self.vram_rects_env(out_dir, label) {
            env.push(kv);
        }
        if let Some(kv) = self.entry_vram_env(out_dir, label) {
            env.push(kv);
        }
        env
    }

    /// The GPU's memory a field state's scene was entered over: the state's own,
    /// with each cycled palette as its part captured it. The scene keeps those
    /// words wherever its files upload nothing
    /// (`WorldToggles::field_vram_carry`), and a cycler over one that an earlier
    /// scene left lit costs the frame sixteen recolours: six of `kor4`'s rows
    /// are such, about `25` hblanks of `480`.
    pub fn entered_over(&self) -> Option<psx_tim::Vram> {
        let mut vram = psx_tim::Vram::from_raw(&self.entry_vram)?;
        for ((x, y, w, h), texels) in &self.cell_sources {
            let bytes: Vec<u8> = texels.iter().flat_map(|t| t.to_le_bytes()).collect();
            vram.write_block(*x, *y, *w, *h, &bytes);
        }
        Some(vram)
    }

    /// The state's VRAM as a `LEGAIA_SEAT_ENTRY_VRAM` file under the image work
    /// directory, and the variable naming it.
    ///
    /// The GPU's memory outlives a scene load, and a scene may draw from what
    /// the ones before it left: the ending's `town0e` paints two ground cells
    /// through a palette at `(0, 502)` that its own files never carry and
    /// `jouind` loaded. The child enters its scene cold, so it takes those
    /// words from the state, under the play rule: only where the scene's files
    /// name no rect.
    fn entry_vram_env(
        &self,
        out_dir: Option<&Path>,
        label: &str,
    ) -> Option<(&'static str, String)> {
        if self.entry_vram.is_empty() {
            return None;
        }
        let dir = crate::retail_compare_image::work_dir(out_dir);
        let path = dir.join(format!("{label}.entry-vram.bin"));
        (std::fs::create_dir_all(&dir).is_ok() && std::fs::write(&path, &self.entry_vram).is_ok())
            .then(|| ("LEGAIA_SEAT_ENTRY_VRAM", path.display().to_string()))
    }

    /// The captured scroller rects as a `LEGAIA_SEAT_VRAM_RECTS` file under
    /// the image work directory, and the variable naming it.
    pub fn vram_rects_env(
        &self,
        out_dir: Option<&Path>,
        label: &str,
    ) -> Option<(&'static str, String)> {
        if self.scroll_rects.is_empty() {
            return None;
        }
        let dir = crate::retail_compare_image::work_dir(out_dir);
        let path = dir.join(format!("{label}.vrect.bin"));
        (std::fs::create_dir_all(&dir).is_ok()
            && std::fs::write(&path, vram_rects_file(&self.scroll_rects)).is_ok())
        .then(|| ("LEGAIA_SEAT_VRAM_RECTS", path.display().to_string()))
    }

    /// The hall cyclers' captured palettes as a `LEGAIA_SEAT_CELL_SOURCES` file
    /// under the image work directory, and the variable naming it.
    pub fn cell_sources_env(
        &self,
        out_dir: Option<&Path>,
        label: &str,
    ) -> Option<(&'static str, String)> {
        if self.cell_sources.is_empty() {
            return None;
        }
        let dir = crate::retail_compare_image::work_dir(out_dir);
        let path = dir.join(format!("{label}.csrc.bin"));
        (std::fs::create_dir_all(&dir).is_ok()
            && std::fs::write(&path, vram_rects_file(&self.cell_sources)).is_ok())
        .then(|| ("LEGAIA_SEAT_CELL_SOURCES", path.display().to_string()))
    }

    /// The frame step retail was running at the capture instant, in vsyncs a
    /// game frame ([`crate::retail_compare_battle::frame_step`], half the
    /// display lag). It is load history the engine's fixed tick does not
    /// measure, so the seed hands it over (`World::seed_frame_step`).
    pub fn frame_step(&self) -> u8 {
        (self.scripts.display_lag / 2).clamp(1, 4) as u8
    }

    /// The step the seed and its image child run at: the pacer's step byte
    /// `0x1F800393` where the state holds the scratchpad, else the step the
    /// display lag implies ([`Self::frame_step`]).
    ///
    /// The lag is rebuilt from the frame-time ring, which stores a frame of
    /// `0x2D0` hsyncs or more as the clamp `0x2BC`; [`Self::frame_step`]
    /// reads a clamped newest entry as step `4`, and the byte settles the
    /// states the ring cannot (`field_walled_collision_pin` holds the clamp
    /// newest under step byte `3`). `conc3_ceremony_plaza` (the Conkram
    /// ceremony, forty-odd actors) holds sixteen clamps under step `4`;
    /// seated at `3`, the ceremony record's walks and its `B8 23 84 0A` turn
    /// drifted apart, and flat `35` stood nine budget units into the turn
    /// where retail's `+0x54` reads four.
    ///
    /// Off the field and the overworld the history's step stands
    /// ([`Self::frame_step`]): a battle's display lag is confirmed against its
    /// ordering tables, and the rule that reads a clamped newest entry as
    /// step `4` stays off the battle half for the same reason.
    pub fn seat_step(&self) -> u8 {
        if !matches!(self.class, StateClass::Field | StateClass::WorldMap) {
            return self.frame_step();
        }
        self.step_bytes
            .map(|(_, step)| step)
            .filter(|&s| (1..=4).contains(&s))
            .unwrap_or_else(|| self.frame_step())
    }

    /// Read the pacer's step bytes off a state's scratchpad image.
    pub fn seat_step_bytes(&mut self, scratchpad: Option<&[u8]>) {
        self.step_bytes = step_bytes(scratchpad);
    }

    /// What a film hands `World::seed_frame_cost_history`: the history, its
    /// cursor, the step the next frame runs at and the frame time retail's
    /// frames cost from here on, taken as the newest sample's. `None` without
    /// a history or a step byte.
    ///
    /// The newest sample reading the clamp `0x2BC` under a step of `4` is a
    /// frame past the `0x2D0` rung (the resolver takes the raw time over the
    /// ring's longest only there, `0x800170F8`), so the cost is the first
    /// time that steps `4`; under a step of `3` it is a raw `700`.
    pub fn frame_cost_seat(&self) -> Option<([i16; 16], usize, u8, i32)> {
        let (history, cursor) = self.frame_history?;
        let (_, step) = self.step_bytes?;
        let newest = i32::from(history[(cursor + 15) & 0xF]);
        let cost = if newest == 0x2BC && step >= 4 {
            0x2D1
        } else {
            newest
        };
        (newest > 0 && step > 0).then_some((history, cursor, step, cost))
    }

    /// The player heading the seed stands the player in: retail's `+0x26`
    /// when the pad has turned it off the arrival facing, `None` while it
    /// still holds the arrival facing (the engine's own entry gives that).
    pub fn seat_heading(&self) -> Option<i16> {
        self.player_heading.filter(|&h| h != self.arrival_facing)
    }

    /// [`Self::seed_latches`] as `LEGAIA_SEAT_LATCHES` for `play-window`
    /// (hex flag ids, comma-separated), when there are any.
    pub fn seed_latches_env(&self) -> Option<(&'static str, String)> {
        let l = self.seed_latches();
        (!l.is_empty()).then(|| {
            (
                "LEGAIA_SEAT_LATCHES",
                l.iter()
                    .map(|i| format!("{i:x}"))
                    .collect::<Vec<_>>()
                    .join(","),
            )
        })
    }

    /// Name the state by the scene it is **running**, not the one a door has
    /// queued. A walked crossing writes the destination label to
    /// `0x8007050C` with the scene-change packet, frames before the field
    /// init loads the block and stores its define to `0x80084540`; a
    /// field-run capture in that window shows the outgoing scene (its frame,
    /// its camera, its player, its track) under the incoming label. Scored
    /// under the label, every one of those channels compares the outgoing
    /// scene's retail values against a fresh entry of the incoming one.
    ///
    /// Only field-run states are re-named: a mode-`0x02` capture is the load
    /// itself, and the title / battle / menu modes hold other words there.
    pub fn settle_on_loaded_scene(&mut self, cdname: &legaia_prot::cdname::IndexMap) {
        if !matches!(self.class, StateClass::Field | StateClass::WorldMap) {
            return;
        }
        let label_define = cdname
            .iter()
            .find(|(_, name)| **name == self.scene)
            .map(|(&define, _)| define);
        let Some(loaded) = cdname.get(&u32::from(self.loaded_define)) else {
            return;
        };
        if label_define == Some(u32::from(self.loaded_define)) || *loaded == self.scene {
            return;
        }
        let pending = std::mem::replace(&mut self.scene, loaded.clone());
        self.pending_scene = Some(pending);
        self.class = StateClass::classify(self.game_mode, &self.scene, self.player.is_some());
        if !matches!(self.class, StateClass::Field | StateClass::WorldMap) {
            self.hud_countdown = None;
            self.hud_countdown_shown = None;
            self.hud_cached = None;
            self.camera_block = None;
            self.camera_block_after_snap = None;
            if self.class != StateClass::Menu {
                self.seat_focus = None;
            }
            self.seat_eye = None;
            self.seat_angles = None;
        }
    }
}

impl RetailObs {
    /// Stand a battle capture that holds no position snapshot on the region
    /// its fight was entered from.
    ///
    /// The mode-change prologue `FUN_80016230` stores the snapshot only when
    /// the field run (mode `3`) is the mode handing over (`lh v1,0x494(gp)`
    /// / `bne v1,v0` at `0x800163E0..0x800163E8`), so a fight started another
    /// way leaves `(0, 0)`, and a card load of that window seats the scene's
    /// default arrival. The entry script then reads the default tile's
    /// region: `town01`'s loop selects `0x19D` there, where the capture holds
    /// `0x19F` - the type-4 arm, the east half of the village.
    ///
    /// What the capture does keep is the region-type mask
    /// ([`Self::region_mask`]). The seat taken is the tile nearest the entry
    /// operand whose `.MAP` regions rebuild that mask
    /// (`field_regions::region_type_mask`): the region the player stood in,
    /// not the spot - nothing in the state records that.
    ///
    /// Lands the save once to read the scene's region table. Returns whether
    /// it seated.
    pub fn seat_battle_on_region(&mut self, extracted: &Path) -> bool {
        use legaia_engine_field::field_regions::{RegionTable, region_type_mask};
        let Some(save) = self.save.clone() else {
            return false;
        };
        if self.class != StateClass::Battle
            || save.ext_v2.field_position.is_some()
            || self.region_mask == 0
        {
            return false;
        }
        let cfg = legaia_engine_session::session::BootConfig {
            scene: self.scene.clone(),
            enable_audio: false,
        };
        let Ok(mut session) = legaia_engine_session::native::NativeSession::open(extracted, &cfg)
        else {
            return false;
        };
        super::pin_seed_retail(&mut session.host.world.toggles, false);
        let opts = legaia_engine_session::session::FieldLiveOpts {
            live_loop: true,
            player_battle: true,
            ..Default::default()
        };
        super::save_flags::resume_state(&mut session, save, &self.scene, &opts);
        let block = &session.host.world.terrain.map_region_block;
        let Some(table) = RegionTable::parse(block) else {
            return false;
        };
        let tile = |w: i16| (i32::from(w) - 0x40) >> 7;
        let (ox, oz) = (tile(self.entry_operand.0), tile(self.entry_operand.1));
        let seat = (0..0x80)
            .flat_map(|tx| (0..0x80).map(move |tz| (tx, tz)))
            .filter(|&(tx, tz)| region_type_mask(Some(&table), tx, tz) == self.region_mask)
            .min_by_key(|&(tx, tz)| ((tx - ox).pow(2) + (tz - oz).pow(2), tx, tz));
        let Some((tx, tz)) = seat else {
            return false;
        };
        let centre = |t: i32| ((t << 7) + 0x40) as i16;
        if let Some(save) = self.save.as_mut() {
            save.ext_v2.field_position = Some((centre(tx), centre(tz)));
        }
        true
    }

    /// Land a walking capture's displayed-frame pose
    /// ([`super::walk_rewind::WalkHistory::rewind`]) as the image child's
    /// seat, eye and angles. `scratchpad` gives the walk-region box the
    /// composer aims from.
    pub fn seat_walk_rewind(&mut self, scratchpad: Option<&[u8]>) {
        let Some(walk) = self.walk else {
            return;
        };
        let attr_box = scratchpad
            .and_then(|s| s.get(0x384..0x388))
            .map(|b| [b[0], b[1], b[2], b[3]]);
        self.walk_attr_box = attr_box;
        let r = walk.rewind(attr_box);
        self.image_seat = Some(r.seat);
        self.seat_eye = Some(r.eye);
        self.seat_angles = Some(r.angles);
    }

    /// The displayed pass's actor of flat MAN index `flat`, from a sidecar
    /// with `actor` rows.
    pub fn displayed_actor(&self, flat: u16) -> Option<&super::displayed_sidecar::ActorRow> {
        self.displayed_actors.iter().find(|a| a.flat == flat)
    }

    /// A walker or mover seat on the displayed pass's own position and
    /// heading where the sidecar recorded the actor, in place of the rewind
    /// from RAM ([`super::seeds::displayed_ramp_heading`],
    /// [`super::seeds::walker_displayed_seat`]).
    pub fn displayed_walker(&self, w: WalkerSeed) -> WalkerSeed {
        match self.displayed_actor(w.flat) {
            Some(a) => WalkerSeed {
                flat: w.flat,
                x: a.pos[0],
                z: a.pos[2],
                heading: a.heading & 0x0FFF,
            },
            None => w,
        }
    }

    /// A clip seat on the displayed pass's own clip words where the sidecar
    /// recorded the actor, in place of the cursor taken back by the lag.
    pub fn displayed_clip(&self, c: ObjectClipSeed) -> ObjectClipSeed {
        match self
            .displayed_actor(c.record)
            .filter(|a| (1..0x100).contains(&a.clip))
        {
            Some(a) => ObjectClipSeed {
                record: c.record,
                clip: a.clip as u8,
                cursor: a.cursor,
                flags: a.clip_flags,
                rate: a.rate,
            },
            None => c,
        }
    }

    /// The heading seats (`LEGAIA_SEAT_HEADINGS`) on the displayed pass's
    /// headings where the sidecar recorded the actor. `replayed` names the
    /// flats a script gate's replay turns on its own clock
    /// ([`super::scripted_seats::record_face_flats`]): one of those is seated
    /// only on a recorded displayed heading, never on the RAM's landed one.
    pub fn displayed_headings(
        &self,
        replayed: Option<&std::collections::BTreeSet<u16>>,
    ) -> Vec<WalkerSeed> {
        self.scripted_headings
            .iter()
            .filter(|w| {
                replayed.is_none_or(|r| !r.contains(&w.flat))
                    || self.displayed_actor(w.flat).is_some()
            })
            .map(|w| match self.displayed_actor(w.flat) {
                Some(a) => WalkerSeed {
                    heading: a.heading & 0x0FFF,
                    ..*w
                },
                None => *w,
            })
            .collect()
    }

    /// Stand the image child on the frame the state's screen shows, read from
    /// the sidecar beside the state ([`super::displayed_sidecar`]), where
    /// there is one. The seat, eye and angles are the displayed pass's own
    /// (the follow ease's words as `FUN_801DB510` left them, the player where
    /// the draw passes found him), in place of the RAM's or of
    /// [`Self::seat_walk_rewind`]'s two steps back; the fog offset, the
    /// heading and a shaking shot's eye are taken in [`Self::seat_env`]. A
    /// state without a sidecar keeps every rewind.
    pub fn seat_displayed_sidecar(&mut self, state: &Path, ram: &[u8]) {
        let Some(sidecar) = super::displayed_sidecar::Sidecar::load(state) else {
            return;
        };
        let Some(d) = sidecar.displayed() else {
            return;
        };
        // A battle state keeps the frame: its image child stands the
        // captured frame's camera on the displayed pass's view build
        // (`DisplayedFrame::battle_pose`, `LEGAIA_SEAT_BATTLE_DRAWN_CAM`).
        if self.class == StateClass::Battle {
            self.displayed = Some(d);
            self.displayed_tints = sidecar.displayed_tints(&d);
            self.displayed_bodies = sidecar.displayed_bodies(&d);
            return;
        }
        if !matches!(self.class, StateClass::Field | StateClass::WorldMap) {
            return;
        }
        self.displayed = Some(d);
        // The placements and placed objects as the displayed pass drew them.
        if let Some(actors) = sidecar.displayed_actors(&d) {
            self.displayed_actors = actors;
        }
        // The pool the displayed pass's walk set out from, in place of the
        // RAM's records rolled back ([`retail_fog_displayed`]): the walk ages
        // and drifts each record on the capture frame as retail's did.
        if let Some(records) = sidecar.displayed_fog(&d) {
            if let Some(dt) = sidecar.displayed_fog_dt(&d) {
                self.fog_dt = Some(dt);
            }
            self.fog = records
                .iter()
                .map(|r| legaia_engine_field::fog_particles::FogParticle {
                    age: r.age,
                    rate: r.rate,
                    slot: r.slot,
                    alive: true,
                    vx: r.vx,
                    vz: r.vz,
                    x: r.x,
                    z: r.z,
                    y: r.y,
                    grey: r.grey,
                })
                .collect();
        }
        // The CLUT cells the displayed pass's table sampled, as their
        // uploads wrote them, over the RAM's reconstructions of the same
        // rects.
        for c in sidecar.displayed_cells(&d) {
            self.scroll_rects.retain(|(r, _)| *r != c.rect);
            self.scroll_rects.push((c.rect, c.texels));
        }
        // The draw-kind-4 parts the displayed pass drew, where it drew them.
        if let Some(parts) = sidecar.displayed_parts(&d) {
            self.sprite_arms = super::seeds::retail_sprite_arms_displayed(
                ram,
                crate::retail_compare_battle::display_lag_vsyncs(ram),
                &parts,
                |node| sidecar.displayed_part_pose(&d, node),
            );
        }
        // The mesh parts the displayed pass drew, on its own words: a part's
        // level and colour word are its VM's, which the RAM's rewind takes
        // back along rates it can only read off the newest pass.
        if self.class == StateClass::Field
            && let Some(parts) = sidecar.displayed_mesh_parts(&d)
        {
            self.mesh_parts = super::seeds::retail_mesh_parts_displayed(ram, &parts);
        }
        if self.player.is_none() || self.seat_eye.is_none() {
            return;
        }
        let r = d.at_draw;
        // The camera words also where the player stood still on the newest
        // pass: the ease steps on until the camera closes, and the RAM does
        // not say how far it came in the lag.
        self.seat_eye = Some(r.eye);
        self.seat_angles = Some([r.angles[0], r.angles[1], r.h]);
        // A script-carried player takes the carried seat, on the pass's own
        // words: a leg that turned or stopped inside the lag is not the RAM's
        // step taken back.
        if self.walk.is_none()
            && let Some(seat) = self.carried_player.as_mut()
        {
            let [x, y, z] = r.player.map(|v| v as i16);
            *seat = (x, y, z);
        } else {
            self.image_seat = Some([r.player[0] as i16, r.player[2] as i16]);
        }
        // The pose the draw passes found, beside the position they found him
        // on: no rewind of the cursor, and a walk clip too.
        if let Some(c) = r.clip
            && (1..0x100).contains(&c.clip)
            && (self.class == StateClass::Field || self.carried_player.is_some())
        {
            let scene = c.node_flags & legaia_engine_field::field_player_clip::PARTY_BANK_FLAG == 0;
            self.player_clip = Some(ObjectClipSeed {
                record: u16::from(scene),
                clip: c.clip as u8,
                cursor: c.cursor,
                flags: c.flags,
                rate: c.rate,
            });
        }
    }

    /// [`Self::seat_walk_rewind`] again with the composer's floor under the
    /// walk's two passes, which the engine's seat sampled
    /// (`EngineObs::walk_floors`). The previous pass's target sits on the
    /// floor tier under that pass's player, which the footing reaches only
    /// as it conforms: `kor_field_route_walk`'s player stood at footing
    /// `-56` on the pass before the RAM's, where the composer's floor
    /// `-64` put the eye-Y target on `768`, and retail's walk film reads
    /// that pass's staging eye Y `768`.
    ///
    /// `older` is the older pass's walk step off the engine's wall-slide
    /// resolver ([`super::walk_rewind::WalkHistory::older_step`]).
    pub fn reseat_walk_rewind_on_floors(
        &mut self,
        floors: Option<[i32; 2]>,
        older: Option<[i16; 2]>,
    ) {
        let (Some(walk), Some(_), Some(_)) = (self.walk, self.image_seat, self.seat_eye) else {
            return;
        };
        // The sidecar's displayed pass outranks every rewind.
        if self.displayed.is_some() {
            return;
        }
        if floors.is_none() && older.is_none() {
            return;
        }
        let walk = walk.with_older_step(older);
        let walk = match floors {
            Some(f) => walk.with_floors(f),
            None => walk,
        };
        let r = walk.rewind(self.walk_attr_box);
        self.image_seat = Some(r.seat);
        self.seat_eye = Some(r.eye);
        self.seat_angles = Some(r.angles);
    }

    /// Read the visible-tile window off a state's 1 KiB scratchpad image
    /// (index `0` = `0x1F800000`). Field states only: the overworld draws
    /// through its own terrain pass, and a battle's bytes are its field's
    /// ([`Self::return_view_window`]).
    pub fn seat_view_window(&mut self, scratchpad: Option<&[u8]>) {
        let window = scratchpad
            .and_then(|s| s.get(0x3E8..0x3EC))
            .map(|b| [b[0] as i8, b[1] as i8, b[2] as i8, b[3] as i8]);
        self.view_window = window.filter(|_| self.class == StateClass::Field);
        self.return_view_window = window.filter(|_| self.class == StateClass::Battle);
        self.return_region_box = (self.class == StateClass::Battle)
            .then(|| scratchpad?.get(0x384..0x388))
            .flatten()
            .map(|b| [b[0], b[1], b[2], b[3]]);

        self.floor_ladder = (self.class == StateClass::Field)
            .then(|| scratchpad?.get(0x35C..0x37C))
            .flatten()
            .map(|b| std::array::from_fn(|k| i16::from_le_bytes([b[k * 2], b[k * 2 + 1]])));

        self.region_box = (self.class == StateClass::Field)
            .then(|| scratchpad?.get(0x384..0x388))
            .flatten()
            .map(|b| [b[0], b[1], b[2], b[3]]);
    }

    /// The idle countdown the displayed frame held where the readout came up
    /// on the frame still being built ([`readout_rose_since_display`]): two
    /// passes older, so two steps short of its end.
    fn seat_readout_rise(&mut self, ram: &[u8], scratch: Option<&[u8]>) {
        if self.hud_countdown == Some(0)
            && scratch.is_some_and(|s| super::seeds::readout_rose_since_display(ram, s))
        {
            let step = i16::from(crate::retail_compare_battle::frame_step(ram).max(1));
            self.hud_countdown = Some(2 * step);
        }
        let step = i16::from(crate::retail_compare_battle::frame_step(ram).max(1));
        self.hud_countdown_shown = self
            .hud_countdown
            .and_then(|n| displayed_countdown(n, step, rd32(ram, FIELD_HP_DISPLAY)));
    }

    /// The idle countdown a still's child is aligned on: the displayed
    /// frame's, else the RAM's own.
    pub(crate) fn still_countdown(&self) -> Option<i16> {
        self.hud_countdown_shown.or(self.hud_countdown)
    }

    /// Read the field menu lock off a state's scratchpad story word
    /// (`0x1F800394`, index `0x394`). Field states only.
    pub fn seat_menu_lock(&mut self, scratchpad: Option<&[u8]>) {
        self.menu_lock = self.class == StateClass::Field
            && scratchpad
                .and_then(|s| s.get(0x394..0x398))
                .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .is_some_and(|w| w & legaia_engine_core::world::FIELD_MENU_LOCK_BIT != 0);
    }

    /// [`Self::menu_lock`] as `LEGAIA_SEAT_MENU_LOCK` for `play-window`.
    pub fn menu_lock_env(&self) -> Option<(&'static str, String)> {
        self.menu_lock
            .then(|| ("LEGAIA_SEAT_MENU_LOCK", "1".to_string()))
    }
}

/// The displayed frame. A minigame state may be in the slot machine's
/// 640-wide mode ([`Frame::from_vram_display_hires`]), and the boot logo
/// pass runs a 640x480 one; every other class keeps the 320-wide reader, so
/// no other state gains a frame it was not scored on.
fn display_frame(ram: &[u8], vram: &[u8], rect: (u32, u32, u32, u32)) -> Option<Frame> {
    let mode = game_anchors::game_mode(ram);
    // The minigames (the slot machine's 640-wide mode) and the boot logo
    // pass (`0x11`, its 640x480 interlaced display).
    if mode == 0x19 || mode == super::LOGOS_MODE {
        Frame::from_vram_display_hires(vram, rect)
    } else if matches!(mode, 0x1A | 0x1B)
        && super::movie_run::RetailMovie::from_ram(ram).is_24bit(ram)
    {
        Frame::from_vram_display_24(vram, rect)
    } else {
        Frame::from_vram_display(vram, rect)
    }
}

/// Read a library state of either emulator. `scus` is `SCUS_942.54`, which a
/// PCSX-Redux state needs for its RAM anchor search.
impl RetailObs {
    /// Take the follow camera's staging pose from the capture a menu state
    /// was opened from ([`CorpusEntry::staging_source`]).
    ///
    /// A pause menu's overlay loads over the field overlay's window, so a
    /// menu state's RAM holds the live pose but reads zero at the staging
    /// descriptor `0x801F3580`. The ease `FUN_801DB510` runs only on a frame
    /// the player moved, so a menu opened over a player standing mid-ease
    /// holds that ease's pose for as long as it is open: the target it was
    /// heading for is the source capture's descriptor. It is taken only when
    /// the source stands on this state's live pose and player position, so a
    /// source that moved first is not read as this state's.
    ///
    /// Returns the report note, `None` when nothing was looked up.
    pub fn seat_source_staging(&mut self, entry: &CorpusEntry, scus: &[u8]) -> Option<String> {
        if self.camera_staging.is_some() || self.class != StateClass::Menu {
            return None;
        }
        let (emulator, path) = entry.staging_source.clone()?;
        let source = CorpusEntry {
            emulator,
            path,
            staging_source: None,
            cast_start_source: None,
            strike_source: None,
            displayed_source: None,
            cast_ground_source: None,
            ..entry.clone()
        };
        let src = match read_retail(&source, scus) {
            Ok(src) => src,
            Err(e) => return Some(format!("staging source unreadable: {e:#}")),
        };
        let Some(staging) = src.camera_staging else {
            return Some("staging source holds no staging pose".into());
        };
        if src.camera != self.camera || src.player != self.player {
            return Some(format!(
                "staging source stands elsewhere (live {:?}, player {:?}); not taken",
                src.camera, src.player
            ));
        }
        self.camera_staging = Some(CameraObs {
            focus: self.camera.focus,
            ..staging
        });
        Some(format!(
            "staging pose {}/{}/{} eye={:?} from the source capture, on this state's live pose",
            staging.pitch, staging.yaw, staging.h, staging.eye
        ))
    }
}

impl RetailObs {
    /// Take the camera the capture's cast set out from off its pre-cast
    /// state ([`CorpusEntry::cast_start_source`]): the same run's RAM at the
    /// acting seat's action state `0x0A`. The replay frames its own cast on
    /// from there (`LEGAIA_BATTLE_CAM_START`); without it the replay sets
    /// out from wherever its seed left the camera, which no mid-cast RAM
    /// names. Taken only when the source sits in `0x0A` on this capture's
    /// acting seat.
    ///
    /// Returns the report note, `None` when nothing was looked up.
    pub fn seat_cast_start(&mut self, entry: &CorpusEntry, scus: &[u8]) -> Option<String> {
        let (emulator, path) = entry.cast_start_source.clone()?;
        let Some(Ok(battle)) = self.battle.as_mut() else {
            return Some("cast start source on a state with no battle".into());
        };
        let source = CorpusEntry {
            emulator,
            path,
            staging_source: None,
            cast_start_source: None,
            strike_source: None,
            displayed_source: None,
            cast_ground_source: None,
            ..entry.clone()
        };
        let src = match read_retail(&source, scus) {
            Ok(src) => src,
            Err(e) => return Some(format!("cast start source unreadable: {e:#}")),
        };
        let Some(Ok(src)) = src.battle else {
            return Some("cast start source holds no battle".into());
        };
        if src.action_state != 0x0A || src.active_actor != battle.active_actor {
            return Some(format!(
                "cast start source sits in 0x{:02X} on seat {}; not taken",
                src.action_state, src.active_actor
            ));
        }
        battle.cast_start_cam = Some(src.cam_tween);
        let (live, end) = src.cam_tween;
        Some(format!(
            "cast start pose {}/{} eye={:?} heading for {}/{} from the pre-cast state",
            live.pitch, live.yaw, live.tr, end.pitch, end.yaw
        ))
    }
}

impl RetailObs {
    /// Take the grounds a cast stood on before its own knockback off the
    /// capture's earlier state of the same cast
    /// ([`CorpusEntry::cast_ground_source`]).
    ///
    /// PROT 0904 (Theeder) sweeps its ray round the whole monster row and
    /// knocks each victim back on the pass the ray reaches it, so a capture
    /// past the sweep holds every victim where the beam left it. The
    /// creature's seat names the first victim's ground
    /// ([`crate::retail_compare_battle::RetailBattle::inflight_ground`]),
    /// and nothing in the capture names the others': seeded where they
    /// lie, the replay knocks them back a second time
    /// (`theeder_summon_value_rows_parked`: two Giliums about `400` units
    /// past retail's). Taken only when the source runs the same spell on the
    /// same caster in the summon band, at or before this capture's phase.
    ///
    /// Returns the report note, `None` when nothing was looked up.
    pub fn seat_cast_ground(&mut self, entry: &CorpusEntry, scus: &[u8]) -> Option<String> {
        let (emulator, path) = entry.cast_ground_source.clone()?;
        let Some(Ok(battle)) = self.battle.as_mut() else {
            return Some("cast ground source on a state with no battle".into());
        };
        let source = CorpusEntry {
            emulator,
            path,
            staging_source: None,
            cast_start_source: None,
            strike_source: None,
            displayed_source: None,
            cast_ground_source: None,
            ..entry.clone()
        };
        let src = match read_retail(&source, scus) {
            Ok(src) => src,
            Err(e) => return Some(format!("cast ground source unreadable: {e:#}")),
        };
        let Some(Ok(src)) = src.battle else {
            return Some("cast ground source holds no battle".into());
        };
        let same_cast = src.active_actor == battle.active_actor
            && src.queued_action == battle.queued_action
            && (0x32..=0x36).contains(&src.action_state)
            && src.action_state <= battle.action_state;
        if !same_cast {
            return Some(format!(
                "cast ground source runs 0x{:02X} in 0x{:02X} on seat {}; not taken",
                src.queued_action, src.action_state, src.active_actor
            ));
        }
        let note = format!(
            "grounds {:?} from the source's 0x{:02X}",
            src.ground, src.action_state
        );
        // ... and where its idle loops stood there, for the replay's sway.
        battle.cast_idle = src
            .display_phase_gate()
            .map(|g| (g, src.clip_cursors.clone()));
        battle.cast_ground = Some(src.ground);
        Some(note)
    }
}

/// The pacer's step bytes `(0x1F800392, 0x1F800393)` off a scratchpad image.
/// Whether a state's RAM is kept for the walk film's score seat: a field or
/// overworld state or a menu over one, in a run that films
/// (`LEGAIA_RC_WALK_FILM`).
fn keep_score_ram(class: StateClass) -> bool {
    matches!(
        class,
        StateClass::Field | StateClass::WorldMap | StateClass::Menu
    ) && std::env::var_os("LEGAIA_RC_WALK_FILM").is_some()
}

fn step_bytes(scratchpad: Option<&[u8]>) -> Option<(u8, u8)> {
    scratchpad
        .and_then(|s| s.get(0x392..0x394))
        .map(|b| (b[0], b[1]))
}

/// The actor headings of the capture's `strike_source`
/// ([`crate::retail_compare_battle::with_earlier_headings`]); empty without
/// one or where it does not read.
fn strike_source_headings(entry: &CorpusEntry, scus: &[u8]) -> Vec<(u32, u32, i32)> {
    let Some((emulator, path)) = entry.strike_source.as_ref() else {
        return Vec::new();
    };
    match *emulator {
        "mednafen" => MednafenState::from_path(path)
            .ok()
            .and_then(|st| {
                st.main_ram()
                    .ok()
                    .map(crate::retail_compare_battle::actor_headings)
            })
            .unwrap_or_default(),
        _ => psx_pcsx_redux::gpu::load_with_scus(path, scus)
            .map(|(st, _)| crate::retail_compare_battle::actor_headings(st.main_ram()))
            .unwrap_or_default(),
    }
}

/// The camera words of the capture's `displayed_source`
/// ([`crate::retail_compare_battle::with_displayed_words`]); `None` without
/// one or where it does not read.
fn displayed_source_words(entry: &CorpusEntry, scus: &[u8]) -> Option<[i32; 9]> {
    let (emulator, path) = entry.displayed_source.as_ref()?;
    match *emulator {
        "mednafen" => MednafenState::from_path(path).ok().and_then(|st| {
            st.main_ram()
                .ok()
                .map(crate::retail_compare_battle::camera_words)
        }),
        _ => psx_pcsx_redux::gpu::load_with_scus(path, scus)
            .ok()
            .map(|(st, _)| crate::retail_compare_battle::camera_words(st.main_ram())),
    }
}

pub fn read_retail(entry: &CorpusEntry, scus: &[u8]) -> Result<RetailObs> {
    let headings = strike_source_headings(entry, scus);
    let words = displayed_source_words(entry, scus);
    crate::retail_compare_battle::with_earlier_headings(headings, || {
        crate::retail_compare_battle::with_displayed_words(words, || read_retail_in(entry, scus))
    })
}

/// Write `ADDR:WIDTH:VALUE` entries (hex address, a width of 1, 2 or 4,
/// decimal value) into a state's RAM, the words the film's recorder pokes on
/// its first vsync (`LEGAIA_RAM_POKE`), so both sides start on them.
fn poke_ram(ram: &mut [u8], pokes: &str) -> Result<()> {
    for poke in pokes.split(',').filter(|p| !p.is_empty()) {
        let bad = || anyhow::anyhow!("RAM poke {poke:?} is not ADDR:WIDTH:VALUE");
        let mut it = poke.split(':');
        let (Some(at), Some(width), Some(value), None) =
            (it.next(), it.next(), it.next(), it.next())
        else {
            return Err(bad());
        };
        let at = u32::from_str_radix(at, 16).map_err(|_| bad())? as usize & 0x1F_FFFF;
        let width: usize = width.parse().map_err(|_| bad())?;
        let value: u32 = value.parse().map_err(|_| bad())?;
        if !matches!(width, 1 | 2 | 4) {
            return Err(bad());
        }
        ram.get_mut(at..at + width)
            .ok_or_else(bad)?
            .copy_from_slice(&value.to_le_bytes()[..width]);
    }
    Ok(())
}

fn read_retail_in(entry: &CorpusEntry, scus: &[u8]) -> Result<RetailObs> {
    match entry.emulator {
        "mednafen" => {
            let st = MednafenState::from_path(&entry.path)
                .with_context(|| format!("parse {}", entry.path.display()))?;
            let ram = st.main_ram()?;
            let gpu = PsxGpu::new(&st);
            let frame = match (gpu.vram_bytes(), gpu.regs().display_crop_rect()) {
                (Some(v), Some(rect)) => display_frame(ram, v, rect),
                _ => None,
            };
            let mut obs = crate::retail_compare_battle::with_step_bytes(
                step_bytes(st.scratch_ram().ok()),
                || RetailObs::from_ram(ram, frame),
            );
            crate::retail_compare_battle::with_step_bytes(
                step_bytes(st.scratch_ram().ok()),
                || obs.seat_scroll_rects(ram, gpu.vram_bytes()),
            );
            obs.seat_step_bytes(st.scratch_ram().ok());
            obs.seat_view_window(st.scratch_ram().ok());
            obs.seat_menu_lock(st.scratch_ram().ok());
            obs.seat_walk_rewind(st.scratch_ram().ok());
            obs.score_ram = keep_score_ram(obs.class).then(|| ram.to_vec());
            obs.frame_table = st
                .scratch_ram()
                .ok()
                .and_then(|s| retail_frame_table(ram, s));
            obs.seat_readout_rise(ram, st.scratch_ram().ok());
            if !obs.fog.is_empty() {
                (obs.fog, obs.fog_dt) = retail_fog_displayed(ram, obs.frame_table, obs.step_bytes);
            }
            obs.seat_displayed_sidecar(&entry.path, ram);
            obs.kept_bgm = entry.kept_bgm;
            obs.entered_under_flags = entry.entered_under_flags.clone();
            Ok(obs)
        }
        _ => {
            let (mut st, gpu) = psx_pcsx_redux::gpu::load_with_scus(&entry.path, scus)?;
            if let Ok(pokes) = std::env::var("LEGAIA_SEAT_WALK_RAM") {
                poke_ram(st.main_ram_mut(), &pokes)?;
            }
            let frame = gpu
                .as_ref()
                .and_then(|g| display_frame(st.main_ram(), &g.vram, g.display_crop_rect()));
            let mut obs =
                crate::retail_compare_battle::with_step_bytes(step_bytes(st.scratchpad()), || {
                    RetailObs::from_ram(st.main_ram(), frame)
                });
            crate::retail_compare_battle::with_step_bytes(step_bytes(st.scratchpad()), || {
                obs.seat_scroll_rects(st.main_ram(), gpu.as_ref().map(|g| g.vram.as_slice()))
            });
            obs.seat_step_bytes(st.scratchpad());
            obs.seat_view_window(st.scratchpad());
            obs.seat_menu_lock(st.scratchpad());
            obs.seat_walk_rewind(st.scratchpad());
            obs.score_ram = keep_score_ram(obs.class).then(|| st.main_ram().to_vec());
            obs.frame_table = st
                .scratchpad()
                .and_then(|s| retail_frame_table(st.main_ram(), s));
            obs.seat_readout_rise(st.main_ram(), st.scratchpad());
            if !obs.fog.is_empty() {
                (obs.fog, obs.fog_dt) =
                    retail_fog_displayed(st.main_ram(), obs.frame_table, obs.step_bytes);
            }
            obs.seat_displayed_sidecar(&entry.path, st.main_ram());
            if obs.vsync_phase == 0
                && let Ok(cpu) = psx_retail_exec::pcsx_state::PcsxState::from_path(&entry.path)
            {
                obs.frame_owed = frame_owed(cpu.pc, cpu.in_isr, cpu.gpr[31]);
            }
            obs.kept_bgm = entry.kept_bgm;
            obs.entered_under_flags = entry.entered_under_flags.clone();
            Ok(obs)
        }
    }
}

/// Whether a state's CPU stands in the frame prologue `FUN_8001698C`
/// (`0x8001698C..0x80016B6C`) called off the frame handler `FUN_80025EEC`
/// (`ra` its return, `0x80025EFC`), ahead of every pass of that frame.
fn frame_owed(pc: u32, in_isr: bool, ra: u32) -> bool {
    !in_isr && (0x8001_698C..0x8001_6B6C).contains(&pc) && ra == 0x8002_5EFC
}

/// The screen shake's jitter pair (`*(0x801C6EA4)` `+0x18` / `+0x1C`),
/// `[0, 0]` while the amplitude `_DAT_8007B630` is zero (the player tick's
/// `FUN_801D9D30` has cleared it). `None` when the block pointer is not a
/// RAM address.
fn shake_pair(ram: &[u8]) -> Option<[i32; 2]> {
    if game_anchors::u32_at(ram, 0x8007_B630) == 0 {
        return Some([0, 0]);
    }
    let block = game_anchors::u32_at(ram, 0x801C_6EA4);
    if !(0x8000_0000..0x8020_0000).contains(&block) {
        return None;
    }
    let at = |a: u32| game_anchors::u32_at(ram, a) as i32;
    Some([at(block + 0x18), at(block + 0x1C)])
}

/// Whether two VRAM rects `(x, y, w, h)` share a texel.
fn rects_overlap(a: (u16, u16, u16, u16), b: (u16, u16, u16, u16)) -> bool {
    let span = |p: u16, n: u16| (u32::from(p), u32::from(p) + u32::from(n));
    let (ax, ay) = (span(a.0, a.2), span(a.1, a.3));
    let (bx, by) = (span(b.0, b.2), span(b.1, b.3));
    ax.0 < bx.1 && bx.0 < ax.1 && ay.0 < by.1 && by.0 < ay.1
}

#[cfg(test)]
mod overlap_tests {
    use super::rects_overlap;

    /// Only the frame handler's own prologue call owes the frame's passes.
    #[test]
    fn a_state_in_the_frame_prologue_owes_its_frame() {
        assert!(super::frame_owed(0x8001_6990, false, 0x8002_5EFC));
        assert!(
            !super::frame_owed(0x8001_6990, true, 0x8002_5EFC),
            "in a handler"
        );
        assert!(
            !super::frame_owed(0x8001_6990, false, 0x8002_5F00),
            "another caller"
        );
        assert!(
            !super::frame_owed(0x8001_6B6C, false, 0x8002_5EFC),
            "the pacer"
        );
    }

    /// Genocidal Cannon's retired `(512, 0, 64, 255)` lies inside its live
    /// scroller's `(512, 0, 128, 256)`; rects that only touch share no texel.
    #[test]
    fn a_retired_rect_inside_a_live_one_overlaps_it() {
        assert!(rects_overlap((512, 0, 128, 256), (512, 0, 64, 255)));
        assert!(!rects_overlap((512, 0, 64, 256), (576, 0, 64, 256)));
        assert!(!rects_overlap((504, 112, 8, 128), (512, 0, 128, 256)));
    }
}

#[cfg(test)]
mod countdown_tests {
    use super::displayed_countdown;

    /// `koin1_coin_counter_open_retail`: a step of 3 with one tick left shows
    /// a frame six ticks earlier, which has no readout up yet.
    #[test]
    fn a_running_countdown_shows_two_passes_back() {
        assert_eq!(displayed_countdown(1, 3, 0), Some(7));
        assert_eq!(displayed_countdown(0, 3, 0), None);
        let idle = legaia_engine_field::world_map_panel_actors::hud_idle_frames(0, false);
        assert_eq!(displayed_countdown(idle - 1, 3, 0), Some(idle));
    }
}
