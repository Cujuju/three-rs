//! Port of `three.js/examples/jsm/tsl/utils/ImpostorUtils.js` — how the baked
//! views nearest to the camera are blended into one value.

use super::impostor_atlas::ImpostorAtlas;
use crate::nodes::tsl::{
    dot, float, floor, fract, max, mix, screen_coordinate, step, vec2, vec4_join,
};
use crate::nodes::NodeRef;

/// What an [`ImpostorAtlas`]' blend function is given.
pub struct ImpostorBlendInputs<'a> {
    /// The atlas, whose [`sample_row`](ImpostorAtlas::sample_row) reads the
    /// views.
    pub atlas: &'a ImpostorAtlas,
    /// The name of the output.
    pub name: &'a str,
    /// The row of views at the elevation of the camera, with its fraction
    /// between two rows.
    pub row: NodeRef,
    /// The blend of the two views nearest to the azimuth of the camera.
    pub blend: NodeRef,
}

/// `impostorBlendDither( { atlas, name, row, blend } )`: one of the two nearest
/// elevation rows is picked per pixel, and its two views nearest to the azimuth
/// of the camera are blended, weighted by their coverage. It samples half the
/// views of [`impostor_blend_linear`], but the dither shows a pattern where the
/// impostor is large on the screen.
pub fn impostor_blend_dither(inputs: &ImpostorBlendInputs) -> NodeRef {
    let ImpostorBlendInputs {
        atlas,
        name,
        row,
        blend,
    } = inputs;

    // One elevation row per pixel, the nearer of the two rows is more likely.
    let pixel = floor(screen_coordinate().xy()).add(vec2(23.0, 47.0));
    let noise = fract(fract(dot(pixel, vec2(0.06711056, 0.00583715))).mul(52.9829189));

    let views = atlas.sample_row(name, floor(row).add(step(noise, fract(row))));

    let weight_a = views.alpha_a.mul(float(1.0).sub(blend));
    let weight_b = views.alpha_b.mul(blend);
    let coverage = weight_a.add(&weight_b);
    let value = views
        .value_a
        .mul(weight_a)
        .add(views.value_b.mul(weight_b))
        .div(max(&coverage, 1e-4));

    // The parts seen by one view only stay solid while the views blend.
    if *name == "albedo" {
        let solid = max(views.alpha_a, views.alpha_b);
        vec4_join(vec![value.rgb(), mix(coverage, solid, 0.5)])
    } else {
        value
    }
}

/// `impostorBlendLinear( { atlas, name, row, blend } )`: the views of the two
/// nearest elevation rows and of the two nearest azimuths, weighted by their
/// coverage. The default of
/// [`ImpostorAtlasOptions::impostor_blend_node`](super::ImpostorAtlasOptions).
pub fn impostor_blend_linear(inputs: &ImpostorBlendInputs) -> NodeRef {
    let ImpostorBlendInputs {
        atlas,
        name,
        row,
        blend,
    } = inputs;

    let lower = atlas.sample_row(name, floor(row));
    let upper = atlas.sample_row(name, floor(row).add(1.0));
    let row_blend = fract(row);

    let weights = [
        lower
            .alpha_a
            .mul(float(1.0).sub(blend))
            .mul(float(1.0).sub(&row_blend)),
        lower.alpha_b.mul(blend).mul(float(1.0).sub(&row_blend)),
        upper.alpha_a.mul(float(1.0).sub(blend)).mul(&row_blend),
        upper.alpha_b.mul(blend).mul(&row_blend),
    ];
    let [w0, w1, w2, w3] = weights;

    let coverage = w0.add(&w1).add(&w2).add(&w3);
    let value = lower
        .value_a
        .mul(w0)
        .add(lower.value_b.mul(w1))
        .add(upper.value_a.mul(w2))
        .add(upper.value_b.mul(w3))
        .div(max(&coverage, 1e-4));

    // The parts seen by one view only stay solid while the views blend.
    if *name == "albedo" {
        let solid = mix(
            max(lower.alpha_a, lower.alpha_b),
            max(upper.alpha_a, upper.alpha_b),
            row_blend,
        );
        vec4_join(vec![value.rgb(), mix(coverage, solid, 0.5)])
    } else {
        value
    }
}
