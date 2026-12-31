//! Scene-transition **streaming actor** - the five-state machine that
//! streams the destination scene's bundle during a transition and then hands
//! the game to MAIN INIT.
//!
//! (The `PORT:` tag sits on [`SceneTransitionActor::tick`], the item that
//! implements the body.)
//!
//! `FUN_8001FD44` - the name-based scene-change packet - spawns this actor
//! from descriptor `0x80070734`, whose `+0x8` handler word reads
//! `0x80021934` (`docs/subsystems/asset-loader.md` has the descriptor
//! family; the word is on the disc in `extracted/SCUS_942.54`). The actor
//! then owns the whole transition: it holds a countdown while the fade runs,
//! streams `DATA\FIELD\<scene>.LZS` into the shared asset buffer
//! `_DAT_8007B85C`, and writes the game-mode global.
//!
//! ## The entry is `0x80021934`, not `0x80021940`
//!
//! Ghidra's body starts at the `addiu sp,sp,-0x120` prologue, but three
//! instructions sit in front of it, in never-analyzed space:
//!
//! ```text
//! 80021934  lui  v0, 0x1f80
//! 80021938  lbu  v0, 0x393(v0)     ; v0 = DAT_1F800393, the frame-skip factor
//! 8002193c  lw   v1, 0x710(gp)     ; v1 = the transition countdown
//! 80021940  addiu sp, sp, -0x120   ; <- what Ghidra calls the entry
//! ...
//! 80021960  subu v1, v1, v0        ; countdown -= dt
//! 80021968  sw   v1, 0x710(gp)
//! ```
//!
//! (read from `extracted/SCUS_942.54` at file offset `0x12134`; the load
//! base is the EXE header's `dst = 0x80010000` at file `0x800`). A call
//! landing on `0x80021940` would run that subtract on whatever `v0`/`v1`
//! happened to hold, which is why the port is of `0x80021934`. The countdown
//! decrement is therefore **unconditional** - it happens before the state
//! dispatch and even for out-of-range states.
//!
//! ## The five states (jump table `0x80010760`)
//!
//! | state | target | body |
//! |---|---|---|
//! | 0 | `0x80021990` | set the transition screen byte `DAT_8007B648 = 0x80`, seed the countdown to `0x46`, advance only while the start gate `_DAT_8007BC20` is zero |
//! | 1, 3 | `0x800219FC` | advance when the CD queue `FUN_8003DE7C(1)` reports idle |
//! | 2 | `0x800219BC` | index arm: stream chunk `DAT_8007B768 + 3`, cache the byte size at `gp+0x73C`, advance |
//! | 4 | `0x80021A20` | wait for the countdown to go negative, then stream by path and hand off |
//!
//! States 1 and 3 share a jump-table target, which is why the table has five
//! rows but four bodies.
//!
//! ## Index arm vs path arm
//!
//! `FUN_8001EEF0` resolves **by index** only when `_DAT_8007B868 == 0 &&
//! _DAT_8007B8C2 != 0` (`0x8001EEF0..0x8001EF3C`), and by path otherwise.
//! This actor splits on the same `_DAT_8007B8C2`: state 2 issues the stream
//! when it is non-zero, state 4 when it is zero. `main` writes the word at
//! boot (`0x80015F08 sh v0,0x5aa(gp)`, from `FUN_8003F084`) and a retail boot
//! sets it, so **state 2's index arm is the one that runs**; state 4's path
//! arm, with its name-buffer rotation, is the dev branch. Both arms reach the
//! same hand-off on the same tick, so the hold's length does not depend on
//! the word ([`docs/subsystems/boot.md`](../../../docs/subsystems/boot.md)).
//!
//! ## The path
//!
//! State 4 builds `DATA\FIELD\` + the active scene name + `.LZS`. The prefix
//! is the 12-byte literal at `0x800106C4` and the suffix the one at
//! `0x8007B3CC`; both read out of `extracted/SCUS_942.54`. Ghidra names the
//! prefix symbol `s_DATA_FIELD_`, which is its identifier-safe mangling of
//! the backslashes - the byte string is `DATA\FIELD\`, matching the
//! `DATA\FIELD\<scene>.MAP` sidecars the field loader stages.
//!
//! Before building it, state 4 rotates the three scene-name buffers -
//! `0x80084558 <- 0x80084548 <- 0x800915C8` - so the previous scene name is
//! preserved one slot back while the pending one moves into the active slot.
//!
//! ## Where it runs
//!
//! The retail call site is known and singular. An address-reference scan
//! (`find-address-word-refs.py --prot 80021934`) finds exactly one reference
//! to the handler: the template word at `0x8007073C`, i.e. descriptor
//! `0x80070734 + 8`. That descriptor is spawned by the scene-change packet
//! `FUN_8001FD44`, whose port is `FieldHostImpl::scene_transition_named`
//! (`world/vm_hosts.rs`).
//!
//! The port seats the actor in [`SceneTransitionHold`]: `SceneHost::tick`
//! parks every named transition and every overworld-portal crossing there,
//! ticks the actor while the departing scene keeps running - in the
//! retail-faithful mode on each vsync that opens a game frame, with the frame
//! step, the chunk read running on every vsync; in the default every vsync at
//! a step of one - and commits the switch on the tick the actor writes the
//! mode-2 hand-off. The streaming half (the `.LZS` stream
//! into `_DAT_8007B85C`, the name-buffer rotation) is done by the
//! `legaia_engine_scene::scene::Scene` load the commit runs, so those effects are read
//! and dropped.
//!
//! The hold is what makes a door look like retail. Retail keeps the
//! departing scene running for `0x46` frames (plus the stream) before MAIN
//! INIT - measured as 78 vsyncs between the packet and the destination's
//! entry stamp on a `map01` -> `town0c` door
//! ([`encounter.md`](../../../docs/formats/encounter.md#the-window-is-not-cleared-with-the-scene)).
//! The departing record's exit fade (`34 05 FF FF FF 41 00`, a
//! `0x41`-frame ramp issued just before the `0x3F` on most doors) plays
//! inside it. Without the hold the port cut every door before its exit fade
//! landed.

/// States the machine dispatches. `actor+0x1A` values at or above this fall
/// through to the epilogue (`sltiu v0, a0, 0x5` at `0x80021964`).
pub const STATE_COUNT: u16 = 5;

/// `gp+0x710` seed in state 0 - the transition countdown, in display frames.
pub const TRANSITION_COUNTDOWN: i32 = 0x46;

/// `DAT_8007B648` value state 0 writes. The in-field save/load driver
/// ([`crate::field_save_screen_actor`]) clears the same byte when it retires.
pub const TRANSITION_SCREEN_BYTE: u8 = 0x80;

/// The destination bundle is the scene block's raw TOC entry `base + 3`.
pub const DATA_FIELD_CHUNK_BIAS: i16 = 3;

/// `_DAT_8007B83C` value the hand-off writes: mode 2, MAIN INIT.
pub const HANDOFF_GAME_MODE: u16 = 2;

/// The 12-byte literal at `0x800106C4`, backslashes and all.
pub const PATH_PREFIX: &str = r"DATA\FIELD\";

/// The suffix at `0x8007B3CC`.
pub const PATH_SUFFIX: &str = ".LZS";

/// `FUN_8001EEF0` returns a **sector** count; `gp+0x73C` caches it as bytes.
pub fn staged_byte_size(sectors: i32) -> i32 {
    sectors << 11
}

/// Build the path state 4 streams: `DATA\FIELD\<scene>.LZS`.
pub fn bundle_path(scene_name: &str) -> String {
    format!("{PATH_PREFIX}{scene_name}{PATH_SUFFIX}")
}

/// The globals one tick reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SceneTransitionInput<'a> {
    /// `DAT_1F800393` - the adaptive frame-skip factor, subtracted from the
    /// countdown every tick.
    pub dt: u8,
    /// `_DAT_8007BC20` - state 0 holds while this is non-zero.
    pub start_gate: i32,
    /// `_DAT_8007B8C2 != 0` - the index-resolution arm. Set on retail.
    pub index_mode: bool,
    /// `FUN_8003DE7C(1) != 0` - the CD queue is still working.
    pub stream_busy: bool,
    /// `DAT_8007B768` - the staged scene block index the index arm uses.
    pub staged_index: i16,
    /// `_DAT_8007B9A0` - the pending destination index state 4 promotes into
    /// `DAT_8007B768`.
    pub pending_index: u16,
    /// `0x80084548` - the active scene name.
    pub scene_name: &'a str,
}

/// What a tick asks the host to do, in emission order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SceneTransitionEffect {
    /// `uRam8007BA24 = 0`, run unconditionally at the head of every tick
    /// before the state dispatch.
    ClearTransitionScratch,
    /// `DAT_8007B648 = value`.
    SetTransitionScreenByte(u8),
    /// `gp+0x710 = value` - an absolute seed, which overwrites the decrement
    /// this same tick performed.
    SeedCountdown(i32),
    /// State 2's index arm: `FUN_8001EEF0(<scratch>, chunk, _DAT_8007B85C, 0)`.
    /// The host caches [`staged_byte_size`] of the returned sector count at
    /// `gp+0x73C`.
    StreamChunkByIndex {
        /// `DAT_8007B768 + 3`.
        chunk: i16,
    },
    /// `0x80084558 <- 0x80084548 <- 0x800915C8`.
    RotateSceneNameBuffers,
    /// `DAT_8007B768 = _DAT_8007B9A0`.
    SetStagedIndex(u16),
    /// State 4's path arm: `FUN_8001EEF0(path, chunk, _DAT_8007B85C, 0)`.
    StreamBundleByPath {
        /// `DATA\FIELD\<scene>.LZS`.
        path: String,
        /// `DAT_8007B768 + 3`, after the promotion above.
        chunk: i16,
    },
    /// `_DAT_8007B9EC = 1` - the bundle is staged.
    MarkBundleStaged,
    /// `_DAT_8007B83C = mode`.
    EnterGameMode(u16),
}

/// The actor's own state: `actor+0x1A` plus the countdown it owns at
/// `gp+0x710`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SceneTransitionActor {
    /// `actor+0x1A`.
    pub state: u16,
    /// `gp+0x710`. A global in retail, but this actor is the only writer of
    /// it during a transition.
    pub countdown: i32,
}

impl SceneTransitionActor {
    /// One frame.
    ///
    /// PORT: FUN_80021934
    ///
    /// Run by [`SceneTransitionHold::tick`], which `SceneHost::tick` drives
    /// for every parked scene change on both hosts.
    pub fn tick(&mut self, input: SceneTransitionInput<'_>) -> Vec<SceneTransitionEffect> {
        use SceneTransitionEffect as E;
        let mut out = vec![E::ClearTransitionScratch];
        self.countdown -= i32::from(input.dt);

        if self.state >= STATE_COUNT {
            return out;
        }

        match self.state {
            0 => {
                out.push(E::SetTransitionScreenByte(TRANSITION_SCREEN_BYTE));
                out.push(E::SeedCountdown(TRANSITION_COUNTDOWN));
                self.countdown = TRANSITION_COUNTDOWN;
                if input.start_gate == 0 {
                    self.state += 1;
                }
            }
            1 | 3 => {
                if !input.stream_busy {
                    self.state += 1;
                }
            }
            2 => {
                if input.index_mode {
                    out.push(E::StreamChunkByIndex {
                        chunk: input.staged_index.wrapping_add(DATA_FIELD_CHUNK_BIAS),
                    });
                }
                self.state += 1;
            }
            _ => {
                // State 4. The countdown gate is the only thing holding the
                // stream back while the fade plays.
                if self.countdown >= 0 {
                    return out;
                }
                if !input.index_mode {
                    out.push(E::RotateSceneNameBuffers);
                    out.push(E::SetStagedIndex(input.pending_index));
                    out.push(E::StreamBundleByPath {
                        path: bundle_path(input.scene_name),
                        chunk: (input.pending_index as i16).wrapping_add(DATA_FIELD_CHUNK_BIAS),
                    });
                }
                out.push(E::MarkBundleStaged);
                out.push(E::EnterGameMode(HANDOFF_GAME_MODE));
            }
        }
        out
    }
}

/// World ticks a [`SceneTransitionHold`] parks a transition for at a frame
/// step of `1` (every engine tick is one display frame): state 0 plus three
/// one-tick states, then state 4 until the [`TRANSITION_COUNTDOWN`] goes
/// negative. A fixture that crosses a door budgets this on top of what the
/// door record itself takes.
pub const HOLD_TICKS: usize = 72;

/// What a held transition will do when the hold releases: the request the
/// scene-change packet (`FUN_8001FD44`) parked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HeldTransition {
    /// A named scene change (field-VM op `0x3F`, or a travel art):
    /// `(scene, entry_x, entry_z, dir)`, the
    /// `legaia_engine_core::world::World::pending_named_scene_transition` shape.
    Named(String, u8, u8, u8),
    /// An overworld portal crossing: `(dest_index, entity slot)`, the
    /// `FieldEvent::WorldMapTransition` shape. Retail runs the entrance's
    /// partition-2 record there, whose `0x3F` is the same packet.
    Portal(u16, u8),
}

impl HeldTransition {
    /// The destination label the packet wrote, for the actor's path build
    /// (`None` for a portal, whose name lives in the entity config).
    fn scene_name(&self) -> &str {
        match self {
            HeldTransition::Named(name, ..) => name,
            HeldTransition::Portal(..) => "",
        }
    }
}

/// A scene change parked behind the streaming actor's countdown - the seat
/// [`SceneTransitionActor`] runs on.
///
/// Retail's scene-change packet spawns the actor and returns; the departing
/// scene keeps running under it while state 0 seeds the [`TRANSITION_COUNTDOWN`]
/// and state 4 waits for it to go negative, and only then does MAIN INIT
/// load the destination. `legaia_engine_scene_host::scene_host::SceneHost::tick` parks every
/// transition here, ticks the actor once a game frame with the frame step
/// ([`SceneTransitionHold::tick_vsync`]), and commits the switch on the tick
/// the actor writes the mode-2 hand-off.
/// While a hold is parked the departing scene's player is engaged
/// (`World::script_context_engages_player`), as retail's parked door record
/// keeps it.
///
/// The index arm is fixed at its retail-boot value (`index_mode = true`).
/// The CD queue reads busy for [`Self::stream_vsyncs`] after state 2 issues
/// its chunk read: `0` in the port's default (its `Scene` load is
/// synchronous, so the hold is the countdown plus the machine's own four
/// state steps), the chunk's read time in the retail-faithful mode, where a
/// large destination holds the departure past the countdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneTransitionHold {
    /// The actor.
    pub actor: SceneTransitionActor,
    /// The parked request.
    pub request: HeldTransition,
    /// World ticks spent parked so far.
    pub ticks: u32,
    /// Vsyncs the CD queue stays busy with the chunk state 2 streams
    /// ([`SceneTransitionEffect::StreamChunkByIndex`]), which states 1 and 3
    /// wait out (`FUN_8003DE7C(1)`); `0` reads it at once. A host that runs
    /// retail's load timing sets it from the chunk's size
    /// ([`chunk_stream_vsyncs`]).
    pub stream_vsyncs: u32,
    /// The sectors of that chunk, whose interrupts the frames under the read
    /// take ([`Self::chunk_read`]).
    pub stream_sectors: u16,
    /// Vsyncs since state 2 issued the read, `None` ahead of it.
    read_age: Option<i32>,
    /// Vsyncs of the issued chunk read still to run.
    stream_left: u32,
    /// The CD-XA drive word `_DAT_8007BC20` reads non-zero
    /// ([`SceneTransitionInput::start_gate`]): a field voice clip is still
    /// reading, or a seek-ahead parked the head. The host sets it before
    /// each tick; state 0 holds the departure while it is set.
    pub start_gate: bool,
    /// The packet came out of a context that stood last on its list, so the
    /// actor's first tick is the next frame's walk
    /// ([`Self::behind_the_walk`]).
    pub waits_next_walk: bool,
}

/// CPU cycles from the read command (`CdlReadN`, `0x06`) to a read's
/// **second** sector on PCSX-Redux. The first sector is in two sector times
/// after the command, and the drive then waits thirty more for the changed
/// location (`cdrom.cc`, `m_locationChanged`): the driver's count `gp+0x968`
/// falls to `n - 1` ahead of the wait
/// (`scripts/pcsx-redux/autorun_departure_read_phase.lua`). The chunk stream
/// `FUN_8001EEF0` -> `FUN_8003EB98` queues the read (`FUN_8003E800`, count at
/// `gp+0x97C`, `FUN_8003F128`), and the driver issues `CdlSetloc`,
/// `CdlSetmode` (`0xA0`, double speed) and `CdlReadN` from its callbacks
/// within a fiftieth of a vsync. `autorun_field_cd_trace.lua` recordings of
/// the `map03` -> `son`, `map03` -> `doman` and `map01` -> `town01`
/// departures read `7_229_8xx` cycles on every read, whatever its distance
/// from the head (the chunk's and the field overlay's after it alike).
pub const READ_SECOND_SECTOR_CYCLES: u64 = 7_229_850;

/// CPU cycles a sector takes at double speed: `150` a second (the same
/// recordings' sector interrupts stand `225_800` apart).
pub const READ_SECTOR_CYCLES: u64 = 33_868_800 / 150;

/// CPU cycles from the read command to a read's first sector on PCSX-Redux
/// ([`READ_SECOND_SECTOR_CYCLES`]).
pub const READ_FIRST_SECTOR_CYCLES: u64 = 2 * READ_SECTOR_CYCLES;

/// CPU cycles from the last sector to the read's end: the driver issues the
/// `CdlPause` (`0x09`) from the last sector's interrupt and its completion
/// answers `11_500` cycles later, which sets the driver state `6` the poll
/// `FUN_8003DE7C(1)` reads as idle (`0x8003E034..0x8003E040`).
pub const READ_PAUSE_CYCLES: u64 = 16_000;

/// CPU cycles a vsync spans on PCSX-Redux (`60` Hz).
pub const VSYNC_CYCLES: u64 = 33_868_800 / 60;

/// Vsyncs the CD queue spends streaming a departure's chunk of `sectors`,
/// from the frame state 2 issues it: the wait to the second sector
/// ([`READ_SECOND_SECTOR_CYCLES`]), the rest at double speed
/// ([`READ_SECTOR_CYCLES`]) and the pause ([`READ_PAUSE_CYCLES`]). States 1
/// and 3 poll once a frame, so the departure hands off a frame after the
/// first poll that finds it done. PCSX-Redux door hops
/// (`autorun_door_hop.lua`, `LEGAIA_DEPART_CSV=1`, all at step `2`) read the
/// mode-`0x02` store `76`, `84`, `84` and `92` vsyncs after the countdown's
/// seed behind `jagaroom`'s `143`, `koin2`'s and `balden2`'s `163` and
/// `rayman2`'s `181` sectors: the read issued two frames past the seed and
/// done `69.2` / `77.2` / `84.4` vsyncs later, polled on the next frame and
/// handed off on the frame after, each to the vsync. `map01`'s `129` sectors
/// behind `opurud` are done `63.7` vsyncs after the issue, inside the `64`
/// the poll comes at. A chunk of `82..106`
/// sectors ends inside the countdown (`72`).
// REF: FUN_8003DE7C (the CD-queue poll), FUN_8001EEF0 (the chunk stream), FUN_8003DAA8 (the driver)
pub fn chunk_stream_vsyncs(sectors: u32) -> u32 {
    if sectors == 0 {
        return 0;
    }
    let last = match sectors {
        1 => READ_FIRST_SECTOR_CYCLES,
        n => READ_SECOND_SECTOR_CYCLES + u64::from(n - 2) * READ_SECTOR_CYCLES,
    };
    let cycles = last + READ_PAUSE_CYCLES;
    cycles.div_ceil(VSYNC_CYCLES) as u32
}

/// Vsyncs a read still has to run with `sectors` left to arrive (the driver's
/// count `gp+0x968`, which each sector's interrupt lowers): a sector each
/// [`READ_SECTOR_CYCLES`] and the pause. A harness standing the hold on a
/// state saved mid-read.
pub fn chunk_read_left_vsyncs(sectors: u32) -> u32 {
    if sectors == 0 {
        return 0;
    }
    (u64::from(sectors) * READ_SECTOR_CYCLES + READ_PAUSE_CYCLES).div_ceil(VSYNC_CYCLES) as u32
}

impl SceneTransitionHold {
    /// Park `request` behind a fresh actor (state 0).
    pub fn new(request: HeldTransition) -> Self {
        Self {
            actor: SceneTransitionActor::default(),
            request,
            ticks: 0,
            stream_vsyncs: 0,
            stream_sectors: 0,
            read_age: None,
            stream_left: 0,
            start_gate: false,
            waits_next_walk: false,
        }
    }

    /// The packet was sent from the first slice of a record the walk had just
    /// spawned. `FUN_80020DE0` links the actor at the end of list
    /// `_DAT_8007C34C` (`FUN_80020454`), and the walk `FUN_8002519C` reads a
    /// node's link (`0x800251D8`) ahead of its tick (`0x800252B4`). The fresh
    /// context is the last node, its link already read as zero, so the actor
    /// it spawns is first reached by the next frame's walk. A record that has
    /// run for some frames has nodes behind it, and its actor ticks on the
    /// packet's own frame.
    ///
    /// Per-vsync PCSX-Redux door hops (`autorun_door_hop.lua`,
    /// `LEGAIA_DEPART_CSV=1`) seed the countdown a frame after the packet
    /// writes the scene name on all nine walk-on doors run (`map01`'s to
    /// `suimon` and `jiji`, `vozz`, `ropeway`'s two, `map02`'s to `geremi`,
    /// `deene`, `tunnelb`, `retockin`).
    ///
    /// REF: FUN_8001FD44, FUN_80020DE0, FUN_8002519C
    pub fn behind_the_walk(mut self) -> Self {
        self.waits_next_walk = true;
        self
    }

    /// Hold the drive busy for at least `vsyncs` more: a read another
    /// caller left in flight, which state `1`'s poll waits out.
    ///
    /// `vsyncs` is what the read has left on this vsync, its own share spent.
    /// The tick that follows spends one more ([`Self::tick_vsync`]), so the
    /// count is kept one up.
    pub fn hold_stream_at_least(&mut self, vsyncs: u32) {
        self.stream_left = self.stream_left.max(vsyncs + 1);
    }

    /// The chunk read as the game frame opening on this vsync meets it, ahead
    /// of the actor's tick: its sectors and the vsyncs since the frame that
    /// issued it, `0` on that frame. The driver counts the sectors in from
    /// the CD interrupt (`FUN_8005DAB0` into `FUN_8003EF14`) while the
    /// departing scene runs on.
    ///
    /// REF: FUN_80021934, FUN_8005DAB0, FUN_8003EF14
    pub fn chunk_read(&self) -> Option<(u16, i32)> {
        if self.stream_sectors == 0 {
            return None;
        }
        match self.read_age {
            Some(age) => (self.stream_left > 0).then_some((self.stream_sectors, age + 1)),
            None => (self.actor.state == 2).then_some((self.stream_sectors, 0)),
        }
    }

    /// Vsyncs the drive still has to run.
    pub fn stream_left(&self) -> u32 {
        self.stream_left
    }

    /// Seat the chunk read as still running for `vsyncs` (a harness standing
    /// the hold on a state saved while the actor waits on the CD queue).
    pub fn seat_stream_left(&mut self, vsyncs: u32) {
        self.stream_left = vsyncs;
    }

    /// One actor frame spanning `dt` vsyncs: the read runs on for the frame's
    /// vsyncs, then the actor ticks with the frame step. `true` on the frame
    /// the actor writes [`SceneTransitionEffect::EnterGameMode`] - the switch
    /// commits then.
    ///
    /// REF: FUN_80021934
    pub fn tick(&mut self, dt: u8) -> bool {
        self.ticks += 1;
        self.stream_left = self.stream_left.saturating_sub(u32::from(dt));
        self.read_age = self.read_age.map(|a| a + i32::from(dt));
        self.step_actor(dt)
    }

    /// One vsync. Retail runs the actor from the actor-list walk, once a game
    /// frame with the frame step `DAT_1F800393` (`0x80021938`), so it ticks
    /// only on a vsync that opens a game frame (`frame_step` is `Some`); the
    /// CD read runs on every vsync. A state-`3` poll that finds the read done
    /// steps to state `4` and hands off on the next frame, so a read that ends
    /// between two frames holds the departure to the frame after the next.
    ///
    /// REF: FUN_80021934, FUN_8003DE7C
    pub fn tick_vsync(&mut self, frame_step: Option<u8>) -> bool {
        self.ticks += 1;
        self.stream_left = self.stream_left.saturating_sub(1);
        self.read_age = self.read_age.map(|a| a + 1);
        match frame_step {
            Some(_) if self.waits_next_walk => {
                self.waits_next_walk = false;
                false
            }
            Some(dt) => self.step_actor(dt),
            None => false,
        }
    }

    fn step_actor(&mut self, dt: u8) -> bool {
        let out = self.actor.tick(SceneTransitionInput {
            dt,
            start_gate: i32::from(self.start_gate),
            index_mode: true,
            stream_busy: self.stream_left > 0,
            staged_index: 0,
            pending_index: 0,
            scene_name: self.request.scene_name(),
        });
        if out
            .iter()
            .any(|e| matches!(e, SceneTransitionEffect::StreamChunkByIndex { .. }))
        {
            self.stream_left = self.stream_vsyncs;
            self.read_age = Some(0);
        }
        out.iter()
            .any(|e| matches!(e, SceneTransitionEffect::EnterGameMode(_)))
    }
}

#[cfg(test)]
mod tests {
    use super::SceneTransitionEffect as E;
    use super::*;

    fn input(dt: u8) -> SceneTransitionInput<'static> {
        SceneTransitionInput {
            dt,
            start_gate: 0,
            index_mode: false,
            stream_busy: false,
            staged_index: 0,
            pending_index: 0x54,
            scene_name: "town01",
        }
    }

    /// The whole point of the actor: a retail transition must reach mode 2
    /// with the destination bundle streamed, and it must not get there
    /// before the countdown lapses. Driving it frame by frame is what proves
    /// every state is reachable in order.
    #[test]
    fn a_retail_transition_streams_the_bundle_then_hands_off_to_main_init() {
        let mut a = SceneTransitionActor::default();
        let mut seen_states = vec![a.state];
        let mut effects = Vec::new();
        for _ in 0..200 {
            let out = a.tick(input(3));
            let handed_off = out.contains(&E::EnterGameMode(HANDOFF_GAME_MODE));
            effects.extend(out);
            if a.state != *seen_states.last().unwrap() {
                seen_states.push(a.state);
            }
            if handed_off {
                break;
            }
        }
        assert_eq!(seen_states, vec![0, 1, 2, 3, 4], "every state is reached");
        assert!(effects.contains(&E::SetTransitionScreenByte(TRANSITION_SCREEN_BYTE)));
        assert!(effects.contains(&E::RotateSceneNameBuffers));
        assert!(effects.contains(&E::SetStagedIndex(0x54)));
        assert!(effects.contains(&E::StreamBundleByPath {
            path: r"DATA\FIELD\town01.LZS".to_string(),
            chunk: 0x54 + 3,
        }));
        assert!(effects.contains(&E::MarkBundleStaged));
        // The terminal value is the documented one, and nothing before it.
        let handoffs = effects
            .iter()
            .filter(|e| matches!(e, E::EnterGameMode(_)))
            .count();
        assert_eq!(handoffs, 1);
    }

    /// State 0 is a gate, not a pass-through: while `_DAT_8007BC20` is set
    /// the actor re-seeds the countdown every frame and never advances, so a
    /// transition cannot start early.
    #[test]
    fn state_zero_holds_and_re_seeds_while_the_start_gate_is_set() {
        let mut a = SceneTransitionActor::default();
        for _ in 0..10 {
            let out = a.tick(SceneTransitionInput {
                start_gate: 1,
                ..input(3)
            });
            assert_eq!(a.state, 0);
            assert_eq!(a.countdown, TRANSITION_COUNTDOWN);
            assert!(out.contains(&E::SeedCountdown(TRANSITION_COUNTDOWN)));
        }
        a.tick(input(3));
        assert_eq!(a.state, 1);
    }

    /// The hold reads the drive word its host sets: a departure behind a
    /// voice clip still reading waits in state 0, and the countdown starts
    /// from the vsync the word clears, not from the request.
    #[test]
    fn a_hold_waits_on_the_drive_word_and_counts_down_after_it_clears() {
        let mut hold = SceneTransitionHold::new(HeldTransition::Portal(3, 1));
        hold.start_gate = true;
        for _ in 0..300 {
            assert!(!hold.tick_vsync(Some(1)), "a held departure never commits");
        }
        assert_eq!(hold.actor.state, 0);
        hold.start_gate = false;
        let mut after = 0u32;
        while !hold.tick_vsync(Some(1)) {
            after += 1;
            assert!(after < 200, "the released hold never commits");
        }
        assert!(after >= TRANSITION_COUNTDOWN as u32, "{after}");
    }

    /// The hand-off waits for the countdown to go **negative**, not to reach
    /// zero, and the wait is denominated in display frames - so the cadence
    /// changes the tick count but not the elapsed frames.
    #[test]
    fn the_handoff_waits_for_the_countdown_in_display_frames() {
        for dt in [1u8, 2, 3, 5] {
            let mut a = SceneTransitionActor {
                state: 4,
                countdown: TRANSITION_COUNTDOWN,
            };
            let mut ticks = 0;
            loop {
                let out = a.tick(input(dt));
                ticks += 1;
                if out.contains(&E::EnterGameMode(HANDOFF_GAME_MODE)) {
                    break;
                }
                assert!(ticks < 500, "never handed off at dt {dt}");
            }
            let elapsed = ticks * u32::from(dt);
            assert!(
                elapsed > TRANSITION_COUNTDOWN as u32,
                "dt {dt}: handed off after only {elapsed} display frames"
            );
            assert!(
                elapsed < TRANSITION_COUNTDOWN as u32 + u32::from(dt) + 1,
                "dt {dt}: overshot to {elapsed} display frames"
            );
        }
    }

    /// Retail (`_DAT_8007B8C2 != 0`) streams by index in state 2 and state 4
    /// only hands off; a dev build with the flag clear streams by path in
    /// state 4. Exactly one stream is issued either way.
    #[test]
    fn the_two_resolution_arms_are_exclusive() {
        for index_mode in [false, true] {
            let mut a = SceneTransitionActor::default();
            let mut streams = 0;
            for _ in 0..200 {
                let out = a.tick(SceneTransitionInput {
                    index_mode,
                    staged_index: 0x54,
                    ..input(3)
                });
                streams += out
                    .iter()
                    .filter(|e| {
                        matches!(
                            e,
                            E::StreamChunkByIndex { .. } | E::StreamBundleByPath { .. }
                        )
                    })
                    .count();
                if out.contains(&E::EnterGameMode(HANDOFF_GAME_MODE)) {
                    break;
                }
            }
            assert_eq!(streams, 1, "index_mode {index_mode}");
        }
    }

    /// Both arms name the same chunk - the scene block's raw TOC entry
    /// `base + 3` - which is what makes dev and retail load identical bytes.
    #[test]
    fn both_arms_resolve_the_same_chunk() {
        let mut dev = SceneTransitionActor {
            state: 2,
            countdown: 0,
        };
        let by_index = dev.tick(SceneTransitionInput {
            index_mode: true,
            staged_index: 0x54,
            ..input(0)
        });
        let mut retail = SceneTransitionActor {
            state: 4,
            countdown: -1,
        };
        let by_path = retail.tick(SceneTransitionInput {
            pending_index: 0x54,
            ..input(0)
        });
        assert!(by_index.contains(&E::StreamChunkByIndex { chunk: 0x57 }));
        assert!(by_path.contains(&E::StreamBundleByPath {
            path: r"DATA\FIELD\town01.LZS".to_string(),
            chunk: 0x57,
        }));
    }

    /// States 1 and 3 share a jump-table row: both stall until the CD queue
    /// reports idle.
    #[test]
    fn the_two_queue_waits_stall_until_the_cd_queue_is_idle() {
        for state in [1u16, 3] {
            let mut a = SceneTransitionActor {
                state,
                countdown: 0,
            };
            for _ in 0..5 {
                a.tick(SceneTransitionInput {
                    stream_busy: true,
                    ..input(1)
                });
                assert_eq!(a.state, state);
            }
            a.tick(input(1));
            assert_eq!(a.state, state + 1);
        }
    }

    /// The countdown decrement precedes the dispatch, so it runs even for a
    /// state the table does not cover.
    #[test]
    fn the_countdown_runs_for_out_of_range_states() {
        let mut a = SceneTransitionActor {
            state: 9,
            countdown: 100,
        };
        let out = a.tick(input(4));
        assert_eq!(a.state, 9);
        assert_eq!(a.countdown, 96);
        assert_eq!(out, vec![E::ClearTransitionScratch]);
    }

    /// `FUN_8001EEF0` returns sectors; the cache is bytes.
    #[test]
    fn staged_byte_size_converts_sectors_to_bytes() {
        assert_eq!(staged_byte_size(1), 2048);
        assert_eq!(staged_byte_size(0x54), 0x54 * 2048);
    }

    /// The hold is the countdown plus the machine's four state steps: state 0
    /// seeds `0x46`, states 1..3 take a tick each, and state 4 releases on
    /// the tick the countdown goes negative - 72 ticks at a frame step of 1,
    /// half that at the field's usual 2.
    #[test]
    fn a_hold_releases_after_the_countdown_and_four_state_steps() {
        for (dt, want) in [(1u8, HOLD_TICKS as u32), (2, 37)] {
            let mut h = SceneTransitionHold::new(HeldTransition::Named("town01".into(), 1, 2, 0));
            let mut released_at = None;
            for t in 1..=200u32 {
                if h.tick(dt) {
                    released_at = Some(t);
                    break;
                }
            }
            assert_eq!(released_at, Some(want), "dt {dt}");
            assert_eq!(h.ticks, want);
        }
    }

    /// A departure whose chunk read outlasts the countdown hands off a frame
    /// after the poll that finds the read done: `rayman2`'s `181` sectors at
    /// step `2` reach mode `0x02` `92` vsyncs after the seed (PCSX-Redux),
    /// against `72` with no read; `jagaroom`'s `143` at `76`, `koin2`'s `163`
    /// at `84`.
    #[test]
    fn a_long_chunk_read_holds_the_departure_past_the_countdown() {
        let run = |stream_vsyncs: u32| {
            let mut h = SceneTransitionHold::new(HeldTransition::Portal(0, 0));
            h.stream_vsyncs = stream_vsyncs;
            (0..200).find(|_| h.tick(2)).map(|t| t * 2)
        };
        assert_eq!(run(0), Some(72));
        assert_eq!(run(chunk_stream_vsyncs(181)), Some(92));
        assert_eq!(run(chunk_stream_vsyncs(163)), Some(84));
        assert_eq!(run(chunk_stream_vsyncs(143)), Some(76));
        assert_eq!(run(chunk_stream_vsyncs(97)), Some(72));
    }

    /// The chunk read runs from the frame that issues it to its last sector,
    /// a vsync older each tick.
    #[test]
    fn a_departures_chunk_read_ages_until_it_lands() {
        let mut h = SceneTransitionHold::new(HeldTransition::Portal(0, 0));
        h.stream_vsyncs = 10;
        assert_eq!(h.chunk_read(), None, "no sectors, no read");
        h.stream_sectors = 97;
        let mut ages = Vec::new();
        for _ in 0..40 {
            ages.extend(h.chunk_read().map(|(n, age)| {
                assert_eq!(n, 97);
                age
            }));
            h.tick(1);
        }
        assert_eq!(ages, (0..=10).collect::<Vec<_>>());
        assert_eq!(h.stream_left(), 0);
    }

    /// Ticked a vsync at a time, the actor steps only on the vsyncs that open
    /// a game frame, so the hold lands where the frame-stepped one does.
    #[test]
    fn a_vsync_ticked_hold_steps_the_actor_on_frames() {
        for (sectors, want) in [(0u32, 72u32), (181, 92), (143, 76)] {
            let mut h = SceneTransitionHold::new(HeldTransition::Portal(0, 0));
            h.stream_vsyncs = chunk_stream_vsyncs(sectors);
            let at = (0..400u32).find(|v| h.tick_vsync((v % 2 == 0).then_some(2)));
            assert_eq!(at, Some(want), "{sectors} sectors");
        }
    }

    /// A walk-on door's actor first ticks a frame behind the packet, so the
    /// hand-off is a frame later: `vozz`'s and `ropeway`'s doors to their
    /// maps store mode `2` `74` vsyncs behind the packet at step `2`,
    /// `map01`'s to `suimon` `75` at step `3`.
    #[test]
    fn a_first_slice_packet_waits_for_the_next_walk() {
        for (step, want) in [(2u8, 74u32), (3, 75)] {
            let mut h = SceneTransitionHold::new(HeldTransition::Portal(0, 0)).behind_the_walk();
            let on = |v: u32| v.is_multiple_of(u32::from(step)).then_some(step);
            let at = (0..400u32).find(|&v| h.tick_vsync(on(v)));
            assert_eq!(at, Some(want), "step {step}");
        }
    }

    /// Another caller's read holds state 1 until the frame on or after the
    /// vsync it ends on: `deene`'s door finds the battle loader's `16`-sector
    /// read, issued at `17`, done on the frame at `37`.
    #[test]
    fn a_read_in_flight_holds_state_one_to_its_own_end() {
        let mut h = SceneTransitionHold::new(HeldTransition::Portal(0, 0));
        let ends = 36u32;
        let at = (23..80u32).find(|&v| {
            if h.actor.state <= 1 && ends > v {
                h.hold_stream_at_least(ends - v);
            }
            h.tick_vsync((v % 2 == 1).then_some(2));
            h.actor.state == 2
        });
        assert_eq!(at, Some(37));
    }

    /// `opurud`'s departure to `map01` on retail's own frames (PCSX-Redux,
    /// `autorun_departure_read_phase.lua`): the chunk of `129` sectors is
    /// issued at vsync `8343`, the poll at `8407` finds it done, state 4
    /// hands off at `8409` and mode `0x02` reads a vsync later.
    #[test]
    fn opuruds_departure_hands_off_on_retails_frame() {
        let mut h = SceneTransitionHold::new(HeldTransition::Portal(0, 0));
        h.stream_vsyncs = chunk_stream_vsyncs(129);
        let frame = |v: u32| match v {
            8336 => Some(3),
            8340 => Some(4),
            8343..=8385 if (v - 8343u32).is_multiple_of(3) => Some(3),
            8387.. if v % 2 == 1 => Some(2),
            _ => None,
        };
        let at = (8336..8500u32).find(|&v| h.tick_vsync(frame(v)));
        assert_eq!(at, Some(8409));
    }

    /// The read's time is the drive's: a first sector, the wait for the
    /// changed location, then a sector every `0.4` vsyncs. `map01`'s chunk of
    /// `129` is done inside `64` vsyncs, so the poll that comes `64` after
    /// the issue hands `opurud` off.
    #[test]
    fn a_chunk_reads_at_double_speed_behind_the_second_sectors_wait() {
        assert_eq!(chunk_stream_vsyncs(0), 0);
        assert_eq!(chunk_stream_vsyncs(1), 1);
        assert_eq!(chunk_stream_vsyncs(2), 13);
        assert_eq!(chunk_stream_vsyncs(129), 64);
        assert_eq!(chunk_stream_vsyncs(181), 85);
        assert_eq!(chunk_read_left_vsyncs(78), 32);
        assert_eq!(chunk_read_left_vsyncs(0), 0);
    }
}
