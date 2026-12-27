//! An H.264 decoder for the Constrained Baseline streams the ported video
//! pages play: `examples/textures/sintel.mp4`.
//!
//! In the browser this is `HTMLVideoElement`'s and `VideoDecoder`'s job, not
//! three.js', and there is no crate in the tree that does it. What is here is
//! ITU-T H.264 (08/2021) as far as that profile's progressive, single-slice,
//! single-reference form needs and no further: CAVLC, I and P slices, every
//! intra predictor, quarter-sample motion compensation, the 4x4 transform and
//! the deblocking filter. A stream that uses anything else — CABAC, B slices,
//! interlacing, several slices or reference frames, weighted prediction, the
//! 8x8 transform — is refused by name rather than decoded wrongly.
//!
//! The standard fixes every bit of the output, so the check is equality:
//! `tests/video_decode.rs` holds the frames to ffmpeg's.
//!
//! Section, table and equation numbers below are the standard's.

use std::rc::Rc;

/// Why a stream could not be decoded.
pub type Result<T> = std::result::Result<T, String>;

fn unsupported<T>(what: &str) -> Result<T> {
    Err(format!("H.264: {what} is not supported"))
}

/// A decoded picture in planar 4:2:0, cropped to what is shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct YuvImage {
    /// Luma width in samples.
    pub width: usize,
    /// Luma height in samples.
    pub height: usize,
    /// `width * height` luma samples, top row first.
    pub y: Vec<u8>,
    /// The Cb plane, half the size each way, rounded up.
    pub u: Vec<u8>,
    /// The Cr plane.
    pub v: Vec<u8>,
}

/// Bits of a NAL unit, emulation prevention bytes already removed.
struct Bits {
    data: Vec<u8>,
    at: usize,
    /// The position of `rbsp_stop_one_bit`: where the payload ends.
    end: usize,
}

impl Bits {
    /// 7.3.1: `00 00 03` escapes a byte sequence that would look like a start
    /// code; the `03` is not data.
    fn new(nal: &[u8]) -> Self {
        let mut data = Vec::with_capacity(nal.len());
        let mut zeros = 0;
        for &byte in nal {
            if zeros >= 2 && byte == 3 {
                zeros = 0;
                continue;
            }
            zeros = if byte == 0 { zeros + 1 } else { 0 };
            data.push(byte);
        }
        let end = match data.iter().rposition(|&byte| byte != 0) {
            Some(last) => last * 8 + 7 - data[last].trailing_zeros() as usize,
            None => 0,
        };
        Self { data, at: 0, end }
    }

    /// The next 32 bits, zeros past the end, without consuming them.
    fn peek32(&self) -> u32 {
        let byte = self.at / 8;
        let mut word = 0u64;
        for i in 0..5 {
            word = word << 8 | u64::from(self.data.get(byte + i).copied().unwrap_or(0));
        }
        (word >> (8 - self.at % 8)) as u32
    }

    fn skip(&mut self, n: usize) -> Result<()> {
        self.at += n;
        if self.at > self.end {
            return Err("H.264: the NAL unit ends early".into());
        }
        Ok(())
    }

    /// `u( n )`, for `n <= 32`.
    fn u(&mut self, n: usize) -> Result<u32> {
        if n == 0 {
            return Ok(0);
        }
        let value = self.peek32() >> (32 - n);
        self.skip(n)?;
        Ok(value)
    }

    fn flag(&mut self) -> Result<bool> {
        Ok(self.u(1)? == 1)
    }

    /// `ue( v )`, 9.1.
    fn ue(&mut self) -> Result<u32> {
        let zeros = self.peek32().leading_zeros() as usize;
        if zeros > 24 {
            return Err("H.264: an Exp-Golomb code is out of range".into());
        }
        self.skip(zeros)?;
        Ok(self.u(zeros + 1)? - 1)
    }

    /// `se( v )`, 9.1.1.
    fn se(&mut self) -> Result<i32> {
        let k = self.ue()? as i32;
        Ok(if k & 1 == 1 { (k + 1) / 2 } else { -(k / 2) })
    }

    fn more_data(&self) -> bool {
        self.at < self.end
    }

    /// A variable-length code: the index of the entry of `lens` / `codes` the
    /// next bits spell. A length of 0 is an unused entry.
    fn vlc(&mut self, lens: &[u8], codes: &[u8]) -> Result<usize> {
        let word = self.peek32();
        for (i, (&len, &code)) in lens.iter().zip(codes).enumerate() {
            if len > 0 && word >> (32 - u32::from(len)) == u32::from(code) {
                self.skip(len as usize)?;
                return Ok(i);
            }
        }
        Err("H.264: a CAVLC code is not in its table".into())
    }
}

/// The sequence parameter set, 7.3.2.1.1.
struct Sps {
    log2_max_frame_num: usize,
    poc_type: u32,
    log2_max_poc_lsb: usize,
    /// `PicWidthInMbs`, `PicHeightInMbs`.
    mb_width: usize,
    mb_height: usize,
    /// Cropped luma rectangle: x, y, width, height.
    crop: [usize; 4],
}

impl Sps {
    fn parse(nal: &[u8]) -> Result<Self> {
        let mut b = Bits::new(nal);
        b.skip(8)?;
        let profile = b.u(8)?;
        if profile != 66 {
            return unsupported(&format!("profile_idc {profile} (only Baseline, 66)"));
        }
        b.skip(16)?; // the constraint flags and level_idc
        b.ue()?; // seq_parameter_set_id
        let log2_max_frame_num = b.ue()? as usize + 4;
        let poc_type = b.ue()?;
        let mut log2_max_poc_lsb = 0;
        match poc_type {
            0 => log2_max_poc_lsb = b.ue()? as usize + 4,
            2 => {}
            _ => return unsupported("pic_order_cnt_type 1"),
        }
        if log2_max_frame_num > 16 || log2_max_poc_lsb > 16 {
            return Err("H.264: a counter length in the SPS is out of range".into());
        }
        if b.ue()? > 1 {
            return unsupported("more than one reference frame");
        }
        b.flag()?; // gaps_in_frame_num_value_allowed_flag
        let mb_width = b.ue()? as usize + 1;
        let mb_height = b.ue()? as usize + 1;
        // Level 6.2's MaxFS is 139264 macroblocks.
        if mb_width.saturating_mul(mb_height) > 139_264 {
            return Err("H.264: the picture size is out of range".into());
        }
        if !b.flag()? {
            return unsupported("interlaced coding");
        }
        b.flag()?; // direct_8x8_inference_flag
        let mut crop = [0, 0, mb_width * 16, mb_height * 16];
        if b.flag()? {
            let [left, right, top, bottom] =
                [b.ue()?, b.ue()?, b.ue()?, b.ue()?].map(|samples| samples as usize * 2);
            if left + right >= crop[2] || top + bottom >= crop[3] {
                return Err("H.264: the cropping rectangle is empty".into());
            }
            crop = [left, top, crop[2] - left - right, crop[3] - top - bottom];
        }
        Ok(Self {
            log2_max_frame_num,
            poc_type,
            log2_max_poc_lsb,
            mb_width,
            mb_height,
            crop,
        })
    }
}

/// The picture parameter set, 7.3.2.2.
struct Pps {
    bottom_field_pic_order: bool,
    pic_init_qp: i32,
    chroma_qp_index_offset: i32,
    deblocking_filter_control: bool,
}

impl Pps {
    fn parse(nal: &[u8]) -> Result<Self> {
        let mut b = Bits::new(nal);
        b.skip(8)?;
        b.ue()?; // pic_parameter_set_id
        b.ue()?; // seq_parameter_set_id
        if b.flag()? {
            return unsupported("CABAC");
        }
        let bottom_field_pic_order = b.flag()?;
        if b.ue()? != 0 {
            return unsupported("a second slice group");
        }
        b.ue()?; // num_ref_idx_l0_default_active_minus1: one frame is held
        b.ue()?; // num_ref_idx_l1_default_active_minus1
        if b.u(3)? != 0 {
            return unsupported("weighted prediction");
        }
        let pic_init_qp = 26 + b.se()?;
        b.se()?; // pic_init_qs_minus26
        let chroma_qp_index_offset = b.se()?;
        let deblocking_filter_control = b.flag()?;
        if b.flag()? {
            return unsupported("constrained intra prediction");
        }
        if b.flag()? {
            return unsupported("redundant coded pictures");
        }
        if b.more_data() {
            return unsupported("a High profile picture parameter set");
        }
        if !(0..=51).contains(&pic_init_qp) || !(-12..=12).contains(&chroma_qp_index_offset) {
            return Err("H.264: a quantiser in the PPS is out of range".into());
        }
        Ok(Self {
            bottom_field_pic_order,
            pic_init_qp,
            chroma_qp_index_offset,
            deblocking_filter_control,
        })
    }
}

/// One colour component of a picture, whole macroblocks.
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

    fn at(&self, x: usize, y: usize) -> i32 {
        i32::from(self.data[y * self.width + x])
    }

    fn set(&mut self, x: usize, y: usize, value: i32) {
        self.data[y * self.width + x] = value.clamp(0, 255) as u8;
    }

    /// 8.4.2.2: a motion vector may point outside the picture, where the edge
    /// samples repeat.
    fn clamped(&self, x: i32, y: i32) -> i32 {
        self.at(
            x.clamp(0, self.width as i32 - 1) as usize,
            y.clamp(0, self.height as i32 - 1) as usize,
        )
    }

    fn cropped(&self, [x, y, width, height]: [usize; 4]) -> Vec<u8> {
        (y..y + height)
            .flat_map(|row| &self.data[row * self.width + x..][..width])
            .copied()
            .collect()
    }
}

type Picture = [Plane; 3];

/// A macroblock's prediction, as its neighbours and the deblocking ask.
#[derive(Clone, Copy, PartialEq, Eq)]
enum MbKind {
    Intra4x4,
    /// `Intra_16x16` or `I_PCM`.
    Intra,
    Inter,
}

type Mv = [i32; 2];

/// What one picture's macroblocks leave behind for later ones and for the
/// deblocking filter. The 4x4 arrays are `mb_width * 4` blocks to a row,
/// the chroma ones `mb_width * 2`.
struct Fields {
    kind: Vec<MbKind>,
    qp: Vec<i32>,
    /// `total_coeff( coeff_token )` of each block: Y, Cb, Cr.
    coeffs: [Vec<u8>; 3],
    intra4x4: Vec<u8>,
    mv: Vec<Mv>,
}

/// `( x, y )` of each 4x4 block in decoding order, Figure 6-10.
const BLOCK_XY: [(usize, usize); 16] = [
    (0, 0),
    (1, 0),
    (0, 1),
    (1, 1),
    (2, 0),
    (3, 0),
    (2, 1),
    (3, 1),
    (0, 2),
    (1, 2),
    (0, 3),
    (1, 3),
    (2, 2),
    (3, 2),
    (2, 3),
    (3, 3),
];

/// The inverse of [`BLOCK_XY`].
fn block_index(x: usize, y: usize) -> usize {
    (x & 1) | (y & 1) << 1 | (x >> 1) << 2 | (y >> 1) << 3
}

/// Figure 8-8: the frame zig-zag, as `y * 4 + x`.
const ZIGZAG: [usize; 16] = [0, 1, 4, 8, 5, 2, 3, 6, 9, 12, 13, 10, 7, 11, 14, 15];

/// Equation 8-315's `v`.
const NORM_ADJUST: [[i32; 3]; 6] = [
    [10, 16, 13],
    [11, 18, 14],
    [13, 20, 16],
    [14, 23, 18],
    [16, 25, 20],
    [18, 29, 23],
];

fn norm_adjust(qp: i32, position: usize) -> i32 {
    let row = NORM_ADJUST[(qp % 6) as usize];
    match (position / 4 % 2, position % 2) {
        (0, 0) => row[0],
        (1, 1) => row[1],
        _ => row[2],
    }
}

/// Table 8-15: `QPc` from `qPI`.
fn chroma_qp(qp: i32, offset: i32) -> i32 {
    const HIGH: [i32; 22] = [
        29, 30, 31, 32, 32, 33, 34, 34, 35, 35, 36, 36, 37, 37, 37, 38, 38, 38, 39, 39, 39, 39,
    ];
    let index = (qp + offset).clamp(0, 51);
    if index < 30 {
        index
    } else {
        HIGH[index as usize - 30]
    }
}

/// 8.5.12: the residual of one 4x4 block, added to the prediction. `coeffs`
/// is scaled except where `dc` says the first one already is.
fn add_residual(plane: &mut Plane, x: usize, y: usize, coeffs: &[i32; 16], qp: i32, dc: bool) {
    let mut d = [0i32; 16];
    for (i, (d, &c)) in d.iter_mut().zip(coeffs).enumerate() {
        *d = if i == 0 && dc {
            c
        } else {
            (c * norm_adjust(qp, i)) << (qp / 6)
        };
    }
    fn butterfly(a: i32, b: i32, c: i32, d: i32) -> [i32; 4] {
        let (e, f) = (a + c, a - c);
        let (g, h) = ((b >> 1) - d, b + (d >> 1));
        [e + h, f + g, f - g, e - h]
    }
    for row in d.as_chunks_mut::<4>().0 {
        let out = butterfly(row[0], row[1], row[2], row[3]);
        row.copy_from_slice(&out);
    }
    for i in 0..4 {
        let column = butterfly(d[i], d[i + 4], d[i + 8], d[i + 12]);
        for (j, value) in column.into_iter().enumerate() {
            let at = plane.at(x + i, y + j);
            plane.set(x + i, y + j, at + ((value + 32) >> 6));
        }
    }
}

/// One slice being decoded: here always a whole picture.
struct SliceDecoder<'a> {
    b: Bits,
    pps: &'a Pps,
    mb_width: usize,
    picture: Picture,
    reference: Option<&'a Picture>,
    fields: Fields,
    qp: i32,
    mb_x: usize,
    mb_y: usize,
}

impl SliceDecoder<'_> {
    fn mb(&self) -> usize {
        self.mb_y * self.mb_width + self.mb_x
    }

    /// The macroblock holding 4x4 block `( x, y )` of the picture, if there is
    /// one there and it, or its part before block `current` of this
    /// macroblock, has been decoded (6.4.11, 6.4.12).
    fn available(&self, x: isize, y: isize, current: usize) -> Option<usize> {
        if x < 0 || y < 0 || x as usize >= self.mb_width * 4 {
            return None;
        }
        let (x, y) = (x as usize, y as usize);
        let mb = y / 4 * self.mb_width + x / 4;
        let decoded = mb < self.mb() || mb == self.mb() && block_index(x % 4, y % 4) < current;
        decoded.then_some(mb)
    }

    /// 9.2.1: `nC`, from the blocks to the left and above. `scale` is the
    /// component's blocks per macroblock.
    fn coeff_context(&self, component: usize, x: usize, y: usize, scale: usize) -> usize {
        let stride = self.mb_width * scale;
        let field = &self.fields.coeffs[component];
        let left = (x > 0).then(|| usize::from(field[y * stride + x - 1]));
        let above = (y > 0).then(|| usize::from(field[(y - 1) * stride + x]));
        match (left, above) {
            (Some(a), Some(b)) => (a + b).div_ceil(2),
            (a, b) => a.or(b).unwrap_or(0),
        }
    }

    /// 7.3.5.3.2, `residual_block_cavlc()`: `max` coefficients into `out` in
    /// scan order from `start`, which is already the zig-zag's (or, for chroma
    /// DC, the plain order). Returns `total_coeff`.
    fn residual_block(
        &mut self,
        context: Context,
        start: usize,
        max: usize,
        out: &mut [i32; 16],
    ) -> Result<u8> {
        let b = &mut self.b;
        let token = match context {
            Context::ChromaDc => b.vlc(&CHROMA_DC_TOKEN_LEN, &CHROMA_DC_TOKEN_BITS)?,
            Context::Blocks(8..) => {
                // Six fixed bits: `xxxxyy`, with 3 for no coefficients.
                let code = b.u(6)? as usize;
                if code == 3 {
                    0
                } else {
                    code + 4
                }
            }
            Context::Blocks(n) => {
                let table = match n {
                    0 | 1 => 0,
                    2 | 3 => 1,
                    _ => 2,
                };
                b.vlc(&TOKEN_LEN[table], &TOKEN_BITS[table])?
            }
        };
        let (total, trailing) = (token / 4, token % 4);
        if total > max || trailing > total {
            return Err("H.264: a block has too many coefficients".into());
        }
        if total == 0 {
            return Ok(0);
        }

        // 9.2.2: the levels, highest frequency first.
        let mut levels = [0i32; 16];
        let mut suffix_length = usize::from(total > 10 && trailing < 3);
        for (i, level) in levels.iter_mut().enumerate().take(total) {
            if i < trailing {
                *level = 1 - 2 * b.u(1)? as i32;
                continue;
            }
            let prefix = b.peek32().leading_zeros() as usize;
            if prefix > 15 {
                return Err("H.264: a level_prefix is out of range".into());
            }
            b.skip(prefix + 1)?;
            let mut code = (prefix << suffix_length) as i32;
            let size = match prefix {
                14 if suffix_length == 0 => 4,
                15 => 12,
                _ => suffix_length,
            };
            code += b.u(size)? as i32;
            if prefix == 15 && suffix_length == 0 {
                code += 15;
            }
            if i == trailing && trailing < 3 {
                code += 2;
            }
            *level = if code % 2 == 0 {
                (code + 2) >> 1
            } else {
                (-code - 1) >> 1
            };
            if suffix_length == 0 {
                suffix_length = 1;
            }
            if level.abs() > 3 << (suffix_length - 1) && suffix_length < 6 {
                suffix_length += 1;
            }
        }

        // 9.2.3: where they go.
        let mut zeros = if total == max {
            0
        } else if context == Context::ChromaDc {
            b.vlc(
                CHROMA_DC_ZEROS_LEN[total - 1],
                CHROMA_DC_ZEROS_BITS[total - 1],
            )?
        } else {
            b.vlc(ZEROS_LEN[total - 1], ZEROS_BITS[total - 1])?
        };
        if total + zeros > max {
            return Err("H.264: a block's run is too long".into());
        }
        let mut at = start + total + zeros - 1;
        for (i, &level) in levels[..total].iter().enumerate() {
            out[if context == Context::ChromaDc {
                at
            } else {
                ZIGZAG[at]
            }] = level;
            if i + 1 == total {
                break;
            }
            let run = if zeros > 0 {
                let table = zeros.min(7) - 1;
                b.vlc(RUN_LEN[table], RUN_BITS[table])?
            } else {
                0
            };
            if run > zeros {
                return Err("H.264: a block's run is too long".into());
            }
            zeros -= run;
            at -= run + 1;
        }
        Ok(total as u8)
    }

    /// 7.3.5: one macroblock that is not skipped.
    fn macroblock(&mut self, p_slice: bool) -> Result<()> {
        let mut mb_type = self.b.ue()?;
        if p_slice {
            if mb_type < 5 {
                return self.inter(mb_type);
            }
            mb_type -= 5;
        }
        let mb = self.mb();
        match mb_type {
            0 => {
                self.fields.kind[mb] = MbKind::Intra4x4;
                let modes = self.intra4x4_modes()?;
                let chroma_mode = self.b.ue()?;
                let cbp = self.coded_block_pattern(&INTRA_CBP)?;
                self.quantiser(cbp != 0)?;
                for (block, &mode) in modes.iter().enumerate() {
                    self.predict4x4(block, mode)?;
                    self.luma_block(block, cbp, None)?;
                }
                self.predict_chroma(chroma_mode)?;
                self.chroma_residual(cbp >> 4)
            }
            1..=24 => {
                self.fields.kind[mb] = MbKind::Intra;
                let t = mb_type - 1;
                let chroma_mode = self.b.ue()?;
                self.quantiser(true)?;
                self.predict16x16(t % 4)?;

                // 8.5.10: the sixteen DC coefficients are a block of their
                // own, transformed before the blocks they belong to.
                let (bx, by) = (self.mb_x * 4, self.mb_y * 4);
                let context = Context::Blocks(self.coeff_context(0, bx, by, 4));
                let mut dc = [0; 16];
                self.residual_block(context, 0, 16, &mut dc)?;
                hadamard(&mut dc);
                let scale = 16 * norm_adjust(self.qp, 0);
                let shift = self.qp / 6;
                for value in &mut dc {
                    *value = if shift >= 6 {
                        (*value * scale) << (shift - 6)
                    } else {
                        (*value * scale + (1 << (5 - shift))) >> (6 - shift)
                    };
                }
                let cbp = if t >= 12 { 15 } else { 0 };
                for (block, (x, y)) in BLOCK_XY.into_iter().enumerate() {
                    self.luma_block(block, cbp, Some(dc[y * 4 + x]))?;
                }
                self.predict_chroma(chroma_mode)?;
                self.chroma_residual(t / 4 % 3)
            }
            25 => {
                self.fields.kind[mb] = MbKind::Intra;
                self.pcm()
            }
            _ => Err("H.264: an mb_type is out of range".into()),
        }
    }

    /// 7.3.5's `I_PCM`: the samples themselves, byte aligned.
    fn pcm(&mut self) -> Result<()> {
        let pad = (8 - self.b.at % 8) % 8;
        self.b.skip(pad)?;
        for component in 0..3 {
            let size = if component == 0 { 16 } else { 8 };
            for y in 0..size {
                for x in 0..size {
                    let sample = self.b.u(8)? as i32;
                    let (x, y) = (self.mb_x * size + x, self.mb_y * size + y);
                    self.picture[component].set(x, y, sample);
                }
            }
            let blocks = size / 4;
            for y in 0..blocks {
                for x in 0..blocks {
                    let at =
                        (self.mb_y * blocks + y) * self.mb_width * blocks + self.mb_x * blocks + x;
                    self.fields.coeffs[component][at] = 16;
                }
            }
        }
        // 8.7.2.2: `qPp` of an `I_PCM` macroblock is 0.
        let mb = self.mb();
        self.fields.qp[mb] = 0;
        Ok(())
    }

    fn coded_block_pattern(&mut self, table: &[u8; 48]) -> Result<u32> {
        let code = self.b.ue()? as usize;
        match table.get(code) {
            Some(&cbp) => Ok(u32::from(cbp)),
            None => Err("H.264: a coded_block_pattern is out of range".into()),
        }
    }

    fn quantiser(&mut self, coded: bool) -> Result<()> {
        if coded {
            let delta = self.b.se()?;
            if !(-26..=25).contains(&delta) {
                return Err("H.264: an mb_qp_delta is out of range".into());
            }
            self.qp = (self.qp + delta + 52) % 52;
        }
        let mb = self.mb();
        self.fields.qp[mb] = self.qp;
        Ok(())
    }

    /// Luma block `block`'s coefficients, if `cbp` says it has any, and its
    /// residual. `dc` is an `Intra_16x16` block's, decoded beforehand.
    fn luma_block(&mut self, block: usize, cbp: u32, dc: Option<i32>) -> Result<()> {
        let (x, y) = BLOCK_XY[block];
        let (bx, by) = (self.mb_x * 4 + x, self.mb_y * 4 + y);
        let mut coeffs = [0; 16];
        let mut total = 0;
        if cbp >> (block / 4) & 1 == 1 {
            let context = Context::Blocks(self.coeff_context(0, bx, by, 4));
            let start = usize::from(dc.is_some());
            total = self.residual_block(context, start, 16 - start, &mut coeffs)?;
        }
        self.fields.coeffs[0][by * self.mb_width * 4 + bx] = total;
        if let Some(dc) = dc {
            coeffs[0] = dc;
        }
        if total > 0 || coeffs[0] != 0 {
            let qp = self.qp;
            add_residual(
                &mut self.picture[0],
                bx * 4,
                by * 4,
                &coeffs,
                qp,
                dc.is_some(),
            );
        }
        Ok(())
    }

    /// 8.5.11 and the residuals after it; `cbp` is `CodedBlockPatternChroma`.
    fn chroma_residual(&mut self, cbp: u32) -> Result<()> {
        let qp = chroma_qp(self.qp, self.pps.chroma_qp_index_offset);
        let mut dc = [[0i32; 4]; 2];
        if cbp > 0 {
            for dc in &mut dc {
                let mut c = [0; 16];
                self.residual_block(Context::ChromaDc, 0, 4, &mut c)?;
                let scale = 16 * norm_adjust(qp, 0);
                *dc = [
                    c[0] + c[1] + c[2] + c[3],
                    c[0] - c[1] + c[2] - c[3],
                    c[0] + c[1] - c[2] - c[3],
                    c[0] - c[1] - c[2] + c[3],
                ]
                .map(|f| ((f * scale) << (qp / 6)) >> 5);
            }
        }
        for component in 1..3 {
            for (block, &dc) in dc[component - 1].iter().enumerate() {
                let (bx, by) = (self.mb_x * 2 + block % 2, self.mb_y * 2 + block / 2);
                let mut coeffs = [0; 16];
                let mut total = 0;
                if cbp == 2 {
                    let context = Context::Blocks(self.coeff_context(component, bx, by, 2));
                    total = self.residual_block(context, 1, 15, &mut coeffs)?;
                }
                self.fields.coeffs[component][by * self.mb_width * 2 + bx] = total;
                coeffs[0] = dc;
                if total > 0 || coeffs[0] != 0 {
                    let plane = &mut self.picture[component];
                    add_residual(plane, bx * 4, by * 4, &coeffs, qp, true);
                }
            }
        }
        Ok(())
    }

    /// 8.3.1.1: each block's `Intra4x4PredMode`, from its neighbours' and the
    /// bits.
    fn intra4x4_modes(&mut self) -> Result<[u8; 16]> {
        const DC: u8 = 2;
        let stride = self.mb_width * 4;
        let mut modes = [0; 16];
        for (block, mode) in modes.iter_mut().enumerate() {
            let (x, y) = BLOCK_XY[block];
            let (bx, by) = (self.mb_x * 4 + x, self.mb_y * 4 + y);
            // A neighbour that is not `Intra_4x4` left DC in the field.
            let predicted = if bx == 0 || by == 0 {
                DC
            } else {
                let field = &self.fields.intra4x4;
                field[by * stride + bx - 1].min(field[(by - 1) * stride + bx])
            };
            *mode = if self.b.flag()? {
                predicted
            } else {
                let rem = self.b.u(3)? as u8;
                rem + u8::from(rem >= predicted)
            };
            self.fields.intra4x4[by * stride + bx] = *mode;
        }
        Ok(modes)
    }

    /// 8.3.1.2: the nine 4x4 predictors.
    fn predict4x4(&mut self, block: usize, mode: u8) -> Result<()> {
        let (x, y) = BLOCK_XY[block];
        let (bx, by) = (self.mb_x * 4 + x, self.mb_y * 4 + y);
        let (px, py) = (bx * 4, by * 4);
        let (left, above) = (bx > 0, by > 0);
        let above_right = self
            .available(bx as isize + 1, by as isize - 1, block)
            .is_some();
        let plane = &mut self.picture[0];

        // The thirteen neighbours in one line: `e[ 4 ]` is the corner,
        // `e[ 3 - i ]` is `p[ -1, i ]` and `e[ 5 + i ]` is `p[ i, -1 ]`.
        let mut e = [0i32; 13];
        if left {
            for i in 0..4 {
                e[3 - i] = plane.at(px - 1, py + i);
            }
        }
        if above {
            for i in 0..8 {
                let i = if above_right { i } else { i.min(3) };
                e[5 + i] = plane.at(px + i, py - 1);
            }
            if !above_right {
                let last = e[8];
                e[9..].fill(last);
            }
        }
        if left && above {
            e[4] = plane.at(px - 1, py - 1);
        }
        let usable = match mode {
            0 | 3 | 7 => above,
            1 | 8 => left,
            2 => true,
            4..=6 => left && above,
            _ => false,
        };
        if !usable {
            return Err("H.264: an intra predictor reads outside the picture".into());
        }

        let two = |i: usize| (e[i] + e[i + 1] + 1) >> 1;
        // The three-tap filter centred on `i`.
        let three = |i: usize| (e[i - 1] + 2 * e[i] + e[(i + 1).min(12)] + 2) >> 2;
        for y in 0..4usize {
            for x in 0..4usize {
                let value = match mode {
                    0 => e[5 + x],
                    1 => e[3 - y],
                    2 => {
                        let l: i32 = e[..4].iter().sum();
                        let a: i32 = e[5..9].iter().sum();
                        match (left, above) {
                            (true, true) => (l + a + 4) >> 3,
                            (true, false) => (l + 2) >> 2,
                            (false, true) => (a + 2) >> 2,
                            (false, false) => 128,
                        }
                    }
                    // Diagonal down left.
                    3 => three(6 + x + y),
                    // Diagonal down right.
                    4 => three(4 + x - y),
                    // Vertical right.
                    5 => {
                        let z = 2 * x as i32 - y as i32;
                        let i = (4 + x) - (y >> 1);
                        match z {
                            0 | 2 | 4 | 6 => two(i),
                            -1 => three(4),
                            1 | 3 | 5 => three(i),
                            // `p[ -1, y - 1 ]`, `p[ -1, y - 2 ]`, `p[ -1, y - 3 ]`
                            _ => three(5 - y),
                        }
                    }
                    // Horizontal down.
                    6 => {
                        let z = 2 * y as i32 - x as i32;
                        let i = 4 + (x >> 1) - y;
                        match z {
                            0 | 2 | 4 | 6 => two(i - 1),
                            -1 => three(4),
                            1 | 3 | 5 => three(i),
                            _ => three(3 + x),
                        }
                    }
                    // Vertical left.
                    7 => {
                        let i = 5 + x + (y >> 1);
                        if y % 2 == 0 {
                            two(i)
                        } else {
                            three(i + 1)
                        }
                    }
                    // Horizontal up.
                    _ => {
                        let z = x + 2 * y;
                        match z {
                            0 | 2 | 4 => two(2 - z / 2),
                            1 | 3 => three(2 - z / 2),
                            5 => (e[1] + 3 * e[0] + 2) >> 2,
                            _ => e[0],
                        }
                    }
                };
                plane.set(px + x, py + y, value);
            }
        }
        Ok(())
    }

    /// 8.3.3: the four 16x16 predictors.
    fn predict16x16(&mut self, mode: u32) -> Result<()> {
        let (px, py) = (self.mb_x * 16, self.mb_y * 16);
        let (left, above) = (px > 0, py > 0);
        let plane = &mut self.picture[0];
        let sum_left = |plane: &Plane| (0..16).map(|i| plane.at(px - 1, py + i)).sum::<i32>();
        let sum_above = |plane: &Plane| (0..16).map(|i| plane.at(px + i, py - 1)).sum::<i32>();
        let dc = match (left, above) {
            (true, true) => (sum_left(plane) + sum_above(plane) + 16) >> 5,
            (true, false) => (sum_left(plane) + 8) >> 4,
            (false, true) => (sum_above(plane) + 8) >> 4,
            (false, false) => 128,
        };
        predict_square(plane, px, py, 16, mode, |_, _| dc)
    }

    /// 8.3.4: the four chroma predictors.
    fn predict_chroma(&mut self, mode: u32) -> Result<()> {
        // `Intra_Chroma_DC, _Horizontal, _Vertical, _Plane`, in the 16x16
        // predictors' numbering.
        let Some(&mode) = [2, 1, 0, 3].get(mode as usize) else {
            return Err("H.264: an intra_chroma_pred_mode is out of range".into());
        };
        let (px, py) = (self.mb_x * 8, self.mb_y * 8);
        for plane in &mut self.picture[1..] {
            // Each 4x4 block has its own mean, 8-132 to 8-140.
            let mut dc = [[128; 2]; 2];
            for (by, row) in dc.iter_mut().enumerate() {
                for (bx, dc) in row.iter_mut().enumerate() {
                    let left = (px > 0).then(|| {
                        (0..4)
                            .map(|i| plane.at(px - 1, py + by * 4 + i))
                            .sum::<i32>()
                    });
                    let above = (py > 0).then(|| {
                        (0..4)
                            .map(|i| plane.at(px + bx * 4 + i, py - 1))
                            .sum::<i32>()
                    });
                    *dc = match (left, above) {
                        (Some(l), Some(a)) if bx == by => (l + a + 4) >> 3,
                        (Some(_), Some(a)) if bx == 1 => (a + 2) >> 2,
                        (Some(l), _) => (l + 2) >> 2,
                        (None, Some(a)) => (a + 2) >> 2,
                        (None, None) => 128,
                    };
                }
            }
            predict_square(plane, px, py, 8, mode, |x, y| dc[y / 4][x / 4])?;
        }
        Ok(())
    }

    /// 8.4.1.3: the motion vector predictor of the partition at 4x4 block
    /// `( x, y )` of this macroblock, `width` blocks wide.
    fn predict_mv(&self, x: usize, y: usize, width: usize, shape: Shape) -> Mv {
        let current = block_index(x, y);
        let (bx, by) = ((self.mb_x * 4 + x) as isize, (self.mb_y * 4 + y) as isize);
        // `None` is not available; `Some( None )` is intra, which has no
        // reference.
        let neighbour = |x: isize, y: isize| -> Option<Option<Mv>> {
            let mb = self.available(x, y, current)?;
            let inter = self.fields.kind[mb] == MbKind::Inter;
            Some(inter.then(|| self.fields.mv[y as usize * self.mb_width * 4 + x as usize]))
        };
        let a = neighbour(bx - 1, by);
        let b = neighbour(bx, by - 1);
        let c = neighbour(bx + width as isize, by - 1).or_else(|| neighbour(bx - 1, by - 1));

        let directional = match shape {
            Shape::Upper => b,
            Shape::Lower | Shape::Left => a,
            Shape::Right => c,
            Shape::Other => None,
        };
        if let Some(Some(mv)) = directional {
            return mv;
        }
        if b.is_none() && c.is_none() {
            if let Some(a) = a {
                return a.unwrap_or_default();
            }
        }
        let [a, b, c] = [a, b, c].map(Option::flatten);
        match (a, b, c) {
            (Some(mv), None, None) | (None, Some(mv), None) | (None, None, Some(mv)) => mv,
            _ => {
                let [a, b, c] = [a, b, c].map(Option::unwrap_or_default);
                [0, 1].map(|i| a[i].max(b[i]).min(a[i].min(b[i]).max(c[i])))
            }
        }
    }

    fn set_mv(&mut self, x: usize, y: usize, width: usize, height: usize, mv: Mv) {
        let stride = self.mb_width * 4;
        for row in y..y + height {
            let at = (self.mb_y * 4 + row) * stride + self.mb_x * 4 + x;
            self.fields.mv[at..at + width].fill(mv);
        }
    }

    /// One partition's vector, read and added to its prediction, and its
    /// samples.
    fn partition(
        &mut self,
        x: usize,
        y: usize,
        width: usize,
        height: usize,
        shape: Shape,
    ) -> Result<()> {
        let predicted = self.predict_mv(x, y, width, shape);
        let mut mv = [0; 2];
        for (mv, predicted) in mv.iter_mut().zip(predicted) {
            *mv = predicted + self.b.se()?;
            // Table A-1 allows no more at any level.
            if !(-32768..=32767).contains(mv) {
                return Err("H.264: a motion vector is out of range".into());
            }
        }
        self.set_mv(x, y, width, height, mv);
        self.compensate(x, y, width, height, mv)
    }

    /// 7.3.5.1 and .2: a `P` macroblock.
    fn inter(&mut self, mb_type: u32) -> Result<()> {
        let mb = self.mb();
        self.fields.kind[mb] = MbKind::Inter;
        match mb_type {
            0 => self.partition(0, 0, 4, 4, Shape::Other)?,
            1 => {
                self.partition(0, 0, 4, 2, Shape::Upper)?;
                self.partition(0, 2, 4, 2, Shape::Lower)?;
            }
            2 => {
                self.partition(0, 0, 2, 4, Shape::Left)?;
                self.partition(2, 0, 2, 4, Shape::Right)?;
            }
            _ => {
                let types = [self.b.ue()?, self.b.ue()?, self.b.ue()?, self.b.ue()?];
                for (i, sub_type) in types.into_iter().enumerate() {
                    let (width, height) = match sub_type {
                        0 => (2, 2),
                        1 => (2, 1),
                        2 => (1, 2),
                        3 => (1, 1),
                        _ => return Err("H.264: a sub_mb_type is out of range".into()),
                    };
                    let (x, y) = (i % 2 * 2, i / 2 * 2);
                    for dy in (0..2).step_by(height) {
                        for dx in (0..2).step_by(width) {
                            self.partition(x + dx, y + dy, width, height, Shape::Other)?;
                        }
                    }
                }
            }
        }
        let cbp = self.coded_block_pattern(&INTER_CBP)?;
        self.quantiser(cbp != 0)?;
        for block in 0..16 {
            self.luma_block(block, cbp, None)?;
        }
        self.chroma_residual(cbp >> 4)
    }

    /// 8.4.1.1: `P_Skip`.
    fn skipped(&mut self) -> Result<()> {
        let mb = self.mb();
        self.fields.kind[mb] = MbKind::Inter;
        self.fields.qp[mb] = self.qp;
        let still = |mb: usize, at: usize| {
            self.fields.kind[mb] == MbKind::Inter && self.fields.mv[at] == [0, 0]
        };
        let stride = self.mb_width * 4;
        let at = self.mb_y * 4 * stride + self.mb_x * 4;
        let mv = if self.mb_x == 0
            || self.mb_y == 0
            || still(mb - 1, at - 1)
            || still(mb - self.mb_width, at - stride)
        {
            [0, 0]
        } else {
            self.predict_mv(0, 0, 4, Shape::Other)
        };
        self.set_mv(0, 0, 4, 4, mv);
        self.compensate(0, 0, 4, 4, mv)
    }

    /// 8.4.2: a partition's samples from the reference picture.
    fn compensate(
        &mut self,
        x: usize,
        y: usize,
        width: usize,
        height: usize,
        mv: Mv,
    ) -> Result<()> {
        let Some(reference) = self.reference else {
            return Err("H.264: a P slice has no reference picture".into());
        };
        let (x, y) = (self.mb_x * 16 + x * 4, self.mb_y * 16 + y * 4);
        let (width, height) = (width * 4, height * 4);
        luma_samples(
            &reference[0],
            &mut self.picture[0],
            [x, y, width, height],
            mv,
        );

        // 8.4.2.2.2: chroma vectors are in eighths of its samples.
        let (dx, dy) = (mv[0] & 7, mv[1] & 7);
        for (from, to) in reference[1..].iter().zip(&mut self.picture[1..]) {
            for row in y / 2..(y + height) / 2 {
                for column in x / 2..(x + width) / 2 {
                    let sx = column as i32 + (mv[0] >> 3);
                    let sy = row as i32 + (mv[1] >> 3);
                    let value = (8 - dx) * (8 - dy) * from.clamped(sx, sy)
                        + dx * (8 - dy) * from.clamped(sx + 1, sy)
                        + (8 - dx) * dy * from.clamped(sx, sy + 1)
                        + dx * dy * from.clamped(sx + 1, sy + 1);
                    to.set(column, row, (value + 32) >> 6);
                }
            }
        }
        Ok(())
    }
}

/// Which `coeff_token` table a block reads.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Context {
    /// `nC`.
    Blocks(usize),
    /// `nC == -1`.
    ChromaDc,
}

/// The partitions 8.4.1.3 predicts from one neighbour, and the rest.
#[derive(Clone, Copy)]
enum Shape {
    Upper,
    Lower,
    Left,
    Right,
    Other,
}

/// 8.5.10's transform, in place.
fn hadamard(c: &mut [i32; 16]) {
    let step = |a: i32, b: i32, c: i32, d: i32| {
        [a + b + c + d, a + b - c - d, a - b - c + d, a - b + c - d]
    };
    for row in c.as_chunks_mut::<4>().0 {
        let out = step(row[0], row[1], row[2], row[3]);
        row.copy_from_slice(&out);
    }
    for i in 0..4 {
        let column = step(c[i], c[i + 4], c[i + 8], c[i + 12]);
        for (j, value) in column.into_iter().enumerate() {
            c[i + 4 * j] = value;
        }
    }
}

/// The 16x16 luma and 8x8 chroma predictors: vertical, horizontal, `dc`, plane.
fn predict_square(
    plane: &mut Plane,
    px: usize,
    py: usize,
    size: usize,
    mode: u32,
    dc: impl Fn(usize, usize) -> i32,
) -> Result<()> {
    let usable = match mode {
        0 => py > 0,
        1 => px > 0,
        2 => true,
        _ => px > 0 && py > 0,
    };
    if !usable {
        return Err("H.264: an intra predictor reads outside the picture".into());
    }
    // 8-116 to 8-121 and 8-144 to 8-149: a gradient fitted to the edges.
    let half = size as i32 / 2;
    let (mut a, mut b, mut c) = (0, 0, 0);
    if mode == 3 {
        let (mut h, mut v) = (0, 0);
        for i in 1..=half {
            let near = (half - 1 - i) as isize;
            let far = (half - 1 + i) as usize;
            let top = |x: isize| plane.at((px as isize + x) as usize, py - 1);
            let side = |y: isize| plane.at(px - 1, (py as isize + y) as usize);
            h += i * (top(far as isize) - top(near));
            v += i * (side(far as isize) - side(near));
        }
        let last = size - 1;
        a = 16 * (plane.at(px - 1, py + last) + plane.at(px + last, py - 1));
        (b, c) = if size == 16 {
            ((5 * h + 32) >> 6, (5 * v + 32) >> 6)
        } else {
            ((34 * h + 32) >> 6, (34 * v + 32) >> 6)
        };
    }
    for y in 0..size {
        for x in 0..size {
            let value = match mode {
                0 => plane.at(px + x, py - 1),
                1 => plane.at(px - 1, py + y),
                2 => dc(x, y),
                _ => {
                    let (x, y) = (x as i32 - (half - 1), y as i32 - (half - 1));
                    (a + b * x + c * y + 16) >> 5
                }
            };
            plane.set(px + x, py + y, value);
        }
    }
    Ok(())
}

/// 8.4.2.2.1: quarter-sample luma interpolation. Half samples are a six-tap
/// filter, quarter samples the mean of the two nearest whole or half ones.
fn luma_samples(from: &Plane, to: &mut Plane, [x, y, width, height]: [usize; 4], mv: Mv) {
    let (fx, fy) = (mv[0] & 3, mv[1] & 3);
    let (sx, sy) = (x as i32 + (mv[0] >> 2), y as i32 + (mv[1] >> 2));

    // The block and the margin the filter reaches: two before, three after.
    const STRIDE: usize = 21;
    let mut s = [0i32; STRIDE * STRIDE];
    let inside = sx >= 2
        && sy >= 2
        && sx + width as i32 + 3 <= from.width as i32
        && sy + height as i32 + 3 <= from.height as i32;
    for j in 0..height + 5 {
        let row = &mut s[j * STRIDE..][..width + 5];
        let y = sy + j as i32 - 2;
        if inside {
            let start = y as usize * from.width + sx as usize - 2;
            for (s, &sample) in row.iter_mut().zip(&from.data[start..]) {
                *s = i32::from(sample);
            }
        } else {
            for (i, s) in row.iter_mut().enumerate() {
                *s = from.clamped(sx + i as i32 - 2, y);
            }
        }
    }

    fn tap(s: &[i32], at: usize, step: usize) -> i32 {
        s[at - 2 * step] - 5 * s[at - step] + 20 * s[at] + 20 * s[at + step] - 5 * s[at + 2 * step]
            + s[at + 3 * step]
    }
    let clip = |value: i32| ((value + 16) >> 5).clamp(0, 255);

    // `j` needs the horizontal half samples of every row, unrounded.
    let mut rows = [0i32; STRIDE * STRIDE];
    if fx == 2 && fy != 0 || fy == 2 && fx != 0 {
        for j in 0..height + 5 {
            for i in 2..width + 2 {
                let at = j * STRIDE + i;
                rows[at] = tap(&s, at, 1);
            }
        }
    }

    for j in 0..height {
        for i in 0..width {
            let at = (j + 2) * STRIDE + i + 2;
            // Figure 8-4's names. `b` and `h` lie right of and below `G`,
            // `s` and `m` are the same one row down and one column right.
            let g = |at: usize| s[at];
            let b = |at: usize| clip(tap(&s, at, 1));
            let h = |at: usize| clip(tap(&s, at, STRIDE));
            let centre = || ((tap(&rows, at, STRIDE) + 512) >> 10).clamp(0, 255);
            let mean = |p: i32, q: i32| (p + q + 1) >> 1;
            let below = at + STRIDE * usize::from(fy == 3);
            let right = at + usize::from(fx == 3);
            let value = match (fx, fy) {
                (0, 0) => g(at),
                (2, 0) => b(at),
                (0, 2) => h(at),
                (2, 2) => centre(),
                (_, 0) => mean(g(right), b(at)),
                (0, _) => mean(g(below), h(at)),
                (2, _) => mean(b(below), centre()),
                (_, 2) => mean(h(right), centre()),
                _ => mean(b(below), h(right)),
            };
            to.set(x + i, y + j, value);
        }
    }
}

/// A slice's deblocking parameters, 7.4.3.
struct Deblock {
    offset_a: i32,
    offset_b: i32,
}

/// 8.7: the deblocking filter over a whole picture, macroblock by macroblock.
fn deblock(
    picture: &mut Picture,
    fields: &Fields,
    mb_width: usize,
    chroma_offset: i32,
    params: &Deblock,
) {
    let stride = mb_width * 4;
    for (mb, &kind) in fields.kind.iter().enumerate() {
        let (mb_x, mb_y) = (mb % mb_width, mb / mb_width);
        for vertical in [true, false] {
            for edge in 0..4 {
                // The picture's own border is not an edge.
                let other_mb = match (edge, vertical) {
                    (0, true) if mb_x == 0 => continue,
                    (0, true) => mb - 1,
                    (0, false) if mb_y == 0 => continue,
                    (0, false) => mb - mb_width,
                    _ => mb,
                };

                // 8.7.2.1: `bS` of each 4x4 block along the edge.
                let mut strength = [0u8; 4];
                for (i, strength) in strength.iter_mut().enumerate() {
                    let (x, y) = if vertical { (edge, i) } else { (i, edge) };
                    let q = (mb_y * 4 + y) * stride + mb_x * 4 + x;
                    let p = if vertical { q - 1 } else { q - stride };
                    let (mp, mq) = (fields.mv[p], fields.mv[q]);
                    *strength = if kind != MbKind::Inter || fields.kind[other_mb] != MbKind::Inter {
                        if edge == 0 {
                            4
                        } else {
                            3
                        }
                    } else if fields.coeffs[0][p] > 0 || fields.coeffs[0][q] > 0 {
                        2
                    } else {
                        u8::from((mp[0] - mq[0]).abs() >= 4 || (mp[1] - mq[1]).abs() >= 4)
                    };
                }
                if strength == [0; 4] {
                    continue;
                }

                for (component, plane) in picture.iter_mut().enumerate() {
                    let chroma = component > 0;
                    // 4:2:0 chroma has the luma edges 0 and 2, at half scale.
                    if chroma && edge % 2 == 1 {
                        continue;
                    }
                    let (size, at) = if chroma {
                        (8, edge * 2)
                    } else {
                        (16, edge * 4)
                    };
                    let qp = |mb: usize| {
                        if chroma {
                            chroma_qp(fields.qp[mb], chroma_offset)
                        } else {
                            fields.qp[mb]
                        }
                    };
                    let qp = (qp(other_mb) + qp(mb) + 1) >> 1;
                    let index_a = (qp + params.offset_a).clamp(0, 51) as usize;
                    let index_b = (qp + params.offset_b).clamp(0, 51) as usize;
                    let limits = (i32::from(ALPHA[index_a]), i32::from(BETA[index_b]));
                    if limits.0 == 0 || limits.1 == 0 {
                        continue;
                    }
                    let (x, y) = (mb_x * size, mb_y * size);
                    let (mut q0, along, across) = if vertical {
                        (y * plane.width + x + at, plane.width, 1)
                    } else {
                        ((y + at) * plane.width + x, 1, plane.width)
                    };
                    for i in 0..size {
                        let bs = strength[i * 4 / size];
                        if bs > 0 {
                            let tc0 = if bs < 4 {
                                i32::from(TC0[index_a][bs as usize - 1])
                            } else {
                                0
                            };
                            filter_line(&mut plane.data, q0, across, limits, bs, tc0, chroma);
                        }
                        q0 += along;
                    }
                }
            }
        }
    }
}

/// 8.7.2.3 and 8.7.2.4: the samples either side of one point of an edge.
fn filter_line(
    data: &mut [u8],
    q0_at: usize,
    step: usize,
    (alpha, beta): (i32, i32),
    strength: u8,
    tc0: i32,
    chroma: bool,
) {
    let q = |data: &[u8], i: usize| i32::from(data[q0_at + i * step]);
    let p = |data: &[u8], i: usize| i32::from(data[q0_at - (i + 1) * step]);
    let (p0, p1, q0, q1) = (p(data, 0), p(data, 1), q(data, 0), q(data, 1));
    if (p0 - q0).abs() >= alpha || (p1 - p0).abs() >= beta || (q1 - q0).abs() >= beta {
        return;
    }
    if chroma {
        let (np, nq) = if strength < 4 {
            let tc = tc0 + 1;
            let delta = ((((q0 - p0) << 2) + (p1 - q1) + 4) >> 3).clamp(-tc, tc);
            (p0 + delta, q0 - delta)
        } else {
            ((2 * p1 + p0 + q1 + 2) >> 2, (2 * q1 + q0 + p1 + 2) >> 2)
        };
        data[q0_at - step] = np.clamp(0, 255) as u8;
        data[q0_at] = nq.clamp(0, 255) as u8;
        return;
    }

    let (p2, q2) = (p(data, 2), q(data, 2));
    let (flat_p, flat_q) = ((p2 - p0).abs() < beta, (q2 - q0).abs() < beta);
    if strength < 4 {
        let tc = tc0 + i32::from(flat_p) + i32::from(flat_q);
        let delta = ((((q0 - p0) << 2) + (p1 - q1) + 4) >> 3).clamp(-tc, tc);
        data[q0_at - step] = (p0 + delta).clamp(0, 255) as u8;
        data[q0_at] = (q0 - delta).clamp(0, 255) as u8;
        let middle = (p0 + q0 + 1) >> 1;
        if flat_p {
            let change = ((p2 + middle - (p1 << 1)) >> 1).clamp(-tc0, tc0);
            data[q0_at - 2 * step] = (p1 + change) as u8;
        }
        if flat_q {
            let change = ((q2 + middle - (q1 << 1)) >> 1).clamp(-tc0, tc0);
            data[q0_at + step] = (q1 + change) as u8;
        }
        return;
    }
    let small = (p0 - q0).abs() < (alpha >> 2) + 2;
    if small && flat_p {
        let p3 = p(data, 3);
        data[q0_at - step] = ((p2 + 2 * p1 + 2 * p0 + 2 * q0 + q1 + 4) >> 3) as u8;
        data[q0_at - 2 * step] = ((p2 + p1 + p0 + q0 + 2) >> 2) as u8;
        data[q0_at - 3 * step] = ((2 * p3 + 3 * p2 + p1 + p0 + q0 + 4) >> 3) as u8;
    } else {
        data[q0_at - step] = ((2 * p1 + p0 + q1 + 2) >> 2) as u8;
    }
    if small && flat_q {
        let q3 = q(data, 3);
        data[q0_at] = ((p1 + 2 * p0 + 2 * q0 + 2 * q1 + q2 + 4) >> 3) as u8;
        data[q0_at + step] = ((p0 + q0 + q1 + q2 + 2) >> 2) as u8;
        data[q0_at + 2 * step] = ((2 * q3 + 3 * q2 + q1 + q0 + p0 + 4) >> 3) as u8;
    } else {
        data[q0_at] = ((2 * q1 + q0 + p1 + 2) >> 2) as u8;
    }
}

/// A decoder for one stream, set up from its `avcC` record.
pub struct Decoder {
    sps: Sps,
    pps: Pps,
    /// Bytes in the length before each NAL unit of a sample.
    length_size: usize,
    /// The last picture later ones may predict from.
    reference: Option<Rc<Picture>>,
}

impl Decoder {
    /// A decoder for the stream an `AVCDecoderConfigurationRecord` (ISO/IEC
    /// 14496-15, 5.3.3.1) describes: the `description` of a WebCodecs
    /// `VideoDecoderConfig`.
    pub fn new(avcc: &[u8]) -> Result<Self> {
        let short = || "H.264: the avcC record ends early".to_string();
        let length_size = usize::from(avcc.get(4).ok_or_else(short)? & 3) + 1;
        let mut at = 5;
        let mut set = |mask: u8, name: &str| -> Result<&[u8]> {
            let count = avcc.get(at).ok_or_else(short)? & mask;
            if count != 1 {
                return unsupported(&format!("a stream with {count} {name} parameter sets"));
            }
            let length = avcc.get(at + 1..at + 3).ok_or_else(short)?;
            let length = usize::from(u16::from_be_bytes([length[0], length[1]]));
            let nal = avcc.get(at + 3..at + 3 + length).ok_or_else(short)?;
            at += 3 + length;
            Ok(nal)
        };
        let sps = Sps::parse(set(0x1f, "sequence")?)?;
        let pps = Pps::parse(set(0xff, "picture")?)?;
        Ok(Self {
            sps,
            pps,
            length_size,
            reference: None,
        })
    }

    /// Decode one access unit, as MP4 stores it: each NAL unit after its
    /// length. Samples go in in decoding order, starting at a sync sample,
    /// which for the streams accepted here is also the order they are shown.
    pub fn decode(&mut self, sample: &[u8]) -> Result<YuvImage> {
        let mut rest = sample;
        let mut picture = None;
        while !rest.is_empty() {
            if rest.len() < self.length_size {
                return Err("H.264: a sample ends inside a NAL unit's length".into());
            }
            let (length, after) = rest.split_at(self.length_size);
            let length = length
                .iter()
                .fold(0usize, |length, &byte| length << 8 | usize::from(byte));
            if length == 0 || length > after.len() {
                return Err("H.264: a sample ends inside a NAL unit".into());
            }
            let (nal, after) = after.split_at(length);
            rest = after;
            match nal[0] & 31 {
                1 | 5 if picture.is_some() => {
                    return unsupported("more than one slice to a picture");
                }
                1 | 5 => picture = Some(self.slice(nal)?),
                2..=4 => return unsupported("data partitioning"),
                7 | 8 => return unsupported("a parameter set inside the stream"),
                // SEI, delimiters, end markers, filler: nothing to decode.
                _ => {}
            }
        }
        let Some(picture) = picture else {
            return Err("H.264: a sample holds no picture".into());
        };
        let [x, y, width, height] = self.sps.crop;
        let half = [x / 2, y / 2, width.div_ceil(2), height.div_ceil(2)];
        Ok(YuvImage {
            width,
            height,
            y: picture[0].cropped([x, y, width, height]),
            u: picture[1].cropped(half),
            v: picture[2].cropped(half),
        })
    }

    /// 7.3.3 and 7.3.4: the slice header, the macroblocks, the filter.
    fn slice(&mut self, nal: &[u8]) -> Result<Rc<Picture>> {
        let (sps, pps) = (&self.sps, &self.pps);
        let ref_idc = nal[0] >> 5 & 3;
        let idr = nal[0] & 31 == 5;
        let mut b = Bits::new(nal);
        b.skip(8)?;
        if b.ue()? != 0 {
            return unsupported("more than one slice to a picture");
        }
        let p_slice = match b.ue()? % 5 {
            0 => true,
            2 => false,
            _ => return unsupported("a B, SP or SI slice"),
        };
        if idr && p_slice {
            return Err("H.264: an IDR picture has a P slice".into());
        }
        b.ue()?; // pic_parameter_set_id
        b.u(sps.log2_max_frame_num)?;
        if idr {
            b.ue()?; // idr_pic_id
        }
        if sps.poc_type == 0 {
            b.u(sps.log2_max_poc_lsb)?;
            if pps.bottom_field_pic_order {
                b.se()?;
            }
        }
        if p_slice {
            // One reference frame is held, so more indices are more names
            // for it, and each macroblock would then carry one.
            if b.flag()? && b.ue()? != 0 {
                return unsupported("more than one reference index");
            }
            if b.flag()? {
                return unsupported("reference list modification");
            }
        }
        if ref_idc != 0 {
            if idr {
                b.flag()?; // no_output_of_prior_pics_flag
            }
            if b.flag()? {
                return unsupported("a long-term reference or a marking operation");
            }
        }
        let qp = pps.pic_init_qp + b.se()?;
        if !(0..=51).contains(&qp) {
            return Err("H.264: a slice's quantiser is out of range".into());
        }
        let mut filter = Some(Deblock {
            offset_a: 0,
            offset_b: 0,
        });
        if pps.deblocking_filter_control {
            // 2 is "not across slices", and there is one slice.
            if b.ue()? == 1 {
                filter = None;
            } else {
                let offsets = [b.se()?, b.se()?];
                if offsets.iter().any(|offset| !(-6..=6).contains(offset)) {
                    return Err("H.264: a deblocking offset is out of range".into());
                }
                filter = Some(Deblock {
                    offset_a: offsets[0] * 2,
                    offset_b: offsets[1] * 2,
                });
            }
        }

        let (mb_width, mbs) = (sps.mb_width, sps.mb_width * sps.mb_height);
        let (width, height) = (mb_width * 16, sps.mb_height * 16);
        let mut slice = SliceDecoder {
            b,
            pps,
            mb_width,
            picture: [
                Plane::new(width, height),
                Plane::new(width / 2, height / 2),
                Plane::new(width / 2, height / 2),
            ],
            reference: self.reference.as_deref(),
            fields: Fields {
                kind: vec![MbKind::Intra; mbs],
                qp: vec![0; mbs],
                coeffs: [vec![0; mbs * 16], vec![0; mbs * 4], vec![0; mbs * 4]],
                intra4x4: vec![2; mbs * 16],
                mv: vec![[0, 0]; mbs * 16],
            },
            qp,
            mb_x: 0,
            mb_y: 0,
        };
        let mut mb = 0;
        while mb < mbs {
            let skip = if p_slice { slice.b.ue()? as usize } else { 0 };
            if skip > mbs - mb {
                return Err("H.264: a slice skips past the end of the picture".into());
            }
            for _ in 0..skip {
                (slice.mb_x, slice.mb_y) = (mb % mb_width, mb / mb_width);
                slice.skipped()?;
                mb += 1;
            }
            if mb == mbs {
                break;
            }
            if !slice.b.more_data() {
                return unsupported("more than one slice to a picture");
            }
            (slice.mb_x, slice.mb_y) = (mb % mb_width, mb / mb_width);
            slice.macroblock(p_slice)?;
            mb += 1;
        }

        // Intra prediction reads unfiltered samples, so the filter waits for
        // the whole picture; inter prediction reads filtered ones.
        if let Some(filter) = filter {
            deblock(
                &mut slice.picture,
                &slice.fields,
                mb_width,
                pps.chroma_qp_index_offset,
                &filter,
            );
        }
        let picture = Rc::new(slice.picture);
        if ref_idc != 0 {
            self.reference = Some(picture.clone());
        }
        Ok(picture)
    }
}

/// Table 9-4: `coded_block_pattern` for `Intra_4x4`, by `codeNum`.
const INTRA_CBP: [u8; 48] = [
    47, 31, 15, 0, 23, 27, 29, 30, 7, 11, 13, 14, 39, 43, 45, 46, 16, 3, 5, 10, 12, 19, 21, 26, 28,
    35, 37, 42, 44, 1, 2, 4, 8, 17, 18, 20, 24, 6, 9, 22, 25, 32, 33, 34, 36, 40, 38, 41,
];

/// Table 9-4: `coded_block_pattern` for `Inter`.
const INTER_CBP: [u8; 48] = [
    0, 16, 1, 2, 4, 8, 32, 3, 5, 10, 12, 15, 47, 7, 11, 13, 14, 6, 9, 31, 35, 37, 42, 44, 33, 34,
    36, 40, 39, 43, 45, 46, 17, 18, 20, 24, 19, 21, 26, 28, 23, 27, 29, 30, 22, 25, 38, 41,
];

// Table 9-5, `coeff_token`: code lengths and codes, indexed by
// `TotalCoeff * 4 + TrailingOnes`, for `0 <= nC < 2`, `2 <= nC < 4` and
// `4 <= nC < 8`.
#[rustfmt::skip]
const TOKEN_LEN: [[u8; 68]; 3] = [
    [
         1, 0, 0, 0,
         6, 2, 0, 0,     8, 6, 3, 0,     9, 8, 7, 5,    10, 9, 8, 6,
        11,10, 9, 7,    13,11,10, 8,    13,13,11, 9,    13,13,13,10,
        14,14,13,11,    14,14,14,13,    15,15,14,14,    15,15,15,14,
        16,15,15,15,    16,16,16,15,    16,16,16,16,    16,16,16,16,
    ],
    [
         2, 0, 0, 0,
         6, 2, 0, 0,     6, 5, 3, 0,     7, 6, 6, 4,     8, 6, 6, 4,
         8, 7, 7, 5,     9, 8, 8, 6,    11, 9, 9, 6,    11,11,11, 7,
        12,11,11, 9,    12,12,12,11,    12,12,12,11,    13,13,13,12,
        13,13,13,13,    13,14,13,13,    14,14,14,13,    14,14,14,14,
    ],
    [
         4, 0, 0, 0,
         6, 4, 0, 0,     6, 5, 4, 0,     6, 5, 5, 4,     7, 5, 5, 4,
         7, 5, 5, 4,     7, 6, 6, 4,     7, 6, 6, 4,     8, 7, 7, 5,
         8, 8, 7, 6,     9, 8, 8, 7,     9, 9, 8, 8,     9, 9, 9, 8,
        10, 9, 9, 9,    10,10,10,10,    10,10,10,10,    10,10,10,10,
    ],
];

#[rustfmt::skip]
const TOKEN_BITS: [[u8; 68]; 3] = [
    [
         1, 0, 0, 0,
         5, 1, 0, 0,     7, 4, 1, 0,     7, 6, 5, 3,     7, 6, 5, 3,
         7, 6, 5, 4,    15, 6, 5, 4,    11,14, 5, 4,     8,10,13, 4,
        15,14, 9, 4,    11,10,13,12,    15,14, 9,12,    11,10,13, 8,
        15, 1, 9,12,    11,14,13, 8,     7,10, 9,12,     4, 6, 5, 8,
    ],
    [
         3, 0, 0, 0,
        11, 2, 0, 0,     7, 7, 3, 0,     7,10, 9, 5,     7, 6, 5, 4,
         4, 6, 5, 6,     7, 6, 5, 8,    15, 6, 5, 4,    11,14,13, 4,
        15,10, 9, 4,    11,14,13,12,     8,10, 9, 8,    15,14,13,12,
        11,10, 9,12,     7,11, 6, 8,     9, 8,10, 1,     7, 6, 5, 4,
    ],
    [
        15, 0, 0, 0,
        15,14, 0, 0,    11,15,13, 0,     8,12,14,12,    15,10,11,11,
        11, 8, 9,10,     9,14,13, 9,     8,10, 9, 8,    15,14,13,13,
        11,14,10,12,    15,10,13,12,    11,14, 9,12,     8,10,13, 8,
        13, 7, 9,12,     9,12,11,10,     5, 8, 7, 6,     1, 4, 3, 2,
    ],
];

/// Table 9-5 for `nC == -1`.
const CHROMA_DC_TOKEN_LEN: [u8; 20] = [2, 0, 0, 0, 6, 1, 0, 0, 6, 6, 3, 0, 6, 7, 7, 6, 6, 8, 8, 7];
const CHROMA_DC_TOKEN_BITS: [u8; 20] = [1, 0, 0, 0, 7, 1, 0, 0, 4, 6, 1, 0, 3, 3, 2, 5, 2, 3, 2, 0];

// Tables 9-7 and 9-8, `total_zeros`, by `total_coeff - 1`.
const ZEROS_LEN: [&[u8]; 15] = [
    &[1, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 9],
    &[3, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 6, 6, 6, 6],
    &[4, 3, 3, 3, 4, 4, 3, 3, 4, 5, 5, 6, 5, 6],
    &[5, 3, 4, 4, 3, 3, 3, 4, 3, 4, 5, 5, 5],
    &[4, 4, 4, 3, 3, 3, 3, 3, 4, 5, 4, 5],
    &[6, 5, 3, 3, 3, 3, 3, 3, 4, 3, 6],
    &[6, 5, 3, 3, 3, 2, 3, 4, 3, 6],
    &[6, 4, 5, 3, 2, 2, 3, 3, 6],
    &[6, 6, 4, 2, 2, 3, 2, 5],
    &[5, 5, 3, 2, 2, 2, 4],
    &[4, 4, 3, 3, 1, 3],
    &[4, 4, 2, 1, 3],
    &[3, 3, 1, 2],
    &[2, 2, 1],
    &[1, 1],
];
const ZEROS_BITS: [&[u8]; 15] = [
    &[1, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 3, 2, 1],
    &[7, 6, 5, 4, 3, 5, 4, 3, 2, 3, 2, 3, 2, 1, 0],
    &[5, 7, 6, 5, 4, 3, 4, 3, 2, 3, 2, 1, 1, 0],
    &[3, 7, 5, 4, 6, 5, 4, 3, 3, 2, 2, 1, 0],
    &[5, 4, 3, 7, 6, 5, 4, 3, 2, 1, 1, 0],
    &[1, 1, 7, 6, 5, 4, 3, 2, 1, 1, 0],
    &[1, 1, 5, 4, 3, 3, 2, 1, 1, 0],
    &[1, 1, 1, 3, 3, 2, 2, 1, 0],
    &[1, 0, 1, 3, 2, 1, 1, 1],
    &[1, 0, 1, 3, 2, 1, 1],
    &[0, 1, 1, 2, 1, 3],
    &[0, 1, 1, 1, 1],
    &[0, 1, 1, 1],
    &[0, 1, 1],
    &[0, 1],
];

/// Table 9-9 (a).
const CHROMA_DC_ZEROS_LEN: [&[u8]; 3] = [&[1, 2, 3, 3], &[1, 2, 2], &[1, 1]];
const CHROMA_DC_ZEROS_BITS: [&[u8]; 3] = [&[1, 1, 1, 0], &[1, 1, 0], &[1, 0]];

// Table 9-10, `run_before`, by `min( zerosLeft, 7 ) - 1`.
const RUN_LEN: [&[u8]; 7] = [
    &[1, 1],
    &[1, 2, 2],
    &[2, 2, 2, 2],
    &[2, 2, 2, 3, 3],
    &[2, 2, 3, 3, 3, 3],
    &[2, 3, 3, 3, 3, 3, 3],
    &[3, 3, 3, 3, 3, 3, 3, 4, 5, 6, 7, 8, 9, 10, 11],
];
const RUN_BITS: [&[u8]; 7] = [
    &[1, 0],
    &[1, 1, 0],
    &[3, 2, 1, 0],
    &[3, 2, 1, 1, 0],
    &[3, 2, 3, 2, 1, 0],
    &[3, 0, 1, 3, 2, 5, 4],
    &[7, 6, 5, 4, 3, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1],
];

/// Table 8-16, `alpha'`.
#[rustfmt::skip]
const ALPHA: [u8; 52] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    4, 4, 5, 6, 7, 8, 9, 10, 12, 13, 15, 17, 20, 22, 25, 28, 32, 36, 40, 45, 50, 56, 63, 71, 80,
    90, 101, 113, 127, 144, 162, 182, 203, 226, 255, 255,
];

/// Table 8-16, `beta'`.
#[rustfmt::skip]
const BETA: [u8; 52] = [
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13, 14, 14,
    15, 15, 16, 16, 17, 17, 18, 18,
];

/// Table 8-17, `t'C0` for `bS` 1, 2 and 3.
#[rustfmt::skip]
const TC0: [[u8; 3]; 52] = [
    [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0],
    [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0],
    [0, 0, 0], [0, 0, 1], [0, 0, 1], [0, 0, 1], [0, 0, 1], [0, 1, 1], [0, 1, 1], [1, 1, 1],
    [1, 1, 1], [1, 1, 1], [1, 1, 1], [1, 1, 2], [1, 1, 2], [1, 1, 2], [1, 1, 2], [1, 2, 3],
    [1, 2, 3], [2, 2, 3], [2, 2, 4], [2, 3, 4], [2, 3, 4], [3, 3, 5], [3, 4, 6], [3, 4, 6],
    [4, 5, 7], [4, 5, 8], [4, 6, 9], [5, 7, 10], [6, 8, 11], [6, 8, 13], [7, 10, 14], [8, 11, 16],
    [9, 12, 18], [10, 13, 20], [11, 15, 23], [13, 17, 25],
];

#[cfg(test)]
mod tests {
    use super::*;

    /// A mistyped table is almost never still a prefix code.
    #[test]
    fn every_code_table_is_a_prefix_code() {
        let tokens = TOKEN_LEN
            .iter()
            .zip(&TOKEN_BITS)
            .map(|(l, b)| (&l[..], &b[..]));
        let zeros = ZEROS_LEN.iter().zip(&ZEROS_BITS).map(|(l, b)| (*l, *b));
        let runs = RUN_LEN.iter().zip(&RUN_BITS).map(|(l, b)| (*l, *b));
        let dc = CHROMA_DC_ZEROS_LEN
            .iter()
            .zip(&CHROMA_DC_ZEROS_BITS)
            .map(|(l, b)| (*l, *b));
        let dc_token = [(&CHROMA_DC_TOKEN_LEN[..], &CHROMA_DC_TOKEN_BITS[..])];
        for (lens, codes) in tokens.chain(zeros).chain(runs).chain(dc).chain(dc_token) {
            assert_eq!(lens.len(), codes.len());
            let codes: Vec<String> = lens
                .iter()
                .zip(codes)
                .filter(|(len, _)| **len > 0)
                .map(|(&len, &code)| format!("{code:0len$b}", len = len as usize))
                .collect();
            for (i, a) in codes.iter().enumerate() {
                assert_eq!(
                    a.len(),
                    *lens.iter().filter(|l| **l > 0).nth(i).unwrap() as usize
                );
                for (j, b) in codes.iter().enumerate() {
                    assert!(i == j || !b.starts_with(a.as_str()), "{a} begins {b}");
                }
            }
        }
    }

    #[test]
    fn the_coded_block_patterns_are_permutations() {
        for table in [INTRA_CBP, INTER_CBP] {
            let mut sorted = table;
            sorted.sort_unstable();
            assert!(sorted.iter().enumerate().all(|(i, &cbp)| i == cbp as usize));
        }
    }

    #[test]
    fn exp_golomb_codes_and_emulation_prevention() {
        // 1 010 011 00100 00101, then the stop bit.
        let mut b = Bits::new(&[0b1010_0110, 0b0100_0010, 0b1100_0000]);
        assert_eq!(b.ue(), Ok(0));
        assert_eq!(b.se(), Ok(1));
        assert_eq!(b.se(), Ok(-1));
        assert_eq!(b.ue(), Ok(3));
        assert_eq!(b.ue(), Ok(4));
        assert!(!b.more_data());
        assert!(b.ue().is_err());

        assert_eq!(
            Bits::new(&[0, 0, 3, 1, 0, 0, 3, 0, 0, 3]).data,
            [0, 0, 1, 0, 0, 0, 0]
        );
    }
}
