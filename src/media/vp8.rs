//! A VP8 decoder, for the WebM video `webgpu_video_panorama` plays:
//! `examples/textures/pano.webm`.
//!
//! In the browser this is `HTMLVideoElement`'s job, not three.js', and the
//! only VP8 in the tree is `image-webp`'s, which decodes the key frames a WebP
//! image is made of and nothing else. What is here is RFC 6386 whole: key and
//! inter frames, the three references, split motion vectors, all four bitstream
//! versions, segments, token partitions and both loop filters.
//!
//! The RFC fixes every bit of the output, so the check is equality:
//! `tests/video_decode.rs` holds the frames to ffmpeg's.
//!
//! Section numbers below are the RFC's.

use std::rc::Rc;

use super::h264::YuvImage;
use super::vp8_tables::{
    TokenProbs, AC_QUANT, BANDS, DC_QUANT, DEFAULT_TOKEN_PROBS, KEY_BMODE_PROBS,
    TOKEN_UPDATE_PROBS, ZIGZAG,
};

/// Why a frame could not be decoded.
pub type Result<T> = std::result::Result<T, String>;

/// 7.3: the boolean entropy decoder. It reads zeros past the end of its data,
/// as the reference decoder does.
struct BoolDecoder<'a> {
    data: &'a [u8],
    /// Bits read and not yet used up; the current byte sits `bits` up.
    value: u64,
    bits: i32,
    range: u32,
}

impl<'a> BoolDecoder<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            value: 0,
            bits: -8,
            range: 255,
        }
    }

    fn fill(&mut self) {
        while self.bits <= 48 {
            let byte = match self.data.split_first() {
                Some((&first, rest)) => {
                    self.data = rest;
                    first
                }
                None => 0,
            };
            self.value = self.value << 8 | u64::from(byte);
            self.bits += 8;
        }
    }

    /// `read_bool( d, prob )`.
    fn bit(&mut self, prob: u8) -> bool {
        if self.bits < 0 {
            self.fill();
        }
        let split = 1 + (((self.range - 1) * u32::from(prob)) >> 8);
        let threshold = u64::from(split) << self.bits;
        let set = self.value >= threshold;
        if set {
            self.value -= threshold;
            self.range -= split;
        } else {
            self.range = split;
        }
        let shift = self.range.leading_zeros() - 24;
        self.range <<= shift;
        self.bits -= shift as i32;
        set
    }

    fn flag(&mut self) -> bool {
        self.bit(128)
    }

    /// `L( n )`: an unsigned literal, high bit first.
    fn literal(&mut self, n: u32) -> i32 {
        (0..n).fold(0, |value, _| value << 1 | i32::from(self.flag()))
    }

    /// A literal of `n` bits and its sign.
    fn signed(&mut self, n: u32) -> i32 {
        let value = self.literal(n);
        if self.flag() {
            -value
        } else {
            value
        }
    }

    /// `L( 1 ) ? signed( n ) : none`.
    fn optional(&mut self, n: u32) -> Option<i32> {
        self.flag().then(|| self.signed(n))
    }

    /// 8.1: a leaf of `tree`, whose positive entries are branches and whose
    /// others are negated leaves.
    fn tree(&mut self, tree: &[i8], probs: &[u8]) -> u8 {
        let mut at = 0;
        loop {
            let next = tree[at + usize::from(self.bit(probs[at / 2]))];
            if next <= 0 {
                return -next as u8;
            }
            at = next as usize;
        }
    }
}

// 8.2, 16.2: a macroblock's prediction, `mbmi.mode`.
const DC_PRED: u8 = 0;
const V_PRED: u8 = 1;
const H_PRED: u8 = 2;
const TM_PRED: u8 = 3;
const B_PRED: u8 = 4;
const ZEROMV: u8 = 5;
const NEARESTMV: u8 = 6;
const NEARMV: u8 = 7;
const NEWMV: u8 = 8;
const SPLITMV: u8 = 9;

// 11.2: a subblock's.
const B_DC_PRED: u8 = 0;
const B_TM_PRED: u8 = 1;
const B_VE_PRED: u8 = 2;
const B_HE_PRED: u8 = 3;
const B_LD_PRED: u8 = 4;
const B_RD_PRED: u8 = 5;
const B_VR_PRED: u8 = 6;
const B_VL_PRED: u8 = 7;
const B_HD_PRED: u8 = 8;
// `B_HU_PRED` is 9, the last.

const SEGMENT_TREE: [i8; 6] = [2, 4, 0, -1, -2, -3];
const KEY_YMODE_TREE: [i8; 8] = [-4, 2, 4, 6, 0, -1, -2, -3];
const KEY_YMODE_PROBS: [u8; 4] = [145, 156, 163, 128];
const YMODE_TREE: [i8; 8] = [0, 2, 4, 6, -1, -2, -3, -4];
const DEFAULT_YMODE_PROBS: [u8; 4] = [112, 86, 140, 37];
const UV_MODE_TREE: [i8; 6] = [0, 2, -1, 4, -2, -3];
const KEY_UV_MODE_PROBS: [u8; 3] = [142, 114, 183];
const DEFAULT_UV_MODE_PROBS: [u8; 3] = [162, 101, 204];
const BMODE_TREE: [i8; 18] = [
    0, 2, -1, 4, -2, 6, 8, 12, -3, 10, -5, -6, -4, 14, -7, 16, -8, -9,
];
/// 16.1: the subblock modes of an intra macroblock in an inter frame.
const BMODE_PROBS: [u8; 9] = [120, 90, 79, 133, 87, 85, 80, 111, 151];

/// 16.3: `vp8_mode_contexts`.
const MODE_CONTEXTS: [[u8; 4]; 6] = [
    [7, 1, 1, 143],
    [14, 18, 14, 107],
    [135, 64, 57, 68],
    [60, 56, 128, 65],
    [159, 134, 128, 34],
    [234, 188, 128, 28],
];

/// 16.3: `mvpartition_tree`: 16x8, 8x16, quarters, sixteenths.
const SPLIT_TREE: [i8; 6] = [-3, 2, -2, 4, 0, -1];
const SPLIT_PROBS: [u8; 3] = [110, 111, 150];
/// The part of the macroblock each subblock belongs to.
const SPLITS: [[u8; 16]; 4] = [
    [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1],
    [0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 1, 1],
    [0, 0, 1, 1, 0, 0, 1, 1, 2, 2, 3, 3, 2, 2, 3, 3],
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
];
/// `sub_mv_ref_tree`: left, above, zero, new.
const SUB_MV_TREE: [i8; 6] = [0, 2, -1, 4, -2, -3];
const SUB_MV_PROBS: [[u8; 3]; 5] = [
    [147, 136, 18],
    [106, 145, 1],
    [179, 121, 1],
    [223, 1, 34],
    [208, 1, 1],
];

/// 17.2: one component's probabilities: `is_short`, `sign`, seven for the
/// short tree and ten bits of a long one.
type MvProbs = [u8; 19];
const MV_SHORT_TREE: [i8; 14] = [2, 8, 4, 6, 0, -1, -2, -3, 10, 12, -4, -5, -6, -7];
/// Rows, then columns.
const DEFAULT_MV_PROBS: [MvProbs; 2] = [
    [
        162, 128, 225, 146, 172, 147, 214, 39, 156, 128, 129, 132, 75, 145, 178, 206, 239, 254, 254,
    ],
    [
        164, 128, 204, 170, 119, 235, 140, 230, 228, 128, 130, 130, 74, 148, 180, 203, 236, 254,
        254,
    ],
];
const MV_UPDATE_PROBS: [MvProbs; 2] = [
    [
        237, 246, 253, 253, 254, 254, 254, 254, 254, 254, 254, 254, 254, 254, 250, 250, 252, 254,
        254,
    ],
    [
        231, 243, 245, 253, 254, 254, 254, 254, 254, 254, 254, 254, 254, 254, 251, 251, 254, 254,
        254,
    ],
];

/// 13.2: the extra bits of `dct_cat3` to `dct_cat6`, and what they add to.
const LARGE_TOKENS: [(i32, &[u8]); 4] = [
    (11, &[173, 148, 140]),
    (19, &[176, 155, 140, 135]),
    (35, &[180, 157, 141, 134, 130]),
    (67, &[254, 254, 243, 230, 196, 177, 153, 140, 133, 130, 129]),
];

/// 18.3: the interpolation filters, by eighths of a pixel.
const SIX_TAP: [[i32; 6]; 8] = [
    [0, 0, 128, 0, 0, 0],
    [0, -6, 123, 12, -1, 0],
    [2, -11, 108, 36, -8, 1],
    [0, -9, 93, 50, -6, 0],
    [3, -16, 77, 77, -16, 3],
    [0, -6, 50, 93, -9, 0],
    [1, -8, 36, 108, -11, 2],
    [0, -1, 12, 123, -6, 0],
];
const BILINEAR: [[i32; 6]; 8] = [
    [0, 0, 128, 0, 0, 0],
    [0, 0, 112, 16, 0, 0],
    [0, 0, 96, 32, 0, 0],
    [0, 0, 80, 48, 0, 0],
    [0, 0, 64, 64, 0, 0],
    [0, 0, 48, 80, 0, 0],
    [0, 0, 32, 96, 0, 0],
    [0, 0, 16, 112, 0, 0],
];

/// A motion vector, in quarters of a luma pixel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Mv {
    x: i32,
    y: i32,
}

impl Mv {
    fn is_zero(self) -> bool {
        self == Self::default()
    }
}

// `mbmi.ref_frame`.
const INTRA: usize = 0;
const LAST: usize = 1;
const GOLDEN: usize = 2;
const ALTREF: usize = 3;

/// `MODE_INFO`: what a macroblock's neighbours and the loop filter ask of it.
#[derive(Clone, Copy, Debug, Default)]
struct Macroblock {
    mode: u8,
    uv_mode: u8,
    reference: usize,
    /// The vector of the whole, or with [`SPLITMV`] of the last subblock.
    mv: Mv,
    mvs: [Mv; 16],
    bmodes: [u8; 16],
    /// It has no coefficients.
    empty: bool,
}

impl Macroblock {
    /// Whether its luma DC is coded apart, in a `Y2` block.
    fn has_y2(&self) -> bool {
        self.mode != B_PRED && self.mode != SPLITMV
    }
}

/// One plane of a frame, whole macroblocks wide and high.
#[derive(Clone)]
struct Plane {
    width: usize,
    height: usize,
    data: Vec<u8>,
}

impl Plane {
    fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            data: vec![0; width * height],
        }
    }
}

type Frame = [Plane; 3];

/// 9.3: per-segment values, which stay until a frame changes them.
#[derive(Clone, Copy, Default)]
struct Segmentation {
    enabled: bool,
    /// The values replace the frame's instead of adding to them.
    absolute: bool,
    quantizer: [i32; 4],
    filter_level: [i32; 4],
}

/// The probabilities a frame can change for those after it.
#[derive(Clone)]
struct Probs {
    tokens: TokenProbs,
    mv: [MvProbs; 2],
    ymode: [u8; 4],
    uv_mode: [u8; 3],
}

impl Default for Probs {
    fn default() -> Self {
        Self {
            tokens: DEFAULT_TOKEN_PROBS,
            mv: DEFAULT_MV_PROBS,
            ymode: DEFAULT_YMODE_PROBS,
            uv_mode: DEFAULT_UV_MODE_PROBS,
        }
    }
}

/// 14.1: the DC and AC steps of each kind of block.
#[derive(Clone, Copy, Default)]
struct Quantizer {
    y: [i32; 2],
    y2: [i32; 2],
    uv: [i32; 2],
}

/// What the header says of one frame only.
struct Header {
    key: bool,
    quantizers: [Quantizer; 4],
    /// `segment_id` probabilities, if this frame has a new segment map.
    segment_map: Option<[u8; 3]>,
    simple_filter: bool,
    filter_level: i32,
    sharpness: i32,
    /// `prob_skip_false`, if macroblocks may be marked empty.
    skip: Option<u8>,
    prob_intra: u8,
    prob_last: u8,
    prob_golden: u8,
    /// Which interpolation the bitstream version calls for.
    bilinear: bool,
    full_pixel: bool,
}

/// A VP8 stream's state between frames.
#[derive(Default)]
pub struct Decoder {
    width: usize,
    height: usize,
    mb_width: usize,
    mb_height: usize,
    probs: Probs,
    segmentation: Segmentation,
    segment_map: Vec<u8>,
    /// 9.6: `mode_ref_lf_delta_enabled` and its two tables.
    filter_deltas: bool,
    ref_deltas: [i32; 4],
    mode_deltas: [i32; 4],
    /// Whether the golden and altref frames' vectors point the other way.
    sign_bias: [bool; 4],
    /// By reference; [`INTRA`]'s place is unused.
    references: [Option<Rc<Frame>>; 4],
    /// This frame's macroblocks, with a row above and a column to the left
    /// that stand for what is outside.
    macroblocks: Vec<Macroblock>,
}

impl Decoder {
    /// A decoder that waits for a key frame.
    pub fn new() -> Self {
        Self::default()
    }

    /// Decode one frame. `None` for one that is only there to be predicted
    /// from.
    pub fn decode(&mut self, data: &[u8]) -> Result<Option<YuvImage>> {
        // 9.1: the uncompressed data chunk.
        let &[a, b, c, ref rest @ ..] = data else {
            return Err("VP8: the frame ends early".into());
        };
        let tag = u32::from_le_bytes([a, b, c, 0]);
        let key = tag & 1 == 0;
        let version = tag >> 1 & 7;
        let show = tag >> 4 & 1 == 1;
        let first_len = (tag >> 5) as usize;
        if version > 3 {
            return Err(format!("VP8: bitstream version {version} is not supported"));
        }

        let rest = if key {
            let &[0x9d, 0x01, 0x2a, w0, w1, h0, h1, ref rest @ ..] = rest else {
                return Err("VP8: a key frame has no start code".into());
            };
            // The top two bits of each ask the display to scale.
            let width = usize::from(u16::from_le_bytes([w0, w1]) & 0x3fff);
            let height = usize::from(u16::from_le_bytes([h0, h1]) & 0x3fff);
            self.start(width, height)?;
            rest
        } else {
            if self.references[LAST].is_none() {
                return Err("VP8: the stream does not start with a key frame".into());
            }
            rest
        };
        if first_len > rest.len() {
            return Err("VP8: the first partition ends early".into());
        }
        let (first, rest) = rest.split_at(first_len);
        let mut d = BoolDecoder::new(first);

        if key {
            // `color_space`, which has one value, and `clamping_type`, which
            // promises only that clamping changes nothing.
            d.literal(2);
        }
        let segment_map = self.read_segmentation(&mut d);
        let simple_filter = d.flag();
        let filter_level = d.literal(6);
        let sharpness = d.literal(3);
        self.filter_deltas = d.flag();
        if self.filter_deltas && d.flag() {
            for delta in self.ref_deltas.iter_mut().chain(&mut self.mode_deltas) {
                *delta = d.optional(6).unwrap_or(*delta);
            }
        }
        let mut partitions = token_partitions(rest, 1 << d.literal(2))?;
        let quantizers = self.read_quantizers(&mut d);

        // 9.7: which references this frame becomes.
        let mut refresh = [false, true, true, true];
        let mut copy = [0; 2];
        if !key {
            refresh[GOLDEN] = d.flag();
            refresh[ALTREF] = d.flag();
            for (copy, refresh) in copy.iter_mut().zip(&refresh[GOLDEN..]) {
                if !refresh {
                    *copy = d.literal(2);
                }
            }
            self.sign_bias[GOLDEN] = d.flag();
            self.sign_bias[ALTREF] = d.flag();
        }
        let saved = (!d.flag()).then(|| self.probs.clone());
        if !key {
            refresh[LAST] = d.flag();
        }

        for (probs, updates) in self.probs.tokens.iter_mut().zip(&TOKEN_UPDATE_PROBS) {
            for (probs, updates) in probs.iter_mut().zip(updates) {
                for (probs, updates) in probs.iter_mut().zip(updates) {
                    for (prob, &update) in probs.iter_mut().zip(updates) {
                        if d.bit(update) {
                            *prob = d.literal(8) as u8;
                        }
                    }
                }
            }
        }
        let skip = d.flag().then(|| d.literal(8) as u8);
        let mut inter = [0; 3];
        if !key {
            inter = [(); 3].map(|()| d.literal(8) as u8);
            if d.flag() {
                self.probs.ymode = [(); 4].map(|()| d.literal(8) as u8);
            }
            if d.flag() {
                self.probs.uv_mode = [(); 3].map(|()| d.literal(8) as u8);
            }
            for (probs, updates) in self.probs.mv.iter_mut().zip(&MV_UPDATE_PROBS) {
                for (prob, &update) in probs.iter_mut().zip(updates) {
                    if d.bit(update) {
                        let x = d.literal(7) as u8;
                        *prob = if x == 0 { 1 } else { x << 1 };
                    }
                }
            }
        }
        let header = Header {
            key,
            quantizers,
            segment_map,
            simple_filter,
            filter_level,
            sharpness,
            skip,
            prob_intra: inter[0],
            prob_last: inter[1],
            prob_golden: inter[2],
            bilinear: version != 0,
            full_pixel: version == 3,
        };

        let mut frame = self.reconstruct(&header, &mut d, &mut partitions);
        if filter_level != 0 {
            self.filter(&header, &mut frame);
        }

        // Both copies are of the references as this frame found them.
        let frame = Rc::new(frame);
        let [_, last, golden, altref] = self.references.clone();
        match copy[0] {
            1 => self.references[GOLDEN] = last.clone(),
            2 => self.references[GOLDEN] = altref,
            _ => {}
        }
        match copy[1] {
            1 => self.references[ALTREF] = last,
            2 => self.references[ALTREF] = golden,
            _ => {}
        }
        for (reference, refresh) in self.references.iter_mut().zip(refresh) {
            if refresh {
                *reference = Some(frame.clone());
            }
        }
        if let Some(saved) = saved {
            self.probs = saved;
        }
        Ok(show.then(|| self.crop(&frame)))
    }

    /// The state a key frame starts from, 9.3 to 9.11.
    fn start(&mut self, width: usize, height: usize) -> Result<()> {
        if width == 0 || height == 0 {
            return Err("VP8: the frame is empty".into());
        }
        let (mb_width, mb_height) = (width.div_ceil(16), height.div_ceil(16));
        *self = Self {
            width,
            height,
            mb_width,
            mb_height,
            segment_map: vec![0; mb_width * mb_height],
            macroblocks: vec![Macroblock::default(); (mb_width + 1) * (mb_height + 1)],
            ..Self::default()
        };
        Ok(())
    }

    /// 9.3. The probabilities of a new segment map, if there is one.
    fn read_segmentation(&mut self, d: &mut BoolDecoder) -> Option<[u8; 3]> {
        self.segmentation.enabled = d.flag();
        if !self.segmentation.enabled {
            return None;
        }
        let (update_map, update_values) = (d.flag(), d.flag());
        if update_values {
            self.segmentation.absolute = d.flag();
            for value in &mut self.segmentation.quantizer {
                *value = d.optional(7).unwrap_or(0);
            }
            for value in &mut self.segmentation.filter_level {
                *value = d.optional(6).unwrap_or(0);
            }
        }
        update_map.then(|| [(); 3].map(|()| if d.flag() { d.literal(8) as u8 } else { 255 }))
    }

    /// 9.6, 14.1: every segment's steps.
    fn read_quantizers(&self, d: &mut BoolDecoder) -> [Quantizer; 4] {
        let base = d.literal(7);
        let [y_dc, y2_dc, y2_ac, uv_dc, uv_ac] = [(); 5].map(|()| d.optional(4).unwrap_or(0));
        std::array::from_fn(|segment| {
            let index = self.segment_value(segment, self.segmentation.quantizer, base);
            let index = index.clamp(0, 127);
            let dc = |delta: i32| i32::from(DC_QUANT[(index + delta).clamp(0, 127) as usize]);
            let ac = |delta: i32| i32::from(AC_QUANT[(index + delta).clamp(0, 127) as usize]);
            Quantizer {
                y: [dc(y_dc), ac(0)],
                y2: [dc(y2_dc) * 2, (ac(y2_ac) * 155 / 100).max(8)],
                uv: [dc(uv_dc).min(132), ac(uv_ac)],
            }
        })
    }

    /// A frame-wide value as `segment` has it.
    fn segment_value(&self, segment: usize, values: [i32; 4], base: i32) -> i32 {
        match self.segmentation {
            Segmentation { enabled: false, .. } => base,
            Segmentation { absolute: true, .. } => values[segment],
            _ => base + values[segment],
        }
    }

    /// Predict every macroblock and add its residue.
    fn reconstruct(
        &mut self,
        header: &Header,
        d: &mut BoolDecoder,
        partitions: &mut [BoolDecoder],
    ) -> Frame {
        let (mb_width, mb_height) = (self.mb_width, self.mb_height);
        let mut frame = [16, 8, 8].map(|size| Plane::new(mb_width * size, mb_height * size));
        let partition_count = partitions.len();
        // 13.3: whether the blocks above and to the left had coefficients:
        // four luma, two of each chroma, and `Y2`.
        let mut above = vec![[false; 9]; mb_width];
        let mut coefficients = [0; 24 * 16];

        for mb_y in 0..mb_height {
            let tokens = &mut partitions[mb_y % partition_count];
            let mut left = [false; 9];
            for (mb_x, above) in above.iter_mut().enumerate() {
                let map_at = mb_y * mb_width + mb_x;
                if let Some(probs) = &header.segment_map {
                    self.segment_map[map_at] = d.tree(&SEGMENT_TREE, probs);
                }
                let segment = usize::from(self.segment_map[map_at]);

                let skip = header.skip.is_some_and(|prob| d.bit(prob));
                let mut mb = if header.key {
                    self.read_key_modes(d, mb_x, mb_y)
                } else {
                    self.read_modes(header, d, mb_x, mb_y)
                };
                mb.empty = true;
                if skip {
                    // Without a `Y2`, its place keeps what the last one left.
                    let blocks = if mb.has_y2() { 9 } else { 8 };
                    above[..blocks].fill(false);
                    left[..blocks].fill(false);
                } else {
                    coefficients.fill(0);
                    mb.empty = !read_residue(
                        tokens,
                        &self.probs.tokens,
                        &header.quantizers[segment],
                        mb.has_y2(),
                        above,
                        &mut left,
                        &mut coefficients,
                    );
                }
                self.macroblocks[(mb_y + 1) * (mb_width + 1) + mb_x + 1] = mb;

                let residue = (!mb.empty).then_some(&coefficients);
                if mb.reference == INTRA {
                    self.predict_intra(&mut frame, &mb, mb_x, mb_y, residue);
                } else {
                    self.predict_inter(header, &mut frame, &mb, mb_x, mb_y);
                    if let Some(residue) = residue {
                        add_luma(&mut frame[0], mb_x, mb_y, residue);
                    }
                }
                if let Some(residue) = residue {
                    for (plane, blocks) in frame[1..].iter_mut().zip(residue[256..].chunks(64)) {
                        for (i, block) in blocks.chunks(16).enumerate() {
                            add(plane, mb_x * 8 + i % 2 * 4, mb_y * 8 + i / 2 * 4, block);
                        }
                    }
                }
            }
        }
        frame
    }

    /// 11.2, 11.3: the modes of a key frame's macroblock.
    fn read_key_modes(&self, d: &mut BoolDecoder, mb_x: usize, mb_y: usize) -> Macroblock {
        let mut mb = Macroblock {
            mode: d.tree(&KEY_YMODE_TREE, &KEY_YMODE_PROBS),
            ..Macroblock::default()
        };
        if mb.mode == B_PRED {
            let [above, left, _] = self.neighbours(mb_x, mb_y);
            for i in 0..16 {
                let up = if i < 4 {
                    above.bmodes[i + 12]
                } else {
                    mb.bmodes[i - 4]
                };
                let back = if i % 4 == 0 {
                    left.bmodes[i + 3]
                } else {
                    mb.bmodes[i - 1]
                };
                let probs = &KEY_BMODE_PROBS[usize::from(up)][usize::from(back)];
                mb.bmodes[i] = d.tree(&BMODE_TREE, probs);
            }
        } else {
            // What the neighbours' subblocks take this one's for.
            mb.bmodes = [match mb.mode {
                V_PRED => B_VE_PRED,
                H_PRED => B_HE_PRED,
                TM_PRED => B_TM_PRED,
                _ => B_DC_PRED,
            }; 16];
        }
        mb.uv_mode = d.tree(&UV_MODE_TREE, &KEY_UV_MODE_PROBS);
        mb
    }

    /// The macroblocks above, to the left, and above that.
    fn neighbours(&self, mb_x: usize, mb_y: usize) -> [&Macroblock; 3] {
        let stride = self.mb_width + 1;
        let above = mb_y * stride + mb_x + 1;
        [above, above + stride - 1, above - 1].map(|i| &self.macroblocks[i])
    }

    /// 16: the modes of an inter frame's macroblock.
    fn read_modes(
        &self,
        header: &Header,
        d: &mut BoolDecoder,
        mb_x: usize,
        mb_y: usize,
    ) -> Macroblock {
        let mut mb = Macroblock::default();
        if !d.bit(header.prob_intra) {
            mb.mode = d.tree(&YMODE_TREE, &self.probs.ymode);
            if mb.mode == B_PRED {
                mb.bmodes = [(); 16].map(|()| d.tree(&BMODE_TREE, &BMODE_PROBS));
            }
            mb.uv_mode = d.tree(&UV_MODE_TREE, &self.probs.uv_mode);
            return mb;
        }
        mb.reference = match d.bit(header.prob_last) {
            false => LAST,
            true if d.bit(header.prob_golden) => ALTREF,
            true => GOLDEN,
        };

        // `vp8_find_near_mvs()`: the vectors around, most used first, with
        // the count of zero ones ahead of them.
        let neighbours = self.neighbours(mb_x, mb_y);
        let mut near = [Mv::default(); 4];
        let mut counts = [0usize; 4];
        let mut found = 0;
        for (neighbour, weight) in neighbours.into_iter().zip([2, 2, 1]) {
            if neighbour.reference == INTRA {
                continue;
            }
            if neighbour.mv.is_zero() {
                counts[0] += weight;
                continue;
            }
            let mut mv = neighbour.mv;
            if self.sign_bias[neighbour.reference] != self.sign_bias[mb.reference] {
                mv = Mv { x: -mv.x, y: -mv.y };
            }
            if found == 0 || mv != near[found] {
                found += 1;
                near[found] = mv;
            }
            counts[found] += weight;
        }
        // Three different ones, of which the first and last agree.
        if counts[3] > 0 && near[3] == near[1] {
            counts[1] += 1;
        }
        if counts[2] > counts[1] {
            counts.swap(1, 2);
            near.swap(1, 2);
        }
        let split = |mb: &Macroblock| usize::from(mb.mode == SPLITMV);
        counts[3] = (split(neighbours[0]) + split(neighbours[1])) * 2 + split(neighbours[2]);
        let best = near[usize::from(counts[1] >= counts[0])];

        // A vector taken from a neighbour points at most a macroblock outside.
        let clamp = |mv: Mv| {
            let axis = |v: i32, at: usize, len: usize| {
                let (at, len) = (at as i32, len as i32);
                v.clamp(-(at + 1) * 64, (len - at) * 64)
            };
            Mv {
                x: axis(mv.x, mb_x, self.mb_width),
                y: axis(mv.y, mb_y, self.mb_height),
            }
        };
        let prob = |i: usize| MODE_CONTEXTS[counts[i]][i];
        (mb.mode, mb.mv) = if !d.bit(prob(0)) {
            (ZEROMV, Mv::default())
        } else if !d.bit(prob(1)) {
            (NEARESTMV, clamp(near[1]))
        } else if !d.bit(prob(2)) {
            (NEARMV, clamp(near[2]))
        } else if !d.bit(prob(3)) {
            (NEWMV, self.read_mv(d, clamp(best)))
        } else {
            mb.mvs = self.read_split(d, neighbours, clamp(best));
            (SPLITMV, mb.mvs[15])
        };
        if mb.mode != SPLITMV {
            mb.mvs = [mb.mv; 16];
        }
        mb
    }

    /// 16.3: `decode_split_mv()`.
    fn read_split(&self, d: &mut BoolDecoder, neighbours: [&Macroblock; 3], best: Mv) -> [Mv; 16] {
        let split = &SPLITS[usize::from(d.tree(&SPLIT_TREE, &SPLIT_PROBS))];
        let mut mvs = [Mv::default(); 16];
        for part in 0..=split[15] {
            let first = split
                .iter()
                .position(|&p| p == part)
                .expect("three-rs: every part has a subblock");
            let left = match first % 4 {
                0 => neighbours[1].mvs[first + 3],
                _ => mvs[first - 1],
            };
            let above = match first / 4 {
                0 => neighbours[0].mvs[first + 12],
                _ => mvs[first - 4],
            };
            let context = if left == above {
                3 + usize::from(above.is_zero())
            } else if above.is_zero() {
                2
            } else {
                usize::from(left.is_zero())
            };
            let mv = match d.tree(&SUB_MV_TREE, &SUB_MV_PROBS[context]) {
                0 => left,
                1 => above,
                2 => Mv::default(),
                _ => self.read_mv(d, best),
            };
            for (mv_at, _) in mvs.iter_mut().zip(split).filter(|(_, &p)| p == part) {
                *mv_at = mv;
            }
        }
        mvs
    }

    /// 17: a vector coded as its difference from `from`, row first.
    fn read_mv(&self, d: &mut BoolDecoder, from: Mv) -> Mv {
        let [dy, dx] = [0, 1].map(|component| {
            let probs = &self.probs.mv[component];
            let magnitude = if d.bit(probs[0]) {
                let bits = &probs[9..];
                let mut x = 0;
                for i in [0, 1, 2, 9, 8, 7, 6, 5, 4] {
                    x += i32::from(d.bit(bits[i])) << i;
                }
                // Without a higher bit it is implied: it would be short.
                if x & 0xfff0 == 0 || d.bit(bits[3]) {
                    x += 8;
                }
                x
            } else {
                i32::from(d.tree(&MV_SHORT_TREE, &probs[2..9]))
            };
            if magnitude != 0 && d.bit(probs[1]) {
                -magnitude
            } else {
                magnitude
            }
        });
        Mv {
            x: from.x + dx,
            y: from.y + dy,
        }
    }

    /// 12: predict from what is above and to the left. Subblocks predict from
    /// each other, so their residue goes in here.
    fn predict_intra(
        &self,
        frame: &mut Frame,
        mb: &Macroblock,
        mb_x: usize,
        mb_y: usize,
        residue: Option<&[i32; 24 * 16]>,
    ) {
        for plane in &mut frame[1..] {
            predict_square::<8>(plane, mb_x, mb_y, mb.uv_mode);
        }
        let luma = &mut frame[0];
        if mb.mode != B_PRED {
            predict_square::<16>(luma, mb_x, mb_y, mb.mode);
            if let Some(residue) = residue {
                add_luma(luma, mb_x, mb_y, residue);
            }
            return;
        }

        let (x0, y0, stride) = (mb_x * 16, mb_y * 16, luma.width);
        // The four pixels above and to the right, which the lower rows of the
        // macroblock use too: what is really there is not decoded yet.
        let mut above_right = [127; 4];
        // Past the right edge the row's last pixel repeats.
        if mb_y > 0 {
            let above = &luma.data[(y0 - 1) * stride..][..stride];
            above_right = std::array::from_fn(|i| above[(x0 + 16 + i).min(stride - 1)]);
        }
        for i in 0..16 {
            let (x, y) = (x0 + i % 4 * 4, y0 + i / 4 * 4);
            // The left column from the bottom, the corner, the row above.
            let mut edge = [127; 13];
            for (row, pixel) in edge[..4].iter_mut().rev().enumerate() {
                *pixel = if x > 0 {
                    luma.data[(y + row) * stride + x - 1]
                } else {
                    129
                };
            }
            if y > 0 {
                let above = (y - 1) * stride + x;
                edge[4] = if x > 0 { luma.data[above - 1] } else { 129 };
                edge[5..9].copy_from_slice(&luma.data[above..][..4]);
                if i % 4 < 3 {
                    edge[9..].copy_from_slice(&luma.data[above + 4..][..4]);
                }
            }
            if i % 4 == 3 {
                edge[9..].copy_from_slice(&above_right);
            }
            let block = predict_subblock(mb.bmodes[i], &edge);
            for (row, pixels) in block.iter().enumerate() {
                luma.data[(y + row) * stride + x..][..4].copy_from_slice(pixels);
            }
            if let Some(residue) = residue {
                add(luma, x, y, &residue[i * 16..][..16]);
            }
        }
    }

    /// 18: predict from another frame.
    fn predict_inter(
        &self,
        header: &Header,
        frame: &mut Frame,
        mb: &Macroblock,
        mb_x: usize,
        mb_y: usize,
    ) {
        let reference = self.references[mb.reference]
            .as_ref()
            .expect("three-rs: a key frame sets every reference");
        let filters = if header.bilinear { &BILINEAR } else { &SIX_TAP };
        let (x, y) = (mb_x * 16, mb_y * 16);
        // Chroma vectors have the same numbers, in eighths of its pixels.
        let whole = |v: i32| if header.full_pixel { v & !7 } else { v };
        let [luma, chroma @ ..] = frame;

        if mb.mode != SPLITMV {
            let double = Mv {
                x: mb.mv.x * 2,
                y: mb.mv.y * 2,
            };
            predict_from::<16>(luma, &reference[0], x, y, double, filters);
            let mv = Mv {
                x: whole(mb.mv.x),
                y: whole(mb.mv.y),
            };
            for (plane, reference) in chroma.iter_mut().zip(&reference[1..]) {
                predict_from::<8>(plane, reference, x / 2, y / 2, mv, filters);
            }
            return;
        }

        for (i, mv) in mb.mvs.iter().enumerate() {
            let mv = Mv {
                x: mv.x * 2,
                y: mv.y * 2,
            };
            let (x, y) = (x + i % 4 * 4, y + i / 4 * 4);
            predict_from::<4>(luma, &reference[0], x, y, mv, filters);
        }
        for i in 0..4 {
            // The mean of the four luma vectors over a chroma block, rounded
            // away from zero.
            let first = i / 2 * 8 + i % 2 * 2;
            let mean = |axis: fn(&Mv) -> i32| {
                let sum: i32 = [0, 1, 4, 5].iter().map(|o| axis(&mb.mvs[first + o])).sum();
                whole((sum + 2 * sum.signum()) / 4)
            };
            let mv = Mv {
                x: mean(|mv| mv.x),
                y: mean(|mv| mv.y),
            };
            let (x, y) = (x / 2 + i % 2 * 4, y / 2 + i / 2 * 4);
            for (plane, reference) in chroma.iter_mut().zip(&reference[1..]) {
                predict_from::<4>(plane, reference, x, y, mv, filters);
            }
        }
    }

    /// 15: the loop filter, over the whole frame in macroblock order.
    fn filter(&self, header: &Header, frame: &mut Frame) {
        for mb_y in 0..self.mb_height {
            for mb_x in 0..self.mb_width {
                let mb = &self.macroblocks[(mb_y + 1) * (self.mb_width + 1) + mb_x + 1];
                let segment = usize::from(self.segment_map[mb_y * self.mb_width + mb_x]);
                let levels = self.segmentation.filter_level;
                let mut level = self
                    .segment_value(segment, levels, header.filter_level)
                    .clamp(0, 63);
                if self.filter_deltas {
                    level += self.ref_deltas[mb.reference];
                    level += match mb.mode {
                        B_PRED => self.mode_deltas[0],
                        ZEROMV => self.mode_deltas[1],
                        SPLITMV => self.mode_deltas[3],
                        NEARESTMV | NEARMV | NEWMV => self.mode_deltas[2],
                        _ => 0,
                    };
                    level = level.clamp(0, 63);
                }
                if level == 0 {
                    continue;
                }

                let mut interior =
                    level >> (i32::from(header.sharpness > 0) + i32::from(header.sharpness > 4));
                if header.sharpness > 0 {
                    interior = interior.min(9 - header.sharpness);
                }
                let interior = interior.max(1);
                let hev = match (header.key, level) {
                    (true, 40..) => 2,
                    (true, 15..) => 1,
                    (false, 40..) => 3,
                    (false, 20..) => 2,
                    (false, 15..) => 1,
                    _ => 0,
                };
                let edges = Edges {
                    simple: header.simple_filter,
                    outer: (level + 2) * 2 + interior,
                    inner: (!mb.empty || !mb.has_y2()).then_some(level * 2 + interior),
                    interior,
                    hev,
                };
                edges.filter::<16>(&mut frame[0], mb_x, mb_y);
                if !header.simple_filter {
                    edges.filter::<8>(&mut frame[1], mb_x, mb_y);
                    edges.filter::<8>(&mut frame[2], mb_x, mb_y);
                }
            }
        }
    }

    /// The part of a frame that is shown.
    fn crop(&self, frame: &Frame) -> YuvImage {
        let [y, u, v] = frame;
        let crop = |plane: &Plane, width: usize, height: usize| {
            plane
                .data
                .chunks(plane.width)
                .take(height)
                .flat_map(|row| &row[..width])
                .copied()
                .collect()
        };
        let (half_width, half_height) = (self.width.div_ceil(2), self.height.div_ceil(2));
        YuvImage {
            width: self.width,
            height: self.height,
            y: crop(y, self.width, self.height),
            u: crop(u, half_width, half_height),
            v: crop(v, half_width, half_height),
        }
    }
}

/// 9.5: the partitions that share the rows of tokens out between them. All but
/// the last are measured ahead of the first.
fn token_partitions(data: &[u8], count: usize) -> Result<Vec<BoolDecoder<'_>>> {
    let early = || "VP8: a token partition ends early".to_string();
    let (sizes, mut data) = data.split_at_checked(3 * (count - 1)).ok_or_else(early)?;
    let mut partitions = Vec::with_capacity(count);
    for size in sizes.chunks(3) {
        let size = u32::from_le_bytes([size[0], size[1], size[2], 0]) as usize;
        let (partition, rest) = data.split_at_checked(size).ok_or_else(early)?;
        partitions.push(BoolDecoder::new(partition));
        data = rest;
    }
    partitions.push(BoolDecoder::new(data));
    Ok(partitions)
}

/// 13: a macroblock's coefficients, dequantized, with `Y2` undone into the
/// luma blocks. Whether it has any.
fn read_residue(
    d: &mut BoolDecoder,
    probs: &TokenProbs,
    quantizer: &Quantizer,
    has_y2: bool,
    above: &mut [bool; 9],
    left: &mut [bool; 9],
    out: &mut [i32; 24 * 16],
) -> bool {
    let mut any = false;
    let mut block = |kind: usize,
                     first: usize,
                     steps: &[i32; 2],
                     above: &mut bool,
                     left: &mut bool,
                     out: &mut [i32]| {
        let context = usize::from(*above) + usize::from(*left);
        let coded = read_block(d, &probs[kind], context, first, steps, out) > first;
        (*above, *left) = (coded, coded);
        any |= coded;
    };

    let mut y2 = [0; 16];
    let (kind, first) = if has_y2 {
        block(1, 0, &quantizer.y2, &mut above[8], &mut left[8], &mut y2);
        (0, 1)
    } else {
        (3, 0)
    };
    for (i, out) in out[..256].chunks_mut(16).enumerate() {
        block(
            kind,
            first,
            &quantizer.y,
            &mut above[i % 4],
            &mut left[i / 4],
            out,
        );
    }
    for (plane, out) in out[256..384].chunks_mut(64).enumerate() {
        for (i, out) in out.chunks_mut(16).enumerate() {
            let at = 4 + plane * 2;
            block(
                2,
                0,
                &quantizer.uv,
                &mut above[at + i % 2],
                &mut left[at + i / 2],
                out,
            );
        }
    }
    if has_y2 {
        inverse_walsh(&mut y2);
        for (block, dc) in out.chunks_mut(16).zip(y2) {
            block[0] = dc;
        }
    }
    any
}

/// 13.2, 13.3: one block's tokens. The place after the last one read.
fn read_block(
    d: &mut BoolDecoder,
    probs: &[[[u8; 11]; 3]; 8],
    context: usize,
    first: usize,
    steps: &[i32; 2],
    out: &mut [i32],
) -> usize {
    let mut at = first;
    let mut p = &probs[BANDS[at]][context];
    // `dct_eob` cannot follow a zero.
    while d.bit(p[0]) {
        while !d.bit(p[1]) {
            at += 1;
            if at == 16 {
                return 16;
            }
            p = &probs[BANDS[at]][0];
        }
        let value = if !d.bit(p[2]) {
            1
        } else if !d.bit(p[3]) {
            match d.bit(p[4]) {
                false => 2,
                true => 3 + i32::from(d.bit(p[5])),
            }
        } else if !d.bit(p[6]) {
            match d.bit(p[7]) {
                false => 5 + i32::from(d.bit(159)),
                true => 7 + 2 * i32::from(d.bit(165)) + i32::from(d.bit(145)),
            }
        } else {
            let high = usize::from(d.bit(p[8]));
            let (base, bits) = LARGE_TOKENS[2 * high + usize::from(d.bit(p[9 + high]))];
            base + bits.iter().fold(0, |v, &p| v << 1 | i32::from(d.bit(p)))
        };
        let signed = if d.flag() { -value } else { value };
        out[ZIGZAG[at]] = short(signed * steps[usize::from(at > 0)]);
        at += 1;
        if at == 16 {
            return 16;
        }
        p = &probs[BANDS[at]][if value == 1 { 1 } else { 2 }];
    }
    at
}

/// 14.3: the inverse Walsh-Hadamard transform of the `Y2` block.
fn inverse_walsh(block: &mut [i32; 16]) {
    let butterfly = |v: [i32; 4]| {
        let (a, b) = (v[0] + v[3], v[1] + v[2]);
        let (c, d) = (v[1] - v[2], v[0] - v[3]);
        [a + b, c + d, a - b, d - c]
    };
    for i in 0..4 {
        let column = butterfly([block[i], block[4 + i], block[8 + i], block[12 + i]]);
        for (row, value) in column.into_iter().enumerate() {
            block[row * 4 + i] = value;
        }
    }
    for row in block.chunks_mut(4) {
        let values = butterfly([row[0], row[1], row[2], row[3]]);
        for (out, value) in row.iter_mut().zip(values) {
            *out = short((value + 3) >> 3);
        }
    }
}

/// 14.4, 14.5: add a block's inverse DCT to its prediction.
fn add(plane: &mut Plane, x: usize, y: usize, block: &[i32]) {
    if block.iter().all(|&value| value == 0) {
        return;
    }
    let butterfly = |v: [i32; 4]| {
        // sqrt( 2 ) times the sine and cosine of pi / 8, in 16 bits.
        let sine = |v: i32| (v * 35468) >> 16;
        let cosine = |v: i32| v + ((v * 20091) >> 16);
        let (a, b) = (v[0] + v[2], v[0] - v[2]);
        let (c, d) = (sine(v[1]) - cosine(v[3]), cosine(v[1]) + sine(v[3]));
        [a + d, b + c, b - c, a - d]
    };
    let mut rows = [[0; 4]; 4];
    for i in 0..4 {
        let column = butterfly([block[i], block[4 + i], block[8 + i], block[12 + i]]);
        for (row, value) in rows.iter_mut().zip(column) {
            row[i] = short(value);
        }
    }
    for (row, values) in rows.into_iter().enumerate() {
        let pixels = &mut plane.data[(y + row) * plane.width + x..][..4];
        for (pixel, value) in pixels.iter_mut().zip(butterfly(values)) {
            *pixel = clamp(i32::from(*pixel) + ((value + 4) >> 3));
        }
    }
}

/// The sixteen luma blocks of a macroblock.
fn add_luma(plane: &mut Plane, mb_x: usize, mb_y: usize, residue: &[i32; 24 * 16]) {
    for (i, block) in residue[..256].chunks(16).enumerate() {
        add(plane, mb_x * 16 + i % 4 * 4, mb_y * 16 + i / 4 * 4, block);
    }
}

/// Coefficients are 16 bits to the reference decoder. Only a damaged stream has
/// any that do not fit.
fn short(value: i32) -> i32 {
    i32::from(value as i16)
}

fn clamp(value: i32) -> u8 {
    value.clamp(0, 255) as u8
}

/// 12.2, 12.3: a whole macroblock of one plane. Outside the frame the row
/// above is 127 and the column to the left 129.
fn predict_square<const N: usize>(plane: &mut Plane, mb_x: usize, mb_y: usize, mode: u8) {
    let (stride, start) = (plane.width, (mb_y * plane.width + mb_x) * N);
    let mut above = [127; N];
    let mut left = [129; N];
    let corner = match (mb_x, mb_y) {
        (_, 0) => 127,
        (0, _) => 129,
        _ => i32::from(plane.data[start - stride - 1]),
    };
    if mb_y > 0 {
        above.copy_from_slice(&plane.data[start - stride..][..N]);
    }
    if mb_x > 0 {
        for (row, pixel) in left.iter_mut().enumerate() {
            *pixel = plane.data[start + row * stride - 1];
        }
    }
    let mean = {
        let sum = |edge: &[u8; N]| edge.iter().map(|&v| usize::from(v)).sum::<usize>();
        match (mb_x > 0, mb_y > 0) {
            (true, true) => (sum(&above) + sum(&left) + N) / (2 * N),
            (true, false) => (sum(&left) + N / 2) / N,
            (false, true) => (sum(&above) + N / 2) / N,
            (false, false) => 128,
        }
    };
    for (row, &left) in left.iter().enumerate() {
        let pixels = &mut plane.data[start + row * stride..][..N];
        match mode {
            DC_PRED => pixels.fill(mean as u8),
            V_PRED => pixels.copy_from_slice(&above),
            H_PRED => pixels.fill(left),
            _ => {
                for (pixel, &above) in pixels.iter_mut().zip(&above) {
                    *pixel = clamp(i32::from(left) + i32::from(above) - corner);
                }
            }
        }
    }
}

/// 12.3: `subblock_intra_predict()`. `edge` runs from the bottom of the column
/// to the left, round the corner at 4, to the end of the row above.
fn predict_subblock(mode: u8, edge: &[u8; 13]) -> [[u8; 4]; 4] {
    let e = edge.map(i32::from);
    let two = |i: usize| ((e[i] + e[i + 1] + 1) >> 1) as u8;
    // Centred on `i`.
    let three = |i: usize| ((e[i - 1] + 2 * e[i] + e[i + 1] + 2) >> 2) as u8;
    let each = |pixel: &dyn Fn(usize, usize) -> u8| {
        std::array::from_fn(|row| std::array::from_fn(|column| pixel(row, column)))
    };
    match mode {
        B_DC_PRED => {
            let sum: i32 = e[..4].iter().chain(&e[5..9]).sum();
            [[((sum + 4) >> 3) as u8; 4]; 4]
        }
        B_TM_PRED => each(&|r, c| clamp(e[3 - r] + e[5 + c] - e[4])),
        B_VE_PRED => each(&|_, c| three(5 + c)),
        B_HE_PRED => each(&|r, _| match r {
            3 => ((e[1] + 3 * e[0] + 2) >> 2) as u8,
            _ => three(3 - r),
        }),
        B_LD_PRED => each(&|r, c| match r + c {
            6 => ((e[11] + 3 * e[12] + 2) >> 2) as u8,
            i => three(6 + i),
        }),
        B_RD_PRED => each(&|r, c| three(4 + c - r)),
        B_VR_PRED => each(&|r, c| match (r, c) {
            (3, 0) => three(2),
            (2, 0) => three(3),
            (0 | 2, _) => two(4 + c - r / 2),
            _ => three(4 + c - r / 2),
        }),
        B_VL_PRED => each(&|r, c| match (r, c) {
            (2, 3) => three(10),
            (3, 3) => three(11),
            (0 | 2, _) => two(5 + c + r / 2),
            _ => three(6 + c + r / 2),
        }),
        B_HD_PRED => each(&|r, c| match (r, c) {
            (0, 2) => three(5),
            (0, 3) => three(6),
            (_, 0 | 2) => two(3 - r + c / 2),
            _ => three(4 - r + c / 2),
        }),
        // `B_HU_PRED`.
        _ => each(&|r, c| match 2 * r + c {
            i @ (0 | 2 | 4) => two(2 - i / 2),
            i @ (1 | 3) => three(2 - i / 2),
            5 => ((e[1] + 3 * e[0] + 2) >> 2) as u8,
            _ => edge[0],
        }),
    }
}

/// 18: an `N` by `N` block of `reference`, `mv` eighths of a pixel from
/// `( x, y )`. Past its edges the reference repeats them.
fn predict_from<const N: usize>(
    plane: &mut Plane,
    reference: &Plane,
    x: usize,
    y: usize,
    mv: Mv,
    filters: &[[i32; 6]; 8],
) {
    // Two pixels before the block, and three after: 21 by 21 at most.
    let (left, top) = (x as i32 + (mv.x >> 3) - 2, y as i32 + (mv.y >> 3) - 2);
    let size = N + 5;
    let mut source = [[0; 21]; 21];
    let inside = left >= 0
        && top >= 0
        && left as usize + size <= reference.width
        && top as usize + size <= reference.height;
    for (row, out) in source[..size].iter_mut().enumerate() {
        if inside {
            let start = (top as usize + row) * reference.width + left as usize;
            out[..size].copy_from_slice(&reference.data[start..][..size]);
        } else {
            let y = (top + row as i32).clamp(0, reference.height as i32 - 1) as usize;
            let line = &reference.data[y * reference.width..][..reference.width];
            for (column, pixel) in out[..size].iter_mut().enumerate() {
                *pixel = line[(left + column as i32).clamp(0, reference.width as i32 - 1) as usize];
            }
        }
    }

    let across = &filters[(mv.x & 7) as usize];
    let down = &filters[(mv.y & 7) as usize];
    if mv.x & 7 != 0 {
        for row in &mut source[..size] {
            let taps = *row;
            for (i, pixel) in row[2..2 + N].iter_mut().enumerate() {
                let sum: i32 = (0..6).map(|t| i32::from(taps[i + t]) * across[t]).sum();
                *pixel = clamp((sum + 64) >> 7);
            }
        }
    }
    for row in 0..N {
        let pixels = &mut plane.data[(y + row) * plane.width + x..][..N];
        if mv.y & 7 == 0 {
            pixels.copy_from_slice(&source[row + 2][2..2 + N]);
            continue;
        }
        for (i, pixel) in pixels.iter_mut().enumerate() {
            let sum: i32 = (0..6)
                .map(|t| i32::from(source[row + t][i + 2]) * down[t])
                .sum();
            *pixel = clamp((sum + 64) >> 7);
        }
    }
}

/// 15.2 to 15.4: the filter's limits for one macroblock.
struct Edges {
    simple: bool,
    /// The edge limit between macroblocks.
    outer: i32,
    /// And between a macroblock's own blocks, if those are filtered.
    inner: Option<i32>,
    interior: i32,
    /// `hev_threshold`.
    hev: i32,
}

impl Edges {
    /// Filter one plane's macroblock: its left edge, the edges inside it that
    /// run down, its top edge, the edges that run across.
    fn filter<const N: usize>(&self, plane: &mut Plane, mb_x: usize, mb_y: usize) {
        let stride = plane.width;
        let start = (mb_y * stride + mb_x) * N;
        for (outside, along, across) in [(mb_x == 0, stride, 1), (mb_y == 0, 1, stride)] {
            if !outside {
                for i in 0..N {
                    self.outer(&mut plane.data, start + i * along, across);
                }
            }
            if let Some(limit) = self.inner {
                for edge in (4..N).step_by(4) {
                    for i in 0..N {
                        let at = start + edge * across + i * along;
                        self.inner(&mut plane.data, at, across, limit);
                    }
                }
            }
        }
    }

    /// Whether the pixels either side of `at` differ little enough to be one
    /// surface that quantization has broken.
    fn applies(&self, data: &[u8], at: usize, step: usize, limit: i32) -> bool {
        let p = |i: usize| i32::from(data[at - (i + 1) * step]);
        let q = |i: usize| i32::from(data[at + i * step]);
        if (p(0) - q(0)).abs() * 2 + (p(1) - q(1)).abs() / 2 > limit {
            return false;
        }
        self.simple
            || (0..3).all(|i| {
                (p(i) - p(i + 1)).abs() <= self.interior && (q(i) - q(i + 1)).abs() <= self.interior
            })
    }

    /// Between macroblocks.
    fn outer(&self, data: &mut [u8], at: usize, step: usize) {
        if !self.applies(data, at, step, self.outer) {
            return;
        }
        if self.simple || self.high_variance(data, at, step) {
            adjust(data, at, step, true);
            return;
        }
        let s = |i: usize| i32::from(data[i]) - 128;
        let w = signed(signed(s(at - 2 * step) - s(at + step)) + 3 * (s(at) - s(at - step)));
        for (i, weight) in [27, 18, 9].into_iter().enumerate() {
            let a = signed((weight * w + 63) >> 7);
            shift(data, at + i * step, -a);
            shift(data, at - (i + 1) * step, a);
        }
    }

    /// Between a macroblock's blocks.
    fn inner(&self, data: &mut [u8], at: usize, step: usize, limit: i32) {
        if !self.applies(data, at, step, limit) {
            return;
        }
        if self.simple {
            adjust(data, at, step, true);
            return;
        }
        let high_variance = self.high_variance(data, at, step);
        let a = (adjust(data, at, step, high_variance) + 1) >> 1;
        if !high_variance {
            shift(data, at + step, -a);
            shift(data, at - 2 * step, a);
        }
    }

    fn high_variance(&self, data: &[u8], at: usize, step: usize) -> bool {
        let differ = |a: usize, b: usize| i32::from(data[a].abs_diff(data[b])) > self.hev;
        differ(at - 2 * step, at - step) || differ(at + step, at)
    }
}

/// Clamp to a signed byte.
fn signed(value: i32) -> i32 {
    value.clamp(-128, 127)
}

fn shift(data: &mut [u8], at: usize, by: i32) {
    data[at] = clamp(i32::from(data[at]) + by);
}

/// `common_adjust()`: the two pixels at the edge.
fn adjust(data: &mut [u8], at: usize, step: usize, use_outer_taps: bool) -> i32 {
    let s = |i: usize| i32::from(data[i]) - 128;
    let outer = match use_outer_taps {
        true => signed(s(at - 2 * step) - s(at + step)),
        false => 0,
    };
    let a = signed(outer + 3 * (s(at) - s(at - step)));
    let b = signed(a + 3) >> 3;
    let a = signed(a + 4) >> 3;
    shift(data, at, -a);
    shift(data, at - step, b);
    a
}
