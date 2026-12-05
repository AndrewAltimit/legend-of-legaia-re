//! A console's CPU clock beside the interpreter's PCSX-Redux one.
//!
//! [`crate::Memory::clock`] charges PCSX-Redux's interpreter scale: two
//! cycles an instruction and one a data access, whatever the region. A
//! console runs the same code out of the R3000's 4 KiB instruction cache, so
//! a cached instruction costs one cycle and the time goes to cache-line fills
//! and to main-RAM loads instead. Mednafen (`1.29.0`, `psx/cpu.cpp`,
//! `psx/psx.cpp`) models exactly those terms, from timings measured on the
//! console; this clock follows that model so a routine's cost can be read on
//! a console's scale without an emulator run:
//!
//! - **Fetch.** A direct-mapped cache of 256 four-word lines, tagged by the
//!   full address. A miss in the cached segments (`< 0xA000_0000`) fills the
//!   line from the missed word to its end at three cycles plus one a word; an
//!   uncached fetch costs four. Every miss cancels a pending load's overlap.
//! - **Issue.** One cycle an instruction, unless a main-RAM load issued
//!   before it is still in flight: its cycles absorb the instruction's.
//! - **Loads.** A scratchpad load costs nothing more. A main-RAM load costs
//!   three cycles plus two (`lwc2` one) up front, which the instructions after
//!   it absorb until one reads (or writes) the loaded register, and two more
//!   when the instruction before it was not itself a load. Stores cost
//!   nothing (the write buffer).
//! - **Multiply / divide.** `mfhi` / `mflo` wait for the unit: `37` cycles a
//!   divide, `7`, `10` or `14` a multiply by the leading bits of `rs`.
//!
//! I/O-port and BIOS reads are not priced (no routine measured here reaches
//! them), and neither is the GTE's latency.

/// No load pending in the delay slot (Mednafen's `LDWhich = 0x20`).
const NO_LOAD: usize = 0x20;

#[derive(Clone)]
pub struct ConsoleClock {
    /// Cycles since the clock was built.
    pub cycles: u64,
    /// Instruction-cache tags, one a word: the word's address when valid.
    tags: Vec<u32>,
    /// Cycles of an in-flight load each register still absorbs (index `32`
    /// is the "no load" slot).
    absorb: [u8; 33],
    /// The register the absorb test reads.
    absorb_which: usize,
    /// The load in the delay slot and the cycles it carries.
    ld_which: usize,
    ld_absorb: u8,
    /// The register the last delay-slot write landed on ([`NO_LOAD`] after
    /// an instruction that loaded nothing).
    read_fudge: usize,
    /// The cycle the multiply / divide unit finishes.
    muldiv_done: u64,
    /// Instruction-cache misses, for a reader of the fill share.
    pub misses: u64,
}

impl Default for ConsoleClock {
    fn default() -> Self {
        Self {
            cycles: 0,
            // Bit 1 set: no word valid.
            tags: vec![2; 1024],
            absorb: [0; 33],
            absorb_which: 0,
            ld_which: NO_LOAD,
            ld_absorb: 0,
            read_fudge: 0,
            muldiv_done: 0,
            misses: 0,
        }
    }
}

fn is_scratch(addr: u32) -> bool {
    let phys = addr & 0x1FFF_FFFF;
    (0x1F80_0000..0x1F80_0400).contains(&phys)
}

fn is_ram(addr: u32) -> bool {
    addr < 0xC000_0000 && (addr & 0x1FFF_FFFF) < 0x80_0000
}

impl ConsoleClock {
    pub fn new() -> Self {
        Self::default()
    }

    /// Forget the cache's contents (a cold start).
    pub fn flush(&mut self) {
        self.tags.iter_mut().for_each(|t| *t = 2);
    }

    fn fetch(&mut self, pc: u32) {
        let i = ((pc & 0xFFC) >> 2) as usize;
        if self.tags[i] == pc {
            return;
        }
        self.misses += 1;
        self.absorb[self.absorb_which] = 0;
        self.absorb_which = 0;
        if pc >= 0xA000_0000 {
            self.cycles += 4;
            return;
        }
        let base = pc & !0xF;
        let line = ((base & 0xFF0) >> 2) as usize;
        for k in 0..4 {
            self.tags[line + k] = (base + 4 * k as u32) | 2;
        }
        self.cycles += 3;
        for k in ((pc & 0xC) >> 2) as usize..4 {
            self.cycles += 1;
            self.tags[line + k] = base + 4 * k as u32;
        }
    }

    fn dep(&mut self, r: usize) {
        if r != 0 {
            self.absorb[r] = 0;
        }
    }

    /// The delay slot's write lands.
    fn do_lds(&mut self) {
        self.absorb[self.ld_which] = self.ld_absorb;
        self.read_fudge = self.ld_which;
        self.absorb_which |= self.ld_which & 0x1F;
        self.ld_which = NO_LOAD;
    }

    fn read(&mut self, addr: u32, lwc: bool) {
        self.absorb[self.absorb_which] = 0;
        self.absorb_which = 0;
        if is_scratch(addr) {
            self.ld_absorb = 0;
            return;
        }
        self.cycles += ((self.read_fudge >> 4) & 2) as u64;
        let mut c = if is_ram(addr) { 3 } else { 0 };
        c += if lwc { 1 } else { 2 };
        self.cycles += c;
        self.ld_absorb = c as u8;
    }

    fn wait_muldiv(&mut self) {
        let now = self.cycles;
        if now < self.muldiv_done {
            if now + 1 == self.muldiv_done {
                self.muldiv_done -= 1;
            } else {
                while self.cycles < self.muldiv_done {
                    if self.absorb[self.absorb_which] > 0 {
                        self.absorb[self.absorb_which] -= 1;
                    }
                    self.cycles += 1;
                }
            }
        }
    }

    /// Charge the instruction `w` at `pc`, with the register file as it
    /// stands before the instruction runs.
    pub fn charge(&mut self, pc: u32, w: u32, r: &[u32; 32]) {
        self.fetch(pc);
        if self.absorb[self.absorb_which] > 0 {
            self.absorb[self.absorb_which] -= 1;
        } else {
            self.cycles += 1;
        }
        let op = w >> 26;
        let rs = ((w >> 21) & 31) as usize;
        let rt = ((w >> 16) & 31) as usize;
        let rd = ((w >> 11) & 31) as usize;
        let ea = r[rs].wrapping_add((w & 0xFFFF) as u16 as i16 as i32 as u32);
        match op {
            0 => {
                let f = w & 0x3F;
                match f {
                    // Shifts by an immediate.
                    0x00 | 0x02 | 0x03 => {
                        self.dep(rt);
                        self.dep(rd);
                        self.do_lds();
                    }
                    0x08 => {
                        self.dep(rs);
                        self.do_lds();
                    }
                    0x09 => {
                        self.dep(rs);
                        self.dep(rd);
                        self.do_lds();
                    }
                    0x10 | 0x12 => {
                        self.dep(rd);
                        self.do_lds();
                        self.wait_muldiv();
                    }
                    0x11 | 0x13 => {
                        self.dep(rs);
                        self.do_lds();
                    }
                    0x18 | 0x19 => {
                        self.dep(rs);
                        self.dep(rt);
                        let v = if f == 0x18 {
                            r[rs] ^ ((r[rs] as i32 >> 31) as u32)
                        } else {
                            r[rs]
                        };
                        let lz = (v | 0x400).leading_zeros();
                        let t = 7 + if lz < 12 { 4 } else { 0 } + if lz < 21 { 3 } else { 0 };
                        self.muldiv_done = self.cycles + t;
                        self.do_lds();
                    }
                    0x1A | 0x1B => {
                        self.dep(rs);
                        self.dep(rt);
                        self.muldiv_done = self.cycles + 37;
                        self.do_lds();
                    }
                    _ => {
                        self.dep(rs);
                        self.dep(rt);
                        self.dep(rd);
                        self.do_lds();
                    }
                }
            }
            // regimm branches, blez / bgtz.
            0x01 | 0x06 | 0x07 => {
                self.dep(rs);
                if op == 0x01 && rt & 0x10 != 0 {
                    self.dep(31);
                }
                self.do_lds();
            }
            0x02 => self.do_lds(),
            0x03 => {
                self.dep(31);
                self.do_lds();
            }
            0x04 | 0x05 => {
                self.dep(rs);
                self.dep(rt);
                self.do_lds();
            }
            0x08..=0x0E => {
                self.dep(rs);
                self.dep(rt);
                self.do_lds();
            }
            0x0F => {
                self.dep(rt);
                self.do_lds();
            }
            // lb lh lw lbu lhu
            0x20 | 0x21 | 0x23 | 0x24 | 0x25 => {
                self.dep(rs);
                if self.ld_which == rt {
                    self.ld_which = 0;
                }
                self.do_lds();
                self.ld_which = rt;
                self.read(ea, false);
            }
            // lwl lwr
            0x22 | 0x26 => {
                self.dep(rs);
                if self.ld_which == rt {
                    self.read_fudge = 0;
                } else {
                    self.do_lds();
                }
                self.ld_which = rt;
                self.read(ea & !3, false);
            }
            // sb sh sw swl swr
            0x28..=0x2B | 0x2E => {
                self.dep(rs);
                self.dep(rt);
                self.do_lds();
            }
            0x32 => {
                self.do_lds();
                self.read(ea, true);
            }
            _ => self.do_lds(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cached_loop_runs_a_cycle_an_instruction() {
        let mut c = ConsoleClock::new();
        let r = [0u32; 32];
        // Four `addiu`s in one line: the first fills it (3 + 4), then each
        // issues in a cycle.
        for _ in 0..10 {
            for k in 0..4 {
                c.charge(0x8001_0000 + 4 * k, 0x2402_0001, &r);
            }
        }
        assert_eq!(c.cycles, 7 + 40);
        assert_eq!(c.misses, 1);
    }

    #[test]
    fn a_ram_load_is_absorbed_until_its_register_is_read() {
        let mut r = [0u32; 32];
        r[4] = 0x8010_0000;
        let mut c = ConsoleClock::new();
        // Warm the line.
        for k in 0..4 {
            c.charge(0x8001_0000 + 4 * k, 0, &r);
        }
        let t0 = c.cycles;
        // lw v0, 0(a0); nop; nop; addu v1, v0, v0
        c.charge(0x8001_0000, 0x8C82_0000, &r);
        c.charge(0x8001_0004, 0, &r);
        c.charge(0x8001_0008, 0, &r);
        c.charge(0x8001_000C, 0x0042_1821, &r);
        // 1 issue + 2 fudge + 5 in flight up front; the delay-slot nop issues
        // in its own cycle, then the load lands and the next nop and the add
        // ride inside its five.
        assert_eq!(c.cycles - t0, 1 + 2 + 5 + 1);
        let t1 = c.cycles;
        // A scratchpad load: no extra.
        r[4] = 0x1F80_0000;
        c.charge(0x8001_0000, 0x8C82_0000, &r);
        assert_eq!(c.cycles - t1, 1);
    }
}
