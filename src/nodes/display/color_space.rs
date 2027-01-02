//! Port of `three.js/src/nodes/display/ColorSpaceNode.js`: a colour moved
//! from one [`ColorSpace`] to another in the shader.
//!
//! **Divergence**: three resolves the working space from the mutable `ColorManagement`
//! singleton. The port's [`ColorManagement`] is a value the caller owns, so
//! these functions use its default: enabled, with linear sRGB working.

use crate::math::{ColorManagement, ColorSpace, Transfer};
use crate::nodes::node::{NodeRef, Type};
use crate::nodes::tsl::{float, join, srgb_transfer_eotf, srgb_transfer_oetf, vec4_join};

/// `vec4( f( color.rgb ), color.a )`.
fn map_rgb(color: NodeRef, f: impl FnOnce(NodeRef) -> NodeRef) -> NodeRef {
    vec4_join(vec![f(color.rgb()), color.a()])
}

/// `convertColorSpace( node, sourceColorSpace, targetColorSpace )`: the source
/// transfer undone, the primaries converted when they differ, and the target
/// transfer applied. `node` comes back as it is when the spaces are equal or
/// either is [`ColorSpace::NoColorSpace`].
pub fn convert_color_space(
    node: impl Into<NodeRef>,
    source: ColorSpace,
    target: ColorSpace,
) -> NodeRef {
    let mut color = node.into();
    if source == target || source == ColorSpace::NoColorSpace || target == ColorSpace::NoColorSpace
    {
        return color;
    }
    if color.ty() != Type::Vec4 {
        color = color.to(Type::Vec4);
    }
    let management = ColorManagement::default();
    if management.get_transfer(source) == Transfer::Srgb {
        color = map_rgb(color, srgb_transfer_eotf);
    }
    if management.get_primaries(source) != management.get_primaries(target) {
        let matrix = ColorManagement::matrix(source, target);
        let matrix = join(
            Type::Mat3,
            matrix.elements.iter().map(|&e| float(e)).collect(),
        );
        color = map_rgb(color, |rgb| matrix.mul(rgb));
    }
    if management.get_transfer(target) == Transfer::Srgb {
        color = map_rgb(color, srgb_transfer_oetf);
    }
    color
}

/// `workingToColorSpace( node, targetColorSpace )`.
pub fn working_to_color_space(node: impl Into<NodeRef>, target: ColorSpace) -> NodeRef {
    convert_color_space(node, ColorManagement::default().working_color_space, target)
}

/// `colorSpaceToWorking( node, sourceColorSpace )`.
pub fn color_space_to_working(node: impl Into<NodeRef>, source: ColorSpace) -> NodeRef {
    convert_color_space(node, source, ColorManagement::default().working_color_space)
}
