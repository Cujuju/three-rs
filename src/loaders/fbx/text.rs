//! `TextParser`: the ASCII format, read line by line.

use super::tree::{error, trim, Connection, Id, Node, Property, Value};
use super::unsupported;
use crate::error::Error;
use crate::loaders::obj_loader::{is_js_whitespace, parse_float, parse_int};

/// `isFbxFormatASCII( text )`, which looks at ever longer steps for the
/// characters of a binary file's start.
pub(super) fn is_text(text: &str) -> bool {
    const BINARY: &str = "Kaydara\\FBX\\Binary\\\\";
    let mut units = text.encode_utf16();
    // Offsets 0, 1, 3, 6, 10, …: each `read()` cuts one character more.
    let mut expected = BINARY.encode_utf16().enumerate();
    expected.all(|(i, unit)| units.nth(i.saturating_sub(1)) != Some(unit))
}

/// `getFbxVersion( text )`, for the text format.
pub(super) fn version(text: &str) -> Result<f64, Error> {
    const LABEL: &str = "FBXVersion: ";
    let mut versions = text.match_indices(LABEL);
    versions
        .find_map(|(i, _)| {
            let digits = &text[i + LABEL.len()..];
            let version = digits.starts_with(|c: char| c.is_ascii_digit());
            version.then(|| parse_int(digits))
        })
        .ok_or_else(|| unsupported("Cannot find the version number for the file given."))
}

/// `value.split( ',' ).map( parseFloat )`.
fn parse_number_array(value: &str) -> Vec<f64> {
    value.split(',').map(parse_float).collect()
}

/// `s.replace( /^"/, '' ).replace( /"$/, '' )`.
fn unquote(s: &str) -> &str {
    let s = s.strip_prefix('"').unwrap_or(s);
    s.strip_suffix('"').unwrap_or(s)
}

/// An open node, and where it goes once closed.
struct Open {
    name: String,
    /// `attrs.id`: a number, a string, or empty.
    id: Attribute,
    node: Node,
    /// `node.a` while its lines are still being joined.
    joined: Option<String>,
}

enum Attribute {
    Number(f64),
    Text(String),
}

impl Attribute {
    fn key(&self) -> String {
        match self {
            Self::Number(id) => Id::new(*id).key(),
            Self::Text(text) => text.clone(),
        }
    }
}

/// `^\t{indent}(\w+):` and what follows it.
fn labelled(line: &str, indent: usize) -> Option<(&str, &str)> {
    let tabs = line.bytes().take_while(|&b| b == b'\t').count();
    if tabs != indent {
        return None;
    }
    let line = &line[tabs..];
    let word = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_';
    let end = line.bytes().take_while(word).count();
    let rest = line[end..].strip_prefix(':')?;
    (end > 0).then(|| (&line[..end], rest))
}

#[derive(Default)]
struct Parser {
    tree: Node,
    open: Vec<Open>,
}

impl Parser {
    fn current(&mut self) -> Result<&mut Open, Error> {
        self.open
            .last_mut()
            .ok_or_else(|| error("A property is outside of any node"))
    }

    /// `parseNodeBegin( line, property )`, short of attaching the node.
    fn begin(&mut self, name: &str, attributes: &str) {
        let attributes: Vec<_> = attributes.split(',').map(|a| unquote(trim(a))).collect();
        let id = parse_int(attributes[0]);
        let id = if id.is_nan() {
            Attribute::Text(attributes[0].to_string())
        } else {
            Attribute::Number(id)
        };
        let mut node = Node::default();
        if let Attribute::Number(id) = id {
            node.id = Some(id);
        }
        if let Some(name) = attributes.get(1) {
            // `.replace( /^(\w+)::/, '' )`
            let class = |class: &str| {
                !class.is_empty()
                    && class
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            };
            let bare = match name.split_once("::") {
                Some((prefix, rest)) if class(prefix) => rest,
                _ => name,
            };
            node.attr_name = Some(bare.to_string()).filter(|name| !name.is_empty());
        }
        let kind = attributes.get(2).map(|kind| kind.to_string());
        node.attr_type = kind.filter(|kind| !kind.is_empty());
        self.open.push(Open {
            name: name.to_string(),
            id,
            node,
            joined: None,
        });
    }

    /// `popStack()`, and the attaching half of `parseNodeBegin()`.
    fn end(&mut self) -> Result<(), Error> {
        let Some(Open { name, id, node, .. }) = self.open.pop() else {
            return Ok(());
        };
        let Some(parent) = self.open.last_mut() else {
            self.tree.set_node(name, node);
            return Ok(());
        };
        let parent = &mut parent.node;
        let has_id = !matches!(&id, Attribute::Text(text) if text.is_empty());
        if !parent.has(&name) {
            if let Attribute::Number(_) = id {
                let mut by_id = Node::default();
                by_id.set_node(id.key(), node);
                parent.set_node(name, by_id);
            } else if name == "PoseNode" {
                parent.set(name, Value::Nodes(vec![node]));
            } else if name != "Properties70" {
                parent.set_node(name, node);
            }
            return Ok(());
        }
        match parent.get_mut(&name) {
            Some(Value::Nodes(nodes)) => nodes.push(node),
            Some(Value::Node(siblings)) => {
                if siblings.id.is_some() {
                    **siblings = Node::default();
                }
                if has_id {
                    siblings.set_node(id.key(), node);
                }
            }
            _ if !has_id => {}
            _ => return Err(error(format!("{name} is both a property and a node"))),
        }
        Ok(())
    }

    /// `parseNodeProperty( line, property, contentLine )`.
    fn property(&mut self, name: &str, value: &str, next_line: Option<&str>) -> Result<(), Error> {
        let mut value = trim(unquote(value)).to_string();
        // Embedded images are on the line after `Content: ,`.
        if name == "Content" && value == "," {
            let line = next_line.ok_or_else(|| error("Content is cut short"))?;
            let line = line.replace('"', "");
            value = trim(line.strip_suffix(',').unwrap_or(&line)).to_string();
        }
        if self.current()?.name == "Properties70" {
            return self.special_property(&value);
        }
        let current = self.current()?;
        match name {
            "C" => {
                let mut parts = value.split(',').skip(1);
                let mut id = || Id::new(parts.next().map_or(f64::NAN, parse_int));
                let (from, to) = (id(), id());
                let relationship = parts.next().map(|part| {
                    let part = trim(part);
                    part.strip_prefix('"').unwrap_or(part).to_string()
                });
                let connections = current.node.connections.get_or_insert_default();
                connections.push(Connection {
                    from,
                    to,
                    relationship,
                });
            }
            "a" if value.ends_with(',') => current.joined = Some(value),
            "a" => current.node.a = Some(parse_number_array(&value)),
            _ => current.node.set(name, Value::Text(value)),
        }
        Ok(())
    }

    /// `parseNodePropertyContinued( line )`.
    fn continued(&mut self, line: &str) -> Result<(), Error> {
        let current = self.current()?;
        let joined = current.joined.get_or_insert_default();
        joined.push_str(line);
        if !line.ends_with(',') {
            current.node.a = Some(parse_number_array(joined));
            current.joined = None;
        }
        Ok(())
    }

    /// `parseNodeSpecialProperty( line, propName, propValue )`: an entry of
    /// `Properties70`, which goes to the node around that.
    fn special_property(&mut self, value: &str) -> Result<(), Error> {
        let mut parts = value.split("\",").map(|part| {
            let part = trim(part);
            let part = part.strip_prefix('"').unwrap_or(part);
            part.replacen(is_js_whitespace, "_", 1)
        });
        let name = parts.next().unwrap_or_default();
        let kind = parts.next().unwrap_or_default();
        let value = parts.nth(2);
        let value = match &*kind {
            "int" | "enum" | "bool" | "ULongLong" | "double" | "Number" | "FieldOfView" => {
                let number = value.as_deref().map_or(f64::NAN, parse_float);
                Some(Value::Number(number))
            }
            "Color" | "ColorRGB" | "Vector3D" | "Lcl_Translation" | "Lcl_Rotation"
            | "Lcl_Scaling" => {
                let value = value.ok_or_else(|| error(format!("{name} has no value")))?;
                Some(Value::Numbers(parse_number_array(&value)))
            }
            _ => value.map(Value::Text),
        };
        let depth = self.open.len();
        let parent = depth.checked_sub(2).map(|i| &mut self.open[i].node);
        let parent = parent.ok_or_else(|| error("Properties70 is outside of any node"))?;
        parent.set(name, Value::Property(Box::new(Property { kind, value })));
        Ok(())
    }
}

/// `new TextParser().parse( text )`.
pub(super) fn parse(text: &str) -> Result<Node, Error> {
    let mut parser = Parser::default();
    let mut lines = text
        .split(['\r', '\n'])
        .filter(|l| !l.is_empty())
        .peekable();
    while let Some(line) = lines.next() {
        let start = trim(line);
        if start.is_empty() || start.starts_with(';') {
            continue;
        }
        let indent = parser.open.len();
        let labelled = labelled(line, indent);
        if let Some((name, rest)) = labelled {
            if let Some(end) = rest.rfind('{') {
                parser.begin(name, &rest[..end]);
                continue;
            }
            if rest.starts_with(is_js_whitespace) {
                let mut value = rest.chars();
                value.next();
                parser.property(name, value.as_str(), lines.peek().copied())?;
                continue;
            }
        }
        let closes = |indent: usize| {
            let tabs = line.bytes().take_while(|&b| b == b'\t').count();
            tabs == indent && line[tabs..].starts_with('}')
        };
        if indent > 0 && closes(indent - 1) {
            parser.end()?;
        } else if !line.starts_with(|c: char| is_js_whitespace(c) || c == '}') {
            parser.continued(line)?;
        }
    }
    // What the file leaves open is in the tree all the same.
    while !parser.open.is_empty() {
        parser.end()?;
    }
    Ok(parser.tree)
}
