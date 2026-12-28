//! Port of `three.js/examples/jsm/loaders/NRRDLoader.js` — "nearly raw raster
//! data", the volumes of medical imaging.
//!
//! `load()` is synchronous. The `endian` field is ignored, as upstream: values
//! are read little endian whatever it says.
//!
//! Errors where three carries on with a volume it cannot index: fewer than
//! three sizes, and an encoding it does not know, whose header it would read as
//! voxels. An axis no space direction points along leaves `axisOrder` at x, y,
//! z, where three leaves a hole in the array.

use super::loader::{LoaderBase, ParseFailure};
use super::ConfigureLoader;
use std::collections::BTreeMap;
use std::path::Path;

use crate::addons::volume::{Volume, VolumeAxis, VolumeData};
use crate::error::Error;
use crate::math::{Matrix4, Vector3};

use super::byte_view::zeroed;
use super::inflate::gunzip;
use super::js_text::{is_js_whitespace, parse_float, parse_int, split_whitespace_runs};

const LOADER: &str = "NRRDLoader";

/// `new NRRDLoader()`.
#[derive(Debug, Clone, Default)]
pub struct NrrdLoader {
    segmentation: bool,
}

/// `volume.header`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NrrdHeader {
    /// The `type` field.
    pub data_type: String,
    /// The `encoding` field.
    pub encoding: String,
    /// The `endian` field.
    pub endian: Option<String>,
    /// The `dimension` field.
    pub dim: Option<f64>,
    /// The `sizes` field.
    pub sizes: Vec<f64>,
    /// The `space` field.
    pub space: Option<String>,
    /// The `space origin` field's components, unparsed.
    pub space_origin: Option<Vec<String>>,
    /// The `space directions` field, or the axes scaled by `spacings`.
    pub vectors: Vec<Vec<f64>>,
    /// The `spacings` field.
    pub spacings: Option<Vec<f64>>,
    /// Every other field.
    pub other: BTreeMap<String, String>,
}

/// `NRRDLoader.parse()`'s return value.
#[derive(Debug, Clone)]
pub struct Nrrd {
    /// The volume.
    pub volume: Volume,
    /// `volume.header`.
    pub header: NrrdHeader,
}

/// `headerObject.__array`.
#[derive(Clone, Copy)]
enum ArrayType {
    U8,
    I8,
    U16,
    I16,
    U32,
    I32,
    F32,
    F64,
}

impl ArrayType {
    /// `_fieldFunctions.type()`.
    fn from_field(name: &str) -> Result<Self, Error> {
        Ok(match name {
            "uchar" | "unsigned char" | "uint8" | "uint8_t" => Self::U8,
            "signed char" | "int8" | "int8_t" => Self::I8,
            "short" | "short int" | "signed short" | "signed short int" | "int16" | "int16_t" => {
                Self::I16
            }
            "ushort" | "unsigned short" | "unsigned short int" | "uint16" | "uint16_t" => Self::U16,
            "int" | "signed int" | "int32" | "int32_t" => Self::I32,
            "uint" | "unsigned int" | "uint32" | "uint32_t" => Self::U32,
            "float" => Self::F32,
            "double" => Self::F64,
            _ => {
                return Err(Error::model(
                    LOADER,
                    format!("Unsupported NRRD data type: {name}"),
                ));
            }
        })
    }

    fn is_float(self) -> bool {
        matches!(self, Self::F32 | Self::F64)
    }

    /// `new headerObject.__array( length )`.
    fn zeroed(self, length: Option<usize>) -> Result<VolumeData, Error> {
        Ok(match self {
            Self::U8 => VolumeData::U8(zeroed(LOADER, length)?),
            Self::I8 => VolumeData::I8(zeroed(LOADER, length)?),
            Self::U16 => VolumeData::U16(zeroed(LOADER, length)?),
            Self::I16 => VolumeData::I16(zeroed(LOADER, length)?),
            Self::U32 => VolumeData::U32(zeroed(LOADER, length)?),
            Self::I32 => VolumeData::I32(zeroed(LOADER, length)?),
            Self::F32 => VolumeData::F32(zeroed(LOADER, length)?),
            Self::F64 => VolumeData::F64(zeroed(LOADER, length)?),
        })
    }

    /// `new headerObject.__array( buffer )`.
    fn read(self, bytes: &[u8]) -> Result<VolumeData, Error> {
        macro_rules! array {
            ($variant:ident, $ty:ty) => {{
                let (words, rest) = bytes.as_chunks();
                if !rest.is_empty() {
                    return Err(Error::model(
                        LOADER,
                        format!("byte length should be a multiple of {}", size_of::<$ty>()),
                    ));
                }
                VolumeData::$variant(words.iter().map(|w| <$ty>::from_le_bytes(*w)).collect())
            }};
        }
        Ok(match self {
            Self::U8 => array!(U8, u8),
            Self::I8 => array!(I8, i8),
            Self::U16 => array!(U16, u16),
            Self::I16 => array!(I16, i16),
            Self::U32 => array!(U32, u32),
            Self::I32 => array!(I32, i32),
            Self::F32 => array!(F32, f32),
            Self::F64 => array!(F64, f64),
        })
    }
}

fn numbers(data: &str, parse: fn(&str) -> f64) -> Vec<f64> {
    split_whitespace_runs(data).into_iter().map(parse).collect()
}

/// `parseHeader()`.
fn parse_header(text: &str) -> Result<(NrrdHeader, ArrayType), Error> {
    let malformed = |field: &str| Error::model(LOADER, format!("Malformed field \"{field}\""));
    let missing = |field: &str| Error::model(LOADER, format!("Missing field \"{field}\""));

    let mut header = NrrdHeader::default();
    let mut array_type = None;
    let mut encoding = None;
    let mut sizes = None;
    let mut vectors: Option<Vec<Vec<f64>>> = None;
    let mut is_nrrd = false;
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        // /NRRD\d+/
        let magic = |(at, _)| line[at + 4..].starts_with(|c: char| c.is_ascii_digit());
        if line.match_indices("NRRD").any(magic) {
            is_nrrd = true;
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        // /(.*):(.*)/, whose `.` does not match a carriage return
        let Some((field, data)) = line.split('\r').find_map(|part| part.rsplit_once(':')) else {
            continue;
        };
        let field = field.trim_matches(is_js_whitespace);
        let data = data.trim_matches(is_js_whitespace);
        match field {
            "type" => {
                array_type = Some(ArrayType::from_field(data)?);
                header.data_type = data.into();
            }
            "endian" => header.endian = Some(data.into()),
            "encoding" => encoding = Some(data),
            "dimension" => header.dim = Some(parse_int(data)),
            "sizes" => sizes = Some(numbers(data, parse_int)),
            "space" => header.space = Some(data.into()),
            "space origin" => {
                let origin = data.split('(').nth(1).ok_or_else(|| malformed(field))?;
                let origin = origin.split(')').next().unwrap_or("");
                header.space_origin = Some(origin.split(',').map(String::from).collect());
            }
            "space directions" => {
                // /\(.*?\)/g
                let mut directions = Vec::new();
                let mut rest = data;
                while let Some((_, tail)) = rest.split_once('(') {
                    let Some((vector, tail)) = tail.split_once(')') else {
                        break;
                    };
                    directions.push(vector.split(',').map(parse_float).collect());
                    rest = tail;
                }
                if directions.is_empty() {
                    return Err(malformed(field));
                }
                vectors = Some(directions);
            }
            "spacings" => header.spacings = Some(numbers(data, parse_float)),
            _ => {
                header.other.insert(field.into(), data.into());
            }
        }
    }

    if !is_nrrd {
        return Err(Error::model(LOADER, "Not an NRRD file"));
    }
    header.encoding = encoding.ok_or_else(|| missing("encoding"))?.into();
    if matches!(&*header.encoding, "bz2" | "bzip2") {
        return Err(Error::model(LOADER, "Bzip is not supported"));
    }
    header.sizes = sizes.ok_or_else(|| missing("sizes"))?;
    header.vectors = vectors.unwrap_or_else(|| {
        // if no space direction is set, let's use the identity, with spacing
        // applied if defined
        let spacing = |i: usize| {
            let spacing = header.spacings.as_ref().and_then(|s| s.get(i));
            spacing.copied().filter(|s| !s.is_nan()).unwrap_or(1.0)
        };
        let axis = |i: usize| (0..3).map(|j| f64::from(i == j) * spacing(i)).collect();
        (0..3).map(axis).collect()
    });
    Ok((header, array_type.ok_or_else(|| missing("type"))?))
}

/// `parseInt( s, 16 )`.
fn parse_hex(s: &str) -> f64 {
    let s = s.trim_start_matches(is_js_whitespace);
    let (sign, body) = match s.as_bytes().first() {
        Some(b'-') => (-1.0, &s[1..]),
        Some(b'+') => (1.0, &s[1..]),
        _ => (1.0, s),
    };
    let body = body
        .strip_prefix("0x")
        .or_else(|| body.strip_prefix("0X"))
        .unwrap_or(body);
    let digits = body.chars().map_while(|c| c.to_digit(16));
    let value = digits.fold(None, |value: Option<f64>, digit| {
        Some(value.unwrap_or(0.0) * 16.0 + f64::from(digit))
    });
    value.map_or(f64::NAN, |value| sign * value)
}

/// `parseDataAsText()`.
fn parse_text(data: &[u8], array: ArrayType, header: &NrrdHeader) -> Result<VolumeData, Error> {
    let length = header.sizes.iter().product::<f64>();
    // A NaN length is 0 to a typed array's constructor.
    let length = (length.is_nan() || length >= 0.0).then_some(length as usize);
    let mut result = array.zeroed(length)?;
    let parse = match &*header.encoding {
        _ if array.is_float() => parse_float,
        "hex" => parse_hex,
        _ => parse_int,
    };
    let numbers = data
        .split(|b| matches!(b, 9..=13 | b' '))
        .filter(|number| !number.is_empty());
    for (i, number) in numbers.enumerate() {
        let number: String = number.iter().map(|&b| char::from(b)).collect();
        result.set(i, parse(&number));
    }
    Ok(result)
}

/// The axis each space direction follows; see the module documentation.
fn axis_order(vectors: &[Vec<f64>]) -> [VolumeAxis; 3] {
    let axes = [VolumeAxis::X, VolumeAxis::Y, VolumeAxis::Z];
    let mut order = [None; 3];
    for (i, axis) in axes.into_iter().enumerate() {
        let index = vectors.iter().position(|v| v.get(i) != Some(&0.0));
        if let Some(slot @ None) = index.and_then(|index| order.get_mut(index)) {
            *slot = Some(axis);
        }
    }
    match order {
        [Some(a), Some(b), Some(c)] => [a, b, c],
        _ => axes,
    }
}

impl ConfigureLoader for NrrdLoader {
    type Output = Nrrd;

    fn load_with(&self, base: &LoaderBase, url: &Path) -> Result<Nrrd, Error> {
        base.load_file(url, ParseFailure::GivenUrl, |_, bytes| self.parse(bytes))
    }
}

impl NrrdLoader {
    /// `new NRRDLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.setSegmentation( segmentation )`.
    pub fn set_segmentation(&mut self, segmentation: bool) -> &mut Self {
        self.segmentation = segmentation;
        self
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load<P: AsRef<Path>>(&self, path: P) -> Result<Nrrd, Error> {
        self.load_with(&LoaderBase::default(), path.as_ref())
    }

    /// `loader.parse( data )`.
    pub fn parse(&self, bytes: &[u8]) -> Result<Nrrd, Error> {
        // two line breaks in a row end the header
        let end = bytes
            .windows(2)
            .position(|pair| pair == b"\n\n")
            .ok_or_else(|| Error::model(LOADER, "Not an NRRD file"))?;
        // three stops one character short of the line breaks
        let text: String = bytes[..end.saturating_sub(1)]
            .iter()
            .map(|&b| char::from(b))
            .collect();
        let (header, array) = parse_header(&text)?;

        // the data without header
        let data = &bytes[end + 2..];
        let data = match &*header.encoding {
            gz if gz.starts_with("gz") => array.read(&gunzip(data, LOADER)?)?,
            "ascii" | "text" | "txt" | "hex" => parse_text(data, array, &header)?,
            "raw" => array.read(data)?,
            other => {
                return Err(Error::model(
                    LOADER,
                    format!("Unsupported encoding: {other}"),
                ));
            }
        };

        // get the image dimensions
        let mut dimensions = [0; 3];
        for (i, dimension) in dimensions.iter_mut().enumerate() {
            *dimension = match header.sizes.get(i) {
                Some(&size) if size >= 0.0 => size as usize,
                _ => return Err(Error::model(LOADER, "The volume needs three sizes")),
            };
        }

        let mut volume = Volume::unchecked(dimensions, data);
        volume.segmentation = self.segmentation;
        // attach the scalar range to the volume
        let [min, max] = volume.compute_min_max();
        volume.window_low = min;
        volume.window_high = max;
        volume.lower_threshold = min;
        volume.upper_threshold = max;

        volume.axis_order = axis_order(&header.vectors);

        let [Some(x), Some(y), Some(z)] = [0, 1, 2].map(|i| {
            let vector = header.vectors.get(i)?;
            let component = |j: usize| vector.get(j).copied().unwrap_or(f64::NAN);
            Some(Vector3::new(component(0), component(1), component(2)))
        }) else {
            return Err(Error::model(LOADER, "Fewer than three space directions"));
        };
        volume.spacing = [x, y, z].map(|v| v.length());

        // Create IJKtoRAS matrix
        #[rustfmt::skip]
        let ijk_to_transition = *Matrix4::default().set(
            x.x, y.x, z.x, 0.0,
            x.y, y.y, z.y, 0.0,
            x.z, y.z, z.z, 0.0,
            0.0, 0.0, 0.0, 1.0,
        );
        let mut transition = Matrix4::default();
        match header.space.as_deref() {
            Some("left-posterior-superior") => {
                transition.make_scale(-1.0, -1.0, 1.0);
            }
            Some("left-anterior-superior") => {
                transition.make_scale(1.0, 1.0, -1.0);
            }
            _ => {}
        }
        volume
            .matrix
            .multiply_matrices(&ijk_to_transition, &transition);
        volume.inverse_matrix = volume.matrix;
        volume.inverse_matrix.invert();

        for (i, extent) in volume.ras_dimensions.iter_mut().enumerate() {
            *extent = (dimensions[i] as f64 * volume.spacing[i]).floor();
        }
        Ok(Nrrd { volume, header })
    }
}
