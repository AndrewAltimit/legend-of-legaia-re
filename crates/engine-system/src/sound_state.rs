//! Global sound-system state the frame-begin driver services.
//!
//! `FUN_8001698C` (the frame-begin driver - see
//! `legaia_engine_core::world::World::take_frame_begin_skip` and
//! `legaia_engine_audio::sfx_ring`) calls two small SCUS kernels every frame
//! before anything else in the frame runs. Both are ported here.
//!
//! PORT: FUN_800267fc - the timed sound-source auto-release.
//! PORT: FUN_8002689c - the one-shot sound detach.
//!
//! Beside them, the clock of the BGM swap poller `FUN_800243F0` between a
//! mid-scene track start and its install ([`BgmSwapPoller`]).
//!
//! The libsnd calls both of them end in are out of the port's scope; what is
//! portable is the **scheduling**, which is where the behaviour lives.
//! REF: FUN_80065440, FUN_80062AA0, FUN_8002657C, FUN_80064370
//! REF: FUN_8001698C
//! The mode-0 CONFIG INIT caller of the detach, and the frame-end driver +
//! boot init that between them own the `_DAT_8007BA66` dither byte.
//! REF: FUN_80025C68, FUN_80016B6C, FUN_8001D424

/// Timed auto-release of the bound sound source (`FUN_800267FC`).
///
/// Retail keeps three `gp`-relative cells for this:
///
/// | Cell | Meaning |
/// |---|---|
/// | `gp+0x808` | armed flag - zero makes the whole function a no-op |
/// | `gp+0x814` | deadline, in vsyncs |
/// | `gp+0x81C` | elapsed, in vsyncs |
///
/// Every frame, while armed: if `elapsed < deadline` the elapsed count
/// advances by the **adaptive frame step** `DAT_1F800393` (`lbu v0,0x393(v0)`
/// at `0x8002687C`) and nothing else happens. Otherwise the flag clears and
/// the release fires.
///
/// The `subu`/`bgez` pair at `0x8002681C` keeps counting while
/// `deadline - elapsed >= 0`, so a call that finds the two equal still
/// counts and the release fires on the first call that finds elapsed
/// **past** the deadline. Denominating the accumulator in the frame step is the
/// same cadence-invariance every other retail duration has: a deadline of 60
/// expires after 60 vsyncs at any cadence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SoundReleaseTimer {
    /// `gp+0x808`. Zero = disarmed.
    pub armed: bool,
    /// `gp+0x814`, vsyncs.
    pub deadline: i32,
    /// `gp+0x81C`, vsyncs.
    pub elapsed: i32,
}

/// What one [`SoundReleaseTimer::tick`] resolved to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundReleaseTick {
    /// Not armed - the function returned immediately.
    Idle,
    /// Still counting; carries the new elapsed total.
    Counting { elapsed: i32 },
    /// The deadline was reached this frame. The timer is now disarmed.
    ///
    /// `release_voice` is `true` only when retail would actually have run the
    /// teardown: the bound sound-source record's active halfword (`+8` of the
    /// record at `0x8007052C`) is non-zero **and** the field/dual-mode gate
    /// `_DAT_8007B868` is zero. When it is `false` the flag still clears - the
    /// timer disarms either way.
    Fired { release_voice: bool },
}

impl SoundReleaseTimer {
    /// Arm the timer for `deadline` vsyncs from now.
    pub fn arm(&mut self, deadline: i32) {
        self.armed = true;
        self.deadline = deadline;
        self.elapsed = 0;
    }

    /// One frame of `FUN_800267FC`.
    ///
    /// `frame_step` is `DAT_1F800393`; `source_active` is the record's `+8`
    /// halfword being non-zero; `dual_mode_gate` is `_DAT_8007B868` (retail's
    /// field path holds it at zero, which is when the teardown runs).
    pub fn tick(
        &mut self,
        frame_step: u8,
        source_active: bool,
        dual_mode_gate: bool,
    ) -> SoundReleaseTick {
        if !self.armed {
            return SoundReleaseTick::Idle;
        }
        // 0x8002681C: `deadline - elapsed >= 0` keeps counting.
        if self.deadline.wrapping_sub(self.elapsed) >= 0 {
            self.elapsed = self.elapsed.wrapping_add(i32::from(frame_step));
            return SoundReleaseTick::Counting {
                elapsed: self.elapsed,
            };
        }
        // 0x80026830: the flag clears before the gates are even read.
        self.armed = false;
        SoundReleaseTick::Fired {
            release_voice: source_active && !dual_mode_gate,
        }
    }
}

/// Vsyncs the swap poller's settle delay runs: `gp+0x768 = 0x1E` on the
/// stage-0 pass (`0x8002460C`), counted down by the frame step on every call
/// (`0x80024880..0x80024894`). The stage-4 pass waits for it to reach zero.
pub const BGM_SWAP_SETTLE_VSYNCS: u16 = 0x1E;

/// Vsyncs the swap's payload read delivers sectors: `104` double-speed
/// sectors, one every `0.4` vsyncs. PCSX-Redux profiles of the data-ready
/// interrupts (`autorun_field_frame_profile.lua`, the response dispatcher
/// `FUN_8005DAB0`) read `korb3` `P2[2]`'s read of `1023` streaming `104`
/// sectors from `11` vsyncs into stage `3` to `3` vsyncs before stage `4`,
/// and `koin1b` `P2[5]`'s of `1047` ending a vsync before its stage `4`.
pub const BGM_SWAP_STREAM_VSYNCS: u16 = 42;

/// Vsyncs between the swap read's last sector and the read clock's end
/// (bit 3), [`BGM_SWAP_STREAM_VSYNCS`]'s profiles.
pub const BGM_SWAP_STREAM_TAIL_VSYNCS: u16 = 2;

/// The track word that parks the BGM slot: a request for it loads nothing.
pub const BGM_PARK_WORD: u16 = 0x1000;

/// Why the swap poller `FUN_800243F0` takes a new track request as loaded
/// without reading it: it copies the requested index onto the loaded one
/// (`0x80024560`) before the change test, so no stage walk starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BgmRequestHold {
    /// Sound-flag bit 2 (`_DAT_8007B750 & 4`, op-`0x35` sub-op 6's keep the
    /// audio across the next field init) is up (`0x8002450C..0x8002451C`).
    KeepAudio,
    /// The track word is the park word [`BGM_PARK_WORD`]
    /// (`0x8002454C..0x80024558`).
    Park,
}

/// The hold a track request meets ahead of the poller's change test, tested
/// in retail's order: the keep-audio bit, then the park word. `keep_audio`
/// is sound-flag bit 2 (the engine also holds while the field init's install
/// slice is open over it). The third test between them - a warm field entry
/// (`_DAT_8007B8B8 != 0`) under a battle sound set of `-1` (`0x80024524..
/// 0x80024544`) - is not ported.
///
/// PORT: FUN_800243F0 (`0x8002450C..0x8002451C`, `0x8002454C..0x80024560`, the request holds)
pub fn bgm_request_hold(keep_audio: bool, track: u16) -> Option<BgmRequestHold> {
    if keep_audio {
        Some(BgmRequestHold::KeepAudio)
    } else if track == BGM_PARK_WORD {
        Some(BgmRequestHold::Park)
    } else {
        None
    }
}

/// The swap poller `FUN_800243F0`'s stage walk between a track start and the
/// slot re-attach, on the vsync clock.
///
/// The stage table (`0x800108C8`): `0` wait for CD idle and arm the settle
/// ([`BGM_SWAP_SETTLE_VSYNCS`]), `1` wait for CD idle, `2` tear the slot down
/// (unless sound-flag bit 0) and kick the payload read `FUN_8001FC00`, `3`
/// wait for the read, `4` wait for the settle, set the load-settled bit 3
/// (`0x800246D0`) and - while bit 0 is up and the release-ack bit 4 is not -
/// stall there (`0x800246E0..0x800246FC`), `5` install the SEQ
/// (`FUN_8001E54C`), `6` re-attach the slot (`FUN_80026478`) and latch the
/// loaded index. One stage per call, one call per game frame; the track is
/// first heard at stage 6.
///
/// The model counts stages `0..=2` in game frames, one a pass, and keeps two
/// vsync clocks from there: the settle, from the stage-0 pass, and the read
/// (`read_vsyncs`), from the stage-2 pass. The frames are what the game takes
/// them at: `opurud`'s start runs its five opening passes (two of them on a
/// busy drive) on frames of up to `9` vsyncs. Bit 3 rises once both
/// have run out, and stages `4..=6` take a pass each from there - unless a commit is owed, in which case the walk waits on
/// the commit at bit 3. The field init drives the same poller to completion
/// in a loop with no vsync wait (`0x801D72D4..0x801D7320` in PROT 0897), so a
/// scene's entry start installs with the load, and does not run this clock.
///
/// PORT: FUN_800243F0 (the start-to-install clock: stages 0..6, 0x800245F0..0x800247BC)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BgmSwapPoller {
    state: BgmSwapState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum BgmSwapState {
    #[default]
    Idle,
    /// Stages `0..=4`: the settle and the read both counting. `kick` is the
    /// passes of stages `0..=2` still to run, the first two each a wait on
    /// the drive; the read counts once they have.
    Loading { settle: u16, read: u16, kick: u8 },
    /// Bit 3 up, the walk stalled on a commit (stage 4).
    Settled,
    /// Stages `4..=6` from bit 3 on: poller passes to the re-attach, stage
    /// `4`'s own among them.
    Installing { passes: u8 },
}

/// What one [`BgmSwapPoller::tick`] resolved to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BgmSwapTick {
    /// No swap in flight.
    Idle,
    /// Still loading, settling, or installing.
    Busy,
    /// The load-settled bit 3 rose this vsync and the walk now waits on the
    /// commit.
    Settled,
}

impl BgmSwapPoller {
    /// A start (the track word changed): the walk begins at stage 0.
    /// `read_vsyncs` runs from the stage-2 pass, which kicks the CD read; `0`
    /// stands the walk past its read.
    pub fn start(&mut self, read_vsyncs: u16) {
        self.state = BgmSwapState::Loading {
            settle: BGM_SWAP_SETTLE_VSYNCS,
            read: read_vsyncs,
            kick: if read_vsyncs == 0 { 0 } else { 3 },
        };
    }

    /// One poller pass's drive test, on a game frame: stages `0` and `1`
    /// each go on only when `FUN_8003DE7C(1)` reads the drive idle
    /// (`0x800245F0`, `0x80024818`). A pass that finds it busy stays on its
    /// stage, and the whole walk behind it - the settle stage `0` arms, the
    /// read stage `2` kicks - runs a frame later. `noaru`
    /// `P2[30]`'s `35 00 00 09` meets the battle pre-stage's `PLAYER` head
    /// read on its first pass (stage `0` on row `33`, `1` on `35`; the read
    /// ends on `33`).
    ///
    /// The pass is also stage `4`'s, `5`'s and `6`'s, one each: the slot
    /// re-attaches on a game frame, three passes in, however long the frames
    /// run (`ropeway` `P2[31]`: a commit on vsync `95`, frames that open on
    /// `97`, `100` and `103`, and retail's loaded index changes on `103`).
    /// `true` when this pass installed.
    ///
    /// PORT: FUN_800243F0 (0x800245F0..0x80024618, 0x80024818..0x80024834, 0x80024790..0x800247C4)
    pub fn drive_pass(&mut self, drive_busy: bool) -> bool {
        match &mut self.state {
            BgmSwapState::Loading { kick, .. } if *kick == 1 || *kick > 1 && !drive_busy => {
                *kick -= 1;
                false
            }
            BgmSwapState::Installing { passes } => {
                *passes = passes.saturating_sub(1);
                let attached = *passes == 0;
                if attached {
                    self.state = BgmSwapState::Idle;
                }
                attached
            }
            _ => false,
        }
    }

    /// Drop the walk (the field init ran the poller to completion).
    pub fn cancel(&mut self) {
        self.state = BgmSwapState::Idle;
    }

    /// A swap is in flight: retail's requested and loaded index differ
    /// (`_DAT_8007BAB8 != _DAT_8007BA9C`), the condition sub-op 9's barrier
    /// re-runs its PC on (`0x801E0238`).
    pub fn in_flight(&self) -> bool {
        self.state != BgmSwapState::Idle
    }

    /// The payload read is delivering sectors: stage `2` has kicked it
    /// (both drive passes of stages `0` and `1` ran) and the read clock
    /// stands in the [`BGM_SWAP_STREAM_VSYNCS`] that end
    /// [`BGM_SWAP_STREAM_TAIL_VSYNCS`] short of bit 3. Each sector raises a
    /// data-ready interrupt.
    pub fn reading(&self) -> bool {
        matches!(
            self.state,
            BgmSwapState::Loading { read, kick: 0, .. }
                if read > BGM_SWAP_STREAM_TAIL_VSYNCS
                    && read <= BGM_SWAP_STREAM_TAIL_VSYNCS + BGM_SWAP_STREAM_VSYNCS
        )
    }

    /// The next poller pass is stage `2`'s, which kicks the payload read.
    pub fn kicks_next(&self) -> bool {
        matches!(self.state, BgmSwapState::Loading { kick: 1, .. })
    }

    /// The next poller pass is stage `4`'s last, which closes the parked
    /// source and leaves for the install.
    pub fn settles_next(&self) -> bool {
        self.state == BgmSwapState::Installing { passes: 3 }
    }

    /// The next poller pass is stage `5`'s, the install `FUN_8001E54C`.
    pub fn installs_next(&self) -> bool {
        self.state == BgmSwapState::Installing { passes: 2 }
    }

    /// Stages `4..=6` after bit 3: the walk counts down to the re-attach.
    pub fn installing(&self) -> bool {
        matches!(self.state, BgmSwapState::Installing { .. })
    }

    /// Bit 3 up and the walk stalled on a commit (stage 4).
    pub fn stalled_on_commit(&self) -> bool {
        self.state == BgmSwapState::Settled
    }

    /// Bit 3 of the sound flags is up (load settled, install not yet run):
    /// the condition sub-op `0xA`'s commit waits for (`0x801E0284..0x801E0288`).
    pub fn load_settled(&self) -> bool {
        matches!(
            self.state,
            BgmSwapState::Settled | BgmSwapState::Installing { .. }
        )
    }

    /// Advance `vsyncs`. `commit_owed` is sound-flag bit 0 without the
    /// release-ack bit 4 (a sub-op 9 select its `0xA` has not committed).
    /// Stages `4..=6` run on [`Self::drive_pass`].
    pub fn tick(&mut self, vsyncs: u16, commit_owed: bool) -> BgmSwapTick {
        match self.state {
            BgmSwapState::Idle => BgmSwapTick::Idle,
            BgmSwapState::Loading { settle, read, kick } => {
                // Stage 0 arms the settle, stage 2 kicks the read.
                let settle = if kick < 3 {
                    settle.saturating_sub(vsyncs)
                } else {
                    settle
                };
                let read = if kick == 0 {
                    read.saturating_sub(vsyncs)
                } else {
                    read
                };
                if settle > 0 || read > 0 {
                    self.state = BgmSwapState::Loading { settle, read, kick };
                    return BgmSwapTick::Busy;
                }
                if commit_owed {
                    self.state = BgmSwapState::Settled;
                    BgmSwapTick::Settled
                } else {
                    self.install()
                }
            }
            BgmSwapState::Settled if !commit_owed => self.install(),
            BgmSwapState::Settled | BgmSwapState::Installing { .. } => BgmSwapTick::Busy,
        }
    }

    fn install(&mut self) -> BgmSwapTick {
        self.state = BgmSwapState::Installing { passes: 3 };
        BgmSwapTick::Busy
    }
}

/// Vsyncs the second streaming slot's payload read holds its stage 3: the
/// same `56` the BGM slot's read takes, whatever the bank's length
/// (`autorun_bgm_swap_latency.lua` with `LEGAIA_SIDE_ID`: requests `2018` and
/// `2040` in `town01` at frame step 2, and `kor5`'s own `2078` at step 3).
pub const SIDE_BAND_READ_VSYNCS: u16 = 56;

/// The two reads of a bank that streams into slot `6` (a request of
/// `1000..=1999` or `3000` up). Stage `2` reads the bank's first `0x25800`
/// bytes, `75` sectors to the `105` a slot-`3` bank's `0x34800` take, and
/// stage `4` installs them and kicks the read of the rest, which stage `5`
/// waits for. `bubu2`'s `3103` stands in stage `3` for `44` vsyncs and in
/// stage `5` for `36` at frame step 4; `map01`'s `3001`, read by the field
/// init's own loop, `42` and `35`.
// REF: FUN_800243F0 (0x800249F0..0x80024A14, 0x80024A40..0x80024A68)
pub const SIDE_BAND_SLOT6_READS_VSYNCS: [u16; 2] = [43, 36];

/// The swap poller `FUN_800243F0`'s second-slot walk, from a side-band
/// request (`_DAT_8007BABC`) to its acknowledge (`_DAT_8007BAA0`).
///
/// The walk runs only on a pass that finds the BGM slot settled (`bne
/// a1,zero,0x800248B4` at `0x8002458C`) and the pair apart (`bne s0,zero` at
/// `0x800248B4`). Its stage table (`0x800108E8`, stage word `gp+0x748`): `0`
/// and `1` wait for CD idle, `2` kicks the payload read `FUN_8001FC00`, `3`
/// waits for it, `4` installs the bank (`FUN_8001E54C`; a slot-3 bank leaves
/// for stage `10` from here), `10` copies the request onto the acknowledge
/// cell and zeroes the stage (`0x80024AE0..0x80024AF0`). A slot-6 bank kicks
/// its second read from stage `4`, waits for it in `5` and installs the rest
/// in `6` ([`SIDE_BAND_SLOT6_READS_VSYNCS`]).
///
/// One stage a call and one call a game frame, so the walk is counted in
/// game frames and not in vsyncs: three passes to the kick, the read on the
/// vsync clock, then the pass that finds it done and two more. The frames
/// are whatever the game takes them at - a request's own frame is often a
/// long one. `nivora`'s `P2` request of `2093` runs its opening passes on
/// frames of `4`, `3` and `3` vsyncs and is acknowledged `70` vsyncs after
/// the store, where the same walk on frames of `2` takes `66`; `kor5`'s own
/// `2078` at step `3` takes `72` from the frame ahead of its first pass
/// (PCSX-Redux, the walk film's `side_stage` column). The poller runs ahead of the field VM in a
/// frame, so a script's request meets its first pass on the next frame; a
/// request made while the BGM slot is in flight waits for that slot's stage
/// 6 and opens on the frame after.
///
/// Until the acknowledge the pair reads apart: op `0x36`'s subs `0` / `2`
/// hold their scripts, and the cue drainer skips the ring
/// ([`SfxRingOp::HoldDrain`]).
///
/// PORT: FUN_800243F0 (the second slot's request-to-acknowledge clock: 0x8002458C, 0x800248B4..0x80024B2C)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SideBandLoad {
    stage: Option<SideBandStage>,
    /// The last tick found the BGM slot in flight.
    held: bool,
    /// The bank streams into slot `6`, in two reads.
    two_reads: bool,
    /// Vsyncs the read the next kick issues runs
    /// ([`SideBandLoad::set_next_read`]).
    next_read: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SideBandStage {
    /// Stages `0..=2`: passes left to the read's kick.
    Opening { passes: u8 },
    /// Stage `3`: vsyncs of the read left.
    Reading { left: u16 },
    /// A slot-6 bank's stage-3 pass that finds the first read done and stage
    /// `4`, which kicks the second: passes left to that kick.
    Halfway { passes: u8 },
    /// The stage-3 pass that finds the read done, stage `4` and stage `10`:
    /// passes left to the acknowledge.
    Closing { passes: u8 },
}

impl SideBandLoad {
    /// A request parted the pair: the walk opens on the next pass. A script's
    /// store falls behind its own frame's poller call. `slot6` says the bank
    /// streams into slot `6`, in two reads.
    pub fn start(&mut self, slot6: bool) {
        self.stage = Some(SideBandStage::Opening { passes: 3 });
        self.held = false;
        self.two_reads = slot6;
        self.next_read = if slot6 {
            SIDE_BAND_SLOT6_READS_VSYNCS[0]
        } else {
            SIDE_BAND_READ_VSYNCS
        };
    }

    /// The read the next poller pass kicks off: `0` a bank's only read or its
    /// first, `1` a slot-6 bank's second. `None` on every other pass.
    pub fn read_due(&self) -> Option<usize> {
        match self.stage {
            _ if self.held => None,
            Some(SideBandStage::Opening { passes: 1 }) => Some(0),
            Some(SideBandStage::Halfway { passes: 1 }) => Some(1),
            _ => None,
        }
    }

    /// Set how long the read now due ([`Self::read_due`]) runs, for a drive
    /// that takes time to seek.
    pub fn set_next_read(&mut self, vsyncs: u16) {
        self.next_read = vsyncs;
    }

    /// Drop the walk: the acknowledge was written another way (the field
    /// init's loop, the slot-6 latch, the park word).
    pub fn cancel(&mut self) {
        *self = Self::default();
    }

    /// A load is between its request and its acknowledge.
    pub fn in_flight(&self) -> bool {
        self.stage.is_some()
    }

    /// The next poller pass is stage `2`'s, which kicks the payload read.
    pub fn kicks_next(&self) -> bool {
        self.stage == Some(SideBandStage::Opening { passes: 1 })
    }

    /// The next poller pass is stage `4`'s, which installs the bank.
    pub fn installs_next(&self) -> bool {
        self.stage == Some(SideBandStage::Closing { passes: 2 })
    }

    /// Advance `vsyncs`; `game_frame` says the tick carries a game frame's
    /// poller call. `bgm_in_flight` holds the walk where it stands, and the
    /// pass that finds the BGM slot settled is that slot's own stage 6.
    /// `drive_busy` is `FUN_8003DE7C(1)`'s answer: stages `0` and `1` wait
    /// on it (the stage table at `0x800108E8`), so a data read already in
    /// flight, such as the battle pre-stage's, holds the walk short of its
    /// kick. Returns `true` on the tick the acknowledge lands.
    pub fn tick(
        &mut self,
        vsyncs: u16,
        bgm_in_flight: bool,
        drive_busy: bool,
        game_frame: bool,
    ) -> bool {
        let Some(stage) = self.stage else {
            return false;
        };
        if bgm_in_flight {
            self.held = true;
            return false;
        }
        if std::mem::take(&mut self.held) {
            return false;
        }
        let mut stage = stage;
        if let SideBandStage::Reading { left } = stage {
            let left = left.saturating_sub(vsyncs);
            stage = if left > 0 {
                SideBandStage::Reading { left }
            } else if std::mem::take(&mut self.two_reads) {
                SideBandStage::Halfway { passes: 2 }
            } else {
                SideBandStage::Closing { passes: 3 }
            };
        } else if let SideBandStage::Opening { passes } = stage
            && game_frame
            && !(drive_busy && passes >= 2)
        {
            stage = if passes <= 1 {
                let left = self.next_read;
                self.next_read = SIDE_BAND_SLOT6_READS_VSYNCS[1];
                SideBandStage::Reading { left }
            } else {
                SideBandStage::Opening { passes: passes - 1 }
            };
        }
        if let SideBandStage::Halfway { passes } = stage
            && game_frame
        {
            stage = if passes <= 1 {
                SideBandStage::Reading {
                    left: self.next_read,
                }
            } else {
                SideBandStage::Halfway { passes: passes - 1 }
            };
        } else if let SideBandStage::Closing { passes } = stage
            && game_frame
        {
            if passes <= 1 {
                self.stage = None;
                return true;
            }
            stage = SideBandStage::Closing { passes: passes - 1 };
        }
        self.stage = Some(stage);
        false
    }
}

/// The reverb depth `FUN_8002689C` installs (`SsUtSetReverbDepth`,
/// `FUN_80065440(0x32, 0x32)`; `0x32 * 0x7FFF / 127` is the `0x3264` retail
/// runs at), beside the master volume (`SsSetMVol`, `FUN_80062AA0(0x7F, 0x7F)`).
///
/// Both take the same value in each of their two arguments - the `move a1,a0`
/// in each delay slot, which the decompiled C renders as a single-argument
/// call (the "dropped register arguments" artifact).
pub const DETACH_SPU_LEVEL: u8 = 0x32;
/// Master volume set alongside [`DETACH_SPU_LEVEL`].
pub const DETACH_MASTER_VOLUME: u8 = 0x7F;

/// The one-shot sound detach (`FUN_8002689C`), reduced to its portable part:
/// an **idempotent latch**.
///
/// Retail gates the whole body on `gp+0x804`; a non-zero value returns
/// immediately, so the two volume writes happen exactly once however many
/// times the mode-INIT chain calls it. `FUN_80025C68` (mode 0 CONFIG INIT)
/// is the caller that made this look like an unconditional teardown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SoundDetachLatch {
    detached: bool,
}

impl SoundDetachLatch {
    /// Run the detach. Returns `true` the first time only.
    pub fn detach(&mut self) -> bool {
        if self.detached {
            return false;
        }
        self.detached = true;
        true
    }

    /// Whether the detach has already run (`gp+0x804`).
    pub fn is_detached(&self) -> bool {
        self.detached
    }

    /// Clear the latch. No retail writer of `gp+0x804` back to zero is known
    /// in the dumped corpus; provided so a host can reset between runs.
    pub fn reset(&mut self) {
        self.detached = false;
    }
}

/// The double-buffered DISPENV/DRAWENV pair initialiser (`FUN_80020038`).
///
/// REF: FUN_80020038 - ported, but the `PORT:` tag sits on
/// [`DrawEnvInit::stores`], which carries the routine's three store *offsets*.
/// This struct is the values alone, and a tag on a plain data `struct` with no
/// `impl` anchors liveness to the whole file rather than to the port.
///
/// Six instructions, three stores, all relative to the **pair** base - the
/// same `0x8007BF30 + 0x74 * index` records the frame-end driver swaps:
///
/// | Store | Pair offset | DRAWENV field |
/// |---|---|---|
/// | `sh 0x1F,0x28(a0)` | `+0x28` | `tpage` (DRAWENV `+0x14`) |
/// | `sb 0,0x2a(a0)` | `+0x2A` | `dtd` - **dither off** (DRAWENV `+0x16`) |
/// | `sb 1,0x2c(a0)` | `+0x2C` | `isbg` - clear-on-`PutDrawEnv` (DRAWENV `+0x18`) |
///
/// The `dtd` slot is the interesting one, because it is not left at this
/// value: `FUN_80016B6C` refreshes it from the global `_DAT_8007BA66` every
/// frame (`lbu` then `sb v1,0x2a(v0)` at `0x80017208`/`0x80017210`), boot
/// installs `1` there (`sh s2,-0x459a(at)` with `s2 = 1` in `FUN_8001D424`),
/// and a field-VM opcode slice at `0x801E350C` overwrites it from a one-byte
/// script operand. So **retail dither is on by default and script-controlled**
/// per scene - the `0` here is only the pre-first-frame state.
///
/// (The engine's own rasteriser defaults the other way: dither is off unless
/// `Renderer::set_psx_mode` is enabled. That is a deliberate project default,
/// not a claim about retail - see the render split in `CLAUDE.md`.)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawEnvInit {
    /// `+0x28` - DRAWENV `tpage`.
    pub tpage: u16,
    /// `+0x2A` - DRAWENV `dtd` (dither).
    pub dither: bool,
    /// `+0x2C` - DRAWENV `isbg` (clear the frame on `PutDrawEnv`).
    pub clear_background: bool,
}

impl DrawEnvInit {
    /// Byte offsets, relative to the **pair** base, the three stores land at.
    pub const STORE_OFFSETS: [u8; 3] = [0x28, 0x2A, 0x2C];

    /// The routine's body as `(pair offset, stored value)` in issue order -
    /// `sh 0x1F,0x28(a0)`, `sb 0,0x2a(a0)`, `sb 1,0x2c(a0)`.
    ///
    /// The struct above is the three *values*; this is where they go, which is
    /// the half a host needs to apply them to a real DRAWENV record and the
    /// half a value-only descriptor drops.
    ///
    /// PORT: FUN_80020038
    ///
    /// REPLACED-BY: `engine-render`'s own draw state over its software PSX
    /// VRAM, which is what stands in for retail's libgpu DRAWENV pair at
    /// `0x8007BF30 + 0x74 * index`.
    ///
    /// The routine's job is to seed one member of that pair before the
    /// frame-end driver swaps it, and the port has neither half: the renderer
    /// carries texture page, dither and background-clear as its own pipeline
    /// state and writes them per draw, so there is no libgpu environment
    /// struct for these three stores to land in and no swap to seed them
    /// ahead of. A call site here would fill a record nothing reads.
    ///
    /// The kernel is kept for the *negative* finding on its doc, which is a
    /// fidelity datum rather than a call: the `0` here is the pre-first-frame
    /// dither state and not retail's steady value, which is
    /// [`DITHER_BOOT_VALUE`]. [`DRAW_ENV_INIT`] is read at three sites, all
    /// inside this file's `#[cfg(test)]` block.
    pub const fn stores(self) -> [(u8, u16); 3] {
        [
            (Self::STORE_OFFSETS[0], self.tpage),
            (Self::STORE_OFFSETS[1], self.dither as u16),
            (Self::STORE_OFFSETS[2], self.clear_background as u16),
        ]
    }
}

/// The literal values `FUN_80020038` stores.
pub const DRAW_ENV_INIT: DrawEnvInit = DrawEnvInit {
    tpage: 0x1F,
    dither: false,
    clear_background: true,
};

/// Retail's boot value of the per-frame dither source `_DAT_8007BA66`
/// (`FUN_8001D424`, `sh s2,-0x459a(at)` with `s2 = 1`).
pub const DITHER_BOOT_VALUE: bool = true;

/// One call into the retail SFX cue ring's producer trio.
///
/// The ring itself is `legaia_engine_audio::sfx_ring::SfxCueRing` - two
/// parallel four-slot arrays, `DAT_8007B6D8` (cue ids) and `DAT_8007C338`
/// (countdowns in vsyncs), with the round-robin cursor at `gp+0x158` and the
/// last-written slot at `gp+0x15A`. The three producers are read off
/// `0x80035B50..0x80035BFC` and each maps one-to-one onto a scheduler call:
///
/// | Variant | Retail | Scheduler |
/// |---|---|---|
/// | [`Self::Push`] | `FUN_80035B50(id)` | `push_ring_cue` |
/// | [`Self::PushUnlessSustained`] | the funnels' ring write | `push_ring_cue`, unless `key` is latched |
/// | [`Self::SetLastDelay`] | `FUN_80035BAC(delay)` | `set_ring_cue_delay` |
/// | [`Self::ReplaceLast`] | `FUN_80035BD0(id)` | `replace_ring_cue` |
/// | [`Self::ReleaseSustained`] | `FUN_80017910()` | `SfxBank::release_sustained` |
///
/// The id is the **resolved** ring id the drainer `FUN_80016B6C` consumes:
/// below `0x200` a row of the static `DAT_8006F198` table, at or above it a
/// row of the runtime bank (`legaia_engine_core::world::World::runtime_sfx_descriptor`).
///
/// REF: FUN_80035B50, FUN_80035BAC, FUN_80035BD0
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SfxRingOp {
    /// `FUN_80035B50(id)` - write `id` into the cursor's slot with a zero
    /// countdown and advance the cursor.
    Push(i16),
    /// The ring write of the battle cue funnels `FUN_8004FE5C` and
    /// `FUN_8004FCC8`: `Push(id)` unless the sustained cue the drainer last keyed
    /// (`gp+0x40C`, held on the host beside the voices) equals `key`. The key is
    /// not always the ring id: the funnels compare `id - 1` below their low bound
    /// and `id + 0x19C` above it, whatever they then store. A dropped cue leaves
    /// the slot cursor where it was.
    PushUnlessSustained { id: i16, key: i32 },
    /// `FUN_80035BAC(delay)` - set the last-written slot's countdown.
    SetLastDelay(i16),
    /// `FUN_80035BD0(id)` - overwrite the last-written slot's id, zero its
    /// countdown, leave the cursor.
    ReplaceLast(i16),
    /// A producer that stores straight into one slot (`sh id,
    /// DAT_8007B6D8[slot]`) without the cursor pair or the slot's countdown -
    /// the slot machine overlay's every cue.
    WriteSlot(u8, i16),
    /// A producer that stores both cells of one slot - `sh id,
    /// DAT_8007B6D8[slot]` and `sw delay, DAT_8007C338[slot]` - without the
    /// cursor pair: the Muscle Dome hub's INTERVAL arm, which fills all four
    /// slots at once (`0x801CFCAC..0x801CFCEC`).
    ArmSlot(u8, i16, i16),
    /// `FUN_80017910` - key off the held **sustained** cue run (voices
    /// `7 .. 7 + gp+0x5D0`) and clear the held count. Not a ring write: it
    /// rides this queue because the held run lives with the drainer's voice
    /// bookkeeping on the host side, and it must land in call order against
    /// the ring writes - ahead of the frame's drain, as retail's callers run
    /// ahead of `FUN_80016B6C`. The battle anim commit `FUN_8004AD80` raises
    /// it whenever an actor's staged clip differs from its latched one
    /// (`0x8004AE54..0x8004AE68`).
    ReleaseSustained,
    /// The drainer's stream gate is closed on this frame: the side-band
    /// request and acknowledge words differ (`bne v1,v0,0x80016EA4` at
    /// `0x80016BD4`), so `FUN_80016B6C` walks no slot. The next frame's ager
    /// still clears a slot whose countdown reads zero, so a cue that came due
    /// behind the gate is dropped, not deferred. Not a ring write: the world
    /// appends it to a frame's ops while its pair is apart
    /// (`World::take_sfx_ring_ops`).
    HoldDrain,
}

impl SfxRingOp {
    /// The id this op writes through the slot cursor, whichever producer's
    /// write it is.
    pub fn pushed_id(&self) -> Option<i16> {
        match *self {
            Self::Push(id) | Self::PushUnlessSustained { id, .. } => Some(id),
            _ => None,
        }
    }
}

/// One CD-XA voice clip request (the `FUN_8003D53C` call, decoded): the
/// shape the battle cue router, the field scripts and the minigame chrome
/// all hand a host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XaVoiceClip {
    /// Clip-table index (`0x801C6ED8` table).
    pub clip: u32,
    /// XA channel within the clip file.
    pub channel: u32,
    /// Play length in sectors: `(raw*60 + 99) / 100`.
    pub duration_sectors: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A busy drive on stage `0`'s or `1`'s pass holds the walk a frame a
    /// pass; past the kick the drive no longer matters.
    #[test]
    fn bgm_swap_stages_0_and_1_wait_out_a_busy_drive() {
        let install_at = |busy_passes: &[bool]| {
            let mut p = BgmSwapPoller::default();
            p.start(40);
            let mut passes = busy_passes.iter();
            for v in 1..=200u16 {
                if v % 2 == 0 && p.drive_pass(passes.next().copied().unwrap_or(false)) {
                    return v;
                }
                p.tick(1, false);
            }
            0
        };
        let idle = install_at(&[]);
        assert_eq!(install_at(&[true]), idle + 2, "stage 0 held one pass");
        assert_eq!(
            install_at(&[true, true, false, true]),
            idle + 6,
            "stage 1 too"
        );
        assert_eq!(
            install_at(&[false, false, true, true]),
            idle,
            "past the kick"
        );
    }

    /// A plain start: the settle, then two frames of install. A slower read
    /// pushes bit 3 past the settle.
    #[test]
    fn bgm_swap_installs_after_the_settle_and_the_read() {
        let mut p = BgmSwapPoller::default();
        p.start(10);
        for _ in 0..3 {
            p.drive_pass(false);
        }
        let mut at = None;
        for v in 1..=100u16 {
            p.tick(1, false);
            if p.drive_pass(false) {
                at = Some(v);
                break;
            }
        }
        assert_eq!(at, Some(BGM_SWAP_SETTLE_VSYNCS + 2));
        assert!(!p.in_flight());
        p.start(50);
        assert_eq!(
            p.tick(200, false),
            BgmSwapTick::Busy,
            "nothing counts ahead of the first pass"
        );
        for _ in 0..3 {
            p.drive_pass(false);
        }
        let n = (1..=100u16)
            .find(|_| {
                p.tick(1, false);
                p.drive_pass(false)
            })
            .unwrap();
        assert_eq!(n, 52);
    }

    /// Stages `4..=6` take a poller pass each, whatever the frame's length.
    #[test]
    fn bgm_swap_installs_on_a_game_frame() {
        let mut p = BgmSwapPoller::default();
        p.start(0);
        let mut at = 0;
        for v in 1..=100u16 {
            p.tick(1, false);
            if v % 3 == 0 && p.drive_pass(false) {
                at = v;
                break;
            }
            assert!(p.in_flight());
        }
        assert_eq!(at, BGM_SWAP_SETTLE_VSYNCS + 2 * 3);
        assert!(!p.in_flight());
    }

    /// A select owed a commit stops at bit 3 until the commit arrives.
    #[test]
    fn bgm_swap_waits_at_bit_3_for_the_commit() {
        let mut p = BgmSwapPoller::default();
        p.start(4);
        for _ in 0..3 {
            p.drive_pass(false);
        }
        let settled = (1..=100u16)
            .find(|_| p.tick(1, true) == BgmSwapTick::Settled)
            .unwrap();
        assert_eq!(settled, BGM_SWAP_SETTLE_VSYNCS);
        assert!(p.load_settled() && p.in_flight());
        for _ in 0..200 {
            assert_eq!(p.tick(1, true), BgmSwapTick::Busy);
        }
        let n = (1..=10u16)
            .find(|_| {
                p.tick(1, false);
                p.drive_pass(false)
            })
            .unwrap();
        // The pass that sees the commit is stage 4's; stages 5 and 6 follow.
        assert_eq!(n, 3);
    }

    /// The second slot's walk is counted in game frames around its read: at
    /// a steady frame of two vsyncs a script's request is acknowledged 66
    /// vsyncs on, and a walk whose opening frames run long takes their
    /// length (`nivora`: frames of 4, 3 and 3, then 2s, 70 from the store).
    #[test]
    fn the_side_band_walk_counts_its_stages_in_game_frames() {
        let run = |frames: &[u16]| {
            let mut l = SideBandLoad::default();
            l.start(false);
            // The request is stored in the frame that opens on vsync 0, behind
            // its poller call; each later frame opens `frames[i]` vsyncs on
            // (the last length repeating).
            let (mut next, mut i) = (frames[0], 1usize);
            for v in 1..200u16 {
                let frame = v == next;
                if frame {
                    next += frames[i.min(frames.len() - 1)];
                    i += 1;
                }
                if l.tick(1, false, false, frame) {
                    return v;
                }
            }
            panic!("never acknowledged");
        };
        assert_eq!(run(&[2]), 66);
        // `kor5`'s `2078`: passes on vsyncs 12, 15 and 18 behind the frame
        // at 9, the read done by 75, acknowledged on 81.
        assert_eq!(run(&[3]), 72);
        assert_eq!(run(&[3, 4, 3, 2]), 70);
    }

    /// A pair the poller finds apart itself opens on its next pass, and a
    /// BGM swap in flight stands the walk until the frame after it settles.
    #[test]
    fn the_side_band_walk_stands_behind_the_bgm_slot() {
        let mut l = SideBandLoad::default();
        l.start(false);
        for _ in 0..40 {
            assert!(!l.tick(1, true, false, true));
        }
        // Every tick a frame: the settling pass, three to the kick, the
        // read, three to the acknowledge.
        let n = (1..=100u16)
            .find(|_| l.tick(1, false, false, true))
            .unwrap();
        assert_eq!(n, 1 + 3 + SIDE_BAND_READ_VSYNCS + 2);
        assert!(!l.in_flight());
    }

    /// A slot-6 bank's walk at frame step 4: `bubu2`'s request of `3103` on
    /// the frame at vsync `3643` is acknowledged on the one at `3747`, `104`
    /// vsyncs on, where a slot-3 bank would have been by `3727`.
    #[test]
    fn a_slot_6_bank_takes_two_reads() {
        let run = |slot6: bool| -> u16 {
            let mut l = SideBandLoad::default();
            l.start(slot6);
            (1..=200u16)
                .find(|n| l.tick(1, false, false, n % 4 == 0))
                .unwrap()
        };
        assert_eq!(run(false), 76);
        assert_eq!(run(true), 104);
    }

    /// Stages `0` and `1` wait for the drive (`FUN_8003DE7C(1)`): a data
    /// read in flight holds the walk short of its kick, and the kick's own
    /// pass does not wait.
    #[test]
    fn the_side_band_walk_waits_out_a_read_in_flight() {
        let mut l = SideBandLoad::default();
        l.start(false);
        for _ in 0..18 {
            assert!(!l.tick(1, false, true, true));
        }
        let n = (1..=100u16)
            .find(|_| l.tick(1, false, false, true))
            .unwrap();
        assert_eq!(n, 3 + SIDE_BAND_READ_VSYNCS + 2);
        let mut l = SideBandLoad::default();
        l.start(false);
        assert!(!l.tick(1, false, false, true));
        assert!(!l.tick(1, false, false, true));
        assert!(
            !l.tick(1, false, true, true),
            "stage 2 kicks over a busy drive"
        );
        assert!(matches!(l.stage, Some(SideBandStage::Reading { .. })));
    }

    #[test]
    fn a_disarmed_timer_is_a_complete_no_op() {
        let mut t = SoundReleaseTimer::default();
        assert_eq!(t.tick(1, true, false), SoundReleaseTick::Idle);
    }

    #[test]
    fn the_release_deadline_is_denominated_in_vsyncs() {
        let mut t = SoundReleaseTimer::default();
        t.arm(4);
        // Cadence 2: two ticks cover the four vsyncs.
        assert_eq!(
            t.tick(2, true, false),
            SoundReleaseTick::Counting { elapsed: 2 }
        );
        assert_eq!(
            t.tick(2, true, false),
            SoundReleaseTick::Counting { elapsed: 4 }
        );
        // elapsed == deadline still counts (the `>= 0` comparison), so the
        // frame after is the one that fires.
        assert_eq!(
            t.tick(2, true, false),
            SoundReleaseTick::Counting { elapsed: 6 }
        );
        assert_eq!(
            t.tick(2, true, false),
            SoundReleaseTick::Fired {
                release_voice: true
            }
        );
        assert!(!t.armed, "the flag clears on the firing frame");
    }

    #[test]
    fn the_gates_suppress_the_teardown_but_not_the_disarm() {
        let mut t = SoundReleaseTimer::default();
        t.arm(0);
        // deadline 0 - elapsed 0 == 0, still counting.
        assert!(matches!(
            t.tick(1, false, false),
            SoundReleaseTick::Counting { .. }
        ));
        assert_eq!(
            t.tick(1, false, false),
            SoundReleaseTick::Fired {
                release_voice: false
            }
        );
        assert!(!t.armed);

        // The dual-mode gate suppresses it too.
        let mut t = SoundReleaseTimer::default();
        t.arm(0);
        t.tick(1, true, true);
        assert_eq!(
            t.tick(1, true, true),
            SoundReleaseTick::Fired {
                release_voice: false
            }
        );
    }

    #[test]
    fn the_sound_detach_runs_exactly_once() {
        let mut l = SoundDetachLatch::default();
        assert!(l.detach());
        assert!(l.is_detached());
        assert!(!l.detach(), "gp+0x804 gates the second call out entirely");
        l.reset();
        assert!(l.detach());
    }

    #[test]
    fn draw_env_init_matches_the_three_retail_stores() {
        // The three literal stores, plus the boot value the frame driver
        // then overwrites `dtd` with.
        assert_eq!(
            (
                DRAW_ENV_INIT.tpage,
                DRAW_ENV_INIT.dither,
                DRAW_ENV_INIT.clear_background,
                DITHER_BOOT_VALUE,
            ),
            (0x1F, false, true, true),
            "sh 0x1F,0x28 / sb 0,0x2a / sb 1,0x2c; boot sh 1 -> 0x8007BA66"
        );
    }

    #[test]
    fn the_store_list_pairs_each_value_with_its_pair_offset() {
        assert_eq!(
            DRAW_ENV_INIT.stores(),
            [(0x28, 0x1F), (0x2A, 0), (0x2C, 1)],
            "issue order, and the offsets are pair-relative not DRAWENV-relative"
        );
    }
}
