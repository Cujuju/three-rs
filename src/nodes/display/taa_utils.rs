//! Port of `three.js/examples/jsm/tsl/utils/TAAUtils.js` — the helpers
//! `TRAANode` and `TAAUNode` share: the 3×3 closest / farthest depth search,
//! AABB clipping and flicker reduction — with the Halton jitter sequence of
//! `examples/jsm/math/Halton.js` and the camera jitter both nodes write out.
//!
//! Three exports them from one module and both nodes import the same
//! functions, so the port keeps one copy too. `clipAABB` carries a layout and
//! becomes a WGSL function; the other two are inline `Fn()`s, expanded in
//! place. The reprojected history depth is in `reprojection.rs`.

use std::cell::Cell;
use std::rc::Rc;

use crate::cameras::PerspectiveCamera;
use crate::math::Matrix4;
use crate::nodes::node::{FnDef, StructLayout, StructMember, TextureSource, Type};
use crate::nodes::tsl::{
    block, by_depth_direction, depth_texture_load, float, if_then, int, luminance, max, shader_fn,
    struct_new, struct_type, texture_size, to_const, to_var, vec2, vec4_join,
};
use crate::nodes::NodeRef;
use crate::renderer::Renderer;
use crate::textures::DepthTexture;

/// `_haltonOffsets.length` — the jitter sequence both nodes cycle through.
pub(crate) const JITTER_COUNT: usize = 32;

/// `haltonSequence( 2, 3, 32 )` — `[ halton( i + 1, 2 ), halton( i + 1, 3 ) ]`.
pub(crate) fn halton_offsets() -> [(f64, f64); JITTER_COUNT] {
    std::array::from_fn(|i| (halton(i as u32 + 1, 2), halton(i as u32 + 1, 3)))
}

/// `Halton.js`' `halton( index, base )`, in the same operation order so the
/// doubles are the same bits.
fn halton(mut index: u32, base: u32) -> f64 {
    let mut fraction = 1.0;
    let mut result = 0.0;
    while index > 0 {
        fraction /= base as f64;
        result += fraction * (index % base) as f64;
        index /= base;
    }
    result
}

/// `setViewOffset()` / `clearViewOffset()` of both nodes: a sub-pixel offset
/// multiplied into the camera's projection matrix for the length of a frame.
pub(crate) struct Jitter {
    /// `this._jitterIndex`.
    index: Cell<usize>,
    /// `this._originalProjectionMatrix`, `Some` while
    /// `this._viewOffsetEnabled`.
    original_projection_matrix: Cell<Option<Matrix4>>,
    /// Whether the "before" hook has yet to see its first frame.
    first_frame: Cell<bool>,
}

impl Jitter {
    pub(crate) fn new() -> Self {
        Self {
            index: Cell::new(0),
            original_projection_matrix: Cell::new(None),
            first_frame: Cell::new(true),
        }
    }

    /// Whether this is the pipeline's first frame, which three renders
    /// unjittered: it registers the `OnBeforeRenderPipeline` callback while
    /// the pipeline's output is first built, inside the first
    /// `renderPipeline.render()`, after that frame's "before" callbacks have
    /// run. The port installs its hooks up front, so the hook asks. The
    /// "after" callback does run that frame, and finds no offset to clear.
    pub(crate) fn skip_first_frame(&self) -> bool {
        self.first_frame.replace(false)
    }

    /// `setViewOffset( width, height )`: save the unjittered projection
    /// matrix, give it to the velocity attachment, and shift the camera's by
    /// the sequence's next offset. Returns that offset, in pixels.
    pub(crate) fn set_view_offset(
        &self,
        renderer: &mut Renderer,
        camera: &mut PerspectiveCamera,
        width: u32,
        height: u32,
    ) -> (f64, f64) {
        self.original_projection_matrix
            .set(Some(camera.projection_matrix));
        renderer.set_velocity_projection_matrix(Some(camera.projection_matrix));

        let (halton_x, halton_y) = halton_offsets()[self.index.get()];
        let (jitter_x, jitter_y) = (halton_x - 0.5, halton_y - 0.5);

        let mut jitter_matrix = Matrix4::identity();
        jitter_matrix.make_translation(
            -2.0 * jitter_x / width as f64,
            2.0 * jitter_y / height as f64,
            0.0,
        );
        camera.projection_matrix.premultiply(&jitter_matrix);
        camera.projection_matrix_inverse = camera.projection_matrix;
        camera.projection_matrix_inverse.invert();
        (jitter_x, jitter_y)
    }

    /// `clearViewOffset()`: put the projection matrix back and advance the
    /// sequence. Nothing happens, the sequence included, when no offset was
    /// set.
    pub(crate) fn clear_view_offset(
        &self,
        renderer: &mut Renderer,
        camera: &mut PerspectiveCamera,
    ) {
        let Some(original) = self.original_projection_matrix.take() else {
            return;
        };
        camera.projection_matrix = original;
        camera.projection_matrix_inverse = original;
        camera.projection_matrix_inverse.invert();
        renderer.set_velocity_projection_matrix(None);
        self.index.set((self.index.get() + 1) % JITTER_COUNT);
    }
}

/// `struct( { closestDepth: 'float', closestPositionTexel: 'vec2',
/// farthestDepth: 'float' } )` — `currentDepthStruct`. Three names an
/// anonymous struct after its order of creation, and on both the TRAA and the
/// TAAU page it is the first: `StructType0`.
pub(crate) fn current_depth_struct() -> Rc<StructLayout> {
    struct_type(
        "StructType0",
        vec![
            StructMember::new("closestDepth", Type::F32),
            StructMember::new("closestPositionTexel", Type::Vec2),
            StructMember::new("farthestDepth", Type::F32),
        ],
    )
}

/// `TAAUtils.sampleCurrentDepth( depthNode, positionTexel, cameraNearFar )`:
/// the closest and farthest depth of the 3×3 neighbourhood, and where the
/// closest one is. Three unrolls the two JS loops, x outer. The loads are
/// clamped, since one can read outside the image at the viewport edges.
pub(crate) fn sample_current_depth(
    depth: &DepthTexture,
    position_texel: &NodeRef,
    layout: &Rc<StructLayout>,
) -> NodeRef {
    let closest_depth = to_var(None, float(2.0));
    let closest_position_texel = to_var(None, vec2(0.0, 0.0));
    let farthest_depth = to_var(None, float(-1.0));
    let max_texel = to_const(
        None,
        texture_size(TextureSource::Depth(depth.clone()), int(0))
            .to(Type::Vec2)
            .sub(1.0),
    );
    let mut statements = vec![
        closest_depth.clone(),
        closest_position_texel.clone(),
        farthest_depth.clone(),
        max_texel.clone(),
    ];
    for x in -1..=1 {
        for y in -1..=1 {
            let neighbor = to_const(
                None,
                position_texel
                    .add(vec2(x as f64, y as f64))
                    .clamp(vec2(0.0, 0.0), max_texel.clone()),
            );
            let depth = {
                let load = depth_texture_load(depth, neighbor.clone());
                to_const(
                    None,
                    by_depth_direction(Type::F32, move |reversed| {
                        if reversed {
                            load.one_minus()
                        } else {
                            load.clone()
                        }
                    }),
                )
            };
            statements.push(neighbor.clone());
            statements.push(depth.clone());
            statements.push(if_then(
                depth.less_than(closest_depth.clone()),
                vec![
                    closest_depth.assign(depth.clone()),
                    closest_position_texel.assign(neighbor),
                ],
            ));
            statements.push(if_then(
                depth.greater_than(farthest_depth.clone()),
                vec![farthest_depth.assign(depth)],
            ));
        }
    }
    block(
        statements,
        struct_new(
            layout,
            vec![closest_depth, closest_position_texel, farthest_depth],
        ),
    )
}

/// `TAAUtils.clipAABB( currentColor, historyColor, minColor, maxColor )`.
pub(crate) fn clip_aabb() -> Rc<FnDef> {
    shader_fn(
        Some("clipAABB"),
        vec![
            ("currentColor", Type::Vec4),
            ("historyColor", Type::Vec4),
            ("minColor", Type::Vec4),
            ("maxColor", Type::Vec4),
        ],
        Type::Vec4,
        |args| {
            let (current_color, history_color, min_color, max_color) =
                (&args[0], &args[1], &args[2], &args[3]);
            let p_clip = to_const(None, max_color.rgb().add(min_color.rgb()).mul(0.5));
            let e_clip = to_const(
                None,
                max_color.rgb().sub(min_color.rgb()).mul(0.5).add(1e-7),
            );
            let v_clip = to_const(
                None,
                history_color.sub(vec4_join(vec![p_clip.clone(), current_color.w()])),
            );
            let v_unit = to_const(None, v_clip.xyz().div(e_clip));
            let abs_unit = to_const(None, v_unit.abs());
            let max_unit = to_const(None, max(max(abs_unit.x(), abs_unit.y()), abs_unit.z()));
            max_unit.greater_than(1.0).select(
                vec4_join(vec![p_clip, current_color.w()]).add(v_clip.div(max_unit.clone())),
                history_color.clone(),
            )
        },
    )
}

/// `TAAUtils.flickerReduction( currentColor, historyColor, currentWeight )`:
/// blend in a tone-compressed space, each side weighted down by its
/// luminance. Without a layout, so it is expanded in place.
pub(crate) fn flicker_reduction(
    current_color: &NodeRef,
    history_color: &NodeRef,
    current_weight: &NodeRef,
) -> NodeRef {
    let compress = |color: &NodeRef| {
        to_const(
            None,
            color.mul(float(1.0).div(max(max(color.x(), color.y()), color.z()).add(1.0))),
        )
    };
    let compressed_current = compress(current_color);
    let compressed_history = compress(history_color);

    let luminance_current = to_const(None, luminance(compressed_current.rgb()));
    let luminance_history = to_const(None, luminance(compressed_history.rgb()));

    let weight_current = to_const(None, current_weight.div(luminance_current.add(1.0)));
    let weight_history = to_const(
        None,
        current_weight.one_minus().div(luminance_history.add(1.0)),
    );

    let output = current_color
        .mul(weight_current.clone())
        .add(history_color.mul(weight_history.clone()))
        .div(max(weight_current.add(weight_history.clone()), 0.00001));
    block(
        vec![
            compressed_current,
            compressed_history,
            luminance_current,
            luminance_history,
            weight_current,
            weight_history,
        ],
        output,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `haltonSequence( 2, 3, 32 )`'s first entries, as JS computes them.
    #[test]
    fn halton_offsets_match_three() {
        let offsets = halton_offsets();
        assert_eq!(offsets[0], (0.5, 1.0 / 3.0));
        assert_eq!(offsets[1], (0.25, 2.0 / 3.0));
        assert_eq!(offsets[2], (0.75, 1.0 / 9.0));
        assert_eq!(offsets[31].0, 1.0 / 64.0);
    }
}
