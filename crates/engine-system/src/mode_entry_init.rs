//! One-time **mode-entry initialisers**: the straight-line routines a game
//! mode runs once when its overlay lands, before its per-frame loop takes
//! over.
//!
//! PORT: FUN_801D6704, FUN_801CF00C
//!
//! Two of them are ported here because they are the same shape - a fixed,
//! ordered sequence of global seeds, asset loads and actor spawns that ends by
//! handing control to a per-frame driver:
//!
//! - [`field_spawn`] / [`field_bgm_plan`] / [`field_prim_buffer_bytes`] /
//!   [`FIELD_INIT_STEPS`] - `FUN_801D6704`, the **field / town scene
//!   initialiser** ("MAIN_INIT", boot mode 2). Every field scene transition
//!   goes through it: it re-copies the scene name, loads the map + MAN +
//!   camera + fog, allocates the game-mode work buffer, resolves the BGM
//!   slot, spawns or sweeps the actor lists, seats the player, and finally
//!   writes the master game mode `3` so the field per-frame loop takes the
//!   next frame.
//! - [`duel_overlay_init`] - `FUN_801CF00C`, the **Baka Fighter duel arena**
//!   overlay initialiser: display env, OT depth, BGM, the two fighter
//!   installs, the streamed SFX/voice loads, and the round-win target, before
//!   the round SM takes over.
//!
//! ## Dump provenance, and one correction
//!
//! `see ghidra/scripts/funcs/overlay_dialog_mc4_801d6704.txt` (901
//! instructions, epilogue at `0x801d7510`) and
//! `ghidra/scripts/funcs/overlay_baka_fighter_801cf00c.txt`.
//!
//! The static-base dump `overlay_0897_801d6704.txt` is **incomplete**: its
//! instruction stream jumps `0x801d71b4 -> 0x801d72d4` (dropping the whole
//! two-part-BGM arm) and it carries no `jr ra`. The live-RAM captures at base
//! `0x801C0000` agree with each other on all 901 instructions and do have the
//! epilogue, so they are the dump of record for this function. `docs/tooling/
//! dump-corpus-integrity.md` is the general statement of that failure mode - a
//! base-correct dump can still have gaps.
//!
//! REF: FUN_80025B64 (the mode dispatcher that calls the field initialiser),
//! FUN_8003AEB0 (MAN decode + camera anchor), FUN_80017DD4 (camera-window
//! install), FUN_80024C88 (actor spawn from a position vector),
//! FUN_801D7518 (per-list actor sweep), FUN_801D3468 (the duel round SM)

/// Camera view-window extent in tiles, in the order the initialiser writes it
/// to the scratchpad pair `0x1F8003F8` / `0x1F8003FA` (`0x0E` wide by `0x10`
/// deep). Both the window install `FUN_80017DD4` and the sub-area rebuild
/// sweep read it back from there.
pub const FIELD_CAMERA_WINDOW_TILES: (i32, i32) = (0x0E, 0x10);

/// World units per collision tile.
const TILE_UNITS: i32 = 0x80;

/// Half a tile - the tile-centre bias every world position in the initialiser
/// carries.
const TILE_CENTRE: i32 = 0x40;

/// The centre of the camera view window.
///
/// Retail spawns the **ambient particle emitter** here on a non-return field
/// entry (`FUN_801D6704` `0x801D6FD8`, template `0x801F271C`, handler
/// `FUN_801D6058`); it is not retail's player seat, which comes from the
/// destination-entry pair `_DAT_80073EF4` / `_DAT_80073EF8` on both arms. The
/// engine keeps the constant as the player's fallback because its scene picker
/// can enter a scene with no door operand, which retail never does - see
/// `World::resolve_cold_field_spawn` and
/// `docs/subsystems/field-locomotion.md#spawn-position-on-scene-entry`.
/// `legaia_engine_core::world::FIELD_COLD_SPAWN_XZ` is the X/Z component.
pub const FIELD_COLD_SPAWN: (i16, i16, i16) = (0xA40, 0, 0xA40);

/// How the field initialiser was entered - the field-entry mode global
/// `_DAT_8007B8B8`.
///
/// The initialiser tests this global three times and the arms are what make
/// cold and warp entry structurally different, not just differently
/// positioned:
///
/// - `Cold` (`0`): the player actor is **allocated** (from the resident
///   template) and the ambient emitter is spawned at [`FIELD_COLD_SPAWN`].
///   Retail reaches this arm on **every ordinary scene change**, not only at
///   New Game: the initialiser's epilogue clears the global, and no field-side
///   routine writes it.
/// - `Warp` (`2`): the seven per-list actor sweeps run instead (`FUN_801D7518`
///   once per list), the player actor is reused, and the saved transition
///   coords `_DAT_80084568` / `_DAT_8008456C` overwrite the MAN camera anchor.
///   Retail reaches this arm only on a return from battle, a minigame, or the
///   FMV resume arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldEntryMode {
    /// `_DAT_8007B8B8 == 0` - a fresh field entry (any ordinary scene change).
    Cold,
    /// `_DAT_8007B8B8 == 2` - a return from battle / a minigame / an FMV.
    Warp,
    /// Any other value. The initialiser's arms treat it as "neither": no
    /// extra-actor spawn and no saved-coord override. Retail's one such value
    /// is the transient `1` `FUN_80016230` writes on the way out of the field
    /// (`0x80016414`), which every return handler renormalises to `2` before
    /// the initialiser runs.
    Other(u32),
}

impl FieldEntryMode {
    /// Classify the raw `_DAT_8007B8B8` word.
    pub fn from_raw(raw: u32) -> Self {
        match raw {
            0 => Self::Cold,
            2 => Self::Warp,
            other => Self::Other(other),
        }
    }
}

/// Where the field initialiser seats the player and the camera window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldSpawn {
    /// Tile the camera view window is installed on (`FUN_80017DD4`'s first
    /// two arguments).
    pub window_tile: (i32, i32),
    /// World `(x, z)` written to the player actor's `+0x14` / `+0x18`.
    pub player: (i16, i16),
    /// The extra actor the **cold** arm spawns from template `0x801F271C`,
    /// as an `(x, y, z)` vector. `None` on every non-cold entry.
    pub extra_actor: Option<(i16, i16, i16)>,
}

/// Round a world coordinate down to its tile index the way the initialiser
/// does: `v >= 0 ? v >> 7 : (v + 0x7F) >> 7` (an arithmetic shift biased so
/// negatives truncate toward zero).
fn tile_of(v: i32) -> i32 {
    if v >= 0 {
        v >> 7
    } else {
        (v + (TILE_UNITS - 1)) >> 7
    }
}

/// Resolve the player seat + camera window for a field entry.
///
/// PORT: FUN_801D6704 (`0x801d6e08..0x801d6fe0`).
///
/// `anchor` is the camera anchor pair the MAN decoder `FUN_8003AEB0` filled
/// (stack `sp+0x20` / `sp+0x22`); on a [`FieldEntryMode::Warp`] entry the
/// initialiser overwrites it with the low half of the saved transition coords
/// `_DAT_80084568` / `_DAT_8008456C` before this point, which is what `saved`
/// supplies. `recentre` is the one-shot request flag `_DAT_8007BACC` (cleared
/// by the initialiser after it is honoured) and `recentre_origin` is the map
/// tile origin pair `_DAT_8007B76C` / `_DAT_8007B770` its arm reads.
///
/// Two window forms:
///
/// - `recentre == false`: the window sits on the anchor's own tile and the
///   player keeps the anchor's exact world coordinates.
/// - `recentre == true`: the window is centred on the map origin
///   (`origin_x + width/2 - 1`, `origin_z + depth/2`) and the player is seated
///   at that tile's centre (`tile * 0x80 + 0x40`).
///
/// ## The sub-tile terms are dead
///
/// The initialiser computes the sub-tile remainders of the saved transition
/// coords (`saved % 0x80 - 0x40` per axis) at `0x801d6e1c..0x801d6e78`,
/// **gated on `_DAT_8007B8B8 == 2`**, and adds them to the extra actor's
/// spawn vector at `0x801d6fc8`/`0x801d6fd0`, **gated on
/// `_DAT_8007B8B8 == 0`**. Those two gates are mutually exclusive, so the
/// remainders can never reach an actor write: on a cold entry the registers
/// holding them are still their `0` initialisers, and on a warp entry the
/// only consumer is skipped. The cold seat is therefore exactly
/// [`FIELD_COLD_SPAWN`], and a warp's landing position comes from the
/// player-actor stores at `0x801d6f5c..0x801d6f7c` fed by the `recentre`
/// branch above - not from a sub-tile offset.
///
/// WIRED, and the chain is: the `legaia-engine` binary
/// (`commands/run.rs`, and the `play-window` redraw path) and
/// `engine_session::BootSession::…` (`session.rs`) both call
/// `legaia_engine_scene_host::scene_host::SceneHost::enter_field_scene`, which calls this to seat the
/// player on a cold field entry. Every other kernel in this module is inert and
/// says so individually - being in a live module is not itself evidence.
pub fn field_spawn(
    mode: FieldEntryMode,
    anchor: (i16, i16),
    saved: (i32, i32),
    recentre: bool,
    recentre_origin: (i32, i32),
) -> FieldSpawn {
    // A warp entry overwrites the MAN anchor with the saved transition coords
    // (stored as `u16`, read back signed).
    let seat = if mode == FieldEntryMode::Warp {
        (saved.0 as i16, saved.1 as i16)
    } else {
        anchor
    };
    let (window_tile, player) = if recentre {
        let tx = recentre_origin.0 + FIELD_CAMERA_WINDOW_TILES.0 / 2 - 1;
        let tz = recentre_origin.1 + FIELD_CAMERA_WINDOW_TILES.1 / 2;
        let wx = tx * TILE_UNITS + TILE_CENTRE;
        let wz = tz * TILE_UNITS + TILE_CENTRE;
        ((tx, tz), (wx as i16, wz as i16))
    } else {
        (
            (tile_of(i32::from(seat.0)), tile_of(i32::from(seat.1))),
            seat,
        )
    };
    FieldSpawn {
        window_tile,
        player,
        extra_actor: (mode == FieldEntryMode::Cold).then_some(FIELD_COLD_SPAWN),
    }
}

/// BGM ids below this are **relative** to the scene's sequence base; ids at or
/// above it name a slot directly.
pub const FIELD_BGM_DIRECT_ID_MIN: u32 = 0x7D0;

/// The constant the relative form adds after the sequence base.
pub const FIELD_BGM_BASE_BIAS: u32 = 6;

/// The one BGM id whose load is **two streams**, not one: the ending
/// ("credits") theme, started by `edteien` and `edbalden`.
pub const FIELD_BGM_TWO_PART_ID: u32 = 0x814;

/// The two streaming-asset ids the [`FIELD_BGM_TWO_PART_ID`] arm loads, in
/// load order, as **raw** in-RAM TOC indices (`FUN_8001FC00` indexes the TOC
/// with them directly): `0x428` is the score - extraction entry `1062`, one
/// type-2 SEQ chunk and nothing else - and `0x422` the instruments -
/// extraction `1056`, a VAB-only bank of 53 programs, the largest on the
/// disc.
pub const FIELD_BGM_TWO_PART_STREAMS: [u32; 2] = [0x428, 0x422];

/// Vsyncs one field MAIN INIT (game mode `0x02`) holds the screen between
/// two scenes of the credits chain - measured.
///
/// The init `FUN_801D6704` is one synchronous call: its CD reads and LZS
/// decodes, a floor of [`FIELD_INIT_FLOOR_VSYNCS`] on the vsync counter it
/// zeroes before the map read, then (outside the credits) a busy loop that
/// runs the BGM poller `FUN_800243F0` until the requested and loaded indices
/// agree (`0x801D72D4..0x801D731C`), and only then the store of mode `3`
/// (`0x801D7484`). A PCSX-Redux film of the whole credits chain reads mode
/// `0x02` for exactly `130` vsyncs at each of its eight scene changes
/// (`edteien` -> `edbylon` .. `edson` -> `edlast`), whatever the size of the
/// destination's block (240 KB to 680 KB), after the streaming actor's
/// `0x46`-frame hand-off: the floor and four vsyncs of the init's own
/// waits. The credits latch (`_DAT_8007B9B8`) skips the BGM poll.
///
/// The port's loads are instant and stay so in play; the credits are the
/// place where the gap is visible, because the ending theme plays across
/// every one of those loads (the credits latch, `_DAT_8007B9B8`). Skipping
/// the eight holds puts the last vignette about 17 seconds ahead of the
/// score.
pub const CREDITS_FIELD_INIT_HOLD_VSYNCS: u16 = 130;

/// The field init's floor: it zeroes the vsync counter `_DAT_8007B8AC` (which
/// the vsync callback `FUN_80018DB0` counts up) just before the map read
/// (`0x801D6A64`) and, on an ordinary entry (field-entry word `_DAT_8007B8B8`
/// and the dev word `_DAT_8007B868` both zero), waits `VSync(0)` until it
/// reads `0x7E` (`0x801D7110..0x801D713C`). A load faster than the floor
/// still holds the screen for it.
// REF: FUN_80018DB0 (the counter's tick), FUN_800243F0 (the BGM poller the init loops)
pub const FIELD_INIT_FLOOR_VSYNCS: u16 = 0x7E;

/// What a door's field MAIN INIT (game mode `0x02`) is measured from: the
/// state the outgoing scene left behind it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DoorFieldInit {
    /// Sound-flag bit 2 as the door left it (op-`0x35` sub-op `6`): the init
    /// keeps the field-BGM source sounding and loads no track.
    pub keeps_music: bool,
    /// The field-BGM source `0x8007052C` is open on a track (`_DAT_80070534`,
    /// its `+8` word): the init closes it once its floor is out.
    pub source_open: bool,
    /// The departing frame's step (`DAT_1F800393`).
    pub departure_step: u8,
    /// The destination's streamed pack read, with the first vsync of the walk
    /// behind it ([`door_field_init_loads_vsyncs`]), `0` for a scene that
    /// streams none.
    pub pack_read_vsyncs: u32,
    /// Cycles the walk behind that read runs
    /// ([`BattleReturnReads::pack_walk_cycles`]), `0` where it is not known.
    pub pack_walk_cycles: u64,
    /// Instructions the LZS decoder runs over the destination's main entry
    /// (as [`BattleReturnReads::decode_steps`]), `0` where it is not known.
    pub decode_steps: u64,
    /// The door crosses between a kingdom world map and any other scene, so
    /// the init reads the other field-menu overlay
    /// ([`DOOR_FIELD_INIT_OVERLAY_SWAP_VSYNCS`]).
    pub overlay_swap: bool,
    /// The player pack is not resident ([`DOOR_FIELD_INIT_PLAYER_PACK_VSYNCS`]).
    pub player_pack_read: bool,
    /// The pack's read on a drive that takes time to seek, in thousandths of a
    /// vsync ([`door_player_pack_vsyncs`]); `None` on PCSX-Redux's.
    pub player_pack_seek: Option<u32>,
    /// The scene change comes out of a movie, whose overlay stands where the
    /// field's does ([`DOOR_FIELD_INIT_ZERO_PAST_MOVIE_VSYNCS`]).
    pub field_overlay_read: bool,
    /// The read of the destination's main entry (the block's `+3`), which the
    /// init makes itself behind a movie: `FUN_80020118` reads it ahead of the
    /// counter zero when the residency word `_DAT_8007B768` is negative, and a
    /// door's streaming actor has it in already. Counted only with
    /// [`Self::field_overlay_read`].
    // REF: FUN_801D6704 (0x801D6A4C..0x801D6A58), FUN_80020118 (0x80020184..0x800201F8)
    pub block_read_vsyncs: u32,
    /// The drive takes time to seek (a console's, Mednafen's): the poll's
    /// reads are [`door_poll_vsyncs`]'s until the entry slice has named them
    /// ([`SeekingDoorPoll`]). The block's own stay under the floor.
    pub seeking: bool,
    /// The main entry's and the pack's reads on PCSX-Redux in thousandths of
    /// a vsync. Behind a movie the init's length is summed from them
    /// ([`movie_door_mode2_milli`]).
    pub pcsx: Option<PcsxReturnReads>,
}

/// [`DOOR_FIELD_INIT_RELOAD_POLL_VSYNCS`] on a drive that takes time to seek:
/// of the track and the side-band bank one lies past a long seek and one does
/// not, whichever comes first. Frame-stepped on Mednafen
/// (`scripts/mednafen/drive-timeline.py`'s columns), `door_warp_town01_to_map01`
/// reads them in `47.8` and `64.9` vsyncs and holds mode `2` for `250`,
/// `keikoku_chest_preload` in `64.5` and `48.2` and for `251`. A host with the
/// disc replaces this middle figure once the loop opens ([`SeekingDoorPoll`]).
pub const DOOR_FIELD_INIT_SEEKING_RELOAD_POLL_VSYNCS: u16 = 119;

/// The side-band bank's share of [`DOOR_FIELD_INIT_SEEKING_RELOAD_POLL_VSYNCS`],
/// the middle of the two films (`68`, `51`).
pub const DOOR_FIELD_INIT_SEEKING_SIDE_BAND_VSYNCS: u16 = 60;

/// [`DOOR_FIELD_INIT_KEPT_POLL_VSYNCS`] on the same drive: the bank's read from
/// the end of the sound restore, a long seek away.
pub const DOOR_FIELD_INIT_SEEKING_KEPT_POLL_VSYNCS: u16 = 69;

/// The vsyncs a door's poll loop reads for and the side-band bank's share of
/// them, by whether the door keeps the music and the drive seeks.
pub fn door_poll_vsyncs(keeps_music: bool, seeking: bool) -> (u16, u16) {
    match (keeps_music, seeking) {
        (false, false) => (
            DOOR_FIELD_INIT_RELOAD_POLL_VSYNCS,
            DOOR_FIELD_INIT_SIDE_BAND_READ_VSYNCS,
        ),
        (true, false) => (
            DOOR_FIELD_INIT_KEPT_POLL_VSYNCS,
            DOOR_FIELD_INIT_SIDE_BAND_READ_VSYNCS,
        ),
        (false, true) => (
            DOOR_FIELD_INIT_SEEKING_RELOAD_POLL_VSYNCS,
            DOOR_FIELD_INIT_SEEKING_SIDE_BAND_VSYNCS,
        ),
        (true, true) => (
            DOOR_FIELD_INIT_SEEKING_KEPT_POLL_VSYNCS,
            DOOR_FIELD_INIT_SEEKING_KEPT_POLL_VSYNCS,
        ),
    }
}

/// Vsyncs a door's field init spends reading the player pack (PROT 0874, raw
/// `0x36C`, `51` sectors) ahead of everything else it does. `FUN_8001E890`
/// reads it only while its residency word `0x8007B9C4` is `0`
/// (`0x8001E900..0x8001E944`) and leaves the word at `1`; a menu-overlay screen
/// (game modes `0x16` / `0x17`: the pause menu, a shop) zeroes it, so the first
/// door after one pays for the read. So does field-VM op `4C E9`
/// (`0x801E34C0`): `opurud`'s record issues it ahead of its change to
/// `map01`, and that door holds mode `2` for `229` vsyncs, the read entered
/// `2` vsyncs in and the counter zero at `47`. `korout` -> `kor` on PCSX-Redux holds
/// mode `2` for `241` vsyncs, and for `286` with the pause menu opened and
/// closed on the way; a Door of Light and a Door of Wind, used from the menu,
/// hold `287`.
pub const DOOR_FIELD_INIT_PLAYER_PACK_VSYNCS: u16 = 45;

/// Vsyncs from a door's first mode-`2` vsync to the init's counter zero
/// (`0x801D6A64`), past the departing frame's step: the frame that stored
/// mode `2` waits out its `VSync(step)` before the init runs, and the
/// init's set-up before the map read takes the vsync after. PCSX-Redux door
/// hops read the zero `step + 1` vsyncs in on every one filmed: `3` behind a
/// step-`2` frame (`retockin` -> `jagaroom`, `tunnela` -> `rayman2`, `map01`
/// -> `town01`), `4` behind a step-`3` one (`juui1` -> `rugi`, `korb2` ->
/// `doman`, `map03` -> `son`).
pub const DOOR_FIELD_INIT_ZERO_PAST_STEP_VSYNCS: u16 = 1;

/// The same behind a movie: mode `2` reads the field overlay (PROT 0897) back
/// over the movie player's before the init runs, as a battle return does
/// ([`BATTLE_RETURN_OVERLAY_VSYNCS`]). `town01` -> `town0b` out of `MV2.STR`
/// and `garmel` -> `map01` out of its movie both read the zero `42` vsyncs in
/// on PCSX-Redux. The init then reads the scene's main entry, which a door's
/// streaming actor would have read ahead of mode `2`
/// ([`DoorFieldInit::block_read_vsyncs`]): `map01`'s takes `64` vsyncs, and
/// that load holds `391` where one behind a door holds `227` past its zero.
pub const DOOR_FIELD_INIT_ZERO_PAST_MOVIE_VSYNCS: u16 = BATTLE_RETURN_OVERLAY_VSYNCS;

/// Vsyncs the init's close of the outgoing field-BGM source takes: with
/// sound-flag bit 2 clear and the source open (`_DAT_80070534`), the init
/// detaches and closes it after the floor (`0x801D7154..0x801D7170`) with a
/// `VSync(0)` either side of `FUN_80064BD0(0)` (`0x801D7174`, `0x801D7184`).
/// `juui1` -> `rugi`, whose track word holds the park sentinel (`0x1000`),
/// has no source open and holds `240` where `korb2` -> `doman`, on the same
/// step, holds `242`.
pub const DOOR_FIELD_INIT_SOURCE_CLOSE_VSYNCS: u16 = 2;

/// Vsyncs the init's poll loop (`0x801D72D4..0x801D731C`) spends on the
/// scene's track when the door does not keep the music: stage 2's
/// `FUN_8001FC00` (`0x80024678`) reads `0x34800` bytes at the drive's rate,
/// whatever the entry's own size, and stage 6 attaches it. `korout` -> `kor`
/// on PCSX-Redux closes the old source on vsync `235`, plays the new track on
/// `291` and stores mode `3` on `346`.
pub const DOOR_FIELD_INIT_TRACK_READ_VSYNCS: u16 = 55;

/// Vsyncs the same loop spends on the scene's side-band bank (`0x800249E4` /
/// `0x80024A0C`), the last read of the init, the first mode-`3` vsync
/// included: another `0x34800` bytes. `korout` -> `kor`, `koin2` -> `kor`,
/// `map01` -> `town01` and `map01` -> `vozz` all settle the track pair `55`
/// vsyncs ahead of mode `3`.
pub const DOOR_FIELD_INIT_SIDE_BAND_READ_VSYNCS: u16 = 55;

/// [`DOOR_FIELD_INIT_SIDE_BAND_READ_VSYNCS`] for a bank that streams into
/// slot `6`: two reads one after the other, `42` and `35` vsyncs, and the
/// pass that levels the pair. `vozz` -> `map01` with side-band `3001` holds
/// mode `2` for `208` vsyncs, `130` of them ahead of the bank.
///
/// REF: FUN_801D6704 (`0x801D72D4..0x801D7320`), FUN_800243F0 (`0x80024A40..0x80024A68`)
pub const DOOR_FIELD_INIT_SLOT6_READ_VSYNCS: u16 = 78;

/// What the poll loop runs past the floor when the door does not keep the
/// music, the first mode-`3` vsync included: the track's read, then the
/// side-band bank's. A per-vsync film of the poller's stage words
/// (`gp+0x744`, `gp+0x748`) and the driver's sectors left (`gp+0x968`) reads
/// `104` sectors left at the first poll and `110` vsyncs to mode `3` on
/// `juui1` -> `rugi`.
pub const DOOR_FIELD_INIT_RELOAD_POLL_VSYNCS: u16 =
    DOOR_FIELD_INIT_TRACK_READ_VSYNCS + DOOR_FIELD_INIT_SIDE_BAND_READ_VSYNCS;

/// [`DOOR_FIELD_INIT_RELOAD_POLL_VSYNCS`] for a door that keeps the music:
/// the poller latches the track word without a read (`0x80024518..0x8002456C`)
/// and reads only the side-band bank. `map03` -> `son` reads it in `55`.
pub const DOOR_FIELD_INIT_KEPT_POLL_VSYNCS: u16 = DOOR_FIELD_INIT_SIDE_BAND_READ_VSYNCS;

/// Vsyncs the init spends loading the ending theme in the poll loop's place
/// (`0x801D71A0..0x801D72CC`, the first scene that asks for id `0x814`): three
/// reads one after another, `0x39800` bytes of the score, `0x39800` of the
/// bank and the bank's rest, each waited out (`FUN_8003DE7C(0)`). The drive's
/// law gives `115`, `115` and `98` sectors `169` vsyncs; the rest is the two
/// uploads to sound memory. `map01` -> `edteien` on PCSX-Redux, behind a
/// step-`4` frame, ends its floor on vsync `131` of mode `2`, closes the old
/// source, starts the theme on `306` and stores mode `3` on `307`.
pub const ENDING_THEME_LOAD_VSYNCS: u16 = 174;

/// The poll loop's two reads of a door on a drive that takes time to seek, each
/// from its command to the end of its pause, in thousandths of a vsync
/// (`legaia_engine_battle_vm::battle_cd_drive::seeking_read_cycles`).
///
/// Whether a read opens on a long seek depends on where the track and the bank
/// lie, so two doors differ by up to `34` vsyncs. Frame-stepped on Mednafen
/// (`scripts/mednafen/drive-timeline.py`), `town01` -> `map01` reads its track
/// in `47.8` vsyncs and its bank in `64.9`, `map01` -> `keikoku` in `64.5` and
/// `48.2`, and `map01` -> `town01` attaches the track `51` vsyncs behind the
/// first command and stores mode `3` `67` behind that.
///
/// REF: FUN_801D6704 (`0x801D72D4..0x801D7320`), FUN_800243F0
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SeekingDoorPoll {
    /// The track, `0` where the poller latches it without a read.
    pub track: u32,
    /// The side-band bank (both reads of a slot-`6` bank), `0` where the entry
    /// script parked the slot.
    pub side_band: u32,
}

impl SeekingDoorPoll {
    /// The vsyncs the loop runs, and the share of them behind the track's
    /// attach: the bank's read, or the one pass that finds the pair level.
    pub fn vsyncs(self) -> (u16, u16) {
        let behind = if self.side_band > 0 {
            self.side_band + seeking_gap::TAIL
        } else {
            1_000
        };
        let track = if self.track > 0 {
            self.track + seeking_gap::TRACK
        } else {
            0
        };
        (whole_vsyncs(track + behind), whole_vsyncs(behind))
    }
}

/// Vsyncs the ending theme's load runs from the old source's close to mode `3`
/// on a drive that takes time to seek: its three `reads` and the two uploads to
/// sound memory. Frame-stepped on Mednafen, `map01` -> `edteien` closes the
/// source on the init's vsync `127`, issues the reads on `129`, `198` and `257`
/// and starts the theme on `308`, a vsync ahead of mode `3`.
///
/// REF: FUN_801D6704 (`0x801D71A0..0x801D72CC`)
pub fn seeking_ending_theme_vsyncs(reads: [u32; 3]) -> u16 {
    /// The score to the bank; the bank's first part to its rest, the first
    /// upload between; the second upload and the start.
    const GAPS: u32 = 1_000 + 7_000 + 7_000;
    whole_vsyncs(reads.iter().sum::<u32>() + GAPS)
}

/// Vsyncs a field init whose entry slice asked for the ending theme has left,
/// where [`field_init_track_settled`] let the slice run with `hold` left of a
/// door's poll: the theme's load ([`ENDING_THEME_LOAD_VSYNCS`]) stands in the
/// poll loop's place, of which `track_read` vsyncs are behind.
///
/// REF: FUN_801D6704 (`0x801D7190..0x801D72D0`)
pub fn ending_theme_hold_vsyncs(hold: u16, side_band: u16, track_read: u16) -> u16 {
    (hold + ENDING_THEME_LOAD_VSYNCS).saturating_sub(side_band + track_read)
}

/// Whether a field init with `hold` vsyncs of its load left has settled its
/// track: only the side-band bank's read is still to come (`side_band`,
/// [`DOOR_FIELD_INIT_SIDE_BAND_READ_VSYNCS`] or a seeking drive's
/// [`battle_return_side_band_vsyncs`]), so the entry script's install slice has
/// run and the track it named is attached.
pub fn field_init_track_settled(hold: u16, side_band: u16) -> bool {
    hold < side_band
}

/// Vsyncs the init spends from its streamed pack's return to the floor test,
/// with the drive idle: its MAN install and the set-up between
/// (`0x801D6C20..0x801D70E8`). Cycle-stamped on PCSX-Redux, `uru` ->
/// `urudre1` reaches the test `3.2` vsyncs behind the pack and `map01` ->
/// `town01` `2.7` behind it, the overlay read that door makes
/// ([`DOOR_FIELD_INIT_OVERLAY_SWAP_VSYNCS`]) aside.
pub const DOOR_FIELD_INIT_PAST_PACK_VSYNCS: u32 = 3;

/// Vsyncs of the field-menu overlay read a door's init makes when it crosses
/// between a kingdom world map and any other scene: `FUN_80025BA0`
/// (`0x801D70D8`) picks loader B's overlay `6` when the scene's world-map byte
/// `_DAT_8007B6A8` is set and `5` when it is clear, and reads it
/// (`FUN_8003EC70`, PROT 0900 / 0901, five sectors) only when loader B's
/// resident id `gp+0x934` is the other one. `map01` -> `town01` on PCSX-Redux
/// reads it from `0x801D70D8` to its pause in `14.0` vsyncs, the drive's
/// first-sector latency most of it; `uru` -> `urudre1` reads nothing there.
///
/// REF: FUN_80025BA0, FUN_8003EC70
pub const DOOR_FIELD_INIT_OVERLAY_SWAP_VSYNCS: u32 = 15;

/// Vsyncs the pack walk `FUN_8002541C` runs past the one its read's figure
/// carries ([`DoorFieldInit::pack_read_vsyncs`]). A list of TIMs is walked
/// inside that vsync (`town01`'s and `urudre1`'s packs return `1.1` vsyncs
/// behind the drive); a mesh pack is copied byte by byte
/// ([`PACK_WALK_COPY_CYCLES_PER_BYTE`]): `nilboa`'s `347476` bytes take `8.6`
/// vsyncs, and `map03` -> `nilboa` on PCSX-Redux holds mode `2` for `271`
/// vsyncs, `8` past the read alone.
///
/// REF: FUN_8002541C, FUN_8001F05C, FUN_8001A8B0
pub fn door_pack_walk_past_read_vsyncs(walk_cycles: u64) -> u32 {
    ((walk_cycles + PSX_VSYNC_CYCLES / 2) / PSX_VSYNC_CYCLES).saturating_sub(1) as u32
}

/// Vsyncs from a door's mode-`2` start to the end of the init's loads ahead
/// of its floor test: the counter zero (`zero`), the fixed `40`-sector read
/// the init issues there ([`BATTLE_RETURN_FIXED_READ_VSYNCS`]) with the
/// descriptor walk of the scene's main entry beside it, the idle the walk
/// leaves behind that read ([`battle_return_decode_idle_vsyncs`]), the
/// streamed pack (`FUN_8002541C(status >> 8)` at `0x801D6C18`, its read and
/// walk), the set-up past it ([`DOOR_FIELD_INIT_PAST_PACK_VSYNCS`]) and the
/// field-menu overlay's read where the door crosses a world map's edge
/// ([`DOOR_FIELD_INIT_OVERLAY_SWAP_VSYNCS`]).
///
/// Cycle-stamped on PCSX-Redux from the counter zero (`0x801D6A64`):
/// `uru` -> `urudre1` (`uru_field_run`, the `uru_p2_29` film) pauses the
/// fixed read at `28.0`, enters the pack read `3.6` behind it, reads
/// `urudre1`'s `168` sectors and walks them in `80.3` and reaches the floor
/// test at `115.0`, inside the floor; `map01` -> `town01`
/// (`s2_rimelm_town01`) pauses at `28.0`, enters the pack `9.2` behind it,
/// spends `86.0` on `town01`'s `180` sectors, reads the overlay and reaches
/// the test at `140.0`, past it.
///
/// REF: FUN_801D6704 (`0x801D6A64..0x801D70E8`), FUN_80020224, FUN_8002541C, FUN_80025BA0
pub fn door_field_init_loads_vsyncs(zero: u16, door: DoorFieldInit) -> u32 {
    let swap = if door.overlay_swap {
        DOOR_FIELD_INIT_OVERLAY_SWAP_VSYNCS
    } else {
        0
    };
    u32::from(zero)
        + u32::from(BATTLE_RETURN_FIXED_READ_VSYNCS)
        + battle_return_decode_idle_vsyncs(door.decode_steps)
        + door.pack_read_vsyncs
        + door_pack_walk_past_read_vsyncs(door.pack_walk_cycles)
        + DOOR_FIELD_INIT_PAST_PACK_VSYNCS
        + swap
}

/// Vsyncs a door's field init runs past its floor
/// (`floor_end`, the vsync of mode `2` the floor alone would end on): the
/// loads ahead of the floor test ([`door_field_init_loads_vsyncs`]) less the
/// floor, `0` where the floor hides them. The scenes whose packs are small
/// (`doman` `56` sectors, `balden2` `63`) and the doors that read no overlay
/// (`urudre1`'s `168`-sector pack) load under the floor.
///
/// REF: FUN_801D6704 (`0x801D6BF8..0x801D6C20`, `0x801D70D8`, `0x801D7110`), FUN_8002541C, FUN_800255B8
pub fn door_loads_overrun_vsyncs(zero: u16, door: DoorFieldInit, floor_end: u16) -> u16 {
    let end = door_field_init_loads_vsyncs(zero, door);
    u16::try_from(end.saturating_sub(u32::from(floor_end))).unwrap_or(u16::MAX)
}

/// Vsyncs from mode `2` to the init's counter zero, which its floor counts
/// from: the departing frame's step and a vsync, or behind a movie the field
/// overlay's read and the scene's main entry's
/// ([`DoorFieldInit::block_read_vsyncs`]).
///
/// REF: FUN_801D6704 (`0x801D6A54..0x801D6A68`), FUN_80020118
pub fn door_counter_zero_vsyncs(door: DoorFieldInit) -> u16 {
    if door.field_overlay_read {
        DOOR_FIELD_INIT_ZERO_PAST_MOVIE_VSYNCS
            .saturating_add(u16::try_from(door.block_read_vsyncs).unwrap_or(u16::MAX))
    } else {
        u16::from(door.departure_step.max(1)) + DOOR_FIELD_INIT_ZERO_PAST_STEP_VSYNCS
    }
}

/// Vsyncs of game mode `0x02` an ordinary door's field MAIN INIT reads,
/// from the first vsync of the mode to the last before mode `3`: the
/// departing frame's step and a vsync to the counter zero
/// ([`DOOR_FIELD_INIT_ZERO_PAST_STEP_VSYNCS`]), the floor
/// ([`FIELD_INIT_FLOOR_VSYNCS`]) or the loads past it
/// ([`door_loads_overrun_vsyncs`]), the source's close
/// ([`DOOR_FIELD_INIT_SOURCE_CLOSE_VSYNCS`]) and the poll's reads
/// ([`DOOR_FIELD_INIT_RELOAD_POLL_VSYNCS`],
/// [`DOOR_FIELD_INIT_KEPT_POLL_VSYNCS`]).
///
/// PCSX-Redux door hops, per-vsync: `juui1` -> `rugi` `240` (step `3`, no
/// source), `korb2` -> `doman` `242` (step `3`), `retockin` -> `jagaroom`
/// and `tunnela` -> `rayman2` `241` (step `2`), `map01` -> `town01` `256`
/// (step `2`, the pack past the floor), `map03` -> `son` `185` (step `3`,
/// kept), `kor` -> `koin2` and `balden` -> `balden2` `184` (step `2`,
/// kept).
///
/// REF: FUN_801D6704 (`0x801D6A64` the zero, `0x801D7110..0x801D713C` the floor, `0x801D7154..0x801D718C` the close, `0x801D72D4..0x801D731C` the BGM poll), FUN_800243F0
pub fn door_field_init_mode2_vsyncs(door: DoorFieldInit) -> u16 {
    if let (true, false, Some(reads)) = (door.field_overlay_read, door.seeking, door.pcsx) {
        return whole_vsyncs(movie_door_mode2_milli(door, reads));
    }
    let zero = door_counter_zero_vsyncs(door);
    let floor_end = zero + FIELD_INIT_FLOOR_VSYNCS;
    let floor_end = floor_end + door_loads_overrun_vsyncs(zero, door, floor_end);
    let (poll, _) = door_poll_vsyncs(door.keeps_music, door.seeking);
    let close = if door.source_open && !door.keeps_music {
        DOOR_FIELD_INIT_SOURCE_CLOSE_VSYNCS
    } else {
        0
    };
    door_player_pack_vsyncs(door) + floor_end + close + poll
}

/// Vsyncs a door's field init spends on the player pack ahead of its counter
/// zero: `0` where the pack is resident, [`DOOR_FIELD_INIT_PLAYER_PACK_VSYNCS`]
/// on PCSX-Redux, and on a drive that seeks the read
/// ([`DoorFieldInit::player_pack_seek`]) and the unpacking behind it, which
/// runs in the share of PCSX-Redux's time that the battle return's decode does.
///
/// Frame-stepped on Mednafen through the opening, `opurud` -> `map01` issues the
/// read `3` vsyncs into mode `2`, has the pack resident (`0x8007B9C4`) at `60`
/// and holds the mode for `254`: `12` past the `45` that PCSX-Redux takes,
/// where the head comes back from the scene's own block, `33 600` sectors away.
///
/// REF: FUN_801D6704, FUN_8001E890 (0x8001E900..0x8001E944)
pub fn door_player_pack_vsyncs(door: DoorFieldInit) -> u16 {
    if !door.player_pack_read {
        return 0;
    }
    let Some(read) = door.player_pack_seek else {
        return DOOR_FIELD_INIT_PLAYER_PACK_VSYNCS;
    };
    let unpack = u64::from(movie_door_gap::PLAYER_PACK_TAIL) * seeking_gap::DECODE_PER_MILLE / 1000;
    whole_vsyncs(read + unpack as u32)
}

/// The gaps between the reads of a field init behind a movie on PCSX-Redux,
/// in thousandths of a vsync: cycle-stamped at each `CdRead` and at the pause
/// that ends it on `town01` -> `town0b` (behind `MV2.STR`) and `garmel` ->
/// `map01`, which agree on each within a tenth of a vsync.
mod movie_door_gap {
    /// Mode `2` to the end of the field overlay's read.
    pub const OVERLAY_END: u32 = 40_720;
    /// The init's entry, a vblank, and `FUN_8001E890`'s read issued.
    pub const TO_PLAYER_PACK: u32 = 1_350;
    /// The player pack, `51` sectors, and the work behind it.
    pub const PLAYER_PACK: u32 = 32_430;
    pub const PLAYER_PACK_TAIL: u32 = 13_020;
    /// A wait that polls once a vblank returns this far past it.
    pub const POLL: u32 = 30;
    /// The main entry's walk past its decode ([`super::pcsx_gap::WALK`]) to
    /// the pack's read, as `town0b` has it. `map01` reads `4.3` and has no
    /// pack; its floor hides the figure.
    pub const TO_PACK: u32 = 1_670;
    /// From the main entry's walk, or the pack's, to the field-menu
    /// overlay's read, the read, and the floor test behind its poll.
    pub const SET_UP: u32 = 2_260;
    pub const MENU_OVERLAY: u32 = 14_030;
    /// The pack's return past its read and its walk's cycles.
    pub const PACK_TAIL: u32 = 160;
    /// The close of the outgoing source (`0x801D7154..0x801D718C`).
    pub const CLOSE: u32 = 2_980;
    /// A `105`-sector read of the poller's.
    pub const TRACK: u32 = 54_030;
    /// Between the track's read and the side-band bank's.
    pub const BETWEEN: u32 = 330;
    /// The last read's end to mode `3`'s store, which falls on a vblank.
    pub const TAIL: u32 = 170;
}

/// The length of mode `2` behind a movie on PCSX-Redux, in thousandths of a
/// vsync. The init makes every read itself there, one after another: the
/// field overlay, the player pack, the scene's main entry, the fixed
/// `40` sectors (beside the entry's walk), the pack, the field-menu overlay
/// and the poller's. Each rounded up to a vsync, the sum of seven stood two
/// vsyncs off.
///
/// REF: FUN_801D6704, FUN_8001E890, FUN_80020118, FUN_80020224, FUN_8002541C, FUN_80025BA0, FUN_800243F0
fn movie_door_mode2_milli(door: DoorFieldInit, reads: PcsxReturnReads) -> u32 {
    use movie_door_gap as gap;
    let polled = |t: u32| t.div_ceil(1000) * 1000 + gap::POLL;
    let block = gap::OVERLAY_END
        + gap::TO_PLAYER_PACK
        + gap::PLAYER_PACK
        + gap::PLAYER_PACK_TAIL
        + reads.block;
    let zero = polled(block);
    let decode = door.decode_steps * FIELD_INIT_DECODE_CYCLES_PER_STEP * 1000 / PSX_VSYNC_CYCLES;
    let walk = ((decode + pcsx_gap::WALK) as u32).max(pcsx_gap::FIXED);
    let pack = if reads.pack > 0 {
        let walk = (door.pack_walk_cycles * 1000 / PSX_VSYNC_CYCLES) as u32;
        gap::TO_PACK + reads.pack + walk + gap::PACK_TAIL
    } else {
        0
    };
    let loads = polled(zero + walk + pack + gap::SET_UP + gap::MENU_OVERLAY);
    let floor = loads.max(zero + u32::from(FIELD_INIT_FLOOR_VSYNCS) * 1000);
    let close = if door.source_open && !door.keeps_music {
        gap::CLOSE
    } else {
        0
    };
    let track = if door.keeps_music {
        0
    } else {
        gap::TRACK + gap::BETWEEN
    };
    let end = (floor + close + track + gap::TRACK + gap::TAIL).div_ceil(1000) * 1000;
    // Mode `3` is stored by the frame behind that vblank.
    end + 1_000
}

/// The field MAIN INIT hold of an ordinary door: the black ticks after the
/// tick that commits the door, [`door_field_init_mode2_vsyncs`] less that
/// tick. The commit tick is the first vsync of mode `2`, and the first tick
/// after the hold is the first of mode `3`, which opens a game frame at
/// once (`World::open_game_frame_after_field_init`).
pub fn door_field_init_hold_vsyncs(door: DoorFieldInit) -> u16 {
    door_field_init_mode2_vsyncs(door).saturating_sub(1)
}

/// What a battle return's field init reads, as the vsyncs each read holds
/// the drive on PCSX-Redux (the 2x drive's law, a read's first-sector
/// latency and its pause included).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BattleReturnReads {
    /// The scene's main entry, the block's `+3`.
    pub block_read_vsyncs: u32,
    /// The scene's streamed pack (`FUN_8002541C`), `0` for a scene that
    /// streams none.
    pub pack_read_vsyncs: u32,
    /// The BGM poller latches the track word without a read: the fight ran
    /// on the field's own score (battle sound set `-1`), so the track the
    /// scene asks for is the one still loaded.
    pub track_latched: bool,
    /// Instructions the LZS decoder `FUN_8001A55C` runs over the main
    /// entry's descriptors (`psx_lzs::decode_steps`), `0` where the entry is
    /// not known (a disc-free host): the init's decode then stands at
    /// [`BATTLE_RETURN_DECODE_VSYNCS`].
    pub decode_steps: u64,
    /// Cycles the pack walk `FUN_8002541C` spends dispatching the streamed
    /// pack's chunks after its read ([`battle_return_pack_walk_cycles`]), `0`
    /// where the pack is not known: its settle then stands at
    /// [`BATTLE_RETURN_PACK_SETTLE_VSYNCS`].
    pub pack_walk_cycles: u64,
    /// The init reads the player pack behind the overlay
    /// ([`PLAYER_PACK_READ_SETTLE_VSYNCS`]): the way back from a minigame,
    /// whose return warp zeroes the pack's residency word.
    pub player_pack_read: bool,
    /// The entry's and the pack's reads on PCSX-Redux in thousandths of a
    /// vsync. With them a fight's return is summed from cycle-stamped gaps
    /// ([`PcsxReturnReads`]); without, from the whole vsyncs above.
    pub pcsx: Option<PcsxReturnReads>,
    /// Vsyncs a frame ran on the way out of the fight, `0` where not known:
    /// [`BATTLE_RETURN_LEAD_STEP`] stands in ([`battle_return_lead_past_vsyncs`]).
    pub departing_step: u8,
    /// The same reads on a drive that takes time to seek (a console's,
    /// Mednafen's), or `None` for PCSX-Redux's, which answers a read's first
    /// sector in one time whatever the distance.
    pub seeking: Option<SeekingReturnReads>,
}

/// A battle return's reads on a drive that takes time to seek, each from its
/// command to the end of its pause, in thousandths of a vsync
/// (`legaia_engine_battle_vm::battle_cd_drive::seeking_read_cycles`). The
/// init reads out of five places of PROT that lie tens of thousands of sectors
/// apart, so five of its eight reads open on `16` to `26` vsyncs of sled
/// travel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SeekingReturnReads {
    /// The field overlay, PROT 0897.
    pub overlay: u32,
    /// The player pack, `0` where it is resident.
    pub player_pack: u32,
    /// The scene's main entry.
    pub block: u32,
    /// The fixed `40` sectors at the head of the scene's block.
    pub fixed: u32,
    /// The scene's streamed pack, `0` for a scene that streams none.
    pub pack: u32,
    /// The sound restore's `110` sectors.
    pub restore: u32,
    /// The sound restore's `5` sectors.
    pub restore_tail: u32,
    /// The poller's track, `0` where it latches.
    pub track: u32,
    /// The poller's side-band bank.
    pub side_band: u32,
}

/// The init's own work between its reads on a console's clock, in thousandths
/// of a vsync: the middle of the two frame-stepped Mednafen returns,
/// `rim_elm_gimard_seru_capture_after` and `noa_levelup_fight_pre`
/// (`scripts/mednafen/drive-timeline.py`), whose gaps agree within a vsync.
mod seeking_gap {
    /// Mode `2`'s store to the overlay's read (`2.0`, `2.3`).
    pub const LEAD: u32 = 2_200;
    /// The overlay to the main entry (`12.2`, `12.5`): PCSX-Redux's `17`.
    pub const OVERLAY: u32 = 12_300;
    /// The main entry to the fixed read (`0.8`, `0.7`).
    pub const BLOCK: u32 = 750;
    /// The pack to the sound restore beside the pack's walk (`3.1` in all).
    pub const PACK: u32 = 1_800;
    /// Between the sound restore's two reads (`4.4`, `4.8`): the bank's upload.
    pub const RESTORE: u32 = 4_600;
    /// The sound restore to the poller (`1.6`, `1.4`).
    pub const POLLER: u32 = 1_500;
    /// The track to the side-band bank (`3.4`, `4.5`).
    pub const TRACK: u32 = 3_900;
    /// The last read to mode `3` (`3.1`, `2.4`).
    pub const TAIL: u32 = 2_800;
    /// The decode's share of PCSX-Redux's price: the walk behind the main
    /// entry's read runs `24.8` and `27.1` vsyncs where PCSX-Redux's runs `36`
    /// and `39`.
    pub const DECODE_PER_MILLE: u64 = 690;
    /// The least the drive idles behind the fixed read.
    pub const DECODE_FLOOR: u32 = 2_500;
}

impl SeekingReturnReads {
    /// Thousandths of a vsync from the store of mode `2` to the end of the
    /// main entry's decode, where the init ramps the battle score.
    fn to_ramp(self, decode_steps: u64) -> u32 {
        use seeking_gap as gap;
        let behind = gap::BLOCK + self.fixed;
        let work = battle_return_decode_work_milli(decode_steps) * gap::DECODE_PER_MILLE / 1000;
        let idle = (work as u32).saturating_sub(behind).max(gap::DECODE_FLOOR);
        gap::LEAD + self.overlay + self.player_pack + gap::OVERLAY + self.block + behind + idle
    }

    /// Thousandths of a vsync from there to the store of mode `3`.
    fn past_ramp(self, pack_walk_cycles: u64) -> u32 {
        use seeking_gap as gap;
        let pack = if self.pack > 0 {
            self.pack + gap::PACK + (pack_walk_cycles * 1000 / PSX_VSYNC_CYCLES) as u32
        } else {
            0
        };
        let track = if self.track > 0 {
            self.track + gap::TRACK
        } else {
            0
        };
        pack + self.restore
            + gap::RESTORE
            + self.restore_tail
            + gap::POLLER
            + track
            + self.side_band
            + gap::TAIL
    }
}

/// A battle return's reads on PCSX-Redux, each from its command to the end of
/// its pause, in thousandths of a vsync.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PcsxReturnReads {
    /// The scene's main entry.
    pub block: u32,
    /// The scene's streamed pack, `0` for a scene that streams none.
    pub pack: u32,
}

/// The gaps between a battle return's reads on PCSX-Redux and the reads every
/// return makes, in thousandths of a vsync: cycle-stamped on eight returns at
/// each `CdRead` and at the pause that ends it. The reads of one length are
/// the drive's law (`legaia_engine_battle_vm::battle_cd_drive`).
mod pcsx_gap {
    /// The field overlay, `74` sectors.
    pub const OVERLAY: u32 = 41_650;
    /// The pacer's return behind the frame that ends each of the two leads
    /// ([`super::battle_return_lead_past_vsyncs`]), both together.
    pub const LEADS: u32 = 110;
    /// `FUN_80020118` to the main entry's read.
    pub const RELOCATION: u32 = 14_870;
    /// Behind the vblank that the wait for the main entry sees it on.
    pub const POLL: u32 = 200;
    /// The fixed `40` sectors, and the least the drive idles behind them.
    pub const FIXED: u32 = 28_960;
    /// The walk of the main entry beside its decode.
    pub const WALK: u64 = 5_720;
    /// The ramp to the pack's read; the pack's walk to the restore's.
    pub const PACK: u32 = 2_540;
    pub const PACK_TAIL: u32 = 1_780;
    /// The ramp to the sound restore where no pack stands between.
    pub const RESTORE_LEAD: u32 = 3_670;
    /// The sound restore: `110` sectors, a gap, `5` sectors.
    pub const RESTORE: u32 = 56_050 + 950 + 14_050;
    /// A `105`-sector block, the track's or the side band's.
    pub const TRACK: u32 = 54_050;
    /// The restore to the poller's one read, and that read to mode `3`.
    pub const LATCHED: u32 = 720 + 950;
    /// The same where it makes two, with the gap between them.
    pub const TWO: u32 = 1_700 + 1_660 + 700;
}

impl PcsxReturnReads {
    /// Thousandths of a vsync from the store of mode `2` to the end of the
    /// main entry's decode.
    fn to_ramp(self, decode_steps: u64, departing_step: u8) -> u32 {
        use pcsx_gap as gap;
        let lead = u32::from(departing_step.max(BATTLE_RETURN_LEAD_STEP)) * 2_000;
        let read = gap::RELOCATION + self.block;
        let seen = read.saturating_sub(gap::POLL).div_ceil(1000) * 1000 + gap::POLL;
        let decode = decode_steps * FIELD_INIT_DECODE_CYCLES_PER_STEP * 1000 / PSX_VSYNC_CYCLES;
        let work = ((decode + gap::WALK) as u32).max(gap::FIXED);
        lead + gap::LEADS + gap::OVERLAY + seen + work
    }

    /// Thousandths of a vsync from there to the store of mode `3`.
    fn past_ramp(self, pack_walk_cycles: u64, track_latched: bool) -> u32 {
        use pcsx_gap as gap;
        let lead = if self.pack > 0 {
            let walk = (pack_walk_cycles * 1000 / PSX_VSYNC_CYCLES) as u32;
            gap::PACK + self.pack + walk + gap::PACK_TAIL
        } else {
            gap::RESTORE_LEAD
        };
        let poller = if track_latched {
            gap::LATCHED + gap::TRACK
        } else {
            gap::TWO + 2 * gap::TRACK
        };
        lead + gap::RESTORE + poller
    }
}

/// The nearest whole vsync.
fn whole_vsyncs(milli: u32) -> u16 {
    u16::try_from((milli + 500) / 1000).unwrap_or(u16::MAX)
}

/// Vsyncs from a battle return's first mode-`2` vsync to the end of the field
/// overlay's read (PROT 0897, `74` sectors, `FUN_8003EBE4(2)`): every
/// cd-traced return reads it over vsyncs `1..42`.
pub const BATTLE_RETURN_OVERLAY_VSYNCS: u16 = 42;

/// Vsyncs between the overlay's read and the scene block's: the overlay's
/// relocation and the init's set-up. `17` or `18` on every traced return.
pub const BATTLE_RETURN_OVERLAY_SETTLE_VSYNCS: u16 = 17;

/// The departing frame step [`BATTLE_RETURN_OVERLAY_SETTLE_VSYNCS`] holds for.
pub const BATTLE_RETURN_LEAD_STEP: u8 = 2;

/// Vsyncs a return's field init opens later for the step its fight left on.
/// Two frames of that step stand ahead of the scene's reads: the one that
/// stores mode `2`, before the overlay's read is issued (`2.03` and `2.07`
/// vsyncs at step two, `3.06` at three), and the one the overlay's read ends
/// in, before `FUN_80020118` runs (`2.04` to `2.09`, `3.06`).
pub fn battle_return_lead_past_vsyncs(departing_step: u8) -> u32 {
    2 * u32::from(departing_step.saturating_sub(BATTLE_RETURN_LEAD_STEP))
}

/// Vsyncs of the fixed `40`-sector read behind the scene's main entry, the
/// vsync between the two included.
pub const BATTLE_RETURN_FIXED_READ_VSYNCS: u16 = 29;

/// Vsyncs the init spends between its scene reads and the sound restore with
/// the drive idle where the main entry's decode is not known: the middle of
/// the traced range (`4` on `jou` to `17` on `garmel`).
/// [`battle_return_decode_idle_vsyncs`] reads it off the entry.
pub const BATTLE_RETURN_DECODE_VSYNCS: u16 = 10;

/// PCSX-Redux cycles an instruction of the LZS decoder (the interpreter's
/// two a step).
pub const FIELD_INIT_DECODE_CYCLES_PER_STEP: u64 = 2;

/// Vsyncs of the init's work from the main entry's read to the sound
/// restore beside its LZS decode, in thousandths: the descriptor walk's
/// other handlers and the init's set-up. Over seven `--cd-trace` returns
/// (`town0b`, `map01`, `garmel`, `rikuroa`, `ropeway`, `rugi`, `korb3`)
/// the idle behind the fixed read is the decode plus `7.9` to `10.7`
/// vsyncs, less the fixed read's [`BATTLE_RETURN_FIXED_READ_VSYNCS`].
pub const BATTLE_RETURN_INIT_REST_MILLI: u64 = 9_250;

/// The fewest vsyncs the drive idles behind the fixed read: a scene whose
/// decode ends inside that read (`jou`, `16` vsyncs of decode) still idles
/// `4`.
pub const BATTLE_RETURN_DECODE_FLOOR_VSYNCS: u16 = 4;

/// PCSX-Redux's CPU cycles a vsync (NTSC, `33_868_800 / 60`).
const PSX_VSYNC_CYCLES: u64 = 33_868_800 / 60;

/// Vsyncs the drive idles between the fixed `40`-sector read and the next
/// read of a battle return's field init: the init's descriptor walk
/// (`FUN_80020224` from `FUN_801D6704` at `0x801D6B0C`) decodes every asset
/// of the scene's main entry through `FUN_8001A55C` while that read runs, and
/// issues the next read once the walk is done. The decode is the scene's
/// share: it is the decoder's own instruction count ([`BattleReturnReads::decode_steps`]),
/// `16` to `36` vsyncs over the traced scenes, and the rest of the walk is
/// [`BATTLE_RETURN_INIT_REST_MILLI`]. Against the traces (idle behind the
/// fixed read, measured / modelled): `town0b` `7` / `8`, `map01` `10` / `9`,
/// `garmel` `17` / `16`, `rikuroa` `13` / `13`, `ropeway` `8` / `9`, `jou`
/// `4` / `4`, `rugi` `16` / `15`, `korb3` `6` / `7`, where one flat
/// [`BATTLE_RETURN_DECODE_VSYNCS`] read them `-7..+6` off.
///
/// REF: FUN_8001A55C, FUN_80020224
pub fn battle_return_decode_idle_vsyncs(decode_steps: u64) -> u32 {
    if decode_steps == 0 {
        return u32::from(BATTLE_RETURN_DECODE_VSYNCS);
    }
    let work_milli = battle_return_decode_work_milli(decode_steps);
    let idle =
        (work_milli.saturating_sub(u64::from(BATTLE_RETURN_FIXED_READ_VSYNCS) * 1000) + 500) / 1000;
    (idle as u32).max(u32::from(BATTLE_RETURN_DECODE_FLOOR_VSYNCS))
}

/// The init's walk over the main entry on PCSX-Redux, in thousandths of a
/// vsync: the decode and the rest of the walk, or the fixed read and the middle
/// idle where the entry is not known.
fn battle_return_decode_work_milli(decode_steps: u64) -> u64 {
    if decode_steps == 0 {
        return u64::from(BATTLE_RETURN_FIXED_READ_VSYNCS + BATTLE_RETURN_DECODE_VSYNCS) * 1000;
    }
    decode_steps * FIELD_INIT_DECODE_CYCLES_PER_STEP * 1000 / PSX_VSYNC_CYCLES
        + BATTLE_RETURN_INIT_REST_MILLI
}

/// Vsyncs the drive idles behind a streamed pack's read where the pack is
/// not known (a disc-free host): the middle of the three traced returns that
/// read one (`town0b`, `rikuroa`, `ropeway` idle `2`, `6` and `8` there, a
/// texture list, a scene bundle and a mesh pack).
/// [`battle_return_pack_settle_vsyncs`] reads it off the pack.
pub const BATTLE_RETURN_PACK_SETTLE_VSYNCS: u16 = 5;

/// PCSX-Redux cycles a byte of the pack walk's raw copy `FUN_8001A8B0`: its
/// loop is six instructions a byte (`lbu`, two `addiu`, `sb`, `bne` and the
/// delay slot's `addiu`, `0x8001A8BC..0x8001A8D0`) with two data accesses, at
/// the interpreter's two cycles an instruction and one an access.
pub const PACK_WALK_COPY_CYCLES_PER_BYTE: u64 = 14;

/// PCSX-Redux cycles a byte of a TIM chunk's upload: the walk hands each TIM
/// to `FUN_800198E0` (`LoadImage`) with a `DrawSync` either side, so the
/// transfer, not the CPU, sets its length. Fitted on `town0b`'s list, the
/// only traced pack of TIMs: `97` TIMs, `370664` bytes, a `1.3`-vsync walk.
pub const PACK_WALK_TIM_CYCLES_PER_BYTE: u64 = 2;

/// Cycles the pack walk `FUN_8002541C` (mode `0x14`) spends on a streamed
/// pack's chunks after its read: each `[type << 24 | size]` chunk goes to the
/// dispatcher `FUN_8001F05C` raw (`a3 = 1`, `0x80025564..0x80025568`), which
/// uploads a TIM (types `0` and `1`) and copies any other body byte by byte
/// through `FUN_8001A8B0`; the walk steps `size >> 2` words past the header
/// and stops on a zero size (`0x8002556C..0x80025588`). Breakpoints on the
/// walk read `1.3` vsyncs on `town0b`'s TIM list, `5.0` on `rikuroa`'s bundle
/// (`185480` bytes copied, `4.6` priced) and `7.2` on `ropeway`'s TMD pack
/// (`259284` bytes, `6.4` priced, the `118` TMDs' set-up `FUN_80026B4C` not
/// counted).
///
/// REF: FUN_8002541C, FUN_8001F05C, FUN_8001A8B0, FUN_800198E0
pub fn battle_return_pack_walk_cycles(pack: &[u8]) -> u64 {
    let mut at = 0usize;
    let mut cycles = 0u64;
    while let Some(word) = pack.get(at..at + 4) {
        let word = u32::from_le_bytes([word[0], word[1], word[2], word[3]]);
        let size = word & 0x00FF_FFFF;
        if size == 0 {
            break;
        }
        let per_byte = if word >> 24 <= 1 {
            PACK_WALK_TIM_CYCLES_PER_BYTE
        } else {
            PACK_WALK_COPY_CYCLES_PER_BYTE
        };
        cycles += u64::from(size) * per_byte;
        at += 4 + (size as usize & !3);
    }
    cycles
}

/// Vsyncs a streamed pack's settle adds behind its read: the walk
/// ([`battle_return_pack_walk_cycles`]) to the nearest vsync, the next read
/// going out about half a vsync behind it; [`BATTLE_RETURN_PACK_SETTLE_VSYNCS`]
/// where the pack is not known. Against the films (mode `2`, retail / model):
/// `town0b` `424` / `425`, `rikuroa` `424` / `423`, `ropeway` `429` / `429`,
/// where the flat settle read `429`, `423` and `428`.
pub fn battle_return_pack_settle_vsyncs(walk_cycles: u64) -> u32 {
    if walk_cycles == 0 {
        return u32::from(BATTLE_RETURN_PACK_SETTLE_VSYNCS);
    }
    ((walk_cycles + PSX_VSYNC_CYCLES / 2) / PSX_VSYNC_CYCLES) as u32
}

/// Vsyncs of the sound restore: a `110`-sector read and a `5`-sector one,
/// from the first's command to the track read's (`72` or `73` on every
/// traced return). The title's CARD INIT opens on the same pair.
pub const BATTLE_RETURN_SOUND_RESTORE_VSYNCS: u16 = 73;

/// Vsyncs of one of the BGM poller's `0x34800`-byte reads (`105` sectors,
/// `54` vsyncs) and the vsync to the next command.
pub const BATTLE_RETURN_TRACK_READ_VSYNCS: u16 = 55;

/// Vsyncs a battle's way back to the field holds in game mode `0x02`.
///
/// The return's field init (`_DAT_8007B8B8 == 2`) waits on no floor (the
/// `0x7E` loop is gated on that word being zero, `0x801D70E8..0x801D70F4`,
/// and on the dev word `_DAT_8007B868`, `0x801D70FC..0x801D7104`): its
/// length is its reads. A `--cd-trace` film of eight PCSX-Redux battle ends
/// reads the same sequence on each: the field overlay, the scene's main
/// entry, a fixed `40` sectors, the scene's pack where it streams one, the
/// sound restore, and the poller's track and side-band reads.
///
/// The poller reads the track only when the scene's slot is not the loaded
/// one, and on a return it latches the slot without a read when the battle
/// sound set `_DAT_8007B880` is negative (`0x80024524..0x8002456C`): a fight
/// on the field's own score reads one `0x34800` block, any other two.
///
/// Where the reads are known to the sector ([`BattleReturnReads::pcsx`]) the
/// length is the sum of the reads and of the gaps between them, each
/// cycle-stamped on eight returns; `a_return_on_pcsx_redux_is_its_reads_and_gaps`
/// holds them. The widest miss is `gaza2`'s, two vsyncs. The whole-vsync sum
/// stands where they are not, and for the way back from a minigame.
///
/// On a drive that takes time to seek ([`BattleReturnReads::seeking`]) the same
/// init runs `53` and `59` vsyncs longer: frame-stepped on Mednafen, mode `2`
/// holds `477` vsyncs on `town0b` and `405` on `map01`.
///
/// REF: FUN_801D6704 (the return arm), FUN_800243F0 (`0x80024518..0x80024590`, the track latch)
pub fn battle_return_mode2_vsyncs(reads: BattleReturnReads) -> u16 {
    if let Some(drive) = reads.seeking {
        return whole_vsyncs(
            drive.to_ramp(reads.decode_steps)
                + battle_return_lead_past_vsyncs(reads.departing_step) * 1000
                + drive.past_ramp(reads.pack_walk_cycles),
        );
    }
    if let Some(drive) = reads.pcsx.filter(|_| !reads.player_pack_read) {
        return whole_vsyncs(
            drive.to_ramp(reads.decode_steps, reads.departing_step)
                + drive.past_ramp(reads.pack_walk_cycles, reads.track_latched),
        );
    }
    let pack = if reads.pack_read_vsyncs > 0 {
        reads
            .pack_read_vsyncs
            .saturating_add(battle_return_pack_settle_vsyncs(reads.pack_walk_cycles))
    } else {
        0
    };
    let tracks = if reads.track_latched { 1 } else { 2 };
    let settle = if reads.player_pack_read {
        PLAYER_PACK_READ_SETTLE_VSYNCS
    } else {
        BATTLE_RETURN_OVERLAY_SETTLE_VSYNCS
    };
    let total = u32::from(BATTLE_RETURN_OVERLAY_VSYNCS)
        + u32::from(settle)
        + battle_return_lead_past_vsyncs(reads.departing_step)
        + reads.block_read_vsyncs
        + u32::from(BATTLE_RETURN_FIXED_READ_VSYNCS)
        + battle_return_decode_idle_vsyncs(reads.decode_steps)
        + pack
        + u32::from(BATTLE_RETURN_SOUND_RESTORE_VSYNCS)
        + tracks * u32::from(BATTLE_RETURN_TRACK_READ_VSYNCS)
        + 1;
    u16::try_from(total).unwrap_or(u16::MAX)
}

/// [`battle_return_mode2_vsyncs`] as the hold a battle's return arms, in the
/// retail-faithful mode only (`skip_load_holds` off).
pub fn battle_return_hold_vsyncs(skip_load_holds: bool, reads: BattleReturnReads) -> u16 {
    if skip_load_holds {
        0
    } else {
        battle_return_mode2_vsyncs(reads)
    }
}

/// Vsyncs of a battle return's load left when its field init starts the
/// battle score's decrescendo (`FUN_80062004(source, level, 0xB4)`): the call
/// stands at `0x801D6B7C`, behind the descriptor walk of the scene's main
/// entry (`FUN_80020224` at `0x801D6B0C`) and ahead of the streamed pack
/// (`FUN_8002541C` at `0x801D6C18`), so the pack, the sound restore and the
/// poller's reads are still to come. From mode `2`, retail / model: `teien`
/// `121` / `122`, `town0b` `151` / `153`; a wipe on `jou` `167` / `170`.
///
/// REF: FUN_801D6704 (`0x801D6B30..0x801D6B80`)
pub fn battle_return_ramp_left_vsyncs(reads: BattleReturnReads) -> u16 {
    if let Some(drive) = reads.seeking {
        let milli = drive.past_ramp(reads.pack_walk_cycles);
        return u16::try_from((milli + 500) / 1000).unwrap_or(u16::MAX);
    }
    if let Some(drive) = reads.pcsx.filter(|_| !reads.player_pack_read) {
        return whole_vsyncs(drive.past_ramp(reads.pack_walk_cycles, reads.track_latched));
    }
    let pack = if reads.pack_read_vsyncs > 0 {
        reads
            .pack_read_vsyncs
            .saturating_add(battle_return_pack_settle_vsyncs(reads.pack_walk_cycles))
    } else {
        0
    };
    let tracks = if reads.track_latched { 1 } else { 2 };
    let left = pack
        + u32::from(BATTLE_RETURN_SOUND_RESTORE_VSYNCS)
        + tracks * u32::from(BATTLE_RETURN_TRACK_READ_VSYNCS)
        + 1;
    u16::try_from(left).unwrap_or(u16::MAX)
}

/// Vsyncs of a battle return's load left once the poller has attached the
/// field's track: the side-band bank's read
/// ([`field_init_track_settled`]).
pub fn battle_return_side_band_vsyncs(reads: BattleReturnReads) -> u16 {
    match reads.seeking {
        Some(drive) => {
            let milli = drive.side_band + seeking_gap::TAIL;
            u16::try_from((milli + 500) / 1000).unwrap_or(u16::MAX)
        }
        None => DOOR_FIELD_INIT_SIDE_BAND_READ_VSYNCS,
    }
}

/// Ticks the battle return's field init asks the battle score's decrescendo
/// to run over (`li a2,0xb4` into `FUN_80062004`).
pub const BATTLE_RETURN_DECRESCENDO_TICKS: i32 = 0xB4;

/// Vsyncs a warp-arm field init spends between the overlay's read and the
/// scene's main entry where the player pack is not resident, against
/// [`BATTLE_RETURN_OVERLAY_SETTLE_VSYNCS`] where it is: the `51`-sector read
/// two vsyncs behind the overlay's (`33` vsyncs) and `13` idle behind it.
/// A party wipe's init and the way back from a minigame both read it; the
/// return warp zeroes the residency word itself (`FUN_80026018`,
/// `sw v1,-0x4748(at)` / `sw zero,-0x463c(at)` at `0x80026094..0x800260A0`).
///
/// Mode `0x02` on three minigame exits on PCSX-Redux, retail / model: the
/// pond into `map02` `363` / `362`, the slot machine into `koin1` `351` /
/// `350`, the dance into `koin3` `362` / `361`. The last two latch the track
/// ([`BattleReturnReads::track_latched`]): the entry script parks the word.
///
/// REF: FUN_80026018, FUN_8001E890
pub const PLAYER_PACK_READ_SETTLE_VSYNCS: u16 = 48;

/// Vsyncs of game mode `0x16`, CARD INIT, behind a party wipe: the sound
/// restore's pair, then `33`, `74` (the menu overlay, PROT 0899) and `110`
/// sectors, the drive never idle for more than five vsyncs.
pub const PARTY_WIPE_CARD_INIT_VSYNCS: u16 = 204;

/// Vsyncs of game mode `0x17` before the title's first drawn frame: the
/// title tick's `Init` reads `73` sectors (`41` vsyncs) and the white wash
/// opens three vsyncs behind the read.
pub const PARTY_WIPE_TITLE_INIT_VSYNCS: u16 = 45;

/// Vsyncs from a party wipe's battle exit to the title's first frame, in the
/// retail-faithful mode only (`skip_load_holds` off); otherwise the title
/// opens on the next frame.
///
/// The wipe's battle exit stores mode `2` like any other, and the field init
/// runs its scene reads before MAIN INIT's gate turns the mode to CARD INIT
/// (`0x8003B5D0`): the init skips its sound restore and its BGM poll
/// (`0x801D72DC`). A `--cd-trace` film of a wipe on `map01` reads mode `2`
/// for `193` vsyncs (the overlay, `51` sectors, the scene's `129`, the fixed
/// `40`), mode `0x16` for `204` and the title's wash `45` vsyncs into mode
/// `0x17`: `442` vsyncs of black.
///
/// REF: FUN_8003AEB0 (`0x8003B5D0`), FUN_801D6704 (`0x801D72DC`, `0x801D7474`)
pub fn party_wipe_hold_vsyncs(skip_load_holds: bool, reads: BattleReturnReads) -> u16 {
    if skip_load_holds {
        return 1;
    }
    let pack = if reads.pack_read_vsyncs > 0 {
        reads
            .pack_read_vsyncs
            .saturating_add(battle_return_pack_settle_vsyncs(reads.pack_walk_cycles))
    } else {
        0
    };
    let mode2 = u32::from(BATTLE_RETURN_OVERLAY_VSYNCS)
        + u32::from(PLAYER_PACK_READ_SETTLE_VSYNCS)
        + reads.block_read_vsyncs
        + u32::from(BATTLE_RETURN_FIXED_READ_VSYNCS)
        + battle_return_decode_idle_vsyncs(reads.decode_steps)
        + pack;
    let total =
        mode2 + u32::from(PARTY_WIPE_CARD_INIT_VSYNCS) + u32::from(PARTY_WIPE_TITLE_INIT_VSYNCS);
    u16::try_from(total).unwrap_or(u16::MAX)
}

/// What the sound does on a vsync of a party wipe's load
/// ([`party_wipe_audio_step`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartyWipeAudio {
    /// The field init ramps the battle source down
    /// ([`BATTLE_RETURN_DECRESCENDO_TICKS`]).
    Decrescendo,
    /// MAIN INIT's wipe arm stops the field source (`FUN_800266E0(0x8007052C)`
    /// at `0x8003B5EC`): the score of a fight that kept the field's.
    StopFieldSource,
    /// CARD INIT closes both sources.
    Close,
    /// The title theme starts from its head, with game mode `0x17`.
    TitleTheme,
}

/// The sound of a party wipe's load with `left` vsyncs of its hold to run.
///
/// `battle_jou_party_wipe_results_retail` on PCSX-Redux, from the mode-`2`
/// store: the battle score plays on at full, its `0xB4` ramp starts at `167`,
/// mode `0x16` is stored at `169`, both sources close at `244` with the score
/// at `31`, nothing sounds for `128` vsyncs and the title theme opens at
/// `373` with mode `0x17`, [`PARTY_WIPE_TITLE_INIT_VSYNCS`] ahead of the
/// title's first frame.
///
/// REF: FUN_801D6704 (`0x801D6B7C`), FUN_8003AEB0 (`0x8003B5EC`)
pub fn party_wipe_audio_step(left: u16) -> Option<PartyWipeAudio> {
    const CARD_INIT: u16 = PARTY_WIPE_CARD_INIT_VSYNCS + PARTY_WIPE_TITLE_INIT_VSYNCS;
    const RAMP: u16 = CARD_INIT + 2;
    const CLOSE: u16 = CARD_INIT - 75;
    match left {
        RAMP => Some(PartyWipeAudio::Decrescendo),
        CARD_INIT => Some(PartyWipeAudio::StopFieldSource),
        CLOSE => Some(PartyWipeAudio::Close),
        PARTY_WIPE_TITLE_INIT_VSYNCS => Some(PartyWipeAudio::TitleTheme),
        _ => None,
    }
}

/// The field MAIN INIT hold a committed scene change arms: the credits
/// chain's [`CREDITS_FIELD_INIT_HOLD_VSYNCS`] whenever the credits latch is
/// up, an ordinary door's [`door_field_init_hold_vsyncs`] only when the
/// port's load-hold skip is off (the retail-faithful mode), and none
/// otherwise - the port's loads are instant.
pub fn field_init_hold_vsyncs(
    credits_latch: bool,
    skip_load_holds: bool,
    door: DoorFieldInit,
) -> u16 {
    if credits_latch {
        // The committing tick is the mode's first vsync, as a door's is.
        CREDITS_FIELD_INIT_HOLD_VSYNCS - 1
    } else if skip_load_holds {
        0
    } else {
        door_field_init_hold_vsyncs(door)
    }
}

/// Retail's sound slot for the two-part track: the `0x80091508 + slot * 12`
/// table row `FUN_8001E54C` installs into and the `0x8007051C + slot * 16`
/// sequence record `FUN_80026478` starts. Its VAB id is `10` and its SPU base
/// is slot 0's (`0x800917B0[10] == 0x800917B0[0] == 0x1010` in every ending
/// state), so the instruments overwrite the resident banks below `0x6C810`.
pub const FIELD_BGM_TWO_PART_SOUND_SLOT: u32 = 10;

/// What the initialiser decides about BGM for this scene entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldBgmPlan {
    /// The resolved slot written to `_DAT_8007BAB8`.
    pub slot: u32,
    /// `true` when the resolved slot equals the slot already playing
    /// (`_DAT_8007BA9C`) - the latch `_DAT_8007BAD0` the wait barrier and the
    /// per-frame director read to avoid restarting the same track.
    pub already_playing: bool,
    /// `Some` when this entry must load the two-part track's streams.
    pub two_part_streams: Option<[u32; 2]>,
}

/// Resolve the BGM slot + the two-part load for a field entry.
///
/// PORT: FUN_801D6704 (`0x801d7050..0x801d70dc` and the two-part arm at
/// `0x801d7190..0x801d72d0`).
///
/// `bgm_id` is `_DAT_8007BAC8`, `seq_base` is `_DAT_80084540` (seeded earlier
/// in the same initialiser from `_DAT_8007B768` when that is non-negative),
/// `playing_slot` is `_DAT_8007BA9C`, and `two_part_latched` is the one-shot
/// `_DAT_8007B9B8` that stops the two-part streams being re-read on a second
/// entry to the same scene.
///
/// The relative form (`bgm_id < 0x7D0`) is `bgm_id + seq_base + 6`; the direct
/// form passes the id through. This is the same id space
/// [`crate::music_labels`] resolves - global id `2000 + i` is `music_01`
/// track `i`, and `0x7D0` is exactly `2000`, so "below 2000" *is* "not a
/// global track id".
///
/// ## The two-part arm, read off the disassembly
///
/// With `_DAT_8007BAC8 == 0x814` and the latch clear the arm sets the latch
/// (delay slot at `0x801D71CC`), detaches and closes the BGM record
/// `0x8007052C` (`FUN_800266E0` / `FUN_80026520`), then stages **one track on
/// sound slot 10**: `FUN_8001FC00(0x428, ..)` reads the score into the
/// streaming buffer `*0x8007B85C` and `FUN_8001E54C(10, ..)` installs its
/// type-2 chunk as slot 10's SEQ; `FUN_8001FC00(0x422, ..)` reads the bank
/// and the same walker opens its VAB head and sends the first `0x39800`
/// bytes of body; a second read of `0x422` in append mode and
/// `FUN_8002630C(slot10 head, .., vab 10, 1, size)` send the remainder -
/// the body is larger than the buffer, which is what "two part" is. Then
/// `FUN_80026478(0x800705BC)` starts the sequence and `_DAT_8007BA9C` takes
/// `_DAT_8007BAB8`, so the ordinary resolver `FUN_800243F0` sees the track
/// as loaded and never fetches `0x814`'s own bank slot (raw `990 + 68`,
/// extraction `1056` - the same instruments, no score).
///
/// So the arm is not a sound-effect load: it *is* the credits music. The
/// ending save states confirm it (`ending_banner_mask_closed` and the other
/// `edteien` / `edbylon` states): slot 10's sequence record is open (`+8`
/// = 1, VAB id `+0xC` = 10) while the BGM record is closed, its sequence
/// buffer holds extraction `1062`'s SEQ chunk byte for byte, the sounding
/// SPU voices start inside the region slot 10's bank was sent to, and every
/// program change in the score names a program only `1056` defines.
///
/// The one-shot gates more than the read: with `_DAT_8007B9B8` set the
/// initialiser branches from `0x801D7198` straight past the BGM wait barrier
/// (`0x801D72D4..0x801D7320`, the `FUN_800243F0` loop) as well, so a field
/// entry after the credits track has been staged never waits on the resolver.
///
/// The engine's side is [`two_part_bgm_stream`], reached from
/// `SceneHost::music_bank_entry_bytes` on every start of this id, so both
/// play hosts stage the pair through their ordinary owned-VAB path. The slot
/// arithmetic is the engine's `SceneAssets` / [`crate::music_labels`]
/// resolution; the latch is the BGM directors' same-track suppression.
pub fn field_bgm_plan(
    bgm_id: u32,
    seq_base: u32,
    playing_slot: u32,
    two_part_latched: bool,
) -> FieldBgmPlan {
    let slot = if bgm_id < FIELD_BGM_DIRECT_ID_MIN {
        bgm_id
            .wrapping_add(seq_base)
            .wrapping_add(FIELD_BGM_BASE_BIAS)
    } else {
        bgm_id
    };
    FieldBgmPlan {
        slot,
        already_playing: slot == playing_slot,
        two_part_streams: (!two_part_latched && bgm_id == FIELD_BGM_TWO_PART_ID)
            .then_some(FIELD_BGM_TWO_PART_STREAMS),
    }
}

/// Length of a DATA_FIELD chunk list up to (not including) its zero-length
/// terminator - the walk `FUN_8001E54C` makes (`u32` header, low 24 bits the
/// payload length, payload padded to a word). `None` when a header runs off
/// the buffer.
fn chunk_list_len(stream: &[u8]) -> Option<usize> {
    let mut at = 0usize;
    loop {
        let Some(h) = stream.get(at..at + 4) else {
            // No terminator before the end: the list is the whole buffer.
            return (at == stream.len()).then_some(at);
        };
        let len = (u32::from_le_bytes([h[0], h[1], h[2], h[3]]) & 0x00FF_FFFF) as usize;
        if len == 0 {
            return Some(at);
        }
        let next = at + 4 + len.div_ceil(4) * 4;
        if next > stream.len() {
            return None;
        }
        at = next;
    }
}

/// The two-part track as one owned-VAB install stream: the score's chunk
/// list (`seq_stream`, extraction `1062`), then the bank's (`vab_stream`,
/// extraction `1056`), then a terminator.
///
/// PORT: FUN_801D6704 (`0x801d71b0..0x801d72d0`: the two reads into sound
/// slot 10 and the start of its sequence - see [`field_bgm_plan`]).
///
/// The score goes first, as retail reads it, and for the same reason the
/// walker needs it there: the bank's body is a type-3 chunk, and
/// `FUN_8001E54C` ends its walk on a type-3 chunk (the arm at `0x8001E7C0`
/// clears the loop flag `s7`), so nothing after the body is ever installed.
/// Retail then sends the rest of the body in a second transfer because its
/// streaming buffer is `0x39800` bytes; the engine has the whole entry in
/// hand, so that split does not survive - only which bank plays which score
/// does. `None` when either stream is not a well-formed chunk list.
pub fn two_part_bgm_stream(seq_stream: &[u8], vab_stream: &[u8]) -> Option<Vec<u8>> {
    let seq = &seq_stream[..chunk_list_len(seq_stream)?];
    let vab = &vab_stream[..chunk_list_len(vab_stream)?];
    if vab.is_empty() || seq.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(vab.len() + seq.len() + 4);
    out.extend_from_slice(seq);
    out.extend_from_slice(vab);
    out.extend_from_slice(&[0; 4]);
    Some(out)
}

/// Bytes of GPU primitive buffer per parsed scene TMD.
pub const FIELD_PRIM_BUFFER_BYTES_PER_TMD: u32 = 1 << 10;

/// The fixed primitive-buffer request the cutscene-ish arm makes instead of
/// scaling with the TMD count.
pub const FIELD_PRIM_BUFFER_FIXED: u32 = 0x2800;

/// Primitive-buffer size the initialiser asks `FUN_8001E3B8` for.
///
/// PORT: FUN_801D6704 (`0x801d73e0..0x801d7434`).
///
/// `tmd_count` is the MAN decoder's return (`FUN_8003AEB0`, printed by the
/// initialiser's own `tmds: %d` trace). `fixed` is the both-flags-set case
/// (`_DAT_8007B868 != 0` **and** `_DAT_8007B8BE != 0`), which also installs
/// the alternate double-buffer addresses; every other combination scales with
/// the TMD count. Retail encodes the scale as `(count << 16) >> 6`, i.e. 1 KB
/// per TMD on the sign-extended `s16` count.
///
/// REPLACED-BY: `engine-render`'s wgpu draw lists, where the backend owns
/// the allocation.
///
/// The engine allocates no GPU primitive buffer at all. Retail sizes one arena
/// up front because the PSX ordering table is a fixed block the frame builder
/// fills; a draw list is grown by the backend, so there is no consumer for a
/// byte count and no `FUN_8001E3B8` counterpart to hand it to. The kernel is
/// kept because the **ratio** is a fidelity datum - it says a retail scene
/// budgets 1 KB of primitive space per parsed TMD - which a future
/// faithful-mode arena would need; that arena would be a second allocator,
/// not a caller this one is waiting for.
pub fn field_prim_buffer_bytes(tmd_count: i16, fixed: bool) -> u32 {
    if fixed {
        FIELD_PRIM_BUFFER_FIXED
    } else {
        ((i32::from(tmd_count) << 16) >> 6) as u32
    }
}

/// Total bytes of the per-scene actor work buffer the initialiser allocates.
pub const FIELD_ACTOR_WORK_BYTES: usize = 0x824;

/// Slot count written to the work buffer's `+0x2` header word.
pub const FIELD_ACTOR_WORK_SLOTS: u16 = 0x50;

/// Stride of one work-buffer slot - the initialiser's clear loop steps by this
/// while zeroing each slot's `+0xA9` byte.
pub const FIELD_ACTOR_WORK_STRIDE: usize = 0x18;

/// Number of per-list actor sweeps a warp entry runs (`FUN_801D7518` once per
/// actor list, over the scene control block's seven list heads).
pub const FIELD_ACTOR_LIST_SWEEPS: usize = 7;

/// Master game mode the initialiser leaves behind, so the field per-frame loop
/// ("MAIN MODE") takes the next frame.
pub const FIELD_NEXT_GAME_MODE: u8 = 3;

/// Master game mode that aborts the BGM wait barrier
/// (`0x801d72dc`: `_DAT_8007B83C == 0x16` breaks the retry loop).
pub const FIELD_BGM_WAIT_ABORT_MODE: i16 = 0x16;

/// One ordered step of the field scene initialiser.
///
/// The list is the *shape* of `FUN_801D6704` at statement granularity: it
/// records what the initialiser does and in what order, so an engine scene
/// entry can be diffed against retail's ordering (several steps are
/// order-sensitive - the map load must precede the descriptor walk, and the
/// BGM barrier must follow the slot resolve).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldInitStep {
    /// Copy the pending scene name into the active buffer and sync it
    /// (`FUN_80056758` / `FUN_8001D7F8`).
    SyncSceneName,
    /// Reset the per-scene counters and the fog / camera defaults.
    ResetSceneGlobals,
    /// Release the previous scene's streaming channels (`FUN_8001FF58` on
    /// channels `0`, `7`, `8`, `0xB`).
    ReleaseStreamChannels,
    /// Reset the field camera defaults (`FUN_80025C24`).
    ResetFieldCamera,
    /// Sweep every actor list on a warp entry, or allocate the player actor
    /// on a cold one.
    ActorLists,
    /// Load the scene's field assets (`FUN_8001F7C0` against the `.MAP` LBA).
    LoadFieldAssets,
    /// Walk the asset descriptor pairs (`FUN_80020224`, `a0 = 0`) - the sole
    /// runtime caller of the descriptor walker.
    WalkAssetDescriptors,
    /// Rebuild the object-grid marker bits (`FUN_80017BEC`).
    RefreshObjectGrid,
    /// Decode the scene MAN and take the camera anchor + TMD count
    /// (`FUN_8003AEB0`).
    DecodeMan,
    /// Spawn one CLUT-walk actor per kingdom slot-5 table entry
    /// (`FUN_80024CFC`).
    SpawnClutWalkActors,
    /// Install the camera view window and seat the player ([`field_spawn`]).
    SeatPlayer,
    /// Allocate + clear the actor work buffer
    /// ([`FIELD_ACTOR_WORK_BYTES`]).
    AllocActorWorkBuffer,
    /// Resolve the BGM slot and start the load ([`field_bgm_plan`]).
    ResolveBgm,
    /// Spin until the audio driver acknowledges the slot, unless the master
    /// game mode is [`FIELD_BGM_WAIT_ABORT_MODE`].
    AwaitBgmLoaded,
    /// Allocate the GPU primitive buffer ([`field_prim_buffer_bytes`]).
    AllocPrimBuffer,
    /// Hand off: write [`FIELD_NEXT_GAME_MODE`].
    EnterFieldLoop,
}

/// The field initialiser's step order.
///
/// REF: FUN_801D6704 (whole-body ordering) - a `REF:` and not a `PORT:` on
/// purpose. `port-catalog.py` can only anchor a tag to a `fn`, a type with an
/// `impl` block, or the whole module, so a `PORT:` on a `const` silently widens
/// to the file - and this file is live through [`field_spawn`], which made a
/// correct `NOT WIRED:` here read as a stale disclosure. The address keeps its
/// port anchors: the module tag above, plus [`field_spawn`],
/// [`field_bgm_plan`] and [`field_prim_buffer_bytes`], each of which carries
/// its own wiring verdict at the granularity it can be judged.
///
/// The list itself remains a diffable description rather than an executable
/// plan - nothing in the crate walks it. Of the kernels it names,
/// [`field_spawn`] *is* wired (scene entry seats the player through it);
/// walking the list would need a scene-entry driver that is a step machine
/// rather than a straight-line function.
pub const FIELD_INIT_STEPS: [FieldInitStep; 16] = [
    FieldInitStep::SyncSceneName,
    FieldInitStep::ResetSceneGlobals,
    FieldInitStep::ReleaseStreamChannels,
    FieldInitStep::ResetFieldCamera,
    FieldInitStep::ActorLists,
    FieldInitStep::LoadFieldAssets,
    FieldInitStep::WalkAssetDescriptors,
    FieldInitStep::RefreshObjectGrid,
    FieldInitStep::DecodeMan,
    FieldInitStep::SpawnClutWalkActors,
    FieldInitStep::SeatPlayer,
    FieldInitStep::AllocActorWorkBuffer,
    FieldInitStep::ResolveBgm,
    FieldInitStep::AwaitBgmLoaded,
    FieldInitStep::AllocPrimBuffer,
    FieldInitStep::EnterFieldLoop,
];

/// The field's **default camera visible-tile window**, as `(min_x, min_z,
/// max_x, max_z)` in signed tiles relative to the camera.
///
/// Four signed bytes at scratchpad `0x1F8003E8..EB`. This is not the same
/// quantity as [`FIELD_CAMERA_WINDOW_TILES`], which is the absolute
/// `0x1F8003F8` / `0x1F8003FA` extent the sub-area rebuild sweep walks: this
/// one is a **relative** box the per-cell terrain emitters turn into their two
/// loop counts (`max - min` on each axis), and field-VM op `0x46`
/// `VIEW_WINDOW` overwrites it per scene. It is asymmetric - the camera looks
/// down the +Z axis, so the box reaches further ahead (`+0x0A`) than behind
/// (`-6`), and further left (`-8`) than right (`+6`).
pub const FIELD_DEFAULT_VIEW_WINDOW: (i8, i8, i8, i8) = (-8, -6, 6, 10);

/// Everything the field draw-context primer writes.
///
/// A 25-instruction leaf with no frame and no calls, reached by `jal` from
/// `0x8003B01C` inside the MAN-decode / camera-anchor routine `FUN_8003AEB0`,
/// so it runs once per scene entry before the field's first frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldDrawContext {
    /// The three-word camera-target block at `0x800840B8`: `+0` cleared, then
    /// `+4` and `+8`. The same block the duel arena re-seeds for its own view
    /// ([`DuelOverlayInit::camera_pair`]) and the dance entry for its floor.
    pub camera_block: (u32, u32, u32),
    /// The three halfwords at `0x8007B790`. The first is the field's value;
    /// the dance entry writes `0x3C` into the same slot, so it is a per-mode
    /// quantity rather than a screen constant.
    pub screen_triple: (u16, u16, u16),
    /// Scratchpad `0x1F8003E8..EB` - [`FIELD_DEFAULT_VIEW_WINDOW`].
    pub view_window: (i8, i8, i8, i8),
}

/// The field draw context every scene entry starts from.
///
/// PORT: FUN_801DE37C (`0x801de37c..0x801de3dc`)
///
/// WIRED: through the camera's scene-entry reset
/// (`legaia_engine_field::camera::Camera::reset_globals_for_scene_entry`), which both
/// hosts run on every field entry - the native window on the `SceneEntered`
/// tick, the browser play page from `reset_for_scene_entry` after
/// `enter_field_scene`. The consumer is [`Self::view_window`]: it seeds the
/// camera's visible-tile window, which the focus edge clamp
/// (`legaia_engine_field::camera_zone::clamp_focus`) widens the latched walk region by, and
/// which field-VM op `0x46` and a camera-region record's mask-kind side-write
/// then replace. Re-stamping it per entry is what stops one scene's scripted
/// window leaking into the next.
///
/// The window matters even so, because it is the quantity retail's own
/// per-cell terrain emitters loop over - `FUN_801F89B8` reads these four bytes
/// at `0x801f89fc..0x801f8a18` and derives both loop counts from them - and
/// because field-VM op `0x46` overwrites it. A scene whose script never runs
/// that op draws with exactly this box.
///
/// The record's other two fields have no consumer yet and are not a second
/// disclosure: the port's renderer draws the whole scene (`SCENE_FAR`, no
/// distance or frustum culling), so nothing bounds a draw list by a cell
/// window, and no engine state mirrors the `0x800840B8` camera block or the
/// `0x8007B790` screen triple. They are what the emitters would be handed
/// when the renderer grows a per-camera cell window.
pub const fn field_draw_context() -> FieldDrawContext {
    FieldDrawContext {
        camera_block: (0, 0x200, 0x4000),
        screen_triple: (0x1b8, 0x64, 0),
        view_window: FIELD_DEFAULT_VIEW_WINDOW,
    }
}

/// Everything the Baka Fighter duel-arena overlay initialiser seeds.
///
/// REF: FUN_801CF00C - the `PORT:` for this address sits on
/// [`duel_overlay_init`], the free function that builds this record. This is a
/// plain data struct with no `impl` block, and `port-catalog.py` widens a type
/// anchor with no `impl` to the whole file, which is live through
/// [`field_spawn`] - so a `PORT:` here reported a correct `NOT WIRED:` as a
/// stale disclosure. The wiring verdict lives on the function instead.
///
/// A straight-line routine: no branches except the asset-load form (a dev
/// by-name load when the debug flag `_DAT_8007B8C2` is clear, an id load when
/// it is set) and no loops. Each field below is one of its stores, keyed by
/// the runtime global it writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DuelOverlayInit {
    /// Display width handed to `FUN_8001DAF8` (`0x140` = 320).
    pub screen_width: u16,
    /// Ordering-table depth handed to `FUN_8001DCF8`.
    pub ot_depth: u8,
    /// Third argument of `FUN_80062004` - `SsSeqSetVol(voice, vol, ramp)`
    /// through `FUN_80061EDC` (`docs/subsystems/cutscene.md`) - so the ramp
    /// length re-applying the live level to the bound voice
    /// `DAT_80070536`. The field initialiser passes `0x78` on one arm and
    /// `0xB4` on another.
    pub bgm_arg3: u16,
    /// `_DAT_801DBED0` - the round-win **target**, and the drawn round-win pip
    /// count. Best of three, so `2`.
    pub round_win_target: u32,
    /// `_DAT_801DBEBC` - the stage counter seed.
    pub stage_seed: u32,
    /// `+0x4` and `+0x8` of the camera-target block at `0x800840B8` - the same
    /// two words the field-camera reset `FUN_80025C24` writes on field entry,
    /// re-seeded here for the arena view.
    pub camera_pair: (u32, u32),
    /// Scratchpad pair `0x1F8003F8` / `0x1F8003FA` - the duel's own view
    /// window, `6` by `6` tiles rather than the field's `0x0E` by `0x10`.
    pub window_tiles: (u16, u16),
    /// The two fighter installs (`FUN_801D4C50` with `0` then `1`).
    pub fighter_slots: [u8; 2],
    /// Streaming asset id loaded twice (the second time with the
    /// re-read flag set) - the duel SFX bank.
    pub sfx_stream_id: u32,
    /// Streaming asset id of the duel voice archive.
    pub voice_stream_id: u32,
}

/// The duel arena's initialiser constants.
///
/// PORT: FUN_801CF00C (`0x801cf00c..0x801cf384`).
///
/// Read by the duel's 3D surface: `legaia_engine_minigame_scenes::baka_duel_scene::BakaDuelScene`
/// sizes the arena floor from `window_tiles` - the `0x1F8003F8` /
/// `0x1F8003FA` pair the floor emitter `FUN_801CEB84` loops over - so the
/// seed is live on both play hosts through `BakaDuelSurface::frame`. The
/// other seeds stay informational: `round_win_target` and `fighter_slots`
/// agree with the rules engine's own constants, `screen_width` / `ot_depth`
/// belong to the libgpu display setup the renderer replaces, the camera pair
/// is overwritten by the round setup before any duel frame draws, and the
/// port makes no duel stream loads for the two streaming ids.
pub const fn duel_overlay_init() -> DuelOverlayInit {
    DuelOverlayInit {
        screen_width: 0x140,
        ot_depth: 0x0C,
        bgm_arg3: 0x78,
        round_win_target: 2,
        stage_seed: 3,
        camera_pair: (0x2D0, 0x3980),
        window_tiles: (6, 6),
        fighter_slots: [0, 1],
        sfx_stream_id: 0x367,
        voice_stream_id: 0x415,
    }
}

// ---------------------------------------------------------------------------
// The boot entry word `init.pak` leaves for the title overlay
// ---------------------------------------------------------------------------

/// Address of the boot entry word retail's `init.pak` raises before the
/// title overlay's first tick (`FUN_801CE9C0`, `sw s2,-0x4500(s0)` at
/// `0x801CEB84` with `s0 = 0x80080000`). The title dispatcher's `Init` reads it at `0x801DD968`
/// and the shared epilogue reads it again at `0x801DFED8`; both send the
/// tick past sub-mode `0x02`.
pub const ENTRY_WORD_ADDR: u32 = 0x8007_BB00;

/// The value `init.pak` leaves in [`ENTRY_WORD_ADDR`] on a cold boot.
/// `Init` takes the `0x11` arm on any non-zero value, and additionally
/// streams the title assets when it reads exactly this.
pub const ENTRY_WORD_COLD_BOOT: u32 = 1;

/// The value the word carries when the title is re-entered from the
/// attract movie (capture; see `docs/subsystems/boot.md`). Still non-zero,
/// so the `0x11` arm holds, but the asset stream is skipped.
pub const ENTRY_WORD_FROM_ATTRACT: u32 = 2;

/// Vsyncs the New Game's field MAIN INIT holds the black screen in game mode
/// `0x02`: `FUN_80025B64` streams the field overlay (`FUN_8003EBE4(2)`) and
/// `FUN_801D6704` loads `opdeene`'s block, its BGM and its pack behind the
/// init's floor. A per-vsync PCSX-Redux film of a New Game confirmed on
/// `title_attract` reads mode `0x02` from vsync `132` to `511` and mode `3`
/// at `512`. The New Game is the one entry that reads the overlay and the
/// opening scene together, so it holds longer than a door
/// ([`door_field_init_mode2_vsyncs`]).
pub const NEW_GAME_FIELD_INIT_HOLD_VSYNCS: u16 = 380;

/// The New Game's field MAIN INIT hold, in the retail-faithful mode only
/// (`skip_load_holds` off): the port's loads are instant otherwise.
pub fn new_game_field_init_hold_vsyncs(skip_load_holds: bool) -> u16 {
    if skip_load_holds {
        0
    } else {
        NEW_GAME_FIELD_INIT_HOLD_VSYNCS
    }
}

/// The title tick's `LaunchFade` sub-mode (`0x16`) on the NEW GAME route,
/// and the `LaunchGame` frame (`0x06`) after it: the black between the
/// title's confirm and the field's MAIN INIT.
///
/// Each frame the arm adds the frame step to its wait (`state - 0xEFC`), and
/// a newly pressed face button or L1 / L2 (`_DAT_8007B874 & 0xF5`) while the
/// wait is under `0x5A` adds `0x5A`, so a press skips it. Once the wait reaches
/// `0x5B` a ramp (`state - 0xEAC`) climbs by the step shifted left 8 (it
/// also sets the title BGM's volume); at `0x1200` the arm moves to
/// `LaunchGame`, which writes master mode `2` on the next frame. Every frame
/// pushes a white wash on the subtractive equation (`FUN_80024EE4(1, 2,
/// 0xFFFFFF)`), so the screen is black throughout. Unpressed that is 108
/// frames (90 of wait, then 18 of ramp, the first on the wait's 91st) and
/// the `LaunchGame` frame. The title film above presses Cross on vsync 20,
/// is black by 24 and reads mode `2` at `132`: the menu's confirm frame and
/// the pad's latency make up the rest.
///
/// PORT: FUN_801DD35C (LaunchFade arm `0x801DF8D0..0x801DFA90`, LaunchGame `0x801DFB5C..0x801DFC04`)
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LaunchFade {
    /// The wait, `state - 0xEFC`.
    pub wait: i32,
    /// The ramp, `state - 0xEAC`.
    pub ramp: i32,
    /// `LaunchFade` has handed over: the next frame is `LaunchGame`'s.
    pub launching: bool,
}

/// The pad bits that skip [`LaunchFade`]'s wait, in retail's byte-swapped
/// word (`_DAT_8007B874`): square, cross, circle, triangle, L1, L2.
pub const LAUNCH_FADE_SKIP_MASK: u16 = 0xF5;

/// [`LaunchFade`]'s wait ceiling the skip tests (`slti 0x5A`) and adds.
pub const LAUNCH_FADE_WAIT: i32 = 0x5A;

/// [`LaunchFade`]'s ramp ceiling (`0x1200`).
pub const LAUNCH_FADE_RAMP_END: i32 = 0x1200;

impl LaunchFade {
    /// Put the wait at its end, so the next frame starts the ramp. The port's
    /// loading window calls it as it leaves: the player has already waited
    /// for the load, and retail's press skips the same wait.
    pub fn skip_wait(&mut self) {
        self.wait = self.wait.max(LAUNCH_FADE_WAIT);
    }

    /// One frame of the arm, `frame_step` vsyncs long, with `edge` the
    /// frame's newly pressed retail pad word. `true` on the `LaunchGame`
    /// frame, after which master mode `2` begins.
    pub fn step(&mut self, frame_step: u8, edge: u16) -> bool {
        if self.launching {
            return true;
        }
        let step = i32::from(frame_step);
        self.wait += step;
        if edge & LAUNCH_FADE_SKIP_MASK != 0 && self.wait < LAUNCH_FADE_WAIT {
            self.wait += LAUNCH_FADE_WAIT;
        }
        if self.wait > LAUNCH_FADE_WAIT {
            self.ramp += step << 8;
        }
        if self.ramp >= LAUNCH_FADE_RAMP_END {
            self.ramp = LAUNCH_FADE_RAMP_END;
            self.launching = true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A door's poll on a seeking drive attaches the track behind its own read
    /// and holds mode `2` for the side-band bank's, or for one pass where the
    /// entry script parked the slot or the poller latches the track unread.
    #[test]
    fn a_seeking_poll_is_the_two_reads_and_their_gaps() {
        let poll = |track, side_band| SeekingDoorPoll { track, side_band }.vsyncs();
        assert_eq!(poll(47_900, 60_000), (115, 63));
        assert_eq!(poll(47_900, 0), (53, 1));
        assert_eq!(poll(0, 60_000), (63, 63));
        assert_eq!(poll(0, 0), (1, 1));
    }

    /// `map01` -> `edteien` on Mednafen: the source closes on vsync `816` of
    /// the recording, the three reads end `62`, `52` and `52` behind their
    /// issue, and mode `3` stands on `997`.
    #[test]
    fn a_seeking_ending_theme_is_three_reads_and_two_uploads() {
        assert_eq!(
            seeking_ending_theme_vsyncs([62_000, 52_000, 52_000]),
            997 - 816
        );
    }

    /// `map01` -> `edteien` behind a step-`4` frame: the poll that lets the
    /// slice run has `side_band` left of it, and the whole of mode `2` lasts
    /// the `307` vsyncs PCSX-Redux shows.
    #[test]
    fn the_ending_theme_takes_the_place_of_the_poll() {
        let (step, zero) = (4, DOOR_FIELD_INIT_ZERO_PAST_STEP_VSYNCS);
        let mode = field_init_hold_vsyncs(
            false,
            false,
            DoorFieldInit {
                keeps_music: false,
                source_open: true,
                departure_step: step,
                pack_read_vsyncs: 0,
                pack_walk_cycles: 0,
                decode_steps: 0,
                overlay_swap: false,
                player_pack_read: false,
                player_pack_seek: None,
                field_overlay_read: false,
                block_read_vsyncs: 0,
                seeking: false,
                pcsx: None,
            },
        );
        let (poll, side_band) = door_poll_vsyncs(false, false);
        let run = mode - side_band;
        let left = ending_theme_hold_vsyncs(side_band, side_band, poll - side_band);
        assert_eq!(run + left, mode - poll + ENDING_THEME_LOAD_VSYNCS);
        assert!(zero > 0 && left < ENDING_THEME_LOAD_VSYNCS);
    }

    /// The credits chain holds in every mode, its committing tick the first
    /// of the mode's 130 vsyncs; an ordinary door only with the
    /// port's load-hold skip off, longer when its init reloads the track.
    #[test]
    fn a_door_holds_for_its_field_init_only_in_the_retail_mode() {
        let door = |keeps_music, source_open, departure_step, pack_read_vsyncs| DoorFieldInit {
            keeps_music,
            source_open,
            departure_step,
            pack_read_vsyncs,
            pack_walk_cycles: 0,
            decode_steps: 0,
            overlay_swap: false,
            player_pack_read: false,
            player_pack_seek: None,
            field_overlay_read: false,
            block_read_vsyncs: 0,
            seeking: false,
            pcsx: None,
        };
        // The main entries' LZS steps: town01's and urudre1's, its
        // `Flag(0x0A)` descriptor not decoded.
        let town01 = |d: DoorFieldInit| DoorFieldInit {
            decode_steps: 7_810_278,
            overlay_swap: true,
            ..d
        };
        let urudre1 = |d: DoorFieldInit| DoorFieldInit {
            decode_steps: 5_181_504,
            ..d
        };
        // korout -> kor, straight and behind a pause-menu visit.
        for (player_pack_read, measured) in [(false, 241), (true, 286)] {
            let d = DoorFieldInit {
                player_pack_read,
                ..door(false, true, 2, 0)
            };
            assert_eq!(door_field_init_mode2_vsyncs(d), measured);
        }
        // Out of a movie the zero is the field overlay's read in.
        let movie = DoorFieldInit {
            field_overlay_read: true,
            ..door(true, true, 2, 0)
        };
        assert_eq!(
            door_field_init_mode2_vsyncs(movie),
            42 + FIELD_INIT_FLOOR_VSYNCS + DOOR_FIELD_INIT_KEPT_POLL_VSYNCS
        );
        // The scene's main entry is read ahead of the zero, and only there.
        let read = |d| DoorFieldInit {
            block_read_vsyncs: 64,
            ..d
        };
        assert_eq!(
            door_field_init_mode2_vsyncs(read(movie)),
            door_field_init_mode2_vsyncs(movie) + 64
        );
        let straight = door(true, true, 2, 0);
        assert_eq!(
            door_field_init_mode2_vsyncs(read(straight)),
            door_field_init_mode2_vsyncs(straight)
        );
        assert_eq!(
            field_init_hold_vsyncs(true, true, door(false, true, 3, 0)),
            129
        );
        assert_eq!(
            field_init_hold_vsyncs(true, false, door(true, true, 3, 0)),
            129
        );
        assert_eq!(
            field_init_hold_vsyncs(false, true, door(false, true, 2, 88)),
            0
        );
        // `town01` -> `map01` and `map01` -> `keikoku` on Mednafen.
        for (step, measured) in [(2, 250), (3, 251)] {
            let d = DoorFieldInit {
                seeking: true,
                pcsx: None,
                ..door(false, true, step, 0)
            };
            assert!(door_field_init_mode2_vsyncs(d).abs_diff(measured) <= 1);
        }
        // `opurud` -> `map01` on Mednafen, the pack `33 600` sectors away:
        // `60` vsyncs to the counter zero where a door without it takes `3`.
        let pack = DoorFieldInit {
            seeking: true,
            player_pack_read: true,
            player_pack_seek: Some(48_100),
            ..door(false, true, 2, 0)
        };
        assert_eq!(door_player_pack_vsyncs(pack), 57);
        assert_eq!(door_player_pack_vsyncs(door(false, true, 2, 0)), 0);
        // The measured doors' mode-2 vsyncs (PCSX-Redux, per vsync).
        for (d, measured) in [
            (door(false, false, 3, 0), 240), // juui1 -> rugi
            (door(false, true, 3, 36), 242), // korb2 -> doman, its pack under the floor
            (door(false, true, 2, 0), 241),  // retockin -> jagaroom, tunnela -> rayman2
            // map01 -> town01: its pack and the overlay read past the floor.
            (town01(door(false, true, 2, 86)), 256),
            // uru -> urudre1: its pack under the floor.
            (urudre1(door(false, true, 2, 81)), 241),
            (door(true, true, 3, 0), 185), // map03 -> son
            (door(true, true, 2, 0), 184), // kor -> koin2, balden -> balden2
        ] {
            assert_eq!(door_field_init_mode2_vsyncs(d), measured, "{d:?}");
            assert_eq!(field_init_hold_vsyncs(false, false, d), measured - 1);
        }
        // A battle's return is its reads: eight cd-traced returns within
        // nine vsyncs, none in the default mode. (block read, pack read,
        // latched, measured mode 2)
        for (block, pack, latched, measured) in [
            (73, 0, true, 307),   // garmel
            (59, 0, true, 281),   // gaza2
            (47, 0, false, 324),  // jou
            (64, 0, false, 346),  // map01
            (63, 0, false, 354),  // rugi
            (57, 84, false, 424), // town0b
            (83, 49, false, 424), // rikuroa
            (77, 63, false, 429), // ropeway
        ] {
            let reads = BattleReturnReads {
                block_read_vsyncs: block,
                pack_read_vsyncs: pack,
                track_latched: latched,
                ..Default::default()
            };
            let got = battle_return_hold_vsyncs(false, reads);
            assert!(
                got.abs_diff(measured) <= 9,
                "{reads:?}: {got} vs {measured}"
            );
        }
        // The battle score's ramp, from mode 2: town0b 151, behind its main
        // entry and ahead of its pack.
        let town0b = BattleReturnReads {
            block_read_vsyncs: 57,
            pack_read_vsyncs: 84,
            ..Default::default()
        };
        let ramp = battle_return_mode2_vsyncs(town0b) - battle_return_ramp_left_vsyncs(town0b);
        assert!(ramp.abs_diff(151) <= 5, "{ramp}");
        // The wipe on map01: 193 + 204 + 45.
        let map01 = BattleReturnReads {
            block_read_vsyncs: 64,
            ..Default::default()
        };
        assert_eq!(party_wipe_hold_vsyncs(false, map01), 442);
        assert_eq!(party_wipe_hold_vsyncs(true, map01), 1);
        assert_eq!(
            battle_return_hold_vsyncs(true, BattleReturnReads::default()),
            0
        );
    }

    #[test]
    fn a_return_on_pcsx_redux_is_its_reads_and_gaps() {
        // `(block, pack)` sectors, the entry's decode in thousandths of a
        // vsync, the pack's walk, latched, the step the fight left on, and
        // mode `2` as recorded.
        let read = |sectors: u32| (7_029_100 + (sectors - 1) * 225_792) / 564;
        for (block, pack, decode, walk, latched, step, measured) in [
            (129, 0, 28_320, 0, false, 2, 346),       // map01
            (176, 91, 33_060, 4_600, false, 2, 424),  // rikuroa
            (153, 0, 35_660, 0, true, 2, 307),        // garmel
            (86, 0, 16_370, 0, false, 2, 324),        // jou
            (161, 127, 28_690, 6_430, false, 2, 429), // ropeway
            (113, 181, 28_030, 1_310, false, 2, 424), // town0b
            (116, 0, 26_430, 0, true, 2, 281),        // gaza2
            (128, 0, 35_050, 0, false, 3, 354),       // rugi
            (156, 0, 31_440, 0, false, 3, 363),       // map03, a flee
        ] {
            let reads = BattleReturnReads {
                track_latched: latched,
                decode_steps: decode * PSX_VSYNC_CYCLES / 1000 / FIELD_INIT_DECODE_CYCLES_PER_STEP,
                pack_walk_cycles: walk * PSX_VSYNC_CYCLES / 1000,
                departing_step: step,
                pcsx: Some(PcsxReturnReads {
                    block: read(block),
                    pack: if pack > 0 { read(pack) } else { 0 },
                }),
                ..Default::default()
            };
            let got = battle_return_mode2_vsyncs(reads);
            assert!(got.abs_diff(measured) <= 2, "{block}: {got} vs {measured}");
        }
    }

    #[test]
    fn a_return_on_a_seeking_drive_takes_mednafens_length() {
        // `noa_levelup_fight_pre` on `map01` and
        // `rim_elm_gimard_seru_capture_after` on `town0b`, frame-stepped:
        // each read, then mode 2 in vsyncs.
        let map01 = SeekingReturnReads {
            overlay: 59_190,
            player_pack: 0,
            block: 80_520,
            fixed: 21_120,
            pack: 0,
            restore: 71_680,
            restore_tail: 25_620,
            track: 47_990,
            side_band: 64_860,
        };
        let town0b = SeekingReturnReads {
            overlay: 59_710,
            player_pack: 0,
            block: 74_490,
            fixed: 21_230,
            pack: 77_410,
            restore: 72_140,
            restore_tail: 25_540,
            track: 48_050,
            side_band: 65_260,
        };
        for (reads, pack_walk_cycles, measured) in [
            (map01, 0, 405u16),
            (town0b, 1_300 * PSX_VSYNC_CYCLES / 1000, 477),
        ] {
            let reads = BattleReturnReads {
                pack_walk_cycles,
                seeking: Some(reads),
                ..Default::default()
            };
            let got = battle_return_hold_vsyncs(false, reads);
            assert!(got.abs_diff(measured) <= 3, "{got} vs {measured}");
            assert_eq!(battle_return_hold_vsyncs(true, reads), 0);
            // The track attaches behind its own read, the bank's still to come.
            assert_eq!(battle_return_side_band_vsyncs(reads), 68);
        }
    }

    #[test]
    fn a_returns_pack_settle_follows_the_packs_walk() {
        // The three traced packs' chunk shapes: `town0b`'s TIM list,
        // `rikuroa`'s bundle and `ropeway`'s TMD pack.
        let pack = |chunks: &[(u32, u32)]| {
            let mut b = Vec::new();
            for &(kind, size) in chunks {
                b.extend_from_slice(&(kind << 24 | size).to_le_bytes());
                b.resize(b.len() + (size as usize & !3), 0);
            }
            b.extend_from_slice(&0u32.to_le_bytes());
            b
        };
        let town0b = pack(&[(1, 370_664)]);
        let rikuroa = pack(&[(3, 29_936), (4, 40), (5, 117_500), (7, 38_004)]);
        let ropeway = pack(&[(2, 259_284)]);
        let settle = |b: &[u8]| battle_return_pack_settle_vsyncs(battle_return_pack_walk_cycles(b));
        assert_eq!(settle(&town0b), 1);
        assert_eq!(settle(&rikuroa), 5);
        assert_eq!(settle(&ropeway), 6);
        // An unknown pack keeps the flat settle; an empty one walks nothing.
        assert_eq!(battle_return_pack_settle_vsyncs(0), 5);
        assert_eq!(battle_return_pack_walk_cycles(&pack(&[])), 0);
        // On the films: the pack read and its settle, the rest as measured.
        let reads = |pack_read_vsyncs, pack_walk_cycles| BattleReturnReads {
            block_read_vsyncs: 58,
            pack_read_vsyncs,
            pack_walk_cycles,
            ..Default::default()
        };
        assert_eq!(
            battle_return_mode2_vsyncs(reads(86, battle_return_pack_walk_cycles(&town0b))) + 4,
            battle_return_mode2_vsyncs(reads(86, 0))
        );
    }

    #[test]
    fn a_returns_decode_idle_follows_the_main_entrys_decode() {
        let per_vsync = 33_868_800 / 60 / FIELD_INIT_DECODE_CYCLES_PER_STEP;
        // Unknown entry: the flat middle of the traced range.
        assert_eq!(battle_return_decode_idle_vsyncs(0), 10);
        // A decode inside the fixed read idles the floor (`jou`).
        assert_eq!(battle_return_decode_idle_vsyncs(16 * per_vsync), 4);
        // `garmel`'s `35.6` vsyncs of decode: `35.6 + 9.25 - 29`.
        assert_eq!(battle_return_decode_idle_vsyncs(356 * per_vsync / 10), 16);
    }

    #[test]
    fn cold_entry_seats_at_the_window_centre() {
        let s = field_spawn(FieldEntryMode::Cold, (0x100, 0x200), (0, 0), false, (0, 0));
        // The extra actor is the (0xA40, 0, 0xA40) spawn, with no sub-tile
        // term - the terms are gated on the warp arm.
        assert_eq!(s.extra_actor, Some(FIELD_COLD_SPAWN));
        // The player itself keeps the MAN anchor.
        assert_eq!(s.player, (0x100, 0x200));
        assert_eq!(s.window_tile, (2, 4));
    }

    #[test]
    fn warp_entry_takes_the_saved_coords_and_spawns_no_extra_actor() {
        let s = field_spawn(
            FieldEntryMode::Warp,
            (0x100, 0x200),
            (0x0A44, 0x0BC0),
            false,
            (0, 0),
        );
        assert_eq!(s.player, (0x0A44, 0x0BC0));
        assert_eq!(s.extra_actor, None);
        assert_eq!(s.window_tile, (0x14, 0x17));
    }

    #[test]
    fn recentre_puts_the_window_on_the_map_origin() {
        let s = field_spawn(FieldEntryMode::Warp, (0, 0), (0, 0), true, (0x10, 0x20));
        // origin_x + 0x0E/2 - 1 = 0x16, origin_z + 0x10/2 = 0x28.
        assert_eq!(s.window_tile, (0x16, 0x28));
        assert_eq!(s.player, (0x16 * 0x80 + 0x40, 0x28 * 0x80 + 0x40));
    }

    #[test]
    fn negative_anchor_tiles_truncate_toward_zero() {
        // -1 .. -0x7F all live on tile 0 under retail's `+0x7F` bias.
        let s = field_spawn(FieldEntryMode::Cold, (-1, -0x7F), (0, 0), false, (0, 0));
        assert_eq!(s.window_tile, (0, 0));
        let s = field_spawn(FieldEntryMode::Cold, (-0x80, -0x81), (0, 0), false, (0, 0));
        assert_eq!(s.window_tile, (-1, -1));
    }

    #[test]
    fn bgm_relative_ids_bias_by_the_sequence_base() {
        let p = field_bgm_plan(4, 100, 0, false);
        assert_eq!(p.slot, 4 + 100 + 6);
        assert!(!p.already_playing);
        assert_eq!(p.two_part_streams, None);
    }

    #[test]
    fn bgm_global_ids_pass_through_and_latch_when_already_playing() {
        let p = field_bgm_plan(2000, 100, 2000, false);
        assert_eq!(p.slot, 2000);
        assert!(p.already_playing);
    }

    #[test]
    fn the_two_part_track_loads_both_streams_once() {
        let p = field_bgm_plan(FIELD_BGM_TWO_PART_ID, 0, 0, false);
        assert_eq!(p.slot, FIELD_BGM_TWO_PART_ID);
        assert_eq!(p.two_part_streams, Some(FIELD_BGM_TWO_PART_STREAMS));
        // The latch stops the second entry re-reading them.
        let p = field_bgm_plan(FIELD_BGM_TWO_PART_ID, 0, 0, true);
        assert_eq!(p.two_part_streams, None);
        // And no other id takes that arm.
        let p = field_bgm_plan(FIELD_BGM_TWO_PART_ID - 1, 0, 0, false);
        assert_eq!(p.two_part_streams, None);
    }

    #[test]
    fn the_two_part_stream_is_the_score_then_the_bank() {
        // bank: [type 0, len 4 "pBAV"][type 1, len 2 + pad][terminator][pad]
        let mut vab = vec![4, 0, 0, 0];
        vab.extend_from_slice(b"pBAV");
        vab.extend_from_slice(&[2, 0, 0, 1, 0xAA, 0xBB, 0, 0]);
        vab.extend_from_slice(&[0; 8]);
        // score: [type 2, len 4 "pQES"] then sector fill with no terminator
        let mut seq = vec![4, 0, 0, 2];
        seq.extend_from_slice(b"pQES");
        seq.extend_from_slice(&[0; 4]);
        let s = two_part_bgm_stream(&seq, &vab).expect("composes");
        assert_eq!(&s[..8], &seq[..8], "the score's chunk first");
        assert_eq!(&s[8..24], &vab[..16], "then the bank's, terminator dropped");
        assert_eq!(&s[24..], &[0; 4], "then one terminator");
        // A header that runs off its buffer is not a chunk list.
        assert_eq!(two_part_bgm_stream(&[9, 0, 0, 2, 1], &vab), None);
    }

    #[test]
    fn prim_buffer_scales_at_one_kib_per_tmd() {
        assert_eq!(field_prim_buffer_bytes(1, false), 1 << 10);
        assert_eq!(field_prim_buffer_bytes(72, false), 72 << 10);
        assert_eq!(field_prim_buffer_bytes(72, true), FIELD_PRIM_BUFFER_FIXED);
    }

    #[test]
    fn duel_init_is_best_of_three_with_two_fighters() {
        let d = duel_overlay_init();
        assert_eq!(d.round_win_target, 2);
        assert_eq!(d.fighter_slots, [0, 1]);
        assert_eq!(d.screen_width, 320);
        // The duel's window is square and much smaller than the field's.
        assert_eq!(d.window_tiles, (6, 6));
        assert_ne!(
            (i32::from(d.window_tiles.0), i32::from(d.window_tiles.1)),
            FIELD_CAMERA_WINDOW_TILES
        );
    }

    #[test]
    fn the_field_view_window_is_the_relative_box_not_the_absolute_extent() {
        let c = field_draw_context();
        let (x0, z0, x1, z1) = c.view_window;
        // The emitters take `max - min` per axis as their loop counts.
        assert_eq!((i32::from(x1 - x0), i32::from(z1 - z0)), (14, 16));
        // Which happens to equal the absolute window's tile extent - the two
        // quantities coincide in size and differ in kind, so a test that only
        // compared sizes would not catch one being used for the other.
        assert_eq!(
            (i32::from(x1 - x0), i32::from(z1 - z0)),
            FIELD_CAMERA_WINDOW_TILES
        );
        // Asymmetric: further ahead than behind, further left than right.
        assert!(z1 > -z0);
        assert!(-x0 > x1);
        assert_eq!(c.view_window, FIELD_DEFAULT_VIEW_WINDOW);
    }

    #[test]
    fn the_field_and_duel_share_the_camera_block_and_disagree_on_its_pair() {
        let c = field_draw_context();
        let d = duel_overlay_init();
        // Both seed `0x800840B8 + 4 / + 8`; the field's is not the arena's.
        assert_eq!(c.camera_block.0, 0);
        assert_eq!((c.camera_block.1, c.camera_block.2), (0x200, 0x4000));
        assert_ne!((c.camera_block.1, c.camera_block.2), d.camera_pair);
        // The `0x8007B790` triple's first halfword is per-mode, so the field's
        // is stated rather than inherited.
        assert_eq!(c.screen_triple, (0x1b8, 0x64, 0));
    }

    #[test]
    fn the_init_step_list_keeps_the_order_sensitive_pairs() {
        let idx = |s: FieldInitStep| FIELD_INIT_STEPS.iter().position(|&x| x == s).unwrap();
        assert!(idx(FieldInitStep::LoadFieldAssets) < idx(FieldInitStep::WalkAssetDescriptors));
        assert!(idx(FieldInitStep::DecodeMan) < idx(FieldInitStep::SeatPlayer));
        assert!(idx(FieldInitStep::ResolveBgm) < idx(FieldInitStep::AwaitBgmLoaded));
        assert_eq!(
            *FIELD_INIT_STEPS.last().unwrap(),
            FieldInitStep::EnterFieldLoop
        );
    }

    #[test]
    fn launch_fade_runs_its_wait_its_ramp_and_the_launch_frame() {
        let mut f = LaunchFade::default();
        let mut frames = 0;
        while !f.step(1, 0) {
            frames += 1;
            assert!(frames < 1000);
        }
        // 90 wait frames, 18 ramp frames (the wait's 91st is the first),
        // then the LaunchGame frame.
        assert_eq!(frames + 1, 109);
    }

    #[test]
    fn a_press_skips_the_launch_fade_wait() {
        let mut f = LaunchFade::default();
        f.step(1, 0);
        // Cross in the byte-swapped word.
        f.step(1, 0x40);
        let mut frames = 2;
        while !f.step(1, 0) {
            frames += 1;
        }
        assert!(frames < 30, "the wait is skipped ({frames})");
        // A direction does not skip.
        let mut g = LaunchFade::default();
        g.step(1, 0x1000);
        assert!(g.wait < LAUNCH_FADE_WAIT);
    }

    #[test]
    fn the_new_game_main_init_holds_only_in_the_faithful_mode() {
        assert_eq!(new_game_field_init_hold_vsyncs(true), 0);
        assert_eq!(new_game_field_init_hold_vsyncs(false), 380);
    }
}
