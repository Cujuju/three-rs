//! Port of `three.js/examples/jsm/tsl/display/ReprojectedBeautyNode.js` (new
//! in r188) — the beauty of the previous frame reprojected into the current
//! one, so that a screen-space effect like [`ssr`](super::ssr()) can trace it
//! before the current frame's beauty is drawn. RGB holds the colour, alpha the
//! history support: zero where there is none.
//!
//! The effect runs between a pre-pass and the beauty pass. The pre-pass gives
//! the depth and a `velocity` output holding `vec3( velocity, velocityViewZ )`;
//! the beauty pass's target still holds the previous frame at that time, so it
//! must not swap its output through
//! [`previous_texture_node`](PassNode::previous_texture_node).
//!
//! Three's node is a `SampleNode` subclass whose `_historyValid` uniform
//! advances the history from its `onFrameUpdate()`. Here it is a
//! [`SampleNode`] whose callback starts with an
//! [`on_frame_update`](crate::nodes::tsl::on_frame_update) event doing the
//! same.

use std::cell::Cell;

use crate::nodes::node::{NodeRef, Type};
use crate::nodes::tsl::{
    all, block, depth_texture_load, dot, float, fract, int, is_background_depth, ivec2, max,
    on_frame_update, pass_depth_texture_uv, perspective_depth_to_view_z, sample, texture_load,
    texture_size, texture_uv, to_const, to_var, uniform_settable, vec2, vec2_join, vec3, vec4,
    vec4_join, SampleNode,
};
use crate::nodes::TextureSource;
use crate::renderer::PassNode;

/// `reprojectedBeauty( beautyPass, prePass )` — see the module docs.
///
/// `beauty_pass` is drawn after the effect that samples this node; `pre_pass`
/// provides `depth` and a `velocity` output with `vec3( velocity,
/// velocityViewZ )`, from a perspective camera.
pub fn reprojected_beauty(beauty_pass: &PassNode, pre_pass: &PassNode) -> SampleNode {
    let (camera_near_far, near_far_value) = uniform_settable(Type::Vec2, vec![0.0, 0.0]);
    let (previous_near_far, previous_near_far_value) = uniform_settable(Type::Vec2, vec![0.0, 0.0]);
    let mut identity = vec![0.0; 16];
    for i in 0..4 {
        identity[i * 5] = 1.0;
    }
    let (projection_inverse, projection_inverse_value) = uniform_settable(Type::Mat4, identity);
    let (jitter_delta, jitter_delta_value) = uniform_settable(Type::Vec2, vec![0.0, 0.0]);
    let (history_valid, history_valid_value) = uniform_settable(Type::Bool, vec![0.0]);

    // `_updateHistory()`, with `_previousSize` and `_previousProjectionOffset`.
    let previous_size = Cell::new((0, 0));
    let previous_offset = Cell::new((0.0, 0.0));
    let history_pass = pre_pass.clone();
    let update_history = on_frame_update(move |_| {
        let camera = history_pass
            .camera()
            .expect("three-rs: reprojectedBeauty()'s pre-pass has no camera");
        let camera = camera.borrow();
        let size = history_pass.render_target().size();
        let projection = camera.projection_matrix();
        let elements = &projection.elements;
        let offset = (elements[8], elements[9]);
        let (previous_x, previous_y) = previous_offset.get();

        history_valid_value.set(vec![(previous_size.get() == size) as u32 as f64]);
        jitter_delta_value.set(vec![
            (offset.0 - previous_x) * 0.5,
            (previous_y - offset.1) * 0.5,
        ]);
        previous_near_far_value.set(near_far_value.get());
        near_far_value.set(vec![camera.near(), camera.far()]);
        projection_inverse_value.set(camera.projection_matrix_inverse().elements.to_vec());

        previous_size.set(size);
        previous_offset.set(offset);
    });

    // `prePass.getTextureNode( 'velocity' )`, which makes the attachment.
    let _ = pre_pass.texture_node("velocity");
    let velocity_texture = pre_pass.texture_named("velocity");
    let depth_texture = pre_pass.depth_texture();
    // A plain texture node is used since a pass texture node would render the
    // beauty pass before the effect.
    let previous_color = beauty_pass.texture_named("output").plain();
    let previous_depth = pre_pass.previous_depth_texture();

    sample(move |uv| {
        let near_far = &camera_near_far;
        let size = to_const(
            None,
            texture_size(TextureSource::Texture2D(velocity_texture.clone()), int(0)).to(Type::Vec2),
        );
        let texel = to_const(None, uv.mul(size.clone()).to(Type::IVec2));

        // The view-space depth the surface had in the previous frame.
        let previous_view_z = |position: NodeRef| {
            perspective_depth_to_view_z(
                depth_texture_load(&depth_texture, position.clone()),
                near_far.x(),
                near_far.y(),
            )
            .sub(texture_load(&velocity_texture, position).z())
        };

        let velocity = to_const(None, texture_load(&velocity_texture, texel.clone()));
        let depth = to_const(None, depth_texture_load(&depth_texture, texel.clone()));
        let expected_z = to_const(
            None,
            perspective_depth_to_view_z(depth.clone(), near_far.x(), near_far.y())
                .sub(velocity.z()),
        );
        let history_uv = to_const(
            None,
            uv.sub(velocity.xy().mul(vec2(0.5, -0.5)))
                .add(jitter_delta.clone()),
        );

        // The depth slope per pixel, taken from the flatter side so it does
        // not cross silhouettes.
        let flatter = |a: NodeRef, b: NodeRef| a.abs().less_than(b.abs()).select(a, b);
        let neighbor_z =
            |x: f64, y: f64| previous_view_z(texel.add(ivec2(int(x as i64), int(y as i64))));
        let slope = to_const(
            None,
            vec2_join(vec![
                flatter(
                    neighbor_z(1.0, 0.0).sub(expected_z.clone()),
                    expected_z.sub(neighbor_z(-1.0, 0.0)),
                ),
                flatter(
                    neighbor_z(0.0, 1.0).sub(expected_z.clone()),
                    expected_z.sub(neighbor_z(0.0, -1.0)),
                ),
            ]),
        );

        let pixel = to_const(None, history_uv.mul(size.clone()).sub(0.5));
        let base = pixel.floor();
        let fraction = fract(pixel.clone());
        let valid = to_const(
            None,
            history_valid
                .and(is_background_depth(depth.clone()).not())
                .and(all(history_uv.greater_than_equal(0.0)))
                .and(all(history_uv.less_than_equal(1.0))),
        );

        // Allow a small pixel footprint for curved surfaces.
        let pixel_depth = projection_inverse
            .element(1)
            .y()
            .abs()
            .mul(expected_z.abs())
            .mul(3.0)
            .div(size.y());
        let tolerance = to_const(None, max(pixel_depth, float(0.001)));
        let color = to_var(None, vec3(0.0, 0.0, 0.0));
        let support = to_var(None, float(0.0));

        let mut statements = vec![
            update_history.clone(),
            size.clone(),
            texel.clone(),
            velocity.clone(),
            depth.clone(),
            expected_z.clone(),
            history_uv.clone(),
            slope.clone(),
            pixel.clone(),
            valid.clone(),
            tolerance.clone(),
            color.clone(),
            support.clone(),
        ];

        // Validate each bilinear tap so interpolation cannot pull colour
        // across an occlusion edge.
        for y in 0..=1 {
            for x in 0..=1 {
                let offset = || vec2(x as f64, y as f64);
                let tap_uv = to_const(None, base.add(offset()).add(0.5).div(size.clone()));
                let tap_depth =
                    to_const(None, pass_depth_texture_uv(&previous_depth, tap_uv.clone()));
                let tap_view_z = perspective_depth_to_view_z(
                    tap_depth.clone(),
                    previous_near_far.x(),
                    previous_near_far.y(),
                );
                let tap_expected_z =
                    expected_z.add(dot(slope.clone(), offset().sub(fraction.clone())));
                let accepted = is_background_depth(tap_depth.clone()).not().and(
                    tap_view_z
                        .sub(tap_expected_z)
                        .abs()
                        .less_than_equal(tolerance.clone()),
                );
                let weight_x = if x == 0 {
                    fraction.x().one_minus()
                } else {
                    fraction.x()
                };
                let weight_y = if y == 0 {
                    fraction.y().one_minus()
                } else {
                    fraction.y()
                };
                let weight = to_const(None, weight_x.mul(weight_y).mul(accepted.to(Type::F32)));

                statements.extend([
                    tap_uv.clone(),
                    tap_depth,
                    weight.clone(),
                    color.assign(
                        color.add(
                            texture_uv(&previous_color, tap_uv)
                                .rgb()
                                .mul(weight.clone()),
                        ),
                    ),
                    support.assign(support.add(weight)),
                ]);
            }
        }

        block(
            statements,
            valid.select(
                vec4_join(vec![color.div(support.max(1e-6)), support]),
                vec4(0.0, 0.0, 0.0, 0.0),
            ),
        )
    })
}
