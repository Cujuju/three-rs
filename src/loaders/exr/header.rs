//! `parseHeader()` of `EXRLoader.js`: the attributes of each part.

use super::error;
use super::reader::Reader;
use crate::error::Error;
use crate::extras::from_half_float;

const MAGIC: u32 = 20_000_630;
const SINGLE_TILE: u8 = 1 << 1;
const DEEP: u8 = 1 << 3;
const MULTI_PART: u8 = 1 << 4;

/// How a channel's samples are stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExrPixelType {
    /// 32-bit unsigned integers, which `EXRLoader` does not show.
    Uint,
    /// 16-bit floats.
    Half,
    /// 32-bit floats.
    Float,
}

impl ExrPixelType {
    pub(super) fn from_code(code: i32) -> Option<Self> {
        [Self::Uint, Self::Half, Self::Float]
            .get(usize::try_from(code).ok()?)
            .copied()
    }

    pub(super) fn bytes(self) -> usize {
        match self {
            Self::Half => 2,
            Self::Uint | Self::Float => 4,
        }
    }

    /// Sample `index` of `plane`, which must hold it.
    pub(super) fn read(self, plane: &[u8], index: usize) -> f32 {
        match self {
            Self::Half => from_half_float(u16::from_le_bytes(plane.as_chunks().0[index])),
            Self::Uint | Self::Float => f32::from_le_bytes(plane.as_chunks().0[index]),
        }
    }
}

/// One entry of a part's channel list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExrChannel {
    /// The channel's name, e.g. `"R"`.
    pub name: String,
    /// How its samples are stored.
    pub pixel_type: ExrPixelType,
    /// Whether B44 stored the samples' exponentials.
    pub p_linear: bool,
    /// Texels per sample horizontally.
    pub x_sampling: u32,
    /// Texels per sample vertically.
    pub y_sampling: u32,
}

/// A part's compression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum ExrCompression {
    None,
    Rle,
    Zips,
    Zip,
    Piz,
    Pxr24,
    B44,
    B44a,
    Dwaa,
    Dwab,
}

impl ExrCompression {
    /// By the attribute's code.
    const ALL: [Self; 10] = [
        Self::None,
        Self::Rle,
        Self::Zips,
        Self::Zip,
        Self::Piz,
        Self::Pxr24,
        Self::B44,
        Self::B44a,
        Self::Dwaa,
        Self::Dwab,
    ];

    /// The scanlines in one chunk.
    pub(super) fn block_height(self) -> usize {
        match self {
            Self::None | Self::Rle | Self::Zips => 1,
            Self::Zip | Self::Pxr24 => 16,
            Self::Piz | Self::B44 | Self::B44a | Self::Dwaa => 32,
            Self::Dwab => 256,
        }
    }

    /// Whether a block is bytes, run lengths or a deflate stream, and so
    /// cannot expand without end.
    pub(super) fn is_bounded(self) -> bool {
        matches!(self, Self::None | Self::Rle | Self::Zips | Self::Zip)
    }

    pub(super) fn is_b44(self) -> bool {
        matches!(self, Self::B44 | Self::B44a)
    }
}

/// Which reduced sizes a tiled part stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum ExrLevelMode {
    One,
    Mipmap,
    Ripmap,
}

/// The `tiledesc` attribute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExrTiles {
    /// A tile's width, in texels.
    pub x_size: u32,
    /// A tile's height, in texels.
    pub y_size: u32,
    /// Which reduced sizes are stored.
    pub level_mode: ExrLevelMode,
    /// Whether reduced sizes round up.
    pub round_up: bool,
}

impl ExrTiles {
    /// The tiles of all levels, `calculateTileLevels()` and `calculateTiles()`.
    pub(super) fn count(&self, width: usize, height: usize) -> Result<usize, Error> {
        let largest = width.max(height);
        let levels = match self.level_mode {
            ExrLevelMode::One => 1,
            ExrLevelMode::Mipmap if self.round_up => {
                largest.next_power_of_two().trailing_zeros() + 1
            }
            ExrLevelMode::Mipmap => largest.ilog2() + 1,
            ExrLevelMode::Ripmap => {
                return Err(error("RIPMAP_LEVELS tiles currently unsupported."))
            }
        };
        let tiles = |size: usize, tile: u32, level: u32| {
            let size = if self.round_up {
                size.div_ceil(1 << level)
            } else {
                size >> level
            };
            size.max(1).div_ceil(tile as usize)
        };
        (0..levels)
            .try_fold(0usize, |total, level| {
                tiles(width, self.x_size, level)
                    .checked_mul(tiles(height, self.y_size, level))?
                    .checked_add(total)
            })
            .ok_or_else(|| error("too many tiles"))
    }
}

/// A header attribute's value.
#[derive(Debug, Clone, PartialEq)]
pub enum ExrAttribute {
    /// `string`, `stringvector` or `iccProfile`: the raw bytes as text.
    String(String),
    /// `chlist`.
    Channels(Vec<ExrChannel>),
    /// `chromaticities`: red, green, blue and white, x then y.
    Chromaticities([f32; 8]),
    /// `compression`; `None` when the code is unknown.
    Compression(Option<ExrCompression>),
    /// `box2i`: min x, min y, max x, max y.
    Box2i([i32; 4]),
    /// `envmap`: 0 is latitude-longitude, 1 a cube.
    Envmap(u8),
    /// `tiledesc`.
    Tiles(ExrTiles),
    /// `lineOrder`: 0 increasing, 1 decreasing, 2 random.
    LineOrder(u8),
    /// `float`.
    Float(f32),
    /// `v2f`.
    V2f([f32; 2]),
    /// `v3f`.
    V3f([f32; 3]),
    /// `int`.
    Int(i32),
    /// `rational`: numerator and denominator.
    Rational(i32, u32),
    /// `timecode`.
    Timecode([u32; 2]),
    /// `preview`, `deepImageState` or `idmanifest`, which hold no texels.
    Skipped,
}

/// One part's header.
#[derive(Debug, Clone, PartialEq)]
pub struct ExrHeader {
    /// The file format version.
    pub version: u8,
    /// The attributes, in file order. Those of a type `EXRLoader` does not
    /// know are left out.
    pub attributes: Vec<(String, ExrAttribute)>,
    /// Whether this is the header of a tiled single-part file.
    pub single_tile: bool,
    /// Whether texels hold any number of samples.
    pub deep: bool,
    /// Whether the file has a list of parts.
    pub multi_part: bool,
}

impl ExrHeader {
    /// The attribute called `name`; the last one, if it is repeated.
    pub fn attribute(&self, name: &str) -> Option<&ExrAttribute> {
        let mut attributes = self.attributes.iter().rev();
        attributes.find(|(n, _)| n == name).map(|(_, value)| value)
    }

    /// Whether the part's chunks are tiles.
    pub(super) fn is_tiled(&self) -> bool {
        let kind = self.attribute("type");
        self.single_tile
            || matches!(kind, Some(ExrAttribute::String(kind)) if kind.contains("tile"))
    }

    pub(super) fn chunk_count(&self) -> Result<usize, Error> {
        match self.attribute("chunkCount") {
            Some(ExrAttribute::Int(count)) => usize::try_from(*count).ok(),
            _ => None,
        }
        .ok_or_else(|| error("no valid chunkCount"))
    }

    pub(super) fn channels(&self) -> Result<&[ExrChannel], Error> {
        match self.attribute("channels") {
            Some(ExrAttribute::Channels(channels)) => Ok(channels),
            _ => Err(error("no channels")),
        }
    }

    pub(super) fn compression(&self) -> Result<ExrCompression, Error> {
        match self.attribute("compression") {
            Some(ExrAttribute::Compression(Some(compression))) => Ok(*compression),
            _ => Err(error("the compression is unsupported")),
        }
    }

    pub(super) fn tiles(&self) -> Result<ExrTiles, Error> {
        match self.attribute("tiles") {
            Some(ExrAttribute::Tiles(tiles)) if tiles.x_size > 0 && tiles.y_size > 0 => Ok(*tiles),
            _ => Err(error("no valid tile description")),
        }
    }

    /// The data window's width, height and first line.
    pub(super) fn data_window(&self) -> Result<(usize, usize, i64), Error> {
        /// Well past any GPU's textures. A damaged size is refused rather than
        /// allocated.
        const MAX_SIDE: u32 = 1 << 16;
        let Some(ExrAttribute::Box2i(window)) = self.attribute("dataWindow") else {
            return Err(error("no dataWindow"));
        };
        let [x_min, y_min, x_max, y_max] = window.map(i64::from);
        let size = |min: i64, max: i64| {
            let size = u32::try_from(max - min + 1).ok();
            size.filter(|size| (1..=MAX_SIDE).contains(size))
        };
        size(x_min, x_max)
            .zip(size(y_min, y_max))
            .map(|(width, height)| (width as usize, height as usize, y_min))
            .ok_or_else(|| error("invalid dataWindow"))
    }
}

/// `parseHeader()`: the header of every part, at least one.
pub(super) fn parse(reader: &mut Reader) -> Result<Vec<ExrHeader>, Error> {
    if reader.u32().ok() != Some(MAGIC) {
        return Err(error(
            "Provided file doesn't appear to be in OpenEXR format.",
        ));
    }
    let [version, flags, _, _] = reader.array()?;
    let multi_part = flags & MULTI_PART != 0;
    let mut headers = Vec::new();
    loop {
        let attributes = attributes(reader)?;
        if multi_part && attributes.is_none() {
            break;
        }
        let mut header = ExrHeader {
            version,
            attributes: attributes.unwrap_or_default(),
            single_tile: flags & SINGLE_TILE != 0,
            deep: flags & DEEP != 0,
            multi_part,
        };
        // In a multi-part file each part names its own kind.
        if multi_part {
            header.single_tile = false;
            if let Some(ExrAttribute::String(kind)) = header.attribute("type") {
                header.deep = kind.starts_with("deep");
            }
        }
        headers.push(header);
        if !multi_part {
            break;
        }
    }
    if headers.is_empty() {
        return Err(error("No valid part headers found."));
    }
    Ok(headers)
}

/// `parsePartHeader()`: `None` when there are no attributes.
fn attributes(reader: &mut Reader) -> Result<Option<Vec<(String, ExrAttribute)>>, Error> {
    let mut attributes = Vec::new();
    let mut any = false;
    loop {
        let name = reader.string()?;
        if name.is_empty() {
            return Ok(any.then_some(attributes));
        }
        any = true;
        let kind = reader.string()?;
        let size = reader.u32()? as usize;
        let mut bytes = Reader::new(reader.take(size, 1)?);
        if let Some(value) = value(&mut bytes, &kind)? {
            attributes.push((name, value));
        }
    }
}

fn floats<const N: usize>(reader: &mut Reader) -> Result<[f32; N], Error> {
    let mut floats = [0.0; N];
    for float in &mut floats {
        *float = reader.f32()?;
    }
    Ok(floats)
}

/// `parseValue()`: `None` for a type it does not know.
fn value(reader: &mut Reader, kind: &str) -> Result<Option<ExrAttribute>, Error> {
    Ok(Some(match kind {
        "string" | "stringvector" | "iccProfile" => {
            ExrAttribute::String(String::from_utf8_lossy(reader.rest()).into_owned())
        }
        "chlist" => ExrAttribute::Channels(channel_list(reader)?),
        "chromaticities" => ExrAttribute::Chromaticities(floats(reader)?),
        "compression" => {
            let code = usize::from(reader.u8()?);
            ExrAttribute::Compression(ExrCompression::ALL.get(code).copied())
        }
        "box2i" => {
            ExrAttribute::Box2i([reader.i32()?, reader.i32()?, reader.i32()?, reader.i32()?])
        }
        "envmap" => ExrAttribute::Envmap(reader.u8()?),
        "tiledesc" => {
            let (x_size, y_size) = (reader.u32()?, reader.u32()?);
            let modes = reader.u8()?;
            let level_mode = match modes & 0xf {
                0 => ExrLevelMode::One,
                1 => ExrLevelMode::Mipmap,
                2 => ExrLevelMode::Ripmap,
                mode => return Err(error(format!("unknown tile level mode {mode}"))),
            };
            ExrAttribute::Tiles(ExrTiles {
                x_size,
                y_size,
                level_mode,
                round_up: modes >> 4 == 1,
            })
        }
        "lineOrder" => ExrAttribute::LineOrder(reader.u8()?),
        "float" => ExrAttribute::Float(reader.f32()?),
        "v2f" => ExrAttribute::V2f(floats(reader)?),
        "v3f" => ExrAttribute::V3f(floats(reader)?),
        "int" => ExrAttribute::Int(reader.i32()?),
        "rational" => ExrAttribute::Rational(reader.i32()?, reader.u32()?),
        "timecode" => ExrAttribute::Timecode([reader.u32()?, reader.u32()?]),
        "preview" | "deepImageState" | "idmanifest" => ExrAttribute::Skipped,
        _ => return Ok(None),
    }))
}

/// `parseChlist()`.
fn channel_list(reader: &mut Reader) -> Result<Vec<ExrChannel>, Error> {
    const RESERVED_BYTES: usize = 3;
    let mut channels = Vec::new();
    while reader.rest().len() > 1 {
        let name = reader.string()?;
        let code = reader.i32()?;
        let pixel_type = ExrPixelType::from_code(code)
            .ok_or_else(|| error(format!("unsupported pixelType {code}")))?;
        let p_linear = reader.u8()? != 0;
        reader.skip(RESERVED_BYTES)?;
        let (x_sampling, y_sampling) = (reader.u32()?, reader.u32()?);
        if x_sampling == 0 || y_sampling == 0 {
            return Err(error("a channel has no sampling rate"));
        }
        channels.push(ExrChannel {
            name,
            pixel_type,
            p_linear,
            x_sampling,
            y_sampling,
        });
    }
    Ok(channels)
}
