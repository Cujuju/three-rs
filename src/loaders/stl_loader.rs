//! Port of `three.js/examples/jsm/loaders/STLLoader.js` — binary STL (with the
//! `COLOR=` header extension's facet colours) and ASCII STL (one geometry
//! group per `solid`).
//!
//! three hangs `hasColors`, `alpha` and `userData.groupNames` on the
//! geometry; here they come back beside it in [`Stl`]. The `console.error` for
//! a facet without exactly one normal and three vertices is not repeated: such
//! a facet contributes the vertices it has, as upstream.

use std::path::Path;

use super::data_view::DataView;
use super::js_text::{is_js_whitespace, parse_float};
use super::loader::{impl_loader, LoaderBase, ParseFailure};
use crate::core::{BufferAttribute, BufferGeometry};
use crate::error::Error;
use crate::math::{Color, ColorSpace};

const LOADER: &str = "STLLoader";

/// Byte length of a binary STL's free-form header.
const HEADER_LENGTH: usize = 80;
/// The header plus the `u32` facet count.
const DATA_OFFSET: usize = HEADER_LENGTH + 4;
/// A facet: normal and three vertices as `f32` triples, then a `u16`.
const FACE_LENGTH: usize = 12 * 4 + ATTRIBUTE_LENGTH;
/// The facet's trailing `u16`, which holds its colour.
const ATTRIBUTE_LENGTH: usize = 2;
/// `COLOR=` and its four RGBA bytes.
const COLOR_FIELD_LENGTH: usize = 10;
/// Offsets, up to 4 bytes of byte-order mark, at which `solid` may start.
const SOLID_OFFSETS: usize = 5;
/// Full scale of a facet's 5-bit colour channels.
const FACET_COLOR_MAX: f64 = 31.0;

/// `STLLoader.parse()`'s return value: the geometry and what three hangs on it.
pub struct Stl {
    /// The non-indexed geometry: `position`, `normal` and, for a binary file
    /// with a `COLOR=` header, `color`.
    pub geometry: BufferGeometry,
    /// `geometry.alpha`: the header colour's alpha. `Some` exactly when
    /// `geometry.hasColors` is true.
    pub alpha: Option<f64>,
    /// `geometry.userData.groupNames`: each ASCII `solid`'s name, in the order
    /// of `geometry.groups`. Empty for a binary file.
    pub group_names: Vec<String>,
}

/// `new STLLoader()`.
#[derive(Debug, Clone, Default)]
pub struct StlLoader {
    base: LoaderBase,
}

impl_loader!(StlLoader);

impl StlLoader {
    /// `new STLLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load<P: AsRef<Path>>(&self, path: P) -> Result<Stl, Error> {
        self.base
            .load_file(path.as_ref(), ParseFailure::GivenUrl, |_, bytes| {
                self.parse(bytes)
            })
    }

    /// `loader.parse( data )`. Data shorter than a binary header and facet
    /// count is an error even when it is ASCII, as upstream.
    pub fn parse(&self, data: &[u8]) -> Result<Stl, Error> {
        if is_binary(data)? {
            parse_binary(data)
        } else {
            Ok(parse_ascii(&String::from_utf8_lossy(data)))
        }
    }
}

fn is_binary(data: &[u8]) -> Result<bool, Error> {
    let faces = DataView::new(data, LOADER).u32(HEADER_LENGTH as f64, true)?;
    if DATA_OFFSET as u64 + u64::from(faces) * FACE_LENGTH as u64 == data.len() as u64 {
        return Ok(true);
    }
    // Exporters also write "solid" into binary headers, so the size decides
    // first.
    Ok(!(0..SOLID_OFFSETS).any(|offset| data[offset..].starts_with(b"solid")))
}

fn parse_binary(data: &[u8]) -> Result<Stl, Error> {
    let reader = DataView::new(data, LOADER);
    let faces = reader.u32(HEADER_LENGTH as f64, true)? as usize;

    // process STL header
    // check for default color in header ("COLOR=rgba" sequence).
    let default_color = (0..HEADER_LENGTH - COLOR_FIELD_LENGTH)
        .rev()
        .find(|&index| data[index..].starts_with(b"COLOR="))
        .map(|index| [6, 7, 8, 9].map(|i| f64::from(data[index + i]) / 255.0));

    // Three sizes its arrays from the facet count and throws at the first
    // facet that is not there. Only a colour reads the last facet's `u16`.
    let body = &data[DATA_OFFSET..];
    let unread = if default_color.is_some() {
        0
    } else {
        ATTRIBUTE_LENGTH
    };
    if (body.len() + unread) / FACE_LENGTH < faces {
        return Err(Error::Model {
            loader: LOADER,
            reason: format!("{faces} facets do not fit in the {}-byte data", data.len()),
        });
    }

    let mut vertices: Vec<f32> = Vec::with_capacity(faces * 9);
    let mut normals: Vec<f32> = Vec::with_capacity(faces * 9);
    let mut colors: Vec<f32> = Vec::new();

    for facet in body.chunks(FACE_LENGTH).take(faces) {
        let (floats, attribute) = facet.split_at(FACE_LENGTH - ATTRIBUTE_LENGTH);
        let mut floats = floats
            .as_chunks::<4>()
            .0
            .iter()
            .map(|word| f32::from_le_bytes(*word));
        let normal: Vec<f32> = floats.by_ref().take(3).collect();
        vertices.extend(floats);
        for _ in 0..3 {
            normals.extend(&normal);
        }

        if let Some([default_r, default_g, default_b, _]) = default_color {
            let packed = u16::from_le_bytes([attribute[0], attribute[1]]);
            let [r, g, b] = if packed & 0x8000 == 0 {
                // facet has its own unique color
                [0, 5, 10].map(|shift| f64::from((packed >> shift) & 0x1f) / FACET_COLOR_MAX)
            } else {
                [default_r, default_g, default_b]
            };
            let mut color = Color::default();
            color.set_rgb(r, g, b, ColorSpace::Srgb);
            for _ in 0..3 {
                colors.extend([color.r as f32, color.g as f32, color.b as f32]);
            }
        }
    }

    let mut geometry = BufferGeometry::new();
    geometry.set_attribute("position", BufferAttribute::new(vertices, 3));
    geometry.set_attribute("normal", BufferAttribute::new(normals, 3));
    if default_color.is_some() {
        geometry.set_attribute("color", BufferAttribute::new(colors, 3));
    }

    Ok(Stl {
        geometry,
        alpha: default_color.map(|[_, _, _, alpha]| alpha),
        group_names: Vec::new(),
    })
}

/// Every match of `/<open>([\s\S]*?)<close>/g`, whole.
fn blocks<'a>(text: &'a str, open: &'a str, close: &'a str) -> impl Iterator<Item = &'a str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let from = &rest[rest.find(open)?..];
        let end = open.len() + from[open.len()..].find(close)? + close.len();
        let (block, after) = from.split_at(end);
        rest = after;
        Some(block)
    })
}

/// `/solid\s(.+)/`'s capture, or `''`. The one `\s` may be the line end, in
/// which case the name is the next line.
fn solid_name(solid: &str) -> &str {
    solid
        .match_indices("solid")
        .find_map(|(at, keyword)| {
            let rest = solid[at + keyword.len()..].strip_prefix(is_js_whitespace)?;
            let end = rest
                .find(['\n', '\r', '\u{2028}', '\u{2029}'])
                .unwrap_or(rest.len());
            (end > 0).then(|| &rest[..end])
        })
        .unwrap_or("")
}

/// The longest prefix `[+-]?(?:\d*)(?:\.\d*)?(?:[eE][+-]?\d+)?` matches, which
/// may be empty.
fn float_token(s: &str) -> &str {
    let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
    let mut end = usize::from(s.starts_with(['+', '-']));
    end += digits(&s[end..]);
    if s[end..].starts_with('.') {
        end += 1 + digits(&s[end + 1..]);
    }
    if s[end..].starts_with(['e', 'E']) {
        let sign = usize::from(s[end + 1..].starts_with(['+', '-']));
        let exponent = digits(&s[end + 1 + sign..]);
        if exponent > 0 {
            end += 1 + sign + exponent;
        }
    }
    &s[..end]
}

/// `N` repetitions of `[\s]+(<float>)` at the start of `s`: the values and
/// what follows. A token may be empty (NaN), so a run of whitespace can be
/// split between repetitions; like the regular expression, the longest first
/// run that lets the rest match wins.
fn float_tokens(s: &str, values: &mut [f64]) -> Option<usize> {
    let Some((value, others)) = values.split_first_mut() else {
        return Some(0);
    };
    let mut ends: Vec<usize> = s
        .char_indices()
        .take_while(|&(_, c)| is_js_whitespace(c))
        .map(|(i, c)| i + c.len_utf8())
        .collect();
    while let Some(start) = ends.pop() {
        let token = float_token(&s[start..]);
        let end = start + token.len();
        if let Some(rest) = float_tokens(&s[end..], others) {
            *value = parse_float(token);
            return Some(end + rest);
        }
    }
    None
}

/// Every match of `<keyword>` followed by three [`float_tokens`].
fn triples<'a>(text: &'a str, keyword: &'a str) -> impl Iterator<Item = [f64; 3]> + 'a {
    let mut rest = text;
    std::iter::from_fn(move || loop {
        rest = &rest[rest.find(keyword)? + keyword.len()..];
        let mut values = [f64::NAN; 3];
        if let Some(end) = float_tokens(rest, &mut values) {
            rest = &rest[end..];
            return Some(values);
        }
    })
}

fn parse_ascii(text: &str) -> Stl {
    let mut geometry = BufferGeometry::new();
    let mut vertices: Vec<f32> = Vec::new();
    let mut normals: Vec<f32> = Vec::new();
    let mut group_names = Vec::new();

    // Kept across facets: one without a normal repeats the last one read.
    let mut normal = [0.0; 3];

    for (group, solid) in blocks(text, "solid", "endsolid").enumerate() {
        let start = vertices.len() / 3;
        group_names.push(solid_name(solid).to_string());

        for facet in blocks(solid, "facet", "endfacet") {
            normal = triples(facet, "normal").last().unwrap_or(normal);
            for vertex in triples(facet, "vertex") {
                vertices.extend(vertex.map(|v| v as f32));
                normals.extend(normal.map(|v| v as f32));
            }
        }

        geometry.add_group(start, vertices.len() / 3 - start, group);
    }

    geometry.set_attribute("position", BufferAttribute::new(vertices, 3));
    geometry.set_attribute("normal", BufferAttribute::new(normals, 3));

    Stl {
        geometry,
        alpha: None,
        group_names,
    }
}
