//! `USDAParser`: layers written as text, read line by line as three does.

use std::rc::Rc;

use super::value::{Fields, Spec, SpecType, Specs, TimeSamples, Value};
use super::{error, MAX_NESTING};
use crate::error::Error;
use crate::loaders::obj_loader::{is_js_whitespace, parse_float};
use crate::loaders::ordered_map::OrderedMap;

const HEADER: &str = "#usda 1.0";
/// The value of an attribute that has none.
const BLOCKED: &str = "None";
const TRIPLE_QUOTES: [&str; 2] = ["'''", "\"\"\""];

/// What a key of a block is set to.
enum Entry {
    Text(String),
    Block(usize),
}

/// `{ … }` or `( … )`.
#[derive(Default)]
struct Block {
    entries: OrderedMap<Entry>,
    /// `VALUE_METADATA`: the block after a value, by the value's key.
    metadata: OrderedMap<usize>,
}

/// `parseText( text )`'s result, whose first block is the root.
struct Document {
    blocks: Vec<Block>,
}

/// `text.trim()`.
fn trim(text: &str) -> &str {
    text.trim_matches(is_js_whitespace)
}

/// The first `wanted` character that is in no string.
fn find_unquoted(line: &str, wanted: char) -> Option<usize> {
    let mut quote = None;
    let mut is_escaped = false;
    for (i, c) in line.char_indices() {
        if is_escaped {
            is_escaped = false;
        } else if c == '\\' {
            is_escaped = true;
        } else if quote.is_none() && (c == '"' || c == '\'') {
            quote = Some(c);
        } else if quote == Some(c) {
            quote = None;
        } else if quote.is_none() && c == wanted {
            return Some(i);
        }
    }
    None
}

/// `_findStringEnd( text, start, quote )`, of a `text` that starts with the
/// string: after its closing quote, or where its line ends.
fn string_end(text: &str) -> usize {
    if let Some(quote) = TRIPLE_QUOTES.iter().find(|quote| text.starts_with(**quote)) {
        let end = text[quote.len()..].find(quote);
        return end.map_or(text.len(), |end| end + 2 * quote.len());
    }
    let mut chars = text.char_indices();
    let quote = chars.next().map(|(_, quote)| quote);
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '\n' => return i,
            c if Some(c) == quote => return i + c.len_utf8(),
            _ => {}
        }
    }
    text.len()
}

/// `_stripBlockComments( text )`, but not in strings.
fn strip_block_comments(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['/', '"', '\'']) {
        let (before, token) = rest.split_at(at);
        result.push_str(before);
        if let Some(comment) = token.strip_prefix("/*") {
            rest = comment.split_once("*/").map_or("", |(_, rest)| rest);
            continue;
        }
        let end = if token.starts_with('/') {
            1
        } else {
            string_end(token)
        };
        result.push_str(&token[..end]);
        rest = &token[end..];
    }
    result + rest
}

/// `_collapseTripleQuotedStrings( text )`: onto one line each.
fn collapse_triple_quoted_strings(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        let starts = TRIPLE_QUOTES
            .iter()
            .filter_map(|q| Some((rest.find(q)?, *q)));
        let Some((start, quote)) = starts.min() else {
            return result + rest;
        };
        let content = start + quote.len();
        result.push_str(&rest[..content]);
        let end = rest[content..].find(quote).map(|end| content + end);
        for c in rest[content..end.unwrap_or(rest.len())].chars() {
            match c {
                '\n' => result.push_str("\\n"),
                '\r' => {}
                c => result.push(c),
            }
        }
        let Some(end) = end else {
            return result;
        };
        result.push_str(quote);
        rest = &rest[end + quote.len()..];
    }
}

/// `_stripInlineComment( line )`.
fn strip_inline_comment(line: &str) -> &str {
    if trim(line).starts_with("#usda") {
        return line;
    }
    find_unquoted(line, '#').map_or(line, |at| &line[..at])
}

/// `_preprocess( text )`: the lines without comments, arrays on one line each.
fn preprocess(text: &str) -> Vec<String> {
    let text = collapse_triple_quoted_strings(&strip_block_comments(text));
    let mut lines = Vec::new();
    let mut array: Option<String> = None;
    let (mut brackets, mut parentheses) = (0_i64, 0_i64);
    for line in text.split('\n') {
        let line = trim(strip_inline_comment(line));
        if let Some(mut whole) = array.take() {
            whole.push(' ');
            whole.push_str(line);
            for c in line.chars() {
                match c {
                    '[' => brackets += 1,
                    ']' => brackets -= 1,
                    '(' if brackets > 0 => parentheses += 1,
                    ')' if brackets > 0 => parentheses -= 1,
                    _ => {}
                }
            }
            if brackets == 0 && parentheses == 0 {
                lines.push(whole);
            } else {
                array = Some(whole);
            }
            continue;
        }
        if let Some(equals) = find_unquoted(line, '=') {
            let count = |c| line[equals + 1..].matches(c).count() as i64;
            brackets = count('[') - count(']');
            if brackets > 0 {
                parentheses = 0;
                array = Some(line.to_string());
                continue;
            }
        }
        lines.push(line.to_string());
    }
    lines
}

impl Document {
    /// `parseText( text )`.
    fn parse(text: &str) -> Result<Self, Error> {
        const ROOT: usize = 0;
        let malformed = || error("a line of the file is in no block");
        let mut document = Self {
            blocks: vec![Block::default()],
        };
        // What the next block without a name of its own is called.
        let mut name = "null".to_string();
        // `None` for a value, which holds no others.
        let mut target = Some(ROOT);
        let mut stack = vec![Some(ROOT)];
        for line in preprocess(text) {
            let line = line.as_str();
            if line.contains('=') {
                let Some(equals) = find_unquoted(line, '=') else {
                    name = trim(line).to_string();
                    continue;
                };
                let (key, value) = (trim(&line[..equals]), trim(&line[equals + 1..]));
                let block = target.ok_or_else(malformed)?;
                if value.ends_with('{') {
                    let group = document.add();
                    document.set(block, key, Entry::Block(group));
                    stack.push(Some(group));
                    target = Some(group);
                } else if let Some(value) = value.strip_suffix('(') {
                    document.set(block, key, Entry::Text(trim(value).to_string()));
                    let metadata = document.add();
                    document.blocks[block].metadata.set(key, metadata);
                    stack.push(Some(metadata));
                    target = Some(metadata);
                } else {
                    document.set(block, key, Entry::Text(value.to_string()));
                }
            } else if let Some((key, value)) = line.split_once(':') {
                let key = trim(key);
                // A frame of time samples.
                let is_frame = |c: char| c.is_ascii_digit() || c == '.';
                let digits = key.strip_prefix('-').unwrap_or(key);
                if !digits.is_empty() && digits.chars().all(is_frame) {
                    let block = target.ok_or_else(malformed)?;
                    document.set(block, key, Entry::Text(trim(value).to_string()));
                }
            } else if let Some(line) = line.strip_suffix('{') {
                if !trim(line).is_empty() {
                    name = trim(line).to_string();
                }
                let block = target.ok_or_else(malformed)?;
                target = match document.blocks[block].entries.get(&name) {
                    Some(Entry::Block(group)) => Some(*group),
                    Some(Entry::Text(text)) if !text.is_empty() => None,
                    _ => {
                        let group = document.add();
                        document.set(block, &name, Entry::Block(group));
                        Some(group)
                    }
                };
                stack.push(target);
            } else if line.ends_with('}') {
                stack.pop();
                if let Some(&last) = stack.last() {
                    target = last;
                }
            } else if line.ends_with('(') {
                let before = trim(line.split('(').next().unwrap_or(""));
                if !before.is_empty() {
                    name = before.to_string();
                }
                let block = target.ok_or_else(malformed)?;
                let metadata = document.add();
                document.set(block, &name, Entry::Block(metadata));
                stack.push(Some(metadata));
                target = Some(metadata);
            } else if line.ends_with(')') {
                stack.pop();
                target = stack.last().copied().flatten();
            } else if !line.is_empty() {
                name = line.to_string();
            }
        }
        Ok(document)
    }

    fn add(&mut self) -> usize {
        self.blocks.push(Block::default());
        self.blocks.len() - 1
    }

    fn set(&mut self, block: usize, key: &str, entry: Entry) {
        self.blocks[block].entries.set(key, entry);
    }

    /// The string a key is set to; an error for a block, which has no
    /// `replace()`.
    fn text(&self, block: usize, key: &str) -> Result<Option<&str>, Error> {
        match self.blocks[block].entries.get(key) {
            Some(Entry::Text(text)) => Ok(Some(text)),
            Some(Entry::Block(_)) => Err(error(format!("{key} is not a value"))),
            None => Ok(None),
        }
    }

    /// The root layer's metadata.
    fn header(&self) -> Result<Fields, Error> {
        let mut fields = Fields::default();
        let Some(Entry::Block(header)) = self.blocks[0].entries.get(HEADER) else {
            return Ok(fields);
        };
        let up_axis = self.text(*header, "upAxis")?;
        if let Some(axis) = up_axis.filter(|axis| !axis.is_empty()) {
            fields.set("upAxis", Value::Text(axis.replace('"', "").into()));
        }
        for name in ["metersPerUnit", "framesPerSecond", "timeCodesPerSecond"] {
            if let Some(value) = self.text(*header, name)? {
                fields.set(name, Value::Number(parse_float(value)));
            }
        }
        Ok(fields)
    }

    /// `walkTree( data, parentPath )`.
    fn walk(
        &self,
        block: usize,
        parent: &str,
        depth: usize,
        specs: &mut Specs,
    ) -> Result<(), Error> {
        if depth > MAX_NESTING {
            return Err(error("the prims are nested too deeply"));
        }
        for (key, entry) in self.blocks[block].entries.iter() {
            let Some((type_name, name)) = definition(key) else {
                continue;
            };
            let path = format!("{parent}/{name}");
            let mut fields = Fields::default();
            fields.set("typeName", Value::Text(type_name.into()));
            if let Entry::Block(prim) = entry {
                self.prim(*prim, &path, &mut fields, specs)?;
            }
            specs.set(&*path, Spec::new(SpecType::Prim, fields));
            if let Entry::Block(prim) = entry {
                self.walk(*prim, &path, depth + 1, specs)?;
            }
        }
        Ok(())
    }

    /// `_extractPrimData()`.
    fn prim(
        &self,
        block: usize,
        path: &str,
        fields: &mut Fields,
        specs: &mut Specs,
    ) -> Result<(), Error> {
        for (key, entry) in self.blocks[block].entries.iter() {
            let text = || self.text(block, key).map(Option::unwrap_or_default);
            if key.starts_with("def ") {
                continue;
            }
            if key == "prepend references" {
                if let Entry::Text(reference) = entry {
                    fields.set("references", Value::texts([reference]));
                }
            } else if key == "payload" {
                if let Entry::Text(payload) = entry {
                    fields.set("payload", Value::Text(payload.as_str().into()));
                }
            } else if key == "variants" {
                let Entry::Block(variants) = entry else {
                    continue;
                };
                let mut selection = OrderedMap::default();
                for (key, _) in self.blocks[*variants].entries.iter() {
                    let set =
                        split_word(key).filter(|(word, set)| *word == "string" && is_word(set));
                    if let Some((_, set)) = set {
                        let variant = self.text(*variants, key)?.unwrap_or_default();
                        selection.set(set, variant.replace('"', ""));
                    }
                }
                fields.set("variantSelection", Value::Dictionary(Rc::new(selection)));
            } else if let Some(name) = key.strip_prefix("rel ") {
                let mut fields = Fields::default();
                let target = text()?.replace(['<', '>'], "");
                fields.set("targetPaths", Value::texts([target]));
                if let Some(&metadata) = self.blocks[block].metadata.get(key) {
                    let strength = self.blocks[metadata].entries.get("bindMaterialAs");
                    if let Some(Entry::Text(strength)) = strength {
                        let strength = parse_string(trim(strength));
                        fields.set("bindMaterialAs", Value::Text(strength.into()));
                    }
                }
                let spec = Spec::new(SpecType::Relationship, fields);
                specs.set(format!("{path}.{name}"), spec);
            } else if key.contains("xformOpOrder") {
                let order = text()?.replace(['[', ']'], "");
                let order = order.split(',').map(|op| trim(op).replace('"', ""));
                fields.set("xformOpOrder", Value::texts(order));
            } else if let Some((value_type, name)) = attribute(key) {
                self.attribute(value_type, &format!("{path}.{name}"), entry, specs);
            }
        }
        Ok(())
    }

    /// An attribute, whose name ends `path`.
    fn attribute(&self, value_type: &str, path: &str, entry: &Entry, specs: &mut Specs) {
        let type_name = || Value::Text(value_type.into());
        let value = |entry: &Entry| match entry {
            Entry::Text(raw) if raw != BLOCKED => Some(parse_value(value_type, raw)),
            _ => None,
        };
        if let Some(path) = path.strip_suffix(".connect") {
            let Entry::Text(target) = entry else {
                return;
            };
            let target = trim(target);
            let target = target.strip_prefix('<').unwrap_or(target);
            let target = target.strip_suffix('>').unwrap_or(target);
            let spec = define(specs, path);
            spec.fields.set("connectionPaths", Value::texts([target]));
            if spec.fields.get("typeName").is_none() {
                spec.fields.set("typeName", type_name());
            }
            return;
        }
        if let (Some(path), Entry::Block(frames)) = (path.strip_suffix(".timeSamples"), entry) {
            let frames = self.blocks[*frames].entries.for_in();
            let samples = frames.filter_map(|(key, entry)| {
                let time = parse_float(key);
                (!time.is_nan()).then(|| (time, value(entry).unwrap_or(Value::Null)))
            });
            let mut samples: Vec<_> = samples.collect();
            samples.sort_by(|(a, _), (b, _)| a.total_cmp(b));
            let (times, values) = samples.into_iter().unzip();
            let mut fields = Fields::default();
            let samples = Value::Samples(Rc::new(TimeSamples { times, values }));
            fields.set("timeSamples", samples);
            fields.set("typeName", type_name());
            specs.set(path, Spec::new(SpecType::Attribute, fields));
            return;
        }
        if matches!(entry, Entry::Text(_)) {
            let fields = &mut define(specs, path).fields;
            if let Some(value) = value(entry) {
                fields.set("default", value);
            }
            fields.set("typeName", type_name());
        }
    }
}

/// The spec of an attribute, which may be new.
fn define<'a>(specs: &'a mut Specs, path: &str) -> &'a mut Spec {
    if specs.get(path).is_none() {
        specs.set(path, Spec::new(SpecType::Attribute, Fields::default()));
    }
    specs.get_mut(path).expect("just set")
}

fn is_word(text: &str) -> bool {
    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    !text.is_empty() && text.chars().all(is_word)
}

/// A word and what is after the whitespace it ends at.
fn split_word(text: &str) -> Option<(&str, &str)> {
    let (word, rest) = text.split_at(text.find(is_js_whitespace)?);
    Some((word, rest.trim_start_matches(is_js_whitespace)))
}

/// `DEF_MATCH_REGEX`: the type and name of a prim.
fn definition(key: &str) -> Option<(&str, &str)> {
    let name = |text| {
        let name = str::strip_prefix(text, '"').unwrap_or(text);
        let name = name.strip_suffix('"').unwrap_or(name);
        (!name.is_empty() && !name.contains('"')).then_some(name)
    };
    let rest = split_word(key).filter(|(word, _)| *word == "def")?.1;
    let typed = split_word(rest).filter(|(word, _)| is_word(word));
    let typed = typed.and_then(|(word, rest)| Some((word, name(rest)?)));
    typed.or_else(|| Some(("", name(rest)?)))
}

/// `ATTR_MATCH_REGEX`: the type and name of an attribute.
fn attribute(key: &str) -> Option<(&str, &str)> {
    let typed = |key| {
        let (value_type, name) = split_word(key)?;
        let is_type = is_word(value_type.strip_suffix("[]").unwrap_or(value_type));
        (is_type && !name.is_empty()).then_some((value_type, name))
    };
    let uniform = split_word(key).filter(|(word, _)| *word == "uniform");
    let uniform = uniform.and_then(|(_, rest)| typed(rest));
    uniform.or_else(|| typed(key))
}

/// `text.split( ',' ).map( parseFloat )`, less its parentheses.
fn vector(text: &str) -> Vec<f64> {
    let text = text.replace(['(', ')'], "");
    text.split(',').map(parse_float).collect()
}

/// `_parseAttributeValue( valueType, rawValue )`.
fn parse_value(value_type: &str, raw: &str) -> Value {
    let text = trim(raw);
    if value_type.ends_with("[]") {
        let mut items = parse_json(text).unwrap_or_else(|| {
            let text = text.replace(['[', ']'], "");
            let items = text.split(',').map(|item| {
                let item = trim(item);
                let number = parse_float(item);
                if number.is_nan() {
                    Value::Text(item.replace('"', "").into())
                } else {
                    Value::Number(number)
                }
            });
            array(items.collect())
        });
        if value_type.starts_with("quat") {
            items = real_last(&items);
        }
        return items;
    }
    if value_type.contains(['2', '3', '4']) || value_type.contains("matrix") {
        return Value::array(vector(text));
    }
    if value_type.starts_with("quat") {
        let [w, x, y, z] = std::array::from_fn(|i| super::value::at(&vector(text), i as f64));
        return Value::array(vec![x, y, z, w]);
    }
    match value_type {
        "float" | "double" | "int" => Value::Number(parse_float(text)),
        "asset" => Value::Text(text.replace(['@', '"'], "").into()),
        _ => Value::Text(parse_string(text).into()),
    }
}

/// The numbers together, if that is what they all are.
fn array(items: Vec<Value>) -> Value {
    let number = |item: &Value| match item {
        Value::Number(number) => Some(*number),
        _ => None,
    };
    let numbers: Option<Vec<f64>> = items.iter().map(number).collect();
    numbers.map_or_else(|| Value::List(items.into()), Value::array)
}

/// The quaternions from (w, x, y, z) to (x, y, z, w).
fn real_last(items: &Value) -> Value {
    let Some(numbers) = items.numbers() else {
        return items.clone();
    };
    let mut numbers = numbers.to_vec();
    numbers.resize(numbers.len().next_multiple_of(4), f64::NAN);
    for quaternion in numbers.as_chunks_mut::<4>().0 {
        quaternion.rotate_left(1);
    }
    Value::array(numbers)
}

/// `JSON.parse()` of an array whose parentheses are brackets too, less its
/// outer level if there is another; `None` where it throws.
fn parse_json(text: &str) -> Option<Value> {
    let mut parser = Json {
        rest: text.strip_suffix(',').unwrap_or(text),
    };
    parser.skip_whitespace();
    let is_array = parser.rest.starts_with(['[', '(']);
    let parsed = parser.value(0)?;
    parser.skip_whitespace();
    if !parser.rest.is_empty() {
        return None;
    }
    let is_nested = match &parsed {
        Value::List(items) => matches!(items.first(), Some(Value::List(_) | Value::Numbers(_))),
        _ => false,
    };
    if !is_array || !is_nested {
        return Some(parsed);
    }
    let Value::List(items) = parsed else {
        return None;
    };
    // `parsed.flat()`
    let mut flat = Vec::with_capacity(items.len());
    for item in items.iter() {
        match item {
            Value::List(list) => flat.extend_from_slice(list),
            Value::Numbers(list) => flat.extend(list.values.iter().map(|&v| Value::Number(v))),
            other => flat.push(other.clone()),
        }
    }
    Some(array(flat))
}

struct Json<'a> {
    rest: &'a str,
}

impl Json<'_> {
    fn skip_whitespace(&mut self) {
        self.rest = self.rest.trim_start_matches([' ', '\t', '\n', '\r']);
    }

    fn eat(&mut self, token: &str) -> bool {
        let rest = self.rest.strip_prefix(token);
        self.rest = rest.unwrap_or(self.rest);
        rest.is_some()
    }

    /// Objects, which no value here holds, are left to the caller's fallback.
    fn value(&mut self, depth: usize) -> Option<Value> {
        self.skip_whitespace();
        match self.rest.chars().next()? {
            '[' | '(' if depth < MAX_NESTING => {
                self.rest = &self.rest[1..];
                let mut items = Vec::new();
                self.skip_whitespace();
                while !(items.is_empty() && self.rest.starts_with([']', ')'])) {
                    items.push(self.value(depth + 1)?);
                    self.skip_whitespace();
                    if !self.eat(",") {
                        break;
                    }
                }
                (self.eat("]") || self.eat(")")).then(|| array(items))
            }
            '"' => self.string(),
            '-' | '0'..='9' => self.number(),
            _ if self.eat("true") => Some(Value::Bool(true)),
            _ if self.eat("false") => Some(Value::Bool(false)),
            _ if self.eat("null") => Some(Value::Null),
            _ => None,
        }
    }

    fn string(&mut self) -> Option<Value> {
        let mut is_escaped = false;
        let end = self.rest.char_indices().skip(1).find(|&(_, c)| {
            let ends = c == '"' && !is_escaped;
            is_escaped = c == '\\' && !is_escaped;
            ends
        });
        let (text, rest) = self.rest.split_at(end?.0 + 1);
        self.rest = rest;
        // Its parentheses are brackets by now in three.
        let text = text.replace('(', "[").replace(')', "]");
        let text: String = serde_json::from_str(&text).ok()?;
        Some(Value::Text(text.into()))
    }

    fn number(&mut self) -> Option<Value> {
        let is_part = |c: char| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | 'e' | 'E');
        let end = self.rest.find(|c| !is_part(c)).unwrap_or(self.rest.len());
        let (text, rest) = self.rest.split_at(end);
        self.rest = rest;
        // What JSON has no way to write, and Rust reads.
        let digits = text.strip_prefix('-').unwrap_or(text);
        let is_padded =
            digits.starts_with('0') && digits[1..].starts_with(|c: char| c.is_ascii_digit());
        let mut parts = digits.split(['e', 'E']);
        let mut decimal = parts.next()?.split('.');
        if is_padded || decimal.any(str::is_empty) {
            return None;
        }
        text.parse().ok().map(Value::Number)
    }
}

/// `_parseString( str )`.
fn parse_string(text: &str) -> String {
    let is_quoted = |quote| text.starts_with(quote) && text.ends_with(quote);
    let text = if is_quoted('"') || is_quoted('\'') {
        // A lone quote is both of them.
        text.get(1..text.len() - 1).unwrap_or("")
    } else {
        text
    };
    let mut result = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        let next = if c == '\\' { chars.next() } else { None };
        result.push(match next {
            Some('n') => '\n',
            Some('t') => '\t',
            Some('r') => '\r',
            Some(other) => other,
            None => c,
        });
    }
    result
}

/// `_inferElementSize( attrSpec, numVertices )`.
fn infer_element_size(specs: &mut Specs, path: &str, vertices: f64) {
    let Some(spec) = specs.get_mut(path) else {
        return;
    };
    let fields = &mut spec.fields;
    let values = fields.get("default").and_then(Value::numbers);
    let length = values.map_or(0.0, |values| values.len() as f64);
    if fields.get("elementSize").is_none() && length > 0.0 && length % vertices == 0.0 {
        fields.set("elementSize", Value::Number(length / vertices));
    }
}

/// `parseData( text )`.
pub(super) fn parse(text: &str) -> Result<Specs, Error> {
    let document = Document::parse(text)?;
    let mut specs = Specs::default();
    specs.set("/", Spec::new(SpecType::Prim, document.header()?));
    document.walk(0, "", 0, &mut specs)?;

    // `_inferSkelElementSize( specsByPath )`
    let meshes = specs.iter().filter_map(|(path, spec)| {
        let is_mesh = spec.spec_type == SpecType::Prim && spec.type_name() == "Mesh";
        let points = specs.get(&format!("{path}.points")).filter(|_| is_mesh)?;
        let points = points.fields.get("default")?.numbers()?;
        (!points.is_empty()).then(|| (path.to_string(), points.len() as f64 / 3.0))
    });
    for (path, vertices) in meshes.collect::<Vec<_>>() {
        for name in ["jointIndices", "jointWeights"] {
            infer_element_size(
                &mut specs,
                &format!("{path}.primvars:skel:{name}"),
                vertices,
            );
        }
    }
    Ok(specs)
}
