//! `UTIF.JpegDecoder`, which is the JPEG decoder of pdf.js (Copyright Mozilla
//! Foundation, Apache License 2.0). Its arithmetic is kept, as another
//! decoder's texels would be off by a few levels.
//!
//! Unlike there, components come out as the TIFF names them: four are CMYK or
//! RGBA rather than an estimate in RGB, and three of an RGB image that no
//! marker calls YCbCr are left alone.

mod idct;
mod scan;

use super::{error, unsupported};
use crate::error::Error;
use crate::loaders::image_buffer;
use scan::{Huffman, Scan, Stop};

const BLOCK_SIDE: usize = 8;
const BLOCK_TEXELS: usize = BLOCK_SIDE * BLOCK_SIDE;

/// Where the coefficients of a block, stored by frequency, go.
#[rustfmt::skip]
const ZIGZAG: [u8; BLOCK_TEXELS] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5,
    12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28,
    35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51,
    58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];

const START_OF_IMAGE: u16 = 0xffd8;
const END_OF_IMAGE: u16 = 0xffd9;

/// One colour component. `blocks` holds coefficients, then texels.
struct Component {
    id: u8,
    /// Blocks in a coding unit.
    across: usize,
    down: usize,
    quantization: usize,
    /// Blocks that hold some of the image.
    blocks_across: usize,
    blocks_down: usize,
    /// Blocks in a row, with the ones that only fill a coding unit.
    stride: usize,
    blocks: Vec<[i16; BLOCK_TEXELS]>,
    /// The tables of the current scan.
    dc: usize,
    ac: usize,
    /// The last block's DC coefficient.
    previous: i32,
}

struct Frame {
    progressive: bool,
    width: usize,
    height: usize,
    units_across: usize,
    units_down: usize,
    /// The largest component's blocks in a coding unit.
    most_across: usize,
    most_down: usize,
    components: Vec<Component>,
}

/// A decoded image: interleaved components of 8 bits.
pub(super) struct Decoded {
    width: usize,
    height: usize,
    samples: usize,
    data: Vec<u8>,
}

impl Decoded {
    /// Copies the image into rows of `columns` texels.
    pub fn store(
        &self,
        out: &mut [u8],
        columns: usize,
        lines: usize,
        samples: usize,
    ) -> Result<(), Error> {
        if self.samples != samples {
            return Err(error(format!(
                "{samples} samples per pixel, but the JPEG data has {}",
                self.samples
            )));
        }
        let used = self.width.min(columns) * samples;
        let from = self.data.chunks_exact(self.width * samples);
        let to = out.chunks_exact_mut(columns * samples);
        for (to, from) in to.zip(from.take(self.height)).take(lines) {
            to[..used].copy_from_slice(&from[..used]);
        }
        Ok(())
    }
}

/// `_decodeNewJPEG()`: `source`, with the tables all strips share. `rgb` is
/// whether the TIFF says so.
pub(super) fn decode(tables: &[u8], source: &[u8], rgb: bool) -> Result<Decoded, Error> {
    let is_marker = |marker: u16| move |bytes: &[u8]| bytes == marker.to_be_bytes();
    let end = tables.windows(2).position(is_marker(END_OF_IMAGE));
    let mut bytes = tables[..end.unwrap_or(tables.len())].to_vec();
    let has_start = source.get(..2).is_some_and(is_marker(START_OF_IMAGE));
    bytes.extend_from_slice(if has_start && !bytes.is_empty() {
        &source[2..]
    } else {
        source
    });
    match Parser::new(&bytes, rgb, None).parse() {
        // The height comes after the first scan.
        Err(Stop::Height(height)) => Parser::new(&bytes, rgb, Some(height)).parse(),
        parsed => parsed,
    }
    .map_err(|stop| match stop {
        Stop::Error(error) => error,
        Stop::Height(_) | Stop::EndOfImage => error("JPEG error: no image"),
    })
}

fn invalid(reason: &str) -> Stop {
    Stop::Error(error(format!("JPEG error: {reason}")))
}

/// Byte `at`; zero past the end, as `undefined` counts as in JavaScript.
fn byte(bytes: &[u8], at: usize) -> u8 {
    bytes.get(at).copied().unwrap_or(0)
}

fn word(bytes: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([byte(bytes, at), byte(bytes, at + 1)])
}

/// `findNextFileMarker()`: whether there is a marker at `at`, else where the
/// next one after `from` is.
struct NextMarker {
    invalid: bool,
    marker: u16,
    at: usize,
}

fn next_marker(bytes: &[u8], at: usize, from: usize) -> Option<NextMarker> {
    let is_marker = |at: &usize| matches!(word(bytes, *at), 0xffc0..=0xfffe);
    let last = bytes.len().saturating_sub(1);
    if at >= last {
        return None;
    }
    let invalid = !is_marker(&at);
    let at = if invalid {
        (from.min(at)..last).find(is_marker)?
    } else {
        at
    };
    Some(NextMarker {
        invalid,
        marker: word(bytes, at),
        at,
    })
}

struct Parser<'a> {
    bytes: &'a [u8],
    at: usize,
    rgb: bool,
    /// The height, if the frame's is not to be used.
    height: Option<u16>,
    quantization: [Option<[u16; BLOCK_TEXELS]>; 16],
    dc: [Option<Huffman>; 16],
    ac: [Option<Huffman>; 16],
    restart_interval: usize,
    scans: usize,
    /// The colour transform of an Adobe marker.
    adobe: Option<u8>,
    jfif: bool,
    frame: Option<Frame>,
}

impl<'a> Parser<'a> {
    fn new(bytes: &'a [u8], rgb: bool, height: Option<u16>) -> Self {
        Self {
            bytes,
            at: 0,
            rgb,
            height,
            quantization: [None; 16],
            dc: Default::default(),
            ac: Default::default(),
            restart_interval: 0,
            scans: 0,
            adobe: None,
            jfif: false,
            frame: None,
        }
    }

    fn byte(&mut self) -> u8 {
        self.at += 1;
        byte(self.bytes, self.at - 1)
    }

    fn word(&mut self) -> u16 {
        self.at += 2;
        word(self.bytes, self.at - 2)
    }

    fn parse(mut self) -> Result<Decoded, Stop> {
        if self.word() != START_OF_IMAGE {
            return Err(invalid("SOI not found"));
        }
        loop {
            match self.word() {
                END_OF_IMAGE => break,
                marker @ (0xffe0..=0xffef | 0xfffe) => self.application(marker),
                0xffdb => self.quantization_tables()?,
                marker @ 0xffc0..=0xffc2 => self.start_frame(marker == 0xffc2)?,
                0xffc4 => self.huffman_tables(),
                0xffdd => {
                    self.at += 2;
                    self.restart_interval = usize::from(self.word());
                }
                0xffda => match self.scan() {
                    Err(Stop::EndOfImage) => break,
                    scan => scan?,
                },
                // The number of lines, which is read during the scan.
                0xffdc => self.at += 4,
                0xffff => {
                    if byte(self.bytes, self.at) != 0xff {
                        self.at -= 1;
                    }
                }
                marker => {
                    let next = next_marker(self.bytes, self.at - 2, self.at - 3);
                    if let Some(next) = next.filter(|next| next.invalid) {
                        self.at = next.at;
                    } else if self.at + 1 >= self.bytes.len() {
                        break;
                    } else {
                        return Err(invalid(&format!("unknown marker: {marker:x}")));
                    }
                }
            }
        }
        self.finish()
    }

    fn application(&mut self, marker: u16) {
        let length = usize::from(self.word());
        let mut end = (self.at + length).saturating_sub(2);
        if let Some(next) = next_marker(self.bytes, end, self.at).filter(|next| next.invalid) {
            end = next.at;
        }
        let start = self.at.min(self.bytes.len());
        let data = &self.bytes[start..end.clamp(start, self.bytes.len())];
        self.at = start + data.len();
        match marker {
            0xffe0 if data.starts_with(b"JFIF\0") => self.jfif = true,
            0xffee if data.starts_with(b"Adobe") => self.adobe = Some(byte(data, 11)),
            _ => {}
        }
    }

    fn quantization_tables(&mut self) -> Result<(), Stop> {
        let length = usize::from(self.word());
        let end = (self.at + length).saturating_sub(2).min(self.bytes.len());
        while self.at < end {
            let kind = self.byte();
            let mut table = [0; BLOCK_TEXELS];
            for to in ZIGZAG {
                table[usize::from(to)] = match kind >> 4 {
                    0 => u16::from(self.byte()),
                    1 => self.word(),
                    _ => return Err(invalid("DQT - invalid table spec")),
                };
            }
            self.quantization[usize::from(kind & 15)] = Some(table);
        }
        Ok(())
    }

    fn huffman_tables(&mut self) {
        let start = self.at;
        let end = (start + usize::from(self.word())).min(self.bytes.len());
        while self.at < end {
            let kind = self.byte();
            let counts: [u8; 16] = std::array::from_fn(|_| self.byte());
            let count = counts.iter().map(|count| usize::from(*count)).sum();
            let values = (0..count).map(|_| self.byte()).collect();
            let tables = if kind >> 4 == 0 {
                &mut self.dc
            } else {
                &mut self.ac
            };
            tables[usize::from(kind & 15)] = Some(Huffman::new(&counts, values));
        }
    }

    fn start_frame(&mut self, progressive: bool) -> Result<(), Stop> {
        if self.frame.is_some() {
            return Err(invalid("only single frame JPEGs supported"));
        }
        self.at += 2;
        let precision = self.byte();
        if precision != 8 {
            return Err(Stop::Error(unsupported("TIFF JPEG precision", precision)));
        }
        let height = self.word();
        let height = usize::from(self.height.unwrap_or(height));
        let width = usize::from(self.word());
        let count = self.byte();
        if width == 0 || !matches!(count, 1..=4) {
            return Err(invalid("unsupported frame"));
        }
        let specs: Vec<[u8; 3]> = (0..count)
            .map(|_| [self.byte(), self.byte(), self.byte()])
            .collect();
        let factors = |spec: &[u8; 3]| (usize::from(spec[1] >> 4), usize::from(spec[1] & 15));
        // A coding unit has at most four blocks each way.
        if !specs
            .iter()
            .map(factors)
            .all(|(across, down)| (1..=4).contains(&across) && (1..=4).contains(&down))
        {
            return Err(invalid("invalid sampling factors"));
        }
        let most_across = specs.iter().map(|s| factors(s).0).max().unwrap_or(1);
        let most_down = specs.iter().map(|s| factors(s).1).max().unwrap_or(1);
        let (columns, rows) = (width.div_ceil(BLOCK_SIDE), height.div_ceil(BLOCK_SIDE));
        let units_across = columns.div_ceil(most_across);
        let units_down = rows.div_ceil(most_down);
        // Every block has at least a bit in the file, which bounds the memory.
        let coded: usize = specs
            .iter()
            .map(factors)
            .map(|(across, down)| {
                (columns * across).div_ceil(most_across) * (rows * down).div_ceil(most_down)
            })
            .sum();
        if coded.div_ceil(8) > self.bytes.len() {
            return Err(invalid("the image is too large"));
        }

        let mut components = Vec::new();
        for spec in &specs {
            let (across, down) = factors(spec);
            let stride = units_across * across;
            let count = stride * units_down * down;
            let blocks = image_buffer(&[count], [0; BLOCK_TEXELS])
                .ok_or_else(|| invalid("the image is too large"))?;
            components.push(Component {
                id: spec[0],
                across,
                down,
                quantization: usize::from(spec[2]),
                blocks_across: (columns * across).div_ceil(most_across),
                blocks_down: (rows * down).div_ceil(most_down),
                stride,
                blocks,
                dc: 0,
                ac: 0,
                previous: 0,
            });
        }
        self.frame = Some(Frame {
            progressive,
            width,
            height,
            units_across,
            units_down,
            most_across,
            most_down,
            components,
        });
        Ok(())
    }

    fn scan(&mut self) -> Result<(), Stop> {
        self.scans += 1;
        self.at += 2;
        let count = self.byte();
        let specs: Vec<[u8; 2]> = (0..count).map(|_| [self.byte(), self.byte()]).collect();
        let (start, end, successive) = (self.byte(), self.byte(), self.byte());
        let frame = self.frame.as_mut().ok_or_else(|| invalid("no frame"))?;
        let mut order = Vec::new();
        for [id, tables] in specs {
            let index = frame.components.iter().position(|c| c.id == id);
            let index = index.ok_or_else(|| invalid("unknown component"))?;
            frame.components[index].dc = usize::from(tables >> 4);
            frame.components[index].ac = usize::from(tables & 15);
            order.push(index);
        }
        if order.is_empty() {
            return Err(invalid("a scan has no components"));
        }
        self.at = Scan {
            bytes: self.bytes,
            at: self.at,
            dc: &self.dc,
            ac: &self.ac,
            spectrum: (usize::from(start), usize::from(end)),
            first_pass: successive >> 4 == 0,
            low_bit: u32::from(successive & 15),
            // Only the first scan can be followed by the number of lines.
            finds_height: self.scans == 1 && self.height.is_none(),
            ..Default::default()
        }
        .decode(frame, &order, self.restart_interval)?;
        Ok(())
    }

    /// `_getLinearizedBlockData()` and the colour conversions.
    fn finish(self) -> Result<Decoded, Stop> {
        let mut frame = self.frame.ok_or_else(|| invalid("no frame"))?;
        for component in &mut frame.components {
            let table = self.quantization.get(component.quantization);
            let table = table.and_then(|table| table.as_ref());
            let table = table.ok_or_else(|| invalid("missing required quantization table"))?;
            for block in &mut component.blocks {
                idct::transform(block, table);
            }
        }

        let (width, height, samples) = (frame.width, frame.height, frame.components.len());
        let mut data = image_buffer(&[width, height, samples], 0)
            .ok_or_else(|| invalid("the image is too large"))?;
        for (index, component) in frame.components.iter().enumerate() {
            let scale = |blocks: usize, most: usize| blocks as f64 / most as f64;
            let across = scale(component.across, frame.most_across);
            let down = scale(component.down, frame.most_down);
            let columns: Vec<usize> = (0..width).map(|x| (x as f64 * across) as usize).collect();
            for (y, row) in data.chunks_exact_mut(width * samples).enumerate() {
                let y = (y as f64 * down) as usize;
                let blocks = &component.blocks[y / BLOCK_SIDE * component.stride..];
                let line = y % BLOCK_SIDE * BLOCK_SIDE;
                for (x, texel) in columns.iter().zip(row.chunks_exact_mut(samples)) {
                    texel[index] = blocks[x / BLOCK_SIDE][line + x % BLOCK_SIDE] as u8;
                }
            }
        }

        let ids: Vec<u8> = frame.components.iter().map(|c| c.id).collect();
        let transforms = match self.adobe {
            Some(transform) => transform != 0,
            None => samples == 3 && ids != *b"RGB" && (self.jfif || !self.rgb),
        };
        if transforms && samples >= 3 {
            for texel in data.chunks_exact_mut(samples) {
                convert(texel);
            }
        }
        Ok(Decoded {
            width,
            height,
            samples,
            data,
        })
    }
}

/// YCbCr to RGB, or YCCK to CMYK, whose colours are the RGB's inverse.
fn convert(texel: &mut [u8]) {
    let [y, cb, cr] = [0, 1, 2].map(|i| f64::from(texel[i]));
    let colours = if texel.len() == 3 {
        [
            y - 179.456 + 1.402 * cr,
            y + 135.459 - 0.344 * cb - 0.714 * cr,
            y - 226.816 + 1.772 * cb,
        ]
    } else {
        [
            434.456 - y - 1.402 * cr,
            119.541 - y + 0.344 * cb + 0.714 * cr,
            481.816 - y - 1.772 * cb,
        ]
    };
    for (to, colour) in texel.iter_mut().zip(colours) {
        *to = colour.round_ties_even() as u8;
    }
}
