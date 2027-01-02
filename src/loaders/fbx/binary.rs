//! `BinaryParser` and `BinaryReader`.

use super::tree::{error, Connection, Id, Node, Property, Value};
use super::{LOADER, MAX_NESTING};
use crate::addons::libs::fflate::unzlib_sync;
use crate::error::Error;
use crate::loaders::byte_view::ByteView;

const MAGIC: &[u8] = b"Kaydara FBX Binary  \0";
/// The magic, two unknown bytes, then the version.
const VERSION_OFFSET: usize = 23;
const OLDEST_VERSION: u32 = 6400;
/// The first version whose node headers are 64-bit.
const WIDE_VERSION: u32 = 7500;
/// Everything after the last node, short of its alignment padding.
const FOOTER: usize = 160;
const ALIGNMENT: usize = 16;
/// The most numbers the arrays of a file have together, 2 GiB of them: a few
/// compressed bytes can ask for any number.
const MAX_VALUES: usize = 1 << 28;

/// `isFbxFormatBinary( buffer )`.
pub(super) fn is_binary(buffer: &[u8]) -> bool {
    buffer.starts_with(MAGIC)
}

/// What a property list holds, before it is given a name.
#[derive(Clone, Debug)]
enum Raw {
    Value(Value),
    /// The only kind `Array.isArray()` is true of.
    Array(Vec<f64>),
}

impl Raw {
    fn value(&self) -> Value {
        match self {
            Self::Value(value) => value.clone(),
            Self::Array(numbers) => Value::Numbers(numbers.clone()),
        }
    }

    fn text(&self) -> Option<&str> {
        match self {
            Self::Value(Value::Text(text)) => Some(text),
            _ => None,
        }
    }

    fn number(&self) -> Option<f64> {
        match self {
            Self::Value(Value::Number(v)) => Some(*v),
            _ => None,
        }
    }
}

struct Reader<'a> {
    view: ByteView<'a>,
    offset: usize,
    remaining_values: usize,
}

/// A node as its parent receives it.
struct Parsed {
    name: String,
    node: Node,
    single_property: bool,
    properties: Vec<Raw>,
}

macro_rules! scalars {
    ($($name:ident -> $ty:ty, $read:ident;)*) => {
        $(fn $name(&mut self) -> Result<$ty, Error> {
            let value = self.view.$read(self.offset)?;
            self.offset += size_of::<$ty>();
            Ok(value)
        })*
    };
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            view: ByteView::new(bytes, LOADER),
            offset: 0,
            remaining_values: MAX_VALUES,
        }
    }

    scalars! {
        u8 -> u8, u8;
        u32 -> u32, u32_le;
        f32 -> f32, f32_le;
        f64 -> f64, f64_le;
    }

    fn bytes(&mut self, length: usize) -> Result<&'a [u8], Error> {
        let bytes = self.view.slice(self.offset, length)?;
        self.offset += length;
        Ok(bytes)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        let bytes = self.bytes(N)?;
        Ok(bytes.try_into().expect("bytes() returns what was asked"))
    }

    /// `getUint64()`, saturated: sizes past the address space fail to read.
    fn size(&mut self, version: u32) -> Result<usize, Error> {
        let size = if version >= WIDE_VERSION {
            u64::from_le_bytes(self.array()?)
        } else {
            u64::from(self.u32()?)
        };
        Ok(usize::try_from(size).unwrap_or(usize::MAX))
    }

    /// `getString( size )`: UTF-8 up to the first NUL.
    fn string(&mut self, size: usize) -> Result<String, Error> {
        let bytes = self.bytes(size)?;
        let end = bytes.iter().position(|&b| b == 0).unwrap_or(size);
        let text = String::from_utf8_lossy(&bytes[..end]);
        Ok(text.strip_prefix('\u{feff}').unwrap_or(&text).to_string())
    }

    /// `count` values of `N` bytes.
    fn numbers<const N: usize>(
        &mut self,
        count: usize,
        compressed: Option<usize>,
        read: impl Fn([u8; N]) -> f64,
    ) -> Result<Vec<f64>, Error> {
        // Every array is retained as f64 values in the same file tree.
        self.remaining_values = self
            .remaining_values
            .checked_sub(count)
            .ok_or_else(|| error("the arrays are too large"))?;
        let size = count.saturating_mul(N);
        let data;
        let bytes = if let Some(length) = compressed {
            data = unzlib_sync(self.bytes(length)?, size)?;
            if data.len() != size {
                return Err(error("array does not have its stated length"));
            }
            &data[..]
        } else {
            self.bytes(size)?
        };
        let mut values = Vec::new();
        values
            .try_reserve_exact(count)
            .map_err(|_| error("cannot allocate array"))?;
        values.extend(bytes.as_chunks::<N>().0.iter().map(|&bytes| read(bytes)));
        Ok(values)
    }

    fn typed_array(
        &mut self,
        kind: u8,
        count: usize,
        compressed: Option<usize>,
    ) -> Result<Vec<f64>, Error> {
        match kind {
            // Only the lowest bit says true.
            b'b' | b'c' => self.numbers(count, compressed, |[b]| f64::from(b & 1)),
            b'd' => self.numbers(count, compressed, f64::from_le_bytes),
            b'f' => self.numbers(count, compressed, |b| f64::from(f32::from_le_bytes(b))),
            b'i' => self.numbers(count, compressed, |b| f64::from(i32::from_le_bytes(b))),
            _ => self.numbers(count, compressed, |b| i64::from_le_bytes(b) as f64),
        }
    }

    /// `parseProperty( reader )`.
    fn property(&mut self) -> Result<Raw, Error> {
        let value = match self.u8()? {
            b'C' => Value::Bool(self.u8()? & 1 == 1),
            b'D' => Value::Number(self.f64()?),
            b'F' => Value::Number(f64::from(self.f32()?)),
            b'I' => Value::Number(f64::from(i32::from_le_bytes(self.array()?))),
            b'L' => Value::Number(i64::from_le_bytes(self.array()?) as f64),
            b'Y' => Value::Number(f64::from(i16::from_le_bytes(self.array()?))),
            b'R' => {
                let length = self.u32()? as usize;
                Value::Bytes(self.bytes(length)?.to_vec())
            }
            b'S' => {
                let length = self.u32()? as usize;
                Value::Text(self.string(length)?)
            }
            kind @ (b'b' | b'c' | b'd' | b'f' | b'i' | b'l') => {
                let count = self.u32()? as usize;
                let compressed = self.u32()? != 0;
                let length = self.u32()? as usize;
                let data = self.typed_array(kind, count, compressed.then_some(length))?;
                return Ok(Raw::Array(data));
            }
            kind => {
                let kind = char::from(kind);
                return Err(error(format!("Unknown property type {kind}")));
            }
        };
        Ok(Raw::Value(value))
    }

    /// `endOfContent( reader )`.
    fn end_of_content(&self) -> bool {
        let footer = self.offset + FOOTER + ALIGNMENT;
        let size = self.view.len();
        if size.is_multiple_of(ALIGNMENT) {
            footer / ALIGNMENT * ALIGNMENT >= size
        } else {
            footer >= size
        }
    }

    /// `parseNode( reader, version )`: `None` for a null record.
    fn node(&mut self, version: u32, depth: usize) -> Result<Option<Parsed>, Error> {
        if depth > MAX_NESTING {
            return Err(error("Nodes are nested too deeply"));
        }
        let end = self.size(version)?;
        let count = self.size(version)?;
        // The length of the property list is not needed.
        self.size(version)?;
        let name_length = usize::from(self.u8()?);
        let name = self.string(name_length)?;
        if end == 0 {
            return Ok(None);
        }

        let mut properties = Vec::new();
        for _ in 0..count {
            properties.push(self.property()?);
        }
        let single_property = count == 1 && self.offset == end;

        let mut node = Node::default();
        while end > self.offset {
            if let Some(child) = self.node(version, depth + 1)? {
                add_child(&name, &mut node, child)?;
            }
        }
        // The first three properties are the id, the name and the type.
        node.id = properties.first().and_then(Raw::number);
        let text = |i: usize| properties.get(i).and_then(Raw::text);
        let text = |i: usize| text(i).filter(|t| !t.is_empty()).map(str::to_string);
        node.attr_name = text(1);
        node.attr_type = text(2);
        Ok(Some(Parsed {
            name,
            node,
            single_property,
            properties,
        }))
    }
}

/// `parseSubNode( name, node, subNode )`.
fn add_child(name: &str, node: &mut Node, child: Parsed) -> Result<(), Error> {
    let Parsed {
        name: child_name,
        node: mut child,
        single_property,
        properties,
    } = child;

    if single_property {
        match properties.into_iter().next() {
            Some(Raw::Array(numbers)) => {
                child.a = Some(numbers);
                node.set_node(child_name, child);
            }
            Some(Raw::Value(value)) => node.set(child_name, value),
            None => {}
        }
    } else if name == "Connections" && child_name == "C" {
        // The first property is the kind of connection: OO, OP, …
        let id = |i: usize| properties.get(i).and_then(Raw::number).map(Id::new);
        let (Some(from), Some(to)) = (id(1), id(2)) else {
            return Err(error("A connection is not between two ids"));
        };
        node.connections.get_or_insert_default().push(Connection {
            from,
            to,
            relationship: properties.get(3).and_then(Raw::text).map(str::to_string),
        });
    } else if child_name == "Properties70" {
        node.absorb(child);
    } else if name == "Properties70" && child_name == "P" {
        let text = |i: usize| {
            let text = properties.get(i).and_then(Raw::text);
            text.ok_or_else(|| error("A property has no name or type"))
        };
        let lcl = |text: &str| match text.strip_prefix("Lcl ") {
            Some(rest) => format!("Lcl_{rest}"),
            None => text.to_string(),
        };
        let (property_name, kind) = (lcl(text(0)?), lcl(text(1)?));
        let is_vector = matches!(&*kind, "Color" | "ColorRGB" | "Vector" | "Vector3D")
            || kind.starts_with("Lcl_");
        let value = if is_vector {
            let number = |i: usize| properties.get(i).and_then(Raw::number);
            let vector = [4, 5, 6].map(|i| number(i).unwrap_or(f64::NAN));
            Some(Value::Numbers(vector.to_vec()))
        } else {
            properties.get(4).map(Raw::value)
        };
        let property = Value::Property(Box::new(Property { kind, value }));
        node.set(property_name, property);
    } else {
        let key = child.id.map(|id| Id::new(id).key());
        match node.get_mut(&child_name) {
            None => match key {
                Some(key) => {
                    let mut by_id = Node::default();
                    by_id.set_node(key, child);
                    node.set_node(child_name, by_id);
                }
                None => node.set_node(child_name, child),
            },
            Some(Value::Nodes(nodes)) => nodes.push(child),
            Some(Value::Node(first)) if child_name == "PoseNode" => {
                let first = std::mem::take(&mut **first);
                node.set(child_name, Value::Nodes(vec![first, child]));
            }
            Some(Value::Node(siblings)) => {
                // Of several nodes with one id, or none, the first stays.
                let key = key.unwrap_or_else(|| "undefined".into());
                if !siblings.has(&key) {
                    siblings.set_node(key, child);
                }
            }
            Some(_) => {
                return Err(error(format!("{child_name} is both a property and a node")));
            }
        }
    }
    Ok(())
}

/// `new BinaryParser().parse( buffer )`.
pub(super) fn parse(buffer: &[u8]) -> Result<Node, Error> {
    let mut reader = Reader::new(buffer);
    reader.offset = VERSION_OFFSET;
    let version = reader.u32()?;
    if version < OLDEST_VERSION {
        return Err(super::unsupported_version(f64::from(version)));
    }
    let mut tree = Node::default();
    while !reader.end_of_content() {
        if let Some(parsed) = reader.node(version, 0)? {
            tree.set_node(parsed.name, parsed.node);
        }
    }
    Ok(tree)
}

#[cfg(test)]
mod tests {
    use super::{Raw, Reader};

    // zlib stream containing the two boolean bytes [1, 0].
    const FLAGS: &[u8] = &[120, 156, 99, 100, 0, 0, 0, 4, 0, 2];

    #[test]
    fn compressed_arrays_share_the_file_budget() {
        let bytes = FLAGS.repeat(2);
        let mut reader = Reader::new(&bytes);
        reader.remaining_values = 3;
        assert!(reader.typed_array(b'b', 2, Some(FLAGS.len())).is_ok());
        assert!(reader.typed_array(b'b', 2, Some(FLAGS.len())).is_err());
        assert_eq!(reader.offset, FLAGS.len());
    }

    #[test]
    fn compressed_array_must_match_the_declared_element_count() {
        let read = |count: u32| {
            let mut bytes = vec![b'b'];
            bytes.extend(count.to_le_bytes());
            bytes.extend(1u32.to_le_bytes());
            bytes.extend((FLAGS.len() as u32).to_le_bytes());
            bytes.extend(FLAGS);
            Reader::new(&bytes).property()
        };
        assert!(matches!(read(2), Ok(Raw::Array(v)) if v == [1.0, 0.0]));
        for count in [1, 3, u32::MAX] {
            assert!(read(count).is_err());
        }
    }
}
