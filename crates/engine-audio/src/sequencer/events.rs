//! Event dispatch: one sequence event onto its channel state and voices.

use super::*;
use crate::Spu;
use psx_seq::{ChannelMessage, EventBody, MetaMessage};

impl Sequencer {
    pub(super) fn fire(&mut self, spu: &mut Spu, idx: usize) {
        let event = &self.seq.events[idx];
        match &event.body {
            EventBody::Channel { channel, message } => {
                let ch = (*channel as usize) % CHANNELS;
                self.fire_channel(spu, ch, *message);
            }
            EventBody::Meta(MetaMessage::SetTempo { us_per_qn }) => {
                // Tempo only re-prices the gap to *future* events; the
                // accumulator is in tempo-independent units (sample × ppqn ×
                // 1e6), so no rescaling of the carried remainder is needed.
                self.tempo_us_per_qn = (*us_per_qn).max(1);
                self.header_tempo = false;
                self.reprice_tempo();
            }
            EventBody::Meta(_) => {
                // Non-tempo meta events are inert for playback.
            }
        }
    }

    pub(super) fn fire_channel(&mut self, spu: &mut Spu, ch: usize, msg: ChannelMessage) {
        self.release_lost_voices(spu);
        match msg {
            ChannelMessage::ProgramChange { program } => {
                self.vsync_programs += 1;
                self.channels[ch].program = program;
            }
            ChannelMessage::ControlChange { control, value } => {
                if !matches!(control, 0x07 | 0x0A) {
                    self.vsync_controls += 1;
                }
                self.fire_control(spu, ch, control, value);
            }
            ChannelMessage::NoteOn { key, velocity } => {
                if velocity == 0 {
                    self.vsync_note_offs += 1;
                    self.vsync_walks.released += self.note_off(spu, ch as u8, key).count_ones();
                } else {
                    self.vsync_note_ons += 1;
                    self.note_on(spu, ch as u8, key, velocity);
                }
            }
            ChannelMessage::NoteOff { key, .. } => {
                self.vsync_note_offs += 1;
                self.vsync_walks.released += self.note_off(spu, ch as u8, key).count_ones();
            }
            ChannelMessage::PitchBend { value } => {
                self.vsync_bends += 1;
                // The decoder skips the first operand unread; the handler's
                // one byte is the wheel's high seven bits.
                self.bend_program(spu, ch, (value >> 7) as u8);
            }
            // Aftertouch (channel + poly) is recognized but unused by the
            // retail score (corpus sweep), so there is nothing to drive.
            ChannelMessage::PolyAftertouch { .. } | ChannelMessage::ChannelAftertouch { .. } => {}
        }
    }

    fn fire_control(&mut self, spu: &mut Spu, ch: usize, control: u8, value: u8) {
        match control {
            0x07 => {
                self.vsync_mixes += 1;
                self.channels[ch].volume = value;
                self.remix_program(spu, ch);
            }
            0x0A => {
                self.vsync_mixes += 1;
                self.channels[ch].pan = value;
                // `FUN_8006861C` writes a channel volume of zero back as one
                // once a record matched; `FUN_80060EBC`'s own store follows
                // it on the volume path, so only the pan path keeps the one.
                if self.remix_program(spu, ch) && self.channels[ch].volume == 0 {
                    self.channels[ch].volume = 1;
                }
            }
            // The data entry (`FUN_80060A94`) or the NRPN LSB
            // (`FUN_8006126C`) after a Loop Start names how many passes the
            // loop runs. A loop already counting ignores it.
            CC_DATA_ENTRY | CC_NRPN_LSB if self.loop_armed && !self.loop_busy => {
                self.loop_repeats = value;
                self.loop_armed = false;
                self.loop_busy = true;
            }
            CC_LOOP_MARKER => match value {
                LOOP_START_VALUE => {
                    // Record the position *after* this marker. `self.next`
                    // is still this event's index here (the advance loop
                    // increments it after `fire` returns), so the event
                    // following the marker is `next + 1`. Rewinding there
                    // skips re-firing the marker and re-applying its delta.
                    self.loop_start = Some(self.next + 1);
                    self.loop_armed = true;
                }
                // `FUN_8006139C`: no count means no loop at all (the score
                // runs on to its end), `0x7F` loops for good, and any other
                // count jumps back until it runs out.
                LOOP_FOREVER_VALUE => match self.loop_repeats {
                    0 => self.loop_busy = false,
                    n if n < LOOP_REPEAT_FOREVER => {
                        self.loop_repeats = n - 1;
                        if n == 1 {
                            self.loop_busy = false;
                        } else {
                            self.pending_loop_forever = true;
                        }
                    }
                    _ => self.pending_loop_forever = true,
                },
                _ => {}
            },
            _ => {}
        }
    }
}
