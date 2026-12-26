//! What PCSX-Redux's recompiler charges, where it parts from its interpreter.
//!
//! Both cores charge two cycles an instruction (`Emulator::BIAS`). The
//! interpreter adds one for every data access; the recompiler adds it only
//! where it calls the memory wrappers. A load or store whose base register it
//! knows as a constant goes through a host pointer when the address is RAM,
//! the scratchpad or one of a few I/O registers, and charges nothing
//! (`recompileLoad`, `recSB` / `recSH` / `recSW` in
//! `src/core/DynaRec_aa64/instructions.cc`, `pointerRead` / `pointerWrite` in
//! `src/core/psxmem.cc`). `lwc2`, `swc2`, `lwl`, `lwr`, `swl` and `swr` always
//! call the wrappers. The x64 core keeps the same rule.
//!
//! A register is a constant inside one block: from `lui`, a link, or an
//! immediate or register op whose sources are all constants. A block runs to
//! the delay slot of the first branch or jump, taken or not, or to
//! `MAX_BLOCK_SIZE` instructions (`DynaRecCPU::recompile`).

/// `MAX_BLOCK_SIZE` (`DynaRec_aa64/recompiler.h`).
const MAX_BLOCK_SIZE: u32 = 50;

/// The block the recompiler would be in, as the executed instructions trace
/// it.
#[derive(Debug, Clone, Default)]
pub struct RecompilerBlock {
    /// Registers holding a constant, a bit each (`$zero`'s is implied).
    consts: u32,
    count: u32,
    /// The instruction the block runs on into.
    next_pc: u32,
    /// The next instruction is a delay slot, or the block has ended.
    delay: bool,
    ended: bool,
}

impl RecompilerBlock {
    /// Run the instruction `w` at `pc`: whether its data access, to `ea`, is
    /// one the recompiler charges nothing for.
    pub fn step(&mut self, pc: u32, w: u32, ea: u32) -> bool {
        let slot = std::mem::take(&mut self.delay);
        if !slot && (self.ended || pc != self.next_pc || self.count >= MAX_BLOCK_SIZE) {
            self.consts = 0;
            self.count = 0;
            self.ended = false;
        }
        self.count += 1;
        self.next_pc = pc.wrapping_add(4);

        let (op, rs, rt, rd) = (w >> 26, (w >> 21) & 31, (w >> 16) & 31, (w >> 11) & 31);
        let known = |r: u32| r == 0 || self.consts & (1 << r) != 0;
        let free = known(rs)
            && match op {
                // A load to `$zero` still calls the wrapper.
                0x20 | 0x21 | 0x23 | 0x24 | 0x25 => rt != 0 && direct(ea, false),
                0x28 | 0x29 => direct(ea, false),
                0x2B => direct(ea, true),
                _ => false,
            };
        let dest = match op {
            0 => match w & 0x3F {
                0x00 | 0x02 | 0x03 => Some((rd, known(rt))),
                0x04 | 0x06 | 0x07 | 0x20..=0x27 | 0x2A | 0x2B => {
                    Some((rd, known(rs) && known(rt)))
                }
                0x09 => Some((rd, true)),
                0x10 | 0x12 => Some((rd, false)),
                _ => None,
            },
            0x03 => Some((31, true)),
            0x08..=0x0E => Some((rt, known(rs))),
            0x0F => Some((rt, true)),
            0x20..=0x26 => Some((rt, false)),
            // `mfc0`, `mfc2`, `cfc2`.
            0x10 | 0x12 if rs == 0 || rs == 2 => Some((rt, false)),
            _ => None,
        };
        if let Some((r, constant)) = dest {
            if constant {
                self.consts |= 1 << r;
            } else {
                self.consts &= !(1 << r);
            }
        }
        let branches = matches!(op, 0x01..=0x07) || (op == 0 && matches!(w & 0x3F, 0x08 | 0x09));
        // `syscall`, `break`, `rfe` and the status writes leave the block.
        let leaves = (op == 0 && matches!(w & 0x3F, 0x0C | 0x0D)) || (op == 0x10 && rs >= 4);
        if branches {
            self.delay = true;
            self.ended = true;
        } else if leaves {
            self.ended = true;
        }
        free
    }
}

/// Whether `pointerRead` / `pointerWrite` gives a host pointer for `ea`.
fn direct(ea: u32, word_store: bool) -> bool {
    match super::Region::of(ea) {
        super::Region::Ram | super::Region::Scratch | super::Region::Bios => true,
        super::Region::Io => {
            let r = 0x1F80_0000 | (ea & 0xFFFF);
            word_store && matches!(r, 0x1F80_1074 | 0x1F80_10F0)
                || !word_store && matches!(r, 0x1F80_1070 | 0x1F80_1074 | 0x1F80_10F0 | 0x1F80_10F4)
        }
        super::Region::Other => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `lui` makes a constant, an `addiu` off it keeps it, a load drops it,
    /// and the block's end forgets it.
    #[test]
    fn a_constant_base_is_free_inside_its_block() {
        let mut b = RecompilerBlock::default();
        let ram = 0x8008_0000;
        // lui at,0x8008 ; addiu v1,at,16 ; lw v0,0(v1) ; lw v0,0(v0)
        assert!(!b.step(0x100, 0x3C01_8008, 0));
        assert!(!b.step(0x104, 0x2423_0010, 0));
        assert!(b.step(0x108, 0x8C62_0000, ram));
        assert!(!b.step(0x10C, 0x8C42_0000, ram));
        // lwc2 through a constant base still calls the wrapper.
        assert!(!b.step(0x110, 0xC860_0000, ram));
        // beq ; its delay slot stays in the block ; the next opens another.
        assert!(!b.step(0x114, 0x1000_0004, 0));
        assert!(b.step(0x118, 0x8C62_0000, ram));
        assert!(!b.step(0x11C, 0x8C62_0000, ram));
    }

    #[test]
    fn a_long_run_of_code_opens_a_new_block() {
        let mut b = RecompilerBlock::default();
        b.step(0, 0x3C01_8008, 0);
        for i in 1..50 {
            assert!(b.step(i * 4, 0x8C22_0000, 0x8008_0000));
        }
        assert!(!b.step(200, 0x8C22_0000, 0x8008_0000));
    }
}
