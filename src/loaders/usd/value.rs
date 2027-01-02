//! What both of the format's parsers return: the specs of a layer by path.

use std::rc::Rc;

use crate::loaders::ordered_map::OrderedMap;
use crate::loaders::ultra_hdr_loader::js_number;

/// An array of numbers. three has the same ones, but only takes an untyped one
/// for a color.
#[derive(Clone, Debug)]
pub(super) struct Numbers {
    pub values: Rc<[f64]>,
    pub is_typed: bool,
}

#[derive(Debug)]
pub(super) struct TimeSamples {
    pub times: Vec<f64>,
    pub values: Vec<Value>,
}

#[derive(Clone, Debug)]
pub(super) enum Value {
    Null,
    Bool(bool),
    Number(f64),
    Text(Rc<str>),
    Numbers(Numbers),
    List(Rc<[Value]>),
    /// A string for each key.
    Dictionary(Rc<OrderedMap<String>>),
    Samples(Rc<TimeSamples>),
}

pub(super) type Fields = OrderedMap<Value>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SpecType {
    Attribute,
    Prim,
    Relationship,
    Other,
}

#[derive(Debug)]
pub(super) struct Spec {
    pub spec_type: SpecType,
    pub fields: Fields,
}

impl Spec {
    pub fn new(spec_type: SpecType, fields: Fields) -> Self {
        Self { spec_type, fields }
    }

    /// `spec.fields.typeName`.
    pub fn type_name(&self) -> &str {
        self.fields
            .get("typeName")
            .and_then(Value::text)
            .unwrap_or("")
    }

    /// The strings of one of the fields; none if it is not a list.
    pub fn strings(&self, field: &str) -> Vec<&str> {
        self.fields.get(field).map_or(Vec::new(), Value::strings)
    }
}

/// `specsByPath`.
pub(super) type Specs = OrderedMap<Spec>;

/// `array[ index ]`; what is not there is undefined, and so NaN.
pub(super) fn at(array: &[f64], index: f64) -> f64 {
    let is_index = index >= 0.0 && index.fract() == 0.0;
    let value = is_index.then(|| array.get(index as usize)).flatten();
    value.copied().unwrap_or(f64::NAN)
}

impl Value {
    pub fn array(values: Vec<f64>) -> Self {
        Self::Numbers(Numbers {
            values: values.into(),
            is_typed: false,
        })
    }

    pub fn typed(values: Vec<f64>) -> Self {
        Self::Numbers(Numbers {
            values: values.into(),
            is_typed: true,
        })
    }

    pub fn texts<S: AsRef<str>>(values: impl IntoIterator<Item = S>) -> Self {
        let texts = values.into_iter().map(|text| text.as_ref().into());
        Self::List(texts.map(Self::Text).collect())
    }

    /// Whether JavaScript takes it for true.
    pub fn is_truthy(&self) -> bool {
        match self {
            Self::Null => false,
            Self::Bool(value) => *value,
            Self::Number(value) => *value != 0.0 && !value.is_nan(),
            Self::Text(text) => !text.is_empty(),
            _ => true,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }

    /// `Number( value )`, for what is not an array.
    pub fn number(&self) -> f64 {
        match self {
            Self::Null => 0.0,
            Self::Bool(value) => f64::from(u8::from(*value)),
            Self::Number(value) => *value,
            Self::Text(text) => js_number(text),
            _ => f64::NAN,
        }
    }

    /// The array's numbers; `None` for what is not an array.
    pub fn numbers(&self) -> Option<Rc<[f64]>> {
        match self {
            Self::Numbers(numbers) => Some(numbers.values.clone()),
            Self::List(list) => Some(list.iter().map(Self::number).collect()),
            _ => None,
        }
    }

    /// The first three of what `Array.isArray()` says is an array of so many.
    pub fn color(&self) -> Option<[f64; 3]> {
        let is_typed = matches!(self, Self::Numbers(Numbers { is_typed: true, .. }));
        let values = self.numbers().filter(|_| !is_typed)?;
        values.first_chunk().copied()
    }

    pub fn strings(&self) -> Vec<&str> {
        match self {
            Self::List(list) => list.iter().filter_map(Self::text).collect(),
            _ => Vec::new(),
        }
    }

    pub fn samples(&self) -> Option<&TimeSamples> {
        match self {
            Self::Samples(samples) => Some(samples),
            _ => None,
        }
    }
}
