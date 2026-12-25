//! DJW, the multi-table Huffman code `xdelta3` packs a patch's sections with
//! unless told otherwise. Used by [`crate::vcdiff`] alone.
//!
//! A packed section, least significant bit of each byte first and every
//! number most significant bit first:
//!
//! ```text
//! 3 bits        number of code tables - 1
//! 5 bits        sector size / 5 - 1          (only with 2+ tables)
//! 4 bits        n: how many extra length codes are listed
//! (7 + n) x 4   lengths of the codes that spell code lengths
//! ...           256 code lengths per table, run-length + move-to-front coded
//! (t + 1) x 3   lengths of the codes that name a table   (only with 2+)
//! ...           one table per sector, coded the same way  (only with 2+)
//! ...           the bytes, each sector through its own table
//! ```

/// Longest code of a byte.
const MAX_LEN: usize = 20;
const BYTES: usize = 256;
/// Length codes: two run symbols, then lengths 1 to [`MAX_LEN`].
const LENGTH_CODES: usize = MAX_LEN + 2;
/// The order lengths start in for the move-to-front coding. A patch lists
/// the first seven length codes always and the rest on demand.
const LENGTH_ORDER: [u8; LENGTH_CODES - 1] = [
    0, 4, 5, 6, 7, 8, 9, 10, 3, 11, 2, 12, 13, 1, 14, 15, 16, 17, 18, 19, 20,
];
const ALWAYS_LISTED: usize = 7;

struct Bits<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn bit(&mut self) -> Option<u32> {
        let byte = *self.bytes.get(self.at / 8)?;
        let bit = (byte >> (self.at % 8)) & 1;
        self.at += 1;
        Some(u32::from(bit))
    }

    fn number(&mut self, bits: u32) -> Option<usize> {
        let mut v = 0;
        for _ in 0..bits {
            v = (v << 1) | self.bit()?;
        }
        Some(v as usize)
    }
}

/// A canonical prefix code: per length, the first code, how many there are
/// and where their symbols start.
struct Code {
    first: [u32; MAX_LEN + 1],
    count: [u32; MAX_LEN + 1],
    start: [usize; MAX_LEN + 1],
    symbols: Vec<u8>,
}

impl Code {
    fn new(lengths: &[u8]) -> Option<Self> {
        let mut count = [0u32; MAX_LEN + 1];
        for &l in lengths {
            *count.get_mut(usize::from(l))? += 1;
        }
        count[0] = 0;
        let (mut first, mut start) = ([0u32; MAX_LEN + 1], [0usize; MAX_LEN + 1]);
        for l in 1..=MAX_LEN {
            first[l] = (first[l - 1] + count[l - 1]) << 1;
            start[l] = start[l - 1] + count[l - 1] as usize;
        }
        let mut symbols = Vec::with_capacity(lengths.len());
        for l in 1..=MAX_LEN {
            symbols.extend(
                (0..lengths.len())
                    .filter(|&s| usize::from(lengths[s]) == l)
                    .map(|s| s as u8),
            );
        }
        Some(Self {
            first,
            count,
            start,
            symbols,
        })
    }

    fn read(&self, bits: &mut Bits<'_>) -> Option<u8> {
        let mut code = 0u32;
        for l in 1..=MAX_LEN {
            code = (code << 1) | bits.bit()?;
            if let Some(n) = code.checked_sub(self.first[l])
                && n < self.count[l]
            {
                return self.symbols.get(self.start[l] + n as usize).copied();
            }
        }
        None
    }
}

/// `n` values spelled as runs of the latest value (symbols 0 and 1, the
/// digits of the run's length in bijective base 2) and move-to-front
/// positions (the symbols above). With `skip`, a value whose counterpart
/// `skip` places back is zero is zero itself and is not spelled.
fn values(
    bits: &mut Bits<'_>,
    code: &Code,
    order: &mut [u8],
    n: usize,
    skip: Option<usize>,
) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::with_capacity(n);
    let (mut run, mut digit, mut moved) = (0usize, 0u32, None);
    while out.len() < n {
        if skip.is_some_and(|s| out.len() >= s && out[out.len() - s] == 0) {
            out.push(0);
        } else if run > 0 {
            out.push(order[0]);
            run -= 1;
        } else if let Some(i) = moved.take() {
            order.get_mut(..=i)?.rotate_right(1);
            out.push(order[0]);
        } else {
            match code.read(bits)? {
                s @ (0 | 1) => {
                    run = (usize::from(s) + 1).checked_shl(digit).filter(|r| *r > 0)?;
                    digit += 1;
                }
                s => {
                    moved = Some(usize::from(s) - 1);
                    digit = 0;
                }
            }
        }
    }
    (run == 0).then_some(out)
}

/// Unpack the section `packed` into its `size` bytes; `None` when it is not
/// one.
pub(crate) fn decode(packed: &[u8], size: usize) -> Option<Vec<u8>> {
    // A byte is at least one bit, so a larger size is not one to make room for.
    if size == 0 || size > packed.len().saturating_mul(8) {
        return None;
    }
    let bits = &mut Bits {
        bytes: packed,
        at: 0,
    };
    let tables = bits.number(3)? + 1;
    let sector = if tables > 1 {
        (bits.number(5)? + 1) * 5
    } else {
        size
    };
    let mut lengths = [0u8; LENGTH_CODES];
    let listed = bits.number(4)? + ALWAYS_LISTED;
    for l in lengths.get_mut(..listed)? {
        *l = bits.number(4)? as u8;
    }
    let length_code = Code::new(&lengths)?;
    let mut order = LENGTH_ORDER;
    let all = values(bits, &length_code, &mut order, BYTES * tables, Some(BYTES))?;
    let codes = all
        .chunks(BYTES)
        .map(Code::new)
        .collect::<Option<Vec<_>>>()?;
    let chosen = if tables > 1 {
        let mut lengths = vec![0u8; tables + 1];
        for l in &mut lengths {
            *l = bits.number(3)? as u8;
        }
        let mut order: Vec<u8> = (0..=tables as u8).collect();
        let code = Code::new(&lengths)?;
        values(bits, &code, &mut order, size.div_ceil(sector), None)?
    } else {
        vec![0]
    };
    let mut out = Vec::with_capacity(size);
    for table in chosen {
        let code = codes.get(usize::from(table))?;
        for _ in 0..sector.min(size - out.len()) {
            out.push(code.read(bits)?);
        }
    }
    Some(out)
}
