//! A layer's specs and the indexes `USDComposer` keeps of them, with the
//! values that connections and variants give the prims' attributes.

use std::borrow::Cow;
use std::collections::HashMap;

use super::value::{Spec, SpecType, Specs, Value};
use crate::loaders::ordered_map::OrderedMap;

/// A prim's attributes by name; `name:typeName` and `name:elementSize` are
/// those fields of an attribute.
pub(super) type Attributes = OrderedMap<Value>;

pub(super) struct Stage<'a> {
    pub specs: &'a Specs,
    /// The specs in the order of three's `for ( const path in specsByPath )`.
    pub paths: Vec<(&'a str, &'a Spec)>,
    /// The variant selected of each set, before those the layer selects.
    selections: OrderedMap<String>,
    children: HashMap<&'a str, Vec<&'a str>>,
    attributes: HashMap<&'a str, Vec<(&'a str, &'a Spec)>>,
    /// By the first name of their paths.
    pub materials: HashMap<&'a str, Vec<&'a str>>,
    pub shaders: HashMap<&'a str, Vec<&'a str>>,
    pub subsets: HashMap<&'a str, Vec<&'a str>>,
}

/// `path.replace( /<|>/g, '' )`.
pub(super) fn clean(path: &str) -> Cow<'_, str> {
    if path.contains(['<', '>']) {
        path.replace(['<', '>'], "").into()
    } else {
        path.into()
    }
}

/// The last name of a path.
pub(super) fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// `/` and the first name of a path.
pub(super) fn root_of(path: &str) -> &str {
    let rest = path.get(1..).unwrap_or("");
    rest.find('/').map_or(path, |slash| &path[..=slash])
}

/// `VARIANT_PATH_REGEX`: a prim in a variant, as the path of the prim with the
/// variant set and the path below the variant.
fn split_variant(path: &str) -> Option<(&str, &str)> {
    let word = |text: &str| {
        let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
        !text.is_empty() && text.chars().all(is_word)
    };
    path.match_indices("/{").find_map(|(at, open)| {
        let (variant, rest) = path[at + open.len()..].split_once("}/")?;
        let (set, name) = variant.split_once('=')?;
        let is_variant = at > 0 && word(set) && word(name) && !rest.is_empty();
        is_variant.then(|| (&path[..at], rest))
    })
}

/// Each path above `path`, and `path` itself, with what is below it.
fn ancestors(path: &str) -> impl Iterator<Item = (&str, &str)> {
    let slashes = path.match_indices('/').skip(1);
    let above = slashes.map(|(at, _)| (&path[..at], &path[at + 1..]));
    above.chain([(path, "")])
}

impl<'a> Stage<'a> {
    /// `_buildIndexes()`.
    pub fn new(specs: &'a Specs, selections: OrderedMap<String>) -> Self {
        let mut stage = Self {
            specs,
            paths: specs.iter().collect(),
            selections,
            children: HashMap::new(),
            attributes: HashMap::new(),
            materials: HashMap::new(),
            shaders: HashMap::new(),
            subsets: HashMap::new(),
        };
        for &(path, spec) in &stage.paths {
            match spec.spec_type {
                SpecType::Prim => {
                    let parent = match path.rfind('/') {
                        Some(0) if path.len() > 1 => "/",
                        Some(slash) if slash > 0 => &path[..slash],
                        _ => "",
                    };
                    if !parent.is_empty() {
                        stage.children.entry(parent).or_default().push(path);
                    }
                    let is_nested = parent.len() > 1;
                    match spec.type_name() {
                        "Material" => {
                            let materials = stage.materials.entry(root_of(path));
                            materials.or_default().push(path);
                        }
                        "Shader" if is_nested => {
                            let mut above = ancestors(parent).collect::<Vec<_>>().into_iter().rev();
                            let is_material = |path: &str| {
                                let spec = specs.get(path);
                                spec.is_some_and(|spec| {
                                    spec.spec_type == SpecType::Prim
                                        && spec.type_name() == "Material"
                                })
                            };
                            if let Some((material, _)) = above.find(|(path, _)| is_material(path)) {
                                stage.shaders.entry(material).or_default().push(path);
                            }
                        }
                        "GeomSubset" if is_nested => {
                            stage.subsets.entry(parent).or_default().push(path);
                        }
                        _ => {}
                    }
                }
                SpecType::Attribute | SpecType::Relationship => {
                    if let Some((prim, name)) = path.rsplit_once('.').filter(|(p, _)| !p.is_empty())
                    {
                        stage.attributes.entry(prim).or_default().push((name, spec));
                    }
                }
                SpecType::Other => {}
            }
        }
        stage
    }

    /// The variants a layer that is referred to has: the ones selected here
    /// over the prim's own.
    pub fn selections_over(&self, mut own: OrderedMap<String>) -> OrderedMap<String> {
        for (set, variant) in self.selections.iter() {
            own.set(set, variant.clone());
        }
        own
    }

    /// The value of a field of the layer itself.
    pub fn header(&self, field: &str) -> Option<&'a Value> {
        self.specs.get("/")?.fields.get(field)
    }

    /// `_getVariantPaths( parentPath )`.
    pub fn variants(&self, parent: &str) -> Vec<String> {
        let Some(spec) = self.specs.get(parent) else {
            return Vec::new();
        };
        let selected = match spec.fields.get("variantSelection") {
            Some(Value::Dictionary(selected)) => Some(selected),
            _ => None,
        };
        let sets = spec.strings("variantSetChildren").into_iter();
        let paths = sets.filter_map(|set| {
            let own = selected.and_then(|selected| selected.get(set));
            let mut variants = [self.selections.get(set), own].into_iter().flatten();
            let variant = variants.find(|variant| !variant.is_empty());
            let variant = variant.map(String::as_str).or_else(|| {
                let set = self.specs.get(&format!("{parent}/{{{set}=}}"))?;
                let first = set.strings("variantChildren").first().copied();
                first.filter(|variant| !variant.is_empty())
            });
            variant.map(|variant| format!("{parent}/{{{set}={variant}}}"))
        });
        paths.collect()
    }

    /// A prim's children, then those its variants add.
    pub fn children(&self, parent: &str) -> Vec<&'a str> {
        let mut children = self.children.get(parent).cloned().unwrap_or_default();
        for variant in self.variants(parent) {
            for child in self.children.get(&*variant).into_iter().flatten() {
                if !children.contains(child) {
                    children.push(child);
                }
            }
        }
        children
    }

    /// `_resolveAttributeValue( path, visited )`.
    fn value(&self, path: &str, visited: &mut Vec<String>) -> Option<Value> {
        let path = clean(path);
        if visited.iter().any(|visited| *visited == path) {
            return None;
        }
        let fields = &self.specs.get(&path)?.fields;
        visited.push(path.into_owned());
        let connections = fields.get("connectionPaths").map(Value::strings);
        let mut connections = connections.into_iter().flatten();
        let value = connections.find_map(|path| self.value(path, visited));
        visited.pop();
        let value = value.or_else(|| fields.get("default").cloned());
        value.or_else(|| {
            let samples = fields.get("timeSamples")?.samples()?;
            let rest = samples.times.iter().position(|&time| time == 0.0);
            let value = samples.values.get(rest.unwrap_or(0));
            value.filter(|value| !matches!(value, Value::Null)).cloned()
        })
    }

    /// `_collectAttributesFromPath( path, attrs )`.
    fn collect(&self, path: &str, attributes: &mut Attributes) {
        for (name, spec) in self.attributes.get(path).into_iter().flatten() {
            if let Some(value) = self.value(&format!("{path}.{name}"), &mut Vec::new()) {
                attributes.set(*name, value);
            }
            if let Some(size) = spec.fields.get("elementSize") {
                attributes.set(format!("{name}:elementSize"), size.clone());
            }
            let type_name = spec.fields.get("typeName");
            if let Some(type_name) = type_name.filter(|_| name.starts_with("primvars:")) {
                attributes.set(format!("{name}:typeName"), type_name.clone());
            }
        }
    }

    /// `_getAttributes( path )`.
    pub fn attributes(&self, path: &str) -> Attributes {
        let mut attributes = Attributes::default();
        self.collect(path, &mut attributes);
        if let Some((prim, below)) = split_variant(path) {
            for variant in self.variants(prim) {
                if !path.starts_with(&variant) {
                    self.collect(&format!("{variant}/{below}"), &mut attributes);
                }
            }
        } else {
            for (ancestor, below) in ancestors(path).filter(|(_, below)| !below.is_empty()) {
                for variant in self.variants(ancestor) {
                    self.collect(&format!("{variant}/{below}"), &mut attributes);
                }
            }
        }
        attributes
    }

    /// `spec.fields.connectionPaths` of an attribute.
    pub fn connections(&self, path: &str) -> Vec<&'a str> {
        let spec = self.specs.get(path);
        spec.map_or(Vec::new(), |spec| spec.strings("connectionPaths"))
    }

    /// The first of a relationship's `targetPaths`.
    pub fn target(&self, path: &str) -> Option<&'a str> {
        let spec = self.specs.get(path)?;
        spec.strings("targetPaths").first().copied()
    }

    /// `_getMaterialBindingSpec( primPath )`, if it has a target.
    fn own_binding(&self, prim: &str) -> Option<&'a Spec> {
        const BINDING: &str = "material:binding";
        let mut binding = self.specs.get(&format!("{prim}.{BINDING}"));
        for (ancestor, below) in ancestors(prim) {
            for variant in self.variants(ancestor) {
                let path = if below.is_empty() {
                    format!("{variant}.{BINDING}")
                } else {
                    format!("{variant}/{below}.{BINDING}")
                };
                let spec = self.specs.get(&path);
                binding = spec
                    .filter(|spec| !spec.strings("targetPaths").is_empty())
                    .or(binding);
            }
        }
        binding.filter(|spec| !spec.strings("targetPaths").is_empty())
    }

    /// `_getMaterialBindingTarget( primPath )`.
    pub fn material_of(&self, prim: &str) -> Option<&'a str> {
        let mut resolved: Option<&Spec> = None;
        for (ancestor, _) in ancestors(prim) {
            let is_final = resolved.is_some_and(|spec| {
                let strength = spec.fields.get("bindMaterialAs").and_then(Value::text);
                strength == Some("strongerThanDescendants")
            });
            if let Some(binding) = self.own_binding(ancestor).filter(|_| !is_final) {
                resolved = Some(binding);
            }
        }
        let target = resolved?.strings("targetPaths").first().copied();
        target.filter(|path| !path.is_empty())
    }
}
