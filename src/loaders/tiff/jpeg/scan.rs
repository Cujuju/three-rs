//! `decodeScan()`: the entropy coded coefficients.

use super::{byte, invalid, next_marker, word, Component, Frame, BLOCK_SIDE, BLOCK_TEXELS, ZIGZAG};
use crate::error::Error;

/// Why a scan ended early.
pub(super) enum Stop {
    Error(Error),
    /// The image has this many lines, not the frame's.
    Height(u16),
    EndOfImage,
}

/// The codes of each length are consecutive numbers.
pub(super) struct Huffman {
    /// Per length: its first code, how many there are, and the first's value.
    lengths: [(usize, usize, usize); 16],
    values: Vec<u8>,
}

impl Huffman {
    pub fn new(counts: &[u8; 16], values: Vec<u8>) -> Self {
        let (mut code, mut value) = (0, 0);
        let lengths = counts.map(|count| {
            let count = usize::from(count);
            let length = (code, count, value);
            code = (code + count) << 1;
            value += count;
            length
        });
        Self { lengths, values }
    }
}

/// Where a refining scan is, among coefficients already nonzero.
#[derive(Default, Clone, Copy, PartialEq)]
enum Refine {
    #[default]
    Code,
    /// Passes over zeros, then reads a code.
    Skip,
    /// Passes over zeros, then sets the new coefficient.
    SkipThenSet,
    Set,
    EndOfBand,
}

#[derive(Default)]
pub(super) struct Scan<'a> {
    pub bytes: &'a [u8],
    pub at: usize,
    pub dc: &'a [Option<Huffman>],
    pub ac: &'a [Option<Huffman>],
    pub spectrum: (usize, usize),
    pub first_pass: bool,
    pub low_bit: u32,
    pub finds_height: bool,
    /// The byte being read, and how many of its bits are left.
    pub current: u8,
    pub left: u32,
    /// Blocks left without coefficients in the band.
    pub end_of_band: i32,
    pub refine: RefineState,
    /// The row of blocks being read.
    pub block_row: usize,
}

/// The state of a refining scan, kept from block to block.
#[derive(Default)]
pub(super) struct RefineState {
    step: Refine,
    /// The sign of the coefficient to set.
    sign: i32,
}

impl Scan<'_> {
    /// Returns where the scan ends.
    pub fn decode(
        mut self,
        frame: &mut Frame,
        order: &[usize],
        restart_interval: usize,
    ) -> Result<usize, Stop> {
        let (progressive, height) = (frame.progressive, frame.height);
        let units = match order {
            [only] => {
                let component = &frame.components[*only];
                component.blocks_across * component.blocks_down
            }
            _ => frame.units_across * frame.units_down,
        };
        let mut unit = 0;
        while unit <= units {
            let count = match restart_interval {
                0 => units - unit,
                interval => interval.min(units - unit),
            };
            for index in order {
                frame.components[*index].previous = 0;
            }
            self.end_of_band = 0;
            for unit in unit..unit + count {
                if let [only] = order {
                    let component = &mut frame.components[*only];
                    let across = component.blocks_across;
                    let (row, column) = (unit / across, unit % across);
                    self.block(component, row, column, progressive, height)?;
                    continue;
                }
                let (row, column) = (unit / frame.units_across, unit % frame.units_across);
                for index in order {
                    let component = &mut frame.components[*index];
                    for y in 0..component.down {
                        for x in 0..component.across {
                            let row = row * component.down + y;
                            let column = column * component.across + x;
                            self.block(component, row, column, progressive, height)?;
                        }
                    }
                }
            }
            unit += count;

            self.left = 0;
            let Some(next) = next_marker(self.bytes, self.at, self.at) else {
                break;
            };
            if next.invalid {
                self.at = next.at;
            }
            // Restart markers.
            if !matches!(next.marker, 0xffd0..=0xffd7) {
                break;
            }
            self.at += 2;
        }
        Ok(self.at)
    }

    fn block(
        &mut self,
        component: &mut Component,
        row: usize,
        column: usize,
        progressive: bool,
        height: usize,
    ) -> Result<(), Stop> {
        self.block_row = row;
        let mut block = component.blocks[row * component.stride + column];
        let result = match (progressive, self.spectrum.0) {
            (false, _) => self.baseline(component, &mut block, height),
            (true, 0) if self.first_pass => self.difference(component, height).map(|difference| {
                component.previous = component.previous.wrapping_add(difference << self.low_bit);
                block[0] = component.previous as i16;
            }),
            (true, 0) => self.bit(height).map(|bit| {
                block[0] |= (bit << self.low_bit) as i16;
            }),
            (true, _) if self.first_pass => self.band(component, &mut block, height),
            (true, _) => self.refine_band(component, &mut block, height),
        };
        // What was read before a marker cut the block short still counts.
        component.blocks[row * component.stride + column] = block;
        result
    }

    fn bit(&mut self, height: usize) -> Result<i32, Stop> {
        if self.left == 0 {
            self.current = byte(self.bytes, self.at);
            self.at += 1;
            if self.current == 0xff {
                let marker = byte(self.bytes, self.at);
                self.at += 1;
                if marker != 0 {
                    return Err(self.marker(marker, height));
                }
            }
            self.left = 8;
        }
        self.left -= 1;
        Ok(i32::from(self.current >> self.left & 1))
    }

    /// A marker where there should be coefficients.
    fn marker(&self, marker: u8, height: usize) -> Stop {
        /// Fewer lines than this part of the frame's are taken as its height.
        const FEW_LINES: usize = 10;
        match marker {
            0xdc if self.finds_height => {
                let lines = word(self.bytes, self.at + 2);
                if lines > 0 && usize::from(lines) != height {
                    return Stop::Height(lines);
                }
            }
            0xd9 => {
                let lines = self.block_row * BLOCK_SIDE;
                if self.finds_height && lines > 0 && lines * FEW_LINES < height {
                    return Stop::Height(lines as u16);
                }
                return Stop::EndOfImage;
            }
            _ => {}
        }
        invalid("unexpected marker")
    }

    fn symbol(&mut self, table: Option<&Option<Huffman>>, height: usize) -> Result<u8, Stop> {
        let table = table.and_then(|table| table.as_ref());
        let table = table.ok_or_else(|| invalid("missing Huffman table"))?;
        let mut code = 0;
        for (first, count, value) in table.lengths {
            code = code << 1 | self.bit(height)? as usize;
            if code >= first && code < first + count {
                return Ok(table.values[value + code - first]);
            }
        }
        Err(invalid("invalid Huffman sequence"))
    }

    fn number(&mut self, bits: u8, height: usize) -> Result<i32, Stop> {
        let mut number = 0;
        for _ in 0..bits {
            number = number << 1 | self.bit(height)?;
        }
        Ok(number)
    }

    /// `receiveAndExtend()`: numbers without their top bit are negative.
    fn signed(&mut self, bits: u8, height: usize) -> Result<i32, Stop> {
        /// The most a DC difference has.
        const MOST_BITS: u8 = 16;
        if bits > MOST_BITS {
            return Err(invalid("invalid coefficient"));
        }
        let number = self.number(bits, height)?;
        Ok(if bits == 0 || number >> (bits - 1) != 0 {
            number
        } else {
            number - (1 << bits) + 1
        })
    }

    fn difference(&mut self, component: &Component, height: usize) -> Result<i32, Stop> {
        let bits = self.symbol(self.dc.get(component.dc), height)?;
        self.signed(bits, height)
    }

    fn baseline(
        &mut self,
        component: &mut Component,
        block: &mut [i16; BLOCK_TEXELS],
        height: usize,
    ) -> Result<(), Stop> {
        let difference = self.difference(component, height)?;
        component.previous = component.previous.wrapping_add(difference);
        block[0] = component.previous as i16;
        let mut index = 1;
        while index < BLOCK_TEXELS {
            let symbol = self.symbol(self.ac.get(component.ac), height)?;
            let (run, bits) = (symbol >> 4, symbol & 15);
            if bits == 0 {
                if run < 15 {
                    break;
                }
                index += 16;
                continue;
            }
            index += usize::from(run);
            let value = self.signed(bits, height)?;
            if let Some(to) = ZIGZAG.get(index) {
                block[usize::from(*to)] = value as i16;
            }
            index += 1;
        }
        Ok(())
    }

    /// `decodeACFirst()`.
    fn band(
        &mut self,
        component: &Component,
        block: &mut [i16; BLOCK_TEXELS],
        height: usize,
    ) -> Result<(), Stop> {
        if self.end_of_band > 0 {
            self.end_of_band -= 1;
            return Ok(());
        }
        let (mut index, end) = self.spectrum;
        while index <= end {
            let symbol = self.symbol(self.ac.get(component.ac), height)?;
            let (run, bits) = (symbol >> 4, symbol & 15);
            if bits == 0 {
                if run < 15 {
                    self.end_of_band = self.number(run, height)? + (1 << run) - 1;
                    break;
                }
                index += 16;
                continue;
            }
            index += usize::from(run);
            let value = self.signed(bits, height)? << self.low_bit;
            if let Some(to) = ZIGZAG.get(index) {
                block[usize::from(*to)] = value as i16;
            }
            index += 1;
        }
        Ok(())
    }

    /// `decodeACSuccessive()`.
    fn refine_band(
        &mut self,
        component: &Component,
        block: &mut [i16; BLOCK_TEXELS],
        height: usize,
    ) -> Result<(), Stop> {
        let (start, end) = self.spectrum;
        let mut run = 0;
        for to in ZIGZAG.iter().take(end + 1).skip(start) {
            let to = usize::from(*to);
            if self.refine.step == Refine::Code {
                let symbol = self.symbol(self.ac.get(component.ac), height)?;
                run = i32::from(symbol >> 4);
                self.refine.step = match symbol & 15 {
                    0 if run < 15 => {
                        self.end_of_band = self.number(run as u8, height)? + (1 << run);
                        Refine::EndOfBand
                    }
                    0 => {
                        run = 16;
                        Refine::Skip
                    }
                    1 => {
                        self.refine.sign = self.signed(1, height)?;
                        if run > 0 {
                            Refine::SkipThenSet
                        } else {
                            Refine::Set
                        }
                    }
                    _ => return Err(invalid("invalid ACn encoding")),
                };
            }
            if block[to] != 0 {
                let correction = self.bit(height)? << self.low_bit;
                let correction = i32::from(block[to].signum()) * correction;
                block[to] = block[to].wrapping_add(correction as i16);
                continue;
            }
            match self.refine.step {
                Refine::Skip | Refine::SkipThenSet => {
                    run -= 1;
                    if run == 0 {
                        self.refine.step = match self.refine.step {
                            Refine::SkipThenSet => Refine::Set,
                            _ => Refine::Code,
                        };
                    }
                }
                Refine::Set => {
                    block[to] = (self.refine.sign << self.low_bit) as i16;
                    self.refine.step = Refine::Code;
                }
                Refine::Code | Refine::EndOfBand => {}
            }
        }
        if self.refine.step == Refine::EndOfBand {
            self.end_of_band -= 1;
            if self.end_of_band == 0 {
                self.refine.step = Refine::Code;
            }
        }
        Ok(())
    }
}
