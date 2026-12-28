//! Port of `three.js/examples/jsm/loaders/PLYLoader.js` — the Polygon File
//! Format, ASCII and binary of either endianness, with property renaming and
//! custom attributes.
//!
//! Upstream's quirks are kept:
//!
//! - each attribute keeps the file's own number type (`uchar` colours are a
//!   normalized `Uint8` attribute, `double` positions a `Float64` one), taken
//!   from its first property;
//! - triangles and quads are indexed, larger polygons are dropped;
//! - face colours or face texture coordinates make the geometry non-indexed;
//! - ASCII data that ends early gives the elements read so far, binary data
//!   that does is an error;
//! - a file with no PLY header gives an empty geometry.
//!
//! `parse()` takes the bytes, as `load()` hands them over upstream. A header
//! or element JavaScript would throw a `TypeError` on is an [`Error::Model`].

use std::collections::HashMap;
use std::path::Path;

use super::data_view::DataView;
use super::js_text::{parse_float, parse_int_auto, split_whitespace_runs, trim};
use super::loader::{impl_loader, LoaderBase, ParseFailure};
use crate::core::{ArrayKind, BufferAttribute, BufferGeometry, TypedArray};
use crate::error::Error;
use crate::math::{Color, ColorSpace};

const LOADER: &str = "PLYLoader";

fn error(reason: impl Into<String>) -> Error {
    Error::Model {
        loader: LOADER,
        reason: reason.into(),
    }
}

/// `new PLYLoader()`.
#[derive(Debug, Clone, Default)]
pub struct PlyLoader {
    base: LoaderBase,
    /// `propertyNameMapping`.
    property_names: HashMap<String, String>,
    /// `customPropertyMapping`, in insertion order.
    custom_properties: Vec<(String, Vec<String>)>,
}

impl_loader!(PlyLoader);

impl PlyLoader {
    /// `new PLYLoader()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `loader.setPropertyNameMapping( mapping )`: `( name in the file, name
    /// to read it as )` pairs, replacing any earlier mapping.
    pub fn set_property_name_mapping<K: Into<String>, V: Into<String>>(
        &mut self,
        mapping: impl IntoIterator<Item = (K, V)>,
    ) -> &mut Self {
        self.property_names = mapping
            .into_iter()
            .map(|(from, to)| (from.into(), to.into()))
            .collect();
        self
    }

    /// `loader.setCustomPropertyNameMapping( mapping )`: `( attribute, vertex
    /// properties )` pairs, replacing any earlier mapping. The attribute's
    /// item size is the number of properties.
    pub fn set_custom_property_name_mapping<K: Into<String>, V: Into<String>>(
        &mut self,
        mapping: impl IntoIterator<Item = (K, Vec<V>)>,
    ) -> &mut Self {
        self.custom_properties = mapping
            .into_iter()
            .map(|(attribute, names)| {
                let names = names.into_iter().map(Into::into).collect();
                (attribute.into(), names)
            })
            .collect();
        self
    }

    /// `loader.loadAsync( url )`, synchronously.
    pub fn load<P: AsRef<Path>>(&self, path: P) -> Result<BufferGeometry, Error> {
        self.base
            .load_file(path.as_ref(), ParseFailure::GivenUrl, |_, bytes| {
                self.parse(bytes)
            })
    }

    /// `loader.parse( data )`.
    pub fn parse(&self, data: &[u8]) -> Result<BufferGeometry, Error> {
        let (header_text, header_length) = extract_header_text(data);
        let mut header = self.parse_header(&header_text)?;
        // Without properties there is nothing to read, however many the file
        // declares.
        header
            .elements
            .retain(|element| !element.properties.is_empty());
        let mut buffer = Buffer {
            custom: vec![Vec::new(); self.custom_properties.len()],
            ..Buffer::default()
        };

        if header.format.as_deref() == Some("ascii") {
            let text = String::from_utf8_lossy(data);
            let mut tokens = body_tokens(&text).into_iter();
            'elements: for element in &header.elements {
                let layout = Layout::new(element, &self.custom_properties);
                buffer.declare(&element.name, &layout);
                for _ in 0..element.count {
                    let Some(values) = read_ascii(&element.properties, &mut tokens) else {
                        break 'elements;
                    };
                    buffer.push(&element.name, &values, &layout)?;
                }
            }
        } else {
            let body = data
                .get(header_length..)
                .ok_or_else(|| error(format!("the {}-byte data ends in its header", data.len())))?;
            let little_endian = header.format.as_deref() == Some("binary_little_endian");
            let reader = DataView::new(body, LOADER);
            let mut at = 0;
            for element in &header.elements {
                let layout = Layout::new(element, &self.custom_properties);
                buffer.declare(&element.name, &layout);
                for _ in 0..element.count {
                    let values = read_binary(&element.properties, &reader, &mut at, little_endian)?;
                    buffer.push(&element.name, &values, &layout)?;
                }
            }
        }

        self.post_process(buffer)
    }

    fn parse_header(&self, text: &str) -> Result<Header, Error> {
        let mut header = Header::default();
        // `/^ply([\s\S]*)end_header(\r\n|\r|\n)/`
        let body = text
            .strip_prefix("ply")
            .and_then(|rest| rest.rfind("end_header\r").map(|end| &rest[..end]))
            .unwrap_or("");

        for line in body.split('\r') {
            let line = trim(line);
            if line.is_empty() {
                continue;
            }
            let values = split_whitespace_runs(line);
            match values[0] {
                "format" => header.format = values.get(1).map(ToString::to_string),
                "element" => header.elements.push(Element {
                    name: values.get(1).copied().unwrap_or_default().to_string(),
                    // `for ( j < count )` runs no times for a NaN or negative
                    // count, as this cast's 0.
                    count: values
                        .get(2)
                        .map_or(0, |count| parse_int_auto(count) as u64),
                    properties: Vec::new(),
                }),
                "property" => {
                    let element = header
                        .elements
                        .last_mut()
                        .ok_or_else(|| error("a property before the first element"))?;
                    element.properties.push(self.parse_property(&values[1..])?);
                }
                // `comment` and `obj_info` are read into the header upstream,
                // which `parse()` does not return; the rest are only logged.
                _ => {}
            }
        }
        Ok(header)
    }

    fn parse_property(&self, values: &[&str]) -> Result<Property, Error> {
        let number = |i: usize| Number::parse(values.get(i).copied().unwrap_or_default());
        let (kind, name) = if values.first() == Some(&"list") {
            let kind = PropertyKind::List {
                count: number(1),
                item: number(2),
            };
            (kind, values.get(3))
        } else {
            (PropertyKind::Scalar(number(0)), values.get(1))
        };
        let name = *name.ok_or_else(|| error("a property without a name"))?;
        Ok(Property {
            name: self
                .property_names
                .get(name)
                .map_or(name, String::as_str)
                .to_string(),
            type_name: values[0].to_string(),
            kind,
        })
    }

    fn post_process(&self, buffer: Buffer) -> Result<BufferGeometry, Error> {
        let mut geometry = BufferGeometry::new();
        let vertex = buffer.vertex.unwrap_or_default();
        let face = buffer.face.unwrap_or_default();

        // mandatory buffer data
        if !buffer.indices.is_empty() {
            // `setIndex()`'s `arrayNeedsUint32()`.
            let kind = if buffer.indices.iter().any(|&i| i >= 65535.0) {
                ArrayKind::U32
            } else {
                ArrayKind::U16
            };
            geometry.set_index_attribute(attribute(kind, &buffer.indices, 1, false));
        }
        geometry.set_attribute(
            "position",
            attribute(vertex.position.array_kind()?, &buffer.vertices, 3, false),
        );

        // optional buffer data
        if !buffer.normals.is_empty() {
            geometry.set_attribute(
                "normal",
                attribute(vertex.normal.array_kind()?, &buffer.normals, 3, false),
            );
        }
        if !buffer.uvs.is_empty() {
            geometry.set_attribute(
                "uv",
                attribute(vertex.uv.array_kind()?, &buffer.uvs, 2, false),
            );
        }
        if !buffer.colors.is_empty() {
            geometry.set_attribute("color", color_attribute(vertex.color, &buffer.colors)?);
        }

        if !buffer.face_uvs.is_empty() || !buffer.face_colors.is_empty() {
            geometry = geometry.to_non_indexed();
            if !buffer.face_uvs.is_empty() {
                geometry.set_attribute(
                    "uv",
                    attribute(face.texcoord.array_kind()?, &buffer.face_uvs, 2, false),
                );
            }
            if !buffer.face_colors.is_empty() {
                geometry.set_attribute("color", color_attribute(face.color, &buffer.face_colors)?);
            }
        }

        // custom buffer data
        for (i, (name, properties)) in self.custom_properties.iter().enumerate() {
            if !buffer.custom[i].is_empty() {
                let kind = vertex.custom[i].array_kind()?;
                geometry.set_attribute(
                    name,
                    attribute(kind, &buffer.custom[i], properties.len(), false),
                );
            }
        }

        Ok(geometry)
    }
}

fn attribute(
    kind: ArrayKind,
    values: &[f64],
    item_size: usize,
    normalized: bool,
) -> BufferAttribute {
    BufferAttribute::from_typed(TypedArray::from_f64(kind, values), item_size, normalized)
}

fn color_attribute(number: Number, values: &[f64]) -> Result<BufferAttribute, Error> {
    let normalized = !number.is_float();
    Ok(attribute(number.array_kind()?, values, 3, normalized))
}

/// A property's number type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Number {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    F32,
    F64,
    /// A type name PLY does not have, or a list where a number is expected: it
    /// reads as `undefined` from ASCII data and cannot make an attribute.
    Unknown,
}

impl Number {
    fn parse(name: &str) -> Self {
        match name {
            "char" | "int8" => Self::I8,
            "uchar" | "uint8" => Self::U8,
            "short" | "int16" => Self::I16,
            "ushort" | "uint16" => Self::U16,
            "int" | "int32" => Self::I32,
            "uint" | "uint32" => Self::U32,
            "float" | "float32" => Self::F32,
            "double" | "float64" => Self::F64,
            _ => Self::Unknown,
        }
    }

    fn is_float(self) -> bool {
        matches!(self, Self::F32 | Self::F64)
    }

    /// `getBufferAttributeClass( type )`.
    fn array_kind(self) -> Result<ArrayKind, Error> {
        Ok(match self {
            Self::I8 => ArrayKind::I8,
            Self::U8 => ArrayKind::U8,
            Self::I16 => ArrayKind::I16,
            Self::U16 => ArrayKind::U16,
            Self::I32 => ArrayKind::I32,
            Self::U32 => ArrayKind::U32,
            Self::F32 => ArrayKind::F32,
            Self::F64 => ArrayKind::F64,
            Self::Unknown => return Err(error("a property of an unknown type")),
        })
    }

    /// `getColorScale( type )`. Signed and 32-bit integers get the `uchar`
    /// scale, as upstream.
    fn color_scale(self) -> f64 {
        match self {
            Self::F32 | Self::F64 => 1.0,
            Self::U16 => 1.0 / 65535.0,
            _ => 1.0 / 255.0,
        }
    }

    /// `parseASCIINumber( n, type )`.
    fn read_ascii(self, token: &str) -> f64 {
        match self {
            Self::F32 | Self::F64 => parse_float(token),
            Self::Unknown => f64::NAN,
            _ => parse_int_auto(token),
        }
    }

    /// `getBinaryReader( … ).read( at )`, advancing `at` by its `size`.
    fn read_binary(
        self,
        reader: &DataView,
        at: &mut usize,
        little_endian: bool,
    ) -> Result<f64, Error> {
        let offset = *at as f64;
        *at += self.array_kind()?.bytes_per_element();
        Ok(match self {
            Self::I8 => reader.i8(offset)?.into(),
            Self::U8 => reader.u8(offset)?.into(),
            Self::I16 => reader.i16(offset, little_endian)?.into(),
            Self::U16 => reader.u16(offset, little_endian)?.into(),
            Self::I32 => reader.i32(offset, little_endian)?.into(),
            Self::U32 => reader.u32(offset, little_endian)?.into(),
            Self::F32 => reader.f32(offset, little_endian)?.into(),
            Self::F64 => reader.f64(offset, little_endian)?,
            Self::Unknown => f64::NAN,
        })
    }
}

#[derive(Clone, Copy, Debug)]
enum PropertyKind {
    Scalar(Number),
    List { count: Number, item: Number },
}

#[derive(Debug)]
struct Property {
    name: String,
    /// As the file spells it, which is how custom attributes compare types.
    type_name: String,
    kind: PropertyKind,
}

#[derive(Debug)]
struct Element {
    name: String,
    count: u64,
    properties: Vec<Property>,
}

#[derive(Debug, Default)]
struct Header {
    format: Option<String>,
    elements: Vec<Element>,
}

/// One property's value in one element.
#[derive(Debug)]
enum Value {
    Number(f64),
    List(Vec<f64>),
}

/// `extractHeaderText( bytes )`: the non-empty lines up to `end_header`, one
/// character per byte and joined with `\r`, and the body's offset.
fn extract_header_text(bytes: &[u8]) -> (String, usize) {
    let mut text = String::new();
    let mut line = String::new();
    let mut length = bytes.len();
    for (i, &byte) in bytes.iter().enumerate() {
        if byte != b'\n' && byte != b'\r' {
            line.push(char::from(byte));
            continue;
        }
        if !line.is_empty() {
            text.push_str(&line);
            text.push('\r');
        }
        if line == "end_header" {
            length = i + 1;
            break;
        }
        line.clear();
    }
    // ascii section using \r\n as line endings
    if bytes.starts_with(b"ply\r\n") {
        length += 1;
    }
    (text, length)
}

/// `/end_header\s+(\S[\s\S]*\S|\S)\s*$/`'s capture, split on whitespace.
fn body_tokens(text: &str) -> Vec<&str> {
    const END_HEADER: &str = "end_header";
    text.match_indices(END_HEADER)
        .map(|(at, _)| &text[at + END_HEADER.len()..])
        .find(|rest| trim(rest).len() < rest.len() && !rest.starts_with(trim(rest)))
        .map(|rest| split_whitespace_runs(trim(rest)))
        .unwrap_or_default()
}

/// `parseASCIIElement( properties, tokens )`: `None` when the tokens run out.
fn read_ascii<'a>(
    properties: &[Property],
    tokens: &mut impl Iterator<Item = &'a str>,
) -> Option<Vec<Value>> {
    let mut values = Vec::with_capacity(properties.len());
    for property in properties {
        values.push(match property.kind {
            PropertyKind::Scalar(number) => Value::Number(number.read_ascii(tokens.next()?)),
            PropertyKind::List { count, item } => {
                let count = count.read_ascii(tokens.next()?);
                let mut list = Vec::new();
                while (list.len() as f64) < count {
                    list.push(item.read_ascii(tokens.next()?));
                }
                Value::List(list)
            }
        });
    }
    Some(values)
}

/// `binaryReadElement( at, properties )`.
fn read_binary(
    properties: &[Property],
    reader: &DataView,
    at: &mut usize,
    little_endian: bool,
) -> Result<Vec<Value>, Error> {
    properties
        .iter()
        .map(|property| {
            Ok(match property.kind {
                PropertyKind::Scalar(number) => {
                    Value::Number(number.read_binary(reader, at, little_endian)?)
                }
                PropertyKind::List { count, item } => {
                    let count = count.read_binary(reader, at, little_endian)?;
                    let mut list = Vec::new();
                    while (list.len() as f64) < count {
                        list.push(item.read_binary(reader, at, little_endian)?);
                    }
                    Value::List(list)
                }
            })
        })
        .collect()
}

/// An attribute's columns in an element, when every one is there, and the
/// type its first one gives it.
#[derive(Clone, Copy, Debug)]
struct Columns<const N: usize> {
    columns: Option<[usize; N]>,
    number: Number,
}

/// `getAttributeDescriptor( properties )`, with names resolved to columns.
#[derive(Debug)]
struct Layout {
    position: Columns<3>,
    normal: Columns<3>,
    uv: Columns<2>,
    color: Columns<3>,
    texcoord: Option<(usize, Number)>,
    /// `element.vertex_indices || element.vertex_index`.
    vertex_indices: [Option<usize>; 2],
    /// Per custom attribute, its properties' columns and its type.
    custom: Vec<(Vec<Option<usize>>, Number)>,
}

impl Layout {
    fn new(element: &Element, custom_properties: &[(String, Vec<String>)]) -> Self {
        let properties = &element.properties;
        // The descriptor takes the type of the first property of a name, the
        // element keeps the value of the last.
        let number_of = |name: &str| {
            let property = properties.iter().find(|property| property.name == name)?;
            Some(match property.kind {
                PropertyKind::Scalar(number) => number,
                PropertyKind::List { .. } => Number::Unknown,
            })
        };
        let column_of = |name: &str| properties.iter().rposition(|p| p.name == name);
        let find = |names: &[&str]| {
            names
                .iter()
                .find_map(|name| Some((number_of(name)?, column_of(name)?)))
        };
        fn columns<const N: usize>(
            found: [Option<(Number, usize)>; N],
            default: Number,
        ) -> Columns<N> {
            let number = found[0].map_or(default, |(number, _)| number);
            let mut columns = [0; N];
            for (column, found) in columns.iter_mut().zip(found) {
                let Some((_, at)) = found else {
                    return Columns {
                        columns: None,
                        number,
                    };
                };
                *column = at;
            }
            Columns {
                columns: Some(columns),
                number,
            }
        }

        Self {
            position: columns(
                [
                    find(&["x", "px", "posx"]),
                    find(&["y", "py", "posy"]),
                    find(&["z", "pz", "posz"]),
                ],
                Number::F32,
            ),
            normal: columns(
                [
                    find(&["nx", "normalx"]),
                    find(&["ny", "normaly"]),
                    find(&["nz", "normalz"]),
                ],
                Number::F32,
            ),
            uv: columns(
                [
                    find(&["s", "u", "texture_u", "tx"]),
                    find(&["t", "v", "texture_v", "ty"]),
                ],
                Number::F32,
            ),
            color: columns(
                [
                    find(&["red", "diffuse_red", "r", "diffuse_r"]),
                    find(&["green", "diffuse_green", "g", "diffuse_g"]),
                    find(&["blue", "diffuse_blue", "b", "diffuse_b"]),
                ],
                Number::U8,
            ),
            texcoord: properties
                .iter()
                .find(|property| property.name == "texcoord")
                .and_then(|property| match property.kind {
                    PropertyKind::List { item, .. } => Some((column_of("texcoord")?, item)),
                    PropertyKind::Scalar(_) => None,
                }),
            vertex_indices: ["vertex_indices", "vertex_index"].map(column_of),
            custom: custom_properties
                .iter()
                .map(|(_, names)| {
                    let mut found = names
                        .iter()
                        .filter_map(|name| properties.iter().find(|p| p.name == *name));
                    let number = match found.next() {
                        Some(first) if found.all(|p| p.type_name == first.type_name) => {
                            number_of(&first.name).unwrap_or(Number::Unknown)
                        }
                        _ => Number::F32,
                    };
                    (names.iter().map(|name| column_of(name)).collect(), number)
                })
                .collect(),
        }
    }
}

/// The types `postProcess()` reads off an element's descriptor.
#[derive(Debug)]
struct Types {
    position: Number,
    normal: Number,
    uv: Number,
    color: Number,
    texcoord: Number,
    custom: Vec<Number>,
}

impl Default for Types {
    fn default() -> Self {
        Self {
            position: Number::F32,
            normal: Number::F32,
            uv: Number::F32,
            color: Number::U8,
            texcoord: Number::F32,
            custom: Vec::new(),
        }
    }
}

/// `createBuffer()`: the attributes as they accumulate.
#[derive(Debug, Default)]
struct Buffer {
    indices: Vec<f64>,
    vertices: Vec<f64>,
    normals: Vec<f64>,
    uvs: Vec<f64>,
    face_uvs: Vec<f64>,
    colors: Vec<f64>,
    face_colors: Vec<f64>,
    custom: Vec<Vec<f64>>,
    /// `descriptors.vertex` and `descriptors.face`.
    vertex: Option<Types>,
    face: Option<Types>,
}

/// A scalar column; a list there is an error, `undefined` (NaN) a missing one.
fn number_at(values: &[Value], column: Option<usize>) -> Result<f64, Error> {
    match column.map(|column| &values[column]) {
        Some(Value::Number(number)) => Ok(*number),
        Some(Value::List(_)) => Err(error("a list property where a number is needed")),
        None => Ok(f64::NAN),
    }
}

fn push_columns<const N: usize>(
    out: &mut Vec<f64>,
    values: &[Value],
    columns: &Columns<N>,
) -> Result<(), Error> {
    for column in columns.columns.into_iter().flatten() {
        out.push(number_at(values, Some(column))?);
    }
    Ok(())
}

/// An element's sRGB colour in the working space, back at its type's scale.
fn working_color(values: &[Value], columns: &Columns<3>) -> Result<Option<[f64; 3]>, Error> {
    let Some([r, g, b]) = columns.columns else {
        return Ok(None);
    };
    let scale = columns.number.color_scale();
    let mut color = Color::default();
    color.set_rgb(
        number_at(values, Some(r))? * scale,
        number_at(values, Some(g))? * scale,
        number_at(values, Some(b))? * scale,
        ColorSpace::Srgb,
    );
    let inv_scale = 1.0 / scale;
    Ok(Some([color.r, color.g, color.b].map(|c| c * inv_scale)))
}

impl Buffer {
    fn declare(&mut self, element: &str, layout: &Layout) {
        let types = Types {
            position: layout.position.number,
            normal: layout.normal.number,
            uv: layout.uv.number,
            color: layout.color.number,
            texcoord: layout.texcoord.map_or(Number::F32, |(_, number)| number),
            custom: layout.custom.iter().map(|(_, number)| *number).collect(),
        };
        match element {
            "vertex" => self.vertex = Some(types),
            "face" => self.face = Some(types),
            _ => {}
        }
    }

    /// `handleElement( buffer, elementName, element, attributeDescriptor )`.
    fn push(&mut self, element: &str, values: &[Value], layout: &Layout) -> Result<(), Error> {
        match element {
            "vertex" => self.push_vertex(values, layout),
            "face" => self.push_face(values, layout),
            _ => Ok(()),
        }
    }

    fn push_vertex(&mut self, values: &[Value], layout: &Layout) -> Result<(), Error> {
        push_columns(&mut self.vertices, values, &layout.position)?;
        push_columns(&mut self.normals, values, &layout.normal)?;
        push_columns(&mut self.uvs, values, &layout.uv)?;
        if let Some(color) = working_color(values, &layout.color)? {
            // `Math.round()`: halves round up.
            let is_float = layout.color.number.is_float();
            self.colors
                .extend(color.map(|c| if is_float { c } else { (c + 0.5).floor() }));
        }
        for (out, (columns, _)) in self.custom.iter_mut().zip(&layout.custom) {
            for &column in columns {
                out.push(number_at(values, column)?);
            }
        }
        Ok(())
    }

    fn push_face(&mut self, values: &[Value], layout: &Layout) -> Result<(), Error> {
        let vertex_indices = layout
            .vertex_indices
            .iter()
            .flatten()
            .find_map(|&column| match &values[column] {
                Value::List(list) => Some(list),
                Value::Number(_) => None,
            })
            .ok_or_else(|| error("a face without a vertex_indices list"))?;
        let texcoord = layout
            .texcoord
            .and_then(|(column, _)| match &values[column] {
                Value::List(list) => Some(list),
                Value::Number(_) => None,
            });

        // according to the spec, quads need to be split along a specific rule
        // 4 0 1 2 3 results in 0,1,2 and 0,2,3
        let corners: &[usize] = match vertex_indices.len() {
            3 => &[0, 1, 2],
            4 => &[0, 1, 2, 0, 2, 3],
            _ => &[],
        };
        self.indices
            .extend(corners.iter().map(|&corner| vertex_indices[corner]));
        if let Some(uv) = texcoord.filter(|uv| uv.len() == 2 * vertex_indices.len()) {
            for &corner in corners {
                self.face_uvs.extend([uv[2 * corner], uv[2 * corner + 1]]);
            }
        }

        // face colors, which a dropped polygon still adds a triangle of
        if let Some(color) = working_color(values, &layout.color)? {
            let vertices = if vertex_indices.len() == 4 { 6 } else { 3 };
            for _ in 0..vertices {
                self.face_colors.extend(color);
            }
        }
        Ok(())
    }
}
