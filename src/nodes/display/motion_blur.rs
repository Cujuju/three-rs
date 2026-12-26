//! Port of `three.js/examples/jsm/tsl/display/MotionBlur.js`.

use crate::nodes::node::Type;
use crate::nodes::tsl::{block, float, int, loop_options, texture_uv, to_const, to_var, uv, vec4};
use crate::nodes::NodeRef;
use crate::textures::Texture;

/// `motionBlur( inputNode, velocity, numSamples = int( 16 ) )` — the average
/// of `numSamples` taps along the velocity vector, spaced evenly from half a
/// step behind the pixel to half a step ahead.
///
/// As with [`radial_blur`](super::radial_blur), the addon's `inputNode` is a
/// texture node whose only use is `inputNode.sample( uv )`, so this port takes
/// the texture. `velocity` is a node, read inside the loop, and is usually the
/// pass's `velocity` attachment scaled by a uniform.
pub fn motion_blur(input: &Texture, velocity: NodeRef, num_samples: i32) -> NodeRef {
    let uvs = uv();
    // `const colorResult = vec4( 0 ).toVar()`.
    let color_result = to_var(None, vec4(0.0, 0.0, 0.0, 0.0));
    // `const fSamples = float( numSamples )`: a conversion node, so its reads
    // share one constant per scope.
    let f_samples = to_const(None, float(num_samples as f64));
    // The samples sit symmetrically around the pixel: `center` is the middle
    // index and `spacing` the number of gaps, at least one.
    let center = f_samples.sub(float(1.0)).mul(float(0.5));
    let spacing = f_samples.sub(float(1.0)).max(float(1.0));

    let loop_body = {
        let (input, color_result) = (input.clone(), color_result.clone());
        move |i: &NodeRef| {
            // `const offset = velocity.mul( float( i ).sub( center ).div(
            // spacing ) )`; `uvs.add( offset )` is a `vec4`, and `sample()`
            // reads its `.xy`.
            let offset = velocity.mul(i.to(Type::F32).sub(center).div(spacing));
            vec![color_result.add_assign(texture_uv(&input, uvs.add(offset).xy()))]
        }
    };

    block(
        vec![
            color_result.clone(),
            // `Loop( { start: int( 0 ), end: numSamples, type: 'int',
            // condition: '<' }, … )`.
            loop_options(
                "i",
                Type::I32,
                int(0),
                int(num_samples as i64),
                "<",
                loop_body,
            ),
            color_result.div_assign(f_samples),
        ],
        color_result,
    )
}
