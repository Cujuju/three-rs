//! `hufUncompress()` of `EXRLoader.js`: the static Huffman code of PIZ blocks
//! and of DWA's AC coefficients.

use super::error;
use super::reader::Reader;
use crate::error::Error;
use crate::loaders::reserve_within;

/// The symbols: every 16-bit value, and one for a run.
const SYMBOLS: usize = (1 << 16) + 1;
/// Codes up to this long are looked up in one step.
const TABLE_BITS: u32 = 14;
const TABLE_SIZE: usize = 1 << TABLE_BITS;
const LONGEST_CODE: usize = 58;
/// Code lengths from here up are runs of unused symbols.
const SHORT_ZERO_RUN: u64 = 59;
const LONG_ZERO_RUN: u64 = 63;
const SHORTEST_LONG_RUN: u64 = 2 + LONG_ZERO_RUN - SHORT_ZERO_RUN;

/// A symbol's code; a length of 0 is unused.
#[derive(Clone, Copy, Default)]
struct Code {
    length: u32,
    bits: u64,
}

/// What the next [`TABLE_BITS`] bits mean.
#[derive(Clone, Default)]
enum Entry {
    #[default]
    Unused,
    /// A whole code.
    Symbol(u32),
    /// The start of these symbols' longer codes.
    Long(Vec<u32>),
}

/// Bytes, most significant bit first.
struct Bits<'a> {
    data: &'a [u8],
    position: usize,
    bits: u64,
    /// How many of `bits` are still to be read.
    count: u32,
}

impl Bits<'_> {
    /// `getChar()`: zeros past the end.
    fn fill(&mut self) {
        let byte = self.data.get(self.position).copied().unwrap_or(0);
        self.bits = self.bits << 8 | u64::from(byte);
        self.position += 1;
        self.count += 8;
    }

    /// The next `count` bits, which must have been filled.
    fn peek(&self, count: u32) -> u64 {
        (self.bits >> (self.count - count)) & ((1 << count) - 1)
    }

    /// `getBits()`.
    fn take(&mut self, count: u32) -> u64 {
        while self.count < count {
            self.fill();
        }
        let value = self.peek(count);
        self.count -= count;
        value
    }
}

/// `hufUnpackEncTable()` and `hufCanonicalCodeTable()`: the codes of symbols
/// `first` to `last`, and the bytes they took.
fn read_codes(data: &[u8], first: usize, last: usize) -> Result<(Vec<Code>, usize), Error> {
    let mut bits = Bits {
        data,
        position: 0,
        bits: 0,
        count: 0,
    };
    let mut codes = vec![Code::default(); SYMBOLS];
    let mut symbol = first;
    while symbol <= last {
        let run = match bits.take(6) {
            LONG_ZERO_RUN => bits.take(8) + SHORTEST_LONG_RUN,
            length if length >= SHORT_ZERO_RUN => length - SHORT_ZERO_RUN + 2,
            length => {
                codes[symbol].length = length as u32;
                1
            }
        };
        symbol += run as usize;
        if symbol > last + 1 || bits.position > data.len() {
            return Err(error("Something wrong with hufUnpackEncTable"));
        }
    }

    let mut next = [0u64; LONGEST_CODE + 1];
    for code in &codes {
        next[code.length as usize] += 1;
    }
    let mut first_code = 0;
    for next in next[1..].iter_mut().rev() {
        let shorter = (first_code + *next) >> 1;
        *next = first_code;
        first_code = shorter;
    }
    for code in codes.iter_mut().filter(|code| code.length > 0) {
        let next = &mut next[code.length as usize];
        code.bits = *next;
        *next += 1;
    }
    Ok((codes, bits.position))
}

/// `hufBuildDecTable()`.
fn build_table(codes: &[Code]) -> Result<Vec<Entry>, Error> {
    let invalid = || error("Invalid table entry");
    let mut table = vec![Entry::Unused; TABLE_SIZE];
    for (symbol, code) in codes.iter().enumerate() {
        if code.length == 0 {
            continue;
        }
        if code.bits >> code.length != 0 {
            return Err(invalid());
        }
        let symbol = symbol as u32;
        if code.length > TABLE_BITS {
            match &mut table[(code.bits >> (code.length - TABLE_BITS)) as usize] {
                Entry::Long(symbols) => symbols.push(symbol),
                entry @ Entry::Unused => *entry = Entry::Long(vec![symbol]),
                Entry::Symbol(_) => return Err(invalid()),
            }
        } else {
            let spare = TABLE_BITS - code.length;
            let start = (code.bits << spare) as usize;
            for entry in &mut table[start..start + (1 << spare)] {
                if !matches!(entry, Entry::Unused) {
                    return Err(invalid());
                }
                *entry = Entry::Symbol(symbol);
            }
        }
    }
    Ok(table)
}

/// `getCode()`: writes `symbol`, or repeats the last value.
fn emit(
    symbol: u32,
    run: u32,
    bits: &mut Bits,
    out: &mut Vec<u16>,
    limit: usize,
) -> Result<(), Error> {
    let (value, count) = if symbol == run {
        let count = bits.take(8) as usize;
        let last = out.last().copied();
        (last.ok_or_else(|| error("hufDecode issues"))?, count)
    } else {
        // The run symbol is the last one, so the others are 16-bit values.
        (symbol as u16, 1)
    };
    if !reserve_within(out, count, limit) {
        return Err(error("hufDecode issues"));
    }
    out.resize(out.len() + count, value);
    Ok(())
}

/// `hufDecode()`: `bit_count` bits of codes into at most `limit` values.
fn decode(
    codes: &[Code],
    table: &[Entry],
    run: u32,
    data: &[u8],
    bit_count: usize,
    limit: usize,
) -> Result<Vec<u16>, Error> {
    let invalid = || error("hufDecode issues");
    let end = bit_count.div_ceil(8);
    let mut bits = Bits {
        data,
        position: 0,
        bits: 0,
        count: 0,
    };
    let mut out = Vec::new();
    while bits.position < end {
        bits.fill();
        while bits.count >= TABLE_BITS {
            match &table[bits.peek(TABLE_BITS) as usize] {
                Entry::Unused => return Err(invalid()),
                Entry::Symbol(symbol) => {
                    bits.count -= codes[*symbol as usize].length;
                    emit(*symbol, run, &mut bits, &mut out, limit)?;
                }
                Entry::Long(symbols) => {
                    let mut found = None;
                    for symbol in symbols {
                        let code = codes[*symbol as usize];
                        while bits.count < code.length && bits.position < end {
                            bits.fill();
                        }
                        if bits.count >= code.length && bits.peek(code.length) == code.bits {
                            bits.count -= code.length;
                            found = Some(*symbol);
                            break;
                        }
                    }
                    emit(found.ok_or_else(invalid)?, run, &mut bits, &mut out, limit)?;
                }
            }
        }
    }

    // The bits after the last code pad its byte.
    let padding = (end * 8 - bit_count) as u32;
    bits.bits >>= padding;
    bits.count = bits.count.saturating_sub(padding);
    while bits.count > 0 {
        let index = (bits.bits << (TABLE_BITS - bits.count)) as usize & (TABLE_SIZE - 1);
        let Entry::Symbol(symbol) = table[index] else {
            return Err(invalid());
        };
        let length = codes[symbol as usize].length;
        bits.count = bits.count.checked_sub(length).ok_or_else(invalid)?;
        emit(symbol, run, &mut bits, &mut out, limit)?;
    }
    Ok(out)
}

/// `hufUncompress()`: `count` values, zeros where `data` holds fewer.
pub(super) fn uncompress(data: &[u8], count: usize) -> Result<Vec<u16>, Error> {
    let mut reader = Reader::new(data);
    let first = reader.u32()? as usize;
    let last = reader.u32()? as usize;
    reader.u32()?; // the table's size
    let bit_count = reader.u32()? as usize;
    reader.u32()?;
    if first >= SYMBOLS || last >= SYMBOLS {
        return Err(error("Something wrong with HUF_ENCSIZE"));
    }

    let (codes, length) = read_codes(reader.rest(), first, last)?;
    reader.skip(length)?;
    if bit_count.div_ceil(8) > reader.rest().len() {
        return Err(error("Something wrong with hufUncompress"));
    }
    let table = build_table(&codes)?;
    let mut out = decode(&codes, &table, last as u32, reader.rest(), bit_count, count)?;
    let padding = count - out.len();
    if !reserve_within(&mut out, padding, count) {
        return Err(error("Huffman output is too large"));
    }
    out.resize(count, 0);
    Ok(out)
}
