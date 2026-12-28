//! `USDCParser`: binary layers.

use std::collections::HashMap;
use std::rc::Rc;

use super::compression::{decompress, decompress_integers};
use super::value::{Fields, Spec, SpecType, Specs, TimeSamples, Value};
use super::{error, LOADER};
use crate::error::Error;
use crate::extras::data_utils::from_half_float;
use crate::loaders::byte_view::ByteView;
use crate::loaders::js_object::JsObject;

pub(super) const MAGIC: &[u8] = b"PXR-USDC";
const VERSION_AT: usize = 8;
const TABLE_OFFSET_AT: usize = 16;
const SECTION_NAME_BYTES: usize = 16;
/// The first version, all of them with major 0, whose sections are compressed.
const COMPRESSED_SECTIONS: u8 = 4;
/// The first whose arrays have 64-bit lengths.
const LONG_ARRAYS: u8 = 7;
/// Ends a spec's fields.
const FIELD_SET_END: i32 = -1;
const MAX_FIELDS: usize = 10_000;
/// As deep, brothers included, as three reads the paths of the old versions.
const MAX_PATH_DEPTH: usize = 1000;

/// `TypeEnum`, of the types that are read.
mod type_enum {
    pub const BOOL: u8 = 1;
    pub const UCHAR: u8 = 2;
    pub const INT: u8 = 3;
    pub const UINT: u8 = 4;
    pub const INT64: u8 = 5;
    pub const UINT64: u8 = 6;
    pub const HALF: u8 = 7;
    pub const FLOAT: u8 = 8;
    pub const DOUBLE: u8 = 9;
    pub const STRING: u8 = 10;
    pub const TOKEN: u8 = 11;
    pub const ASSET_PATH: u8 = 12;
    pub const MATRIX2D: u8 = 13;
    pub const MATRIX3D: u8 = 14;
    pub const MATRIX4D: u8 = 15;
    pub const QUATD: u8 = 16;
    pub const QUATF: u8 = 17;
    pub const QUATH: u8 = 18;
    pub const VEC2D: u8 = 19;
    pub const VEC2F: u8 = 20;
    pub const VEC2H: u8 = 21;
    pub const VEC2I: u8 = 22;
    pub const VEC3D: u8 = 23;
    pub const VEC3F: u8 = 24;
    pub const VEC3H: u8 = 25;
    pub const VEC3I: u8 = 26;
    pub const VEC4D: u8 = 27;
    pub const VEC4F: u8 = 28;
    pub const VEC4I: u8 = 30;
    pub const PATH_LIST_OP: u8 = 34;
    pub const PATH_VECTOR: u8 = 40;
    pub const TOKEN_VECTOR: u8 = 41;
    pub const VARIANT_SELECTION_MAP: u8 = 45;
    pub const TIME_SAMPLES: u8 = 46;
    pub const DOUBLE_VECTOR: u8 = 48;
}
use type_enum as t;

/// `ValueRep`: a value, or where it is.
#[derive(Clone, Copy)]
struct ValueRep(u64);

impl ValueRep {
    fn is_array(self) -> bool {
        self.0 >> 63 != 0
    }

    fn is_inlined(self) -> bool {
        self.0 >> 62 & 1 != 0
    }

    fn is_compressed(self) -> bool {
        self.0 >> 61 & 1 != 0
    }

    fn type_enum(self) -> u8 {
        (self.0 >> 48) as u8
    }

    fn payload(self) -> usize {
        (self.0 & 0xffff_ffff_ffff) as usize
    }
}

/// `BinaryReader`.
#[derive(Clone)]
struct Reader<'a> {
    view: ByteView<'a>,
    at: usize,
}

macro_rules! readers {
    ($($name:ident: $ty:ty = $view:ident;)*) => {
        $(fn $name(&mut self) -> Result<$ty, Error> {
            let value = self.view.$view(self.at)?;
            self.at += size_of::<$ty>();
            Ok(value)
        })*
    };
}

impl<'a> Reader<'a> {
    readers! {
        u8: u8 = u8;
        u16: u16 = u16_le;
        u32: u32 = u32_le;
        i32: i32 = i32_le;
        u64: u64 = u64_le;
        f32: f32 = f32_le;
        f64: f64 = f64_le;
    }

    /// A count of things that take up at least `bytes` each.
    fn count(&mut self, bytes: usize) -> Result<usize, Error> {
        let count = self.u64()?;
        self.fits(count, bytes)
    }

    fn fits(&self, count: u64, bytes: usize) -> Result<usize, Error> {
        let left = self.view.len().saturating_sub(self.at);
        let count = usize::try_from(count).ok();
        let count = count.filter(|&count| count <= left / bytes);
        count.ok_or_else(|| error("a list is longer than the file"))
    }

    fn bytes(&mut self, length: usize) -> Result<&'a [u8], Error> {
        let bytes = self.view.slice(self.at, length)?;
        self.at += length;
        Ok(bytes)
    }

    /// Bytes after their length.
    fn sized(&mut self) -> Result<&'a [u8], Error> {
        let length = self.count(1)?;
        self.bytes(length)
    }

    fn integers(&mut self, count: usize) -> Result<Vec<i32>, Error> {
        decompress_integers(self.sized()?, count)
    }

    /// `_readHalf()`.
    fn half(&mut self) -> Result<f64, Error> {
        Ok(f64::from(from_half_float(self.u16()?)))
    }

    /// Where an offset from here, after the offset itself, leads.
    fn relative(&mut self) -> Result<usize, Error> {
        let offset = self.u64()? as i64;
        let start = self.at - size_of::<u64>();
        let at = isize::try_from(offset).ok();
        let at = at.and_then(|offset| start.checked_add_signed(offset));
        at.ok_or_else(|| error("an offset leads out of the file"))
    }
}

/// How `_readScalarValue()` and `_readArrayValue()` read a component.
#[derive(Clone, Copy)]
enum Component {
    I32,
    U32,
    Half,
    F32,
    F64,
}

impl Component {
    fn bytes(self) -> usize {
        match self {
            Self::Half => 2,
            Self::I32 | Self::U32 | Self::F32 => 4,
            Self::F64 => 8,
        }
    }

    fn read(self, reader: &mut Reader, count: usize) -> Result<Vec<f64>, Error> {
        let values = (0..count).map(|_| {
            Ok(match self {
                Self::I32 => f64::from(reader.i32()?),
                Self::U32 => f64::from(reader.u32()?),
                Self::Half => reader.half()?,
                Self::F32 => f64::from(reader.f32()?),
                Self::F64 => reader.f64()?,
            })
        });
        values.collect()
    }
}

struct RawSpec {
    path: i32,
    field_set: i32,
    spec_type: i32,
}

struct Parser<'a> {
    view: ByteView<'a>,
    minor: u8,
    is_old: bool,
    sections: HashMap<String, usize>,
    /// How many bytes each of them has.
    sizes: HashMap<String, usize>,
    tokens: Vec<Rc<str>>,
    strings: Vec<u32>,
    fields: Vec<(i32, ValueRep)>,
    /// The values already read, by field.
    values: HashMap<usize, Value>,
    field_sets: Vec<i32>,
    paths: HashMap<i32, String>,
}

/// `parseData( buffer )`.
pub(super) fn parse(data: &[u8]) -> Result<Specs, Error> {
    let view = ByteView::new(data, LOADER);
    if !data.starts_with(MAGIC) {
        return Err(error("not a valid USDC file"));
    }
    let (major, minor) = (view.u8(VERSION_AT)?, view.u8(VERSION_AT + 1)?);
    let mut parser = Parser {
        view,
        minor: if major == 0 { minor } else { u8::MAX },
        is_old: (minor, view.u8(VERSION_AT + 2)?) == (0, 1),
        sections: HashMap::new(),
        sizes: HashMap::new(),
        tokens: Vec::new(),
        strings: Vec::new(),
        fields: Vec::new(),
        values: HashMap::new(),
        field_sets: Vec::new(),
        paths: HashMap::new(),
    };
    parser.read_table()?;
    parser.read_tokens()?;
    parser.read_strings()?;
    parser.read_fields()?;
    parser.read_field_sets()?;
    parser.read_paths()?;
    let mut specs = Specs::default();
    for spec in parser.read_specs()? {
        let Some(path) = parser.paths.get(&spec.path).cloned() else {
            continue;
        };
        let spec_type = match spec.spec_type {
            1 => SpecType::Attribute,
            6 => SpecType::Prim,
            8 => SpecType::Relationship,
            _ => SpecType::Other,
        };
        let fields = parser.fields_of(spec.field_set)?;
        specs.set(path, Spec::new(spec_type, fields));
    }
    Ok(specs)
}

fn at_index<T>(list: &[T], index: impl TryInto<usize>) -> Option<&T> {
    list.get(index.try_into().ok()?)
}

impl<'a> Parser<'a> {
    fn reader(&self, at: usize) -> Reader<'a> {
        Reader {
            view: self.view,
            at,
        }
    }

    fn section(&self, name: &str) -> Option<Reader<'a>> {
        self.sections.get(name).map(|&at| self.reader(at))
    }

    /// How many entries of a size an uncompressed section has.
    fn section_length(&self, name: &str, bytes: usize) -> usize {
        self.sizes.get(name).map_or(0, |size| size / bytes)
    }

    fn is_compressed(&self) -> bool {
        self.minor >= COMPRESSED_SECTIONS
    }

    /// `this.tokens[ index ] || ''`.
    fn token(&self, index: impl TryInto<usize>) -> Rc<str> {
        at_index(&self.tokens, index).cloned().unwrap_or_default()
    }

    /// `this.tokens[ this.strings[ index ] ] || ''`.
    fn string(&self, index: u32) -> Rc<str> {
        let token = at_index(&self.strings, index as usize);
        token.map_or_else(Rc::default, |&token| self.token(token as usize))
    }

    /// `_readTOC()`.
    fn read_table(&mut self) -> Result<(), Error> {
        const ENTRY_BYTES: usize = SECTION_NAME_BYTES + 16;
        let offset = self.view.u64_le(TABLE_OFFSET_AT)?;
        let mut reader = self.reader(usize::try_from(offset).unwrap_or(usize::MAX));
        for _ in 0..reader.count(ENTRY_BYTES)? {
            let name = reader.bytes(SECTION_NAME_BYTES)?;
            let name = name.split(|&b| b == 0).next().unwrap_or_default();
            let name = String::from_utf8_lossy(name).into_owned();
            let mut word = || {
                let word = reader.u64()?;
                Ok::<_, Error>(usize::try_from(word).unwrap_or(usize::MAX))
            };
            self.sections.insert(name.clone(), word()?);
            self.sizes.insert(name, word()?);
        }
        Ok(())
    }

    fn read_tokens(&mut self) -> Result<(), Error> {
        let Some(mut reader) = self.section("TOKENS") else {
            return Ok(());
        };
        let count = reader.u64()?;
        let data = if self.is_compressed() {
            let size = usize::try_from(reader.u64()?).unwrap_or(usize::MAX);
            decompress(reader.sized()?, size)?
        } else {
            reader.sized()?.to_vec()
        };
        let tokens = data.split(|&b| b == 0).map(String::from_utf8_lossy);
        let count = usize::try_from(count).unwrap_or(usize::MAX);
        self.tokens = tokens.take(count).map(Into::into).collect();
        Ok(())
    }

    fn read_strings(&mut self) -> Result<(), Error> {
        if let Some(mut reader) = self.section("STRINGS") {
            let count = reader.count(size_of::<u32>())?;
            self.strings = (0..count).map(|_| reader.u32()).collect::<Result<_, _>>()?;
        }
        Ok(())
    }

    fn read_fields(&mut self) -> Result<(), Error> {
        const REP_BYTES: usize = 8;
        let Some(mut reader) = self.section("FIELDS") else {
            return Ok(());
        };
        if !self.is_compressed() {
            for _ in 0..self.section_length("FIELDS", size_of::<u32>() + REP_BYTES) {
                let token = reader.i32()?;
                self.fields.push((token, ValueRep(reader.u64()?)));
            }
            return Ok(());
        }
        let count = usize::try_from(reader.u64()?).unwrap_or(usize::MAX);
        let tokens = reader.integers(count)?;
        let values = decompress(reader.sized()?, count.saturating_mul(REP_BYTES))?;
        let (values, _) = values.as_chunks::<REP_BYTES>();
        if values.len() < count {
            return Err(error("the file has fields without a value"));
        }
        let values = values
            .iter()
            .map(|&bytes| ValueRep(u64::from_le_bytes(bytes)));
        self.fields = tokens.into_iter().zip(values).collect();
        Ok(())
    }

    fn read_field_sets(&mut self) -> Result<(), Error> {
        let Some(mut reader) = self.section("FIELDSETS") else {
            return Ok(());
        };
        self.field_sets = if self.is_compressed() {
            let count = usize::try_from(reader.u64()?).unwrap_or(usize::MAX);
            reader.integers(count)?
        } else {
            let count = self.section_length("FIELDSETS", size_of::<i32>());
            (0..count).map(|_| reader.i32()).collect::<Result<_, _>>()?
        };
        Ok(())
    }

    fn read_paths(&mut self) -> Result<(), Error> {
        let Some(mut reader) = self.section("PATHS") else {
            return Ok(());
        };
        let count = usize::try_from(reader.u64()?).unwrap_or(usize::MAX);
        if !self.is_compressed() {
            return self.read_path_tree(&mut reader, "", 0, count);
        }
        // The same count again.
        reader.u64()?;
        let paths = reader.integers(count)?;
        let tokens = reader.integers(count)?;
        let jumps = reader.integers(count)?;
        self.build_paths(&paths, &tokens, &jumps)
    }

    fn add_path(
        &mut self,
        index: i32,
        parent: &str,
        token: impl TryInto<usize>,
        is_property: bool,
        most: usize,
    ) -> Result<String, Error> {
        let token = self.token(token);
        let path = match parent {
            "" => "/".to_string(),
            _ if is_property => format!("{parent}.{token}"),
            "/" => format!("/{token}"),
            _ => format!("{parent}/{token}"),
        };
        if self.paths.insert(index, path.clone()).is_some() || self.paths.len() > most {
            return Err(error("the file's paths are in a loop"));
        }
        Ok(path)
    }

    /// `_readPathsRecursive( parentPath, depth )`.
    fn read_path_tree(
        &mut self,
        reader: &mut Reader,
        parent: &str,
        depth: usize,
        most: usize,
    ) -> Result<(), Error> {
        if depth > MAX_PATH_DEPTH {
            return Ok(());
        }
        let index = reader.i32()?;
        let token = reader.u32()?;
        let bits = reader.u8()?;
        let (has_child, has_sibling) = (bits & 1 != 0, bits & 2 != 0);
        let path = self.add_path(index, parent, token as usize, bits & 4 != 0, most)?;
        let sibling = if has_child && has_sibling {
            Some(usize::try_from(reader.u64()?).unwrap_or(usize::MAX))
        } else {
            None
        };
        if has_child {
            self.read_path_tree(reader, &path, depth + 1, most)?;
        }
        if has_sibling {
            reader.at = sibling.unwrap_or(reader.at);
            self.read_path_tree(reader, parent, depth + 1, most)?;
        }
        Ok(())
    }

    /// `_buildPathsFromCompressed()`.
    fn build_paths(&mut self, paths: &[i32], tokens: &[i32], jumps: &[i32]) -> Result<(), Error> {
        /// The jump of a path with children and no sibling.
        const ONLY_CHILD: i32 = -1;
        let mut starts = vec![(0, String::new())];
        while let Some((mut i, mut parent)) = starts.pop() {
            while i < paths.len() {
                let (token, jump) = (tokens[i], jumps[i]);
                let token_index = token.unsigned_abs() as usize;
                let path = self.add_path(paths[i], &parent, token_index, token < 0, paths.len())?;
                if parent.is_empty() {
                    parent.clone_from(&path);
                }
                if jump > 0 || jump == ONLY_CHILD {
                    if jump > 0 {
                        starts.push((i + jump as usize, parent));
                    }
                    parent = path;
                } else if jump < 0 {
                    break;
                }
                i += 1;
            }
        }
        Ok(())
    }

    fn read_specs(&mut self) -> Result<Vec<RawSpec>, Error> {
        let missing = || error("the file has no specs");
        let mut reader = self.section("SPECS").ok_or_else(missing)?;
        if !self.is_compressed() {
            let bytes = if self.is_old { 16 } else { 12 };
            let specs = (0..self.section_length("SPECS", bytes)).map(|_| {
                let spec = RawSpec {
                    path: reader.i32()?,
                    field_set: reader.i32()?,
                    spec_type: reader.i32()?,
                };
                if self.is_old {
                    reader.u32()?;
                }
                Ok(spec)
            });
            return specs.collect();
        }
        let count = usize::try_from(reader.u64()?).unwrap_or(usize::MAX);
        let paths = reader.integers(count)?;
        let field_sets = reader.integers(count)?;
        let types = reader.integers(count)?;
        let specs = paths.into_iter().zip(field_sets).zip(types);
        let specs = specs.map(|((path, field_set), spec_type)| RawSpec {
            path,
            field_set,
            spec_type,
        });
        Ok(specs.collect())
    }

    /// `_getFieldsForSpec( spec )`.
    fn fields_of(&mut self, field_set: i32) -> Result<Fields, Error> {
        let mut fields = Fields::default();
        let start = usize::try_from(field_set).unwrap_or(usize::MAX);
        for i in (start..self.field_sets.len()).take(MAX_FIELDS) {
            let index = self.field_sets[i];
            if index == FIELD_SET_END {
                break;
            }
            let Some(&(token, rep)) = at_index(&self.fields, index) else {
                continue;
            };
            let index = index as usize;
            let value = match self.values.get(&index) {
                Some(value) => value.clone(),
                None => {
                    let value = self.value(rep)?;
                    self.values.insert(index, value.clone());
                    value
                }
            };
            fields.set(&*self.token(token), value);
        }
        Ok(fields)
    }

    /// `_readValue( valueRep )`.
    fn value(&self, rep: ValueRep) -> Result<Value, Error> {
        if rep.type_enum() == t::TIME_SAMPLES {
            return self.time_samples(rep.payload());
        }
        self.plain_value(rep)
    }

    fn plain_value(&self, rep: ValueRep) -> Result<Value, Error> {
        if rep.is_inlined() {
            return Ok(self.inlined(rep));
        }
        if rep.payload() == 0 && rep.is_array() {
            return Ok(Value::array(Vec::new()));
        }
        let mut reader = self.reader(rep.payload());
        if rep.payload() >= self.view.len() {
            return Err(error("a value is outside the file"));
        }
        if rep.is_array() {
            self.array(rep, &mut reader)
        } else {
            self.scalar(rep.type_enum(), &mut reader)
        }
    }

    /// `_readInlinedValue( valueRep )`: vectors and the diagonals of matrices
    /// are signed bytes.
    fn inlined(&self, rep: ValueRep) -> Value {
        let payload = rep.payload() as u32;
        let bytes = payload.to_le_bytes();
        let small = |i: usize| f64::from(bytes[i] as i8);
        let vector = |size| Value::array((0..size).map(small).collect());
        let diagonal = |size: usize| {
            let value = |i| {
                if i % (size + 1) == 0 {
                    small(i / (size + 1))
                } else {
                    0.0
                }
            };
            Value::array((0..size * size).map(value).collect())
        };
        match rep.type_enum() {
            t::BOOL => Value::Bool(payload != 0),
            t::UCHAR => Value::Number(f64::from(bytes[0])),
            t::FLOAT | t::DOUBLE => Value::Number(f64::from(f32::from_bits(payload))),
            t::TOKEN | t::ASSET_PATH => Value::Text(self.token(payload as usize)),
            t::STRING => Value::Text(self.string(payload)),
            t::VEC2H => {
                let half = |bits: u32| f64::from(from_half_float(bits as u16));
                Value::array(vec![half(payload), half(payload >> 16)])
            }
            t::VEC2F | t::VEC2I => vector(2),
            t::VEC3F | t::VEC3I => vector(3),
            t::VEC4F | t::VEC4I => vector(4),
            t::MATRIX2D => diagonal(2),
            t::MATRIX3D => diagonal(3),
            t::MATRIX4D => diagonal(4),
            _ => Value::Number(f64::from(payload)),
        }
    }

    /// `_readTimeSamples( valueRep )`.
    fn time_samples(&self, at: usize) -> Result<Value, Error> {
        let mut reader = self.reader(at);
        reader.at = reader.relative()?;
        let times = ValueRep(reader.u64()?);
        let is_double = matches!(times.type_enum(), t::DOUBLE | t::DOUBLE_VECTOR);
        let times = match self.plain_value(times)? {
            Value::Numbers(times) if is_double || !times.is_typed => times.values.to_vec(),
            time => vec![time.number()],
        };
        reader.at = reader.relative()?;
        let count = reader.count(size_of::<u64>())?;
        let values = (0..count).map(|_| self.plain_value(ValueRep(reader.u64()?)));
        let values = values.collect::<Result<_, _>>()?;
        Ok(Value::Samples(Rc::new(TimeSamples { times, values })))
    }

    fn list(
        &self,
        reader: &mut Reader,
        text: impl Fn(&Self, u32) -> Rc<str>,
    ) -> Result<Vec<Rc<str>>, Error> {
        let count = reader.count(size_of::<u32>())?;
        (0..count).map(|_| Ok(text(self, reader.u32()?))).collect()
    }

    fn path(&self, index: u32) -> Rc<str> {
        let path = self.paths.get(&(index as i32));
        path.map_or_else(Rc::default, |path| path.as_str().into())
    }

    /// `_readScalarValue( type )`.
    fn scalar(&self, type_enum: u8, reader: &mut Reader) -> Result<Value, Error> {
        let mut vector =
            |component: Component, size| component.read(reader, size).map(Value::array);
        Ok(match type_enum {
            t::BOOL => Value::Bool(reader.u8()? != 0),
            t::UCHAR => Value::Number(f64::from(reader.u8()?)),
            t::INT => Value::Number(f64::from(reader.i32()?)),
            t::UINT => Value::Number(f64::from(reader.u32()?)),
            t::INT64 => Value::Number(reader.u64()? as i64 as f64),
            t::UINT64 => Value::Number(reader.u64()? as f64),
            t::HALF => Value::Number(reader.half()?),
            t::FLOAT => Value::Number(f64::from(reader.f32()?)),
            t::DOUBLE => Value::Number(reader.f64()?),
            t::STRING | t::TOKEN | t::ASSET_PATH => Value::Text(self.token(reader.u32()? as usize)),
            t::VEC2F => vector(Component::F32, 2)?,
            t::VEC2D => vector(Component::F64, 2)?,
            t::VEC2I => vector(Component::I32, 2)?,
            t::VEC3F => vector(Component::F32, 3)?,
            t::VEC3D => vector(Component::F64, 3)?,
            t::VEC3I => vector(Component::I32, 3)?,
            t::VEC4F | t::QUATF => vector(Component::F32, 4)?,
            t::VEC4D | t::QUATD => vector(Component::F64, 4)?,
            t::MATRIX4D => vector(Component::F64, 16)?,
            t::TOKEN_VECTOR => {
                let tokens = self.list(reader, |parser, index| parser.token(index as usize))?;
                Value::texts(tokens)
            }
            t::PATH_VECTOR => Value::texts(self.list(reader, Self::path)?),
            t::DOUBLE_VECTOR => {
                let count = reader.count(Component::F64.bytes())?;
                Value::typed(Component::F64.read(reader, count)?)
            }
            t::PATH_LIST_OP => self.path_list(reader)?,
            t::VARIANT_SELECTION_MAP => {
                let mut map = JsObject::default();
                for _ in 0..reader.count(2 * size_of::<u32>())? {
                    let key = self.string(reader.u32()?);
                    let value = self.string(reader.u32()?);
                    if !key.is_empty() && !value.is_empty() {
                        map.set(&*key, value.to_string());
                    }
                }
                Value::Dictionary(Rc::new(map))
            }
            // Nothing here uses the others: metadata, and lists of what other
            // files add, which three cannot read either.
            _ => Value::Null,
        })
    }

    /// The first list of a `PathListOp` with something in it, in three's order.
    fn path_list(&self, reader: &mut Reader) -> Result<Value, Error> {
        // As the file has them.
        const EXPLICIT: u8 = 1 << 1;
        const ADDED: u8 = 1 << 2;
        const PREPENDED: u8 = 1 << 5;
        const APPENDED: u8 = 1 << 6;
        let flags = reader.u8()?;
        let mut lists = HashMap::new();
        for flag in [EXPLICIT, ADDED, PREPENDED, APPENDED] {
            if flags & flag != 0 {
                lists.insert(flag, self.list(reader, Self::path)?);
            }
        }
        let mut order = [PREPENDED, EXPLICIT, APPENDED, ADDED].into_iter();
        let list = order.find_map(|flag| lists.remove(&flag).filter(|list| !list.is_empty()));
        Ok(list.map_or(Value::Null, Value::texts))
    }

    /// `_readArrayValue( valueRep )`.
    fn array(&self, rep: ValueRep, reader: &mut Reader) -> Result<Value, Error> {
        let count = if self.minor < LONG_ARRAYS {
            u64::from(reader.u32()?)
        } else {
            reader.u64()?
        };
        if count == 0 {
            return Ok(Value::array(Vec::new()));
        }
        if rep.is_compressed() {
            let count = usize::try_from(count).unwrap_or(usize::MAX);
            return self.compressed_array(rep.type_enum(), count, reader);
        }
        let (component, size) = match rep.type_enum() {
            t::INT => (Component::I32, 1),
            t::UINT => (Component::U32, 1),
            t::HALF => (Component::Half, 1),
            t::FLOAT => (Component::F32, 1),
            t::DOUBLE => (Component::F64, 1),
            t::VEC2F => (Component::F32, 2),
            t::VEC3F => (Component::F32, 3),
            t::VEC3H => (Component::Half, 3),
            t::VEC4F | t::QUATF => (Component::F32, 4),
            t::QUATH => (Component::Half, 4),
            t::MATRIX4D => (Component::F64, 16),
            t::TOKEN => {
                let count = reader.fits(count, size_of::<u32>())?;
                let tokens = (0..count).map(|_| Ok(self.token(reader.u32()? as usize)));
                return Ok(Value::texts(tokens.collect::<Result<Vec<_>, Error>>()?));
            }
            other => {
                eprintln!("THREE.USDLoader: Unsupported array type {other}");
                return Ok(Value::array(Vec::new()));
            }
        };
        let count = reader.fits(count, component.bytes() * size)?;
        Ok(Value::typed(component.read(reader, count * size)?))
    }

    /// `_readCompressedArray( type, size )`.
    fn compressed_array(
        &self,
        type_enum: u8,
        count: usize,
        reader: &mut Reader,
    ) -> Result<Value, Error> {
        const AS_INTEGERS: u8 = b'i';
        const LOOKUP_TABLE: u8 = b't';
        let floats = |values: Vec<f64>| Ok(Value::typed(values));
        match type_enum {
            t::INT | t::UINT => {
                let values = reader.integers(count)?;
                floats(values.into_iter().map(f64::from).collect())
            }
            t::FLOAT => match reader.u8()? {
                AS_INTEGERS => {
                    let values = reader.integers(count)?.into_iter();
                    floats(values.map(|v| f64::from(v as f32)).collect())
                }
                LOOKUP_TABLE => {
                    let length = u64::from(reader.u32()?);
                    let length = reader.fits(length, Component::F32.bytes())?;
                    let table = Component::F32.read(reader, length)?;
                    let values = reader.integers(count)?.into_iter();
                    let value = |index| at_index(&table, index).copied().unwrap_or(f64::NAN);
                    floats(values.map(value).collect())
                }
                code => Err(error(format!("unknown float compression {code}"))),
            },
            other => {
                eprintln!("THREE.USDLoader: Unsupported compressed array type {other}");
                Ok(Value::array(Vec::new()))
            }
        }
    }
}
