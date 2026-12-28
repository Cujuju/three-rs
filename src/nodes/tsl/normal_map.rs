//! `normalMap()` — `src/nodes/display/NormalMapNode.js`.

use super::{
    current_context, in_sub_build, material_normal_scale, negated_on_back_side, tbn_view_matrix,
    texture, to_var, transform_normal_to_view, unpack_normal, vec3_join, NodeRef, Type,
};
use crate::materials::{MeshBasicNodeMaterial, NormalMapType};
use crate::textures::Texture;

/// `NormalMapNode.unpackNormalMode` — which channels of a tangent-space
/// normal map hold the normal's `x` and `y`. The two-channel modes derive `z`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NormalPacking {
    /// `NoNormalPacking`: `rgb` holds all three components.
    #[default]
    None,
    /// `NormalRGPacking`: red and green, as BC5 and EAC RG11 maps store it.
    Rg,
    /// `NormalGAPacking`: green and alpha.
    Ga,
}

impl NormalPacking {
    /// The packing `materialNormal` picks from the map's format.
    fn of(map: &Texture) -> Self {
        use wgpu::TextureFormat as F;
        // RGFormat and the two compressed formats selected by MaterialNode.NORMAL.
        if super::texture_type_for(map).components() == 2
            || matches!(map.format(), F::Bc5RgUnorm | F::EacRg11Unorm)
        {
            Self::Rg
        } else {
            Self::None
        }
    }
}

/// `normalMap( node )` — `normalize( TBNViewMatrix * ( texel * 2 - 1 ).xyz )`.
///
/// Built inside the `NORMAL` sub-build layer, as `NodeMaterial.setup()` wraps
/// `setupNormal()`: that stops `normalView` inside the TBN frame from
/// recursing into this node, and prefixes the vars the layer names.
pub fn normal_map(node: impl Into<NodeRef>) -> NodeRef {
    normal_map_with(node, None, NormalMapType::TangentSpace, NormalPacking::None)
}

/// `normalMap( node, scale )` — the unpacked normal's `xy` times `scale`
/// before it goes through the TBN frame.
pub fn normal_map_scaled(node: impl Into<NodeRef>, scale: NodeRef) -> NodeRef {
    normal_map_with(
        node,
        Some(scale),
        NormalMapType::TangentSpace,
        NormalPacking::None,
    )
}

/// `normalMap( node, scale )` with `node.normalMapType` and
/// `node.unpackNormalMode` set. Object-space maps have no packing: three logs
/// an error and unpacks nothing, the port unpacks nothing.
pub fn normal_map_with(
    node: impl Into<NodeRef>,
    scale: Option<NodeRef>,
    map_type: NormalMapType,
    packing: NormalPacking,
) -> NodeRef {
    let texel = node.into();
    in_sub_build("NORMAL", || {
        normal_map_unlayered(texel, scale, map_type, packing)
    })
}

/// `MaterialNode.NORMAL` for a material with a normal map.
pub(crate) fn material_normal_map(material: &MeshBasicNodeMaterial, map: &Texture) -> NodeRef {
    normal_map_unlayered(
        texture(map),
        Some(material_normal_scale()),
        material.normal_map_type,
        NormalPacking::of(map),
    )
}

/// [`normal_map_with`] outside the `NORMAL` layer — `NormalMapNode` as it
/// builds in a graph `setupNormal()` does not wrap, such as a
/// `fragmentNode`'s [`material_normal`](super::material_normal).
pub(super) fn normal_map_unlayered(
    texel: NodeRef,
    scale: Option<NodeRef>,
    map_type: NormalMapType,
    packing: NormalPacking,
) -> NodeRef {
    let unpacked = texel.mul(2.0).sub(1.0);
    let mut normal = match (map_type, packing) {
        (NormalMapType::ObjectSpace, _) | (_, NormalPacking::None) => unpacked,
        (_, NormalPacking::Rg) => unpack_normal(unpacked.xy()),
        (_, NormalPacking::Ga) => unpack_normal(unpacked.swizzle("yw")),
    };
    if normal.ty().components() < Type::Vec3.components() {
        normal = normal.to(Type::Vec3);
    }
    if let Some(scale) = scale {
        let scale = if current_context(|cx| cx.flat_shading) {
            negated_on_back_side(scale)
        } else {
            scale
        };
        let shared = to_var(None, normal);
        normal = vec3_join(vec![shared.xy().mul(scale), shared.z()]);
    }
    match map_type {
        NormalMapType::TangentSpace => tbn_view_matrix().mul(normal.xyz()).normalize(),
        NormalMapType::ObjectSpace => transform_normal_to_view(normal.xyz()),
    }
}
