//! The field's CD-XA voice leg: one-shot clip starts raised outside a battle.
//!
//! Retail has one clip starter, `FUN_8003D53C(clip, channel, dur)`, and two
//! field callers of it that the engine models: the field VM's op `0x36`
//! bit-15-clear arm (`0x801E0420`, operands straight out of the scene MAN)
//! and the scripted-scene programs' voice state
//! ([`legaia_engine_field::field_actor_program`]). Before this leg existed both were
//! computed and dropped - the op pushed an event no host read, and
//! [`crate::world::World::tick_scene_programs`] counted its XA legs into a
//! frame report nobody consumed - so no scripted field voice line played on
//! either host.
//!
//! The requests use the battle's clip-request shape
//! ([`legaia_engine_system::sound_state::XaVoiceClip`]), so a host plays them through the same
//! `play_xa_clip` it already drives for the battle grunt and sting; both
//! hosts drain the queue in their field SFX routing (`route_field_sfx`).
//!
//! The other field XA call, `FUN_80019794(clip)` (op `0x36` with
//! `sel & 0x7FFF == 0`, and the scripted-scene stream state), is **not** a
//! stream start: its body `FUN_8003EAE4` issues `CdlSetloc` + `CdlSeekL`
//! (`li a0,0x15` at `0x8003EB68`) and never a read, so it only parks the drive
//! head on the file the next one-shot will read. The engine has no drive, so
//! the seek itself has nothing to do; what it keeps is the starter's own
//! stepping, which holds op `0x36`'s script four passes, and the seek's
//! settle under PCSX-Redux's timing ([`World::field_xa_seek_ahead`]).
//!
//! REF: FUN_8003D53C (the starter), FUN_8003EAE4 (the seek-ahead)

use super::*;

/// Vsyncs a seek-ahead's `CdlSeekL` takes to settle under PCSX-Redux's CD
/// timing: a `CdlSetloc` more than `16` sectors from the head marks the
/// seek pending, and the seek then completes four 1x sector times later
/// (`cdReadTime * 4`, `1806336` cycles, `3.2` vsyncs; `cdrom.cc`), which
/// stage `3` of the starter (`FUN_8003F2B8(1)`) first reads on the visit
/// past it. An XA clip's file lies far from the field data the head last
/// read. A breakpoint film of `rugi`'s arrival record (`P2[72]`, the
/// `36 00 00 08 01` seek on its second op) issues the seek on the third
/// actor-list walk counting the spawn's own, reads it running on the fourth (two
/// vsyncs on) and settled on the fifth, and seats the party on the sixth.
// REF: FUN_8003F2B8, FUN_8003EAE4
pub const FIELD_XA_SEEK_SETTLE_VSYNCS: u16 = 4;

/// Hblanks a field one-shot's own `CdlSeekL` runs when no seek-ahead parked
/// the head on its file: the clip starter `FUN_8003D53C` hands the
/// sequencer `FUN_8003D764` a `CdlSetloc`, whose completion issues
/// `CdlSeekL` (`li a0,0x15` at `0x8003D7DC`), and only that seek's
/// completion sends the commands up to `CdlReadS` and the stop watch's polls.
/// Under PCSX-Redux's CD timing the seek is the same four sector times as a
/// seek-ahead's ([`FIELD_XA_SEEK_SETTLE_VSYNCS`], `1806336` cycles): a
/// breakpoint trace of `retock`'s inn stay (`autorun_field_cd_trace.lua`,
/// `captures/film-retail/_w79-s2/inn_stay_cd`) issues the `CdlSeekL` inside
/// the one-shot's frame and the next command `1811532` cycles later, so the
/// one-shot's frame and the one after it run two vsyncs each and the polls
/// load the frames from the third. A parked head (`36` with selector `0`
/// first, `garmel`'s lines) reads at once.
// REF: FUN_8003D53C, FUN_8003D764
pub const FIELD_XA_ONESHOT_SEEK_HBLANKS: u32 = 842;

/// Every CD-XA one-shot the field scripts in `man` can start: each op `0x36`
/// whose first operand has bit 15 clear and a non-zero selector - the arm
/// that calls `FUN_8003D53C(arg >> 3, arg & 7, sel)` (`0x801E0420`) - over
/// every record of every partition, deduplicated, in script order.
///
/// A linear decode of each record from its first opcode; it stops at a
/// record's first decode error, so an op past message text the walk cannot
/// resync over is missed (the clip then stages on first use, as before), and
/// a hit is a lead rather than a proof - which is all an advisory prestage
/// list needs. Empty when `man` does not parse.
pub fn scene_xa_prestage(man: &[u8]) -> Vec<legaia_engine_system::sound_state::XaVoiceClip> {
    use legaia_scene_formats::field_disasm::{
        DisasmError, InsnInfo, LinearWalker, man_script_spans,
    };
    let Ok(man_file) = legaia_scene_formats::man_section::parse(man) else {
        return Vec::new();
    };
    let mut out: Vec<legaia_engine_system::sound_state::XaVoiceClip> = Vec::new();
    for (_, _, start, pc0, len) in man_script_spans(&man_file, man) {
        let Some(body) = man.get(start..start + len) else {
            continue;
        };
        for step in LinearWalker::new(body, pc0) {
            match step {
                Ok(insn) => {
                    let InsnInfo::SceneFade { word0, word1 } = insn.info else {
                        continue;
                    };
                    if word0 & 0x8000 != 0 || word0 == 0 {
                        continue;
                    }
                    let arg = word1 as i16;
                    let clip = legaia_engine_system::sound_state::XaVoiceClip {
                        clip: u32::from((arg >> 3) as u8),
                        channel: u32::from((arg & 7) as u8),
                        duration_sectors: u32::from(word0),
                    };
                    if !out.contains(&clip) {
                        out.push(clip);
                    }
                }
                Err((_, err)) => {
                    if !matches!(err, DisasmError::EndOfStream { .. }) {
                        break;
                    }
                }
            }
        }
    }
    out
}

/// The minigame announcer lines a scene's **door** will need: when `man`
/// carries an op-`0x3E` warp into the Muscle Dome (`3E 69`, sub-id 5 -
/// koin1's P1[9] has three), the dome hub's two first-visit lines
/// ([`legaia_engine_minigames::muscle_ringside::hub_xa_prestage`]).
///
/// The hub starts its intro line on the very frame its leg opens, and the
/// scene host drains the door warp inside the same scene tick as the field
/// step that armed it, so no queue point after the door gives a host that
/// decodes clips asynchronously any lead. The scene that carries the door
/// is the earliest point that knows the line can be asked for; listing it
/// with the scene's own op-`0x36` clips stages it while the player is still
/// walking to the attendant. Same linear walk and the same advisory status
/// as [`scene_xa_prestage`].
pub fn scene_minigame_door_xa_prestage(
    man: &[u8],
) -> Vec<legaia_engine_system::sound_state::XaVoiceClip> {
    use legaia_engine_mode::minigame_entry::MinigameSubId;
    use legaia_scene_formats::field_disasm::{
        DisasmError, InsnInfo, LinearWalker, man_script_spans,
    };
    let Ok(man_file) = legaia_scene_formats::man_section::parse(man) else {
        return Vec::new();
    };
    for (_, _, start, pc0, len) in man_script_spans(&man_file, man) {
        let Some(body) = man.get(start..start + len) else {
            continue;
        };
        for step in LinearWalker::new(body, pc0) {
            match step {
                Ok(insn) => {
                    if let InsnInfo::WarpOrInteract {
                        op0, is_warp: true, ..
                    } = insn.info
                        && MinigameSubId::from_op0(op0) == Some(MinigameSubId::MuscleDome)
                    {
                        return legaia_engine_minigames::muscle_ringside::hub_xa_prestage()
                            .into_iter()
                            .map(Into::into)
                            .collect();
                    }
                }
                Err((_, err)) => {
                    if !matches!(err, DisasmError::EndOfStream { .. }) {
                        break;
                    }
                }
            }
        }
    }
    Vec::new()
}

/// Borrowed view of the op-`0x35` / `0x36` gate words
/// ([`World::script_audio_gates_mut`]).
pub struct ScriptAudioGates<'a> {
    /// `_DAT_8007BABC` / `_DAT_8007BAA0`.
    pub sound_stream: &'a mut legaia_engine_system::scus_leaf_kernels::SoundStreamRequest,
    /// `_DAT_8007B868`.
    pub dual_mode_gate: &'a mut i32,
    /// Vsyncs `_DAT_8007BC20` stays nonzero.
    pub xa_busy_frames: &'a mut u16,
    /// The swap walk `_DAT_8007BAB8` / `_DAT_8007BA9C` / sound-flag bit 3
    /// describe.
    pub bgm_swap: &'a mut legaia_engine_system::sound_state::BgmSwapPoller,
}

impl World {
    /// Append a minigame's CD-XA lines to the prestage list both hosts drain
    /// ([`Self::drain_field_xa_prestage`]): the Baka Fighter chrome's
    /// announcer lines ([`legaia_engine_minigames::baka_fighter::BakaFight::take_xa_prestage`])
    /// and the dome hub's two
    /// ([`legaia_engine_minigames::muscle_ringside::hub_xa_prestage`]). Skips a clip already
    /// listed.
    pub fn queue_xa_prestage<C: Into<legaia_engine_system::sound_state::XaVoiceClip>>(
        &mut self,
        clips: impl IntoIterator<Item = C>,
    ) {
        for c in clips {
            let c = c.into();
            if !self.audio.field_xa_prestage.contains(&c) {
                self.audio.field_xa_prestage.push(c);
            }
        }
    }

    /// Take the loaded scene's field CD-XA prestage list
    /// ([`crate::world::AudioState::field_xa_prestage`]). A host that decodes
    /// clips asynchronously (the browser page) stages each ahead of its op;
    /// one that reads the disc synchronously (the native window) drains and
    /// drops it.
    pub fn drain_field_xa_prestage(
        &mut self,
    ) -> Vec<legaia_engine_system::sound_state::XaVoiceClip> {
        std::mem::take(&mut self.audio.field_xa_prestage)
    }

    /// Queue one field CD-XA clip start and hold the modelled drive busy for
    /// its read span (`dur` vsyncs, the battle leg's convention - see
    /// [`crate::world::AudioState::battle_xa_busy_frames`]).
    ///
    /// A zero `dur` is not a clip: retail's op `0x36` routes `sel & 0x7FFF ==
    /// 0` to the seek-ahead instead, so nothing is queued.
    pub fn push_field_xa_cue(&mut self, clip: u8, channel: u8, dur: u16) {
        if dur == 0 {
            return;
        }
        // The starter parks the battle pre-stage's loader (`0x8003D57C`).
        if self.toggles.field_battle_prestage {
            self.park_battle_prestage();
        }
        // A head the seek-ahead parked reads at once; any other seeks first
        // (`FIELD_XA_ONESHOT_SEEK_HBLANKS`), and the drive word holds through
        // the seek as through the read.
        let seek = if self.audio.field_xa_seek_parked || !self.toggles.field_frame_span_law {
            0
        } else {
            FIELD_XA_ONESHOT_SEEK_HBLANKS
        };
        // The world tick that runs this op counts its own vsync down before
        // the next frame is priced, so the seek's hblanks start one vsync on.
        self.audio.field_xa_seek_left = if seek > 0 { seek + 263 } else { 0 };
        // The starter zeroes the seek-ahead's state word (`0x8003D5C0`) and
        // the drive word before it raises it to `2` (`0x8003D5D8`).
        self.audio.field_xa_seek_stage = 0;
        self.audio.field_xa_cue_seeks = !self.audio.field_xa_seek_parked;
        self.audio.field_xa_seek_parked = false;
        // Under the frame-span law the drive word holds past the span by the
        // read tail, which grows with the clip
        // (`frame_clock::xa_read_tail_vsyncs`): the one-shot issues its
        // `CdlReadS` inside the op's frame, the stop watch polls until the
        // head passes the end sector and pauses, and the stop `FUN_8003EE00`
        // clears the word (`0x8003EE2C`). `garmel` `P2[12]`'s `0x216` line
        // holds it `554` vsyncs, and record 14's `0x16B` (Zeto's defeat,
        // `--cd-trace` with the clear stamped) `381.3`.
        let tail = if self.toggles.field_frame_span_law
            && self.toggles.field_cd_timing
                == legaia_engine_battle_loop::frame_clock::CdTiming::PcsxRedux
        {
            legaia_engine_battle_loop::frame_clock::xa_read_tail_vsyncs(dur)
        } else {
            0
        };
        let seek_vsyncs = seek.div_ceil(263) as u16;
        self.audio.field_xa_busy_frames = self
            .field_xa_seeking_span(clip, dur)
            .unwrap_or_else(|| dur.saturating_add(tail).saturating_add(seek_vsyncs));
        self.audio
            .field_xa_cues
            .push(legaia_engine_system::sound_state::XaVoiceClip {
                clip: u32::from(clip),
                channel: u32::from(channel),
                duration_sectors: u32::from(dur),
            });
    }

    /// Vsyncs the drive word holds for a one-shot of `dur` on a drive that
    /// takes time to seek ([`World::field_drive_seeks`]): the seek from where
    /// the head stands, the read, and the `Pause` the stop watch waits out
    /// before `FUN_8003EE00` clears the word. A head a seek-ahead parked on
    /// the file has no way to go, and its seek waits for the drive to start
    /// again from the pause, at the single speed the drive still has there.
    /// `garmel`'s `534`-vsync line, its head parked, holds the word `542` on
    /// Mednafen, the first of them the frame's own.
    ///
    /// REF: FUN_8003D53C, FUN_8003D764, FUN_8003EE00
    fn field_xa_seeking_span(&mut self, clip: u8, dur: u16) -> Option<u16> {
        use legaia_engine_battle_vm::battle_cd_drive as cd;
        let to = cd::clip_lba(u32::from(clip)).filter(|_| self.field_drive_seeks())?;
        let end = to + (u32::from(dur) * 5).div_ceil(2);
        let from = self.field_move_head(end);
        let restart = if from.abs_diff(to) < cd::LONG_SEEK_SECTORS {
            cd::READ_RESTART_CYCLES / 2
        } else {
            0
        };
        let cycles = cd::mednafen_clip_open_cycles(from, to)
            + restart
            + cd::mednafen_clip_load_cycles(u32::from(dur))
            + cd::mednafen_pause_cycles(end);
        u16::try_from(cycles.div_ceil(cd::CONSOLE_VSYNC_CYCLES)).ok()
    }

    /// One pass of the seek-ahead starter `FUN_80019794` as op `0x36` with
    /// `sel == 0` calls it: `true` while it is still stepping, which holds
    /// the script at the op. Stages `0` (arm the busy byte), `1` (no read in
    /// flight, `FUN_8003DE7C(1)`), `2` (issue the seek, `FUN_8003EAE4`) and
    /// `3` (the seek settled, `FUN_8003F2B8(1)`) each answer `1` and step on;
    /// stage `4` answers `0` and stays, so a second seek with no clip start
    /// between runs straight through. Stage `1`
    /// waits on the reads the engine models (the battle pre-stage's, a track
    /// swap's), and under PCSX-Redux's CD timing stage `3`
    /// holds until the seek settles ([`FIELD_XA_SEEK_SETTLE_VSYNCS`]). On a
    /// drive that takes time to seek it holds for the head's way to `clip`'s
    /// file, `22` vsyncs from the music block to `garmel`'s line; where the
    /// port skips its load pauses the seek settles on arrival, and the hold
    /// is the starter's own four passes.
    ///
    /// PORT: FUN_80019794
    /// PORT: FUN_801DE840 (`0x801E0430..0x801E0444`, the hold)
    pub fn field_xa_seek_ahead(&mut self, clip: u8) -> bool {
        use legaia_engine_battle_vm::battle_cd_drive as cd;
        // A busy byte off `0x80` starts the walk over, and stage `0` writes it
        // (`0x800197A8..0x800197BC`, `0x800197F4`), parking the loader.
        if self.toggles.field_battle_prestage {
            if !self.battle_prestage_parked() {
                self.audio.field_xa_seek_stage = 0;
            }
            if self.audio.field_xa_seek_stage == 0 {
                self.park_battle_prestage();
            }
        }
        if self.audio.field_xa_seek_stage >= 4 {
            return false;
        }
        // Stage 1 waits on the drive (`FUN_8003DE7C(1)`), which a read of the
        // battle pre-stage or of a track swap holds busy.
        if self.audio.field_xa_seek_stage == 1
            && (self.battle_prestage_reading() || self.audio.bgm_swap.reading())
        {
            return true;
        }
        // Stage 3 steps on only once the seek has settled.
        if self.audio.field_xa_seek_stage == 3 && self.audio.field_xa_seek_settle > 0 {
            return true;
        }
        self.audio.field_xa_seek_stage += 1;
        // Stage 2 issues the seek (`FUN_8003EAE4`), which raises the drive
        // word to `1` (`0x8003EB78`).
        if self.audio.field_xa_seek_stage == 3 {
            self.audio.field_xa_seek_parked = true;
            if self.toggles.field_cd_timing
                == legaia_engine_battle_loop::frame_clock::CdTiming::PcsxRedux
            {
                self.audio.field_xa_seek_settle = FIELD_XA_SEEK_SETTLE_VSYNCS;
            } else if self.field_drive_seeks()
                && let Some(to) = cd::clip_lba(u32::from(clip))
            {
                let cycles = cd::mednafen_clip_open_cycles(self.field_move_head(to), to);
                self.audio.field_xa_seek_settle = cycles.div_ceil(cd::CONSOLE_VSYNC_CYCLES) as u16;
            }
        }
        true
    }

    /// Seat the field drive's remaining read, in vsyncs, as a harness
    /// standing the engine on a capture reads it off the drive word and the
    /// stop watch's sectors.
    pub fn seat_field_xa_drive(&mut self, vsyncs_left: u16, seek_parked: bool) {
        self.audio.field_xa_busy_frames = vsyncs_left;
        self.audio.field_xa_seek_parked = seek_parked;
        self.audio.field_xa_seek_left = 0;
    }

    /// Seat the seek-ahead starter's stage (`0x8007B9C8`), as a differential
    /// or a film seeds it on retail's side.
    pub fn seat_field_xa_seek_stage(&mut self, stage: u8) {
        self.audio.field_xa_seek_stage = stage;
    }

    /// The seek-ahead starter's stage (`0x8007B9C8`, `0..=4`), as a film
    /// reads it beside retail's word.
    pub fn field_xa_seek_stage(&self) -> u8 {
        self.audio.field_xa_seek_stage
    }

    /// Field entry: the mode-init core reset clears the busy byte
    /// `0x8007B648` (`0x80025D18`), and the seek-ahead starter restarts from
    /// stage `0` the next time it reads the byte clear (`0x800197A8..0x800197BC`).
    ///
    /// REF: FUN_80025CB4
    pub fn reset_field_xa_seek(&mut self) {
        self.audio.field_xa_seek_stage = 0;
        // The mode init clears the drive word too (`0x8001DD9C`).
        self.audio.field_xa_seek_parked = false;
        self.audio.field_xa_seek_settle = 0;
        self.audio.field_xa_seek_left = 0;
    }

    /// Take this tick's field CD-XA clip requests, oldest first. Both hosts
    /// call it from their field SFX routing and play each request through
    /// their `play_xa_clip`.
    pub fn drain_field_xa_cues(&mut self) -> Vec<legaia_engine_system::sound_state::XaVoiceClip> {
        std::mem::take(&mut self.audio.field_xa_cues)
    }

    /// Whether the last clip start has to seek to its file first: no op `0x36`
    /// seek-ahead parked the head on it. Every inn's jingle starts so, and
    /// sounds some half a second behind its op.
    pub fn field_xa_cue_seeks(&self) -> bool {
        self.audio.field_xa_cue_seeks
    }

    /// `_DAT_8007BC20 != 0` as the field reads it: a one-shot is still
    /// inside its read span, or a seek-ahead parked the head and no clip has
    /// started since (the word at `1`).
    pub fn field_xa_busy(&self) -> bool {
        self.field_xa_reading() || self.audio.field_xa_seek_parked
    }

    /// A one-shot is still reading: the stop watch's polls run (the word at
    /// `2`).
    pub fn field_xa_reading(&self) -> bool {
        self.audio.field_xa_busy_frames != 0
    }

    /// The audio words the field VM's op `0x35` / `0x36` gates read, for a
    /// caller that seeds them (the retail-kernel differential): the side-band
    /// request pair `_DAT_8007BABC` / `_DAT_8007BAA0`, the dual-mode word
    /// `_DAT_8007B868`, the drive word `_DAT_8007BC20`'s span in vsyncs and
    /// the BGM swap walk.
    pub fn script_audio_gates_mut(&mut self) -> ScriptAudioGates<'_> {
        ScriptAudioGates {
            sound_stream: &mut self.audio.sound_stream,
            dual_mode_gate: &mut self.audio.dual_mode_gate,
            xa_busy_frames: &mut self.audio.field_xa_busy_frames,
            bgm_swap: &mut self.audio.bgm_swap,
        }
    }

    /// The stop watch's stop of a one-shot: with the drive word up in field
    /// mode, it re-arms the battle pre-stage from its first read, or parks
    /// the loader while the field's mode switch stands off `0`
    /// (`_DAT_8007BA3C`). So the reads of the party's battle files start over
    /// behind every voice line, and a seek-ahead waits for the one it meets:
    /// `garmel`'s record 14 holds its second line's seek nine passes, the
    /// first one's stop `307` vsyncs behind it. A line that ends after the
    /// field has handed over to a fight, a menu, a movie or a minigame leaves
    /// the pre-stage alone (game mode `3`, `0x8003EE30`).
    ///
    /// PORT: FUN_8003EE00 (`0x8003EE1C..0x8003EE68`)
    fn stop_field_xa(&mut self) {
        use legaia_engine_mode::mode::GameMode;
        // The overworld runs under the field's own mode.
        let in_field = matches!(
            GameMode::for_scene_mode(self.mode),
            None | Some(GameMode::MainMode | GameMode::MapdispMode)
        );
        if !in_field || !self.toggles.field_battle_prestage {
            return;
        }
        self.rearm_battle_prestage();
    }

    /// One vsync of the modelled drive (run by `World::tick`).
    pub(in crate::world) fn tick_field_xa_busy(&mut self) {
        if self.audio.field_xa_busy_frames == 1 {
            self.stop_field_xa();
        }
        self.audio.field_xa_busy_frames = self.audio.field_xa_busy_frames.saturating_sub(1);
        self.audio.field_xa_seek_settle = self.audio.field_xa_seek_settle.saturating_sub(1);
        self.audio.field_xa_seek_left = self.audio.field_xa_seek_left.saturating_sub(263);
    }
}

#[cfg(feature = "test-drivers")]
impl World {
    /// One vsync of the modelled drive alone, the one-shot's stop included.
    pub fn drive_field_xa_vsync(&mut self) {
        self.tick_field_xa_busy();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn duel_cfg(roster_id: usize) -> legaia_engine_minigames::baka_fighter::FighterConfig {
        legaia_engine_minigames::baka_fighter::FighterConfig {
            roster_id,
            damage_mod: 100,
            def_tiers: [0, 0, 0],
            crit_chance: 0,
            atk_tiers: [0, 0, 0],
            attack_power: [0, 10, 10, 10, 0],
            gold_reward: 30,
            ai_pattern: vec![1, 2, 3],
        }
    }

    /// Under PCSX-Redux's CD timing the seek-ahead's stage `3` holds until
    /// the seek settles, four vsyncs after stage `2` issued it; under a
    /// console's it steps straight on.
    #[test]
    fn the_seek_ahead_waits_for_its_seek_to_settle() {
        let mut w = World::default();
        assert!(w.field_xa_seek_ahead(7) && w.field_xa_seek_ahead(7) && w.field_xa_seek_ahead(7));
        assert_eq!(w.field_xa_seek_stage(), 3, "the seek is issued");
        for _ in 0..FIELD_XA_SEEK_SETTLE_VSYNCS - 1 {
            w.tick_field_xa_busy();
            assert!(w.field_xa_seek_ahead(7));
            assert_eq!(w.field_xa_seek_stage(), 3, "the seek still runs");
        }
        w.tick_field_xa_busy();
        assert!(w.field_xa_seek_ahead(7));
        assert_eq!(w.field_xa_seek_stage(), 4);
        assert!(!w.field_xa_seek_ahead(7), "settled, the op runs on");

        let mut c = World::default();
        c.toggles.field_cd_timing = legaia_engine_battle_loop::frame_clock::CdTiming::Console;
        for _ in 0..4 {
            assert!(c.field_xa_seek_ahead(7));
        }
        assert!(!c.field_xa_seek_ahead(7));
    }

    /// On a drive that takes time to seek, `garmel`'s voice line holds the
    /// script as Mednafen's frame-stepped run does: `22` vsyncs from the
    /// music block to the line's file, and `542` from the op to the cleared
    /// drive word.
    #[test]
    fn a_seeking_drive_holds_a_line_through_its_seek_and_its_pause() {
        let mut w = World::default();
        w.toggles.skip_load_holds = false;
        w.toggles.field_cd_timing = legaia_engine_battle_loop::frame_clock::CdTiming::Mednafen;
        w.audio.battle_prestage.head_lba = 51_423;
        for _ in 0..3 {
            assert!(w.field_xa_seek_ahead(7));
        }
        assert_eq!(w.audio.field_xa_seek_settle, 22);
        w.push_field_xa_cue(7, 1, 0x216);
        assert_eq!(w.audio.field_xa_busy_frames, 542);
    }

    /// A voice line parks the pre-stage's loader and its stop re-arms the
    /// machine, so a seek-ahead behind the line starts over at stage `0` and
    /// waits out the read it finds in flight.
    #[test]
    fn a_voice_lines_stop_re_arms_the_pre_stage() {
        let mut w = World::default();
        w.toggles.skip_load_holds = false;
        w.push_field_xa_cue(7, 2, 3);
        assert!(w.battle_prestage_parked());
        w.seat_field_xa_drive(2, false);
        w.audio.field_xa_seek_stage = 4;
        w.tick_field_xa_busy();
        assert!(w.battle_prestage_parked(), "the line still reads");
        w.tick_field_xa_busy();
        assert!(!w.battle_prestage_parked(), "the stop re-armed it");
        assert_eq!(w.audio.battle_prestage.stage, 0);
        // A read issued since holds stage 1.
        w.audio.battle_prestage.read_left = 2;
        assert!(w.field_xa_seek_ahead(7));
        assert_eq!(w.field_xa_seek_stage(), 1);
        assert!(w.battle_prestage_parked(), "stage 0 parks the loader");
        assert!(w.field_xa_seek_ahead(7));
        assert_eq!(w.field_xa_seek_stage(), 1);
        w.audio.battle_prestage.read_left = 0;
        assert!(w.field_xa_seek_ahead(7));
        assert_eq!(w.field_xa_seek_stage(), 2);
        // Off target 0 the stop parks the loader instead.
        w.restart_battle_prestage_loader();
        w.dialog.mode_switch.target = 1;
        w.seat_field_xa_drive(1, false);
        w.tick_field_xa_busy();
        assert!(w.battle_prestage_parked());
    }

    /// Entering the duel lists the chrome's announcer lines on the prestage
    /// list both hosts drain, so the page stages them ahead of the frames
    /// that start them; the list is not re-queued on a quiet tick.
    #[test]
    fn entering_the_duel_queues_the_announcer_prestage() {
        let mut w = World::default();
        let fight =
            legaia_engine_minigames::baka_fighter::BakaFight::new(duel_cfg(0), duel_cfg(1), 1);
        w.enter_baka_fighter(fight);
        let listed = w.drain_field_xa_prestage();
        let want: Vec<legaia_engine_system::sound_state::XaVoiceClip> =
            legaia_engine_minigames::baka_fighter_chrome::announcer_xa_prestage(0)
                .into_iter()
                .map(Into::into)
                .collect();
        assert_eq!(listed, want);
        w.tick();
        assert!(
            w.drain_field_xa_prestage().is_empty(),
            "round 0 already listed"
        );
    }

    /// A clip already on the list is not listed again (a second dome leg
    /// re-queues the hub lines).
    #[test]
    fn queued_clips_are_deduplicated() {
        let mut w = World::default();
        w.queue_xa_prestage(legaia_engine_minigames::muscle_ringside::hub_xa_prestage());
        w.queue_xa_prestage(legaia_engine_minigames::muscle_ringside::hub_xa_prestage());
        assert_eq!(
            w.drain_field_xa_prestage().len(),
            legaia_engine_minigames::muscle_ringside::hub_xa_prestage().len()
        );
    }

    /// A launcher into the dome lists the hub's lines at the request, a
    /// tick before the hub can ask for them; a launcher into any other slot
    /// lists nothing.
    #[test]
    fn a_dome_warp_request_lists_the_hub_lines_before_the_hub_opens() {
        use legaia_engine_mode::minigame_entry::MinigameSubId;
        let mut w = World::default();
        w.request_minigame_warp(MinigameSubId::MuscleDome.sub_id());
        let want: Vec<legaia_engine_system::sound_state::XaVoiceClip> =
            legaia_engine_minigames::muscle_ringside::hub_xa_prestage()
                .into_iter()
                .map(Into::into)
                .collect();
        assert_eq!(w.drain_field_xa_prestage(), want);
        assert_eq!(
            w.minigames.pending_warp,
            Some(MinigameSubId::MuscleDome.sub_id())
        );

        let mut w = World::default();
        w.request_minigame_warp(MinigameSubId::SlotMachine.sub_id());
        assert!(w.drain_field_xa_prestage().is_empty());
    }

    /// A MAN that does not parse carries no door.
    #[test]
    fn an_unparsed_man_lists_no_door_lines() {
        assert!(scene_minigame_door_xa_prestage(&[0u8; 16]).is_empty());
    }

    #[test]
    fn a_field_clip_queues_and_holds_the_drive_for_its_span() {
        let mut w = World::default();
        w.push_field_xa_cue(0x10, 7, 3);
        assert!(w.field_xa_busy());
        assert_eq!(
            w.drain_field_xa_cues(),
            vec![legaia_engine_system::sound_state::XaVoiceClip {
                clip: 0x10,
                channel: 7,
                duration_sectors: 3
            }]
        );
        // The one-shot's own seek (no seek-ahead parked the head), the span,
        // then the read tail the frame-span law holds the drive word for
        // (`xa_read_tail_vsyncs`, `13` past a short span).
        let seek = FIELD_XA_ONESHOT_SEEK_HBLANKS.div_ceil(263) as u16;
        let tail = legaia_engine_battle_loop::frame_clock::xa_read_tail_vsyncs(3);
        for _ in 0..seek + 3 + tail - 1 {
            w.tick();
        }
        assert!(w.field_xa_busy(), "held through the read tail");
        w.tick();
        assert!(
            !w.field_xa_busy(),
            "the span and its tail elapse in world ticks"
        );
        // Off, the span alone.
        let mut w = World::default();
        w.toggles.field_frame_span_law = false;
        w.push_field_xa_cue(0x10, 7, 3);
        for _ in 0..3 {
            w.tick();
        }
        assert!(!w.field_xa_busy(), "the span elapses in `dur` world ticks");
        // A console's timing (the play hosts') holds no read tail.
        let mut w = World::default();
        w.toggles.field_cd_timing = crate::world::PLAY_FIELD_CD_TIMING;
        w.push_field_xa_cue(0x10, 7, 3);
        for _ in 0..seek + 3 {
            w.tick();
        }
        assert!(!w.field_xa_busy(), "no tail under a console's timing");
    }

    #[test]
    fn a_zero_span_is_the_seek_ahead_and_queues_nothing() {
        let mut w = World::default();
        w.push_field_xa_cue(0x10, 0, 0);
        assert!(w.drain_field_xa_cues().is_empty());
        assert!(!w.field_xa_busy());
    }

    /// A voiced field frame runs its work under the clip's CD stop watch:
    /// PCSX-Redux's polls leave a third of the CPU, a console's all but
    /// `.065` of it; off the law, or with no clip reading, the work stands.
    #[test]
    fn a_voiced_field_frame_runs_under_the_stop_watch() {
        use legaia_engine_battle_loop::frame_clock::CdTiming;
        let mut w = World::default();
        assert_eq!(w.field_xa_polled_cost(400), 400, "no clip reading");
        // A head the seek-ahead parked on the file: the polls run at once.
        w.audio.field_xa_seek_parked = true;
        w.push_field_xa_cue(0x07, 1, 0x216);
        assert!(!w.field_xa_cue_seeks(), "the head stands on the file");
        // The field's own law (`field_xa_loaded_frame_cost`): the polls take
        // a fixed share of the time and each vblank its handler whole;
        // `garmel` `P2[12]`'s `440`-hblank
        // frames span six vsyncs.
        use super::super::field_frame_cost::field_xa_loaded_frame_cost as loaded;
        use legaia_engine_battle_loop::frame_clock::frame_span;
        assert_eq!(w.field_xa_polled_cost(400), i32::from(loaded(400, true)));
        assert_eq!(loaded(400, false), 1290);
        // Either clock's interrupts give the films' spans.
        for recompiler in [false, true] {
            assert_eq!(frame_span(loaded(440, recompiler), 4), 6);
            // No battle floor: `retock`'s inn stay works `276` hblanks a
            // loaded frame and runs it four vsyncs, as retail's do
            // (`829..879` hblanks).
            let inn = loaded(276, recompiler);
            assert!((829..=879).contains(&inn), "{inn}");
            assert_eq!(frame_span(inn, 4), 4);
        }
        w.toggles.field_cd_timing = CdTiming::Console;
        assert_eq!(w.field_xa_polled_cost(400), 427);
        w.toggles.field_frame_span_law = false;
        assert_eq!(w.field_xa_polled_cost(400), 400);
    }

    /// A one-shot off an unparked head seeks first: the frames its seek
    /// spans run unloaded, the frame it completes in loads past it, and the
    /// frames after load whole (`retock`'s inn stay, PCSX-Redux).
    #[test]
    fn an_unparked_one_shot_loads_its_frames_once_its_seek_completes() {
        let mut w = World::default();
        w.push_field_xa_cue(0x10, 7, 0x78);
        assert!(w.field_xa_cue_seeks());
        // The op's own tick counts its vsync down; the next frame opens two
        // vsyncs into the seek.
        w.tick();
        w.tick();
        assert_eq!(w.field_xa_polled_cost(276), 276, "inside the seek");
        w.tick();
        w.tick();
        let partial = w.field_xa_polled_cost(276);
        let whole = i32::from(super::super::field_frame_cost::field_xa_loaded_frame_cost(
            276, true,
        ));
        assert!(partial > 276 && partial < whole, "{partial}");
        w.tick();
        assert_eq!(w.field_xa_polled_cost(276), whole, "loaded whole");
    }

    /// The seek raises the drive word to `1` on its seek stage, and a clip
    /// start or a field entry lowers it; no poll runs behind it.
    #[test]
    fn a_seek_parks_the_drive_word_until_a_clip_starts() {
        let mut w = World::default();
        for _ in 0..2 {
            assert!(w.field_xa_seek_ahead(7));
        }
        assert!(!w.field_xa_busy(), "stages 0 and 1 issue nothing");
        assert!(w.field_xa_seek_ahead(7));
        assert!(w.field_xa_busy() && !w.field_xa_reading(), "the seek's 1");
        assert_eq!(
            w.field_xa_polled_cost(400),
            400,
            "no stop watch behind a seek"
        );
        w.push_field_xa_cue(0x07, 1, 4);
        assert!(w.field_xa_reading());
        let mut w2 = World::default();
        for _ in 0..3 {
            w2.field_xa_seek_ahead(7);
        }
        w2.reset_field_xa_seek();
        assert!(!w2.field_xa_busy(), "a field entry clears it");
    }
}
