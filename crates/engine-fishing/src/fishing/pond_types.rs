//! The pond session's phase, input, event and venue types.

use super::*;

/// Which phase of a [`PondSession`] is live, mirroring the retail mode-SM
/// states (`FUN_801cf3bc`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PondPhase {
    /// State `0xc`: idle at the shore, waiting for the cast press.
    Idle,
    /// State `0xd`: cast wind-up (~12 frames of camera pan).
    WindUp,
    /// State `0x14`: the casting-power oscillator, until the lock press.
    Power,
    /// States `0x1e`..`0x22`: the lure flies out and settles (the landing is
    /// the cast-counter increment).
    Flight,
    /// The pre-hook loop: band roll / cadence / strike checks per frame.
    Waiting,
    /// A fish is hooked: the reel tug-of-war.
    Hooked,
    /// The fight resolved with a landed catch.
    Landed,
    /// The fight resolved with a snapped line.
    Snapped,
    /// State `0x96`: back at the shore with no lure left. State `0xB`'s fade
    /// runs the lure gate `FUN_801D712C` and parks here when it reports none
    /// (`0x801CF978..0x801CF98C`); the screen holds "lost the lure" until a
    /// face-button edge (`_DAT_8007B874 & 0xF0`) starts the exit fade, state
    /// `200` ([`PondSession::take_exit_request`]).
    NoLure,
}

/// One frame of player input to [`PondSession::tick`].
#[derive(Debug, Clone, Copy, Default)]
pub struct PondInput {
    /// The held packed pad word (`_DAT_8007b850`) the pond reads: bits
    /// `0x40` (Cross / reel A) and `0x80` (Square / reel B) for the reel
    /// decoder, and the D-pad (`0x2000` right, `0x4000` down, `0x8000` left)
    /// the rod actor's lift and roll read ([`crate::fishing_actors::RodActor::drive`]).
    pub reel_mask: u32,
    /// The cast edge: a new Cross (`0x40`) or Square (`0x80`) press, the
    /// `_DAT_8007B874 & 0xC0` both the idle shore (state `0xC`, `0x801CF99C`)
    /// and the power meter (state `0x14`, `0x801CFBA4`) test. It starts the
    /// wind-up and locks the meter.
    pub cast_edge: bool,
    /// The leave edge: a new Circle (`0x20`) or L2 (`0x01`) press, the mode
    /// SM tail's `_DAT_8007B874 & 0x21` (`0x801D0318`). It drops the cast back
    /// to the shore (state `10`) on a frame whose state allows it
    /// ([`PondSession::tick`]).
    pub leave_edge: bool,
    /// The strike credit's pad nudge this frame - what
    /// [`crate::fishing_actors::bite_pad_nudge`] counts off the newly-pressed
    /// word (D-pad left, D-pad right, the reel pair as one mask).
    pub edge_bonus: i32,
    /// The reel pair newly pressed this frame (`_DAT_8007B874`), `0x40` /
    /// `0x80`. The session folds the auto-repeat pulse in (`_DAT_8007B93C`,
    /// `0x801CF43C`).
    pub reel_edge: u32,
    /// Any face button newly pressed (`_DAT_8007B874 & 0xF0`: Triangle,
    /// Circle, Cross, Square) - the edge the no-lure screen (state `0x96`)
    /// leaves on.
    pub face_edge: bool,
}

impl PondInput {
    /// This vsync's input with an earlier vsync's edges folded in: the held
    /// word stays this vsync's, and every edge either vsync saw stands. The
    /// strike credit's nudge adds, capped at its three masks; a mask pressed,
    /// released and pressed again inside one game tick counts once in
    /// retail's word and twice here.
    pub fn with_edges_of(self, earlier: PondInput) -> PondInput {
        PondInput {
            reel_edge: self.reel_edge | earlier.reel_edge,
            cast_edge: self.cast_edge || earlier.cast_edge,
            leave_edge: self.leave_edge || earlier.leave_edge,
            face_edge: self.face_edge || earlier.face_edge,
            edge_bonus: (self.edge_bonus + earlier.edge_bonus).min(3),
            ..self
        }
    }

    /// One frame's input off the engine pad pair (PSX pad layout, this frame
    /// and the last) - the build `World::tick_fishing` runs for the play
    /// hosts.
    ///
    /// The reel bits are **held** Cross / Square (`_DAT_8007b850 & 0xc0`),
    /// the cast edge a **new** Cross / Square press and the leave edge a
    /// **new** Circle / L2 press, and the strike credit's nudge
    /// is [`crate::fishing_actors::bite_pad_nudge`] over the newly-pressed
    /// word rotated into the packed retail layout (`_DAT_8007B874`): D-pad
    /// left, D-pad right and the reel pair as one mask.
    pub fn from_engine_pad(pad: u16, pad_prev: u16) -> Self {
        use legaia_engine_system::pad::PadButton as B;
        let mut reel_mask = 0u32;
        if pad & B::Cross.mask() != 0 {
            reel_mask |= REEL_A_PAD_BIT;
        }
        if pad & B::Square.mask() != 0 {
            reel_mask |= REEL_B_PAD_BIT;
        }
        // The rod's D-pad bits, in the packed layout (`_DAT_8007B850`).
        for (b, bit) in [
            (B::Right, ROD_PAD_RIGHT),
            (B::Down, ROD_PAD_DOWN),
            (B::Left, ROD_PAD_LEFT),
        ] {
            if pad & b.mask() != 0 {
                reel_mask |= bit;
            }
        }
        let pressed = pad & !pad_prev;
        let mut reel_edge = 0;
        if pressed & B::Cross.mask() != 0 {
            reel_edge |= REEL_A_PAD_BIT;
        }
        if pressed & B::Square.mask() != 0 {
            reel_edge |= REEL_B_PAD_BIT;
        }
        PondInput {
            reel_edge,
            reel_mask,
            cast_edge: pressed & (B::Cross.mask() | B::Square.mask()) != 0,
            leave_edge: pressed & (B::Circle.mask() | B::L2.mask()) != 0,
            face_edge: pressed
                & (B::Triangle.mask() | B::Circle.mask() | B::Cross.mask() | B::Square.mask())
                != 0,
            edge_bonus: crate::fishing_actors::bite_pad_nudge(u32::from(pressed.rotate_right(8))),
        }
    }
}

/// A per-frame event the presentation layer reacts to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PondEvent {
    /// A reel cadence matched: the "Good!" strike splash.
    Splash,
    /// A fish struck and hooked; the payload is the species id.
    Hooked(usize),
    /// The fight landed the fish for this many points.
    Landed(i32),
    /// The line snapped.
    Snapped,
    /// Seat a ring at the lure, `(x, z)`: the landing (`0x801D29B4`) and, in
    /// the water, every frame of a live reel pull or a hooked fish
    /// (`0x801D39A4`), retail's trail of rings behind a reeled float.
    LureRing(i16, i16),
    /// The session returned to the idle shore: a resolved fight was
    /// dismissed, or an empty line was reeled all the way in. Hosts seed the
    /// auxiliary recast banner off it.
    Recast,
}

/// The venue-faithful fishing session: the retail cast -> wait -> strike ->
/// fight -> score loop over the disc's species / spawn / cadence tables and
/// the save block's persistent lure, rod, cast-counter and point record.
///
/// Composes the pinned kernels ([`CastPower`], [`ReelCadence`], [`BandCheck`],
/// [`band4_gate`], [`spawn_species`], [`TensionGauge`] via the fight,
/// [`FishingRecord`]) with the reconstruction glue each doc-comment marks
/// (flight timing, the record reel-down rate).
#[derive(Debug, Clone)]
pub struct PondSession {
    /// The 10-record species table (disc rodata).
    pub species: Vec<FishingSpecies>,
    /// This venue's `8 x 8` spawn page (disc rodata).
    pub spawn: Vec<[u32; 8]>,
    /// Venue: `0` Buma pond, `1` Vidna pond (`DAT_801d90d0`).
    pub venue: usize,
    /// Persistent equipped-lure row (`_DAT_80084450`, 0..=2).
    pub lure: u32,
    /// Persistent rod stat (`_DAT_80084454`, 0..=2).
    pub rod: i32,
    /// Persistent lifetime cast counter (`_DAT_80084460`).
    pub casts: i32,
    /// Persistent point record (`_DAT_8008444C` / `58` / `5C`).
    pub record: FishingRecord,
    /// Persistent one-time prize bitmask (`_DAT_8008446C`).
    pub purchased_mask: u32,

    pub(super) phase: PondPhase,
    pub(super) cast: CastPower,
    pub(super) cadence: ReelCadence,
    pub(super) band: BandCheck,
    pub(super) rng: BiosRand,
    /// Phase-local frame counter (wind-up / flight).
    pub(super) timer: i32,
    /// Line record (`DAT_801d927c`); seeded from the locked cast power.
    pub(super) line_record: i32,
    /// Line depth (`DAT_801d9298`).
    pub(super) depth: i32,
    /// Fish lateral offset during the fight (dart push accumulator).
    pub(super) lateral: i32,
    pub(super) fight_species: Option<usize>,
    pub(super) fish: FishAi,
    pub(super) gauge: TensionGauge,
    /// Fight strength (`DAT_801d91b8`), summed at the hook.
    pub(super) strength: i32,
    /// The hooked fish object's render scale (`+0x72`, `DAT_801D9108`).
    pub(super) fish_scale: u16,
    /// Points awarded by the last landed catch.
    pub(super) last_award: i32,
    /// The catch's from-right banner timer `DAT_801D915C`, seeded `1` at
    /// the catch: while it runs, the mode SM tail clears the leave gate
    /// (`clear s7` at `0x801D01F8`); it advances by the frame step while
    /// `FUN_801D75DC` still draws (under [`BANNER_FRAMES`]) and is zeroed
    /// the frame it stops.
    pub(super) catch_banner: i32,
    /// The line-break banner timer `DAT_801D9164`, seeded `1` by the break
    /// arm (`0x801D3C54`). State `0x28` returns to the shore the frame
    /// `FUN_801D7528` stops drawing (`0x801CFEF0..0x801CFF04`).
    pub(super) break_banner: i32,
    /// The landed catch's result-plate counter (the result actor's `+0x1A`
    /// in `FUN_801D5298`): `0` until the lift seats it, `+4` per frame step, held at
    /// `0x1000`. [`PondSession::catch_result`] derives the plate's brightness
    /// and the name's rise from it.
    pub(super) result_ramp: i32,
    /// The landed fish's lift ahead of the plate: the line actor's `+0x22`
    /// timer through its sub-state `4` (`FUN_801D4948`), `Some` from the
    /// landing until the frame it passes [`LIFT_SEAT_FRAMES`]. That frame
    /// raises `DAT_801D9294` (`0x801D5208`); the lead's tick spawns the result
    /// actor (record `0x801D9024`, tick `FUN_801D5298`) off it, so the plate's
    /// counter runs only once this is `None`.
    pub(super) lift_timer: Option<i32>,
    /// The result actor's credit word `+0x2A` (`FUN_801D5298`): `0` until
    /// its first tick adds the award to the point total (`0x801D5590..
    /// 0x801D55CC`), `1` until the plate's level reaches `0x100` and the
    /// best catch is weighed (`0x801D55DC..0x801D561C`), then `2`.
    pub(super) credit_stage: u8,
    /// The phase the last [`PondSession::tick`] started in: the driver's
    /// state word as its switch ran, ahead of the actor ticks that can move
    /// it (the lure tick lands a catch after the driver's tail has drawn).
    pub(super) tick_entry: PondPhase,
    /// The no-lure screen took its face-button edge: the session asks its
    /// host to leave the venue (state `200`, the exit fade).
    pub(super) exit_requested: bool,
    /// State `200`'s fade counter `DAT_801D90C0`, live once the venue's exit
    /// started (the hub's row 4 or the no-lure screen's edge); `None` before.
    pub(super) exit_fade: Option<i32>,
    /// The shore's fade-in on a return to it ([`PondSession::shore_fade_level`]):
    /// `Some(None)` through state `10`'s own frame, which sets the level
    /// `DAT_801D905C` to `0xFF`, then `Some(Some(level))` through state
    /// `0xB`'s frames; `None` once the shore takes the pad.
    pub(super) shore_fade: Option<Option<i32>>,
    /// Whether the shore's lure gate may park the session
    /// ([`PondSession::shore_lure_gate`]): set unless the session was entered
    /// with no lure at all, which retail's signboard refuses and only a host's
    /// launcher does ([`PondSession::disarm_lure_gate`]).
    pub(super) lure_gate_armed: bool,
    pub(super) events: Vec<PondEvent>,
    /// The venue the lure is cast into, once a host attaches one.
    pub(super) venue_map: Option<PondVenue>,
    /// The live cast lure (`0x801D9174` / `0x801D918C`), from the cast lock
    /// until the line is reeled back in.
    pub(super) lure_actor: Option<crate::fishing_actors::LureActor>,
    /// The angler's `+0x26` the lure flies and sways off.
    pub(super) lure_facing: i16,
    /// How long each reel button has been held, in vsyncs, and the countdown to
    /// the next auto-repeat pulse (`0x8007B93C`, `0x8007B940`): a pulse carries
    /// what stayed held through the last 32 vsyncs, every 8.
    pub(super) reel_held_for: [i32; 2],
    pub(super) reel_repeat_in: i32,
    /// Vsyncs left in the current game frame ([`PondSession::vsync`]).
    pub(super) vsync_phase: i32,
    /// The frame driver's step law over the pond's frames
    /// ([`super::PondPacer`]).
    pub(super) pacer: super::PondPacer,
    /// Run each frame on the step its cost gives ([`super::PondPacer`]);
    /// off, every frame runs on the floor ([`VENUE_FRAME_STEP`]).
    pub(super) frame_cost: bool,
    /// The frames cost what a console's do
    /// ([`super::pacing::CONSOLE_WORK_PER_MILLE`]), not PCSX-Redux's.
    pub(super) console_cost: bool,
    /// A harness's word on the next vsync ([`PondSession::seat_frame`]).
    pub(super) seated_frame: Option<Option<u8>>,
    /// The catch HUD's words as the last frame found them
    /// ([`PondSession::catch_hud`]).
    pub(super) driver_hud: Option<super::PondCatchHud>,
    /// The line record and the lure's point as the last frame found them
    /// ([`PondSession::in_water_from`]).
    pub(super) lure_found: Option<crate::fishing_actors::InWaterFound>,
    /// Frames on the plate since the lift seated it.
    pub(super) plate_frame: u32,
    /// The edges of the vsyncs the current game tick has not run yet.
    pub(super) pending_input: Option<PondInput>,
    /// The frame step the last [`PondSession::vsync`] ran the pond at, `0`
    /// on a vsync that ran no game tick.
    pub(super) vsync_step: i32,
    /// `DAT_801D9100` / `DAT_801D9104`: the fish's swim from last frame's tick.
    pub(super) last_swim: (i32, i32),
    /// The fish's surge `DAT_801D90F4`, which lowers the rod's bend clamp.
    pub(super) surge: i32,
    /// Last frame's lure probe - the water class the strike credit and the
    /// hooked fish's weight come off.
    pub(super) lure_probe: crate::fishing_actors::LureProbe,
    /// The venue's hub menu, while it is up ([`crate::fishing_hub`]).
    pub(crate) hub: Option<crate::fishing_hub::FishingHub>,
    /// The rod actor (`FUN_801D1C5C`), from the cast lock until its recover
    /// swing retires it.
    pub(super) rod_actor: Option<crate::fishing_actors::RodActor>,
    /// This frame's line, once a host has projected the fish end
    /// ([`Self::line_frame`]); cleared by every [`Self::tick`].
    pub(super) line: Option<crate::fishing_actors::FishingLine>,
    /// Whether [`Self::line_frame`] has run since the last tick.
    pub(super) line_latched: bool,
    /// The line-break latch's off-screen value (`DAT_801D91A4 = 3`): the
    /// cast's spawn point projected outside the frame's `x` band on a
    /// line frame. Cleared by the cast lock (`0x801CFBEC`), sticky until
    /// then, and spent by the first in-water line frame
    /// ([`Self::line_frame_retail`]).
    pub(super) offscreen_latch: bool,
    /// The fish end's last unclipped screen point (`0x801D9198`), which the
    /// next frame's rod yaw is measured against.
    pub(super) line_fish_prev: Option<(i16, i16)>,
    /// The rod-creak countdown `_DAT_801D90C4`, in vsyncs.
    pub(super) creak_timer: i32,
    /// Creak cues raised since the last [`Self::take_rod_creaks`].
    pub(super) rod_creaks: u32,
    /// The reel whirr's key-ons (`true`) and key-offs since the last
    /// [`Self::take_reel_voice`].
    pub(super) reel_voice: Vec<bool>,
    /// Lure items the line breaks consumed since the last
    /// [`Self::take_spent_lures`] (`FUN_80042310(lure + 0x9D, 1)` at
    /// `0x801D3C20`), one item id per break.
    pub(super) spent_lures: Vec<u32>,
}

/// The venue bytes a host attaches so the cast lure has a world to land in.
///
/// Retail reads both regions off the one resident scene buffer
/// (`*_DAT_1F8003EC`); the port keeps the same buffer and the parsed
/// `+0x10000` region block beside it, because
/// [`legaia_engine_field::field_regions::RegionTable`] borrows rather than owns.
#[derive(Debug, Clone)]
pub struct PondVenue {
    /// The venue scene's `.MAP` buffer.
    pub map: Vec<u8>,
    /// Its `+0x10000` region block (`legaia_engine_scene::scene::Scene::field_map_region_block`).
    pub region_block: Option<Vec<u8>>,
    /// The angler's world `x` - the point the cast offsets from.
    pub anchor_x: i16,
    /// The angler's world `z`.
    pub anchor_z: i16,
    /// The lead actor's footing `+0x16`.
    pub anchor_y: i16,
    /// The angler's facing (`actor[+0x26]`), the polar offset's angle.
    pub facing: i16,
    /// The venue scene's three rods and their bend - the geometry the
    /// line's rod end is a vertex of ([`crate::fishing_actors::RodMesh`]).
    pub rod_mesh: Option<crate::fishing_actors::RodMesh>,
}

/// The venue's frame-step floor: the fishing init stores `2` to
/// `_DAT_8007B9D8` (`li v0,2` / `sw v0,-0x4628(v1)` at
/// `0x801CF33C..0x801CF344`), so the master frame driver's resolver never
/// writes a step under it to `DAT_1F800393`. The pond's frames run on the
/// step their cost gives over it ([`super::PondPacer`]); with the frame cost
/// off ([`PondSession::set_frame_cost`]) every frame runs on the floor.
///
/// A cast reads the step straight off the spawn: the lure starts
/// `200 * step` units out (`FUN_801D7BB8`'s scale), and
/// `minigame_fishing_retail_lure_cast` holds its spawn `400` in front of the
/// lead (`z` `4880` against `4480`): the lock frame ran on `2`.
pub const VENUE_FRAME_STEP: i32 = 2;

/// Wind-up frames before the power meter opens: state `0xd` adds the frame
/// step to `DAT_801D9054` and leaves once it exceeds `0xC` (`slti v0,v0,0xd`
/// at `0x801CFA40`), so thirteen frames at step `1`.
pub const WINDUP_FRAMES: i32 = 13;

/// Frames a fishing banner draws (`slti v0,a0,0xc8` in `FUN_801D75DC` and
/// `FUN_801D7528`): the catch's from-right banner holds the leave gate shut,
/// and the line-break pair parks state `0x28`, for this long.
pub const BANNER_FRAMES: i32 = 0xC8;

/// The result plate's counter at which it sets the accept word
/// `DAT_801D90BC`: the plate's level `clamp(ramp - 0x180, 0, 0x100)` reaches
/// `0x100` (`FUN_801D5298`, `0x801D55DC..0x801D5614`). States `0x21` / `0x22`
/// load the word as the leave gate.
pub const RESULT_ACCEPT_RAMP: i32 = 0x280;

/// The landed fish's lift, in frame-step units on the line actor's `+0x22`:
/// sub-state `4` tests `+0x22 < 0xD3` as the frame starts and adds the step
/// last (`slti v0,v0,0xd3` at `0x801D5144`, `addu` at `0x801D526C`), so the
/// frame whose starting timer is past `0xD2` seats the result actor - frame
/// `0xD4` of the lift at step `1`, counting the landing frame as the first.
pub const LIFT_SEAT_FRAMES: i32 = 0xD2;
