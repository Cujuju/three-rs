//! Port of `three.js/examples/jsm/tsl/display/GaussianBlurNode.js` — a
//! separable Gaussian blur in two full-screen passes.
//!
//! `gaussianBlur( node, directionNode, sigma, options )` owns two render
//! targets. [`GaussianBlurNode::render`] (three's `updateBefore`) draws the
//! horizontal pass from the input into `horizontal`, then the vertical pass
//! from `horizontal` into `vertical`, and [`GaussianBlurNode::node`] samples
//! `vertical` for the graph downstream.
//!
//! The ownership divergences are `BloomNode`'s (see `bloom.rs` and
//! `docs/postprocessing.md`): the application calls `render` before it draws
//! whatever reads [`GaussianBlurNode::node`], and the two quad materials are
//! built in the constructor instead of in a setup pass.

use crate::materials::MeshBasicNodeMaterial;
use crate::nodes::node::{SettableValue, Type};
use crate::nodes::tsl::{
    block, float, premultiply_alpha, texture_uv, to_const, to_var, uniform_settable,
    unpremultiply_alpha, uv, vec2,
};
use crate::nodes::NodeRef;
use crate::objects::QuadMesh;
use crate::renderer::{RenderTarget, RenderTargetOptions, Renderer};
use crate::textures::{Texture, TextureFilter, TextureType};

/// `gaussianBlur( node, directionNode, sigma, options )`' `options` object.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct GaussianBlurOptions {
    /// `options.premultipliedAlpha` — blur premultiplied colours and
    /// un-premultiply the sum, so transparent texels do not bleed their
    /// (meaningless) colour into their neighbours.
    pub premultiplied_alpha: bool,
    /// `options.resolutionScale` — the size of the two targets relative to
    /// the input texture.
    pub resolution_scale: f64,
}

impl Default for GaussianBlurOptions {
    /// `options.premultipliedAlpha || false`, `options.resolutionScale || 1`.
    fn default() -> Self {
        Self {
            premultiplied_alpha: false,
            resolution_scale: 1.0,
        }
    }
}

/// `new GaussianBlurNode( textureNode, directionNode, sigma, options )`.
pub struct GaussianBlurNode {
    /// `this.textureNode.value` — the texture blurred.
    map: Texture,
    /// `this._horizontalRT`.
    horizontal: RenderTarget,
    /// `this._verticalRT`.
    vertical: RenderTarget,
    /// `this._hMaterial`'s quad.
    horizontal_quad: QuadMesh,
    /// `this._vMaterial`'s quad.
    vertical_quad: QuadMesh,
    /// `this._invSize`, shared by both passes.
    inv_size: SettableValue,
    /// `this._textureNode` — `passTexture( this, this._verticalRT.texture )`.
    node: NodeRef,
    /// `this.sigma`.
    sigma: u32,
    /// `this.resolutionScale`.
    resolution_scale: f64,
}

/// `gaussianBlur( node, directionNode, sigma, options )`.
///
/// Three.js takes a node and runs it through `convertToTexture()`; the port
/// takes the texture, as [`radial_blur`](super::radial_blur) does, and the
/// caller converts first (`convert_to_texture( node ).texture()`) — the
/// `RttNode` needs its own `render` call, so the caller has to hold it anyway.
///
/// `direction` is `directionNode`: `None` is three's `null`, which becomes
/// `vec2( 1 )`. `None` is also the literal `1`, which three treats alike: both
/// step one texel at a time, so the pass may merge its taps
/// (`can_merge_taps`), where a node — even `vec2( 1 )` — may not.
///
/// `sigma` is a whole number of texels, as in every three.js
/// call site: it sets the kernel size `3 + 2σ`, a JS loop bound.
pub fn gaussian_blur(
    map: &Texture,
    direction: Option<NodeRef>,
    sigma: u32,
    options: GaussianBlurOptions,
) -> GaussianBlurNode {
    GaussianBlurNode::new(map, direction, sigma, options)
}

/// `GaussianBlurNode._getCoefficients( kernelRadius )`: `exp( -0.5 i² / σ² )`
/// for `σ = kernelRadius / 3`, normalised so the centre tap plus both sides of
/// every other tap sum to one.
fn coefficients(kernel_radius: u32) -> Vec<f64> {
    let sigma = kernel_radius as f64 / 3.0;
    let mut coefficients = vec![1.0];
    let mut sum = 1.0;
    for i in 1..kernel_radius {
        let i = i as f64;
        let w = (-0.5 * i * i / (sigma * sigma)).exp();
        coefficients.push(w);
        sum += 2.0 * w;
    }
    coefficients.into_iter().map(|c| c / sum).collect()
}

/// `GaussianBlurNode._canMergeTaps( texture )`: whether two adjacent taps can
/// be one bilinear fetch of `map`. Only for taps one texel apart, of a map the
/// sampler filters linearly, and not with premultiplied alpha, because the
/// lerp runs before the multiply.
fn can_merge_taps(map: &Texture, texel_step: bool, options: GaussianBlurOptions) -> bool {
    let is_float = matches!(
        map.format(),
        wgpu::TextureFormat::R32Float
            | wgpu::TextureFormat::Rg32Float
            | wgpu::TextureFormat::Rgba32Float
    );
    texel_step
        && options.resolution_scale == 1.0
        && !options.premultiplied_alpha
        && map.borrow().mag_filter == TextureFilter::Linear
        && !is_float
}

/// `GaussianBlurNode._getTaps( coefficients, merge )`: the `( offset, weight )`
/// of each tap on one side of the kernel. A merged tap sits between its two
/// texels, at the offset whose bilinear lerp weighs them as the kernel does.
fn taps(coefficients: &[f64], merge: bool) -> Vec<(f64, f64)> {
    let mut taps = Vec::new();
    let mut i = 1;
    while i < coefficients.len() {
        let mut offset = i as f64;
        let mut weight = coefficients[i];
        if merge && i + 1 < coefficients.len() {
            i += 1;
            let next = coefficients[i];
            weight += next;
            offset += next / weight;
        }
        taps.push((offset, weight));
        i += 1;
    }
    taps
}

/// `GaussianBlurNode.setSize()`: `Math.max( Math.round( size * scale ), 1 )`.
/// Rounding, not the floor `BloomNode` and `RTTNode` use.
fn scaled_size(size: u32, resolution_scale: f64) -> u32 {
    ((size as f64 * resolution_scale).round() as u32).max(1)
}

/// The texture type a target has to take to match `map` — three's
/// `this._horizontalRT.texture.type = map.type`. Only the type follows the
/// input: the targets stay RGBA, so `DepthOfFieldNode`'s red `HalfFloat` CoC
/// is blurred into an RGBA `HalfFloat` pair.
fn texture_type_of(map: &Texture) -> TextureType {
    match map.format() {
        wgpu::TextureFormat::Rgba16Float
        | wgpu::TextureFormat::Rg16Float
        | wgpu::TextureFormat::R16Float => TextureType::HalfFloat,
        wgpu::TextureFormat::Rgba32Float
        | wgpu::TextureFormat::Rg32Float
        | wgpu::TextureFormat::R32Float => TextureType::Float,
        _ => TextureType::UnsignedByte,
    }
}

impl GaussianBlurNode {
    /// `new GaussianBlurNode( node, directionNode, sigma )`.
    pub fn new(
        map: &Texture,
        direction: Option<NodeRef>,
        sigma: u32,
        options: GaussianBlurOptions,
    ) -> Self {
        // `new RenderTarget( 1, 1, { depthBuffer: false } )`, whose texture
        // type `updateBefore()` then sets to the input's every frame. The
        // port's target fixes its colour format at construction, so the type
        // is taken from the input here; nothing in three.js changes a blurred
        // texture's type after the first frame.
        let target = || {
            RenderTarget::new_with_options(
                1,
                1,
                RenderTargetOptions {
                    texture_type: texture_type_of(map),
                    samples: 0,
                    depth_buffer: false,
                    min_filter: TextureFilter::Linear,
                    mag_filter: TextureFilter::Linear,
                },
            )
            .expect("three-rs: a gaussian blur target is a colour type")
        };
        let horizontal = target();
        let vertical = target();

        let (inv_size_node, inv_size) = uniform_settable(Type::Vec2, vec![0.0, 0.0]);
        // `this.directionNode === null || this.directionNode === 1`.
        let texel_step = direction.is_none();
        // `vec2( this.directionNode || 1 )`.
        let direction = match direction {
            Some(direction) => direction.to(Type::Vec2),
            None => vec2(1.0, 1.0),
        };

        let coefficients = coefficients(3 + 2 * sigma);
        let blur = |map: &Texture, pass_direction: NodeRef, name: &'static str| {
            let mut material = MeshBasicNodeMaterial::new();
            material.name = name;
            material.fragment_node = Some(Self::blur(
                map,
                direction.clone(),
                pass_direction,
                inv_size_node.clone(),
                &taps(&coefficients, can_merge_taps(map, texel_step, options)),
                coefficients[0],
                options.premultiplied_alpha,
            ));
            QuadMesh::new(material)
        };
        let horizontal_quad = blur(map, vec2(1.0, 0.0), "Gaussian_blur_horizontal");
        let vertical_quad = blur(
            &horizontal.texture(),
            vec2(0.0, 1.0),
            "Gaussian_blur_vertical",
        );

        // `passTexture( this, this._verticalRT.texture )`, with the input's
        // `uvNode` — `uv()` for every texture the port hands in — wrapped in
        // the var three's `TempNode` promotion gives a node read more than
        // once.
        let node = to_var(None, texture_uv(&vertical.texture(), uv()));

        Self {
            map: map.clone(),
            horizontal,
            vertical,
            horizontal_quad,
            vertical_quad,
            inv_size,
            node,
            sigma,
            resolution_scale: options.resolution_scale,
        }
    }

    /// The `blur` `Fn` of `GaussianBlurNode.setup()`, inlined: the kernel is
    /// unrolled by a JS `for` loop over `_getTaps()`, so every tap is its own statement with
    /// its own literal weight.
    fn blur(
        map: &Texture,
        direction: NodeRef,
        pass_direction: NodeRef,
        inv_size: NodeRef,
        taps: &[(f64, f64)],
        centre: f64,
        premultiplied_alpha: bool,
    ) -> NodeRef {
        let uv_node = uv();
        let sample = |coord: NodeRef| {
            let texel = texture_uv(map, coord);
            if premultiplied_alpha {
                premultiply_alpha(texel)
            } else {
                texel
            }
        };

        // `const uvStep = directionNode.mul( passDirection ).mul( this._invSize )`,
        // read by every tap.
        let uv_step = to_const(None, direction.mul(pass_direction).mul(inv_size));

        // `vec4( sampleTexture( uvNode ).mul( … ) ).toVar()`: a no-op for an
        // RGBA input, a splat for a red one (`DepthOfFieldNode`'s CoC), whose
        // taps are `float`s.
        let diffuse_sum = to_var(
            None,
            sample(uv_node.clone()).mul(float(centre)).to(Type::Vec4),
        );
        let mut statements = vec![diffuse_sum.clone()];
        for &(offset, weight) in taps {
            // `uvStep.mul( offset ).toVar()`.
            let uv_offset = to_var(None, uv_step.clone().mul(float(offset)));
            let sample1 = sample(uv_node.clone().add(uv_offset.clone()));
            let sample2 = sample(uv_node.clone().sub(uv_offset));
            statements.push(diffuse_sum.add_assign(sample1.add(sample2).mul(float(weight))));
        }

        let result = if premultiplied_alpha {
            unpremultiply_alpha(diffuse_sum)
        } else {
            diffuse_sum
        };
        block(statements, result)
    }

    /// `gaussianBlurNode.getTextureNode()` — the blurred texture, for the
    /// graph downstream.
    pub fn node(&self) -> NodeRef {
        self.node.clone()
    }

    /// `this._verticalRT.texture`.
    pub fn texture(&self) -> Texture {
        self.vertical.texture()
    }

    /// `this.sigma`.
    pub fn sigma(&self) -> u32 {
        self.sigma
    }

    /// The two quad materials, horizontal first — for `examples/dump_wgsl.rs`.
    #[doc(hidden)]
    pub fn quad_materials(&self) -> Vec<&MeshBasicNodeMaterial> {
        vec![&self.horizontal_quad.material, &self.vertical_quad.material]
    }

    /// `GaussianBlurNode.setSize( width, height )`.
    pub fn set_size(&self, width: u32, height: u32) {
        let width = scaled_size(width, self.resolution_scale);
        let height = scaled_size(height, self.resolution_scale);
        self.inv_size
            .set(vec![1.0 / width as f64, 1.0 / height as f64]);
        self.horizontal.set_size(width, height);
        self.vertical.set_size(width, height);
    }

    /// `GaussianBlurNode.updateBefore( frame )`: size the targets from the
    /// input (`map.image.width / height`), then the two passes, with the
    /// renderer's state reset around them.
    ///
    /// The input's own update-before runs first, if a node renders it, so
    /// that a target sized from the drawing buffer (an `RttNode`, a display
    /// node) has this frame's size before the blur reads it — on the first
    /// frame it would otherwise still be 1×1.
    pub fn render(&self, renderer: &mut Renderer) {
        renderer.update_texture_source(self.map.id());

        let mut renderer = renderer.reset_state();

        let (width, height) = self.map.size();
        self.set_size(width, height);

        renderer.set_render_target(Some(self.horizontal.clone()));
        renderer.render_quad(&self.horizontal_quad);

        renderer.set_render_target(Some(self.vertical.clone()));
        renderer.render_quad(&self.vertical_quad);

        drop(renderer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `webgpu_procedural_texture`'s `gaussianBlur( …, 20 )`: a 43-tap
    /// kernel, whose weights `dump/m02` bakes as literals.
    #[test]
    fn sigma_20_matches_the_dumped_coefficients() {
        let c = coefficients(3 + 2 * 20);
        assert_eq!(c.len(), 43);
        assert_eq!(c[0], 0.027917486897724192);
        assert_eq!(c[1], 0.027849625383014897);
        assert_eq!(c[2], 0.027647028978021935);
        assert_eq!(c[42], 0.0003814108419989991);
    }

    /// `webgpu_postprocessing_dof`'s `gaussianBlur( _CoCTextureNode, 1, 2 )`:
    /// the three merged taps three's dump (`m05`) bakes as literals.
    #[test]
    fn a_texel_step_merges_adjacent_taps() {
        let c = coefficients(3 + 2 * 2);
        assert_eq!(
            taps(&c, true),
            [
                (1.4315548513058078, 0.2757635697934845),
                (3.3446009642287344, 0.1147218552926702),
                (5.266939913556408, 0.023597467269523827),
            ]
        );
        assert_eq!(taps(&c, false).len(), 6);
        assert_eq!(taps(&c, false)[0], (1.0, c[1]));
        // An odd number of taps leaves the last one on its own texel.
        assert_eq!(taps(&c[..4], true)[1], (3.0, c[3]));
    }

    #[test]
    fn taps_merge_only_over_a_filtered_unscaled_texel_step() {
        let map = Texture::render_target(4, 4, wgpu::TextureFormat::Rgba16Float);
        let options = GaussianBlurOptions::default();
        assert!(can_merge_taps(&map, true, options));
        assert!(!can_merge_taps(&map, false, options));
        let half = GaussianBlurOptions {
            resolution_scale: 0.5,
            ..options
        };
        assert!(!can_merge_taps(&map, true, half));
        let premultiplied = GaussianBlurOptions {
            premultiplied_alpha: true,
            ..options
        };
        assert!(!can_merge_taps(&map, true, premultiplied));
        map.set_mag_filter(TextureFilter::Nearest);
        assert!(!can_merge_taps(&map, true, options));
        let float = Texture::render_target(4, 4, wgpu::TextureFormat::Rgba32Float);
        float.set_mag_filter(TextureFilter::Linear);
        assert!(!can_merge_taps(&float, true, options));
    }

    #[test]
    fn set_size_rounds_and_clamps_to_one() {
        assert_eq!(scaled_size(512, 1.0), 512);
        assert_eq!(scaled_size(5, 0.5), 3);
        assert_eq!(scaled_size(1, 0.25), 1);
    }
}
