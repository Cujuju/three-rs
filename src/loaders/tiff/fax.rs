//! `_decodeG2()`, `_decodeG3()` and `_decodeG4()` of UTIF: the CCITT codes of
//! black and white images. A set bit is black.

use std::collections::HashMap;
use std::sync::OnceLock;

/// Runs of 0 to 63.
const WHITE: &str = "00110101,000111,0111,1000,1011,1100,1110,1111,10011,10100,00111,01000,\
001000,000011,110100,110101,101010,101011,0100111,0001100,0001000,0010111,0000011,0000100,\
0101000,0101011,0010011,0100100,0011000,00000010,00000011,00011010,00011011,00010010,00010011,\
00010100,00010101,00010110,00010111,00101000,00101001,00101010,00101011,00101100,00101101,\
00000100,00000101,00001010,00001011,01010010,01010011,01010100,01010101,00100100,00100101,\
01011000,01011001,01011010,01011011,01001010,01001011,00110010,00110011,00110100";
const BLACK: &str = "0000110111,010,11,10,011,0011,0010,00011,000101,000100,0000100,0000101,\
0000111,00000100,00000111,000011000,0000010111,0000011000,0000001000,00001100111,00001101000,\
00001101100,00000110111,00000101000,00000010111,00000011000,000011001010,000011001011,\
000011001100,000011001101,000001101000,000001101001,000001101010,000001101011,000011010010,\
000011010011,000011010100,000011010101,000011010110,000011010111,000001101100,000001101101,\
000011011010,000011011011,000001010100,000001010101,000001010110,000001010111,000001100100,\
000001100101,000001010010,000001010011,000000100100,000000110111,000000111000,000000100111,\
000000101000,000001011000,000001011001,000000101011,000000101100,000001011010,000001100110,\
000001100111";
/// Multiples of 64, from 64, and the longer ones both colours share.
const WHITE_LONG: &str = "11011,10010,010111,0110111,00110110,00110111,01100100,01100101,\
01101000,01100111,011001100,011001101,011010010,011010011,011010100,011010101,011010110,\
011010111,011011000,011011001,011011010,011011011,010011000,010011001,010011010,011000,010011011";
const BLACK_LONG: &str = "0000001111,000011001000,000011001001,000001011011,000000110011,\
000000110100,000000110101,0000001101100,0000001101101,0000001001010,0000001001011,0000001001100,\
0000001001101,0000001110010,0000001110011,0000001110100,0000001110101,0000001110110,0000001110111,\
0000001010010,0000001010011,0000001010100,0000001010101,0000001011010,0000001011011,0000001100100,\
0000001100101";
const SHARED_LONG: &str = "00000001000,00000001100,00000001101,000000010010,000000010011,\
000000010100,000000010101,000000010110,000000010111,000000011100,000000011101,000000011110,\
000000011111";
/// A run this long or longer is followed by another of its colour.
const LONG_RUN: usize = 64;
const FIRST_SHARED_LONG: usize = 1792;

/// Bits read since the last code: how many, and their value.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
struct Word {
    length: u32,
    bits: u32,
}

impl Word {
    fn push(&mut self, bit: u8) {
        self.length += 1;
        self.bits = self.bits << 1 | u32::from(bit);
    }

    fn is(self, length: u32, bits: u32) -> bool {
        self == Self { length, bits }
    }

    /// Eleven zeros and a one, after any fill.
    fn ends_line(self) -> bool {
        self.length >= 12 && self.bits & 0xfff == 1
    }
}

/// `_lens`: the run each white and each black code stands for.
fn runs() -> &'static [HashMap<Word, usize>; 2] {
    static RUNS: OnceLock<[HashMap<Word, usize>; 2]> = OnceLock::new();
    RUNS.get_or_init(|| {
        [(WHITE, WHITE_LONG), (BLACK, BLACK_LONG)].map(|(short, long)| {
            let mut runs = HashMap::new();
            let shared = (SHARED_LONG, FIRST_SHARED_LONG, LONG_RUN);
            for (codes, first, step) in [(short, 0, 1), (long, LONG_RUN, LONG_RUN), shared] {
                for (index, code) in codes.split(',').enumerate() {
                    let mut word = Word::default();
                    code.bytes().for_each(|digit| word.push(digit - b'0'));
                    runs.insert(word, first + index * step);
                }
            }
            runs
        })
    })
}

struct Bits<'a> {
    data: &'a [u8],
    position: usize,
    /// `FillOrder` 2: least significant bit first.
    reversed: bool,
}

impl Iterator for Bits<'_> {
    type Item = u8;
    fn next(&mut self) -> Option<u8> {
        let byte = *self.data.get(self.position / 8)?;
        let bit = self.position % 8;
        self.position += 1;
        Some(byte >> if self.reversed { bit } else { 7 - bit } & 1)
    }
}

/// A line being decoded, one byte a texel, and the one above it.
struct Lines<'a> {
    out: &'a mut [u8],
    columns: usize,
    line: Vec<u8>,
    colour: u8,
    /// Where the line above changes colour, and to what.
    changes: Vec<(usize, u8)>,
}

impl<'a> Lines<'a> {
    /// `out` must be zeroed.
    fn new(out: &'a mut [u8], columns: usize) -> Self {
        Self {
            out,
            columns,
            line: Vec::with_capacity(columns),
            colour: 0,
            changes: vec![(columns, 0), (columns, 1)],
        }
    }

    /// `_addNtimes()`, no further than the line's end.
    fn add(&mut self, run: usize) {
        let end = (self.line.len() + run).min(self.columns);
        self.line.resize(end, self.colour);
    }

    fn is_full(&self) -> bool {
        self.line.len() == self.columns
    }

    fn flip(&mut self) {
        self.colour = 1 - self.colour;
    }

    /// `_writeBits()` and `_makeDiff()`: stores the line as row `y`.
    fn finish(&mut self, y: usize) {
        let row = self.columns.div_ceil(8);
        if let Some(out) = self.out.chunks_exact_mut(row).nth(y) {
            for (x, bit) in self.line.iter().enumerate() {
                out[x / 8] |= bit << (7 - x % 8);
            }
        }
        self.changes.clear();
        let mut last = 0;
        for (x, colour) in self.line.iter().enumerate() {
            if *colour != last {
                self.changes.push((x, *colour));
                last = *colour;
            }
        }
        let end = self.line.len();
        self.changes.extend([(end, 0), (end, 1)]);
        self.line.clear();
        self.colour = 0;
    }

    /// `_findDiff()`: where the line above next changes to `colour`.
    fn change(&self, from: usize, colour: u8) -> usize {
        let mut changes = self.changes.iter();
        let found = changes.find(|(x, c)| *x >= from && *c == colour);
        found.map_or(self.columns, |(x, _)| *x)
    }
}

/// What a two-dimensional code has left to read.
#[derive(Default)]
struct TwoDimensional {
    /// Runs still to come of a horizontal mode code.
    horizontal: u8,
    /// The length of the long runs read so far.
    run: usize,
}

impl TwoDimensional {
    /// Reads `word`, if it is a code by now, into `lines`.
    fn step(&mut self, word: &mut Word, lines: &mut Lines) {
        if self.horizontal > 0 {
            if let Some(run) = runs()[usize::from(lines.colour)].get(word) {
                *word = Word::default();
                self.run += run;
                if *run < LONG_RUN {
                    lines.add(self.run);
                    lines.flip();
                    self.run = 0;
                    self.horizontal -= 1;
                }
            }
            return;
        }
        let at = lines.line.len();
        let above = lines.change(at + usize::from(at > 0), 1 - lines.colour);
        if word.is(4, 0b0001) {
            let end = lines.change(above, lines.colour);
            lines.add(end - at);
        } else if word.is(3, 0b001) {
            self.horizontal = 2;
        } else {
            let offset = match (word.length, word.bits) {
                (1, 1) => 0,
                (3, 0b011) => 1,
                (6, 0b000011) => 2,
                (7, 0b0000011) => 3,
                (3, 0b010) => -1,
                (6, 0b000010) => -2,
                (7, 0b0000010) => -3,
                _ => return,
            };
            let end = above.saturating_add_signed(offset);
            lines.add(end.saturating_sub(at));
            lines.flip();
        }
        *word = Word::default();
    }
}

pub(super) fn group4(data: &[u8], reversed: bool, out: &mut [u8], columns: usize) {
    let bits = Bits {
        data,
        position: 0,
        reversed,
    };
    let mut lines = Lines::new(out, columns);
    let mut word = Word::default();
    let mut mode = TwoDimensional::default();
    let mut y = 0;
    for bit in bits {
        word.push(bit);
        mode.step(&mut word, &mut lines);
        if lines.is_full() && mode.horizontal == 0 {
            lines.finish(y);
            y += 1;
        }
    }
}

pub(super) fn group2(data: &[u8], reversed: bool, out: &mut [u8], columns: usize) {
    let mut bits = Bits {
        data,
        position: 0,
        reversed,
    };
    let mut lines = Lines::new(out, columns);
    let mut word = Word::default();
    let mut y = 0;
    while let Some(bit) = bits.next() {
        word.push(bit);
        let Some(&run) = runs()[usize::from(lines.colour)].get(&word) else {
            continue;
        };
        word = Word::default();
        lines.add(run);
        if run < LONG_RUN {
            lines.flip();
        }
        if lines.is_full() {
            lines.finish(y);
            y += 1;
            // Lines start on a byte. A long run is still owed its short one.
            bits.position = bits.position.next_multiple_of(8);
            if run >= LONG_RUN {
                bits.position += 8;
            }
        }
    }
}

pub(super) fn group3(
    data: &[u8],
    reversed: bool,
    out: &mut [u8],
    columns: usize,
    two_dimensional: bool,
) {
    let mut bits = Bits {
        data,
        position: 0,
        reversed,
    };
    let mut lines = Lines::new(out, columns);
    let mut word = Word::default();
    let mut mode = TwoDimensional::default();
    // The first end-of-line code comes before the first line.
    let mut y = None;
    let mut one_dimensional = true;
    let mut run = 0;
    while let Some(bit) = bits.next() {
        word.push(bit);
        if !one_dimensional {
            mode.step(&mut word, &mut lines);
        } else if let Some(length) = runs()[usize::from(lines.colour)].get(&word) {
            word = Word::default();
            run += length;
            if *length < LONG_RUN {
                lines.add(run);
                lines.flip();
                run = 0;
            }
        }
        if word.ends_line() {
            match y {
                Some(y) => lines.finish(y),
                None => lines.finish(usize::MAX),
            }
            if two_dimensional {
                one_dimensional = bits.next() == Some(1);
            }
            word = Word::default();
            mode = TwoDimensional::default();
            run = 0;
            y = Some(y.map_or(0, |y| y + 1));
        }
    }
    if let Some(y) = y.filter(|_| lines.is_full()) {
        lines.finish(y);
    }
}
