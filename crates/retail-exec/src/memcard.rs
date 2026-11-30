//! A memory-card stand-in behind the BIOS's card calls, for the census.
//!
//! The interpreter runs the real BIOS, but nothing answers the serial port a
//! card sits on: `_card_info` (`A0:AB`) reports a timeout
//! (`DeliverEvent(SwCARD, EvSpTIMOUT)`) every time, so the title's Continue
//! and the pause menu's Save / Load sit in their card check for ever. This
//! answers the calls a level above the port, the way the CD-ROM stand-in
//! answers the drive's registers: the card probes, the `bu` device's file
//! calls and the directory walk run against a card image held here.
//!
//! The calls Legaia makes (its `A0` / `B0` stubs, `0x80056658..0x800567A8`
//! and `0x8006EE14..0x8006EF68` in `SCUS_942.54`):
//!
//! | Call | Answer |
//! |---|---|
//! | `A0:AB` `_card_info(port)`, `A0:AC` `_card_load(port)` | `SwCARD` `EvSpIOE` with a card in the port, `EvSpTIMOUT` without |
//! | `B0:32` `open("buPS:NAME", mode)` | an fd, creating the file under `0x200` (`mode >> 16` blocks); `-1` with no card or no file |
//! | `B0:33` `lseek`, `B0:34` `read`, `B0:35` `write`, `B0:36` `close` | against the file's block chain; an async open (`0x8000`) also delivers `SwCARD` `EvSpIOE` on each transfer |
//! | `B0:41` `format`, `B0:45` `delete` | on the image; `format` delivers `HwCARD` `EvSpIOE`, which the menu waits on |
//! | `B0:42` `firstfile`, `B0:43` `nextfile` | the directory, `*` / `?` wildcards, into the caller's 40-byte `DIRENTRY` |
//!
//! Every other BIOS call runs as it is. Events are delivered the way
//! `DeliverEvent` marks them: an enabled control block (`status 0x2000`) of
//! that class and spec goes ready (`0x4000`); Legaia's card events have no
//! handler, so nothing else is owed.
//!
//! The card layout is the console's: 128 KiB, block 0 the header frame `MC`
//! and fifteen directory frames (`+0` state `0x51` / `0x52` / `0x53` used,
//! `0xA0..0xA3` free, `+4` size, `+8` next block, `+0xA` name, `+0x7F` the
//! XOR of the frame), blocks 1..15 the data at `block * 0x2000`.

use crate::{A0, A1, A2, Cpu, V0};
use std::cell::RefCell;
use std::rc::Rc;

/// A card image's size.
pub const CARD_SIZE: usize = 0x2_0000;
const FRAME: usize = 0x80;
const BLOCK: usize = 0x2000;
const BLOCKS: usize = 15;

const SW_CARD: u32 = 0xF400_0001;
const HW_CARD: u32 = 0xF000_0011;
const EV_IOE: u32 = 0x0004;
const EV_TIMEOUT: u32 = 0x0100;
const T1: usize = 9;

/// A freshly formatted card: the header frame, fifteen free directory
/// frames, no saves.
pub fn formatted() -> Vec<u8> {
    let mut c = vec![0u8; CARD_SIZE];
    c[0] = b'M';
    c[1] = b'C';
    seal(&mut c, 0);
    for b in 1..=BLOCKS {
        let f = b * FRAME;
        c[f..f + 4].copy_from_slice(&0xA0u32.to_le_bytes());
        c[f + 8..f + 10].copy_from_slice(&0xFFFFu16.to_le_bytes());
        seal(&mut c, b);
    }
    // The write-test frame mirrors the header.
    c[63 * FRAME] = b'M';
    c[63 * FRAME + 1] = b'C';
    seal(&mut c, 63);
    c
}

fn seal(c: &mut [u8], frame: usize) {
    let f = frame * FRAME;
    c[f + 0x7F] = c[f..f + 0x7F].iter().fold(0, |a, b| a ^ b);
}

#[derive(Debug, Clone)]
struct Open {
    port: usize,
    first: usize,
    pos: usize,
    is_async: bool,
}

/// The two ports' cards and the open files.
#[derive(Debug, Default)]
pub struct CardStandIn {
    pub ports: [Option<Vec<u8>>; 2],
    files: [Option<Open>; 16],
    scan: Vec<usize>,
    scan_port: usize,
}

impl CardStandIn {
    /// `image` in port 1, port 2 empty.
    pub fn in_port_1(image: Vec<u8>) -> Self {
        Self {
            ports: [Some(image), None],
            ..Self::default()
        }
    }

    /// A blank formatted card in port 1, port 2 empty.
    pub fn blank_in_port_1() -> Self {
        Self::in_port_1(formatted())
    }

    /// Answer the card calls through `cpu`'s `A0` / `B0` vectors.
    pub fn install(self, cpu: &mut Cpu) -> Rc<RefCell<Self>> {
        let me = Rc::new(RefCell::new(self));
        let a = me.clone();
        cpu.intercept(0xA0, move |c| a.borrow_mut().a0(c));
        let b = me.clone();
        cpu.intercept(0xB0, move |c| b.borrow_mut().b0(c));
        me
    }

    fn a0(&mut self, c: &mut Cpu) -> bool {
        match c.regs.r[T1] {
            0xAB | 0xAC => {
                let port = port_of_channel(c.regs.r[A0]);
                let present = self.ports.get(port).is_some_and(Option::is_some);
                deliver(c, SW_CARD, if present { EV_IOE } else { EV_TIMEOUT });
                c.regs.r[V0] = 1;
                true
            }
            _ => false,
        }
    }

    fn b0(&mut self, c: &mut Cpu) -> bool {
        let (a0, a1, a2) = (c.regs.r[A0], c.regs.r[A1], c.regs.r[A2]);
        match c.regs.r[T1] {
            0x32 => {
                let Some((port, name)) = bu_path(c, a0) else {
                    return false;
                };
                c.regs.r[V0] = self.open(port, &name, a1).map_or(u32::MAX, |fd| fd as u32);
                true
            }
            0x33 => self.with_file(c, a0, |_, f| {
                f.pos = match a2 {
                    1 => (f.pos as i64 + i64::from(a1 as i32)).max(0) as usize,
                    _ => a1 as usize,
                };
                f.pos as u32
            }),
            0x34 | 0x35 => {
                let write = c.regs.r[T1] == 0x35;
                let fd = a0 as usize;
                let Some(Some(f)) = self.files.get(fd).cloned() else {
                    return false;
                };
                let Some(card) = self.ports[f.port].as_mut() else {
                    c.regs.r[V0] = u32::MAX;
                    return true;
                };
                let n = a2 as usize;
                for i in 0..n {
                    let Some(at) = file_offset(card, f.first, f.pos + i) else {
                        break;
                    };
                    let addr = a1.wrapping_add(i as u32);
                    if write {
                        card[at] = c.mem.rd8(addr);
                    } else {
                        c.mem.wr8(addr, card[at]);
                    }
                }
                if let Some(Some(f)) = self.files.get_mut(fd) {
                    f.pos += n;
                }
                if f.is_async {
                    deliver(c, SW_CARD, EV_IOE);
                }
                c.regs.r[V0] = n as u32;
                true
            }
            0x36 => {
                let fd = a0 as usize;
                if self.files.get(fd).is_some_and(Option::is_some) {
                    self.files[fd] = None;
                    c.regs.r[V0] = fd as u32;
                    true
                } else {
                    false
                }
            }
            0x41 => {
                let Some((port, _)) = bu_path(c, a0) else {
                    return false;
                };
                let ok = self.ports[port].is_some();
                if ok {
                    self.ports[port] = Some(formatted());
                }
                deliver(c, HW_CARD, if ok { EV_IOE } else { EV_TIMEOUT });
                c.regs.r[V0] = u32::from(ok);
                true
            }
            0x42 => {
                let Some((port, pattern)) = bu_path(c, a0) else {
                    return false;
                };
                self.scan_port = port;
                self.scan = self.ports[port]
                    .as_ref()
                    .map(|card| {
                        (1..=BLOCKS)
                            .filter(|&b| frame_state(card, b) == 0x51)
                            .filter(|&b| matches(&pattern, &frame_name(card, b)))
                            .collect()
                    })
                    .unwrap_or_default();
                c.regs.r[V0] = self.next_entry(c, a1);
                true
            }
            0x43 => {
                if self.ports[self.scan_port].is_none() {
                    return false;
                }
                c.regs.r[V0] = self.next_entry(c, a0);
                true
            }
            0x45 => {
                let Some((port, name)) = bu_path(c, a0) else {
                    return false;
                };
                let found = self.ports[port].as_mut().and_then(|card| {
                    let first = find(card, &name)?;
                    for b in chain(card, first) {
                        let f = b * FRAME;
                        let st = card[f];
                        card[f] = st + 0x50;
                        seal(card, b);
                    }
                    Some(())
                });
                c.regs.r[V0] = u32::from(found.is_some());
                true
            }
            _ => false,
        }
    }

    fn with_file(&mut self, c: &mut Cpu, fd: u32, f: impl FnOnce(usize, &mut Open) -> u32) -> bool {
        match self.files.get_mut(fd as usize) {
            Some(Some(o)) => {
                c.regs.r[V0] = f(fd as usize, o);
                true
            }
            _ => false,
        }
    }

    fn open(&mut self, port: usize, name: &str, mode: u32) -> Option<usize> {
        let card = self.ports.get_mut(port)?.as_mut()?;
        let first = match find(card, name) {
            Some(b) if mode & 0x200 == 0 => b,
            Some(_) => return None,
            None if mode & 0x200 != 0 => create(card, name, ((mode >> 16) as usize).max(1))?,
            None => return None,
        };
        let fd = (2..self.files.len()).find(|&i| self.files[i].is_none())?;
        self.files[fd] = Some(Open {
            port,
            first,
            pos: 0,
            is_async: mode & 0x8000 != 0,
        });
        Some(fd)
    }

    /// Fill the caller's `DIRENTRY` (`name[20]`, `attr`, `size`, `next`,
    /// `head`, `system[4]`) with the scan's next file; its address, or `0`.
    fn next_entry(&mut self, c: &mut Cpu, dirent: u32) -> u32 {
        let Some(card) = self.ports[self.scan_port].as_ref() else {
            return 0;
        };
        if self.scan.is_empty() {
            return 0;
        }
        let b = self.scan.remove(0);
        let name = frame_name(card, b);
        for i in 0..0x28u32 {
            c.mem.wr8(dirent + i, 0);
        }
        for (i, ch) in name.bytes().take(0x13).enumerate() {
            c.mem.wr8(dirent + i as u32, ch);
        }
        let f = b * FRAME;
        let size = u32::from_le_bytes([card[f + 4], card[f + 5], card[f + 6], card[f + 7]]);
        c.mem.wr32(dirent + 0x14, 0x50);
        c.mem.wr32(dirent + 0x18, size);
        c.mem.wr32(dirent + 0x20, b as u32);
        dirent
    }
}

/// `_card_info`'s channel: `0x00` port 1, `0x10` port 2.
fn port_of_channel(ch: u32) -> usize {
    usize::from(ch & 0x10 != 0)
}

/// `buPS:NAME` at `addr`: the port (`P` = `0` or `1`) and the name.
fn bu_path(c: &mut Cpu, addr: u32) -> Option<(usize, String)> {
    let mut s = String::new();
    for i in 0..64u32 {
        match c.mem.rd8(addr.wrapping_add(i)) {
            0 => break,
            b => s.push(b as char),
        }
    }
    let rest = s.strip_prefix("bu")?;
    let port = match rest.as_bytes().first()? {
        b'0' => 0,
        b'1' => 1,
        _ => return None,
    };
    let name = rest.split_once(':')?.1.to_string();
    Some((port, name))
}

fn frame_state(card: &[u8], b: usize) -> u8 {
    card[b * FRAME]
}

fn frame_name(card: &[u8], b: usize) -> String {
    let f = b * FRAME + 0xA;
    card[f..f + 21]
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as char)
        .collect()
}

fn find(card: &[u8], name: &str) -> Option<usize> {
    (1..=BLOCKS).find(|&b| frame_state(card, b) == 0x51 && frame_name(card, b) == name)
}

fn chain(card: &[u8], first: usize) -> Vec<usize> {
    let mut out = vec![first];
    let mut b = first;
    while out.len() < BLOCKS {
        let f = b * FRAME + 8;
        let next = u16::from_le_bytes([card[f], card[f + 1]]);
        if next == 0xFFFF {
            break;
        }
        b = usize::from(next) + 1;
        if !(1..=BLOCKS).contains(&b) {
            break;
        }
        out.push(b);
    }
    out
}

fn file_offset(card: &[u8], first: usize, pos: usize) -> Option<usize> {
    let blocks = chain(card, first);
    let b = *blocks.get(pos / BLOCK)?;
    Some(b * BLOCK + pos % BLOCK)
}

fn create(card: &mut [u8], name: &str, blocks: usize) -> Option<usize> {
    let free: Vec<usize> = (1..=BLOCKS)
        .filter(|&b| (0xA0..=0xA3).contains(&frame_state(card, b)))
        .take(blocks)
        .collect();
    if free.len() < blocks {
        return None;
    }
    for (i, &b) in free.iter().enumerate() {
        let f = b * FRAME;
        card[f..f + FRAME].fill(0);
        let state: u32 = match (i, blocks) {
            (0, _) => 0x51,
            (i, n) if i + 1 == n => 0x53,
            _ => 0x52,
        };
        card[f..f + 4].copy_from_slice(&state.to_le_bytes());
        if i == 0 {
            card[f + 4..f + 8].copy_from_slice(&((blocks * BLOCK) as u32).to_le_bytes());
            for (k, ch) in name.bytes().take(20).enumerate() {
                card[f + 0xA + k] = ch;
            }
        }
        let next = free.get(i + 1).map_or(0xFFFF, |&n| (n - 1) as u16);
        card[f + 8..f + 10].copy_from_slice(&next.to_le_bytes());
        seal(card, b);
        card[b * BLOCK..(b + 1) * BLOCK].fill(0);
    }
    Some(free[0])
}

/// `*` matches the rest, `?` one character.
fn matches(pattern: &str, name: &str) -> bool {
    let (p, n) = (pattern.as_bytes(), name.as_bytes());
    let mut i = 0;
    while i < p.len() {
        match p[i] {
            b'*' => return true,
            b'?' if i < n.len() => {}
            c if i < n.len() && n[i] == c => {}
            _ => return false,
        }
        i += 1;
    }
    i == n.len()
}

/// Mark the enabled event of `class` / `spec` ready, as `DeliverEvent`
/// does: the BIOS's control-block table is at `[0x80000120]`, its size at
/// `[0x80000124]`, `0x1C` bytes a block (`class`, `status`, `spec`, `mode`,
/// handler).
fn deliver(c: &mut Cpu, class: u32, spec: u32) {
    let (table, size) = (c.mem.rd32(0x8000_0120), c.mem.rd32(0x8000_0124));
    for i in 0..(size / 0x1C).min(64) {
        let e = table + i * 0x1C;
        if c.mem.rd32(e) == class && c.mem.rd32(e + 8) == spec && c.mem.rd32(e + 4) == 0x2000 {
            c.mem.wr32(e + 4, 0x4000);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_created_file_reads_back_through_its_chain() {
        let mut card = formatted();
        let first = create(&mut card, "BASCUS-94254LEGAIA0", 2).unwrap();
        assert_eq!(find(&card, "BASCUS-94254LEGAIA0"), Some(first));
        assert_eq!(chain(&card, first).len(), 2);
        let at = file_offset(&card, first, BLOCK + 5).unwrap();
        assert_eq!(at, chain(&card, first)[1] * BLOCK + 5);
        assert!(matches("BASCUS-94254*", "BASCUS-94254LEGAIA0"));
        assert!(matches("BASCUS-9425?LEGAIA0", "BASCUS-94254LEGAIA0"));
        assert!(!matches("BASLUS*", "BASCUS-94254LEGAIA0"));
        // Every directory frame keeps its checksum.
        for b in 0..=BLOCKS {
            let f = b * FRAME;
            assert_eq!(
                card[f..f + 0x80].iter().fold(0, |a, x| a ^ x),
                0,
                "frame {b}"
            );
        }
    }

    #[test]
    fn the_stand_in_answers_the_card_probe() {
        let mut cpu = Cpu::new();
        // One enabled SwCARD IOE and one TIMOUT control block.
        cpu.mem.wr32(0x8000_0120, 0x8000_E000);
        cpu.mem.wr32(0x8000_0124, 0x1C * 2);
        for (i, spec) in [EV_IOE, EV_TIMEOUT].into_iter().enumerate() {
            let e = 0x8000_E000 + i as u32 * 0x1C;
            cpu.mem.wr32(e, SW_CARD);
            cpu.mem.wr32(e + 4, 0x2000);
            cpu.mem.wr32(e + 8, spec);
        }
        let mut s = CardStandIn::blank_in_port_1();
        cpu.regs.r[T1] = 0xAB;
        cpu.regs.r[A0] = 0x00;
        assert!(s.a0(&mut cpu));
        assert_eq!(cpu.mem.rd32(0x8000_E000 + 4), 0x4000, "port 1: IOE");
        cpu.regs.r[A0] = 0x10;
        assert!(s.a0(&mut cpu));
        assert_eq!(
            cpu.mem.rd32(0x8000_E000 + 0x1C + 4),
            0x4000,
            "port 2: TIMOUT"
        );
        cpu.regs.r[T1] = 0x17;
        assert!(!s.a0(&mut cpu), "other calls run as they are");
    }
}
