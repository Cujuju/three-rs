//! Generation of [`Node::Array`] and [`Node::Set`] — `ArrayNode.generate()`
//! and `SetNode.generate()`.

use super::NodeBuilder;
use crate::nodes::node::{Node, NodeRef, Type};
use crate::nodes::wgsl;

/// `vectorComponents` in `utils/SetNode.js`.
const VECTOR_COMPONENTS: [&str; 4] = ["x", "y", "z", "w"];

pub(super) fn array_type(element_ty: Type, count: usize) -> String {
    format!("array< {}, {count} >", wgsl::type_name(element_ty))
}

impl NodeBuilder {
    /// ArrayElementNode preserves signed and unsigned integer indices.
    pub(super) fn element_index(&mut self, index: &NodeRef) -> String {
        match index.ty() {
            Type::U32 | Type::I32 => self.generate(index),
            _ => self.format(index, Type::U32),
        }
    }

    /// `array< T, N >( … )`, held in one variable when read more than once.
    pub(super) fn generate_array(&mut self, node: &NodeRef) -> String {
        let Node::Array {
            element_ty,
            count,
            values,
        } = node.node()
        else {
            unreachable!("generate_array on another node")
        };
        let elements: Vec<String> = match values {
            Some(values) => values
                .iter()
                .map(|value| self.format(value, *element_ty))
                .collect(),
            None => vec![wgsl::default_constant(*element_ty); *count],
        };
        let ty = array_type(*element_ty, *count);
        let snippet = format!("{ty}( {} )", elements.join(", "));
        if self.usage_of(node) <= 1 {
            return snippet;
        }
        let name = self.declare_var_typed(None, ty);
        self.emit(format!("{name} = {snippet};"));
        self.cache_put(self.cache_key(node), name.clone());
        name
    }

    /// The source vector rebuilt with a run of components replaced.
    pub(super) fn generate_set(&mut self, node: &NodeRef) -> String {
        let Node::Set {
            source,
            start,
            len,
            value,
        } = node.node()
        else {
            unreachable!("generate_set on another node")
        };
        let ty = source.ty();
        let value_ty = Type::vector_of(value.ty().component_type(), *len);
        let value = self.format(value, value_ty);
        let source = self.generate(source);
        let mut parts = Vec::with_capacity(ty.components());
        for (index, component) in VECTOR_COMPONENTS[..ty.components()].iter().enumerate() {
            if index == *start {
                parts.push(value.clone());
            } else if !(*start..start + len).contains(&index) {
                parts.push(format!("{source}.{component}"));
            }
        }
        format!("{}( {} )", wgsl::type_name(ty), parts.join(", "))
    }
}
