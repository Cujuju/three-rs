//! `FBXTree`: the nodes of a file, as either parser leaves them. three uses
//! plain objects; here a [`Node`] has the fixed fields its loader reads and an
//! ordered map for the rest.

use std::collections::HashMap;

use super::LOADER;
use crate::error::Error;
use crate::loaders::obj_loader::{is_js_whitespace, parse_float, parse_int};
use crate::loaders::ordered_map::OrderedMap;

pub(super) fn error(reason: impl Into<String>) -> Error {
    Error::parse(LOADER, reason)
}

/// `text.trim()`.
pub(super) fn trim(text: &str) -> &str {
    text.trim_matches(is_js_whitespace)
}

/// An FBX object id. JavaScript keeps them as numbers, which is also what
/// makes two ids beyond 2^53 the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Id(u64);

impl Id {
    pub fn new(id: f64) -> Self {
        // `Map` keys: -0 is 0 and NaN is itself.
        Self(if id.is_nan() { f64::NAN } else { id + 0.0 }.to_bits())
    }

    /// `parseInt( key )` of an object's key.
    pub fn of_key(key: &str) -> Self {
        Self::new(parse_int(key))
    }

    /// The id as a property name.
    pub fn key(self) -> String {
        f64::from_bits(self.0).to_string()
    }
}

/// `Connections: C`: child, parent, and the property connected, if any.
#[derive(Clone, Debug)]
pub(super) struct Connection {
    pub from: Id,
    pub to: Id,
    pub relationship: Option<String>,
}

/// An entry of `Properties70`.
#[derive(Clone, Debug)]
pub(super) struct Property {
    pub kind: String,
    /// `None` where the file has no value.
    pub value: Option<Value>,
}

#[derive(Clone, Debug)]
pub(super) enum Value {
    Bool(bool),
    Number(f64),
    Text(String),
    Bytes(Vec<u8>),
    Numbers(Vec<f64>),
    Property(Box<Property>),
    Node(Box<Node>),
    /// `PoseNode`, the one repeated node kept as a list.
    Nodes(Vec<Node>),
}

impl Value {
    /// The value in arithmetic.
    pub fn number(&self) -> f64 {
        match self {
            Self::Number(v) => *v,
            Self::Bool(v) => f64::from(u8::from(*v)),
            Self::Text(text) => {
                let text = trim(text);
                if text.is_empty() {
                    return 0.0;
                }
                text.parse().unwrap_or(f64::NAN)
            }
            _ => f64::NAN,
        }
    }

    /// The value as a property name.
    fn key(&self) -> String {
        match self {
            Self::Text(text) => text.clone(),
            other => other.number().to_string(),
        }
    }
}

impl Property {
    pub fn number(&self) -> f64 {
        self.value.as_ref().map_or(f64::NAN, Value::number)
    }

    /// `parseFloat( property.value )`.
    pub fn parse_float(&self) -> f64 {
        match &self.value {
            Some(Value::Text(text)) => parse_float(text),
            Some(Value::Number(v)) => *v,
            _ => f64::NAN,
        }
    }

    /// The first three elements of an array value.
    pub fn vector(&self) -> Result<[f64; 3], Error> {
        match &self.value {
            Some(Value::Numbers(v)) => Ok([0, 1, 2].map(|i| v.get(i).copied().unwrap_or(f64::NAN))),
            _ => Err(error("A vector property has no numbers")),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct Node {
    pub id: Option<f64>,
    pub attr_name: Option<String>,
    pub attr_type: Option<String>,
    /// `node.a`: the numbers of an array node.
    pub a: Option<Vec<f64>>,
    pub connections: Option<Vec<Connection>>,
    fields: OrderedMap<Value>,
}

impl Node {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.fields.get(key)
    }

    pub fn get_mut(&mut self, key: &str) -> Option<&mut Value> {
        self.fields.get_mut(key)
    }

    pub fn has(&self, key: &str) -> bool {
        self.fields.get(key).is_some()
    }

    pub fn set(&mut self, key: impl Into<String>, value: Value) {
        self.fields.set(key, value);
    }

    pub fn set_node(&mut self, key: impl Into<String>, node: Node) {
        self.set(key, Value::Node(Box::new(node)));
    }

    /// Moves every field of `other` into this node.
    pub fn absorb(&mut self, other: Node) {
        for (key, value) in other.fields.into_entries() {
            self.set(key, value);
        }
    }

    /// The node under `key`, if that is what is there.
    pub fn node(&self, key: &str) -> Option<&Node> {
        match self.get(key)? {
            Value::Node(node) => Some(node),
            _ => None,
        }
    }

    pub fn property(&self, key: &str) -> Option<&Property> {
        match self.get(key)? {
            Value::Property(property) => Some(property),
            _ => None,
        }
    }

    pub fn text(&self, key: &str) -> Option<&str> {
        match self.get(key)? {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }

    /// A field as a property name: `String( node[ key ] )`.
    pub fn field_key(&self, key: &str) -> Option<String> {
        self.get(key).map(Value::key)
    }

    /// `node[ key ].a`.
    pub fn numbers(&self, key: &str) -> Result<&[f64], Error> {
        self.node(key)
            .and_then(|node| node.a.as_deref())
            .ok_or_else(|| error(format!("{key} is missing or has no array")))
    }

    /// `node[ key ] !== undefined ? node[ key ].a : []`.
    pub fn numbers_or_empty(&self, key: &str) -> Result<&[f64], Error> {
        if self.has(key) {
            self.numbers(key)
        } else {
            Ok(&[])
        }
    }

    /// The nodes under this one with their ids, as `for ( const id in node )`
    /// meets them: array indices ascending, then the rest as they were added.
    pub fn by_id(&self) -> impl Iterator<Item = (Id, &Node)> {
        self.fields.for_in().filter_map(|(key, value)| match value {
            Value::Node(node) => Some((Id::of_key(key), &**node)),
            _ => None,
        })
    }
}

#[derive(Debug, Default)]
pub(super) struct Relations {
    pub parents: Vec<(Id, Option<String>)>,
    pub children: Vec<(Id, Option<String>)>,
}

impl Relations {
    pub fn first_parent(&self) -> Result<Id, Error> {
        let parent = self.parents.first();
        parent
            .map(|parent| parent.0)
            .ok_or_else(|| error("An object has no parent"))
    }

    /// The first parent connected through a property.
    pub fn property_parent(&self) -> Option<Id> {
        let mut parents = self.parents.iter();
        parents.find(|parent| parent.1.is_some()).map(|p| p.0)
    }
}

/// `parseConnections()`.
#[derive(Debug, Default)]
pub(super) struct Connections(HashMap<Id, Relations>);

impl Connections {
    pub fn new(tree: &Node) -> Result<Self, Error> {
        let mut map: HashMap<Id, Relations> = HashMap::new();
        if let Some(node) = tree.node("Connections") {
            let list = node.connections.as_ref();
            for c in list.ok_or_else(|| error("Connections is empty"))? {
                let relation = |id| (id, c.relationship.clone());
                map.entry(c.from).or_default().parents.push(relation(c.to));
                map.entry(c.to).or_default().children.push(relation(c.from));
            }
        }
        Ok(Self(map))
    }

    pub fn get(&self, id: Id) -> Option<&Relations> {
        self.0.get(&id)
    }

    pub fn of(&self, id: Id) -> Result<&Relations, Error> {
        self.get(id)
            .ok_or_else(|| error(format!("Object {} is not connected", id.key())))
    }
}

/// `fbxTree` and `connections`.
pub(super) struct File {
    pub tree: Node,
    pub connections: Connections,
}

impl File {
    pub fn new(tree: Node) -> Result<Self, Error> {
        if tree.node("Objects").is_none() {
            return Err(error("The file has no Objects"));
        }
        let connections = Connections::new(&tree)?;
        Ok(Self { tree, connections })
    }

    /// `fbxTree.Objects[ class ]`'s nodes.
    pub fn class(&self, class: &str) -> impl Iterator<Item = (Id, &Node)> {
        let nodes = self.tree.node("Objects").and_then(|o| o.node(class));
        nodes.into_iter().flat_map(Node::by_id)
    }

    /// `fbxTree.Objects[ class ][ id ]`.
    pub fn object(&self, class: &str, id: Id) -> Option<&Node> {
        self.tree.node("Objects")?.node(class)?.node(&id.key())
    }

    /// As [`object`](Self::object), for an object the file has to have.
    pub fn require(&self, class: &str, id: Id) -> Result<&Node, Error> {
        self.object(class, id)
            .ok_or_else(|| error(format!("There is no {class} {}", id.key())))
    }
}
