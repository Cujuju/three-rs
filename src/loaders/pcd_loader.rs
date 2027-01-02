//! Port of `three.js/examples/jsm/loaders/PCDLoader.js` — the Point Cloud
//! Library's format: ASCII, binary and LZF-compressed binary.
//!
//! `x y z`, `normal_x normal_y normal_z`, `rgb`, `intensity` and `label` are
//! read, any other field is skipped. Upstream's quirks are kept:
//!
//! - header fields are split on single spaces;
//! - a `DATA` line ending in CRLF leaves its `\n` in front of a binary body;
//! - in ASCII data only an empty line is skipped, so one holding nothing but
//!   whitespace is a point of NaNs.
//!
//! What JavaScript throws on is an [`Error::Parse`], and so is a binary point
//! count above the number of bytes there are, which upstream runs out of
//! memory on when the fields have no size.
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

use super::byte_view::ByteView;
use super::loader::LoaderSettings;
use super::obj_loader::{is_js_whitespace, parse_float, parse_int, split_whitespace_runs};
use crate::core::{ArrayKind, BufferAttribute, BufferGeometry, ObjectRef, TypedArray};
use crate::error::Error;
use crate::materials::MeshBasicNodeMaterial;
use crate::math::{Color, ColorSpace};
use crate::objects::Points;

const LOADER: &str = "PCDLoader";
/// `new PointsMaterial( { size: 0.005 } )`.
const POINT_SIZE: f64 = 0.005;
/// The compressed and decompressed `u32` sizes before the LZF data.
const COMPRESSED_HEADER: usize = 8;

fn error(reason: impl Into<String>) -> Error {
    Error::parse(LOADER, reason)
}

/// `new PCDLoader()`.
#[derive(Debug, Clone)]
pub struct PcdLoader {
    pub(super) settings: LoaderSettings,
    /// `loader.littleEndian`: the byte order of binary data.
    pub little_endian: bool,
}

impl Default for PcdLoader {
    fn default() -> Self {
        Self::new()
    }
}

impl PcdLoader {
    /// `new PCDLoader()`.
    pub fn new() -> Self {
        Self {
            settings: LoaderSettings::default(),
            little_endian: true,
        }
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load(&self, path: impl AsRef<Path>) -> Result<ObjectRef, Error> {
        self.settings
            .load_with(path.as_ref(), |_, bytes| self.parse(&bytes))
    }

    /// `loader.parse( data )`: a `Points` object.
    pub fn parse(&self, data: &[u8]) -> Result<ObjectRef, Error> {
        let header = Header::parse(data)?;
        let mut cloud = Cloud::default();
        match header.data.as_str() {
            "ascii" => cloud.read_ascii(&header, data)?,
            "binary" => {
                let bytes = &data[header.length..];
                cloud.read_binary(&header, bytes, self.little_endian, |field, point| {
                    point * header.row_size + header.offset(field)
                })?;
            }
            "binary_compressed" => {
                let bytes = decompress(&data[header.length..])?;
                // structure of arrays: XXYYZZ
                cloud.read_binary(&header, &bytes, self.little_endian, |field, point| {
                    header.points * header.offset(field) + header.size(field) * point
                })?;
            }
            _ => {}
        }
        Ok(cloud.into_points())
    }
}

#[derive(Debug)]
struct Header {
    data: String,
    /// Where the body starts, in bytes and in UTF-16 units.
    length: usize,
    fields: Vec<String>,
    sizes: Vec<f64>,
    types: Option<Vec<String>>,
    points: f64,
    /// `offset[ field ]`: a column in ASCII data, bytes otherwise.
    offsets: HashMap<String, f64>,
    row_size: f64,
}

impl Header {
    fn parse(bytes: &[u8]) -> Result<Self, Error> {
        // One character per byte, up to the end of the first line that starts
        // with `data`.
        let mut end = bytes.len();
        let mut line_start = 0;
        for (i, &byte) in bytes.iter().enumerate() {
            if byte == b'\n' || byte == b'\r' {
                let line = latin1(&bytes[line_start..i]);
                if line
                    .trim_matches(is_js_whitespace)
                    .to_lowercase()
                    .starts_with("data")
                {
                    end = i + 1;
                    break;
                }
                line_start = i + 1;
            }
        }
        let (data, length) = find_data(&bytes[..end]).ok_or_else(|| error("no DATA line"))?;

        let text = latin1(&bytes[..length]);
        // `/^NAME (.*)/im`. Comment lines, which upstream removes, cannot match.
        let value = |name: &str| {
            text.split(['\n', '\r']).find_map(|line| {
                let (head, rest) = line.split_at_checked(name.len())?;
                head.eq_ignore_ascii_case(name)
                    .then(|| rest.strip_prefix(' '))?
            })
        };
        let list =
            |name: &str| value(name).map(|v| v.split(' ').map(str::to_string).collect::<Vec<_>>());
        let integers =
            |name: &str| value(name).map(|v| v.split(' ').map(parse_int).collect::<Vec<_>>());

        let fields = list("FIELDS").unwrap_or_default();
        // `null * null` is 0.
        let extent = |name: &str| value(name).map_or(0.0, parse_int_auto);
        let points = value("POINTS").map_or_else(|| extent("WIDTH") * extent("HEIGHT"), parse_int);
        let sizes = integers("SIZE");
        let counts = integers("COUNT").unwrap_or_else(|| vec![1.0; fields.len()]);

        let mut offsets = HashMap::new();
        let mut row_size = 0.0;
        if data == "ascii" {
            let mut column = 0.0;
            for (i, field) in fields.iter().enumerate() {
                offsets.insert(field.clone(), column);
                column += element(&counts, i);
            }
        } else {
            for (i, field) in fields.iter().enumerate() {
                let sizes = sizes.as_ref().ok_or_else(|| error("no SIZE line"))?;
                offsets.insert(field.clone(), row_size);
                row_size += element(sizes, i) * element(&counts, i);
            }
        }

        Ok(Self {
            data,
            length,
            fields,
            sizes: sizes.unwrap_or_default(),
            types: list("TYPE"),
            points,
            offsets,
            row_size,
        })
    }

    /// `offset[ field ]`, NaN when there is no such field.
    fn offset(&self, field: &str) -> f64 {
        self.offsets.get(field).copied().unwrap_or(f64::NAN)
    }

    fn has(&self, field: &str) -> bool {
        self.offsets.contains_key(field)
    }

    fn index_of(&self, field: &str) -> Option<usize> {
        self.fields.iter().position(|f| f == field)
    }

    fn size(&self, field: &str) -> f64 {
        self.index_of(field)
            .map_or(f64::NAN, |i| element(&self.sizes, i))
    }

    /// `type[ fields.indexOf( field ) ]`, `None` for JavaScript's `undefined`.
    fn type_of(&self, field: &str) -> Result<Option<&str>, Error> {
        let types = self.types.as_ref().ok_or_else(|| error("no TYPE line"))?;
        Ok(self
            .index_of(field)
            .and_then(|i| types.get(i))
            .map(String::as_str))
    }
}

/// `values[ i ]`, `undefined` read as NaN.
fn element(values: &[f64], i: usize) -> f64 {
    values.get(i).copied().unwrap_or(f64::NAN)
}

fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&byte| char::from(byte)).collect()
}

/// `/[\r\n]DATA\s(\S*)\s/i`'s capture and the offset its match ends at.
fn find_data(bytes: &[u8]) -> Option<(String, usize)> {
    const KEYWORD: &[u8] = b"DATA";
    let is_space = |byte: &u8| is_js_whitespace(char::from(*byte));
    (0..bytes.len()).find_map(|start| {
        let rest = bytes[start..]
            .strip_prefix(b"\n")
            .or_else(|| bytes[start..].strip_prefix(b"\r"))?;
        let (keyword, rest) = rest.split_at_checked(KEYWORD.len())?;
        if !keyword.eq_ignore_ascii_case(KEYWORD) || !rest.first().is_some_and(is_space) {
            return None;
        }
        let value = &rest[1..];
        let length = value.iter().position(is_space)?;
        let end = bytes.len() - value.len() + length + 1;
        Some((latin1(&value[..length]), end))
    })
}

/// The `Uint32Array` sizes and the LZF block after them, decompressed.
fn decompress(bytes: &[u8]) -> Result<Vec<u8>, Error> {
    let sizes = bytes
        .first_chunk::<COMPRESSED_HEADER>()
        .ok_or_else(|| error("the compressed data has no sizes"))?;
    let [compressed, decompressed] = [0, 4].map(|at| {
        u32::from_le_bytes([sizes[at], sizes[at + 1], sizes[at + 2], sizes[at + 3]]) as usize
    });
    let input = bytes[COMPRESSED_HEADER..]
        .get(..compressed)
        .ok_or_else(|| error(format!("{compressed} compressed bytes are not all there")))?;
    decompress_lzf(input, decompressed)
}

/// `decompressLZF( inData, outLength )`.
fn decompress_lzf(input: &[u8], out_length: usize) -> Result<Vec<u8>, Error> {
    /// Control bytes below this copy literals, the rest refer back.
    const LITERAL_LIMIT: u8 = 1 << 5;
    /// The 3-bit length that means another length byte follows.
    const LONG_LENGTH: usize = 7;
    /// The best a block can do: 3 bytes that repeat 264, or 88 for one.
    const MAX_EXPANSION: usize = 88;

    let too_small = || error("Output buffer is not large enough");
    let invalid = || error("Invalid compressed data");

    if out_length > input.len().saturating_mul(MAX_EXPANSION) {
        return Err(invalid());
    }
    let mut out: Vec<u8> = Vec::new();
    let mut at = 0;
    loop {
        let control = *input.get(at).ok_or_else(invalid)?;
        at += 1;
        if control < LITERAL_LIMIT {
            let length = usize::from(control) + 1;
            if out.len() + length > out_length {
                return Err(too_small());
            }
            out.extend_from_slice(input.get(at..at + length).ok_or_else(invalid)?);
            at += length;
        } else {
            let mut length = usize::from(control >> 5);
            if at >= input.len() {
                return Err(invalid());
            }
            if length == LONG_LENGTH {
                length += usize::from(input[at]);
                at += 1;
            }
            let back = (usize::from(control & 0x1f) << 8)
                + 1
                + usize::from(*input.get(at).ok_or_else(invalid)?);
            at += 1;
            if out.len() + length + 2 > out_length {
                return Err(too_small());
            }
            let from = out.len().checked_sub(back).ok_or_else(invalid)?;
            for i in from..from + length + 2 {
                out.push(out[i]);
            }
        }
        if at >= input.len() {
            break;
        }
    }
    // The rest of `new Uint8Array( outLength )`, a size the file declares.
    out.try_reserve_exact(out_length - out.len()).map_err(|_| {
        error(format!(
            "{out_length} decompressed bytes do not fit in memory"
        ))
    })?;
    out.resize(out_length, 0);
    Ok(out)
}

/// The attributes as they accumulate.
#[derive(Default)]
struct Cloud {
    position: Vec<f32>,
    normal: Vec<f32>,
    color: Vec<f32>,
    intensity: Vec<f32>,
    label: Vec<f64>,
}

const POSITION_FIELDS: [&str; 3] = ["x", "y", "z"];
const NORMAL_FIELDS: [&str; 3] = ["normal_x", "normal_y", "normal_z"];

impl Cloud {
    fn push_color(&mut self, [r, g, b]: [u8; 3]) {
        let mut color = Color::default();
        color.set_rgb(
            f64::from(r) / 255.0,
            f64::from(g) / 255.0,
            f64::from(b) / 255.0,
            ColorSpace::Srgb,
        );
        self.color
            .extend([color.r as f32, color.g as f32, color.b as f32]);
    }

    fn read_ascii(&mut self, header: &Header, data: &[u8]) -> Result<(), Error> {
        let text = String::from_utf8_lossy(data);
        // `new TextDecoder()` drops a byte order mark.
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let mut units = 0;
        let body = text
            .char_indices()
            .find_map(|(at, c)| {
                if units >= header.length {
                    return Some(at);
                }
                units += c.len_utf16();
                None
            })
            .map_or("", |at| &text[at..]);

        for line in body.split('\n').filter(|line| !line.is_empty()) {
            let values = split_whitespace_runs(line.trim_matches(is_js_whitespace));
            let value = |field: &str| {
                let column = *header.offsets.get(field)?;
                // `values[ NaN ]` is `undefined`.
                let column = (!column.is_nan()).then_some(column as usize)?;
                values.get(column).copied()
            };
            let float = |field: &str| value(field).map_or(f64::NAN, parse_float);

            if header.has("x") {
                self.position
                    .extend(POSITION_FIELDS.map(|field| float(field) as f32));
            }
            if header.has("rgb") {
                let rgb = float("rgb");
                // A float's bits hold the colour, an integer is it.
                let rgb = if header.type_of("rgb")? == Some("F") {
                    (rgb as f32).to_bits()
                } else {
                    to_uint32(rgb)
                };
                let [_, r, g, b] = rgb.to_be_bytes();
                self.push_color([r, g, b]);
            }
            if header.has("normal_x") {
                self.normal
                    .extend(NORMAL_FIELDS.map(|field| float(field) as f32));
            }
            if header.has("intensity") {
                self.intensity.push(float("intensity") as f32);
            }
            if header.has("label") {
                self.label
                    .push(value("label").map_or(f64::NAN, parse_int_auto));
            }
        }
        Ok(())
    }

    /// Both binary layouts; `offset` is where a field of a point is.
    fn read_binary(
        &mut self,
        header: &Header,
        bytes: &[u8],
        little_endian: bool,
        offset: impl Fn(&str, f64) -> f64,
    ) -> Result<(), Error> {
        let known = ["x", "rgb", "normal_x", "intensity", "label"];
        if !known.iter().any(|field| header.has(field)) {
            return Ok(());
        }
        if header.points > bytes.len() as f64 {
            return Err(error(format!(
                "{} points do not fit in {} bytes",
                header.points,
                bytes.len()
            )));
        }

        let view = ByteView::new(bytes, LOADER);
        let read = |field: &str, point: f64| {
            let at = offset(field, point);
            read_number(
                &view,
                at,
                header.type_of(field)?,
                header.size(field),
                little_endian,
            )
        };
        let read3 = |fields: [&str; 3], point: f64| -> Result<[f32; 3], Error> {
            let [x, y, z] = fields;
            Ok([
                read(x, point)? as f32,
                read(y, point)? as f32,
                read(z, point)? as f32,
            ])
        };

        let mut point = 0.0;
        while point < header.points {
            if header.has("x") {
                self.position.extend(read3(POSITION_FIELDS, point)?);
            }
            if header.has("rgb") {
                let at = offset("rgb", point);
                // stored as BGR
                let [b, g, r] = read_bytes(&view, at)?;
                self.push_color([r, g, b]);
            }
            if header.has("normal_x") {
                self.normal.extend(read3(NORMAL_FIELDS, point)?);
            }
            if header.has("intensity") {
                self.intensity.push(read("intensity", point)? as f32);
            }
            if header.has("label") {
                self.label.push(read("label", point)?);
            }
            point += 1.0;
        }
        Ok(())
    }

    fn into_points(self) -> ObjectRef {
        let mut geometry = BufferGeometry::new();
        let mut material = MeshBasicNodeMaterial::points();
        // `PointsMaterial`'s default; the node material alone is transparent.
        material.transparent = false;
        material.size = POINT_SIZE;
        material.vertex_colors = !self.color.is_empty();
        for (name, array, item_size) in [
            ("position", self.position, 3),
            ("normal", self.normal, 3),
            ("color", self.color, 3),
            ("intensity", self.intensity, 1),
        ] {
            if !array.is_empty() {
                geometry.set_attribute(name, BufferAttribute::new(array, item_size));
            }
        }
        if !self.label.is_empty() {
            let label = TypedArray::from_f64(ArrayKind::I32, &self.label);
            geometry.set_attribute("label", BufferAttribute::from_typed(label, 1, false));
        }
        geometry.compute_bounding_sphere();
        Points::new(Rc::new(geometry), material)
    }
}

/// The bits of JavaScript's `ToInt32( value )`.
pub(super) fn to_uint32(value: f64) -> u32 {
    if value.is_finite() {
        value.trunc().rem_euclid(2f64.powi(32)) as u32
    } else {
        0
    }
}

/// `parseInt( s )` with no radix: `0x` after the sign reads base 16, anything
/// else base 10.
pub(super) fn parse_int_auto(s: &str) -> f64 {
    let trimmed = s.trim_start_matches(is_js_whitespace);
    let (sign, body) = match trimmed.as_bytes().first() {
        Some(b'-') => (-1.0, &trimmed[1..]),
        Some(b'+') => (1.0, &trimmed[1..]),
        _ => (1.0, trimmed),
    };
    let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) else {
        return parse_int(s);
    };
    let digits = hex.chars().map_while(|c| c.to_digit(16));
    let value = digits.fold(None, |value: Option<f64>, digit| {
        Some(value.unwrap_or(0.0) * 16.0 + f64::from(digit))
    });
    value.map_or(f64::NAN, |value| sign * value)
}

/// `N` bytes at a `DataView` offset, where NaN is 0.
fn read_bytes<const N: usize>(view: &ByteView, at: f64) -> Result<[u8; N], Error> {
    let at = if at < 0.0 { usize::MAX } else { at as usize };
    let bytes = view.slice(at, N)?;
    Ok(bytes.try_into().expect("N bytes"))
}

/// `_getDataView( dataview, offset, type, size )`; NaN for the `undefined` an
/// unknown type gives.
fn read_number(
    view: &ByteView,
    at: f64,
    kind: Option<&str>,
    size: f64,
    little_endian: bool,
) -> Result<f64, Error> {
    macro_rules! read {
        ($ty:ty) => {{
            let bytes = read_bytes(view, at)?;
            f64::from(if little_endian {
                <$ty>::from_le_bytes(bytes)
            } else {
                <$ty>::from_be_bytes(bytes)
            })
        }};
    }
    Ok(match kind {
        Some("F") if size == 8.0 => read!(f64),
        Some("F") => read!(f32),
        Some("I") if size == 1.0 => read!(i8),
        Some("I") if size == 2.0 => read!(i16),
        Some("I") => read!(i32),
        Some("U") if size == 1.0 => read!(u8),
        Some("U") if size == 2.0 => read!(u16),
        Some("U") => read!(u32),
        _ => f64::NAN,
    })
}
