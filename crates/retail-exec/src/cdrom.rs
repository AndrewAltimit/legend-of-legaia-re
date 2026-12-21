//! A CD-ROM drive stand-in for runs off a save state: the controller's four
//! registers at `0x1F80_1800`, its interrupt (`I_STAT` bit 2) and DMA
//! channel 3, answered from the disc image.
//!
//! The game drives the controller itself (libcd's command writer
//! `FUN_8005CF80`, the interrupt-cause reader `FUN_8005C4AC`, the sector
//! fetch `FUN_8005D9A0`, `docs/subsystems/boot.md#cd-read-api-stack`), and
//! every load, XA start and head-position poll goes through those three, so
//! the seam is the hardware they talk to rather than any one loader. The
//! model is the register file the nocash specification gives, at the level
//! those routines read it:
//!
//! - A command written to index 0 of `0x1F80_1801` answers `INT3` with the
//!   status byte, and the commands that finish later (`Pause`, `Init`, the
//!   seeks, `GetID`, ...) answer `INT2` after a delay. Responses queue and
//!   the next one is presented only after the previous is acknowledged
//!   (index 1 of `0x1F80_1803`), a few thousand cycles later so the
//!   interrupt handler that acknowledged it has returned.
//! - `ReadN` / `ReadS` read on from the `Setloc` target at the speed the
//!   mode asks for (75 or 150 sectors a second), one `INT1` a sector. A
//!   request write with bit 7 loads the sector into the data FIFO, which
//!   `0x1F80_1802` and DMA channel 3 empty (2048 bytes, or 2340 with mode
//!   bit `0x20`). With the XA-ADPCM bit (`0x40`) an audio sector goes to the
//!   SPU and raises nothing, so an XA stream advances the head without data.
//! - `GetlocL` / `GetlocP` answer from the last sector read, so a clip
//!   player that polls for the head passing its end sector sees it pass.
//!
//! What it leaves out: seek times by distance, CD-DA play, the drive's
//! sector buffer overrun (a sector waits for the previous one's
//! acknowledgement instead of being lost), the audio itself. It is a
//! stand-in for the census, not a timing model.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::sync::Arc;

/// A raw sector.
pub const SECTOR: usize = 2352;
/// Cycles a sector takes at single speed (`33868800 / 75`).
const SECTOR_1X: u64 = 33_868_800 / 75;
/// The first response's delay after a command.
const ACK_DELAY: u64 = 50_000;
/// The second response's delay (pause, seek, init, motor).
const DONE_DELAY: u64 = 1_100_000;
/// A seek before the first sector of a read from a new position.
const SEEK_DELAY: u64 = 1_500_000;
/// How long after an acknowledgement the next response may appear.
const ACK_HOLD: u64 = 5_000;

/// The drive's state as a PCSX-Redux save state holds it: what a run
/// resumes with (`PcsxState::cdrom`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Saved {
    pub mode: u8,
    pub file: u8,
    pub channel: u8,
    pub status: u8,
    pub irq_enable: u8,
    /// The interrupt type presented and not yet acknowledged.
    pub irq_pending: u8,
    /// The last command written.
    pub command: u8,
    pub reading: bool,
    /// The sector in the transfer buffer: its raw header's BCD minute,
    /// second and frame.
    pub header: [u8; 3],
    /// Result bytes not yet read.
    pub result: Vec<u8>,
    /// A command response was scheduled (`PSXINT_CDR`, bit 2 of the
    /// registers message's `interrupt` mask) when the state was saved.
    pub cdr_event: bool,
}

#[derive(Debug, Clone)]
struct Response {
    due: u64,
    int: u8,
    bytes: Vec<u8>,
}

/// The drive.
#[derive(Clone)]
pub struct Drive {
    disc: Arc<File>,
    sectors: u32,
    index: u8,
    params: Vec<u8>,
    response: Vec<u8>,
    response_pos: usize,
    irq_enable: u8,
    irq_flag: u8,
    queue: std::collections::VecDeque<Response>,
    /// Earliest clock the next response may appear at.
    hold: u64,
    mode: u8,
    file: u8,
    channel: u8,
    status: u8,
    /// The `Setloc` target, and whether a read or seek has used it yet.
    target: u32,
    target_pending: bool,
    /// The next sector a read delivers, and when.
    head: u32,
    next_sector: Option<u64>,
    /// The sector the last `INT1` delivered (raw), and the data FIFO.
    ready: Vec<u8>,
    /// The raw header and subheader of the last sector the head read,
    /// audio or data: what `GetlocL` answers, so a clip's stop watch sees
    /// the head move through an XA stream that delivers no data.
    loc: Option<[u8; 8]>,
    /// The ready sector is in the FIFO already: a second request with bit
    /// 7 set does not reload it (the game's callback takes a sector's
    /// header and its body in two DMA reads, each behind its own request).
    loaded: bool,
    fifo: Vec<u8>,
    fifo_pos: usize,
    /// The clock at which [`Drive::tick`] next has work.
    pub due: u64,
    /// Sectors delivered, and commands taken, for a run's report.
    pub sectors_read: u64,
    pub commands: u64,
    /// `PSX_RETAIL_EXEC_CD_TRACE` set: each command, response and sector
    /// to stderr.
    trace: bool,
    /// The first response's delay ([`ACK_DELAY`], [`Drive::set_ack_delay`]).
    ack: u64,
}

fn bcd(v: u32) -> u8 {
    (((v / 10) << 4) | (v % 10)) as u8
}
fn unbcd(b: u8) -> u32 {
    u32::from(b >> 4) * 10 + u32::from(b & 0xF)
}
/// A BCD `MM:SS:FF` to an LBA (`00:02:00` is LBA 0).
pub fn msf_lba(m: u8, s: u8, f: u8) -> u32 {
    ((unbcd(m) * 60 + unbcd(s)) * 75 + unbcd(f)).saturating_sub(150)
}
fn lba_msf(lba: u32) -> [u8; 3] {
    let a = lba + 150;
    [bcd(a / 4500), bcd((a / 75) % 60), bcd(a % 75)]
}

const STAT_MOTOR: u8 = 0x02;
const STAT_READ: u8 = 0x20;
const STAT_SEEK: u8 = 0x40;

impl Drive {
    /// A drive holding the raw (`2352`-byte sector) image at `path`.
    pub fn open(path: &std::path::Path) -> std::io::Result<Self> {
        let f = File::open(path)?;
        let len = f.metadata()?.len();
        Ok(Self {
            disc: Arc::new(f),
            sectors: (len / SECTOR as u64) as u32,
            index: 0,
            params: Vec::new(),
            response: Vec::new(),
            response_pos: 0,
            irq_enable: 0x1F,
            irq_flag: 0,
            queue: Default::default(),
            hold: 0,
            mode: 0,
            file: 0,
            channel: 0,
            status: STAT_MOTOR,
            target: 0,
            target_pending: false,
            head: 0,
            next_sector: None,
            ready: Vec::new(),
            loaded: false,
            loc: None,
            fifo: Vec::new(),
            fifo_pos: 0,
            due: u64::MAX,
            sectors_read: 0,
            commands: 0,
            trace: std::env::var_os("PSX_RETAIL_EXEC_CD_TRACE").is_some(),
            ack: ACK_DELAY,
        })
    }

    /// Answer every command `cycles` after it is written: a machine's own
    /// response time in place of the stand-in's.
    pub fn set_ack_delay(&mut self, cycles: u64) {
        self.ack = cycles;
    }

    /// Take up the drive where a save state left it, at clock `now`.
    pub fn resume(&mut self, s: &Saved, now: u64) {
        self.mode = s.mode;
        self.file = s.file;
        self.channel = s.channel;
        self.status = s.status | STAT_MOTOR;
        if s.irq_enable != 0 {
            self.irq_enable = s.irq_enable & 0x1F;
        }
        let [m, sec, f] = s.header;
        let valid = |b: u8| b & 0xF < 10 && b >> 4 < 10;
        if valid(m) && valid(sec) && valid(f) {
            self.head = msf_lba(m, sec, f) + 1;
            self.target = self.head;
        }
        if s.irq_pending != 0 {
            self.irq_flag = s.irq_pending & 7;
            self.response = s.result.clone();
            self.response_pos = 0;
        }
        if s.cdr_event && s.irq_pending == 0 {
            // A response was on its way: the command's last one.
            let cmd = s.command;
            let (first, second) = self.answers(cmd);
            let int = if second.is_some() { 2 } else { 3 };
            let bytes = second.unwrap_or(first);
            self.queue.push_back(Response {
                due: now + self.ack,
                int,
                bytes,
            });
        }
        if s.reading {
            self.status |= STAT_READ;
            self.next_sector = Some(now + self.sector_period());
        }
        self.reschedule();
    }

    fn sector_period(&self) -> u64 {
        if self.mode & 0x80 != 0 {
            SECTOR_1X / 2
        } else {
            SECTOR_1X
        }
    }

    fn reschedule(&mut self) {
        let mut due = u64::MAX;
        if self.irq_flag == 0 {
            if let Some(r) = self.queue.front() {
                due = due.min(r.due.max(self.hold));
            }
            if let Some(t) = self.next_sector {
                due = due.min(t.max(self.hold));
            }
        }
        self.due = due;
    }

    fn sector(&self, lba: u32) -> Vec<u8> {
        let mut buf = vec![0u8; SECTOR];
        if lba < self.sectors {
            let mut f: &File = &self.disc;
            if f.seek(SeekFrom::Start(u64::from(lba) * SECTOR as u64))
                .is_ok()
            {
                let _ = f.read_exact(&mut buf);
            }
        }
        buf
    }

    /// The `INT3` reply and, for a command that finishes later, the `INT2`
    /// one, as the drive stands.
    fn answers(&self, cmd: u8) -> (Vec<u8>, Option<Vec<u8>>) {
        let st = self.status;
        let idle = st & !(STAT_READ | STAT_SEEK);
        match cmd {
            0x07 | 0x0A | 0x12 | 0x15 | 0x16 | 0x1E => (vec![st], Some(vec![idle])),
            0x08 => (vec![st], Some(vec![idle & !STAT_MOTOR])),
            0x09 => (vec![st], Some(vec![idle])),
            0x0F => (vec![st, self.mode, 0, self.file, self.channel], None),
            0x10 => {
                let h = self.last_header();
                (h.to_vec(), None)
            }
            0x11 => {
                let lba = self.head.saturating_sub(1);
                let [am, asec, af] = lba_msf(lba);
                // Track 1 starts at LBA 0, so track-relative time is the
                // LBA itself.
                let rel = [bcd(lba / 4500), bcd((lba / 75) % 60), bcd(lba % 75)];
                (vec![1, 1, rel[0], rel[1], rel[2], am, asec, af], None)
            }
            0x13 => (vec![st, 1, 1], None),
            0x14 => {
                let track = self.params.first().copied().unwrap_or(0);
                let lba = if track == 0 { self.sectors } else { 0 };
                let [m, s, _] = lba_msf(lba);
                (vec![st, m, s], None)
            }
            0x19 => match self.params.first().copied().unwrap_or(0) {
                0x20 => (vec![0x94, 0x09, 0x19, 0xC0], None),
                _ => (vec![st], None),
            },
            0x1A => (
                vec![st],
                Some(vec![0x02, 0x00, 0x20, 0x00, b'S', b'C', b'E', b'A']),
            ),
            _ => (vec![st], None),
        }
    }

    fn last_header(&self) -> [u8; 8] {
        let mut h = [0u8; 8];
        if let Some(l) = self.loc {
            h = l;
        } else {
            let [m, s, f] = lba_msf(self.head.saturating_sub(1));
            h[..4].copy_from_slice(&[m, s, f, 2]);
        }
        h
    }

    fn push(&mut self, due: u64, int: u8, bytes: Vec<u8>) {
        self.queue.push_back(Response { due, int, bytes });
    }

    fn command(&mut self, cmd: u8, now: u64) {
        self.commands += 1;
        let p = std::mem::take(&mut self.params);
        if self.trace {
            eprintln!("cd {now:>12} cmd {cmd:02x} {p:02x?} head {}", self.head);
        }
        self.params = p.clone();
        match cmd {
            0x02 => {
                if p.len() >= 3 {
                    self.target = msf_lba(p[0], p[1], p[2]);
                    self.target_pending = true;
                }
            }
            0x06 | 0x1B => {
                let seek = self.target_pending && self.target != self.head;
                if self.target_pending {
                    self.head = self.target;
                    self.target_pending = false;
                }
                self.status |= STAT_READ;
                let wait = if seek { SEEK_DELAY } else { 0 };
                self.next_sector = Some(now + self.ack + wait + self.sector_period());
            }
            0x09 | 0x08 => {
                self.status &= !(STAT_READ | STAT_SEEK);
                self.next_sector = None;
            }
            0x0A => {
                self.mode = 0x20;
                self.status &= !(STAT_READ | STAT_SEEK);
                self.next_sector = None;
            }
            0x0D => {
                if p.len() >= 2 {
                    self.file = p[0];
                    self.channel = p[1];
                }
            }
            0x0E => {
                if let Some(&m) = p.first() {
                    self.mode = m;
                }
            }
            0x15 | 0x16 => {
                self.status &= !STAT_READ;
                self.next_sector = None;
                if self.target_pending {
                    self.head = self.target;
                    self.target_pending = false;
                }
            }
            _ => {}
        }
        let (first, second) = self.answers(cmd);
        let known = matches!(
            cmd,
            0x01..=0x03 | 0x06..=0x16 | 0x19 | 0x1A | 0x1B | 0x1E
        );
        if known {
            self.push(now + self.ack, 3, first);
            if let Some(b) = second {
                let wait = if matches!(cmd, 0x15 | 0x16) {
                    SEEK_DELAY
                } else if cmd == 0x1A {
                    20_000
                } else {
                    DONE_DELAY
                };
                self.push(now + self.ack + wait, 2, b);
            }
        } else {
            self.push(now + self.ack, 5, vec![self.status | 1, 0x40]);
        }
        self.params.clear();
        self.reschedule();
    }

    /// A register read at `0x1F80_1800 + reg`.
    pub fn read(&mut self, reg: u32) -> u8 {
        match reg {
            0 => {
                let mut v = self.index & 3;
                if self.params.is_empty() {
                    v |= 0x08;
                }
                if self.params.len() < 16 {
                    v |= 0x10;
                }
                if self.response_pos < self.response.len() {
                    v |= 0x20;
                }
                if self.fifo_pos < self.fifo.len() {
                    v |= 0x40;
                }
                v
            }
            1 => {
                let b = self.response.get(self.response_pos).copied().unwrap_or(0);
                if self.response_pos < self.response.len() {
                    self.response_pos += 1;
                }
                b
            }
            2 => {
                let b = self.fifo.get(self.fifo_pos).copied().unwrap_or(0);
                if self.fifo_pos < self.fifo.len() {
                    self.fifo_pos += 1;
                }
                b
            }
            _ => {
                if self.index & 1 == 0 {
                    self.irq_enable | 0xE0
                } else {
                    self.irq_flag | 0xE0
                }
            }
        }
    }

    /// A register write at `0x1F80_1800 + reg`, at clock `now`.
    pub fn write(&mut self, reg: u32, v: u8, now: u64) {
        match (reg, self.index) {
            (0, _) => self.index = v & 3,
            (1, 0) => self.command(v, now),
            (2, 0) => {
                if self.params.len() < 16 {
                    self.params.push(v);
                }
            }
            (2, 1) => self.irq_enable = v & 0x1F,
            (3, 0) => {
                if v & 0x80 != 0 && !self.loaded {
                    self.loaded = true;
                    self.fifo = match self.ready.len() {
                        SECTOR if self.mode & 0x20 != 0 => self.ready[12..12 + 0x924].to_vec(),
                        SECTOR => self.ready[24..24 + 0x800].to_vec(),
                        _ => Vec::new(),
                    };
                    self.fifo_pos = 0;
                } else if v & 0x80 == 0 {
                    self.loaded = false;
                    self.fifo.clear();
                    self.fifo_pos = 0;
                }
            }
            (3, 1) => {
                if v & 0x40 != 0 {
                    self.params.clear();
                }
                let ack = v & 0x1F;
                if ack != 0 && self.irq_flag != 0 {
                    self.irq_flag &= !ack & 7;
                    if self.irq_flag == 0 {
                        self.hold = now + ACK_HOLD;
                    }
                }
                self.reschedule();
            }
            _ => {}
        }
    }

    /// Bytes for a DMA channel 3 transfer of `words` words.
    pub fn dma(&mut self, words: usize) -> Vec<u8> {
        let n = (words * 4).min(self.fifo.len() - self.fifo_pos.min(self.fifo.len()));
        let out = self.fifo[self.fifo_pos..self.fifo_pos + n].to_vec();
        self.fifo_pos += n;
        out
    }

    /// Present whatever is due by `now`; true when that raises the
    /// controller's interrupt line.
    pub fn tick(&mut self, now: u64) -> bool {
        if now < self.due || self.irq_flag != 0 {
            return false;
        }
        let resp_due = self.queue.front().map(|r| r.due.max(self.hold));
        let sec_due = self.next_sector.map(|t| t.max(self.hold));
        let take_resp = match (resp_due, sec_due) {
            (Some(r), Some(s)) => r <= s && r <= now,
            (Some(r), None) => r <= now,
            _ => false,
        };
        let raised = if take_resp {
            let r = self.queue.pop_front().expect("front");
            if r.int == 2 && r.bytes.len() == 1 {
                self.status = r.bytes[0];
            }
            self.present(r.int, r.bytes)
        } else if let Some(s) = sec_due
            && s <= now
        {
            self.deliver_sector(now)
        } else {
            false
        };
        self.reschedule();
        raised
    }

    fn present(&mut self, int: u8, bytes: Vec<u8>) -> bool {
        if self.trace {
            eprintln!("cd int{int} {bytes:02x?} head {}", self.head);
        }
        self.irq_flag = int & 7;
        self.response = bytes;
        self.response_pos = 0;
        self.irq_enable & self.irq_flag != 0
    }

    /// The head reaches the next sector. An XA-ADPCM audio sector goes to
    /// the SPU and raises nothing; any other is the data an `INT1` offers.
    fn deliver_sector(&mut self, now: u64) -> bool {
        let raw = self.sector(self.head);
        self.head += 1;
        self.next_sector = Some(now + self.sector_period());
        let mut loc = [0u8; 8];
        loc.copy_from_slice(&raw[12..20]);
        self.loc = Some(loc);
        if self.mode & 0x40 != 0 && raw[15] == 2 && raw[18] & 0x04 != 0 {
            return false;
        }
        self.ready = raw;
        self.loaded = false;
        self.sectors_read += 1;
        self.present(1, vec![self.status | STAT_READ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn msf_round_trips() {
        assert_eq!(msf_lba(0x00, 0x02, 0x00), 0);
        assert_eq!(lba_msf(0), [0x00, 0x02, 0x00]);
        let l = msf_lba(0x06, 0x24, 0x42);
        assert_eq!(lba_msf(l), [0x06, 0x24, 0x42]);
    }
}
