//! Port of `three.js/examples/jsm/tsl/display/ChromaticAberrationNode.js`.

use crate::nodes::node::Type;
use crate::nodes::tsl::{call, float, inline_fn, length, texture_uv, uv, vec4_join};
use crate::nodes::NodeRef;
use crate::textures::Texture;

/// `chromaticAberration( node, strength, center, scale )`.
///
/// The addon takes a *texture node* and calls `convertToTexture()` on whatever
/// it is given, which is why the page's `renderOutput( pass( … ) )` becomes an
/// [`RttNode`](super::RttNode) draw of its own. This port takes the
/// texture that RTT produced, for the same reason
/// [`radial_blur`](super::radial_blur) does: the only thing the node does with
/// the texture node is `sample( uv )`, and an `RTTNode`'s `uvNode` is the raw
/// `uv()` varying.
///
/// `ApplyChromaticAberration` has had no layout since three.js r188, so its
/// body is inlined in the caller's flow and reads the four arguments there.
pub fn chromatic_aberration(
    map: &Texture,
    strength: NodeRef,
    center: NodeRef,
    scale: NodeRef,
) -> NodeRef {
    let map = map.clone();
    let apply_chromatic_aberration = inline_fn(4, Type::Vec4, move |args| {
        let (uv, strength, center, scale) = (&args[0], &args[1], &args[2], &args[3]);

        // Distance from the center.
        let offset = uv.sub(center);
        let distance = length(offset.clone());

        // The red channel is scaled outward, blue inward, green not at all.
        let red_scale = float(1.0).add(scale.mul(float(0.02)).mul(strength));
        let green_scale = float(1.0);
        let blue_scale = float(1.0).sub(scale.mul(float(0.02)).mul(strength));

        // Radial distortion based on the distance from the center.
        let aberration_strength = strength.mul(distance);

        let red_uv = center.add(offset.mul(red_scale));
        let green_uv = center.add(offset.mul(green_scale));
        let blue_uv = center.add(offset.mul(blue_scale));

        let r_offset = offset.mul(&aberration_strength).mul(float(0.01));
        let g_offset = offset.mul(&aberration_strength).mul(float(0.0));
        let b_offset = offset.mul(&aberration_strength).mul(float(-0.01));

        let final_red_uv = red_uv.add(r_offset);
        let final_green_uv = green_uv.add(g_offset);
        let final_blue_uv = blue_uv.add(b_offset);

        let r = texture_uv(&map, final_red_uv).x();
        let g = texture_uv(&map, final_green_uv).y();
        let b = texture_uv(&map, final_blue_uv).z();

        // The original alpha.
        let a = texture_uv(&map, uv.clone()).w();

        vec4_join(vec![r, g, b, a])
    });

    call(
        &apply_chromatic_aberration,
        vec![uv(), strength, center, scale],
    )
}
