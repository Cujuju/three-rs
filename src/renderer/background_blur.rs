//! Port of `three.js/src/renderers/common/extras/BackgroundBlurGenerator.js`
//! and of the state of `three.js/src/nodes/utils/BackgroundBlurNode.js`: the
//! angular Gaussian blur behind `Scene.backgroundBlurriness`.
//!
//! A background that is a raw cube or equirectangular texture is captured into
//! a mipmapped cube, blurred once into a small one (16 to 256 texels a face,
//! by how wide the blur is) and read back with a cubic filter
//! ([`cube_texture_bicubic`](crate::nodes::tsl::cube_texture_bicubic)). A
//! background that already is a PMREM is not: it is read at a roughness, as
//! before.
//!
//! **What this port does differently.**
//!
//! * The generator keeps no handle on the texture it blurred: the copy
//!   material goes after each bake ([`CubeMapGenerator::release_source`]), so
//!   the renderer never outlives a user's texture. Three's frees a texture on
//!   `dispose()`, not on the last reference.
//! * The blur material reads its source target through a node that holds it, so
//!   it is rebuilt when the target is reallocated (256 to 512 or back).
//! * [`BackgroundBlur`] is owned by the renderer, one per scene, and
//!   [`BackgroundBlur::update`] is called where the skybox is built; a node
//!   here has no `updateBefore()` that could reach the renderer. Three swaps
//!   the cube under one texture node, here another target size is another
//!   colour node and program.

use std::collections::HashMap;

use crate::core::WeakObjectRef;
use crate::error::Error;
use crate::materials::MeshBasicNodeMaterial;
use crate::nodes::node::{SettableValue, Type};
use crate::nodes::tsl::*;
use crate::nodes::NodeRef;
use crate::objects::Scene;
use crate::textures::{CubeTexture, Image, TextureOwner, TextureType};

use super::cube_map_generator::{cube_material, CubeMapGenerator, CubeMapSource};
use crate::math::math_utils::floor_power_of_two;

/// `MAX_SIZE` — the largest face size of a blurred environment.
const MAX_SIZE: u32 = 256;
/// `MIN_SOURCE_SIZE` / `MAX_SOURCE_SIZE` — the face sizes the environment is
/// captured at, depending on its resolution.
const MIN_SOURCE_SIZE: u32 = 256;
const MAX_SOURCE_SIZE: u32 = 512;

/// What `fromTexture()` works out from the blurriness alone.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Kernel {
    /// The face size of the result.
    size: u32,
    /// The face size of the source level the taps start from.
    source_size: u32,
    /// `bakeSigma` — the blur's standard deviation in radians, less what the
    /// source's interpolation and the cubic read add.
    bake_sigma: f64,
    /// Taps to each side, in source texels: four sigma, or zero for the wide
    /// blur that sums the whole source.
    radius: u32,
}

impl Kernel {
    fn new(blurriness: f64) -> Self {
        // One ninth of blurriness is a sigma of 0.9 degrees, and every
        // further ninth doubles it.
        let t = blurriness * 9.0 - 1.0;
        let sigma = if t < 0.0 {
            (t + 1.0).max(0.0)
        } else {
            2f64.powf(t)
        } / 64.0;

        // The result shrinks as the blur widens, so that sigma measures 1.5
        // to 3 of its texels. `6 / 0` is infinite in JS too, and clamps.
        let size =
            (floor_power_of_two((6.0 / sigma).min(MAX_SIZE as f64)) as u32).clamp(16, MAX_SIZE);

        // The source is read at twice the resolution of the result, and no
        // finer than the smallest capture.
        let source_size = (2 * size).min(MIN_SOURCE_SIZE);
        let spacing = 2.0 / source_size as f64;
        let texel = 2.0 / size as f64;

        // Remove the variance added by source interpolation and cubic
        // reconstruction.
        let bake_sigma = (sigma * sigma - texel * texel / 3.0 - spacing * spacing / 6.0)
            .max(0.0)
            .sqrt()
            .max(0.25 * texel);

        Self {
            size,
            source_size,
            bake_sigma,
            radius: if size > 16 {
                (4.0 * bake_sigma / spacing).ceil() as u32
            } else {
                0
            },
        }
    }
}

/// `_getSourceTarget()`'s face size: where the copy reads every texel. The
/// four samples it takes per texel resolve an equirectangular map of twice the
/// size.
fn capture_size(source: &CubeMapSource) -> u32 {
    let detail = match source {
        CubeMapSource::Cube(cube) => cube.size().0 as f64,
        CubeMapSource::Equirectangular(texture) => texture.size().0 as f64 / 8.0,
    };
    (floor_power_of_two(detail) as u32).clamp(MIN_SOURCE_SIZE, MAX_SOURCE_SIZE)
}

/// `_getBlurMaterial()` and its uniforms, built against one source target.
struct BlurMaterial {
    material: MeshBasicNodeMaterial,
    falloff: SettableValue,
    level: SettableValue,
    source_size: SettableValue,
    radius: SettableValue,
}

impl BlurMaterial {
    fn new(env_map: &CubeTexture) -> Self {
        let (falloff, falloff_value) = uniform_settable(Type::F32, vec![0.0]);
        let (level, level_value) = uniform_settable(Type::F32, vec![0.0]);
        let (source_size, source_size_value) = uniform_settable(Type::I32, vec![0.0]);
        let (radius, radius_value) = uniform_settable(Type::I32, vec![0.0]);
        Self {
            material: cube_material(
                "Background Blur / Gaussian",
                gaussian(env_map, falloff, level, source_size, radius),
            ),
            falloff: falloff_value,
            level: level_value,
            source_size: source_size_value,
            radius: radius_value,
        }
    }
}

/// The fragment of `Background Blur / Gaussian`.
fn gaussian(
    env_map: &CubeTexture,
    falloff: NodeRef,
    level: NodeRef,
    source_size: NodeRef,
    radius: NodeRef,
) -> NodeRef {
    let direction = position_world_direction();
    let spacing = to_var(None, float(2.0).div(source_size.to(Type::F32)));
    let color = to_var(None, vec3(0.0, 0.0, 0.0));
    let weight_sum = to_var(None, float(0.0));

    // The texels of a cube map get smaller towards the edges of a face. Taps
    // read a coarser level there, so that they do not skip texels.
    let sample_source = |tap: &NodeRef| {
        let a = to_var(None, abs(tap.clone()));
        let m = to_var(None, a.x().max(a.y()).max(a.z()));
        let lod = m
            .less_than(float(1.0))
            .select(level.sub(log2(m.clone()).mul(float(2.0))), level.clone());
        cube_texture_level(env_map, tap.clone(), lod).xyz()
    };
    let gauss = |theta: &NodeRef| exp(falloff.mul(theta.mul(theta.clone())));

    let narrow = {
        let up = abs(direction.z())
            .less_than(float(0.999))
            .select(vec3(0.0, 0.0, 1.0), vec3(1.0, 0.0, 0.0));
        let tangent = to_var(None, cross(up, direction.clone()).normalize());
        let bitangent = to_var(None, cross(direction.clone(), tangent.clone()));

        // Weight tangent-plane taps by angular Gaussian and solid angle.
        // Uniform bounds prevent loop unrolling.
        let radius2 = to_var(None, radius.mul(radius.clone()));

        let rows = loop_options("i", Type::I32, radius.negate(), radius.clone(), "<=", |i| {
            let j_max = to_var(
                None,
                sqrt(radius2.sub(i.mul(i.clone())).to(Type::F32).add(float(0.5))).to(Type::I32),
            );
            let ox = to_var(None, i.to(Type::F32).mul(spacing.clone()));
            let row = to_var(None, direction.add(tangent.mul(ox.clone())));

            let taps = loop_options("j", Type::I32, int(0), j_max.clone(), "<=", |j| {
                let oy = to_var(None, j.to(Type::F32).mul(spacing.clone()));
                let r2 = to_var(None, ox.mul(ox.clone()).add(oy.mul(oy.clone())));

                let theta = to_var(None, sqrt(r2.clone()).atan());
                let inv_r = to_var(None, inverse_sqrt(r2.add(float(1.0))));
                let weight = to_var(
                    None,
                    gauss(&theta).mul(inv_r.mul(inv_r.clone()).mul(inv_r.clone())),
                );
                let dy = to_var(None, bitangent.mul(oy.clone()));

                let tap = to_var(None, row.add(dy.clone()));
                // Mirrored taps share Gaussian and solid angle weights.
                let mirrored_tap = to_var(None, row.sub(dy.clone()));

                vec![
                    oy,
                    r2,
                    theta,
                    inv_r,
                    weight.clone(),
                    dy,
                    tap.clone(),
                    color.add_assign(sample_source(&tap).mul(weight.clone())),
                    weight_sum.add_assign(weight.clone()),
                    if_then(
                        j.greater_than(int(0)),
                        vec![
                            mirrored_tap.clone(),
                            color.add_assign(sample_source(&mirrored_tap).mul(weight.clone())),
                            weight_sum.add_assign(weight),
                        ],
                    ),
                ]
            });
            vec![j_max, ox, row, taps]
        });
        vec![tangent, bitangent, radius2.clone(), rows]
    };

    // Wide blurs pair every texel of the source with its antipode.
    let wide = loop_n("i", int(3), |axis| {
        vec![loop_n("j", source_size.clone(), |y| {
            vec![loop_n("k", source_size.clone(), |x| {
                let st = to_var(
                    None,
                    vec2_join(vec![x.to(Type::F32), y.to(Type::F32)])
                        .add(float(0.5))
                        .mul(spacing.clone())
                        .sub(float(1.0)),
                );
                let d = to_var(
                    None,
                    axis.equal(int(0)).select(
                        vec3_join(vec![float(1.0), st.clone()]),
                        axis.equal(int(1)).select(
                            vec3_join(vec![st.x(), float(1.0), st.y()]),
                            vec3_join(vec![st.clone(), float(1.0)]),
                        ),
                    ),
                );
                let r2 = to_var(None, dot(d.clone(), d.clone()));
                let solid_angle = to_var(None, inverse_sqrt(r2.mul(r2.clone()).mul(r2.clone())));

                let theta = to_var(
                    None,
                    dot(direction.clone(), d.mul(inverse_sqrt(r2.clone())))
                        .clamp(float(-1.0), float(1.0))
                        .acos(),
                );
                let weight = to_var(None, gauss(&theta).mul(solid_angle.clone()));
                let tap = |d: NodeRef| {
                    color.add_assign(
                        cube_texture_level(env_map, d, level.clone())
                            .xyz()
                            .mul(weight.clone()),
                    )
                };

                vec![
                    st,
                    d.clone(),
                    r2,
                    solid_angle.clone(),
                    theta.clone(),
                    weight.clone(),
                    tap(d.clone()),
                    weight_sum.add_assign(weight.clone()),
                    theta.assign(float(std::f64::consts::PI).sub(theta.clone())),
                    weight.assign(gauss(&theta).mul(solid_angle)),
                    tap(d.negate()),
                    weight_sum.add_assign(weight.clone()),
                ]
            })]
        })]
    });

    block(
        vec![
            spacing.clone(),
            color.clone(),
            weight_sum.clone(),
            if_else(radius.greater_than(int(0)), narrow, vec![wide]),
        ],
        vec4_join(vec![color.div(weight_sum), float(1.0)]),
    )
}

/// `new BackgroundBlurGenerator( renderer )`.
pub(crate) struct BackgroundBlurGenerator {
    /// `this._cubeMapGenerator`.
    cube_maps: CubeMapGenerator,
    /// `this._sourceTarget`, `this._blurMaterial`, which reads it, and that
    /// material's box ([`CubeMapGenerator::box_scene`]).
    source: Option<(CubeTexture, BlurMaterial, Scene)>,
}

impl BackgroundBlurGenerator {
    pub fn new() -> Self {
        Self {
            cube_maps: CubeMapGenerator::new(
                "Background Blur / Cube Map",
                "Background Blur / Equirect",
            ),
            source: None,
        }
    }

    /// `fromTexture( texture, blurriness, renderTarget )`. `target` is a
    /// previous result to reuse; another one comes back when the blur needs
    /// another size.
    #[allow(clippy::wrong_self_convention)] // three's `fromTexture`, kept by name
    fn from_texture(
        &mut self,
        renderer: &mut super::Renderer,
        source: &CubeMapSource,
        blurriness: f64,
        target: Option<CubeTexture>,
    ) -> Result<CubeTexture, Error> {
        let kernel = Kernel::new(blurriness);
        let target = target
            .filter(|target| target.size().0 == kernel.size)
            .unwrap_or_else(|| CubeTexture::render_target(kernel.size, TextureType::HalfFloat));

        let capture = capture_size(source);
        if self.source.as_ref().map(|(cube, ..)| cube.size().0) != Some(capture) {
            let cube = CubeTexture::pmrem_render_target(capture, None);
            let blur = BlurMaterial::new(&cube);
            let scene = self.cube_maps.box_scene(blur.material.clone());
            self.source = Some((cube, blur, scene));
        }
        let (cube, blur, scene) = self
            .source
            .as_mut()
            .expect("three-rs: the source target was just allocated");

        self.cube_maps.from_texture(renderer, source, cube)?;
        self.cube_maps.release_source();

        let sigma = kernel.bake_sigma;
        blur.falloff.set(vec![-0.5 / (sigma * sigma)]);
        blur.level
            .set(vec![(capture as f64 / kernel.source_size as f64).log2()]);
        blur.source_size.set(vec![kernel.source_size as f64]);
        blur.radius.set(vec![kernel.radius as f64]);

        self.cube_maps.render(renderer, &target, 0, scene)?;
        Ok(target)
    }
}

/// `new BackgroundBlurNode()` — the current bake and what it was made from.
pub(crate) struct BackgroundBlur {
    /// `this._texture`, as an id and its liveness.
    source: usize,
    owner: TextureOwner,
    /// `this._version` and `this._blurriness`.
    version: u32,
    blurriness: f64,
    /// `this._renderTarget`, and the colour node that reads it.
    target: CubeTexture,
    color_node: NodeRef,
}

impl BackgroundBlur {
    /// `updateBefore()`: bake if the texture, its version or the blurriness
    /// moved. `current` is the scene's node as the last render left it.
    pub fn update(
        current: Option<Self>,
        generator: &mut BackgroundBlurGenerator,
        renderer: &mut super::Renderer,
        source: &CubeMapSource,
        blurriness: f64,
    ) -> Option<Self> {
        let up_to_date = current.as_ref().is_some_and(|bake| {
            bake.source == source.id()
                && bake.version == source.version()
                && bake.blurriness == blurriness
        });
        // An image still loading keeps what was there.
        if up_to_date || !source.is_ready() {
            return current;
        }

        let (previous, color_node) = current.map(|bake| (bake.target, bake.color_node)).unzip();
        let target = generator
            .from_texture(renderer, source, blurriness, previous.clone())
            .expect("three-rs: a half-float cube is always renderable");
        let color_node = color_node
            .filter(|_| previous.is_some_and(|previous| previous.id() == target.id()))
            .unwrap_or_else(|| crate::materials::background_blur_color_node(&target));
        Some(Self {
            source: source.id(),
            owner: source.owner(),
            version: source.version(),
            blurriness,
            target,
            color_node,
        })
    }

    /// `_onTextureDispose()`: whether the blurred texture still exists. A bake
    /// of one that does not is dropped.
    pub fn is_alive(&self) -> bool {
        self.owner.strong_count() > 0
    }

    /// The baked cube.
    pub fn target(&self) -> &CubeTexture {
        &self.target
    }

    /// `cubeTextureBicubic( this._cubeTextureNode, getUV() )` as the skybox's
    /// `colorNode`.
    pub fn color_node(&self) -> &NodeRef {
        &self.color_node
    }
}

/// `NodeManager`'s node caches for a background that is a raw texture: the
/// `backgroundBlur()` node of each scene and the `cubeMapNode()` of each
/// equirectangular map. The renderer drops an entry with the scene or the
/// texture it is for ([`sweep`](Self::sweep)).
#[derive(Default)]
pub(crate) struct BackgroundCache {
    /// `renderer.getBackgroundBlurGenerator()`, made on the first blur.
    pub generator: Option<BackgroundBlurGenerator>,
    /// By `scene.id`.
    pub blurs: HashMap<u32, (WeakObjectRef, BackgroundBlur)>,
    /// By `texture.id`: `CubeMapNode`'s converted cubes.
    pub cube_maps: HashMap<usize, (TextureOwner, CubeTexture)>,
    /// `new CubeTexture()` — what a texture whose image has not arrived reads
    /// as: black.
    placeholder: Option<CubeTexture>,
}

impl BackgroundCache {
    pub fn placeholder(&mut self) -> CubeTexture {
        self.placeholder
            .get_or_insert_with(|| {
                CubeTexture::new(vec![Image::rgba8(1, 1, vec![0, 0, 0, 255]); 6])
            })
            .clone()
    }

    /// Drop what is left of scenes and textures that are gone.
    pub fn sweep(&mut self) {
        self.blurs
            .retain(|_, (scene, blur)| scene.upgrade().is_some() && blur.is_alive());
        self.cube_maps
            .retain(|_, (owner, _)| owner.strong_count() > 0);
    }
}

/// The blur's three materials, for `examples/dump_wgsl.rs`.
#[doc(hidden)]
pub fn dump_materials(
    cube: &CubeTexture,
    equirect: &crate::textures::Texture,
) -> Vec<(&'static str, MeshBasicNodeMaterial)> {
    use super::cube_map_generator::{cubemap_material, equirect_material};
    vec![
        (
            "background_blur_cubemap",
            cubemap_material("Background Blur / Cube Map", cube),
        ),
        (
            "background_blur_equirect",
            equirect_material("Background Blur / Equirect", equirect),
        ),
        ("background_blur_gaussian", BlurMaterial::new(cube).material),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Against `BackgroundBlurGenerator.js`' own arithmetic, run in node.
    #[test]
    fn kernel_matches_three() {
        for (blurriness, size, source_size, bake_sigma, radius) in [
            (0.05, 256, 256, 0.004349815908460953, 3),
            (1.0 / 9.0, 256, 256, 0.014615849167085708, 8),
            (0.3, 64, 128, 0.047020771481636796, 13),
            (0.35, 64, 128, 0.06665543434055904, 18),
            (0.4, 32, 64, 0.08665657590981966, 12),
            (0.5, 32, 64, 0.17258376589355093, 23),
            (0.6, 16, 32, 0.320872942785794, 0),
            (0.8, 16, 32, 1.1461450762328889, 0),
            (1.0, 16, 32, 3.999267511057494, 0),
        ] {
            let kernel = Kernel::new(blurriness);
            assert_eq!(
                (kernel.size, kernel.source_size, kernel.radius),
                (size, source_size, radius),
                "blurriness {blurriness}"
            );
            assert!(
                (kernel.bake_sigma - bake_sigma).abs() < 1e-12,
                "blurriness {blurriness}: {} != {bake_sigma}",
                kernel.bake_sigma
            );
        }
    }
}
